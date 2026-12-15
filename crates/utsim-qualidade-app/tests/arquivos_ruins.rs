//! Nenhum arquivo ruim derruba o app: a configuração corrompida, a unidade com uma operação
//! ilegível e com registros de tipo errado em todas as coleções, o manifesto corrompido ou
//! de formato mais novo, o modelo do projeto corrompido, a gravação do gêmeo cortada ou
//! estragada e o CSV da importação com linhas quebradas. Em cada caso o app segue aberto,
//! toda tela desenha, e o Início diz qual arquivo, qual o problema e o que fazer. Com
//! `UTSIM_CAPTURAS=<pasta>` o Início com os avisos vai para `qualidade_arquivos_ruins.png`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use eframe::egui::{self, Context, vec2};
use serde_json::json;
use utsim_posto::Posto;
use utsim_qualidade_app::nc::NaoConformidade;
use utsim_qualidade_app::{App, Tela, arquivos};
use utsim_ui_tema::captura::Captura;

const TELAS: [Tela; 24] = [
    Tela::Inicial,
    Tela::Postos,
    Tela::Modelo,
    Tela::Ferramentas,
    Tela::Simulacao,
    Tela::Custos,
    Tela::Planos,
    Tela::OitoD,
    Tela::Cep,
    Tela::Nc,
    Tela::Acoes,
    Tela::Instrumentos,
    Tela::Pfmea,
    Tela::Producao,
    Tela::Remessas,
    Tela::Lote,
    Tela::Auditorias,
    Tela::Revisoes,
    Tela::Qualificacoes,
    Tela::Controles,
    Tela::Importar,
    Tela::Aprovadores,
    Tela::Analise,
    Tela::Copias,
];

/// As coleções que o app lê, para gravar nelas um registro que não se lê.
const COLECOES: [&str; 24] = [
    "postos",
    "nao_conformidades",
    "oito_d",
    "plano_controle",
    "plano_inspecao",
    "cep_limites",
    "cep_medicoes",
    "pfmea",
    "producao",
    "producao_gemeo",
    "expedicao",
    "recebimento",
    "auditorias",
    "auditoria_frequencias",
    "qualificacoes",
    "instrumentos",
    "revisoes",
    "aprovadores",
    "aprovacoes",
    "analises_criticas",
    "custos_qualidade",
    "pessoas",
    "modelos",
    "acesso",
];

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

/// Desenha cada tela duas vezes; devolve as que caíram, com a mensagem.
fn telas_que_caem(app: &mut App) -> Vec<String> {
    let ctx = egui::Context::default();
    let mut caiu = Vec::new();
    for t in TELAS {
        app.tela = t;
        let r = catch_unwind(AssertUnwindSafe(|| {
            texto(app, &ctx);
            texto(app, &ctx);
        }));
        if let Err(e) = r {
            let m = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            caiu.push(format!("{t:?}: {m}"));
        }
    }
    caiu
}

/// Uma unidade com um pouco de tudo e, em cada coleção, um registro de tipo errado.
fn unidade_estragada(dir: &Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let torno = u
        .gravar_posto(&Posto {
            nome: "Torno CNC".into(),
            objeto: Some("torno".into()),
            ..Posto::default()
        })
        .unwrap();
    u.gravar(
        "nao_conformidades",
        "",
        &NaoConformidade {
            data: "2026-12-01".into(),
            defeito: "Rebarba".into(),
            quantidade: 3,
            posto: torno,
            ..NaoConformidade::default()
        },
    )
    .unwrap();
    // A gravação do gêmeo cortada no meio.
    std::fs::write(
        dir.join("unidade").join("cortada.gemeo.ron"),
        "(header: (modelo: \"x",
    )
    .unwrap();
    u.gravar(
        "producao_gemeo",
        "",
        &json!({ "caminho": "cortada.gemeo.ron" }),
    )
    .unwrap();
    for c in COLECOES {
        u.gravar(
            c,
            "ruim",
            &json!({ "id": 5, "nome": [1, 2], "data": {"x": true}, "quantidade": "muitas",
                     "posto": 3.5, "documentos": "todos", "mes": 202611 }),
        )
        .unwrap();
        u.gravar(c, "texto", &json!("só um texto")).unwrap();
    }
    // Uma operação cortada e um arquivo que nem é JSON na pasta das operações.
    let ops = dir.join("unidade").join("ops");
    std::fs::write(ops.join("zz-cortada.json"), "{\"id\": \"abc\", \"col").unwrap();
    std::fs::write(ops.join("zz-lixo.json"), [0xff_u8, 0xfe, 0x00, 0x41]).unwrap();
    app.sessao.mudou();
    // Reabre, para ler a pasta como quem chega.
    let raiz = dir.join("unidade");
    assert!(app.sessao.abrir(&raiz, "Bruno"));
    app
}

#[test]
fn a_unidade_estragada_abre_e_toda_tela_desenha() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade_estragada(dir.path());
    let caiu = telas_que_caem(&mut app);
    assert!(caiu.is_empty(), "{caiu:#?}");

    // Os problemas: as duas operações e os registros que não se leem.
    let p = arquivos::problemas(&app.sessao);
    let ops: Vec<_> = p.iter().filter(|x| x.arquivo.contains("zz-")).collect();
    assert_eq!(ops.len(), 2, "{p:#?}");
    let regs = p
        .iter()
        .find(|x| x.arquivo.starts_with("nao_conformidades"))
        .expect("a coleção das NC");
    assert!(regs.problema.contains('2'), "{regs:?}");
    // A NC boa continua lá.
    assert_eq!(utsim_qualidade_app::nc::lista(&app.sessao).len(), 1);

    // O Início diz o que fazer.
    app.tela = Tela::Inicial;
    let ctx = egui::Context::default();
    let t = texto(&mut app, &ctx);
    assert!(t.contains("Arquivos com problema"), "{t}");
    assert!(t.contains("zz-cortada.json"), "{t}");

    // Trazer as medições e ler a produção com a gravação cortada: erro dito, sem cair.
    let r = utsim_qualidade_app::medicoes_gemeo::trazer(&mut app.sessao);
    if let Ok(x) = r {
        assert!(
            x.erros.iter().any(|e| e.contains("cortada.gemeo.ron")),
            "{:?}",
            x.erros
        );
    }

    if let Some(c) = std::env::var_os("UTSIM_CAPTURAS") {
        let c = std::path::PathBuf::from(c);
        std::fs::create_dir_all(&c).unwrap();
        let mut cap = Captura::new(Context::default(), vec2(1300.0, 1150.0));
        let img = cap.imagem(3, |ui| app.draw(ui));
        img.salvar_png(&c.join("qualidade_arquivos_ruins.png"))
            .unwrap();
    }
    utsim_idiomas::definir_nesta_thread(None);
}

#[test]
fn a_configuracao_corrompida_nao_impede_de_abrir() {
    let dir = tempfile::tempdir().unwrap();
    for lixo in ["{ \"recentes\": [", "não é json", "", "{\"recentes\": 5}"] {
        std::fs::write(dir.path().join("cfg.json"), lixo).unwrap();
        let mut app = App::new(Some(dir.path().join("cfg.json")));
        assert!(telas_que_caem(&mut app).is_empty(), "{lixo}");
        assert!(app.sessao.criar(&dir.path().join("u"), "Fábrica", "Ana"));
        let _ = std::fs::remove_dir_all(dir.path().join("u"));
    }
}

#[test]
fn o_manifesto_ruim_e_dito_e_o_app_segue() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    let raiz = dir.path().join("u");
    assert!(app.sessao.criar(&raiz, "Fábrica", "Ana"));
    let manifesto = raiz.join("unidade.json");
    for lixo in [
        "{\"nome\": ".to_string(),
        std::fs::read_to_string(&manifesto)
            .unwrap()
            .replace("\"formato\": 1", "\"formato\": 99"),
    ] {
        std::fs::write(&manifesto, &lixo).unwrap();
        assert!(!app.sessao.abrir(&raiz, "Ana"), "{lixo}");
        assert!(app.sessao.mensagem.contains("unidade.json") || lixo.contains("99"));
        assert!(telas_que_caem(&mut app).is_empty());
    }
    utsim_idiomas::definir_nesta_thread(None);
}

#[test]
fn o_modelo_e_o_csv_ruins_nao_derrubam() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(app.sessao.criar(&dir.path().join("u"), "Fábrica", "Ana"));
    for (nome, lixo) in [
        ("cortado.ron", "(version: 1, objects: [(id: \"a\""),
        ("novo.ron", "(version: 999, objects: [])"),
        ("vazio.ron", ""),
    ] {
        let p = dir.path().join(nome);
        std::fs::write(&p, lixo).unwrap();
        app.projeto.usar(p.display().to_string());
        assert!(telas_que_caem(&mut app).is_empty(), "{nome}");
    }
    app.projeto.largar();
    for csv in [
        "",
        "\u{feff}",
        "nome;linha\n\"aberta;1\n",
        "a,b,c\n1\n2,3,4,5,6\n\u{0}\u{0}",
        "característica;data;valor\nDiâmetro;ontem;abc\n",
    ] {
        app.importar.carregar(csv);
        app.tela = Tela::Importar;
        assert!(telas_que_caem(&mut app).is_empty(), "{csv:?}");
    }
}
