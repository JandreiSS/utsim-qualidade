//! O Pareto das NC por período: as datas da semana, do mês e do mês passado, o Pareto por
//! peças ou custo, por defeito, posto, nó ou origem, o % acumulado e o relatório em HTML e
//! PDF para a reunião. Com `UTSIM_CAPTURAS=<pasta>` a tela vai para `qualidade_pareto_nc.png`.

use eframe::egui::{self, Context, vec2};
use utsim_qualidade_app::nc::{
    self, Medida, NaoConformidade, Origem, Periodo, Por, acumulado, dias_de_data,
    limites_do_periodo, no_periodo, pareto_de,
};
use utsim_qualidade_app::{App, Tela};
use utsim_ui_tema::captura::Captura;

fn nc(data: &str, defeito: &str, objeto: &str, quantidade: u32, custo: f64) -> NaoConformidade {
    NaoConformidade {
        data: data.into(),
        defeito: defeito.into(),
        objeto: objeto.into(),
        quantidade,
        custo,
        ..NaoConformidade::default()
    }
}

#[test]
fn as_datas_do_periodo() {
    assert_eq!(dias_de_data("1970-01-01"), Some(0));
    assert_eq!(
        utsim_posto_ui::util::data_de_dias(dias_de_data("2026-12-03").unwrap()),
        "2026-12-03"
    );
    assert_eq!(dias_de_data("2026-13-01"), None);
    let h = "2026-12-03"; // quinta-feira
    assert_eq!(
        limites_do_periodo(Periodo::Semana, h, "", ""),
        ("2026-11-30".into(), h.into())
    );
    assert_eq!(
        limites_do_periodo(Periodo::Mes, h, "", ""),
        ("2026-12-01".into(), h.into())
    );
    assert_eq!(
        limites_do_periodo(Periodo::MesPassado, h, "", ""),
        ("2026-11-01".into(), "2026-11-30".into())
    );
    assert_eq!(
        limites_do_periodo(Periodo::MesPassado, "2026-01-15", "", ""),
        ("2025-12-01".into(), "2025-12-31".into())
    );
    assert_eq!(
        limites_do_periodo(Periodo::Tudo, h, "x", "y"),
        (String::new(), String::new())
    );
    assert_eq!(
        limites_do_periodo(Periodo::Intervalo, h, "2026-10-01", ""),
        ("2026-10-01".into(), String::new())
    );
    // Segunda-feira é o começo da própria semana.
    assert_eq!(
        limites_do_periodo(Periodo::Semana, "2026-11-30", "", "").0,
        "2026-11-30"
    );
}

#[test]
fn o_pareto_por_custo_e_por_no_no_periodo() {
    let ncs = vec![
        nc("2026-11-30", "Rebarba", "torno", 10, 50.0),
        nc("2026-12-01", "Risco", "fresa", 2, 400.0),
        nc("2026-12-02", "Rebarba", "fresa", 5, 25.0),
        nc("2026-10-10", "Risco", "torno", 100, 1.0),
    ];
    let semana = no_periodo(&ncs, "2026-11-30", "2026-12-03");
    assert_eq!(semana.len(), 3);
    let p = pareto_de(&semana, Por::Defeito, Medida::Pecas, &[]);
    assert_eq!(
        p,
        [("Rebarba".to_string(), 15.0), ("Risco".to_string(), 2.0)]
    );
    let c = pareto_de(&semana, Por::Defeito, Medida::Custo, &[]);
    assert_eq!(c[0], ("Risco".to_string(), 400.0));
    let n = pareto_de(&semana, Por::No, Medida::Pecas, &[]);
    assert_eq!(n[0], ("torno".to_string(), 10.0));
    let a = acumulado(&c);
    assert!((a[0].0 - 400.0 / 475.0 * 100.0).abs() < 1e-9);
    assert!((a[1].1 - 100.0).abs() < 1e-9);
    // Sem período, a NC antiga entra.
    assert_eq!(
        nc::pareto(&ncs, Por::Defeito, &[])[0],
        ("Risco".to_string(), 102.0)
    );
}

/// A unidade com NC de hoje e de muito antes.
fn app_com_ncs(dir: &std::path::Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let hoje = utsim_posto_ui::util::hoje();
    for (data, defeito, objeto, q, custo, origem) in [
        (hoje.as_str(), "Rebarba", "torno", 12, 60.0, Origem::Interna),
        (hoje.as_str(), "Risco", "fresa", 3, 450.0, Origem::Cliente),
        (hoje.as_str(), "Rebarba", "fresa", 6, 30.0, Origem::Interna),
        (
            hoje.as_str(),
            "Diâmetro fora",
            "torno",
            4,
            80.0,
            Origem::Interna,
        ),
        (hoje.as_str(), "Mancha", "pintura", 1, 5.0, Origem::Interna),
        ("2020-01-10", "Empeno", "torno", 90, 10.0, Origem::Interna),
    ] {
        app.nc.nova = NaoConformidade {
            origem,
            ..nc(data, defeito, objeto, q, custo)
        };
        assert!(app.nc.registrar(&mut app.sessao));
    }
    app.tela = Tela::Nc;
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
fn a_tela_e_o_relatorio_do_pareto() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = app_com_ncs(dir.path());
    app.nc.periodo = Periodo::Semana;
    app.nc.medida = Medida::Custo;
    let t = texto(&mut app, &ctx);
    assert!(t.contains("Pareto das NC"), "{t}");
    assert!(t.contains(": 5 NC, 26 peças, custo 625,00"), "{t}");
    assert!(t.contains("% acumulado"), "{t}");
    assert!(
        t.contains("Risco responde por 72 % do total (custo)."),
        "{t}"
    );

    // O documento da reunião: o gráfico de Pareto e a tabela.
    let todas = nc::lista(&app.sessao);
    let doc = app
        .nc
        .documento(&todas, &[], "Fábrica", &utsim_posto_ui::util::hoje());
    assert_eq!(doc.title, "Pareto das NC por defeito");
    let tabelas = doc.tables();
    assert_eq!(tabelas.len(), 1);
    assert_eq!(tabelas[0].1, ["Defeito", "Custo", "%", "% acumulado"]);
    assert_eq!(tabelas[0].2[0][0], "Risco");
    assert_eq!(tabelas[0].2.last().unwrap()[3], "100,0 %");

    assert!(app.nc.exportar(&mut app.sessao, &todas, &[]));
    let raiz = app.sessao.unidade.as_ref().unwrap().raiz().to_path_buf();
    let rel = raiz.join("relatorios");
    let h = std::fs::read_to_string(rel.join("pareto_nc.html")).unwrap();
    assert!(h.contains("Pareto das NC por defeito"), "{h}");
    assert!(
        std::fs::read(rel.join("pareto_nc.pdf"))
            .unwrap()
            .starts_with(b"%PDF")
    );
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::copy(rel.join("pareto_nc.pdf"), d.join("qualidade_pareto_nc.pdf")).unwrap();
    }
}

#[test]
fn pareto_nc_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_com_ncs(dir.path());
    app.nc.periodo = Periodo::Mes;
    app.nc.medida = Medida::Custo;
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 1250.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_pareto_nc.png")).unwrap();
    }
}
