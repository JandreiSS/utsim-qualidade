//! As melhorias da revisão: o quadro do CEP, o "Comece por aqui", os botões que levam à tela,
//! os lotes recentes, o custo registrado e os números escritos na língua.

mod exemplo;

use eframe::egui::{Context, Id, vec2};
use utsim_idiomas::{Idioma, definir_nesta_thread};
use utsim_qualidade_app::App;
use utsim_qualidade_app::app::Tela;
use utsim_qualidade_app::painel::dinheiro;
use utsim_qualidade_app::texto::{fx, vx};
use utsim_qualidade_app::{cep_quadro, coleta, comeco, comum, custos, rastreio};
use utsim_ui_tema::captura::Captura;

#[test]
fn unidade_cheia() {
    definir_nesta_thread(Some(Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = exemplo::cheia(&dir.path().join("cfg.json"), &dir.path().join("u"));

    // O quadro: quem está fora agora vem primeiro, com os 30 últimos subgrupos.
    let v = cep_quadro::resumos(&app.sessao);
    assert_eq!(v.len(), 6);
    assert_eq!(v[0].caracteristica, "Largura do rasgo");
    assert!(v[0].fora_agora() && !v[1].fora_agora());
    assert!(v.iter().all(|r| r.pontos.len() <= cep_quadro::ULTIMOS));
    // Abrir a carta do quadro preenche a característica, a linha e a carta.
    let l = utsim_qualidade_app::cep::TelaCep::linhas(&app.sessao)
        .into_iter()
        .find(|l| l.id == v[0].linha)
        .unwrap();
    let r = coleta::da_linha(&app.sessao, &l).unwrap();
    app.cep.mostrar_coleta(r);
    assert_eq!(app.cep.caracteristica, "Largura do rasgo");
    assert!(!app.cep.cartoes.is_empty());
    app.tela = Tela::Cep;
    let mut cap = Captura::new(Context::default(), vec2(1366.0, 1000.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_REVISAO").map(std::path::PathBuf::from) {
        img.salvar_png(&d.join("cheia_cep_carta_aberta.png"))
            .unwrap();
    }

    // Em uso, a unidade não mostra os primeiros passos.
    assert!(!comeco::no_comeco(
        &app.sessao,
        &comeco::passos(&app.sessao)
    ));

    // Os lotes do mais recente ao mais antigo, com as NC abertas.
    let lotes = rastreio::lotes_recentes(&app.sessao);
    assert_eq!(lotes.len(), 12);
    assert!(lotes.windows(2).all(|p| p[0].data >= p[1].data));
    assert!(lotes.iter().any(|l| l.nc_abertas > 0));

    // O custo registrado soma os lançamentos e as NC, sem modelo.
    let custo = custos::registrado(&custos::TelaCustos::com_nc(&app.sessao));
    let total: f64 = custo.iter().map(|(_, x)| x).sum();
    assert_eq!(custo.len(), 4);
    assert!((total - 17870.0).abs() < 1e-6, "{total}");
    definir_nesta_thread(None);
}

#[test]
fn unidade_nova_diz_por_onde_comecar() {
    definir_nesta_thread(Some(Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(app.sessao.criar(&dir.path().join("u"), "Nova", "Ana"));
    let passos = comeco::passos(&app.sessao);
    assert_eq!(passos.len(), 5);
    assert!(passos.iter().all(|p| !p.feito));
    assert!(comeco::no_comeco(&app.sessao, &passos));
    // O pedido de tela troca a tela no fim do quadro, uma vez só.
    let ctx = Context::default();
    let mut cap = Captura::new(ctx.clone(), vec2(1366.0, 768.0));
    app.tela = Tela::Planos;
    comum::pedir_tela(&ctx, Tela::Postos);
    cap.imagem(1, |ui| app.draw(ui));
    assert_eq!(app.tela, Tela::Postos);
    assert_eq!(comum::tela_pedida(&ctx), None);
    // O formulário aparece sem registros e fica recolhido quando há.
    let mut visto = (false, true);
    cap.imagem(1, |ui| {
        visto = (
            comum::formulario_aberto(ui, "teste", "Novo", true),
            comum::formulario_aberto(ui, "teste", "Novo", false),
        );
    });
    assert_eq!(visto, (true, false));
    ctx.data_mut(|d| d.insert_temp(Id::new(("formulario_aberto", "teste")), true));
    cap.imagem(1, |ui| {
        visto.1 = comum::formulario_aberto(ui, "teste", "Novo", false);
    });
    assert!(visto.1);
    definir_nesta_thread(None);
}

#[test]
fn os_numeros_saem_escritos_na_lingua() {
    definir_nesta_thread(Some(Idioma::PtBr));
    assert_eq!(dinheiro(1780.0), "1.780,00");
    assert_eq!(dinheiro(-1234567.891), "-1.234.567,89");
    assert_eq!(dinheiro(-0.001), "0,00");
    // "9.401" já está escrito: não vira nove vírgula quatro.
    let t = fx("remessas-ppm_geral", &[("p", vx(&"9.401"))]);
    assert!(t.contains("9.401"), "{t}");
    definir_nesta_thread(Some(Idioma::En));
    assert_eq!(dinheiro(1780.5), "1,780.50");
    definir_nesta_thread(None);
}
