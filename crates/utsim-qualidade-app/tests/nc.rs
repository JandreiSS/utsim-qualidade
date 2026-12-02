//! Registro de não conformidades: gravar, Pareto, custo no Custo da qualidade, encerrar
//! só com disposição e o 8D que nasce da NC e fica ligado a ela.

use eframe::egui;
use utsim_qualidade_app::nc::{self, Disposicao, NaoConformidade, Origem, Por};
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::custos::Categoria;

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

fn registrar(app: &mut App, defeito: &str, quantidade: u32, origem: Origem, custo: f64) {
    app.nc.nova = NaoConformidade {
        data: "2026-12-01".into(),
        objeto: "torno".into(),
        defeito: defeito.into(),
        quantidade,
        origem,
        custo,
        ..NaoConformidade::default()
    };
    assert!(app.nc.registrar(&mut app.sessao));
}

#[test]
fn registra_mostra_o_pareto_e_leva_o_custo() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    app.tela = Tela::Nc;
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Nenhuma não conformidade"), "{texto}");

    // Sem defeito ou sem quantidade, não grava.
    app.nc.nova = NaoConformidade::default();
    assert!(!app.nc.registrar(&mut app.sessao));

    registrar(&mut app, "rebarba", 12, Origem::Interna, 30.0);
    registrar(&mut app, "risco", 3, Origem::Cliente, 250.0);
    registrar(&mut app, "rebarba", 5, Origem::Interna, 0.0);
    let todas = nc::lista(&app.sessao);
    assert_eq!(todas.len(), 3);
    assert!(todas.iter().all(|n| n.autor == "Ana" && !n.encerrada));

    let p = nc::pareto(&todas, Por::Defeito, &[]);
    assert_eq!(p, vec![("rebarba".into(), 17.0), ("risco".into(), 3.0)]);
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Pareto das peças não conformes"), "{texto}");
    assert!(texto.contains("rebarba responde por 85 %"), "{texto}");

    // O custo vai para o Custo da qualidade: cliente é falha externa, o resto interna, e a
    // NC sem custo não entra.
    let l = nc::lancamentos(&todas, &[]);
    assert_eq!(l.len(), 2);
    let externa: f64 = l
        .iter()
        .filter(|x| x.categoria == Some(Categoria::FalhaExterna))
        .map(|x| x.valor)
        .sum();
    assert_eq!(externa, 250.0);
    let com = utsim_qualidade_app::custos::TelaCustos::com_nc(&app.sessao);
    assert_eq!(com.len(), 2);

    // Encerrar pede a disposição; com ela, a NC sai das abertas.
    let mut n = todas.iter().find(|n| n.defeito == "risco").unwrap().clone();
    assert_eq!(n.disposicao, Disposicao::Pendente);
    n.disposicao = Disposicao::Retrabalho;
    n.encerrada = true;
    nc::TelaNc::regravar(&mut app.sessao, &n, "ok");
    let todas = nc::lista(&app.sessao);
    assert_eq!(todas.iter().filter(|n| !n.encerrada).count(), 2);

    // Desfazer volta a gravação.
    app.sessao.desfazer();
    assert!(nc::lista(&app.sessao).iter().all(|n| !n.encerrada));
}

#[test]
fn a_nc_abre_um_8d_ligado_a_ela() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    registrar(&mut app, "risco", 3, Origem::Cliente, 0.0);
    let n = nc::lista(&app.sessao).remove(0);
    let d = nc::oito_d_da_nc(&n, &[]);
    assert_eq!(d.titulo, "NC: risco");
    assert_eq!(d.origem, "nc");
    assert_eq!(d.problema.onde, "torno");
    assert_eq!(d.problema.quando, "2026-12-01");
    assert!(!d.id.is_empty());
    let id = d.id.clone();

    app.atender_nc(nc::Pedido::NovoOitoD {
        nc: n.id.clone(),
        d: Box::new(d),
    });
    assert_eq!(app.tela, Tela::OitoD);
    assert!(app.oito_d.tem_mudancas());
    // Enquanto o 8D não é gravado, a NC não aponta para ele.
    quadro(&mut app, &ctx);
    assert_eq!(nc::lista(&app.sessao)[0].oito_d, None);
    assert!(app.oito_d.gravar(&mut app.sessao));
    assert_eq!(app.oito_d.atual.as_ref().unwrap().id, id);
    quadro(&mut app, &ctx);
    assert_eq!(
        nc::lista(&app.sessao)[0].oito_d.as_deref(),
        Some(id.as_str())
    );

    // Da NC, "Ver 8D" abre o mesmo 8D.
    app.oito_d.atual = None;
    app.tela = Tela::Nc;
    app.atender_nc(nc::Pedido::AbrirOitoD(id.clone()));
    assert_eq!(app.tela, Tela::OitoD);
    assert_eq!(app.oito_d.atual.as_ref().unwrap().id, id);
}
