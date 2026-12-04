//! A produção apontada por posto e dia: as perdas viram taxa (PPM interno, refugo,
//! retrabalho e primeira passada), na tela e no "No período" do painel, comparadas com o
//! período anterior. Com `UTSIM_CAPTURAS=<pasta>` a tela vai para `qualidade_producao.png` e
//! o Início para `qualidade_producao_painel.png`.

use eframe::egui::{self, Context, vec2};
use utsim_posto::Posto;
use utsim_posto_ui::util::{data_de_dias, hoje};
use utsim_qualidade_app::nc::dias_de_data;
use utsim_qualidade_app::painel::{self, EstadoPainel};
use utsim_qualidade_app::producao::{self, Apontamento, Taxas, milhar, somar};
use utsim_qualidade_app::{App, Tela};
use utsim_ui_tema::captura::Captura;

#[test]
fn as_taxas() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let t = Taxas {
        produzidas: 20_000,
        refugo: 30,
        retrabalho: 10,
    };
    assert_eq!(t.ppm(), Some(2000.0));
    assert!((t.refugo_pct().unwrap() - 0.15).abs() < 1e-12);
    assert!((t.fpy().unwrap() - 99.8).abs() < 1e-9);
    assert_eq!(producao::texto_ppm(t.ppm()), "2.000");
    assert_eq!(producao::texto_pct(t.refugo_pct()), "0,1 %");
    assert_eq!(Taxas::default().ppm(), None);
    assert_eq!(producao::texto_ppm(None), "–");
    assert_eq!(milhar(1_234_567), "1.234.567");
    assert_eq!(milhar(999), "999");

    let a = |data: &str, posto: &str, p, r, t| Apontamento {
        data: data.into(),
        posto: posto.into(),
        produzidas: p,
        refugo: r,
        retrabalho: t,
        ..Apontamento::default()
    };
    let v = [
        a("2026-12-01", "torno", 1000, 5, 0),
        a("2026-12-02", "torno", 1000, 3, 2),
        a("2026-12-02", "fresa", 500, 0, 0),
        a("2026-11-15", "torno", 800, 8, 0),
    ];
    let t = somar(&v, "2026-12-01", "2026-12-03");
    assert_eq!((t.produzidas, t.refugo, t.retrabalho), (2500, 8, 2));
    assert_eq!(t.ppm(), Some(4000.0));
    let pp = producao::por_posto(&v, "2026-12-01", "2026-12-03");
    assert_eq!(pp[0].0, "torno");
    assert_eq!(pp[0].1.ppm(), Some(5000.0));
    assert_eq!(pp[1].1.ppm(), Some(0.0));
}

fn dia(d: i64) -> String {
    data_de_dias(dias_de_data(&hoje()).unwrap() + d)
}

/// A unidade com dois postos e a produção apontada hoje, ontem e um mês antes.
fn com_producao(dir: &std::path::Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let torno = u
        .gravar_posto(&Posto {
            nome: "Torno CNC".into(),
            ..Posto::default()
        })
        .unwrap();
    let fresa = u
        .gravar_posto(&Posto {
            nome: "Fresadora".into(),
            ..Posto::default()
        })
        .unwrap();
    app.sessao.mudou();
    for (d, posto, turno, p, r, t) in [
        (0, &torno, "A", 1200, 6, 3),
        (0, &fresa, "A", 800, 1, 0),
        (-1, &torno, "B", 1100, 9, 2),
        (-31, &torno, "A", 1000, 2, 1),
    ] {
        app.producao.novo = Apontamento {
            data: dia(d),
            posto: posto.clone(),
            turno: turno.into(),
            produzidas: p,
            refugo: r,
            retrabalho: t,
            ..Apontamento::default()
        };
        assert!(app.producao.gravar(&mut app.sessao));
    }
    app.tela = Tela::Producao;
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
fn a_tela_e_o_periodo_do_painel() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = com_producao(dir.path());

    // Recusas: sem produzidas e perdas acima das produzidas.
    app.producao.novo = Apontamento {
        produzidas: 0,
        ..Apontamento::default()
    };
    assert!(!app.producao.gravar(&mut app.sessao));
    app.producao.novo = Apontamento {
        produzidas: 10,
        refugo: 8,
        retrabalho: 3,
        ..Apontamento::default()
    };
    assert!(!app.producao.gravar(&mut app.sessao));
    assert_eq!(
        app.sessao.mensagem,
        "O refugo e o retrabalho passam das peças produzidas."
    );
    // Sem data, vale hoje.
    app.producao.novo = Apontamento {
        produzidas: 10,
        ..Apontamento::default()
    };
    assert!(app.producao.gravar(&mut app.sessao));
    let v = producao::da_unidade(&app.sessao);
    assert_eq!(v.len(), 5);
    assert_eq!(v[0].data, hoje());
    let novo = v.iter().find(|a| a.produzidas == 10).unwrap().clone();
    app.producao.novo = novo;
    app.producao.remover(&mut app.sessao);
    assert_eq!(producao::da_unidade(&app.sessao).len(), 4);

    // A tela: os números do período "Intervalo" dos dois últimos dias.
    app.producao.periodo = EstadoPainel {
        periodo: utsim_qualidade_app::nc::Periodo::Intervalo,
        de: dia(-1),
        ate: dia(0),
    };
    let t = texto(&mut app, &ctx);
    assert!(t.contains("Produção"), "{t}");
    assert!(t.contains("3.100"), "{t}");
    assert!(
        t.contains("16 refugadas e 5 retrabalhadas em 3.100 produzidas."),
        "{t}"
    );
    assert!(t.contains("Torno CNC"), "{t}");

    // O painel compara as taxas: a semana de 2 dias com os 2 dias antes, sem produção.
    let c = painel::comparativo(
        &app.sessao,
        &EstadoPainel {
            periodo: utsim_qualidade_app::nc::Periodo::Intervalo,
            de: dia(-1),
            ate: dia(0),
        },
        &hoje(),
    );
    assert_eq!(c.atual.producao.produzidas, 3100);
    let l = c.linhas();
    let ppm = l.iter().find(|x| x.titulo == "PPM interno").unwrap();
    assert_eq!(ppm.valor, "6.774");
    assert_eq!(ppm.anterior.as_deref(), Some("–"));
    assert!(!ppm.piorou);

    // Com o mês anterior apontado, o refugo sobe em pontos percentuais.
    let m = painel::comparativo(
        &app.sessao,
        &EstadoPainel {
            periodo: utsim_qualidade_app::nc::Periodo::Intervalo,
            de: dia(-31),
            ate: dia(0),
        },
        &hoje(),
    );
    assert_eq!(m.atual.producao.produzidas, 4100);
    let r = m.linhas();
    let r = r.iter().find(|x| x.titulo == "Refugo").unwrap();
    assert_eq!(r.valor, "0,4 %");
}

#[test]
fn o_refugo_sobe_em_pontos_percentuais() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_producao(dir.path());
    // Hoje e ontem contra os dois dias antes deles.
    app.producao.novo = Apontamento {
        data: dia(-2),
        produzidas: 1000,
        refugo: 1,
        ..Apontamento::default()
    };
    assert!(app.producao.gravar(&mut app.sessao));
    let c = painel::comparativo(
        &app.sessao,
        &EstadoPainel {
            periodo: utsim_qualidade_app::nc::Periodo::Intervalo,
            de: dia(-1),
            ate: dia(0),
        },
        &hoje(),
    );
    let l = c.linhas();
    let r = l.iter().find(|x| x.titulo == "Refugo").unwrap();
    assert_eq!(r.valor, "0,5 %");
    assert_eq!(r.anterior.as_deref(), Some("0,1 %"));
    assert_eq!(r.variacao.as_deref(), Some("+0,4 p.p."));
    assert!(r.piorou);
    let k = c.cartoes();
    let card = k.iter().find(|x| x.titulo == "Refugo").unwrap();
    assert_eq!(card.detalhe, "Antes: 0,1 % (+0,4 p.p.)");
    assert!(card.alerta);
}

#[test]
fn producao_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_producao(dir.path());
    app.producao.periodo.periodo = utsim_qualidade_app::nc::Periodo::Tudo;
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 800.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    let mut ini = com_producao(&dir.path().join("b"));
    ini.tela = Tela::Inicial;
    let mut cap2 = Captura::new(Context::default(), vec2(1440.0, 1100.0));
    let img2 = cap2.imagem(3, |ui| ini.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_producao.png")).unwrap();
        img2.salvar_png(&d.join("qualidade_producao_painel.png"))
            .unwrap();
    }
}
