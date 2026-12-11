//! O painel por período: a faixa "No período" conta as NC, as peças, o custo, os subgrupos
//! do CEP com sinal e os 8D abertos e encerrados no período escolhido e compara com o
//! anterior de mesmo tamanho; o relatório leva a mesma comparação. Com
//! `UTSIM_CAPTURAS=<pasta>` o Início vai para `qualidade_painel_periodo.png` e o relatório
//! para `qualidade_painel_periodo.pdf` e `.html`.

use eframe::egui::{self, Context, vec2};
use utsim_posto_ui::util::{data_de_dias, hoje};
use utsim_qualidade_app::coleta::{Lancamento, MEDICOES};
use utsim_qualidade_app::nc::{NaoConformidade, Periodo, dias_de_data};
use utsim_qualidade_app::painel::{self, EstadoPainel, anterior};
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::oito_d::{self, OitoD};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_ui_tema::captura::Captura;

const DADOS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/qualidade/diametros.csv"
);

#[test]
fn o_periodo_anterior_tem_o_mesmo_tamanho() {
    let a = |p, de: &str, ate: &str| anterior(p, de, ate);
    let par = |x: &str, y: &str| Some((x.to_string(), y.to_string()));
    // A semana de segunda a quinta: a semana anterior, de segunda a quinta.
    assert_eq!(
        a(Periodo::Semana, "2026-11-30", "2026-12-03"),
        par("2026-11-26", "2026-11-29")
    );
    // O mês até o dia 3: o mês anterior, até o dia 3.
    assert_eq!(
        a(Periodo::Mes, "2026-12-01", "2026-12-03"),
        par("2026-11-01", "2026-11-03")
    );
    // Em 31 de março, o anterior para no fim de fevereiro.
    assert_eq!(
        a(Periodo::Mes, "2026-03-01", "2026-03-31"),
        par("2026-02-01", "2026-02-28")
    );
    assert_eq!(
        a(Periodo::MesPassado, "2026-11-01", "2026-11-30"),
        par("2026-10-01", "2026-10-31")
    );
    // Um intervalo de 10 dias: os 10 dias logo antes.
    assert_eq!(
        a(Periodo::Intervalo, "2026-11-10", "2026-11-19"),
        par("2026-10-31", "2026-11-09")
    );
    assert_eq!(a(Periodo::Tudo, "", ""), None);
    assert_eq!(a(Periodo::Intervalo, "2026-11-10", ""), None);
    assert_eq!(a(Periodo::Intervalo, "2026-11-19", "2026-11-10"), None);
}

/// Espalhado antes; junto no centro depois.
const ESPALHADO: [[f64; 5]; 3] = [
    [49.94, 50.06, 50.00, 49.95, 50.05],
    [50.07, 49.93, 50.02, 49.97, 50.04],
    [49.95, 50.06, 49.99, 50.05, 49.94],
];
const JUNTO: [[f64; 5]; 3] = [
    [49.999, 50.001, 50.000, 49.998, 50.002],
    [50.001, 49.999, 50.002, 50.000, 49.998],
    [50.000, 50.002, 49.998, 50.001, 49.999],
];

/// A unidade com NC, 8D e medições datados a partir de `h`: no mês até `h` (dias 0, -1 e
/// -2) e no mesmo trecho do mês anterior (dias -30 a -32).
fn com_historico(dir: &std::path::Path, h: &str) -> App {
    let base = dias_de_data(h).unwrap();
    let dia = |d: i64| data_de_dias(base + d);
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    for (d, defeito, q, custo) in [
        (0, "rebarba", 3, 50.0),
        (-1, "risco", 2, 30.0),
        (-31, "rebarba", 1, 20.0),
    ] {
        app.nc.nova = NaoConformidade {
            data: dia(d),
            defeito: defeito.into(),
            quantidade: q,
            custo,
            ..NaoConformidade::default()
        };
        assert!(app.nc.registrar(&mut app.sessao));
    }
    let u = app.sessao.unidade.as_mut().unwrap();
    for (titulo, aberto, encerrado) in [
        ("Rebarba na furação", dia(-31), dia(-1)),
        ("Risco na face", dia(-2), String::new()),
    ] {
        let d = OitoD {
            titulo: titulo.into(),
            aberto_em: aberto,
            encerrado_em: encerrado,
            ..OitoD::default()
        };
        u.gravar(oito_d::COLECAO, "", &d).unwrap();
    }
    let mut l = LinhaControle {
        caracteristica: "diametro".into(),
        lie: Some(49.9),
        lse: Some(50.1),
        carta: "xbarr".into(),
        tamanho_amostra: 5,
        ..LinhaControle::default()
    };
    l.id = u.gravar(CONTROLE, "", &l).unwrap();
    for (i, (d, g)) in [-32, -31, -30]
        .into_iter()
        .zip(ESPALHADO)
        .chain([-2, -1, 0].into_iter().zip(JUNTO))
        .enumerate()
    {
        let x = Lancamento {
            linha: l.id.clone(),
            caracteristica: "diametro".into(),
            quando: format!("{}T08:00:00Z", dia(d)),
            ordem: i + 1,
            valores: g.to_vec(),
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
    app.tela = Tela::Inicial;
    app
}

#[test]
fn o_mes_comparado_com_o_anterior() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let h = "2026-12-03";
    let app = com_historico(dir.path(), h);
    let c = painel::comparativo(&app.sessao, &EstadoPainel::default(), h);
    assert_eq!(
        (c.de.as_str(), c.ate.as_str()),
        ("2026-12-01", "2026-12-03")
    );
    let (a, b, ant) = c.anterior.clone().unwrap();
    assert_eq!((a.as_str(), b.as_str()), ("2026-11-01", "2026-11-03"));
    let n = &c.atual;
    assert_eq!((n.ncs, n.pecas), (2, 5));
    assert!((n.custo - 80.0).abs() < 1e-9);
    assert_eq!((ant.ncs, ant.pecas), (1, 1));
    assert_eq!((n.subgrupos, ant.subgrupos), (3, 3));
    assert!(ant.sinais > n.sinais, "{ant:?} {n:?}");
    assert_eq!((n.abertos_8d, n.encerrados_8d), (1, 1));
    assert_eq!((ant.abertos_8d, ant.encerrados_8d), (1, 0));
    assert_eq!(
        c.texto(),
        "de 2026-12-01 a 2026-12-03, comparado com de 2026-11-01 a 2026-11-03"
    );

    let l = c.linhas();
    assert_eq!(l.len(), 16);
    // Sem produção apontada, as taxas ficam sem valor e sem variação.
    assert_eq!(l[6].valor, "0");
    assert_eq!(l[7].valor, "–");
    assert_eq!(l[7].variacao.as_deref(), Some("–"));
    assert!(!l[7].piorou);
    assert_eq!(l[0].titulo, "NC registradas");
    assert_eq!(l[0].variacao.as_deref(), Some("+1"));
    assert!(l[0].piorou);
    assert_eq!(l[2].valor, "80,00");
    assert_eq!(l[2].variacao.as_deref(), Some("+60,00"));
    // Menos sinais é melhora; mais 8D encerrados também.
    assert!(!l[3].piorou);
    assert!(l[3].variacao.as_deref().unwrap().starts_with('-'));
    assert_eq!(l[4].variacao.as_deref(), Some("igual"));
    assert_eq!(l[5].variacao.as_deref(), Some("+1"));
    assert!(!l[5].piorou);
    let k = c.cartoes();
    assert_eq!(k[0].detalhe, "Antes: 1 (+1)");
    assert!(
        k[3].detalhe.starts_with("de 3 subgrupos · Antes: "),
        "{}",
        k[3].detalhe
    );

    // Todo o histórico: sem anterior, sem comparação.
    let tudo = EstadoPainel {
        periodo: Periodo::Tudo,
        ..EstadoPainel::default()
    };
    let t = painel::comparativo(&app.sessao, &tudo, h);
    assert!(t.anterior.is_none());
    assert_eq!(t.atual.ncs, 3);
    assert_eq!(t.cartoes()[0].detalhe, "Todo o histórico, sem comparação");

    // O relatório: a segunda tabela compara os períodos.
    let doc = painel::documento(&painel::indicadores(&app), &c, &[], "Fábrica", "03/12/2026");
    let tabelas = doc.tables();
    // Com medições lançadas, vem também a capacidade real.
    assert_eq!(tabelas.len(), 3);
    assert_eq!(tabelas[2].0, "Capacidade real no período");
    assert_eq!(
        tabelas[1].1,
        ["Indicador", "No período", "No anterior", "Variação"]
    );
    assert_eq!(tabelas[1].2[0], ["NC registradas", "2", "1", "+1"]);
    let texto = doc.plain_text();
    assert!(
        texto.contains("Piorou em relação ao período anterior: NC registradas, Peças não conformes, Custo das NC."),
        "{texto}"
    );
}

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

#[test]
fn a_faixa_no_inicio_e_o_relatorio() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = com_historico(dir.path(), &hoje());
    let t = texto(&mut app, &ctx);
    assert!(t.contains("NO PERÍODO"), "{t}");
    assert!(t.contains("NC registradas"), "{t}");
    assert!(t.contains("este mês"), "{t}");
    assert!(t.contains("comparado com"), "{t}");

    assert!(painel::exportar(&mut app));
    let raiz = app.sessao.unidade.as_ref().unwrap().raiz().to_path_buf();
    let pasta = raiz.join("relatorios");
    let achar = |ext: &str| {
        let mut pilha = vec![raiz.clone()];
        while let Some(d) = pilha.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    pilha.push(p);
                } else if p.file_stem().is_some_and(|n| n == painel::ARQUIVO)
                    && p.extension().is_some_and(|x| x == ext)
                {
                    return p;
                }
            }
        }
        panic!("sem {ext} em {pasta:?}");
    };
    let html = achar("html");
    let h = std::fs::read_to_string(&html).unwrap();
    assert!(h.contains("No período: de "), "{h}");
    assert!(h.contains("Comparação com o período anterior"));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::copy(&html, d.join("qualidade_painel_periodo.html")).unwrap();
        std::fs::copy(achar("pdf"), d.join("qualidade_painel_periodo.pdf")).unwrap();
    }
}

#[test]
fn painel_periodo_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_historico(dir.path(), &hoje());
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 1000.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_painel_periodo.png"))
            .unwrap();
    }
}
