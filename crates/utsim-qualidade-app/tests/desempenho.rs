//! Desempenho com dados grandes: uma unidade com 5 anos de lançamentos (50 mil), 5 mil NC,
//! 300 postos e 20 mil remessas, e o tempo do primeiro quadro e dos seguintes de cada tela.
//! Roda com `cargo test --release --test desempenho -- --ignored --nocapture`; a tabela vai
//! para a saída.

use std::time::Instant;

use eframe::egui::{Context, Ui, vec2};
use utsim_posto::Posto;
use utsim_qualidade_app::cep::{LIMITES, LimitesCongelados};
use utsim_qualidade_app::coleta::{Lancamento, MEDICOES};
use utsim_qualidade_app::remessas::{EXPEDICAO, Expedicao, RECEBIMENTO, Recebimento};
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::nc::{COLECAO as NC, NaoConformidade};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_quality::Limits;
use utsim_quality::charts::ChartKind;
use utsim_ui_tema::captura::Captura;

pub const POSTOS: usize = 300;
pub const LANCAMENTOS: usize = 50_000;
pub const NCS: usize = 5_000;
pub const REMESSAS: usize = 20_000;
const DIAS: usize = 5 * 365;
/// O último dia dos dados: 2026-12-14.
const FIM: i64 = 20_801;

fn data(dia: usize) -> String {
    utsim_posto_ui::util::data_de_dias(FIM - (DIAS - dia) as i64)
}

/// Um número pseudoaleatório de 0 a 1, fixo para `k`.
fn ruido(k: usize) -> f64 {
    let x = (k as u64)
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    ((x >> 33) % 10_000) as f64 / 10_000.0
}

/// Monta a unidade grande em `dir` (com a gravação adiada, sem arquivos).
pub fn unidade(dir: &std::path::Path, escala: usize) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.join("unidade"), "Fábrica grande", "Ana")
    );
    let u = app.sessao.unidade.as_mut().unwrap();
    u.adiar_gravacao(true).unwrap();
    let n = |x: usize| (x / escala).max(1);
    let mut linhas = Vec::new();
    for p in 0..n(POSTOS) {
        let nome = format!("Posto {:03}", p + 1);
        let id = u
            .gravar_posto(&Posto {
                nome: nome.clone(),
                area: format!("Área {}", p % 12 + 1),
                objeto: Some(nome.clone()),
                ..Posto::default()
            })
            .unwrap();
        let linha = u
            .gravar(
                CONTROLE,
                "",
                &LinhaControle {
                    posto: id.clone(),
                    caracteristica: "Diâmetro".into(),
                    carta: "xbarr".into(),
                    tamanho_amostra: 5,
                    lie: Some(49.9),
                    lse: Some(50.1),
                    intervalo_horas: Some(2.0),
                    reacao: "Parar a máquina".into(),
                    ..LinhaControle::default()
                },
            )
            .unwrap();
        let lc = LimitesCongelados {
            id: String::new(),
            caracteristica: "Diâmetro".into(),
            dados: String::new(),
            hash: String::new(),
            congelado_em: data(0),
            limites: Limits::Variables {
                kind: ChartKind::XbarR,
                n: 5,
                mean: 50.0,
                sigma: 0.01,
            },
            modelo: String::new(),
            objeto: nome,
        };
        u.gravar(LIMITES, &lc.chave(), &lc).unwrap();
        linhas.push((id, linha));
    }
    for k in 0..n(LANCAMENTOS) {
        let (_, linha) = &linhas[k % linhas.len()];
        let dia = k * DIAS / n(LANCAMENTOS);
        u.gravar(
            MEDICOES,
            "",
            &Lancamento {
                linha: linha.clone(),
                caracteristica: "Diâmetro".into(),
                objeto: String::new(),
                quando: format!("{}T{:02}:00:00Z", data(dia), 6 + k % 12),
                ordem: k / linhas.len() + 1,
                autor: "Ana".into(),
                valores: (0..5)
                    .map(|j| 50.0 + (ruido(k * 5 + j) - 0.5) * 0.05)
                    .collect(),
                lote: format!("L-{}", k / 20),
                ..Lancamento::default()
            },
        )
        .unwrap();
    }
    let defeitos = [
        "Rebarba",
        "Risco",
        "Trinca",
        "Medida fora",
        "Batida",
        "Oxidação",
        "Falta furo",
        "Rosca ruim",
        "Mancha",
        "Empeno",
        "Porosidade",
        "Solda fria",
    ];
    for k in 0..n(NCS) {
        let (posto, _) = &linhas[(k * 7) % linhas.len()];
        u.gravar(
            NC,
            "",
            &NaoConformidade {
                data: data(k * DIAS / n(NCS)),
                posto: posto.clone(),
                caracteristica: "Diâmetro".into(),
                defeito: defeitos[k % defeitos.len()].into(),
                quantidade: 1 + (k % 9) as u32,
                custo: 10.0 + (k % 50) as f64,
                encerrada: k + 200 < n(NCS),
                cliente: if k % 10 == 0 {
                    format!("Cliente {}", k % 20)
                } else {
                    String::new()
                },
                ..NaoConformidade::default()
            },
        )
        .unwrap();
    }
    for k in 0..n(REMESSAS) / 2 {
        let dia = data(k * DIAS / (n(REMESSAS) / 2).max(1));
        u.gravar(
            EXPEDICAO,
            "",
            &Expedicao {
                id: String::new(),
                data: dia.clone(),
                cliente: format!("Cliente {}", k % 20),
                pecas: 100 + (k % 400) as u32,
                documento: format!("NF {k}"),
            },
        )
        .unwrap();
        u.gravar(
            RECEBIMENTO,
            "",
            &Recebimento {
                id: String::new(),
                data: dia,
                fornecedor: format!("Fornecedor {}", k % 30),
                lote: format!("R-{k}"),
                pecas: 500 + (k % 1000) as u32,
                documento: String::new(),
            },
        )
        .unwrap();
    }
    app.sessao.mudou();
    app
}

pub const TELAS: [Tela; 21] = [
    Tela::Inicial,
    Tela::Postos,
    Tela::Modelo,
    Tela::Ferramentas,
    Tela::Simulacao,
    Tela::Custos,
    Tela::Planos,
    Tela::OitoD,
    Tela::Cep,
    Tela::Nc,
    Tela::Acoes,
    Tela::Instrumentos,
    Tela::Pfmea,
    Tela::Producao,
    Tela::Remessas,
    Tela::Lote,
    Tela::Auditorias,
    Tela::Revisoes,
    Tela::Qualificacoes,
    Tela::Controles,
    Tela::Importar,
];

/// O tempo (ms) do primeiro quadro de cada tela e a mediana dos cinco seguintes.
pub fn medir(app: &mut App) -> Vec<(Tela, f64, f64)> {
    let mut cap = Captura::new(Context::default(), vec2(1300.0, 900.0));
    // O aquecimento numa tela que não lê a unidade: o painel abre a frio.
    app.tela = Tela::Importar;
    cap.quadro(Vec::new(), &mut |ui: &mut Ui| app.draw(ui));
    let mut out = Vec::new();
    for t in TELAS {
        app.tela = t;
        let ms = |cap: &mut Captura, app: &mut App| {
            let t0 = Instant::now();
            cap.quadro(Vec::new(), &mut |ui: &mut Ui| app.draw(ui));
            t0.elapsed().as_secs_f64() * 1000.0
        };
        let primeiro = ms(&mut cap, app);
        let mut v: Vec<f64> = (0..5).map(|_| ms(&mut cap, app)).collect();
        v.sort_by(f64::total_cmp);
        out.push((t, primeiro, v[2]));
    }
    out
}

#[test]
#[ignore = "longo: rode com --release --ignored"]
fn desempenho_com_dados_grandes() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let mut app = unidade(dir.path(), 1);
    eprintln!("unidade montada em {:.1} s", t0.elapsed().as_secs_f64());
    let r = medir(&mut app);
    eprintln!("{:<14} {:>10} {:>10}", "tela", "1º (ms)", "depois");
    for (t, a, b) in &r {
        eprintln!("{:<14} {:>10.1} {:>10.1}", format!("{t:?}"), a, b);
    }
    // Depois de gravar uma NC: o primeiro quadro do painel e da tela de NC.
    let mut cap = Captura::new(Context::default(), vec2(1300.0, 900.0));
    cap.quadro(Vec::new(), &mut |ui: &mut Ui| app.draw(ui));
    for t in [Tela::Inicial, Tela::Nc, Tela::Controles] {
        let u = app.sessao.unidade.as_mut().unwrap();
        u.gravar(
            NC,
            "",
            &NaoConformidade {
                data: data(DIAS - 1),
                defeito: "Risco".into(),
                quantidade: 1,
                ..NaoConformidade::default()
            },
        )
        .unwrap();
        app.sessao.mudou();
        app.tela = t;
        let t0 = Instant::now();
        cap.quadro(Vec::new(), &mut |ui: &mut Ui| app.draw(ui));
        eprintln!(
            "{:<14} {:>10.1}  (depois de gravar uma NC)",
            format!("{t:?}"),
            t0.elapsed().as_secs_f64() * 1000.0
        );
    }
}

#[test]
#[ignore = "longo: rode com --release --ignored"]
fn partes() {
    use utsim_qualidade_app::*;
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path(), 1);
    painel::indicadores(&app);
    painel::comparativo(&app.sessao, &app.painel, "2026-12-14");
    // Depois de gravar uma NC: o que o painel refaz.
    app.sessao
        .unidade
        .as_mut()
        .unwrap()
        .gravar(
            NC,
            "",
            &NaoConformidade {
                data: "2026-12-14".into(),
                defeito: "Risco".into(),
                ..NaoConformidade::default()
            },
        )
        .unwrap();
    let s = &app.sessao;
    let hoje = "2026-12-14";
    let t = |nome: &str, f: &mut dyn FnMut()| {
        let t0 = Instant::now();
        f();
        eprintln!("{nome:<28} {:>9.1} ms", t0.elapsed().as_secs_f64() * 1000.0);
    };
    t("indicadores (frio)", &mut || {
        painel::indicadores(&app);
    });
    t("indicadores", &mut || {
        painel::indicadores(&app);
    });
    t("comparativo", &mut || {
        painel::comparativo(s, &app.painel, hoje);
    });
    t("numeros mes", &mut || {
        painel::numeros(s, "2026-12-01", "2026-12-14");
    });
    t("nc::lista", &mut || {
        nc::lista(s);
    });
    t("coleta lista medicoes", &mut || {
        let _: Vec<coleta::Lancamento> =
            s.unidade.as_ref().unwrap().estado().lista(coleta::MEDICOES);
    });
    t("sinais_no_periodo", &mut || {
        eficacia::sinais_no_periodo(s, "2026-12-01", "2026-12-14");
    });
    t("capacidade_no_periodo", &mut || {
        eficacia::capacidade_no_periodo(s, "2026-12-01", "2026-12-14");
    });
    t("capacidade_no_periodo 2", &mut || {
        eficacia::capacidade_no_periodo(s, "2026-12-01", "2026-12-14");
    });
    t("capacidade tudo", &mut || {
        eficacia::capacidade_no_periodo(s, "", "");
    });
    t("controles 2", &mut || {
        controles::da_unidade(s, "2026-12-14T12:00:00Z");
    });
    t("lista_mestra 2", &mut || {
        revisoes::lista_mestra(s);
    });
    t("capacidade_ao_longo", &mut || {
        eficacia::capacidade_ao_longo(
            s,
            "2026-12-01",
            "2026-12-14",
            eficacia::Passo::para("2026-12-01", "2026-12-14"),
        );
    });
    t("controles::da_unidade", &mut || {
        controles::da_unidade(s, "2026-12-14T12:00:00Z");
    });
    t("revisoes::lista_mestra", &mut || {
        revisoes::lista_mestra(s);
    });
    t("remessas expedicao", &mut || {
        remessas::da_unidade(s, remessas::Sentido::Expedicao);
    });
}

#[test]
#[ignore = "longo: rode com --release --ignored"]
fn capacidade_sozinha() {
    use utsim_quality::capability::{Options, Spec, capability};
    let g: Vec<Vec<f64>> = (0..2)
        .map(|i| (0..5).map(|j| 50.0 + ruido(i * 5 + j) * 0.05).collect())
        .collect();
    let sp = Spec {
        lsl: Some(49.9),
        usl: Some(50.1),
        target: None,
    };
    let t0 = Instant::now();
    for _ in 0..300 {
        capability(&g, &sp, &Options::default()).unwrap();
    }
    eprintln!(
        "300 capacidades: {:.1} ms",
        t0.elapsed().as_secs_f64() * 1000.0
    );
    let t0 = Instant::now();
    for _ in 0..300 {
        utsim_quality::normality::anderson_darling(&g.concat());
    }
    eprintln!(
        "300 anderson-darling: {:.1} ms",
        t0.elapsed().as_secs_f64() * 1000.0
    );
}

/// O Cpk e o Ppk rápidos do painel são os mesmos do estudo de capacidade completo.
#[test]
fn indices_iguais_ao_estudo() {
    use utsim_qualidade_app::eficacia::indices;
    use utsim_quality::capability::{Options, Spec, capability};
    let specs = [
        (Some(49.9), Some(50.1)),
        (None, Some(50.03)),
        (Some(49.98), None),
        (Some(50.1), Some(49.9)),
        (None, None),
    ];
    let dados: Vec<Vec<Vec<f64>>> = vec![
        // Subgrupos de 5, de 2, individuais, de tamanhos diferentes, sem variação, um só.
        (0..20)
            .map(|i| {
                (0..5)
                    .map(|j| 50.0 + (ruido(i * 5 + j) - 0.5) * 0.05)
                    .collect()
            })
            .collect(),
        (0..2)
            .map(|i| (0..2).map(|j| 50.0 + ruido(i * 2 + j) * 0.01).collect())
            .collect(),
        (0..30).map(|i| vec![50.0 + ruido(i) * 0.02]).collect(),
        vec![vec![50.0, 50.01, 49.99], vec![50.02, 50.0]],
        vec![vec![50.0; 5]; 4],
        vec![vec![50.0]],
    ];
    for (lsl, usl) in specs {
        let sp = Spec {
            lsl,
            usl,
            target: None,
        };
        for g in &dados {
            let esperado = capability(g, &sp, &Options::default())
                .ok()
                .map(|c| (c.cpk.value, c.ppk.value));
            assert_eq!(indices(g, &sp), esperado, "{lsl:?} {usl:?} {g:?}");
        }
    }
}

/// O que fica guardado entre os quadros segue as gravações: uma NC nova, um lançamento
/// novo, um posto renomeado e o desfazer aparecem na hora.
#[test]
fn o_guardado_segue_as_gravacoes() {
    use utsim_qualidade_app::{coleta, comum, nc, painel, revisoes};
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path(), 500);
    let ncs = nc::lista(&app.sessao).len();
    let abertas = |app: &App| painel::indicadores(app)[0].valor.clone();
    let antes = abertas(&app);
    let linha = utsim_qualidade_app::cep::TelaCep::linhas(&app.sessao)[0]
        .id
        .clone();
    let lancs = coleta::lancamentos(&app.sessao, &linha).len();
    let mestra = revisoes::lista_mestra(&app.sessao);
    let mut cap = Captura::new(Context::default(), vec2(1300.0, 900.0));
    for t in TELAS {
        app.tela = t;
        cap.quadro(Vec::new(), &mut |ui: &mut Ui| app.draw(ui));
    }
    // Uma NC aberta nova, sem `mudou()`: a marca da unidade basta.
    let u = app.sessao.unidade.as_mut().unwrap();
    u.gravar(
        NC,
        "",
        &NaoConformidade {
            data: data(DIAS - 1),
            defeito: "Risco".into(),
            quantidade: 1,
            ..NaoConformidade::default()
        },
    )
    .unwrap();
    assert_eq!(nc::lista(&app.sessao).len(), ncs + 1);
    assert_eq!(
        abertas(&app).parse::<usize>().unwrap(),
        antes.parse::<usize>().unwrap() + 1
    );
    // Um lançamento novo na linha.
    let u = app.sessao.unidade.as_mut().unwrap();
    u.gravar(
        MEDICOES,
        "",
        &Lancamento {
            linha: linha.clone(),
            caracteristica: "Diâmetro".into(),
            quando: "2026-12-14T23:00:00Z".into(),
            ordem: 999,
            valores: vec![50.0; 5],
            ..Lancamento::default()
        },
    )
    .unwrap();
    let agora = coleta::lancamentos(&app.sessao, &linha);
    assert_eq!(agora.len(), lancs + 1);
    assert_eq!(agora.last().unwrap().ordem, 999);
    // Desfazer tira o lançamento de novo.
    app.sessao.unidade.as_mut().unwrap().desfazer().unwrap();
    assert_eq!(coleta::lancamentos(&app.sessao, &linha).len(), lancs);
    // Renomear um posto muda a lista dos postos.
    let mut p = comum::postos(&app.sessao)[0].clone();
    p.nome = "Aaa primeiro".into();
    app.sessao
        .unidade
        .as_mut()
        .unwrap()
        .gravar_posto(&p)
        .unwrap();
    assert_eq!(comum::postos(&app.sessao)[0].nome, "Aaa primeiro");
    assert_eq!(revisoes::lista_mestra(&app.sessao), mestra);
    // Outra unidade na mesma sessão não vê o guardado da primeira.
    let dir2 = tempfile::tempdir().unwrap();
    assert!(app.sessao.criar(&dir2.path().join("outra"), "Outra", "Bia"));
    assert!(nc::lista(&app.sessao).is_empty());
    assert!(comum::postos(&app.sessao).is_empty());
}

/// A tela de NC com 500 NC: as 100 primeiras e o "Mostrar mais". Com
/// `UTSIM_CAPTURAS=<pasta>` vai para `qualidade_nc_muitas.png`.
#[test]
fn nc_muitas_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path(), 10);
    app.tela = Tela::Nc;
    let mut cap = Captura::new(Context::default(), vec2(1300.0, 900.0));
    let img = cap.imagem(3, |ui: &mut Ui| app.draw(ui));
    assert_eq!(app.nc.mostrar, utsim_qualidade_app::comum::LINHAS);
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_nc_muitas.png")).unwrap();
    }
}
