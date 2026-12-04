//! A coleta pelo plano de controle: em cada linha do plano, "Lançar medições" recebe o
//! subgrupo do turno digitado, guarda o lançamento na unidade e aplica a ele os limites
//! congelados da característica (fase II sobre todos os lançamentos da linha, em ordem).
//! Um sinal num subgrupo novo abre o cartão de reação com a reação da linha, como na tela
//! CEP, sem precisar de um CSV.

use eframe::egui;
use serde::{Deserialize, Serialize};
use utsim_posto_ui::{Sessao, util};
use utsim_qualidade_core::cep::{Cartao, Conjunto, Origem, cartoes, fase2};
use utsim_qualidade_core::planos::LinhaControle;
use utsim_quality::{Chart, Limits, RuleSet};

use crate::cep::{LimitesCongelados, TelaCep};
use crate::comum::{AMBAR, VERMELHO};
use crate::texto::{fx, tx, vx};

/// Coleção dos lançamentos de medições.
pub const MEDICOES: &str = "cep_medicoes";

/// As medições de um turno numa linha do plano de controle.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Lancamento {
    #[serde(default)]
    pub id: String,
    /// Id da linha do plano de controle.
    pub linha: String,
    pub caracteristica: String,
    /// O nó dos limites aplicados (vazio quando os limites não têm nó).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub objeto: String,
    /// Data e hora do lançamento (`AAAA-MM-DDTHH:MM:SSZ`), que dá a ordem.
    pub quando: String,
    /// O número do lançamento na linha (1, 2...), que desempata dois no mesmo segundo.
    #[serde(default)]
    pub ordem: usize,
    #[serde(default)]
    pub autor: String,
    pub valores: Vec<f64>,
    /// O lote ou a ordem de produção das peças medidas (vazio quando não foi dito).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lote: String,
}

/// O resultado de um lançamento: a fase II sobre o histórico da linha e os cartões dos
/// subgrupos novos.
#[derive(Clone, Debug)]
pub struct Resultado {
    pub linha: String,
    pub caracteristica: String,
    pub objeto: String,
    pub conjunto: Conjunto,
    pub carta: Chart,
    /// Os cartões dos subgrupos que este lançamento trouxe.
    pub cartoes: Vec<Cartao>,
    /// Os subgrupos novos, contados de 1 como na carta.
    pub novos: std::ops::RangeInclusive<usize>,
    /// O lote de cada subgrupo, na ordem da carta (vazio quando o lançamento não disse).
    pub lotes: Vec<String>,
}

/// O lote de cada subgrupo de tamanho `n`, na ordem dos lançamentos.
pub fn lotes_por_subgrupo(lancamentos: &[Lancamento], n: usize) -> Vec<String> {
    let n = n.max(1);
    lancamentos
        .iter()
        .flat_map(|x| std::iter::repeat_n(x.lote.trim().to_string(), x.valores.len() / n))
        .collect()
}

/// Os lotes suspeitos de um sinal: os subgrupos depois do último sem sinal antes dele até
/// o último lançado. Devolve o primeiro e o último subgrupo (contados de 1) e os lotes
/// distintos, na ordem; `sinais` são os subgrupos com sinal.
pub fn suspeitos(lotes: &[String], sinais: &[usize], sinal: usize) -> (usize, usize, Vec<String>) {
    let ultimo_bom = (1..sinal).rev().find(|k| !sinais.contains(k)).unwrap_or(0);
    let de = ultimo_bom + 1;
    let ate = lotes.len().max(sinal);
    let mut v: Vec<String> = Vec::new();
    for l in lotes.iter().take(ate).skip(de - 1) {
        if !l.is_empty() && !v.contains(l) {
            v.push(l.clone());
        }
    }
    (de, ate, v)
}

/// Os subgrupos com sinal de uma carta (contados de 1).
pub fn subgrupos_com_sinal(carta: &Chart) -> Vec<usize> {
    cartoes(carta, "").into_iter().map(|c| c.subgrupo).collect()
}

/// Lê os valores digitados: separados por espaço, `;` ou quebra de linha, com vírgula ou
/// ponto decimal.
pub fn ler_valores(texto: &str) -> Result<Vec<f64>, String> {
    let mut v = Vec::new();
    for p in texto.split(|c: char| c.is_whitespace() || c == ';') {
        let p = p.trim();
        if p.is_empty() {
            continue;
        }
        match p.replace(',', ".").parse::<f64>() {
            Ok(x) if x.is_finite() => v.push(x),
            _ => return Err(fx("coleta-valor_invalido", &[("v", vx(&p))])),
        }
    }
    if v.is_empty() {
        return Err(tx("coleta-digite_os_valores").to_string());
    }
    Ok(v)
}

/// O nó da linha: o do modelo de onde ela veio ou o do posto.
fn no_da_linha(s: &Sessao, l: &LinhaControle) -> String {
    if let Some(o) = l.objeto_modelo.as_ref().filter(|o| !o.is_empty()) {
        return o.clone();
    }
    s.unidade
        .as_ref()
        .and_then(|u| u.postos().into_iter().find(|p| p.id == l.posto))
        .and_then(|p| p.objeto)
        .unwrap_or_default()
}

/// Os limites congelados que valem para a linha: os do nó dela; sem esses, os sem nó; ou
/// o único registro da característica.
pub fn limites_da_linha(s: &Sessao, l: &LinhaControle) -> Option<LimitesCongelados> {
    let nome = l.caracteristica.trim();
    let todos: Vec<LimitesCongelados> = TelaCep::congelados(s)
        .into_iter()
        .filter(|r| r.caracteristica == nome)
        .collect();
    let no = no_da_linha(s, l);
    if !no.is_empty()
        && let Some(r) = todos.iter().find(|r| r.objeto == no)
    {
        return Some(r.clone());
    }
    if let Some(r) = todos.iter().find(|r| r.objeto.is_empty()) {
        return Some(r.clone());
    }
    match todos.as_slice() {
        [r] => Some(r.clone()),
        _ => None,
    }
}

/// O tamanho do subgrupo dos limites (1 nas cartas de valores individuais). `None` nas
/// cartas por atributos, que não se lançam por valores.
pub fn tamanho(l: &Limits) -> Option<usize> {
    match l {
        Limits::Variables { n, .. } => Some((*n).max(1)),
        Limits::Fixed { .. } => Some(1),
        _ => None,
    }
}

/// Os lançamentos de uma linha, em ordem.
pub fn lancamentos(s: &Sessao, linha: &str) -> Vec<Lancamento> {
    let mut v: Vec<Lancamento> = s
        .unidade
        .as_ref()
        .map(|u| u.estado().lista(MEDICOES))
        .unwrap_or_default()
        .into_iter()
        .filter(|l: &Lancamento| l.linha == linha)
        .collect();
    v.sort_by(|a, b| a.quando.cmp(&b.quando).then(a.ordem.cmp(&b.ordem)));
    v
}

/// A fase II sobre todos os lançamentos da linha. `novos` diz quantos valores, no fim,
/// vieram do último lançamento (os cartões ficam só para os subgrupos deles).
fn fase2_da_linha(
    s: &Sessao,
    l: &LinhaControle,
    reg: &LimitesCongelados,
    novos: usize,
) -> Result<Resultado, String> {
    let n = tamanho(&reg.limites).ok_or_else(|| tx("coleta-carta_por_atributos").to_string())?;
    let todos = lancamentos(s, &l.id);
    let lotes = lotes_por_subgrupo(&todos, n);
    let valores: Vec<f64> = todos.into_iter().flat_map(|x| x.valores).collect();
    let subgrupos: Vec<Vec<f64>> = valores.chunks_exact(n).map(<[f64]>::to_vec).collect();
    let conjunto = Conjunto {
        nome: fx("coleta-lancamentos_de", &[("c", vx(&l.caracteristica))]),
        origem: Origem::Real,
        subgrupos,
        hash: String::new(),
        avisos: Vec::new(),
    };
    let carta = fase2(&reg.limites, &conjunto, &RuleSet::western_electric())?;
    let total = conjunto.subgrupos.len();
    let primeiro = total + 1 - (novos / n).max(1).min(total);
    let cartoes: Vec<Cartao> = cartoes(&carta, &l.reacao)
        .into_iter()
        .filter(|c| c.subgrupo >= primeiro)
        .collect();
    Ok(Resultado {
        linha: l.id.clone(),
        caracteristica: l.caracteristica.clone(),
        objeto: reg.objeto.clone(),
        conjunto,
        carta,
        cartoes,
        novos: primeiro..=total,
        lotes,
    })
}

/// Lança as medições na linha: confere que formam subgrupos inteiros do tamanho dos
/// limites, grava o lançamento e aplica a fase II.
pub fn lancar(s: &mut Sessao, l: &LinhaControle, valores: Vec<f64>) -> Result<Resultado, String> {
    lancar_lote(s, l, valores, "")
}

/// Como [`lancar`], dizendo o lote ou a ordem de produção das peças medidas.
pub fn lancar_lote(
    s: &mut Sessao,
    l: &LinhaControle,
    valores: Vec<f64>,
    lote: &str,
) -> Result<Resultado, String> {
    let reg = limites_da_linha(s, l)
        .ok_or_else(|| fx("coleta-sem_limites", &[("c", vx(&l.caracteristica))]))?;
    let n = tamanho(&reg.limites).ok_or_else(|| tx("coleta-carta_por_atributos").to_string())?;
    if !valores.len().is_multiple_of(n) {
        return Err(fx(
            "coleta-subgrupo_incompleto",
            &[("n", vx(&n)), ("v", vx(&valores.len()))],
        ));
    }
    let ordem = lancamentos(s, &l.id).len() + 1;
    let u = s
        .unidade
        .as_mut()
        .ok_or_else(|| tx("coleta-sem_unidade").to_string())?;
    let novos = valores.len();
    let reg_l = Lancamento {
        id: String::new(),
        linha: l.id.clone(),
        caracteristica: l.caracteristica.clone(),
        objeto: reg.objeto.clone(),
        quando: util::agora_iso(),
        ordem,
        autor: u.autor().to_string(),
        valores,
        lote: lote.trim().to_string(),
    };
    u.gravar(MEDICOES, "", &reg_l).map_err(|e| e.to_string())?;
    s.mudou();
    fase2_da_linha(s, l, &reg, novos)
}

/// "Lotes suspeitos: A, B (subgrupos 4 a 6)" do sinal no subgrupo `sinal`, ou `None`
/// quando nenhum subgrupo do trecho tem lote.
pub fn texto_suspeitos(r: &Resultado, sinal: usize) -> Option<String> {
    let (de, ate, lotes) = suspeitos(&r.lotes, &subgrupos_com_sinal(&r.carta), sinal);
    (!lotes.is_empty()).then(|| {
        fx(
            "coleta-lotes_suspeitos",
            &[
                ("l", vx(&lotes.join(", "))),
                ("a", vx(&de)),
                ("b", vx(&ate)),
            ],
        )
    })
}

/// O estado da coleta na tela Planos: a linha aberta, o que foi digitado e o último
/// resultado.
#[derive(Default)]
pub struct Coleta {
    /// Id da linha com o quadro de lançamento aberto.
    pub linha: String,
    pub texto: String,
    /// O lote ou a ordem de produção do que está sendo lançado (fica para o próximo).
    pub lote: String,
    pub ultimo: Option<Resultado>,
    /// O resultado do lançamento deste quadro, para o app levar ao CEP (cartões e painel).
    pub novo: Option<Resultado>,
    /// Pediu para ver a carta na tela CEP.
    pub ver_no_cep: bool,
}

impl Coleta {
    pub fn abrir(&mut self, linha: &str) {
        if self.linha != linha {
            self.linha = linha.to_string();
            self.texto.clear();
            self.ultimo = None;
        }
    }

    /// Lê o que foi digitado e lança na linha. Devolve se lançou.
    pub fn lancar(&mut self, s: &mut Sessao, l: &LinhaControle) -> bool {
        let r = ler_valores(&self.texto).and_then(|v| lancar_lote(s, l, v, &self.lote));
        match r {
            Ok(r) => {
                if r.cartoes.is_empty() {
                    s.avisar(fx(
                        "coleta-lancado_sem_sinal",
                        &[("n", vx(&(r.novos.end() + 1 - r.novos.start())))],
                    ));
                } else {
                    s.avisar(fx(
                        "coleta-lancado_com_sinal",
                        &[("n", vx(&r.cartoes.len()))],
                    ));
                }
                self.texto.clear();
                self.novo = Some(r.clone());
                self.ultimo = Some(r);
                true
            }
            Err(e) => {
                s.falhar(e);
                false
            }
        }
    }

    /// O quadro de lançamento da linha aberta.
    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao, l: &LinhaControle) {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.strong(fx("coleta-lancar_em", &[("c", vx(&l.caracteristica))]));
                if ui.small_button(tx("coleta-fechar")).clicked() {
                    self.linha.clear();
                }
            });
            let reg = limites_da_linha(s, l);
            let n = reg.as_ref().and_then(|r| tamanho(&r.limites));
            match (&reg, n) {
                (None, _) => {
                    ui.colored_label(
                        AMBAR,
                        fx("coleta-sem_limites", &[("c", vx(&l.caracteristica))]),
                    );
                    return;
                }
                (Some(_), None) => {
                    ui.colored_label(AMBAR, tx("coleta-carta_por_atributos"));
                    return;
                }
                (Some(r), Some(n)) => {
                    let mut t = fx(
                        "coleta-limites_e_subgrupo",
                        &[("d", vx(&r.congelado_em)), ("n", vx(&n))],
                    );
                    if !r.objeto.is_empty() {
                        t.push_str(&format!(
                            " · {}",
                            fx("cep-limites_do_no", &[("no", vx(&r.objeto))])
                        ));
                    }
                    ui.weak(t);
                }
            }
            let n = n.unwrap_or(1);
            let ja = lancamentos(s, &l.id);
            // Ao abrir uma linha com lançamentos, a carta do histórico (os cartões do último).
            if self.ultimo.is_none()
                && let (Some(r), Some(u)) = (&reg, ja.last())
            {
                self.ultimo = fase2_da_linha(s, l, r, u.valores.len()).ok();
            }
            let subgrupos: usize = ja.iter().map(|x| x.valores.len()).sum::<usize>() / n;
            ui.weak(fx(
                "coleta-historico",
                &[("l", vx(&ja.len())), ("s", vx(&subgrupos))],
            ));
            ui.horizontal(|ui| {
                ui.label(tx("coleta-valores"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.texto)
                        .hint_text(fx("coleta-dica_valores", &[("n", vx(&n))]))
                        .desired_width(320.0),
                );
                ui.label(tx("coleta-lote"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.lote)
                        .hint_text(tx("coleta-lote_dica"))
                        .desired_width(110.0),
                )
                .on_hover_text(tx("coleta-lote_ajuda"));
                if ui
                    .add_enabled(
                        !self.texto.trim().is_empty(),
                        egui::Button::new(tx("coleta-lancar")),
                    )
                    .clicked()
                {
                    self.lancar(s, l);
                }
            });
            if let Some(r) = &self.ultimo {
                if r.cartoes.is_empty() {
                    ui.label(fx(
                        "coleta-sem_sinal_nos_subgrupos",
                        &[("a", vx(r.novos.start())), ("b", vx(r.novos.end()))],
                    ));
                } else {
                    for c in &r.cartoes {
                        ui.colored_label(
                            VERMELHO,
                            fx(
                                "cep-subgrupo_regra",
                                &[
                                    ("subgrupo", vx(&c.subgrupo)),
                                    ("painel", vx(&c.painel)),
                                    ("regra", vx(&c.regra)),
                                ],
                            ),
                        );
                    }
                    if !l.reacao.trim().is_empty() {
                        ui.label(fx("coleta-reacao", &[("r", vx(&l.reacao))]));
                    }
                    if let Some(t) = texto_suspeitos(r, r.cartoes[0].subgrupo) {
                        ui.colored_label(AMBAR, t);
                    }
                }
                crate::cep::desenhar_carta(ui, "carta_coleta", &r.carta);
                if ui.button(tx("coleta-ver_no_cep")).clicked() {
                    self.ver_no_cep = true;
                }
            }
        });
    }
}
