//! A capacidade real no painel: das medições lançadas pelo plano de controle no período, o
//! Cpk e o Ppk de cada linha contra a especificação dela, com o Cpk do período anterior, a
//! variação e o simulado ao lado; o "Menor Cpk real" do período acende quando cai. Com
//! `UTSIM_CAPTURAS=<pasta>` o Início vai para `qualidade_capacidade_painel.png` e o relatório
//! do painel para `qualidade_capacidade_painel.pdf` (e `.html`).

use eframe::egui::{Context, vec2};
use utsim_posto::Posto;
use utsim_posto_ui::util::{data_de_dias, hoje};
use utsim_qualidade_app::coleta::{Lancamento, MEDICOES};
use utsim_qualidade_app::nc::{Periodo, dias_de_data};
use utsim_qualidade_app::painel::{self, EstadoPainel};
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_ui_tema::captura::Captura;

const DADOS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/qualidade/diametros.csv"
);

fn dia(d: i64) -> String {
    data_de_dias(dias_de_data(&hoje()).unwrap() + d)
}

/// Cinco valores em torno de `centro`, com a mesma dispersão em todo subgrupo.
fn subgrupo(centro: f64, i: usize) -> Vec<f64> {
    let d = [0.010, -0.008, 0.004, -0.006, 0.0];
    (0..5).map(|k| centro + d[(k + i) % 5]).collect()
}

/// A unidade com o diâmetro (limites congelados, LIE 49,9 e LSE 50,1) e a rugosidade (sem
/// especificação) no torno. O diâmetro tem 6 subgrupos centrados no período anterior e 6
/// deslocados para cima no atual; o período é o intervalo dos últimos 7 dias.
fn com_medicoes(dir: &std::path::Path) -> App {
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
    let mut ordem = 0;
    for (d, centro, linha, car) in (0..6)
        .map(|i| (-12 + i, 50.0, &diametro.id, "diametro"))
        .chain((0..6).map(|i| (-5 + i, 50.08, &diametro.id, "diametro")))
        .chain((0..3).map(|i| (-2 + i, 1.2, &rug.id, "rugosidade")))
    {
        ordem += 1;
        let x = Lancamento {
            linha: linha.clone(),
            caracteristica: car.into(),
            quando: format!("{}T08:00:00Z", dia(d)),
            ordem,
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
    app.painel = EstadoPainel {
        periodo: Periodo::Intervalo,
        de: dia(-6),
        ate: dia(0),
    };
    app
}

#[test]
fn o_cpk_real_do_periodo_e_a_queda() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let app = com_medicoes(dir.path());
    let mut c = painel::comparativo(&app.sessao, &app.painel, &hoje());
    let cap = &c.atual.capacidade;
    assert_eq!(cap.len(), 2);
    // O diâmetro primeiro (com índice); a rugosidade sem especificação, sem índice.
    assert_eq!(cap[0].caracteristica, "diametro");
    assert_eq!(cap[0].subgrupos, 6);
    let atual = cap[0].cpk.unwrap();
    assert!(cap[0].ppk.is_some());
    assert_eq!(cap[1].caracteristica, "rugosidade");
    assert_eq!(cap[1].cpk, None);
    let (_, _, ant) = c.anterior.as_ref().unwrap();
    assert_eq!(ant.capacidade.len(), 1);
    let anterior = ant.capacidade[0].cpk.unwrap();
    assert!(atual < anterior, "{atual} {anterior}");
    assert!(atual < painel::CPK_MINIMO, "{atual}");

    // A linha do período: o menor Cpk caiu, e isso é piorar.
    let l = c.linhas();
    let m = l.iter().find(|x| x.titulo == "Menor Cpk real").unwrap();
    assert_eq!(m.valor, painel::indice(atual));
    assert_eq!(
        m.anterior.as_deref(),
        Some(painel::indice(anterior).as_str())
    );
    assert!(m.variacao.as_deref().unwrap().starts_with('-'));
    assert!(m.piorou);

    // A tabela: o anterior, a variação e o simulado ao lado.
    c.simulado = vec![("diametro".into(), String::new(), 1.45)];
    let (cab, linhas) = c.tabela_capacidade(&app.sessao.unidade.as_ref().unwrap().postos());
    assert_eq!(cab[3], "Cpk");
    let (d, atencao) = &linhas[0];
    assert_eq!(d[0], "diametro");
    assert_eq!(d[1], "Torno CNC");
    assert_eq!(d[3], painel::indice(atual));
    assert_eq!(d[5], painel::indice(anterior));
    assert_eq!(d[7], "1,45");
    assert!(*atencao);
    let (r, atencao) = &linhas[1];
    assert_eq!(
        (r[3].as_str(), r[5].as_str(), r[7].as_str()),
        ("–", "–", "–")
    );
    assert!(!*atencao);

    // No relatório do painel, a tabela da capacidade real.
    let doc = painel::documento(&painel::indicadores(&app), &c, &[], "Fábrica", "2026-12-04");
    assert!(
        doc.tables()
            .iter()
            .any(|t| t.0 == "Capacidade real no período")
    );
}

#[test]
fn capacidade_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_medicoes(dir.path());
    app.tela = Tela::Inicial;
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 1240.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    assert!(painel::exportar(&mut app));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_capacidade_painel.png"))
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
                d.join(format!("qualidade_capacidade_painel.{ext}")),
            )
            .unwrap();
        }
    }
}
