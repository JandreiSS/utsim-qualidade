//! A revisão e a aprovação dos documentos da unidade: o plano de controle, a PFMEA e os
//! limites congelados do CEP. Cada revisão tem o número, a data, quem fez, o motivo, o que
//! mudou desde a anterior e quem aprovou. A revisão guarda o retrato do documento naquele
//! momento: o que mudou é a diferença entre os retratos, sem precisar escrever à mão, e a
//! tela avisa quando o documento mudou depois da última revisão. O relatório de cada
//! documento leva a revisão no rodapé.

use std::collections::BTreeMap;

use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utsim_ferramentas::relatorios::Document;
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};

use crate::comum::AMBAR;
use crate::texto::{fx, tx, vx};

/// Coleção das revisões.
pub const COLECAO: &str = "revisoes";

/// Os documentos sob revisão.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Documento {
    #[default]
    PlanoControle,
    Pfmea,
    LimitesCep,
}

impl Documento {
    pub const TODOS: [Documento; 3] = [
        Documento::PlanoControle,
        Documento::Pfmea,
        Documento::LimitesCep,
    ];

    pub fn nome(self) -> &'static str {
        match self {
            Documento::PlanoControle => tx("revisoes-doc_plano"),
            Documento::Pfmea => tx("revisoes-doc_pfmea"),
            Documento::LimitesCep => tx("revisoes-doc_limites"),
        }
    }

    /// A coleção da unidade que o documento é.
    pub fn colecao(self) -> &'static str {
        match self {
            Documento::PlanoControle => CONTROLE,
            Documento::Pfmea => crate::pfmea::COLECAO,
            Documento::LimitesCep => crate::cep::LIMITES,
        }
    }
}

/// Uma revisão de um documento.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Revisao {
    #[serde(default)]
    pub id: String,
    pub documento: Documento,
    /// 1, 2, 3...
    pub numero: u32,
    /// `AAAA-MM-DD`.
    pub data: String,
    #[serde(default)]
    pub autor: String,
    /// Por que o documento foi revisado.
    #[serde(default)]
    pub motivo: String,
    /// O que mudou desde a revisão anterior (feito dos retratos na hora da revisão).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mudancas: Vec<String>,
    /// O documento nesta revisão: cada registro da coleção, pelo id.
    #[serde(default)]
    pub retrato: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub aprovado_por: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub aprovado_em: String,
}

impl Revisao {
    pub fn aprovada(&self) -> bool {
        !self.aprovado_por.trim().is_empty()
    }
}

/// O documento como está agora na unidade.
pub fn retrato(s: &Sessao, d: Documento) -> BTreeMap<String, Value> {
    s.unidade
        .as_ref()
        .map(|u| {
            u.estado()
                .brutos(d.colecao())
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
        .unwrap_or_default()
}

fn texto_de(v: &Value, campo: &str) -> String {
    v.get(campo)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn nome_do_posto(postos: &[Posto], id: &str) -> String {
    postos
        .iter()
        .find(|p| p.id == id)
        .map_or_else(|| id.to_string(), |p| p.nome.clone())
}

/// Como um registro do documento é chamado nas mudanças.
fn rotulo(d: Documento, v: &Value, postos: &[Posto]) -> String {
    let posto = nome_do_posto(postos, &texto_de(v, "posto"));
    let (nome, onde) = match d {
        Documento::PlanoControle => (texto_de(v, "caracteristica"), posto),
        Documento::Pfmea => (texto_de(v, "modo"), posto),
        Documento::LimitesCep => (texto_de(v, "caracteristica"), texto_de(v, "objeto")),
    };
    if onde.is_empty() {
        nome
    } else {
        format!("{nome} ({onde})")
    }
}

/// O que mudou de `antes` para `depois`: os registros incluídos, removidos e alterados (com
/// os campos que mudaram).
pub fn diferencas(
    d: Documento,
    antes: &BTreeMap<String, Value>,
    depois: &BTreeMap<String, Value>,
    postos: &[Posto],
) -> Vec<String> {
    let mut v = Vec::new();
    for (k, x) in depois {
        match antes.get(k) {
            None => v.push(fx("revisoes-incluido", &[("r", vx(&rotulo(d, x, postos)))])),
            Some(a) if a != x => {
                let mut campos: Vec<&str> = Vec::new();
                let vazio = serde_json::Map::new();
                let ao = a.as_object().unwrap_or(&vazio);
                let xo = x.as_object().unwrap_or(&vazio);
                for c in ao.keys().chain(xo.keys()) {
                    if c != "id" && ao.get(c) != xo.get(c) && !campos.contains(&c.as_str()) {
                        campos.push(c);
                    }
                }
                v.push(fx(
                    "revisoes-alterado",
                    &[
                        ("r", vx(&rotulo(d, x, postos))),
                        ("c", vx(&campos.join(", "))),
                    ],
                ));
            }
            Some(_) => {}
        }
    }
    for (k, a) in antes {
        if !depois.contains_key(k) {
            v.push(fx("revisoes-removido", &[("r", vx(&rotulo(d, a, postos)))]));
        }
    }
    v
}

/// As revisões da unidade, de um documento, da mais nova para a mais antiga.
pub fn do_documento(s: &Sessao, d: Documento) -> Vec<Revisao> {
    let mut v: Vec<Revisao> = s
        .unidade
        .as_ref()
        .map(|u| u.estado().lista(COLECAO))
        .unwrap_or_default()
        .into_iter()
        .filter(|r: &Revisao| r.documento == d)
        .collect();
    v.sort_by_key(|r| std::cmp::Reverse(r.numero));
    v
}

/// Onde o documento está.
#[derive(Clone, Debug, PartialEq)]
pub enum Situacao {
    /// Vazio e sem revisão: nada a revisar.
    Vazio,
    /// Tem conteúdo e nunca foi revisado.
    SemRevisao,
    /// Igual à última revisão, que espera aprovação.
    AguardandoAprovacao(u32),
    /// Igual à última revisão, aprovada.
    Aprovado(u32),
    /// Mudou depois da última revisão (o número dela e o que mudou).
    Mudou(u32, Vec<String>),
}

impl Situacao {
    /// Pede alguém: revisar ou aprovar.
    pub fn pede_acao(&self) -> bool {
        !matches!(self, Situacao::Vazio | Situacao::Aprovado(_))
    }

    pub fn texto(&self) -> String {
        match self {
            Situacao::Vazio => tx("revisoes-vazio").into(),
            Situacao::SemRevisao => tx("revisoes-sem_revisao").into(),
            Situacao::AguardandoAprovacao(n) => fx("revisoes-aguardando", &[("n", vx(n))]),
            Situacao::Aprovado(n) => fx("revisoes-aprovada_n", &[("n", vx(n))]),
            Situacao::Mudou(n, m) => fx(
                "revisoes-mudou_depois",
                &[("n", vx(n)), ("m", vx(&m.len()))],
            ),
        }
    }
}

/// A situação do documento: o retrato de agora contra o da última revisão.
pub fn situacao(s: &Sessao, d: Documento) -> Situacao {
    let agora = retrato(s, d);
    let revs = do_documento(s, d);
    let Some(ultima) = revs.first() else {
        return if agora.is_empty() {
            Situacao::Vazio
        } else {
            Situacao::SemRevisao
        };
    };
    if ultima.retrato != agora {
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        return Situacao::Mudou(
            ultima.numero,
            diferencas(d, &ultima.retrato, &agora, &postos),
        );
    }
    if ultima.aprovada() {
        Situacao::Aprovado(ultima.numero)
    } else {
        Situacao::AguardandoAprovacao(ultima.numero)
    }
}

/// O texto do rodapé do relatório do documento: a revisão, a data e a aprovação.
pub fn rodape(s: &Sessao, d: Documento) -> String {
    let revs = do_documento(s, d);
    let Some(r) = revs.first() else {
        return tx("revisoes-rodape_sem_revisao").into();
    };
    let mut t = if r.aprovada() {
        fx(
            "revisoes-rodape_aprovada",
            &[
                ("n", vx(&r.numero)),
                ("d", vx(&r.data)),
                ("a", vx(&r.aprovado_por)),
                ("e", vx(&r.aprovado_em)),
            ],
        )
    } else {
        fx(
            "revisoes-rodape_aguardando",
            &[("n", vx(&r.numero)), ("d", vx(&r.data))],
        )
    };
    if r.retrato != retrato(s, d) {
        t = format!("{t} · {}", tx("revisoes-rodape_mudou"));
    }
    t
}

/// Cria a revisão seguinte do documento com o retrato de agora. Devolve o número.
pub fn revisar(s: &mut Sessao, d: Documento, motivo: &str) -> Option<u32> {
    if motivo.trim().is_empty() {
        s.falhar(tx("revisoes-informe_motivo"));
        return None;
    }
    let agora = retrato(s, d);
    let revs = do_documento(s, d);
    if revs.first().is_some_and(|r| r.retrato == agora) {
        s.falhar(tx("revisoes-nada_mudou"));
        return None;
    }
    let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
    let antes = revs.first().map(|r| r.retrato.clone()).unwrap_or_default();
    let numero = revs.first().map_or(1, |r| r.numero + 1);
    let u = s.unidade.as_mut()?;
    let r = Revisao {
        id: String::new(),
        documento: d,
        numero,
        data: util::hoje(),
        autor: u.autor().to_string(),
        motivo: motivo.trim().to_string(),
        mudancas: diferencas(d, &antes, &agora, &postos),
        retrato: agora,
        aprovado_por: String::new(),
        aprovado_em: String::new(),
    };
    let res = u.gravar(COLECAO, "", &r).map(|_| ());
    let ok = res.is_ok();
    s.resultado(
        res,
        &fx(
            "revisoes-criada",
            &[("n", vx(&numero)), ("d", vx(&d.nome()))],
        ),
    );
    ok.then_some(numero)
}

/// Aprova a última revisão do documento. Quem aprova não pode ser quem revisou, e a
/// revisão tem de ser o documento de agora.
pub fn aprovar(s: &mut Sessao, d: Documento, aprovador: &str) -> bool {
    let aprovador = aprovador.trim();
    if aprovador.is_empty() {
        s.falhar(tx("revisoes-informe_aprovador"));
        return false;
    }
    let revs = do_documento(s, d);
    let Some(mut r) = revs.first().cloned() else {
        return false;
    };
    if r.aprovada() {
        return false;
    }
    if r.retrato != retrato(s, d) {
        s.falhar(tx("revisoes-mudou_antes_de_aprovar"));
        return false;
    }
    if aprovador.eq_ignore_ascii_case(r.autor.trim()) {
        s.falhar(tx("revisoes-mesmo_autor"));
        return false;
    }
    r.aprovado_por = aprovador.to_string();
    r.aprovado_em = util::hoje();
    let Some(u) = s.unidade.as_mut() else {
        return false;
    };
    let res = u.gravar(COLECAO, &r.id, &r).map(|_| ());
    let ok = res.is_ok();
    s.resultado(res, &fx("revisoes-aprovada", &[("n", vx(&r.numero))]));
    ok
}

/// O plano de controle como documento: uma tabela com as linhas, por posto.
pub fn documento_plano(
    linhas: &[LinhaControle],
    postos: &[Posto],
    unidade: &str,
    data: &str,
) -> Document {
    let mut doc = Document {
        title: tx("revisoes-doc_plano").into(),
        subtitle: fx("painel-subtitulo", &[("u", vx(&unidade)), ("d", vx(&data))]),
        app: crate::TITULO.into(),
        ..Document::default()
    };
    let num = |x: Option<f64>| {
        x.map_or_else(
            || "–".to_string(),
            |v| utsim_idiomas::marca_decimal(&v.to_string()),
        )
    };
    let mut v: Vec<&LinhaControle> = linhas.iter().collect();
    v.sort_by(|a, b| {
        nome_do_posto(postos, &a.posto)
            .cmp(&nome_do_posto(postos, &b.posto))
            .then(a.caracteristica.cmp(&b.caracteristica))
    });
    doc.table(
        tx("revisoes-doc_plano"),
        &[
            tx("revisoes-col_posto"),
            tx("revisoes-col_caracteristica"),
            tx("revisoes-col_lie"),
            tx("revisoes-col_lse"),
            tx("revisoes-col_metodo"),
            tx("revisoes-col_frequencia"),
            tx("revisoes-col_amostra"),
            tx("revisoes-col_carta"),
            tx("revisoes-col_reacao"),
        ],
        v.iter()
            .map(|l| {
                vec![
                    nome_do_posto(postos, &l.posto),
                    l.caracteristica.clone(),
                    num(l.lie),
                    num(l.lse),
                    l.metodo.clone(),
                    l.frequencia.clone(),
                    l.tamanho_amostra.to_string(),
                    l.carta.clone(),
                    l.reacao.clone(),
                ]
            })
            .collect(),
        &[1.2, 1.3, 0.6, 0.6, 1.2, 1.1, 0.85, 0.6, 1.8],
    );
    doc
}

/// Os limites congelados como documento: a característica, o nó, a data e os dados.
pub fn documento_limites(
    lim: &[crate::cep::LimitesCongelados],
    unidade: &str,
    data: &str,
) -> Document {
    let mut doc = Document {
        title: tx("revisoes-doc_limites").into(),
        subtitle: fx("painel-subtitulo", &[("u", vx(&unidade)), ("d", vx(&data))]),
        app: crate::TITULO.into(),
        ..Document::default()
    };
    doc.table(
        tx("revisoes-doc_limites"),
        &[
            tx("revisoes-col_caracteristica"),
            tx("revisoes-col_no"),
            tx("revisoes-col_congelado_em"),
            tx("revisoes-col_dados"),
        ],
        lim.iter()
            .map(|l| {
                vec![
                    l.caracteristica.clone(),
                    l.objeto.clone(),
                    l.congelado_em.clone(),
                    l.dados.clone(),
                ]
            })
            .collect(),
        &[1.5, 1.2, 1.0, 2.5],
    );
    doc
}

/// Grava o relatório do documento em HTML e PDF, com a revisão no rodapé.
pub fn exportar(s: &mut Sessao, d: Documento) -> bool {
    if d == Documento::Pfmea {
        return crate::pfmea::exportar(s);
    }
    let data = utsim_estudo::hoje();
    let rev = rodape(s, d);
    let doc = {
        let Some(u) = s.unidade.as_ref() else {
            return false;
        };
        let nome = u.manifesto.nome.clone();
        match d {
            Documento::PlanoControle => {
                let linhas: Vec<LinhaControle> = u.estado().lista(CONTROLE);
                documento_plano(&linhas, &u.postos(), &nome, &data)
            }
            _ => documento_limites(&crate::cep::TelaCep::congelados(s), &nome, &data),
        }
    };
    let arquivo = match d {
        Documento::PlanoControle => "plano_controle",
        _ => "limites_cep",
    };
    let Some(u) = s.unidade.as_ref() else {
        return false;
    };
    let id = crate::identidade();
    let t = utsim_estudo::relatorio::modelo_do_app(&id);
    let emitido = format!("{}, {data} · {rev}", u.autor());
    let pdf = utsim_estudo::relatorio::pdf(&doc, &t, &emitido);
    let html = utsim_estudo::relatorio::html(&doc, &t, &emitido);
    let r = u
        .gravar_relatorio(&format!("{arquivo}.pdf"), &pdf)
        .and_then(|_| u.gravar_relatorio(&format!("{arquivo}.html"), html.as_bytes()));
    match r {
        Ok(p) => {
            let pasta = p
                .parent()
                .map(|d| d.display().to_string())
                .unwrap_or_default();
            s.avisar(fx("revisoes-exportado_em", &[("p", vx(&pasta))]));
            true
        }
        Err(e) => {
            s.falhar(e.to_string());
            false
        }
    }
}

#[derive(Default)]
pub struct TelaRevisoes {
    /// O motivo da próxima revisão de cada documento.
    pub motivo: [String; 3],
    /// Quem aprova, por documento.
    pub aprovador: [String; 3],
}

impl TelaRevisoes {
    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        if s.unidade.is_none() {
            return;
        }
        crate::comum::cabecalho(ui, tx("revisoes-titulo"), tx("revisoes-explicacao"), None);
        for (k, d) in Documento::TODOS.into_iter().enumerate() {
            ui.add_space(6.0);
            self.documento_ui(ui, s, k, d);
        }
    }

    fn documento_ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao, k: usize, d: Documento) {
        let sit = situacao(s, d);
        let revs = do_documento(s, d);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.strong(d.nome());
                if sit.pede_acao() {
                    ui.colored_label(AMBAR, sit.texto());
                } else {
                    ui.label(sit.texto());
                }
                if ui
                    .small_button(tx("revisoes-exportar"))
                    .on_hover_text(tx("revisoes-exportar_dica"))
                    .clicked()
                {
                    exportar(s, d);
                }
            });
            if let Situacao::Mudou(_, m) = &sit {
                for x in m {
                    ui.weak(format!("· {x}"));
                }
            }
            match &sit {
                Situacao::Vazio | Situacao::Aprovado(_) | Situacao::AguardandoAprovacao(_) => {}
                _ => {
                    ui.horizontal(|ui| {
                        ui.label(tx("revisoes-motivo"));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.motivo[k])
                                .hint_text(tx("revisoes-motivo_dica"))
                                .desired_width(420.0),
                        );
                        if ui
                            .add_enabled(
                                !self.motivo[k].trim().is_empty(),
                                egui::Button::new(tx("revisoes-nova_revisao")),
                            )
                            .clicked()
                            && revisar(s, d, &self.motivo[k]).is_some()
                        {
                            self.motivo[k].clear();
                        }
                    });
                }
            }
            if let Situacao::AguardandoAprovacao(_) = sit {
                ui.horizontal(|ui| {
                    ui.label(tx("revisoes-aprovador"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.aprovador[k])
                            .hint_text(tx("revisoes-aprovador_dica"))
                            .desired_width(180.0),
                    );
                    if ui
                        .add_enabled(
                            !self.aprovador[k].trim().is_empty(),
                            egui::Button::new(tx("revisoes-aprovar")),
                        )
                        .clicked()
                        && aprovar(s, d, &self.aprovador[k])
                    {
                        self.aprovador[k].clear();
                    }
                });
            }
            if revs.is_empty() {
                return;
            }
            egui::Grid::new(("revisoes_hist", k))
                .striped(true)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    for c in [
                        tx("revisoes-rev"),
                        tx("revisoes-data"),
                        tx("revisoes-autor"),
                        tx("revisoes-aprovacao"),
                        tx("revisoes-motivo"),
                        tx("revisoes-mudancas"),
                    ] {
                        ui.strong(c);
                    }
                    ui.end_row();
                    for r in &revs {
                        ui.label(r.numero.to_string());
                        ui.label(&r.data);
                        ui.label(&r.autor);
                        if r.aprovada() {
                            ui.label(fx(
                                "revisoes-aprovada_por",
                                &[("a", vx(&r.aprovado_por)), ("e", vx(&r.aprovado_em))],
                            ));
                        } else {
                            ui.colored_label(AMBAR, tx("revisoes-a_aprovar"));
                        }
                        ui.label(&r.motivo);
                        ui.vertical(|ui| {
                            ui.set_min_width(460.0);
                            if r.mudancas.is_empty() {
                                ui.label(tx("revisoes-sem_mudancas"));
                            }
                            for m in &r.mudancas {
                                ui.label(m);
                            }
                        });
                        ui.end_row();
                    }
                });
        });
    }
}
