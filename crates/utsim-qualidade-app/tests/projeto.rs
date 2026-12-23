//! O projeto do app: um modelo escolhido uma vez vale para a Simulação, o Custo da
//! qualidade, o CEP e os Planos; abrir um modelo na tela Modelo também o escolhe; e
//! "Trabalhar sem modelo" volta ao estudo avulso. O Início oferece o estudo avulso.

use eframe::egui;
use utsim_posto::Posto;
use utsim_qualidade_app::{App, Tela};

const MODELO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/inspecao_e_retrabalho.ron"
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

#[test]
fn o_projeto_vale_para_todas_as_telas_de_analise() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert_eq!(app.tela, Tela::Inicial);
    assert!(app.projeto.avulso());
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Estudo avulso"), "{texto}");

    // Sem projeto, as telas que rodam o modelo dizem onde escolhê-lo.
    app.tela = Tela::Simulacao;
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("PROJETO"), "{texto}");
    assert!(
        texto.contains("Esta parte roda o modelo do projeto"),
        "{texto}"
    );

    // Escolhido uma vez, o modelo vale para as quatro telas, e o CEP já lista as
    // características medidas dele.
    app.projeto.usar(MODELO);
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("PROJETO SIMULADO"), "{texto}");
    assert!(
        texto.contains("O modelo tem 1 característica medida."),
        "{texto}"
    );
    for m in [
        &app.simulacao.modelo,
        &app.custos.modelo,
        &app.planos.modelo,
        &app.cep.modelo,
    ] {
        assert_eq!(m, MODELO);
    }
    assert_eq!(app.cep.caracteristicas.len(), 1);
    assert_eq!(app.cep.caracteristicas[0].nome, "diametro");
    assert_eq!(app.cep.caracteristicas[0].objeto, "torno");
    // Com uma característica só, ela já vem escolhida.
    assert_eq!(app.cep.caracteristica_modelo, "diametro");
    app.tela = Tela::Cep;
    let texto = quadro(&mut app, &ctx);
    assert!(
        !texto.contains("Esta parte roda o modelo do projeto"),
        "{texto}"
    );

    // Trabalhar sem modelo volta ao estudo avulso em todas as telas.
    app.projeto.largar();
    quadro(&mut app, &ctx);
    assert!(app.simulacao.modelo.is_empty());
    assert!(app.cep.modelo.is_empty());
    assert!(app.cep.caracteristicas.is_empty());
}

#[test]
fn abrir_na_tela_modelo_escolhe_o_projeto() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    let m = dir.path().join("unidade").join("linha.ron");
    std::fs::copy(MODELO, &m).unwrap();
    app.modelo.abrir(&m, "Ana").unwrap();
    app.tela = Tela::Modelo;
    quadro(&mut app, &ctx);
    // Dentro da pasta da unidade, o caminho fica relativo a ela.
    assert_eq!(app.projeto.modelo, "linha.ron");
    assert_eq!(app.custos.modelo, "linha.ron");
    app.modelo.fechar();
}

#[test]
fn um_modelo_so_nos_postos_vira_o_projeto() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    for nome in ["Torno", "Inspeção"] {
        app.sessao
            .unidade
            .as_mut()
            .unwrap()
            .gravar_posto(&Posto {
                nome: nome.into(),
                modelo: Some("linha.ron".into()),
                ..Posto::default()
            })
            .unwrap();
    }
    app.projeto.sugerir(app.sessao.unidade.as_ref());
    assert_eq!(app.projeto.modelo, "linha.ron");
    // Com dois modelos diferentes, nada é escolhido sozinho.
    let mut outro = utsim_qualidade_app::projeto::Projeto::default();
    app.sessao
        .unidade
        .as_mut()
        .unwrap()
        .gravar_posto(&Posto {
            nome: "Prensa".into(),
            modelo: Some("outra.ron".into()),
            ..Posto::default()
        })
        .unwrap();
    outro.sugerir(app.sessao.unidade.as_ref());
    assert!(outro.avulso());
}
