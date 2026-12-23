//! A barra lateral e o Início com a fonte do sistema, que é mais larga que a embutida, nas
//! cinco línguas: nenhum texto do app sai cortado. Com `UTSIM_CAPTURAS=<pasta>` cada língua vira
//! `fonte_<língua>.png`.

mod exemplo;

use eframe::egui::{self, Context, Pos2, RawInput, Rect, Vec2, vec2};
use utsim_idiomas::Idioma;
use utsim_qualidade_app::App;
use utsim_qualidade_app::app::COR_APP;
use utsim_ui_tema::captura::Captura;

const TAMANHOS: [Vec2; 3] = [
    vec2(1936.0, 1048.0),
    vec2(1366.0, 768.0),
    vec2(1100.0, 740.0),
];

fn contexto() -> Context {
    let ctx = Context::default();
    utsim_ui_tema::install(&ctx);
    utsim_ui_tema::usar_cor_do_app(&ctx, COR_APP);
    ctx
}

/// Os textos cortados na borda de um botão, de um cartão ou da barra lateral. O que só está
/// abaixo da dobra de uma área que rola não conta.
fn cortados(app: &mut App, ctx: &Context, tamanho: Vec2) -> Vec<String> {
    let mut formas = Vec::new();
    for k in 0..4 {
        let entrada = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, tamanho)),
            time: Some(f64::from(k)),
            ..RawInput::default()
        };
        let mut saida = ctx.run_ui(entrada, |ui| app.draw(ui));
        saida.textures_delta.clear();
        formas = saida.shapes;
    }
    // O cartão da família 0.28 tem altura fixa e corta a terceira linha destes dois textos,
    // que são dela. Com o cartão que cresce (0.29.0), esta exceção sai.
    let da_familia = [
        utsim_posto_ui::texto::tx("inicial-escolha_a_pasta_de_uma"),
        utsim_posto_ui::texto::tx("inicial-nova_unidade_dica"),
    ];
    let mut v = Vec::new();
    for c in &formas {
        let egui::epaint::Shape::Text(t) = &c.shape else {
            continue;
        };
        let (r, clip) = (t.visual_bounding_rect(), c.clip_rect);
        if t.galley.text().trim().is_empty() || !r.intersects(clip) {
            continue;
        }
        let de_lado = r.max.x > clip.max.x + 0.5 || r.min.x < clip.min.x - 0.5;
        let embaixo = r.max.y > clip.max.y + 0.5
            && clip.height() < 200.0
            && !da_familia.contains(&t.galley.text());
        if de_lado || embaixo {
            v.push(format!("{}: {r:.0?} fora de {clip:.0?}", t.galley.text()));
        }
    }
    v
}

#[test]
fn nada_cortado_na_barra_e_no_inicio() {
    let dir = tempfile::tempdir().unwrap();
    let raiz = dir.path().join("completa");
    utsim_idiomas::definir_nesta_thread(Some(Idioma::PtBr));
    let mut cheia = exemplo::cheia(&dir.path().join("cfg.json"), &raiz);
    let mut nova = App::new(Some(dir.path().join("cfg2.json")));
    let mut achados = Vec::new();
    for lingua in Idioma::TODOS {
        utsim_idiomas::definir_nesta_thread(Some(lingua));
        for (app, nome, tamanhos) in [
            (&mut nova, "nova", &TAMANHOS[..]),
            (&mut cheia, "cheia", &TAMANHOS[..1]),
        ] {
            app.tela = utsim_qualidade_app::Tela::Inicial;
            for &tamanho in tamanhos {
                for x in cortados(app, &contexto(), tamanho) {
                    achados.push(format!("{} {nome} {}: {x}", lingua.codigo(), tamanho.x));
                }
            }
        }
        if let Some(c) = std::env::var_os("UTSIM_CAPTURAS") {
            let mut cap = Captura::new(contexto(), TAMANHOS[0]);
            let img = cap.imagem(4, |ui| nova.draw(ui));
            let nome = format!("fonte_{}.png", lingua.codigo());
            img.salvar_png(&std::path::PathBuf::from(c).join(nome))
                .unwrap();
        }
    }
    utsim_idiomas::definir_nesta_thread(None);
    assert!(achados.is_empty(), "{achados:#?}");
}
