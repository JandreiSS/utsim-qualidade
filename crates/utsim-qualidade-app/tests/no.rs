//! A unidade no nó: na tela Modelo, o nó escolhido mostra as linhas do plano de controle,
//! os limites congelados do CEP, as não conformidades e os 8D abertos que a unidade tem
//! dele (pelos postos ligados ao nó e pelas características dele), e cada parte abre a
//! tela dela. Com `UTSIM_CAPTURAS=<pasta>` a tela vai para `qualidade_no.png`.

use std::time::{Duration, Instant};

use eframe::egui::{self, Context, vec2};
use utsim_posto::Posto;
use utsim_qualidade_app::cep::{LIMITES, LimitesCongelados};
use utsim_qualidade_app::nc::NaoConformidade;
use utsim_qualidade_app::no::{self, Ir};
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::oito_d::{COLECAO, OitoD, Tarefa};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_ui_tema::captura::Captura;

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

/// Uma unidade com o modelo de exemplo, o posto Torno ligado ao nó `torno` e, do nó: uma
/// linha do plano, os limites do diâmetro, duas NC (uma encerrada) e um 8D aberto; e coisas
/// de outro nó que não podem aparecer.
fn unidade(dir: &std::path::Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let raiz = app.sessao.unidade.as_ref().unwrap().raiz().to_path_buf();
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/inspecao_e_retrabalho.ron"
        ),
        raiz.join("linha.ron"),
    )
    .unwrap();
    let u = app.sessao.unidade.as_mut().unwrap();
    let torno = u
        .gravar_posto(&Posto {
            nome: "Torno CNC".into(),
            modelo: Some("linha.ron".into()),
            objeto: Some("torno".into()),
            ..Posto::default()
        })
        .unwrap();
    let outro = u
        .gravar_posto(&Posto {
            nome: "Montagem".into(),
            ..Posto::default()
        })
        .unwrap();
    for (posto, c) in [(&torno, "diametro"), (&outro, "torque")] {
        u.gravar(
            CONTROLE,
            "",
            &LinhaControle {
                posto: posto.clone(),
                caracteristica: c.into(),
                lie: Some(24.98),
                lse: Some(25.02),
                ..LinhaControle::default()
            },
        )
        .unwrap();
    }
    u.gravar(
        LIMITES,
        "",
        &LimitesCongelados {
            id: String::new(),
            caracteristica: "diametro".into(),
            dados: "diametro.csv".into(),
            hash: String::new(),
            congelado_em: "2026-11-20".into(),
            limites: utsim_quality::Limits::Fixed {
                center: 25.0,
                lcl: 24.99,
                ucl: 25.01,
            },
            modelo: String::new(),
            objeto: String::new(),
        },
    )
    .unwrap();
    // Limites da mesma característica guardados para outro nó não são do torno.
    u.gravar(
        LIMITES,
        "diametro@fresa",
        &LimitesCongelados {
            id: String::new(),
            caracteristica: "diametro".into(),
            dados: "fresa.csv".into(),
            hash: String::new(),
            congelado_em: "2026-11-21".into(),
            limites: utsim_quality::Limits::Fixed {
                center: 12.0,
                lcl: 11.99,
                ucl: 12.01,
            },
            modelo: "linha.ron".into(),
            objeto: "fresa".into(),
        },
    )
    .unwrap();
    for (titulo, p, encerrado) in [
        ("Rebarba no torno", &torno, ""),
        ("Torque baixo", &outro, ""),
        ("Antigo", &torno, "2026-11-01"),
    ] {
        u.gravar(
            COLECAO,
            "",
            &OitoD {
                titulo: titulo.into(),
                posto: p.clone(),
                aberto_em: "2026-11-01".into(),
                encerrado_em: encerrado.into(),
                contencao: vec![Tarefa {
                    acao: "Separar o lote".into(),
                    prazo: "2026-11-02".into(),
                    ..Default::default()
                }],
                ..OitoD::default()
            },
        )
        .unwrap();
    }
    app.sessao.mudou();
    for (objeto, defeito, encerrada) in [
        ("torno", "rebarba", false),
        ("torno", "risco", true),
        ("fresa", "furo", false),
    ] {
        app.nc.nova = NaoConformidade {
            data: "2026-12-01".into(),
            objeto: objeto.into(),
            defeito: defeito.into(),
            quantidade: 3,
            disposicao: utsim_qualidade_app::nc::Disposicao::Refugo,
            encerrada,
            ..NaoConformidade::default()
        };
        assert!(app.nc.registrar(&mut app.sessao));
    }
    app.tela = Tela::Modelo;
    app.modelo.abrir(&raiz.join("linha.ron"), "Ana").unwrap();
    app.modelo.selecionar("torno");
    app
}

#[test]
fn o_no_mostra_o_que_a_unidade_tem_dele() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = unidade(dir.path());

    let n = no::do_no(&app.sessao, &app.modelo, "torno");
    assert_eq!(n.postos, ["Torno CNC"]);
    assert_eq!(n.controle.len(), 1);
    assert_eq!(n.controle[0].caracteristica, "diametro");
    assert_eq!(n.limites.len(), 1);
    assert_eq!(n.ncs.len(), 2);
    assert_eq!(n.oito_d.len(), 1);
    assert_eq!(n.oito_d[0].titulo, "Rebarba no torno");

    // Outro nó não leva nada do torno.
    let fresa = no::do_no(&app.sessao, &app.modelo, "fresa");
    assert!(fresa.controle.is_empty() && fresa.oito_d.is_empty());
    // A fresa vê os limites guardados para ela, e o torno não.
    assert_eq!(fresa.limites.len(), 1);
    assert_eq!(fresa.limites[0].dados, "fresa.csv");
    assert_eq!(n.limites[0].dados, "diametro.csv");
    assert_eq!(fresa.ncs.len(), 1);

    // A faixa aparece a partir do segundo quadro (o primeiro abre o painel).
    quadro(&mut app, &ctx);
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("NA UNIDADE"), "{texto}");
    assert!(texto.contains("Torno CNC"), "{texto}");
    assert!(
        texto.contains("diametro, congelado em 2026-11-20"),
        "{texto}"
    );
    assert!(texto.contains("Rebarba no torno"), "{texto}");
    app.modelo.fechar();
}

#[test]
fn as_partes_abrem_as_telas() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    let n = no::do_no(&app.sessao, &app.modelo, "torno");
    // O pedido de abrir um 8D leva à tela 8D com ele aberto.
    let id = n.oito_d[0].id.clone();
    app.atender_nc(utsim_qualidade_app::nc::Pedido::AbrirOitoD(id));
    assert_eq!(app.tela, Tela::OitoD);
    assert_eq!(Ir::Tela(Tela::Planos), Ir::Tela(Tela::Planos));
    app.modelo.fechar();
}

#[test]
fn no_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 900.0));
    let limite = Instant::now() + Duration::from_secs(120);
    loop {
        let _ = cap.imagem(1, |ui| app.draw(ui));
        if !app.modelo.trabalho.ocupado() {
            break;
        }
        assert!(Instant::now() < limite, "o resumo não terminou a tempo");
        std::thread::sleep(Duration::from_millis(50));
    }
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_no.png")).unwrap();
    }
    app.modelo.fechar();
}
