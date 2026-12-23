//! Tela do 8D sem janela: contexto egui sem renderizador.

use eframe::egui;
use utsim_lss_core::portfolio;
use utsim_lss_store::{Clock, Identity, ProjectFolder, SystemClock};
use utsim_qualidade_app::oito_d::TelaOitoD;
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::oito_d::{AcaoCorretiva, Causa, Porque, Tarefa, Verificacao};

fn quadro(app: &mut App, ctx: &egui::Context) -> String {
    let mut saida = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
    saida.textures_delta.clear();
    let mut texto = String::new();
    for c in &saida.shapes {
        if let egui::epaint::Shape::Text(t) = &c.shape {
            texto.push_str(t.galley.text());
            texto.push('\n');
        }
    }
    texto
}

#[test]
fn oito_d_do_inicio_ao_envio_para_a_carteira() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    app.tela = Tela::OitoD;
    quadro(&mut app, &ctx);

    // Novo 8D: o andamento mostra as oito disciplinas, e a tela abre a seguinte.
    app.oito_d.novo("");
    app.oito_d.atual.as_mut().unwrap().titulo = "Trinca na flange".into();
    let texto = quadro(&mut app, &ctx);
    for i in 1..=8 {
        assert!(texto.contains(&format!("D{i}\n")), "falta a D{i}");
    }
    assert_eq!(app.oito_d.etapa, 0);
    assert!(!texto.contains("O que protege o cliente"));
    assert!(texto.contains("Quem resolve"));
    assert!(texto.contains("Disciplina seguinte: D1 Equipe"));

    // Contenção atrasada aparece, na etapa dela.
    app.oito_d.etapa = 2;
    app.oito_d.atual.as_mut().unwrap().contencao.push(Tarefa {
        acao: "Separar o lote".into(),
        responsavel: "Bia".into(),
        prazo: "2020-01-01".into(),
        feita: false,
    });
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Contenção atrasada"));
    assert!(texto.contains("ATRASADA"));
    assert!(app.oito_d.enviar(&mut app.sessao).is_err());
    assert!(!app.oito_d.encerrar(&mut app.sessao));

    // Já foi para a unidade sozinho; encerrar continua sendo um ato.
    assert!(!app.oito_d.tem_mudancas());
    assert!(TelaOitoD::lista(&app.sessao)[0].encerrado_em.is_empty());
    assert_eq!(TelaOitoD::lista(&app.sessao).len(), 1);

    // Completa D1 a D7.
    {
        let d = app.oito_d.atual.as_mut().unwrap();
        d.equipe = vec!["Ana".into(), "Bia".into()];
        d.lider = "Ana".into();
        d.problema.o_que = "Trinca".into();
        d.problema.onde = "Torno 2".into();
        d.problema.quanto = "3 %".into();
        d.contencao[0].feita = true;
        d.causas.push(Causa {
            id: "c1".into(),
            categoria: "metodo".into(),
            texto: "Avanço alto".into(),
            confirmada: true,
            ..Causa::default()
        });
        d.porques.push(Porque {
            id: "w1".into(),
            pai: Some("c1".into()),
            texto: "Ninguém revisou a receita".into(),
            raiz: true,
        });
        d.acoes.push(AcaoCorretiva {
            tarefa: Tarefa {
                acao: "Reduzir o avanço".into(),
                responsavel: "Ana".into(),
                prazo: "2026-12-01".into(),
                feita: true,
            },
            verificacao: Some(Verificacao {
                metodo: "carta".into(),
                indicador: "refugo".into(),
                antes: 3.0,
                depois: 0.5,
                confirmada: true,
                ..Verificacao::default()
            }),
        });
        d.prevencao.fmea_atualizado = true;
        d.prevencao.plano_controle_atualizado = true;
        assert!(d.pode_encerrar());
        assert_eq!(d.proxima(), Some(7));
        assert!(d.cadeia("c1").is_some());
    }
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Disciplina seguinte: D8 Encerramento"));
    assert!(app.oito_d.encerrar(&mut app.sessao));
    app.oito_d.atual.as_mut().unwrap().licoes = "Revisar a receita a cada troca".into();
    assert!(app.oito_d.atual.as_ref().unwrap().proxima().is_none());
    assert!(app.oito_d.gravar(&mut app.sessao));

    // Envio à carteira do Seis Sigma.
    let me = Identity {
        person: SystemClock.new_id(),
        name: "Ana".into(),
        email: "ana@exemplo.org".into(),
    };
    let caminho = dir.path().join("Carteira.lss");
    ProjectFolder::create_portfolio(
        &caminho,
        "Carteira",
        "Planta 1",
        "Programa",
        &me,
        &SystemClock,
        None,
    )
    .unwrap();
    app.oito_d.carteira = caminho.display().to_string();
    // Sem nome e e-mail válidos não envia.
    assert!(app.oito_d.enviar(&mut app.sessao).is_err());
    app.oito_d.nome = "Ana".into();
    app.oito_d.email = "ana@exemplo.org".into();
    let envio = app.oito_d.enviar(&mut app.sessao).expect("envio");
    let guardado = app.oito_d.atual.as_ref().unwrap().ideia_seis_sigma.clone();
    assert_eq!(guardado, Some(envio.ideia.to_string()));
    assert!(app.oito_d.gravar(&mut app.sessao));
    assert_eq!(
        TelaOitoD::lista(&app.sessao)[0].ideia_seis_sigma,
        Some(envio.ideia.to_string())
    );
    let pasta = ProjectFolder::open(&caminho, &me, None).unwrap();
    let ideias = portfolio::ideas(pasta.state(), pasta.project_id());
    assert!(ideias.iter().any(|i| i.id == envio.ideia));
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Enviado como ideia"));
}
