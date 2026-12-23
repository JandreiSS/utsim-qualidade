//! A qualificação dos operadores: a matriz por posto (quem está treinado em cada linha do
//! plano de controle e do plano de inspeção, até quando), o vencido em âmbar e no cartão do
//! painel, e a auditoria do operador e a NC dizendo se quem fazia a operação estava
//! qualificado. Com `UTSIM_CAPTURAS=<pasta>` a matriz vai para `qualidade_qualificacoes.png`,
//! a NC com o operador para `qualidade_nc_operador.png` e a auditoria do operador para
//! `qualidade_auditoria_operador.png`.

use eframe::egui::{Context, vec2};
use utsim_posto::Posto;
use utsim_posto_ui::util::{data_de_dias, hoje};
use utsim_qualidade_app::auditorias::{self, Camada, DoPlano, Resposta};
use utsim_qualidade_app::nc::{NaoConformidade, dias_de_data};
use utsim_qualidade_app::painel;
use utsim_qualidade_app::qualificacoes::{
    self, COLECAO, Estado, Qualificacao, estado, matriz, somar_meses,
};
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::planos::{CONTROLE, INSPECAO, LinhaControle, LinhaInspecao};
use utsim_ui_tema::captura::Captura;

fn dia(d: i64) -> String {
    data_de_dias(dias_de_data(&hoje()).unwrap() + d)
}

/// O torno com o diâmetro no plano de controle e a aparência no de inspeção. A Ana foi
/// treinada no diâmetro há 400 dias (venceu há 35) e na aparência há 10 (vence em 20); o
/// Bruno é treinado hoje em todas as linhas, por 12 meses, pela tela.
fn com_treinamentos(dir: &std::path::Path) -> (App, String, String, String) {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let torno = u
        .gravar_posto(&Posto {
            nome: "Torno CNC".into(),
            ..Posto::default()
        })
        .unwrap();
    let diametro = u
        .gravar(
            CONTROLE,
            "",
            &LinhaControle {
                posto: torno.clone(),
                caracteristica: "Diâmetro".into(),
                tamanho_amostra: 5,
                ..LinhaControle::default()
            },
        )
        .unwrap();
    let aparencia = u
        .gravar(
            INSPECAO,
            "",
            &LinhaInspecao {
                posto: torno.clone(),
                o_que: "Aparência".into(),
                ..LinhaInspecao::default()
            },
        )
        .unwrap();
    for (plano, linha, comp, de, ate) in [
        (
            DoPlano::Controle,
            &diametro,
            "Diâmetro",
            dia(-400),
            dia(-35),
        ),
        (
            DoPlano::Inspecao,
            &aparencia,
            "Aparência",
            dia(-10),
            dia(20),
        ),
    ] {
        let q = Qualificacao {
            pessoa: "Ana".into(),
            posto: torno.clone(),
            plano,
            linha: linha.clone(),
            competencia: comp.into(),
            treinado_em: de,
            valido_ate: ate,
            ..Qualificacao::default()
        };
        u.gravar(COLECAO, "", &q).unwrap();
    }
    app.sessao.mudou();
    app.tela = Tela::Qualificacoes;
    app.qualificacoes.novo.pessoa = "Bruno".into();
    app.qualificacoes.novo.instrutor = "Carla".into();
    assert_eq!(app.qualificacoes.registrar(&mut app.sessao, &torno), 2);
    (app, torno, diametro, aparencia)
}

#[test]
fn a_matriz_do_posto() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    assert_eq!(somar_meses("2026-01-31", 1), "2026-02-28");
    assert_eq!(somar_meses("2027-12-31", 2), "2028-02-29");
    assert_eq!(somar_meses("2026-11-15", 12), "2027-11-15");
    assert_eq!(somar_meses("2026-12-10", 3), "2027-03-10");
    assert_eq!(somar_meses("ontem", 1), "");

    let dir = tempfile::tempdir().unwrap();
    let (app, torno, diametro, _) = com_treinamentos(dir.path());
    let s = &app.sessao;
    let quals = qualificacoes::da_unidade(s);
    assert_eq!(quals.len(), 4);
    let m = matriz(
        &quals,
        &utsim_qualidade_app::cep::TelaCep::linhas(s),
        &auditorias::linhas_de_inspecao(s),
        &torno,
        &hoje(),
    );
    let nomes: Vec<String> = m.competencias.iter().map(|c| c.rotulo()).collect();
    assert_eq!(nomes, ["Diâmetro", "Aparência (inspeção)"]);
    assert_eq!(m.pessoas, ["Ana", "Bruno"]);
    assert_eq!(m.celulas[0][0], Estado::Vencida { em: dia(-35) });
    assert_eq!(m.celulas[0][1], Estado::Qualificada { ate: dia(20) });
    assert!(m.celulas[0][1].a_vencer(&hoje()));
    let ate = somar_meses(&hoje(), 12);
    assert_eq!(
        m.celulas[1],
        vec![Estado::Qualificada { ate: ate.clone() }; 2]
    );
    assert_eq!(
        m.celulas[0][0].texto(),
        format!("vencida em {}", utsim_qualidade_app::datas::dt(&dia(-35)))
    );
    assert_eq!(
        m.celulas[1][0].texto(),
        format!("até {}", utsim_qualidade_app::datas::dt(&ate))
    );
    assert_eq!(m.contagem(&hoje()), (1, 1));
    assert_eq!(qualificacoes::contagem(s, &hoje()), (1, 1, 2));

    // Numa data antiga a Ana ainda estava qualificada; antes do treinamento, não.
    assert_eq!(
        estado(&quals, "ana ", DoPlano::Controle, &diametro, &dia(-100)),
        Estado::Qualificada { ate: dia(-35) }
    );
    assert_eq!(
        estado(&quals, "Ana", DoPlano::Controle, &diametro, &dia(-500)),
        Estado::NaoTreinada
    );

    // O cartão do painel acende com a vencida.
    let v = painel::indicadores(&app);
    let c = v.iter().find(|c| c.tela == Tela::Qualificacoes).unwrap();
    assert_eq!(c.valor, "1");
    assert!(c.alerta);
    assert_eq!(c.detalhe, "1 vencem em 30 dias");

    // O formato: o plano de controle fica fora do arquivo.
    let j =
        serde_json::to_value(quals.iter().find(|q| q.plano == DoPlano::Controle).unwrap()).unwrap();
    assert!(j.get("plano").is_none());
}

#[test]
fn a_nc_e_a_auditoria_dizem_se_quem_fez_estava_qualificado() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, torno, _, _) = com_treinamentos(dir.path());
    let nc = |operador: &str, car: &str| NaoConformidade {
        data: hoje(),
        posto: torno.clone(),
        caracteristica: car.into(),
        defeito: "Fora de medida".into(),
        operador: operador.into(),
        ..NaoConformidade::default()
    };
    let e = qualificacoes::da_nc(&app.sessao, &nc("ana", "Diâmetro")).unwrap();
    assert_eq!(e, Estado::Vencida { em: dia(-35) });
    assert_eq!(
        e.de_quem_fez("ana"),
        format!("ana: qualificação vencida em {}", dia(-35))
    );
    // Sem característica do plano, o pior estado entre as linhas do posto.
    assert_eq!(
        qualificacoes::da_nc(&app.sessao, &nc("Ana", "")),
        Some(Estado::Vencida { em: dia(-35) })
    );
    assert!(matches!(
        qualificacoes::da_nc(&app.sessao, &nc("Bruno", "Rebarba")),
        Some(Estado::Qualificada { .. })
    ));
    assert_eq!(
        qualificacoes::da_nc(&app.sessao, &nc("Carla", "Diâmetro")),
        Some(Estado::NaoTreinada)
    );
    assert_eq!(qualificacoes::da_nc(&app.sessao, &nc("", "Diâmetro")), None);

    // A auditoria do operador: o operador é o auditor, e a NC do item leva o operador.
    app.auditorias
        .auditar(&app.sessao, &torno, Camada::Operador);
    let a = app.auditorias.aberta.as_mut().unwrap();
    assert_eq!(a.operador, "Ana");
    a.itens[0].resposta = Resposta::NaoConforme;
    assert!(app.auditorias.gravar(&mut app.sessao));
    let g = auditorias::da_unidade(&app.sessao).remove(0);
    let nid = auditorias::abrir_nc(&mut app.sessao, &g.id, 0).unwrap();
    let n: NaoConformidade = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .estado()
        .um(utsim_qualidade_app::nc::COLECAO, &nid)
        .unwrap();
    assert_eq!(n.operador, "Ana");
    assert_eq!(
        qualificacoes::da_nc(&app.sessao, &n),
        Some(Estado::Vencida { em: dia(-35) })
    );
    // Na do líder, o operador fica para preencher.
    app.auditorias.auditar(&app.sessao, &torno, Camada::Lider);
    assert_eq!(app.auditorias.aberta.as_ref().unwrap().operador, "");
}

#[test]
fn qualificacoes_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, torno, _, _) = com_treinamentos(dir.path());
    let mut cap = Captura::new(Context::default(), vec2(1300.0, 640.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    app.tela = Tela::Nc;
    app.nc.nova = NaoConformidade {
        data: hoje(),
        posto: torno.clone(),
        caracteristica: "Diâmetro".into(),
        defeito: "Fora de medida".into(),
        quantidade: 3,
        operador: "Ana".into(),
        ..NaoConformidade::default()
    };
    let mut cap2 = Captura::new(Context::default(), vec2(1300.0, 700.0));
    let img2 = cap2.imagem(3, |ui| app.draw(ui));
    app.tela = Tela::Auditorias;
    app.auditorias
        .auditar(&app.sessao, &torno, Camada::Operador);
    let mut cap3 = Captura::new(Context::default(), vec2(1300.0, 560.0));
    let img3 = cap3.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_qualificacoes.png"))
            .unwrap();
        img2.salvar_png(&d.join("qualidade_nc_operador.png"))
            .unwrap();
        img3.salvar_png(&d.join("qualidade_auditoria_operador.png"))
            .unwrap();
    }
}
