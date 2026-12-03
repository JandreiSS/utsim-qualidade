//! O painel da qualidade no Início: um cartão por assunto (não conformidades, 8D, CEP,
//! capacidade, custo da qualidade e planos), com o número que importa, uma linha de
//! detalhe e o alerta em âmbar quando pede ação. Clicar no cartão abre a tela dele.
//! "Exportar HTML e PDF" grava o painel nos relatórios da unidade, pelo gerador comum.

use eframe::egui;
use utsim_ferramentas::relatorios::{Document, Kpi, Tone};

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
    // A soma de uma lista vazia é -0,0: somar 0,0 tira o sinal.
    let v = v + 0.0;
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

    // Ações em aberto: as vencidas pedem ação.
    let acoes = crate::acoes::da_unidade(s);
    let (abertas_acoes, vencidas) = crate::acoes::contagem(&acoes, &hoje);
    v.push(Indicador {
        tela: Tela::Acoes,
        titulo: tx("painel-acoes_vencidas"),
        valor: vencidas.to_string(),
        detalhe: if abertas_acoes == 0 {
            tx("painel-nenhuma_acao_aberta").to_string()
        } else {
            fx("painel-acoes_em_aberto", &[("n", vx(&abertas_acoes))])
        },
        alerta: vencidas > 0,
    });

    // Instrumentos: calibração ou MSA vencido, ou MSA reprovado.
    let instrumentos = crate::instrumentos::da_unidade(s);
    let (vencidos, a_vencer) = crate::instrumentos::contagem(&instrumentos, &hoje);
    v.push(Indicador {
        tela: Tela::Instrumentos,
        titulo: tx("painel-instrumentos_vencidos"),
        valor: vencidos.to_string(),
        detalhe: if instrumentos.is_empty() {
            tx("painel-nenhum_instrumento").to_string()
        } else if a_vencer > 0 {
            fx("painel-instrumentos_a_vencer", &[("n", vx(&a_vencer))])
        } else {
            fx("painel-instrumentos_de", &[("n", vx(&instrumentos.len()))])
        },
        alerta: vencidos > 0,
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

/// O nome dos arquivos do painel na pasta de relatórios da unidade (sem a extensão).
pub const ARQUIVO: &str = "painel_qualidade";

/// O painel como documento: os cartões lado a lado, o que pede ação num destaque e a
/// tabela com o valor, o detalhe e a situação de cada assunto.
pub fn documento(cartoes: &[Indicador], unidade: &str, data: &str) -> Document {
    let mut doc = Document {
        title: tx("painel-painel_da_qualidade").into(),
        subtitle: fx("painel-subtitulo", &[("u", vx(&unidade)), ("d", vx(&data))]),
        app: crate::TITULO.into(),
        ..Document::default()
    };
    doc.kpis(
        cartoes
            .iter()
            .map(|c| Kpi {
                label: c.titulo.into(),
                value: c.valor.clone(),
                note: c.detalhe.clone(),
            })
            .collect(),
    );
    let alertas: Vec<String> = cartoes
        .iter()
        .filter(|c| c.alerta)
        .map(|c| format!("{}: {} ({})", c.titulo, c.valor, c.detalhe))
        .collect();
    if alertas.is_empty() {
        doc.callout(
            Tone::Ok,
            tx("painel-pede_acao"),
            tx("painel-nada_pede_acao"),
        );
    } else {
        doc.callout(Tone::Warn, tx("painel-pede_acao"), &alertas.join("; "));
    }
    doc.table(
        tx("painel-painel_da_qualidade"),
        &[
            tx("painel-assunto"),
            tx("painel-valor"),
            tx("painel-detalhe"),
            tx("painel-situacao"),
        ],
        cartoes
            .iter()
            .map(|c| {
                vec![
                    c.titulo.into(),
                    c.valor.clone(),
                    c.detalhe.clone(),
                    tx(if c.alerta {
                        "painel-situacao_atencao"
                    } else {
                        "painel-situacao_em_dia"
                    })
                    .into(),
                ]
            })
            .collect(),
        &[3.0, 1.2, 4.0, 1.4],
    );
    doc
}

/// Grava o painel em HTML e PDF nos relatórios da unidade e avisa onde ficou.
pub fn exportar(app: &mut App) -> bool {
    let cartoes = indicadores(app);
    let s = &mut app.sessao;
    let Some(u) = s.unidade.as_ref() else {
        return false;
    };
    let data = utsim_estudo::hoje();
    let doc = documento(&cartoes, &u.manifesto.nome, &data);
    let id = crate::identidade();
    let t = utsim_estudo::relatorio::modelo_do_app(&id);
    let emitido = format!("{}, {data}", u.autor());
    let pdf = utsim_estudo::relatorio::pdf(&doc, &t, &emitido);
    let html = utsim_estudo::relatorio::html(&doc, &t, &emitido);
    let r = u
        .gravar_relatorio(&format!("{ARQUIVO}.pdf"), &pdf)
        .and_then(|_| u.gravar_relatorio(&format!("{ARQUIVO}.html"), html.as_bytes()));
    match r {
        Ok(p) => {
            let pasta = p
                .parent()
                .map(|d| d.display().to_string())
                .unwrap_or_default();
            s.avisar(fx("painel-exportado_em", &[("p", vx(&pasta))]));
            true
        }
        Err(e) => {
            s.falhar(e.to_string());
            false
        }
    }
}

/// O que o clique no painel pede.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Acao {
    /// Abrir a tela do cartão.
    Ir(Tela),
    /// Gravar o painel em HTML e PDF.
    Exportar,
}

/// Desenha o painel. Devolve o que foi pedido: a tela do cartão clicado ou a exportação.
pub fn mostrar(ui: &mut egui::Ui, cartoes: &[Indicador]) -> Option<Acao> {
    let mut ir = None;
    ui.add_space(24.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(tx("painel-painel_da_qualidade").to_uppercase())
                .size(12.0)
                .strong()
                .color(ui.visuals().weak_text_color()),
        );
        if ui
            .small_button(tx("painel-exportar"))
            .on_hover_text(tx("painel-exportar_dica"))
            .clicked()
        {
            ir = Some(Acao::Exportar);
        }
    });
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
                    ir = Some(Acao::Ir(c.tela));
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
