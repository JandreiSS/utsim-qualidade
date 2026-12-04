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
use utsim_ferramentas::relatorios::{Chart, ChartKind, Document, Kpi, Tone};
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
    /// Quem cuida da disposição e do encerramento.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub responsavel: String,
    /// Até quando a NC deve estar encerrada (`AAAA-MM-DD`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prazo: String,
    /// O 8D aberto a partir desta NC.
    #[serde(default)]
    pub oito_d: Option<String>,
    #[serde(default)]
    pub autor: String,
    /// Reclamação de cliente: o cliente.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cliente: String,
    /// O número da reclamação no sistema do cliente.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reclamacao: String,
    /// Em quantos dias o cliente quer a resposta com o 8D (0: o padrão, [`RESPOSTA_DIAS`]).
    #[serde(default, skip_serializing_if = "e_zero")]
    pub dias_resposta: u32,
    /// Quando a resposta foi enviada ao cliente (`AAAA-MM-DD`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub respondida_em: String,
    /// NC de fornecedor: o fornecedor.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fornecedor: String,
    /// O lote das peças: o recebido do fornecedor ou, nas outras origens, o lote ou a ordem
    /// de produção.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lote: String,
}

fn e_zero(n: &u32) -> bool {
    *n == 0
}

/// Dias para a contenção de uma reclamação de cliente (as 24 h de costume).
pub const CONTENCAO_DIAS: i64 = 1;
/// Dias para responder ao cliente com o 8D, quando a reclamação não diz outro.
pub const RESPOSTA_DIAS: u32 = 10;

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

    /// A data `dias` depois da data da NC.
    fn depois(&self, dias: i64) -> Option<String> {
        dias_de_data(&self.data).map(|d| util::data_de_dias(d + dias))
    }

    /// Reclamação de cliente: até quando conter (24 h depois da data da NC).
    pub fn prazo_contencao(&self) -> Option<String> {
        (self.origem == Origem::Cliente)
            .then(|| self.depois(CONTENCAO_DIAS))
            .flatten()
    }

    /// Os dias para responder ao cliente (o da reclamação ou o padrão).
    pub fn dias_para_responder(&self) -> u32 {
        if self.dias_resposta == 0 {
            RESPOSTA_DIAS
        } else {
            self.dias_resposta
        }
    }

    /// Reclamação de cliente: até quando responder com o 8D.
    pub fn prazo_resposta(&self) -> Option<String> {
        (self.origem == Origem::Cliente)
            .then(|| self.depois(i64::from(self.dias_para_responder())))
            .flatten()
    }

    /// A reclamação ainda espera a resposta ao cliente.
    pub fn resposta_pendente(&self) -> bool {
        self.origem == Origem::Cliente && self.respondida_em.trim().is_empty()
    }

    /// A resposta ao cliente passou do prazo em `hoje`.
    pub fn resposta_atrasada(&self, hoje: &str) -> bool {
        self.resposta_pendente() && self.prazo_resposta().is_some_and(|p| p.as_str() < hoje)
    }

    /// A origem por extenso: o cliente e a reclamação, ou o fornecedor e o lote.
    pub fn origem_por_extenso(&self) -> String {
        let (quem, chave, extra, chave_extra) = match self.origem {
            Origem::Interna => (&String::new(), "", &self.lote, "nc-lote_n"),
            Origem::Cliente => (
                &self.cliente,
                "nc-origem_cliente_de",
                &self.reclamacao,
                "nc-reclamacao_n",
            ),
            Origem::Fornecedor => (
                &self.fornecedor,
                "nc-origem_fornecedor_de",
                &self.lote,
                "nc-lote_n",
            ),
        };
        let mut t = if quem.is_empty() {
            self.origem.nome().to_string()
        } else {
            fx(chave, &[("q", vx(quem))])
        };
        if !extra.is_empty() {
            t = format!("{t} · {}", fx(chave_extra, &[("n", vx(extra))]));
        }
        // Na reclamação, o lote da produção vem depois do número dela.
        if self.origem == Origem::Cliente && !self.lote.is_empty() {
            t = format!("{t} · {}", fx("nc-lote_n", &[("n", vx(&self.lote))]));
        }
        t
    }

    /// Tira os campos que não são da origem escolhida.
    fn limpar_origem(&mut self) {
        if self.origem != Origem::Cliente {
            self.cliente.clear();
            self.reclamacao.clear();
            self.dias_resposta = 0;
            self.respondida_em.clear();
        }
        if self.origem != Origem::Fornecedor {
            self.fornecedor.clear();
        }
        for t in [
            &mut self.cliente,
            &mut self.reclamacao,
            &mut self.fornecedor,
            &mut self.lote,
        ] {
            *t = t.trim().to_string();
        }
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
    /// O nó do modelo.
    No,
    Origem,
}

/// O que o Pareto soma.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Medida {
    #[default]
    Pecas,
    Custo,
}

/// O período do Pareto, pelo calendário (a reunião da semana, o fechamento do mês).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Periodo {
    #[default]
    Tudo,
    /// De segunda-feira até hoje.
    Semana,
    /// Do dia 1 até hoje.
    Mes,
    /// O mês anterior inteiro.
    MesPassado,
    /// As datas escolhidas (`de` e `ate`, qualquer uma vazia fica aberta).
    Intervalo,
}

/// Dias desde 1970-01-01 de uma data `AAAA-MM-DD` (calendário civil).
pub fn dias_de_data(d: &str) -> Option<i64> {
    let mut p = d.trim().splitn(3, '-');
    let y: i64 = p.next()?.parse().ok()?;
    let m: i64 = p.next()?.parse().ok()?;
    let dd: i64 = p.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&dd) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + dd - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// O começo e o fim do período (inclusivos, `AAAA-MM-DD`; vazio é aberto), contados a
/// partir de `hoje`.
pub fn limites_do_periodo(p: Periodo, hoje: &str, de: &str, ate: &str) -> (String, String) {
    let dia = dias_de_data(hoje);
    match (p, dia) {
        (Periodo::Tudo, _) | (_, None) if p != Periodo::Intervalo => (String::new(), String::new()),
        (Periodo::Semana, Some(d)) => {
            // 1970-01-01 foi quinta-feira: segunda-feira é (d + 3) mod 7 = 0.
            let segunda = d - (d + 3).rem_euclid(7);
            (util::data_de_dias(segunda), hoje.to_string())
        }
        (Periodo::Mes, Some(_)) => (format!("{}-01", &hoje[..7]), hoje.to_string()),
        (Periodo::MesPassado, Some(_)) => {
            let primeiro = dias_de_data(&format!("{}-01", &hoje[..7])).unwrap_or(0);
            let fim = util::data_de_dias(primeiro - 1);
            (format!("{}-01", &fim[..7]), fim)
        }
        _ => (de.trim().to_string(), ate.trim().to_string()),
    }
}

/// As NC com data dentro de `[de, ate]` (vazio: aberto).
pub fn no_periodo(ncs: &[NaoConformidade], de: &str, ate: &str) -> Vec<NaoConformidade> {
    ncs.iter()
        .filter(|n| {
            (de.is_empty() || n.data.as_str() >= de) && (ate.is_empty() || n.data.as_str() <= ate)
        })
        .cloned()
        .collect()
}

/// O Pareto das peças não conformes: a soma das quantidades por grupo, da maior para a
/// menor (empate pelo nome).
pub fn pareto(ncs: &[NaoConformidade], por: Por, postos: &[Posto]) -> Vec<(String, f64)> {
    pareto_de(ncs, por, Medida::Pecas, postos)
}

/// O Pareto das NC pela medida escolhida (peças ou custo).
pub fn pareto_de(
    ncs: &[NaoConformidade],
    por: Por,
    medida: Medida,
    postos: &[Posto],
) -> Vec<(String, f64)> {
    let mut soma: BTreeMap<String, f64> = BTreeMap::new();
    for n in ncs {
        let chave = match por {
            Por::Defeito => n.defeito.trim().to_string(),
            Por::Posto => {
                let o = nome_do_posto(postos, &n.posto);
                if o.is_empty() { "?".into() } else { o }
            }
            Por::No => {
                if n.objeto.trim().is_empty() {
                    "?".into()
                } else {
                    n.objeto.trim().to_string()
                }
            }
            Por::Origem => n.origem.nome().to_string(),
        };
        let v = match medida {
            Medida::Pecas => f64::from(n.quantidade),
            Medida::Custo if n.custo.is_finite() => n.custo,
            Medida::Custo => 0.0,
        };
        *soma.entry(chave).or_default() += v;
    }
    let mut v: Vec<(String, f64)> = soma.into_iter().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

/// O percentual de cada grupo e o acumulado, na ordem do Pareto.
pub fn acumulado(dados: &[(String, f64)]) -> Vec<(f64, f64)> {
    let total: f64 = dados.iter().map(|(_, v)| v).sum();
    let mut acc = 0.0;
    dados
        .iter()
        .map(|(_, v)| {
            let pct = if total > 0.0 { 100.0 * v / total } else { 0.0 };
            acc += pct;
            (pct, acc)
        })
        .collect()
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
            como_percebido: match n.origem {
                Origem::Interna => String::new(),
                _ => n.origem_por_extenso(),
            },
        },
        // O lote da NC já vem como a primeira contenção.
        contencao: if n.lote.trim().is_empty() {
            Vec::new()
        } else {
            vec![utsim_qualidade_core::oito_d::Tarefa {
                acao: fx("nc-8d_segregar_lote", &[("l", vx(&n.lote.trim()))]),
                responsavel: n.responsavel.clone(),
                prazo: util::hoje(),
                ..Default::default()
            }]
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
    /// O Pareto: o que soma, o período e as datas do intervalo.
    pub medida: Medida,
    pub periodo: Periodo,
    pub de: String,
    pub ate: String,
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
            medida: Medida::Pecas,
            periodo: Periodo::Tudo,
            de: String::new(),
            ate: String::new(),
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
        self.nova.limpar_origem();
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
        // Sem unidade o app volta ao Início (`App::telas`).
        s.unidade.as_ref()?;
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let todas = lista(s);
        let oito_ds: Vec<String> = crate::oito_d::TelaOitoD::lista(s)
            .into_iter()
            .map(|d| d.id)
            .collect();
        crate::comum::cabecalho(ui, tx("nc-nao_conformidades"), tx("nc-explicacao"), None);
        self.indicadores(ui, &todas);
        ui.add_space(6.0);
        self.formulario(ui, s, &postos, projeto, &todas);
        ui.add_space(8.0);
        if todas.is_empty() {
            ui.weak(tx("nc-nenhuma_nc_nesta_unidade"));
            return None;
        }
        let pedido = self.tabela(ui, s, &todas, &postos, &oito_ds);
        ui.add_space(8.0);
        self.grafico(ui, s, &todas, &postos);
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
        todas: &[NaoConformidade],
    ) {
        let editando = !self.nova.id.is_empty();
        let conhecidos = |f: fn(&NaoConformidade) -> &String| {
            let mut v: Vec<String> = todas
                .iter()
                .map(|n| f(n).clone())
                .filter(|x| !x.is_empty())
                .collect();
            v.sort();
            v.dedup();
            v
        };
        let clientes = conhecidos(|n| &n.cliente);
        let fornecedores = conhecidos(|n| &n.fornecedor);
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

                    ui.label(tx("nc-responsavel"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.nova.responsavel).desired_width(140.0),
                    );
                    ui.label(tx("nc-prazo"));
                    util::campo_data_com_dica(
                        ui,
                        &mut self.nova.prazo,
                        None,
                        110.0,
                        tx("nc-prazo_dica"),
                    );
                    ui.end_row();

                    match self.nova.origem {
                        Origem::Cliente => {
                            ui.label(tx("nc-cliente"));
                            texto_ou_menu(ui, "nc_cliente", &mut self.nova.cliente, &clientes);
                            ui.label(tx("nc-reclamacao"));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.nova.reclamacao)
                                    .hint_text(tx("nc-reclamacao_dica"))
                                    .desired_width(140.0),
                            );
                            ui.end_row();

                            ui.label(tx("nc-responder_em"));
                            ui.horizontal(|ui| {
                                let mut dias = self.nova.dias_para_responder();
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut dias)
                                            .range(1..=90)
                                            .suffix(format!(" {}", tx("nc-dias"))),
                                    )
                                    .on_hover_text(tx("nc-responder_em_dica"))
                                    .changed()
                                {
                                    self.nova.dias_resposta =
                                        if dias == RESPOSTA_DIAS { 0 } else { dias };
                                }
                                if let (Some(c), Some(r)) =
                                    (self.nova.prazo_contencao(), self.nova.prazo_resposta())
                                {
                                    ui.weak(fx(
                                        "nc-prazos_da_reclamacao",
                                        &[("c", vx(&c)), ("r", vx(&r))],
                                    ));
                                }
                            });
                            ui.label(tx("nc-respondida_em"));
                            util::campo_data_com_dica(
                                ui,
                                &mut self.nova.respondida_em,
                                None,
                                110.0,
                                tx("nc-respondida_em_dica"),
                            );
                            ui.end_row();
                        }
                        Origem::Fornecedor => {
                            ui.label(tx("nc-fornecedor"));
                            texto_ou_menu(
                                ui,
                                "nc_fornecedor",
                                &mut self.nova.fornecedor,
                                &fornecedores,
                            );
                            ui.label(tx("nc-lote"));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.nova.lote)
                                    .hint_text(tx("nc-lote_dica"))
                                    .desired_width(140.0),
                            );
                            ui.end_row();
                        }
                        Origem::Interna => {}
                    }
                    if self.nova.origem != Origem::Fornecedor {
                        ui.label(tx("nc-lote_op"));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.nova.lote)
                                .hint_text(tx("nc-lote_op_dica"))
                                .desired_width(140.0),
                        )
                        .on_hover_text(tx("nc-lote_op_ajuda"));
                        ui.end_row();
                    }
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
                    let origem = n.origem_por_extenso();
                    if n.resposta_atrasada(&util::hoje()) {
                        ui.colored_label(AMBAR, origem)
                    } else {
                        ui.label(origem)
                    }
                    .on_hover_text(
                        match (n.prazo_resposta(), n.respondida_em.is_empty()) {
                            (Some(r), true) => fx("nc-responder_ate", &[("r", vx(&r))]),
                            (Some(_), false) => {
                                fx("nc-respondida_em_dia", &[("d", vx(&n.respondida_em))])
                            }
                            (None, _) => String::new(),
                        },
                    );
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

    /// O período escolhido, em datas (vazio: aberto).
    pub fn intervalo(&self, hoje: &str) -> (String, String) {
        limites_do_periodo(self.periodo, hoje, &self.de, &self.ate)
    }

    /// O Pareto do período como documento (gráfico de Pareto, tabela e totais), para o
    /// relatório da reunião.
    pub fn documento(
        &self,
        todas: &[NaoConformidade],
        postos: &[Posto],
        unidade: &str,
        hoje: &str,
    ) -> Document {
        let (de, ate) = self.intervalo(hoje);
        let ncs = no_periodo(todas, &de, &ate);
        let dados = pareto_de(&ncs, self.por, self.medida, postos);
        let acc = acumulado(&dados);
        let medida = nome_medida(self.medida);
        let mut doc = Document {
            title: fx("nc-pareto_titulo", &[("por", vx(&nome_por(self.por)))]),
            subtitle: fx(
                "nc-pareto_subtitulo",
                &[("u", vx(&unidade)), ("p", vx(&texto_periodo(&de, &ate)))],
            ),
            app: crate::TITULO.into(),
            ..Document::default()
        };
        let pecas: u32 = ncs.iter().map(|n| n.quantidade).sum();
        let custo: f64 = ncs.iter().map(|n| n.custo).filter(|c| c.is_finite()).sum();
        doc.kpis(vec![
            Kpi {
                label: tx("nc-ncs_no_periodo").into(),
                value: ncs.len().to_string(),
                note: String::new(),
            },
            Kpi {
                label: tx("nc-pecas").into(),
                value: pecas.to_string(),
                note: String::new(),
            },
            Kpi {
                label: tx("nc-custo_total").into(),
                value: dinheiro(custo),
                note: String::new(),
            },
        ]);
        if dados.is_empty() {
            doc.callout(
                Tone::Info,
                tx("nc-pareto_vazio_titulo"),
                tx("nc-nenhuma_nc_no_periodo"),
            );
            return doc;
        }
        doc.chart(Chart {
            title: format!("{medida} {}", nome_por(self.por)),
            labels: dados.iter().map(|(n, _)| n.clone()).collect(),
            series: vec![(medida.to_string(), dados.iter().map(|(_, v)| *v).collect())],
            kind: ChartKind::Pareto,
            ..Chart::default()
        });
        let linhas: Vec<Vec<String>> = dados
            .iter()
            .zip(&acc)
            .map(|((n, v), (p, a))| {
                vec![n.clone(), valor_medida(self.medida, *v), pct(*p), pct(*a)]
            })
            .collect();
        doc.table(
            nome_grupo(self.por),
            &[
                nome_grupo(self.por),
                medida,
                tx("nc-pct"),
                tx("nc-pct_acumulado"),
            ],
            linhas,
            &[3.0, 1.4, 1.0, 1.2],
        );
        doc
    }

    /// Grava o Pareto do período em HTML e PDF nos relatórios da unidade.
    pub fn exportar(&self, s: &mut Sessao, todas: &[NaoConformidade], postos: &[Posto]) -> bool {
        let Some(u) = s.unidade.as_ref() else {
            return false;
        };
        let hoje = util::hoje();
        let doc = self.documento(todas, postos, &u.manifesto.nome, &hoje);
        let id = crate::identidade();
        let t = utsim_estudo::relatorio::modelo_do_app(&id);
        let emitido = format!("{}, {}", u.autor(), utsim_estudo::hoje());
        let pdf = utsim_estudo::relatorio::pdf(&doc, &t, &emitido);
        let html = utsim_estudo::relatorio::html(&doc, &t, &emitido);
        let r = u
            .gravar_relatorio("pareto_nc.pdf", &pdf)
            .and_then(|_| u.gravar_relatorio("pareto_nc.html", html.as_bytes()));
        match r {
            Ok(p) => {
                let pasta = p
                    .parent()
                    .map(|d| d.display().to_string())
                    .unwrap_or_default();
                s.avisar(fx("nc-pareto_gravado_em", &[("p", vx(&pasta))]));
                true
            }
            Err(e) => {
                s.falhar(e.to_string());
                false
            }
        }
    }

    fn grafico(
        &mut self,
        ui: &mut egui::Ui,
        s: &mut Sessao,
        todas: &[NaoConformidade],
        postos: &[Posto],
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.strong(tx("nc-pareto_das_nc"));
            ui.label(tx("nc-periodo"));
            for (p, nome) in [
                (Periodo::Semana, tx("nc-esta_semana")),
                (Periodo::Mes, tx("nc-este_mes")),
                (Periodo::MesPassado, tx("nc-mes_passado")),
                (Periodo::Tudo, tx("nc-tudo")),
                (Periodo::Intervalo, tx("nc-intervalo")),
            ] {
                ui.selectable_value(&mut self.periodo, p, nome);
            }
            if self.periodo == Periodo::Intervalo {
                ui.label(tx("nc-de"));
                util::campo_data(ui, &mut self.de, None, 100.0);
                ui.label(tx("nc-ate"));
                let de = self.de.clone();
                util::campo_data(ui, &mut self.ate, Some(&de), 100.0);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tx("nc-agrupar_por"));
            for por in [Por::Defeito, Por::Posto, Por::No, Por::Origem] {
                ui.selectable_value(&mut self.por, por, nome_por(por));
            }
            ui.separator();
            ui.label(tx("nc-somar"));
            ui.selectable_value(&mut self.medida, Medida::Pecas, nome_medida(Medida::Pecas));
            ui.selectable_value(&mut self.medida, Medida::Custo, nome_medida(Medida::Custo));
            ui.separator();
            if ui
                .button(tx("nc-exportar_pareto"))
                .on_hover_text(tx("nc-exportar_pareto_dica"))
                .clicked()
            {
                self.exportar(s, todas, postos);
            }
        });
        let (de, ate) = self.intervalo(&util::hoje());
        let ncs = no_periodo(todas, &de, &ate);
        let pecas: u32 = ncs.iter().map(|n| n.quantidade).sum();
        let custo: f64 = ncs.iter().map(|n| n.custo).filter(|c| c.is_finite()).sum();
        ui.weak(fx(
            "nc-resumo_do_periodo",
            &[
                ("p", vx(&texto_periodo(&de, &ate))),
                ("n", vx(&ncs.len())),
                ("pecas", vx(&pecas)),
                ("custo", vx(&dinheiro(custo))),
            ],
        ));
        let dados = pareto_de(&ncs, self.por, self.medida, postos);
        if dados.is_empty() {
            ui.weak(tx("nc-nenhuma_nc_no_periodo"));
            return;
        }
        let acc = acumulado(&dados);
        let nomes: Vec<String> = dados.iter().map(|(n, _)| n.clone()).collect();
        let barras: Vec<Bar> = dados
            .iter()
            .enumerate()
            .map(|(i, (n, v))| Bar::new(i as f64, *v).width(0.7).name(n))
            .collect();
        let n = nomes.len();
        let medida = self.medida;
        ui.horizontal_top(|ui| {
            ui.allocate_ui(
                egui::vec2((ui.available_width() * 0.6).max(320.0), 220.0),
                |ui| {
                    Plot::new("nc_pareto")
                        .height(210.0)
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
                            p.bar_chart(BarChart::new(nome_medida(medida), barras));
                        });
                },
            );
            egui::Grid::new("nc_pareto_tabela")
                .striped(true)
                .show(ui, |ui| {
                    ui.strong(nome_grupo(self.por));
                    ui.strong(nome_medida(medida));
                    ui.strong(tx("nc-pct"));
                    ui.strong(tx("nc-pct_acumulado"));
                    ui.end_row();
                    for ((nome, v), (p, a)) in dados.iter().zip(&acc) {
                        ui.label(nome);
                        ui.label(valor_medida(medida, *v));
                        ui.label(pct(*p));
                        // Os grupos até 80 % do total são os poucos vitais.
                        let t = egui::RichText::new(pct(*a));
                        ui.label(if *a - *p < 80.0 { t.strong() } else { t });
                        ui.end_row();
                    }
                });
        });
        if let Some((primeiro, _)) = dados.first() {
            ui.label(fx(
                "nc-o_maior_grupo_de",
                &[
                    ("grupo", vx(primeiro)),
                    ("pct", dx(format!("{:.0}", acc[0].0))),
                    ("medida", vx(&nome_medida(medida).to_lowercase())),
                ],
            ));
        }
    }
}

fn nome_por(p: Por) -> &'static str {
    match p {
        Por::Defeito => tx("nc-por_defeito"),
        Por::Posto => tx("nc-por_posto"),
        Por::No => tx("nc-por_no"),
        Por::Origem => tx("nc-por_origem"),
    }
}

/// O nome do grupo como cabeçalho de coluna.
fn nome_grupo(p: Por) -> &'static str {
    match p {
        Por::Defeito => tx("nc-defeito"),
        Por::Posto => tx("nc-grupo_posto"),
        Por::No => tx("nc-grupo_no"),
        Por::Origem => tx("nc-origem"),
    }
}

fn nome_medida(m: Medida) -> &'static str {
    match m {
        Medida::Pecas => tx("nc-pecas"),
        Medida::Custo => tx("nc-custo"),
    }
}

fn valor_medida(m: Medida, v: f64) -> String {
    match m {
        Medida::Pecas => format!("{v:.0}"),
        Medida::Custo => dinheiro(v),
    }
}

fn pct(v: f64) -> String {
    utsim_idiomas::marca_decimal(&format!("{v:.1}")) + " %"
}

/// O período por extenso: as duas datas, uma só ou "todo o histórico".
pub fn texto_periodo(de: &str, ate: &str) -> String {
    match (de.is_empty(), ate.is_empty()) {
        (true, true) => tx("nc-todo_o_historico").to_string(),
        (false, true) => fx("nc-desde", &[("d", vx(&de))]),
        (true, false) => fx("nc-ate_dia", &[("d", vx(&ate))]),
        (false, false) => fx("nc-de_ate", &[("a", vx(&de)), ("b", vx(&ate))]),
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
        // Somar 0,0 tira o sinal do -0,0 (a soma de uma lista vazia).
        let v = v + 0.0;
        utsim_idiomas::marca_decimal(&format!("{v:.2}"))
    } else {
        "–".into()
    }
}
