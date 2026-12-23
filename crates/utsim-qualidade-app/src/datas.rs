//! Datas para quem usa: mostradas no formato da língua (22/12/2026; em inglês,
//! 2026-12-22) e escolhidas num calendário. No arquivo a data continua `AAAA-MM-DD`.
//!
//! O campo guarda no texto o mesmo que o da família (`utsim_ui_tema::campos::CampoData`) e
//! tem a mesma assinatura de `utsim_posto_ui::util`.

use eframe::egui::{self, Button, Grid, Id, Popup, PopupCloseBehavior, Response, RichText, Ui};
use utsim_idiomas::Idioma;
use utsim_ui_tema::campos::{CampoData, Data, Hora, Situacao};

use crate::texto::{fx, sx, tx};

/// Uma data (ou data com hora) guardada, no formato da língua. Outro texto sai como está.
pub fn dt(texto: &str) -> String {
    let na_lingua = |d: Data| utsim_idiomas::data(d.ano, d.mes.into(), d.dia.into());
    if let Some(d) = Data::ler(texto)
        && d.to_string() == texto
    {
        return na_lingua(d);
    }
    // Com a hora (com ou sem segundos) depois da data.
    if let Some((d, h)) = texto.split_once(' ')
        && let Some(data) = Data::ler(d)
        && data.to_string() == d
        && h.get(..5).is_some_and(|m| Hora::ler(m).is_some())
    {
        return format!("{} {h}", na_lingua(data));
    }
    texto.to_string()
}

/// Um mês guardado (`AAAA-MM`) no formato da língua. Outro texto sai como está.
pub fn mes(texto: &str) -> String {
    match Data::ler(&format!("{texto}-01")) {
        Some(d) if texto.len() == 7 => utsim_idiomas::mes(d.ano, d.mes.into()),
        _ => texto.to_string(),
    }
}

/// Um mês guardado (`AAAA-MM`) por extenso: "dezembro de 2026".
pub fn mes_por_extenso(texto: &str) -> String {
    match Data::ler(&format!("{}-01", texto.trim())) {
        Some(d) => titulo_do_mes((d.ano, d.mes)),
        None => texto.to_string(),
    }
}

fn titulo_do_mes((ano, mes): (i32, u8)) -> String {
    let nome = tx(MESES[usize::from(mes) - 1]);
    fx(
        "data-titulo",
        &[("m", sx(nome.into())), ("a", sx(ano.to_string()))],
    )
}

/// O que a pessoa escreveu, como vai para o arquivo: uma data em `AAAA-MM-DD`, ou o texto.
fn guardar(escrito: &str) -> String {
    Data::ler(escrito).map_or_else(|| escrito.to_string(), |d| d.to_string())
}

/// Um campo de data com o calendário ao lado. Vazio vale. A data errada, ou antes de
/// `limite`, fica com a borda vermelha e a explicação ao passar o mouse.
pub fn campo_data(ui: &mut Ui, texto: &mut String, limite: Option<&str>, largura: f32) -> Response {
    campo_data_com_dica(ui, texto, limite, largura, tx("data-formato"))
}

/// [`campo_data`] com uma dica própria no campo vazio.
pub fn campo_data_com_dica(
    ui: &mut Ui,
    texto: &mut String,
    limite: Option<&str>,
    largura: f32,
    dica: &str,
) -> Response {
    let limite = limite.and_then(Data::ler);
    let erro = match CampoData::situacao(texto, limite) {
        Situacao::Invalida => Some(fx(
            "data-invalida",
            &[("f", sx(tx("data-formato").to_string()))],
        )),
        Situacao::AntesDoLimite(_) => {
            let l = limite.map(|l| dt(&l.to_string())).unwrap_or_default();
            Some(fx("data-antes", &[("l", sx(l))]))
        }
        Situacao::Vazia | Situacao::Valida(_) => None,
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let mut resp = escrever(ui, texto, largura, dica, erro);
        let botao = ui.button("📅").on_hover_text(tx("data-escolher"));
        nomear(&botao, tx("data-escolher"));
        if let Some(novo) = calendario(ui, &botao, Data::ler(texto), limite)
            && *texto != novo
        {
            *texto = novo;
            resp.mark_changed();
        }
        resp
    })
    .inner
}

/// Um texto livre que costuma ser uma data (o "quando" de um problema): a data aparece no
/// formato da língua, e qualquer outro texto vale.
pub fn campo_quando(ui: &mut Ui, rotulo: &str, texto: &mut String) {
    ui.horizontal(|ui| {
        let r = ui.label(rotulo);
        escrever(ui, texto, f32::INFINITY, "", None).labelled_by(r.id);
    });
}

/// O campo de texto. Enquanto a pessoa escreve, ele mostra o que ela escreveu; fora disso, a
/// data guardada no formato da língua.
fn escrever(
    ui: &mut Ui,
    texto: &mut String,
    largura: f32,
    dica: &str,
    erro: Option<String>,
) -> Response {
    let id = ui.next_auto_id().with("data");
    let em_edicao: Option<String> = ui
        .memory(|m| m.has_focus(id))
        .then(|| ui.data(|d| d.get_temp(id)))
        .flatten()
        // O texto mudou por fora (o formulário foi limpo): vale o novo.
        .filter(|e: &String| guardar(e) == *texto);
    let mut mostrado = em_edicao.unwrap_or_else(|| dt(texto));
    let resp = ui
        .scope(|ui| {
            if erro.is_some() {
                let cor = ui.visuals().error_fg_color;
                let w = &mut ui.visuals_mut().widgets;
                for s in [&mut w.inactive, &mut w.hovered, &mut w.active] {
                    s.bg_stroke = egui::Stroke::new(1.5, cor);
                }
                ui.visuals_mut().selection.stroke = egui::Stroke::new(1.5, cor);
            }
            ui.add(
                egui::TextEdit::singleline(&mut mostrado)
                    .id(id)
                    .hint_text(dica)
                    .desired_width(largura),
            )
        })
        .inner;
    let mut resp = resp;
    if resp.changed() {
        *texto = guardar(&mostrado);
    } else if resp.lost_focus() && *texto != guardar(texto) {
        // Uma data que entrou no outro formato por fora.
        *texto = guardar(texto);
        resp.mark_changed();
    }
    ui.data_mut(|d| d.insert_temp(id, mostrado));
    match erro {
        Some(e) => resp.on_hover_text(e),
        None => resp,
    }
}

/// O nome de um botão que só tem um símbolo, para o leitor de tela.
fn nomear(r: &Response, nome: &str) {
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, nome));
}

/// Quantos dias tem o mês.
fn dias_no_mes(ano: i32, mes: u8) -> u8 {
    (28..=31)
        .rev()
        .find(|d| Data::nova(ano, mes, *d).is_some())
        .unwrap_or(28)
}

/// O dia da semana: 0 é domingo (congruência de Sakamoto).
fn dia_da_semana(d: Data) -> usize {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let a = if d.mes < 3 { d.ano - 1 } else { d.ano };
    let s = a + a / 4 - a / 100 + a / 400 + T[usize::from(d.mes) - 1] + i32::from(d.dia);
    s.rem_euclid(7) as usize
}

/// O mês a `n` meses de `(ano, mes)`, entre os anos 1 e 9999.
fn somar_meses((ano, mes): (i32, u8), n: i32) -> (i32, u8) {
    let t = (ano * 12 + i32::from(mes) - 1 + n).clamp(12, 9999 * 12 + 11);
    (t.div_euclid(12), t.rem_euclid(12) as u8 + 1)
}

const MESES: [&str; 12] = [
    "data-mes_1",
    "data-mes_2",
    "data-mes_3",
    "data-mes_4",
    "data-mes_5",
    "data-mes_6",
    "data-mes_7",
    "data-mes_8",
    "data-mes_9",
    "data-mes_10",
    "data-mes_11",
    "data-mes_12",
];

const DIAS: [&str; 7] = [
    "data-dom", "data-seg", "data-ter", "data-qua", "data-qui", "data-sex", "data-sab",
];

/// O calendário que se abre no `botao`. Devolve a escolha: a data em `AAAA-MM-DD`, ou vazio
/// para limpar.
fn calendario(
    ui: &Ui,
    botao: &Response,
    atual: Option<Data>,
    limite: Option<Data>,
) -> Option<String> {
    let hoje = Data::ler(&utsim_posto_ui::util::hoje());
    let guarda: Id = botao.id.with("mes");
    let inicio = atual
        .or(limite)
        .or(hoje)
        .map_or((2026, 1), |d| (d.ano, d.mes));
    if botao.clicked() {
        ui.data_mut(|d| d.insert_temp(guarda, inicio));
    }
    let mut escolha = None;
    Popup::from_toggle_button_response(botao)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let mut mes: (i32, u8) = ui.data(|d| d.get_temp(guarda)).unwrap_or(inicio);
            let mut andar = 0;
            ui.horizontal(|ui| {
                let mut seta = |ui: &mut Ui, s: &str, nome: &'static str, n: i32| {
                    let b = ui.small_button(s).on_hover_text(tx(nome));
                    nomear(&b, tx(nome));
                    if b.clicked() {
                        andar = n;
                    }
                };
                seta(ui, "«", "data-ano_anterior", -12);
                seta(ui, "◀", "data-mes_anterior", -1);
                let titulo = titulo_do_mes(mes);
                ui.add_sized(
                    [130.0, 18.0],
                    egui::Label::new(RichText::new(titulo).strong()),
                );
                seta(ui, "▶", "data-mes_seguinte", 1);
                seta(ui, "»", "data-ano_seguinte", 12);
            });
            if andar != 0 {
                mes = somar_meses(mes, andar);
                ui.data_mut(|d| d.insert_temp(guarda, mes));
            }
            // No Brasil e em inglês a semana começa no domingo; nas outras, na segunda.
            let primeiro = match utsim_idiomas::atual() {
                Idioma::PtBr | Idioma::En => 0,
                Idioma::Es | Idioma::Fr | Idioma::It => 1,
            };
            Grid::new(guarda.with("dias"))
                .spacing([2.0, 2.0])
                .min_col_width(28.0)
                .show(ui, |ui| {
                    for i in 0..7 {
                        ui.vertical_centered(|ui| {
                            ui.weak(tx(DIAS[(i + primeiro) % 7]));
                        });
                    }
                    ui.end_row();
                    let Some(dia_1) = Data::nova(mes.0, mes.1, 1) else {
                        return;
                    };
                    let vazios = (dia_da_semana(dia_1) + 7 - primeiro) % 7;
                    for _ in 0..vazios {
                        ui.label("");
                    }
                    for dia in 1..=dias_no_mes(mes.0, mes.1) {
                        let Some(d) = Data::nova(mes.0, mes.1, dia) else {
                            continue;
                        };
                        let mut nome = RichText::new(dia.to_string());
                        if Some(d) == hoje {
                            nome = nome.strong().underline();
                        }
                        let b = ui.add_enabled(
                            limite.is_none_or(|l| d >= l),
                            Button::selectable(atual == Some(d), nome)
                                .min_size(egui::vec2(28.0, 20.0)),
                        );
                        let por_extenso = dt(&d.to_string());
                        nomear(&b, &por_extenso);
                        if b.clicked() {
                            escolha = Some(d.to_string());
                        }
                        if (vazios + usize::from(dia)).is_multiple_of(7) {
                            ui.end_row();
                        }
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                let vale = hoje.filter(|h| limite.is_none_or(|l| *h >= l));
                let b = ui.add_enabled(vale.is_some(), Button::new(tx("data-hoje")));
                if b.clicked() {
                    escolha = vale.map(|h| h.to_string());
                }
                if ui
                    .add_enabled(atual.is_some(), Button::new(tx("data-limpar")))
                    .clicked()
                {
                    escolha = Some(String::new());
                }
            });
            if escolha.is_some() {
                ui.close();
            }
        });
    escolha
}

#[cfg(test)]
mod testes {
    use super::*;
    use utsim_idiomas::definir_nesta_thread;

    #[test]
    fn a_data_sai_no_formato_da_lingua() {
        definir_nesta_thread(Some(Idioma::PtBr));
        assert_eq!(dt("2026-12-22"), "22/12/2026");
        assert_eq!(dt("2026-12-22 08:30"), "22/12/2026 08:30");
        assert_eq!(dt("2026-12-22 08:30:15"), "22/12/2026 08:30:15");
        assert_eq!(mes("2026-12"), "12/2026");
        for outro in ["", "L-101", "2026-13-01", "turno da noite", "22/12/2026"] {
            assert_eq!(dt(outro), outro);
        }
        definir_nesta_thread(Some(Idioma::En));
        assert_eq!(dt("2026-12-22"), "2026-12-22");
        definir_nesta_thread(None);
    }

    #[test]
    fn o_calendario_sabe_os_dias() {
        let d = |a, m, x| Data::nova(a, m, x).unwrap();
        assert_eq!(dia_da_semana(d(2026, 12, 22)), 2);
        assert_eq!(dia_da_semana(d(2000, 2, 29)), 2);
        assert_eq!(dia_da_semana(d(2027, 1, 1)), 5);
        assert_eq!(dias_no_mes(2028, 2), 29);
        assert_eq!(dias_no_mes(2027, 2), 28);
        assert_eq!(somar_meses((2026, 12), 1), (2027, 1));
        assert_eq!(somar_meses((2026, 1), -1), (2025, 12));
        assert_eq!(somar_meses((2026, 5), -12), (2025, 5));
    }
}
