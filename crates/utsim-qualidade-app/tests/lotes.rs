//! A rastreabilidade por lote: o lote (ou a ordem de produção) no lançamento do CEP e na NC.
//! Num sinal, os lotes entre o último subgrupo sem sinal e o último lançado ficam sob
//! suspeita, aparecem no quadro e no cartão de reação e entram na contenção do 8D aberto do
//! sinal; o 8D aberto de uma NC com lote já vem com a contenção dele. Com
//! `UTSIM_CAPTURAS=<pasta>` o quadro vai para `qualidade_lotes_coleta.png` e o 8D do sinal
//! para `qualidade_lotes_8d.png`.

use eframe::egui::{self, Context, vec2};
use utsim_posto::Posto;
use utsim_qualidade_app::coleta::{self, Lancamento, ler_valores, suspeitos};
use utsim_qualidade_app::nc::{self, NaoConformidade, Origem, TextosNc};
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

/// A unidade com a linha do diâmetro (limites congelados em subgrupos de 5), dois lotes
/// bons lançados e o lote L-0103 deslocado, que dá sinal nos subgrupos 3 e 4.
fn com_sinal(dir: &std::path::Path) -> (App, LinhaControle) {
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

    for (lote, t) in [
        ("L-0101", "50,00 50,01 50,00 49,99 50,00"),
        ("L-0102", "50,01 50,00 50,02 50,00 50,01"),
    ] {
        let r = coleta::lancar_lote(&mut app.sessao, &l, ler_valores(t).unwrap(), lote).unwrap();
        assert!(r.cartoes.is_empty());
    }
    app.tela = Tela::Planos;
    app.planos.coleta.abrir(&l.id);
    app.planos.coleta.lote = "L-0103".into();
    app.planos.coleta.texto = "50,08 50,09 50,07 50,08 50,09 50,09 50,08 50,09 50,07 50,08".into();
    assert!(app.planos.coleta.lancar(&mut app.sessao, &l));
    (app, l)
}

#[test]
fn o_trecho_suspeito() {
    let l = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    // Sinal em 5 com o 4 também com sinal: do 4 (depois do último bom, o 3) ao último.
    let (a, b, v) = suspeitos(&l(&["A", "A", "B", "", "C", "D"]), &[4, 5], 5);
    assert_eq!((a, b), (4, 6));
    assert_eq!(v, ["C", "D"]);
    // Sem subgrupo bom antes, desde o primeiro; lotes repetidos saem uma vez.
    let (a, b, v) = suspeitos(&l(&["A", "A", "B"]), &[1], 1);
    assert_eq!((a, b), (1, 3));
    assert_eq!(v, ["A", "B"]);
    // Sem lote no trecho, nada.
    assert!(suspeitos(&l(&["A", ""]), &[2], 2).2.is_empty());
    // O lançamento sem lote não grava o campo.
    let j = serde_json::to_string(&Lancamento::default()).unwrap();
    assert!(!j.contains("lote"), "{j}");
}

#[test]
fn o_sinal_leva_os_lotes_a_contencao() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let (mut app, l) = com_sinal(dir.path());
    let v = coleta::lancamentos(&app.sessao, &l.id);
    assert_eq!(
        v.iter().map(|x| x.lote.as_str()).collect::<Vec<_>>(),
        ["L-0101", "L-0102", "L-0103"]
    );
    // O lote fica para o próximo lançamento.
    assert_eq!(app.planos.coleta.lote, "L-0103");
    let r = app.planos.coleta.ultimo.clone().unwrap();
    assert_eq!(r.lotes, ["L-0101", "L-0102", "L-0103", "L-0103"]);
    let sub: Vec<usize> = r.cartoes.iter().map(|c| c.subgrupo).collect();
    assert_eq!(sub, [3, 4]);
    assert_eq!(
        coleta::texto_suspeitos(&r, 3).as_deref(),
        Some("Lotes suspeitos: L-0103 (subgrupos 3 a 4)")
    );

    // O quadro mostra os suspeitos; o app leva os cartões e os lotes ao CEP.
    let t = texto(&mut app, &ctx);
    assert!(
        t.contains("Lotes suspeitos: L-0103 (subgrupos 3 a 4)"),
        "{t}"
    );
    assert_eq!(
        app.cep.lotes_suspeitos(3),
        Some((3, 4, vec!["L-0103".to_string()]))
    );
    app.tela = Tela::Cep;
    let t = texto(&mut app, &ctx);
    assert!(
        t.contains("Lotes suspeitos: L-0103 (subgrupos 3 a 4)"),
        "{t}"
    );

    // O 8D do sinal: a reação do plano e a segregação dos lotes suspeitos.
    let d = app.cep.oito_d_do_sinal(&app.sessao, &app.cep.cartoes[0]);
    assert_eq!(d.contencao.len(), 2);
    assert_eq!(d.contencao[0].acao, "Parar e chamar a qualidade");
    assert!(
        d.contencao[1]
            .acao
            .starts_with("Segregar os lotes L-0103 (subgrupos 3 a 4)"),
        "{}",
        d.contencao[1].acao
    );
    assert!(
        d.problema.quanto.ends_with(" · lotes suspeitos L-0103"),
        "{}",
        d.problema.quanto
    );

    // Uma fase II de CSV não tem lote.
    app.cep.lotes.clear();
    assert_eq!(app.cep.lotes_suspeitos(3), None);
}

#[test]
fn a_nc_com_lote() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    app.nc.nova = NaoConformidade {
        data: "2026-12-01".into(),
        defeito: "Rebarba".into(),
        quantidade: 12,
        lote: " OP-552 ".into(),
        responsavel: "Bruno".into(),
        ..NaoConformidade::default()
    };
    assert!(app.nc.registrar(&mut app.sessao));
    let n = nc::lista(&app.sessao).remove(0);
    assert_eq!(n.lote, "OP-552");
    assert_eq!(n.origem_por_extenso(), "Interna · lote OP-552");
    let d = nc::oito_d_da_nc(&n, &[]);
    assert_eq!(d.contencao.len(), 1);
    assert_eq!(d.contencao[0].acao, "Segregar o lote OP-552");
    assert_eq!(d.contencao[0].responsavel, "Bruno");

    // Na reclamação, o lote vem depois do número dela.
    let r = NaoConformidade {
        origem: Origem::Cliente,
        cliente: "Montadora Sul".into(),
        reclamacao: "R-1042".into(),
        lote: "OP-552".into(),
        ..NaoConformidade::default()
    };
    assert_eq!(
        r.origem_por_extenso(),
        "Cliente Montadora Sul · reclamação R-1042 · lote OP-552"
    );
    // Sem lote, o 8D não ganha contenção.
    let d = nc::oito_d_da_nc(&NaoConformidade::default(), &[]);
    assert!(d.contencao.is_empty());
}

#[test]
fn lotes_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = com_sinal(dir.path());
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 900.0));
    let coleta = cap.imagem(3, |ui| app.draw(ui));
    let d = app.cep.oito_d_do_sinal(&app.sessao, &app.cep.cartoes[0]);
    app.cep.pedido_oito_d = Some(d);
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 760.0));
    let oito = cap.imagem(3, |ui| app.draw(ui));
    assert_eq!(app.tela, Tela::OitoD);
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        coleta
            .salvar_png(&d.join("qualidade_lotes_coleta.png"))
            .unwrap();
        oito.salvar_png(&d.join("qualidade_lotes_8d.png")).unwrap();
    }
}
