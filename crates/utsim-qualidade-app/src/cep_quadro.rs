//! O quadro do CEP: todas as características medidas da unidade, com a carta em miniatura,
//! os sinais e o Cpk dos últimos subgrupos. Um clique abre a carta inteira.

use std::rc::Rc;

use eframe::egui;
use utsim_posto_ui::Sessao;
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_quality::Spec;

use crate::coleta;
use crate::comum::{AMBAR, VERMELHO};
use crate::painel::{CPK_MINIMO, indice};
use crate::texto::{fx, tx, vx};

/// Quantos subgrupos o quadro olha, do último para trás.
pub const ULTIMOS: usize = 30;

/// Uma característica no quadro.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resumo {
    /// Id da linha do plano de controle.
    pub linha: String,
    pub caracteristica: String,
    pub posto: String,
    /// O valor de cada subgrupo na carta, dos últimos [`ULTIMOS`], e se ele tem sinal.
    pub pontos: Vec<(f64, bool)>,
    /// O limite inferior, a linha central e o limite superior do último subgrupo.
    pub limites: Option<(f64, f64, f64)>,
    pub cpk: Option<f64>,
    /// O dia da última medição.
    pub ultimo: String,
}

impl Resumo {
    pub fn sinais(&self) -> usize {
        self.pontos.iter().filter(|p| p.1).count()
    }

    /// O último subgrupo tem sinal: o processo está fora agora.
    pub fn fora_agora(&self) -> bool {
        self.pontos.last().is_some_and(|p| p.1)
    }

    fn cpk_baixo(&self) -> bool {
        self.cpk.is_some_and(|k| k < CPK_MINIMO)
    }
}

fn resumo(s: &Sessao, l: &LinhaControle) -> Option<Resumo> {
    let todos = coleta::lancamentos(s, &l.id);
    let ultimo = todos.last()?.dia().to_string();
    let postos = crate::comum::postos(s);
    let mut r = Resumo {
        linha: l.id.clone(),
        caracteristica: l.caracteristica.clone(),
        posto: postos
            .iter()
            .find(|p| p.id == l.posto)
            .map_or_else(|| l.posto.clone(), |p| p.nome.clone()),
        ultimo,
        ..Resumo::default()
    };
    let Ok(res) = coleta::da_linha(s, l) else {
        return Some(r);
    };
    let sinais = coleta::subgrupos_com_sinal(&res.carta);
    if let Some(p) = res.carta.panels.first() {
        let n = p.values.len();
        r.pontos = (n.saturating_sub(ULTIMOS)..n)
            .filter_map(|k| p.values[k].map(|v| (v, sinais.contains(&(k + 1)))))
            .collect();
        r.limites = match (p.lcl.last(), p.center.last(), p.ucl.last()) {
            (Some(a), Some(b), Some(c)) => Some((*a, *b, *c)),
            _ => None,
        };
    }
    let g = &res.conjunto.subgrupos;
    if (l.lie.is_some() || l.lse.is_some()) && g.len() >= 2 {
        let spec = Spec {
            lsl: l.lie,
            usl: l.lse,
            target: l.alvo,
        };
        r.cpk = crate::eficacia::indices(&g[g.len().saturating_sub(ULTIMOS)..], &spec)
            .map(|c| c.0)
            .filter(|x| x.is_finite());
    }
    Some(r)
}

/// As características com medições, da que mais pede atenção para a que menos: fora de
/// controle agora, com sinal recente, menor Cpk.
pub fn resumos(s: &Sessao) -> Rc<Vec<Resumo>> {
    crate::comum::guardado_de(
        s,
        "cep:quadro",
        &[
            coleta::MEDICOES,
            CONTROLE,
            crate::cep::LIMITES,
            utsim_posto::POSTOS,
        ],
        |_| {
            let mut v: Vec<Resumo> = crate::comum::lista::<LinhaControle>(s, CONTROLE)
                .iter()
                .filter_map(|l| resumo(s, l))
                .collect();
            v.sort_by(|a, b| {
                let k = |r: &Resumo| r.cpk.unwrap_or(f64::INFINITY);
                b.fora_agora()
                    .cmp(&a.fora_agora())
                    .then((b.sinais() > 0).cmp(&(a.sinais() > 0)))
                    .then(k(a).total_cmp(&k(b)))
                    .then(a.caracteristica.cmp(&b.caracteristica))
            });
            v
        },
    )
}

/// A carta em miniatura: os limites tracejados, a linha e os subgrupos com sinal.
fn miniatura(ui: &mut egui::Ui, r: &Resumo) {
    let (area, _) = ui.allocate_exact_size(egui::vec2(230.0, 34.0), egui::Sense::hover());
    let Some((lic, lc, lsc)) = r.limites else {
        ui.painter().text(
            area.left_center(),
            egui::Align2::LEFT_CENTER,
            tx("cep_quadro-sem_limites"),
            egui::FontId::proportional(12.0),
            ui.visuals().weak_text_color(),
        );
        return;
    };
    let (mut de, mut ate) = (lic, lsc);
    for (v, _) in &r.pontos {
        de = de.min(*v);
        ate = ate.max(*v);
    }
    let faixa = (ate - de).max(f64::EPSILON);
    let y = |v: f64| area.bottom() - 3.0 - ((v - de) / faixa) as f32 * (area.height() - 6.0);
    let n = r.pontos.len().max(2) - 1;
    let x = |i: usize| area.left() + 4.0 + i as f32 / n as f32 * (area.width() - 8.0);
    let fraca = egui::Stroke::new(1.0, ui.visuals().weak_text_color().gamma_multiply(0.6));
    let p = ui.painter();
    for v in [lic, lsc] {
        p.extend(egui::Shape::dashed_line(
            &[
                egui::pos2(area.left(), y(v)),
                egui::pos2(area.right(), y(v)),
            ],
            fraca,
            4.0,
            4.0,
        ));
    }
    p.hline(
        area.x_range(),
        y(lc),
        egui::Stroke::new(1.0, fraca.color.gamma_multiply(0.6)),
    );
    let linha: Vec<egui::Pos2> = r
        .pontos
        .iter()
        .enumerate()
        .map(|(i, (v, _))| egui::pos2(x(i), y(*v)))
        .collect();
    for (q, (_, fora)) in linha.iter().zip(&r.pontos) {
        if *fora {
            p.circle_filled(*q, 3.0, VERMELHO);
        }
    }
    p.add(egui::Shape::line(
        linha,
        egui::Stroke::new(1.5, crate::comum::BARRA),
    ));
}

/// Desenha o quadro. Devolve a linha do plano cuja carta foi pedida.
pub fn mostrar(ui: &mut egui::Ui, v: &[Resumo], aberta: &str) -> Option<String> {
    let mut pedida = None;
    let fora = v.iter().filter(|r| r.fora_agora()).count();
    let baixo = v.iter().filter(|r| r.cpk_baixo()).count();
    ui.horizontal_wrapped(|ui| {
        ui.strong(fx("cep_quadro-n_medidas", &[("n", vx(&v.len()))]));
        if fora > 0 {
            ui.colored_label(VERMELHO, fx("cep_quadro-n_fora", &[("n", vx(&fora))]));
        }
        if baixo > 0 {
            ui.colored_label(
                AMBAR,
                fx(
                    "cep_quadro-n_cpk_baixo",
                    &[("n", vx(&baixo)), ("m", vx(&indice(CPK_MINIMO)))],
                ),
            );
        }
    });
    egui::Grid::new("cep_quadro")
        .striped(true)
        .spacing([14.0, 4.0])
        .show(ui, |ui| {
            for c in [
                "",
                tx("cep_quadro-caracteristica"),
                tx("cep_quadro-posto"),
                tx("cep_quadro-ultimos"),
                tx("cep_quadro-sinais"),
                "Cpk",
                tx("cep_quadro-ultima"),
            ] {
                ui.strong(c);
            }
            ui.end_row();
            for r in v {
                let b = egui::Button::new(tx("cep_quadro-ver")).selected(r.linha == aberta);
                if ui.add_enabled(r.limites.is_some(), b).clicked() {
                    pedida = Some(r.linha.clone());
                }
                ui.label(&r.caracteristica);
                ui.label(&r.posto);
                miniatura(ui, r);
                if r.fora_agora() {
                    ui.colored_label(
                        VERMELHO,
                        fx("cep_quadro-fora_agora", &[("n", vx(&r.sinais()))]),
                    );
                } else if r.sinais() > 0 {
                    ui.colored_label(AMBAR, r.sinais().to_string());
                } else {
                    ui.label(if r.limites.is_some() { "0" } else { "–" });
                }
                let cpk = r.cpk.map_or_else(|| "–".into(), indice);
                if r.cpk_baixo() {
                    ui.colored_label(AMBAR, cpk);
                } else {
                    ui.label(cpk);
                }
                ui.label(crate::datas::dt(&r.ultimo));
                ui.end_row();
            }
        });
    pedida
}
