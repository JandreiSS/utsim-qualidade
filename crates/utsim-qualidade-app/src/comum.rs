//! Pequenos campos usados pelas telas de qualidade.

use eframe::egui;

pub const VERMELHO: egui::Color32 = egui::Color32::from_rgb(230, 90, 80);
pub const AMBAR: egui::Color32 = egui::Color32::from_rgb(230, 160, 40);

/// Campo de texto de uma linha com rótulo.
pub fn campo(ui: &mut egui::Ui, rotulo: &str, texto: &mut String) {
    ui.horizontal(|ui| {
        ui.label(rotulo);
        ui.add(egui::TextEdit::singleline(texto).desired_width(f32::INFINITY));
    });
}

/// Número opcional: caixa para ligar e valor ao lado.
pub fn opcional(ui: &mut egui::Ui, rotulo: &str, v: &mut Option<f64>) {
    let mut ligado = v.is_some();
    ui.checkbox(&mut ligado, rotulo);
    match (ligado, v.is_some()) {
        (true, false) => *v = Some(0.0),
        (false, true) => *v = None,
        _ => {}
    }
    if let Some(x) = v {
        ui.add(egui::DragValue::new(x).speed(0.01));
    }
}
