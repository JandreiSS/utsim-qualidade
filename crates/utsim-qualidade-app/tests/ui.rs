//! Telas do UTSim Qualidade sem janela: contexto egui sem renderizador.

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
fn unidade_postos_e_simulacao() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg").join("qs.json")));
    quadros(&mut app, &ctx, 2);

    let raiz = dir.path().join("unidade");
    assert!(app.sessao.criar(&raiz, "Fábrica teste", "Ana"));
    app.tela = Tela::Postos;
    quadros(&mut app, &ctx, 2);
    // O autor fica lembrado em arquivo.
    let lembrado = utsim_posto_ui::Config::ler(&dir.path().join("cfg").join("qs.json"));
    assert_eq!(lembrado.autor, "Ana");

    // Importa os postos do modelo.
    let modelo = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/inspecao_e_retrabalho.ron"
    );
    app.postos.importar = modelo.to_string();
    app.postos.sugerir(&mut app.sessao);
    assert!(!app.postos.sugestoes.is_empty());
    for p in app.postos.sugestoes.clone() {
        app.sessao
            .unidade
            .as_mut()
            .unwrap()
            .gravar_posto(&p)
            .unwrap();
    }
    assert!(!app.sessao.unidade.as_ref().unwrap().postos().is_empty());
    quadros(&mut app, &ctx, 2);

    // Roda a simulação no fio de trabalho, com espera limitada.
    app.tela = Tela::Simulacao;
    app.simulacao.modelo = modelo.to_string();
    app.simulacao.replicacoes = 3;
    app.simulacao.rodar(&mut app.sessao);
    assert!(app.simulacao.trabalho.ocupado());
    let limite = Instant::now() + Duration::from_secs(120);
    while app.simulacao.trabalho.ocupado() {
        assert!(Instant::now() < limite, "a simulação não terminou a tempo");
        quadros(&mut app, &ctx, 1);
        std::thread::sleep(Duration::from_millis(50));
    }
    let r = app
        .simulacao
        .trabalho
        .ok()
        .unwrap_or_else(|| panic!("erro: {:?}", app.simulacao.trabalho.erro()));
    assert_eq!(r.replicacoes.len(), 3);
    assert!(!r.resumo.is_empty());
    quadros(&mut app, &ctx, 2);
}
