//! O CEP com a gravação do gêmeo digital: as tags numéricas, a fase I com os valores de
//! uma tag (origem Gêmeo, rastreada pelo SHA-256 da gravação) e a fase II sobre a mesma
//! gravação lida de novo, com as leituras que chegaram depois.

use std::fmt::Write as _;
use std::path::Path;

use eframe::egui;
use utsim_qualidade_app::{App, Tela, gemeo};
use utsim_qualidade_core::cep::Origem;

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

/// Uma sessão gravada pelo gêmeo: o diâmetro medido na saída do torno (com uma leitura
/// ruim e uma em texto com vírgula) e um contador.
fn sessao(pasta: &Path, diametros: &[f64]) {
    let s = pasta.join("sessao-20261201-080000");
    std::fs::create_dir_all(&s).unwrap();
    std::fs::write(
        s.join("sessao.json"),
        r#"{"formato":1,"inicio_ms":1764576000000,"config":"","modelo":"linha.ron","hash_modelo":"","anonimizado":true,"retencao_dias":30}"#,
    )
    .unwrap();
    let mut l = String::new();
    let mut seq = 0;
    let mut obs = |tag: &str, valor: &str, qualidade: &str| {
        seq += 1;
        writeln!(
            l,
            r#"{{"tipo":"obs","t":{seq},"ts":1764576000000,"fonte":"clp","seq":{seq},"tag":"{tag}","valor":{valor},"qualidade":"{qualidade}"}}"#
        )
        .unwrap();
    };
    for (i, d) in diametros.iter().enumerate() {
        obs("torno/diametro", &d.to_string(), "Good");
        obs("torno/contador", &i.to_string(), "Good");
    }
    obs("torno/diametro", "99.0", "Bad");
    obs("torno/diametro", "\"25,001\"", "Good");
    std::fs::write(s.join("observacoes-20261201.jsonl"), l).unwrap();
}

fn diametros(n: usize, deriva: f64) -> Vec<f64> {
    (0..n)
        .map(|i| 25.0 + 0.004 * ((i * 7 % 11) as f64 - 5.0) / 5.0 + deriva)
        .collect()
}

#[test]
fn le_as_tags_e_os_valores_de_uma_tag() {
    let dir = tempfile::tempdir().unwrap();
    sessao(dir.path(), &diametros(24, 0.0));
    // A pasta das sessões abre a mais recente.
    let rec = gemeo::abrir(&dir.path().display().to_string()).unwrap();
    let tags = gemeo::tags(&rec);
    let nomes: Vec<&str> = tags.iter().map(|t| t.tag.as_str()).collect();
    assert_eq!(nomes, ["torno/contador", "torno/diametro"]);
    // 24 números e o texto "25,001"; a leitura ruim não conta.
    assert_eq!(tags[1].n, 25);

    let c = gemeo::conjunto(&rec, "torno/diametro", 0).unwrap();
    assert_eq!(c.origem, Origem::Gemeo);
    assert_eq!(c.subgrupos.len(), 25);
    assert_eq!(c.hash, rec.hash);
    assert!(c.nome.contains("sessao-20261201-080000"), "{}", c.nome);
    assert_eq!(c.avisos.len(), 1, "{:?}", c.avisos);

    // Subgrupos de 4: 25 leituras dão 6 subgrupos e uma de fora, com aviso.
    let c = gemeo::conjunto(&rec, "torno/diametro", 4).unwrap();
    assert_eq!(c.subgrupos.len(), 6);
    assert_eq!(c.avisos.len(), 2, "{:?}", c.avisos);
    assert!(gemeo::conjunto(&rec, "nao/existe", 0).is_err());
}

#[test]
fn cep_com_a_gravacao_do_projeto() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let gravacoes = dir.path().join("gravacoes");
    sessao(&gravacoes, &diametros(30, 0.0));
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    app.tela = Tela::Cep;
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("escolha a gravação do gêmeo"), "{texto}");

    // A gravação no projeto faz dele um Gêmeo Digital, e o CEP a recebe.
    app.projeto.gravacao = gravacoes.display().to_string();
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("GÊMEO DIGITAL"), "{texto}");
    assert_eq!(app.cep.gravacao, gravacoes.display().to_string());
    // As Ferramentas recebem a mesma gravação.
    assert_eq!(app.ferramentas.gravacao, gravacoes.display().to_string());
    assert!(texto.contains("Ler a gravação"), "{texto}");

    assert!(app.cep.ler_gravacao(&mut app.sessao));
    assert_eq!(app.cep.tags.len(), 2);
    app.cep.tag = "torno/diametro".into();
    assert!(app.cep.importar_gemeo(&mut app.sessao));
    let c = app.cep.conjunto.as_ref().unwrap();
    assert_eq!(c.origem, Origem::Gemeo);
    assert_eq!(app.cep.caracteristica, "torno/diametro");
    let texto = quadro(&mut app, &ctx);
    assert!(texto.contains("Origem: Gêmeo"), "{texto}");
    assert!(app.cep.congelar(&mut app.sessao));

    // Chegam leituras novas com o processo deslocado: a fase II lê a gravação de novo e
    // acusa os sinais.
    let mut novos = diametros(30, 0.0);
    novos.extend(diametros(12, 0.05));
    sessao(&gravacoes, &novos);
    assert!(app.cep.fase2_gemeo(&mut app.sessao));
    let c2 = app.cep.conjunto2.as_ref().unwrap();
    assert_eq!(c2.subgrupos.len(), 43);
    assert!(!app.cep.cartoes.is_empty());

    // Trabalhar sem modelo larga também a gravação.
    app.projeto.largar();
    quadro(&mut app, &ctx);
    assert!(app.cep.gravacao.is_empty());
    assert!(app.ferramentas.gravacao.is_empty());
}
