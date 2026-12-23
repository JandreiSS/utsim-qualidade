//! Tela do custo da qualidade: roda `custos::rodar` num fio de trabalho, mostra as quatro
//! categorias, os postos e os defeitos, guarda lançamentos digitados e compara dois modelos.

use crate::painel::dinheiro;
use crate::texto::{fx, tx, vx};
use eframe::egui;
use utsim_posto_ui::{Sessao, Trabalho, util};
use utsim_qualidade_core::custos::{
    Categoria, Comparacao, Lancamento, RelatorioCustos, comparar, html, rodar,
};

/// Coleção dos lançamentos digitados.
pub const LANCAMENTOS: &str = "custos_qualidade";

pub struct TelaCustos {
    pub modelo: String,
    pub modelo_b: String,
    pub replicacoes: u32,
    pub trabalho: Trabalho<RelatorioCustos>,
    pub trabalho_b: Trabalho<Comparacao>,
    pub novo: Lancamento,
}

impl Default for TelaCustos {
    fn default() -> Self {
        TelaCustos {
            modelo: String::new(),
            modelo_b: String::new(),
            replicacoes: 10,
            trabalho: Trabalho::default(),
            trabalho_b: Trabalho::default(),
            novo: Lancamento {
                categoria: Some(Categoria::Prevencao),
                ..Lancamento::default()
            },
        }
    }
}

impl TelaCustos {
    /// Lançamentos gravados na unidade.
    pub fn lancamentos(s: &Sessao) -> Vec<Lancamento> {
        s.unidade
            .as_ref()
            .map(|u| u.estado().lista::<Lancamento>(LANCAMENTOS))
            .unwrap_or_default()
    }

    /// Os lançamentos digitados mais o custo das não conformidades (falha interna ou
    /// externa), que entram no cálculo.
    pub fn com_nc(s: &Sessao) -> Vec<Lancamento> {
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let mut v = Self::lancamentos(s);
        v.extend(crate::nc::lancamentos(&crate::nc::lista(s), &postos));
        v
    }

    /// Remove um lançamento digitado. O resultado da rodada só muda ao rodar de novo.
    pub fn remover_lancamento(&mut self, s: &mut Sessao, id: &str) {
        if let Some(u) = s.unidade.as_mut() {
            let r = u.remover(LANCAMENTOS, id);
            s.resultado(r, tx("custos-lancamento_removido_rode_de_novo"));
        }
    }

    /// Grava o lançamento em edição na unidade. Devolve se gravou.
    pub fn lancar(&mut self, s: &mut Sessao) -> bool {
        if self.novo.categoria.is_none() || !self.novo.valor.is_finite() {
            s.falhar(tx("custos-escolha_a_categoria_e_informe").to_string());
            return false;
        }
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let l = self.novo.clone();
        match u.gravar(LANCAMENTOS, "", &l) {
            Ok(_) => {
                s.mudou();
                s.avisar(tx("custos-lancamento_gravado_rode_de_novo"));
                self.novo.descricao.clear();
                self.novo.valor = 0.0;
                true
            }
            Err(e) => {
                s.falhar(e.to_string());
                false
            }
        }
    }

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
        let lanc = Self::com_nc(s);
        let reps = self.replicacoes.max(1);
        s.avisar(tx("custos-calculando_os_custos"));
        self.trabalho
            .iniciar(move || rodar(&modelo, Some(reps), &lanc).map_err(|e| e.to_string()));
    }

    pub fn rodar_b(&mut self, s: &mut Sessao) {
        let Some(u) = s.unidade.as_ref() else {
            return;
        };
        let (a, b) = match (
            util::carregar_modelo(u, &self.modelo),
            util::carregar_modelo(u, &self.modelo_b),
        ) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(e), _) | (_, Err(e)) => {
                s.falhar(e);
                return;
            }
        };
        let lanc = Self::com_nc(s);
        let reps = self.replicacoes.max(1);
        s.avisar(tx("custos-comparando_os_dois_modelos"));
        self.trabalho_b
            .iniciar(move || comparar(&a, &b, Some(reps), &lanc, &lanc).map_err(|e| e.to_string()));
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        // Sem unidade o app volta ao Início (`App::telas`).
        if s.unidade.is_none() {
            return;
        }
        for (ocupado_antes, msg) in [
            (0, tx("custos-custos_calculados")),
            (1, tx("custos-comparacao_pronta")),
        ] {
            let chegou = if ocupado_antes == 0 {
                self.trabalho.sondar(ui.ctx()).then(|| self.trabalho.erro())
            } else {
                self.trabalho_b
                    .sondar(ui.ctx())
                    .then(|| self.trabalho_b.erro())
            };
            if let Some(e) = chegou {
                match e {
                    Some(e) => s.falhar(e.to_string()),
                    None => s.avisar(msg),
                }
            }
        }
        crate::comum::cabecalho(
            ui,
            tx("custos-custo_da_qualidade"),
            tx("cabecalho-custos"),
            (!self.modelo.trim().is_empty())
                .then(|| (tx("cabecalho-simulado"), crate::comum::SIMULADO)),
        );
        // O que a unidade já registrou, sem precisar de modelo.
        let registrado = registrado(&Self::com_nc(s));
        let total: f64 = registrado.iter().map(|(_, v)| v).sum();
        if total > 0.0 {
            registrado_ui(ui, &registrado, total);
        } else {
            crate::comum::primeiro_passo_em(
                ui,
                tx("custos-primeiro_passo"),
                &[(crate::app::Tela::Nc, tx("app-nao_conformidades"))],
            );
        }

        // Lançamentos digitados.
        ui.add_space(6.0);
        ui.strong(tx("custos-lancamentos_digitados"));
        let n_nc = crate::nc::lancamentos(&crate::nc::lista(s), &[]).len();
        if n_nc > 0 {
            ui.weak(fx("custos-nc_entram", &[("n", vx(&n_nc))]));
        }
        let lanc = Self::lancamentos(s);
        let mut tirar = None;
        if !lanc.is_empty() {
            egui::Grid::new("custos_lancamentos")
                .striped(true)
                .show(ui, |ui| {
                    for c in [
                        tx("custos-categoria"),
                        tx("custos-descricao"),
                        tx("custos-valor"),
                        tx("custos-posto"),
                        "",
                    ] {
                        ui.strong(c);
                    }
                    ui.end_row();
                    for l in &lanc {
                        ui.label(l.categoria.map_or("?", nome_categoria));
                        ui.label(&l.descricao);
                        ui.label(dinheiro(l.valor));
                        ui.label(&l.posto);
                        if utsim_ui_tema::campos::botao_confirmado(
                            ui,
                            tx("custos-remover"),
                            ("lancamento", &l.id),
                        ) {
                            tirar = Some(l.id.clone());
                        }
                        ui.end_row();
                    }
                });
        }
        if let Some(id) = tirar {
            self.remover_lancamento(s, &id);
        }
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("categoria_lancamento")
                .selected_text(
                    self.novo
                        .categoria
                        .map_or(tx("custos-categoria"), nome_categoria),
                )
                .show_ui(ui, |ui| {
                    for c in Categoria::TODAS {
                        ui.selectable_value(&mut self.novo.categoria, Some(c), nome_categoria(c));
                    }
                });
            let rotulo = ui.label(tx("custos-descricao-2"));
            ui.add(egui::TextEdit::singleline(&mut self.novo.descricao).desired_width(200.0))
                .labelled_by(rotulo.id);
            let rotulo = ui.label(tx("custos-valor-2"));
            ui.add(
                egui::DragValue::new(&mut self.novo.valor)
                    .speed(1.0)
                    .custom_parser(utsim_ui_tema::campos::ler_numero),
            )
            .labelled_by(rotulo.id);
            let rotulo = ui.label(tx("custos-posto-2"));
            ui.add(egui::TextEdit::singleline(&mut self.novo.posto).desired_width(100.0))
                .labelled_by(rotulo.id);
            if ui.button(tx("custos-lancar")).clicked() {
                self.lancar(s);
            }
        });

        ui.separator();
        ui.strong(tx("custos-simular"));
        // O modelo vem do projeto (a faixa do alto).
        if self.modelo.trim().is_empty() {
            crate::projeto::sem_projeto(ui);
        }
        let modelos = crate::projeto::modelos_dos_postos(s.unidade.as_ref());
        ui.horizontal(|ui| {
            let rotulo = ui.label(tx("custos-replicacoes"));
            ui.add(egui::DragValue::new(&mut self.replicacoes).range(1..=1000))
                .labelled_by(rotulo.id);
            let livre = !self.trabalho.ocupado() && !self.modelo.trim().is_empty();
            if ui
                .add_enabled(livre, egui::Button::new(tx("custos-rodar")))
                .clicked()
            {
                self.rodar(s);
            }
            if self.trabalho.ocupado() {
                ui.spinner();
            }
        });

        let Some(r) = self.trabalho.ok() else {
            if let Some(e) = self.trabalho.erro() {
                ui.colored_label(egui::Color32::from_rgb(230, 90, 80), e);
            } else if !self.trabalho.ocupado() && !self.modelo.trim().is_empty() {
                crate::comum::primeiro_passo(ui, tx("passo-custos"));
            }
            return;
        };
        ui.separator();
        ui.strong(fx(
            "custos-replicacoes_origem_simulado",
            &[
                ("modelo", vx(&r.modelo)),
                ("replicacoes", vx(&r.replicacoes.len())),
            ],
        ));
        egui::Grid::new("custos_categorias")
            .striped(true)
            .show(ui, |ui| {
                for c in [
                    tx("custos-categoria"),
                    tx("custos-modelo_media"),
                    tx("custos-ic_95"),
                    tx("custos-lancamentos"),
                    tx("custos-total"),
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for (c, i) in &r.por_categoria {
                    let l = r.lancamentos.get(c).copied().unwrap_or(0.0);
                    ui.label(nome_categoria(*c));
                    ui.label(dinheiro(i.media));
                    ui.label(dinheiro(i.meia_largura));
                    ui.label(dinheiro(l));
                    ui.label(dinheiro(i.media + l));
                    ui.end_row();
                }
                ui.strong(tx("custos-total"));
                ui.label("");
                ui.label("");
                ui.label("");
                ui.strong(dinheiro(r.total));
                ui.end_row();
            });
        for (titulo, dados, id) in [
            (tx("custos-por_posto"), &r.por_posto, "custos_postos"),
            (tx("custos-por_defeito"), &r.por_defeito, "custos_defeitos"),
        ] {
            ui.add_space(4.0);
            ui.strong(titulo);
            if dados.is_empty() {
                ui.weak(tx("custos-sem_custos_nesta_simulacao"));
            } else {
                egui::Grid::new(id).striped(true).show(ui, |ui| {
                    for (n, v) in dados {
                        ui.label(n);
                        ui.label(dinheiro(*v));
                        ui.end_row();
                    }
                });
            }
        }
        ui.add_space(6.0);
        let mut doc = None;
        if ui.button(tx("custos-gravar_html_do_custo_da")).clicked() {
            doc = Some(html(r, self.trabalho_b.ok()));
        }
        if let Some(doc) = doc
            && let Some(u) = s.unidade.as_ref()
        {
            match u.gravar_relatorio("custo_qualidade.html", doc.as_bytes()) {
                Ok(p) => s.avisar(fx(
                    "custos-relatorio_gravado_em",
                    &[("p", vx(&p.display()))],
                )),
                Err(e) => s.falhar(e.to_string()),
            }
        }

        // Comparação com um segundo modelo.
        ui.separator();
        ui.strong(tx("custos-comparar_com_outro_modelo"));
        ui.horizontal(|ui| {
            ui.label(tx("custos-segundo_modelo_ron"));
            utsim_posto_ui::util::campo_modelo(ui, &mut self.modelo_b, s.unidade.as_ref(), 380.0);
            if !modelos.is_empty() {
                egui::ComboBox::from_id_salt("modelos_custos_b")
                    .selected_text(tx("custos-modelos_dos_postos"))
                    .show_ui(ui, |ui| {
                        for m in &modelos {
                            ui.selectable_value(&mut self.modelo_b, m.clone(), m);
                        }
                    });
            }
            let livre = !self.trabalho_b.ocupado() && !self.modelo_b.trim().is_empty();
            if ui
                .add_enabled(livre, egui::Button::new(tx("custos-rodar_e_comparar")))
                .clicked()
            {
                self.rodar_b(s);
            }
            if self.trabalho_b.ocupado() {
                ui.spinner();
            }
        });
        if let Some(e) = self.trabalho_b.erro() {
            ui.colored_label(egui::Color32::from_rgb(230, 90, 80), e);
        }
        if let Some(c) = self.trabalho_b.ok() {
            ui.label(fx(
                "custos-diferenca_segundo_menos_primeiro",
                &[
                    ("media", vx(&dinheiro(c.diferenca.media))),
                    ("meia_largura", vx(&dinheiro(c.diferenca.meia_largura))),
                    (
                        "conclusao",
                        vx(&if c.significativa {
                            tx("custos-a_diferenca_e_significativa")
                        } else {
                            tx("custos-a_diferenca_nao_e_significativa")
                        }),
                    ),
                ],
            ));
        }
    }
}

/// O nome da categoria na língua escolhida.
/// O total de cada categoria nos lançamentos (os digitados e os das NC).
pub fn registrado(v: &[Lancamento]) -> Vec<(Categoria, f64)> {
    Categoria::TODAS
        .iter()
        .map(|c| {
            let soma = v
                .iter()
                .filter(|l| l.categoria == Some(*c) && l.valor.is_finite())
                .map(|l| l.valor)
                .sum::<f64>();
            (*c, soma + 0.0)
        })
        .collect()
}

/// O custo registrado: o total, a parte das falhas e uma barra por categoria.
fn registrado_ui(ui: &mut egui::Ui, v: &[(Categoria, f64)], total: f64) {
    let falha = |c: Categoria| matches!(c, Categoria::FalhaInterna | Categoria::FalhaExterna);
    let falhas: f64 = v.iter().filter(|(c, _)| falha(*c)).map(|(_, x)| x).sum();
    ui.weak(tx("custos-registrado"));
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(dinheiro(total)).size(26.0).strong());
        ui.label(fx(
            "custos-parte_das_falhas",
            &[(
                "p",
                vx(&crate::producao::texto_pct(Some(100.0 * falhas / total))),
            )],
        ));
    });
    let barras: Vec<crate::comum::Barra> = v
        .iter()
        .map(|(c, x)| crate::comum::Barra {
            nome: nome_categoria(*c).to_string(),
            valor: *x,
            texto: format!(
                "{} · {}",
                dinheiro(*x),
                crate::producao::texto_pct(Some(100.0 * x / total))
            ),
            cor: if falha(*c) {
                crate::comum::AMBAR
            } else {
                crate::comum::BARRA
            },
        })
        .collect();
    crate::comum::barras(ui, &barras);
}

fn nome_categoria(c: Categoria) -> &'static str {
    c.nome()
}
