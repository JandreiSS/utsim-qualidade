//! Remover com confirmação nas listas da Qualidade: lançamento de custo e 8D.

use eframe::egui;
use utsim_qualidade_app::custos::{LANCAMENTOS, TelaCustos};
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::custos::{Categoria, Lancamento};
use utsim_qualidade_core::oito_d::{COLECAO, OitoD};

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

/// Põe o botão de remover `(tag, id)` no estado "à espera de confirmação", como depois do
/// primeiro clique (o tema guarda esse estado na memória do egui).
fn pedir_confirmacao(ctx: &egui::Context, tag: &str, id: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(("utsim_botao_confirmado", (tag, id))), true));
}

#[test]
fn lancamento_e_8d_saem_so_depois_de_confirmar() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Bia")
    );
    let u = app.sessao.unidade.as_mut().unwrap();
    let lanc = u
        .gravar(
            LANCAMENTOS,
            "",
            &Lancamento {
                categoria: Some(Categoria::Prevencao),
                descricao: "Treinamento digitado errado".into(),
                valor: 1500.0,
                ..Lancamento::default()
            },
        )
        .unwrap();
    let d = u
        .gravar(
            COLECAO,
            "",
            &OitoD {
                titulo: "Rebarba na tampa".into(),
                ..OitoD::default()
            },
        )
        .unwrap();
    app.sessao.mudou();

    // Custos: o lançamento tem Remover; pendente, mostra a confirmação; confirmado, sai.
    app.tela = Tela::Custos;
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Treinamento digitado errado"));
    assert!(texto.contains("Remover"));
    assert!(!texto.contains("Confirmar"));
    pedir_confirmacao(&ctx, "lancamento", &lanc);
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Confirmar"), "{texto}");
    app.custos.remover_lancamento(&mut app.sessao, &lanc);
    assert!(TelaCustos::lancamentos(&app.sessao).is_empty());

    // 8D: aberto, o botão de remover não apaga no primeiro clique, pede confirmação.
    app.tela = Tela::OitoD;
    app.oito_d.atual = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .estado()
        .lista::<OitoD>(COLECAO)
        .into_iter()
        .find(|x| x.id == d);
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Remover este 8D"));
    assert!(!texto.contains("Confirmar"));
    pedir_confirmacao(&ctx, "oito_d", &d);
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Confirmar"), "{texto}");
    assert!(app.oito_d.atual.is_some());
}
