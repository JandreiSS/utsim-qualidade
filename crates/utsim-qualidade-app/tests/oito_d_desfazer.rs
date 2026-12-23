//! O rascunho do 8D aberto acompanha o Desfazer e o Refazer da unidade.

use eframe::egui;
use utsim_qualidade_app::{App, Tela};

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

fn titulo(app: &App) -> String {
    app.oito_d.atual.as_ref().unwrap().titulo.clone()
}

#[test]
fn desfazer_recarrega_o_8d_aberto_e_avisa_quando_ha_rascunho() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Bia")
    );
    app.tela = Tela::OitoD;
    app.oito_d.novo("");
    app.oito_d.atual.as_mut().unwrap().titulo = "Rebarba".into();
    assert!(app.oito_d.gravar(&mut app.sessao));
    app.oito_d.atual.as_mut().unwrap().titulo = "Rebarba na tampa".into();
    assert!(app.oito_d.gravar(&mut app.sessao));
    quadro(&mut app, &ctx);

    // Sem rascunho: o Desfazer volta o gravado e a tela recarrega.
    app.sessao.desfazer();
    quadro(&mut app, &ctx);
    assert_eq!(titulo(&app), "Rebarba");
    assert!(!app.oito_d.tem_mudancas());
    assert!(!app.oito_d.conflito);

    // Com rascunho: o Refazer muda o gravado, o rascunho fica e a tela avisa.
    app.oito_d.atual.as_mut().unwrap().titulo = "Rebarba e risco".into();
    app.sessao.refazer();
    let texto = quadro(&mut app, &ctx);
    assert_eq!(titulo(&app), "Rebarba e risco");
    assert!(app.oito_d.conflito);
    assert!(texto.contains("Recarregar o gravado"), "{texto}");
    // Gravar de propósito tira o aviso.
    assert!(app.oito_d.gravar(&mut app.sessao));
    assert!(!quadro(&mut app, &ctx).contains("Recarregar o gravado"));

    // O Desfazer da criação: o 8D sai da unidade, a tela volta à lista e não o grava de novo.
    for _ in 0..3 {
        app.sessao.desfazer();
    }
    quadro(&mut app, &ctx);
    quadro(&mut app, &ctx);
    assert!(app.oito_d.atual.is_none());
    assert!(utsim_qualidade_app::oito_d::TelaOitoD::lista(&app.sessao).is_empty());
}
