//! Rastrear um lote numa busca só: o recebimento, as medições do plano de controle com o
//! sinal ou a suspeita, as NC, os 8D delas e as contenções que citam o lote, numa linha do
//! tempo, com o relatório em HTML e PDF. Com `UTSIM_CAPTURAS=<pasta>` a tela vai para
//! `qualidade_rastreio.png` e o relatório para `qualidade_rastreio.pdf` (e `.html`).

use eframe::egui::{self, Context, vec2};
use utsim_posto::Posto;
use utsim_posto_ui::util::hoje;
use utsim_qualidade_app::acoes::Ir;
use utsim_qualidade_app::coleta::{self, ler_valores};
use utsim_qualidade_app::nc::{NaoConformidade, Origem};
use utsim_qualidade_app::rastreio::{self, Tipo, casa, rastrear};
use utsim_qualidade_app::remessas::{RECEBIMENTO, Recebimento};
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::oito_d::{self, OitoD, Tarefa};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_ui_tema::captura::Captura;

const DADOS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/qualidade/diametros.csv"
);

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

/// A unidade do teste de lotes (o L-0103 dá sinal nos subgrupos 3 e 4), com o recebimento
/// do L-0103, uma NC dele com 8D e outro 8D cuja contenção cita o lote em minúsculas.
fn com_lote(dir: &std::path::Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let posto = u
        .gravar_posto(&Posto {
            nome: "Torno CNC".into(),
            ..Posto::default()
        })
        .unwrap();
    let mut l = LinhaControle {
        posto: posto.clone(),
        caracteristica: "diametro".into(),
        lie: Some(49.9),
        lse: Some(50.1),
        carta: "xbarr".into(),
        tamanho_amostra: 5,
        reacao: "Parar e chamar a qualidade".into(),
        ..LinhaControle::default()
    };
    l.id = u.gravar(CONTROLE, "", &l).unwrap();
    u.gravar(
        RECEBIMENTO,
        "",
        &Recebimento {
            id: String::new(),
            data: "2026-12-01".into(),
            fornecedor: "Aços Sul".into(),
            lote: "L-0103".into(),
            pecas: 2000,
            documento: "NF 4411".into(),
        },
    )
    .unwrap();
    u.gravar(
        oito_d::COLECAO,
        "d7",
        &OitoD {
            id: "d7".into(),
            titulo: "Rebarba no furo".into(),
            posto: posto.clone(),
            aberto_em: "2026-12-02".into(),
            contencao: vec![Tarefa {
                acao: "Separar o l-0103 no estoque".into(),
                responsavel: "Bruno".into(),
                prazo: "2026-12-03".into(),
                ..Tarefa::default()
            }],
            ..OitoD::default()
        },
    )
    .unwrap();
    app.sessao.mudou();
    app.cep.csv = DADOS.to_string();
    app.cep.subgrupo = 5;
    app.cep.caracteristica = "diametro".into();
    assert!(app.cep.importar(&mut app.sessao));
    assert!(app.cep.congelar(&mut app.sessao));
    app.cep.cartoes.clear();
    for (lote, t) in [
        ("L-0101", "50,00 50,01 50,00 49,99 50,00"),
        ("L-0102", "50,01 50,00 50,02 50,00 50,01"),
        (
            "L-0103",
            "50,08 50,09 50,07 50,08 50,09 50,09 50,08 50,09 50,07 50,08",
        ),
    ] {
        coleta::lancar_lote(&mut app.sessao, &l, ler_valores(t).unwrap(), lote).unwrap();
    }
    // A NC do lote, com o 8D aberto a partir dela.
    app.nc.nova = NaoConformidade {
        data: "2026-12-02".into(),
        posto: posto.clone(),
        defeito: "Diâmetro acima".into(),
        quantidade: 40,
        origem: Origem::Interna,
        lote: "L-0103".into(),
        ..NaoConformidade::default()
    };
    assert!(app.nc.registrar(&mut app.sessao));
    let n = utsim_qualidade_app::nc::lista(&app.sessao)
        .into_iter()
        .find(|n| n.lote == "L-0103")
        .unwrap();
    let postos = app.sessao.unidade.as_ref().unwrap().postos();
    let mut d = utsim_qualidade_app::nc::oito_d_da_nc(&n, &postos);
    d.id = "d9".into();
    d.aberto_em = "2026-12-03".into();
    let u = app.sessao.unidade.as_mut().unwrap();
    u.gravar(oito_d::COLECAO, "d9", &d).unwrap();
    let mut n2 = n.clone();
    n2.oito_d = Some("d9".into());
    u.gravar(utsim_qualidade_core::nc::COLECAO, &n2.id, &n2)
        .unwrap();
    app.sessao.mudou();
    app.tela = Tela::Lote;
    app
}

#[test]
fn um_lote_numa_busca_so() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_lote(dir.path());
    assert!(casa(" L-0103 ", "l-0103"));
    assert!(casa("L-0103", "0103"));
    assert!(!casa("L-0103", " "));
    assert_eq!(rastreio::trecho("Separar o l-0103, já.", "0103"), "l-0103");
    assert_eq!(rastreio::trecho("nada", "L-9"), "L-9");

    let r = rastrear(&app.sessao, " l-0103 ");
    assert_eq!(r.busca, "l-0103");
    // Em ordem de data, e pelo tipo no mesmo dia.
    let chaves: Vec<(String, Tipo)> = r
        .ocorrencias
        .iter()
        .map(|o| (o.data.clone(), o.tipo))
        .collect();
    let mut ordenadas = chaves.clone();
    ordenadas.sort();
    assert_eq!(chaves, ordenadas);
    assert_eq!(
        [Tipo::Recebimento, Tipo::Medicao, Tipo::Nc, Tipo::OitoD].map(|t| r.de(t)),
        [1, 1, 1, 2],
        "{:#?}",
        r.ocorrencias
    );
    // As contenções: a do 8D d7, que cita o lote, e a segregação do 8D da NC.
    assert_eq!(r.de(Tipo::Contencao), 2, "{:#?}", r.ocorrencias);
    assert_eq!(r.ocorrencias[0].tipo, Tipo::Recebimento);
    let med = r
        .ocorrencias
        .iter()
        .find(|o| o.tipo == Tipo::Medicao)
        .unwrap();
    assert_eq!(med.situacao, "sinal no subgrupo 3");
    assert!(med.alerta);
    assert_eq!(med.data, hoje());
    assert_eq!(med.onde, "Torno CNC · diametro");
    let nc = r.ocorrencias.iter().find(|o| o.tipo == Tipo::Nc).unwrap();
    assert_eq!(nc.o_que, "Diâmetro acima: 40 peças (Interna)");
    assert_eq!(nc.situacao, "aberta, disposição a decidir");
    let rec = &r.ocorrencias[0];
    assert_eq!(
        (rec.onde.as_str(), rec.o_que.as_str(), rec.situacao.as_str()),
        ("Aços Sul", "2.000 peças recebidas", "NF 4411")
    );
    let c7 = r
        .ocorrencias
        .iter()
        .find(|o| o.tipo == Tipo::Contencao && o.id == "d7")
        .unwrap();
    assert_eq!(c7.situacao, "pendente com Bruno");
    assert_eq!(r.lotes(), ["L-0103"]);
    assert!(r.alertas() >= 5);

    // Parte do número acha os três lotes; os outros dois lançamentos ficam sem sinal.
    let r = rastrear(&app.sessao, "L-010");
    assert_eq!(r.lotes(), ["L-0101", "L-0102", "L-0103"]);
    let sem: Vec<&str> = r
        .ocorrencias
        .iter()
        .filter(|o| o.tipo == Tipo::Medicao && !o.alerta)
        .map(|o| o.situacao.as_str())
        .collect();
    assert_eq!(sem, ["sem sinal", "sem sinal"]);
    assert!(rastrear(&app.sessao, "X-9").ocorrencias.is_empty());
    assert!(rastrear(&app.sessao, "  ").ocorrencias.is_empty());

    // A tela mostra a linha do tempo, e "Abrir" leva ao 8D.
    let ctx = egui::Context::default();
    let t = texto(&mut app, &ctx);
    assert!(t.contains("Digite um lote"), "{t}");
    app.rastreio.busca = "L-0103".into();
    let t = texto(&mut app, &ctx);
    assert!(t.contains("Rastrear lote"), "{t}");
    assert!(t.contains("sinal no subgrupo 3"), "{t}");
    assert!(t.contains("Separar o l-0103 no estoque"), "{t}");
    assert!(t.contains("pedem atenção"), "{t}");

    // O relatório: os números e a linha do tempo.
    let doc = rastreio::documento(&r_de(&app), "Fábrica", "2026-12-04");
    assert_eq!(doc.title, "Rastreio do lote L-0103");
    let txt = doc.plain_text();
    assert!(txt.contains("Linha do tempo"), "{txt}");
    assert!(txt.contains("NF 4411"), "{txt}");
    assert_eq!(rastreio::arquivo(" L-0103 / A "), "rastreio_lote_l_0103_a");
    assert!(app.rastreio.exportar(&mut app.sessao));
    let rel = dir.path().join("unidade").join("relatorios");
    assert!(rel.join("rastreio_lote_l_0103.pdf").is_file());
    assert!(rel.join("rastreio_lote_l_0103.html").is_file());
    let _ = Ir::Nc(String::new());
}

fn r_de(app: &App) -> rastreio::Rastreio {
    app.rastreio.resultado(&app.sessao)
}

#[test]
fn rastreio_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_lote(dir.path());
    app.rastreio.busca = "L-0103".into();
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 760.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_rastreio.png")).unwrap();
        let r = r_de(&app);
        let doc = rastreio::documento(&r, "Fábrica", "2026-12-04");
        let t = utsim_estudo::relatorio::modelo_do_app(&utsim_qualidade_app::identidade());
        let pdf = utsim_estudo::relatorio::pdf(&doc, &t, "Ana, 2026-12-04");
        let html = utsim_estudo::relatorio::html(&doc, &t, "Ana, 2026-12-04");
        std::fs::write(d.join("qualidade_rastreio.pdf"), pdf).unwrap();
        std::fs::write(d.join("qualidade_rastreio.html"), html).unwrap();
    }
}
