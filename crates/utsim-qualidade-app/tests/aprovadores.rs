//! A aprovação por quem está na unidade: o primeiro aprovador se cadastra a si mesmo, os
//! seguintes são cadastrados por um aprovador com o seu PIN; o PIN nunca vai para a
//! unidade (só o sal e o hash); o encerramento do 8D e a auditoria são aprovados por quem
//! está com a unidade aberta, se aprova aquele documento e confirma o PIN; o auditor não
//! aprova a própria auditoria; cinco PINs errados travam a pessoa. Com
//! `UTSIM_CAPTURAS=<pasta>` a tela vai para `qualidade_aprovadores.png` e a auditoria
//! aprovada para `qualidade_aprovadores_auditoria.png`.

use std::path::Path;

use eframe::egui::{Context, vec2};
use utsim_qualidade_app::aprovadores::{self, Doc, cadastrar, conferir, hash_pin, pin_valido};
use utsim_qualidade_app::auditorias::{self, Auditoria, Camada};
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::oito_d::{COLECAO as OITO_D, OitoD};
use utsim_ui_tema::captura::Captura;

fn unidade(dir: &Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    app
}

fn como(app: &mut App, nome: &str) {
    let raiz = app.sessao.unidade.as_ref().unwrap().raiz().to_path_buf();
    assert!(app.sessao.abrir(&raiz, nome));
}

/// Todo o texto gravado na pasta da unidade.
fn tudo_gravado(raiz: &Path) -> String {
    let mut t = String::new();
    let mut pilha = vec![raiz.to_path_buf()];
    while let Some(p) = pilha.pop() {
        for e in std::fs::read_dir(&p).unwrap().flatten() {
            let q = e.path();
            if q.is_dir() {
                pilha.push(q);
            } else if let Ok(x) = std::fs::read_to_string(&q) {
                t.push_str(&x);
            }
        }
    }
    t
}

#[test]
fn o_pin_e_guardado_so_como_hash() {
    assert!(pin_valido("1234") && pin_valido(" 12345678 "));
    assert!(!pin_valido("123") && !pin_valido("123456789") && !pin_valido("12a4"));
    // O mesmo PIN com sais diferentes dá hashes diferentes.
    let (a, b) = (hash_pin("sal1", "4821"), hash_pin("sal2", "4821"));
    assert_ne!(a, b);
    assert_eq!(a.len(), 64);
    assert_eq!(a, hash_pin("sal1", "4821"));

    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    // Com a lista vazia, ninguém aprova, e o primeiro aprovador é quem está na unidade.
    assert_eq!(
        conferir(&app.sessao, Some(Doc::Revisao), "4821").unwrap_err(),
        "Ninguém aprova ainda: cadastre os aprovadores na tela Aprovadores."
    );
    assert!(cadastrar(&mut app.sessao, "Bruno", &[Doc::Revisao], "4821", "").is_err());
    assert!(cadastrar(&mut app.sessao, "ana", &[Doc::Revisao], "12", "").is_err());
    cadastrar(
        &mut app.sessao,
        "ana",
        &[Doc::Revisao, Doc::OitoD],
        "4821",
        "",
    )
    .unwrap();
    // Depois, cadastrar pede o PIN de um aprovador.
    let e = cadastrar(&mut app.sessao, "Bruno", &[Doc::Auditoria], "7300", "0000");
    assert_eq!(e.unwrap_err(), "PIN errado.");
    cadastrar(&mut app.sessao, "Bruno", &[Doc::Auditoria], "7300", "4821").unwrap();
    let lista = aprovadores::lista(&app.sessao);
    assert_eq!(
        lista.iter().map(|a| a.nome.as_str()).collect::<Vec<_>>(),
        ["ana", "Bruno"]
    );
    assert_eq!(lista[1].cadastrado_por, "ana");
    assert!(
        lista
            .iter()
            .all(|a| a.hash.len() == 64 && a.sal.len() == 32)
    );
    // Nenhum PIN em texto na pasta da unidade.
    let raiz = app.sessao.unidade.as_ref().unwrap().raiz().to_path_buf();
    let t = tudo_gravado(&raiz);
    assert!(t.contains(&lista[0].hash));
    assert!(!t.contains("4821") && !t.contains("7300"));

    // Quem está na unidade aprova o que lhe cabe, com o seu PIN.
    assert_eq!(
        conferir(&app.sessao, Some(Doc::Revisao), "4821").unwrap(),
        "ana"
    );
    assert_eq!(
        conferir(&app.sessao, Some(Doc::Auditoria), "4821").unwrap_err(),
        "ana não aprova Auditorias."
    );
    como(&mut app, "Carla");
    assert_eq!(
        conferir(&app.sessao, None, "4821").unwrap_err(),
        "Carla não está na lista de aprovadores."
    );
    // Mudar o PIN de alguém: só com o PIN de um aprovador.
    como(&mut app, "Bruno");
    cadastrar(
        &mut app.sessao,
        "Bruno",
        &[Doc::Auditoria, Doc::OitoD],
        "5555",
        "7300",
    )
    .unwrap();
    assert!(conferir(&app.sessao, Some(Doc::OitoD), "7300").is_err());
    assert!(conferir(&app.sessao, Some(Doc::OitoD), "5555").is_ok());
    utsim_idiomas::definir_nesta_thread(None);
}

#[test]
fn cinco_pins_errados_travam() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(app.sessao.criar(&dir.path().join("u"), "Fábrica", "Davi"));
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    cadastrar(&mut app.sessao, "Davi", &[Doc::OitoD], "2468", "").unwrap();
    for _ in 0..5 {
        assert_eq!(
            conferir(&app.sessao, None, "1111").unwrap_err(),
            "PIN errado."
        );
    }
    assert!(
        conferir(&app.sessao, None, "2468")
            .unwrap_err()
            .starts_with("PIN errado cinco vezes")
    );
    utsim_idiomas::definir_nesta_thread(None);
}

#[test]
fn o_8d_encerrado_e_a_auditoria_sao_aprovados_com_pin() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    cadastrar(&mut app.sessao, "Ana", &[Doc::Auditoria], "4821", "").unwrap();
    cadastrar(
        &mut app.sessao,
        "Bruno",
        &[Doc::OitoD, Doc::Auditoria],
        "7300",
        "4821",
    )
    .unwrap();
    let u = app.sessao.unidade.as_mut().unwrap();
    let d = OitoD {
        id: "8d-1".into(),
        titulo: "Rebarba".into(),
        encerrado_em: "2026-12-10".into(),
        ..OitoD::default()
    };
    u.gravar(OITO_D, "8d-1", &d).unwrap();
    let aud = u
        .gravar(
            auditorias::COLECAO,
            "",
            &Auditoria {
                data: "2026-12-11".into(),
                camada: Camada::Lider,
                auditor: "Ana".into(),
                ..Auditoria::default()
            },
        )
        .unwrap();
    app.sessao.mudou();

    // O encerramento do 8D: Ana não aprova 8D; Bruno aprova.
    app.oito_d.abrir(d);
    app.oito_d.pin_encerramento = "4821".into();
    assert!(!app.oito_d.aprovar_encerramento(&mut app.sessao));
    assert_eq!(app.sessao.mensagem, "Ana não aprova Encerramento do 8D.");
    como(&mut app, "Bruno");
    app.oito_d.pin_encerramento = "7300".into();
    assert!(app.oito_d.aprovar_encerramento(&mut app.sessao));
    assert!(app.oito_d.pin_encerramento.is_empty());
    let a = aprovadores::aprovacao(&app.sessao, Doc::OitoD, "8d-1").unwrap();
    assert_eq!((a.por.as_str(), a.documento), ("Bruno", Some(Doc::OitoD)));
    // Uma vez só.
    app.oito_d.pin_encerramento = "7300".into();
    assert!(!app.oito_d.aprovar_encerramento(&mut app.sessao));

    // A auditoria da Ana: ela não aprova a própria; Bruno aprova.
    como(&mut app, "Ana");
    app.auditorias.aprovando = Some(aud.clone());
    app.auditorias.pin = "4821".into();
    assert!(!app.auditorias.aprovar(&mut app.sessao));
    assert_eq!(
        app.sessao.mensagem,
        "Quem fez não aprova: a aprovação é de outra pessoa."
    );
    como(&mut app, "Bruno");
    app.auditorias.pin = "7300".into();
    assert!(app.auditorias.aprovar(&mut app.sessao));
    assert!(app.auditorias.aprovando.is_none());
    let a = aprovadores::aprovacao(&app.sessao, Doc::Auditoria, &aud).unwrap();
    assert_eq!(
        aprovadores::texto(&a),
        format!(
            "Aprovado por Bruno em {}",
            utsim_qualidade_app::datas::dt(&a.em)
        )
    );

    if let Some(c) = std::env::var_os("UTSIM_CAPTURAS") {
        let c = std::path::PathBuf::from(c);
        std::fs::create_dir_all(&c).unwrap();
        let mut cap = Captura::new(Context::default(), vec2(1300.0, 700.0));
        app.tela = Tela::Aprovadores;
        app.aprovadores.nome = "Carla".into();
        app.aprovadores.documentos = vec![Doc::Revisao];
        app.aprovadores.pin_novo = "1357".into();
        app.aprovadores.meu_pin = "7300".into();
        let img = cap.imagem(3, |ui| app.draw(ui));
        img.salvar_png(&c.join("qualidade_aprovadores.png"))
            .unwrap();
        app.tela = Tela::Auditorias;
        let img = cap.imagem(3, |ui| app.draw(ui));
        img.salvar_png(&c.join("qualidade_aprovadores_auditoria.png"))
            .unwrap();
    }
    utsim_idiomas::definir_nesta_thread(None);
}
