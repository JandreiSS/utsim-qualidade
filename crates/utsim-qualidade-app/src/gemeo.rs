//! A gravação do gêmeo digital (sensores reais) como dado do CEP: as tags com valor numérico
//! e os valores de uma tag, em ordem, como um conjunto de origem Gêmeo, rastreado pelo
//! SHA-256 dos arquivos de observação.

use std::collections::BTreeMap;
use std::path::Path;

use utsim_gemeo::Recording;
use utsim_gemeo::obs::Quality;
use utsim_qualidade_core::cep::{Conjunto, Origem};

use crate::texto::{fx, vx};

/// Uma tag da gravação com valores numéricos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub tag: String,
    /// Leituras boas com valor numérico.
    pub n: usize,
    /// O nó do modelo a que o mapeamento liga a tag, se liga.
    pub objeto: Option<String>,
}

/// Lê a gravação (a pasta da sessão, a pasta das sessões, que dá a mais recente, ou um
/// `.jsonl`).
pub fn abrir(caminho: &str) -> Result<Recording, String> {
    Recording::open(Path::new(caminho.trim())).map_err(|e| e.to_string())
}

/// As tags com leituras numéricas boas, em ordem de nome.
pub fn tags(rec: &Recording) -> Vec<Tag> {
    let mapa = rec.mapping().ok();
    let mut contagem: BTreeMap<String, (usize, Option<String>)> = BTreeMap::new();
    for o in rec.observations() {
        if o.quality != Quality::Good || o.value.as_f64().is_none() {
            continue;
        }
        let e = contagem.entry(o.tag.clone()).or_default();
        e.0 += 1;
        if e.1.is_none()
            && let (Some(m), Some(r)) = (&mapa, o.rule)
        {
            e.1 = m.tags.get(r).map(|t| t.object.clone());
        }
    }
    contagem
        .into_iter()
        .map(|(tag, (n, objeto))| Tag { tag, n, objeto })
        .collect()
}

/// Os valores de uma tag como conjunto do CEP: as leituras boas e numéricas, na ordem
/// gravada, cortadas em subgrupos de `subgrupo` (0: valores individuais). As leituras
/// ruins ou incertas ficam de fora, e um aviso diz quantas.
pub fn conjunto(rec: &Recording, tag: &str, subgrupo: usize) -> Result<Conjunto, String> {
    let mut valores = Vec::new();
    let mut fora = 0usize;
    for o in rec.observations().filter(|o| o.tag == tag) {
        match o.value.as_f64() {
            Some(v) if o.quality == Quality::Good => valores.push(v),
            _ => fora += 1,
        }
    }
    if valores.is_empty() {
        return Err(fx("gemeo-a_tag_nao_tem_valores", &[("tag", vx(&tag))]));
    }
    let k = subgrupo.max(1);
    let mut avisos = Vec::new();
    if fora > 0 {
        avisos.push(fx("gemeo-leituras_fora", &[("n", vx(&fora))]));
    }
    let sobra = valores.len() % k;
    if sobra > 0 {
        avisos.push(fx("gemeo-subgrupo_incompleto", &[("n", vx(&sobra))]));
        valores.truncate(valores.len() - sobra);
    }
    if valores.is_empty() {
        return Err(fx("gemeo-a_tag_nao_tem_valores", &[("tag", vx(&tag))]));
    }
    if rec.truncated {
        avisos.push(fx("gemeo-sessao_em_gravacao", &[]));
    }
    let sessao = rec
        .session
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().to_string());
    Ok(Conjunto {
        nome: format!("{tag} ({sessao})"),
        origem: Origem::Gemeo,
        subgrupos: valores.chunks(k).map(<[f64]>::to_vec).collect(),
        hash: rec.hash.clone(),
        avisos,
    })
}
