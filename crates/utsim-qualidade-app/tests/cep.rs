//! Tela do CEP sem janela: contexto egui sem renderizador.

use std::time::{Duration, Instant};

use eframe::egui;
use utsim_qualidade_app::cep::TelaCep;
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::planos::LinhaControle;

const MODELO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/inspecao_e_retrabalho.ron"
);
const DADOS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/qualidade/diametros.csv"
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
fn cep_fase1_congela_fase2_cartoes_e_comparacao() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    app.tela = Tela::Cep;
    quadro(&mut app, &ctx);

    // Linha do plano de controle com a reação.
    let id = app
        .sessao
        .unidade
        .as_mut()
        .unwrap()
        .gravar(
            utsim_qualidade_core::planos::CONTROLE,
            "",
            &LinhaControle {
                caracteristica: "diametro".into(),
                reacao: "Parar e chamar a qualidade".into(),
                ..LinhaControle::default()
            },
        )
        .unwrap();
    app.cep.linha = id;

    // Fase I com subgrupos de 5; a origem aparece.
    app.cep.csv = DADOS.to_string();
    app.cep.subgrupo = 5;
    app.cep.caracteristica = "diametro".into();
    assert!(app.cep.importar(&mut app.sessao));
    assert!(app.cep.carta1.is_some());
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Origem: Real"));

    // Congelar guarda os limites na unidade só ao chamar.
    assert!(TelaCep::congelados(&app.sessao).is_empty());
    assert!(app.cep.congelar(&mut app.sessao));
    let c = TelaCep::congelados(&app.sessao);
    assert_eq!(c.len(), 1);
    assert_eq!(Some(&c[0].limites), app.cep.limites.as_ref());

    // Fase II com os limites congelados, sobre dados deslocados (valores + 0,05).
    let texto_csv = std::fs::read_to_string(DADOS).unwrap();
    let deslocado: Vec<String> = texto_csv
        .lines()
        .enumerate()
        .map(|(i, l)| {
            if i == 0 {
                return l.to_string();
            }
            let mut p = l.split(',');
            let rot = p.next().unwrap().to_string();
            let v: Vec<String> = p
                .map(|x| format!("{:.3}", x.parse::<f64>().unwrap() + 0.05))
                .collect();
            format!("{rot},{}", v.join(","))
        })
        .collect();
    let novo = dir.path().join("novo.csv");
    std::fs::write(&novo, deslocado.join("\n")).unwrap();
    app.cep.csv2 = novo.display().to_string();
    assert!(app.cep.calcular_fase2(&mut app.sessao));
    let f2 = app.cep.carta2.as_ref().unwrap();
    assert!(!f2.in_control(), "o deslocamento deve dar sinal");
    assert!(!app.cep.cartoes.is_empty());
    assert!(
        app.cep
            .cartoes
            .iter()
            .all(|c| c.reacao == "Parar e chamar a qualidade")
    );
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Cartões de reação"));
    assert!(texto.contains("Parar e chamar a qualidade"));

    // Sem limites congelados da característica, a fase II é recusada.
    app.cep.caracteristica = "outra".into();
    assert!(!app.cep.calcular_fase2(&mut app.sessao));
    app.cep.caracteristica = "diametro".into();

    // Comparação com o simulado, no fio de trabalho.
    app.cep.modelo = MODELO.to_string();
    app.cep.caracteristica_modelo = "diametro".into();
    app.cep.replicacoes = 2;
    app.cep.rodar_modelo(&mut app.sessao);
    assert!(app.cep.trabalho.ocupado());
    let limite = Instant::now() + Duration::from_secs(180);
    while app.cep.trabalho.ocupado() {
        assert!(Instant::now() < limite, "a simulação não terminou a tempo");
        quadro(&mut app, &ctx);
        std::thread::sleep(Duration::from_millis(50));
    }
    quadro(&mut app, &ctx);
    assert!(
        app.cep.trabalho.ok().is_some(),
        "erro: {:?}",
        app.cep.trabalho.erro()
    );
    let cmp = app.cep.comparacao.as_ref().expect("comparação");
    assert!(cmp.n_real > 1 && cmp.n_simulado > 1);
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Real contra Simulado"));
}
