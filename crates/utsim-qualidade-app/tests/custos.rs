//! Tela do custo da qualidade sem janela: contexto egui sem renderizador.

use std::time::{Duration, Instant};

use eframe::egui;
use utsim_qualidade_app::custos::TelaCustos;
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::custos::Categoria;

fn quadro(app: &mut App, ctx: &egui::Context) -> String {
    let mut saida = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
    saida.textures_delta.clear();
    let mut texto = String::new();
    for c in &saida.shapes {
        if let egui::epaint::Shape::Text(t) = &c.shape {
            texto.push_str(t.galley.text());
            texto.push('\n');
        }
    }
    texto
}

#[test]
fn custo_da_qualidade_roda_e_grava_lancamento() {
    let modelo = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/inspecao_e_retrabalho.ron"
    );
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    app.tela = Tela::Custos;
    app.custos.modelo = modelo.to_string();
    app.custos.replicacoes = 3;

    app.custos.novo.categoria = Some(Categoria::Prevencao);
    app.custos.novo.descricao = "Treinamento".into();
    app.custos.novo.valor = 500.0;
    assert!(app.custos.lancar(&mut app.sessao));
    assert_eq!(TelaCustos::lancamentos(&app.sessao).len(), 1);

    app.custos.rodar(&mut app.sessao);
    assert!(app.custos.trabalho.ocupado());
    let limite = Instant::now() + Duration::from_secs(180);
    while app.custos.trabalho.ocupado() {
        assert!(Instant::now() < limite, "o cálculo não terminou a tempo");
        quadro(&mut app, &ctx);
        std::thread::sleep(Duration::from_millis(50));
    }
    let r = app
        .custos
        .trabalho
        .ok()
        .unwrap_or_else(|| panic!("erro: {:?}", app.custos.trabalho.erro()));
    assert_eq!(r.por_categoria.len(), 4);
    assert_eq!(r.replicacoes.len(), 3);
    assert_eq!(r.lancamentos.get(&Categoria::Prevencao), Some(&500.0));
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Origem: Simulado"));
    assert!(texto.contains("Falha interna"));
    assert!(texto.contains("Treinamento"));
}
