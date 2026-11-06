//! A janela: tela inicial, postos e simulação de qualidade.

use std::path::PathBuf;

use eframe::egui;

use utsim_posto_ui::{Sessao, TelaInicial, TelaPostos};

use crate::custos::TelaCustos;
use crate::simulacao::TelaSimulacao;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tela {
    Inicial,
    Postos,
    Simulacao,
    Custos,
}

pub struct App {
    pub sessao: Sessao,
    pub tela: Tela,
    pub inicial: TelaInicial,
    pub postos: TelaPostos,
    pub simulacao: TelaSimulacao,
    pub custos: TelaCustos,
}

impl App {
    pub fn new(config: Option<PathBuf>) -> App {
        App {
            sessao: Sessao::nova(config),
            tela: Tela::Inicial,
            inicial: TelaInicial::default(),
            postos: TelaPostos::default(),
            simulacao: TelaSimulacao::default(),
            custos: TelaCustos::default(),
        }
    }

    pub fn draw(&mut self, ui: &mut egui::Ui) {
        self.sessao.atualizar_se_preciso(ui.ctx());
        egui::Panel::top("navegacao").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(crate::TITULO);
                ui.separator();
                let aberta = self.sessao.unidade.is_some();
                if ui
                    .selectable_label(self.tela == Tela::Inicial, "Unidade")
                    .clicked()
                {
                    self.tela = Tela::Inicial;
                }
                ui.add_enabled_ui(aberta, |ui| {
                    if ui
                        .selectable_label(self.tela == Tela::Postos, "Postos")
                        .clicked()
                    {
                        self.tela = Tela::Postos;
                    }
                    if ui
                        .selectable_label(self.tela == Tela::Simulacao, "Simulação de qualidade")
                        .clicked()
                    {
                        self.tela = Tela::Simulacao;
                    }
                    if ui
                        .selectable_label(self.tela == Tela::Custos, "Custo da qualidade")
                        .clicked()
                    {
                        self.tela = Tela::Custos;
                    }
                });
            });
        });
        egui::Panel::bottom("estado").show(ui, |ui| self.sessao.barra(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::both().show(ui, |ui| match self.tela {
                Tela::Inicial => {
                    if self.inicial.ui(ui, &mut self.sessao) {
                        self.tela = Tela::Postos;
                    }
                }
                Tela::Postos => self.postos.ui(ui, &mut self.sessao),
                Tela::Simulacao => self.simulacao.ui(ui, &mut self.sessao),
                Tela::Custos => self.custos.ui(ui, &mut self.sessao),
            });
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}
