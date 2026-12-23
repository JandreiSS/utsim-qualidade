//! Ações em aberto: numa lista só, o que ainda falta fazer nos 8D (contenção, corretivas e
//! preventivas), nas não conformidades (a disposição e o encerramento) e nos itens não
//! conformes das auditorias em camadas, com prazo e responsável, e a resposta devida ao
//! cliente nas reclamações. A ação vencida sai em âmbar; "Feita" grava no registro de onde a
//! ação veio, e "Abrir" leva a ele.

use eframe::egui;
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};
use utsim_qualidade_core::oito_d::{self, OitoD};

use crate::auditorias::Auditoria;
use crate::comum::AMBAR;
use crate::nc::{self, Disposicao, NaoConformidade, TextosNc};
use crate::texto::{Nome, Texto, fx, tx, vx};

// A situação da ação e a lista das que vêm dos 8D e das NC ficam no núcleo da família (o
// simulador lê as mesmas ações). Aqui entram os textos e as das auditorias, que só este app
// grava.
use utsim_qualidade_core::acoes as nucleo;
pub use utsim_qualidade_core::acoes::{Situacao, situacao, tarefa_atrasada};

/// De onde vem uma ação.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    /// D3 de um 8D.
    Contencao,
    /// D5 e D6 de um 8D.
    Corretiva,
    /// D7 de um 8D.
    Preventiva,
    /// Uma NC aberta: decidir a disposição e encerrar.
    Disposicao,
    /// Uma reclamação: responder no prazo do cliente.
    Resposta,
    /// Um item não conforme de uma auditoria em camadas, sem NC.
    Auditoria,
}

impl Tipo {
    pub const TODOS: [Tipo; 6] = [
        Tipo::Contencao,
        Tipo::Corretiva,
        Tipo::Preventiva,
        Tipo::Disposicao,
        Tipo::Resposta,
        Tipo::Auditoria,
    ];
}

impl From<nucleo::Tipo> for Tipo {
    fn from(t: nucleo::Tipo) -> Tipo {
        match t {
            nucleo::Tipo::Contencao => Tipo::Contencao,
            nucleo::Tipo::Corretiva => Tipo::Corretiva,
            nucleo::Tipo::Preventiva => Tipo::Preventiva,
            nucleo::Tipo::Disposicao => Tipo::Disposicao,
            nucleo::Tipo::Resposta => Tipo::Resposta,
        }
    }
}

/// O registro onde a ação está gravada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Onde {
    /// A tarefa `indice` da lista do tipo da ação, no 8D `id`.
    OitoD { id: String, indice: usize },
    /// A não conformidade.
    Nc(String),
    /// O item `indice` da auditoria `id`.
    Auditoria { id: String, indice: usize },
}

impl From<nucleo::Onde> for Onde {
    fn from(o: nucleo::Onde) -> Onde {
        match o {
            nucleo::Onde::OitoD { id, indice } => Onde::OitoD { id, indice },
            nucleo::Onde::Nc(id) => Onde::Nc(id),
        }
    }
}

impl Nome for Tipo {
    fn nome(self) -> &'static str {
        match self {
            Tipo::Contencao => tx("acoes-tipo_contencao"),
            Tipo::Corretiva => tx("acoes-tipo_corretiva"),
            Tipo::Preventiva => tx("acoes-tipo_preventiva"),
            Tipo::Disposicao => tx("acoes-tipo_disposicao"),
            Tipo::Resposta => tx("acoes-tipo_resposta"),
            Tipo::Auditoria => tx("acoes-tipo_auditoria"),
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
    /// O 8D (título), a NC (data e defeito) ou a auditoria (camada e data) de onde a ação
    /// veio.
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

/// A ação de um item não conforme de auditoria: corrigir o que o auditor viu.
fn da_auditoria(a: &Auditoria, indice: usize, postos: &[Posto]) -> Acao {
    let i = &a.itens[indice];
    let c = vx(&i.nome());
    let acao = match i.observacao.trim() {
        "" => fx("acoes-corrigir_item", &[("c", c)]),
        o => fx("acoes-corrigir_item_visto", &[("c", c), ("o", vx(&o))]),
    };
    Acao {
        tipo: Tipo::Auditoria,
        onde: Onde::Auditoria {
            id: a.id.clone(),
            indice,
        },
        acao,
        responsavel: i.responsavel.clone(),
        prazo: i.prazo.clone(),
        origem: fx(
            "acoes-origem_auditoria",
            &[
                ("c", vx(&a.camada.nome())),
                ("data", vx(&crate::datas::dt(&a.data))),
            ],
        ),
        posto: nome_do_posto(postos, &a.posto),
        pode_fechar: true,
    }
}

/// As ações em aberto dos 8D abertos, das NC abertas e dos itens não conformes das
/// auditorias, pelo prazo (a mais antiga primeiro, as sem prazo no fim): as do núcleo
/// ([`utsim_qualidade_core::acoes::em_aberto`]) com o texto da ação, a origem e o nome do
/// posto, e as das auditorias.
pub fn em_aberto(
    oitos: &[OitoD],
    ncs: &[NaoConformidade],
    auditorias: &[Auditoria],
    postos: &[Posto],
) -> Vec<Acao> {
    let mut v: Vec<Acao> = nucleo::em_aberto(oitos, ncs)
        .into_iter()
        .map(|a| {
            let tipo = Tipo::from(a.tipo);
            let n = a.nc.and_then(|i| ncs.get(i));
            let acao = match (tipo, n) {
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
                tipo,
                posto: if a.posto.is_empty() {
                    String::new()
                } else {
                    nome_do_posto(postos, &a.posto)
                },
                onde: a.onde.into(),
                acao,
                responsavel: a.responsavel,
                prazo: a.prazo,
                origem,
                pode_fechar: a.pode_fechar,
            }
        })
        .collect();
    v.extend(
        crate::auditorias::sem_nc(auditorias)
            .iter()
            .map(|(a, k)| da_auditoria(a, *k, postos)),
    );
    v.sort_by(|a, b| {
        let chave = |x: &Acao| (x.prazo.trim().is_empty(), x.prazo.trim().to_string());
        chave(a).cmp(&chave(b))
    });
    v
}

/// As ações em aberto da unidade.
pub fn da_unidade(s: &Sessao) -> Vec<Acao> {
    let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
    em_aberto(
        &crate::oito_d::TelaOitoD::lista(s),
        &nc::lista(s),
        &crate::auditorias::da_unidade(s),
        &postos,
    )
}

/// Quantas estão em aberto e quantas passaram do prazo em `hoje`.
pub fn contagem(acoes: &[Acao], hoje: &str) -> (usize, usize) {
    let atrasadas = acoes
        .iter()
        .filter(|a| situacao(&a.prazo, hoje).atrasada())
        .count();
    (acoes.len(), atrasadas)
}

/// Marca a ação como feita: a tarefa do 8D fica feita, a NC fica encerrada, o item da
/// auditoria fica resolvido hoje. Devolve se gravou.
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
                Tipo::Disposicao | Tipo::Resposta | Tipo::Auditoria => None,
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
        Onde::Auditoria { id, indice } => {
            let c = crate::auditorias::COLECAO;
            let Some(mut x) = u.estado().um::<Auditoria>(c, id) else {
                return false;
            };
            let Some(i) = x.itens.get_mut(*indice).filter(|i| i.pendente()) else {
                return false;
            };
            i.resolvido_em = util::hoje();
            u.gravar(c, id, &x).map(|_| ())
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
    Auditoria(String),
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
        if todas.is_empty() {
            crate::comum::primeiro_passo_em(
                ui,
                tx("acoes-primeiro_passo"),
                &[
                    (crate::app::Tela::Nc, tx("app-nao_conformidades")),
                    (crate::app::Tela::OitoD, tx("app-8d")),
                    (crate::app::Tela::Auditorias, tx("app-auditorias")),
                ],
            );
            return None;
        }
        self.lista_ui(ui, s, &todas, &hoje)
    }

    /// As ações, com os indicadores e os filtros.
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
        let mut abrir_nc = None;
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
                                Onde::Auditoria { id, .. } => Ir::Auditoria(id.clone()),
                            });
                        }
                        if let Onde::Auditoria { id, indice } = &a.onde
                            && ui
                                .small_button(tx("auditorias-abrir_nc"))
                                .on_hover_text(tx("auditorias-abrir_nc_dica"))
                                .clicked()
                        {
                            abrir_nc = Some((id.clone(), *indice));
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
        if let Some((id, k)) = abrir_nc {
            ir = crate::auditorias::abrir_nc(s, &id, k).map(Ir::Nc);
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
