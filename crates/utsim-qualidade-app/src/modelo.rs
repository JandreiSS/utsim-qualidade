//! Aba "Modelo" do UTSim Qualidade: edita `quality`, `inspection` e `rework` de cada nó do
//! `.ron` do UTSim e mostra ao lado o resumo simulado por nó.

use crate::texto::{dx, fx, tx};
use std::collections::BTreeMap;
use std::sync::Arc;

use utsim_edit::abas::Aba;
use utsim_model::Model;
use utsim_posto_ui::{DESTAQUE, Resumo, TelaModelo};
use utsim_qualidade_core::{Indicadores, rodar};

/// Replicações do resumo (rápido; a tela de simulação roda o número completo).
const REPLICACOES: u32 = 5;

/// Resumo simulado por nó: defeitos gerados e rendimento da inspeção. Os totais de
/// refugo, retrabalho e escape são do modelo inteiro (chave vazia).
pub fn resumo(modelo: &Model) -> Result<Resumo, String> {
    let reps = REPLICACOES.min(modelo.run.replications.max(1));
    let r = rodar(modelo, Some(reps)).map_err(|e| e.to_string())?;
    let n = r.replicacoes.len().max(1) as f64;
    let media = |f: &dyn Fn(&Indicadores) -> f64| {
        r.replicacoes.iter().map(|x| f(&x.indicadores)).sum::<f64>() / n
    };
    let mut saida: Resumo = BTreeMap::new();
    saida.insert(
        String::new(),
        vec![
            (
                tx("modelo-rendimento_na_primeira").into(),
                format!("{:.1}", 100.0 * media(&|i| i.rendimento_primeira)),
            ),
            (
                tx("modelo-refugo").into(),
                format!("{:.2}", 100.0 * media(&|i| i.pct_refugo)),
            ),
            (
                tx("modelo-retrabalho").into(),
                format!("{:.2}", 100.0 * media(&|i| i.pct_retrabalho)),
            ),
            (
                tx("modelo-escape_ao_cliente").into(),
                format!("{:.2}", 100.0 * media(&|i| i.pct_escape)),
            ),
            (tx("modelo-origem").into(), tx("modelo-simulado").into()),
        ],
    );
    for (posto, v) in &r.pareto_posto {
        saida.entry(posto.clone()).or_default().extend([
            (
                tx("modelo-defeitos_gerados_por_replicacao").into(),
                format!("{v:.2}"),
            ),
            (
                DESTAQUE.into(),
                fx("modelo-defeitos", &[("v", dx(format!("{:.2}", v)))]),
            ),
        ]);
    }
    let mut inspecoes: BTreeMap<String, f64> = BTreeMap::new();
    for rep in &r.replicacoes {
        for (k, v) in &rep.indicadores.rendimento_por_inspecao {
            *inspecoes.entry(k.clone()).or_default() += v / n;
        }
    }
    for (k, v) in inspecoes {
        saida.entry(k).or_default().push((
            tx("modelo-rendimento_da_inspecao").into(),
            format!("{:.1} %", 100.0 * v),
        ));
    }
    Ok(saida)
}

/// A tela do app: aba Qualidade editável, Manutenção só leitura.
pub fn tela() -> TelaModelo {
    TelaModelo::nova("qualidade", Aba::Qualidade, Arc::new(resumo))
}
