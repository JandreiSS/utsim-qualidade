//! A janela: tela inicial, postos e simulação de qualidade.

use std::path::PathBuf;

use eframe::egui;

use std::sync::Arc;

use utsim_posto_ui::{
    FnSimular, Marca, Saida, Sessao, TelaFerramentas, TelaInicial, TelaModelo, TelaPostos,
};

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
    Ferramentas,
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
    pub ferramentas: TelaFerramentas,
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
            ferramentas: TelaFerramentas::nova(
                utsim_estudo::App::Qualidade,
                crate::identidade(),
                Some(FnSimular {
                    leituras: Arc::new(utsim_qualidade_core::estudo::leituras),
                    puxar: Arc::new(utsim_qualidade_core::estudo::puxar),
                    limites: Some(Arc::new(utsim_qualidade_core::estudo::limites)),
                }),
            ),
            simulacao: TelaSimulacao::default(),
            custos: TelaCustos::default(),
            planos: TelaPlanos::default(),
            oito_d: TelaOitoD::default(),
            cep: TelaCep::novo(),
        }
    }

    /// Atende o pedido da linha de comando (`--utsim-abrir`, seção 2.2 do plano de
    /// integração): o modelo no nó, ou os dados numa ferramenta.
    pub fn atender(&mut self, a: &utsim_posto_ui::Abrir) {
        match utsim_posto_ui::abrir::atender(
            a,
            &mut self.sessao,
            &mut self.modelo,
            &mut self.ferramentas,
        ) {
            Some(utsim_posto_ui::Destino::Modelo) => self.tela = Tela::Modelo,
            Some(utsim_posto_ui::Destino::Ferramentas) => self.tela = Tela::Ferramentas,
            None => {}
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
                    .selectable_label(self.tela == Tela::Inicial, "Início")
                    .clicked()
                {
                    self.tela = Tela::Inicial;
                }
                ui.add_enabled_ui(aberta, |ui| {
                    for (t, nome) in [
                        (Tela::Modelo, "Modelo"),
                        (Tela::Ferramentas, "Ferramentas"),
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
                // O modelo aberto pelo 3D, sem unidade: a aba Modelo continua ativa.
                if !aberta
                    && self.modelo.aberto()
                    && ui
                        .selectable_label(self.tela == Tela::Modelo, "Modelo")
                        .clicked()
                {
                    self.tela = Tela::Modelo;
                }
            });
        });
        egui::Panel::bottom("estado").show(ui, |ui| self.sessao.barra(ui));
        if let Some((modelo, objeto)) = self.modelo.pedido_ferramentas.take() {
            self.ferramentas.abrir_no(&modelo, &objeto);
            self.tela = Tela::Ferramentas;
        }
        if self.tela != Tela::Ferramentas {
            self.ferramentas.gravar_pendente(&mut self.sessao);
        }
        egui::CentralPanel::default().show(ui, |ui| {
            if self.tela == Tela::Ferramentas {
                // A tela tem as próprias barras de rolagem (lista e ferramenta).
                self.ferramentas.ui(ui, &mut self.sessao);
                return;
            }
            if self.tela == Tela::Inicial {
                self.abertura(ui);
                return;
            }
            egui::ScrollArea::both().show(ui, |ui| match self.tela {
                Tela::Inicial => {}
                Tela::Postos => self.postos.ui(ui, &mut self.sessao),
                Tela::Modelo => self.modelo.ui(ui, &mut self.sessao),
                Tela::Ferramentas => {}
                Tela::Simulacao => self.simulacao.ui(ui, &mut self.sessao),
                Tela::Custos => self.custos.ui(ui, &mut self.sessao),
                Tela::Planos => self.planos.ui(ui, &mut self.sessao),
                Tela::OitoD => self.oito_d.ui(ui, &mut self.sessao),
                Tela::Cep => self.cep.ui(ui, &mut self.sessao),
            });
        });
    }
}

impl App {
    /// A abertura: abrir ou criar a unidade, os recentes e onde fica salvo.
    fn abertura(&mut self, ui: &mut egui::Ui) {
        match self.inicial.ui(ui, &mut self.sessao, &MARCA) {
            Some(Saida::Aberta | Saida::Continuar) => {
                self.tela = if self.sessao.tem_modelo() {
                    Tela::Modelo
                } else {
                    Tela::Postos
                };
            }
            Some(Saida::Modelo(p)) => {
                let autor = self.sessao.config.autor.clone();
                match self.modelo.abrir(&p, &autor) {
                    Ok(()) => self.tela = Tela::Modelo,
                    Err(e) => self.sessao.falhar(e),
                }
            }
            Some(Saida::Acao(_)) | None => {}
        }
    }
}

/// O nome, a cor e o ícone do app na abertura (os mesmos do lançador).
pub const MARCA: Marca = Marca {
    nome: crate::TITULO,
    subtitulo: "Engenharia da qualidade",
    cor: egui::Color32::from_rgb(0x3A, 0x6E, 0xE0),
    icone: Some(crate::ICONE),
    modelo: "Abra um arquivo .ron do simulador para ver e editar a qualidade de cada nó.",
};

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        utsim_ui_tema::maximizar_no_inicio(ui.ctx());
        self.draw(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.ferramentas.gravar_pendente(&mut self.sessao);
    }
}
