//! O app sem mouse: os atalhos de teclado e a janela que os lista (F1).
//!
//! - Ctrl+PageDown e Ctrl+PageUp: a tela seguinte e a anterior, na ordem da barra lateral;
//!   Alt+1 a Alt+9: as nove primeiras telas da barra.
//! - Ctrl+F: Rastrear lote, com o cursor na busca.
//! - F1: esta lista; Esc fecha a lista e, fora de um campo de texto, cancela o que estiver
//!   aberto na tela (a aprovação, a auditoria em preenchimento, a restauração).
//! - Da família: Ctrl+S salva, Ctrl+Shift+S salva como, Ctrl+Z desfaz, Ctrl+Y refaz; Tab e
//!   Shift+Tab andam pelos campos e Enter ou Espaço apertam o botão com o foco.

use eframe::egui::{self, Key, Modifiers};

use crate::texto::tx;
use crate::{App, Tela};

/// As telas na ordem da barra lateral.
pub const ORDEM: [Tela; 24] = [
    Tela::Inicial,
    Tela::Modelo,
    Tela::Ferramentas,
    Tela::Simulacao,
    Tela::Custos,
    Tela::Cep,
    Tela::Analise,
    Tela::Acoes,
    Tela::Controles,
    Tela::Nc,
    Tela::Producao,
    Tela::Remessas,
    Tela::Lote,
    Tela::Planos,
    Tela::Auditorias,
    Tela::Pfmea,
    Tela::OitoD,
    Tela::Revisoes,
    Tela::Postos,
    Tela::Instrumentos,
    Tela::Qualificacoes,
    Tela::Importar,
    Tela::Aprovadores,
    Tela::Copias,
];

/// O que o teclado deixou pedido para os quadros seguintes.
#[derive(Default)]
pub struct Teclado {
    /// A janela dos atalhos está aberta.
    pub ajuda: bool,
}

/// A tela pode ser aberta agora (sem unidade, só o Início, e o Modelo com um modelo aberto).
pub fn disponivel(app: &App, t: Tela) -> bool {
    app.sessao.unidade.is_some() || t == Tela::Inicial || (t == Tela::Modelo && app.modelo.aberto())
}

/// A próxima tela disponível depois de `t` (ou antes, com `passo` = -1), dando a volta.
pub fn vizinha(app: &App, t: Tela, passo: isize) -> Tela {
    let n = ORDEM.len() as isize;
    let i = ORDEM.iter().position(|x| *x == t).unwrap_or(0) as isize;
    (1..=n)
        .map(|k| ORDEM[(i + passo * k).rem_euclid(n) as usize])
        .find(|x| disponivel(app, *x))
        .unwrap_or(t)
}

const NUMEROS: [Key; 9] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
];

/// Trata os atalhos do quadro. Na tela Modelo, o editor fica com as teclas dele, menos as
/// de trocar de tela e a ajuda.
pub fn atalhos(app: &mut App, ctx: &egui::Context) {
    let (seguinte, anterior, numero, buscar, ajuda, esc) = ctx.input_mut(|i| {
        let seguinte = i.consume_key(Modifiers::COMMAND, Key::PageDown);
        let anterior = i.consume_key(Modifiers::COMMAND, Key::PageUp);
        let numero = NUMEROS
            .iter()
            .position(|k| i.consume_key(Modifiers::ALT, *k));
        let buscar = i.consume_key(Modifiers::COMMAND, Key::F);
        let ajuda = i.consume_key(Modifiers::NONE, Key::F1);
        let esc = i.key_pressed(Key::Escape);
        (seguinte, anterior, numero, buscar, ajuda, esc)
    });
    if seguinte {
        app.tela = vizinha(app, app.tela, 1);
    } else if anterior {
        app.tela = vizinha(app, app.tela, -1);
    } else if let Some(k) = numero
        && disponivel(app, ORDEM[k])
    {
        app.tela = ORDEM[k];
    }
    if buscar && disponivel(app, Tela::Lote) && app.tela != Tela::Modelo {
        app.tela = Tela::Lote;
        app.rastreio.focar = true;
    }
    if ajuda {
        app.teclado.ajuda = !app.teclado.ajuda;
    }
    if esc {
        if app.teclado.ajuda {
            app.teclado.ajuda = false;
        } else if app.creditos.aberta() {
            // A janela Créditos se fecha sozinha com Esc.
        } else if !ctx.egui_wants_keyboard_input() {
            cancelar(app);
        }
    }
}

/// Esc fora de um campo: fecha o que estiver aberto na tela, sem gravar nada.
pub fn cancelar(app: &mut App) {
    match app.tela {
        Tela::Auditorias => {
            if app.auditorias.aprovando.is_some() {
                app.auditorias.aprovando = None;
                app.auditorias.pin.clear();
            } else {
                app.auditorias.aberta = None;
            }
        }
        Tela::Aprovadores => app.aprovadores = Default::default(),
        Tela::Copias => app.copias.restaurando = None,
        Tela::OitoD => app.oito_d.pin_encerramento.clear(),
        _ => {}
    }
}

/// A janela dos atalhos (F1).
pub fn janela(app: &mut App, ctx: &egui::Context) {
    if !app.teclado.ajuda {
        return;
    }
    let mut aberta = true;
    egui::Window::new(tx("teclado-titulo"))
        .id(egui::Id::new("teclado_ajuda"))
        .open(&mut aberta)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            egui::Grid::new("teclado_lista")
                .striped(true)
                .spacing([18.0, 4.0])
                .show(ui, |ui| {
                    for (tecla, o_que) in [
                        ("Ctrl+PageDown", tx("teclado-seguinte")),
                        ("Ctrl+PageUp", tx("teclado-anterior")),
                        ("Alt+1 … Alt+9", tx("teclado-numero")),
                        ("Ctrl+F", tx("teclado-buscar")),
                        ("Ctrl+S", tx("teclado-salvar")),
                        ("Ctrl+Shift+S", tx("teclado-salvar_como")),
                        ("Ctrl+Z", tx("teclado-desfazer")),
                        ("Ctrl+Y", tx("teclado-refazer")),
                        ("Tab / Shift+Tab", tx("teclado-tab")),
                        (tx("teclado-tecla_enter"), tx("teclado-enter")),
                        ("Esc", tx("teclado-esc")),
                        ("F1", tx("teclado-f1")),
                    ] {
                        ui.monospace(tecla);
                        ui.label(o_que);
                        ui.end_row();
                    }
                });
        });
    if !aberta {
        app.teclado.ajuda = false;
    }
}
