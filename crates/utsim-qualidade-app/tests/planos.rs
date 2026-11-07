//! Tela dos planos sem janela: contexto egui sem renderizador.

use eframe::egui;
use utsim_qualidade_app::planos::TelaPlanos;
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::amostragem::Plano;
use utsim_qualidade_core::planos::{CONTROLE, INSPECAO, LinhaControle, LinhaInspecao};

const MODELO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/inspecao_e_retrabalho.ron"
);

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
fn planos_sugere_edita_projeta_amostragem_e_grava_html() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    app.postos.importar = MODELO.to_string();
    app.postos.sugerir(&mut app.sessao);
    for p in app.postos.sugestoes.clone() {
        app.sessao
            .unidade
            .as_mut()
            .unwrap()
            .gravar_posto(&p)
            .unwrap();
    }

    // Sugere do modelo e grava só ao clicar.
    app.tela = Tela::Planos;
    app.planos.modelo = MODELO.to_string();
    app.planos.sugerir(&mut app.sessao);
    assert_eq!(app.planos.sugestao_controle.len(), 1);
    assert_eq!(app.planos.sugestao_inspecao.len(), 1);
    let u = app.sessao.unidade.as_ref().unwrap();
    assert!(u.estado().lista::<LinhaControle>(CONTROLE).is_empty());
    let torno = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .postos()
        .into_iter()
        .find(|p| p.objeto.as_deref() == Some("torno"))
        .expect("posto do torno");
    assert_eq!(app.planos.sugestao_controle[0].posto, torno.id);
    app.planos.posto = torno.id.clone();
    assert_eq!(app.planos.gravar_sugestoes(&mut app.sessao), 2);
    assert_eq!(TelaPlanos::linhas_controle(&app.sessao, &torno.id).len(), 1);

    // Edita a linha de controle.
    let mut l = TelaPlanos::linhas_controle(&app.sessao, &torno.id).remove(0);
    assert_eq!(l.caracteristica, "diametro");
    l.reacao = "Parar e chamar a manutenção".into();
    app.planos.controle = Some(l);
    assert!(app.planos.gravar_controle(&mut app.sessao));
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Parar e chamar a manutenção"));

    // Painel de amostragem: projeta pelos riscos e confere os dois riscos.
    let todas: Vec<LinhaInspecao> = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .estado()
        .lista(INSPECAO);
    let posto_insp = todas[0].posto.clone();
    assert!(!posto_insp.is_empty());
    app.planos.posto = posto_insp.clone();
    let mut li = TelaPlanos::linhas_inspecao(&app.sessao, &posto_insp).remove(0);
    li.quem = "Operador".into();
    app.planos.editar_inspecao(li);
    app.planos.amostragem.projetar();
    let plano = app.planos.amostragem.plano.expect("plano projetado");
    assert!(matches!(plano, Plano::Simples { .. }));
    let (pa1, pa2) = app.planos.amostragem.pa_nos_riscos().unwrap();
    assert!(pa1 >= 0.95 - 1e-9, "Pa em p1 = {pa1}");
    assert!(pa2 <= 0.10 + 1e-9, "Pa em p2 = {pa2}");
    assert!(app.planos.amostragem.aoql().is_some());
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Amostragem por atributos"));
    assert!(texto.contains("Pa em p1"));
    assert!(texto.contains("AOQL"));

    // n e c digitados, riscos inválidos recusados.
    app.planos.amostragem.n = 80;
    app.planos.amostragem.c = 2;
    app.planos.amostragem.digitado();
    assert_eq!(
        app.planos.amostragem.plano,
        Some(Plano::Simples { n: 80, c: 2 })
    );
    app.planos.amostragem.riscos.p1 = 0.5;
    app.planos.amostragem.projetar();
    assert!(!app.planos.amostragem.mensagem.is_empty());
    app.planos.amostragem.riscos.p1 = 0.01;

    // Planos cadastrados por CSV.
    let csv = dir.path().join("planos.csv");
    std::fs::write(&csv, "nome;n;c\nA;50;1\nB;32;0\n").unwrap();
    let n = app
        .planos
        .amostragem
        .importar_csv(&csv.display().to_string())
        .unwrap();
    assert_eq!(n, 2);

    // Linha de inspeção com o plano e o HTML em relatorios/.
    app.planos.inspecao.as_mut().unwrap().amostragem = app.planos.amostragem.plano;
    assert!(app.planos.gravar_inspecao(&mut app.sessao));
    assert!(app.planos.gravar_html(&mut app.sessao));
    let raiz = app.sessao.unidade.as_ref().unwrap().raiz().to_path_buf();
    let html = std::fs::read_to_string(raiz.join("relatorios").join("plano_amostragem.html"))
        .expect("html gravado");
    assert!(html.contains("Plano de amostragem"));
    let gravadas: Vec<LinhaInspecao> = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .estado()
        .lista(INSPECAO);
    assert_eq!(gravadas.len(), 1);
    assert_eq!(gravadas[0].amostragem, Some(Plano::Simples { n: 80, c: 2 }));

    // Remove a linha de controle.
    let id = TelaPlanos::linhas_controle(&app.sessao, &torno.id)[0]
        .id
        .clone();
    app.planos.remover(&mut app.sessao, CONTROLE, &id);
    assert!(TelaPlanos::linhas_controle(&app.sessao, &torno.id).is_empty());
}
