//! Os instrumentos: o cadastro com a calibração e a validade do MSA, ligado aos estudos de
//! MSA das Ferramentas pelo instrumento de cada estudo; o vencido acende o painel. Com
//! `UTSIM_CAPTURAS=<pasta>` a tela vai para `qualidade_instrumentos.png`.

use eframe::egui::{self, Context, vec2};
use utsim_estudo::exemplo::estudo_demonstracao;
use utsim_estudo::{ESTUDOS, Ferramenta};
use utsim_ferramentas::relatorios::Tone;
use utsim_posto_ui::util::{data_de_dias, hoje};
use utsim_qualidade_app::instrumentos::{
    self, Instrumento, Msa, Prazo, TelaInstrumentos, linhas, somar_dias,
};
use utsim_qualidade_app::nc::dias_de_data;
use utsim_qualidade_app::{App, Tela, painel};
use utsim_ui_tema::captura::Captura;

fn dia(d: i64) -> String {
    data_de_dias(dias_de_data(&hoje()).unwrap() + d)
}

fn msa(instrumento: &str, data: &str, veredito: Tone) -> Msa {
    Msa {
        estudo: "e1".into(),
        aplicacao: "a1".into(),
        titulo: "R&R".into(),
        ferramenta: Ferramenta::Msa,
        instrumento: instrumento.into(),
        data: data.into(),
        veredito: Some(veredito),
    }
}

#[test]
fn os_vencimentos_de_calibracao_e_msa() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    assert_eq!(somar_dias("2026-01-01", 365), "2027-01-01");
    assert_eq!(somar_dias("", 365), "");
    let h = "2026-12-03";
    assert_eq!(Prazo::de("2026-12-01", h), Prazo::Vencido(2));
    assert_eq!(Prazo::de("2026-12-03", h), Prazo::VenceHoje);
    assert_eq!(Prazo::de("2026-12-20", h), Prazo::Vence(17));
    assert!(Prazo::de("2026-12-20", h).a_vencer());
    assert!(!Prazo::de("2027-03-01", h).a_vencer());
    assert_eq!(Prazo::de("", h), Prazo::SemData);

    let cadastro = [
        Instrumento {
            codigo: "PAQ-07".into(),
            calibrado_em: "2025-11-01".into(),
            ..Instrumento::default()
        },
        Instrumento {
            codigo: "MIC-02".into(),
            calibrado_em: "2026-11-20".into(),
            validade_msa: 180,
            ..Instrumento::default()
        },
    ];
    let msas = [
        msa("paq-07 ", "2026-10-01", Tone::Ok),
        msa("PAQ-07", "2026-02-01", Tone::Danger),
        msa("MIC-02", "2026-05-01", Tone::Warn),
        msa("RUG-01", "2026-11-01", Tone::Danger),
    ];
    let v = linhas(&cadastro, &msas);
    let codigos: Vec<&str> = v.iter().map(|l| l.instrumento.codigo.as_str()).collect();
    assert_eq!(codigos, ["MIC-02", "PAQ-07", "RUG-01"]);
    // O paquímetro: a calibração venceu; vale o MSA mais recente (aprovado), pelo código
    // sem diferença de maiúsculas.
    let paq = &v[1];
    assert_eq!(paq.calibrar_ate, "2026-11-01");
    assert!(paq.calibracao(h).vencido());
    assert_eq!(paq.ultimo_msa.as_ref().unwrap().data, "2026-10-01");
    assert!(!paq.reprovado());
    assert!(paq.alerta(h));
    // O micrômetro: o MSA vale 180 dias e venceu em 28/10.
    let mic = &v[0];
    assert_eq!(mic.msa_ate, "2026-10-28");
    assert!(mic.msa(h).vencido());
    // O rugosímetro só aparece no estudo, e o MSA reprovou.
    let rug = &v[2];
    assert!(!rug.cadastrado);
    assert!(rug.reprovado() && rug.alerta(h));
    assert_eq!(instrumentos::contagem(&v, h), (3, 0));
}

/// A unidade com dois instrumentos e um estudo de MSA (R&R e tipo 1) do paquímetro.
fn app_com_instrumentos(dir: &std::path::Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let mut e = estudo_demonstracao();
    e.id = String::new();
    e.titulo = "MSA do paquímetro".into();
    e.aplicacoes
        .retain(|a| matches!(a.ferramenta, Ferramenta::Msa | Ferramenta::MsaTipo1));
    for a in &mut e.aplicacoes {
        a.parametros.instrumento = "PAQ-07".into();
        a.parametros.data_msa = dia(-400);
    }
    let u = app.sessao.unidade.as_mut().unwrap();
    u.gravar(ESTUDOS, "", &e).unwrap();
    app.sessao.mudou();
    for (codigo, descricao, calibrado) in [
        ("PAQ-07", "Paquímetro digital 150 mm", dia(-200)),
        ("MIC-02", "Micrômetro externo 25 mm", dia(-350)),
    ] {
        app.instrumentos.novo = Instrumento {
            codigo: codigo.into(),
            descricao: descricao.into(),
            calibrado_em: calibrado,
            ..Instrumento::default()
        };
        assert!(app.instrumentos.gravar(&mut app.sessao));
    }
    app.tela = Tela::Instrumentos;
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
fn a_tela_e_o_painel_dos_instrumentos() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = app_com_instrumentos(dir.path());

    // Um código repetido é recusado.
    app.instrumentos.novo = Instrumento {
        codigo: " paq-07".into(),
        ..Instrumento::default()
    };
    assert!(!app.instrumentos.gravar(&mut app.sessao));
    app.instrumentos.novo = Instrumento::default();

    let t = texto(&mut app, &ctx);
    assert!(t.contains("Instrumentos de medição"), "{t}");
    assert!(t.contains("Paquímetro digital 150 mm"), "{t}");
    assert!(t.contains("vencido há 35 dias"), "{t}");
    assert!(t.contains("sem MSA"), "{t}");
    assert!(t.contains("vence em 15 dias"), "{t}");

    let v = instrumentos::da_unidade(&app.sessao);
    let paq = v.iter().find(|l| l.instrumento.codigo == "PAQ-07").unwrap();
    assert!(paq.ultimo_msa.is_some());
    assert!(paq.msa(&hoje()).vencido());
    assert!(paq.alerta(&hoje()));

    // O painel: o paquímetro vencido; o micrômetro vence em 15 dias.
    let c = painel::indicadores(&app)
        .into_iter()
        .find(|c| c.tela == Tela::Instrumentos)
        .unwrap();
    assert_eq!(c.valor, "1");
    assert_eq!(c.detalhe, "1 vence em 30 dias");
    assert!(c.alerta);

    // "Calibrado hoje" no micrômetro tira o aviso dele.
    let mic = v.iter().find(|l| l.instrumento.codigo == "MIC-02").unwrap();
    assert!(TelaInstrumentos::calibrado_hoje(
        &mut app.sessao,
        &mic.instrumento
    ));
    let v = instrumentos::da_unidade(&app.sessao);
    assert_eq!(instrumentos::contagem(&v, &hoje()), (1, 0));

    // "Abrir o MSA" leva às Ferramentas, no estudo.
    let m = paq.ultimo_msa.clone().unwrap();
    app.instrumentos.novo = Instrumento::default();
    app.tela = Tela::Instrumentos;
    app.ferramentas.sincronizar(&app.sessao);
    app.ferramentas.abrir_estudo(&mut app.sessao, &m.estudo);
    assert_eq!(app.ferramentas.selecionado, m.estudo);
}

#[test]
fn instrumentos_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_com_instrumentos(dir.path());
    // Um instrumento que só aparece num estudo de MSA, sem cadastro.
    let mut e = estudo_demonstracao();
    e.id = String::new();
    e.titulo = "MSA do rugosímetro".into();
    e.aplicacoes
        .retain(|a| a.ferramenta == Ferramenta::MsaTipo1);
    for a in &mut e.aplicacoes {
        a.parametros.instrumento = "RUG-01".into();
        a.parametros.data_msa = dia(-30);
    }
    app.sessao
        .unidade
        .as_mut()
        .unwrap()
        .gravar(ESTUDOS, "", &e)
        .unwrap();
    app.sessao.mudou();
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 720.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_instrumentos.png"))
            .unwrap();
    }
}
