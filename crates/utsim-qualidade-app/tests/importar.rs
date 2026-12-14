//! Importar planilhas: o CSV com `;`, `,` ou tabulação, aspas e o código do Windows; as
//! colunas ligadas aos campos pelo nome; a prévia com nova, atualização ou erro em cada
//! linha; e a gravação só do que passou, com os postos novos criados. Com
//! `UTSIM_CAPTURAS=<pasta>` a tela vai para `qualidade_importar.png`.

use eframe::egui::{Context, vec2};
use utsim_posto::Posto;
use utsim_qualidade_app::importar::{
    self, Cadastro, Existentes, Registro, Resumo, data, interpretar, ler_csv, mapear, normalizar,
    numero, texto_de,
};
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::instrumentos::{COLECAO as INSTRUMENTOS, Instrumento};
use utsim_qualidade_core::planos::{CONTROLE, INSPECAO, LinhaControle, LinhaInspecao};
use utsim_ui_tema::captura::Captura;

const PLANO: &str =
    "\u{feff}Posto;Característica;LIE;LSE;Método;Frequência;Intervalo (h);Amostra;Carta;Reação\r
Torno CNC;Diâmetro;49,9;50,1;micrômetro;a cada 2 h;2;5;Xbar-R;\"Parar; separar desde a última\"\r
Fresa;Planeza;;0,05;relógio;por turno;8;1;I-MR;Separar\r
Torno CNC;Rugosidade;1,6;0,8;;;;;;\r
Torno CNC;;1;2;;;;;;\r
\r
torno cnc;DIÂMETRO;1;2;;;;;;\r
Torno CNC;Força;;;;;;0;;\r
Torno CNC;Dureza;;;;;;;xyz;\r
Torno CNC;Batimento;abc;;;;;;;\r
";

fn unidade(dir: &std::path::Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    app.sessao
        .unidade
        .as_mut()
        .unwrap()
        .gravar_posto(&Posto {
            nome: "Torno CNC".into(),
            ..Posto::default()
        })
        .unwrap();
    app.sessao.mudou();
    app
}

#[test]
fn le_o_csv_de_qualquer_jeito() {
    let t = ler_csv("a;b;c\n1;\"x;y\";\"diz \"\"oi\"\"\nduas\"\n\n2;;\n");
    assert_eq!(t.separador, ';');
    assert_eq!(t.cabecalho, ["a", "b", "c"]);
    assert_eq!(
        t.linhas,
        [
            (2, vec!["1".into(), "x;y".into(), "diz \"oi\"\nduas".into()]),
            (5, vec!["2".to_string(), String::new(), String::new()]),
        ]
    );
    assert_eq!(ler_csv("a,b\n1,2").separador, ',');
    assert_eq!(ler_csv("a\tb\n1\t2").linhas[0].1, ["1", "2"]);
    assert_eq!(ler_csv("só uma coluna\nx").cabecalho, ["só uma coluna"]);
    assert_eq!(texto_de(b"Pe\xe7a;Di\xe2metro"), "Peça;Diâmetro");
    assert_eq!(texto_de("\u{feff}Peça".as_bytes()), "Peça");
    assert_eq!(normalizar(" Característica (mm) "), "caracteristicamm");
    assert_eq!(numero("49,9"), Ok(Some(49.9)));
    assert_eq!(numero(" "), Ok(None));
    assert!(numero("1,2,3").is_err());
    assert_eq!(data("5/3/2026"), Ok("2026-03-05".into()));
    assert_eq!(data("2026-03-05T10:00"), Ok("2026-03-05".into()));
    assert!(data("31/02/2026").is_err());
    let m = mapear(
        Cadastro::PlanoControle,
        &[
            "Reação".into(),
            "posto".into(),
            "CARACTERÍSTICA".into(),
            "x".into(),
        ],
    );
    assert_eq!(&m[..3], &[Some(1), Some(2), None]);
    assert_eq!(m.last(), Some(&Some(0)));
}

#[test]
fn importa_o_plano_de_controle() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    let tab = ler_csv(&texto_de(PLANO.as_bytes()));
    let mapa = mapear(Cadastro::PlanoControle, &tab.cabecalho);
    // O arquivo não tem o alvo nem a unidade.
    assert_eq!(
        mapa,
        [
            Some(0),
            Some(1),
            Some(2),
            Some(3),
            None,
            None,
            Some(4),
            Some(5),
            Some(6),
            Some(7),
            Some(8),
            Some(9)
        ]
    );
    let ex = Existentes::da_unidade(&app.sessao);
    let lidas = interpretar(Cadastro::PlanoControle, &tab, &mapa, &ex, true);
    let erros: Vec<(usize, String)> = lidas
        .iter()
        .filter_map(|l| l.resultado.clone().err().map(|e| (l.linha, e)))
        .collect();
    assert_eq!(
        erros,
        [
            (4, "o LIE é maior que o LSE".to_string()),
            (5, "falta Característica".to_string()),
            (7, "repete a linha 2".to_string()),
            (8, "amostra de 0 fora de 1 a 1000".to_string()),
            (
                9,
                "a carta \"xyz\" não é conhecida (imr, xbarr, xbars, p, np, c, u)".to_string()
            ),
            (10, "\"abc\" não é um número".to_string()),
        ]
    );
    assert_eq!(
        Resumo::de(&lidas),
        Resumo {
            incluidos: 2,
            atualizados: 0,
            postos_criados: 1,
            com_erro: 6,
        }
    );
    assert_eq!(lidas[1].posto_novo.as_deref(), Some("Fresa"));
    // Sem criar postos, a fresa é erro.
    let sem = interpretar(Cadastro::PlanoControle, &tab, &mapa, &ex, false);
    assert_eq!(
        sem[1].resultado,
        Err("o posto \"Fresa\" não está cadastrado".into())
    );

    let r = importar::importar(&mut app.sessao, &lidas).unwrap();
    assert_eq!((r.incluidos, r.postos_criados), (2, 1));
    let u = app.sessao.unidade.as_ref().unwrap();
    let postos = u.postos();
    assert_eq!(postos.len(), 2);
    let fresa = postos
        .iter()
        .find(|p| p.nome == "Fresa")
        .unwrap()
        .id
        .clone();
    let ls: Vec<LinhaControle> = u.estado().lista(CONTROLE);
    let d = ls.iter().find(|l| l.caracteristica == "Diâmetro").unwrap();
    assert_eq!(
        (d.lie, d.lse, d.intervalo_horas),
        (Some(49.9), Some(50.1), Some(2.0))
    );
    assert_eq!((d.carta.as_str(), d.tamanho_amostra), ("xbarr", 5));
    assert_eq!(d.reacao, "Parar; separar desde a última");
    let p = ls.iter().find(|l| l.caracteristica == "Planeza").unwrap();
    assert_eq!(
        (p.posto.as_str(), p.carta.as_str()),
        (fresa.as_str(), "imr")
    );

    // Um arquivo com menos colunas atualiza só o que traz.
    let tab = ler_csv("posto;característica;lse\nTorno CNC;diâmetro;50,2\n");
    let mapa = mapear(Cadastro::PlanoControle, &tab.cabecalho);
    let lidas = interpretar(
        Cadastro::PlanoControle,
        &tab,
        &mapa,
        &Existentes::da_unidade(&app.sessao),
        true,
    );
    assert!(lidas[0].atualiza);
    importar::importar(&mut app.sessao, &lidas).unwrap();
    let ls: Vec<LinhaControle> = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .estado()
        .lista(CONTROLE);
    assert_eq!(ls.len(), 2);
    let d = ls.iter().find(|l| l.id == d.id).unwrap();
    assert_eq!((d.lse, d.metodo.as_str()), (Some(50.2), "micrômetro"));
    assert_eq!(d.caracteristica, "diâmetro");
}

#[test]
fn importa_inspecao_instrumentos_e_postos() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    let roda = |app: &mut App, c: Cadastro, csv: &str| {
        let tab = ler_csv(csv);
        let mapa = mapear(c, &tab.cabecalho);
        let lidas = interpretar(c, &tab, &mapa, &Existentes::da_unidade(&app.sessao), true);
        importar::importar(&mut app.sessao, &lidas).unwrap()
    };
    let r = roda(
        &mut app,
        Cadastro::Postos,
        "Nome,Área,Descrição\nTorno CNC,Usinagem,Torno do eixo\nPrensa,Estampagem,\n",
    );
    assert_eq!((r.incluidos, r.atualizados), (1, 1));
    let u = app.sessao.unidade.as_ref().unwrap();
    let torno = u
        .postos()
        .into_iter()
        .find(|p| p.nome == "Torno CNC")
        .unwrap();
    assert_eq!(torno.area, "Usinagem");

    let r = roda(
        &mut app,
        Cadastro::PlanoInspecao,
        "Posto\tO que\tComo\tQuando\tQuem\tLote\nPrensa\tRebarba\tvisual\tcada lote\toperador\t500\n",
    );
    assert_eq!(r.incluidos, 1);
    let i: Vec<LinhaInspecao> = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .estado()
        .lista(INSPECAO);
    assert_eq!((i[0].o_que.as_str(), i[0].lote), ("Rebarba", Some(500)));

    let r = roda(
        &mut app,
        Cadastro::Instrumentos,
        "Código;Descrição;Posto;Última calibração;Intervalo;MSA\nMIC-01;Micrômetro 0-25;Torno CNC;05/03/2026;180;365\nPAQ-02;Paquímetro;;2026-11-30;;\nX;;;ontem;;\n",
    );
    assert_eq!((r.incluidos, r.com_erro), (2, 1));
    let v: Vec<Instrumento> = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .estado()
        .lista(INSTRUMENTOS);
    let m = v.iter().find(|x| x.codigo == "MIC-01").unwrap();
    assert_eq!(
        (
            m.posto.as_str(),
            m.calibrado_em.as_str(),
            m.intervalo_calibracao
        ),
        (torno.id.as_str(), "2026-03-05", 180)
    );
    let p = v.iter().find(|x| x.codigo == "PAQ-02").unwrap();
    assert_eq!((p.intervalo_calibracao, p.posto.as_str()), (365, ""));
    assert!(matches!(
        interpretar(
            Cadastro::Instrumentos,
            &ler_csv("código\nmic-01\n"),
            &[Some(0), None, None, None, None, None],
            &Existentes::da_unidade(&app.sessao),
            true
        )[0],
        importar::Lida {
            atualiza: true,
            resultado: Ok(Registro::Instrumento(_)),
            ..
        }
    ));
}

#[test]
fn importar_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    app.tela = Tela::Importar;
    app.importar.arquivo = "D:/planilhas/plano_de_controle.csv".into();
    app.importar.carregar(&texto_de(PLANO.as_bytes()));
    let mut cap = Captura::new(Context::default(), vec2(1300.0, 1000.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_importar.png")).unwrap();
    }
}
