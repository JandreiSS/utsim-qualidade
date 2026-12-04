//! A eficácia de uma ação do 8D conferida pelo CEP: as medições lançadas pelo plano de
//! controle da característica (no mesmo nó) se dividem na data em que a ação passou a valer,
//! e os dois lados passam pela fase II com os mesmos limites congelados. A comparação dá,
//! antes e depois, os subgrupos, a média, os subgrupos com sinal e o Cpk contra a
//! especificação do plano.

use utsim_posto_ui::Sessao;
use utsim_qualidade_core::cep::{Conjunto, Origem, fase2};
use utsim_qualidade_core::oito_d::{ComparacaoCep, Verificacao};
use utsim_quality::capability::{Options, capability};
use utsim_quality::{Limits, RuleSet, Spec};

use crate::cep::TelaCep;
use crate::coleta::{self, Lancamento, MEDICOES};
use crate::texto::{dx, fx, tx, vx};

/// O Cpk mínimo para dar a ação como eficaz (o mesmo do painel).
pub const CPK_MINIMO: f64 = crate::painel::CPK_MINIMO;

/// As características com medições lançadas e limites congelados: (característica, nó).
pub fn pares(s: &Sessao) -> Vec<(String, String)> {
    let congelados = TelaCep::congelados(s);
    let mut v: Vec<(String, String)> = todos_os_lancamentos(s)
        .into_iter()
        .map(|l| (l.caracteristica, l.objeto))
        .filter(|(c, o)| {
            congelados
                .iter()
                .any(|r| &r.caracteristica == c && &r.objeto == o)
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

/// O nome de um par para a tela: "diâmetro (torno)", ou só a característica sem nó.
pub fn nome_do_par(caracteristica: &str, objeto: &str) -> String {
    if objeto.is_empty() {
        caracteristica.to_string()
    } else {
        format!("{caracteristica} ({objeto})")
    }
}

fn todos_os_lancamentos(s: &Sessao) -> Vec<Lancamento> {
    let mut v: Vec<Lancamento> = s
        .unidade
        .as_ref()
        .map(|u| u.estado().lista(MEDICOES))
        .unwrap_or_default();
    v.sort_by(|a, b| a.quando.cmp(&b.quando).then(a.ordem.cmp(&b.ordem)));
    v
}

/// Os subgrupos de tamanho `n`, na ordem dos lançamentos.
fn subgrupos(ls: &[&Lancamento], n: usize) -> Vec<Vec<f64>> {
    let valores: Vec<f64> = ls.iter().flat_map(|l| l.valores.iter().copied()).collect();
    valores.chunks_exact(n).map(<[f64]>::to_vec).collect()
}

fn media(g: &[Vec<f64>]) -> f64 {
    let v: Vec<f64> = g.iter().flatten().copied().collect();
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

/// Quantos subgrupos têm sinal de alguma regra, em algum painel da carta.
fn sinais(limites: &Limits, g: &[Vec<f64>]) -> Result<usize, String> {
    let c = Conjunto {
        nome: String::new(),
        origem: Origem::Real,
        subgrupos: g.to_vec(),
        hash: String::new(),
        avisos: Vec::new(),
    };
    let carta = fase2(limites, &c, &RuleSet::western_electric())?;
    let mut i: Vec<usize> = carta
        .panels
        .iter()
        .flat_map(|p| p.violations.iter().map(|v| v.index))
        .collect();
    i.sort_unstable();
    i.dedup();
    Ok(i.len())
}

fn cpk(g: &[Vec<f64>], spec: Option<&Spec>) -> Option<f64> {
    let spec = spec?;
    capability(g, spec, &Options::default())
        .ok()
        .map(|c| c.cpk.value)
        .filter(|k| k.is_finite())
}

/// A comparação de dois lados já em subgrupos, com os mesmos limites e a mesma
/// especificação (sem LIE nem LSE, sem Cpk).
pub fn comparar_subgrupos(
    antes: &[Vec<f64>],
    depois: &[Vec<f64>],
    limites: &Limits,
    spec: Option<&Spec>,
) -> Result<ComparacaoCep, String> {
    if antes.len() < 2 {
        return Err(fx("eficacia-poucos_antes", &[("n", vx(&antes.len()))]));
    }
    if depois.len() < 2 {
        return Err(fx("eficacia-poucos_depois", &[("n", vx(&depois.len()))]));
    }
    Ok(ComparacaoCep {
        subgrupos_antes: antes.len(),
        subgrupos_depois: depois.len(),
        media_antes: media(antes),
        media_depois: media(depois),
        sinais_antes: sinais(limites, antes)?,
        sinais_depois: sinais(limites, depois)?,
        cpk_antes: cpk(antes, spec),
        cpk_depois: cpk(depois, spec),
        limites_de: String::new(),
        conferido_em: String::new(),
    })
}

/// Compara a característica no nó antes e depois de `desde` (`AAAA-MM-DD`), com os limites
/// congelados dela e a especificação da linha do plano onde as medições foram lançadas.
pub fn comparar(
    s: &Sessao,
    caracteristica: &str,
    objeto: &str,
    desde: &str,
    hoje: &str,
) -> Result<ComparacaoCep, String> {
    if crate::nc::dias_de_data(desde.trim()).is_none() {
        return Err(tx("eficacia-informe_a_data").into());
    }
    let reg = TelaCep::congelados(s)
        .into_iter()
        .find(|r| r.caracteristica == caracteristica && r.objeto == objeto)
        .ok_or_else(|| fx("coleta-sem_limites", &[("c", vx(&caracteristica))]))?;
    let n = coleta::tamanho(&reg.limites).ok_or_else(|| tx("coleta-carta_por_atributos"))?;
    let ls = todos_os_lancamentos(s);
    let da: Vec<&Lancamento> = ls
        .iter()
        .filter(|l| l.caracteristica == caracteristica && l.objeto == objeto)
        .collect();
    let dia = |l: &Lancamento| l.quando.get(..10).unwrap_or("").to_string();
    let antes: Vec<&Lancamento> = da
        .iter()
        .copied()
        .filter(|l| dia(l).as_str() < desde)
        .collect();
    let depois: Vec<&Lancamento> = da
        .iter()
        .copied()
        .filter(|l| dia(l).as_str() >= desde)
        .collect();
    let spec = da.first().and_then(|l| {
        TelaCep::linhas(s)
            .into_iter()
            .find(|x| x.id == l.linha)
            .map(|x| Spec {
                lsl: x.lie,
                usl: x.lse,
                target: x.alvo,
            })
            .filter(|sp| sp.validate().is_ok())
    });
    let mut c = comparar_subgrupos(
        &subgrupos(&antes, n),
        &subgrupos(&depois, n),
        &reg.limites,
        spec.as_ref(),
    )?;
    c.limites_de = reg.congelado_em.clone();
    c.conferido_em = hoje.to_string();
    Ok(c)
}

/// Os subgrupos lançados entre `de` e `ate` (inclusivos; vazio fica aberto) em todas as
/// características com limites congelados, e quantos deles têm sinal com esses limites:
/// (subgrupos, com sinal).
pub fn sinais_no_periodo(s: &Sessao, de: &str, ate: &str) -> (usize, usize) {
    let ls = todos_os_lancamentos(s);
    let dentro = |l: &Lancamento| {
        let d = l.quando.get(..10).unwrap_or("");
        (de.is_empty() || d >= de) && (ate.is_empty() || d <= ate)
    };
    let mut total = (0, 0);
    for reg in TelaCep::congelados(s) {
        let Some(n) = coleta::tamanho(&reg.limites) else {
            continue;
        };
        let da: Vec<&Lancamento> = ls
            .iter()
            .filter(|l| {
                l.caracteristica == reg.caracteristica && l.objeto == reg.objeto && dentro(l)
            })
            .collect();
        let g = subgrupos(&da, n);
        if g.is_empty() {
            continue;
        }
        if let Ok(k) = sinais(&reg.limites, &g) {
            total.0 += g.len();
            total.1 += k;
        }
    }
    total
}

/// A ação foi eficaz: com Cpk, ele subiu e chegou ao mínimo; sem Cpk, a fração de
/// subgrupos com sinal caiu.
pub fn eficaz(c: &ComparacaoCep) -> bool {
    match (c.cpk_antes, c.cpk_depois) {
        (Some(a), Some(d)) => d > a && d >= CPK_MINIMO,
        _ => {
            let fa = c.sinais_antes as f64 / c.subgrupos_antes.max(1) as f64;
            let fd = c.sinais_depois as f64 / c.subgrupos_depois.max(1) as f64;
            fd < fa
        }
    }
}

fn numero(x: f64, casas: usize) -> String {
    // Somar 0,0 tira o sinal do -0,0.
    let x = x + 0.0;
    format!("{x:.casas$}")
}

/// O número com casas fixas e a marca decimal da língua.
pub fn decimal(x: f64, casas: usize) -> String {
    utsim_idiomas::marca_decimal(&numero(x, casas))
}

/// O que a comparação diz, numa frase.
pub fn resumo(c: &ComparacaoCep) -> String {
    let mut t = match (c.cpk_antes, c.cpk_depois) {
        (Some(a), Some(d)) => fx(
            "eficacia-resumo_cpk",
            &[("a", dx(numero(a, 2))), ("d", dx(numero(d, 2)))],
        ),
        _ => tx("eficacia-resumo_sem_cpk").to_string(),
    };
    t.push(' ');
    t.push_str(&fx(
        "eficacia-resumo_sinais",
        &[
            ("sa", vx(&c.sinais_antes)),
            ("na", vx(&c.subgrupos_antes)),
            ("sd", vx(&c.sinais_depois)),
            ("nd", vx(&c.subgrupos_depois)),
        ],
    ));
    t
}

/// Leva a comparação para a verificação: o indicador (Cpk, ou a fração de subgrupos com
/// sinal), antes e depois, e a melhora confirmada quando a ação foi eficaz.
pub fn aplicar(v: &mut Verificacao, c: ComparacaoCep) {
    match (c.cpk_antes, c.cpk_depois) {
        (Some(a), Some(d)) => {
            v.indicador = fx("eficacia-indicador_cpk", &[("c", vx(&v.caracteristica))]);
            v.antes = a;
            v.depois = d;
        }
        _ => {
            v.indicador = fx("eficacia-indicador_sinais", &[("c", vx(&v.caracteristica))]);
            v.antes = c.sinais_antes as f64 / c.subgrupos_antes.max(1) as f64 * 100.0;
            v.depois = c.sinais_depois as f64 / c.subgrupos_depois.max(1) as f64 * 100.0;
        }
    }
    v.confirmada = eficaz(&c);
    v.cep = Some(c);
}

/// A capacidade real de uma linha do plano de controle num período: das medições lançadas
/// pela coleta, contra a especificação da linha.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CapReal {
    /// Id da linha do plano de controle.
    pub linha: String,
    pub caracteristica: String,
    /// O nó dos limites aplicados (vazio sem nó).
    pub objeto: String,
    /// O posto da linha (id).
    pub posto: String,
    pub subgrupos: usize,
    /// Sem LIE nem LSE, ou com menos de 2 subgrupos, não há índice.
    pub cpk: Option<f64>,
    pub ppk: Option<f64>,
}

/// A capacidade real de cada linha com medições lançadas entre `de` e `ate` (inclusivos;
/// vazio fica aberto), do menor Cpk para o maior (sem índice por último).
pub fn capacidade_no_periodo(s: &Sessao, de: &str, ate: &str) -> Vec<CapReal> {
    let ls = todos_os_lancamentos(s);
    let dentro = |l: &Lancamento| {
        let d = l.quando.get(..10).unwrap_or("");
        (de.is_empty() || d >= de) && (ate.is_empty() || d <= ate)
    };
    let mut v = Vec::new();
    for linha in TelaCep::linhas(s) {
        let da: Vec<&Lancamento> = ls
            .iter()
            .filter(|l| l.linha == linha.id && dentro(l))
            .collect();
        if da.is_empty() {
            continue;
        }
        let reg = coleta::limites_da_linha(s, &linha);
        let n = reg
            .as_ref()
            .and_then(|r| coleta::tamanho(&r.limites))
            .unwrap_or(linha.tamanho_amostra.max(1) as usize);
        let g = subgrupos(&da, n);
        if g.is_empty() {
            continue;
        }
        let spec = (linha.lie.is_some() || linha.lse.is_some()).then_some(Spec {
            lsl: linha.lie,
            usl: linha.lse,
            target: linha.alvo,
        });
        let cap = spec
            .as_ref()
            .filter(|_| g.len() >= 2)
            .and_then(|sp| capability(&g, sp, &Options::default()).ok());
        let fin = |x: f64| x.is_finite().then_some(x);
        v.push(CapReal {
            caracteristica: linha.caracteristica.clone(),
            objeto: da[0].objeto.clone(),
            posto: linha.posto.clone(),
            subgrupos: g.len(),
            cpk: cap.as_ref().and_then(|c| fin(c.cpk.value)),
            ppk: cap.as_ref().and_then(|c| fin(c.ppk.value)),
            linha: linha.id,
        });
    }
    v.sort_by(|a, b| {
        a.cpk
            .unwrap_or(f64::INFINITY)
            .total_cmp(&b.cpk.unwrap_or(f64::INFINITY))
            .then(a.caracteristica.cmp(&b.caracteristica))
    });
    v
}
