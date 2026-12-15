//! As medições lidas do gêmeo: o que a linha mede de cada característica (a medida
//! `Characteristic` de um nó, com o selo Real) vira lançamentos da linha do plano de
//! controle daquele nó e daquela característica, sem digitar, e passa pela fase II do CEP
//! com os cartões de reação, como as medições importadas de um equipamento.
//!
//! As gravações são as da produção lida do gêmeo ([`crate::producao::GRAVACOES`]). Cada
//! subgrupo completo de leituras vira um lançamento com um id tirado da gravação, da linha
//! e da hora da primeira leitura: trazer a mesma gravação de novo (ou outra pessoa da
//! equipe trazê-la) não lança nada duas vezes. O subgrupo incompleto do fim espera as
//! próximas leituras.

use std::collections::BTreeMap;

use utsim_gemeo::Recording;
use utsim_posto::Posto;
use utsim_posto_ui::Sessao;
use utsim_qualidade_core::coleta::{Lancamento, tamanho};
use utsim_qualidade_core::planos::LinhaControle;

use crate::coleta::{MEDICOES, Resultado};
use crate::texto::{fx, tx, vx};

/// O autor dos lançamentos lidos do gêmeo.
pub const AUTOR: &str = "gêmeo";

/// O que se leu de uma gravação para as linhas do plano.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leitura {
    /// Os subgrupos completos de cada linha, como lançamentos (ainda sem `ordem`).
    pub lancamentos: Vec<Lancamento>,
    /// As medições de um nó e característica sem linha do plano (ou sem limites
    /// congelados), como "nó / característica".
    pub sem_linha: Vec<String>,
    /// Leituras que esperam completar o subgrupo.
    pub esperando: usize,
    /// Leituras ruins, que não são número ou fora da faixa da regra.
    pub fora: usize,
}

/// O que [`trazer`] fez.
#[derive(Clone, Debug, Default)]
pub struct Trazidas {
    /// Os lançamentos novos gravados.
    pub novos: usize,
    /// Os que já estavam na unidade.
    pub ja: usize,
    pub sem_linha: Vec<String>,
    pub esperando: usize,
    pub fora: usize,
    /// As gravações que não se leram, com o motivo.
    pub erros: Vec<String>,
    /// A fase II das linhas que receberam subgrupos novos, com os cartões deles.
    pub resultados: Vec<Resultado>,
}

impl Trazidas {
    pub fn texto(&self) -> String {
        fx(
            "medicoes_gemeo-resumo",
            &[
                ("n", vx(&self.novos)),
                ("j", vx(&self.ja)),
                ("e", vx(&self.esperando)),
            ],
        )
    }
}

/// O nome comparável de uma característica: sem caixa e sem espaços nas pontas.
fn chave(t: &str) -> String {
    t.trim().to_lowercase()
}

/// `AAAA-MM-DDTHH:MM:SSZ` de uma hora em milissegundos (UTC).
fn quando(ms: u64) -> String {
    let t = utsim_gemeo::record::date_time(ms);
    format!("{}T{}Z", &t[..10], &t[11..])
}

/// As medições de uma gravação nas linhas do plano. O nó vai para os postos ligados a ele
/// (os do mesmo modelo da gravação, quando há); a característica, para a linha desses
/// postos com o mesmo nome. `tamanho_da_linha` dá o tamanho do subgrupo (os limites
/// congelados da linha), ou `None` quando a linha não tem limites para lançar.
pub fn ler(
    rec: &Recording,
    postos: &[Posto],
    linhas: &[LinhaControle],
    tamanho_da_linha: &dyn Fn(&LinhaControle) -> Option<(usize, String)>,
) -> Result<Leitura, String> {
    let mapa = rec.mapping().map_err(|_| fx("gemeo-sem_mapeamento", &[]))?;
    let medidas = utsim_gemeo::measurements(rec, &mapa);
    let arquivo = |m: &str| {
        std::path::Path::new(m.trim())
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
    };
    let modelo = rec
        .header
        .as_ref()
        .and_then(|h| arquivo(&h.modelo))
        .or_else(|| arquivo(&mapa.model));
    let sessao = rec
        .session
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().to_string());
    let mut leitura = Leitura {
        fora: medidas.left_out,
        ..Leitura::default()
    };
    // As leituras de cada linha, na ordem gravada.
    let mut por_linha: BTreeMap<String, Vec<(u64, f64)>> = BTreeMap::new();
    for m in &medidas.values {
        let do_no: Vec<&Posto> = postos
            .iter()
            .filter(|p| p.objeto.as_deref() == Some(m.object.as_str()))
            .collect();
        let mesmo: Vec<&&Posto> = do_no
            .iter()
            .filter(|p| p.modelo.as_deref().and_then(arquivo) == modelo)
            .collect();
        let ids: Vec<&str> = if mesmo.is_empty() {
            do_no.iter().map(|p| p.id.as_str()).collect()
        } else {
            mesmo.iter().map(|p| p.id.as_str()).collect()
        };
        let c = chave(&m.characteristic);
        let linha = linhas
            .iter()
            .find(|l| ids.contains(&l.posto.as_str()) && chave(&l.caracteristica) == c);
        match linha {
            Some(l) => por_linha
                .entry(l.id.clone())
                .or_default()
                .push((m.wall_ms, m.value)),
            None => {
                let t = format!("{} / {}", m.object, m.characteristic);
                if !leitura.sem_linha.contains(&t) {
                    leitura.sem_linha.push(t);
                }
            }
        }
    }
    for (id, leituras) in por_linha {
        let l = linhas.iter().find(|l| l.id == id).expect("linha lida");
        let Some((n, objeto)) = tamanho_da_linha(l) else {
            let posto = postos
                .iter()
                .find(|p| p.id == l.posto)
                .map_or(l.posto.as_str(), |p| p.nome.as_str());
            let t = format!("{posto} / {}", l.caracteristica);
            if !leitura.sem_linha.contains(&t) {
                leitura.sem_linha.push(t);
            }
            continue;
        };
        let completos = leituras.len() / n * n;
        leitura.esperando += leituras.len() - completos;
        for sub in leituras[..completos].chunks(n) {
            leitura.lancamentos.push(Lancamento {
                id: format!("gemeo-{sessao}-{}-{}", l.id, sub[0].0),
                linha: l.id.clone(),
                caracteristica: l.caracteristica.clone(),
                objeto: objeto.clone(),
                quando: quando(sub[n - 1].0),
                ordem: 0,
                autor: AUTOR.to_string(),
                valores: sub.iter().map(|x| x.1).collect(),
                lote: String::new(),
            });
        }
    }
    Ok(leitura)
}

/// Lê as gravações da unidade e grava os subgrupos novos nas linhas do plano, com a fase
/// II de cada linha que recebeu algum.
pub fn trazer(s: &mut Sessao) -> Result<Trazidas, String> {
    let linhas = crate::cep::TelaCep::linhas(s);
    let postos = crate::comum::postos(s);
    let tamanho_da_linha = |l: &LinhaControle| {
        let reg = crate::coleta::limites_da_linha(s, l)?;
        Some((tamanho(&reg.limites)?, reg.objeto.clone()))
    };
    let mut feito = Trazidas::default();
    let mut lidos: Vec<Lancamento> = Vec::new();
    for g in crate::producao::gravacoes(s) {
        let p = crate::producao::caminho_da_gravacao(s, &g.caminho);
        let leitura = Recording::open(&p)
            .map_err(|e| e.to_string())
            .and_then(|rec| ler(&rec, &postos, &linhas, &tamanho_da_linha));
        match leitura {
            Ok(l) => {
                feito.esperando += l.esperando;
                feito.fora += l.fora;
                for t in l.sem_linha {
                    if !feito.sem_linha.contains(&t) {
                        feito.sem_linha.push(t);
                    }
                }
                lidos.extend(l.lancamentos);
            }
            Err(e) => feito.erros.push(format!("{}: {e}", g.caminho)),
        }
    }
    let u = s
        .unidade
        .as_mut()
        .ok_or_else(|| tx("coleta-sem_unidade").to_string())?;
    let ja: Vec<Lancamento> = u.estado().lista(MEDICOES);
    let mut ordem: BTreeMap<String, usize> = BTreeMap::new();
    let mut desde: BTreeMap<String, String> = BTreeMap::new();
    lidos.sort_by(|a, b| a.quando.cmp(&b.quando));
    for mut x in lidos {
        if ja.iter().any(|y| y.id == x.id) {
            feito.ja += 1;
            continue;
        }
        let k = ordem
            .entry(x.linha.clone())
            .or_insert_with(|| ja.iter().filter(|y| y.linha == x.linha).count());
        *k += 1;
        x.ordem = *k;
        let d = desde
            .entry(x.linha.clone())
            .or_insert_with(|| x.quando.clone());
        if x.quando < *d {
            *d = x.quando.clone();
        }
        let id = x.id.clone();
        u.gravar(MEDICOES, &id, &x).map_err(|e| e.to_string())?;
        feito.novos += 1;
    }
    if feito.novos > 0 {
        s.mudou();
    }
    feito.resultados = desde
        .iter()
        .filter_map(|(id, q)| {
            let l = linhas.iter().find(|l| l.id == *id)?;
            crate::coleta::fase2_desde(s, l, q).ok()
        })
        .collect();
    Ok(feito)
}
