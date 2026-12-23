//! As medições lidas do gêmeo no CEP: o que a gravação mede de uma característica de um nó
//! (`measure: Caracteristica`) vira lançamentos da linha do plano do posto ligado ao nó, um
//! por subgrupo completo, com a fase II e os cartões de reação; o subgrupo incompleto
//! espera; trazer de novo não lança nada duas vezes; a característica sem linha é dita; e o
//! cartão registra a NC do sinal. Com a opção da unidade ligada, abrir o CEP ou a Produção
//! traz o que há de novo, e o que se desfez não volta sozinho. Com `UTSIM_CAPTURAS=<pasta>`
//! o CEP vai para `qualidade_cep_medicoes_gemeo.png` e a Produção com a opção ligada para
//! `qualidade_producao_sozinho.png`.

use std::path::Path;

use eframe::egui::{Context, vec2};
use utsim_posto::Posto;
use utsim_qualidade_app::cep::{LIMITES, LimitesCongelados};
use utsim_qualidade_app::coleta::{Lancamento, MEDICOES};
use utsim_qualidade_app::medicoes_gemeo::{self, AUTOR};
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_quality::Limits;
use utsim_quality::charts::ChartKind;
use utsim_ui_tema::captura::Captura;

const MAPA: &str = r#"Twin(model: "modelos/linha.ron", tags: [
    (source: "clp", tag: "torno/diametro", objeto: "torno", medida: Caracteristica,
     caracteristica: "diâmetro", escala: 0.001),
    (source: "clp", tag: "torno/peso", object: "torno", measure: Characteristic,
     characteristic: "Peso"),
    (source: "clp", tag: "torno/saidas", object: "torno", measure: Outputs),
])"#;

/// Uma sessão do gêmeo: `sessao.json` e as observações de 2026-12-10, uma por segundo
/// a partir das 08:00 (UTC).
fn gravar_sessao(pasta: &Path, obs: &[(&str, f64)]) {
    let s = pasta.join("sessao-20261210-080000");
    std::fs::create_dir_all(&s).unwrap();
    let inicio: u64 = 1_796_889_600_000; // 2026-12-10 08:00:00 UTC
    let cab = serde_json::json!({
        "formato": 1,
        "inicio_ms": inicio,
        "config": MAPA,
        "modelo": "modelos/linha.ron",
        "hash_modelo": "",
        "anonimizado": false,
        "retencao_dias": 30,
    });
    std::fs::write(s.join("sessao.json"), cab.to_string()).unwrap();
    let mut texto = String::new();
    for (i, (tag, v)) in obs.iter().enumerate() {
        let linha = serde_json::json!({
            "tipo": "obs", "t": i as f64, "ts": inicio + i as u64 * 1000, "fonte": "clp",
            "seq": i, "tag": tag, "valor": v,
        });
        texto.push_str(&linha.to_string());
        texto.push('\n');
    }
    std::fs::write(s.join("observacoes-20261210.jsonl"), texto).unwrap();
}

/// O Torno ligado ao nó `torno`, a linha do diâmetro (média e amplitude, subgrupo de 2,
/// média 50 e sigma 0,01) e a gravação: três subgrupos completos (o último fora de
/// controle) e uma leitura sobrando, mais o peso, que não tem linha no plano.
fn unidade(dir: &Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    let raiz = dir.join("unidade");
    assert!(app.sessao.criar(&raiz, "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let torno = u
        .gravar_posto(&Posto {
            nome: "Torno CNC".into(),
            modelo: Some("modelos/linha.ron".into()),
            objeto: Some("torno".into()),
            ..Posto::default()
        })
        .unwrap();
    u.gravar(
        CONTROLE,
        "",
        &LinhaControle {
            posto: torno,
            caracteristica: "Diâmetro".into(),
            carta: "xbarr".into(),
            tamanho_amostra: 2,
            reacao: "Parar o torno e medir 5 peças".into(),
            ..LinhaControle::default()
        },
    )
    .unwrap();
    let lc = LimitesCongelados {
        id: String::new(),
        caracteristica: "Diâmetro".into(),
        dados: String::new(),
        hash: String::new(),
        congelado_em: "2026-12-01".into(),
        limites: Limits::Variables {
            kind: ChartKind::XbarR,
            n: 2,
            mean: 50.0,
            sigma: 0.01,
        },
        modelo: String::new(),
        objeto: "torno".into(),
    };
    u.gravar(LIMITES, &lc.chave(), &lc).unwrap();
    app.sessao.mudou();
    gravar_sessao(
        &raiz.join("gemeo"),
        &[
            ("torno/diametro", 50_000.0),
            ("torno/saidas", 10.0),
            ("torno/diametro", 50_010.0),
            ("torno/peso", 1.25),
            ("torno/diametro", 49_990.0),
            ("torno/diametro", 50_000.0),
            ("torno/diametro", 50_300.0),
            ("torno/diametro", 50_310.0),
            ("torno/diametro", 50_000.0),
        ],
    );
    app.producao.nova_gravacao = "gemeo".into();
    assert!(app.producao.acrescentar_gravacao(&mut app.sessao));
    app
}

fn do_gemeo(app: &App) -> Vec<Lancamento> {
    let u = app.sessao.unidade.as_ref().unwrap();
    let mut v: Vec<Lancamento> = u.estado().lista(MEDICOES);
    v.retain(|l| l.autor == AUTOR);
    v.sort_by_key(|l| l.ordem);
    v
}

#[test]
fn as_medicoes_do_gemeo_entram_na_linha_com_os_sinais() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());

    let t = medicoes_gemeo::trazer(&mut app.sessao).unwrap();
    assert_eq!((t.novos, t.ja, t.esperando, t.fora), (3, 0, 1, 0));
    assert!(t.erros.is_empty(), "{:?}", t.erros);
    assert_eq!(t.sem_linha, ["torno / Peso"]);
    let v = do_gemeo(&app);
    let valores: Vec<Vec<f64>> = v
        .iter()
        .map(|l| l.valores.iter().map(|x| (x * 1000.0).round()).collect())
        .collect();
    assert_eq!(
        valores,
        [
            vec![50_000.0, 50_010.0],
            vec![49_990.0, 50_000.0],
            vec![50_300.0, 50_310.0]
        ]
    );
    assert_eq!(
        v.iter().map(|l| l.quando.as_str()).collect::<Vec<_>>(),
        [
            "2026-12-10T08:00:02Z",
            "2026-12-10T08:00:05Z",
            "2026-12-10T08:00:07Z"
        ]
    );
    assert!(
        v.iter()
            .all(|l| l.objeto == "torno" && l.caracteristica == "Diâmetro")
    );
    assert_eq!(v.iter().map(|l| l.ordem).collect::<Vec<_>>(), [1, 2, 3]);

    // A fase II da linha: três subgrupos novos, o terceiro fora de controle.
    assert_eq!(t.resultados.len(), 1);
    let r = &t.resultados[0];
    assert_eq!(r.novos, 1..=3);
    assert!(r.cartoes.iter().any(|c| c.subgrupo == 3), "{:?}", r.cartoes);
    assert!(
        r.cartoes
            .iter()
            .all(|c| c.reacao == "Parar o torno e medir 5 peças")
    );
    assert!(t.texto().contains("3 subgrupos novos"), "{}", t.texto());

    // Trazer de novo não lança nada outra vez.
    let t2 = medicoes_gemeo::trazer(&mut app.sessao).unwrap();
    assert_eq!((t2.novos, t2.ja, t2.esperando), (0, 3, 1));
    assert!(t2.resultados.is_empty());
    assert_eq!(do_gemeo(&app).len(), 3);
    assert!(
        t2.texto().starts_with("Nenhum subgrupo novo"),
        "{}",
        t2.texto()
    );

    // O cartão do sinal registra a NC: o posto, a característica, as peças e a regra.
    app.cep.mostrar_coleta(r.clone());
    let c = app
        .cep
        .cartoes
        .iter()
        .find(|c| c.subgrupo == 3)
        .unwrap()
        .clone();
    let n = app.cep.nc_do_sinal(&app.sessao, &c);
    let torno = app.sessao.unidade.as_ref().unwrap().postos()[0].id.clone();
    assert_eq!(n.posto, torno);
    assert_eq!(n.caracteristica, "Diâmetro");
    assert_eq!(n.quantidade, 2);
    assert!(
        n.defeito.starts_with("Diâmetro fora de controle"),
        "{}",
        n.defeito
    );
    assert!(n.descricao.contains("subgrupo 3"), "{}", n.descricao);
    utsim_idiomas::definir_nesta_thread(None);
}

#[test]
fn sem_limites_a_caracteristica_fica_sem_linha() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    let u = app.sessao.unidade.as_mut().unwrap();
    let lim: Vec<LimitesCongelados> = u.estado().lista(LIMITES);
    for l in lim {
        u.remover(LIMITES, &l.id).unwrap();
    }
    app.sessao.mudou();
    let t = medicoes_gemeo::trazer(&mut app.sessao).unwrap();
    assert_eq!(t.novos, 0);
    assert_eq!(t.sem_linha, ["torno / Peso", "Torno CNC / Diâmetro"]);
    utsim_idiomas::definir_nesta_thread(None);
}

#[test]
fn cep_medicoes_gemeo_picture() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    let t = medicoes_gemeo::trazer(&mut app.sessao).unwrap();
    app.cep.mostrar_coleta(t.resultados[0].clone());
    app.cep.do_gemeo = Some(t);
    app.tela = Tela::Cep;
    let mut cap = Captura::new(Context::default(), vec2(1300.0, 1000.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    utsim_idiomas::definir_nesta_thread(None);
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_cep_medicoes_gemeo.png"))
            .unwrap();
    }
}

/// Os valores da gravação de [`unidade`], mais o que o gêmeo gravou depois.
fn com_mais(mais: &[(&'static str, f64)]) -> Vec<(&'static str, f64)> {
    let mut v = vec![
        ("torno/diametro", 50_000.0),
        ("torno/saidas", 10.0),
        ("torno/diametro", 50_010.0),
        ("torno/peso", 1.25),
        ("torno/diametro", 49_990.0),
        ("torno/diametro", 50_000.0),
        ("torno/diametro", 50_300.0),
        ("torno/diametro", 50_310.0),
        ("torno/diametro", 50_000.0),
    ];
    v.extend_from_slice(mais);
    v
}

#[test]
fn trazer_sozinho_ao_abrir() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    let raiz = dir.path().join("unidade");
    let mut cap = Captura::new(Context::default(), vec2(1300.0, 1000.0));

    // Desligada (como nasce): abrir a tela não traz nada.
    app.tela = Tela::Cep;
    cap.imagem(2, |ui| app.draw(ui));
    assert!(do_gemeo(&app).is_empty());

    // Ligar já traz, e o aviso diz o que entrou e de que hora é a última leitura.
    medicoes_gemeo::ligar(&mut app.sessao, true);
    cap.imagem(2, |ui| app.draw(ui));
    assert_eq!(do_gemeo(&app).len(), 3);
    assert!(
        app.sessao.mensagem.contains("3 subgrupos novos"),
        "{}",
        app.sessao.mensagem
    );
    let (g, ms) = app.cep.do_gemeo.as_ref().unwrap().ultimas[0].clone();
    assert_eq!(g, "gemeo");
    assert_eq!(medicoes_gemeo::hora_da_leitura(ms), "10/12/2026 08:00:08");

    // Um Desfazer tira os três; abrir de novo não os traz de volta.
    app.sessao.desfazer();
    assert!(do_gemeo(&app).is_empty());
    app.tela = Tela::Producao;
    cap.imagem(2, |ui| app.draw(ui));
    assert!(do_gemeo(&app).is_empty());
    assert_eq!(app.producao.novidade, None);

    // O gêmeo grava mais: ao abrir a Produção entra só o subgrupo novo, e ela diz as peças.
    gravar_sessao(
        &raiz.join("gemeo"),
        &com_mais(&[("torno/diametro", 50_010.0), ("torno/saidas", 14.0)]),
    );
    app.tela = Tela::Inicial;
    cap.imagem(1, |ui| app.draw(ui));
    app.tela = Tela::Producao;
    let img = cap.imagem(3, |ui| app.draw(ui));
    let v = do_gemeo(&app);
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].quando, "2026-12-10T08:00:09Z");
    assert_eq!(
        app.producao.novidade.as_deref(),
        Some("4 peças novas nas gravações desde a última vez.")
    );
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        img.salvar_png(&std::path::PathBuf::from(d).join("qualidade_producao_sozinho.png"))
            .unwrap();
    }

    // O botão continua trazendo tudo, também o que se desfez.
    let t = medicoes_gemeo::trazer(&mut app.sessao).unwrap();
    assert_eq!((t.novos, t.ja), (3, 1));

    // Desligada, o que chega depois espera o botão.
    medicoes_gemeo::ligar(&mut app.sessao, false);
    gravar_sessao(
        &raiz.join("gemeo"),
        &com_mais(&[
            ("torno/diametro", 50_010.0),
            ("torno/diametro", 50_000.0),
            ("torno/diametro", 50_010.0),
        ]),
    );
    app.tela = Tela::Cep;
    cap.imagem(2, |ui| app.draw(ui));
    assert_eq!(do_gemeo(&app).len(), 4);
    utsim_idiomas::definir_nesta_thread(None);
}
