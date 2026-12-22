//! Todas as telas, numa unidade vazia e numa cheia ([`exemplo::cheia`]): nenhuma cai, e com
//! `UTSIM_REVISAO=<pasta>` cada uma vira `<pasta>/vazia_NN_Tela.png` e `cheia_NN_Tela.png`.
//! Com `UTSIM_EXEMPLO=<pasta>` a unidade cheia fica em `<pasta>/completa`.

mod exemplo;

use eframe::egui::{Context, vec2};
use utsim_qualidade_app::App;
use utsim_qualidade_app::teclado::ORDEM;
use utsim_ui_tema::captura::Captura;

fn todas(app: &mut App, nome: &str) {
    let mut cap = Captura::new(Context::default(), vec2(1366.0, 768.0));
    let pasta = std::env::var_os("UTSIM_REVISAO").map(std::path::PathBuf::from);
    for (k, t) in ORDEM.iter().enumerate() {
        app.tela = *t;
        let img = cap.imagem(3, |ui| app.draw(ui));
        if let Some(d) = &pasta {
            std::fs::create_dir_all(d).unwrap();
            img.salvar_png(&d.join(format!("{nome}_{k:02}_{t:?}.png")))
                .unwrap();
        }
    }
}

#[test]
fn vazia() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("u"), "Fábrica nova", "Ana")
    );
    todas(&mut app, "vazia");
    utsim_idiomas::definir_nesta_thread(None);
}

#[test]
fn cheia() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let raiz = std::env::var_os("UTSIM_EXEMPLO").map_or(dir.path().join("completa"), |d| {
        std::path::PathBuf::from(d).join("completa")
    });
    let mut app = exemplo::cheia(&dir.path().join("cfg.json"), &raiz);
    todas(&mut app, "cheia");
    utsim_idiomas::definir_nesta_thread(None);
}
