//! O painel da qualidade no Início: um cartão por assunto (não conformidades, 8D, CEP,
//! capacidade, custo da qualidade e planos), com o número que importa, uma linha de
//! detalhe e o alerta em âmbar quando pede ação. Clicar no cartão abre a tela dele.

use eframe::egui;

use crate::app::{App, Tela};
use crate::comum::AMBAR;
use crate::nc::{self, Disposicao};
use crate::oito_d::TelaOitoD;
use crate::texto::{fx, tx, vx};

/// O Cpk mínimo aceito no painel (o usual para processo existente).
pub const CPK_MINIMO: f64 = 1.33;

/// Um cartão do painel.
#[derive(Clone, Debug, PartialEq)]
pub struct Indicador {
    pub tela: Tela,
    pub titulo: &'static str,
    pub valor: String,
    pub detalhe: String,
    /// Pede ação: o número sai em âmbar.
    pub alerta: bool,
}

fn dinheiro(v: f64) -> String {
    utsim_idiomas::marca_decimal(&format!("{v:.2}"))
}

/// Os cartões do painel, do que está na unidade e do que as telas já calcularam nesta
/// sessão (a simulação e o custo só aparecem depois de rodar).
pub fn indicadores(app: &App) -> Vec<Indicador> {
    let s = &app.sessao;
    let mut v = Vec::new();

    // Não conformidades.
    let ncs = nc::lista(s);
    let abertas: Vec<_> = ncs.iter().filter(|n| !n.encerrada).collect();
    let sem_disposicao = abertas
        .iter()
        .filter(|n| n.disposicao == Disposicao::Pendente)
        .count();
    let pecas: u32 = abertas.iter().map(|n| n.quantidade).sum();
    v.push(Indicador {
        tela: Tela::Nc,
        titulo: tx("painel-nc_abertas"),
        valor: abertas.len().to_string(),
        detalhe: if ncs.is_empty() {
            tx("painel-nenhuma_nc").to_string()
        } else if sem_disposicao > 0 {
            fx("painel-nc_sem_disposicao", &[("n", vx(&sem_disposicao))])
        } else {
            fx("painel-nc_pecas", &[("n", vx(&pecas))])
        },
        alerta: sem_disposicao > 0,
    });

    // 8D.
    let hoje = utsim_posto_ui::util::hoje();
    let oito: Vec<_> = TelaOitoD::lista(s)
        .into_iter()
        .filter(|d| d.encerrado_em.is_empty())
        .collect();
    let atrasados = oito
        .iter()
        .filter(|d| !d.contencao_atrasada(&hoje).is_empty())
        .count();
    v.push(Indicador {
        tela: Tela::OitoD,
        titulo: tx("painel-8d_abertos"),
        valor: oito.len().to_string(),
        detalhe: if atrasados > 0 {
            fx("painel-8d_atrasados", &[("n", vx(&atrasados))])
        } else {
            tx("painel-8d_em_dia").to_string()
        },
        alerta: atrasados > 0,
    });

    // CEP.
    let congelados = crate::cep::TelaCep::congelados(s).len();
    let sinais = app.cep.cartoes.iter().filter(|c| !c.tratado).count();
    v.push(Indicador {
        tela: Tela::Cep,
        titulo: tx("painel-cep"),
        valor: congelados.to_string(),
        detalhe: if sinais > 0 {
            fx("painel-cep_sinais", &[("n", vx(&sinais))])
        } else {
            tx("painel-cep_caracteristicas").to_string()
        },
        alerta: sinais > 0,
    });

    // Capacidade simulada: o menor Cpk da última simulação.
    let menor = app.simulacao.trabalho.ok().and_then(|r| {
        r.capacidades
            .iter()
            .filter_map(|c| c.capacidade.as_ref().map(|k| (c, k.cpk.value)))
            .filter(|(_, k)| k.is_finite())
            .min_by(|a, b| a.1.total_cmp(&b.1))
    });
    v.push(match menor {
        Some((c, k)) => Indicador {
            tela: Tela::Simulacao,
            titulo: tx("painel-menor_cpk"),
            valor: utsim_idiomas::marca_decimal(&format!("{k:.2}")),
            detalhe: fx(
                "painel-cpk_de",
                &[("c", vx(&c.caracteristica)), ("o", vx(&c.objeto))],
            ),
            alerta: k < CPK_MINIMO,
        },
        None => Indicador {
            tela: Tela::Simulacao,
            titulo: tx("painel-menor_cpk"),
            valor: "–".into(),
            detalhe: tx("painel-rode_a_simulacao").to_string(),
            alerta: false,
        },
    });

    // Custo da qualidade: o último cálculo, ou o que já está lançado.
    v.push(match app.custos.trabalho.ok() {
        Some(r) => Indicador {
            tela: Tela::Custos,
            titulo: tx("painel-custo_da_qualidade"),
            valor: dinheiro(r.total),
            detalhe: fx("painel-custo_modelo", &[("m", vx(&r.modelo))]),
            alerta: false,
        },
        None => {
            let lancado: f64 = crate::custos::TelaCustos::com_nc(s)
                .iter()
                .map(|l| l.valor)
                .sum();
            Indicador {
                tela: Tela::Custos,
                titulo: tx("painel-custo_da_qualidade"),
                valor: dinheiro(lancado),
                detalhe: tx("painel-custo_lancado").to_string(),
                alerta: false,
            }
        }
    });

    // Planos.
    let (controle, inspecao) = s.unidade.as_ref().map_or((0, 0), |u| {
        let e = u.estado();
        (
            e.lista::<serde_json::Value>(utsim_qualidade_core::planos::CONTROLE)
                .len(),
            e.lista::<serde_json::Value>(utsim_qualidade_core::planos::INSPECAO)
                .len(),
        )
    });
    v.push(Indicador {
        tela: Tela::Planos,
        titulo: tx("painel-planos"),
        valor: (controle + inspecao).to_string(),
        detalhe: fx(
            "painel-planos_detalhe",
            &[("c", vx(&controle)), ("i", vx(&inspecao))],
        ),
        alerta: false,
    });
    v
}

/// Desenha o painel. Devolve a tela do cartão clicado.
pub fn mostrar(ui: &mut egui::Ui, cartoes: &[Indicador]) -> Option<Tela> {
    let mut ir = None;
    ui.add_space(24.0);
    ui.label(
        egui::RichText::new(tx("painel-painel_da_qualidade").to_uppercase())
            .size(12.0)
            .strong()
            .color(ui.visuals().weak_text_color()),
    );
    ui.add_space(6.0);
    // Quantos cartões cabem por linha, com a largura repartida entre eles.
    let espaco = 10.0;
    let margem = 2.0 * 10.0 + 2.0;
    let largura = ui.available_width().max(200.0);
    let por_linha = (((largura + espaco) / (150.0 + margem + espaco)).floor() as usize).clamp(1, 6);
    let interna = (largura - espaco * (por_linha - 1) as f32) / por_linha as f32 - margem;
    for linha in cartoes.chunks(por_linha) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = espaco;
            for c in linha {
                if cartao(ui, c, interna).clicked() {
                    ir = Some(c.tela);
                }
            }
        });
        ui.add_space(espaco);
    }
    ir
}

fn cartao(ui: &mut egui::Ui, c: &Indicador, largura: f32) -> egui::Response {
    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(largura);
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(c.titulo)
                        .small()
                        .color(ui.visuals().weak_text_color()),
                );
                let valor = egui::RichText::new(&c.valor).size(22.0).strong();
                ui.label(if c.alerta { valor.color(AMBAR) } else { valor });
                let cor = if c.alerta {
                    AMBAR
                } else {
                    ui.visuals().weak_text_color()
                };
                ui.label(egui::RichText::new(&c.detalhe).small().color(cor));
            });
        })
        .response
        .interact(egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tx("painel-abrir_a_tela"))
}
