//! Os controles do posto: a linha do plano com o intervalo em horas tem o último lançamento,
//! o próximo e a situação (atrasado, nunca medido, vence na próxima hora, em dia), e o
//! atrasado acende o cartão do painel. Com `UTSIM_CAPTURAS=<pasta>` a tela vai para
//! `qualidade_controles.png`.

use eframe::egui::{Context, vec2};
use utsim_posto::Posto;
use utsim_posto_ui::util::agora_iso;
use utsim_qualidade_app::coleta::{Lancamento, MEDICOES};
use utsim_qualidade_app::controles::{self, Situacao, de_minutos, duracao, minutos};
use utsim_qualidade_app::{App, Tela, painel};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_ui_tema::captura::Captura;

/// `agora` menos `min` minutos, como o lançamento grava.
fn antes(min: i64) -> String {
    let m = minutos(&agora_iso()).unwrap() - min;
    format!("{}:00Z", de_minutos(m).replace(' ', "T"))
}

/// O torno com quatro linhas com intervalo e uma sem: o diâmetro (2 h, medido há 3 h), a
/// rugosidade (8 h, há 1 h), a dureza (4 h, nunca), a planeza (1 h, há 30 min) e a
/// aparência (sem intervalo).
fn com_controles(dir: &std::path::Path) -> (App, String) {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let torno = u
        .gravar_posto(&Posto {
            nome: "Torno CNC".into(),
            ..Posto::default()
        })
        .unwrap();
    for (car, h, medido, freq) in [
        ("Diâmetro", Some(2.0), Some(180), "a cada 2 h"),
        ("Rugosidade", Some(8.0), Some(60), "por turno"),
        ("Dureza", Some(4.0), None, ""),
        ("Planeza", Some(1.0), Some(30), "a cada hora"),
        ("Aparência", None, Some(600), "a cada lote"),
    ] {
        let id = u
            .gravar(
                CONTROLE,
                "",
                &LinhaControle {
                    posto: torno.clone(),
                    caracteristica: car.into(),
                    frequencia: freq.into(),
                    intervalo_horas: h,
                    tamanho_amostra: 1,
                    carta: "imr".into(),
                    ..LinhaControle::default()
                },
            )
            .unwrap();
        if let Some(m) = medido {
            for (k, atras) in [(1, m + 120), (2, m)] {
                u.gravar(
                    MEDICOES,
                    "",
                    &Lancamento {
                        linha: id.clone(),
                        caracteristica: car.into(),
                        quando: antes(atras),
                        ordem: k,
                        autor: "Ana".into(),
                        valores: vec![10.0],
                        ..Lancamento::default()
                    },
                )
                .unwrap();
            }
        }
    }
    app.sessao.mudou();
    app.tela = Tela::Controles;
    (app, torno)
}

#[test]
fn o_que_medir_agora() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    assert_eq!(minutos("1970-01-02T01:05:00Z"), Some(1440 + 65));
    assert_eq!(minutos("2026-12-11 10:30"), minutos("2026-12-11T10:30:59Z"));
    assert_eq!(minutos("2026-12-11"), None);
    assert_eq!(minutos("2026-12-11T25:00:00Z"), None);
    assert_eq!(de_minutos(1440 + 65), "1970-01-02 01:05");
    assert_eq!(duracao(45), "45 min");
    assert_eq!(duracao(190), "3 h 10 min");
    assert_eq!(duracao(3 * 1440 + 125), "3 d 2 h");
    assert_eq!(Situacao::de(Some(0), 2.0, 180), Situacao::Atrasado(60));
    assert_eq!(Situacao::de(Some(0), 2.0, 120), Situacao::VenceLogo(0));
    assert_eq!(Situacao::de(Some(0), 2.0, 30), Situacao::EmDia(90));
    assert_eq!(Situacao::de(None, 2.0, 30), Situacao::NuncaMedido);
    assert_eq!(Situacao::Atrasado(60).texto(), "atrasado há 1 h 0 min");

    let dir = tempfile::tempdir().unwrap();
    let (app, _) = com_controles(dir.path());
    let v = controles::da_unidade(&app.sessao, &agora_iso());
    let resumo: Vec<(&str, Situacao)> = v
        .iter()
        .map(|c| (c.linha.caracteristica.as_str(), c.situacao))
        .collect();
    // Um minuto de folga para o relógio que virou durante o teste.
    let perto = |a: Situacao, b: Situacao| match (a, b) {
        (Situacao::Atrasado(x), Situacao::Atrasado(y))
        | (Situacao::VenceLogo(x), Situacao::VenceLogo(y))
        | (Situacao::EmDia(x), Situacao::EmDia(y)) => (x - y).abs() <= 1,
        _ => a == b,
    };
    let esperado = [
        ("Diâmetro", Situacao::Atrasado(60)),
        ("Dureza", Situacao::NuncaMedido),
        ("Planeza", Situacao::VenceLogo(30)),
        ("Rugosidade", Situacao::EmDia(420)),
    ];
    assert_eq!(resumo.len(), 4, "{resumo:?}");
    for ((c, s), (ec, es)) in resumo.iter().zip(esperado) {
        assert_eq!(*c, ec);
        assert!(perto(*s, es), "{c}: {s:?}");
    }
    // O último é o lançamento mais recente da linha, e o próximo é ele mais o intervalo.
    let d = &v[0];
    let u = minutos(d.ultimo.as_deref().unwrap()).unwrap();
    assert_eq!(d.proximo, Some(u + 120));
    assert_eq!(controles::contagem(&v), (1, 1, 1));

    // O painel conta o atrasado e o nunca medido.
    let c = painel::indicadores(&app)
        .into_iter()
        .find(|c| c.tela == Tela::Controles)
        .unwrap();
    assert_eq!((c.valor.as_str(), c.alerta), ("2", true));
    assert_eq!(c.detalhe, "1 vencem na próxima hora");

    // O intervalo fica gravado na linha do plano.
    let ls: Vec<LinhaControle> = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .estado()
        .lista(CONTROLE);
    assert_eq!(
        ls.iter()
            .find(|l| l.caracteristica == "Planeza")
            .unwrap()
            .intervalo_horas,
        Some(1.0)
    );
}

#[test]
fn sem_intervalo_o_painel_diz_o_que_falta() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Fábrica", "Ana")
    );
    let c = painel::indicadores(&app)
        .into_iter()
        .find(|c| c.tela == Tela::Controles)
        .unwrap();
    assert_eq!(
        (c.valor.as_str(), c.alerta, c.detalhe.as_str()),
        ("0", false, "nenhuma linha com intervalo no plano")
    );
}

#[test]
fn controles_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = com_controles(dir.path());
    let id = controles::da_unidade(&app.sessao, &agora_iso())[0]
        .linha
        .id
        .clone();
    app.controles.coleta.abrir(&id);
    let mut cap = Captura::new(Context::default(), vec2(1300.0, 620.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_controles.png")).unwrap();
    }
}
