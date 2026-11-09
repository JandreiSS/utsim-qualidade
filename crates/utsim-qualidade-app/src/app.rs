//! A janela: tela inicial, postos e simulação de qualidade.

use std::path::PathBuf;

use eframe::egui;

use utsim_posto_ui::{Sessao, TelaInicial, TelaModelo, TelaPostos};

use crate::cep::TelaCep;
use crate::custos::TelaCustos;
use crate::oito_d::TelaOitoD;
use crate::planos::TelaPlanos;
use crate::simulacao::TelaSimulacao;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tela {
    Inicial,
    Postos,
    Modelo,
    Simulacao,
    Custos,
    Planos,
    OitoD,
    Cep,
}

pub struct App {
    pub sessao: Sessao,
    pub tela: Tela,
    pub inicial: TelaInicial,
    pub postos: TelaPostos,
    pub modelo: TelaModelo,
    pub simulacao: TelaSimulacao,
    pub custos: TelaCustos,
    pub planos: TelaPlanos,
    pub oito_d: TelaOitoD,
    pub cep: TelaCep,
}

impl App {
    pub fn new(config: Option<PathBuf>) -> App {
        App {
            sessao: Sessao::nova(config),
            tela: Tela::Inicial,
            inicial: TelaInicial::default(),
            postos: TelaPostos::default(),
            modelo: crate::modelo::tela(),
            simulacao: TelaSimulacao::default(),
            custos: TelaCustos::default(),
            planos: TelaPlanos::default(),
            oito_d: TelaOitoD::default(),
            cep: TelaCep::novo(),
        }
    }

    pub fn draw(&mut self, ui: &mut egui::Ui) {
        self.sessao.atualizar_se_preciso(ui.ctx());
        egui::Panel::top("navegacao").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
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
                    for (t, nome) in [
                        (Tela::Modelo, "Modelo"),
                        (Tela::Postos, "Postos"),
                        (Tela::Simulacao, "Simulação de qualidade"),
                        (Tela::Custos, "Custo da qualidade"),
                        (Tela::Planos, "Planos"),
                        (Tela::OitoD, "8D"),
                        (Tela::Cep, "CEP"),
                    ] {
                        if ui.selectable_label(self.tela == t, nome).clicked() {
                            self.tela = t;
                        }
                    }
                });
            });
        });
        egui::Panel::bottom("estado").show(ui, |ui| self.sessao.barra(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::both().show(ui, |ui| match self.tela {
                Tela::Inicial => {
                    if self.inicial.ui(ui, &mut self.sessao) {
                        self.tela = if self.sessao.tem_modelo() {
                            Tela::Modelo
                        } else {
                            Tela::Postos
                        };
                    }
                }
                Tela::Postos => self.postos.ui(ui, &mut self.sessao),
                Tela::Modelo => self.modelo.ui(ui, &mut self.sessao),
                Tela::Simulacao => self.simulacao.ui(ui, &mut self.sessao),
                Tela::Custos => self.custos.ui(ui, &mut self.sessao),
                Tela::Planos => self.planos.ui(ui, &mut self.sessao),
                Tela::OitoD => self.oito_d.ui(ui, &mut self.sessao),
                Tela::Cep => self.cep.ui(ui, &mut self.sessao),
            });
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}
