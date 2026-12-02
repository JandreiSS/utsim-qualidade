//! Registro de não conformidades (RNC): o que saiu fora do especificado, onde, quanto, o
//! que se fez com as peças e quanto custou. Cada NC fica na unidade (coleção [`COLECAO`]).
//! O Pareto das NC sai daqui, o custo entra no Custo da qualidade como falha interna ou
//! externa, e a NC abre um 8D que fica ligado a ela.
//!
//! Funciona avulso (posto, nó e defeito digitados) e no projeto (nó, característica e
//! defeito saem dos menus do modelo).

use std::collections::BTreeMap;

use eframe::egui;
use egui_plot::{Bar, BarChart, Plot};
use serde::{Deserialize, Serialize};
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};
use utsim_qualidade_core::custos::{Categoria, Lancamento};
use utsim_qualidade_core::oito_d::{OitoD, Problema};

use crate::comum::{AMBAR, VERMELHO};
use crate::projeto::Projeto;
use crate::texto::{dx, fx, tx, vx};

/// A coleção das não conformidades na unidade.
pub const COLECAO: &str = "nao_conformidades";

/// Onde a não conformidade foi encontrada.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origem {
    /// Na própria fábrica (inspeção, processo).
    #[default]
    Interna,
    /// Reclamação ou devolução do cliente.
    Cliente,
    /// Material recebido do fornecedor.
    Fornecedor,
}

impl Origem {
    pub const TODAS: [Origem; 3] = [Origem::Interna, Origem::Cliente, Origem::Fornecedor];

    pub fn nome(self) -> &'static str {
        match self {
            Origem::Interna => tx("nc-origem_interna"),
            Origem::Cliente => tx("nc-origem_cliente"),
            Origem::Fornecedor => tx("nc-origem_fornecedor"),
        }
    }
}

/// O que se fez com as peças não conformes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Disposicao {
    /// Ainda sem decisão.
    #[default]
    Pendente,
    Refugo,
    Retrabalho,
    /// Usar como está, com a concessão do cliente ou da engenharia.
    Concessao,
    /// Devolver ao fornecedor.
    Devolucao,
}

impl Disposicao {
    pub const TODAS: [Disposicao; 5] = [
        Disposicao::Pendente,
        Disposicao::Refugo,
        Disposicao::Retrabalho,
        Disposicao::Concessao,
        Disposicao::Devolucao,
    ];

    pub fn nome(self) -> &'static str {
        match self {
            Disposicao::Pendente => tx("nc-disposicao_pendente"),
            Disposicao::Refugo => tx("nc-disposicao_refugo"),
            Disposicao::Retrabalho => tx("nc-disposicao_retrabalho"),
            Disposicao::Concessao => tx("nc-disposicao_concessao"),
            Disposicao::Devolucao => tx("nc-disposicao_devolucao"),
        }
    }
}

/// Uma não conformidade.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NaoConformidade {
    #[serde(default)]
    pub id: String,
    /// `AAAA-MM-DD`.
    #[serde(default)]
    pub data: String,
    /// O posto da unidade (id), se houver.
    #[serde(default)]
    pub posto: String,
    /// O nó do modelo, se houver.
    #[serde(default)]
    pub objeto: String,
    /// A característica fora da especificação, se for medida.
    #[serde(default)]
    pub caracteristica: String,
    /// O tipo de defeito (rebarba, risco, diâmetro fora...).
    pub defeito: String,
    #[serde(default)]
    pub descricao: String,
    /// Peças não conformes.
    #[serde(default)]
    pub quantidade: u32,
    #[serde(default)]
    pub origem: Origem,
    #[serde(default)]
    pub disposicao: Disposicao,
    /// O custo da não conformidade (peças, retrabalho, frete, garantia).
    #[serde(default)]
    pub custo: f64,
    #[serde(default)]
    pub encerrada: bool,
    /// O 8D aberto a partir desta NC.
    #[serde(default)]
    pub oito_d: Option<String>,
    #[serde(default)]
    pub autor: String,
}

impl NaoConformidade {
    /// Pronta para gravar: tem defeito, data e quantidade.
    pub fn valida(&self) -> Result<(), &'static str> {
        if self.defeito.trim().is_empty() {
            return Err(tx("nc-informe_o_defeito"));
        }
        if self.quantidade == 0 {
            return Err(tx("nc-informe_a_quantidade"));
        }
        if !self.custo.is_finite() || self.custo < 0.0 {
            return Err(tx("nc-custo_invalido"));
        }
        Ok(())
    }

    /// Onde aconteceu, para ler: o posto e o nó.
    pub fn onde(&self, postos: &[Posto]) -> String {
        let posto = nome_do_posto(postos, &self.posto);
        match (posto.is_empty(), self.objeto.is_empty()) {
            (false, false) => format!("{posto} · {}", self.objeto),
            (false, true) => posto,
            (true, false) => self.objeto.clone(),
            (true, true) => String::new(),
        }
    }
}

fn nome_do_posto(postos: &[Posto], id: &str) -> String {
    postos
        .iter()
        .find(|p| p.id == id)
        .map_or(id.to_string(), |p| p.nome.clone())
}

/// As NC gravadas na unidade, das mais novas para as mais antigas.
pub fn lista(s: &Sessao) -> Vec<NaoConformidade> {
    let mut v: Vec<NaoConformidade> = s
        .unidade
        .as_ref()
        .map(|u| u.estado().lista(COLECAO))
        .unwrap_or_default();
    v.sort_by(|a, b| b.data.cmp(&a.data).then(b.id.cmp(&a.id)));
    v
}

/// Por onde agrupar o Pareto.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Por {
    #[default]
    Defeito,
    Posto,
    Origem,
}

/// O Pareto das peças não conformes: a soma das quantidades por grupo, da maior para a
/// menor (empate pelo nome).
pub fn pareto(ncs: &[NaoConformidade], por: Por, postos: &[Posto]) -> Vec<(String, f64)> {
    let mut soma: BTreeMap<String, f64> = BTreeMap::new();
    for n in ncs {
        let chave = match por {
            Por::Defeito => n.defeito.trim().to_string(),
            Por::Posto => {
                let o = n.onde(postos);
                if o.is_empty() { "?".into() } else { o }
            }
            Por::Origem => n.origem.nome().to_string(),
        };
        *soma.entry(chave).or_default() += f64::from(n.quantidade);
    }
    let mut v: Vec<(String, f64)> = soma.into_iter().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

/// O custo das NC como lançamentos do Custo da qualidade: a reclamação do cliente é falha
/// externa, o resto é falha interna. NC sem custo não entra.
pub fn lancamentos(ncs: &[NaoConformidade], postos: &[Posto]) -> Vec<Lancamento> {
    ncs.iter()
        .filter(|n| n.custo > 0.0 && n.custo.is_finite())
        .map(|n| Lancamento {
            id: format!("nc:{}", n.id),
            categoria: Some(if n.origem == Origem::Cliente {
                Categoria::FalhaExterna
            } else {
                Categoria::FalhaInterna
            }),
            descricao: fx(
                "nc-lancamento",
                &[("data", vx(&n.data)), ("defeito", vx(&n.defeito))],
            ),
            valor: n.custo,
            posto: nome_do_posto(postos, &n.posto),
        })
        .collect()
}

/// O 8D que nasce da NC: título, posto e o problema (o quê, onde, quando, quanto) já
/// preenchidos. O id vem pronto para a NC poder apontar para ele.
pub fn oito_d_da_nc(n: &NaoConformidade, postos: &[Posto]) -> OitoD {
    let mut o_que = n.defeito.clone();
    if !n.caracteristica.is_empty() {
        o_que = format!("{o_que} ({})", n.caracteristica);
    }
    if !n.descricao.trim().is_empty() {
        o_que = format!("{o_que}: {}", n.descricao.trim());
    }
    OitoD {
        id: utsim_posto::pasta::novo_id(),
        titulo: fx("nc-titulo_do_8d", &[("defeito", vx(&n.defeito))]),
        posto: n.posto.clone(),
        origem: "nc".into(),
        aberto_em: util::hoje(),
        problema: Problema {
            o_que,
            onde: n.onde(postos),
            quando: n.data.clone(),
            quanto: fx(
                "nc-quanto",
                &[("n", vx(&n.quantidade)), ("origem", vx(&n.origem.nome()))],
            ),
            como_percebido: String::new(),
        },
        ..OitoD::default()
    }
}

/// O que a tela pede ao app.
#[derive(Clone, Debug, PartialEq)]
pub enum Pedido {
    /// Abrir este 8D na tela 8D (novo, ainda não gravado, ligado à NC `nc`).
    NovoOitoD { nc: String, d: Box<OitoD> },
    /// Abrir o 8D gravado com este id.
    AbrirOitoD(String),
}

pub struct TelaNc {
    /// A NC em edição no formulário (id vazio: nova).
    pub nova: NaoConformidade,
    pub por: Por,
    pub so_abertas: bool,
}

impl Default for TelaNc {
    fn default() -> Self {
        TelaNc {
            nova: NaoConformidade {
                data: util::hoje(),
                quantidade: 1,
                ..NaoConformidade::default()
            },
            por: Por::Defeito,
            so_abertas: false,
        }
    }
}

impl TelaNc {
    /// Grava a NC do formulário. Devolve se gravou.
    pub fn registrar(&mut self, s: &mut Sessao) -> bool {
        if let Err(e) = self.nova.valida() {
            s.falhar(e);
            return false;
        }
        if self.nova.data.trim().is_empty() {
            self.nova.data = util::hoje();
        }
        if self.nova.autor.is_empty() {
            self.nova.autor = s.config.autor.clone();
        }
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let n = self.nova.clone();
        match u.gravar(COLECAO, &n.id, &n) {
            Ok(_) => {
                s.mudou();
                s.avisar(if n.id.is_empty() {
                    tx("nc-nc_registrada")
                } else {
                    tx("nc-nc_gravada")
                });
                self.limpar();
                true
            }
            Err(e) => {
                s.falhar(e.to_string());
                false
            }
        }
    }

    /// Volta o formulário para uma NC nova, guardando o posto e o nó (a próxima costuma
    /// ser do mesmo lugar).
    pub fn limpar(&mut self) {
        self.nova = NaoConformidade {
            posto: self.nova.posto.clone(),
            objeto: self.nova.objeto.clone(),
            origem: self.nova.origem,
            data: util::hoje(),
            quantidade: 1,
            ..NaoConformidade::default()
        };
    }

    /// Grava uma NC como está (encerrar, reabrir, ligar ao 8D).
    pub fn regravar(s: &mut Sessao, n: &NaoConformidade, aviso: &str) {
        if let Some(u) = s.unidade.as_mut() {
            let r = u.gravar(COLECAO, &n.id, n).map(|_| ());
            s.resultado(r, aviso);
        }
    }

    pub fn remover(&mut self, s: &mut Sessao, id: &str) {
        if let Some(u) = s.unidade.as_mut() {
            let r = u.remover(COLECAO, id);
            s.resultado(r, tx("nc-nc_removida"));
        }
        if self.nova.id == id {
            self.limpar();
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao, projeto: &Projeto) -> Option<Pedido> {
        if s.unidade.is_none() {
            ui.label(tx("nc-abra_uma_unidade"));
            return None;
        }
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let todas = lista(s);
        let oito_ds: Vec<String> = crate::oito_d::TelaOitoD::lista(s)
            .into_iter()
            .map(|d| d.id)
            .collect();
        ui.heading(tx("nc-nao_conformidades"));
        ui.label(egui::RichText::new(tx("nc-explicacao")).color(ui.visuals().weak_text_color()));
        ui.add_space(4.0);
        self.indicadores(ui, &todas);
        ui.add_space(6.0);
        self.formulario(ui, s, &postos, projeto);
        ui.add_space(8.0);
        if todas.is_empty() {
            ui.weak(tx("nc-nenhuma_nc_nesta_unidade"));
            return None;
        }
        let pedido = self.tabela(ui, s, &todas, &postos, &oito_ds);
        ui.add_space(8.0);
        self.grafico(ui, &todas, &postos);
        pedido
    }

    fn indicadores(&self, ui: &mut egui::Ui, todas: &[NaoConformidade]) {
        let abertas = todas.iter().filter(|n| !n.encerrada).count();
        let pecas: u32 = todas.iter().map(|n| n.quantidade).sum();
        let custo: f64 = todas.iter().map(|n| n.custo).sum();
        let pendentes = todas
            .iter()
            .filter(|n| !n.encerrada && n.disposicao == Disposicao::Pendente)
            .count();
        ui.horizontal(|ui| {
            for (rotulo, valor, cor) in [
                (tx("nc-abertas"), abertas.to_string(), None),
                (tx("nc-pecas"), pecas.to_string(), None),
                (tx("nc-custo_total"), dinheiro(custo), None),
                (
                    tx("nc-sem_disposicao"),
                    pendentes.to_string(),
                    (pendentes > 0).then_some(AMBAR),
                ),
            ] {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(rotulo)
                                .small()
                                .color(ui.visuals().weak_text_color()),
                        );
                        let t = egui::RichText::new(valor).size(18.0).strong();
                        ui.label(match cor {
                            Some(c) => t.color(c),
                            None => t,
                        });
                    });
                });
            }
        });
    }

    fn formulario(
        &mut self,
        ui: &mut egui::Ui,
        s: &mut Sessao,
        postos: &[Posto],
        projeto: &Projeto,
    ) {
        let editando = !self.nova.id.is_empty();
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(if editando {
                tx("nc-editar_nc")
            } else {
                tx("nc-nova_nc")
            });
            egui::Grid::new("nc_formulario")
                .num_columns(4)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    ui.label(tx("nc-data"));
                    util::campo_data(ui, &mut self.nova.data, None, 110.0);
                    ui.label(tx("nc-posto"));
                    let nome = if self.nova.posto.is_empty() {
                        tx("nc-nenhum").to_string()
                    } else {
                        nome_do_posto(postos, &self.nova.posto)
                    };
                    egui::ComboBox::from_id_salt("nc_posto")
                        .selected_text(nome)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.nova.posto,
                                String::new(),
                                tx("nc-nenhum"),
                            );
                            for p in postos {
                                if ui
                                    .selectable_value(&mut self.nova.posto, p.id.clone(), &p.nome)
                                    .clicked()
                                    && let Some(o) = &p.objeto
                                    && self.nova.objeto.is_empty()
                                {
                                    self.nova.objeto = o.clone();
                                }
                            }
                        });
                    ui.end_row();

                    ui.label(tx("nc-no_do_modelo"));
                    texto_ou_menu(ui, "nc_objeto", &mut self.nova.objeto, &projeto.objetos);
                    ui.label(tx("nc-caracteristica"));
                    let nomes: Vec<String> = projeto
                        .caracteristicas
                        .iter()
                        .map(|c| c.nome.clone())
                        .collect();
                    texto_ou_menu(
                        ui,
                        "nc_caracteristica",
                        &mut self.nova.caracteristica,
                        &nomes,
                    );
                    ui.end_row();

                    ui.label(tx("nc-defeito"));
                    texto_ou_menu(ui, "nc_defeito", &mut self.nova.defeito, &projeto.defeitos);
                    ui.label(tx("nc-quantidade"));
                    ui.add(egui::DragValue::new(&mut self.nova.quantidade).range(0..=u32::MAX));
                    ui.end_row();

                    ui.label(tx("nc-origem"));
                    egui::ComboBox::from_id_salt("nc_origem")
                        .selected_text(self.nova.origem.nome())
                        .show_ui(ui, |ui| {
                            for o in Origem::TODAS {
                                ui.selectable_value(&mut self.nova.origem, o, o.nome());
                            }
                        });
                    ui.label(tx("nc-disposicao"));
                    egui::ComboBox::from_id_salt("nc_disposicao")
                        .selected_text(self.nova.disposicao.nome())
                        .show_ui(ui, |ui| {
                            for d in Disposicao::TODAS {
                                ui.selectable_value(&mut self.nova.disposicao, d, d.nome());
                            }
                        });
                    ui.end_row();

                    ui.label(tx("nc-custo"));
                    ui.add(
                        egui::DragValue::new(&mut self.nova.custo)
                            .speed(1.0)
                            .range(0.0..=f64::MAX)
                            .custom_parser(utsim_ui_tema::campos::ler_numero),
                    )
                    .on_hover_text(tx("nc-custo_dica"));
                    ui.label(tx("nc-descricao"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.nova.descricao).desired_width(260.0),
                    );
                    ui.end_row();
                });
            ui.horizontal(|ui| {
                let pronta = self.nova.valida();
                let botao = if editando {
                    tx("nc-gravar")
                } else {
                    tx("nc-registrar")
                };
                let r = ui.add_enabled(pronta.is_ok(), egui::Button::new(botao));
                let r = match pronta {
                    Err(e) => r.on_disabled_hover_text(e),
                    Ok(()) => r,
                };
                if r.clicked() {
                    self.registrar(s);
                }
                if editando && ui.button(tx("nc-cancelar")).clicked() {
                    self.limpar();
                }
            });
        });
    }

    fn tabela(
        &mut self,
        ui: &mut egui::Ui,
        s: &mut Sessao,
        todas: &[NaoConformidade],
        postos: &[Posto],
        oito_ds: &[String],
    ) -> Option<Pedido> {
        ui.horizontal(|ui| {
            ui.strong(tx("nc-registro"));
            ui.checkbox(&mut self.so_abertas, tx("nc-so_as_abertas"));
        });
        let mut pedido = None;
        let mut regravar: Option<(NaoConformidade, &str)> = None;
        let mut tirar = None;
        let mut editar = None;
        egui::Grid::new("nc_tabela")
            .striped(true)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    tx("nc-data"),
                    tx("nc-onde"),
                    tx("nc-defeito"),
                    tx("nc-quantidade"),
                    tx("nc-origem"),
                    tx("nc-disposicao"),
                    tx("nc-custo"),
                    tx("nc-situacao"),
                    "",
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for n in todas.iter().filter(|n| !self.so_abertas || !n.encerrada) {
                    ui.label(&n.data);
                    ui.label(n.onde(postos));
                    let defeito = if n.caracteristica.is_empty() {
                        n.defeito.clone()
                    } else {
                        format!("{} ({})", n.defeito, n.caracteristica)
                    };
                    ui.label(defeito).on_hover_text(&n.descricao);
                    ui.label(n.quantidade.to_string());
                    ui.label(n.origem.nome());
                    if n.disposicao == Disposicao::Pendente && !n.encerrada {
                        ui.colored_label(AMBAR, n.disposicao.nome());
                    } else {
                        ui.label(n.disposicao.nome());
                    }
                    ui.label(dinheiro(n.custo));
                    if n.encerrada {
                        ui.weak(tx("nc-encerrada"));
                    } else {
                        ui.colored_label(VERMELHO, tx("nc-aberta"));
                    }
                    ui.horizontal(|ui| {
                        if ui.small_button(tx("nc-editar")).clicked() {
                            editar = Some(n.clone());
                        }
                        let tem_8d = n.oito_d.as_ref().filter(|id| oito_ds.contains(id));
                        match tem_8d {
                            Some(id) => {
                                if ui
                                    .small_button(tx("nc-ver_8d"))
                                    .on_hover_text(tx("nc-ver_8d_dica"))
                                    .clicked()
                                {
                                    pedido = Some(Pedido::AbrirOitoD(id.clone()));
                                }
                            }
                            None => {
                                if ui
                                    .small_button(tx("nc-abrir_8d"))
                                    .on_hover_text(tx("nc-abrir_8d_dica"))
                                    .clicked()
                                {
                                    pedido = Some(Pedido::NovoOitoD {
                                        nc: n.id.clone(),
                                        d: Box::new(oito_d_da_nc(n, postos)),
                                    });
                                }
                            }
                        }
                        if n.encerrada {
                            if ui.small_button(tx("nc-reabrir")).clicked() {
                                let mut m = n.clone();
                                m.encerrada = false;
                                regravar = Some((m, tx("nc-nc_reaberta")));
                            }
                        } else if ui
                            .add_enabled(
                                n.disposicao != Disposicao::Pendente,
                                egui::Button::new(tx("nc-encerrar")).small(),
                            )
                            .on_disabled_hover_text(tx("nc-decida_a_disposicao_antes"))
                            .clicked()
                        {
                            let mut m = n.clone();
                            m.encerrada = true;
                            regravar = Some((m, tx("nc-nc_encerrada")));
                        }
                        if utsim_ui_tema::campos::botao_confirmado(
                            ui,
                            tx("nc-remover"),
                            ("nc", &n.id),
                        ) {
                            tirar = Some(n.id.clone());
                        }
                    });
                    ui.end_row();
                }
            });
        if let Some(n) = editar {
            self.nova = n;
        }
        if let Some((n, aviso)) = regravar {
            Self::regravar(s, &n, aviso);
        }
        if let Some(id) = tirar {
            self.remover(s, &id);
        }
        pedido
    }

    fn grafico(&mut self, ui: &mut egui::Ui, todas: &[NaoConformidade], postos: &[Posto]) {
        ui.horizontal(|ui| {
            ui.strong(tx("nc-pareto_das_pecas"));
            ui.selectable_value(&mut self.por, Por::Defeito, tx("nc-por_defeito"));
            ui.selectable_value(&mut self.por, Por::Posto, tx("nc-por_posto"));
            ui.selectable_value(&mut self.por, Por::Origem, tx("nc-por_origem"));
        });
        let dados = pareto(todas, self.por, postos);
        let total: f64 = dados.iter().map(|(_, v)| v).sum();
        let nomes: Vec<String> = dados.iter().map(|(n, _)| n.clone()).collect();
        let barras: Vec<Bar> = dados
            .iter()
            .enumerate()
            .map(|(i, (n, v))| Bar::new(i as f64, *v).width(0.7).name(n))
            .collect();
        let n = nomes.len();
        Plot::new("nc_pareto")
            .height(200.0)
            .allow_scroll(false)
            .allow_zoom(false)
            .allow_drag(false)
            .include_y(0.0)
            .x_axis_formatter(move |marca, _| {
                let k = marca.value.round();
                if (marca.value - k).abs() < 1e-6 && k >= 0.0 && (k as usize) < n {
                    nomes[k as usize].clone()
                } else {
                    String::new()
                }
            })
            .show(ui, |p| {
                p.bar_chart(BarChart::new(tx("nc-pecas"), barras));
            });
        if let Some((primeiro, v)) = dados.first()
            && total > 0.0
        {
            ui.label(fx(
                "nc-o_maior_grupo",
                &[
                    ("grupo", vx(primeiro)),
                    ("pct", dx(format!("{:.0}", 100.0 * v / total))),
                ],
            ));
        }
    }
}

/// Um campo de texto com o menu do modelo ao lado, quando o projeto tem o que oferecer.
fn texto_ou_menu(ui: &mut egui::Ui, id: &str, texto: &mut String, opcoes: &[String]) {
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(texto).desired_width(150.0));
        if !opcoes.is_empty() {
            egui::ComboBox::from_id_salt(id)
                .selected_text("")
                .width(24.0)
                .show_ui(ui, |ui| {
                    for o in opcoes {
                        ui.selectable_value(texto, o.clone(), o);
                    }
                });
        }
    });
}

fn dinheiro(v: f64) -> String {
    if v.is_finite() {
        utsim_idiomas::marca_decimal(&format!("{v:.2}"))
    } else {
        "–".into()
    }
}
