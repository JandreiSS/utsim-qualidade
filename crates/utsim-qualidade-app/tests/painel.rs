//! O painel da qualidade no Início: os números saem da unidade (NC, 8D, limites, planos)
//! e do que as telas calcularam, o alerta aparece quando pede ação, e o cartão leva à tela.

use eframe::egui;
use utsim_qualidade_app::nc::{Disposicao, NaoConformidade};
use utsim_qualidade_app::painel::{self, Indicador};
use utsim_qualidade_app::{App, Tela};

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

fn cartao(v: &[Indicador], tela: Tela) -> &Indicador {
    v.iter().find(|c| c.tela == tela).unwrap()
}

#[test]
fn o_painel_resume_a_unidade() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    let v = painel::indicadores(&app);
    assert_eq!(v.len(), 14);
    assert_eq!(cartao(&v, Tela::Nc).valor, "0");
    assert!(!v.iter().any(|c| c.alerta));
    assert_eq!(cartao(&v, Tela::Simulacao).valor, "–");

    // Uma NC sem disposição acende o alerta; o custo dela já aparece.
    app.nc.nova = NaoConformidade {
        data: "2026-12-01".into(),
        defeito: "rebarba".into(),
        quantidade: 4,
        custo: 120.5,
        ..NaoConformidade::default()
    };
    assert!(app.nc.registrar(&mut app.sessao));
    let v = painel::indicadores(&app);
    let nc = cartao(&v, Tela::Nc);
    assert_eq!(nc.valor, "1");
    assert!(nc.alerta);
    assert!(nc.detalhe.contains("1 sem disposição"), "{}", nc.detalhe);
    assert_eq!(cartao(&v, Tela::Custos).valor, "120,50");

    // Com a disposição, o alerta apaga.
    let mut n = utsim_qualidade_app::nc::lista(&app.sessao).remove(0);
    n.disposicao = Disposicao::Refugo;
    utsim_qualidade_app::nc::TelaNc::regravar(&mut app.sessao, &n, "ok");
    let v = painel::indicadores(&app);
    assert!(!cartao(&v, Tela::Nc).alerta);
    assert!(cartao(&v, Tela::Nc).detalhe.contains("4 peças"));

    // Um 8D com contenção vencida conta como atrasado.
    let d = utsim_qualidade_core::oito_d::OitoD {
        titulo: "Rebarba".into(),
        aberto_em: "2026-11-01".into(),
        contencao: vec![utsim_qualidade_core::oito_d::Tarefa {
            acao: "Separar o lote".into(),
            prazo: "2026-11-02".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    app.sessao
        .unidade
        .as_mut()
        .unwrap()
        .gravar(utsim_qualidade_core::oito_d::COLECAO, "", &d)
        .unwrap();
    app.sessao.mudou();
    let v = painel::indicadores(&app);
    let o = cartao(&v, Tela::OitoD);
    assert_eq!(o.valor, "1");
    assert!(o.alerta, "{o:?}");

    // O Início mostra o painel.
    app.tela = Tela::Inicial;
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("PAINEL DA QUALIDADE"), "{texto}");
    assert!(texto.contains("Não conformidades abertas"), "{texto}");
    assert!(texto.contains("Rode a simulação de qualidade"), "{texto}");
}
