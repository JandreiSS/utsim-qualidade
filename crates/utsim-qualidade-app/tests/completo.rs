//! O relatório completo da unidade: a capa e o resumo, as seções escolhidas, as omitidas no
//! fim e os arquivos gravados. Com `UTSIM_CAPTURAS=<pasta>` a janela e os arquivos ficam lá.

mod exemplo;

use eframe::egui::{Context, vec2};
use utsim_ferramentas::relatorios::Block;
use utsim_idiomas::{Idioma, definir_nesta_thread};
use utsim_qualidade_app::App;
use utsim_qualidade_app::app::Tela;
use utsim_qualidade_app::completo::{self, Secao};
use utsim_ui_tema::captura::Captura;

#[test]
fn unidade_cheia_leva_todas_as_secoes() {
    definir_nesta_thread(Some(Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = exemplo::cheia(&dir.path().join("cfg.json"), &dir.path().join("u"));
    let doc = completo::montar(&app).unwrap();
    let capa = doc.cover.as_ref().unwrap();
    assert!(capa.subtitle.starts_with("Eixos do Sul · de "));
    assert_eq!(capa.author, "Ana Souza");
    let titulos = doc.headings().join("\n");
    assert!(titulos.starts_with("Resumo para a direção\n1. Indicadores"));
    for (k, s) in Secao::TODAS.iter().enumerate() {
        let t = format!("{}. {}", k + 1, s.nome());
        assert!(titulos.contains(&t), "falta {t} em:\n{titulos}");
    }
    // Nada ficou de fora: não há a lista das omitidas.
    assert!(!titulos.contains("Fora deste relatório"));
    // O resumo cabe numa página: não quebra antes da primeira seção.
    let quebra = doc
        .blocks
        .iter()
        .position(|b| matches!(b, Block::PageBreak));
    let primeira = doc
        .blocks
        .iter()
        .position(|b| matches!(b, Block::Heading(t) if t.starts_with("1. ")));
    assert_eq!(quebra.map(|k| k + 1), primeira);

    // Uma seção tirada sai do meio e aparece no fim, e a numeração segue sem buraco.
    app.completo.escolhidas.remove(&Secao::Nc);
    let doc = completo::montar(&app).unwrap();
    let texto = doc.plain_text();
    assert!(texto.contains("2. 8D"));
    let fim = texto.split("Fora deste relatório").nth(1).unwrap();
    assert!(fim.contains("tiradas") && fim.contains("Não conformidades"));
    app.completo.escolhidas.insert(Secao::Nc);

    assert!(completo::exportar(&mut app));
    let pdf = app.completo.gravado.clone().unwrap();
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
    let html = std::fs::read_to_string(pdf.with_extension("html")).unwrap();
    assert!(html.contains("Eixos do Sul") && html.contains("Rasgo de chaveta largo"));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS").map(std::path::PathBuf::from) {
        std::fs::copy(&pdf, d.join("qualidade_completo.pdf")).unwrap();
        std::fs::copy(
            pdf.with_extension("html"),
            d.join("qualidade_completo.html"),
        )
        .unwrap();
        app.tela = Tela::Inicial;
        app.completo.aberta = true;
        let mut cap = Captura::new(Context::default(), vec2(1366.0, 768.0));
        // A janela aparece aos poucos: espera a animação acabar.
        for _ in 0..6 {
            cap.imagem(1, |ui| app.draw(ui));
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
        cap.imagem(4, |ui| app.draw(ui))
            .salvar_png(&d.join("qualidade_completo_janela.png"))
            .unwrap();
    }
    definir_nesta_thread(None);
}

#[test]
fn unidade_vazia_diz_o_que_faltou() {
    definir_nesta_thread(Some(Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(app.sessao.criar(&dir.path().join("u"), "Nova", "Ana"));
    let doc = completo::montar(&app).unwrap();
    assert_eq!(
        doc.headings(),
        ["Resumo para a direção", "Fora deste relatório"]
    );
    let texto = doc.plain_text();
    let fim = texto.split("Fora deste relatório").nth(1).unwrap();
    for s in Secao::TODAS {
        assert!(fim.contains(s.nome()), "{s:?}");
    }
    definir_nesta_thread(None);
}
