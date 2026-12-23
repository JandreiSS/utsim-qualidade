//! Rastrear um lote: dado um lote ou uma ordem de produção, tudo o que a unidade tem sobre
//! ele numa linha do tempo, para responder a uma reclamação ou decidir um recall. O
//! recebimento do lote, as medições lançadas pelo plano de controle (com o sinal no
//! subgrupo dele ou a suspeita de um sinal depois), as NC, os 8D delas e as contenções de
//! qualquer 8D que citam o lote. A busca ignora maiúsculas e espaços nas pontas e acha
//! também parte do número (`L-0` acha `L-07` e `L-08`). Nada é gravado; o relatório sai em
//! HTML e PDF.

use eframe::egui;
use utsim_ferramentas::relatorios::{Document, Kpi, Tone};
use utsim_posto::Posto;
use utsim_posto_ui::Sessao;
use utsim_qualidade_core::cep::{Conjunto, Origem, fase2};
use utsim_qualidade_core::nc::NaoConformidade;
use utsim_qualidade_core::oito_d::OitoD;
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_quality::RuleSet;

use crate::coleta::{self, lotes_por_subgrupo, tamanho};
use crate::comum::AMBAR;
use crate::nc::TextosNc;
use crate::oito_d::TelaOitoD;
use crate::producao::milhar;
use crate::remessas::{Sentido, chave};
use crate::texto::{Nome, fx, tx, vx};

/// De onde vem uma ocorrência.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tipo {
    Recebimento,
    Medicao,
    Nc,
    OitoD,
    Contencao,
}

impl Tipo {
    pub fn nome(self) -> String {
        tx(match self {
            Tipo::Recebimento => "rastreio-recebimento",
            Tipo::Medicao => "rastreio-medicao",
            Tipo::Nc => "rastreio-nc",
            Tipo::OitoD => "rastreio-8d",
            Tipo::Contencao => "rastreio-contencao",
        })
        .to_string()
    }
}

/// Uma linha da linha do tempo do lote.
#[derive(Clone, Debug, PartialEq)]
pub struct Ocorrencia {
    pub tipo: Tipo,
    /// `AAAA-MM-DD` (vazio quando o registro não tem data).
    pub data: String,
    /// O lote como foi escrito no registro.
    pub lote: String,
    /// O posto, o fornecedor ou o cliente.
    pub onde: String,
    pub o_que: String,
    pub situacao: String,
    /// Pede atenção: sinal, suspeita, NC ou 8D abertos, contenção pendente.
    pub alerta: bool,
    /// O id da NC ou do 8D, para abrir.
    pub id: String,
}

/// O que se achou de um lote.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rastreio {
    pub busca: String,
    /// Em ordem de data (as sem data no fim), e pelo tipo no mesmo dia.
    pub ocorrencias: Vec<Ocorrencia>,
}

impl Rastreio {
    /// Os lotes achados, como escritos, sem repetir (pela chave), em ordem.
    pub fn lotes(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for o in &self.ocorrencias {
            if !o.lote.trim().is_empty() && !v.iter().any(|x| chave(x) == chave(&o.lote)) {
                v.push(o.lote.trim().to_string());
            }
        }
        v.sort_by_key(|x| chave(x));
        v
    }

    pub fn de(&self, t: Tipo) -> usize {
        self.ocorrencias.iter().filter(|o| o.tipo == t).count()
    }

    pub fn alertas(&self) -> usize {
        self.ocorrencias.iter().filter(|o| o.alerta).count()
    }
}

/// O texto do registro cita o lote buscado (parte do número vale).
pub fn casa(texto: &str, busca: &str) -> bool {
    let b = chave(busca);
    !b.is_empty() && chave(texto).contains(&b)
}

/// O lote como está escrito num texto livre (a contenção, o problema do 8D): a palavra
/// que contém a busca. Sem ela, a própria busca.
pub fn trecho(texto: &str, busca: &str) -> String {
    let b = chave(busca);
    texto
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '(' | ')' | '"'))
        .map(|p| p.trim_matches(|c: char| c == '.' || c == '\''))
        .find(|p| !b.is_empty() && chave(p).contains(&b))
        .map_or_else(|| busca.trim().to_string(), str::to_string)
}

fn nome_do_posto(postos: &[Posto], id: &str) -> String {
    postos
        .iter()
        .find(|p| p.id == id)
        .map_or(id.to_string(), |p| p.nome.clone())
}

/// As medições da linha do plano `l` que citam o lote, cada uma com a situação na carta:
/// sinal num subgrupo do lançamento, ou lote suspeito de um sinal (de um subgrupo depois do
/// último sem sinal até o último lançado, como no cartão de reação).
fn medicoes(s: &Sessao, l: &LinhaControle, busca: &str, postos: &[Posto]) -> Vec<Ocorrencia> {
    let todos = coleta::lancamentos(s, &l.id);
    if !todos.iter().any(|x| casa(&x.lote, busca)) {
        return Vec::new();
    }
    // A carta da linha, quando há limites congelados por variáveis.
    let mut carta = None;
    if let Some(reg) = coleta::limites_da_linha(s, l)
        && let Some(n) = tamanho(&reg.limites)
    {
        let conjunto = Conjunto {
            nome: String::new(),
            origem: Origem::Real,
            subgrupos: utsim_qualidade_core::coleta::subgrupos(&todos, n),
            hash: String::new(),
            avisos: Vec::new(),
        };
        if !conjunto.subgrupos.is_empty()
            && let Ok(c) = fase2(&reg.limites, &conjunto, &RuleSet::western_electric())
        {
            let sinais = coleta::subgrupos_com_sinal(&c);
            carta = Some((n, lotes_por_subgrupo(&todos, n), sinais));
        }
    }
    let onde = format!("{} · {}", nome_do_posto(postos, &l.posto), l.caracteristica);
    let mut v = Vec::new();
    let mut inicio = 0usize;
    for x in &todos {
        let k = carta.as_ref().map_or(0, |(n, _, _)| x.valores.len() / n);
        let faixa = inicio + 1..=inicio + k;
        inicio += k;
        if !casa(&x.lote, busca) {
            continue;
        }
        let (situacao, alerta) = match &carta {
            None => (tx("rastreio-sem_limites").to_string(), false),
            Some((_, lotes, sinais)) => {
                let com_sinal: Vec<usize> = sinais
                    .iter()
                    .copied()
                    .filter(|g| faixa.contains(g))
                    .collect();
                let suspeito = sinais.iter().copied().find(|&g| {
                    coleta::suspeitos(lotes, sinais, g)
                        .2
                        .iter()
                        .any(|lo| chave(lo) == chave(&x.lote))
                });
                if let Some(g) = com_sinal.first() {
                    (fx("rastreio-sinal_no_subgrupo", &[("g", vx(g))]), true)
                } else if let Some(g) = suspeito {
                    (fx("rastreio-suspeito", &[("g", vx(&g))]), true)
                } else {
                    (tx("rastreio-sem_sinal").to_string(), false)
                }
            }
        };
        v.push(Ocorrencia {
            tipo: Tipo::Medicao,
            data: x.dia().to_string(),
            lote: x.lote.clone(),
            onde: onde.clone(),
            o_que: fx("rastreio-n_valores", &[("n", vx(&x.valores.len()))]),
            situacao,
            alerta,
            id: String::new(),
        });
    }
    v
}

/// Um lote citado há pouco: o último dia em que aparece e as NC abertas dele.
#[derive(Clone, Debug, PartialEq)]
pub struct LoteRecente {
    pub lote: String,
    pub data: String,
    pub nc_abertas: usize,
}

/// Quantos lotes recentes a tela mostra.
const RECENTES: usize = 12;

/// Os lotes das medições e das NC, do mais recente para o mais antigo.
pub fn lotes_recentes(s: &Sessao) -> std::rc::Rc<Vec<LoteRecente>> {
    crate::comum::guardado(s, "rastreio:recentes", |_| {
        let mut m: std::collections::HashMap<String, LoteRecente> = Default::default();
        let mut somar = |lote: &str, data: &str, aberta: usize| {
            if lote.trim().is_empty() {
                return;
            }
            let l = m.entry(chave(lote)).or_insert_with(|| LoteRecente {
                lote: lote.trim().to_string(),
                data: data.to_string(),
                nc_abertas: 0,
            });
            if data > l.data.as_str() {
                l.data = data.to_string();
            }
            l.nc_abertas += aberta;
        };
        for x in crate::comum::lista::<coleta::Lancamento>(s, coleta::MEDICOES).iter() {
            somar(&x.lote, x.dia(), 0);
        }
        for n in crate::nc::lista(s) {
            somar(&n.lote, &n.data, usize::from(!n.encerrada));
        }
        let mut v: Vec<LoteRecente> = m.into_values().collect();
        v.sort_by(|a, b| b.data.cmp(&a.data).then(b.lote.cmp(&a.lote)));
        v.truncate(RECENTES);
        v
    })
}

/// Tudo o que a unidade tem sobre o lote buscado.
pub fn rastrear(s: &Sessao, busca: &str) -> Rastreio {
    let mut r = Rastreio {
        busca: busca.trim().to_string(),
        ocorrencias: Vec::new(),
    };
    if chave(busca).is_empty() || s.unidade.is_none() {
        return r;
    }
    let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
    let v = &mut r.ocorrencias;

    for x in crate::remessas::da_unidade(s, Sentido::Recebimento) {
        if casa(&x.lote, busca) {
            v.push(Ocorrencia {
                tipo: Tipo::Recebimento,
                data: x.data.clone(),
                lote: x.lote.clone(),
                onde: x.quem.clone(),
                o_que: fx(
                    "rastreio-pecas_recebidas",
                    &[("n", vx(&milhar(u64::from(x.pecas))))],
                ),
                situacao: x.documento.clone(),
                alerta: false,
                id: String::new(),
            });
        }
    }

    let linhas: Vec<LinhaControle> = s
        .unidade
        .as_ref()
        .map(|u| u.estado().lista(CONTROLE))
        .unwrap_or_default();
    for l in &linhas {
        v.extend(medicoes(s, l, busca, &postos));
    }

    let ncs: Vec<NaoConformidade> = crate::nc::lista(s)
        .into_iter()
        .filter(|n| casa(&n.lote, busca))
        .collect();
    for n in &ncs {
        let situacao = if n.aberta() {
            if n.disposicao_pendente() {
                tx("rastreio-nc_aberta").to_string()
            } else {
                fx("rastreio-nc_aberta_com", &[("d", vx(&n.disposicao.nome()))])
            }
        } else {
            fx("rastreio-nc_encerrada", &[("d", vx(&n.disposicao.nome()))])
        };
        let onde = match n.onde(&postos) {
            o if o.is_empty() => n.origem_por_extenso(),
            o => o,
        };
        v.push(Ocorrencia {
            tipo: Tipo::Nc,
            data: n.data.clone(),
            lote: n.lote.clone(),
            onde,
            o_que: fx(
                "rastreio-nc_o_que",
                &[
                    ("d", vx(&n.defeito)),
                    ("n", vx(&milhar(u64::from(n.quantidade)))),
                    ("o", vx(&n.origem.nome())),
                ],
            ),
            situacao,
            alerta: n.aberta(),
            id: n.id.clone(),
        });
    }

    // Os 8D das NC do lote, e os que citam o lote no problema ou numa contenção.
    let das_ncs: Vec<(&str, &str)> = ncs
        .iter()
        .filter_map(|n| n.oito_d.as_deref().map(|d| (d, n.lote.as_str())))
        .collect();
    for d in TelaOitoD::lista(s) {
        let pela_nc = das_ncs.iter().find(|(id, _)| *id == d.id).map(|(_, l)| *l);
        let no_problema = [&d.problema.o_que, &d.problema.quanto, &d.titulo]
            .into_iter()
            .find(|t| casa(t, busca));
        let contencoes: Vec<&utsim_qualidade_core::oito_d::Tarefa> = d
            .contencao
            .iter()
            .filter(|t| casa(&t.acao, busca))
            .collect();
        if pela_nc.is_none() && no_problema.is_none() && contencoes.is_empty() {
            continue;
        }
        let aberto = d.encerrado_em.is_empty();
        v.push(Ocorrencia {
            tipo: Tipo::OitoD,
            data: d.aberto_em.clone(),
            lote: match (pela_nc, no_problema, contencoes.first()) {
                (Some(l), _, _) => l.to_string(),
                (None, Some(t), _) => trecho(t, busca),
                (None, None, Some(t)) => trecho(&t.acao, busca),
                (None, None, None) => busca.trim().to_string(),
            },
            onde: nome_do_posto(&postos, &d.posto),
            o_que: d.titulo.clone(),
            situacao: if aberto {
                tx("rastreio-8d_aberto").to_string()
            } else {
                fx(
                    "rastreio-8d_encerrado",
                    &[("d", vx(&crate::datas::dt(&d.encerrado_em)))],
                )
            },
            alerta: aberto,
            id: d.id.clone(),
        });
        for t in contencoes {
            v.push(contencao(&d, t, busca, &postos));
        }
    }

    v.sort_by(|a, b| {
        (a.data.is_empty(), &a.data, a.tipo).cmp(&(b.data.is_empty(), &b.data, b.tipo))
    });
    r
}

fn contencao(
    d: &OitoD,
    t: &utsim_qualidade_core::oito_d::Tarefa,
    busca: &str,
    postos: &[Posto],
) -> Ocorrencia {
    Ocorrencia {
        tipo: Tipo::Contencao,
        data: if t.prazo.is_empty() {
            d.aberto_em.clone()
        } else {
            t.prazo.clone()
        },
        lote: trecho(&t.acao, busca),
        onde: nome_do_posto(postos, &d.posto),
        o_que: t.acao.clone(),
        situacao: if t.feita {
            tx("rastreio-feita").to_string()
        } else if t.responsavel.is_empty() {
            tx("rastreio-pendente").to_string()
        } else {
            fx("rastreio-pendente_com", &[("r", vx(&t.responsavel))])
        },
        alerta: !t.feita && d.encerrado_em.is_empty(),
        id: d.id.clone(),
    }
}

/// O relatório do rastreio.
pub fn documento(r: &Rastreio, unidade: &str, data: &str) -> Document {
    let mut doc = Document {
        title: fx("rastreio-titulo_relatorio", &[("l", vx(&r.busca))]),
        subtitle: fx(
            "rastreio-subtitulo_relatorio",
            &[("u", vx(&unidade)), ("d", vx(&crate::datas::dt(data)))],
        ),
        app: crate::TITULO.into(),
        ..Document::default()
    };
    let lotes = r.lotes();
    doc.kpis(vec![
        Kpi {
            label: tx("rastreio-lotes").into(),
            value: lotes.len().to_string(),
            note: lotes.join(", "),
        },
        Kpi {
            label: tx("rastreio-nc").into(),
            value: r.de(Tipo::Nc).to_string(),
            note: String::new(),
        },
        Kpi {
            label: tx("rastreio-8d").into(),
            value: r.de(Tipo::OitoD).to_string(),
            note: String::new(),
        },
        Kpi {
            label: tx("rastreio-pedem_atencao").into(),
            value: r.alertas().to_string(),
            note: String::new(),
        },
    ]);
    if r.ocorrencias.is_empty() {
        doc.callout(
            Tone::Info,
            tx("rastreio-nada"),
            tx("rastreio-nada_explicacao"),
        );
    } else if r.alertas() > 0 {
        doc.callout(
            Tone::Warn,
            &fx("rastreio-n_pedem_atencao", &[("n", vx(&r.alertas()))]),
            tx("rastreio-pedem_atencao_explicacao"),
        );
    }
    doc.heading(tx("rastreio-linha_do_tempo"));
    let cab = [
        tx("rastreio-data"),
        tx("rastreio-tipo"),
        tx("rastreio-lote"),
        tx("rastreio-onde"),
        tx("rastreio-o_que"),
        tx("rastreio-situacao"),
    ];
    let linhas = r
        .ocorrencias
        .iter()
        .map(|o| {
            vec![
                crate::datas::dt(&o.data),
                o.tipo.nome(),
                o.lote.clone(),
                o.onde.clone(),
                o.o_que.clone(),
                o.situacao.clone(),
            ]
        })
        .collect();
    doc.table(
        tx("rastreio-linha_do_tempo"),
        &cab,
        linhas,
        &[0.11, 0.11, 0.1, 0.2, 0.28, 0.2],
    );
    doc
}

/// O nome do arquivo do relatório (sem extensão).
pub fn arquivo(busca: &str) -> String {
    let mut t = String::new();
    for c in busca.trim().to_lowercase().chars() {
        if c.is_alphanumeric() {
            t.push(c);
        } else if !t.ends_with('_') {
            t.push('_');
        }
    }
    format!("rastreio_lote_{}", t.trim_matches('_'))
}

#[derive(Default)]
pub struct TelaRastreio {
    /// O lote ou a OP digitada.
    pub busca: String,
    /// Pôr o cursor na busca no próximo quadro (Ctrl+F).
    pub focar: bool,
}

impl TelaRastreio {
    /// O rastreio do que está no campo.
    pub fn resultado(&self, s: &Sessao) -> Rastreio {
        rastrear(s, &self.busca)
    }

    /// Grava o relatório do rastreio em HTML e PDF nos relatórios da unidade.
    pub fn exportar(&self, s: &mut Sessao) -> bool {
        let r = self.resultado(s);
        if r.busca.is_empty() {
            return false;
        }
        let data = utsim_estudo::hoje();
        let Some(u) = s.unidade.as_ref() else {
            return false;
        };
        let doc = documento(&r, &u.manifesto.nome, &data);
        let t = utsim_estudo::relatorio::modelo_do_app(&crate::identidade());
        let emitido = format!("{}, {}", u.autor(), crate::datas::dt(&data));
        let pdf = utsim_estudo::relatorio::pdf(&doc, &t, &emitido);
        let html = utsim_estudo::relatorio::html(&doc, &t, &emitido);
        let nome = arquivo(&r.busca);
        let g = u
            .gravar_relatorio(&format!("{nome}.pdf"), &pdf)
            .and_then(|_| u.gravar_relatorio(&format!("{nome}.html"), html.as_bytes()));
        match g {
            Ok(p) => {
                s.avisar(fx(
                    "rastreio-gravado",
                    &[("p", vx(&p.with_extension("pdf").display()))],
                ));
                true
            }
            Err(e) => {
                s.falhar(e.to_string());
                false
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) -> Option<crate::acoes::Ir> {
        s.unidade.as_ref()?;
        crate::comum::cabecalho(ui, tx("rastreio-titulo"), tx("rastreio-explicacao"), None);
        let mut exportar = false;
        ui.horizontal(|ui| {
            let rotulo = ui.label(tx("rastreio-lote_ou_op"));
            let campo = ui
                .add(
                    egui::TextEdit::singleline(&mut self.busca)
                        .hint_text(tx("rastreio-busca_dica"))
                        .desired_width(220.0),
                )
                .labelled_by(rotulo.id);
            if std::mem::take(&mut self.focar) {
                campo.request_focus();
            }
            exportar = ui
                .add_enabled(
                    !self.busca.trim().is_empty(),
                    egui::Button::new(tx("rastreio-exportar")),
                )
                .clicked();
        });
        if exportar {
            self.exportar(s);
        }
        ui.add_space(8.0);
        if self.busca.trim().is_empty() {
            crate::comum::primeiro_passo(ui, tx("rastreio-primeiro_passo"));
            let v = lotes_recentes(s);
            if !v.is_empty() {
                ui.add_space(8.0);
                ui.strong(tx("rastreio-recentes"));
                egui::Grid::new("rastreio_recentes")
                    .striped(true)
                    .spacing([14.0, 4.0])
                    .show(ui, |ui| {
                        for l in v.iter() {
                            if ui.button(&l.lote).clicked() {
                                self.busca = l.lote.clone();
                            }
                            ui.label(crate::datas::dt(&l.data));
                            if l.nc_abertas > 0 {
                                ui.colored_label(
                                    AMBAR,
                                    fx("rastreio-nc_abertas", &[("n", vx(&l.nc_abertas))]),
                                );
                            }
                            ui.end_row();
                        }
                    });
            }
            return None;
        }
        let r = self.resultado(s);
        if r.ocorrencias.is_empty() {
            ui.weak(tx("rastreio-nada_explicacao"));
            return None;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(fx(
                "rastreio-resumo",
                &[
                    ("l", vx(&r.lotes().join(", "))),
                    ("n", vx(&r.ocorrencias.len())),
                ],
            ));
            if r.alertas() > 0 {
                ui.colored_label(
                    AMBAR,
                    fx("rastreio-n_pedem_atencao", &[("n", vx(&r.alertas()))]),
                );
            }
        });
        ui.add_space(6.0);
        let mut ir = None;
        egui::Grid::new("rastreio_linha_do_tempo")
            .striped(true)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    tx("rastreio-data"),
                    tx("rastreio-tipo"),
                    tx("rastreio-lote"),
                    tx("rastreio-onde"),
                    tx("rastreio-o_que"),
                    tx("rastreio-situacao"),
                    "",
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for o in &r.ocorrencias {
                    ui.label(crate::datas::dt(&o.data));
                    ui.label(o.tipo.nome());
                    ui.monospace(&o.lote);
                    ui.label(&o.onde);
                    ui.label(&o.o_que);
                    if o.alerta {
                        ui.colored_label(AMBAR, &o.situacao);
                    } else {
                        ui.label(&o.situacao);
                    }
                    let destino = match o.tipo {
                        Tipo::Nc if !o.id.is_empty() => Some(crate::acoes::Ir::Nc(o.id.clone())),
                        Tipo::OitoD | Tipo::Contencao if !o.id.is_empty() => {
                            Some(crate::acoes::Ir::OitoD(o.id.clone()))
                        }
                        _ => None,
                    };
                    match destino {
                        Some(d) => {
                            if ui.small_button(tx("rastreio-abrir")).clicked() {
                                ir = Some(d);
                            }
                        }
                        None => {
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            });
        ir
    }
}
