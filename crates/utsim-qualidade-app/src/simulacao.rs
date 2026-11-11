//! Tela de simulação de qualidade: roda `utsim_qualidade_core::rodar` num fio de trabalho e
//! mostra o resumo, os Paretos e as capacidades.

use crate::texto::{fx, tx, vx};
use eframe::egui;
use egui_plot::{Bar, BarChart, Plot};
use utsim_posto_ui::{Sessao, Trabalho, util};
use utsim_qualidade_core::{RelatorioQualidade, relatorio, rodar};

pub struct TelaSimulacao {
    pub modelo: String,
    pub replicacoes: u32,
    pub trabalho: Trabalho<RelatorioQualidade>,
}

impl Default for TelaSimulacao {
    fn default() -> Self {
        TelaSimulacao {
            modelo: String::new(),
            replicacoes: 10,
            trabalho: Trabalho::default(),
        }
    }
}

fn pareto(ui: &mut egui::Ui, id: &str, dados: &[(String, f64)]) {
    if dados.is_empty() {
        ui.weak(tx("simulacao-sem_defeitos_nesta_simulacao"));
        return;
    }
    let nomes: Vec<String> = dados.iter().map(|(n, _)| n.clone()).collect();
    let barras: Vec<Bar> = dados
        .iter()
        .enumerate()
        .map(|(i, (n, v))| Bar::new(i as f64, *v).width(0.7).name(n))
        .collect();
    let n = nomes.len();
    Plot::new(id.to_string())
        .height(200.0)
        .allow_scroll(false)
        .allow_zoom(false)
        .allow_drag(false)
        .include_y(0.0)
        .x_axis_formatter(move |marca, _| {
            let k = marca.value.round();
            if (marca.value - k).abs() < 1e-6 && k >= 0.0 && (k as usize) < n {
                nomes[k as usize].clone()
            } else {
                String::new()
            }
        })
        .show(ui, |p| {
            p.bar_chart(BarChart::new(
                tx("simulacao-defeitos_por_replicacao"),
                barras,
            ));
        });
}

impl TelaSimulacao {
    /// Começa a simulação do modelo escolhido (lê o modelo agora, simula no fio).
    pub fn rodar(&mut self, s: &mut Sessao) {
        let Some(u) = s.unidade.as_ref() else {
            return;
        };
        let modelo = match util::carregar_modelo(u, &self.modelo) {
            Ok(m) => m,
            Err(e) => {
                s.falhar(e);
                return;
            }
        };
        let reps = self.replicacoes.max(1);
        s.avisar(tx("simulacao-simulando"));
        self.trabalho
            .iniciar(move || rodar(&modelo, Some(reps)).map_err(|e| e.to_string()));
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        if s.unidade.is_none() {
            ui.label(tx("simulacao-abra_uma_unidade_na_tela"));
            return;
        }
        if self.trabalho.sondar(ui.ctx()) {
            match self.trabalho.erro() {
                Some(e) => s.falhar(e.to_string()),
                None => s.avisar(tx("simulacao-simulacao_concluida")),
            }
        }
        ui.heading(tx("simulacao-simulacao_de_qualidade"));
        ui.colored_label(
            egui::Color32::from_rgb(230, 160, 40),
            tx("simulacao-origem_simulado_resultado_do_modelo"),
        );
        let modelos: Vec<String> = {
            let mut v: Vec<String> = s
                .unidade
                .as_ref()
                .map(|u| u.postos())
                .unwrap_or_default()
                .into_iter()
                .filter_map(|p| p.modelo)
                .collect();
            v.sort();
            v.dedup();
            v
        };
        ui.horizontal(|ui| {
            ui.label(tx("simulacao-modelo_ron"));
            utsim_posto_ui::util::campo_modelo(ui, &mut self.modelo, s.unidade.as_ref(), 420.0);
            if !modelos.is_empty() {
                egui::ComboBox::from_id_salt("modelos_dos_postos")
                    .selected_text(tx("simulacao-modelos_dos_postos"))
                    .show_ui(ui, |ui| {
                        for m in &modelos {
                            ui.selectable_value(&mut self.modelo, m.clone(), m);
                        }
                    });
            }
        });
        ui.horizontal(|ui| {
            ui.label(tx("simulacao-replicacoes"));
            ui.add(egui::DragValue::new(&mut self.replicacoes).range(1..=1000));
            let livre = !self.trabalho.ocupado() && !self.modelo.trim().is_empty();
            if ui
                .add_enabled(livre, egui::Button::new(tx("simulacao-rodar")))
                .clicked()
            {
                self.rodar(s);
            }
            if self.trabalho.ocupado() {
                ui.spinner();
                ui.label(tx("simulacao-simulando-2"));
            }
        });
        let Some(r) = self.trabalho.ok() else {
            if let Some(e) = self.trabalho.erro() {
                ui.colored_label(egui::Color32::from_rgb(230, 90, 80), e);
            }
            return;
        };
        ui.separator();
        ui.strong(fx(
            "simulacao-modelo_replicacoes_origem_simulado",
            &[
                ("modelo", vx(&r.modelo)),
                ("replicacoes", vx(&r.replicacoes.len())),
            ],
        ));
        egui::Grid::new("resumo_qualidade")
            .striped(true)
            .show(ui, |ui| {
                ui.strong(tx("simulacao-indicador"));
                ui.strong(tx("simulacao-media_ic_95"));
                ui.end_row();
                for (nome, i) in &r.resumo {
                    ui.label(nome);
                    ui.label(format!("{:.3} ± {:.3}", i.media, i.meia_largura));
                    ui.end_row();
                }
            });
        ui.add_space(6.0);
        ui.strong(tx("simulacao-pareto_de_defeitos_por_tipo"));
        pareto(ui, "pareto_tipo", &r.pareto_tipo);
        ui.strong(tx("simulacao-pareto_de_defeitos_por_posto"));
        pareto(ui, "pareto_posto", &r.pareto_posto);
        ui.add_space(6.0);
        ui.strong(tx("simulacao-capacidade_das_caracteristicas_simuladas"));
        if r.capacidades.is_empty() {
            ui.weak(tx("simulacao-o_modelo_nao_tem_caracteristica"));
        } else {
            egui::Grid::new("capacidades").striped(true).show(ui, |ui| {
                for c in [
                    tx("simulacao-caracteristica"),
                    tx("simulacao-objeto"),
                    "n",
                    tx("simulacao-cp"),
                    tx("simulacao-cpk"),
                    tx("simulacao-pp"),
                    tx("simulacao-ppk"),
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                let f = |x: Option<f64>| x.map_or("-".to_string(), |v| format!("{v:.2}"));
                for c in &r.capacidades {
                    ui.label(&c.caracteristica);
                    ui.label(&c.objeto);
                    ui.label(c.n.to_string());
                    match (&c.capacidade, &c.erro) {
                        (Some(k), _) => {
                            ui.label(f(k.cp.map(|i| i.value)));
                            ui.label(format!("{:.2}", k.cpk.value));
                            ui.label(f(k.pp.map(|i| i.value)));
                            ui.label(format!("{:.2}", k.ppk.value));
                        }
                        (None, e) => {
                            ui.label(
                                e.clone()
                                    .unwrap_or_else(|| tx("simulacao-sem_calculo").into()),
                            );
                        }
                    }
                    ui.end_row();
                }
            });
        }
        ui.add_space(6.0);
        let html = relatorio::html(r);
        let csv = relatorio::csv(&r.medicoes);
        ui.horizontal(|ui| {
            if ui.button(tx("simulacao-gravar_relatorio_html")).clicked() {
                let res = s
                    .unidade
                    .as_ref()
                    .map(|u| u.gravar_relatorio("qualidade_simulada.html", html.as_bytes()));
                if let Some(res) = res {
                    match res {
                        Ok(p) => s.avisar(fx(
                            "simulacao-relatorio_gravado_em",
                            &[("p", vx(&p.display()))],
                        )),
                        Err(e) => s.falhar(e.to_string()),
                    }
                }
            }
            if ui.button(tx("simulacao-gravar_csv_das_medicoes")).clicked() {
                let res = s
                    .unidade
                    .as_ref()
                    .map(|u| u.gravar_relatorio("qualidade_medicoes.csv", csv.as_bytes()));
                if let Some(res) = res {
                    match res {
                        Ok(p) => {
                            s.avisar(fx("simulacao-csv_gravado_em", &[("p", vx(&p.display()))]))
                        }
                        Err(e) => s.falhar(e.to_string()),
                    }
                }
            }
        });
    }
}
