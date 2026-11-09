//! Aba "Modelo" do UTSim Qualidade sem janela: abre o modelo, desenha, resume por nó.

use std::time::{Duration, Instant};

use eframe::egui;
use utsim_qualidade_app::{App, Tela};

fn quadros(app: &mut App, ctx: &egui::Context, n: usize) {
    for _ in 0..n {
        let mut saida = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
        saida.textures_delta.clear();
    }
}

#[test]
fn aba_modelo_abre_edita_e_resume() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    let m = dir.path().join("linha.ron");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/inspecao_e_retrabalho.ron"
        ),
        &m,
    )
    .unwrap();

    app.tela = Tela::Modelo;
    quadros(&mut app, &ctx, 2);
    app.modelo.abrir(&m, "Ana").unwrap();
    assert!(app.modelo.pode_editar());
    app.modelo.selecionar("inspecao");
    quadros(&mut app, &ctx, 3);

    app.modelo.editar("inspection.detect", "0,75").unwrap();
    app.modelo.gravar().unwrap();
    quadros(&mut app, &ctx, 2);

    // O resumo simulado chega do fio de trabalho, com defeitos por nó.
    let limite = Instant::now() + Duration::from_secs(120);
    while app.modelo.trabalho.ocupado() {
        assert!(Instant::now() < limite, "o resumo não terminou a tempo");
        quadros(&mut app, &ctx, 1);
        std::thread::sleep(Duration::from_millis(50));
    }
    let r = app
        .modelo
        .trabalho
        .ok()
        .unwrap_or_else(|| panic!("erro: {:?}", app.modelo.trabalho.erro()));
    assert!(r.contains_key(""));
    assert!(
        r.contains_key("torno"),
        "{:?}",
        r.keys().collect::<Vec<_>>()
    );
    app.modelo.fechar();
}
