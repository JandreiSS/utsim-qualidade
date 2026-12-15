//! O acabamento das telas: o cabeçalho igual em todas (título, o que a tela faz e a
//! origem dos dados), o estado vazio sem unidade com o primeiro passo e a barra lateral com
//! os Postos no grupo Unidade. Com `UTSIM_CAPTURAS=<pasta>` as telas vão para
//! `qualidade_acabamento_*.png`.

use eframe::egui::{self, Context, vec2};
use utsim_qualidade_app::{App, Tela};
use utsim_ui_tema::captura::Captura;

const MODELO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/inspecao_e_retrabalho.ron"
);

fn salvar(cap: &mut Captura, app: &mut App, nome: &str) {
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join(format!("qualidade_acabamento_{nome}.png")))
            .unwrap();
    }
}

#[test]
fn acabamento_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 900.0));
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    app.projeto.usar(MODELO);
    for (tela, nome) in [
        (Tela::Simulacao, "simulacao"),
        (Tela::Custos, "custos"),
        (Tela::Cep, "cep"),
        (Tela::Planos, "planos"),
        (Tela::Nc, "nc"),
        (Tela::OitoD, "8d"),
        (Tela::Ferramentas, "ferramentas"),
        (Tela::Postos, "postos"),
    ] {
        app.tela = tela;
        salvar(&mut cap, &mut app, nome);
    }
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
fn cabecalho_primeiro_passo_e_grupos() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    app.projeto.usar(MODELO);
    app.tela = Tela::Simulacao;
    let t = texto(&mut app, &ctx);
    // A barra: o Modelo no grupo Projeto, os Postos no grupo Unidade.
    assert!(t.contains("PROJETO"), "{t}");
    assert!(t.contains("UNIDADE"), "{t}");
    // O cabeçalho com o selo de origem e o primeiro passo.
    assert!(t.contains("SIMULADO"), "{t}");
    assert!(t.contains("Roda o modelo do projeto"), "{t}");
    assert!(t.contains("PRIMEIRO PASSO"), "{t}");
    for (tela, frase) in [
        (Tela::Custos, "Prevenção, avaliação"),
        (Tela::Cep, "Importe o CSV de uma característica"),
        (Tela::Planos, "Crie ou importe postos"),
        (Tela::OitoD, "Nenhum 8D nesta unidade"),
        (Tela::Nc, "Não conformidades"),
        (Tela::Ferramentas, "Cada estudo reúne ferramentas"),
        (Tela::Postos, "Os postos de trabalho da unidade"),
    ] {
        app.tela = tela;
        let t = texto(&mut app, &ctx);
        assert!(t.contains(frase), "{tela:?}: {t}");
    }
}

/// Numa unidade vazia, toda tela de registro diz o que fazer primeiro, no mesmo quadro
/// discreto. A Importar é ela mesma o primeiro passo e fica de fora.
#[test]
fn toda_tela_vazia_tem_o_primeiro_passo() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(app.sessao.criar(&dir.path().join("u"), "Fábrica", "Ana"));
    let mut sem = Vec::new();
    for tela in [
        Tela::Simulacao,
        Tela::Custos,
        Tela::Cep,
        Tela::Acoes,
        Tela::Controles,
        Tela::Nc,
        Tela::Producao,
        Tela::Remessas,
        Tela::Lote,
        Tela::Planos,
        Tela::Auditorias,
        Tela::Pfmea,
        Tela::OitoD,
        Tela::Revisoes,
        Tela::Instrumentos,
        Tela::Qualificacoes,
        Tela::Aprovadores,
        Tela::Analise,
        Tela::Copias,
    ] {
        app.tela = tela;
        if !texto(&mut app, &ctx).contains("PRIMEIRO PASSO") {
            sem.push(tela);
        }
    }
    utsim_idiomas::definir_nesta_thread(None);
    assert!(sem.is_empty(), "sem o primeiro passo: {sem:?}");
}

/// As telas vazias e a abertura em francês. Com `UTSIM_CAPTURAS=<pasta>` vão para
/// `qualidade_consistencia_*.png`.
#[test]
fn consistencia_picture() {
    let Some(d) = std::env::var_os("UTSIM_CAPTURAS") else {
        return;
    };
    let d = std::path::PathBuf::from(d);
    std::fs::create_dir_all(&d).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut cap = Captura::new(Context::default(), vec2(1300.0, 800.0));
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(app.sessao.criar(&dir.path().join("u"), "Fábrica", "Ana"));
    for (idioma, tela, nome) in [
        (utsim_idiomas::Idioma::PtBr, Tela::Nc, "nc"),
        (utsim_idiomas::Idioma::PtBr, Tela::Simulacao, "simulacao"),
        (utsim_idiomas::Idioma::En, Tela::Revisoes, "revisoes_en"),
        (utsim_idiomas::Idioma::Fr, Tela::Inicial, "abertura_fr"),
    ] {
        utsim_idiomas::definir_nesta_thread(Some(idioma));
        app.tela = tela;
        let img = cap.imagem(3, |ui| app.draw(ui));
        img.salvar_png(&d.join(format!("qualidade_consistencia_{nome}.png")))
            .unwrap();
    }
    utsim_idiomas::definir_nesta_thread(None);
}
