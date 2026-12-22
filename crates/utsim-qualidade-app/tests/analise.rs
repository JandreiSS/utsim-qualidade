//! A análise crítica do mês: os números do mês comparados com o mês anterior inteiro, o
//! Pareto das NC do mês com a parte e o acumulado, a ata (participantes e decisões) gravada
//! por mês e o relatório em HTML e PDF com tudo isso, os documentos e as ações em aberto.
//! Com `UTSIM_CAPTURAS=<pasta>` a tela vai para `qualidade_analise.png` e o relatório para
//! `qualidade_analise.pdf` (e `.html`).
//!
//! O retrato: a ata guarda os cartões, os documentos e as ações do dia em que foi gravada; o
//! relatório tirado depois mostra o retrato, e a análise seguinte diz as ações que fecharam
//! (capturas `qualidade_analise_retrato.png` e `.pdf`).

use eframe::egui::{Context, vec2};
use utsim_qualidade_app::analise::{self, AnaliseCritica};
use utsim_qualidade_app::nc::{self, NaoConformidade, Origem};
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::oito_d::{OitoD, Tarefa};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_ui_tema::captura::Captura;

fn nc(data: &str, defeito: &str, n: u32, origem: Origem) -> NaoConformidade {
    NaoConformidade {
        data: data.into(),
        defeito: defeito.into(),
        quantidade: n,
        origem,
        encerrada: true,
        ..NaoConformidade::default()
    }
}

fn unidade(dir: &std::path::Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    for n in [
        nc("2026-10-08", "Rebarba", 4, Origem::Interna),
        nc("2026-11-03", "Rebarba", 12, Origem::Interna),
        nc("2026-11-10", "Diâmetro fora", 6, Origem::Interna),
        nc("2026-11-21", "Rebarba", 8, Origem::Cliente),
        nc("2026-11-28", "Risco", 4, Origem::Interna),
        nc("2026-12-02", "Risco", 50, Origem::Interna),
    ] {
        u.gravar(nc::COLECAO, "", &n).unwrap();
    }
    u.gravar(
        utsim_qualidade_core::oito_d::COLECAO,
        "",
        &OitoD {
            titulo: "Rebarba no furo".into(),
            aberto_em: "2026-11-05".into(),
            contencao: vec![Tarefa {
                acao: "Separar o lote 42".into(),
                responsavel: "Bruno".into(),
                prazo: "2026-11-20".into(),
                feita: false,
            }],
            ..OitoD::default()
        },
    )
    .unwrap();
    let torno = u
        .gravar_posto(&utsim_posto::Posto {
            nome: "Torno CNC".into(),
            ..Default::default()
        })
        .unwrap();
    u.gravar(
        CONTROLE,
        "",
        &LinhaControle {
            posto: torno,
            caracteristica: "Diâmetro".into(),
            ..LinhaControle::default()
        },
    )
    .unwrap();
    app.sessao.mudou();
    app
}

#[test]
fn os_meses() {
    assert_eq!(analise::mes_padrao("2026-12-14"), "2026-11");
    assert_eq!(analise::mes_padrao("2027-01-03"), "2026-12");
    assert_eq!(analise::mes_seguinte("2026-12"), "2027-01");
    assert_eq!(analise::mes_anterior("2026-01"), "2025-12");
    assert_eq!(
        analise::limites("2028-02"),
        ("2028-02-01".to_string(), "2028-02-29".to_string())
    );
    assert!(analise::mes_valido("2026-11"));
    assert!(!analise::mes_valido("2026-13") && !analise::mes_valido("11/2026"));
}

#[test]
fn o_mes_comparado_o_pareto_e_a_ata() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());

    // Novembro contra outubro inteiro.
    let c = analise::comparativo(&app.sessao, "2026-11");
    assert_eq!(
        (c.de.as_str(), c.ate.as_str()),
        ("2026-11-01", "2026-11-30")
    );
    assert_eq!(
        (c.atual.ncs, c.atual.pecas, c.atual.reclamacoes),
        (4, 30, 1)
    );
    let (a, b, n) = c.anterior.as_ref().unwrap();
    assert_eq!(
        (a.as_str(), b.as_str(), n.ncs),
        ("2026-10-01", "2026-10-31", 1)
    );
    assert_eq!(c.atual.abertos_8d, 1);

    // O Pareto de novembro por defeito: a rebarba primeiro, e o acumulado fecha em 100 %.
    let postos = app.sessao.unidade.as_ref().unwrap().postos();
    let p = analise::pareto(&app.sessao, "2026-11", &postos);
    let g: Vec<(&str, f64)> = p.iter().map(|l| (l.grupo.as_str(), l.pecas)).collect();
    assert_eq!(
        g,
        [("Rebarba", 20.0), ("Diâmetro fora", 6.0), ("Risco", 4.0)]
    );
    assert!((p[0].parte - 66.666).abs() < 0.01);
    assert!((p[2].acumulado - 100.0).abs() < 1e-9);

    // A ata: o mês tem de ser AAAA-MM; grava uma por mês.
    let cartoes = utsim_qualidade_app::painel::indicadores(&app);
    assert!(!analise::gravar(&mut app.sessao, "nov", "x", "y", &cartoes));
    assert_eq!(
        app.sessao.mensagem,
        "O mês se escreve AAAA-MM, por exemplo 2026-11."
    );
    assert!(analise::gravar(
        &mut app.sessao,
        "2026-11",
        "Ana, Bruno, direção",
        "Rebarba: trocar a broca a cada 500 furos (Bruno, 15/12).",
        &cartoes
    ));
    let a: AnaliseCritica = analise::do_mes(&app.sessao, "2026-11").unwrap();
    assert_eq!(a.participantes, "Ana, Bruno, direção");
    assert_eq!(a.autor, "Ana");
    assert!(analise::do_mes(&app.sessao, "2026-10").is_none());

    // A tela abre no mês pedido com a ata gravada.
    app.tela = Tela::Analise;
    app.analise.escolher(&app.sessao, "2026-11");
    assert!(app.analise.decisoes.starts_with("Rebarba: trocar a broca"));
    let mut cap = Captura::new(Context::default(), vec2(1300.0, 900.0));
    let img = cap.imagem(3, |ui| app.draw(ui));

    // O relatório: a ata, o Pareto, os documentos e as ações.
    let cartoes = utsim_qualidade_app::painel::indicadores(&app);
    app.analise
        .decisoes
        .push_str("\nRevisar o plano de controle do torno.");
    assert!(app.analise.exportar(&cartoes, Vec::new(), &mut app.sessao));
    assert!(
        analise::do_mes(&app.sessao, "2026-11")
            .unwrap()
            .decisoes
            .ends_with("Revisar o plano de controle do torno.")
    );
    let raiz = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .raiz()
        .join("relatorios");
    let h = std::fs::read_to_string(raiz.join("analise_critica_2026-11.html")).unwrap();
    for t in [
        "Análise crítica de 2026-11",
        "Pareto das não conformidades",
        "Rebarba",
        "66,7 %",
        "Documentos por revisar ou aprovar",
        "Diâmetro",
        "Separar o lote 42",
        // A contenção do 8D e a resposta à reclamação de cliente.
        "2 ações em aberto, 2 atrasadas.",
        "Participantes: Ana, Bruno, direção.",
        "trocar a broca a cada 500 furos",
    ] {
        assert!(h.contains(t), "{t}");
    }
    assert!(raiz.join("analise_critica_2026-11.pdf").exists());

    if let Some(c) = std::env::var_os("UTSIM_CAPTURAS") {
        let c = std::path::PathBuf::from(c);
        std::fs::create_dir_all(&c).unwrap();
        img.salvar_png(&c.join("qualidade_analise.png")).unwrap();
        for ext in ["pdf", "html"] {
            std::fs::copy(
                raiz.join(format!("analise_critica_2026-11.{ext}")),
                c.join(format!("qualidade_analise.{ext}")),
            )
            .unwrap();
        }
    }
    utsim_idiomas::definir_nesta_thread(None);
}

/// Copia a pasta para um lugar que ainda não existe.
fn copiar_pasta(de: &std::path::Path, para: &std::path::Path) {
    assert!(!para.exists(), "{} já existe", para.display());
    std::fs::create_dir_all(para).unwrap();
    for e in std::fs::read_dir(de).unwrap().flatten() {
        let destino = para.join(e.file_name());
        if e.path().is_dir() {
            copiar_pasta(&e.path(), &destino);
        } else {
            std::fs::copy(e.path(), destino).unwrap();
        }
    }
}

/// Muda o 8D da unidade.
fn mudar_8d(app: &mut App, muda: impl FnOnce(&mut OitoD)) {
    let u = app.sessao.unidade.as_mut().unwrap();
    let c = utsim_qualidade_core::oito_d::COLECAO;
    let mut d = u.estado().lista::<OitoD>(c).pop().unwrap();
    let id = d.id.clone();
    muda(&mut d);
    u.gravar(c, &id, &d).unwrap();
    app.sessao.mudou();
}

fn tarefa(acao: &str) -> Tarefa {
    Tarefa {
        acao: acao.into(),
        responsavel: "Bruno".into(),
        prazo: "2026-11-20".into(),
        feita: false,
    }
}

#[test]
fn a_ata_guarda_o_retrato_e_o_mes_seguinte_diz_o_que_fechou() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    let cartoes = |app: &App| utsim_qualidade_app::painel::indicadores(app);

    // A ata de outubro, gravada em 5 de novembro: a contenção e a resposta em aberto.
    let c = cartoes(&app);
    let s = &mut app.sessao;
    assert!(analise::gravar_em(
        s,
        "2026-10",
        "Ana",
        "",
        &c,
        "2026-11-05"
    ));
    let r = analise::do_mes(s, "2026-10").unwrap().retrato.unwrap();
    assert_eq!(r.em, "2026-11-05");
    // No dia do retrato, a contenção (prazo 20/11) ainda não estava atrasada.
    let atrasadas = r.contagem().1;
    assert_eq!(r.acoes.len(), 2);
    assert!(
        r.acoes
            .iter()
            .any(|a| a.acao == "Contenção: Separar o lote 42")
    );
    assert!(atrasadas < 2, "{:?}", r.acoes);
    assert_eq!(r.documentos.len(), 1);

    // Em novembro a contenção ficou feita e entraram outras duas.
    mudar_8d(&mut app, |d| {
        d.contencao[0].feita = true;
        d.contencao.push(tarefa("Trocar a broca"));
        d.contencao.push(tarefa("Avisar o cliente"));
    });
    let c = cartoes(&app);
    let s = &mut app.sessao;
    assert!(analise::gravar_em(
        s,
        "2026-11",
        "Ana, Bruno",
        "",
        &c,
        "2026-12-04"
    ));
    let nov = analise::do_mes(s, "2026-11").unwrap().retrato.unwrap();
    let g = analise::seguimento(s, "2026-11", &nov).unwrap();
    assert_eq!((g.mes.as_str(), g.antes, g.novas), ("2026-10", 2, 2));
    assert_eq!(g.continuam(), 1);
    assert_eq!(g.fechadas.len(), 1);
    assert_eq!(g.fechadas[0].acao, "Contenção: Separar o lote 42");
    assert!(
        analise::seguimento(s, "2026-10", &r).is_none(),
        "a primeira análise"
    );

    // Depois da reunião tudo se resolve; o relatório de novembro mostra o retrato.
    mudar_8d(&mut app, |d| {
        for t in &mut d.contencao {
            t.feita = true;
        }
    });
    app.tela = Tela::Analise;
    app.analise.escolher(&app.sessao, "2026-11");
    let c = cartoes(&app);
    assert!(app.analise.exportar(&c, Vec::new(), &mut app.sessao));
    let a = analise::do_mes(&app.sessao, "2026-11").unwrap();
    assert_eq!(
        a.retrato.as_ref(),
        Some(&nov),
        "exportar não troca o retrato"
    );
    let rel = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .raiz()
        .join("relatorios");
    let h = std::fs::read_to_string(rel.join("analise_critica_2026-11.html")).unwrap();
    for t in [
        "estado da unidade em 2026-12-04",
        "são os de 2026-12-04",
        "Ações fechadas desde a análise anterior:",
        "Trocar a broca",
        "Desde a análise anterior",
        "Análise de 2026-10 (retrato de 2026-11-05): 2 ações em aberto, 1 fechou, 1 continua. 2 novas.",
        "Separar o lote 42",
    ] {
        assert!(h.contains(t), "{t}");
    }

    let mut cap = Captura::new(Context::default(), vec2(1300.0, 900.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(c) = std::env::var_os("UTSIM_CAPTURAS") {
        let c = std::path::PathBuf::from(c);
        std::fs::create_dir_all(&c).unwrap();
        img.salvar_png(&c.join("qualidade_analise_retrato.png"))
            .unwrap();
        std::fs::copy(
            rel.join("analise_critica_2026-11.pdf"),
            c.join("qualidade_analise_retrato.pdf"),
        )
        .unwrap();
    }

    // A linha de comando abre o app na unidade; com `UTSIM_EXEMPLO=<pasta>` a unidade fica
    // em `<pasta>/analise_retrato`, para abrir assim.
    let raiz = app.sessao.unidade.as_ref().unwrap().raiz().to_path_buf();
    let (pasta, resto) = utsim_qualidade_app::app::unidade_dos_args([
        format!("--utsim-unidade={}", raiz.display()),
        "--utsim-no=Torno".to_string(),
    ]);
    assert_eq!(resto, ["--utsim-no=Torno"]);
    let mut outro = App::new(Some(dir.path().join("cfg2.json")));
    assert!(outro.abrir_unidade(&pasta.unwrap()));
    assert_eq!(analise::gravadas(&outro.sessao).len(), 2);
    assert!(!outro.abrir_unidade(&dir.path().join("nao_existe")));
    if let Some(c) = std::env::var_os("UTSIM_EXEMPLO") {
        copiar_pasta(&raiz, &std::path::PathBuf::from(c).join("analise_retrato"));
    }

    // Só o botão refaz o retrato; no mesmo dia, gravar a ata também o atualiza.
    let s = &mut app.sessao;
    assert!(analise::refazer_retrato(s, "2026-11", &c, "2026-12-20"));
    let r = analise::do_mes(s, "2026-11").unwrap().retrato.unwrap();
    assert_eq!((r.em.as_str(), r.acoes.len()), ("2026-12-20", 1));
    utsim_idiomas::definir_nesta_thread(None);
}

#[test]
fn a_mesma_acao_de_um_mes_para_o_outro() {
    use utsim_qualidade_app::retrato::{AcaoAberta, Retrato, seguimento};
    let a = |indice, acao: &str| AcaoAberta {
        registro: "8d:x".into(),
        tipo: "corretiva".into(),
        indice,
        acao: acao.into(),
        ..AcaoAberta::default()
    };
    let r = |acoes: Vec<AcaoAberta>| Retrato {
        acoes,
        ..Retrato::default()
    };
    // Tirada a primeira, a segunda sobe para o lugar dela: fechou a primeira.
    let g = seguimento("m", &r(vec![a(0, "A"), a(1, "B")]), &r(vec![a(0, "B")]));
    assert_eq!(g.fechadas, [a(0, "A")]);
    assert_eq!((g.continuam(), g.novas), (1, 0));
    // O texto mudou no mesmo lugar: é a mesma ação.
    let g = seguimento("m", &r(vec![a(0, "A")]), &r(vec![a(0, "A, com prazo")]));
    assert_eq!((g.fechadas.len(), g.novas), (0, 0));
    // Uma ata antiga, sem retrato, ainda se lê.
    let v: AnaliseCritica = serde_json::from_str(r#"{"mes":"2026-09"}"#).unwrap();
    assert!(v.retrato.is_none());
}
