//! Importar as medições de um equipamento: cada linha do CSV traz a característica (e o
//! posto, se precisar), a data e a hora, os valores e o lote; as linhas do mesmo momento e
//! lote viram um lançamento da linha do plano, que tem de fechar subgrupos inteiros; o que
//! já foi lançado não entra de novo; e a fase II do CEP acha os sinais desde a primeira
//! medição importada. Com `UTSIM_CAPTURAS=<pasta>` a prévia vai para
//! `qualidade_importar_medicoes.png` e o CEP depois de importar para
//! `qualidade_importar_medicoes_cep.png`.

use eframe::egui::{Context, vec2};
use utsim_posto::Posto;
use utsim_qualidade_app::cep::{LIMITES, LimitesCongelados};
use utsim_qualidade_app::coleta::{Lancamento, MEDICOES};
use utsim_qualidade_app::importar::{
    self, Cadastro, Existentes, Resumo, interpretar, ler_csv, mapear, quando,
};
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_quality::Limits;
use utsim_quality::charts::ChartKind;
use utsim_ui_tema::captura::Captura;

/// O diâmetro do torno (média e amplitude, subgrupo de 2, média 50 e sigma 0,01) e a
/// rugosidade da fresa e do torno (individuais, limites 0,4 a 1,2).
fn unidade(dir: &std::path::Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let mut posto = |n: &str| {
        u.gravar_posto(&Posto {
            nome: n.into(),
            objeto: Some(n.into()),
            ..Posto::default()
        })
        .unwrap()
    };
    let torno = posto("Torno CNC");
    let fresa = posto("Fresa");
    for (p, car, carta, n) in [
        (&torno, "Diâmetro", "xbarr", 2),
        (&torno, "Rugosidade", "imr", 1),
        (&fresa, "Rugosidade", "imr", 1),
    ] {
        u.gravar(
            CONTROLE,
            "",
            &LinhaControle {
                posto: p.clone(),
                caracteristica: car.into(),
                carta: carta.into(),
                tamanho_amostra: n,
                reacao: "Parar a máquina".into(),
                ..LinhaControle::default()
            },
        )
        .unwrap();
    }
    for (car, objeto, limites) in [
        (
            "Diâmetro",
            "Torno CNC",
            Limits::Variables {
                kind: ChartKind::XbarR,
                n: 2,
                mean: 50.0,
                sigma: 0.01,
            },
        ),
        (
            "Rugosidade",
            "Torno CNC",
            Limits::Fixed {
                center: 0.8,
                lcl: 0.4,
                ucl: 1.2,
            },
        ),
        (
            "Rugosidade",
            "Fresa",
            Limits::Fixed {
                center: 0.8,
                lcl: 0.4,
                ucl: 1.2,
            },
        ),
    ] {
        let lc = LimitesCongelados {
            id: String::new(),
            caracteristica: car.into(),
            dados: String::new(),
            hash: String::new(),
            congelado_em: "2026-12-01".into(),
            limites,
            modelo: String::new(),
            objeto: objeto.into(),
        };
        // Um registro por característica e nó, como a tela CEP grava.
        u.gravar(LIMITES, &lc.chave(), &lc).unwrap();
    }
    app.sessao.mudou();
    app
}

const ARQUIVO: &str = "Data;Hora;Posto;Característica;Valor;Lote
10/12/2026;08:00;Torno CNC;Diâmetro;50,001;L-101
10/12/2026;08:00;Torno CNC;Diâmetro;49,998;L-101
10/12/2026;10:00;Torno CNC;Diâmetro;50,003 49,999;L-101
10/12/2026;12:00;Torno CNC;Diâmetro;50,09 50,08;L-102
10/12/2026;14:00;Torno CNC;Diâmetro;50,0;L-102
2026-12-10;08:30;Fresa;Rugosidade;0,7;
2026-12-10 09:30;;Fresa;Rugosidade;0,9;
10/12/2026;08:00;;Rugosidade;0,8;
10/12/2026;25:00;Fresa;Rugosidade;0,8;
10/12/2026;09:00;Prensa;Força;12;
10/12/2026;09:00;Torno CNC;Dureza;12;
10/12/2026;09:00;Torno CNC;Diâmetro;abc;
";

#[test]
fn le_a_data_e_a_hora() {
    assert_eq!(
        quando("10/12/2026", "8:05"),
        Ok("2026-12-10T08:05:00Z".into())
    );
    assert_eq!(
        quando("2026-12-10 08:05:30", ""),
        Ok("2026-12-10T08:05:30Z".into())
    );
    assert_eq!(
        quando("2026-12-10T08:05:30Z", ""),
        Ok("2026-12-10T08:05:30Z".into())
    );
    assert_eq!(quando("2026-12-10", ""), Ok("2026-12-10T00:00:00Z".into()));
    assert!(quando("2026-12-10", "8h").is_err());
    assert!(quando("2026-12-10", "08:61").is_err());
}

#[test]
fn importa_as_medicoes_e_passa_pelo_cep() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    let tab = ler_csv(ARQUIVO);
    let mapa = mapear(Cadastro::Medicoes, &tab.cabecalho);
    assert_eq!(mapa, [Some(2), Some(3), Some(0), Some(1), Some(4), Some(5)]);
    let lidas = interpretar(
        Cadastro::Medicoes,
        &tab,
        &mapa,
        &Existentes::da_unidade(&app.sessao),
        true,
    );
    let erros: Vec<(usize, String)> = lidas
        .iter()
        .filter_map(|l| l.resultado.clone().err().map(|e| (l.linha, e)))
        .collect();
    assert_eq!(
        erros,
        [
            (
                6,
                "lançamento de 10/12/2026 14:00:00 com valores: 1; o subgrupo da linha é de 2"
                    .to_string()
            ),
            (
                9,
                "\"Rugosidade\" está em mais de uma linha do plano: diga o posto".to_string()
            ),
            (
                10,
                "\"25:00\" não é uma hora (use HH:MM ou HH:MM:SS)".to_string()
            ),
            (11, "o posto \"Prensa\" não está cadastrado".to_string()),
            (
                12,
                "não há linha do plano de controle para \"Dureza\" (neste posto)".to_string()
            ),
            (13, "Valor inválido: abc".to_string()),
        ]
    );
    assert_eq!(
        Resumo::de(&lidas),
        Resumo {
            incluidos: 6,
            atualizados: 0,
            postos_criados: 0,
            com_erro: 6,
        }
    );

    importar::importar(&mut app.sessao, &lidas).unwrap();
    let ls: Vec<Lancamento> = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .estado()
        .lista(MEDICOES);
    // As duas linhas das 8 h viraram um lançamento só; a fresa tem dois.
    assert_eq!(ls.len(), 5);
    let oito = ls
        .iter()
        .find(|l| l.quando == "2026-12-10T08:00:00Z" && l.caracteristica == "Diâmetro")
        .unwrap();
    assert_eq!(
        (
            oito.valores.clone(),
            oito.lote.as_str(),
            oito.autor.as_str()
        ),
        (vec![50.001, 49.998], "L-101", "Ana")
    );
    let mut ordens: Vec<usize> = ls
        .iter()
        .filter(|l| l.caracteristica == "Diâmetro")
        .map(|l| l.ordem)
        .collect();
    ordens.sort();
    assert_eq!(ordens, [1, 2, 3]);

    // O CEP: o subgrupo das 12 h (50,09 e 50,08) passa do limite.
    let rs = importar::reavaliar(&app.sessao, &lidas);
    let d = rs.iter().find(|r| r.caracteristica == "Diâmetro").unwrap();
    assert_eq!(d.novos, 1..=3);
    assert_eq!(
        d.cartoes.iter().map(|c| c.subgrupo).collect::<Vec<_>>(),
        [3]
    );
    assert_eq!(d.lotes, ["L-101", "L-101", "L-102"]);
    assert_eq!(
        utsim_qualidade_app::coleta::texto_suspeitos(d, 3).as_deref(),
        Some("Lotes suspeitos: L-102 (subgrupos 3 a 3)")
    );
    let r = rs
        .iter()
        .find(|r| r.caracteristica == "Rugosidade")
        .unwrap();
    assert!(r.cartoes.is_empty());

    // O mesmo arquivo de novo: o que já foi lançado não entra.
    let lidas = interpretar(
        Cadastro::Medicoes,
        &tab,
        &mapa,
        &Existentes::da_unidade(&app.sessao),
        true,
    );
    assert_eq!(Resumo::de(&lidas).incluidos, 0);
    assert_eq!(
        lidas[0].resultado,
        Err("já lançado (em 10/12/2026 08:00:00)".into())
    );
}

#[test]
fn importar_pictures() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    app.tela = Tela::Importar;
    app.importar.cadastro = Cadastro::Medicoes;
    app.importar.arquivo = "D:/equipamento/medicoes_dia_10.csv".into();
    app.importar.carregar(ARQUIVO);
    let mut cap = Captura::new(Context::default(), vec2(1300.0, 900.0));
    let img = cap.imagem(3, |ui| app.draw(ui));

    // Depois de importar: o CEP das linhas que receberam medições.
    let lidas = app.importar.lidas(&app.sessao);
    let r = importar::importar(&mut app.sessao, &lidas).unwrap();
    app.importar.feito = Some(r);
    app.importar.tabela = None;
    app.importar.resultados = importar::reavaliar(&app.sessao, &lidas);
    assert_eq!(app.importar.resultados.len(), 2);
    let mut cap2 = Captura::new(Context::default(), vec2(1300.0, 500.0));
    let img2 = cap2.imagem(3, |ui| app.draw(ui));

    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_importar_medicoes.png"))
            .unwrap();
        img2.salvar_png(&d.join("qualidade_importar_medicoes_cep.png"))
            .unwrap();
    }
}
