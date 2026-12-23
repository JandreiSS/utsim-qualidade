//! A revisão e a aprovação dos documentos: o plano de controle, a PFMEA e os limites do CEP
//! têm número de revisão, data, motivo, o que mudou (dos retratos) e quem aprovou; o
//! documento que mudou depois da revisão é avisado, e o relatório leva a revisão no rodapé.
//! Com `UTSIM_CAPTURAS=<pasta>` a tela vai para `qualidade_revisoes.png` e o relatório do
//! plano para `qualidade_revisoes_plano.pdf` (e `.html`).

use eframe::egui::{self, Context, vec2};
use utsim_posto::Posto;
use utsim_posto_ui::util::hoje;
use utsim_qualidade_app::revisoes::{self, Documento, Situacao};
use utsim_qualidade_app::{App, Tela, painel};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_ui_tema::captura::Captura;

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

/// A unidade (autor Ana) com o torno e o diâmetro no plano de controle. Devolve o app, o
/// posto e o id da linha.
fn com_plano(dir: &std::path::Path) -> (App, String, String) {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let torno = u
        .gravar_posto(&Posto {
            nome: "Torno CNC".into(),
            ..Posto::default()
        })
        .unwrap();
    let l = LinhaControle {
        posto: torno.clone(),
        caracteristica: "Diâmetro".into(),
        lie: Some(49.9),
        lse: Some(50.1),
        metodo: "micrômetro".into(),
        frequencia: "a cada 2 h".into(),
        tamanho_amostra: 5,
        carta: "xbarr".into(),
        reacao: "Parar".into(),
        ..LinhaControle::default()
    };
    let id = u.gravar(CONTROLE, "", &l).unwrap();
    app.sessao.mudou();
    cadastrar_aprovadores(&mut app);
    app.tela = Tela::Revisoes;
    (app, torno, id)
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

#[test]
fn revisa_aprova_e_ve_o_que_mudou() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let (mut app, torno, id) = com_plano(dir.path());
    let d = Documento::PlanoControle;
    assert_eq!(revisoes::situacao(&app.sessao, d), Situacao::SemRevisao);
    assert_eq!(
        revisoes::situacao(&app.sessao, Documento::Pfmea),
        Situacao::Vazio
    );
    assert_eq!(revisoes::rodape(&app.sessao, d), "sem revisão");
    let cartao = |app: &App| {
        painel::indicadores(app)
            .into_iter()
            .find(|c| c.tela == Tela::Revisoes)
            .unwrap()
    };
    let c = cartao(&app);
    assert_eq!(
        (c.valor.as_str(), c.detalhe.as_str()),
        ("1", "de 1 documento")
    );
    assert!(c.alerta);

    // Sem motivo, não revisa.
    assert_eq!(revisoes::revisar(&mut app.sessao, d, "  "), None);
    assert_eq!(
        revisoes::revisar(&mut app.sessao, d, "Primeira emissão"),
        Some(1)
    );
    let r = &revisoes::do_documento(&app.sessao, d)[0];
    assert_eq!((r.numero, r.autor.as_str()), (1, "Ana"));
    assert_eq!(r.mudancas, ["incluído: Diâmetro (Torno CNC)"]);
    assert_eq!(
        revisoes::situacao(&app.sessao, d),
        Situacao::AguardandoAprovacao(1)
    );
    // Nada mudou: não há o que revisar.
    assert_eq!(revisoes::revisar(&mut app.sessao, d, "de novo"), None);
    assert_eq!(app.sessao.mensagem, "Nada mudou desde a última revisão.");
    assert_eq!(
        revisoes::rodape(&app.sessao, d),
        format!(
            "Rev. 1 de {}, aguardando aprovação",
            utsim_qualidade_app::datas::dt(&hoje())
        )
    );

    // Quem revisou não aprova.
    assert!(!revisoes::aprovar(&mut app.sessao, d, "9999"));
    assert_eq!(
        app.sessao.mensagem,
        "Quem aprova não pode ser quem fez a revisão."
    );
    // Bruno aprova com o seu PIN; o PIN errado não aprova.
    como(&mut app, "Bruno");
    assert!(!revisoes::aprovar(&mut app.sessao, d, "2222"));
    assert_eq!(app.sessao.mensagem, "PIN errado.");
    assert!(revisoes::aprovar(&mut app.sessao, d, "1111"));
    como(&mut app, "Ana");
    assert_eq!(revisoes::situacao(&app.sessao, d), Situacao::Aprovado(1));
    let h = utsim_qualidade_app::datas::dt(&hoje());
    assert_eq!(
        revisoes::rodape(&app.sessao, d),
        format!("Rev. 1 de {h}, aprovada por Bruno em {h}")
    );
    assert!(!cartao(&app).alerta);
    assert_eq!(cartao(&app).detalhe, "Todos aprovados na revisão atual");

    // A reação muda e entra a rugosidade: o documento mudou depois da rev. 1.
    let u = app.sessao.unidade.as_mut().unwrap();
    let mut l: LinhaControle = u.estado().um(CONTROLE, &id).unwrap();
    l.reacao = "Parar e separar desde a última medição".into();
    u.gravar(CONTROLE, &id, &l).unwrap();
    u.gravar(
        CONTROLE,
        "",
        &LinhaControle {
            posto: torno,
            caracteristica: "Rugosidade".into(),
            ..LinhaControle::default()
        },
    )
    .unwrap();
    app.sessao.mudou();
    let Situacao::Mudou(1, m) = revisoes::situacao(&app.sessao, d) else {
        panic!()
    };
    assert_eq!(m.len(), 2);
    assert!(
        m.contains(&"alterado: Diâmetro (Torno CNC) (reacao)".to_string()),
        "{m:?}"
    );
    assert!(
        m.contains(&"incluído: Rugosidade (Torno CNC)".to_string()),
        "{m:?}"
    );
    assert!(revisoes::rodape(&app.sessao, d).ends_with(" · com mudanças depois da revisão"));
    assert!(cartao(&app).alerta);
    let t = texto(&mut app, &ctx);
    assert!(t.contains("mudou depois da rev. 1 (2 mudanças)"), "{t}");

    // A rev. 2 guarda as mudanças; mudar de novo antes de aprovar pede outra revisão.
    assert_eq!(
        revisoes::revisar(&mut app.sessao, d, "8D da rebarba"),
        Some(2)
    );
    let r = &revisoes::do_documento(&app.sessao, d)[0];
    assert_eq!(r.mudancas.len(), 2);
    let u = app.sessao.unidade.as_mut().unwrap();
    u.remover(CONTROLE, &id).unwrap();
    app.sessao.mudou();
    como(&mut app, "Bruno");
    assert!(!revisoes::aprovar(&mut app.sessao, d, "1111"));
    como(&mut app, "Ana");
    let Situacao::Mudou(2, m) = revisoes::situacao(&app.sessao, d) else {
        panic!()
    };
    assert_eq!(m, ["removido: Diâmetro (Torno CNC)"]);

    // O relatório do plano sai com a revisão no rodapé.
    assert_eq!(
        revisoes::revisar(&mut app.sessao, d, "Diâmetro saiu"),
        Some(3)
    );
    como(&mut app, "Carla");
    assert!(revisoes::aprovar(&mut app.sessao, d, "2222"));
    assert!(revisoes::exportar(&mut app.sessao, d));
    let raiz = app.sessao.unidade.as_ref().unwrap().raiz().to_path_buf();
    let h = std::fs::read_to_string(raiz.join("relatorios").join("plano_controle.html")).unwrap();
    assert!(h.contains("Rev. 3 de"), "{h}");
    assert!(h.contains("aprovada por Carla"), "{h}");
    assert!(h.contains("Rugosidade"), "{h}");
}

#[test]
fn revisoes_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, torno, id) = com_plano(dir.path());
    let d = Documento::PlanoControle;
    assert_eq!(
        revisoes::revisar(&mut app.sessao, d, "Primeira emissão"),
        Some(1)
    );
    como(&mut app, "Bruno");
    assert!(revisoes::aprovar(&mut app.sessao, d, "1111"));
    como(&mut app, "Ana");
    let u = app.sessao.unidade.as_mut().unwrap();
    let mut l: LinhaControle = u.estado().um(CONTROLE, &id).unwrap();
    l.reacao = "Parar e separar desde a última medição".into();
    l.frequencia = "a cada 1 h".into();
    u.gravar(CONTROLE, &id, &l).unwrap();
    u.gravar(
        CONTROLE,
        "",
        &LinhaControle {
            posto: torno,
            caracteristica: "Rugosidade".into(),
            metodo: "rugosímetro".into(),
            frequencia: "a cada lote".into(),
            tamanho_amostra: 1,
            ..LinhaControle::default()
        },
    )
    .unwrap();
    app.sessao.mudou();
    assert_eq!(
        revisoes::revisar(&mut app.sessao, d, "8D da rebarba"),
        Some(2)
    );
    // A PFMEA sem revisão: um modo de falha no torno.
    let u = app.sessao.unidade.as_mut().unwrap();
    u.gravar(
        utsim_qualidade_app::pfmea::COLECAO,
        "",
        &utsim_qualidade_app::pfmea::LinhaFmea {
            posto: u.postos()[0].id.clone(),
            modo: "Diâmetro fora".into(),
            s: 7,
            o: 4,
            d: 5,
            ..Default::default()
        },
    )
    .unwrap();
    app.sessao.mudou();
    como(&mut app, "Bruno");
    app.revisoes.aprovador[0] = "1111".into();
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 760.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    assert!(revisoes::aprovar(&mut app.sessao, d, "1111"));
    assert!(revisoes::exportar(&mut app.sessao, d));
    if let Some(c) = std::env::var_os("UTSIM_CAPTURAS") {
        let c = std::path::PathBuf::from(c);
        std::fs::create_dir_all(&c).unwrap();
        img.salvar_png(&c.join("qualidade_revisoes.png")).unwrap();
        let rel = app
            .sessao
            .unidade
            .as_ref()
            .unwrap()
            .raiz()
            .join("relatorios");
        for ext in ["pdf", "html"] {
            std::fs::copy(
                rel.join(format!("plano_controle.{ext}")),
                c.join(format!("qualidade_revisoes_plano.{ext}")),
            )
            .unwrap();
        }
    }
}
