//! Os instrumentos de medição: o cadastro com a calibração (a última e o intervalo) e a
//! validade do MSA, ligada aos estudos de MSA das Ferramentas pelo instrumento que cada
//! estudo diz. A tela mostra, por instrumento, o vencimento da calibração e o do MSA, com o
//! resultado do último estudo; o vencido sai em âmbar e acende o cartão do painel.

use eframe::egui;
use serde::{Deserialize, Serialize};
use utsim_estudo::calculo::calcular;
use utsim_estudo::{ESTUDOS, Estudo, Ferramenta};
use utsim_ferramentas::relatorios::Tone;
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};

use crate::comum::{AMBAR, VERMELHO};
use crate::nc::dias_de_data;
use crate::texto::{fx, tx, vx};

/// Coleção dos instrumentos na unidade.
pub const COLECAO: &str = "instrumentos";

/// Dias até vencer, quando o aviso começa.
pub const AVISO_DIAS: i64 = 30;

fn ano() -> u32 {
    365
}

/// Um instrumento de medição.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Instrumento {
    #[serde(default)]
    pub id: String,
    /// O código (ou nome) que os estudos de MSA usam.
    pub codigo: String,
    #[serde(default)]
    pub descricao: String,
    /// O posto onde fica (id na unidade), se houver.
    #[serde(default)]
    pub posto: String,
    /// A última calibração (`AAAA-MM-DD`).
    #[serde(default)]
    pub calibrado_em: String,
    /// De quantos em quantos dias calibrar.
    #[serde(default = "ano")]
    pub intervalo_calibracao: u32,
    /// Por quantos dias um estudo de MSA vale.
    #[serde(default = "ano")]
    pub validade_msa: u32,
}

impl Default for Instrumento {
    fn default() -> Self {
        Instrumento {
            id: String::new(),
            codigo: String::new(),
            descricao: String::new(),
            posto: String::new(),
            calibrado_em: String::new(),
            intervalo_calibracao: ano(),
            validade_msa: ano(),
        }
    }
}

/// Um estudo de MSA de um instrumento.
#[derive(Clone, Debug, PartialEq)]
pub struct Msa {
    /// O id do estudo nas Ferramentas.
    pub estudo: String,
    /// O id da aplicação de MSA no estudo.
    pub aplicacao: String,
    pub titulo: String,
    pub ferramenta: Ferramenta,
    pub instrumento: String,
    /// `AAAA-MM-DD`.
    pub data: String,
    /// O veredito do estudo: `Ok` aprovado, `Warn` condicional, `Danger` reprovado.
    pub veredito: Option<Tone>,
}

/// O código como chave: sem espaços nas pontas e sem diferença de maiúsculas.
fn chave(codigo: &str) -> String {
    codigo.trim().to_lowercase()
}

/// Os estudos de MSA que dizem o instrumento, de todos os estudos da unidade.
pub fn msas_dos_estudos(estudos: &[Estudo]) -> Vec<Msa> {
    let mut v = Vec::new();
    for e in estudos {
        for a in e.aplicacoes.iter().filter(|a| a.ferramenta.e_msa()) {
            let p = &a.parametros;
            if p.instrumento.trim().is_empty() {
                continue;
            }
            v.push(Msa {
                estudo: e.id.clone(),
                aplicacao: a.id.clone(),
                titulo: if a.titulo.trim().is_empty() {
                    e.titulo.clone()
                } else {
                    format!("{}: {}", e.titulo, a.titulo)
                },
                ferramenta: a.ferramenta,
                instrumento: p.instrumento.trim().to_string(),
                data: p.data_msa.trim().to_string(),
                veredito: calcular(a, &e.assunto.problema).veredito(),
            });
        }
    }
    v
}

/// A data `dias` depois de `data` (vazia quando a data não é válida).
pub fn somar_dias(data: &str, dias: u32) -> String {
    dias_de_data(data.trim())
        .map(|d| util::data_de_dias(d + i64::from(dias)))
        .unwrap_or_default()
}

/// Quanto falta para um vencimento.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prazo {
    Vencido(i64),
    VenceHoje,
    Vence(i64),
    SemData,
}

impl Prazo {
    pub fn de(vencimento: &str, hoje: &str) -> Prazo {
        match (dias_de_data(vencimento.trim()), dias_de_data(hoje)) {
            (Some(v), Some(h)) if v < h => Prazo::Vencido(h - v),
            (Some(v), Some(h)) if v == h => Prazo::VenceHoje,
            (Some(v), Some(h)) => Prazo::Vence(v - h),
            _ => Prazo::SemData,
        }
    }

    pub fn vencido(self) -> bool {
        matches!(self, Prazo::Vencido(_))
    }

    /// Vence hoje ou nos próximos [`AVISO_DIAS`] dias.
    pub fn a_vencer(self) -> bool {
        matches!(self, Prazo::VenceHoje) || matches!(self, Prazo::Vence(n) if n <= AVISO_DIAS)
    }

    pub fn texto(self) -> String {
        match self {
            Prazo::Vencido(n) => fx("instrumentos-vencido_ha", &[("n", vx(&n))]),
            Prazo::VenceHoje => tx("instrumentos-vence_hoje").into(),
            Prazo::Vence(n) => fx("instrumentos-vence_em", &[("n", vx(&n))]),
            Prazo::SemData => tx("instrumentos-sem_data").into(),
        }
    }
}

/// Um instrumento na tela: o cadastro (se houver) e o último estudo de MSA dele.
#[derive(Clone, Debug, PartialEq)]
pub struct Linha {
    pub instrumento: Instrumento,
    /// Está no cadastro (senão, só apareceu num estudo de MSA).
    pub cadastrado: bool,
    pub ultimo_msa: Option<Msa>,
    /// Próxima calibração (`AAAA-MM-DD`, vazia sem calibração registrada).
    pub calibrar_ate: String,
    /// Até quando o último MSA vale (vazia sem MSA com data).
    pub msa_ate: String,
}

impl Linha {
    pub fn calibracao(&self, hoje: &str) -> Prazo {
        Prazo::de(&self.calibrar_ate, hoje)
    }

    pub fn msa(&self, hoje: &str) -> Prazo {
        Prazo::de(&self.msa_ate, hoje)
    }

    /// O último MSA reprovou o instrumento.
    pub fn reprovado(&self) -> bool {
        self.ultimo_msa
            .as_ref()
            .is_some_and(|m| m.veredito == Some(Tone::Danger))
    }

    /// Pede ação: calibração ou MSA vencido, ou o MSA reprovado.
    pub fn alerta(&self, hoje: &str) -> bool {
        self.calibracao(hoje).vencido() || self.msa(hoje).vencido() || self.reprovado()
    }

    /// Vence nos próximos dias (sem estar vencido).
    pub fn a_vencer(&self, hoje: &str) -> bool {
        !self.alerta(hoje) && (self.calibracao(hoje).a_vencer() || self.msa(hoje).a_vencer())
    }
}

/// Os instrumentos do cadastro e os que só aparecem nos estudos de MSA, pelo código, com o
/// último MSA de cada um (o de data mais recente).
pub fn linhas(cadastro: &[Instrumento], msas: &[Msa]) -> Vec<Linha> {
    let mut v: Vec<Linha> = cadastro
        .iter()
        .map(|i| Linha {
            instrumento: i.clone(),
            cadastrado: true,
            ultimo_msa: None,
            calibrar_ate: String::new(),
            msa_ate: String::new(),
        })
        .collect();
    for m in msas {
        if !v
            .iter()
            .any(|l| chave(&l.instrumento.codigo) == chave(&m.instrumento))
        {
            v.push(Linha {
                instrumento: Instrumento {
                    codigo: m.instrumento.clone(),
                    ..Instrumento::default()
                },
                cadastrado: false,
                ultimo_msa: None,
                calibrar_ate: String::new(),
                msa_ate: String::new(),
            });
        }
    }
    for l in &mut v {
        let k = chave(&l.instrumento.codigo);
        l.ultimo_msa = msas
            .iter()
            .filter(|m| chave(&m.instrumento) == k)
            .max_by(|a, b| a.data.cmp(&b.data))
            .cloned();
        l.calibrar_ate = somar_dias(
            &l.instrumento.calibrado_em,
            l.instrumento.intervalo_calibracao,
        );
        l.msa_ate = l
            .ultimo_msa
            .as_ref()
            .map(|m| somar_dias(&m.data, l.instrumento.validade_msa))
            .unwrap_or_default();
    }
    v.sort_by_key(|l| chave(&l.instrumento.codigo));
    v
}

/// As linhas da unidade.
pub fn da_unidade(s: &Sessao) -> Vec<Linha> {
    let Some(u) = s.unidade.as_ref() else {
        return Vec::new();
    };
    let e = u.estado();
    let cadastro: Vec<Instrumento> = e.lista(COLECAO);
    let estudos: Vec<Estudo> = e.lista(ESTUDOS);
    linhas(&cadastro, &msas_dos_estudos(&estudos))
}

/// Quantos pedem ação e quantos vencem nos próximos dias.
pub fn contagem(v: &[Linha], hoje: &str) -> (usize, usize) {
    (
        v.iter().filter(|l| l.alerta(hoje)).count(),
        v.iter().filter(|l| l.a_vencer(hoje)).count(),
    )
}

fn nome_veredito(t: Option<Tone>) -> &'static str {
    match t {
        Some(Tone::Ok) => tx("instrumentos-aprovado"),
        Some(Tone::Warn) => tx("instrumentos-condicional"),
        Some(Tone::Danger) => tx("instrumentos-reprovado"),
        _ => tx("instrumentos-sem_veredito"),
    }
}

fn nome_do_posto(postos: &[Posto], id: &str) -> String {
    postos
        .iter()
        .find(|p| p.id == id)
        .map_or_else(|| id.to_string(), |p| p.nome.clone())
}

/// O que a tela pede ao app.
#[derive(Clone, Debug, PartialEq)]
pub enum Ir {
    /// Abrir o estudo de MSA nas Ferramentas, na aplicação do MSA.
    Estudo { estudo: String, aplicacao: String },
}

#[derive(Default)]
pub struct TelaInstrumentos {
    /// O instrumento no formulário (id vazio: novo).
    pub novo: Instrumento,
}

impl TelaInstrumentos {
    /// Grava o instrumento do formulário. Devolve se gravou.
    pub fn gravar(&mut self, s: &mut Sessao) -> bool {
        let codigo = self.novo.codigo.trim().to_string();
        if codigo.is_empty() {
            s.falhar(tx("instrumentos-informe_o_codigo"));
            return false;
        }
        let ja = da_unidade(s).into_iter().any(|l| {
            l.cadastrado
                && chave(&l.instrumento.codigo) == chave(&codigo)
                && l.instrumento.id != self.novo.id
        });
        if ja {
            s.falhar(fx("instrumentos-codigo_repetido", &[("c", vx(&codigo))]));
            return false;
        }
        self.novo.codigo = codigo;
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let i = self.novo.clone();
        let r = u.gravar(COLECAO, &i.id, &i).map(|_| ());
        let ok = r.is_ok();
        s.resultado(r, tx("instrumentos-gravado"));
        if ok {
            self.novo = Instrumento::default();
        }
        ok
    }

    /// Remove da unidade o instrumento do formulário.
    pub fn remover(&mut self, s: &mut Sessao) {
        let id = std::mem::take(&mut self.novo).id;
        if let Some(u) = s.unidade.as_mut() {
            let r = u.remover(COLECAO, &id);
            s.resultado(r, tx("instrumentos-removido"));
        }
    }

    /// Registra a calibração de hoje no instrumento cadastrado.
    pub fn calibrado_hoje(s: &mut Sessao, i: &Instrumento) -> bool {
        let mut i = i.clone();
        i.calibrado_em = util::hoje();
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let r = u.gravar(COLECAO, &i.id, &i).map(|_| ());
        let ok = r.is_ok();
        s.resultado(r, tx("instrumentos-calibracao_registrada"));
        ok
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) -> Option<Ir> {
        // Sem unidade o app volta ao Início (`App::telas`).
        s.unidade.as_ref()?;
        crate::comum::cabecalho(
            ui,
            tx("instrumentos-titulo"),
            tx("instrumentos-explicacao"),
            None,
        );
        let hoje = util::hoje();
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let v = da_unidade(s);
        if !v.is_empty() {
            indicadores(ui, &v, &hoje);
            ui.add_space(6.0);
        }
        self.formulario(ui, s, &postos);
        ui.add_space(8.0);
        if v.is_empty() {
            crate::comum::primeiro_passo(ui, tx("instrumentos-primeiro_passo"));
            return None;
        }
        let mut ir = None;
        let mut editar = None;
        let mut calibrar = None;
        egui::Grid::new("instrumentos")
            .striped(true)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    tx("instrumentos-codigo"),
                    tx("instrumentos-descricao"),
                    tx("instrumentos-posto"),
                    tx("instrumentos-calibrado_em"),
                    tx("instrumentos-proxima_calibracao"),
                    tx("instrumentos-ultimo_msa"),
                    tx("instrumentos-resultado"),
                    tx("instrumentos-msa_vale_ate"),
                    "",
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for (k, l) in v.iter().enumerate() {
                    let i = &l.instrumento;
                    ui.label(&i.codigo);
                    if l.cadastrado {
                        ui.label(&i.descricao);
                    } else {
                        ui.colored_label(AMBAR, tx("instrumentos-nao_cadastrado"));
                    }
                    ui.label(if i.posto.is_empty() {
                        String::new()
                    } else {
                        nome_do_posto(&postos, &i.posto)
                    });
                    ui.label(if i.calibrado_em.is_empty() {
                        "–"
                    } else {
                        i.calibrado_em.as_str()
                    });
                    prazo_ui(ui, &l.calibrar_ate, l.calibracao(&hoje));
                    match &l.ultimo_msa {
                        Some(m) => {
                            ui.label(if m.data.is_empty() {
                                "–"
                            } else {
                                m.data.as_str()
                            })
                            .on_hover_text(format!(
                                "{}\n{}",
                                m.titulo,
                                m.ferramenta.nome()
                            ));
                            let n = nome_veredito(m.veredito);
                            match m.veredito {
                                Some(Tone::Danger) => {
                                    ui.colored_label(VERMELHO, n);
                                }
                                Some(Tone::Warn) => {
                                    ui.colored_label(AMBAR, n);
                                }
                                _ => {
                                    ui.label(n);
                                }
                            }
                        }
                        None => {
                            ui.colored_label(AMBAR, tx("instrumentos-sem_msa"));
                            ui.label("");
                        }
                    }
                    if l.ultimo_msa.is_some() {
                        prazo_ui(ui, &l.msa_ate, l.msa(&hoje));
                    } else {
                        ui.label("");
                    }
                    ui.horizontal(|ui| {
                        if l.cadastrado {
                            if ui.small_button(tx("instrumentos-editar")).clicked() {
                                editar = Some(k);
                            }
                            if ui
                                .small_button(tx("instrumentos-calibrado_hoje"))
                                .on_hover_text(tx("instrumentos-calibrado_hoje_dica"))
                                .clicked()
                            {
                                calibrar = Some(k);
                            }
                        } else if ui
                            .small_button(tx("instrumentos-cadastrar"))
                            .on_hover_text(tx("instrumentos-cadastrar_dica"))
                            .clicked()
                        {
                            editar = Some(k);
                        }
                        if let Some(m) = &l.ultimo_msa
                            && ui
                                .small_button(tx("instrumentos-abrir_msa"))
                                .on_hover_text(tx("instrumentos-abrir_msa_dica"))
                                .clicked()
                        {
                            ir = Some(Ir::Estudo {
                                estudo: m.estudo.clone(),
                                aplicacao: m.aplicacao.clone(),
                            });
                        }
                    });
                    ui.end_row();
                }
            });
        if let Some(k) = editar {
            self.novo = v[k].instrumento.clone();
        }
        if let Some(k) = calibrar {
            Self::calibrado_hoje(s, &v[k].instrumento);
        }
        ir
    }

    fn formulario(&mut self, ui: &mut egui::Ui, s: &mut Sessao, postos: &[Posto]) {
        let editando = !self.novo.id.is_empty();
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(if editando {
                tx("instrumentos-editar_instrumento")
            } else {
                tx("instrumentos-novo_instrumento")
            });
            egui::Grid::new("instrumento_formulario")
                .num_columns(4)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    ui.label(tx("instrumentos-codigo"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.novo.codigo)
                            .hint_text(tx("instrumentos-codigo_dica"))
                            .desired_width(140.0),
                    );
                    ui.label(tx("instrumentos-descricao"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.novo.descricao).desired_width(240.0),
                    );
                    ui.end_row();

                    ui.label(tx("instrumentos-posto"));
                    let nome = if self.novo.posto.is_empty() {
                        tx("instrumentos-nenhum").to_string()
                    } else {
                        nome_do_posto(postos, &self.novo.posto)
                    };
                    egui::ComboBox::from_id_salt("instrumento_posto")
                        .selected_text(nome)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.novo.posto,
                                String::new(),
                                tx("instrumentos-nenhum"),
                            );
                            for p in postos {
                                ui.selectable_value(&mut self.novo.posto, p.id.clone(), &p.nome);
                            }
                        });
                    ui.label(tx("instrumentos-calibrado_em"));
                    util::campo_data_com_dica(
                        ui,
                        &mut self.novo.calibrado_em,
                        None,
                        110.0,
                        tx("instrumentos-data_dica"),
                    );
                    ui.end_row();

                    ui.label(tx("instrumentos-calibrar_a_cada"));
                    ui.add(
                        egui::DragValue::new(&mut self.novo.intervalo_calibracao)
                            .range(1..=3650)
                            .suffix(format!(" {}", tx("instrumentos-dias"))),
                    );
                    ui.label(tx("instrumentos-msa_vale_por"));
                    ui.add(
                        egui::DragValue::new(&mut self.novo.validade_msa)
                            .range(1..=3650)
                            .suffix(format!(" {}", tx("instrumentos-dias"))),
                    )
                    .on_hover_text(tx("instrumentos-msa_vale_por_dica"));
                    ui.end_row();
                });
            ui.horizontal(|ui| {
                let botao = if editando {
                    tx("instrumentos-gravar")
                } else {
                    tx("instrumentos-cadastrar")
                };
                if ui
                    .add_enabled(
                        !self.novo.codigo.trim().is_empty(),
                        egui::Button::new(botao),
                    )
                    .clicked()
                {
                    self.gravar(s);
                }
                if (editando || !self.novo.codigo.is_empty())
                    && ui.button(tx("instrumentos-cancelar")).clicked()
                {
                    self.novo = Instrumento::default();
                }
                if editando
                    && utsim_ui_tema::campos::botao_confirmado(
                        ui,
                        tx("instrumentos-remover"),
                        ("instrumento", &self.novo.id),
                    )
                {
                    self.remover(s);
                }
            });
        });
    }
}

fn prazo_ui(ui: &mut egui::Ui, data: &str, p: Prazo) {
    let t = if data.is_empty() {
        p.texto()
    } else {
        format!("{data} ({})", p.texto())
    };
    if p.vencido() {
        ui.label(egui::RichText::new(t).color(AMBAR).strong());
    } else if p.a_vencer() || p == Prazo::SemData {
        ui.colored_label(AMBAR, t);
    } else {
        ui.label(t);
    }
}

fn indicadores(ui: &mut egui::Ui, v: &[Linha], hoje: &str) {
    let calib = v
        .iter()
        .filter(|l| l.cadastrado && l.calibracao(hoje).vencido())
        .count();
    let msa = v
        .iter()
        .filter(|l| l.msa(hoje).vencido() || l.reprovado())
        .count();
    let (_, a_vencer) = contagem(v, hoje);
    ui.horizontal(|ui| {
        for (rotulo, valor, alerta) in [
            (tx("instrumentos-instrumentos"), v.len(), false),
            (tx("instrumentos-calibracao_vencida"), calib, calib > 0),
            (tx("instrumentos-msa_vencido_ou_reprovado"), msa, msa > 0),
            (tx("instrumentos-vencem_em_30_dias"), a_vencer, false),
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
