//! As auditorias de processo em camadas: a lista de verificação sai do plano de controle do
//! posto, cada camada tem a sua frequência, a agenda diz a próxima de cada uma e o painel
//! conta as atrasadas; o item não conforme abre uma NC ligada a ele. Com
//! `UTSIM_CAPTURAS=<pasta>` a auditoria em preenchimento vai para `qualidade_auditorias.png`
//! e a agenda com o histórico para `qualidade_auditorias_feitas.png`.

use eframe::egui::{self, Context, vec2};
use utsim_posto::Posto;
use utsim_posto_ui::util::{data_de_dias, hoje};
use utsim_qualidade_app::auditorias::{
    self, Auditoria, Camada, Frequencias, Resposta, agenda, lista_do_posto,
};
use utsim_qualidade_app::nc::{self, dias_de_data};
use utsim_qualidade_app::{App, Tela, painel};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_ui_tema::captura::Captura;

fn dia(d: i64) -> String {
    data_de_dias(dias_de_data(&hoje()).unwrap() + d)
}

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

/// A unidade com o torno (duas linhas no plano) e a fresadora (sem plano).
fn com_plano(dir: &std::path::Path) -> (App, String) {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let torno = u
        .gravar_posto(&Posto {
            nome: "Torno CNC".into(),
            ..Posto::default()
        })
        .unwrap();
    u.gravar_posto(&Posto {
        nome: "Fresadora".into(),
        ..Posto::default()
    })
    .unwrap();
    for (c, m, f, n, r) in [
        (
            "Diâmetro",
            "micrômetro",
            "a cada 2 h",
            5,
            "Parar e separar desde a última medição",
        ),
        ("Rebarba", "visual", "a cada lote", 1, ""),
    ] {
        let l = LinhaControle {
            posto: torno.clone(),
            caracteristica: c.into(),
            metodo: m.into(),
            frequencia: f.into(),
            tamanho_amostra: n,
            reacao: r.into(),
            ..LinhaControle::default()
        };
        u.gravar(CONTROLE, "", &l).unwrap();
    }
    app.sessao.mudou();
    app.tela = Tela::Auditorias;
    (app, torno)
}

#[test]
fn a_agenda_e_a_lista() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let l = LinhaControle {
        id: "l1".into(),
        posto: "p".into(),
        caracteristica: "Diâmetro".into(),
        metodo: "micrômetro".into(),
        frequencia: "a cada 2 h".into(),
        tamanho_amostra: 5,
        reacao: " Parar ".into(),
        ..LinhaControle::default()
    };
    let outra = LinhaControle {
        posto: "q".into(),
        ..LinhaControle::default()
    };
    let v = lista_do_posto(&[l, outra], "p");
    assert_eq!(v.len(), 1);
    assert_eq!(
        v[0].pergunta,
        "Diâmetro: medido com micrômetro, a cada 2 h, amostra de 5, e registrado?"
    );
    assert_eq!(v[0].reacao, "Parar");
    assert_eq!(v[0].linha, "l1");

    let f = Frequencias::default();
    assert_eq!(
        (
            f.dias(Camada::Operador),
            f.dias(Camada::Lider),
            f.dias(Camada::Gerente)
        ),
        (1, 7, 30)
    );
    let a = |data: &str, camada| Auditoria {
        data: data.into(),
        posto: "p".into(),
        camada,
        ..Auditoria::default()
    };
    let feitas = [
        a("2026-12-03", Camada::Operador),
        a("2026-11-20", Camada::Lider),
        a("2026-11-25", Camada::Lider),
    ];
    let ag = agenda(&["p".to_string()], &feitas, &f, "2026-12-04");
    assert_eq!(ag.len(), 3);
    // O líder auditou há 9 dias, numa frequência de 7: atrasada há 2 dias, primeiro.
    assert_eq!(ag[0].camada, Camada::Lider);
    assert_eq!(ag[0].ultima, "2026-11-25");
    assert_eq!(ag[0].proxima, "2026-12-02");
    assert!(ag[0].situacao.atrasada());
    // O gerente nunca auditou e o operador auditou ontem: os dois vencem hoje.
    let g = ag.iter().find(|d| d.camada == Camada::Gerente).unwrap();
    assert_eq!((g.ultima.as_str(), g.proxima.as_str()), ("", "2026-12-04"));
    assert!(!g.situacao.atrasada());
    let o = ag.iter().find(|d| d.camada == Camada::Operador).unwrap();
    assert_eq!(o.proxima, "2026-12-04");

    // Os que não se aplicam ficam fora da conta.
    let mut x = a("2026-12-03", Camada::Operador);
    x.itens = vec![Default::default(); 3];
    x.itens[1].resposta = Resposta::NaoConforme;
    x.itens[2].resposta = Resposta::NaoSeAplica;
    assert_eq!(x.conformes(), (1, 2));
    assert_eq!(x.reprovados(), 1);
}

#[test]
fn audita_abre_a_nc_e_acende_o_painel() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let (mut app, torno) = com_plano(dir.path());
    let t = texto(&mut app, &ctx);
    assert!(t.contains("Auditorias em camadas"), "{t}");
    // Só o torno tem plano: três camadas na agenda, nenhuma atrasada.
    let ag = auditorias::agenda_da_unidade(&app.sessao, &hoje());
    assert_eq!(ag.len(), 3);
    assert!(ag.iter().all(|d| d.posto == torno));
    let cartao = |app: &App| {
        painel::indicadores(app)
            .into_iter()
            .find(|c| c.tela == Tela::Auditorias)
            .unwrap()
    };
    let c = cartao(&app);
    assert_eq!(
        (c.valor.as_str(), c.detalhe.as_str()),
        ("0", "de 3 previstas")
    );
    assert!(!c.alerta);

    // O gerente auditou há 40 dias: atrasado.
    app.auditorias.auditar(&app.sessao, &torno, Camada::Gerente);
    app.auditorias.aberta.as_mut().unwrap().data = dia(-40);
    assert!(app.auditorias.gravar(&mut app.sessao));
    let c = cartao(&app);
    assert_eq!(c.valor, "1");
    assert!(c.alerta);

    // O operador hoje: a rebarba não está sendo vista.
    app.auditorias
        .auditar(&app.sessao, &torno, Camada::Operador);
    let a = app.auditorias.aberta.as_mut().unwrap();
    assert_eq!(a.auditor, "Ana");
    assert_eq!(a.itens.len(), 2);
    let k = a
        .itens
        .iter()
        .position(|i| i.caracteristica == "Rebarba")
        .unwrap();
    a.itens[k].resposta = Resposta::NaoConforme;
    a.itens[k].observacao = "Sem registro do último lote.".into();
    assert!(app.auditorias.gravar(&mut app.sessao));
    assert_eq!(
        app.sessao.mensagem,
        "Auditoria gravada, 1 item não conforme."
    );
    let feitas = auditorias::da_unidade(&app.sessao);
    assert_eq!(feitas.len(), 2);
    let hoje_a = feitas
        .iter()
        .find(|a| a.camada == Camada::Operador)
        .unwrap();
    assert_eq!(hoje_a.conformes(), (1, 2));

    let t = texto(&mut app, &ctx);
    assert!(t.contains("1 de 2 conformes"), "{t}");
    assert!(t.contains("Itens não conformes"), "{t}");
    assert!(t.contains("Abrir NC"), "{t}");

    // "Abrir NC": a NC com o posto, a característica e o que o auditor viu.
    let id = auditorias::abrir_nc(&mut app.sessao, &hoje_a.id, k).unwrap();
    let n = nc::lista(&app.sessao)
        .into_iter()
        .find(|n| n.id == id)
        .unwrap();
    assert_eq!(n.posto, torno);
    assert_eq!(n.caracteristica, "Rebarba");
    assert_eq!(n.defeito, "Controle não seguido: Rebarba");
    assert_eq!(
        n.descricao,
        format!(
            "Auditoria em camadas (Operador, {}). Sem registro do último lote.",
            utsim_qualidade_app::datas::dt(&hoje())
        )
    );
    assert_eq!(n.responsavel, "Ana");
    assert_eq!(n.quantidade, 1);
    let a = auditorias::da_unidade(&app.sessao)
        .into_iter()
        .find(|a| a.id == hoje_a.id)
        .unwrap();
    assert_eq!(a.itens[k].nc, id);
    // Uma segunda vez não abre outra.
    assert!(auditorias::abrir_nc(&mut app.sessao, &hoje_a.id, k).is_none());
    let t = texto(&mut app, &ctx);
    assert!(t.contains("Ver NC"), "{t}");

    // A frequência do gerente vai a 60 dias: deixa de estar atrasado.
    app.auditorias.frequencias = Some(Frequencias {
        gerente: 60,
        ..Frequencias::default()
    });
    assert!(app.auditorias.gravar_frequencias(&mut app.sessao));
    assert_eq!(auditorias::frequencias(&app.sessao).gerente, 60);
    assert!(!cartao(&app).alerta);
}

#[test]
fn auditorias_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, torno) = com_plano(dir.path());
    app.auditorias.auditar(&app.sessao, &torno, Camada::Lider);
    app.auditorias.aberta.as_mut().unwrap().data = dia(-12);
    assert!(app.auditorias.gravar(&mut app.sessao));
    app.auditorias
        .auditar(&app.sessao, &torno, Camada::Operador);
    let a = app.auditorias.aberta.as_mut().unwrap();
    a.itens[1].resposta = Resposta::NaoConforme;
    a.itens[1].observacao = "Sem registro do último lote.".into();
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 900.0));
    let form = cap.imagem(3, |ui| app.draw(ui));
    assert!(app.auditorias.gravar(&mut app.sessao));
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 760.0));
    let feitas = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        form.salvar_png(&d.join("qualidade_auditorias.png"))
            .unwrap();
        feitas
            .salvar_png(&d.join("qualidade_auditorias_feitas.png"))
            .unwrap();
    }
}
