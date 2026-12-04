//! A PFMEA da unidade, ligada ao plano de controle: por posto, os modos de falha do processo
//! com o efeito, a causa, os controles de prevenção e de detecção, a severidade (S), a
//! ocorrência (O) e a detecção (D), a prioridade de ação (AP, pela tabela da família) e o NPR
//! (S × O × D). Cada modo aponta as linhas do plano de controle que fazem a detecção dele.
//! A cobertura mostra, em âmbar, a linha do plano sem modo de falha e o modo de severidade
//! alta (ou AP alta) sem controle no plano.

use eframe::egui;
use serde::{Deserialize, Serialize};
use utsim_ferramentas::ap::{self, Ap};
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};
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
}

impl TelaPfmea {
    /// Grava a linha do formulário. Devolve se gravou.
    pub fn gravar(&mut self, s: &mut Sessao) -> bool {
        self.nova.modo = self.nova.modo.trim().to_string();
        if self.nova.modo.is_empty() {
            s.falhar(tx("pfmea-informe_o_modo"));
            return false;
        }
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let l = self.nova.clone();
        let r = u.gravar(COLECAO, &l.id, &l).map(|_| ());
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
        self.formulario(ui, s, &postos, &plano);
        ui.add_space(8.0);

        let lac = lacunas(&todas, &plano);
        if !lac.is_empty() {
            self.cobertura(ui, &lac, &postos);
            ui.add_space(8.0);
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
        egui::Grid::new("pfmea")
            .striped(true)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                for c in [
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
                    "",
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for f in &v {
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
                        format!("{} ({})", f.acao, f.prazo)
                    });
                    if ui.small_button(tx("pfmea-editar")).clicked() {
                        editar = Some((*f).clone());
                    }
                    ui.end_row();
                }
            });
        if let Some(f) = editar {
            self.nova = f;
        }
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
                    ui.label(tx("pfmea-etapa"));
                    texto(ui, &mut f.etapa, tx("pfmea-etapa_dica"));
                    ui.end_row();

                    ui.label(tx("pfmea-caracteristica"));
                    texto(ui, &mut f.caracteristica, "");
                    ui.label(tx("pfmea-modo"));
                    texto(ui, &mut f.modo, tx("pfmea-modo_dica"));
                    ui.end_row();

                    ui.label(tx("pfmea-efeito"));
                    texto(ui, &mut f.efeito, tx("pfmea-efeito_dica"));
                    ui.label(tx("pfmea-severidade"));
                    nota_ui(ui, &mut f.s, tx("pfmea-severidade_dica"));
                    ui.end_row();

                    ui.label(tx("pfmea-causa"));
                    texto(ui, &mut f.causa, "");
                    ui.label(tx("pfmea-ocorrencia"));
                    nota_ui(ui, &mut f.o, tx("pfmea-ocorrencia_dica"));
                    ui.end_row();

                    ui.label(tx("pfmea-prevencao"));
                    texto(ui, &mut f.prevencao, tx("pfmea-prevencao_dica"));
                    ui.label(tx("pfmea-deteccao"));
                    nota_ui(ui, &mut f.d, tx("pfmea-deteccao_dica"));
                    ui.end_row();

                    ui.label(tx("pfmea-controle_de_deteccao"));
                    texto(ui, &mut f.deteccao, tx("pfmea-controle_de_deteccao_dica"));
                    ui.label(tx("pfmea-ap"));
                    ui.horizontal(|ui| {
                        ap_ui(ui, f.ap());
                        if let Some(n) = f.npr() {
                            ui.weak(fx("pfmea-npr_de", &[("n", vx(&n))]));
                        }
                    });
                    ui.end_row();

                    ui.label(tx("pfmea-acao"));
                    texto(ui, &mut f.acao, "");
                    ui.label(tx("pfmea-responsavel"));
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut f.responsavel).desired_width(110.0));
                        ui.label(tx("pfmea-prazo"));
                        util::campo_data(ui, &mut f.prazo, None, 100.0);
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

fn texto(ui: &mut egui::Ui, t: &mut String, dica: &str) {
    ui.add(
        egui::TextEdit::singleline(t)
            .hint_text(dica)
            .desired_width(240.0),
    );
}

fn nota_ui(ui: &mut egui::Ui, n: &mut u8, dica: &str) {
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
    .on_hover_text(dica);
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
