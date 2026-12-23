//! O relatório completo da unidade: a capa, o resumo de uma página para a direção e as
//! seções que a pessoa escolhe, em HTML e PDF. Cada seção reaproveita o documento da tela
//! dela; a seção sem dados sai do relatório e o fim diz quais saíram.

use std::collections::BTreeSet;

use eframe::egui;
use utsim_ferramentas::ap::Ap;
use utsim_ferramentas::relatorios::{Block, Chart, ChartKind, Cover, Document, Kpi, Tone};
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};
use utsim_qualidade_core::oito_d::OitoD;
use utsim_qualidade_core::planos::{CONTROLE, INSPECAO, LinhaControle, LinhaInspecao};

use crate::app::App;
use crate::comum::lista;
use crate::nc::{self, Periodo};
use crate::painel::{Comparativo, EstadoPainel, Indicador, dinheiro};
use crate::texto::{Texto, fx, tx, vx};

/// O começo do nome dos arquivos na pasta de relatórios da unidade; a data vem depois.
pub const ARQUIVO: &str = "relatorio_completo";

/// Uma seção do relatório.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Secao {
    Indicadores,
    Nc,
    OitoD,
    Cep,
    Custo,
    Auditorias,
    Pfmea,
    Planos,
    Documentos,
    Acoes,
}

impl Secao {
    pub const TODAS: [Secao; 10] = [
        Secao::Indicadores,
        Secao::Nc,
        Secao::OitoD,
        Secao::Cep,
        Secao::Custo,
        Secao::Auditorias,
        Secao::Pfmea,
        Secao::Planos,
        Secao::Documentos,
        Secao::Acoes,
    ];

    pub fn nome(self) -> &'static str {
        match self {
            Secao::Indicadores => tx("completo-indicadores"),
            Secao::Nc => tx("app-nao_conformidades"),
            Secao::OitoD => tx("app-8d"),
            Secao::Cep => tx("completo-cep"),
            Secao::Custo => tx("app-custo_da_qualidade"),
            Secao::Auditorias => tx("app-auditorias"),
            Secao::Pfmea => tx("app-pfmea"),
            Secao::Planos => tx("completo-planos"),
            Secao::Documentos => tx("completo-documentos"),
            Secao::Acoes => tx("app-acoes_em_aberto"),
        }
    }
}

/// O que o relatório lê, reunido uma vez.
pub struct Dados<'a> {
    pub s: &'a Sessao,
    pub cartoes: &'a [Indicador],
    pub periodo: &'a Comparativo,
    pub postos: &'a [Posto],
    pub unidade: &'a str,
    pub autor: &'a str,
    pub hoje: &'a str,
}

/// Os blocos do documento de uma tela, para dentro de uma seção: os títulos dele viram
/// subtítulos numerados (`2.1`, `2.2`...).
fn blocos(doc: Document) -> Vec<Block> {
    doc.blocks
}

fn nome_do_posto(postos: &[Posto], id: &str) -> String {
    postos
        .iter()
        .find(|p| p.id == id)
        .map_or_else(|| id.to_string(), |p| p.nome.clone())
}

fn indicadores(d: &Dados) -> Vec<Block> {
    let mut doc = Document::default();
    let linhas: Vec<_> = d
        .periodo
        .linhas()
        .into_iter()
        .filter(|l| !l.vazia())
        .collect();
    let algum = linhas.iter().any(|l| {
        let tem = |t: &str| t.chars().any(|c| ('1'..='9').contains(&c));
        tem(&l.valor) || l.anterior.as_deref().is_some_and(tem)
    });
    if !algum && d.periodo.clientes.is_empty() && d.periodo.fornecedores.is_empty() {
        return Vec::new();
    }
    let traco = || "–".to_string();
    doc.table(
        tx("completo-indicadores"),
        &[
            tx("painel-p_indicador"),
            tx("painel-p_no_periodo"),
            tx("painel-p_no_anterior"),
            tx("painel-p_variacao"),
        ],
        linhas
            .into_iter()
            .map(|l| {
                vec![
                    l.titulo.into(),
                    l.valor,
                    l.anterior.unwrap_or_else(traco),
                    l.variacao.unwrap_or_else(traco),
                ]
            })
            .collect(),
        &[3.0, 1.4, 1.4, 1.4],
    );
    if !d.periodo.clientes.is_empty() {
        let (cab, v) = d.periodo.tabela_clientes();
        doc.heading(tx("painel-por_cliente"));
        doc.table(
            tx("painel-por_cliente"),
            &cab.iter().map(String::as_str).collect::<Vec<_>>(),
            v,
            &[2.6, 1.2, 1.0, 1.1, 1.2, 1.0, 1.2, 1.2],
        );
    }
    if !d.periodo.fornecedores.is_empty() {
        let (cab, v) = d.periodo.tabela_fornecedores();
        doc.heading(tx("painel-por_fornecedor"));
        doc.table(
            tx("painel-por_fornecedor"),
            &cab.iter().map(String::as_str).collect::<Vec<_>>(),
            v,
            &[2.6, 0.8, 0.9, 1.0, 1.1, 1.2, 1.0, 1.2],
        );
    }
    blocos(doc)
}

fn ncs(d: &Dados) -> Vec<Block> {
    let todas = nc::lista(d.s);
    let abertas: Vec<_> = todas.iter().filter(|n| !n.encerrada).collect();
    let no_periodo = nc::no_periodo(&todas, &d.periodo.de, &d.periodo.ate);
    if abertas.is_empty() && no_periodo.is_empty() {
        return Vec::new();
    }
    let mut doc = Document::default();
    if !no_periodo.is_empty() {
        let tela = nc::TelaNc {
            periodo: Periodo::Intervalo,
            de: d.periodo.de.clone(),
            ate: d.periodo.ate.clone(),
            ..nc::TelaNc::default()
        };
        doc = tela.documento(&todas, d.postos, d.unidade, d.hoje);
    }
    if !abertas.is_empty() {
        use utsim_qualidade_core::nc::NaoConformidade;
        doc.heading(tx("completo-nc_abertas"));
        doc.table(
            tx("completo-nc_abertas"),
            &[
                tx("nc-data"),
                tx("nc-onde"),
                tx("nc-defeito"),
                tx("nc-quantidade"),
                tx("nc-disposicao"),
                tx("acoes-responsavel"),
                tx("acoes-prazo"),
            ],
            abertas
                .iter()
                .map(|n: &&NaoConformidade| {
                    use crate::nc::TextosNc;
                    use crate::texto::Nome;
                    vec![
                        crate::datas::dt(&n.data),
                        n.onde(d.postos),
                        n.defeito.clone(),
                        n.quantidade.to_string(),
                        n.disposicao.nome().to_string(),
                        n.responsavel.clone(),
                        crate::datas::dt(&n.prazo),
                    ]
                })
                .collect(),
            &[1.1, 1.2, 1.8, 1.0, 1.1, 1.2, 1.1],
        );
    }
    blocos(doc)
}

/// Os 8D que contam no período: os abertos e os que abriram ou encerraram nele.
fn oitos(d: &Dados) -> Vec<OitoD> {
    let dentro = |x: &str| {
        !x.is_empty()
            && (d.periodo.de.is_empty() || x >= d.periodo.de.as_str())
            && (d.periodo.ate.is_empty() || x <= d.periodo.ate.as_str())
    };
    let mut v: Vec<OitoD> = crate::oito_d::TelaOitoD::lista(d.s)
        .into_iter()
        .filter(|o| o.encerrado_em.is_empty() || dentro(&o.aberto_em) || dentro(&o.encerrado_em))
        .collect();
    v.sort_by(|a, b| {
        a.encerrado_em
            .is_empty()
            .cmp(&b.encerrado_em.is_empty())
            .reverse()
            .then(a.aberto_em.cmp(&b.aberto_em))
    });
    v
}

fn oito_d(d: &Dados) -> Vec<Block> {
    let mut doc = Document::default();
    for o in oitos(d) {
        doc.heading(&o.titulo);
        let situacao = if !o.encerrado_em.is_empty() {
            fx(
                "oito-d-encerrado_em",
                &[("encerrado_em", vx(&crate::datas::dt(&o.encerrado_em)))],
            )
        } else {
            match o.proxima() {
                Some(i) => fx(
                    "completo-8d_em",
                    &[("d", vx(&crate::oito_d::disciplina(i).0))],
                ),
                None => tx("oito-d-todas_feitas").to_string(),
            }
        };
        let raizes: Vec<&str> = o
            .causas
            .iter()
            .filter(|c| c.confirmada)
            .map(|c| c.texto.as_str())
            .chain(
                o.porques
                    .iter()
                    .filter(|p| p.raiz)
                    .map(|p| p.texto.as_str()),
            )
            .collect();
        let pares = [
            (
                tx("oito-d-posto"),
                format!(
                    "{} · {} {}",
                    nome_do_posto(d.postos, &o.posto),
                    tx("oito-d-aberto_em"),
                    o.aberto_em
                ),
            ),
            (tx("acoes-situacao"), situacao),
            (
                tx("completo-8d_problema"),
                [&o.problema.o_que, &o.problema.quanto]
                    .iter()
                    .filter(|x| !x.is_empty())
                    .map(|x| x.as_str())
                    .collect::<Vec<_>>()
                    .join(" · "),
            ),
            (tx("completo-8d_causa"), raizes.join("; ")),
            (tx("completo-8d_licoes"), o.licoes.clone()),
        ];
        doc.kv(pares
            .into_iter()
            .filter(|(_, v)| !v.trim().is_empty())
            .map(|(k, v)| (k.to_string(), v))
            .collect());
        let tarefas = o
            .contencao
            .iter()
            .map(|t| ("acoes-tipo_contencao", t))
            .chain(o.acoes.iter().map(|a| ("acoes-tipo_corretiva", &a.tarefa)))
            .chain(
                o.prevencao
                    .acoes
                    .iter()
                    .map(|t| ("acoes-tipo_preventiva", t)),
            );
        let linhas: Vec<Vec<String>> = tarefas
            .map(|(tipo, t)| {
                vec![
                    tx(tipo).to_string(),
                    t.acao.clone(),
                    t.responsavel.clone(),
                    if t.feita {
                        tx("acoes-feita").to_string()
                    } else if t.prazo.is_empty() {
                        "–".into()
                    } else {
                        format!(
                            "{} ({})",
                            crate::datas::dt(&t.prazo),
                            crate::acoes::situacao(&t.prazo, d.hoje).texto()
                        )
                    },
                ]
            })
            .collect();
        if !linhas.is_empty() {
            doc.table(
                &o.titulo,
                &[
                    tx("acoes-tipo"),
                    tx("acoes-acao"),
                    tx("acoes-responsavel"),
                    tx("acoes-prazo"),
                ],
                linhas,
                &[1.1, 3.2, 1.2, 2.0],
            );
        }
    }
    blocos(doc)
}

/// As casas que separam os limites da carta: uma a mais que a ordem da faixa deles.
fn casas_da_carta(lic: f64, lsc: f64) -> usize {
    let faixa = (lsc - lic).abs();
    if faixa <= 0.0 || !faixa.is_finite() {
        return 3;
    }
    (1.0 - faixa.log10().floor()).clamp(1.0, 6.0) as usize
}

fn cep(d: &Dados) -> Vec<Block> {
    let mut doc = Document::default();
    if !d.periodo.atual.capacidade.is_empty() {
        let (cab, v) = d.periodo.tabela_capacidade(d.postos);
        doc.heading(tx("painel-capacidade_real"));
        doc.table(
            tx("painel-capacidade_real"),
            &cab.iter().map(String::as_str).collect::<Vec<_>>(),
            v.into_iter().map(|(l, _)| l).collect(),
            &[2.0, 1.4, 0.9, 0.8, 0.8, 1.0, 0.9, 0.9],
        );
    }
    let quadro = crate::cep_quadro::resumos(d.s);
    let cartas: Vec<_> = quadro
        .iter()
        .filter_map(|r| r.limites.map(|l| (r, l)))
        .filter(|(r, _)| r.pontos.len() >= 2)
        .collect();
    if !cartas.is_empty() {
        doc.heading(tx("completo-cartas"));
        doc.para(tx("completo-cartas_dica"));
        doc.table(
            tx("completo-cartas"),
            &[
                tx("completo-caracteristica"),
                tx("nc-onde"),
                tx("cep-lic"),
                tx("completo-linha_central"),
                tx("cep-lsc"),
            ],
            cartas
                .iter()
                .map(|(r, (lic, lc, lsc))| {
                    let casas = casas_da_carta(*lic, *lsc);
                    let n = |x: f64| crate::eficacia::decimal(x, casas);
                    vec![
                        r.caracteristica.clone(),
                        r.posto.clone(),
                        n(*lic),
                        n(*lc),
                        n(*lsc),
                    ]
                })
                .collect(),
            &[2.0, 1.4, 1.0, 1.0, 1.0],
        );
        for (r, (lic, lc, lsc)) in cartas {
            // O desenho escreve duas casas no eixo. Numa faixa estreita, a carta sai em
            // milésimos a partir da linha central, senão todos os valores se repetem.
            let nome = format!("{} · {}", r.caracteristica, r.posto);
            let estreita = lsc - lic < 1.0;
            let y = |x: f64| if estreita { (x - lc) * 1000.0 } else { x };
            doc.chart(Chart {
                title: if estreita {
                    fx("completo-carta_milesimos", &[("c", vx(&nome))])
                } else {
                    nome
                },
                labels: (1..=r.pontos.len()).map(|k| k.to_string()).collect(),
                series: vec![(String::new(), r.pontos.iter().map(|p| y(p.0)).collect())],
                hlines: vec![
                    (tx("cep-lic").into(), y(lic)),
                    (tx("completo-linha_central").into(), y(lc)),
                    (tx("cep-lsc").into(), y(lsc)),
                ],
                marks: r
                    .pontos
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.1)
                    .map(|(k, _)| k)
                    .collect(),
                kind: ChartKind::Lines,
                ..Chart::default()
            });
        }
    }
    blocos(doc)
}

fn custo(d: &Dados) -> Vec<Block> {
    let v = crate::custos::registrado(&crate::custos::TelaCustos::com_nc(d.s));
    let total: f64 = v.iter().map(|(_, x)| x).sum();
    let mut doc = Document::default();
    if total <= 0.0 {
        return Vec::new();
    }
    doc.para(tx("completo-custo_dica"));
    doc.chart(Chart {
        title: tx("app-custo_da_qualidade").into(),
        labels: v.iter().map(|(c, _)| c.nome().to_string()).collect(),
        series: vec![(String::new(), v.iter().map(|(_, x)| *x).collect())],
        kind: ChartKind::Bars,
        ..Chart::default()
    });
    let mut linhas: Vec<Vec<String>> = v
        .iter()
        .map(|(c, x)| {
            vec![
                c.nome().to_string(),
                dinheiro(*x),
                crate::producao::texto_pct(Some(100.0 * x / total)),
            ]
        })
        .collect();
    linhas.push(vec![
        tx("completo-total").into(),
        dinheiro(total),
        crate::producao::texto_pct(Some(100.0)),
    ]);
    doc.table(
        tx("app-custo_da_qualidade"),
        &[
            tx("custos-categoria"),
            tx("custos-valor"),
            tx("analise-parte"),
        ],
        linhas,
        &[2.4, 1.2, 1.0],
    );
    blocos(doc)
}

fn auditorias(d: &Dados) -> Vec<Block> {
    let v = crate::auditorias::da_unidade(d.s);
    if v.is_empty() {
        return Vec::new();
    }
    let agenda = crate::auditorias::agenda_da_unidade(d.s, d.hoje);
    blocos(crate::auditorias::documento(
        &v,
        &agenda,
        d.postos,
        &d.periodo.de,
        &d.periodo.ate,
        d.unidade,
        d.hoje,
    ))
}

fn pfmea(d: &Dados) -> Vec<Block> {
    let v = crate::pfmea::da_unidade(d.s);
    if v.is_empty() {
        return Vec::new();
    }
    let plano = crate::pfmea::plano(d.s);
    let mut bs = blocos(crate::pfmea::documento(
        &v, &plano, d.postos, d.unidade, d.hoje,
    ));
    // As quatorze colunas da tabela completa não cabem na página em pé: aqui vão as que
    // decidem, da prioridade mais alta para a mais baixa.
    bs.retain(|b| !matches!(b, Block::Table { .. }));
    let mut linhas: Vec<_> = v.iter().collect();
    linhas.sort_by_key(|f| {
        let ap = match f.ap() {
            Some(Ap::High) => 0,
            Some(Ap::Medium) => 1,
            Some(Ap::Low) => 2,
            None => 3,
        };
        (ap, std::cmp::Reverse(f.npr()))
    });
    let nota = |n: u8| if n == 0 { "–".into() } else { n.to_string() };
    let mut doc = Document::default();
    doc.table(
        tx("pfmea-titulo"),
        &[
            tx("pfmea-ap"),
            tx("pfmea-posto"),
            tx("pfmea-modo"),
            tx("pfmea-efeito"),
            tx("pfmea-causa"),
            tx("pfmea-s"),
            tx("pfmea-o"),
            tx("pfmea-d"),
            tx("pfmea-acao"),
        ],
        linhas
            .into_iter()
            .map(|f| {
                vec![
                    crate::pfmea::nome_ap(f.ap()).into(),
                    nome_do_posto(d.postos, &f.posto),
                    f.modo.clone(),
                    f.efeito.clone(),
                    f.causa.clone(),
                    nota(f.s),
                    nota(f.o),
                    nota(f.d),
                    f.acao.clone(),
                ]
            })
            .collect(),
        &[0.8, 1.2, 1.7, 1.7, 1.6, 0.4, 0.4, 0.4, 2.0],
    );
    doc.para(tx("completo-pfmea_dica"));
    bs.extend(doc.blocks);
    bs
}

fn planos(d: &Dados) -> Vec<Block> {
    let controle = lista::<LinhaControle>(d.s, CONTROLE);
    let inspecao = lista::<LinhaInspecao>(d.s, INSPECAO);
    let mut doc = Document::default();
    if !controle.is_empty() {
        doc.heading(tx("revisoes-doc_plano"));
        doc.blocks.extend(blocos(crate::revisoes::documento_plano(
            &controle, d.postos, d.unidade, d.hoje,
        )));
    }
    if !inspecao.is_empty() {
        doc.blocks
            .extend(blocos(crate::revisoes::documento_inspecao(
                &inspecao, d.postos, d.unidade, d.hoje,
            )));
    }
    blocos(doc)
}

fn documentos(d: &Dados) -> Vec<Block> {
    let v = crate::revisoes::lista_mestra(d.s);
    if v.is_empty() {
        return Vec::new();
    }
    blocos(crate::revisoes::documento_lista_mestra(
        &v, d.postos, d.unidade, d.hoje,
    ))
}

fn acoes(d: &Dados) -> Vec<Block> {
    let v = crate::acoes::da_unidade(d.s);
    let itens = crate::auditorias::sem_nc(&crate::auditorias::da_unidade(d.s));
    let mut doc = Document::default();
    if !v.is_empty() {
        let (n, atrasadas) = crate::acoes::contagem(&v, d.hoje);
        doc.para(&fx(
            "analise-acoes_resumo",
            &[("n", vx(&n)), ("a", vx(&atrasadas))],
        ));
        doc.table(
            tx("app-acoes_em_aberto"),
            &[
                tx("acoes-acao"),
                tx("acoes-responsavel"),
                tx("acoes-prazo"),
                tx("acoes-origem"),
            ],
            v.iter()
                .map(|a| {
                    let sit = crate::acoes::situacao(&a.prazo, d.hoje).texto();
                    vec![
                        a.acao.clone(),
                        a.responsavel.clone(),
                        if a.prazo.is_empty() {
                            sit
                        } else {
                            format!("{} ({sit})", crate::datas::dt(&a.prazo))
                        },
                        a.origem.clone(),
                    ]
                })
                .collect(),
            &[3.0, 1.2, 1.6, 2.0],
        );
    }
    if !itens.is_empty() {
        doc.heading(tx("acoes-auditoria_sem_nc"));
        doc.table(
            tx("acoes-auditoria_sem_nc"),
            &[
                tx("auditorias-data"),
                tx("acoes-posto"),
                tx("completo-item"),
            ],
            itens
                .iter()
                .map(|(a, k)| {
                    vec![
                        crate::datas::dt(&a.data),
                        nome_do_posto(d.postos, &a.posto),
                        a.itens[*k].pergunta.clone(),
                    ]
                })
                .collect(),
            &[1.0, 1.4, 3.6],
        );
    }
    blocos(doc)
}

/// Os blocos de uma seção; vazio quando a unidade não tem dados para ela.
pub fn conteudo(d: &Dados, secao: Secao) -> Vec<Block> {
    match secao {
        Secao::Indicadores => indicadores(d),
        Secao::Nc => ncs(d),
        Secao::OitoD => oito_d(d),
        Secao::Cep => cep(d),
        Secao::Custo => custo(d),
        Secao::Auditorias => auditorias(d),
        Secao::Pfmea => pfmea(d),
        Secao::Planos => planos(d),
        Secao::Documentos => documentos(d),
        Secao::Acoes => acoes(d),
    }
}

/// O resumo de uma página: como o período foi, os números que a direção acompanha, o que
/// melhorou, o que piorou, o defeito que mais pesa e o que pede decisão.
fn resumo(doc: &mut Document, d: &Dados) {
    doc.heading(tx("completo-resumo"));
    let linhas = d.periodo.linhas();
    let nomes = |f: fn(&crate::painel::LinhaPeriodo) -> bool| -> Vec<&str> {
        linhas.iter().filter(|l| f(l)).map(|l| l.titulo).collect()
    };
    let (melhor, pior) = (nomes(|l| l.melhorou), nomes(|l| l.piorou));
    if d.periodo.anterior.is_some() && !(melhor.is_empty() && pior.is_empty()) {
        let tom = if pior.len() > melhor.len() {
            Tone::Warn
        } else {
            Tone::Ok
        };
        let mut t = fx(
            "completo-balanco",
            &[("m", vx(&melhor.len())), ("p", vx(&pior.len()))],
        );
        if !melhor.is_empty() {
            t += " ";
            t += &fx("completo-melhorou", &[("l", vx(&melhor.join(", ")))]);
        }
        if !pior.is_empty() {
            t += " ";
            t += &fx("completo-piorou", &[("l", vx(&pior.join(", ")))]);
        }
        doc.callout(tom, tx("completo-como_foi"), &t);
    }
    doc.kpis(
        crate::analise::DESTAQUES
            .iter()
            .filter_map(|c| linhas.iter().find(|l| l.chave == *c))
            .filter(|l| !l.vazia())
            .map(|l| Kpi {
                label: l.titulo.into(),
                value: l.valor.clone(),
                note: match (&l.anterior, &l.variacao) {
                    (Some(a), Some(v)) => fx("painel-p_anterior", &[("v", vx(a)), ("d", vx(v))]),
                    _ => String::new(),
                },
            })
            .collect(),
    );
    let ncs = nc::no_periodo(&nc::lista(d.s), &d.periodo.de, &d.periodo.ate);
    let par = nc::pareto(&ncs, nc::Por::Defeito, d.postos);
    let total: f64 = par.iter().map(|(_, x)| x).sum();
    if let Some((defeito, n)) = par.first().filter(|_| total > 0.0) {
        doc.para(&fx(
            "completo-defeito",
            &[
                ("d", vx(defeito)),
                ("n", vx(&(*n as u64))),
                (
                    "p",
                    vx(&crate::producao::texto_pct(Some(100.0 * n / total))),
                ),
            ],
        ));
    }
    let pendente: Vec<String> = d
        .cartoes
        .iter()
        .filter(|c| c.alerta)
        .map(|c| format!("{}: {} ({})", c.titulo, c.valor, c.detalhe))
        .collect();
    if pendente.is_empty() {
        doc.callout(
            Tone::Ok,
            tx("painel-pede_acao"),
            tx("painel-nada_pede_acao"),
        );
    } else {
        doc.para(&format!("{}:", tx("completo-pede_decisao")));
        doc.bullets(pendente);
    }
}

/// O relatório com as seções escolhidas. Os títulos saem numerados e os documentos das
/// telas entram como subitens; as seções sem dados e as que a pessoa tirou vão no fim.
pub fn documento(d: &Dados, escolhidas: &BTreeSet<Secao>) -> Document {
    let id = crate::identidade();
    let periodo = nc::texto_periodo(&d.periodo.de, &d.periodo.ate);
    let mut doc = Document {
        title: tx("completo-titulo").into(),
        subtitle: format!("{} · {periodo}", d.unidade),
        app: crate::TITULO.into(),
        toc: true,
        cover: Some(Cover {
            app: crate::TITULO.into(),
            title: tx("completo-titulo").into(),
            subtitle: format!("{} · {periodo}", d.unidade),
            author: d.autor.into(),
            date: d.hoje.into(),
            source: String::new(),
            colour: id.cor.clone(),
            icon_png: crate::ICONE.to_vec(),
        }),
        ..Document::default()
    };
    resumo(&mut doc, d);
    let (mut vazias, mut tiradas) = (Vec::new(), Vec::new());
    let mut n = 0;
    for secao in Secao::TODAS {
        if !escolhidas.contains(&secao) {
            tiradas.push(secao.nome().to_string());
            continue;
        }
        let blocos = conteudo(d, secao);
        if blocos.is_empty() {
            vazias.push(secao.nome().to_string());
            continue;
        }
        n += 1;
        doc.blocks.push(Block::PageBreak);
        doc.heading(&format!("{n}. {}", secao.nome()));
        let mut k = 0;
        for b in blocos {
            doc.blocks.push(match b {
                Block::Heading(t) => {
                    k += 1;
                    Block::Heading(format!("{n}.{k} {t}"))
                }
                b => b,
            });
        }
    }
    if !vazias.is_empty() || !tiradas.is_empty() {
        doc.heading(tx("completo-fora"));
        if !vazias.is_empty() {
            doc.para(&format!("{}:", tx("completo-sem_dados")));
            doc.bullets(vazias);
        }
        if !tiradas.is_empty() {
            doc.para(&format!("{}:", tx("completo-tiradas")));
            doc.bullets(tiradas);
        }
    }
    doc
}

/// A janela do relatório: o período, as seções e onde ficou.
pub struct TelaCompleto {
    pub aberta: bool,
    pub periodo: EstadoPainel,
    pub escolhidas: BTreeSet<Secao>,
    /// O PDF gravado por último nesta sessão.
    pub gravado: Option<std::path::PathBuf>,
    /// As seções com dados no período ([`crate::comum::Cache`]).
    com_dados: crate::comum::Cache<(String, String), Vec<Secao>>,
}

impl Default for TelaCompleto {
    fn default() -> Self {
        Self {
            aberta: false,
            periodo: EstadoPainel {
                periodo: Periodo::Mes,
                ..EstadoPainel::default()
            },
            escolhidas: Secao::TODAS.into_iter().collect(),
            gravado: None,
            com_dados: Default::default(),
        }
    }
}

/// Chama `f` com os dados da unidade no período escolhido.
fn com_os_dados<T>(app: &App, f: impl FnOnce(&Dados) -> T) -> Option<T> {
    let hoje = util::hoje();
    let mut periodo = crate::painel::comparativo(&app.sessao, &app.completo.periodo, &hoje);
    periodo.simulado = crate::painel::simulados(app);
    let cartoes = crate::painel::indicadores(app);
    let u = app.sessao.unidade.as_ref()?;
    let postos = crate::comum::postos(&app.sessao);
    Some(f(&Dados {
        s: &app.sessao,
        cartoes: &cartoes,
        periodo: &periodo,
        postos: &postos,
        unidade: &u.manifesto.nome,
        autor: u.autor(),
        hoje: &hoje,
    }))
}

/// Grava o relatório em HTML e PDF nos relatórios da unidade. Devolve se gravou.
pub fn exportar(app: &mut App) -> bool {
    let escolhidas = app.completo.escolhidas.clone();
    let Some(doc) = com_os_dados(app, |d| documento(d, &escolhidas)) else {
        return false;
    };
    let Some(u) = app.sessao.unidade.as_ref() else {
        return false;
    };
    let data = utsim_estudo::hoje();
    let t = utsim_estudo::relatorio::modelo_do_app(&crate::identidade());
    let emitido = format!("{}, {}", u.autor(), crate::datas::dt(&data));
    let nome = format!("{ARQUIVO}_{}", util::hoje());
    let pdf = utsim_estudo::relatorio::pdf(&doc, &t, &emitido);
    let html = utsim_estudo::relatorio::html(&doc, &t, &emitido);
    let r = u
        .gravar_relatorio(&format!("{nome}.html"), html.as_bytes())
        .and_then(|_| u.gravar_relatorio(&format!("{nome}.pdf"), &pdf));
    match r {
        Ok(p) => {
            app.sessao
                .avisar(fx("completo-gravado", &[("p", vx(&p.display()))]));
            app.completo.gravado = Some(p);
            true
        }
        Err(e) => {
            app.sessao.falhar(e.to_string());
            false
        }
    }
}

/// O botão que abre a janela do relatório.
pub fn botao(ui: &mut egui::Ui, aberta: &mut bool, ativo: bool) {
    if ui
        .add_enabled(ativo, egui::Button::new(tx("completo-botao")))
        .on_hover_text(tx("completo-botao_dica"))
        .clicked()
    {
        *aberta = true;
    }
}

/// Desenha a janela, se está aberta.
pub fn janela(app: &mut App, ctx: &egui::Context) {
    if !app.completo.aberta || app.sessao.unidade.is_none() {
        return;
    }
    let hoje = util::hoje();
    let e = &app.completo.periodo;
    let (de, ate) = nc::limites_do_periodo(e.periodo, &hoje, &e.de, &e.ate);
    let mut cache = std::mem::take(&mut app.completo.com_dados);
    let com_dados = cache
        .valor(&app.sessao, (de.clone(), ate.clone()), |_| {
            com_os_dados(app, |d| {
                Secao::TODAS
                    .into_iter()
                    .filter(|x| !conteudo(d, *x).is_empty())
                    .collect()
            })
            .unwrap_or_default()
        })
        .clone();
    app.completo.com_dados = cache;
    let mut aberta = true;
    let mut gravar = false;
    let mut mostrar = false;
    egui::Window::new(tx("completo-titulo"))
        .id(egui::Id::new("relatorio_completo"))
        .open(&mut aberta)
        .collapsible(false)
        .resizable(false)
        .default_width(520.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            let c = &mut app.completo;
            ui.label(tx("completo-explicacao"));
            ui.add_space(8.0);
            crate::painel::escolher_periodo(ui, &mut c.periodo);
            ui.weak(nc::texto_periodo(&de, &ate));
            ui.add_space(8.0);
            ui.strong(tx("completo-secoes"));
            egui::Grid::new("completo_secoes")
                .num_columns(2)
                .spacing([24.0, 6.0])
                .show(ui, |ui| {
                    for (k, x) in Secao::TODAS.into_iter().enumerate() {
                        let tem = com_dados.contains(&x);
                        let mut on = tem && c.escolhidas.contains(&x);
                        let nome = if tem {
                            x.nome().to_string()
                        } else {
                            format!("{} ({})", x.nome(), tx("completo-vazia"))
                        };
                        if ui
                            .add_enabled(tem, egui::Checkbox::new(&mut on, nome))
                            .changed()
                        {
                            if on {
                                c.escolhidas.insert(x);
                            } else {
                                c.escolhidas.remove(&x);
                            }
                        }
                        if k % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let algo = com_dados.iter().any(|x| c.escolhidas.contains(x));
                gravar = ui
                    .add_enabled(
                        algo,
                        egui::Button::new(egui::RichText::new(tx("completo-gravar")).strong()),
                    )
                    .clicked();
                if c.gravado.is_some() {
                    mostrar = ui.button(tx("completo-mostrar")).clicked();
                }
            });
            if let Some(p) = &c.gravado {
                ui.weak(p.display().to_string());
            }
        });
    if gravar {
        exportar(app);
    }
    if mostrar && let Some(p) = app.completo.gravado.clone() {
        let r = utsim_ui_tema::arquivos::mostrar_no_explorador(&p);
        if let Err(e) = r {
            app.sessao.falhar(e.to_string());
        }
    }
    app.completo.aberta = aberta;
}

/// Os dados do relatório para um teste ou outra tela.
pub fn montar(app: &App) -> Option<Document> {
    com_os_dados(app, |d| documento(d, &app.completo.escolhidas))
}
