//! Picture of the "Modelo" tab of UTSim Qualidade drawn without a window: the list of
//! nodes, the results of the chosen node and its tab fields. With `UTSIM_CAPTURAS=<pasta>`
//! the PNG is saved there for review.

use std::time::{Duration, Instant};

use eframe::egui::{Context, vec2};
use utsim_qualidade_app::{App, Tela};
use utsim_ui_tema::captura::Captura;

#[test]
fn modelo_picture() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    let m = dir.path().join("modelo.ron");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/inspecao_e_retrabalho.ron"
        ),
        &m,
    )
    .unwrap();
    app.tela = Tela::Modelo;
    app.modelo.abrir(&m, "Ana").unwrap();
    app.modelo.selecionar("torno");
    let mut cap = Captura::new(Context::default(), vec2(1280.0, 860.0));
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
    let mut cores = std::collections::BTreeSet::new();
    for y in (0..img.height).step_by(9) {
        for x in (0..img.width).step_by(9) {
            cores.insert(img.pixel(x, y));
        }
    }
    assert!(cores.len() > 20, "a tela quase não pintou nada");
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_modelo.png")).unwrap();
    }
    app.modelo.fechar();
}

/// The "Ferramentas" tab with the demonstration study and one tool chosen.
fn ferramentas_picture(aplicacao: &str, arquivo: &str) {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    let e = utsim_estudo::exemplo::estudo_demonstracao();
    app.sessao
        .unidade
        .as_mut()
        .unwrap()
        .gravar(utsim_estudo::ESTUDOS, &e.id, &e)
        .unwrap();
    app.sessao.mudou();
    app.tela = Tela::Ferramentas;
    app.ferramentas.sincronizar(&app.sessao);
    app.ferramentas.abrir_estudo(&mut app.sessao, &e.id);
    app.ferramentas.escolher_aplicacao(aplicacao);
    let ctx = Context::default();
    // As fontes do app (com os símbolos ● △ das ferramentas), sem as do sistema.
    ctx.set_fonts(utsim_ui_tema::fonts_with(None));
    let mut cap = Captura::new(ctx, vec2(1280.0, 860.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    let mut cores = std::collections::BTreeSet::new();
    for y in (0..img.height).step_by(9) {
        for x in (0..img.width).step_by(9) {
            cores.insert(img.pixel(x, y));
        }
    }
    assert!(cores.len() > 20, "a tela quase não pintou nada");
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join(arquivo)).unwrap();
    }
}

#[test]
fn ferramentas_pareto_picture() {
    ferramentas_picture("a3", "qualidade_ferramentas_pareto.png");
}

#[test]
fn ferramentas_ishikawa_picture() {
    ferramentas_picture("a9", "qualidade_ferramentas_ishikawa.png");
}

#[test]
fn ferramentas_porques_picture() {
    ferramentas_picture("a10", "qualidade_ferramentas_porques.png");
}

#[test]
fn ferramentas_fmea_picture() {
    ferramentas_picture("a11", "qualidade_ferramentas_fmea.png");
}

#[test]
fn ferramentas_a3_picture() {
    ferramentas_picture("a12", "qualidade_ferramentas_a3.png");
}

#[test]
fn ferramentas_carta_picture() {
    ferramentas_picture("a6", "qualidade_ferramentas_carta.png");
}

#[test]
fn ferramentas_qfd_picture() {
    ferramentas_picture("a13", "qualidade_ferramentas_qfd.png");
}

#[test]
fn ferramentas_tolerancias_picture() {
    ferramentas_picture("a14", "qualidade_ferramentas_tolerancias.png");
}

#[test]
fn ferramentas_poka_yoke_picture() {
    ferramentas_picture("a15", "qualidade_ferramentas_poka_yoke.png");
}

/// The due date of an 8D task uses the common date field: an impossible date gets a red border,
/// `DD/MM/AAAA` is accepted.
#[test]
fn prazo_do_oito_d_picture() {
    use utsim_qualidade_core::oito_d::Tarefa;
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    app.tela = Tela::OitoD;
    app.oito_d.novo("");
    let atual = app.oito_d.atual.as_mut().unwrap();
    atual.titulo = "Trinca na flange".into();
    for (acao, prazo) in [
        ("Separar o lote", "2026-13-40"),
        ("Avisar o cliente", "20/11/2026"),
    ] {
        atual.contencao.push(Tarefa {
            acao: acao.into(),
            responsavel: "Bia".into(),
            prazo: prazo.into(),
            feita: false,
        });
    }
    let mut cap = Captura::new(Context::default(), vec2(1280.0, 900.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_prazo_8d.png")).unwrap();
    }
}

/// The CEP screen with the project bar: the simulated project and the characteristic menu.
#[test]
fn projeto_picture() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    app.projeto.usar(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/inspecao_e_retrabalho.ron"
    ));
    app.tela = Tela::Cep;
    let mut cap = Captura::new(Context::default(), vec2(1280.0, 720.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    assert_eq!(app.cep.caracteristica_modelo, "diametro");
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_projeto_cep.png"))
            .unwrap();
    }
}

/// The nonconformity log with three records and the Pareto.
#[test]
fn nc_picture() {
    use utsim_qualidade_app::nc::{NaoConformidade, Origem};
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    for (d, q, o, c) in [
        ("rebarba", 12, Origem::Interna, 30.0),
        ("risco", 3, Origem::Cliente, 250.0),
        ("diâmetro fora", 5, Origem::Interna, 80.0),
    ] {
        app.nc.nova = NaoConformidade {
            data: "2026-12-01".into(),
            objeto: "torno".into(),
            defeito: d.into(),
            quantidade: q,
            origem: o,
            custo: c,
            ..NaoConformidade::default()
        };
        assert!(app.nc.registrar(&mut app.sessao));
    }
    app.tela = Tela::Nc;
    let mut cap = Captura::new(Context::default(), vec2(1280.0, 860.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_nc.png")).unwrap();
    }
}

/// The SPC screen of a Digital Twin project: phase I on a tag of the twin recording.
#[test]
fn gemeo_picture() {
    let dir = tempfile::tempdir().unwrap();
    let s = dir.path().join("gravacoes").join("sessao-20261201-080000");
    std::fs::create_dir_all(&s).unwrap();
    std::fs::write(
        s.join("sessao.json"),
        r#"{"formato":1,"inicio_ms":1764576000000,"config":"","modelo":"linha.ron","hash_modelo":"","anonimizado":true,"retencao_dias":30}"#,
    )
    .unwrap();
    let linhas: String = (0..40)
        .map(|i| {
            let v = 25.0 + 0.004 * ((i * 7 % 11) as f64 - 5.0) / 5.0;
            format!(
                "{{\"tipo\":\"obs\",\"t\":{i},\"ts\":0,\"fonte\":\"clp\",\"seq\":{i},\"tag\":\"torno/diametro\",\"valor\":{v}}}\n"
            )
        })
        .collect();
    std::fs::write(s.join("observacoes-20261201.jsonl"), linhas).unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    app.projeto.usar(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/inspecao_e_retrabalho.ron"
    ));
    app.projeto.gravacao = dir.path().join("gravacoes").display().to_string();
    app.tela = Tela::Cep;
    let mut cap = Captura::new(Context::default(), vec2(1280.0, 860.0));
    let _ = cap.imagem(1, |ui| app.draw(ui));
    assert!(app.cep.ler_gravacao(&mut app.sessao));
    assert!(app.cep.importar_gemeo(&mut app.sessao));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_cep_gemeo.png")).unwrap();
    }
}

/// The Home screen with the quality dashboard.
#[test]
fn painel_picture() {
    use utsim_qualidade_app::nc::NaoConformidade;
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    app.nc.nova = NaoConformidade {
        data: "2026-12-01".into(),
        defeito: "rebarba".into(),
        quantidade: 4,
        custo: 120.5,
        ..NaoConformidade::default()
    };
    assert!(app.nc.registrar(&mut app.sessao));
    app.tela = Tela::Inicial;
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 900.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_painel.png")).unwrap();
    }
}
