//! `utsim-qualidade`: abre a janela do UTSim Qualidade.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

use eframe::egui;
use utsim_qualidade_app::{App, ICONE, TITULO};

fn main() -> ExitCode {
    // A primeira vez segue a língua do sistema; a guardada vale por cima (`App::new`).
    utsim_idiomas::definir(utsim_idiomas::Idioma::inicial());
    if let Some(a) = std::env::args().nth(1) {
        match a.as_str() {
            "--versao" | "--version" | "-V" => {
                println!("utsim-qualidade {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--ajuda" | "--help" | "-h" => {
                println!(
                    "utsim-qualidade\n  abre a janela do UTSim Qualidade
  --utsim-abrir=<modelo.ron> --utsim-no=<nome>   abre o modelo no nó
  --utsim-abrir=<dados.csv|.xlsx> --utsim-ferramenta=<chave>   abre os dados numa ferramenta
  (opcionais: --utsim-aba, --utsim-lie, --utsim-lse, --utsim-subgrupo)
  --utsim-pedido=<id.utsim-pedido.json>   atende o pedido de outro app e responde ao fechar"
                );
                return ExitCode::SUCCESS;
            }
            _ => {}
        }
    }
    // `--utsim-abrir=<modelo.ron> --utsim-no=<nome>` ou `--utsim-abrir=<dados.csv>`.
    let pedido = utsim_posto_ui::Abrir::de_args(std::env::args().skip(1));
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(TITULO)
        .with_inner_size([1100.0, 740.0])
        .with_min_inner_size([760.0, 480.0])
        .with_maximized(true);
    if let Some((w, h, rgba)) = utsim_ui_tema::familia::png_rgba(ICONE) {
        viewport = viewport.with_icon(std::sync::Arc::new(egui::IconData {
            rgba,
            width: w as u32,
            height: h as u32,
        }));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        TITULO,
        options,
        Box::new(|cc| {
            utsim_ui_tema::install(&cc.egui_ctx);
            utsim_ui_tema::usar_cor_do_app(&cc.egui_ctx, utsim_qualidade_app::app::COR_APP);
            let mut app = App::new(utsim_posto_ui::sessao::arquivo_padrao());
            if !pedido.vazio() {
                app.atender(&pedido);
            }
            Ok(Box::new(app))
        }),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erro na janela: {e}");
            ExitCode::FAILURE
        }
    }
}
