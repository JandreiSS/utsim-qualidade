//! A eficácia de uma ação do 8D conferida pelo CEP: as medições lançadas pelo plano de
//! controle da característica (no mesmo nó) se dividem na data em que a ação passou a valer,
//! e os dois lados passam pela fase II com os mesmos limites congelados. A comparação dá,
//! antes e depois, os subgrupos, a média, os subgrupos com sinal e o Cpk contra a
//! especificação do plano.

use utsim_posto_ui::Sessao;
use utsim_qualidade_core::cep::{Conjunto, Origem, fase2};
use utsim_qualidade_core::oito_d::{ComparacaoCep, Verificacao};
use utsim_qualidade_core::planos::LinhaControle;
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
        .iter()
        .map(|l| (l.caracteristica.as_str(), l.objeto.as_str()))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .filter(|(c, o)| {
            congelados
                .iter()
                .any(|r| r.caracteristica == *c && r.objeto == *o)
        })
        .map(|(c, o)| (c.to_string(), o.to_string()))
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

/// Todos os lançamentos da unidade em ordem (o momento, depois o número), sem copiá-los:
/// a lista lida e a ordem dela.
struct EmOrdem {
    todos: std::rc::Rc<Vec<Lancamento>>,
    ordem: std::rc::Rc<Vec<usize>>,
}

impl EmOrdem {
    fn iter(&self) -> impl Iterator<Item = &Lancamento> {
        self.ordem.iter().map(|&i| &self.todos[i])
    }
}

fn todos_os_lancamentos(s: &Sessao) -> EmOrdem {
    let todos = crate::comum::lista::<Lancamento>(s, MEDICOES);
    let ordem = crate::comum::guardado_de(s, "medicoes:em_ordem", &[MEDICOES], |_| {
        let mut v: Vec<usize> = (0..todos.len()).collect();
        v.sort_by(|&a, &b| {
            let (a, b) = (&todos[a], &todos[b]);
            a.quando.cmp(&b.quando).then(a.ordem.cmp(&b.ordem))
        });
        v
    });
    EmOrdem { todos, ordem }
}

/// Os lançamentos de cada linha no período, na ordem de [`todos_os_lancamentos`].
fn da_linha_no_periodo<'a>(
    ls: &'a EmOrdem,
    de: &str,
    ate: &str,
) -> std::collections::HashMap<&'a str, Vec<&'a Lancamento>> {
    let mut m: std::collections::HashMap<&str, Vec<&Lancamento>> = Default::default();
    for l in ls.iter().filter(|l| dentro(l, de, ate)) {
        m.entry(l.linha.as_str()).or_default().push(l);
    }
    m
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
    indices(g, spec?).map(|(k, _)| k).filter(|k| k.is_finite())
}

/// A constante d2 de subgrupos de `n`, calculada uma vez por tamanho.
fn d2(n: usize) -> f64 {
    thread_local! {
        static D2: std::cell::RefCell<std::collections::HashMap<usize, f64>> =
            Default::default();
    }
    D2.with(|m| {
        *m.borrow_mut()
            .entry(n)
            .or_insert_with(|| utsim_quality::constants::d2(n))
    })
}

/// O Cpk e o Ppk dos subgrupos `g` contra `spec`, com as mesmas regras do estudo de
/// capacidade (`utsim_quality::capability::capability`: o sigma de dentro por R̄/d2 com
/// subgrupos iguais de 2 ou mais, senão pela amplitude móvel) mas sem os intervalos de
/// confiança, que custam milissegundos por linha e o painel não mostra. `None` onde o
/// estudo dá erro (menos de 2 valores, valor não finito, sem variação, especificação
/// inválida).
pub fn indices(g: &[Vec<f64>], spec: &Spec) -> Option<(f64, f64)> {
    spec.validate().ok()?;
    let all: Vec<f64> = g.iter().flatten().copied().collect();
    let n = all.len();
    if n < 2 || all.iter().any(|x| !x.is_finite()) {
        return None;
    }
    let size = g.first().map_or(1, Vec::len);
    let iguais = g.iter().all(|x| x.len() == size);
    // O sigma de dentro como `sigma_within`, com o d2 guardado (ele sai de uma integral).
    let sw = if size >= 2 && iguais {
        g.iter()
            .map(|x| {
                let (lo, hi) = x.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, &v| {
                    (a.0.min(v), a.1.max(v))
                });
                hi - lo
            })
            .sum::<f64>()
            / g.len() as f64
            / d2(size)
    } else {
        all.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (n - 1) as f64 / d2(2)
    };
    let mu = all.iter().sum::<f64>() / n as f64;
    let so = (all.iter().map(|x| (x - mu).powi(2)).sum::<f64>() / (n as f64 - 1.0)).sqrt();
    if !(sw > 0.0 && so > 0.0) {
        return None;
    }
    let k = |s: f64| {
        let cu = spec.usl.map(|u| (u - mu) / (3.0 * s));
        let cl = spec.lsl.map(|l| (mu - l) / (3.0 * s));
        match (cu, cl) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) | (None, Some(a)) => Some(a),
            _ => None,
        }
    };
    Some((k(sw)?, k(so)?))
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
    // Os lançamentos do período por característica e nó, em ordem.
    let mut grupos: std::collections::HashMap<(&str, &str), Vec<&Lancamento>> = Default::default();
    let ls = todos_os_lancamentos(s);
    for l in ls.iter().filter(|l| dentro(l, de, ate)) {
        grupos
            .entry((l.caracteristica.as_str(), l.objeto.as_str()))
            .or_default()
            .push(l);
    }
    let mut total = (0, 0);
    for reg in crate::comum::lista::<crate::cep::LimitesCongelados>(s, crate::cep::LIMITES).iter() {
        let Some(n) = coleta::tamanho(&reg.limites) else {
            continue;
        };
        let Some(da) = grupos.get(&(reg.caracteristica.as_str(), reg.objeto.as_str())) else {
            continue;
        };
        let g = subgrupos(da, n);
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
    let por_linha = da_linha_no_periodo(&ls, de, ate);
    let mut v: Vec<CapReal> =
        crate::comum::lista::<LinhaControle>(s, utsim_qualidade_core::planos::CONTROLE)
            .iter()
            .filter_map(|linha| cap_de(s, linha, por_linha.get(linha.id.as_str())?))
            .collect();
    v.sort_by(|a, b| {
        a.cpk
            .unwrap_or(f64::INFINITY)
            .total_cmp(&b.cpk.unwrap_or(f64::INFINITY))
            .then(a.caracteristica.cmp(&b.caracteristica))
    });
    v
}

fn dentro(l: &Lancamento, de: &str, ate: &str) -> bool {
    let d = l.quando.get(..10).unwrap_or("");
    (de.is_empty() || d >= de) && (ate.is_empty() || d <= ate)
}

/// A capacidade de uma linha com os lançamentos dados (vazio, ou sem subgrupo completo,
/// não dá nada).
fn cap_de(s: &Sessao, linha: &LinhaControle, da: &[&Lancamento]) -> Option<CapReal> {
    let primeiro = da.first()?;
    let reg = coleta::limites_da_linha(s, linha);
    let n = reg
        .as_ref()
        .and_then(|r| coleta::tamanho(&r.limites))
        .unwrap_or(linha.tamanho_amostra.max(1) as usize);
    let g = subgrupos(da, n);
    if g.is_empty() {
        return None;
    }
    let spec = (linha.lie.is_some() || linha.lse.is_some()).then_some(Spec {
        lsl: linha.lie,
        usl: linha.lse,
        target: linha.alvo,
    });
    let cap = spec
        .as_ref()
        .filter(|_| g.len() >= 2)
        .and_then(|sp| indices(&g, sp));
    let fin = |x: f64| x.is_finite().then_some(x);
    Some(CapReal {
        caracteristica: linha.caracteristica.clone(),
        objeto: primeiro.objeto.clone(),
        posto: linha.posto.clone(),
        subgrupos: g.len(),
        cpk: cap.and_then(|c| fin(c.0)),
        ppk: cap.and_then(|c| fin(c.1)),
        linha: linha.id.clone(),
    })
}

/// Como os lançamentos se agrupam na capacidade ao longo do tempo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Passo {
    #[default]
    Semana,
    Mes,
}

impl Passo {
    /// O período de uma data `AAAA-MM-DD`: a segunda-feira da semana, ou `AAAA-MM`.
    pub fn periodo(self, data: &str) -> Option<String> {
        let d = crate::nc::dias_de_data(data.get(..10)?)?;
        Some(match self {
            // 1970-01-01 foi quinta-feira: segunda-feira é (d + 3) mod 7 = 0.
            Passo::Semana => utsim_posto_ui::util::data_de_dias(d - (d + 3).rem_euclid(7)),
            Passo::Mes => data[..7].to_string(),
        })
    }

    /// O passo que cabe num intervalo: semanas até 92 dias, meses acima ou sem início.
    pub fn para(de: &str, ate: &str) -> Passo {
        let dias = |x: &str| crate::nc::dias_de_data(x.trim());
        let fim = dias(ate).or_else(|| dias(&utsim_posto_ui::util::hoje()));
        match (dias(de), fim) {
            (Some(a), Some(b)) if b - a <= 92 => Passo::Semana,
            _ => Passo::Mes,
        }
    }

    pub fn nome(self) -> &'static str {
        match self {
            Passo::Semana => tx("capacidade-por_semana"),
            Passo::Mes => tx("capacidade-por_mes"),
        }
    }
}

/// A capacidade de uma linha num período da série.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PontoCap {
    /// A segunda-feira da semana (`AAAA-MM-DD`) ou o mês (`AAAA-MM`).
    pub periodo: String,
    pub subgrupos: usize,
    pub cpk: Option<f64>,
    pub ppk: Option<f64>,
}

/// A capacidade real de uma linha do plano período a período.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SerieCap {
    pub linha: String,
    pub caracteristica: String,
    pub objeto: String,
    pub posto: String,
    /// Em ordem de data; só os períodos com medições.
    pub pontos: Vec<PontoCap>,
}

impl SerieCap {
    /// Os pontos com Cpk e Ppk, os que entram na carta.
    pub fn com_indice(&self) -> Vec<&PontoCap> {
        self.pontos
            .iter()
            .filter(|p| p.cpk.is_some() && p.ppk.is_some())
            .collect()
    }

    /// Os períodos com o Cpk abaixo do mínimo.
    pub fn abaixo(&self) -> Vec<&PontoCap> {
        self.pontos
            .iter()
            .filter(|p| p.cpk.is_some_and(|k| k < CPK_MINIMO))
            .collect()
    }

    /// A carta do relatório: o Cpk e o Ppk por período, com a linha do mínimo.
    pub fn carta(&self) -> utsim_ferramentas::relatorios::Chart {
        let pts = self.com_indice();
        utsim_ferramentas::relatorios::Chart {
            title: nome_do_par(&self.caracteristica, &self.objeto),
            labels: pts.iter().map(|p| p.periodo.clone()).collect(),
            series: vec![
                ("Cpk".into(), pts.iter().filter_map(|p| p.cpk).collect()),
                ("Ppk".into(), pts.iter().filter_map(|p| p.ppk).collect()),
            ],
            hlines: vec![(tx("capacidade-minimo").into(), CPK_MINIMO)],
            kind: utsim_ferramentas::relatorios::ChartKind::Lines,
            ..Default::default()
        }
    }
}

/// A capacidade real de cada linha com medições entre `de` e `ate` (inclusivos; vazio fica
/// aberto), período a período, na ordem das linhas do plano.
pub fn capacidade_ao_longo(s: &Sessao, de: &str, ate: &str, passo: Passo) -> Vec<SerieCap> {
    let ls = todos_os_lancamentos(s);
    let por_linha = da_linha_no_periodo(&ls, de, ate);
    let mut v = Vec::new();
    for linha in TelaCep::linhas(s) {
        let Some(da) = por_linha.get(linha.id.as_str()) else {
            continue;
        };
        let Some(primeiro) = da.first() else {
            continue;
        };
        // Os lançamentos de cada período, na ordem.
        let mut periodos: std::collections::BTreeMap<String, Vec<&Lancamento>> = Default::default();
        for l in da {
            if let Some(p) = passo.periodo(&l.quando) {
                periodos.entry(p).or_default().push(l);
            }
        }
        let pontos = periodos
            .into_iter()
            .filter_map(|(p, deste)| {
                cap_de(s, &linha, &deste).map(|c| PontoCap {
                    periodo: p,
                    subgrupos: c.subgrupos,
                    cpk: c.cpk,
                    ppk: c.ppk,
                })
            })
            .collect();
        v.push(SerieCap {
            caracteristica: linha.caracteristica.clone(),
            objeto: primeiro.objeto.clone(),
            posto: linha.posto.clone(),
            pontos,
            linha: linha.id,
        });
    }
    v
}
