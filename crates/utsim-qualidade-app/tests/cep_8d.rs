//! Um sinal da fase II do CEP abre um 8D: o problema vem descrito pela carta (característica,
//! regra, subgrupo, dados e data dos limites), o posto vem da linha do plano e a reação do
//! plano vira a primeira ação de contenção. O cartão fica tratado. Com
//! `UTSIM_CAPTURAS=<pasta>` o 8D vai para `qualidade_cep_8d.png`.

use eframe::egui::{self, Context, vec2};
use utsim_posto::Posto;
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_ui_tema::captura::Captura;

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

/// A unidade com o posto Torno, a linha do diâmetro com a reação, a fase I congelada e a
/// fase II deslocada, com sinais.
fn com_sinais(dir: &std::path::Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let posto = u
        .gravar_posto(&Posto {
            nome: "Torno CNC".into(),
            ..Posto::default()
        })
        .unwrap();
    let linha = u
        .gravar(
            CONTROLE,
            "",
            &LinhaControle {
                posto,
                caracteristica: "diametro".into(),
                reacao: "Parar e chamar a qualidade".into(),
                ..LinhaControle::default()
            },
        )
        .unwrap();
    app.sessao.mudou();
    app.cep.linha = linha;
    app.cep.csv = DADOS.to_string();
    app.cep.subgrupo = 5;
    app.cep.caracteristica = "diametro".into();
    assert!(app.cep.importar(&mut app.sessao));
    assert!(app.cep.congelar(&mut app.sessao));
    let deslocado: Vec<String> = std::fs::read_to_string(DADOS)
        .unwrap()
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
    let novo = dir.join("semana49.csv");
    std::fs::write(&novo, deslocado.join("\n")).unwrap();
    app.cep.csv2 = novo.display().to_string();
    assert!(app.cep.calcular_fase2(&mut app.sessao));
    assert!(!app.cep.cartoes.is_empty());
    app
}

#[test]
fn o_sinal_abre_um_8d_descrito() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = com_sinais(dir.path());
    app.tela = Tela::Cep;
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Abrir 8D"), "{texto}");

    let c = app.cep.cartoes[0].clone();
    let d = app.cep.oito_d_do_sinal(&app.sessao, &c);
    assert_eq!(d.titulo, "Sinal no CEP: diametro");
    assert_eq!(d.origem, "carta");
    assert!(!d.posto.is_empty());
    assert_eq!(d.problema.onde, "Torno CNC");
    assert!(d.problema.o_que.contains(&c.regra), "{:?}", d.problema);
    assert!(
        d.problema
            .quanto
            .contains(&format!("Subgrupo {}", c.subgrupo)),
        "{:?}",
        d.problema
    );
    assert!(
        d.problema.quanto.contains("semana49.csv"),
        "{:?}",
        d.problema
    );
    assert!(d.problema.como_percebido.contains("fase II"));
    assert_eq!(d.contencao.len(), 1);
    assert_eq!(d.contencao[0].acao, "Parar e chamar a qualidade");

    // O pedido leva à tela 8D com o rascunho aberto; gravar o põe na unidade.
    app.cep.pedido_oito_d = Some(d.clone());
    quadro(&mut app, &ctx);
    assert_eq!(app.tela, Tela::OitoD);
    assert_eq!(app.oito_d.atual.as_ref().map(|x| &x.id), Some(&d.id));
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Sinal no CEP: diametro"), "{texto}");
}

#[test]
fn cep_8d_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_sinais(dir.path());
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 1100.0));
    app.tela = Tela::Cep;
    let salvar = |img: &utsim_ui_tema::captura::Imagem, nome: &str| {
        if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
            let d = std::path::PathBuf::from(d);
            std::fs::create_dir_all(&d).unwrap();
            img.salvar_png(&d.join(nome)).unwrap();
        }
    };
    let c = app.cep.cartoes[0].clone();
    app.cep.pedido_oito_d = Some(app.cep.oito_d_do_sinal(&app.sessao, &c));
    let img = cap.imagem(3, |ui| app.draw(ui));
    salvar(&img, "qualidade_cep_8d.png");
}
