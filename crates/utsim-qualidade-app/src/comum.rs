//! Pequenos campos usados pelas telas de qualidade.

use eframe::egui;

pub const VERMELHO: egui::Color32 = egui::Color32::from_rgb(230, 90, 80);
pub const AMBAR: egui::Color32 = egui::Color32::from_rgb(230, 160, 40);

/// Campo de texto de uma linha com rótulo.
pub use utsim_ui_tema::campos::texto_com_rotulo as campo;

/// Número opcional: caixa para ligar e valor ao lado.
pub fn opcional(ui: &mut egui::Ui, rotulo: &str, v: &mut Option<f64>) {
    utsim_ui_tema::campos::numero_opcional(ui, rotulo, v, None);
}
