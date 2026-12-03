//! Os limites congelados do CEP ligados ao modelo e ao nó: no projeto, a característica que
//! existe em dois nós guarda um limite por nó, a fase II usa o do nó escolhido e o estudo
//! avulso continua com os limites sem nó. Com `UTSIM_CAPTURAS=<pasta>` a tela vai para
//! `qualidade_cep_no.png`.

use eframe::egui::{self, Context, vec2};
use utsim_qualidade_app::cep::TelaCep;
use utsim_qualidade_app::projeto::Caracteristica;
use utsim_qualidade_app::{App, Tela};
use utsim_ui_tema::captura::Captura;

const DADOS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/qualidade/diametros.csv"
);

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

/// O CEP de um projeto cujo modelo mede o diâmetro no torno e na fresa.
fn projeto(dir: &std::path::Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    app.cep.modelo = "linha.ron".into();
    app.cep.caracteristicas = ["torno", "fresa"]
        .iter()
        .map(|o| Caracteristica {
            nome: "diametro".into(),
            objeto: o.to_string(),
        })
        .collect();
    app.cep.caracteristica = "diametro".into();
    app.cep.csv = DADOS.into();
    app.cep.subgrupo = 5;
    app
}

#[test]
fn um_limite_por_no() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = projeto(dir.path());
    // Dois nós medem o diâmetro: sem escolha, não há nó.
    assert_eq!(app.cep.nos_da_caracteristica(), ["torno", "fresa"]);
    assert_eq!(app.cep.no(), "");
    app.cep.objeto = "torno".into();
    assert_eq!(app.cep.no(), "torno");
    assert!(app.cep.importar(&mut app.sessao));
    assert!(app.cep.congelar(&mut app.sessao));
    let c = TelaCep::congelados(&app.sessao);
    assert_eq!(c.len(), 1);
    assert_eq!(
        (c[0].objeto.as_str(), c[0].modelo.as_str()),
        ("torno", "linha.ron")
    );
    assert_eq!(c[0].chave(), "diametro@torno");

    // A fresa ainda não tem limites: a fase II é recusada.
    app.cep.objeto = "fresa".into();
    assert!(app.cep.vigentes(&app.sessao).is_none());
    app.cep.csv2 = DADOS.into();
    assert!(!app.cep.calcular_fase2(&mut app.sessao));
    // Congelados para a fresa, os dois convivem.
    assert!(app.cep.importar(&mut app.sessao));
    assert!(app.cep.congelar(&mut app.sessao));
    assert_eq!(TelaCep::congelados(&app.sessao).len(), 2);
    assert_eq!(app.cep.vigentes(&app.sessao).unwrap().objeto, "fresa");
    assert!(app.cep.calcular_fase2(&mut app.sessao));
    app.cep.objeto = "torno".into();
    assert_eq!(app.cep.vigentes(&app.sessao).unwrap().objeto, "torno");

    // Sem projeto (estudo avulso), os limites sem nó; com só os de nó, nenhum vale.
    app.cep.modelo.clear();
    assert_eq!(app.cep.no(), "");
    assert!(app.cep.vigentes(&app.sessao).is_none());
    assert!(app.cep.importar(&mut app.sessao));
    assert!(app.cep.congelar(&mut app.sessao));
    let r = app.cep.vigentes(&app.sessao).unwrap();
    assert!(r.objeto.is_empty() && r.modelo.is_empty());
    assert_eq!(TelaCep::congelados(&app.sessao).len(), 3);
}

#[test]
fn a_tela_mostra_o_no() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = projeto(dir.path());
    app.tela = Tela::Cep;
    // O projeto do app é o modelo de exemplo, copiado para a unidade; a lista de
    // características ganha a fresa depois que o projeto a preenche.
    let raiz = app.sessao.unidade.as_ref().unwrap().raiz().to_path_buf();
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/inspecao_e_retrabalho.ron"
        ),
        raiz.join("linha.ron"),
    )
    .unwrap();
    app.projeto.usar("linha.ron");
    quadro(&mut app, &ctx);
    app.cep.caracteristicas = ["torno", "fresa"]
        .iter()
        .map(|o| Caracteristica {
            nome: "diametro".into(),
            objeto: o.to_string(),
        })
        .collect();
    app.cep.caracteristica = "diametro".into();
    app.cep.objeto = "torno".into();
    assert!(app.cep.importar(&mut app.sessao));
    assert!(app.cep.congelar(&mut app.sessao));
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Nó:"), "{texto}");
    assert!(texto.contains("Limites do nó torno"), "{texto}");

    let mut cap = Captura::new(Context::default(), vec2(1440.0, 900.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_cep_no.png")).unwrap();
    }
}
