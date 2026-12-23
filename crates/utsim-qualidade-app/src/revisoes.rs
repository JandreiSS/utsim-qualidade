//! A revisão e a aprovação dos documentos da unidade: o plano de controle, o plano de
//! inspeção e a PFMEA de cada posto, e os limites congelados do CEP da unidade. Cada revisão tem o número, a data, quem fez, o motivo, o que
//! mudou desde a anterior e quem aprovou. A revisão guarda o retrato do documento naquele
//! momento: o que mudou é a diferença entre os retratos, sem precisar escrever à mão, e a
//! tela avisa quando o documento mudou depois da última revisão. O relatório de cada
//! documento leva a revisão no rodapé. Cada posto tem a sua revisão dos documentos por posto;
//! um posto sem revisão própria fica com a parte dele da última revisão da unidade inteira
//! (como eram as revisões antes), e a lista mestra mostra onde cada documento de cada posto
//! está.

use std::collections::BTreeMap;

use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utsim_ferramentas::relatorios::Document;
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};
use utsim_qualidade_core::planos::{CONTROLE, INSPECAO, LinhaControle, LinhaInspecao};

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
    PlanoInspecao,
}

impl Documento {
    pub const TODOS: [Documento; 4] = [
        Documento::PlanoControle,
        Documento::PlanoInspecao,
        Documento::Pfmea,
        Documento::LimitesCep,
    ];

    /// Os documentos que cada posto revisa por si (os limites do CEP são da unidade).
    pub fn por_posto(self) -> bool {
        self != Documento::LimitesCep
    }

    /// A posição em [`Documento::TODOS`].
    pub fn indice(self) -> usize {
        Self::TODOS.iter().position(|d| *d == self).unwrap_or(0)
    }

    pub fn nome(self) -> &'static str {
        match self {
            Documento::PlanoControle => tx("revisoes-doc_plano"),
            Documento::PlanoInspecao => tx("revisoes-doc_inspecao"),
            Documento::Pfmea => tx("revisoes-doc_pfmea"),
            Documento::LimitesCep => tx("revisoes-doc_limites"),
        }
    }

    /// A coleção da unidade que o documento é.
    pub fn colecao(self) -> &'static str {
        match self {
            Documento::PlanoControle => CONTROLE,
            Documento::PlanoInspecao => INSPECAO,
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
    /// O posto (id) da revisão; vazio: a unidade inteira.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub posto: String,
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
    retrato_rc(s, d).as_ref().clone()
}

/// Como [`retrato`], repartido entre as telas ([`crate::comum::guardado`]).
fn retrato_rc(s: &Sessao, d: Documento) -> std::rc::Rc<BTreeMap<String, Value>> {
    crate::comum::guardado_de(s, d.colecao(), &[d.colecao()], |u| {
        u.estado()
            .brutos(d.colecao())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    })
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
        Documento::PlanoInspecao => (texto_de(v, "o_que"), posto),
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

/// As revisões de um documento feitas para `posto` (vazio: as da unidade inteira), da mais
/// nova para a mais antiga.
pub fn revisoes_no(s: &Sessao, d: Documento, posto: &str) -> Vec<Revisao> {
    let mut v: Vec<Revisao> = crate::comum::lista::<Revisao>(s, COLECAO)
        .iter()
        .filter(|r| r.documento == d && r.posto == posto)
        .cloned()
        .collect();
    v.sort_by_key(|r| std::cmp::Reverse(r.numero));
    v
}

/// As revisões da unidade inteira de um documento, da mais nova para a mais antiga.
pub fn do_documento(s: &Sessao, d: Documento) -> Vec<Revisao> {
    revisoes_no(s, d, "")
}

/// Só os registros de `posto` (vazio: todos).
fn do_posto(r: &BTreeMap<String, Value>, posto: &str) -> BTreeMap<String, Value> {
    r.iter()
        .filter(|(_, v)| posto.is_empty() || texto_de(v, "posto") == posto)
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// O documento de `posto` como está agora (vazio: o da unidade inteira).
pub fn retrato_no(s: &Sessao, d: Documento, posto: &str) -> BTreeMap<String, Value> {
    do_posto(&retrato_rc(s, d), posto)
}

/// A revisão que vale para o documento de um posto: a última dele, ou, sem nenhuma, a
/// última da unidade inteira (com o retrato reduzido ao posto).
#[derive(Clone, Debug, PartialEq)]
pub struct Base {
    pub revisao: Revisao,
    /// O retrato da revisão, só com os registros do posto.
    pub retrato: BTreeMap<String, Value>,
    /// Veio da revisão da unidade inteira.
    pub da_unidade: bool,
}

pub fn base(s: &Sessao, d: Documento, posto: &str) -> Option<Base> {
    if let Some(r) = revisoes_no(s, d, posto).into_iter().next() {
        return Some(Base {
            retrato: r.retrato.clone(),
            revisao: r,
            da_unidade: false,
        });
    }
    if posto.is_empty() {
        return None;
    }
    let r = do_documento(s, d).into_iter().next()?;
    Some(Base {
        retrato: do_posto(&r.retrato, posto),
        revisao: r,
        da_unidade: true,
    })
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

/// A situação do documento da unidade inteira: o retrato de agora contra o da última revisão.
pub fn situacao(s: &Sessao, d: Documento) -> Situacao {
    situacao_no(s, d, "")
}

/// A situação do documento de `posto` (vazio: a unidade inteira).
pub fn situacao_no(s: &Sessao, d: Documento, posto: &str) -> Situacao {
    let agora = retrato_no(s, d, posto);
    let b = base(s, d, posto);
    let Some(b) = b.filter(|b| !(b.da_unidade && b.retrato.is_empty())) else {
        return if agora.is_empty() {
            Situacao::Vazio
        } else {
            Situacao::SemRevisao
        };
    };
    let n = b.revisao.numero;
    if b.retrato != agora {
        let postos = crate::comum::postos(s);
        return Situacao::Mudou(n, diferencas(d, &b.retrato, &agora, &postos));
    }
    if b.revisao.aprovada() {
        Situacao::Aprovado(n)
    } else {
        Situacao::AguardandoAprovacao(n)
    }
}

/// O texto do rodapé do relatório do documento: a revisão, a data e a aprovação. Com
/// revisões por posto, a situação de cada posto.
pub fn rodape(s: &Sessao, d: Documento) -> String {
    let por_posto = d.por_posto()
        && s.unidade.as_ref().is_some_and(|u| {
            u.estado()
                .lista::<Revisao>(COLECAO)
                .iter()
                .any(|r| r.documento == d && !r.posto.is_empty())
        });
    if por_posto {
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        return postos_com_documentos(s)
            .iter()
            .filter_map(|p| {
                let x = situacao_no(s, d, p);
                (x != Situacao::Vazio).then(|| {
                    fx(
                        "revisoes-rodape_posto",
                        &[("p", vx(&nome_do_posto(&postos, p))), ("s", vx(&x.texto()))],
                    )
                })
            })
            .collect::<Vec<_>>()
            .join("; ");
    }
    let revs = do_documento(s, d);
    let Some(r) = revs.first() else {
        return tx("revisoes-rodape_sem_revisao").into();
    };
    let mut t = if r.aprovada() {
        fx(
            "revisoes-rodape_aprovada",
            &[
                ("n", vx(&r.numero)),
                ("d", vx(&crate::datas::dt(&r.data))),
                ("a", vx(&r.aprovado_por)),
                ("e", vx(&crate::datas::dt(&r.aprovado_em))),
            ],
        )
    } else {
        fx(
            "revisoes-rodape_aguardando",
            &[("n", vx(&r.numero)), ("d", vx(&crate::datas::dt(&r.data)))],
        )
    };
    if r.retrato != retrato(s, d) {
        t = format!("{t} · {}", tx("revisoes-rodape_mudou"));
    }
    t
}

/// Cria a revisão seguinte do documento da unidade inteira. Devolve o número.
pub fn revisar(s: &mut Sessao, d: Documento, motivo: &str) -> Option<u32> {
    revisar_no(s, d, "", motivo)
}

/// Cria a revisão seguinte do documento de `posto` (vazio: a unidade inteira) com o retrato
/// de agora. A primeira de um posto continua a numeração da revisão da unidade que valia
/// para ele. Devolve o número.
pub fn revisar_no(s: &mut Sessao, d: Documento, posto: &str, motivo: &str) -> Option<u32> {
    if motivo.trim().is_empty() {
        s.falhar(tx("revisoes-informe_motivo"));
        return None;
    }
    if !d.por_posto() && !posto.is_empty() {
        return None;
    }
    let agora = retrato_no(s, d, posto);
    let b = base(s, d, posto);
    if b.as_ref().is_some_and(|b| b.retrato == agora) {
        s.falhar(tx("revisoes-nada_mudou"));
        return None;
    }
    let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
    let antes = b.as_ref().map(|b| b.retrato.clone()).unwrap_or_default();
    let numero = b.as_ref().map_or(1, |b| b.revisao.numero + 1);
    let u = s.unidade.as_mut()?;
    let r = Revisao {
        id: String::new(),
        documento: d,
        posto: posto.to_string(),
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
    let nome = if posto.is_empty() {
        d.nome().to_string()
    } else {
        format!("{} ({})", d.nome(), nome_do_posto(&postos, posto))
    };
    s.resultado(
        res,
        &fx("revisoes-criada", &[("n", vx(&numero)), ("d", vx(&nome))]),
    );
    ok.then_some(numero)
}

/// Aprova a última revisão do documento da unidade inteira.
pub fn aprovar(s: &mut Sessao, d: Documento, pin: &str) -> bool {
    aprovar_no(s, d, "", pin)
}

/// Aprova a última revisão do documento de `posto` em nome de quem está com a unidade
/// aberta, que tem de aprovar revisões e confirmar o seu PIN
/// ([`crate::aprovadores::conferir`]). Quem aprova não pode ser quem revisou, e a revisão
/// tem de ser o documento de agora. Um posto sem revisão própria aprova a da unidade
/// inteira que vale para ele.
pub fn aprovar_no(s: &mut Sessao, d: Documento, posto: &str, pin: &str) -> bool {
    let Some(b) = base(s, d, posto) else {
        return false;
    };
    if b.da_unidade && !posto.is_empty() {
        return aprovar_no(s, d, "", pin);
    }
    let mut r = b.revisao;
    if r.aprovada() {
        return false;
    }
    if r.retrato != retrato_no(s, d, posto) {
        s.falhar(tx("revisoes-mudou_antes_de_aprovar"));
        return false;
    }
    if crate::aprovadores::autor(s)
        .to_lowercase()
        .eq(&r.autor.trim().to_lowercase())
    {
        s.falhar(tx("revisoes-mesmo_autor"));
        return false;
    }
    let aprovador =
        match crate::aprovadores::conferir(s, Some(crate::aprovadores::Doc::Revisao), pin) {
            Ok(n) => n,
            Err(e) => {
                s.falhar(e);
                return false;
            }
        };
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

/// Os postos com algum documento por posto (com registros ou revisões), em ordem de nome.
pub fn postos_com_documentos(s: &Sessao) -> Vec<String> {
    if s.unidade.is_none() {
        return Vec::new();
    }
    let mut ids: std::collections::HashSet<String> = Default::default();
    for d in Documento::TODOS.into_iter().filter(|d| d.por_posto()) {
        for v in retrato_rc(s, d).values() {
            ids.insert(texto_de(v, "posto"));
        }
    }
    for r in crate::comum::lista::<Revisao>(s, COLECAO).iter() {
        ids.insert(r.posto.clone());
    }
    let mut v: Vec<Posto> = crate::comum::postos(s)
        .iter()
        .filter(|p| ids.contains(&p.id))
        .cloned()
        .collect();
    v.sort_by_key(|p| p.nome.to_lowercase());
    v.into_iter().map(|p| p.id).collect()
}

/// Uma linha da lista mestra: um documento de um posto (vazio: da unidade) e onde está.
#[derive(Clone, Debug, PartialEq)]
pub struct LinhaMestra {
    pub posto: String,
    pub documento: Documento,
    pub situacao: Situacao,
    /// A revisão que vale (a do posto ou a da unidade).
    pub base: Option<Base>,
}

impl LinhaMestra {
    /// A revisão: "2", ou "1 (unidade)" quando vem da revisão da unidade inteira.
    pub fn revisao(&self) -> String {
        match &self.base {
            None => "–".into(),
            Some(b) if b.da_unidade => {
                fx("revisoes-rev_da_unidade", &[("n", vx(&b.revisao.numero))])
            }
            Some(b) => b.revisao.numero.to_string(),
        }
    }

    pub fn data(&self) -> String {
        self.base
            .as_ref()
            .map_or_else(String::new, |b| b.revisao.data.clone())
    }

    pub fn aprovacao(&self) -> String {
        match &self.base {
            Some(b) if b.revisao.aprovada() => fx(
                "revisoes-aprovada_por",
                &[
                    ("a", vx(&b.revisao.aprovado_por)),
                    ("e", vx(&crate::datas::dt(&b.revisao.aprovado_em))),
                ],
            ),
            Some(_) => tx("revisoes-a_aprovar").into(),
            None => String::new(),
        }
    }
}

/// A lista mestra: cada documento de cada posto com conteúdo ou revisão, e os limites do
/// CEP da unidade.
pub fn lista_mestra(s: &Sessao) -> Vec<LinhaMestra> {
    crate::comum::guardado_de(
        s,
        "revisoes:lista_mestra",
        // Os documentos, as revisões e os nomes dos postos.
        &[
            CONTROLE,
            INSPECAO,
            crate::pfmea::COLECAO,
            crate::cep::LIMITES,
            COLECAO,
            utsim_posto::POSTOS,
        ],
        |_| lista_mestra_agora(s),
    )
    .as_ref()
    .clone()
}

fn lista_mestra_agora(s: &Sessao) -> Vec<LinhaMestra> {
    let mut v = Vec::new();
    for p in postos_com_documentos(s) {
        for d in Documento::TODOS.into_iter().filter(|d| d.por_posto()) {
            let situacao = situacao_no(s, d, &p);
            if situacao != Situacao::Vazio {
                v.push(LinhaMestra {
                    base: base(s, d, &p).filter(|b| !(b.da_unidade && b.retrato.is_empty())),
                    posto: p.clone(),
                    documento: d,
                    situacao,
                });
            }
        }
    }
    let d = Documento::LimitesCep;
    let situacao = situacao(s, d);
    if situacao != Situacao::Vazio {
        v.push(LinhaMestra {
            posto: String::new(),
            documento: d,
            situacao,
            base: base(s, d, ""),
        });
    }
    v
}

/// O nome do posto na lista mestra (vazio: a unidade inteira).
pub(crate) fn nome_na_lista(postos: &[Posto], id: &str) -> String {
    if id.is_empty() {
        tx("revisoes-unidade_inteira").into()
    } else {
        nome_do_posto(postos, id)
    }
}

/// A lista mestra como documento.
pub fn documento_lista_mestra(
    linhas: &[LinhaMestra],
    postos: &[Posto],
    unidade: &str,
    data: &str,
) -> Document {
    let mut doc = Document {
        title: tx("revisoes-lista_mestra").into(),
        subtitle: fx(
            "painel-subtitulo",
            &[("u", vx(&unidade)), ("d", vx(&crate::datas::dt(data)))],
        ),
        app: crate::TITULO.into(),
        ..Document::default()
    };
    doc.heading(tx("revisoes-lista_mestra"));
    doc.table(
        tx("revisoes-lista_mestra"),
        &[
            tx("revisoes-col_posto"),
            tx("revisoes-col_documento"),
            tx("revisoes-col_situacao"),
            tx("revisoes-rev"),
            tx("revisoes-data"),
            tx("revisoes-aprovacao"),
        ],
        linhas
            .iter()
            .map(|l| {
                vec![
                    nome_na_lista(postos, &l.posto),
                    l.documento.nome().to_string(),
                    l.situacao.texto(),
                    l.revisao(),
                    crate::datas::dt(&l.data()),
                    l.aprovacao(),
                ]
            })
            .collect(),
        &[1.2, 1.3, 1.8, 0.7, 0.9, 1.4],
    );
    doc
}

/// Grava a lista mestra em HTML e PDF nos relatórios da unidade.
pub fn exportar_lista_mestra(s: &mut Sessao) -> bool {
    let data = utsim_estudo::hoje();
    let linhas = lista_mestra(s);
    let Some(u) = s.unidade.as_ref() else {
        return false;
    };
    let doc = documento_lista_mestra(&linhas, &u.postos(), &u.manifesto.nome, &data);
    gravar_documento(s, &doc, "lista_mestra", &data, "")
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
        subtitle: fx(
            "painel-subtitulo",
            &[("u", vx(&unidade)), ("d", vx(&crate::datas::dt(data)))],
        ),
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
        subtitle: fx(
            "painel-subtitulo",
            &[("u", vx(&unidade)), ("d", vx(&crate::datas::dt(data)))],
        ),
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
                    crate::datas::dt(&l.congelado_em),
                    l.dados.clone(),
                ]
            })
            .collect(),
        &[1.5, 1.2, 1.0, 2.5],
    );
    doc
}

/// O plano de inspeção como documento: uma tabela com as linhas, por posto.
pub fn documento_inspecao(
    linhas: &[LinhaInspecao],
    postos: &[Posto],
    unidade: &str,
    data: &str,
) -> Document {
    let mut doc = Document {
        title: tx("revisoes-doc_inspecao").into(),
        subtitle: fx(
            "painel-subtitulo",
            &[("u", vx(&unidade)), ("d", vx(&crate::datas::dt(data)))],
        ),
        app: crate::TITULO.into(),
        ..Document::default()
    };
    let mut v: Vec<&LinhaInspecao> = linhas.iter().collect();
    v.sort_by(|a, b| {
        nome_do_posto(postos, &a.posto)
            .cmp(&nome_do_posto(postos, &b.posto))
            .then(a.o_que.cmp(&b.o_que))
    });
    doc.heading(tx("revisoes-doc_inspecao"));
    doc.table(
        tx("revisoes-doc_inspecao"),
        &[
            tx("revisoes-col_posto"),
            tx("revisoes-col_o_que"),
            tx("revisoes-col_como"),
            tx("revisoes-col_quando"),
            tx("revisoes-col_quem"),
        ],
        v.iter()
            .map(|l| {
                vec![
                    nome_do_posto(postos, &l.posto),
                    l.o_que.clone(),
                    l.como.clone(),
                    crate::datas::dt(&l.quando),
                    l.quem.clone(),
                ]
            })
            .collect(),
        &[1.2, 1.5, 1.5, 1.1, 1.0],
    );
    doc
}

/// Grava `doc` em HTML e PDF nos relatórios da unidade, com `rev` no rodapé.
fn gravar_documento(s: &mut Sessao, doc: &Document, arquivo: &str, data: &str, rev: &str) -> bool {
    let Some(u) = s.unidade.as_ref() else {
        return false;
    };
    let id = crate::identidade();
    let t = utsim_estudo::relatorio::modelo_do_app(&id);
    let emitido = if rev.is_empty() {
        format!("{}, {}", u.autor(), crate::datas::dt(data))
    } else {
        format!("{}, {} · {rev}", u.autor(), crate::datas::dt(data))
    };
    let pdf = utsim_estudo::relatorio::pdf(doc, &t, &emitido);
    let html = utsim_estudo::relatorio::html(doc, &t, &emitido);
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
            Documento::PlanoInspecao => {
                let linhas: Vec<LinhaInspecao> = u.estado().lista(INSPECAO);
                documento_inspecao(&linhas, &u.postos(), &nome, &data)
            }
            _ => documento_limites(&crate::cep::TelaCep::congelados(s), &nome, &data),
        }
    };
    let arquivo = match d {
        Documento::PlanoControle => "plano_controle",
        Documento::PlanoInspecao => "plano_inspecao",
        _ => "limites_cep",
    };
    gravar_documento(s, &doc, arquivo, &data, &rev)
}

#[derive(Default)]
pub struct TelaRevisoes {
    /// O posto dos documentos por posto (id; vazio: o primeiro).
    pub posto: String,
    /// O motivo da próxima revisão de cada documento (na ordem de [`Documento::TODOS`]).
    pub motivo: [String; 4],
    /// Quem aprova, por documento.
    pub aprovador: [String; 4],
}

impl TelaRevisoes {
    /// O posto mostrado: o escolhido, se ainda tem documento, ou o primeiro.
    pub fn posto_atual(&self, postos: &[String]) -> String {
        if postos.contains(&self.posto) {
            self.posto.clone()
        } else {
            postos.first().cloned().unwrap_or_default()
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        if s.unidade.is_none() {
            return;
        }
        crate::comum::cabecalho(ui, tx("revisoes-titulo"), tx("revisoes-explicacao"), None);
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let com_doc = postos_com_documentos(s);
        let posto = self.posto_atual(&com_doc);
        self.lista_mestra_ui(ui, s, &postos, &posto);
        if !com_doc.is_empty() {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(tx("revisoes-posto"));
                egui::ComboBox::from_id_salt("revisoes_posto")
                    .selected_text(nome_do_posto(&postos, &posto))
                    .show_ui(ui, |ui| {
                        for p in &com_doc {
                            if ui
                                .selectable_label(*p == posto, nome_do_posto(&postos, p))
                                .clicked()
                            {
                                self.trocar_posto(p);
                            }
                        }
                    });
            });
        }
        for d in Documento::TODOS {
            let p = if d.por_posto() { posto.as_str() } else { "" };
            if d.por_posto() && p.is_empty() {
                continue;
            }
            ui.add_space(6.0);
            self.documento_ui(ui, s, d, p, &postos);
        }
    }

    fn trocar_posto(&mut self, p: &str) {
        if self.posto != p {
            self.posto = p.to_string();
            self.motivo = Default::default();
            self.aprovador = Default::default();
        }
    }

    fn lista_mestra_ui(
        &mut self,
        ui: &mut egui::Ui,
        s: &mut Sessao,
        postos: &[Posto],
        atual: &str,
    ) {
        let linhas = lista_mestra(s);
        ui.horizontal(|ui| {
            ui.strong(tx("revisoes-lista_mestra"));
            if !linhas.is_empty()
                && ui
                    .small_button(tx("revisoes-exportar"))
                    .on_hover_text(tx("revisoes-exportar_lista_dica"))
                    .clicked()
            {
                exportar_lista_mestra(s);
            }
        });
        if linhas.is_empty() {
            crate::comum::primeiro_passo_em(
                ui,
                tx("revisoes-lista_vazia"),
                &[
                    (crate::app::Tela::Planos, tx("app-planos")),
                    (crate::app::Tela::Pfmea, tx("app-pfmea")),
                    (crate::app::Tela::Cep, tx("app-cep")),
                ],
            );
            return;
        }
        let mut abrir = None;
        egui::Grid::new("revisoes_lista_mestra")
            .striped(true)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    tx("revisoes-col_posto"),
                    tx("revisoes-col_documento"),
                    tx("revisoes-col_situacao"),
                    tx("revisoes-rev"),
                    tx("revisoes-data"),
                    tx("revisoes-aprovacao"),
                    "",
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for l in &linhas {
                    ui.label(nome_na_lista(postos, &l.posto));
                    ui.label(l.documento.nome());
                    if l.situacao.pede_acao() {
                        ui.colored_label(AMBAR, l.situacao.texto());
                    } else {
                        ui.label(l.situacao.texto());
                    }
                    ui.label(l.revisao());
                    ui.label(crate::datas::dt(&l.data()));
                    ui.label(l.aprovacao());
                    if !l.posto.is_empty() && l.posto != atual {
                        if ui.small_button(tx("revisoes-abrir")).clicked() {
                            abrir = Some(l.posto.clone());
                        }
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
        if let Some(p) = abrir {
            self.trocar_posto(&p);
        }
    }

    fn documento_ui(
        &mut self,
        ui: &mut egui::Ui,
        s: &mut Sessao,
        d: Documento,
        posto: &str,
        postos: &[Posto],
    ) {
        let k = d.indice();
        let sit = situacao_no(s, d, posto);
        let b = base(s, d, posto);
        let mut revs = revisoes_no(s, d, posto);
        let proprias = revs.len();
        if !posto.is_empty() {
            revs.extend(do_documento(s, d));
        }
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if posto.is_empty() {
                    ui.strong(fx("revisoes-doc_da_unidade", &[("d", vx(&d.nome()))]));
                } else {
                    ui.strong(fx(
                        "revisoes-doc_do_posto",
                        &[
                            ("d", vx(&d.nome())),
                            ("p", vx(&nome_do_posto(postos, posto))),
                        ],
                    ));
                }
                if sit.pede_acao() {
                    ui.colored_label(AMBAR, sit.texto());
                } else {
                    ui.label(sit.texto());
                }
                if b.as_ref().is_some_and(|b| b.da_unidade) && sit != Situacao::SemRevisao {
                    ui.weak(tx("revisoes-vale_a_da_unidade"));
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
                        let rotulo = ui.label(tx("revisoes-motivo"));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.motivo[k])
                                .hint_text(tx("revisoes-motivo_dica"))
                                .desired_width(420.0),
                        )
                        .labelled_by(rotulo.id);
                        if ui
                            .add_enabled(
                                !self.motivo[k].trim().is_empty(),
                                egui::Button::new(tx("revisoes-nova_revisao")),
                            )
                            .clicked()
                            && revisar_no(s, d, posto, &self.motivo[k]).is_some()
                        {
                            self.motivo[k].clear();
                        }
                    });
                }
            }
            if let Situacao::AguardandoAprovacao(_) = sit
                && crate::aprovadores::pin_ui(
                    ui,
                    &crate::aprovadores::autor(s),
                    &mut self.aprovador[k],
                    ("rev_pin", k),
                )
            {
                aprovar_no(s, d, posto, &self.aprovador[k]);
                self.aprovador[k].clear();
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
                    for (i, r) in revs.iter().enumerate() {
                        if i < proprias {
                            ui.label(r.numero.to_string());
                        } else {
                            ui.weak(fx("revisoes-rev_da_unidade", &[("n", vx(&r.numero))]));
                        }
                        ui.label(crate::datas::dt(&r.data));
                        ui.label(&r.autor);
                        if r.aprovada() {
                            ui.label(fx(
                                "revisoes-aprovada_por",
                                &[
                                    ("a", vx(&r.aprovado_por)),
                                    ("e", vx(&crate::datas::dt(&r.aprovado_em))),
                                ],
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
