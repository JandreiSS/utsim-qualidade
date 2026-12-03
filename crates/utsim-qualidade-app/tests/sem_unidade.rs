//! Sem unidade (só quando a unidade em branco da abertura não pôde ser criada), as telas
//! não mostram "abra uma unidade": o app volta ao Início, que oferece abrir ou criar uma.

use eframe::egui;
use utsim_qualidade_app::{App, Tela};

fn texto(app: &mut App, ctx: &egui::Context) -> String {
    let mut saida = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
    saida.textures_delta.clear();
    let mut t = String::new();
    for c in &saida.shapes {
        if let egui::epaint::Shape::Text(x) = &c.shape {
            t.push_str(x.galley.text());
            t.push('\n');
        }
    }
    t
}

#[test]
fn sem_unidade_volta_ao_inicio() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    // O app abre com a unidade em branco.
    assert!(app.sessao.unidade.is_some());
    app.sessao.fechar();
    for tela in [
        Tela::Simulacao,
        Tela::Custos,
        Tela::Cep,
        Tela::Planos,
        Tela::Nc,
        Tela::OitoD,
        Tela::Postos,
        Tela::Ferramentas,
        Tela::Modelo,
    ] {
        app.tela = tela;
        let t = texto(&mut app, &ctx);
        assert_eq!(app.tela, Tela::Inicial, "{tela:?}");
        assert!(!t.contains("Abra uma unidade na tela"), "{tela:?}: {t}");
        let t = texto(&mut app, &ctx);
        assert!(t.contains("Nova unidade"), "{tela:?}: {t}");
    }
}
