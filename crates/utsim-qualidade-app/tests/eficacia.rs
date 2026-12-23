//! A eficácia do 8D pelo CEP: as medições lançadas pelo plano de controle se dividem na data
//! em que a ação passou a valer, e os dois lados passam pela fase II com os mesmos limites
//! congelados (subgrupos, média, sinais e Cpk). Com `UTSIM_CAPTURAS=<pasta>` o 8D vai para
//! `qualidade_eficacia_cep.png`.

use eframe::egui::{self, Context, vec2};
use utsim_posto::Posto;
use utsim_qualidade_app::coleta::{Lancamento, MEDICOES};
use utsim_qualidade_app::eficacia;
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::oito_d::{AcaoCorretiva, OitoD, Tarefa, Verificacao};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_ui_tema::captura::Captura;

const DADOS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/qualidade/diametros.csv"
);

/// Antes da ação o torno espalha; depois, as peças saem juntas no centro.
const ANTES: [[f64; 5]; 6] = [
    [49.94, 50.06, 50.00, 49.95, 50.05],
    [50.07, 49.93, 50.02, 49.97, 50.04],
    [49.95, 50.06, 49.99, 50.05, 49.94],
    [50.06, 49.96, 50.03, 49.94, 50.05],
    [49.93, 50.05, 50.01, 50.06, 49.95],
    [50.05, 49.94, 49.98, 50.07, 49.96],
];
const DEPOIS: [[f64; 5]; 5] = [
    [49.999, 50.001, 50.000, 49.998, 50.002],
    [50.001, 49.999, 50.002, 50.000, 49.998],
    [50.000, 50.002, 49.998, 50.001, 49.999],
    [49.998, 50.000, 50.001, 49.999, 50.002],
    [50.002, 49.998, 50.000, 50.001, 49.999],
];

/// A unidade com a linha do diâmetro no torno, os limites congelados em subgrupos de 5 e
/// os lançamentos de antes (de 10 a 15/11) e de depois (de 21 a 25/11) da ação.
fn com_medicoes(dir: &std::path::Path) -> App {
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
        posto,
        caracteristica: "diametro".into(),
        lie: Some(49.9),
        lse: Some(50.1),
        carta: "xbarr".into(),
        tamanho_amostra: 5,
        ..LinhaControle::default()
    };
    l.id = u.gravar(CONTROLE, "", &l).unwrap();
    for (i, g) in ANTES.iter().enumerate() {
        let x = Lancamento {
            linha: l.id.clone(),
            caracteristica: "diametro".into(),
            quando: format!("2026-11-{:02}T08:00:00Z", 10 + i),
            ordem: i + 1,
            valores: g.to_vec(),
            ..Lancamento::default()
        };
        u.gravar(MEDICOES, "", &x).unwrap();
    }
    for (i, g) in DEPOIS.iter().enumerate() {
        let x = Lancamento {
            linha: l.id.clone(),
            caracteristica: "diametro".into(),
            quando: format!("2026-11-{:02}T08:00:00Z", 21 + i),
            ordem: 10 + i,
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
    app
}

#[test]
fn a_comparacao_divide_na_data_com_os_mesmos_limites() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let app = com_medicoes(dir.path());
    assert_eq!(
        eficacia::pares(&app.sessao),
        [("diametro".to_string(), String::new())]
    );
    let c = eficacia::comparar(&app.sessao, "diametro", "", "2026-11-20", "2026-12-03").unwrap();
    assert_eq!((c.subgrupos_antes, c.subgrupos_depois), (6, 5));
    assert!((c.media_depois - 50.0).abs() < 1e-3, "{c:?}");
    assert!(c.sinais_antes > 0, "{c:?}");
    let (a, d) = (c.cpk_antes.unwrap(), c.cpk_depois.unwrap());
    assert!(a < 1.0 && d > 1.33, "{a} {d}");
    assert!(eficacia::eficaz(&c));
    assert_eq!(c.conferido_em, "2026-12-03");
    assert!(!c.limites_de.is_empty());
    assert!(
        eficacia::resumo(&c).starts_with("O Cpk foi de 0,"),
        "{}",
        eficacia::resumo(&c)
    );

    // Uma data que deixa um lado com menos de 2 subgrupos é recusada.
    let e = eficacia::comparar(&app.sessao, "diametro", "", "2026-11-25", "2026-12-03");
    assert_eq!(
        e.unwrap_err(),
        "Só 1 subgrupo depois da data: são precisos ao menos 2."
    );
    assert!(eficacia::comparar(&app.sessao, "diametro", "", "ontem", "2026-12-03").is_err());
    assert!(eficacia::comparar(&app.sessao, "furo", "", "2026-11-20", "2026-12-03").is_err());
}

fn oito_d() -> OitoD {
    OitoD {
        titulo: "Diâmetro espalhado no torno".into(),
        aberto_em: "2026-11-16".into(),
        acoes: vec![AcaoCorretiva {
            tarefa: Tarefa {
                acao: "Trocar o rolamento do cabeçote".into(),
                responsavel: "Carla".into(),
                prazo: "2026-11-20".into(),
                feita: true,
            },
            verificacao: Some(Verificacao {
                metodo: "carta".into(),
                ..Verificacao::default()
            }),
        }],
        ..OitoD::default()
    }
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
fn o_8d_verifica_a_acao_com_o_cep() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = com_medicoes(dir.path());
    app.oito_d.abrir_rascunho(oito_d());
    app.tela = Tela::OitoD;
    app.oito_d.etapa = 5;
    let t = texto(&mut app, &ctx);
    assert!(t.contains("Verificar com o CEP"), "{t}");
    // Com uma só característica no CEP, ela já vem escolhida.
    let v = app.oito_d.atual.as_ref().unwrap().acoes[0]
        .verificacao
        .clone()
        .unwrap();
    assert_eq!(v.caracteristica, "diametro");

    // Sem data, vale o prazo da ação.
    assert!(app.oito_d.verificar_com_cep(&mut app.sessao, 0));
    let d = app.oito_d.atual.clone().unwrap();
    let v = d.acoes[0].verificacao.as_ref().unwrap();
    assert_eq!(v.desde, "2026-11-20");
    assert!(v.confirmada);
    assert_eq!(v.indicador, "Cpk de diametro");
    assert!(v.depois > v.antes);
    assert_eq!(v.cep.as_ref().unwrap().subgrupos_depois, 5);
    // A D6 fica completa: a ação feita e a melhora confirmada por dado.
    assert!(d.completas()[5]);

    // A comparação aparece na tela e vai para a unidade com o 8D.
    let t = texto(&mut app, &ctx);
    assert!(t.contains("O Cpk foi de"), "{t}");
    assert!(t.contains("Com sinal"), "{t}");
    assert!(app.oito_d.gravar(&mut app.sessao));
    let gravado = &utsim_qualidade_app::oito_d::TelaOitoD::lista(&app.sessao)[0];
    assert_eq!(gravado.acoes[0].verificacao, d.acoes[0].verificacao);
}

#[test]
fn eficacia_cep_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_medicoes(dir.path());
    let mut d = oito_d();
    d.acoes[0].verificacao.as_mut().unwrap().caracteristica = "diametro".into();
    app.oito_d.abrir_rascunho(d);
    assert!(app.oito_d.verificar_com_cep(&mut app.sessao, 0));
    app.tela = Tela::OitoD;
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 1900.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_eficacia_cep.png"))
            .unwrap();
    }
}
