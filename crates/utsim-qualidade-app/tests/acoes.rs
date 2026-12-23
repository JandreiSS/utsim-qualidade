//! Ações em aberto: as tarefas dos 8D abertos (contenção, corretivas e preventivas) e as NC
//! abertas numa lista só, pelo prazo, com a vencida em âmbar; "Feita" grava no 8D ou encerra a
//! NC, e o painel do Início ganha o cartão das vencidas. Com `UTSIM_CAPTURAS=<pasta>` a tela
//! vai para `qualidade_acoes.png`.

use eframe::egui::{self, Context, vec2};
use utsim_posto_ui::util::{data_de_dias, hoje};
use utsim_qualidade_app::acoes::{self, Onde, Situacao, Tipo, situacao};
use utsim_qualidade_app::nc::{Disposicao, NaoConformidade, dias_de_data};
use utsim_qualidade_app::{App, Tela, painel};
use utsim_qualidade_core::oito_d::{AcaoCorretiva, OitoD, Prevencao, Tarefa};
use utsim_ui_tema::captura::Captura;

/// A data de hoje mais `d` dias.
fn dia(d: i64) -> String {
    data_de_dias(dias_de_data(&hoje()).unwrap() + d)
}

fn tarefa(acao: &str, quem: &str, prazo: &str, feita: bool) -> Tarefa {
    Tarefa {
        acao: acao.into(),
        responsavel: quem.into(),
        prazo: prazo.into(),
        feita,
    }
}

fn oito_d() -> OitoD {
    OitoD {
        titulo: "Trinca na flange".into(),
        aberto_em: dia(-20),
        contencao: vec![
            tarefa("Inspeção 100 % das flanges", "Bruno", &dia(-3), false),
            tarefa("Separar o lote 42", "Bruno", &dia(-10), true),
        ],
        acoes: vec![AcaoCorretiva {
            tarefa: tarefa("Padrão de setup com primeira peça", "Carla", &dia(5), false),
            verificacao: None,
        }],
        prevencao: Prevencao {
            acoes: vec![tarefa("Mesmo padrão no torno 3", "", "", false)],
            ..Prevencao::default()
        },
        ..OitoD::default()
    }
}

fn nc(defeito: &str, disposicao: Disposicao, prazo: &str, quem: &str) -> NaoConformidade {
    NaoConformidade {
        data: dia(-2),
        defeito: defeito.into(),
        quantidade: 7,
        disposicao,
        prazo: prazo.into(),
        responsavel: quem.into(),
        ..NaoConformidade::default()
    }
}

#[test]
fn a_situacao_do_prazo() {
    let h = "2026-12-03";
    assert_eq!(situacao("2026-12-01", h), Situacao::Atrasada(2));
    assert_eq!(situacao("2026-12-03", h), Situacao::VenceHoje);
    assert_eq!(situacao("2026-12-10", h), Situacao::NoPrazo(7));
    assert_eq!(situacao("", h), Situacao::SemPrazo);
    assert_eq!(situacao("amanhã", h), Situacao::SemPrazo);
    assert!(acoes::tarefa_atrasada(
        &tarefa("x", "", "2026-12-02", false),
        h
    ));
    assert!(!acoes::tarefa_atrasada(
        &tarefa("x", "", "2026-12-02", true),
        h
    ));
}

#[test]
fn a_lista_junta_8d_e_nc_pelo_prazo() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let mut fechado = oito_d();
    fechado.titulo = "Já fechado".into();
    fechado.encerrado_em = dia(-1);
    let mut encerrada = nc("Mancha", Disposicao::Refugo, &dia(-30), "Ana");
    encerrada.encerrada = true;
    let ncs = vec![
        nc("Rebarba", Disposicao::Pendente, &dia(1), "Ana"),
        nc("Risco", Disposicao::Retrabalho, &dia(-1), ""),
        encerrada,
    ];
    let v = acoes::em_aberto(&[oito_d(), fechado], &ncs, &[], &[]);
    // A tarefa feita, o 8D encerrado e a NC encerrada ficam de fora.
    assert_eq!(v.len(), 5, "{v:#?}");
    let ordem: Vec<Tipo> = v.iter().map(|a| a.tipo).collect();
    assert_eq!(
        ordem,
        [
            Tipo::Contencao,
            Tipo::Disposicao,
            Tipo::Disposicao,
            Tipo::Corretiva,
            Tipo::Preventiva
        ]
    );
    assert_eq!(v[0].origem, "8D Trinca na flange");
    assert_eq!(v[1].acao, "Retrabalho: Risco (7 pç) e encerrar");
    assert!(v[1].pode_fechar);
    assert_eq!(v[2].acao, "Decidir a disposição: Rebarba (7 pç)");
    assert!(!v[2].pode_fechar);
    assert_eq!(
        v[4].onde,
        Onde::OitoD {
            id: String::new(),
            indice: 0
        }
    );
    assert_eq!(acoes::contagem(&v, &hoje()), (5, 2));

    // Os filtros: responsável, tipo e só as atrasadas.
    let mut t = acoes::TelaAcoes {
        responsavel: "Bruno".into(),
        ..Default::default()
    };
    assert_eq!(t.filtrar(&v, &hoje()).len(), 1);
    t.responsavel.clear();
    t.so_atrasadas = true;
    assert_eq!(t.filtrar(&v, &hoje()).len(), 2);
    t.tipo = Some(Tipo::Disposicao);
    assert_eq!(t.filtrar(&v, &hoje()).len(), 1);
}

/// A unidade com um 8D e duas NC abertas.
fn app_com_acoes(dir: &std::path::Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    app.oito_d.abrir_rascunho(oito_d());
    assert!(app.oito_d.gravar(&mut app.sessao));
    app.oito_d.atual = None;
    for n in [
        nc("Rebarba", Disposicao::Pendente, &dia(2), "Ana"),
        nc("Risco", Disposicao::Retrabalho, &dia(-1), "Daniel"),
    ] {
        app.nc.nova = n;
        assert!(app.nc.registrar(&mut app.sessao));
    }
    app.tela = Tela::Acoes;
    app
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

#[test]
fn a_tela_marca_feita_e_o_painel_conta_as_vencidas() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = app_com_acoes(dir.path());
    let t = texto(&mut app, &ctx);
    assert!(t.contains("Ações em aberto"), "{t}");
    assert!(t.contains("atrasada há 3 dias"), "{t}");
    assert!(t.contains("Inspeção 100 % das flanges"), "{t}");
    assert!(t.contains("sem responsável"), "{t}");

    // O painel: duas vencidas (a contenção e a NC em retrabalho) de cinco em aberto.
    let cartao = painel::indicadores(&app)
        .into_iter()
        .find(|c| c.tela == Tela::Acoes)
        .unwrap();
    assert_eq!(cartao.valor, "2");
    assert_eq!(cartao.detalhe, "de 5 em aberto");
    assert!(cartao.alerta);
    // Sem custo lançado, o cartão do custo diz 0,00 (não -0,00).
    let custo = painel::indicadores(&app)
        .into_iter()
        .find(|c| c.tela == Tela::Custos)
        .unwrap();
    assert_eq!(custo.valor, "0,00");

    // "Feita" na contenção grava no 8D; na NC, encerra.
    let v = acoes::da_unidade(&app.sessao);
    let contencao = v.iter().find(|a| a.tipo == Tipo::Contencao).unwrap();
    assert!(acoes::marcar_feita(&mut app.sessao, contencao));
    let d = &utsim_qualidade_app::oito_d::TelaOitoD::lista(&app.sessao)[0];
    assert!(d.contencao[0].feita);
    let risco = v
        .iter()
        .find(|a| a.tipo == Tipo::Disposicao && a.pode_fechar)
        .unwrap();
    assert!(acoes::marcar_feita(&mut app.sessao, risco));
    // A NC com a disposição pendente não encerra.
    let pendente = v.iter().find(|a| !a.pode_fechar).unwrap();
    assert!(!acoes::marcar_feita(&mut app.sessao, pendente));
    let v = acoes::da_unidade(&app.sessao);
    assert_eq!(acoes::contagem(&v, &hoje()), (3, 0));
    let cartao = painel::indicadores(&app)
        .into_iter()
        .find(|c| c.tela == Tela::Acoes)
        .unwrap();
    assert!(!cartao.alerta);

    // "Abrir" na NC leva ao formulário dela.
    let Onde::Nc(id) = &pendente.onde else {
        panic!()
    };
    app.editar_nc(id);
    assert_eq!(app.tela, Tela::Nc);
    assert_eq!(app.nc.nova.defeito, "Rebarba");
    assert_eq!(app.nc.nova.responsavel, "Ana");
}

#[test]
fn acoes_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_com_acoes(dir.path());
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 760.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    app.tela = Tela::Inicial;
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 900.0));
    let inicio = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_acoes.png")).unwrap();
        inicio
            .salvar_png(&d.join("qualidade_acoes_painel.png"))
            .unwrap();
    }
}
