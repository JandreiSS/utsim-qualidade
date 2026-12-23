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
use utsim_qualidade_core::planos::LinhaControle;

use crate::app::Tela;
use crate::cep::LimitesCongelados;
use crate::comum::AMBAR;
use crate::nc::NaoConformidade;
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
    /// O Cpk real (do período do painel) e o simulado de cada característica do nó.
    pub capacidade: Vec<CapNo>,
    /// O período da capacidade real, como o painel escreve.
    pub periodo: String,
}

/// A capacidade de uma característica do nó: a real e a simulada, lado a lado.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CapNo {
    pub caracteristica: String,
    /// O Cpk das medições lançadas no período (sem LIE nem LSE, ou com menos de 2
    /// subgrupos, não há).
    pub real: Option<f64>,
    pub subgrupos: usize,
    /// O Cpk da última simulação.
    pub simulado: Option<f64>,
}

impl NoNaUnidade {
    /// O menor Cpk real do nó no período.
    pub fn menor_real(&self) -> Option<f64> {
        self.capacidade
            .iter()
            .filter_map(|c| c.real)
            .min_by(f64::total_cmp)
    }
}

/// Põe no nó o Cpk real de cada linha do plano dele entre `de` e `ate` e o simulado da
/// última simulação (`(característica, nó, Cpk)`), na ordem das linhas e depois as
/// características só simuladas.
pub fn com_capacidade(
    n: &mut NoNaUnidade,
    s: &Sessao,
    de: &str,
    ate: &str,
    simulados: &[(String, String, f64)],
) {
    let reais = crate::eficacia::capacidade_no_periodo(s, de, ate);
    let simulado = |c: &str| {
        simulados
            .iter()
            .find(|(car, obj, _)| car == c && obj == &n.no)
            .map(|x| x.2)
    };
    let mut v: Vec<CapNo> = Vec::new();
    for l in &n.controle {
        let Some(r) = reais.iter().find(|r| r.linha == l.id) else {
            continue;
        };
        v.push(CapNo {
            caracteristica: l.caracteristica.clone(),
            real: r.cpk,
            subgrupos: r.subgrupos,
            simulado: simulado(&l.caracteristica),
        });
    }
    for (car, obj, k) in simulados {
        if obj == &n.no && !v.iter().any(|c| &c.caracteristica == car) {
            v.push(CapNo {
                caracteristica: car.clone(),
                simulado: Some(*k),
                ..CapNo::default()
            });
        }
    }
    n.capacidade = v;
}

/// O que a faixa pede ao app.
#[derive(Clone, Debug, PartialEq)]
pub enum Ir {
    Tela(Tela),
    OitoD(String),
}

/// Junta o que a unidade tem do nó `no` do modelo aberto na tela Modelo, pelas regras do
/// núcleo ([`utsim_qualidade_core::no::do_no`]).
pub fn do_no(s: &Sessao, modelo: &TelaModelo, no: &str) -> NoNaUnidade {
    let Some(u) = s.unidade.as_ref() else {
        return NoNaUnidade {
            no: no.to_string(),
            ..NoNaUnidade::default()
        };
    };
    let caracteristicas: Vec<String> = modelo
        .documento()
        .and_then(|d| d.model().objects.iter().find(|o| o.name == no).cloned())
        .and_then(|o| o.quality)
        .map(|q| q.characteristics.into_iter().map(|c| c.name).collect())
        .unwrap_or_default();
    let r = utsim_qualidade_core::no::do_no(u, modelo.arquivo(), no, &caracteristicas);
    NoNaUnidade {
        no: r.no,
        postos: r.postos.into_iter().map(|p| p.nome).collect(),
        controle: r.controle,
        limites: r.limites,
        ncs: r.ncs,
        oito_d: r.oito_d,
        ..NoNaUnidade::default()
    }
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
    ui.columns(5, |c| {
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
                    &[
                        ("c", vx(&l.caracteristica)),
                        ("d", vx(&crate::datas::dt(&l.congelado_em))),
                    ],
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
                        ("d", vx(&crate::datas::dt(&x.data))),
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
        // Capacidade: a real do período ao lado da simulada.
        let menor = n.menor_real();
        cartao(&mut c[4], |ui| {
            if cabeca(
                ui,
                tx("no-capacidade"),
                menor.map_or_else(|| "–".to_string(), crate::painel::indice),
                menor.is_some_and(|k| k < crate::eficacia::CPK_MINIMO),
            ) {
                ir = Some(Ir::Tela(Tela::Cep));
            }
            if n.capacidade.is_empty() {
                ui.label(egui::RichText::new(tx("no-sem_capacidade")).small().weak());
            } else if !n.periodo.is_empty() {
                ui.label(egui::RichText::new(&n.periodo).small().weak());
            }
            for c in n.capacidade.iter().take(4) {
                let k = |x: Option<f64>| x.map_or_else(|| "–".to_string(), crate::painel::indice);
                let texto = egui::RichText::new(fx(
                    "no-cpk_real_simulado",
                    &[
                        ("c", vx(&c.caracteristica)),
                        ("real", vx(&k(c.real))),
                        ("sim", vx(&k(c.simulado))),
                    ],
                ))
                .size(12.5);
                let baixo = c.real.is_some_and(|x| x < crate::eficacia::CPK_MINIMO);
                ui.label(if baixo { texto.color(AMBAR) } else { texto });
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
