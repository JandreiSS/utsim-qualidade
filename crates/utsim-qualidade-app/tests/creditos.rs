//! A janela Créditos do app: a lista gerada das bibliotecas se lê inteira, toda biblioteca
//! tem licença, endereço e texto, e o botão no pé da barra abre a janela. Com
//! `UTSIM_CAPTURAS=<pasta>` ela vai para `qualidade_creditos.png`.

use eframe::egui::{Context, vec2};
use utsim_qualidade_app::{App, app::CREDITOS};
use utsim_ui_tema::captura::Captura;
use utsim_ui_tema::creditos;

#[test]
fn a_lista_das_bibliotecas() {
    let v = creditos::ler(CREDITOS).unwrap();
    assert!(v.len() > 100, "{}", v.len());
    for c in &v {
        assert!(!c.licenca.is_empty(), "{}: sem licença", c.nome);
        assert!(c.endereco.starts_with("http"), "{}: {}", c.nome, c.endereco);
        assert!(!c.textos.is_empty(), "{}: sem o texto", c.nome);
        assert!(!c.nome.starts_with("utsim-"), "{}", c.nome);
    }
    for nome in ["egui", "eframe", "zip"] {
        assert!(v.iter().any(|c| c.nome == nome), "{nome}");
    }
}

#[test]
fn a_janela_no_app() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(app.sessao.criar(&dir.path().join("u"), "Fábrica", "Ana"));
    let mut cap = Captura::new(Context::default(), vec2(1300.0, 760.0));
    cap.imagem(2, |ui| app.draw(ui));
    assert!(!app.creditos.aberta());
    app.creditos.abrir();
    let img = cap.imagem(20, |ui| app.draw(ui));
    assert!(app.creditos.aberta());
    if let Some(c) = std::env::var_os("UTSIM_CAPTURAS") {
        img.salvar_png(&std::path::PathBuf::from(c).join("qualidade_creditos.png"))
            .unwrap();
    }
    utsim_idiomas::definir_nesta_thread(None);
}
