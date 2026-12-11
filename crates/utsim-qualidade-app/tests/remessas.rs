//! A expedição e o recebimento: as peças expedidas a cada cliente e recebidas de cada
//! fornecedor dão o PPM de cliente e o de fornecedor, no período do painel, nas tabelas por
//! cliente e por fornecedor e no relatório. Com `UTSIM_CAPTURAS=<pasta>` a tela vai para
//! `qualidade_remessas.png`, o Início para `qualidade_remessas_painel.png` e o relatório do
//! painel para `qualidade_remessas_painel.pdf` (e `.html`).

use eframe::egui::{Context, vec2};
use utsim_posto_ui::util::{data_de_dias, hoje};
use utsim_qualidade_app::nc::{NaoConformidade, Origem, Periodo, dias_de_data};
use utsim_qualidade_app::painel::{self, EstadoPainel};
use utsim_qualidade_app::remessas::{
    self, EXPEDICAO, Expedicao, RECEBIMENTO, Recebimento, Remessa, Sentido,
};
use utsim_qualidade_app::{App, Tela};
use utsim_ui_tema::captura::Captura;

fn dia(d: i64) -> String {
    data_de_dias(dias_de_data(&hoje()).unwrap() + d)
}

fn apontar(app: &mut App, lado: Sentido, d: i64, quem: &str, lote: &str, pecas: u32) -> bool {
    app.remessas.lado = lado;
    app.remessas.nova = Remessa {
        data: dia(d),
        quem: quem.into(),
        lote: lote.into(),
        pecas,
        documento: if pecas > 10_000 {
            format!("NF {pecas}")
        } else {
            String::new()
        },
        ..Remessa::default()
    };
    app.remessas.gravar(&mut app.sessao)
}

/// A unidade com uma reclamação da Montadora Sul (40 peças), uma NC da Aços Lima (300
/// peças do lote L-77) e as remessas dos últimos dias.
fn com_remessas(dir: &std::path::Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    app.nc.nova = NaoConformidade {
        data: dia(-12),
        objeto: "Flange 80".into(),
        defeito: "Rebarba".into(),
        quantidade: 40,
        origem: Origem::Cliente,
        cliente: "Montadora Sul".into(),
        reclamacao: "R-1029".into(),
        ..NaoConformidade::default()
    };
    assert!(app.nc.registrar(&mut app.sessao));
    app.nc.nova = NaoConformidade {
        data: dia(-5),
        objeto: "Eixo 20".into(),
        defeito: "Dureza baixa".into(),
        quantidade: 300,
        origem: Origem::Fornecedor,
        fornecedor: "Aços Lima".into(),
        lote: "L-77".into(),
        custo: 450.0,
        ..NaoConformidade::default()
    };
    assert!(app.nc.registrar(&mut app.sessao));
    // O mesmo cliente digitado de outro jeito soma junto.
    assert!(apontar(
        &mut app,
        Sentido::Expedicao,
        -3,
        "Montadora Sul",
        "",
        20_000
    ));
    assert!(apontar(
        &mut app,
        Sentido::Expedicao,
        -1,
        " montadora sul",
        "",
        5_000
    ));
    assert!(apontar(
        &mut app,
        Sentido::Expedicao,
        -2,
        "Tratores Norte",
        "",
        3_000
    ));
    // Fora do período: não entra.
    assert!(apontar(
        &mut app,
        Sentido::Expedicao,
        -40,
        "Tratores Norte",
        "",
        9_000
    ));
    assert!(apontar(
        &mut app,
        Sentido::Recebimento,
        -6,
        "Aços Lima",
        "L-77",
        100_000
    ));
    assert!(apontar(
        &mut app,
        Sentido::Recebimento,
        -4,
        "Plásticos Ré",
        "P-3",
        2_000
    ));
    app.painel = EstadoPainel {
        periodo: Periodo::Intervalo,
        de: dia(-13),
        ate: dia(0),
    };
    app
}

#[test]
fn aponta_e_da_o_ppm_de_cliente_e_de_fornecedor() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_remessas(dir.path());

    // Sem cliente ou sem peças, não grava.
    assert!(!apontar(&mut app, Sentido::Expedicao, 0, "  ", "", 10));
    assert_eq!(app.sessao.mensagem, "Diga o cliente.");
    assert!(!apontar(
        &mut app,
        Sentido::Recebimento,
        0,
        "Aços Lima",
        "",
        0
    ));
    assert_eq!(app.sessao.mensagem, "Diga quantas peças.");

    // O formato: o documento e o lote ficam fora do arquivo quando vazios.
    let u = app.sessao.unidade.as_ref().unwrap();
    let e: Vec<Expedicao> = u.estado().lista(EXPEDICAO);
    assert_eq!(e.len(), 4);
    let r: Vec<Recebimento> = u.estado().lista(RECEBIMENTO);
    assert_eq!(r.len(), 2);
    let v = serde_json::to_value(e.iter().find(|x| x.pecas == 3_000).unwrap()).unwrap();
    assert!(v.get("documento").is_none(), "{v}");
    assert_eq!(v["cliente"], "Tratores Norte");
    let v = serde_json::to_value(r.iter().find(|x| x.pecas == 2_000).unwrap()).unwrap();
    assert_eq!(v["lote"], "P-3");

    // Por cliente, no período.
    let exp = remessas::da_unidade(&app.sessao, Sentido::Expedicao);
    assert_eq!(
        remessas::por_quem(&exp, &dia(-13), &dia(0)),
        [
            ("Montadora Sul".to_string(), 25_000),
            ("Tratores Norte".to_string(), 3_000)
        ]
    );

    // O painel: o PPM de cliente pelas expedidas (não mais pelas produzidas) e o de
    // fornecedor pelas recebidas.
    let c = painel::comparativo(&app.sessao, &app.painel, &hoje());
    assert_eq!((c.atual.expedidas, c.atual.recebidas), (28_000, 102_000));
    let l = c.linhas();
    assert_eq!(l.len(), 16);
    let cli = l.iter().find(|x| x.titulo == "PPM de cliente").unwrap();
    assert_eq!(cli.valor, "1.429");
    assert_eq!(cli.tela, Tela::Remessas);
    let forn = l.iter().find(|x| x.titulo == "PPM de fornecedor").unwrap();
    assert_eq!(forn.valor, "2.941");

    let (cab, linhas) = c.tabela_clientes();
    assert_eq!((cab[4].as_str(), cab[5].as_str()), ("Expedidas", "PPM"));
    assert_eq!(linhas[0][0], "Montadora Sul");
    assert_eq!(
        (linhas[0][4].as_str(), linhas[0][5].as_str()),
        ("25.000", "1.600")
    );
    // Quem só recebeu peças, sem reclamação, também entra.
    assert_eq!(linhas[1][0], "Tratores Norte");
    assert_eq!((linhas[1][1].as_str(), linhas[1][5].as_str()), ("0", "0"));
    let (cab, linhas) = c.tabela_fornecedores();
    assert_eq!(cab[5], "Recebidas");
    assert_eq!(
        (
            linhas[0][0].as_str(),
            linhas[0][5].as_str(),
            linhas[0][6].as_str()
        ),
        ("Aços Lima", "100.000", "3.000")
    );
    assert_eq!(linhas[1][0], "Plásticos Ré");

    // Sem expedição no período, o PPM de cliente volta a ser pelas produzidas.
    let mut sem = c.atual.clone();
    sem.expedidas = 0;
    assert_eq!(sem.ppm_cliente(), None);
    sem.producao.produzidas = 20_000;
    assert_eq!(sem.ppm_cliente(), Some(2000.0));

    // Editar e remover.
    let mut x = remessas::da_unidade(&app.sessao, Sentido::Recebimento)
        .into_iter()
        .find(|r| r.quem == "Plásticos Ré")
        .unwrap();
    x.pecas = 2_500;
    app.remessas.lado = Sentido::Recebimento;
    app.remessas.nova = x;
    assert!(app.remessas.gravar(&mut app.sessao));
    let rec = remessas::da_unidade(&app.sessao, Sentido::Recebimento);
    assert_eq!(rec.len(), 2);
    assert_eq!(remessas::total(&rec, "", ""), 102_500);
    app.remessas.nova = rec.into_iter().find(|r| r.quem == "Plásticos Ré").unwrap();
    app.remessas.remover(&mut app.sessao);
    assert_eq!(
        remessas::da_unidade(&app.sessao, Sentido::Recebimento).len(),
        1
    );
}

#[test]
fn remessas_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_remessas(dir.path());
    app.remessas.lado = Sentido::Expedicao;
    app.remessas.nova = Remessa::default();
    app.remessas.periodo = app.painel.clone();
    app.tela = Tela::Remessas;
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 640.0));
    let tela = cap.imagem(3, |ui| app.draw(ui));
    app.tela = Tela::Inicial;
    let mut cap = Captura::new(Context::default(), vec2(1440.0, 1260.0));
    let inicio = cap.imagem(3, |ui| app.draw(ui));
    assert!(painel::exportar(&mut app));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        tela.salvar_png(&d.join("qualidade_remessas.png")).unwrap();
        inicio
            .salvar_png(&d.join("qualidade_remessas_painel.png"))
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
                rel.join(format!("painel_qualidade.{ext}")),
                d.join(format!("qualidade_remessas_painel.{ext}")),
            )
            .unwrap();
        }
    }
}

/// A Aços Lima no período anterior (um lote sem NC) e o 8D aberto da NC dela.
fn com_historico(dir: &std::path::Path) -> App {
    let mut app = com_remessas(dir);
    assert!(apontar(
        &mut app,
        Sentido::Recebimento,
        -20,
        "Aços Lima",
        "L-70",
        50_000
    ));
    let u = app.sessao.unidade.as_mut().unwrap();
    let mut n = u
        .estado()
        .lista::<NaoConformidade>(utsim_qualidade_app::nc::COLECAO)
        .into_iter()
        .find(|n| n.fornecedor == "Aços Lima")
        .unwrap();
    let mut d = utsim_qualidade_app::nc::oito_d_da_nc(&n, &[]);
    d.titulo = "Dureza baixa no eixo 20".into();
    u.gravar(utsim_qualidade_core::oito_d::COLECAO, &d.id, &d)
        .unwrap();
    n.oito_d = Some(d.id.clone());
    u.gravar(utsim_qualidade_app::nc::COLECAO, &n.id.clone(), &n)
        .unwrap();
    app.sessao.mudou();
    app
}

#[test]
fn a_ficha_do_fornecedor() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_historico(dir.path());
    let p = app.painel.clone();
    let f = remessas::ficha(&app.sessao, "aços lima", &p, &hoje());
    assert_eq!(f.nome, "Aços Lima");
    assert_eq!((f.recebidas(), f.pecas_com_nc()), (100_000, 300));
    assert_eq!(f.ppm(), Some(3000.0));
    // O anterior: 50.000 recebidas sem NC.
    assert_eq!(f.ppm_anterior(), Some(0.0));
    assert_eq!(f.lotes_com_nc(), ["L-77"]);
    assert_eq!(f.oito_d.len(), 1);
    assert!((f.custo() - 450.0).abs() < 1e-9);

    let doc = remessas::documento_ficha(&f, "Fábrica", "04/12/2026");
    let t = doc.tables();
    assert_eq!(t.len(), 2);
    assert_eq!(t[0].0, "NC do período");
    assert_eq!(t[0].2[0][6], "Dureza baixa no eixo 20 (aberto)");
    assert_eq!(t[1].0, "Lotes recebidos");
    assert_eq!(t[1].2[0][1], "L-77");
    assert_eq!(t[1].2[0][4], "sim");
    let texto = doc.plain_text();
    assert!(texto.contains("O PPM subiu de 0 para 3.000"), "{texto}");

    // Gravada nos relatórios da unidade.
    assert_eq!(
        remessas::arquivo_da_ficha(" Aços Lima S/A "),
        "ficha_fornecedor_aços_lima_s_a"
    );
    assert!(remessas::exportar_ficha(&mut app.sessao, "Aços Lima", &p));
    let rel = app
        .sessao
        .unidade
        .as_ref()
        .unwrap()
        .raiz()
        .join("relatorios");
    let h = std::fs::read_to_string(rel.join("ficha_fornecedor_aços_lima.html")).unwrap();
    assert!(h.contains("Ficha do fornecedor: Aços Lima"));
    assert!(rel.join("ficha_fornecedor_aços_lima.pdf").is_file());

    // Sem recebimento: o PPM sem base.
    let f = remessas::ficha(&app.sessao, "Ninguém", &p, &hoje());
    assert_eq!((f.recebidas(), f.ppm()), (0, None));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        for ext in ["pdf", "html"] {
            std::fs::copy(
                rel.join(format!("ficha_fornecedor_aços_lima.{ext}")),
                d.join(format!("qualidade_ficha_fornecedor.{ext}")),
            )
            .unwrap();
        }
        app.remessas.lado = Sentido::Recebimento;
        app.remessas.nova = Remessa::default();
        app.remessas.periodo = app.painel.clone();
        app.tela = Tela::Remessas;
        let mut cap = Captura::new(Context::default(), vec2(1440.0, 600.0));
        cap.imagem(3, |ui| app.draw(ui))
            .salvar_png(&d.join("qualidade_ficha_recebimento.png"))
            .unwrap();
    }
}
