//! A auditoria do plano de inspeção: a lista de verificação de um posto traz, depois das
//! linhas do plano de controle, as do plano de inspeção (como, quando, quem e a
//! amostragem); o posto só com plano de inspeção entra na agenda; o item de inspeção não
//! conforme abre a NC "Inspeção não seguida". As auditorias antigas abrem iguais. Com
//! `UTSIM_CAPTURAS=<pasta>` a auditoria em preenchimento vai para
//! `qualidade_auditoria_inspecao.png`.

use eframe::egui::{Context, vec2};
use utsim_posto::Posto;
use utsim_qualidade_app::auditorias::{self, Auditoria, Camada, DoPlano, Item, Resposta};
use utsim_qualidade_app::nc::{self, NaoConformidade};
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::amostragem::Plano;
use utsim_qualidade_core::planos::{CONTROLE, INSPECAO, LinhaControle, LinhaInspecao};
use utsim_ui_tema::captura::Captura;

/// O torno com uma linha no plano de controle e uma no de inspeção; a embalagem só com uma
/// linha no plano de inspeção.
fn com_planos(dir: &std::path::Path) -> (App, String, String) {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let mut ids = Vec::new();
    for p in ["Torno CNC", "Embalagem"] {
        ids.push(
            u.gravar_posto(&Posto {
                nome: p.into(),
                ..Posto::default()
            })
            .unwrap(),
        );
    }
    let (torno, emb) = (ids[0].clone(), ids[1].clone());
    let c = LinhaControle {
        posto: torno.clone(),
        caracteristica: "Diâmetro".into(),
        metodo: "micrômetro".into(),
        frequencia: "a cada 2 h".into(),
        tamanho_amostra: 5,
        ..LinhaControle::default()
    };
    u.gravar(CONTROLE, "", &c).unwrap();
    for (posto, o, como, quando, quem, plano) in [
        (
            &torno,
            "Aparência",
            "visual sob luz branca",
            "a cada lote",
            "operador",
            Some(Plano::Simples { n: 13, c: 0 }),
        ),
        (
            &emb,
            "Etiqueta",
            "leitor de código",
            "a cada caixa",
            "embalador",
            None,
        ),
    ] {
        let l = LinhaInspecao {
            posto: posto.clone(),
            o_que: o.into(),
            como: como.into(),
            quando: quando.into(),
            quem: quem.into(),
            amostragem: plano,
            ..LinhaInspecao::default()
        };
        u.gravar(INSPECAO, "", &l).unwrap();
    }
    app.sessao.mudou();
    (app, torno, emb)
}

#[test]
fn a_lista_traz_o_plano_de_inspecao() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, torno, emb) = com_planos(dir.path());
    // A embalagem, só com plano de inspeção, também entra na agenda.
    let mut postos = auditorias::postos_com_plano(&app.sessao);
    postos.sort();
    let mut esperados = [torno.clone(), emb.clone()];
    esperados.sort();
    assert_eq!(postos, esperados);

    app.auditorias.auditar(&app.sessao, &torno, Camada::Lider);
    let a = app.auditorias.aberta.as_ref().unwrap();
    assert_eq!(a.itens.len(), 2);
    assert_eq!(a.itens[0].plano, DoPlano::Controle);
    let i = &a.itens[1];
    assert_eq!(i.plano, DoPlano::Inspecao);
    assert_eq!(i.caracteristica, "Aparência");
    assert_eq!(i.nome(), "Aparência (inspeção)");
    assert_eq!(
        i.pergunta,
        "Aparência: inspecionado como visual sob luz branca, a cada lote, por operador, \
         amostragem n=13, c=0, e registrado?"
    );
    app.auditorias.aberta = None;
    app.auditorias.auditar(&app.sessao, &emb, Camada::Operador);
    let a = app.auditorias.aberta.as_ref().unwrap();
    assert_eq!(a.itens.len(), 1);
    assert!(a.itens[0].pergunta.contains("amostragem –"));

    // O item de inspeção não conforme abre a NC "Inspeção não seguida".
    app.auditorias.aberta = None;
    app.auditorias.auditar(&app.sessao, &torno, Camada::Lider);
    let a = app.auditorias.aberta.as_mut().unwrap();
    a.itens[1].resposta = Resposta::NaoConforme;
    a.itens[1].observacao = "sem registro do lote 12".into();
    assert!(app.auditorias.gravar(&mut app.sessao));
    let gravada = auditorias::da_unidade(&app.sessao).remove(0);
    let nid = auditorias::abrir_nc(&mut app.sessao, &gravada.id, 1).unwrap();
    let n: NaoConformidade = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .estado()
        .um(nc::COLECAO, &nid)
        .unwrap();
    assert_eq!(n.defeito, "Inspeção não seguida: Aparência");
    assert_eq!(n.caracteristica, "Aparência");
    // No relatório, o item sai com "(inspeção)".
    let doc = auditorias::documento(
        &auditorias::da_unidade(&app.sessao),
        &[],
        &app.sessao.unidade.as_ref().unwrap().postos(),
        "",
        "",
        "Fábrica",
        "2026-12-11",
    );
    assert!(doc.plain_text().contains("Aparência (inspeção)"));
}

#[test]
fn as_auditorias_antigas_abrem_iguais() {
    // O item do plano de controle não grava o campo novo, e o de antes lê como controle.
    let controle = Item {
        caracteristica: "Diâmetro".into(),
        ..Item::default()
    };
    let j = serde_json::to_value(&controle).unwrap();
    assert!(j.get("plano").is_none());
    let inspecao = Item {
        plano: DoPlano::Inspecao,
        ..controle.clone()
    };
    let j = serde_json::to_value(&inspecao).unwrap();
    assert_eq!(j["plano"], "inspecao");
    let antiga: Auditoria = serde_json::from_str(
        r#"{"data":"2026-11-02","posto":"p1","camada":"lider",
            "itens":[{"caracteristica":"Diâmetro","pergunta":"?","resposta":"nao_conforme"}]}"#,
    )
    .unwrap();
    assert_eq!(antiga.itens[0].plano, DoPlano::Controle);
    assert_eq!(antiga.itens[0].nome(), "Diâmetro");
}

#[test]
fn auditoria_inspecao_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, torno, _) = com_planos(dir.path());
    app.tela = Tela::Auditorias;
    app.auditorias.auditar(&app.sessao, &torno, Camada::Lider);
    let a = app.auditorias.aberta.as_mut().unwrap();
    a.itens[1].resposta = Resposta::NaoConforme;
    a.itens[1].observacao = "sem registro do lote 12".into();
    let mut cap = Captura::new(Context::default(), vec2(1300.0, 760.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_auditoria_inspecao.png"))
            .unwrap();
    }
}
