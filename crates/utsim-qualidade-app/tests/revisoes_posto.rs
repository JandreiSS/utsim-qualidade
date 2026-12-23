//! A revisão por posto: cada posto revisa o seu plano de controle, o seu plano de inspeção e
//! a sua PFMEA; o posto sem revisão própria fica com a parte dele da última revisão da
//! unidade inteira; a lista mestra mostra onde cada documento está. Com
//! `UTSIM_CAPTURAS=<pasta>` a tela vai para `qualidade_revisoes_posto.png` e a lista mestra
//! para `qualidade_lista_mestra.pdf` (e `.html`).

use eframe::egui::{Context, vec2};
use utsim_posto::Posto;
use utsim_qualidade_app::revisoes::{self, Documento, Revisao, Situacao};
use utsim_qualidade_app::{App, Tela, painel};
use utsim_qualidade_core::planos::{CONTROLE, INSPECAO, LinhaControle, LinhaInspecao};
use utsim_ui_tema::captura::Captura;

/// O torno (diâmetro no controle, aparência na inspeção) e a fresa (planeza no controle),
/// com a rev. 1 da unidade inteira do plano de controle aprovada pelo Bruno, como era antes.
fn com_dois_postos(dir: &std::path::Path) -> (App, String, String, String) {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let mut posto = |nome: &str| {
        u.gravar_posto(&Posto {
            nome: nome.into(),
            ..Posto::default()
        })
        .unwrap()
    };
    let torno = posto("Torno CNC");
    let fresa = posto("Fresa");
    let linha = |p: &str, c: &str| LinhaControle {
        posto: p.into(),
        caracteristica: c.into(),
        tamanho_amostra: 5,
        ..LinhaControle::default()
    };
    let diametro = u.gravar(CONTROLE, "", &linha(&torno, "Diâmetro")).unwrap();
    u.gravar(CONTROLE, "", &linha(&fresa, "Planeza")).unwrap();
    u.gravar(
        INSPECAO,
        "",
        &LinhaInspecao {
            posto: torno.clone(),
            o_que: "Aparência".into(),
            como: "visual".into(),
            quando: "cada peça".into(),
            quem: "operador".into(),
            ..LinhaInspecao::default()
        },
    )
    .unwrap();
    app.sessao.mudou();
    cadastrar_aprovadores(&mut app);
    let d = Documento::PlanoControle;
    assert_eq!(
        revisoes::revisar(&mut app.sessao, d, "Primeira emissão"),
        Some(1)
    );
    como(&mut app, "Bruno");
    assert!(revisoes::aprovar(&mut app.sessao, d, "1111"));
    como(&mut app, "Ana");
    app.tela = Tela::Revisoes;
    (app, torno, fresa, diametro)
}

#[test]
fn cada_posto_com_a_sua_revisao() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, torno, fresa, diametro) = com_dois_postos(dir.path());
    let d = Documento::PlanoControle;
    let i = Documento::PlanoInspecao;

    // Sem revisão própria, os dois postos ficam com a rev. 1 da unidade.
    assert_eq!(
        revisoes::situacao_no(&app.sessao, d, &torno),
        Situacao::Aprovado(1)
    );
    assert_eq!(
        revisoes::situacao_no(&app.sessao, d, &fresa),
        Situacao::Aprovado(1)
    );
    assert_eq!(
        revisoes::situacao_no(&app.sessao, i, &torno),
        Situacao::SemRevisao
    );
    assert_eq!(
        revisoes::situacao_no(&app.sessao, i, &fresa),
        Situacao::Vazio
    );
    let lm = revisoes::lista_mestra(&app.sessao);
    let resumo: Vec<(String, Documento, String)> = lm
        .iter()
        .map(|l| (l.posto.clone(), l.documento, l.revisao()))
        .collect();
    assert_eq!(
        resumo,
        [
            (fresa.clone(), d, "1 (unidade)".to_string()),
            (torno.clone(), d, "1 (unidade)".to_string()),
            (torno.clone(), i, "–".to_string()),
        ]
    );
    assert_eq!(
        lm[0].aprovacao(),
        format!("Bruno em {}", utsim_qualidade_app::datas::dt(&lm[0].data()))
    );

    // Muda o torno: só ele mudou depois da revisão.
    let u = app.sessao.unidade.as_mut().unwrap();
    let mut l: LinhaControle = u.estado().um(CONTROLE, &diametro).unwrap();
    l.reacao = "Parar".into();
    u.gravar(CONTROLE, &diametro, &l).unwrap();
    app.sessao.mudou();
    assert_eq!(
        revisoes::situacao_no(&app.sessao, d, &torno),
        Situacao::Mudou(1, vec!["alterado: Diâmetro (Torno CNC) (reacao)".into()])
    );
    assert_eq!(
        revisoes::situacao_no(&app.sessao, d, &fresa),
        Situacao::Aprovado(1)
    );

    // A revisão do torno continua a numeração e só leva o torno.
    assert_eq!(
        revisoes::revisar_no(&mut app.sessao, d, &torno, "8D da rebarba"),
        Some(2)
    );
    let r: Revisao = revisoes::revisoes_no(&app.sessao, d, &torno).remove(0);
    assert_eq!(r.posto, torno);
    assert_eq!(r.retrato.len(), 1);
    assert_eq!(r.mudancas, ["alterado: Diâmetro (Torno CNC) (reacao)"]);
    assert!(!revisoes::aprovar_no(&mut app.sessao, d, &torno, "9999"));
    como(&mut app, "Carla");
    assert!(revisoes::aprovar_no(&mut app.sessao, d, &torno, "2222"));
    como(&mut app, "Ana");
    assert_eq!(
        revisoes::situacao_no(&app.sessao, d, &torno),
        Situacao::Aprovado(2)
    );
    assert_eq!(revisoes::do_documento(&app.sessao, d).len(), 1);

    // O formato: a revisão da unidade não leva posto; a do posto leva.
    let j = serde_json::to_value(&r).unwrap();
    assert_eq!(j["posto"], torno.as_str());
    let j = serde_json::to_value(&revisoes::do_documento(&app.sessao, d)[0]).unwrap();
    assert!(j.get("posto").is_none());

    // O plano de inspeção entra nas revisões.
    assert_eq!(
        revisoes::revisar_no(&mut app.sessao, i, &torno, "Primeira emissão"),
        Some(1)
    );
    assert_eq!(
        revisoes::situacao_no(&app.sessao, i, &torno),
        Situacao::AguardandoAprovacao(1)
    );

    // O rodapé diz a revisão de cada posto, e o painel conta os documentos dos postos.
    assert_eq!(
        revisoes::rodape(&app.sessao, d),
        "Fresa: rev. 1 aprovada; Torno CNC: rev. 2 aprovada"
    );
    let c = painel::indicadores(&app)
        .into_iter()
        .find(|c| c.tela == Tela::Revisoes)
        .unwrap();
    assert_eq!((c.valor.as_str(), c.alerta), ("1", true));
    assert_eq!(c.detalhe, "de 3 documentos");

    assert!(revisoes::exportar(&mut app.sessao, i));
    assert!(revisoes::exportar_lista_mestra(&mut app.sessao));
    let rel = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .raiz()
        .join("relatorios");
    let h = std::fs::read_to_string(rel.join("plano_inspecao.html")).unwrap();
    assert!(
        h.contains("Aparência") && h.contains("Torno CNC: rev. 1 aguardando"),
        "{h}"
    );
    let h = std::fs::read_to_string(rel.join("lista_mestra.html")).unwrap();
    assert!(
        h.contains("Lista mestra dos documentos") && h.contains("Fresa"),
        "{h}"
    );
}

#[test]
fn revisoes_posto_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, torno, _, diametro) = com_dois_postos(dir.path());
    let u = app.sessao.unidade.as_mut().unwrap();
    let mut l: LinhaControle = u.estado().um(CONTROLE, &diametro).unwrap();
    l.reacao = "Parar e separar".into();
    u.gravar(CONTROLE, &diametro, &l).unwrap();
    app.sessao.mudou();
    assert_eq!(
        revisoes::revisar_no(
            &mut app.sessao,
            Documento::PlanoControle,
            &torno,
            "8D da rebarba"
        ),
        Some(2)
    );
    app.revisoes.posto = torno.clone();
    app.revisoes.motivo[Documento::PlanoInspecao.indice()] = "Primeira emissão".into();
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 900.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    assert!(revisoes::exportar_lista_mestra(&mut app.sessao));
    if let Some(c) = std::env::var_os("UTSIM_CAPTURAS") {
        let c = std::path::PathBuf::from(c);
        std::fs::create_dir_all(&c).unwrap();
        img.salvar_png(&c.join("qualidade_revisoes_posto.png"))
            .unwrap();
        let rel = app
            .sessao
            .unidade
            .as_ref()
            .unwrap()
            .raiz()
            .join("relatorios");
        for ext in ["pdf", "html"] {
            std::fs::copy(
                rel.join(format!("lista_mestra.{ext}")),
                c.join(format!("qualidade_lista_mestra.{ext}")),
            )
            .unwrap();
        }
    }
}

/// Ana (a autora) cadastra os aprovadores das revisões: ela mesma (PIN 9999), Bruno (1111)
/// e Carla (2222).
fn cadastrar_aprovadores(app: &mut App) {
    use utsim_qualidade_app::aprovadores::{Doc, cadastrar};
    cadastrar(&mut app.sessao, "Ana", &[Doc::Revisao], "9999", "").unwrap();
    cadastrar(&mut app.sessao, "Bruno", &[Doc::Revisao], "1111", "9999").unwrap();
    cadastrar(&mut app.sessao, "Carla", &[Doc::Revisao], "2222", "9999").unwrap();
}

/// Abre a unidade de novo em nome de `nome`: quem aprova é quem está com ela aberta.
fn como(app: &mut App, nome: &str) {
    let raiz = app.sessao.unidade.as_ref().unwrap().raiz().to_path_buf();
    assert!(app.sessao.abrir(&raiz, nome));
}
