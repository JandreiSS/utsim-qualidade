//! Os arquivos da unidade que não se leem. A leitura da unidade nunca para por causa de um
//! arquivo ruim: a operação ilegível fica de fora (pode estar chegando pela sincronização) e
//! o registro de tipo errado é pulado (pode ter sido gravado por uma versão mais nova do app).
//! Aqui eles são contados, para o Início dizer qual arquivo, qual o problema e o que fazer.

use eframe::egui;
use serde::de::DeserializeOwned;
use serde_json::Value;
use utsim_posto_ui::Sessao;

use crate::texto::{fx, tx, vx};

/// Um arquivo (ou uma coleção) com problema.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Problema {
    /// O arquivo, relativo à pasta da unidade, ou a coleção.
    pub arquivo: String,
    pub problema: String,
    pub o_que_fazer: String,
}

fn le<T: DeserializeOwned>(v: &Value) -> bool {
    T::deserialize(v).is_ok()
}

/// As coleções que o app lê e o tipo de cada registro.
/// Confere se um registro se lê no tipo da coleção.
type Le = fn(&Value) -> bool;

const COLECOES: &[(&str, Le)] = &[
    (utsim_posto::POSTOS, le::<utsim_posto::Posto>),
    (crate::nc::COLECAO, le::<crate::nc::NaoConformidade>),
    (
        utsim_qualidade_core::oito_d::COLECAO,
        le::<utsim_qualidade_core::oito_d::OitoD>,
    ),
    (
        utsim_qualidade_core::planos::CONTROLE,
        le::<utsim_qualidade_core::planos::LinhaControle>,
    ),
    (
        utsim_qualidade_core::planos::INSPECAO,
        le::<utsim_qualidade_core::planos::LinhaInspecao>,
    ),
    (crate::cep::LIMITES, le::<crate::cep::LimitesCongelados>),
    (crate::coleta::MEDICOES, le::<crate::coleta::Lancamento>),
    (crate::pfmea::COLECAO, le::<crate::pfmea::LinhaFmea>),
    (crate::producao::COLECAO, le::<crate::producao::Apontamento>),
    (
        crate::producao::GRAVACOES,
        le::<crate::producao::GravacaoProducao>,
    ),
    (
        crate::medicoes_gemeo::OPCOES,
        le::<crate::medicoes_gemeo::Opcoes>,
    ),
    (crate::remessas::EXPEDICAO, le::<crate::remessas::Expedicao>),
    (
        crate::remessas::RECEBIMENTO,
        le::<crate::remessas::Recebimento>,
    ),
    (
        crate::auditorias::COLECAO,
        le::<crate::auditorias::Auditoria>,
    ),
    (
        crate::auditorias::FREQUENCIAS,
        le::<crate::auditorias::Frequencias>,
    ),
    (
        crate::qualificacoes::COLECAO,
        le::<crate::qualificacoes::Qualificacao>,
    ),
    (
        crate::instrumentos::COLECAO,
        le::<crate::instrumentos::Instrumento>,
    ),
    (utsim_estudo::ESTUDOS, le::<utsim_estudo::Estudo>),
    (crate::revisoes::COLECAO, le::<crate::revisoes::Revisao>),
    (
        crate::aprovadores::COLECAO,
        le::<crate::aprovadores::Aprovador>,
    ),
    (
        crate::aprovadores::APROVACOES,
        le::<crate::aprovadores::Aprovacao>,
    ),
    (
        crate::analise::COLECAO,
        le::<crate::analise::AnaliseCritica>,
    ),
    (
        crate::custos::LANCAMENTOS,
        le::<utsim_qualidade_core::custos::Lancamento>,
    ),
];

/// Quantos registros de cada coleção não se leem (só as que têm algum).
pub fn registros_ilegiveis(u: &utsim_posto::Unidade) -> Vec<(&'static str, usize)> {
    let e = u.estado();
    COLECOES
        .iter()
        .filter_map(|(c, le)| {
            let n = e.brutos(c).filter(|(_, v)| !le(v)).count();
            (n > 0).then_some((*c, n))
        })
        .collect()
}

/// O texto do erro, curto.
fn curto(e: &str) -> String {
    let e = e.trim();
    match e.char_indices().nth(160) {
        Some((i, _)) => format!("{}…", &e[..i]),
        None => e.to_string(),
    }
}

/// Os problemas da unidade aberta: as operações que não se leem e as coleções com
/// registros que não se leem. A contagem dos registros fica guardada entre os quadros.
pub fn problemas(s: &Sessao) -> Vec<Problema> {
    let Some(u) = s.unidade.as_ref() else {
        return Vec::new();
    };
    let mut v: Vec<Problema> = u
        .pendentes
        .iter()
        .map(|(p, e)| {
            let nome = p
                .strip_prefix(u.raiz())
                .unwrap_or(p)
                .display()
                .to_string()
                .replace('\\', "/");
            Problema {
                arquivo: nome,
                problema: fx("arquivos-operacao_ilegivel", &[("e", vx(&curto(e)))]),
                o_que_fazer: tx("arquivos-operacao_fazer").into(),
            }
        })
        .collect();
    let regs = crate::comum::guardado(s, "arquivos:registros", registros_ilegiveis);
    for (c, n) in regs.iter() {
        v.push(Problema {
            arquivo: fx("arquivos-colecao", &[("c", vx(c))]),
            problema: fx("arquivos-registros_ilegiveis", &[("n", vx(n))]),
            o_que_fazer: tx("arquivos-registros_fazer").into(),
        });
    }
    v
}

/// Quantas linhas o quadro mostra.
const MOSTRAR: usize = 8;

/// O quadro "Arquivos com problema", se houver algum.
pub fn quadro(ui: &mut egui::Ui, v: &[Problema], explicacao: &str) {
    if v.is_empty() {
        return;
    }
    egui::Frame::group(ui.style())
        .stroke(egui::Stroke::new(1.0, crate::comum::AMBAR))
        .show(ui, |ui| {
            ui.colored_label(
                crate::comum::AMBAR,
                egui::RichText::new(tx("arquivos-titulo")).strong(),
            );
            ui.weak(explicacao);
            egui::Grid::new("arquivos_problemas")
                .striped(true)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    ui.strong(tx("arquivos-arquivo"));
                    ui.strong(tx("arquivos-problema"));
                    ui.end_row();
                    for p in v.iter().take(MOSTRAR) {
                        ui.label(&p.arquivo);
                        ui.label(&p.problema);
                        ui.end_row();
                    }
                });
            if v.len() > MOSTRAR {
                ui.weak(fx("arquivos-e_mais", &[("n", vx(&(v.len() - MOSTRAR)))]));
            }
            // O que fazer, uma vez para cada tipo de problema.
            ui.add_space(4.0);
            ui.strong(tx("arquivos-o_que_fazer"));
            let mut ja: Vec<&str> = Vec::new();
            for p in v {
                if !ja.contains(&p.o_que_fazer.as_str()) {
                    ja.push(&p.o_que_fazer);
                    ui.add(egui::Label::new(format!("• {}", p.o_que_fazer)).wrap());
                }
            }
        });
    ui.add_space(8.0);
}
