//! Ações em aberto: numa lista só, o que ainda falta fazer nos 8D (contenção, corretivas e
//! preventivas) e nas não conformidades (a disposição e o encerramento), com prazo e
//! responsável, e a resposta devida ao cliente nas reclamações. A ação vencida sai em âmbar; "Feita" grava no 8D ou encerra a NC, e "Abrir"
//! leva ao registro de onde a ação veio.

use eframe::egui;
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};
use utsim_qualidade_core::oito_d::{self, OitoD};

use crate::comum::AMBAR;
use crate::nc::{self, Disposicao, NaoConformidade, TextosNc};
use crate::texto::{Nome, Texto, fx, tx, vx};

// O tipo, o lugar e a situação da ação, e a lista das ações em aberto, ficam no núcleo da
// família (o simulador lê as mesmas ações); os textos ficam aqui.
pub use utsim_qualidade_core::acoes::{Onde, Situacao, Tipo, situacao, tarefa_atrasada};

impl Nome for Tipo {
    fn nome(self) -> &'static str {
        match self {
            Tipo::Contencao => tx("acoes-tipo_contencao"),
            Tipo::Corretiva => tx("acoes-tipo_corretiva"),
            Tipo::Preventiva => tx("acoes-tipo_preventiva"),
            Tipo::Disposicao => tx("acoes-tipo_disposicao"),
            Tipo::Resposta => tx("acoes-tipo_resposta"),
        }
    }
}

impl Texto for Situacao {
    fn texto(self) -> String {
        match self {
            Situacao::Atrasada(n) => fx("acoes-atrasada_ha", &[("n", vx(&n))]),
            Situacao::VenceHoje => tx("acoes-vence_hoje").into(),
            Situacao::NoPrazo(n) => fx("acoes-vence_em", &[("n", vx(&n))]),
            Situacao::SemPrazo => tx("acoes-sem_prazo").into(),
        }
    }
}

/// Uma ação em aberto.
#[derive(Clone, Debug, PartialEq)]
pub struct Acao {
    pub tipo: Tipo,
    pub onde: Onde,
    /// O que fazer.
    pub acao: String,
    pub responsavel: String,
    /// `AAAA-MM-DD`, ou vazio.
    pub prazo: String,
    /// O 8D (título) ou a NC (data e defeito) de onde a ação veio.
    pub origem: String,
    /// O nome do posto, se houver.
    pub posto: String,
    /// "Feita" pode ser marcada já (a NC só encerra com a disposição decidida).
    pub pode_fechar: bool,
}

fn nome_do_posto(postos: &[Posto], id: &str) -> String {
    postos
        .iter()
        .find(|p| p.id == id)
        .map_or_else(|| id.to_string(), |p| p.nome.clone())
}

/// As ações em aberto dos 8D abertos e das NC abertas, pelo prazo (a mais antiga primeiro,
/// as sem prazo no fim): as do núcleo ([`utsim_qualidade_core::acoes::em_aberto`]) com o
/// texto da ação, a origem e o nome do posto.
pub fn em_aberto(oitos: &[OitoD], ncs: &[NaoConformidade], postos: &[Posto]) -> Vec<Acao> {
    utsim_qualidade_core::acoes::em_aberto(oitos, ncs)
        .into_iter()
        .map(|a| {
            let n = a.nc.and_then(|i| ncs.get(i));
            let acao = match (a.tipo, n) {
                (Tipo::Disposicao, Some(n)) if n.disposicao == Disposicao::Pendente => fx(
                    "acoes-decidir_disposicao",
                    &[("d", vx(&n.defeito)), ("n", vx(&n.quantidade))],
                ),
                (Tipo::Disposicao, Some(n)) => fx(
                    "acoes-executar_disposicao",
                    &[
                        ("disp", vx(&n.disposicao.nome())),
                        ("d", vx(&n.defeito)),
                        ("n", vx(&n.quantidade)),
                    ],
                ),
                (Tipo::Resposta, Some(n)) => fx(
                    "acoes-responder_cliente",
                    &[("c", vx(&n.origem_por_extenso()))],
                ),
                _ if a.tarefa.trim().is_empty() => tx("acoes-sem_descricao").into(),
                _ => a.tarefa.clone(),
            };
            let origem = match n {
                Some(n) => fx(
                    "acoes-origem_nc",
                    &[
                        ("data", vx(&crate::datas::dt(&n.data))),
                        ("d", vx(&n.defeito)),
                    ],
                ),
                None => fx("acoes-origem_8d", &[("t", vx(&a.titulo))]),
            };
            Acao {
                tipo: a.tipo,
                posto: if a.posto.is_empty() {
                    String::new()
                } else {
                    nome_do_posto(postos, &a.posto)
                },
                onde: a.onde,
                acao,
                responsavel: a.responsavel,
                prazo: a.prazo,
                origem,
                pode_fechar: a.pode_fechar,
            }
        })
        .collect()
}

/// As ações em aberto da unidade.
pub fn da_unidade(s: &Sessao) -> Vec<Acao> {
    let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
    em_aberto(&crate::oito_d::TelaOitoD::lista(s), &nc::lista(s), &postos)
}

/// Quantas estão em aberto e quantas passaram do prazo em `hoje`.
pub fn contagem(acoes: &[Acao], hoje: &str) -> (usize, usize) {
    let atrasadas = acoes
        .iter()
        .filter(|a| situacao(&a.prazo, hoje).atrasada())
        .count();
    (acoes.len(), atrasadas)
}

/// Marca a ação como feita: a tarefa do 8D fica feita, a NC fica encerrada. Devolve se
/// gravou.
pub fn marcar_feita(s: &mut Sessao, a: &Acao) -> bool {
    let Some(u) = s.unidade.as_mut() else {
        return false;
    };
    let r = match &a.onde {
        Onde::OitoD { id, indice } => {
            let Some(mut d) = u.estado().um::<OitoD>(oito_d::COLECAO, id) else {
                return false;
            };
            let t = match a.tipo {
                Tipo::Contencao => d.contencao.get_mut(*indice),
                Tipo::Corretiva => d.acoes.get_mut(*indice).map(|x| &mut x.tarefa),
                Tipo::Preventiva => d.prevencao.acoes.get_mut(*indice),
                Tipo::Disposicao | Tipo::Resposta => None,
            };
            let Some(t) = t else {
                return false;
            };
            t.feita = true;
            u.gravar(oito_d::COLECAO, id, &d).map(|_| ())
        }
        Onde::Nc(id) => {
            let Some(mut n) = u.estado().um::<NaoConformidade>(nc::COLECAO, id) else {
                return false;
            };
            if a.tipo == Tipo::Resposta {
                n.respondida_em = util::hoje();
            } else if n.disposicao == Disposicao::Pendente {
                s.falhar(tx("nc-decida_a_disposicao_antes"));
                return false;
            } else {
                n.encerrada = true;
            }
            u.gravar(nc::COLECAO, id, &n).map(|_| ())
        }
    };
    let ok = r.is_ok();
    s.resultado(r, tx("acoes-acao_feita"));
    ok
}

/// O que a tela pede ao app.
#[derive(Clone, Debug, PartialEq)]
pub enum Ir {
    OitoD(String),
    Nc(String),
}

#[derive(Default)]
pub struct TelaAcoes {
    /// Só as deste responsável (vazio: todos).
    pub responsavel: String,
    pub so_atrasadas: bool,
    /// Só deste tipo (`None`: todos).
    pub tipo: Option<Tipo>,
}

impl TelaAcoes {
    /// As ações que passam pelos filtros.
    pub fn filtrar(&self, acoes: &[Acao], hoje: &str) -> Vec<Acao> {
        acoes
            .iter()
            .filter(|a| self.responsavel.is_empty() || a.responsavel.trim() == self.responsavel)
            .filter(|a| !self.so_atrasadas || situacao(&a.prazo, hoje).atrasada())
            .filter(|a| self.tipo.is_none_or(|t| t == a.tipo))
            .cloned()
            .collect()
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) -> Option<Ir> {
        // Sem unidade o app volta ao Início (`App::telas`).
        s.unidade.as_ref()?;
        crate::comum::cabecalho(ui, tx("acoes-titulo"), tx("acoes-explicacao"), None);
        let hoje = util::hoje();
        let todas = da_unidade(s);
        let auditoria = crate::auditorias::sem_nc(&crate::auditorias::da_unidade(s));
        if todas.is_empty() && auditoria.is_empty() {
            crate::comum::primeiro_passo_em(
                ui,
                tx("acoes-primeiro_passo"),
                &[
                    (crate::app::Tela::Nc, tx("app-nao_conformidades")),
                    (crate::app::Tela::OitoD, tx("app-8d")),
                ],
            );
            return None;
        }
        let mut ir = None;
        if !todas.is_empty() {
            ir = self.lista_ui(ui, s, &todas, &hoje);
        }
        if !auditoria.is_empty() {
            ui.add_space(10.0);
            ir = ir.or(auditoria_ui(ui, s, &auditoria));
        }
        ir
    }

    /// As ações dos 8D e das NC, com os indicadores e os filtros.
    fn lista_ui(
        &mut self,
        ui: &mut egui::Ui,
        s: &mut Sessao,
        todas: &[Acao],
        hoje: &str,
    ) -> Option<Ir> {
        let hoje = hoje.to_string();
        self.indicadores(ui, todas, &hoje);
        ui.add_space(6.0);
        self.filtros(ui, todas);
        ui.add_space(4.0);
        let lista = self.filtrar(todas, &hoje);
        if lista.is_empty() {
            ui.weak(tx("acoes-nenhuma_com_filtro"));
            return None;
        }
        let mut ir = None;
        let mut feita = None;
        egui::Grid::new("acoes_em_aberto")
            .striped(true)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    "",
                    tx("acoes-prazo"),
                    tx("acoes-situacao"),
                    tx("acoes-responsavel"),
                    tx("acoes-acao"),
                    tx("acoes-posto"),
                    tx("acoes-origem"),
                    tx("acoes-tipo"),
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for (k, a) in lista.iter().enumerate() {
                    let sit = situacao(&a.prazo, &hoje);
                    ui.horizontal(|ui| {
                        let b = ui
                            .add_enabled(
                                a.pode_fechar,
                                egui::Button::new(match a.tipo {
                                    Tipo::Disposicao => tx("acoes-encerrar_nc"),
                                    Tipo::Resposta => tx("acoes-respondida"),
                                    _ => tx("acoes-feita"),
                                })
                                .small(),
                            )
                            .on_disabled_hover_text(tx("nc-decida_a_disposicao_antes"));
                        if b.clicked() {
                            feita = Some(k);
                        }
                        if ui
                            .small_button(tx("acoes-abrir"))
                            .on_hover_text(tx("acoes-abrir_dica"))
                            .clicked()
                        {
                            ir = Some(match &a.onde {
                                Onde::OitoD { id, .. } => Ir::OitoD(id.clone()),
                                Onde::Nc(id) => Ir::Nc(id.clone()),
                            });
                        }
                    });
                    ui.label(if a.prazo.trim().is_empty() {
                        "–".to_string()
                    } else {
                        crate::datas::dt(&a.prazo)
                    });
                    match sit {
                        Situacao::Atrasada(_) => {
                            ui.label(egui::RichText::new(sit.texto()).color(AMBAR).strong());
                        }
                        Situacao::VenceHoje => {
                            ui.colored_label(AMBAR, sit.texto());
                        }
                        Situacao::SemPrazo => {
                            ui.colored_label(AMBAR, sit.texto());
                        }
                        Situacao::NoPrazo(_) => {
                            ui.label(sit.texto());
                        }
                    }
                    if a.responsavel.trim().is_empty() {
                        ui.colored_label(AMBAR, tx("acoes-sem_responsavel"));
                    } else {
                        ui.label(&a.responsavel);
                    }
                    ui.label(&a.acao);
                    ui.label(&a.posto);
                    ui.label(&a.origem);
                    ui.label(a.tipo.nome());
                    ui.end_row();
                }
            });
        if let Some(k) = feita {
            marcar_feita(s, &lista[k]);
        }
        ir
    }

    fn indicadores(&self, ui: &mut egui::Ui, todas: &[Acao], hoje: &str) {
        let (abertas, atrasadas) = contagem(todas, hoje);
        let semana = todas
            .iter()
            .filter(|a| {
                matches!(
                    situacao(&a.prazo, hoje),
                    Situacao::VenceHoje | Situacao::NoPrazo(1..=7)
                )
            })
            .count();
        let sem_dono = todas
            .iter()
            .filter(|a| a.responsavel.trim().is_empty() || a.prazo.trim().is_empty())
            .count();
        ui.horizontal(|ui| {
            for (rotulo, valor, alerta) in [
                (tx("acoes-em_aberto"), abertas, false),
                (tx("acoes-atrasadas"), atrasadas, atrasadas > 0),
                (tx("acoes-nos_proximos_7_dias"), semana, false),
                (tx("acoes-sem_prazo_ou_responsavel"), sem_dono, sem_dono > 0),
            ] {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(rotulo)
                                .small()
                                .color(ui.visuals().weak_text_color()),
                        );
                        let t = egui::RichText::new(valor.to_string()).size(18.0).strong();
                        ui.label(if alerta { t.color(AMBAR) } else { t });
                    });
                });
            }
        });
    }

    fn filtros(&mut self, ui: &mut egui::Ui, todas: &[Acao]) {
        let mut pessoas: Vec<String> = todas
            .iter()
            .map(|a| a.responsavel.trim().to_string())
            .filter(|r| !r.is_empty())
            .collect();
        pessoas.sort();
        pessoas.dedup();
        ui.horizontal_wrapped(|ui| {
            ui.label(tx("acoes-responsavel"));
            let nome = if self.responsavel.is_empty() {
                tx("acoes-todos").to_string()
            } else {
                self.responsavel.clone()
            };
            egui::ComboBox::from_id_salt("acoes_responsavel")
                .selected_text(nome)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.responsavel, String::new(), tx("acoes-todos"));
                    for p in &pessoas {
                        ui.selectable_value(&mut self.responsavel, p.clone(), p);
                    }
                });
            ui.label(tx("acoes-tipo"));
            ui.selectable_value(&mut self.tipo, None, tx("acoes-todos"));
            for t in Tipo::TODOS {
                ui.selectable_value(&mut self.tipo, Some(t), t.nome());
            }
            ui.checkbox(&mut self.so_atrasadas, tx("acoes-so_as_atrasadas"));
        });
    }
}

/// Os itens não conformes das auditorias em camadas que ainda não viraram NC: a data, o
/// posto, a camada, o item e a observação, com "Abrir NC" (grava a NC ligada ao item e a
/// abre no formulário).
fn auditoria_ui(
    ui: &mut egui::Ui,
    s: &mut Sessao,
    itens: &[(crate::auditorias::Auditoria, usize)],
) -> Option<Ir> {
    let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.strong(tx("acoes-auditoria_sem_nc"));
        ui.colored_label(AMBAR, itens.len().to_string());
    });
    ui.weak(tx("acoes-auditoria_sem_nc_dica"));
    let mut abrir = None;
    egui::Grid::new("acoes_auditoria_sem_nc")
        .striped(true)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            for c in [
                tx("auditorias-data"),
                tx("auditorias-posto"),
                tx("auditorias-camada"),
                tx("auditorias-item"),
                tx("auditorias-observacao"),
                "",
            ] {
                ui.strong(c);
            }
            ui.end_row();
            for (a, k) in itens {
                let i = &a.itens[*k];
                ui.label(crate::datas::dt(&a.data));
                ui.label(nome_do_posto(&postos, &a.posto));
                ui.label(a.camada.nome());
                ui.colored_label(AMBAR, i.nome());
                ui.label(&i.observacao);
                if ui
                    .small_button(tx("auditorias-abrir_nc"))
                    .on_hover_text(tx("auditorias-abrir_nc_dica"))
                    .clicked()
                {
                    abrir = Some((a.id.clone(), *k));
                }
                ui.end_row();
            }
        });
    let (id, k) = abrir?;
    crate::auditorias::abrir_nc(s, &id, k).map(Ir::Nc)
}
