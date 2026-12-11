//! As auditorias em camadas completas: a conformidade por posto e por camada no período (na
//! tela, no painel e no relatório em HTML e PDF) e os itens não conformes sem NC nas Ações
//! em aberto. Com `UTSIM_CAPTURAS=<pasta>` a tela vai para
//! `qualidade_auditorias_conformidade.png`, as Ações para `qualidade_acoes_auditoria.png` e
//! o relatório para `qualidade_auditorias_relatorio.pdf` (e `.html`).

use eframe::egui::{self, Context, vec2};
use utsim_posto::Posto;
use utsim_posto_ui::util::{data_de_dias, hoje};
use utsim_qualidade_app::auditorias::{
    self, Auditoria, COLECAO, Camada, Item, Resposta, conformidade, sem_nc,
};
use utsim_qualidade_app::nc::{Periodo, dias_de_data};
use utsim_qualidade_app::painel::{self, EstadoPainel};
use utsim_qualidade_app::texto::{fx, vx};
use utsim_qualidade_app::{App, Tela};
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

fn item(c: &str, r: Resposta, obs: &str, nc: &str) -> Item {
    Item {
        caracteristica: c.into(),
        pergunta: format!("{c} como o plano diz"),
        resposta: r,
        observacao: obs.into(),
        nc: nc.into(),
        ..Item::default()
    }
}

/// O torno e a fresadora, cada um com uma linha no plano. Nos últimos 10 dias: o torno
/// auditado pelo operador (1 de 2 conformes, o não conforme sem NC) e pelo líder (2 de 2),
/// a fresadora pelo operador (1 de 1, mais um que não se aplica). Há 40 dias, o gerente no
/// torno com um não conforme que já abriu NC (fora do período).
fn com_auditorias(dir: &std::path::Path) -> (App, String, String) {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let mut ids = Vec::new();
    for (p, c) in [("Torno CNC", "Diâmetro"), ("Fresadora", "Planicidade")] {
        let id = u
            .gravar_posto(&Posto {
                nome: p.into(),
                ..Posto::default()
            })
            .unwrap();
        let l = LinhaControle {
            posto: id.clone(),
            caracteristica: c.into(),
            tamanho_amostra: 1,
            ..LinhaControle::default()
        };
        u.gravar(CONTROLE, "", &l).unwrap();
        ids.push(id);
    }
    let (torno, fresa) = (ids[0].clone(), ids[1].clone());
    for (data, posto, camada, itens) in [
        (
            dia(-2),
            &torno,
            Camada::Operador,
            vec![
                item("Diâmetro", Resposta::Conforme, "", ""),
                item(
                    "Rebarba",
                    Resposta::NaoConforme,
                    "sem registro do turno",
                    "",
                ),
            ],
        ),
        (
            dia(-5),
            &torno,
            Camada::Lider,
            vec![
                item("Diâmetro", Resposta::Conforme, "", ""),
                item("Rebarba", Resposta::Conforme, "", ""),
            ],
        ),
        (
            dia(-1),
            &fresa,
            Camada::Operador,
            vec![
                item("Planicidade", Resposta::Conforme, "", ""),
                item("Rugosidade", Resposta::NaoSeAplica, "", ""),
            ],
        ),
        (
            dia(-40),
            &torno,
            Camada::Gerente,
            vec![item("Diâmetro", Resposta::NaoConforme, "", "nc-antiga")],
        ),
    ] {
        let a = Auditoria {
            data,
            posto: posto.clone(),
            camada,
            auditor: "Bruno".into(),
            itens,
            ..Auditoria::default()
        };
        u.gravar(COLECAO, "", &a).unwrap();
    }
    app.sessao.mudou();
    let periodo = EstadoPainel {
        periodo: Periodo::Intervalo,
        de: dia(-10),
        ate: dia(0),
    };
    app.painel = periodo.clone();
    app.auditorias.periodo = periodo;
    (app, torno, fresa)
}

#[test]
fn a_conformidade_por_posto_e_camada() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (app, torno, fresa) = com_auditorias(dir.path());
    let todas = auditorias::da_unidade(&app.sessao);
    let c = conformidade(&todas, &dia(-10), &dia(0));
    // O torno (75 %) antes da fresadora (100 %).
    assert_eq!(c.postos.len(), 2);
    let t = &c.postos[0];
    assert_eq!(t.posto, torno);
    assert_eq!(
        (t.total.auditorias, t.total.conformes, t.total.validos),
        (2, 3, 4)
    );
    assert_eq!(t.camadas[0].pct(), Some(50.0));
    assert_eq!(t.camadas[1].pct(), Some(100.0));
    assert_eq!(t.camadas[2].auditorias, 0);
    assert_eq!(t.camadas[2].texto(), "–");
    assert!(t.total.alerta());
    assert_eq!(c.postos[1].posto, fresa);
    assert_eq!(c.postos[1].total.pct(), Some(100.0));
    assert!(!c.postos[1].total.alerta());
    assert_eq!(c.total.total.pct(), Some(80.0));
    assert_eq!(t.total.texto(), "75,0 % (2 auditorias)");
    assert_eq!(t.camadas[1].texto(), "100,0 % (1 auditoria)");

    // A tabela: o posto, as três camadas, o total e a linha da unidade.
    let postos = app.sessao.unidade.as_ref().unwrap().postos();
    let (cab, linhas) = auditorias::tabela_conformidade(&c, &postos);
    assert_eq!(cab, ["Posto", "Operador", "Líder", "Gerente", "Total"]);
    assert_eq!(linhas.len(), 3);
    assert_eq!(linhas[0][0], "Torno CNC");
    assert_eq!(linhas[2][0], "Unidade");
    assert_eq!(linhas[2][4], "80,0 % (3 auditorias)");

    // Os itens não conformes sem NC: só o do operador no torno (o antigo já tem NC).
    let sem = sem_nc(&todas);
    assert_eq!(sem.len(), 1);
    assert_eq!(sem[0].0.itens[sem[0].1].caracteristica, "Rebarba");

    // O painel: a linha da conformidade (cair é que piora) e a tabela por posto e camada.
    let p = painel::comparativo(&app.sessao, &app.painel, &hoje());
    assert_eq!(p.atual.auditorias.pct(), Some(80.0));
    assert_eq!(p.auditorias.postos.len(), 2);
    let l = p.linhas();
    let conf = l
        .iter()
        .find(|x| x.titulo == "Conformidade das auditorias")
        .unwrap();
    assert_eq!(conf.valor, "80,0 %");
    assert_eq!(conf.anterior.as_deref(), Some("–"));
    assert!(!conf.piorou);
    let doc = painel::documento(&painel::indicadores(&app), &p, &postos, "Fábrica", &hoje());
    assert!(
        doc.tables()
            .iter()
            .any(|t| t.0 == "Auditorias em camadas no período")
    );

    // O relatório das auditorias.
    let ag = auditorias::agenda_da_unidade(&app.sessao, &hoje());
    let doc = auditorias::documento(&todas, &ag, &postos, &dia(-10), &dia(0), "Fábrica", &hoje());
    let nomes: Vec<&str> = doc.tables().iter().map(|t| t.0).collect();
    assert_eq!(
        nomes,
        [
            "Conformidade por posto e camada",
            "Agenda",
            "Auditorias feitas",
            "Itens não conformes"
        ]
    );
    let txt = doc.plain_text();
    assert!(txt.contains("Pede atenção"), "{txt}");
    assert!(txt.contains("sem registro do turno"));
    assert!(txt.contains("sem NC"));
    // A auditoria de 40 dias atrás fica fora do período: a tabela das feitas tem 3.
    let feitas = doc
        .tables()
        .into_iter()
        .find(|t| t.0 == "Auditorias feitas");
    assert_eq!(feitas.unwrap().2.len(), 3);
}

#[test]
fn as_acoes_mostram_o_item_sem_nc() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _, _) = com_auditorias(dir.path());
    app.tela = Tela::Acoes;
    let ctx = egui::Context::default();
    let t = texto(&mut app, &ctx);
    assert!(t.contains("Itens de auditoria não conformes sem NC"), "{t}");
    assert!(t.contains("sem registro do turno"));
    // Abrir a NC tira o item da lista, e a NC entra nas ações.
    let (a, k) = sem_nc(&auditorias::da_unidade(&app.sessao)).remove(0);
    assert!(auditorias::abrir_nc(&mut app.sessao, &a.id, k).is_some());
    assert!(sem_nc(&auditorias::da_unidade(&app.sessao)).is_empty());
    let t = texto(&mut app, &ctx);
    assert!(!t.contains("Itens de auditoria não conformes sem NC"));
    assert!(t.contains("Rebarba"));
}

#[test]
fn o_plural_de_nenhuma_nc() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let n = |n: usize| fx("no-nc_total", &[("n", vx(&n))]);
    assert_eq!(n(0), "Nenhuma registrada");
    assert_eq!(n(1), "1 registrada, nenhuma aberta");
    assert_eq!(n(3), "3 registradas, nenhuma aberta");
}

#[test]
fn auditorias_relatorio_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _, _) = com_auditorias(dir.path());
    app.tela = Tela::Auditorias;
    let mut cap = Captura::new(Context::default(), vec2(1300.0, 1000.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    app.tela = Tela::Acoes;
    let mut cap2 = Captura::new(Context::default(), vec2(1300.0, 500.0));
    let img2 = cap2.imagem(3, |ui| app.draw(ui));
    let p = app.auditorias.periodo.clone();
    assert!(auditorias::exportar(&mut app.sessao, &p));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_auditorias_conformidade.png"))
            .unwrap();
        img2.salvar_png(&d.join("qualidade_acoes_auditoria.png"))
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
                rel.join(format!("{}.{ext}", auditorias::ARQUIVO)),
                d.join(format!("qualidade_auditorias_relatorio.{ext}")),
            )
            .unwrap();
        }
    }
}
