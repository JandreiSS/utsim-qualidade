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

/// A cor do selo "Simulado" (dados do modelo, não da fábrica).
pub const SIMULADO: egui::Color32 = AMBAR;

/// O cabeçalho igual em todas as telas: o título, o selo da origem dos dados (quando a tela
/// tem uma só) e uma linha sobre o que a tela faz.
pub fn cabecalho(
    ui: &mut egui::Ui,
    titulo: &str,
    explicacao: &str,
    selo: Option<(&str, egui::Color32)>,
) {
    ui.horizontal(|ui| {
        ui.heading(titulo);
        if let Some((texto, cor)) = selo {
            egui::Frame::new()
                .stroke(egui::Stroke::new(1.0, cor))
                .corner_radius(4)
                .inner_margin(egui::Margin::symmetric(6, 1))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(texto.to_uppercase())
                            .small()
                            .strong()
                            .color(cor),
                    );
                });
        }
    });
    ui.label(egui::RichText::new(explicacao).color(ui.visuals().weak_text_color()));
    ui.add_space(6.0);
}

/// O estado vazio de uma tela: o que fazer primeiro, num quadro discreto.
pub fn primeiro_passo(ui: &mut egui::Ui, texto: &str) {
    ui.add_space(8.0);
    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_max_width(640.0);
            ui.label(
                egui::RichText::new(crate::texto::tx("comum-primeiro_passo").to_uppercase())
                    .small()
                    .strong()
                    .color(ui.visuals().weak_text_color()),
            );
            ui.label(texto);
        });
}
