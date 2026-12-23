//! A qualificação dos operadores: quem está treinado em cada linha do plano de controle e
//! em cada instrução do plano de inspeção de um posto, com a data do treinamento e a
//! validade. A matriz por posto mostra a pessoa em cada linha (qualificada até quando,
//! vencida ou não treinada); o vencido sai em âmbar e acende o cartão do painel. A
//! auditoria do operador e a NC dizem se quem fazia a operação estava qualificado.

use eframe::egui;
use serde::{Deserialize, Serialize};
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};
use utsim_qualidade_core::planos::{LinhaControle, LinhaInspecao};

use crate::auditorias::DoPlano;
use crate::comum::AMBAR;
use crate::nc::{NaoConformidade, dias_de_data};
use crate::texto::{fx, tx, vx};

pub use utsim_qualidade_core::instrumentos::{AVISO_DIAS, Prazo};

/// Coleção dos treinamentos registrados (um JSON por pessoa e linha treinada).
pub const COLECAO: &str = "qualificacoes";

/// Um treinamento: a pessoa, a linha do plano do posto, quando e até quando vale.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Qualificacao {
    #[serde(default)]
    pub id: String,
    pub pessoa: String,
    /// Id do posto.
    pub posto: String,
    /// O plano da linha (fora do arquivo quando é o de controle).
    #[serde(default, skip_serializing_if = "DoPlano::e_controle")]
    pub plano: DoPlano,
    /// Id da linha do plano.
    pub linha: String,
    /// A característica ou o que se inspeciona, como estava no treinamento.
    #[serde(default)]
    pub competencia: String,
    /// `AAAA-MM-DD`.
    pub treinado_em: String,
    /// `AAAA-MM-DD`; vazio: não vence.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub valido_ate: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub instrutor: String,
}

/// Uma linha em que se treina: do plano de controle ou do de inspeção do posto.
#[derive(Clone, Debug, PartialEq)]
pub struct Competencia {
    pub plano: DoPlano,
    pub linha: String,
    /// A característica, ou o que se inspeciona.
    pub nome: String,
}

impl Competencia {
    /// O nome na matriz: a característica, ou "X (inspeção)".
    pub fn rotulo(&self) -> String {
        match self.plano {
            DoPlano::Controle => self.nome.clone(),
            DoPlano::Inspecao => fx("auditorias-item_inspecao", &[("c", vx(&self.nome))]),
        }
    }
}

/// As linhas de um posto: as do plano de controle e depois as do plano de inspeção.
pub fn competencias(
    controle: &[LinhaControle],
    inspecao: &[LinhaInspecao],
    posto: &str,
) -> Vec<Competencia> {
    let mut v: Vec<Competencia> = controle
        .iter()
        .filter(|l| l.posto == posto)
        .map(|l| Competencia {
            plano: DoPlano::Controle,
            linha: l.id.clone(),
            nome: l.caracteristica.clone(),
        })
        .collect();
    v.extend(
        inspecao
            .iter()
            .filter(|l| l.posto == posto)
            .map(|l| Competencia {
                plano: DoPlano::Inspecao,
                linha: l.id.clone(),
                nome: l.o_que.clone(),
            }),
    );
    v
}

/// Como uma pessoa está numa linha numa data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Estado {
    /// Treinada e dentro da validade (vazio: não vence).
    Qualificada { ate: String },
    /// Treinada, mas a validade passou nesta data.
    Vencida { em: String },
    /// Sem treinamento até esta data.
    NaoTreinada,
}

impl Estado {
    /// O texto curto, para a matriz e as listas.
    pub fn texto(&self) -> String {
        match self {
            Estado::Qualificada { ate } if ate.is_empty() => {
                tx("qualificacoes-sem_validade").into()
            }
            Estado::Qualificada { ate } => {
                fx("qualificacoes-ate", &[("d", vx(&crate::datas::dt(ate)))])
            }
            Estado::Vencida { em } => fx(
                "qualificacoes-vencida_em",
                &[("d", vx(&crate::datas::dt(em)))],
            ),
            Estado::NaoTreinada => tx("qualificacoes-nao_treinada").into(),
        }
    }

    /// O texto para dizer de quem fazia a operação: "qualificada (até …)", "qualificação
    /// vencida em …" ou "não treinada nesta linha".
    pub fn de_quem_fez(&self, pessoa: &str) -> String {
        match self {
            Estado::Qualificada { .. } => fx(
                "qualificacoes-quem_fez_qualificada",
                &[("p", vx(&pessoa)), ("e", vx(&self.texto()))],
            ),
            Estado::Vencida { em } => fx(
                "qualificacoes-quem_fez_vencida",
                &[("p", vx(&pessoa)), ("d", vx(em))],
            ),
            Estado::NaoTreinada => fx("qualificacoes-quem_fez_nao_treinada", &[("p", vx(&pessoa))]),
        }
    }

    /// Pede atenção: vencida ou sem treinamento.
    pub fn alerta(&self) -> bool {
        !matches!(self, Estado::Qualificada { .. })
    }

    /// Qualificada, mas vence até [`AVISO_DIAS`] depois de `hoje`.
    pub fn a_vencer(&self, hoje: &str) -> bool {
        matches!(self, Estado::Qualificada { ate } if !ate.is_empty() && Prazo::de(ate, hoje).a_vencer())
    }

    /// Da melhor para a pior: qualificada, vencida, não treinada.
    fn gravidade(&self) -> u8 {
        match self {
            Estado::Qualificada { .. } => 0,
            Estado::Vencida { .. } => 1,
            Estado::NaoTreinada => 2,
        }
    }
}

/// O nome de uma pessoa para comparar (sem maiúsculas nem espaços nas pontas).
pub fn chave(nome: &str) -> String {
    nome.trim().to_lowercase()
}

/// Como `pessoa` está na linha `linha` do plano `plano` na data `data`: o último
/// treinamento até a data e a validade dele.
pub fn estado(
    quals: &[Qualificacao],
    pessoa: &str,
    plano: DoPlano,
    linha: &str,
    data: &str,
) -> Estado {
    let p = chave(pessoa);
    let ultimo = quals
        .iter()
        .filter(|q| {
            chave(&q.pessoa) == p
                && q.plano == plano
                && q.linha == linha
                && !q.treinado_em.is_empty()
                && q.treinado_em.as_str() <= data
        })
        .max_by(|a, b| a.treinado_em.cmp(&b.treinado_em));
    match ultimo {
        None => Estado::NaoTreinada,
        Some(q) if q.valido_ate.is_empty() || q.valido_ate.as_str() >= data => {
            Estado::Qualificada {
                ate: q.valido_ate.clone(),
            }
        }
        Some(q) => Estado::Vencida {
            em: q.valido_ate.clone(),
        },
    }
}

/// Como `pessoa` estava no posto numa data, para uma NC: na linha da característica,
/// quando o posto tem uma; senão, o pior estado entre as linhas do posto. Sem linha no
/// posto, nada.
pub fn no_posto(
    quals: &[Qualificacao],
    comps: &[Competencia],
    pessoa: &str,
    caracteristica: &str,
    data: &str,
) -> Option<Estado> {
    if pessoa.trim().is_empty() || comps.is_empty() {
        return None;
    }
    let c = chave(caracteristica);
    let da = |x: &Competencia| estado(quals, pessoa, x.plano, &x.linha, data);
    if !c.is_empty()
        && let Some(x) = comps.iter().find(|x| chave(&x.nome) == c)
    {
        return Some(da(x));
    }
    comps.iter().map(da).max_by_key(Estado::gravidade)
}

/// A matriz de um posto em `hoje`: as pessoas treinadas em alguma linha dele, em ordem de
/// nome, e o estado de cada uma em cada linha.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Matriz {
    pub posto: String,
    pub competencias: Vec<Competencia>,
    /// O nome como foi escrito no primeiro treinamento.
    pub pessoas: Vec<String>,
    /// Uma linha por pessoa, uma coluna por competência.
    pub celulas: Vec<Vec<Estado>>,
}

impl Matriz {
    /// As células vencidas e as que vencem em [`AVISO_DIAS`].
    pub fn contagem(&self, hoje: &str) -> (usize, usize) {
        let todas = self.celulas.iter().flatten();
        (
            todas
                .clone()
                .filter(|e| matches!(e, Estado::Vencida { .. }))
                .count(),
            todas.filter(|e| e.a_vencer(hoje)).count(),
        )
    }
}

pub fn matriz(
    quals: &[Qualificacao],
    controle: &[LinhaControle],
    inspecao: &[LinhaInspecao],
    posto: &str,
    hoje: &str,
) -> Matriz {
    let comps = competencias(controle, inspecao, posto);
    let mut pessoas: Vec<String> = Vec::new();
    let mut doposto: Vec<&Qualificacao> = quals.iter().filter(|q| q.posto == posto).collect();
    doposto.sort_by(|a, b| a.treinado_em.cmp(&b.treinado_em));
    for q in doposto {
        let k = chave(&q.pessoa);
        if !k.is_empty() && !pessoas.iter().any(|p| chave(p) == k) {
            pessoas.push(q.pessoa.trim().to_string());
        }
    }
    pessoas.sort_by_key(|p| chave(p));
    let celulas = pessoas
        .iter()
        .map(|p| {
            comps
                .iter()
                .map(|c| estado(quals, p, c.plano, &c.linha, hoje))
                .collect()
        })
        .collect();
    Matriz {
        posto: posto.to_string(),
        competencias: comps,
        pessoas,
        celulas,
    }
}

/// Os treinamentos da unidade, dos mais recentes para os mais antigos.
pub fn da_unidade(s: &Sessao) -> Vec<Qualificacao> {
    let mut v: Vec<Qualificacao> = s
        .unidade
        .as_ref()
        .map(|u| u.estado().lista(COLECAO))
        .unwrap_or_default();
    v.sort_by(|a, b| {
        b.treinado_em
            .cmp(&a.treinado_em)
            .then(a.pessoa.cmp(&b.pessoa))
    });
    v
}

/// As matrizes de todos os postos com plano, na ordem do cadastro.
pub fn matrizes(s: &Sessao, hoje: &str) -> Vec<Matriz> {
    let quals = da_unidade(s);
    let controle = crate::cep::TelaCep::linhas(s);
    let inspecao = crate::auditorias::linhas_de_inspecao(s);
    crate::auditorias::postos_com_plano(s)
        .into_iter()
        .map(|p| matriz(&quals, &controle, &inspecao, &p, hoje))
        .collect()
}

/// Quantas células vencidas e a vencer há na unidade, e quantas pessoas estão em alguma
/// matriz.
pub fn contagem(s: &Sessao, hoje: &str) -> (usize, usize, usize) {
    let ms = matrizes(s, hoje);
    let (mut v, mut a) = (0, 0);
    let mut pessoas: Vec<String> = Vec::new();
    for m in &ms {
        let (x, y) = m.contagem(hoje);
        v += x;
        a += y;
        for p in &m.pessoas {
            if !pessoas.contains(&chave(p)) {
                pessoas.push(chave(p));
            }
        }
    }
    (v, a, pessoas.len())
}

/// Como estava quem fazia a operação de uma NC, na data dela.
pub fn da_nc(s: &Sessao, n: &NaoConformidade) -> Option<Estado> {
    if n.posto.is_empty() {
        return None;
    }
    let comps = competencias(
        &crate::cep::TelaCep::linhas(s),
        &crate::auditorias::linhas_de_inspecao(s),
        &n.posto,
    );
    no_posto(
        &da_unidade(s),
        &comps,
        &n.operador,
        &n.caracteristica,
        &n.data,
    )
}

/// `data` (`AAAA-MM-DD`) mais `meses` meses, no mesmo dia (ou no último do mês, quando o
/// mês é mais curto). Data inválida: vazio.
pub fn somar_meses(data: &str, meses: u32) -> String {
    let d = data.trim();
    if dias_de_data(d).is_none() {
        return String::new();
    }
    let (Some(a), Some(m), Some(dia)) = (
        d.get(..4).and_then(|x| x.parse::<i64>().ok()),
        d.get(5..7).and_then(|x| x.parse::<i64>().ok()),
        d.get(8..10).and_then(|x| x.parse::<i64>().ok()),
    ) else {
        return String::new();
    };
    let total = a * 12 + (m - 1) + i64::from(meses);
    let (a2, m2) = (total.div_euclid(12), total.rem_euclid(12) + 1);
    let bissexto = (a2 % 4 == 0 && a2 % 100 != 0) || a2 % 400 == 0;
    let ultimo = match m2 {
        2 if bissexto => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    format!("{a2:04}-{m2:02}-{:02}", dia.min(ultimo))
}

fn nome_do_posto(postos: &[Posto], id: &str) -> String {
    postos
        .iter()
        .find(|p| p.id == id)
        .map_or_else(|| id.to_string(), |p| p.nome.clone())
}

/// O formulário do treinamento.
#[derive(Clone, Debug, PartialEq)]
pub struct Novo {
    pub pessoa: String,
    /// A linha escolhida; nenhuma: todas as linhas do posto.
    pub linha: Option<(DoPlano, String)>,
    pub treinado_em: String,
    /// Meses de validade (0: não vence).
    pub meses: u32,
    pub instrutor: String,
}

impl Default for Novo {
    fn default() -> Self {
        Novo {
            pessoa: String::new(),
            linha: None,
            treinado_em: util::hoje(),
            meses: 12,
            instrutor: String::new(),
        }
    }
}

#[derive(Default)]
pub struct TelaQualificacoes {
    /// O posto da matriz (id; vazio: o primeiro com plano).
    pub posto: String,
    pub novo: Novo,
}

impl TelaQualificacoes {
    /// O posto mostrado: o escolhido, se ainda tem plano, ou o primeiro.
    pub fn posto_atual(&self, com_plano: &[String]) -> String {
        if com_plano.contains(&self.posto) {
            self.posto.clone()
        } else {
            com_plano.first().cloned().unwrap_or_default()
        }
    }

    /// Grava o treinamento do formulário no posto, numa linha ou em todas. Devolve quantos
    /// registros gravou.
    pub fn registrar(&mut self, s: &mut Sessao, posto: &str) -> usize {
        let n = &self.novo;
        if n.pessoa.trim().is_empty() {
            s.falhar(tx("qualificacoes-informe_a_pessoa"));
            return 0;
        }
        if dias_de_data(n.treinado_em.trim()).is_none() {
            s.falhar(tx("qualificacoes-data_invalida"));
            return 0;
        }
        let comps: Vec<Competencia> = competencias(
            &crate::cep::TelaCep::linhas(s),
            &crate::auditorias::linhas_de_inspecao(s),
            posto,
        )
        .into_iter()
        .filter(|c| {
            n.linha
                .as_ref()
                .is_none_or(|(p, l)| *p == c.plano && *l == c.linha)
        })
        .collect();
        if comps.is_empty() {
            s.falhar(tx("qualificacoes-sem_linhas"));
            return 0;
        }
        let data = n.treinado_em.trim().to_string();
        let valido_ate = if n.meses == 0 {
            String::new()
        } else {
            somar_meses(&data, n.meses)
        };
        let Some(u) = s.unidade.as_mut() else {
            return 0;
        };
        let mut gravados = 0;
        let mut erro = None;
        for c in comps {
            let q = Qualificacao {
                pessoa: n.pessoa.trim().to_string(),
                posto: posto.to_string(),
                plano: c.plano,
                linha: c.linha,
                competencia: c.nome,
                treinado_em: data.clone(),
                valido_ate: valido_ate.clone(),
                instrutor: n.instrutor.trim().to_string(),
                ..Qualificacao::default()
            };
            match u.gravar(COLECAO, "", &q) {
                Ok(_) => gravados += 1,
                Err(e) => {
                    erro = Some(e.to_string());
                    break;
                }
            }
        }
        match erro {
            Some(e) => s.falhar(e),
            None => s.avisar(fx("qualificacoes-registrado", &[("n", vx(&gravados))])),
        }
        if gravados > 0 {
            self.novo.pessoa.clear();
        }
        gravados
    }

    pub fn remover(s: &mut Sessao, id: &str) {
        if let Some(u) = s.unidade.as_mut() {
            let r = u.remover(COLECAO, id);
            s.resultado(r, tx("qualificacoes-removido"));
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        if s.unidade.is_none() {
            return;
        }
        crate::comum::cabecalho(
            ui,
            tx("qualificacoes-titulo"),
            tx("qualificacoes-explicacao"),
            None,
        );
        let com_plano = crate::auditorias::postos_com_plano(s);
        if com_plano.is_empty() {
            crate::comum::primeiro_passo_em(
                ui,
                tx("qualificacoes-primeiro_passo"),
                &[(crate::app::Tela::Planos, tx("app-planos"))],
            );
            return;
        }
        let hoje = util::hoje();
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let posto = self.posto_atual(&com_plano);
        let quals = da_unidade(s);
        let m = matriz(
            &quals,
            &crate::cep::TelaCep::linhas(s),
            &crate::auditorias::linhas_de_inspecao(s),
            &posto,
            &hoje,
        );

        // Os números da unidade.
        let (vencidas, a_vencer, pessoas) = contagem(s, &hoje);
        ui.horizontal(|ui| {
            for (rotulo, valor, alerta) in [
                (tx("qualificacoes-pessoas"), pessoas, false),
                (tx("qualificacoes-vencidas"), vencidas, vencidas > 0),
                (tx("qualificacoes-vencem_em_30_dias"), a_vencer, false),
            ] {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(rotulo)
                                .small()
                                .color(ui.visuals().weak_text_color()),
                        );
                        let t = egui::RichText::new(valor.to_string()).size(18.0).strong();
                        ui.label(if alerta { t.color(AMBAR) } else { t });
                    });
                });
            }
        });
        ui.add_space(6.0);

        // O posto.
        ui.horizontal(|ui| {
            ui.label(tx("qualificacoes-posto"));
            egui::ComboBox::from_id_salt("qualificacoes_posto")
                .selected_text(nome_do_posto(&postos, &posto))
                .show_ui(ui, |ui| {
                    for p in &com_plano {
                        if ui
                            .selectable_label(*p == posto, nome_do_posto(&postos, p))
                            .clicked()
                        {
                            self.posto = p.clone();
                            self.novo.linha = None;
                        }
                    }
                });
        });
        ui.add_space(4.0);

        // O treinamento novo.
        let mut registrar = false;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(tx("qualificacoes-registrar_treinamento"));
            ui.horizontal_wrapped(|ui| {
                let rotulo = ui.label(tx("qualificacoes-pessoa"));
                ui.add(egui::TextEdit::singleline(&mut self.novo.pessoa).desired_width(140.0))
                    .labelled_by(rotulo.id);
                ui.label(tx("qualificacoes-linha"));
                let atual = self
                    .novo
                    .linha
                    .as_ref()
                    .and_then(|(p, l)| {
                        m.competencias
                            .iter()
                            .find(|c| c.plano == *p && c.linha == *l)
                    })
                    .map_or_else(
                        || tx("qualificacoes-todas_as_linhas").to_string(),
                        Competencia::rotulo,
                    );
                egui::ComboBox::from_id_salt("qualificacoes_linha")
                    .selected_text(atual)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                self.novo.linha.is_none(),
                                tx("qualificacoes-todas_as_linhas"),
                            )
                            .clicked()
                        {
                            self.novo.linha = None;
                        }
                        for c in &m.competencias {
                            let esta =
                                self.novo.linha.as_ref() == Some(&(c.plano, c.linha.clone()));
                            if ui.selectable_label(esta, c.rotulo()).clicked() {
                                self.novo.linha = Some((c.plano, c.linha.clone()));
                            }
                        }
                    });
                let rotulo = ui.label(tx("qualificacoes-treinado_em"));
                crate::datas::campo_data(ui, &mut self.novo.treinado_em, None, 100.0)
                    .labelled_by(rotulo.id);
                let rotulo = ui.label(tx("qualificacoes-validade"));
                ui.add(
                    egui::DragValue::new(&mut self.novo.meses)
                        .range(0..=120)
                        .custom_formatter(|v, _| {
                            if v < 0.5 {
                                tx("qualificacoes-nao_vence").to_string()
                            } else {
                                fx("qualificacoes-n_meses", &[("n", vx(&(v as u32)))])
                            }
                        })
                        .custom_parser(|t| {
                            Some(
                                t.chars()
                                    .filter(char::is_ascii_digit)
                                    .collect::<String>()
                                    .parse::<f64>()
                                    .unwrap_or(0.0),
                            )
                        }),
                )
                .labelled_by(rotulo.id);
                let rotulo = ui.label(tx("qualificacoes-instrutor"));
                ui.add(egui::TextEdit::singleline(&mut self.novo.instrutor).desired_width(120.0))
                    .labelled_by(rotulo.id);
                registrar = ui.button(tx("qualificacoes-registrar")).clicked();
            });
        });
        if registrar {
            self.registrar(s, &posto);
        }
        ui.add_space(8.0);

        // A matriz.
        ui.strong(fx(
            "qualificacoes-matriz_de",
            &[("p", vx(&nome_do_posto(&postos, &posto)))],
        ));
        if m.pessoas.is_empty() {
            ui.weak(tx("qualificacoes-ninguem_treinado"));
        } else {
            egui::Grid::new("qualificacoes_matriz")
                .striped(true)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    ui.strong(tx("qualificacoes-pessoa"));
                    for c in &m.competencias {
                        ui.strong(c.rotulo());
                    }
                    ui.end_row();
                    for (p, linha) in m.pessoas.iter().zip(&m.celulas) {
                        ui.label(p);
                        for e in linha {
                            celula(ui, e, &hoje);
                        }
                        ui.end_row();
                    }
                });
            ui.weak(tx("qualificacoes-matriz_dica"));
        }
        ui.add_space(8.0);

        // Os treinamentos do posto.
        let doposto: Vec<&Qualificacao> = quals.iter().filter(|q| q.posto == posto).collect();
        if doposto.is_empty() {
            return;
        }
        ui.strong(tx("qualificacoes-treinamentos"));
        let mut remover = None;
        egui::Grid::new("qualificacoes_registros")
            .striped(true)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    tx("qualificacoes-treinado_em"),
                    tx("qualificacoes-pessoa"),
                    tx("qualificacoes-linha"),
                    tx("qualificacoes-validade"),
                    tx("qualificacoes-instrutor"),
                    "",
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for q in doposto {
                    ui.label(crate::datas::dt(&q.treinado_em));
                    ui.label(&q.pessoa);
                    ui.label(
                        Competencia {
                            plano: q.plano,
                            linha: q.linha.clone(),
                            nome: q.competencia.clone(),
                        }
                        .rotulo(),
                    );
                    ui.label(if q.valido_ate.is_empty() {
                        tx("qualificacoes-nao_vence").to_string()
                    } else {
                        crate::datas::dt(&q.valido_ate)
                    });
                    ui.label(&q.instrutor);
                    if ui.small_button(tx("qualificacoes-remover")).clicked() {
                        remover = Some(q.id.clone());
                    }
                    ui.end_row();
                }
            });
        if let Some(id) = remover {
            Self::remover(s, &id);
        }
    }
}

/// Uma célula da matriz: a validade, em âmbar quando vence em breve; vencida em âmbar
/// forte; sem treinamento, um traço fraco.
fn celula(ui: &mut egui::Ui, e: &Estado, hoje: &str) {
    match e {
        Estado::NaoTreinada => {
            ui.weak("–").on_hover_text(e.texto());
        }
        Estado::Vencida { .. } => {
            ui.label(egui::RichText::new(e.texto()).color(AMBAR).strong());
        }
        Estado::Qualificada { .. } if e.a_vencer(hoje) => {
            ui.colored_label(AMBAR, e.texto());
        }
        Estado::Qualificada { .. } => {
            ui.label(e.texto());
        }
    }
}

/// O estado de quem fazia a operação, numa linha: em âmbar quando pede atenção.
pub fn rotulo_quem_fez(ui: &mut egui::Ui, e: &Estado, pessoa: &str) {
    let t = egui::RichText::new(e.de_quem_fez(pessoa)).small();
    ui.label(if e.alerta() { t.color(AMBAR) } else { t.weak() });
}
