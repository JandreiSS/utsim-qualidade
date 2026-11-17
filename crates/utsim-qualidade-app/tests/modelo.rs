//! Aba "Modelo" do UTSim Qualidade sem janela: abre o modelo, desenha, resume por nó.

use std::time::{Duration, Instant};

use eframe::egui;
use utsim_qualidade_app::{App, Tela};

fn quadros(app: &mut App, ctx: &egui::Context, n: usize) {
    for _ in 0..n {
        let mut saida = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
        saida.textures_delta.clear();
    }
}

#[test]
fn aba_modelo_abre_edita_e_resume() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    let m = dir.path().join("linha.ron");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/inspecao_e_retrabalho.ron"
        ),
        &m,
    )
    .unwrap();

    app.tela = Tela::Modelo;
    quadros(&mut app, &ctx, 2);
    app.modelo.abrir(&m, "Ana").unwrap();
    assert!(app.modelo.pode_editar());
    app.modelo.selecionar("inspecao");
    quadros(&mut app, &ctx, 3);

    app.modelo.editar("inspection.detect", "0,75").unwrap();
    app.modelo.gravar().unwrap();
    quadros(&mut app, &ctx, 2);

    // O resumo simulado chega do fio de trabalho, com defeitos por nó.
    let limite = Instant::now() + Duration::from_secs(120);
    while app.modelo.trabalho.ocupado() {
        assert!(Instant::now() < limite, "o resumo não terminou a tempo");
        quadros(&mut app, &ctx, 1);
        std::thread::sleep(Duration::from_millis(50));
    }
    let r = app
        .modelo
        .trabalho
        .ok()
        .unwrap_or_else(|| panic!("erro: {:?}", app.modelo.trabalho.erro()));
    assert!(r.contains_key(""));
    assert!(
        r.contains_key("torno"),
        "{:?}",
        r.keys().collect::<Vec<_>>()
    );
    app.modelo.fechar();
}

#[test]
fn capacidade_grava_lie_e_lse_na_caracteristica_do_no() {
    use utsim_estudo::{Aplicacao, Ferramenta, Origem};
    use utsim_posto_ui::ferramentas::{PedidoLimites, limites_da_aplicacao};
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    let m = dir.path().join("linha.ron");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/inspecao_e_retrabalho.ron"
        ),
        &m,
    )
    .unwrap();

    // A capacidade com dados simulados do diâmetro pede os limites dela, com o nó.
    let mut a = Aplicacao::nova("a1", Ferramenta::Capacidade);
    assert!(limites_da_aplicacao(&a).is_none());
    a.origem = Origem::Simulado {
        modelo: m.display().to_string(),
        objeto: "torno".into(),
        leitura: "característica diametro".into(),
        replicacoes: 3,
        quando: String::new(),
    };
    a.parametros.lie = Some(24.97);
    a.parametros.lse = Some(25.03);
    let p = limites_da_aplicacao(&a).unwrap();
    assert_eq!(
        p,
        PedidoLimites {
            modelo: m.display().to_string(),
            objeto: "torno".into(),
            caracteristica: "diametro".into(),
            lie: Some(24.97),
            lse: Some(25.03),
        }
    );

    // Outro app edita o modelo: nada muda.
    let mut outro = utsim_posto_ui::TelaModelo::nova(
        "seguranca",
        utsim_edit::abas::Aba::Seguranca,
        std::sync::Arc::new(|_| Ok(Default::default())),
    );
    outro.abrir(&m, "Caio").unwrap();
    app.ferramentas.pedido_limites = Some(p.clone());
    quadros(&mut app, &ctx, 1);
    assert!(app.sessao.erro);
    assert!(
        app.sessao.mensagem.contains("Caio"),
        "{}",
        app.sessao.mensagem
    );
    outro.fechar();

    // Livre: os limites vão para a característica no modelo, e a trava é solta.
    app.ferramentas.pedido_limites = Some(p);
    quadros(&mut app, &ctx, 1);
    assert!(!app.sessao.erro, "{}", app.sessao.mensagem);
    let model = utsim_model::Model::load(&m).unwrap();
    let c = model
        .objects
        .iter()
        .filter_map(|o| o.quality.as_ref())
        .flat_map(|q| q.characteristics.iter())
        .find(|c| c.name == "diametro")
        .unwrap();
    assert_eq!((c.lsl, c.usl), (Some(24.97), Some(25.03)));
    outro.abrir(&m, "Caio").unwrap();
    assert!(outro.pode_editar());
}

#[test]
fn aba_manutencao_mostra_a_manutencao_simulada_do_no() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    let m = dir.path().join("manutencao.ron");
    std::fs::copy(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/manutencao.ron"),
        &m,
    )
    .unwrap();
    app.tela = Tela::Modelo;
    app.modelo.abrir(&m, "Ana").unwrap();
    app.modelo.selecionar("torno");
    app.modelo.mostrar_aba(utsim_edit::abas::Aba::Manutencao);
    let limite = Instant::now() + Duration::from_secs(120);
    while app.modelo.manutencao.ocupado() {
        assert!(Instant::now() < limite, "a manutenção não terminou a tempo");
        quadros(&mut app, &ctx, 1);
        std::thread::sleep(Duration::from_millis(50));
    }
    let r = app
        .modelo
        .manutencao
        .ok()
        .unwrap_or_else(|| panic!("erro: {:?}", app.modelo.manutencao.erro()));
    // Só os nós com quebras, com a disponibilidade em porcentagem.
    assert!(r.contains_key("torno") && r.contains_key("fresa"), "{r:?}");
    assert!(!r.contains_key("fila_torno"));
    let disp: f64 = r["torno"]
        .iter()
        .find(|(k, _)| k == "Disponibilidade (%)")
        .unwrap()
        .1
        .parse()
        .unwrap();
    assert!(disp > 50.0 && disp <= 100.0, "{disp}");
    let falhas: f64 = r["torno"]
        .iter()
        .find(|(k, _)| k == "Falhas por replicação")
        .unwrap()
        .1
        .parse()
        .unwrap();
    assert!(falhas > 0.0);

    // A aba desenha o bloco simulado.
    let mut saida = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
    saida.textures_delta.clear();
    let mut texto = String::new();
    for c in &saida.shapes {
        if let egui::epaint::Shape::Text(t) = &c.shape {
            texto.push_str(t.galley.text());
            texto.push('\n');
        }
    }
    assert!(texto.contains("Manutenção simulada"), "{texto}");
    assert!(texto.contains("MTBF simulado"), "{texto}");
}

#[test]
fn pedido_do_produto_volta_com_o_cpk_de_cada_caracteristica() {
    use utsim_troca::{Estado, Pedido, Resposta, acao};
    let dir = tempfile::tempdir().unwrap();
    let m = dir.path().join("linha.ron");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/inspecao_e_retrabalho.ron"
        ),
        &m,
    )
    .unwrap();
    let mut p = Pedido::novo("produto", acao::EDITAR_NO);
    p.contexto.modelo = Some(m.clone());
    p.contexto.no = Some("torno".into());
    p.entrada.replicacoes = Some(2);
    let caminho = p.gravar(&dir.path().join("troca")).unwrap();

    let mut app = App::new(Some(dir.path().join("cfg.json")));
    app.atender(&utsim_posto_ui::Abrir::de_args(Pedido::argumentos(
        &caminho,
    )));
    assert_eq!(app.tela, Tela::Modelo);
    utsim_posto_ui::abrir::ao_fechar(
        &mut app.ferramentas,
        &mut app.sessao,
        app.pedido.as_ref(),
        "qualidade",
        "0.0.0",
        Some(utsim_qualidade_app::app::capacidade_do_modelo),
    );

    let r = Resposta::ler(&p).unwrap().expect("resposta gravada");
    assert_eq!(r.estado, Estado::Concluido, "{:?}", r.mensagem);
    let res = r.resultado.expect("resultado");
    assert_eq!(res.ferramenta, "capacidade_simulada");
    assert_eq!(res.dados["replicacoes"], 2);
    let c = &res.dados["caracteristicas"][0];
    assert_eq!(c["nome"], "diametro");
    assert_eq!(c["lie"], 24.95);
    assert_eq!(c["lse"], 25.05);
    let cpk = c["cpk"].as_f64().expect("Cpk");
    assert!(cpk > 0.5 && cpk < 3.0, "{cpk}");
    assert!(c["pp"].as_f64().is_some() && c["ppk"].as_f64().is_some());
    assert!(c["cpk_lo"].as_f64().unwrap() <= cpk && cpk <= c["cpk_hi"].as_f64().unwrap());
}
