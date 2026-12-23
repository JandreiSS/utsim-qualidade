//! A reclamação de cliente e a NC de fornecedor: a NC guarda a origem externa (o cliente, o
//! número da reclamação e o prazo de resposta; o fornecedor e o lote recebido). A reclamação
//! tem os prazos de 24 h para conter e de 10 dias (ou o do cliente) para responder; a resposta
//! entra nas ações em aberto, o 8D aberto dela mostra os prazos e o Início conta as reclamações
//! sem resposta. Com `UTSIM_CAPTURAS=<pasta>` o formulário vai para `qualidade_reclamacao.png`
//! e o 8D para `qualidade_reclamacao_8d.png`.

use eframe::egui::{self, Context, vec2};
use utsim_posto_ui::util::{data_de_dias, hoje};
use utsim_qualidade_app::acoes::{self, Tipo};
use utsim_qualidade_app::nc::{self, NaoConformidade, Origem, TextosNc, dias_de_data};
use utsim_qualidade_app::{App, Tela, painel};
use utsim_ui_tema::captura::Captura;

fn dia(d: i64) -> String {
    data_de_dias(dias_de_data(&hoje()).unwrap() + d)
}

fn reclamacao(data: &str) -> NaoConformidade {
    NaoConformidade {
        data: data.into(),
        objeto: "Flange 80".into(),
        defeito: "Rebarba na furação".into(),
        quantidade: 40,
        origem: Origem::Cliente,
        cliente: "Montadora Sul".into(),
        reclamacao: "R-1042".into(),
        responsavel: "Ana".into(),
        ..NaoConformidade::default()
    }
}

#[test]
fn os_prazos_e_a_origem_por_extenso() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let mut n = reclamacao("2026-12-01");
    assert_eq!(n.prazo_contencao().as_deref(), Some("2026-12-02"));
    assert_eq!(n.dias_para_responder(), 10);
    assert_eq!(n.prazo_resposta().as_deref(), Some("2026-12-11"));
    assert_eq!(
        n.origem_por_extenso(),
        "Cliente Montadora Sul · reclamação R-1042"
    );
    assert!(n.resposta_pendente());
    assert!(!n.resposta_atrasada("2026-12-11"));
    assert!(n.resposta_atrasada("2026-12-12"));
    // O prazo do cliente vale no lugar dos 10 dias.
    n.dias_resposta = 3;
    assert_eq!(n.prazo_resposta().as_deref(), Some("2026-12-04"));
    n.respondida_em = "2026-12-03".into();
    assert!(!n.resposta_pendente());
    assert!(!n.resposta_atrasada("2026-12-30"));

    // Fornecedor: o lote recebido; sem prazos de cliente.
    let f = NaoConformidade {
        data: "2026-12-01".into(),
        origem: Origem::Fornecedor,
        fornecedor: "Aços Lima".into(),
        lote: "L-77".into(),
        ..NaoConformidade::default()
    };
    assert_eq!(f.origem_por_extenso(), "Fornecedor Aços Lima · lote L-77");
    assert_eq!(f.prazo_resposta(), None);
    assert!(!f.resposta_pendente());
    // Sem nome, fica só a origem.
    let s = NaoConformidade {
        origem: Origem::Cliente,
        ..NaoConformidade::default()
    };
    assert_eq!(s.origem_por_extenso(), "Cliente");
    // A NC interna não grava os campos novos.
    let j = serde_json::to_string(&NaoConformidade::default()).unwrap();
    for c in [
        "cliente",
        "reclamacao",
        "dias_resposta",
        "respondida_em",
        "fornecedor",
        "lote",
    ] {
        assert!(!j.contains(c), "{j}");
    }
    // O 8D aberto da reclamação diz como o problema foi percebido.
    let d = nc::oito_d_da_nc(&reclamacao("2026-12-01"), &[]);
    assert_eq!(
        d.problema.como_percebido,
        "Cliente Montadora Sul · reclamação R-1042"
    );
}

/// A unidade com uma reclamação vencida, uma NC de fornecedor e uma interna.
fn com_reclamacao(dir: &std::path::Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    app.nc.nova = reclamacao(&dia(-12));
    assert!(app.nc.registrar(&mut app.sessao));
    // Ao gravar, sai o que não é da origem escolhida.
    app.nc.nova = NaoConformidade {
        data: dia(-5),
        objeto: "Eixo 20".into(),
        defeito: "Dureza baixa".into(),
        quantidade: 300,
        origem: Origem::Fornecedor,
        fornecedor: "Aços Lima".into(),
        lote: "L-77".into(),
        cliente: "sobra".into(),
        custo: 450.0,
        ..NaoConformidade::default()
    };
    assert!(app.nc.registrar(&mut app.sessao));
    app.nc.nova = NaoConformidade {
        data: dia(-2),
        objeto: "Flange 80".into(),
        defeito: "Risco".into(),
        quantidade: 4,
        ..NaoConformidade::default()
    };
    assert!(app.nc.registrar(&mut app.sessao));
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
fn a_resposta_nas_acoes_no_painel_e_no_8d() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = com_reclamacao(dir.path());
    let ncs = nc::lista(&app.sessao);
    let f = ncs.iter().find(|n| n.origem == Origem::Fornecedor).unwrap();
    assert!(f.cliente.is_empty());
    assert_eq!(f.lote, "L-77");

    // A resposta ao cliente entra nas ações em aberto, vencida.
    let v = acoes::da_unidade(&app.sessao);
    let r = v.iter().find(|a| a.tipo == Tipo::Resposta).unwrap();
    assert_eq!(r.prazo, dia(-2));
    assert_eq!(
        r.acao,
        "Responder a reclamação: Cliente Montadora Sul · reclamação R-1042"
    );
    assert!(acoes::situacao(&r.prazo, &hoje()).atrasada());
    let cartao = |app: &App| {
        painel::indicadores(app)
            .into_iter()
            .find(|c| c.titulo == "Reclamações sem resposta")
            .unwrap()
    };
    let c = cartao(&app);
    assert_eq!(
        (c.valor.as_str(), c.detalhe.as_str()),
        ("1", "1 resposta vencida")
    );
    assert!(c.alerta);

    // A tabela das NC mostra o cliente e o fornecedor.
    app.tela = Tela::Nc;
    let t = texto(&mut app, &ctx);
    assert!(
        t.contains("Cliente Montadora Sul · reclamação R-1042"),
        "{t}"
    );
    assert!(t.contains("Fornecedor Aços Lima · lote L-77"), "{t}");

    // O 8D aberto da reclamação mostra os prazos do cliente.
    let n = ncs.iter().find(|n| n.origem == Origem::Cliente).unwrap();
    app.atender_nc(nc::Pedido::NovoOitoD {
        nc: n.id.clone(),
        d: Box::new(nc::oito_d_da_nc(n, &[])),
    });
    assert!(app.oito_d.gravar(&mut app.sessao));
    texto(&mut app, &ctx);
    let t = texto(&mut app, &ctx);
    assert!(
        t.contains("Reclamação: Cliente Montadora Sul · reclamação R-1042"),
        "{t}"
    );
    assert!(
        t.contains(&format!(
            "Contenção até {}",
            utsim_qualidade_app::datas::dt(&dia(-11))
        )),
        "{t}"
    );
    assert!(
        t.contains(&format!(
            "Resposta até {} (10 dias)",
            utsim_qualidade_app::datas::dt(&dia(-2))
        )),
        "{t}"
    );

    // "Respondida" grava a data de hoje na NC e a ação sai.
    assert!(acoes::marcar_feita(&mut app.sessao, r));
    let n = nc::lista(&app.sessao)
        .into_iter()
        .find(|n| n.origem == Origem::Cliente)
        .unwrap();
    assert_eq!(n.respondida_em, hoje());
    assert!(
        !acoes::da_unidade(&app.sessao)
            .iter()
            .any(|a| a.tipo == Tipo::Resposta)
    );
    let c = cartao(&app);
    assert_eq!(
        (c.valor.as_str(), c.detalhe.as_str()),
        ("0", "de 1 reclamação")
    );
    assert!(!c.alerta);
    let t = texto(&mut app, &ctx);
    assert!(
        t.contains(&format!(
            "respondida em {}",
            utsim_qualidade_app::datas::dt(&hoje())
        )),
        "{t}"
    );
}

#[test]
fn reclamacao_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_reclamacao(dir.path());
    let n = nc::lista(&app.sessao)
        .into_iter()
        .find(|n| n.origem == Origem::Cliente)
        .unwrap();
    // O formulário com a reclamação aberta para editar.
    app.editar_nc(&n.id);
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 900.0));
    let form = cap.imagem(3, |ui| app.draw(ui));
    // O 8D da reclamação.
    app.atender_nc(nc::Pedido::NovoOitoD {
        nc: n.id.clone(),
        d: Box::new(nc::oito_d_da_nc(&n, &[])),
    });
    assert!(app.oito_d.gravar(&mut app.sessao));
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 760.0));
    let oito = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        form.salvar_png(&d.join("qualidade_reclamacao.png"))
            .unwrap();
        oito.salvar_png(&d.join("qualidade_reclamacao_8d.png"))
            .unwrap();
    }
}

#[test]
fn por_cliente_e_por_fornecedor_no_periodo() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let n = |data: &str, origem, quem: &str, extra: &str, q, custo, resp: &str| {
        let mut n = NaoConformidade {
            data: data.into(),
            defeito: "x".into(),
            quantidade: q,
            origem,
            custo,
            ..NaoConformidade::default()
        };
        if origem == Origem::Cliente {
            n.cliente = quem.into();
            n.reclamacao = extra.into();
            n.respondida_em = resp.into();
        } else {
            n.fornecedor = quem.into();
            n.lote = extra.into();
        }
        n
    };
    let v = [
        // Respondida no prazo, respondida atrasada, sem resposta e vencida.
        n(
            "2026-11-02",
            Origem::Cliente,
            "Montadora Sul",
            "R-1",
            40,
            100.0,
            "2026-11-05",
        ),
        n(
            "2026-11-03",
            Origem::Cliente,
            "Montadora Sul",
            "R-2",
            10,
            0.0,
            "2026-11-20",
        ),
        n(
            "2026-11-10",
            Origem::Cliente,
            "Tratores Norte",
            "R-9",
            60,
            50.0,
            "",
        ),
        n(
            "2026-11-04",
            Origem::Fornecedor,
            "Aços Lima",
            "L-1",
            300,
            450.0,
            "",
        ),
        n(
            "2026-11-05",
            Origem::Fornecedor,
            "Aços Lima",
            "L-1",
            20,
            0.0,
            "",
        ),
        n(
            "2026-11-06",
            Origem::Fornecedor,
            "Aços Lima",
            "L-2",
            5,
            0.0,
            "",
        ),
        n("2026-11-07", Origem::Fornecedor, "", "", 2, 0.0, ""),
        // Fora do período.
        n(
            "2026-10-30",
            Origem::Cliente,
            "Montadora Sul",
            "R-0",
            99,
            0.0,
            "",
        ),
    ];
    let (c, f) = painel::externos(&v, "2026-11-01", "2026-11-30", "2026-12-04");
    assert_eq!(c.len(), 2);
    assert_eq!(c[0].nome, "Tratores Norte");
    assert_eq!((c[0].ncs, c[0].pecas, c[0].fora_do_prazo), (1, 60, 1));
    assert_eq!(c[1].nome, "Montadora Sul");
    assert_eq!((c[1].ncs, c[1].pecas, c[1].fora_do_prazo), (2, 50, 1));
    assert!((c[1].custo - 100.0).abs() < 1e-9);
    assert_eq!(f.len(), 2);
    assert_eq!(
        (f[0].nome.as_str(), f[0].ncs, f[0].lotes, f[0].pecas),
        ("Aços Lima", 3, 2, 325)
    );
    assert_eq!(f[1].nome, "(sem nome)");
    assert_eq!(f[1].lotes, 0);
}

#[test]
fn o_painel_e_o_relatorio_por_cliente_e_fornecedor() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_reclamacao(dir.path());
    // A produção apontada dá a base do PPM de cliente.
    app.producao.novo = utsim_qualidade_app::producao::Apontamento {
        data: dia(-3),
        produzidas: 20_000,
        ..Default::default()
    };
    assert!(app.producao.gravar(&mut app.sessao));
    app.painel = painel::EstadoPainel {
        periodo: nc::Periodo::Intervalo,
        de: dia(-13),
        ate: dia(0),
    };
    let c = painel::comparativo(&app.sessao, &app.painel, &hoje());
    assert_eq!(c.atual.reclamacoes, 1);
    assert_eq!(c.atual.ncs_fornecedor, 1);
    assert_eq!(c.atual.ppm_cliente(), Some(2000.0));
    let l = c.linhas();
    let ppm = l.iter().find(|x| x.titulo == "PPM de cliente").unwrap();
    assert_eq!(ppm.valor, "2.000");
    let (cab, linhas) = c.tabela_clientes();
    assert_eq!(cab[0], "Cliente");
    assert_eq!(
        linhas[0],
        ["Montadora Sul", "1", "40", "100,0 %", "–", "–", "0,00", "1"]
    );
    let (_, linhas) = c.tabela_fornecedores();
    assert_eq!(
        linhas[0],
        ["Aços Lima", "1", "1", "300", "100,0 %", "–", "–", "450,00"]
    );

    let cartoes = painel::indicadores(&app);
    let doc = painel::documento(&cartoes, &c, &[], "Fábrica", "2026-12-04");
    let t = doc.tables();
    assert_eq!(t.len(), 4);
    assert_eq!(t[2].0, "Por cliente");
    assert_eq!(t[3].0, "Por fornecedor");

    // O Início com as duas tabelas e o relatório exportado.
    app.tela = Tela::Inicial;
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 1360.0));
    let inicio = cap.imagem(3, |ui| app.draw(ui));
    assert!(painel::exportar(&mut app));
    let raiz = app.sessao.unidade.as_ref().unwrap().raiz().to_path_buf();
    let rel = raiz.join("relatorios");
    assert!(rel.join("painel_qualidade.pdf").exists(), "{rel:?}");
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        inicio
            .salvar_png(&d.join("qualidade_reclamacao_painel.png"))
            .unwrap();
        for ext in ["pdf", "html"] {
            std::fs::copy(
                rel.join(format!("painel_qualidade.{ext}")),
                d.join(format!("qualidade_reclamacao_painel.{ext}")),
            )
            .unwrap();
        }
    }
}
