//! A PFMEA da unidade, ligada ao plano de controle: por posto, os modos de falha do processo
//! com o efeito, a causa, os controles de prevenção e de detecção, a severidade (S), a
//! ocorrência (O) e a detecção (D), a prioridade de ação (AP, pela tabela da família) e o NPR
//! (S × O × D). Cada modo aponta as linhas do plano de controle que fazem a detecção dele.
//! A cobertura mostra, em âmbar, a linha do plano sem modo de falha e o modo de severidade
//! alta (ou AP alta) sem controle no plano.
//!
//! Um 8D encerrado pede revisar a PFMEA do posto dele: a ocorrência e a detecção mudaram com
//! as ações? A revisão fica na linha (o 8D e a data) e marca a FMEA atualizada no 8D. A PFMEA
//! também importa a FMEA de um estudo das Ferramentas e sai em HTML e PDF.

use eframe::egui;
use serde::{Deserialize, Serialize};
use utsim_estudo::{ESTUDOS, Estudo, Ferramenta, Tabela};
use utsim_ferramentas::ap::{self, Ap};
use utsim_ferramentas::relatorios::{Document, Kpi, Tone};
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};
use utsim_qualidade_core::oito_d::{self, OitoD};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};

use crate::comum::{AMBAR, VERMELHO};
use crate::texto::{fx, tx, vx};

/// Coleção da PFMEA na unidade (uma linha por modo de falha e causa).
pub const COLECAO: &str = "pfmea";

/// Severidade a partir da qual o modo precisa de controle no plano.
pub const S_CRITICA: u8 = 9;

/// Uma linha da PFMEA: um modo de falha com uma causa.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LinhaFmea {
    #[serde(default)]
    pub id: String,
    /// O posto (id na unidade).
    #[serde(default)]
    pub posto: String,
    /// A etapa ou função do processo.
    #[serde(default)]
    pub etapa: String,
    /// A característica do produto ou do processo afetada.
    #[serde(default)]
    pub caracteristica: String,
    /// O modo de falha.
    pub modo: String,
    #[serde(default)]
    pub efeito: String,
    /// Severidade, de 1 a 10 (0: não avaliada).
    #[serde(default)]
    pub s: u8,
    #[serde(default)]
    pub causa: String,
    /// Ocorrência, de 1 a 10 (0: não avaliada).
    #[serde(default)]
    pub o: u8,
    /// O controle de prevenção da causa.
    #[serde(default)]
    pub prevencao: String,
    /// O controle de detecção (texto).
    #[serde(default)]
    pub deteccao: String,
    /// Detecção, de 1 a 10 (0: não avaliada).
    #[serde(default)]
    pub d: u8,
    /// As linhas do plano de controle (ids) que fazem a detecção.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controles: Vec<String>,
    /// A ação recomendada.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub acao: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub responsavel: String,
    /// `AAAA-MM-DD`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prazo: String,
    /// Os 8D encerrados que levaram a revisar esta linha (ids).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub oito_d: Vec<String>,
    /// A última revisão pela lição de um 8D (`AAAA-MM-DD`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub revisada_em: String,
}

fn nota(n: u8) -> Option<u8> {
    (1..=10).contains(&n).then_some(n)
}

impl LinhaFmea {
    /// S, O e D, quando as três estão de 1 a 10.
    pub fn notas(&self) -> Option<(u8, u8, u8)> {
        Some((nota(self.s)?, nota(self.o)?, nota(self.d)?))
    }

    /// A prioridade de ação pela tabela AP da família.
    pub fn ap(&self) -> Option<Ap> {
        self.notas().map(|(s, o, d)| ap::builtin(s, o, d))
    }

    /// S × O × D.
    pub fn npr(&self) -> Option<u32> {
        self.notas()
            .map(|(s, o, d)| u32::from(s) * u32::from(o) * u32::from(d))
    }

    /// Precisa de controle no plano: severidade alta ou AP alta.
    pub fn pede_controle(&self) -> bool {
        self.s >= S_CRITICA || self.ap() == Some(Ap::High)
    }
}

/// O que falta na ligação entre a PFMEA e o plano de controle.
#[derive(Clone, Debug, PartialEq)]
pub enum Lacuna {
    /// Uma linha do plano de controle que nenhum modo de falha aponta.
    PlanoSemModo(LinhaControle),
    /// Um modo de severidade alta (ou AP alta) sem linha do plano que o detecte.
    ModoSemControle(LinhaFmea),
}

/// As lacunas: primeiro as linhas do plano sem modo, depois os modos sem controle. Um
/// controle que aponta uma linha apagada do plano não conta.
pub fn lacunas(fmea: &[LinhaFmea], plano: &[LinhaControle]) -> Vec<Lacuna> {
    let existe = |id: &String| plano.iter().any(|l| &l.id == id);
    let mut v: Vec<Lacuna> = plano
        .iter()
        .filter(|l| !fmea.iter().any(|f| f.controles.contains(&l.id)))
        .cloned()
        .map(Lacuna::PlanoSemModo)
        .collect();
    v.extend(
        fmea.iter()
            .filter(|f| f.pede_controle() && !f.controles.iter().any(existe))
            .cloned()
            .map(Lacuna::ModoSemControle),
    );
    v
}

fn peso(ap: Option<Ap>) -> u8 {
    match ap {
        Some(Ap::High) => 0,
        Some(Ap::Medium) => 1,
        Some(Ap::Low) => 2,
        None => 3,
    }
}

/// A PFMEA da unidade, por posto, com a AP alta e o maior NPR primeiro.
pub fn da_unidade(s: &Sessao) -> Vec<LinhaFmea> {
    let mut v: Vec<LinhaFmea> = s
        .unidade
        .as_ref()
        .map(|u| u.estado().lista(COLECAO))
        .unwrap_or_default();
    ordenar(&mut v);
    v
}

/// Ordena por posto, AP (alta primeiro), NPR (maior primeiro) e modo.
pub fn ordenar(v: &mut [LinhaFmea]) {
    v.sort_by(|a, b| {
        a.posto
            .cmp(&b.posto)
            .then(peso(a.ap()).cmp(&peso(b.ap())))
            .then(b.npr().cmp(&a.npr()))
            .then(a.modo.cmp(&b.modo))
    });
}

/// As linhas do plano de controle da unidade.
pub fn plano(s: &Sessao) -> Vec<LinhaControle> {
    s.unidade
        .as_ref()
        .map(|u| u.estado().lista(CONTROLE))
        .unwrap_or_default()
}

/// Quantos modos, quantos com AP alta e quantas lacunas.
pub fn contagem(fmea: &[LinhaFmea], plano: &[LinhaControle]) -> (usize, usize, usize) {
    let altas = fmea.iter().filter(|f| f.ap() == Some(Ap::High)).count();
    (fmea.len(), altas, lacunas(fmea, plano).len())
}

/// O nome da AP na língua.
pub fn nome_ap(ap: Option<Ap>) -> &'static str {
    match ap {
        Some(Ap::High) => tx("pfmea-ap_alta"),
        Some(Ap::Medium) => tx("pfmea-ap_media"),
        Some(Ap::Low) => tx("pfmea-ap_baixa"),
        None => tx("pfmea-incompleta"),
    }
}

/// Os 8D encerrados que ainda não revisaram nenhuma linha da PFMEA.
pub fn a_revisar(fmea: &[LinhaFmea], oitos: &[OitoD]) -> Vec<OitoD> {
    oitos
        .iter()
        .filter(|d| !d.encerrado_em.is_empty() && !fmea.iter().any(|f| f.oito_d.contains(&d.id)))
        .cloned()
        .collect()
}

/// Os 8D da unidade.
pub fn oitos(s: &Sessao) -> Vec<OitoD> {
    crate::oito_d::TelaOitoD::lista(s)
}

/// As FMEA dos estudos das Ferramentas: (estudo, aplicação, nome para o menu).
pub fn fmeas_dos_estudos(estudos: &[Estudo]) -> Vec<(String, String, String)> {
    estudos
        .iter()
        .flat_map(|e| {
            e.aplicacoes
                .iter()
                .filter(|a| a.ferramenta == Ferramenta::Fmea)
                .map(move |a| {
                    let nome = if a.titulo.is_empty() || a.titulo == e.titulo {
                        e.titulo.clone()
                    } else {
                        format!("{} · {}", e.titulo, a.titulo)
                    };
                    (e.id.clone(), a.id.clone(), nome)
                })
        })
        .collect()
}

/// As linhas de uma tabela de FMEA das Ferramentas (as colunas pelo nome, na ordem de
/// sempre quando faltam), no posto dado. Linhas sem modo de falha ficam de fora; uma nota
/// fora de 1 a 10 fica 0 (não avaliada).
pub fn da_tabela(t: &Tabela, posto: &str) -> Vec<LinhaFmea> {
    let idx = |nome: &str, padrao: usize| t.coluna(nome).unwrap_or(padrao);
    let c = [
        idx("Etapa", 0),
        idx("Modo de falha", 1),
        idx("Efeito", 2),
        idx("S", 3),
        idx("Causa", 4),
        idx("O", 5),
        idx("Prevenção", 6),
        idx("Detecção", 7),
        idx("D", 8),
        idx("Ação recomendada", 9),
    ];
    let n = |x: &str| {
        utsim_estudo::tabela::numero(x)
            .filter(|v| v.fract() == 0.0 && (1.0..=10.0).contains(v))
            .map_or(0, |v| v as u8)
    };
    t.linhas
        .iter()
        .map(|l| {
            let cel = |i: usize| l.get(c[i]).map_or("", |x| x.trim()).to_string();
            LinhaFmea {
                posto: posto.to_string(),
                etapa: cel(0),
                modo: cel(1),
                efeito: cel(2),
                s: n(&cel(3)),
                causa: cel(4),
                o: n(&cel(5)),
                prevencao: cel(6),
                deteccao: cel(7),
                d: n(&cel(8)),
                acao: cel(9),
                ..LinhaFmea::default()
            }
        })
        .filter(|f| !f.modo.is_empty())
        .collect()
}

/// O nome dos arquivos da PFMEA na pasta de relatórios da unidade (sem a extensão).
pub const ARQUIVO: &str = "pfmea";

/// A PFMEA como documento: os números, a cobertura do plano num destaque e a tabela das
/// linhas, por posto, com a AP alta primeiro.
pub fn documento(
    fmea: &[LinhaFmea],
    plano: &[LinhaControle],
    postos: &[Posto],
    unidade: &str,
    data: &str,
) -> Document {
    let mut doc = Document {
        title: tx("pfmea-titulo").into(),
        subtitle: fx(
            "painel-subtitulo",
            &[("u", vx(&unidade)), ("d", vx(&crate::datas::dt(data)))],
        ),
        app: crate::TITULO.into(),
        ..Document::default()
    };
    let (n, altas, _) = contagem(fmea, plano);
    let lac = lacunas(fmea, plano);
    let medias = fmea.iter().filter(|f| f.ap() == Some(Ap::Medium)).count();
    doc.kpis(vec![
        Kpi {
            label: tx("pfmea-modos_de_falha").into(),
            value: n.to_string(),
            note: String::new(),
        },
        Kpi {
            label: tx("pfmea-ap_alta_n").into(),
            value: altas.to_string(),
            note: fx("pfmea-medias", &[("n", vx(&medias))]),
        },
        Kpi {
            label: tx("pfmea-lacunas").into(),
            value: lac.len().to_string(),
            note: fx("pfmea-linhas_no_plano", &[("n", vx(&plano.len()))]),
        },
    ]);
    if lac.is_empty() {
        doc.callout(
            Tone::Ok,
            tx("pfmea-cobertura"),
            tx("pfmea-cobertura_completa"),
        );
    } else {
        let itens: Vec<String> = lac
            .iter()
            .map(|l| match l {
                Lacuna::PlanoSemModo(c) => {
                    fx("pfmea-linha_sem_modo", &[("l", vx(&nome_da_linha(c)))])
                }
                Lacuna::ModoSemControle(f) => fx(
                    "pfmea-modo_sem_controle",
                    &[("m", vx(&f.modo)), ("s", vx(&f.s))],
                ),
            })
            .collect();
        doc.callout(Tone::Warn, tx("pfmea-cobertura"), &itens.join("; "));
    }
    let traco = |n: u8| nota(n).map_or("–".into(), |x| x.to_string());
    doc.table(
        tx("pfmea-titulo"),
        &[
            tx("pfmea-posto"),
            tx("pfmea-etapa"),
            tx("pfmea-modo"),
            tx("pfmea-efeito"),
            tx("pfmea-s"),
            tx("pfmea-causa"),
            tx("pfmea-o"),
            tx("pfmea-prevencao"),
            tx("pfmea-controle_de_deteccao"),
            tx("pfmea-d"),
            tx("pfmea-ap"),
            tx("pfmea-npr"),
            tx("pfmea-controles"),
            tx("pfmea-acao"),
        ],
        fmea.iter()
            .map(|f| {
                let controles: Vec<String> = f
                    .controles
                    .iter()
                    .filter_map(|id| plano.iter().find(|l| &l.id == id))
                    .map(nome_da_linha)
                    .collect();
                vec![
                    if f.posto.is_empty() {
                        String::new()
                    } else {
                        nome_do_posto(postos, &f.posto)
                    },
                    f.etapa.clone(),
                    if f.caracteristica.is_empty() {
                        f.modo.clone()
                    } else {
                        format!("{} ({})", f.modo, f.caracteristica)
                    },
                    f.efeito.clone(),
                    traco(f.s),
                    f.causa.clone(),
                    traco(f.o),
                    f.prevencao.clone(),
                    f.deteccao.clone(),
                    traco(f.d),
                    nome_ap(f.ap()).into(),
                    f.npr().map_or("–".into(), |x| x.to_string()),
                    if controles.is_empty() && f.pede_controle() {
                        tx("pfmea-sem_controle").into()
                    } else {
                        controles.join(", ")
                    },
                    match (
                        f.acao.is_empty(),
                        f.responsavel.is_empty() && f.prazo.is_empty(),
                    ) {
                        (true, _) => String::new(),
                        (false, true) => f.acao.clone(),
                        (false, false) => format!(
                            "{} ({} {})",
                            f.acao,
                            f.responsavel,
                            crate::datas::dt(&f.prazo)
                        )
                        .replace(" )", ")")
                        .replace("( ", "("),
                    },
                ]
            })
            .collect(),
        &[
            0.9, 0.9, 1.3, 1.3, 0.45, 1.2, 0.45, 1.1, 1.1, 0.45, 0.85, 0.65, 1.0, 1.4,
        ],
    );
    doc
}

/// Grava a PFMEA em HTML e PDF nos relatórios da unidade e avisa onde ficou.
pub fn exportar(s: &mut Sessao) -> bool {
    let fmea = da_unidade(s);
    let plano = plano(s);
    let rev = crate::revisoes::rodape(s, crate::revisoes::Documento::Pfmea);
    let Some(u) = s.unidade.as_ref() else {
        return false;
    };
    let data = utsim_estudo::hoje();
    let doc = documento(&fmea, &plano, &u.postos(), &u.manifesto.nome, &data);
    let id = crate::identidade();
    let t = utsim_estudo::relatorio::modelo_do_app(&id);
    let emitido = format!("{}, {} · {rev}", u.autor(), crate::datas::dt(&data));
    let pdf = utsim_estudo::relatorio::pdf(&doc, &t, &emitido);
    let html = utsim_estudo::relatorio::html(&doc, &t, &emitido);
    let r = u
        .gravar_relatorio(&format!("{ARQUIVO}.pdf"), &pdf)
        .and_then(|_| u.gravar_relatorio(&format!("{ARQUIVO}.html"), html.as_bytes()));
    match r {
        Ok(p) => {
            let pasta = p
                .parent()
                .map(|d| d.display().to_string())
                .unwrap_or_default();
            s.avisar(fx("pfmea-exportada_em", &[("p", vx(&pasta))]));
            true
        }
        Err(e) => {
            s.falhar(e.to_string());
            false
        }
    }
}

fn nome_do_posto(postos: &[Posto], id: &str) -> String {
    postos
        .iter()
        .find(|p| p.id == id)
        .map_or_else(|| id.to_string(), |p| p.nome.clone())
}

/// O nome de uma linha do plano: a característica e a carta.
pub fn nome_da_linha(l: &LinhaControle) -> String {
    if l.carta.is_empty() {
        l.caracteristica.clone()
    } else {
        format!("{} ({})", l.caracteristica, l.carta)
    }
}

#[derive(Default)]
pub struct TelaPfmea {
    /// O posto da lista (vazio: todos).
    pub posto: String,
    /// A linha no formulário (id vazio: nova).
    pub nova: LinhaFmea,
    /// O 8D encerrado pelo qual a PFMEA está sendo revisada.
    pub revisando: Option<OitoD>,
}

impl TelaPfmea {
    /// Grava a linha do formulário. Devolve se gravou.
    pub fn gravar(&mut self, s: &mut Sessao) -> bool {
        self.nova.modo = self.nova.modo.trim().to_string();
        if self.nova.modo.is_empty() {
            s.falhar(tx("pfmea-informe_o_modo"));
            return false;
        }
        if let Some(d) = &self.revisando {
            if !self.nova.oito_d.contains(&d.id) {
                self.nova.oito_d.push(d.id.clone());
            }
            self.nova.revisada_em = util::hoje();
        }
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let l = self.nova.clone();
        let mut r = u.gravar(COLECAO, &l.id, &l).map(|_| ());
        // A revisão pelo 8D marca, no 8D, a FMEA atualizada.
        if r.is_ok()
            && let Some(d) = self.revisando.take()
            && !d.prevencao.fmea_atualizado
        {
            let mut d = d;
            d.prevencao.fmea_atualizado = true;
            r = u.gravar(oito_d::COLECAO, &d.id, &d).map(|_| ());
        }
        let ok = r.is_ok();
        s.resultado(r, tx("pfmea-gravada"));
        if ok {
            self.nova = LinhaFmea {
                posto: l.posto,
                ..LinhaFmea::default()
            };
        }
        ok
    }

    /// Começa a revisão da PFMEA pelo 8D encerrado: a lista e o formulário no posto dele.
    pub fn revisar(&mut self, d: &OitoD) {
        self.posto = d.posto.clone();
        self.nova = LinhaFmea {
            posto: d.posto.clone(),
            ..LinhaFmea::default()
        };
        self.revisando = Some(d.clone());
    }

    /// Registra a revisão pelo 8D numa linha sem mudar as notas.
    pub fn revisada_sem_mudanca(&mut self, s: &mut Sessao, f: &LinhaFmea) -> bool {
        let antes = std::mem::replace(&mut self.nova, f.clone());
        let ok = self.gravar(s);
        if !ok {
            self.nova = antes;
        }
        ok
    }

    /// Começa um modo de falha novo a partir do 8D em revisão: o problema como modo e a
    /// causa raiz confirmada como causa.
    pub fn novo_pelo_8d(&mut self) {
        let Some(d) = &self.revisando else {
            return;
        };
        let causa: Vec<&str> = d
            .causas
            .iter()
            .filter(|c| c.confirmada)
            .map(|c| c.texto.as_str())
            .collect();
        self.nova = LinhaFmea {
            posto: d.posto.clone(),
            modo: d.titulo.clone(),
            causa: causa.join("; "),
            ..LinhaFmea::default()
        };
    }

    /// Importa as linhas da FMEA de um estudo das Ferramentas para o posto do formulário.
    /// Uma linha com o mesmo posto, modo e causa de uma que já existe fica de fora. Devolve
    /// quantas entraram.
    pub fn importar(&mut self, s: &mut Sessao, estudo: &str, aplicacao: &str) -> usize {
        let Some(u) = s.unidade.as_mut() else {
            return 0;
        };
        let Some(t) = u
            .estado()
            .lista::<Estudo>(ESTUDOS)
            .into_iter()
            .find(|e| e.id == estudo)
            .and_then(|e| e.aplicacoes.into_iter().find(|a| a.id == aplicacao))
            .map(|a| a.tabela)
        else {
            return 0;
        };
        let existentes: Vec<LinhaFmea> = u.estado().lista(COLECAO);
        let chave = |f: &LinhaFmea| {
            (
                f.posto.clone(),
                f.modo.trim().to_lowercase(),
                f.causa.trim().to_lowercase(),
            )
        };
        let mut vistas: Vec<_> = existentes.iter().map(chave).collect();
        let mut n = 0;
        let mut erro = None;
        for f in da_tabela(&t, &self.nova.posto) {
            if vistas.contains(&chave(&f)) {
                continue;
            }
            match u.gravar(COLECAO, "", &f) {
                Ok(_) => {
                    vistas.push(chave(&f));
                    n += 1;
                }
                Err(e) => {
                    erro = Some(e);
                    break;
                }
            }
        }
        match erro {
            Some(e) => s.falhar(e.to_string()),
            None => s.avisar(fx("pfmea-importadas", &[("n", vx(&n))])),
        }
        n
    }

    /// Remove da unidade a linha do formulário.
    pub fn remover(&mut self, s: &mut Sessao) {
        let l = std::mem::take(&mut self.nova);
        self.nova.posto = l.posto;
        if let Some(u) = s.unidade.as_mut() {
            let r = u.remover(COLECAO, &l.id);
            s.resultado(r, tx("pfmea-removida"));
        }
    }

    /// Começa um modo de falha para a linha do plano: o posto, a característica e o
    /// controle já preenchidos.
    pub fn novo_para(&mut self, l: &LinhaControle) {
        self.nova = LinhaFmea {
            posto: l.posto.clone(),
            caracteristica: l.caracteristica.clone(),
            deteccao: l.metodo.clone(),
            controles: vec![l.id.clone()],
            ..LinhaFmea::default()
        };
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        // Sem unidade o app volta ao Início (`App::telas`).
        if s.unidade.is_none() {
            return;
        }
        crate::comum::cabecalho(ui, tx("pfmea-titulo"), tx("pfmea-explicacao"), None);
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let todas = da_unidade(s);
        let plano = plano(s);
        let (n, altas, faltas) = contagem(&todas, &plano);
        if n > 0 || !plano.is_empty() {
            indicadores(ui, n, altas, faltas);
            ui.add_space(6.0);
        }
        let ja = todas.is_empty() || self.nova != LinhaFmea::default();
        if crate::comum::formulario_aberto(ui, "pfmea", tx("pfmea-novo_modo_de_falha"), ja) {
            self.formulario(ui, s, &postos, &plano);
        }
        ui.add_space(8.0);

        let lac = lacunas(&todas, &plano);
        if !lac.is_empty() {
            self.cobertura(ui, &lac, &postos);
            ui.add_space(8.0);
        }
        let pendentes = a_revisar(&todas, &oitos(s));
        if self.revisando.is_some() || !pendentes.is_empty() {
            self.revisoes(ui, &pendentes, &postos);
            ui.add_space(8.0);
        }
        let fmeas: Vec<(String, String, String)> = s
            .unidade
            .as_ref()
            .map(|u| fmeas_dos_estudos(&u.estado().lista::<Estudo>(ESTUDOS)))
            .unwrap_or_default();
        let mut importar = None;
        let mut pedir_exportar = false;
        ui.horizontal(|ui| {
            if !fmeas.is_empty() {
                egui::ComboBox::from_id_salt("pfmea_importar")
                    .selected_text(tx("pfmea-importar"))
                    .show_ui(ui, |ui| {
                        for (e, a, nome) in &fmeas {
                            if ui.selectable_label(false, nome).clicked() {
                                importar = Some((e.clone(), a.clone()));
                            }
                        }
                    })
                    .response
                    .on_hover_text(tx("pfmea-importar_dica"));
            }
            if !todas.is_empty()
                && ui
                    .button(tx("pfmea-exportar"))
                    .on_hover_text(tx("pfmea-exportar_dica"))
                    .clicked()
            {
                pedir_exportar = true;
            }
        });
        if let Some((e, a)) = importar {
            self.importar(s, &e, &a);
        }
        if pedir_exportar {
            exportar(s);
        }
        if todas.is_empty() {
            crate::comum::primeiro_passo(ui, tx("pfmea-primeiro_passo"));
            return;
        }
        ui.horizontal(|ui| {
            ui.label(tx("pfmea-posto"));
            let nome = if self.posto.is_empty() {
                tx("pfmea-todos").to_string()
            } else {
                nome_do_posto(&postos, &self.posto)
            };
            egui::ComboBox::from_id_salt("pfmea_filtro")
                .selected_text(nome)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.posto, String::new(), tx("pfmea-todos"));
                    for p in &postos {
                        ui.selectable_value(&mut self.posto, p.id.clone(), &p.nome);
                    }
                });
        });
        let v: Vec<&LinhaFmea> = todas
            .iter()
            .filter(|f| self.posto.is_empty() || f.posto == self.posto)
            .collect();
        let mut editar = None;
        let mut revisada = None;
        let revisando = self.revisando.is_some();
        egui::Grid::new("pfmea")
            .striped(true)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    "",
                    tx("pfmea-posto"),
                    tx("pfmea-etapa"),
                    tx("pfmea-modo"),
                    tx("pfmea-efeito"),
                    tx("pfmea-causa"),
                    tx("pfmea-s"),
                    tx("pfmea-o"),
                    tx("pfmea-d"),
                    tx("pfmea-ap"),
                    tx("pfmea-npr"),
                    tx("pfmea-controles"),
                    tx("pfmea-acao"),
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for f in &v {
                    ui.horizontal(|ui| {
                        if ui.small_button(tx("pfmea-editar")).clicked() {
                            editar = Some((*f).clone());
                        }
                        if revisando
                            && ui
                                .small_button(tx("pfmea-revisada"))
                                .on_hover_text(tx("pfmea-revisada_dica"))
                                .clicked()
                        {
                            revisada = Some((*f).clone());
                        }
                    });
                    ui.label(if f.posto.is_empty() {
                        String::new()
                    } else {
                        nome_do_posto(&postos, &f.posto)
                    });
                    ui.label(&f.etapa);
                    ui.label(if f.caracteristica.is_empty() {
                        f.modo.clone()
                    } else {
                        format!("{} ({})", f.modo, f.caracteristica)
                    });
                    ui.label(&f.efeito);
                    ui.label(&f.causa);
                    for x in [f.s, f.o, f.d] {
                        ui.label(nota(x).map_or("–".into(), |x| x.to_string()));
                    }
                    ap_ui(ui, f.ap());
                    ui.label(f.npr().map_or("–".into(), |x| x.to_string()));
                    let nomes: Vec<String> = f
                        .controles
                        .iter()
                        .filter_map(|id| plano.iter().find(|l| &l.id == id))
                        .map(nome_da_linha)
                        .collect();
                    if nomes.is_empty() {
                        if f.pede_controle() {
                            ui.colored_label(AMBAR, tx("pfmea-sem_controle"));
                        } else {
                            ui.weak(if f.deteccao.is_empty() {
                                "–"
                            } else {
                                f.deteccao.as_str()
                            });
                        }
                    } else {
                        ui.label(nomes.join(", "));
                    }
                    ui.label(if f.acao.is_empty() {
                        String::new()
                    } else if f.prazo.is_empty() {
                        f.acao.clone()
                    } else {
                        format!("{} ({})", f.acao, crate::datas::dt(&f.prazo))
                    });
                    ui.end_row();
                }
            });
        if let Some(f) = editar {
            self.nova = f;
        }
        if let Some(f) = revisada {
            self.revisada_sem_mudanca(s, &f);
        }
    }

    fn revisoes(&mut self, ui: &mut egui::Ui, pendentes: &[OitoD], postos: &[Posto]) {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            if let Some(d) = &self.revisando {
                ui.label(
                    egui::RichText::new(fx("pfmea-revisando", &[("t", vx(&d.titulo))])).strong(),
                );
                ui.weak(tx("pfmea-revisando_dica"));
                let mut parar = false;
                ui.horizontal(|ui| {
                    if ui
                        .button(tx("pfmea-novo_pelo_8d"))
                        .on_hover_text(tx("pfmea-novo_pelo_8d_dica"))
                        .clicked()
                    {
                        self.novo_pelo_8d();
                    }
                    if ui.button(tx("pfmea-parar_revisao")).clicked() {
                        parar = true;
                    }
                });
                if parar {
                    self.revisando = None;
                }
                return;
            }
            ui.colored_label(AMBAR, egui::RichText::new(tx("pfmea-a_revisar")).strong());
            ui.weak(tx("pfmea-a_revisar_dica"));
            for d in pendentes {
                ui.horizontal(|ui| {
                    let onde = if d.posto.is_empty() {
                        String::new()
                    } else {
                        format!(" · {}", nome_do_posto(postos, &d.posto))
                    };
                    ui.colored_label(
                        AMBAR,
                        fx(
                            "pfmea-8d_encerrado",
                            &[
                                ("t", vx(&format!("{}{onde}", d.titulo))),
                                ("d", vx(&crate::datas::dt(&d.encerrado_em))),
                            ],
                        ),
                    );
                    if ui.small_button(tx("pfmea-revisar")).clicked() {
                        self.revisar(d);
                    }
                });
            }
        });
    }

    fn cobertura(&mut self, ui: &mut egui::Ui, lac: &[Lacuna], postos: &[Posto]) {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.colored_label(AMBAR, egui::RichText::new(tx("pfmea-cobertura")).strong());
            ui.weak(tx("pfmea-cobertura_dica"));
            for l in lac {
                ui.horizontal(|ui| match l {
                    Lacuna::PlanoSemModo(c) => {
                        let onde = if c.posto.is_empty() {
                            String::new()
                        } else {
                            format!(" · {}", nome_do_posto(postos, &c.posto))
                        };
                        ui.colored_label(
                            AMBAR,
                            fx(
                                "pfmea-linha_sem_modo",
                                &[("l", vx(&format!("{}{onde}", nome_da_linha(c))))],
                            ),
                        );
                        if ui
                            .small_button(tx("pfmea-novo_modo"))
                            .on_hover_text(tx("pfmea-novo_modo_dica"))
                            .clicked()
                        {
                            self.novo_para(c);
                        }
                    }
                    Lacuna::ModoSemControle(f) => {
                        ui.colored_label(
                            AMBAR,
                            fx(
                                "pfmea-modo_sem_controle",
                                &[("m", vx(&f.modo)), ("s", vx(&f.s))],
                            ),
                        );
                        if ui.small_button(tx("pfmea-editar")).clicked() {
                            self.nova = f.clone();
                        }
                    }
                });
            }
        });
    }

    fn formulario(
        &mut self,
        ui: &mut egui::Ui,
        s: &mut Sessao,
        postos: &[Posto],
        plano: &[LinhaControle],
    ) {
        let editando = !self.nova.id.is_empty();
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(if editando {
                tx("pfmea-editar_modo")
            } else {
                tx("pfmea-novo_modo_de_falha")
            });
            let f = &mut self.nova;
            egui::Grid::new("pfmea_formulario")
                .num_columns(4)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    ui.label(tx("pfmea-posto"));
                    let nome = if f.posto.is_empty() {
                        tx("pfmea-nenhum").to_string()
                    } else {
                        nome_do_posto(postos, &f.posto)
                    };
                    egui::ComboBox::from_id_salt("pfmea_posto")
                        .width(232.0)
                        .selected_text(nome)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut f.posto, String::new(), tx("pfmea-nenhum"));
                            for p in postos {
                                ui.selectable_value(&mut f.posto, p.id.clone(), &p.nome);
                            }
                        });
                    let rotulo = ui.label(tx("pfmea-etapa"));
                    texto(ui, &mut f.etapa, tx("pfmea-etapa_dica")).labelled_by(rotulo.id);
                    ui.end_row();

                    let rotulo = ui.label(tx("pfmea-caracteristica"));
                    texto(ui, &mut f.caracteristica, "").labelled_by(rotulo.id);
                    let rotulo = ui.label(tx("pfmea-modo"));
                    texto(ui, &mut f.modo, tx("pfmea-modo_dica")).labelled_by(rotulo.id);
                    ui.end_row();

                    let rotulo = ui.label(tx("pfmea-efeito"));
                    texto(ui, &mut f.efeito, tx("pfmea-efeito_dica")).labelled_by(rotulo.id);
                    let rotulo = ui.label(tx("pfmea-severidade"));
                    nota_ui(ui, &mut f.s, tx("pfmea-severidade_dica")).labelled_by(rotulo.id);
                    ui.end_row();

                    let rotulo = ui.label(tx("pfmea-causa"));
                    texto(ui, &mut f.causa, "").labelled_by(rotulo.id);
                    let rotulo = ui.label(tx("pfmea-ocorrencia"));
                    nota_ui(ui, &mut f.o, tx("pfmea-ocorrencia_dica")).labelled_by(rotulo.id);
                    ui.end_row();

                    let rotulo = ui.label(tx("pfmea-prevencao"));
                    texto(ui, &mut f.prevencao, tx("pfmea-prevencao_dica")).labelled_by(rotulo.id);
                    let rotulo = ui.label(tx("pfmea-deteccao"));
                    nota_ui(ui, &mut f.d, tx("pfmea-deteccao_dica")).labelled_by(rotulo.id);
                    ui.end_row();

                    let rotulo = ui.label(tx("pfmea-controle_de_deteccao"));
                    texto(ui, &mut f.deteccao, tx("pfmea-controle_de_deteccao_dica"))
                        .labelled_by(rotulo.id);
                    ui.label(tx("pfmea-ap"));
                    ui.horizontal(|ui| {
                        ap_ui(ui, f.ap());
                        if let Some(n) = f.npr() {
                            ui.weak(fx("pfmea-npr_de", &[("n", vx(&n))]));
                        }
                    });
                    ui.end_row();

                    let rotulo = ui.label(tx("pfmea-acao"));
                    texto(ui, &mut f.acao, "").labelled_by(rotulo.id);
                    let rotulo = ui.label(tx("pfmea-responsavel"));
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut f.responsavel).desired_width(110.0))
                            .labelled_by(rotulo.id);
                        let rotulo = ui.label(tx("pfmea-prazo"));
                        crate::datas::campo_data(ui, &mut f.prazo, None, 100.0)
                            .labelled_by(rotulo.id);
                    });
                    ui.end_row();
                });

            // As linhas do plano de controle do posto (ou de todos, sem posto).
            let do_posto: Vec<&LinhaControle> = plano
                .iter()
                .filter(|l| f.posto.is_empty() || l.posto == f.posto || f.controles.contains(&l.id))
                .collect();
            ui.horizontal_wrapped(|ui| {
                ui.label(tx("pfmea-controles_do_plano"))
                    .on_hover_text(tx("pfmea-controles_do_plano_dica"));
                if do_posto.is_empty() {
                    ui.weak(tx("pfmea-sem_linhas_no_plano"));
                }
                for l in do_posto {
                    let mut marcado = f.controles.contains(&l.id);
                    if ui.checkbox(&mut marcado, nome_da_linha(l)).changed() {
                        if marcado {
                            f.controles.push(l.id.clone());
                        } else {
                            f.controles.retain(|x| x != &l.id);
                        }
                    }
                }
            });
            if f.pede_controle() && f.controles.is_empty() {
                ui.colored_label(AMBAR, tx("pfmea-pede_controle"));
            }

            ui.horizontal(|ui| {
                let botao = if editando {
                    tx("pfmea-gravar")
                } else {
                    tx("pfmea-incluir")
                };
                if ui
                    .add_enabled(!self.nova.modo.trim().is_empty(), egui::Button::new(botao))
                    .clicked()
                {
                    self.gravar(s);
                }
                if (editando || !self.nova.modo.is_empty())
                    && ui.button(tx("pfmea-cancelar")).clicked()
                {
                    self.nova = LinhaFmea {
                        posto: self.nova.posto.clone(),
                        ..LinhaFmea::default()
                    };
                }
                if editando
                    && utsim_ui_tema::campos::botao_confirmado(
                        ui,
                        tx("pfmea-remover"),
                        ("pfmea", &self.nova.id),
                    )
                {
                    self.remover(s);
                }
            });
        });
    }
}

fn texto(ui: &mut egui::Ui, t: &mut String, dica: &str) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(t)
            .hint_text(dica)
            .desired_width(240.0),
    )
}

fn nota_ui(ui: &mut egui::Ui, n: &mut u8, dica: &str) -> egui::Response {
    ui.add(
        egui::DragValue::new(n)
            .range(0..=10)
            .custom_formatter(|v, _| {
                if v < 1.0 {
                    "–".into()
                } else {
                    format!("{v:.0}")
                }
            }),
    )
    .on_hover_text(dica)
}

fn ap_ui(ui: &mut egui::Ui, a: Option<Ap>) {
    let t = nome_ap(a);
    match a {
        Some(Ap::High) => {
            ui.label(egui::RichText::new(t).color(VERMELHO).strong());
        }
        Some(Ap::Medium) => {
            ui.colored_label(AMBAR, t);
        }
        Some(Ap::Low) => {
            ui.label(t);
        }
        None => {
            ui.weak(t);
        }
    }
}

fn indicadores(ui: &mut egui::Ui, n: usize, altas: usize, faltas: usize) {
    ui.horizontal(|ui| {
        for (rotulo, valor, alerta) in [
            (tx("pfmea-modos_de_falha"), n, false),
            (tx("pfmea-ap_alta_n"), altas, altas > 0),
            (tx("pfmea-lacunas"), faltas, faltas > 0),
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
}
