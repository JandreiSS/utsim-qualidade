//! UTSim Qualidade (stage QS8 of `docs/plano_qualidade_e_seguranca.md`): postos de
//! trabalho da unidade e qualidade simulada de um modelo. Janela nativa (eframe/egui).

pub mod app;
pub mod cep;
pub mod comum;
pub mod custos;
pub mod modelo;
pub mod oito_d;
pub mod planos;
pub mod simulacao;

pub use app::{App, Tela};

pub const TITULO: &str = "UTSim Qualidade";
