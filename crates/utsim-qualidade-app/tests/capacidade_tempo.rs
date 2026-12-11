//! A capacidade real ao longo do tempo: o Cpk e o Ppk de cada linha do plano por semana ou
//! por mês (das medições lançadas), na tela CEP e no relatório do painel, e o Cpk real do
//! período ao lado do simulado na faixa do nó. Com `UTSIM_CAPTURAS=<pasta>` a seção da tela
//! CEP vai para `qualidade_capacidade_tempo.png`, a faixa do nó para
//! `qualidade_capacidade_no.png` e o relatório do painel para
//! `qualidade_capacidade_tempo.pdf` (e `.html`).

use eframe::egui::{Context, vec2};
use utsim_posto::Posto;
use utsim_qualidade_app::App;
use utsim_qualidade_app::coleta::{Lancamento, MEDICOES};
use utsim_qualidade_app::eficacia::{CPK_MINIMO, Passo, capacidade_ao_longo};
use utsim_qualidade_app::nc::Periodo;
use utsim_qualidade_app::no::{self, NoNaUnidade};
use utsim_qualidade_app::painel::{self, EstadoPainel};
use utsim_qualidade_app::texto::{fx, vx};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_ui_tema::captura::Captura;

const DADOS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/qualidade/diametros.csv"
);

/// Cinco valores em torno de `centro`, com a mesma dispersão em todo subgrupo.
fn subgrupo(centro: f64, i: usize) -> Vec<f64> {
    let d = [0.010, -0.008, 0.004, -0.006, 0.0];
    (0..5).map(|k| centro + d[(k + i) % 5]).collect()
}

/// O diâmetro (LIE 49,9 e LSE 50,1, limites congelados) e a rugosidade (sem especificação)
/// no torno. O diâmetro tem um subgrupo na semana de 2026-10-05 e três em cada semana de
/// novembro (2026-11-02 a 2026-11-23): centrados nas duas primeiras, deslocados para cima
/// nas duas últimas. O painel olha novembro.
fn com_medicoes(dir: &std::path::Path) -> (App, LinhaControle) {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let torno = u
        .gravar_posto(&Posto {
            nome: "Torno CNC".into(),
            ..Posto::default()
        })
        .unwrap();
    let mut diametro = LinhaControle {
        posto: torno.clone(),
        caracteristica: "diametro".into(),
        lie: Some(49.9),
        lse: Some(50.1),
        carta: "xbarr".into(),
        tamanho_amostra: 5,
        ..LinhaControle::default()
    };
    diametro.id = u.gravar(CONTROLE, "", &diametro).unwrap();
    let mut rug = LinhaControle {
        posto: torno,
        caracteristica: "rugosidade".into(),
        tamanho_amostra: 5,
        ..LinhaControle::default()
    };
    rug.id = u.gravar(CONTROLE, "", &rug).unwrap();
    let mut medicoes: Vec<(String, f64, &str, &str)> =
        vec![("2026-10-06".into(), 50.0, &diametro.id, "diametro")];
    for (semana, centro) in [(2, 50.0), (9, 50.0), (16, 50.08), (23, 50.08)] {
        for d in 0..3 {
            medicoes.push((
                format!("2026-11-{:02}", semana + d),
                centro,
                &diametro.id,
                "diametro",
            ));
        }
    }
    medicoes.push(("2026-11-10".into(), 1.2, &rug.id, "rugosidade"));
    medicoes.push(("2026-11-11".into(), 1.2, &rug.id, "rugosidade"));
    for (ordem, (d, centro, linha, car)) in medicoes.into_iter().enumerate() {
        let x = Lancamento {
            linha: linha.to_string(),
            caracteristica: car.into(),
            quando: format!("{d}T08:00:00Z"),
            ordem: ordem as _,
            valores: subgrupo(centro, ordem),
            ..Lancamento::default()
        };
        u.gravar(MEDICOES, "", &x).unwrap();
    }
    app.sessao.mudou();
    app.cep.csv = DADOS.to_string();
    app.cep.subgrupo = 5;
    app.cep.caracteristica = "diametro".into();
    assert!(app.cep.importar(&mut app.sessao));
    assert!(app.cep.congelar(&mut app.sessao));
    app.cep.cartoes.clear();
    app.cep.linha = diametro.id.clone();
    app.painel = EstadoPainel {
        periodo: Periodo::Intervalo,
        de: "2026-11-01".into(),
        ate: "2026-11-30".into(),
    };
    (app, diametro)
}

#[test]
fn o_cpk_por_semana_e_por_mes() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    // A segunda-feira da semana e o mês.
    assert_eq!(
        Passo::Semana.periodo("2026-11-08T23:00:00Z").as_deref(),
        Some("2026-11-02")
    );
    assert_eq!(
        Passo::Semana.periodo("2026-11-09").as_deref(),
        Some("2026-11-09")
    );
    assert_eq!(Passo::Mes.periodo("2026-11-09").as_deref(), Some("2026-11"));
    assert_eq!(Passo::Semana.periodo("ontem"), None);
    assert_eq!(Passo::para("2026-11-01", "2026-11-30"), Passo::Semana);
    assert_eq!(Passo::para("2026-01-01", "2026-12-31"), Passo::Mes);
    assert_eq!(Passo::para("", ""), Passo::Mes);

    let dir = tempfile::tempdir().unwrap();
    let (app, diametro) = com_medicoes(dir.path());
    let s = &app.sessao;

    let semanas = capacidade_ao_longo(s, "", "", Passo::Semana);
    assert_eq!(semanas.len(), 2);
    let d = semanas.iter().find(|c| c.linha == diametro.id).unwrap();
    assert_eq!(d.caracteristica, "diametro");
    let periodos: Vec<&str> = d.pontos.iter().map(|p| p.periodo.as_str()).collect();
    assert_eq!(
        periodos,
        [
            "2026-10-05",
            "2026-11-02",
            "2026-11-09",
            "2026-11-16",
            "2026-11-23"
        ]
    );
    // Um subgrupo só não dá índice; os outros têm 3.
    assert_eq!(d.pontos[0].subgrupos, 1);
    assert_eq!(d.pontos[0].cpk, None);
    assert!(d.pontos[1..].iter().all(|p| p.subgrupos == 3));
    let cpk: Vec<f64> = d.com_indice().iter().map(|p| p.cpk.unwrap()).collect();
    assert_eq!(cpk.len(), 4);
    assert!(cpk[0] >= CPK_MINIMO && cpk[1] >= CPK_MINIMO, "{cpk:?}");
    assert!(cpk[2] < CPK_MINIMO && cpk[3] < CPK_MINIMO, "{cpk:?}");
    assert_eq!(d.abaixo().len(), 2);
    let abaixo = |n: usize| {
        fx(
            "capacidade-abaixo_do_minimo",
            &[("n", vx(&n)), ("m", vx(&"1,33"))],
        )
    };
    assert_eq!(abaixo(2), "2 períodos abaixo de 1,33.");
    assert_eq!(abaixo(1), "Um período abaixo de 1,33.");
    assert_eq!(abaixo(0), "Nenhum período abaixo de 1,33.");
    // A rugosidade, sem especificação, tem os períodos mas nenhum índice.
    let r = semanas.iter().find(|c| c.linha != diametro.id).unwrap();
    assert_eq!(r.caracteristica, "rugosidade");
    assert_eq!(r.pontos.len(), 1);
    assert!(r.com_indice().is_empty());

    // Por mês: outubro com um subgrupo, novembro com os 12.
    let meses = capacidade_ao_longo(s, "", "", Passo::Mes);
    let p: Vec<(&str, usize)> = meses
        .iter()
        .find(|c| c.linha == diametro.id)
        .unwrap()
        .pontos
        .iter()
        .map(|p| (p.periodo.as_str(), p.subgrupos))
        .collect();
    assert_eq!(p, [("2026-10", 1), ("2026-11", 12)]);

    // A carta do relatório: os períodos com índice, o Cpk, o Ppk e a linha de 1,33.
    let c = d.carta();
    assert_eq!(c.labels.len(), 4);
    assert_eq!(c.series[0].0, "Cpk");
    assert_eq!(c.series[1].0, "Ppk");
    assert_eq!(c.hlines, vec![("Mínimo".to_string(), CPK_MINIMO)]);

    // No painel (novembro, por semana) o relatório ganha a seção e a carta do diâmetro.
    let periodo = painel::comparativo(s, &app.painel, "2026-11-30");
    assert_eq!(periodo.passo, Passo::Semana);
    let e = periodo.evolucao.iter().find(|c| c.linha == diametro.id);
    assert_eq!(e.unwrap().pontos.len(), 4);
    let doc = painel::documento(
        &painel::indicadores(&app),
        &periodo,
        &[],
        "Fábrica",
        "2026-12-01",
    );
    assert!(
        doc.headings()
            .contains(&"Capacidade real ao longo do período · Por semana"),
        "{:?}",
        doc.headings()
    );
    assert!(doc.plain_text().contains("diametro"));
}

#[test]
fn o_no_mostra_o_real_ao_lado_do_simulado() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (app, diametro) = com_medicoes(dir.path());
    let mut n = NoNaUnidade {
        no: "torno".into(),
        controle: vec![diametro],
        ..NoNaUnidade::default()
    };
    let simulados = vec![
        ("diametro".to_string(), "torno".to_string(), 1.45),
        ("diametro".to_string(), "fresa".to_string(), 0.9),
        ("dureza".to_string(), "torno".to_string(), 1.8),
    ];
    // A segunda metade de novembro, deslocada: o real cai abaixo do mínimo.
    no::com_capacidade(&mut n, &app.sessao, "2026-11-16", "2026-11-30", &simulados);
    assert_eq!(n.capacidade.len(), 2);
    let d = &n.capacidade[0];
    assert_eq!(d.caracteristica, "diametro");
    assert_eq!(d.subgrupos, 6);
    assert!(d.real.unwrap() < CPK_MINIMO);
    assert_eq!(d.simulado, Some(1.45));
    assert_eq!(n.capacidade[1].caracteristica, "dureza");
    assert_eq!(n.capacidade[1].real, None);
    assert_eq!(n.menor_real(), d.real);
}

#[test]
fn capacidade_tempo_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, diametro) = com_medicoes(dir.path());
    app.cep.passo = Passo::Semana;
    let mut cap = Captura::new(Context::default(), vec2(900.0, 300.0));
    let img = cap.imagem(3, |ui| app.cep.capacidade_ui(ui, &app.sessao));
    let mut n = NoNaUnidade {
        no: "torno".into(),
        postos: vec!["Torno CNC".into()],
        controle: vec![diametro],
        ..NoNaUnidade::default()
    };
    no::com_capacidade(
        &mut n,
        &app.sessao,
        "2026-11-16",
        "2026-11-30",
        &[("diametro".to_string(), "torno".to_string(), 1.45)],
    );
    n.periodo = "de 2026-11-16 a 2026-11-30".into();
    let mut cap2 = Captura::new(Context::default(), vec2(1440.0, 190.0));
    let img2 = cap2.imagem(3, |ui| {
        no::mostrar(ui, &n);
    });
    assert!(painel::exportar(&mut app));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_capacidade_tempo.png"))
            .unwrap();
        img2.salvar_png(&d.join("qualidade_capacidade_no.png"))
            .unwrap();
        let rel = app
            .sessao
            .unidade
            .as_ref()
            .unwrap()
            .raiz()
            .join("relatorios");
        for ext in ["pdf", "html"] {
            std::fs::copy(
                rel.join(format!("painel_qualidade.{ext}")),
                d.join(format!("qualidade_capacidade_tempo.{ext}")),
            )
            .unwrap();
        }
    }
}
