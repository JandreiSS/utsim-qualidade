//! O app sem mouse: Ctrl+PageDown e Ctrl+PageUp percorrem as telas na ordem da barra,
//! Alt+número abre as nove primeiras, Ctrl+F leva à busca do lote com o cursor nela, F1
//! abre a lista dos atalhos e Esc a fecha ou cancela o que está aberto; Tab chega ao PIN e
//! Enter aprova. Pela árvore de acessibilidade, todo campo de texto ou de número das telas
//! tem um nome que o leitor de tela lê: o rótulo ao lado ou, nos campos que vêm prontos
//! da família (o de arquivo, o filtro das ferramentas), a dica dentro do campo. Com `UTSIM_CAPTURAS=<pasta>` a lista dos atalhos vai para
//! `qualidade_teclado.png`.

use eframe::egui::{self, Context, Event, Key, Modifiers, RawInput, accesskit, vec2};
use utsim_qualidade_app::aprovadores::{Doc, cadastrar};
use utsim_qualidade_app::teclado::ORDEM;
use utsim_qualidade_app::{App, Tela};
use utsim_ui_tema::captura::Captura;

fn tecla(key: Key, modifiers: Modifiers) -> Vec<Event> {
    [true, false]
        .into_iter()
        .map(|pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        })
        .collect()
}

/// Um quadro com estes eventos; devolve a árvore de acessibilidade.
fn quadro(app: &mut App, ctx: &Context, eventos: Vec<Event>) -> accesskit::TreeUpdate {
    let entrada = RawInput {
        events: eventos,
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            vec2(1400.0, 900.0),
        )),
        ..RawInput::default()
    };
    let mut saida = ctx.run_ui(entrada, |ui| app.draw(ui));
    saida.textures_delta.clear();
    saida
        .platform_output
        .accesskit_update
        .expect("a árvore de acessibilidade")
}

fn no(t: &accesskit::TreeUpdate, id: accesskit::NodeId) -> Option<&accesskit::Node> {
    t.nodes.iter().find(|(i, _)| *i == id).map(|(_, n)| n)
}

/// O nome que o leitor de tela lê: o rótulo do nó ou o do nó que o rotula.
fn nome(t: &accesskit::TreeUpdate, n: &accesskit::Node) -> String {
    let mut s = n.label().unwrap_or_default().to_string();
    for r in n.labelled_by() {
        if let Some(x) = no(t, *r) {
            s.push_str(x.label().unwrap_or_default());
            s.push_str(x.value().unwrap_or_default());
        }
    }
    s
}

fn unidade(dir: &std::path::Path) -> (App, Context) {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("u"), "Fábrica", "Ana"));
    let ctx = Context::default();
    ctx.enable_accesskit();
    (app, ctx)
}

#[test]
fn percorre_as_telas_com_o_teclado() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let ctx = Context::default();
    ctx.enable_accesskit();

    // Sem unidade, só o Início (e o Modelo, se houver um aberto).
    let mut sem = App::new(Some(dir.path().join("cfg0.json")));
    // O app abre numa unidade em branco; aqui, como se ela tivesse sido fechada.
    sem.sessao.unidade = None;
    for _ in 0..4 {
        quadro(&mut sem, &ctx, tecla(Key::PageDown, Modifiers::COMMAND));
        assert!(
            matches!(sem.tela, Tela::Inicial | Tela::Modelo),
            "{:?}",
            sem.tela
        );
    }

    let (mut app, ctx) = unidade(dir.path());
    app.tela = Tela::Inicial;
    let mut vistas = vec![app.tela];
    for _ in 1..ORDEM.len() {
        quadro(&mut app, &ctx, tecla(Key::PageDown, Modifiers::COMMAND));
        vistas.push(app.tela);
    }
    assert_eq!(vistas, ORDEM);
    quadro(&mut app, &ctx, tecla(Key::PageDown, Modifiers::COMMAND));
    assert_eq!(app.tela, Tela::Inicial, "dá a volta");
    quadro(&mut app, &ctx, tecla(Key::PageUp, Modifiers::COMMAND));
    assert_eq!(app.tela, Tela::Copias);
    quadro(&mut app, &ctx, tecla(Key::Num7, Modifiers::ALT));
    assert_eq!(app.tela, Tela::Analise);
    quadro(&mut app, &ctx, tecla(Key::Num1, Modifiers::ALT));
    assert_eq!(app.tela, Tela::Inicial);

    // Ctrl+F: a busca do lote com o cursor nela; o texto digitado vai para a busca.
    quadro(&mut app, &ctx, tecla(Key::F, Modifiers::COMMAND));
    assert_eq!(app.tela, Tela::Lote);
    quadro(&mut app, &ctx, vec![]);
    quadro(&mut app, &ctx, vec![Event::Text("L-42".into())]);
    assert_eq!(app.rastreio.busca, "L-42");

    // F1 abre a lista; Esc fecha.
    quadro(&mut app, &ctx, tecla(Key::F1, Modifiers::NONE));
    assert!(app.teclado.ajuda);
    let t = quadro(&mut app, &ctx, vec![]);
    assert!(
        t.nodes
            .iter()
            .any(|(_, n)| n.label() == Some("Atalhos do teclado")
                || n.value() == Some("Atalhos do teclado")),
        "a janela dos atalhos"
    );
    if let Some(c) = std::env::var_os("UTSIM_CAPTURAS") {
        let c = std::path::PathBuf::from(c);
        std::fs::create_dir_all(&c).unwrap();
        let mut cap = Captura::new(Context::default(), vec2(1300.0, 760.0));
        let img = cap.imagem(20, |ui| app.draw(ui));
        img.salvar_png(&c.join("qualidade_teclado.png")).unwrap();
    }
    quadro(&mut app, &ctx, tecla(Key::Escape, Modifiers::NONE));
    assert!(!app.teclado.ajuda);
    utsim_idiomas::definir_nesta_thread(None);
}

#[test]
fn tab_chega_ao_pin_e_enter_aprova() {
    use utsim_qualidade_app::revisoes::{self, Documento, Situacao};
    use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let (mut app, ctx) = unidade(dir.path());
    cadastrar(&mut app.sessao, "Ana", &[Doc::Revisao], "4821", "").unwrap();
    cadastrar(&mut app.sessao, "Bruno", &[Doc::Revisao], "7300", "4821").unwrap();
    let u = app.sessao.unidade.as_mut().unwrap();
    let torno = u
        .gravar_posto(&utsim_posto::Posto {
            nome: "Torno CNC".into(),
            ..Default::default()
        })
        .unwrap();
    u.gravar(
        CONTROLE,
        "",
        &LinhaControle {
            posto: torno,
            caracteristica: "Diâmetro".into(),
            ..LinhaControle::default()
        },
    )
    .unwrap();
    app.sessao.mudou();
    let d = Documento::PlanoControle;
    assert_eq!(
        revisoes::revisar(&mut app.sessao, d, "Primeira emissão"),
        Some(1)
    );
    let raiz = app.sessao.unidade.as_ref().unwrap().raiz().to_path_buf();
    assert!(app.sessao.abrir(&raiz, "Bruno"));
    app.tela = Tela::Revisoes;

    // Tab até o campo do PIN (o leitor de tela diz "Aprovar como Bruno:").
    quadro(&mut app, &ctx, vec![]);
    let mut achou = false;
    for _ in 0..200 {
        let t = quadro(&mut app, &ctx, tecla(Key::Tab, Modifiers::NONE));
        if let Some(n) = no(&t, t.focus)
            && nome(&t, n).contains("Aprovar como Bruno")
        {
            achou = true;
            break;
        }
    }
    assert!(achou, "Tab não chegou ao PIN");
    quadro(&mut app, &ctx, vec![Event::Text("7300".into())]);
    quadro(&mut app, &ctx, tecla(Key::Enter, Modifiers::NONE));
    assert_eq!(
        revisoes::situacao(&app.sessao, d),
        Situacao::Aprovado(1),
        "{}",
        app.sessao.mensagem
    );

    // Esc fora de um campo cancela a aprovação aberta nas auditorias.
    app.tela = Tela::Auditorias;
    app.auditorias.aprovando = Some("x".into());
    quadro(&mut app, &ctx, vec![]);
    quadro(&mut app, &ctx, tecla(Key::Escape, Modifiers::NONE));
    assert!(app.auditorias.aprovando.is_none());
    utsim_idiomas::definir_nesta_thread(None);
}

#[test]
fn todo_campo_de_texto_tem_nome() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let (mut app, ctx) = unidade(dir.path());
    let mut sem_nome = Vec::new();
    for tela in ORDEM {
        app.tela = tela;
        quadro(&mut app, &ctx, vec![]);
        let t = quadro(&mut app, &ctx, vec![]);
        for (_, n) in &t.nodes {
            if matches!(
                n.role(),
                accesskit::Role::TextInput
                    | accesskit::Role::MultilineTextInput
                    | accesskit::Role::PasswordInput
                    | accesskit::Role::SpinButton
                    | accesskit::Role::DateInput
            ) && nome(&t, n).trim().is_empty()
                && n.placeholder().unwrap_or_default().trim().is_empty()
            {
                sem_nome.push(format!(
                    "{tela:?}: {:?} {:?}",
                    n.role(),
                    n.placeholder().unwrap_or_default()
                ));
            }
        }
    }
    assert!(sem_nome.is_empty(), "{sem_nome:#?}");
    utsim_idiomas::definir_nesta_thread(None);
}
