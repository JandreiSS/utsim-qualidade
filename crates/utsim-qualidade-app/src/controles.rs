//! Os controles do posto: o que medir agora e o que está atrasado. Cada linha do plano de
//! controle com o intervalo em horas tem o último lançamento, o próximo (o último mais o
//! intervalo) e a situação: em dia, vence na próxima hora, atrasado ou nunca medido. A tela
//! mostra as linhas por posto, com "Lançar" ali mesmo (o quadro da coleta da tela Planos), e
//! o atrasado acende o cartão do painel. As horas são as do relógio dos lançamentos (UTC).

use eframe::egui;
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};
use utsim_qualidade_core::planos::LinhaControle;

use crate::coleta::{Coleta, Lancamento, MEDICOES};
use crate::comum::{AMBAR, VERMELHO};
use crate::nc::dias_de_data;
use crate::texto::{fx, tx, vx};

/// Quantos minutos antes do próximo o controle passa a "vence na próxima hora".
pub const AVISO_MIN: i64 = 60;

/// `AAAA-MM-DDTHH:MM[:SS]Z` (ou com espaço no lugar do `T`) em minutos desde 1970.
pub fn minutos(quando: &str) -> Option<i64> {
    let q = quando.trim();
    let dias = dias_de_data(q.get(..10)?)?;
    let h: i64 = q.get(11..13)?.parse().ok()?;
    let m: i64 = q.get(14..16)?.parse().ok()?;
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(dias * 1440 + h * 60 + m)
}

/// Minutos desde 1970 em `AAAA-MM-DD HH:MM`.
pub fn de_minutos(m: i64) -> String {
    let (d, r) = (m.div_euclid(1440), m.rem_euclid(1440));
    format!("{} {:02}:{:02}", util::data_de_dias(d), r / 60, r % 60)
}

/// [`de_minutos`] no formato da língua, para a tela.
fn na_lingua(m: i64) -> String {
    crate::datas::dt(&de_minutos(m))
}

/// Uma duração em minutos, para ler: "45 min", "3 h 10 min", "2 d 4 h".
pub fn duracao(min: i64) -> String {
    let m = min.max(0);
    if m < 60 {
        fx("controles-min", &[("m", vx(&m))])
    } else if m < 1440 {
        fx(
            "controles-h_min",
            &[("h", vx(&(m / 60))), ("m", vx(&(m % 60)))],
        )
    } else {
        fx(
            "controles-d_h",
            &[("d", vx(&(m / 1440))), ("h", vx(&(m % 1440 / 60)))],
        )
    }
}

/// Onde o controle de uma linha está agora.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situacao {
    /// Atrasado há tantos minutos.
    Atrasado(i64),
    /// A linha nunca teve lançamento.
    NuncaMedido,
    /// Vence em tantos minutos (até [`AVISO_MIN`]).
    VenceLogo(i64),
    /// Vence em tantos minutos.
    EmDia(i64),
}

impl Situacao {
    /// A situação do controle com o último lançamento em `ultimo`, de `intervalo` em
    /// `intervalo` horas, agora (tudo em minutos desde 1970).
    pub fn de(ultimo: Option<i64>, intervalo_horas: f64, agora: i64) -> Situacao {
        let Some(u) = ultimo else {
            return Situacao::NuncaMedido;
        };
        let falta = u + (intervalo_horas * 60.0).round() as i64 - agora;
        if falta < 0 {
            Situacao::Atrasado(-falta)
        } else if falta <= AVISO_MIN {
            Situacao::VenceLogo(falta)
        } else {
            Situacao::EmDia(falta)
        }
    }

    /// Pede alguém medir: atrasado ou nunca medido.
    pub fn pendente(&self) -> bool {
        matches!(self, Situacao::Atrasado(_) | Situacao::NuncaMedido)
    }

    pub fn texto(&self) -> String {
        match self {
            Situacao::Atrasado(m) => fx("controles-atrasado", &[("t", vx(&duracao(*m)))]),
            Situacao::NuncaMedido => tx("controles-nunca_medido").into(),
            Situacao::VenceLogo(m) => fx("controles-vence_em", &[("t", vx(&duracao(*m)))]),
            Situacao::EmDia(m) => fx("controles-em_dia", &[("t", vx(&duracao(*m)))]),
        }
    }

    /// Da mais urgente para a menos: atrasado (o mais antigo primeiro), nunca medido, vence
    /// logo, em dia.
    fn ordem(&self) -> (u8, i64) {
        match self {
            Situacao::Atrasado(m) => (0, -m),
            Situacao::NuncaMedido => (1, 0),
            Situacao::VenceLogo(m) => (2, *m),
            Situacao::EmDia(m) => (3, *m),
        }
    }
}

/// Uma linha do plano com intervalo e onde o controle dela está.
#[derive(Clone, Debug, PartialEq)]
pub struct Controle {
    pub linha: LinhaControle,
    /// Quando foi o último lançamento (o texto gravado).
    pub ultimo: Option<String>,
    /// Quando vence o próximo, em minutos desde 1970 (sem lançamento, nada).
    pub proximo: Option<i64>,
    pub situacao: Situacao,
}

/// Os controles das linhas com intervalo, do mais urgente para o menos (e, no empate, por
/// característica).
pub fn controles(linhas: &[LinhaControle], lancs: &[Lancamento], agora: &str) -> Vec<Controle> {
    let agora = minutos(agora).unwrap_or(0);
    // O último lançamento (com momento legível) de cada linha, numa passada só.
    let mut ultimos: std::collections::HashMap<&str, &Lancamento> = Default::default();
    for x in lancs.iter().filter(|x| minutos(&x.quando).is_some()) {
        let e = ultimos.entry(x.linha.as_str()).or_insert(x);
        if (x.quando.as_str(), x.ordem) > (e.quando.as_str(), e.ordem) {
            *e = x;
        }
    }
    let mut v: Vec<Controle> = linhas
        .iter()
        .filter_map(|l| {
            let h = l.intervalo_horas.filter(|h| *h > 0.0)?;
            let ultimo = ultimos.get(l.id.as_str()).map(|x| x.quando.clone());
            let u = ultimo.as_deref().and_then(minutos);
            Some(Controle {
                linha: l.clone(),
                proximo: u.map(|u| u + (h * 60.0).round() as i64),
                situacao: Situacao::de(u, h, agora),
                ultimo,
            })
        })
        .collect();
    v.sort_by(|a, b| {
        a.situacao
            .ordem()
            .cmp(&b.situacao.ordem())
            .then(a.linha.caracteristica.cmp(&b.linha.caracteristica))
    });
    v
}

/// Os controles da unidade agora.
pub fn da_unidade(s: &Sessao, agora: &str) -> Vec<Controle> {
    let lancs = crate::comum::lista::<Lancamento>(s, MEDICOES);
    controles(&crate::cep::TelaCep::linhas(s), &lancs, agora)
}

/// Quantos controles estão atrasados, nunca medidos e vencem na próxima hora.
pub fn contagem(v: &[Controle]) -> (usize, usize, usize) {
    let conta = |f: &dyn Fn(&Situacao) -> bool| v.iter().filter(|c| f(&c.situacao)).count();
    (
        conta(&|x| matches!(x, Situacao::Atrasado(_))),
        conta(&|x| *x == Situacao::NuncaMedido),
        conta(&|x| matches!(x, Situacao::VenceLogo(_))),
    )
}

fn nome_do_posto(postos: &[Posto], id: &str) -> String {
    postos
        .iter()
        .find(|p| p.id == id)
        .map_or_else(|| id.to_string(), |p| p.nome.clone())
}

#[derive(Default)]
pub struct TelaControles {
    /// O posto mostrado (id; vazio: todos).
    pub posto: String,
    /// O quadro de lançamento, como na tela Planos.
    pub coleta: Coleta,
}

impl TelaControles {
    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        if s.unidade.is_none() {
            return;
        }
        crate::comum::cabecalho(ui, tx("controles-titulo"), tx("controles-explicacao"), None);
        let todos = da_unidade(s, &util::agora_iso());
        if todos.is_empty() {
            crate::comum::primeiro_passo_em(
                ui,
                tx("controles-primeiro_passo"),
                &[(crate::app::Tela::Planos, tx("app-planos"))],
            );
            return;
        }
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let mut com_controle: Vec<String> = Vec::new();
        for c in &todos {
            if !com_controle.contains(&c.linha.posto) {
                com_controle.push(c.linha.posto.clone());
            }
        }
        com_controle.sort_by_key(|p| nome_do_posto(&postos, p).to_lowercase());
        if !self.posto.is_empty() && !com_controle.contains(&self.posto) {
            self.posto.clear();
        }
        let v: Vec<&Controle> = todos
            .iter()
            .filter(|c| self.posto.is_empty() || c.linha.posto == self.posto)
            .collect();
        let (atrasados, nunca, logo) =
            contagem(&v.iter().map(|c| (*c).clone()).collect::<Vec<_>>());

        ui.horizontal(|ui| {
            for (rotulo, valor, cor) in [
                (tx("controles-k_atrasados"), atrasados, Some(VERMELHO)),
                (tx("controles-k_nunca"), nunca, Some(AMBAR)),
                (tx("controles-k_vencem_logo"), logo, Some(AMBAR)),
                (tx("controles-k_linhas"), v.len(), None),
            ] {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(rotulo)
                                .small()
                                .color(ui.visuals().weak_text_color()),
                        );
                        let t = egui::RichText::new(valor.to_string()).size(18.0).strong();
                        ui.label(match cor {
                            Some(c) if valor > 0 => t.color(c),
                            _ => t,
                        });
                    });
                });
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(tx("controles-posto"));
            let atual = if self.posto.is_empty() {
                tx("controles-todos_os_postos").to_string()
            } else {
                nome_do_posto(&postos, &self.posto)
            };
            egui::ComboBox::from_id_salt("controles_posto")
                .selected_text(atual)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(self.posto.is_empty(), tx("controles-todos_os_postos"))
                        .clicked()
                    {
                        self.posto.clear();
                    }
                    for p in &com_controle {
                        if ui
                            .selectable_label(*p == self.posto, nome_do_posto(&postos, p))
                            .clicked()
                        {
                            self.posto = p.clone();
                        }
                    }
                });
        });
        ui.add_space(4.0);

        let mut abrir = None;
        egui::Grid::new("controles_lista")
            .striped(true)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    tx("controles-col_posto"),
                    tx("controles-col_caracteristica"),
                    tx("controles-col_frequencia"),
                    tx("controles-col_ultimo"),
                    tx("controles-col_proximo"),
                    tx("controles-col_situacao"),
                    "",
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for c in &v {
                    ui.label(nome_do_posto(&postos, &c.linha.posto));
                    ui.label(&c.linha.caracteristica);
                    let h = c.linha.intervalo_horas.unwrap_or_default();
                    let freq = fx(
                        "controles-a_cada",
                        &[("h", vx(&utsim_idiomas::marca_decimal(&h.to_string())))],
                    );
                    if c.linha.frequencia.trim().is_empty() {
                        ui.label(freq);
                    } else {
                        ui.label(&c.linha.frequencia).on_hover_text(freq);
                    }
                    ui.label(
                        c.ultimo
                            .as_deref()
                            .and_then(minutos)
                            .map_or_else(|| "–".to_string(), na_lingua),
                    );
                    ui.label(c.proximo.map_or_else(|| "–".to_string(), na_lingua));
                    let t = c.situacao.texto();
                    match c.situacao {
                        Situacao::Atrasado(_) => {
                            ui.colored_label(VERMELHO, t);
                        }
                        Situacao::NuncaMedido | Situacao::VenceLogo(_) => {
                            ui.colored_label(AMBAR, t);
                        }
                        Situacao::EmDia(_) => {
                            ui.label(t);
                        }
                    }
                    if ui.small_button(tx("controles-lancar")).clicked() {
                        abrir = Some(c.linha.id.clone());
                    }
                    ui.end_row();
                }
            });
        ui.weak(tx("controles-dica"));
        if let Some(id) = abrir {
            self.coleta.abrir(&id);
        }
        if let Some(c) = todos.iter().find(|c| c.linha.id == self.coleta.linha) {
            ui.add_space(6.0);
            let l = c.linha.clone();
            self.coleta.ui(ui, s, &l);
        }
    }
}
