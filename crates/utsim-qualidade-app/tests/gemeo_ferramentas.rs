//! O gêmeo nas Ferramentas: a dispersão com duas tags (temperatura do galpão × diâmetro do
//! torno) e a estratificação com uma tag por nó. Com `UTSIM_CAPTURAS=<pasta>` a dispersão
//! puxada do gêmeo vai para `qualidade_gemeo_dispersao.png`.

use std::fmt::Write as _;
use std::path::Path;

use eframe::egui::{self, Context, vec2};
use utsim_estudo::{Ferramenta, Origem};
use utsim_posto_ui::gemeo;
use utsim_qualidade_app::{App, Tela};
use utsim_ui_tema::captura::Captura;

/// A sessão gravada: dois tornos ligados aos nós pelo mapeamento e a temperatura do galpão.
fn sessao(pasta: &Path) {
    let s = pasta.join("sessao-20261202-080000");
    std::fs::create_dir_all(&s).unwrap();
    let config = r#"Twin(model: "linha.ron", tags: [(source: "clp", tag: "torno1/diametro", object: "torno1", measure: Content), (source: "clp", tag: "torno2/diametro", object: "torno2", measure: Content)])"#;
    let cabecalho = serde_json::json!({
        "formato": 1, "inicio_ms": 1764662400000u64, "config": config, "modelo": "linha.ron",
        "hash_modelo": "", "anonimizado": true, "retencao_dias": 30
    });
    std::fs::write(s.join("sessao.json"), cabecalho.to_string()).unwrap();
    let mut l = String::new();
    let mut seq = 0u64;
    let mut linha = |t: f64, tag: &str, valor: f64, regra: Option<usize>| {
        seq += 1;
        let r = regra.map_or(String::new(), |r| format!(r#","regra":{r}"#));
        writeln!(
            l,
            r#"{{"tipo":"obs","t":{t},"ts":1764662400000,"fonte":"clp","seq":{seq},"tag":"{tag}","valor":{valor},"qualidade":"Good"{r}}}"#
        )
        .unwrap();
    };
    for i in 0..30 {
        let t = 1.0 + i as f64;
        let temp = 19.0 + i as f64 * 0.4 + 0.3 * ((i as f64) * 1.7).sin();
        linha(t, "galpao/temperatura", temp, None);
        linha(
            t + 0.2,
            "torno1/diametro",
            25.0 + 0.002 * ((i * 7 % 5) as f64 - 2.0),
            Some(0),
        );
        let d = 25.02 + 0.0025 * (temp - 19.0) + 0.002 * ((i as f64) * 2.3).sin();
        linha(t + 0.4, "torno2/diametro", d, Some(1));
    }
    std::fs::write(s.join("observacoes-20261202.jsonl"), l).unwrap();
}

/// A unidade com o estudo de demonstração, a dispersão e a estratificação com os dados do
/// gêmeo, e a dispersão aberta na tela Ferramentas.
fn app_com_gemeo(dir: &Path) -> App {
    sessao(&dir.join("gravacoes"));
    let caminho = dir.join("gravacoes").display().to_string();
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let mut e = utsim_estudo::exemplo::estudo_demonstracao();
    for a in &mut e.aplicacoes {
        let r = match a.ferramenta {
            Ferramenta::Dispersao => {
                gemeo::puxar_par(&caminho, "galpao/temperatura", "torno2/diametro")
            }
            Ferramenta::Estratificacao => gemeo::puxar_estratos(
                &caminho,
                &["torno1/diametro".into(), "torno2/diametro".into()],
            ),
            _ => continue,
        };
        let (t, o, _) = r.unwrap();
        a.tabela = t;
        a.origem = o;
        a.parametros.colunas.clear();
    }
    let disp = e
        .aplicacoes
        .iter()
        .find(|a| a.ferramenta == Ferramenta::Dispersao)
        .unwrap()
        .id
        .clone();
    app.sessao
        .unidade
        .as_mut()
        .unwrap()
        .gravar(utsim_estudo::ESTUDOS, &e.id, &e)
        .unwrap();
    app.sessao.mudou();
    app.tela = Tela::Ferramentas;
    app.ferramentas.gravacao = caminho;
    app.ferramentas.sincronizar(&app.sessao);
    app.ferramentas.abrir_estudo(&mut app.sessao, &e.id);
    app.ferramentas.escolher_aplicacao(&disp);
    app
}

#[test]
fn a_dispersao_e_a_estratificacao_leem_o_gemeo() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_com_gemeo(dir.path());
    let e = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .estado()
        .lista::<utsim_estudo::Estudo>(utsim_estudo::ESTUDOS)
        .remove(0);
    let d = e
        .aplicacoes
        .iter()
        .find(|a| a.ferramenta == Ferramenta::Dispersao)
        .unwrap();
    assert_eq!(d.tabela.colunas, ["galpao/temperatura", "torno2/diametro"]);
    assert!(matches!(&d.origem, Origem::Gemeo { leituras: 30, .. }));
    let s = e
        .aplicacoes
        .iter()
        .find(|a| a.ferramenta == Ferramenta::Estratificacao)
        .unwrap();
    assert!(s.tabela.linhas.iter().any(|l| l[0] == "torno1"));
    assert!(s.tabela.linhas.iter().any(|l| l[0] == "torno2"));

    // A tela mostra a seção do gêmeo aberta, com os dois eixos.
    let ctx = egui::Context::default();
    let mut t = String::new();
    for _ in 0..2 {
        let mut saida = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
        saida.textures_delta.clear();
        t.clear();
        for c in &saida.shapes {
            if let egui::epaint::Shape::Text(x) = &c.shape {
                t.push_str(x.galley.text());
                t.push('\n');
            }
        }
    }
    assert!(t.contains("Eixo X"), "{t}");
    assert!(t.contains("Eixo Y"), "{t}");
}

#[test]
fn gemeo_dispersao_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_com_gemeo(dir.path());
    let ctx = Context::default();
    ctx.set_fonts(utsim_ui_tema::fonts_with(None));
    let mut cap = Captura::new(ctx, vec2(1440.0, 1000.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_gemeo_dispersao.png"))
            .unwrap();
    }
}
