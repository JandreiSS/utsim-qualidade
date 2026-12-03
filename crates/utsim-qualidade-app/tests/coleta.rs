//! A coleta pelo plano de controle: as medições do turno lançadas na linha do plano entram
//! na fase II com os limites congelados, um sinal abre o cartão com a reação da linha e o
//! painel acende. Com `UTSIM_CAPTURAS=<pasta>` o quadro vai para `qualidade_coleta.png`.

use eframe::egui::{self, Context, vec2};
use utsim_posto::Posto;
use utsim_qualidade_app::coleta::{self, ler_valores};
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_ui_tema::captura::Captura;

const DADOS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/qualidade/diametros.csv"
);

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

/// A unidade com o posto, a linha do diâmetro (com a reação) e os limites congelados em
/// subgrupos de 5. Devolve o app e a linha.
fn com_limites(dir: &std::path::Path) -> (App, LinhaControle) {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let posto = u
        .gravar_posto(&Posto {
            nome: "Torno CNC".into(),
            ..Posto::default()
        })
        .unwrap();
    let mut l = LinhaControle {
        posto: posto.clone(),
        caracteristica: "diametro".into(),
        lie: Some(49.9),
        lse: Some(50.1),
        carta: "xbarr".into(),
        tamanho_amostra: 5,
        frequencia: "a cada turno".into(),
        reacao: "Parar e chamar a qualidade".into(),
        ..LinhaControle::default()
    };
    l.id = u.gravar(CONTROLE, "", &l).unwrap();
    app.sessao.mudou();
    app.cep.csv = DADOS.to_string();
    app.cep.subgrupo = 5;
    app.cep.caracteristica = "diametro".into();
    assert!(app.cep.importar(&mut app.sessao));
    assert!(app.cep.congelar(&mut app.sessao));
    app.cep.cartoes.clear();
    app.planos.posto = posto;
    (app, l)
}

#[test]
fn le_os_valores_digitados() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    assert_eq!(
        ler_valores("50,01 50.02;50\n49,99").unwrap(),
        [50.01, 50.02, 50.0, 49.99]
    );
    assert!(ler_valores("50,01 abc").is_err());
    assert!(ler_valores("  ").is_err());
}

#[test]
fn o_lancamento_aplica_os_limites_e_abre_o_cartao() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let (mut app, l) = com_limites(dir.path());
    let reg = coleta::limites_da_linha(&app.sessao, &l).unwrap();
    assert_eq!(coleta::tamanho(&reg.limites), Some(5));

    // Um subgrupo incompleto é recusado e nada é gravado.
    assert!(coleta::lancar(&mut app.sessao, &l, vec![50.0; 3]).is_err());
    assert!(coleta::lancamentos(&app.sessao, &l.id).is_empty());

    // O turno normal: sem sinal.
    let r = coleta::lancar(
        &mut app.sessao,
        &l,
        ler_valores("50,00 50,01 50,00 49,99 50,00").unwrap(),
    )
    .unwrap();
    assert!(r.cartoes.is_empty(), "{:?}", r.cartoes);
    assert_eq!(r.novos, 1..=1);

    // O turno deslocado: o subgrupo 2 sai dos limites e o cartão traz a reação da linha.
    app.tela = Tela::Planos;
    app.planos.coleta.abrir(&l.id);
    app.planos.coleta.texto = "50,08 50,09 50,07 50,08 50,09".into();
    assert!(app.planos.coleta.lancar(&mut app.sessao, &l));
    let r = app.planos.coleta.ultimo.clone().unwrap();
    assert_eq!(r.novos, 2..=2);
    assert_eq!(r.cartoes.len(), 1, "{:?}", r.cartoes);
    assert_eq!(r.cartoes[0].subgrupo, 2);
    assert_eq!(r.cartoes[0].reacao, "Parar e chamar a qualidade");
    assert_eq!(coleta::lancamentos(&app.sessao, &l.id).len(), 2);

    // O app leva os cartões ao CEP, e o painel acende.
    let t = texto(&mut app, &ctx);
    assert_eq!(app.cep.cartoes.len(), 1);
    assert_eq!(app.cep.linha, l.id);
    assert!(t.contains("Lançar medições: diametro"), "{t}");
    assert!(
        t.contains("Reação do plano: Parar e chamar a qualidade"),
        "{t}"
    );
    let v = utsim_qualidade_app::painel::indicadores(&app);
    assert!(v.iter().any(|c| c.tela == Tela::Cep && c.alerta));

    // Fechado e aberto de novo, o quadro mostra a carta do histórico.
    app.planos.coleta.linha.clear();
    app.planos.coleta.abrir(&l.id);
    assert!(app.planos.coleta.ultimo.is_none());
    texto(&mut app, &ctx);
    let r = app.planos.coleta.ultimo.clone().unwrap();
    assert_eq!(r.conjunto.subgrupos.len(), 2);

    // "Ver a carta no CEP" leva à tela CEP com a carta da fase II.
    app.planos.coleta.ver_no_cep = true;
    texto(&mut app, &ctx);
    assert_eq!(app.tela, Tela::Cep);
    assert!(app.cep.carta2.is_some());
}

#[test]
fn sem_limites_a_linha_avisa() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, mut l) = com_limites(dir.path());
    l.caracteristica = "comprimento".into();
    let e = coleta::lancar(&mut app.sessao, &l, vec![1.0; 5]).unwrap_err();
    assert!(
        e.contains("Não há limites congelados para comprimento"),
        "{e}"
    );
}

#[test]
fn coleta_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, l) = com_limites(dir.path());
    for t in [
        "50,00 50,01 50,00 49,99 50,00",
        "50,01 50,00 50,02 50,00 50,01",
        "50,08 50,09 50,07 50,08 50,09",
    ] {
        app.planos.coleta.abrir(&l.id);
        app.planos.coleta.texto = t.into();
        assert!(app.planos.coleta.lancar(&mut app.sessao, &l));
    }
    app.tela = Tela::Planos;
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 900.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_coleta.png")).unwrap();
    }
}
