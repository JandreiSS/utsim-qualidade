//! A produção da unidade, apontada por posto e por dia (ou turno): as peças produzidas e,
//! delas, as refugadas e as retrabalhadas. Com ela as perdas viram taxa: o PPM interno
//! (peças com defeito por milhão produzido), o refugo e o retrabalho em % e o rendimento de
//! primeira passada (FPY). A tela mostra as taxas do período, por posto, e o painel compara
//! o período com o anterior.

use eframe::egui;
use serde::{Deserialize, Serialize};
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};

use crate::comum::AMBAR;
use crate::nc::{Periodo, dias_de_data, limites_do_periodo, texto_periodo};
use crate::painel::EstadoPainel;
use crate::texto::{fx, tx, vx};

/// Coleção dos apontamentos na unidade.
pub const COLECAO: &str = "producao";

/// Um apontamento: o que um posto produziu num dia (ou turno).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Apontamento {
    #[serde(default)]
    pub id: String,
    /// `AAAA-MM-DD`.
    pub data: String,
    /// O posto (id na unidade).
    #[serde(default)]
    pub posto: String,
    /// O turno, quando a unidade aponta por turno.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub turno: String,
    /// Todas as peças que saíram do posto, boas e ruins.
    pub produzidas: u32,
    /// Das produzidas, as refugadas.
    #[serde(default)]
    pub refugo: u32,
    /// Das produzidas, as retrabalhadas.
    #[serde(default)]
    pub retrabalho: u32,
}

/// A soma de apontamentos, com as taxas.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Taxas {
    pub produzidas: u32,
    pub refugo: u32,
    pub retrabalho: u32,
}

impl Taxas {
    fn fracao(&self, n: u32) -> Option<f64> {
        (self.produzidas > 0).then(|| f64::from(n) / f64::from(self.produzidas))
    }

    /// Peças com defeito (refugo e retrabalho) por milhão produzido.
    pub fn ppm(&self) -> Option<f64> {
        self.fracao(self.refugo + self.retrabalho).map(|f| f * 1e6)
    }

    /// O refugo em %.
    pub fn refugo_pct(&self) -> Option<f64> {
        self.fracao(self.refugo).map(|f| f * 100.0)
    }

    /// O retrabalho em %.
    pub fn retrabalho_pct(&self) -> Option<f64> {
        self.fracao(self.retrabalho).map(|f| f * 100.0)
    }

    /// O rendimento de primeira passada em %: as peças boas sem retrabalho.
    pub fn fpy(&self) -> Option<f64> {
        self.fracao(
            self.produzidas
                .saturating_sub(self.refugo + self.retrabalho),
        )
        .map(|f| f * 100.0)
    }

    fn somar(&mut self, a: &Apontamento) {
        self.produzidas += a.produzidas;
        self.refugo += a.refugo;
        self.retrabalho += a.retrabalho;
    }
}

fn no_intervalo(data: &str, de: &str, ate: &str) -> bool {
    !data.is_empty() && (de.is_empty() || data >= de) && (ate.is_empty() || data <= ate)
}

/// A soma dos apontamentos com data em `[de, ate]` (inclusivos; vazio fica aberto).
pub fn somar(aps: &[Apontamento], de: &str, ate: &str) -> Taxas {
    let mut t = Taxas::default();
    for a in aps.iter().filter(|a| no_intervalo(&a.data, de, ate)) {
        t.somar(a);
    }
    t
}

/// As taxas por posto no período, do maior PPM para o menor (sem produção por último).
pub fn por_posto(aps: &[Apontamento], de: &str, ate: &str) -> Vec<(String, Taxas)> {
    let mut v: Vec<(String, Taxas)> = Vec::new();
    for a in aps.iter().filter(|a| no_intervalo(&a.data, de, ate)) {
        match v.iter_mut().find(|(p, _)| p == &a.posto) {
            Some((_, t)) => t.somar(a),
            None => {
                let mut t = Taxas::default();
                t.somar(a);
                v.push((a.posto.clone(), t));
            }
        }
    }
    v.sort_by(|a, b| {
        b.1.ppm()
            .unwrap_or(-1.0)
            .total_cmp(&a.1.ppm().unwrap_or(-1.0))
            .then(a.0.cmp(&b.0))
    });
    v
}

/// Os apontamentos da unidade, do mais recente para o mais antigo.
pub fn da_unidade(s: &Sessao) -> Vec<Apontamento> {
    let mut v: Vec<Apontamento> = s
        .unidade
        .as_ref()
        .map(|u| u.estado().lista(COLECAO))
        .unwrap_or_default();
    v.sort_by(|a, b| {
        b.data
            .cmp(&a.data)
            .then(a.posto.cmp(&b.posto))
            .then(a.turno.cmp(&b.turno))
    });
    v
}

/// O PPM com o separador de milhar da língua, sem casas.
pub fn texto_ppm(v: Option<f64>) -> String {
    v.map_or_else(|| "–".into(), |x| milhar(x.round() as u64))
}

/// Um % com uma casa e a marca decimal da língua.
pub fn texto_pct(v: Option<f64>) -> String {
    v.map_or_else(
        || "–".into(),
        |x| utsim_idiomas::marca_decimal(&format!("{:.1}", x + 0.0)) + " %",
    )
}

/// Um inteiro com o separador de milhar da língua (o ponto onde a vírgula é decimal).
pub fn milhar(n: u64) -> String {
    let sep = if utsim_idiomas::marca_decimal("0.5") == "0,5" {
        '.'
    } else {
        ','
    };
    let t = n.to_string();
    let mut s = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i).is_multiple_of(3) {
            s.push(sep);
        }
        s.push(c);
    }
    s
}

fn nome_do_posto(postos: &[Posto], id: &str) -> String {
    if id.is_empty() {
        return tx("producao-sem_posto").to_string();
    }
    postos
        .iter()
        .find(|p| p.id == id)
        .map_or_else(|| id.to_string(), |p| p.nome.clone())
}

pub struct TelaProducao {
    /// O apontamento no formulário (id vazio: novo).
    pub novo: Apontamento,
    /// O período das taxas (este mês, de saída).
    pub periodo: EstadoPainel,
}

impl Default for TelaProducao {
    fn default() -> Self {
        Self {
            novo: Apontamento::default(),
            periodo: EstadoPainel {
                periodo: Periodo::Mes,
                ..EstadoPainel::default()
            },
        }
    }
}

impl TelaProducao {
    /// Grava o apontamento do formulário (sem data, vale hoje). Devolve se gravou.
    pub fn gravar(&mut self, s: &mut Sessao) -> bool {
        let a = &mut self.novo;
        if a.data.trim().is_empty() {
            a.data = util::hoje();
        }
        a.data = a.data.trim().to_string();
        if dias_de_data(&a.data).is_none() {
            s.falhar(tx("producao-data_invalida"));
            return false;
        }
        if a.produzidas == 0 {
            s.falhar(tx("producao-informe_produzidas"));
            return false;
        }
        if a.refugo + a.retrabalho > a.produzidas {
            s.falhar(tx("producao-perdas_acima"));
            return false;
        }
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let a = self.novo.clone();
        let r = u.gravar(COLECAO, &a.id, &a).map(|_| ());
        let ok = r.is_ok();
        s.resultado(r, tx("producao-gravado"));
        if ok {
            // O próximo apontamento começa no mesmo dia e posto.
            self.novo = Apontamento {
                data: a.data,
                posto: a.posto,
                ..Apontamento::default()
            };
        }
        ok
    }

    /// Remove da unidade o apontamento do formulário.
    pub fn remover(&mut self, s: &mut Sessao) {
        let a = std::mem::take(&mut self.novo);
        if let Some(u) = s.unidade.as_mut() {
            let r = u.remover(COLECAO, &a.id);
            s.resultado(r, tx("producao-removido"));
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        // Sem unidade o app volta ao Início (`App::telas`).
        if s.unidade.is_none() {
            return;
        }
        crate::comum::cabecalho(ui, tx("producao-titulo"), tx("producao-explicacao"), None);
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let todos = da_unidade(s);
        self.formulario(ui, s, &postos);
        ui.add_space(8.0);
        if todos.is_empty() {
            crate::comum::primeiro_passo(ui, tx("producao-primeiro_passo"));
            return;
        }

        // O período e as taxas dele.
        ui.horizontal_wrapped(|ui| {
            ui.label(tx("nc-periodo"));
            for (p, nome) in [
                (Periodo::Semana, tx("nc-esta_semana")),
                (Periodo::Mes, tx("nc-este_mes")),
                (Periodo::MesPassado, tx("nc-mes_passado")),
                (Periodo::Tudo, tx("nc-tudo")),
                (Periodo::Intervalo, tx("nc-intervalo")),
            ] {
                ui.selectable_value(&mut self.periodo.periodo, p, nome);
            }
            if self.periodo.periodo == Periodo::Intervalo {
                ui.label(tx("nc-de"));
                util::campo_data(ui, &mut self.periodo.de, None, 100.0);
                ui.label(tx("nc-ate"));
                let de = self.periodo.de.clone();
                util::campo_data(ui, &mut self.periodo.ate, Some(&de), 100.0);
            }
        });
        let (de, ate) = limites_do_periodo(
            self.periodo.periodo,
            &util::hoje(),
            &self.periodo.de,
            &self.periodo.ate,
        );
        ui.weak(texto_periodo(&de, &ate));
        let t = somar(&todos, &de, &ate);
        indicadores(ui, &t);
        ui.add_space(8.0);

        let pp = por_posto(&todos, &de, &ate);
        if !pp.is_empty() {
            ui.strong(tx("producao-por_posto"));
            egui::Grid::new("producao_por_posto")
                .striped(true)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    for c in [
                        tx("producao-posto"),
                        tx("producao-produzidas"),
                        tx("producao-refugo"),
                        tx("producao-retrabalho"),
                        tx("producao-ppm"),
                        tx("producao-fpy"),
                    ] {
                        ui.strong(c);
                    }
                    ui.end_row();
                    let geral = t.ppm();
                    for (p, x) in &pp {
                        ui.label(nome_do_posto(&postos, p));
                        ui.label(milhar(u64::from(x.produzidas)));
                        ui.label(format!(
                            "{} ({})",
                            milhar(u64::from(x.refugo)),
                            texto_pct(x.refugo_pct())
                        ));
                        ui.label(format!(
                            "{} ({})",
                            milhar(u64::from(x.retrabalho)),
                            texto_pct(x.retrabalho_pct())
                        ));
                        // O posto acima do PPM geral do período sai em âmbar.
                        let acima = matches!((x.ppm(), geral), (Some(a), Some(g)) if a > g);
                        let ppm = texto_ppm(x.ppm());
                        if acima {
                            ui.colored_label(AMBAR, ppm);
                        } else {
                            ui.label(ppm);
                        }
                        ui.label(texto_pct(x.fpy()));
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
        }

        ui.strong(tx("producao-apontamentos"));
        let mut editar = None;
        egui::Grid::new("producao_lista")
            .striped(true)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    "",
                    tx("producao-data"),
                    tx("producao-posto"),
                    tx("producao-turno"),
                    tx("producao-produzidas"),
                    tx("producao-refugo"),
                    tx("producao-retrabalho"),
                    tx("producao-ppm"),
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for a in todos.iter().filter(|a| no_intervalo(&a.data, &de, &ate)) {
                    if ui.small_button(tx("producao-editar")).clicked() {
                        editar = Some(a.clone());
                    }
                    ui.label(&a.data);
                    ui.label(nome_do_posto(&postos, &a.posto));
                    ui.label(&a.turno);
                    ui.label(milhar(u64::from(a.produzidas)));
                    ui.label(milhar(u64::from(a.refugo)));
                    ui.label(milhar(u64::from(a.retrabalho)));
                    let t = Taxas {
                        produzidas: a.produzidas,
                        refugo: a.refugo,
                        retrabalho: a.retrabalho,
                    };
                    ui.label(texto_ppm(t.ppm()));
                    ui.end_row();
                }
            });
        if let Some(a) = editar {
            self.novo = a;
        }
    }

    fn formulario(&mut self, ui: &mut egui::Ui, s: &mut Sessao, postos: &[Posto]) {
        let editando = !self.novo.id.is_empty();
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(if editando {
                tx("producao-editar_apontamento")
            } else {
                tx("producao-novo_apontamento")
            });
            let a = &mut self.novo;
            ui.horizontal_wrapped(|ui| {
                ui.label(tx("producao-data"));
                util::campo_data_com_dica(ui, &mut a.data, None, 100.0, tx("producao-data_dica"));
                ui.label(tx("producao-posto"));
                let nome = nome_do_posto(postos, &a.posto);
                egui::ComboBox::from_id_salt("producao_posto")
                    .selected_text(nome)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut a.posto, String::new(), tx("producao-sem_posto"));
                        for p in postos {
                            ui.selectable_value(&mut a.posto, p.id.clone(), &p.nome);
                        }
                    });
                ui.label(tx("producao-turno"));
                ui.add(
                    egui::TextEdit::singleline(&mut a.turno)
                        .hint_text(tx("producao-turno_dica"))
                        .desired_width(70.0),
                );
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(tx("producao-produzidas"));
                ui.add(egui::DragValue::new(&mut a.produzidas).range(0..=10_000_000))
                    .on_hover_text(tx("producao-produzidas_dica"));
                ui.label(tx("producao-refugo"));
                ui.add(egui::DragValue::new(&mut a.refugo).range(0..=10_000_000));
                ui.label(tx("producao-retrabalho"));
                ui.add(egui::DragValue::new(&mut a.retrabalho).range(0..=10_000_000));
                if a.refugo + a.retrabalho > a.produzidas {
                    ui.colored_label(AMBAR, tx("producao-perdas_acima"));
                }
            });
            ui.horizontal(|ui| {
                let botao = if editando {
                    tx("producao-gravar")
                } else {
                    tx("producao-apontar")
                };
                if ui
                    .add_enabled(self.novo.produzidas > 0, egui::Button::new(botao))
                    .clicked()
                {
                    self.gravar(s);
                }
                if editando {
                    if ui.button(tx("producao-cancelar")).clicked() {
                        self.novo = Apontamento::default();
                    }
                    if utsim_ui_tema::campos::botao_confirmado(
                        ui,
                        tx("producao-remover"),
                        ("producao", &self.novo.id),
                    ) {
                        self.remover(s);
                    }
                }
            });
        });
    }
}

fn indicadores(ui: &mut egui::Ui, t: &Taxas) {
    ui.horizontal(|ui| {
        for (rotulo, valor) in [
            (tx("producao-produzidas"), milhar(u64::from(t.produzidas))),
            (tx("producao-ppm_interno"), texto_ppm(t.ppm())),
            (tx("producao-refugo"), texto_pct(t.refugo_pct())),
            (tx("producao-retrabalho"), texto_pct(t.retrabalho_pct())),
            (tx("producao-fpy"), texto_pct(t.fpy())),
        ] {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(rotulo)
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );
                    ui.label(egui::RichText::new(valor).size(18.0).strong());
                });
            });
        }
    });
    if t.produzidas == 0 {
        ui.weak(tx("producao-sem_producao_no_periodo"));
    } else {
        ui.weak(fx(
            "producao-resumo",
            &[
                ("r", vx(&milhar(u64::from(t.refugo)))),
                ("t", vx(&milhar(u64::from(t.retrabalho)))),
                ("p", vx(&milhar(u64::from(t.produzidas)))),
            ],
        ));
    }
}
