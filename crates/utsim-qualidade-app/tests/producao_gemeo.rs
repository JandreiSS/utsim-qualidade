//! A produção lida da gravação do gêmeo: as saídas, o refugo e o retrabalho de cada nó por
//! dia entram na produção da linha com o selo Real, sem gravar na coleção `producao`; num
//! posto e dia que o gêmeo mediu, os apontamentos à mão daquele posto e dia saem da soma, e o
//! painel passa a contar a linha. Com `UTSIM_CAPTURAS=<pasta>` a tela vai para
//! `qualidade_producao_gemeo.png`.

use std::path::Path;

use eframe::egui::{self, Context, vec2};
use utsim_posto::Posto;
use utsim_posto_ui::util::{data_de_dias, hoje};
use utsim_qualidade_app::nc::{Periodo, dias_de_data};
use utsim_qualidade_app::painel::{self, EstadoPainel};
use utsim_qualidade_app::producao::{self, Apontamento, GravacaoProducao};
use utsim_qualidade_app::{App, Tela};
use utsim_ui_tema::captura::Captura;

const DIA_MS: u64 = 86_400_000;

fn dia(d: i64) -> String {
    data_de_dias(dias_de_data(&hoje()).unwrap() + d)
}

/// Uma sessão do gêmeo como ele grava: `sessao.json` e um arquivo de observações por dia.
/// `obs`: (dia relativo a hoje, tag, valor).
fn gravar_sessao(pasta: &Path, config: &str, obs: &[(i64, &str, f64)]) {
    let hoje_ms = dias_de_data(&hoje()).unwrap() as u64 * DIA_MS;
    let s = pasta.join("sessao-20261201-080000");
    std::fs::create_dir_all(&s).unwrap();
    let cab = serde_json::json!({
        "formato": 1,
        "inicio_ms": hoje_ms,
        "config": config,
        "modelo": "modelos/linha.ron",
        "hash_modelo": "",
        "anonimizado": false,
        "retencao_dias": 30,
    });
    std::fs::write(s.join("sessao.json"), cab.to_string()).unwrap();
    let mut arquivos: std::collections::BTreeMap<String, String> = Default::default();
    for (i, (d, tag, v)) in obs.iter().enumerate() {
        let ms = (hoje_ms as i64 + d * DIA_MS as i64) as u64 + 3_600_000 + i as u64 * 1000;
        let nome = format!("observacoes-{}.jsonl", dia(*d).replace('-', ""));
        let linha = serde_json::json!({
            "tipo": "obs", "t": i as f64, "ts": ms, "fonte": "clp", "seq": i,
            "tag": tag, "valor": v,
        });
        let a = arquivos.entry(nome).or_default();
        a.push_str(&linha.to_string());
        a.push('\n');
    }
    for (nome, texto) in arquivos {
        std::fs::write(s.join(nome), texto).unwrap();
    }
}

const MAPA: &str = r#"Twin(model: "modelos/linha.ron", tags: [
    (source: "clp", tag: "torno/saidas", object: "torno", measure: Saidas),
    (source: "clp", tag: "torno/refugo", object: "torno", measure: Refugo, contador: Pulso),
    (source: "clp", tag: "torno/retrabalho", object: "torno", measure: Retrabalho),
    (source: "clp", tag: "lavadora/saidas", object: "lavadora", measure: Outputs),
    (source: "clp", tag: "torno/fila", object: "torno", measure: Content),
])"#;

/// A unidade com o Torno ligado ao nó `torno`, a Fresadora sem nó, os apontamentos à mão de
/// hoje e de ontem e a gravação do gêmeo de hoje.
fn com_gemeo(dir: &Path) -> App {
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
    let fresa = u
        .gravar_posto(&Posto {
            nome: "Fresadora".into(),
            ..Posto::default()
        })
        .unwrap();
    app.sessao.mudou();
    for (d, posto, p, r, t) in [
        (0, &torno, 1200, 6, 3),
        (0, &fresa, 800, 1, 0),
        (-1, &torno, 1100, 9, 2),
    ] {
        app.producao.novo = Apontamento {
            data: dia(d),
            posto: posto.clone(),
            produzidas: p,
            refugo: r,
            retrabalho: t,
            ..Apontamento::default()
        };
        assert!(app.producao.gravar(&mut app.sessao));
    }
    gravar_sessao(
        &raiz.join("gemeo"),
        MAPA,
        &[
            (0, "torno/saidas", 5000.0),
            (0, "torno/retrabalho", 10.0),
            (0, "lavadora/saidas", 0.0),
            (0, "torno/saidas", 5800.0),
            (0, "torno/refugo", 1.0),
            (0, "torno/fila", 4.0),
            (0, "torno/refugo", 1.0),
            (0, "torno/saidas", 6500.0),
            (0, "torno/refugo", 1.0),
            (0, "torno/retrabalho", 14.0),
            (0, "lavadora/saidas", 300.0),
        ],
    );
    app.producao.nova_gravacao = "gemeo".into();
    assert!(app.producao.acrescentar_gravacao(&mut app.sessao));
    // A mesma gravação não entra duas vezes.
    app.producao.nova_gravacao = "gemeo".into();
    assert!(!app.producao.acrescentar_gravacao(&mut app.sessao));
    app.producao.nova_gravacao.clear();
    app.tela = Tela::Producao;
    app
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
fn a_producao_da_linha_vem_do_gemeo() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_gemeo(dir.path());
    let postos = app.sessao.unidade.as_ref().unwrap().postos();
    let torno = postos
        .iter()
        .find(|p| p.nome == "Torno CNC")
        .unwrap()
        .id
        .clone();

    // A leitura: um apontamento Real por nó e dia, com o nó sem posto pelo nome.
    let l = producao::leituras(&app.sessao);
    assert_eq!(l.len(), 1);
    let r = l[0].resultado.as_ref().unwrap();
    assert_eq!(r.sessao, "sessao-20261201-080000");
    assert_eq!(r.nos_sem_posto, ["lavadora"]);
    assert!(!r.em_gravacao);
    let mut lidos: Vec<(String, u32, u32, u32, bool)> = r
        .apontamentos
        .iter()
        .map(|a| {
            (
                a.posto.clone(),
                a.produzidas,
                a.refugo,
                a.retrabalho,
                a.real,
            )
        })
        .collect();
    lidos.sort();
    let mut esperado = vec![
        (torno.clone(), 1500, 3, 4, true),
        ("lavadora".to_string(), 300, 0, 0, true),
    ];
    esperado.sort();
    assert_eq!(lidos, esperado);
    assert!(r.apontamentos.iter().all(|a| a.data == dia(0)));

    // Na linha, o Torno de hoje vem do gêmeo e o apontamento à mão dele sai; o de ontem e a
    // Fresadora ficam.
    let linha = producao::da_linha(&app.sessao);
    assert_eq!(linha.len(), 4);
    let t = producao::somar(&linha, &dia(-1), &dia(0));
    assert_eq!((t.produzidas, t.refugo, t.retrabalho), (3700, 13, 6));
    // Nada foi gravado na coleção `producao`; a gravação foi para a coleção dela.
    assert_eq!(producao::da_unidade(&app.sessao).len(), 3);
    assert!(producao::da_unidade(&app.sessao).iter().all(|a| !a.real));
    let g: Vec<GravacaoProducao> = producao::gravacoes(&app.sessao);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].caminho, "gemeo");

    // O painel conta a linha.
    let c = painel::comparativo(
        &app.sessao,
        &EstadoPainel {
            periodo: Periodo::Intervalo,
            de: dia(-1),
            ate: dia(0),
        },
        &hoje(),
    );
    assert_eq!(c.atual.producao.produzidas, 3700);
    let linhas = c.linhas();
    let ppm = linhas.iter().find(|x| x.titulo == "PPM interno").unwrap();
    assert_eq!(ppm.valor, "5.135");

    // A tela mostra o selo Real, a sessão e o nó sem posto.
    let ctx = egui::Context::default();
    app.producao.periodo = EstadoPainel {
        periodo: Periodo::Intervalo,
        de: dia(-1),
        ate: dia(0),
    };
    let txt = texto(&mut app, &ctx);
    assert!(txt.contains("Produção lida do gêmeo"), "{txt}");
    assert!(txt.contains("REAL"), "{txt}");
    assert!(txt.contains("sessao-20261201-080000"), "{txt}");
    assert!(txt.contains("Nós sem posto ligado: lavadora"), "{txt}");
    assert!(txt.contains("3.700"), "{txt}");

    // Tirar a gravação da lista volta a produção apontada à mão.
    let id = g[0].id.clone();
    app.producao.tirar_gravacao(&mut app.sessao, &id);
    assert!(producao::gravacoes(&app.sessao).is_empty());
    let t = producao::somar(&producao::da_linha(&app.sessao), &dia(-1), &dia(0));
    assert_eq!(t.produzidas, 3100);
}

#[test]
fn gravacao_sem_contadores_de_producao() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    let raiz = dir.path().join("unidade");
    assert!(app.sessao.criar(&raiz, "Fábrica", "Ana"));
    // Uma gravação antiga, só com a fila: abre, mas não tem produção.
    gravar_sessao(
        &raiz.join("antiga"),
        r#"Twin(model: "m.ron", tags: [(source: "clp", tag: "fila", object: "f", measure: Conteudo)])"#,
        &[(0, "fila", 3.0), (0, "fila", 4.0)],
    );
    for caminho in ["antiga", "nao-existe"] {
        app.producao.nova_gravacao = caminho.into();
        assert!(app.producao.acrescentar_gravacao(&mut app.sessao));
    }
    let l = producao::leituras(&app.sessao);
    let erro = |c: &str| {
        l.iter()
            .find(|x| x.gravacao.caminho == c)
            .unwrap()
            .resultado
            .clone()
            .unwrap_err()
    };
    assert!(erro("antiga").contains("não tem contadores de produção"));
    assert_eq!(erro("nao-existe"), "Gravação não encontrada.");
    assert!(producao::da_linha(&app.sessao).is_empty());
}

#[test]
fn producao_gemeo_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_gemeo(dir.path());
    app.producao.periodo.periodo = Periodo::Tudo;
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 900.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_producao_gemeo.png"))
            .unwrap();
    }
}
