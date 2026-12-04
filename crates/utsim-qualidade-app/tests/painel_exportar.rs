//! O painel do Início exportado em HTML e PDF: os dois arquivos vão para os relatórios da
//! unidade com os cartões, o que pede ação e a tabela. Com `UTSIM_CAPTURAS=<pasta>` o
//! Início com o botão vai para `qualidade_painel_exportar.png` e os dois arquivos são
//! copiados para a mesma pasta.

use eframe::egui::{self, Context, vec2};
use utsim_qualidade_app::nc::NaoConformidade;
use utsim_qualidade_app::painel;
use utsim_qualidade_app::{App, Tela};
use utsim_ui_tema::captura::Captura;

fn com_nc(dir: &std::path::Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    app.nc.nova = NaoConformidade {
        data: "2026-12-01".into(),
        defeito: "rebarba".into(),
        quantidade: 4,
        custo: 120.5,
        ..NaoConformidade::default()
    };
    assert!(app.nc.registrar(&mut app.sessao));
    app.tela = Tela::Inicial;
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

fn arquivos(raiz: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut v = Vec::new();
    let mut pilha = vec![raiz.to_path_buf()];
    while let Some(d) = pilha.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                pilha.push(p);
            } else if p.file_stem().is_some_and(|n| n == painel::ARQUIVO) {
                v.push(p);
            }
        }
    }
    v.sort();
    v
}

#[test]
fn o_painel_vira_html_e_pdf() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = com_nc(dir.path());
    let t = texto(&mut app, &ctx);
    assert!(t.contains("Exportar HTML e PDF"), "{t}");

    // O documento: o que pede ação em destaque e a tabela com a situação.
    let v = painel::indicadores(&app);
    let periodo = painel::comparativo(&app.sessao, &app.painel, "2026-12-03");
    let doc = painel::documento(&v, &periodo, &[], "Fábrica", "03/12/2026");
    assert_eq!(doc.title, "Painel da qualidade");
    assert_eq!(doc.subtitle, "Unidade Fábrica, 03/12/2026");
    let tabelas = doc.tables();
    // O painel e, depois, o período comparado com o anterior.
    assert_eq!(tabelas.len(), 2);
    assert_eq!(tabelas[0].2.len(), v.len());
    assert!(tabelas[0].2.iter().any(|l| l[3] == "Atenção"));

    // Os arquivos na unidade.
    assert!(painel::exportar(&mut app));
    let raiz = app.sessao.unidade.as_ref().unwrap().raiz().to_path_buf();
    let fs = arquivos(&raiz);
    assert_eq!(fs.len(), 2, "{fs:?}");
    let html = fs
        .iter()
        .find(|p| p.extension().unwrap() == "html")
        .unwrap();
    let pdf = fs.iter().find(|p| p.extension().unwrap() == "pdf").unwrap();
    let h = std::fs::read_to_string(html).unwrap();
    assert!(h.contains("Painel da qualidade"), "{h}");
    assert!(h.contains("Pede ação"));
    assert!(h.contains("1 sem disposição"));
    assert!(std::fs::read(pdf).unwrap().starts_with(b"%PDF"));
    assert!(!app.sessao.erro);
    assert!(
        app.sessao.mensagem.contains("HTML e PDF"),
        "{}",
        app.sessao.mensagem
    );

    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::copy(html, d.join("qualidade_painel.html")).unwrap();
        std::fs::copy(pdf, d.join("qualidade_painel.pdf")).unwrap();
    }
}

#[test]
fn painel_exportar_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_nc(dir.path());
    assert!(painel::exportar(&mut app));
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 900.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_painel_exportar.png"))
            .unwrap();
    }
}
