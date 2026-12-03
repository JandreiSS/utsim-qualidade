//! A unidade no nó: na tela Modelo, o que a unidade guarda sobre o nó escolhido, numa faixa
//! sob o editor: as linhas do plano de controle, os limites congelados do CEP, as não
//! conformidades e os 8D. Cada parte abre a tela dela.
//!
//! O nó chega à unidade pelos postos ligados a ele (o posto aponta o modelo e o objeto) e
//! pelas características medidas dele no modelo: uma linha do plano é do nó quando é de um
//! posto dele ou de uma característica dele; uma NC, quando aponta o nó ou um posto dele;
//! um 8D, quando é de um posto dele ou nasceu de uma NC dele.

use eframe::egui;
use utsim_posto_ui::{Sessao, TelaModelo};
use utsim_qualidade_core::oito_d::OitoD;
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};

use crate::app::Tela;
use crate::cep::{LimitesCongelados, TelaCep};
use crate::comum::AMBAR;
use crate::nc::{self, NaoConformidade};
use crate::oito_d::TelaOitoD;
use crate::texto::{fx, tx, vx};

/// O que a unidade tem do nó.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoNaUnidade {
    pub no: String,
    /// Os nomes dos postos ligados ao nó.
    pub postos: Vec<String>,
    pub controle: Vec<LinhaControle>,
    pub limites: Vec<LimitesCongelados>,
    pub ncs: Vec<NaoConformidade>,
    /// Os 8D ainda abertos.
    pub oito_d: Vec<OitoD>,
}

/// O que a faixa pede ao app.
#[derive(Clone, Debug, PartialEq)]
pub enum Ir {
    Tela(Tela),
    OitoD(String),
}

/// Junta o que a unidade tem do nó `no` do modelo aberto na tela Modelo.
pub fn do_no(s: &Sessao, modelo: &TelaModelo, no: &str) -> NoNaUnidade {
    let mut r = NoNaUnidade {
        no: no.to_string(),
        ..NoNaUnidade::default()
    };
    let Some(u) = s.unidade.as_ref() else {
        return r;
    };
    if no.is_empty() {
        return r;
    }
    let arquivo = modelo
        .arquivo()
        .map(|a| utsim_posto_ui::util::caminho_na_unidade(u, a));
    let mesmo_modelo = |m: &Option<String>| match (m.as_deref().map(str::trim), &arquivo) {
        (None | Some(""), _) | (_, None) => true,
        (Some(m), Some(a)) => m == a || u.caminho_modelo(m) == u.caminho_modelo(a),
    };
    let postos: Vec<_> = u
        .postos()
        .into_iter()
        .filter(|p| p.objeto.as_deref() == Some(no) && mesmo_modelo(&p.modelo))
        .collect();
    let ids: Vec<&str> = postos.iter().map(|p| p.id.as_str()).collect();
    let caracteristicas: Vec<String> = modelo
        .documento()
        .and_then(|d| d.model().objects.iter().find(|o| o.name == no).cloned())
        .and_then(|o| o.quality)
        .map(|q| q.characteristics.into_iter().map(|c| c.name).collect())
        .unwrap_or_default();
    r.controle = u
        .estado()
        .lista::<LinhaControle>(CONTROLE)
        .into_iter()
        .filter(|l| ids.contains(&l.posto.as_str()) || caracteristicas.contains(&l.caracteristica))
        .collect();
    // Os limites deste nó (e deste modelo, quando guardado), e os sem nó das
    // características dele (estudo avulso ou versões anteriores).
    r.limites = TelaCep::congelados(s)
        .into_iter()
        .filter(|l| {
            if l.objeto.is_empty() {
                caracteristicas.contains(&l.caracteristica)
            } else {
                let m = (!l.modelo.is_empty()).then(|| l.modelo.clone());
                l.objeto == no && mesmo_modelo(&m)
            }
        })
        .collect();
    r.ncs = nc::lista(s)
        .into_iter()
        .filter(|n| n.objeto == no || ids.contains(&n.posto.as_str()))
        .collect();
    let das_ncs: Vec<&str> = r.ncs.iter().filter_map(|n| n.oito_d.as_deref()).collect();
    r.oito_d = TelaOitoD::lista(s)
        .into_iter()
        .filter(|d| d.encerrado_em.is_empty())
        .filter(|d| ids.contains(&d.posto.as_str()) || das_ncs.contains(&d.id.as_str()))
        .collect();
    r.postos = postos.into_iter().map(|p| p.nome).collect();
    r
}

/// A faixa do nó. Devolve o que a pessoa pediu para abrir.
pub fn mostrar(ui: &mut egui::Ui, n: &NoNaUnidade) -> Option<Ir> {
    let mut ir = None;
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(tx("no-na_unidade").to_uppercase())
                .size(12.0)
                .strong()
                .color(ui.visuals().weak_text_color()),
        );
        ui.strong(&n.no);
        if n.postos.is_empty() {
            ui.weak(tx("no-sem_posto"));
        } else {
            ui.weak(fx("no-postos", &[("p", vx(&n.postos.join(", ")))]));
        }
    });
    ui.add_space(4.0);
    let hoje = utsim_posto_ui::util::hoje();
    ui.columns(4, |c| {
        // Plano de controle.
        if parte(
            &mut c[0],
            tx("no-plano_de_controle"),
            n.controle.len().to_string(),
            false,
            n.controle.iter().take(4).map(|l| {
                let lim = match (l.lie, l.lse) {
                    (Some(i), Some(s)) => format!(" {} – {}", num(i), num(s)),
                    (Some(i), None) => format!(" ≥ {}", num(i)),
                    (None, Some(s)) => format!(" ≤ {}", num(s)),
                    (None, None) => String::new(),
                };
                format!("{}{lim}", l.caracteristica)
            }),
            tx("no-nenhuma_linha"),
        ) {
            ir = Some(Ir::Tela(Tela::Planos));
        }
        // Limites do CEP.
        if parte(
            &mut c[1],
            tx("no-limites_do_cep"),
            n.limites.len().to_string(),
            false,
            n.limites.iter().take(4).map(|l| {
                fx(
                    "no-limite",
                    &[("c", vx(&l.caracteristica)), ("d", vx(&l.congelado_em))],
                )
            }),
            tx("no-nenhum_limite"),
        ) {
            ir = Some(Ir::Tela(Tela::Cep));
        }
        // Não conformidades.
        let abertas: Vec<&NaoConformidade> = n.ncs.iter().filter(|x| !x.encerrada).collect();
        if parte(
            &mut c[2],
            tx("no-nc_abertas"),
            abertas.len().to_string(),
            !abertas.is_empty(),
            abertas.iter().take(4).map(|x| {
                fx(
                    "no-nc",
                    &[
                        ("d", vx(&x.data)),
                        ("defeito", vx(&x.defeito)),
                        ("n", vx(&x.quantidade)),
                    ],
                )
            }),
            &fx("no-nc_total", &[("n", vx(&n.ncs.len()))]),
        ) {
            ir = Some(Ir::Tela(Tela::Nc));
        }
        // 8D abertos, cada um com o seu link.
        let atrasados = n
            .oito_d
            .iter()
            .filter(|d| !d.contencao_atrasada(&hoje).is_empty())
            .count();
        cartao(&mut c[3], |ui| {
            if cabeca(
                ui,
                tx("no-8d_abertos"),
                n.oito_d.len().to_string(),
                atrasados > 0,
            ) {
                ir = Some(Ir::Tela(Tela::OitoD));
            }
            if n.oito_d.is_empty() {
                ui.label(egui::RichText::new(tx("no-nenhum_8d")).small().weak());
            }
            for d in n.oito_d.iter().take(4) {
                let atrasado = !d.contencao_atrasada(&hoje).is_empty();
                let nome = if d.titulo.is_empty() {
                    &d.id
                } else {
                    &d.titulo
                };
                let texto = egui::RichText::new(nome).size(12.5);
                let b = ui
                    .link(if atrasado { texto.color(AMBAR) } else { texto })
                    .on_hover_text(tx("no-abrir_o_8d"));
                if b.clicked() {
                    ir = Some(Ir::OitoD(d.id.clone()));
                }
            }
        });
    });
    ui.add_space(4.0);
    ir
}

fn num(v: f64) -> String {
    utsim_idiomas::marca_decimal(&format!("{v}"))
}

/// O cabeçalho de uma parte: o título, o número e "Abrir" à direita. Devolve se "Abrir"
/// foi clicado.
fn cabeca(ui: &mut egui::Ui, titulo: &str, valor: String, alerta: bool) -> bool {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(titulo).color(ui.visuals().weak_text_color()));
        let v = egui::RichText::new(valor).strong();
        ui.label(if alerta { v.color(AMBAR) } else { v });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.link(tx("no-abrir")).clicked()
        })
        .inner
    })
    .inner
}

/// Uma parte da faixa num cartão: o cabeçalho e até quatro linhas. Devolve se "Abrir" foi
/// clicado.
fn parte(
    ui: &mut egui::Ui,
    titulo: &str,
    valor: String,
    alerta: bool,
    linhas: impl Iterator<Item = String>,
    vazio: &str,
) -> bool {
    cartao(ui, |ui| {
        let abrir = cabeca(ui, titulo, valor, alerta);
        let mut alguma = false;
        for l in linhas {
            alguma = true;
            ui.label(egui::RichText::new(l).size(12.5));
        }
        if !alguma {
            ui.label(egui::RichText::new(vazio).small().weak());
        }
        abrir
    })
}

fn cartao<R>(ui: &mut egui::Ui, dentro: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(70.0);
            dentro(ui)
        })
        .inner
}
