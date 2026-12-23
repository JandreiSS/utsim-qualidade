//! O painel da qualidade no Início: um cartão por assunto (não conformidades, 8D, CEP,
//! capacidade, custo da qualidade e planos), com o número que importa, uma linha de
//! detalhe e o alerta em âmbar quando pede ação. Clicar no cartão abre a tela dele.
//! Abaixo, a faixa "No período" conta o que aconteceu no período escolhido (NC registradas,
//! peças, custo, subgrupos do CEP com sinal, 8D, produção, reclamações e NC de
//! fornecedor) e compara com o período anterior de mesmo tamanho, com as tabelas por cliente
//! e por fornecedor. "Exportar HTML e PDF" grava o painel e o período nos
//! relatórios da unidade, pelo gerador comum.

use eframe::egui;
use utsim_ferramentas::relatorios::{Document, Kpi, Tone};

use crate::app::{App, Tela};
use crate::comum::AMBAR;
use crate::nc::{self, Disposicao, Periodo, dias_de_data};
use crate::oito_d::TelaOitoD;
use crate::texto::{fx, tx, vx};
use utsim_posto_ui::util::{self, data_de_dias};

/// O Cpk mínimo aceito no painel (o usual para processo existente).
pub const CPK_MINIMO: f64 = 1.33;

/// Um cartão do painel.
#[derive(Clone, Debug, PartialEq)]
pub struct Indicador {
    pub tela: Tela,
    pub titulo: String,
    pub valor: String,
    pub detalhe: String,
    /// Pede ação: o número sai em âmbar.
    pub alerta: bool,
}

/// O valor em dinheiro de todas as telas e relatórios: duas casas com a marca decimal da
/// língua, e um traço quando não há número.
pub fn dinheiro(v: f64) -> String {
    if !v.is_finite() {
        return "–".into();
    }
    // A soma de uma lista vazia é -0,0: somar 0,0 tira o sinal.
    let v = v + 0.0;
    let t = format!("{:.2}", v.abs());
    let (inteiro, casas) = t.split_once('.').unwrap_or((&t, "00"));
    let inteiro = inteiro
        .parse()
        .map_or_else(|_| inteiro.to_string(), crate::producao::milhar);
    let sinal = if v < 0.0 && t != "0.00" { "-" } else { "" };
    let marca = if utsim_idiomas::marca_decimal("0.5") == "0,5" {
        ','
    } else {
        '.'
    };
    format!("{sinal}{inteiro}{marca}{casas}")
}

/// Os cartões do painel, do que está na unidade e do que as telas já calcularam nesta
/// sessão (a simulação e o custo só aparecem depois de rodar).
pub fn indicadores(app: &App) -> Vec<Indicador> {
    let s = &app.sessao;
    let mut v = Vec::new();

    // Não conformidades.
    let ncs = nc::lista(s);
    let abertas: Vec<_> = ncs.iter().filter(|n| !n.encerrada).collect();
    let sem_disposicao = abertas
        .iter()
        .filter(|n| n.disposicao == Disposicao::Pendente)
        .count();
    let pecas: u32 = abertas.iter().map(|n| n.quantidade).sum();
    v.push(Indicador {
        tela: Tela::Nc,
        titulo: tx("painel-nc_abertas").into(),
        valor: abertas.len().to_string(),
        detalhe: if ncs.is_empty() {
            tx("painel-nenhuma_nc").to_string()
        } else if sem_disposicao > 0 {
            fx("painel-nc_sem_disposicao", &[("n", vx(&sem_disposicao))])
        } else {
            fx("painel-nc_pecas", &[("n", vx(&pecas))])
        },
        alerta: sem_disposicao > 0,
    });

    // Reclamações de cliente: as que esperam a resposta, com as vencidas em âmbar.
    let hoje = utsim_posto_ui::util::hoje();
    let reclamacoes = ncs
        .iter()
        .filter(|n| n.origem == nc::Origem::Cliente)
        .count();
    let pendentes = ncs.iter().filter(|n| n.resposta_pendente()).count();
    let vencidas = ncs.iter().filter(|n| n.resposta_atrasada(&hoje)).count();
    v.push(Indicador {
        tela: Tela::Nc,
        titulo: tx("painel-reclamacoes").into(),
        valor: pendentes.to_string(),
        detalhe: if reclamacoes == 0 {
            tx("painel-nenhuma_reclamacao").to_string()
        } else if vencidas > 0 {
            fx("painel-respostas_vencidas", &[("n", vx(&vencidas))])
        } else {
            fx("painel-reclamacoes_no_total", &[("n", vx(&reclamacoes))])
        },
        alerta: vencidas > 0,
    });

    // 8D.
    let oito: Vec<_> = TelaOitoD::lista(s)
        .into_iter()
        .filter(|d| d.encerrado_em.is_empty())
        .collect();
    let atrasados = oito
        .iter()
        .filter(|d| !d.contencao_atrasada(&hoje).is_empty())
        .count();
    v.push(Indicador {
        tela: Tela::OitoD,
        titulo: tx("painel-8d_abertos").into(),
        valor: oito.len().to_string(),
        detalhe: if atrasados > 0 {
            fx("painel-8d_atrasados", &[("n", vx(&atrasados))])
        } else {
            tx("painel-8d_em_dia").to_string()
        },
        alerta: atrasados > 0,
    });

    // Ações em aberto: as vencidas pedem ação.
    let acoes = crate::acoes::da_unidade(s);
    let (abertas_acoes, vencidas) = crate::acoes::contagem(&acoes, &hoje);
    v.push(Indicador {
        tela: Tela::Acoes,
        titulo: tx("painel-acoes_vencidas").into(),
        valor: vencidas.to_string(),
        detalhe: if abertas_acoes == 0 {
            tx("painel-nenhuma_acao_aberta").to_string()
        } else {
            fx("painel-acoes_em_aberto", &[("n", vx(&abertas_acoes))])
        },
        alerta: vencidas > 0,
    });

    // Instrumentos: calibração ou MSA vencido, ou MSA reprovado.
    let instrumentos = crate::instrumentos::da_unidade(s);
    let (vencidos, a_vencer) = crate::instrumentos::contagem(&instrumentos, &hoje);
    v.push(Indicador {
        tela: Tela::Instrumentos,
        titulo: tx("painel-instrumentos_vencidos").into(),
        valor: vencidos.to_string(),
        detalhe: if instrumentos.is_empty() {
            tx("painel-nenhum_instrumento").to_string()
        } else if a_vencer > 0 {
            fx("painel-instrumentos_a_vencer", &[("n", vx(&a_vencer))])
        } else {
            fx("painel-instrumentos_de", &[("n", vx(&instrumentos.len()))])
        },
        alerta: vencidos > 0,
    });

    // Controles do posto: as linhas do plano atrasadas pelo intervalo.
    let ctl = crate::controles::da_unidade(s, &utsim_posto_ui::util::agora_iso());
    let (atrasados, nunca, logo) = crate::controles::contagem(&ctl);
    v.push(Indicador {
        tela: Tela::Controles,
        titulo: tx("painel-controles_atrasados").into(),
        valor: (atrasados + nunca).to_string(),
        detalhe: if ctl.is_empty() {
            tx("painel-controles_sem_intervalo").to_string()
        } else if logo > 0 {
            fx("painel-controles_vencem_logo", &[("n", vx(&logo))])
        } else {
            fx("painel-controles_linhas", &[("n", vx(&ctl.len()))])
        },
        alerta: atrasados + nunca > 0,
    });

    // Qualificação dos operadores: os treinamentos vencidos nas matrizes dos postos.
    let (vencidas, a_vencer, pessoas) = crate::qualificacoes::contagem(s, &hoje);
    v.push(Indicador {
        tela: Tela::Qualificacoes,
        titulo: tx("painel-qualificacoes_vencidas").into(),
        valor: vencidas.to_string(),
        detalhe: if pessoas == 0 {
            tx("painel-qualificacoes_vazias").to_string()
        } else if a_vencer > 0 {
            fx("painel-qualificacoes_a_vencer", &[("n", vx(&a_vencer))])
        } else {
            fx("painel-qualificacoes_pessoas", &[("n", vx(&pessoas))])
        },
        alerta: vencidas > 0,
    });

    // CEP.
    let congelados = crate::cep::TelaCep::congelados(s).len();
    let sinais = app.cep.cartoes.iter().filter(|c| !c.tratado).count();
    v.push(Indicador {
        tela: Tela::Cep,
        titulo: tx("painel-cep").into(),
        valor: congelados.to_string(),
        detalhe: if sinais > 0 {
            fx("painel-cep_sinais", &[("n", vx(&sinais))])
        } else {
            tx("painel-cep_caracteristicas").to_string()
        },
        alerta: sinais > 0,
    });

    // Capacidade simulada: o menor Cpk da última simulação.
    let menor = app.simulacao.trabalho.ok().and_then(|r| {
        r.capacidades
            .iter()
            .filter_map(|c| c.capacidade.as_ref().map(|k| (c, k.cpk.value)))
            .filter(|(_, k)| k.is_finite())
            .min_by(|a, b| a.1.total_cmp(&b.1))
    });
    v.push(match menor {
        Some((c, k)) => Indicador {
            tela: Tela::Simulacao,
            titulo: tx("painel-menor_cpk").into(),
            valor: utsim_idiomas::marca_decimal(&format!("{k:.2}")),
            detalhe: fx(
                "painel-cpk_de",
                &[("c", vx(&c.caracteristica)), ("o", vx(&c.objeto))],
            ),
            alerta: k < CPK_MINIMO,
        },
        None => Indicador {
            tela: Tela::Simulacao,
            titulo: tx("painel-menor_cpk").into(),
            valor: "–".into(),
            detalhe: tx("painel-rode_a_simulacao").to_string(),
            alerta: false,
        },
    });

    // Custo da qualidade: o último cálculo, ou o que já está lançado.
    v.push(match app.custos.trabalho.ok() {
        Some(r) => Indicador {
            tela: Tela::Custos,
            titulo: tx("painel-custo_da_qualidade").into(),
            valor: dinheiro(r.total),
            detalhe: fx("painel-custo_modelo", &[("m", vx(&r.modelo))]),
            alerta: false,
        },
        None => {
            let lancado: f64 = crate::custos::TelaCustos::com_nc(s)
                .iter()
                .map(|l| l.valor)
                .sum();
            Indicador {
                tela: Tela::Custos,
                titulo: tx("painel-custo_da_qualidade").into(),
                valor: dinheiro(lancado),
                detalhe: tx("painel-custo_lancado").to_string(),
                alerta: false,
            }
        }
    });

    // Planos.
    let (controle, inspecao) = s.unidade.as_ref().map_or((0, 0), |u| {
        let e = u.estado();
        (
            e.lista::<serde_json::Value>(utsim_qualidade_core::planos::CONTROLE)
                .len(),
            e.lista::<serde_json::Value>(utsim_qualidade_core::planos::INSPECAO)
                .len(),
        )
    });
    // PFMEA: a AP alta, as lacunas do plano e os 8D encerrados a revisar.
    let fmea = crate::pfmea::da_unidade(s);
    let plano = crate::pfmea::plano(s);
    let (modos, altas, lacunas) = crate::pfmea::contagem(&fmea, &plano);
    let revisar = crate::pfmea::a_revisar(&fmea, &crate::pfmea::oitos(s)).len();
    v.push(Indicador {
        tela: Tela::Pfmea,
        titulo: tx("painel-pfmea").into(),
        valor: altas.to_string(),
        detalhe: if modos == 0 {
            tx("painel-pfmea_vazia").to_string()
        } else if lacunas > 0 {
            fx("painel-pfmea_lacunas", &[("n", vx(&lacunas))])
        } else if revisar > 0 {
            fx("painel-pfmea_revisar", &[("n", vx(&revisar))])
        } else {
            fx("painel-pfmea_modos", &[("n", vx(&modos))])
        },
        alerta: modos > 0 && (lacunas > 0 || revisar > 0),
    });

    // Documentos: os que pedem revisão ou aprovação.
    let docs: Vec<crate::revisoes::Situacao> = crate::revisoes::lista_mestra(s)
        .into_iter()
        .map(|l| l.situacao)
        .collect();
    let pedem = docs.iter().filter(|x| x.pede_acao()).count();
    let com_conteudo = docs
        .iter()
        .filter(|x| **x != crate::revisoes::Situacao::Vazio)
        .count();
    v.push(Indicador {
        tela: Tela::Revisoes,
        titulo: tx("painel-documentos").into(),
        valor: pedem.to_string(),
        detalhe: if com_conteudo == 0 {
            tx("painel-documentos_vazios").to_string()
        } else if pedem == 0 {
            tx("painel-documentos_aprovados").to_string()
        } else {
            fx("painel-documentos_de", &[("n", vx(&com_conteudo))])
        },
        alerta: pedem > 0,
    });

    // Auditorias em camadas: as atrasadas da agenda.
    let ag = crate::auditorias::agenda_da_unidade(s, &hoje);
    let atrasadas = ag.iter().filter(|d| d.situacao.atrasada()).count();
    v.push(Indicador {
        tela: Tela::Auditorias,
        titulo: tx("painel-auditorias").into(),
        valor: atrasadas.to_string(),
        detalhe: if ag.is_empty() {
            tx("painel-auditorias_sem_plano").to_string()
        } else {
            fx("painel-auditorias_previstas", &[("n", vx(&ag.len()))])
        },
        alerta: atrasadas > 0,
    });

    v.push(Indicador {
        tela: Tela::Planos,
        titulo: tx("painel-planos").into(),
        valor: (controle + inspecao).to_string(),
        detalhe: fx(
            "painel-planos_detalhe",
            &[("c", vx(&controle)), ("i", vx(&inspecao))],
        ),
        alerta: false,
    });
    v
}

/// O período escolhido no painel: este mês, de saída.
#[derive(Clone, Debug, PartialEq)]
pub struct EstadoPainel {
    pub periodo: Periodo,
    /// As datas do intervalo (`AAAA-MM-DD`), quando o período é um intervalo.
    pub de: String,
    pub ate: String,
}

impl Default for EstadoPainel {
    fn default() -> Self {
        Self {
            periodo: Periodo::Mes,
            de: String::new(),
            ate: String::new(),
        }
    }
}

/// O período anterior, de mesmo tamanho, ao período `[de, ate]`: a semana anterior, o
/// mês anterior (até o mesmo dia, quando o mês está correndo) ou os mesmos dias logo antes
/// do intervalo. Todo o histórico, ou um intervalo aberto, não tem anterior.
pub fn anterior(p: Periodo, de: &str, ate: &str) -> Option<(String, String)> {
    let (a, b) = (dias_de_data(de)?, dias_de_data(ate)?);
    if b < a {
        return None;
    }
    match p {
        Periodo::Tudo => None,
        Periodo::Mes | Periodo::MesPassado => {
            let fim = data_de_dias(a - 1);
            let inicio = format!("{}-01", &fim[..7]);
            if p == Periodo::MesPassado {
                Some((inicio, fim))
            } else {
                let dia = (dias_de_data(&inicio)? + (b - a)).min(a - 1);
                Some((inicio, data_de_dias(dia)))
            }
        }
        Periodo::Semana | Periodo::Intervalo => {
            let n = b - a + 1;
            Some((data_de_dias(a - n), data_de_dias(a - 1)))
        }
    }
}

/// O que aconteceu num período.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Numeros {
    /// NC registradas (pela data da NC).
    pub ncs: usize,
    /// Peças dessas NC.
    pub pecas: u32,
    /// Custo dessas NC.
    pub custo: f64,
    /// Subgrupos lançados pelo plano de controle com limites congelados.
    pub subgrupos: usize,
    /// Desses, os com sinal de alguma regra.
    pub sinais: usize,
    /// 8D abertos no período.
    pub abertos_8d: usize,
    /// 8D encerrados no período.
    pub encerrados_8d: usize,
    /// A produção apontada no período (peças, refugo e retrabalho).
    pub producao: crate::producao::Taxas,
    /// Reclamações de cliente (NC de origem cliente) e as peças delas.
    pub reclamacoes: usize,
    pub pecas_reclamadas: u32,
    /// NC de fornecedor e as peças delas.
    pub ncs_fornecedor: usize,
    pub pecas_fornecedor: u32,
    /// As peças expedidas aos clientes e as recebidas dos fornecedores (Expedição e
    /// recebimento).
    pub expedidas: u64,
    pub recebidas: u64,
    /// A capacidade real de cada linha do plano com medições lançadas no período.
    pub capacidade: Vec<crate::eficacia::CapReal>,
    /// As auditorias em camadas feitas no período e os itens conformes delas.
    pub auditorias: crate::auditorias::Taxa,
}

impl Numeros {
    /// O menor Cpk real do período.
    pub fn menor_cpk(&self) -> Option<f64> {
        self.capacidade
            .iter()
            .filter_map(|c| c.cpk)
            .min_by(f64::total_cmp)
    }

    /// Peças reclamadas pelos clientes por milhão de peças expedidas; sem expedição
    /// apontada no período, por milhão de produzidas (apontadas).
    pub fn ppm_cliente(&self) -> Option<f64> {
        let base = if self.expedidas > 0 {
            self.expedidas
        } else {
            u64::from(self.producao.produzidas)
        };
        crate::remessas::ppm(u64::from(self.pecas_reclamadas), base)
    }

    /// Peças das NC de fornecedor por milhão de peças recebidas (sem recebimento, nada).
    pub fn ppm_fornecedor(&self) -> Option<f64> {
        crate::remessas::ppm(u64::from(self.pecas_fornecedor), self.recebidas)
    }
}

/// Um cliente ou um fornecedor no período: as NC dele, as peças, o custo e, conforme o
/// lado, as respostas vencidas (cliente) ou os lotes distintos (fornecedor).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Externo {
    pub nome: String,
    pub ncs: usize,
    pub pecas: u32,
    pub custo: f64,
    /// Cliente: as reclamações respondidas depois do prazo ou ainda sem resposta e vencidas.
    pub fora_do_prazo: usize,
    /// Fornecedor: os lotes distintos com NC.
    pub lotes: usize,
    /// As peças expedidas ao cliente ou recebidas do fornecedor no período.
    pub entregues: u64,
}

impl Externo {
    /// As peças das NC por milhão de entregues (sem entregas, nada).
    pub fn ppm(&self) -> Option<f64> {
        crate::remessas::ppm(u64::from(self.pecas), self.entregues)
    }
}

/// Por cliente e por fornecedor, as NC do período `[de, ate]`, da maior quantidade de
/// peças para a menor. `hoje` decide as respostas vencidas.
pub fn externos(
    ncs: &[nc::NaoConformidade],
    de: &str,
    ate: &str,
    hoje: &str,
) -> (Vec<Externo>, Vec<Externo>) {
    externos_com(ncs, &[], &[], de, ate, hoje)
}

/// Como [`externos`], com as peças expedidas a cada cliente e recebidas de cada fornecedor
/// no período (de [`crate::remessas::por_quem`]): elas dão o PPM, e quem só recebeu ou só
/// entregou, sem NC, também entra (depois dos que têm NC).
pub fn externos_com(
    ncs: &[nc::NaoConformidade],
    expedidas: &[(String, u64)],
    recebidas: &[(String, u64)],
    de: &str,
    ate: &str,
    hoje: &str,
) -> (Vec<Externo>, Vec<Externo>) {
    use crate::remessas::chave;
    let ncs = nc::no_periodo(ncs, de, ate);
    let juntar = |origem: nc::Origem, entregas: &[(String, u64)]| {
        let mut v: Vec<Externo> = Vec::new();
        let mut lotes: Vec<(String, String)> = Vec::new();
        for n in ncs.iter().filter(|n| n.origem == origem) {
            let quem = if origem == nc::Origem::Cliente {
                &n.cliente
            } else {
                &n.fornecedor
            };
            let nome = match quem.trim() {
                "" => tx("painel-sem_nome").to_string(),
                q => q.to_string(),
            };
            let i = match v.iter().position(|e| e.nome == nome) {
                Some(i) => i,
                None => {
                    v.push(Externo {
                        nome: nome.clone(),
                        ..Externo::default()
                    });
                    v.len() - 1
                }
            };
            let e = &mut v[i];
            e.ncs += 1;
            e.pecas += n.quantidade;
            if n.custo.is_finite() {
                e.custo += n.custo;
            }
            if origem == nc::Origem::Cliente {
                let prazo = n.prazo_resposta().unwrap_or_default();
                let fora = if n.respondida_em.trim().is_empty() {
                    n.resposta_atrasada(hoje)
                } else {
                    !prazo.is_empty() && n.respondida_em.trim() > prazo.as_str()
                };
                e.fora_do_prazo += usize::from(fora);
            } else if !n.lote.trim().is_empty() {
                let par = (nome, n.lote.trim().to_string());
                if !lotes.contains(&par) {
                    lotes.push(par);
                    e.lotes += 1;
                }
            }
        }
        let sem_nome = tx("painel-sem_nome");
        for (quem, pecas) in entregas {
            match v
                .iter_mut()
                .find(|e| e.nome != sem_nome && chave(&e.nome) == chave(quem))
            {
                Some(e) => e.entregues += pecas,
                None => v.push(Externo {
                    nome: quem.clone(),
                    entregues: *pecas,
                    ..Externo::default()
                }),
            }
        }
        v.sort_by(|a, b| b.pecas.cmp(&a.pecas).then_with(|| a.nome.cmp(&b.nome)));
        v
    };
    (
        juntar(nc::Origem::Cliente, expedidas),
        juntar(nc::Origem::Fornecedor, recebidas),
    )
}

fn no_intervalo(data: &str, de: &str, ate: &str) -> bool {
    let d = data.get(..10).unwrap_or(data);
    !d.is_empty() && (de.is_empty() || d >= de) && (ate.is_empty() || d <= ate)
}

/// Os números do período `[de, ate]` (inclusivos; vazio fica aberto).
pub fn numeros(s: &utsim_posto_ui::Sessao, de: &str, ate: &str) -> Numeros {
    let ncs = nc::no_periodo(&nc::lista(s), de, ate);
    let (subgrupos, sinais) = crate::eficacia::sinais_no_periodo(s, de, ate);
    let oitos = TelaOitoD::lista(s);
    Numeros {
        ncs: ncs.len(),
        pecas: ncs.iter().map(|n| n.quantidade).sum(),
        custo: ncs
            .iter()
            .map(|n| n.custo)
            .filter(|c| c.is_finite())
            .sum::<f64>()
            + 0.0,
        subgrupos,
        sinais,
        abertos_8d: oitos
            .iter()
            .filter(|d| no_intervalo(&d.aberto_em, de, ate))
            .count(),
        encerrados_8d: oitos
            .iter()
            .filter(|d| no_intervalo(&d.encerrado_em, de, ate))
            .count(),
        producao: crate::producao::somar(&crate::producao::da_linha(s), de, ate),
        reclamacoes: ncs
            .iter()
            .filter(|n| n.origem == nc::Origem::Cliente)
            .count(),
        pecas_reclamadas: ncs
            .iter()
            .filter(|n| n.origem == nc::Origem::Cliente)
            .map(|n| n.quantidade)
            .sum(),
        ncs_fornecedor: ncs
            .iter()
            .filter(|n| n.origem == nc::Origem::Fornecedor)
            .count(),
        pecas_fornecedor: ncs
            .iter()
            .filter(|n| n.origem == nc::Origem::Fornecedor)
            .map(|n| n.quantidade)
            .sum(),
        expedidas: crate::remessas::total(
            &crate::remessas::da_unidade(s, crate::remessas::Sentido::Expedicao),
            de,
            ate,
        ),
        recebidas: crate::remessas::total(
            &crate::remessas::da_unidade(s, crate::remessas::Sentido::Recebimento),
            de,
            ate,
        ),
        capacidade: crate::eficacia::capacidade_no_periodo(s, de, ate),
        auditorias: crate::auditorias::conformidade(&crate::auditorias::da_unidade(s), de, ate)
            .total
            .total,
    }
}

/// O período escolhido e o anterior, com os números de cada um.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Comparativo {
    pub de: String,
    pub ate: String,
    pub atual: Numeros,
    /// O período anterior (início, fim e números); todo o histórico não tem.
    pub anterior: Option<(String, String, Numeros)>,
    /// O período escolhido por cliente e por fornecedor.
    pub clientes: Vec<Externo>,
    pub fornecedores: Vec<Externo>,
    /// O Cpk da última simulação, por característica e nó (o app preenche).
    pub simulado: Vec<(String, String, f64)>,
    /// A capacidade real de cada linha período a período dentro do escolhido.
    pub evolucao: Vec<crate::eficacia::SerieCap>,
    /// Semanas ou meses, conforme o tamanho do período.
    pub passo: crate::eficacia::Passo,
    /// A conformidade das auditorias em camadas do período, por posto e camada.
    pub auditorias: crate::auditorias::Conformidade,
}

/// Os números do período escolhido e do anterior, contados a partir de `hoje`.
pub fn comparativo(s: &utsim_posto_ui::Sessao, e: &EstadoPainel, hoje: &str) -> Comparativo {
    let (de, ate) = nc::limites_do_periodo(e.periodo, hoje, &e.de, &e.ate);
    let anterior = anterior(e.periodo, &de, &ate).map(|(a, b)| {
        let n = numeros(s, &a, &b);
        (a, b, n)
    });
    use crate::remessas::{Sentido, da_unidade, por_quem};
    let (clientes, fornecedores) = externos_com(
        &nc::lista(s),
        &por_quem(&da_unidade(s, Sentido::Expedicao), &de, &ate),
        &por_quem(&da_unidade(s, Sentido::Recebimento), &de, &ate),
        &de,
        &ate,
        hoje,
    );
    let passo = crate::eficacia::Passo::para(&de, &ate);
    Comparativo {
        evolucao: crate::eficacia::capacidade_ao_longo(s, &de, &ate, passo),
        auditorias: crate::auditorias::conformidade(&crate::auditorias::da_unidade(s), &de, &ate),
        passo,
        atual: numeros(s, &de, &ate),
        de,
        ate,
        anterior,
        clientes,
        fornecedores,
        simulado: Vec::new(),
    }
}

/// Como um número do período sai escrito.
#[derive(Clone, Copy, PartialEq)]
enum Formato {
    Inteiro,
    Dinheiro,
    Ppm,
    /// Em %, e a variação em pontos percentuais.
    Pct,
    /// Um índice de capacidade, com duas casas; cair é que é ruim.
    Indice,
}

impl Formato {
    fn valor(self, x: f64) -> String {
        match self {
            Formato::Inteiro => crate::producao::milhar(x.round().max(0.0) as u64),
            Formato::Dinheiro => dinheiro(x),
            Formato::Ppm => crate::producao::texto_ppm(Some(x)),
            Formato::Pct => crate::producao::texto_pct(Some(x)),
            Formato::Indice => indice(x),
        }
    }

    fn diferenca(self, x: f64) -> String {
        match self {
            Formato::Pct => format!(
                "{} {}",
                utsim_idiomas::marca_decimal(&format!("{:.1}", x + 0.0)),
                tx("painel-pp")
            ),
            f => f.valor(x),
        }
    }
}

/// A chave da conformidade das auditorias no período (cair é que é ruim).
const CONFORMIDADE: &str = "painel-p_conformidade_auditorias";

/// Um número do período: a tela, a chave do título, como ler dos números (sem valor quando
/// não há base, como a taxa sem produção), se subir é ruim e como escrever.
type Campo = (
    Tela,
    &'static str,
    fn(&Numeros) -> Option<f64>,
    bool,
    Formato,
);

impl Comparativo {
    /// O período por extenso, com o anterior quando há.
    pub fn texto(&self) -> String {
        let p = nc::texto_periodo(&self.de, &self.ate);
        match &self.anterior {
            Some((a, b, _)) => fx(
                "painel-periodo_comparado",
                &[("p", vx(&p)), ("a", vx(&nc::texto_periodo(a, b)))],
            ),
            None => p,
        }
    }

    /// Uma linha por número: o assunto, o valor no período, no anterior, a variação e se
    /// piorou (subir é ruim, salvo nos 8D encerrados).
    pub fn linhas(&self) -> Vec<LinhaPeriodo> {
        let ant = self.anterior.as_ref().map(|(_, _, n)| n);
        use Formato::{Dinheiro, Indice, Inteiro, Pct, Ppm};
        let campos: [Campo; 16] = [
            (
                Tela::Nc,
                "painel-p_ncs",
                |n| Some(n.ncs as f64),
                true,
                Inteiro,
            ),
            (
                Tela::Nc,
                "painel-p_pecas",
                |n| Some(f64::from(n.pecas)),
                true,
                Inteiro,
            ),
            (
                Tela::Nc,
                "painel-p_custo",
                |n| Some(n.custo),
                true,
                Dinheiro,
            ),
            (
                Tela::Cep,
                "painel-p_sinais",
                |n| Some(n.sinais as f64),
                true,
                Inteiro,
            ),
            (
                Tela::OitoD,
                "painel-p_8d_abertos",
                |n| Some(n.abertos_8d as f64),
                false,
                Inteiro,
            ),
            (
                Tela::OitoD,
                "painel-p_8d_encerrados",
                |n| Some(n.encerrados_8d as f64),
                false,
                Inteiro,
            ),
            (
                Tela::Producao,
                "painel-p_produzidas",
                |n| Some(f64::from(n.producao.produzidas)),
                false,
                Inteiro,
            ),
            (
                Tela::Producao,
                "painel-p_ppm",
                |n| n.producao.ppm(),
                true,
                Ppm,
            ),
            (
                Tela::Producao,
                "painel-p_refugo",
                |n| n.producao.refugo_pct(),
                true,
                Pct,
            ),
            (
                Tela::Producao,
                "painel-p_retrabalho",
                |n| n.producao.retrabalho_pct(),
                true,
                Pct,
            ),
            (
                Tela::Nc,
                "painel-p_reclamacoes",
                |n| Some(n.reclamacoes as f64),
                true,
                Inteiro,
            ),
            (
                Tela::Remessas,
                "painel-p_ppm_cliente",
                Numeros::ppm_cliente,
                true,
                Ppm,
            ),
            (
                Tela::Nc,
                "painel-p_ncs_fornecedor",
                |n| Some(n.ncs_fornecedor as f64),
                true,
                Inteiro,
            ),
            (
                Tela::Remessas,
                "painel-p_ppm_fornecedor",
                Numeros::ppm_fornecedor,
                true,
                Ppm,
            ),
            (
                Tela::Cep,
                "painel-p_menor_cpk",
                Numeros::menor_cpk,
                false,
                Indice,
            ),
            (
                Tela::Auditorias,
                CONFORMIDADE,
                |n| n.auditorias.pct(),
                false,
                Pct,
            ),
        ];
        let traco = || "–".to_string();
        campos
            .into_iter()
            .map(|(tela, chave, f, subir_e_ruim, formato)| {
                let v = f(&self.atual);
                let a = ant.map(f);
                let ambos = v.zip(a.flatten());
                // Para que lado é bom ir: no índice e na conformidade, subir; nos outros com
                // lado, descer.
                let bom = if formato == Indice || chave == CONFORMIDADE {
                    1.0
                } else if subir_e_ruim {
                    -1.0
                } else {
                    0.0
                };
                let lado = |x: f64| ambos.is_some_and(|(v, a)| (v - a) * bom * x > 1e-9);
                // Uma diferença que some no arredondamento é igual.
                let some = |d: &str| !d.chars().any(|c| ('1'..='9').contains(&c));
                LinhaPeriodo {
                    tela,
                    chave,
                    titulo: tx(chave),
                    valor: v.map_or_else(traco, |x| formato.valor(x)),
                    anterior: a.map(|a| a.map_or_else(traco, |x| formato.valor(x))),
                    variacao: a.map(|_| match ambos {
                        None => traco(),
                        Some((v, a)) if (v - a).abs() < 1e-9 => tx("painel-igual").to_string(),
                        Some((v, a)) => {
                            let d = formato.diferenca((v - a).abs());
                            if some(&d) {
                                tx("painel-igual").to_string()
                            } else {
                                format!("{}{d}", if v > a { "+" } else { "-" })
                            }
                        }
                    }),
                    piorou: lado(-1.0),
                    melhorou: lado(1.0),
                }
            })
            .collect()
    }

    /// A tabela da capacidade real: a característica, o posto, os subgrupos, o Cpk e o Ppk
    /// do período, o Cpk do anterior com a variação e o simulado. Com cada linha, se pede
    /// atenção (Cpk abaixo do mínimo ou em queda).
    pub fn tabela_capacidade(
        &self,
        postos: &[utsim_posto::Posto],
    ) -> (Vec<String>, Vec<(Vec<String>, bool)>) {
        let traco = || "–".to_string();
        let ant = self.anterior.as_ref().map(|(_, _, n)| n);
        let cab = [
            "painel-cap_caracteristica",
            "painel-cap_posto",
            "painel-cap_subgrupos",
            "painel-cap_cpk",
            "painel-cap_ppk",
            "painel-cap_cpk_anterior",
            "painel-p_variacao",
            "painel-cap_simulado",
        ];
        let linhas = self
            .atual
            .capacidade
            .iter()
            .map(|c| {
                let a = ant
                    .and_then(|n| n.capacidade.iter().find(|x| x.linha == c.linha))
                    .and_then(|x| x.cpk);
                let sim = self
                    .simulado
                    .iter()
                    .find(|(car, obj, _)| *car == c.caracteristica && *obj == c.objeto)
                    .or_else(|| {
                        let v: Vec<_> = self
                            .simulado
                            .iter()
                            .filter(|(car, _, _)| *car == c.caracteristica)
                            .collect();
                        (v.len() == 1).then(|| v[0])
                    })
                    .map(|x| x.2);
                let variacao = match (c.cpk, a) {
                    (Some(v), Some(a)) if (v - a).abs() < 0.005 => tx("painel-igual").to_string(),
                    (Some(v), Some(a)) if v > a => format!("+{}", indice(v - a)),
                    (Some(v), Some(a)) => format!("-{}", indice(a - v)),
                    _ => traco(),
                };
                let caiu = matches!((c.cpk, a), (Some(v), Some(a)) if v < a - 0.005);
                let baixo = c.cpk.is_some_and(|k| k < CPK_MINIMO);
                let posto = postos
                    .iter()
                    .find(|p| p.id == c.posto)
                    .map_or_else(|| c.posto.clone(), |p| p.nome.clone());
                let nome = if c.objeto.is_empty() {
                    c.caracteristica.clone()
                } else {
                    format!("{} ({})", c.caracteristica, c.objeto)
                };
                (
                    vec![
                        nome,
                        posto,
                        c.subgrupos.to_string(),
                        c.cpk.map_or_else(traco, indice),
                        c.ppk.map_or_else(traco, indice),
                        a.map_or_else(traco, indice),
                        variacao,
                        sim.map_or_else(traco, indice),
                    ],
                    baixo || caiu,
                )
            })
            .collect();
        (cab.iter().map(|k| tx(k).to_string()).collect(), linhas)
    }

    /// A tabela por cliente: o cabeçalho e as linhas (reclamações, peças, % das peças
    /// reclamadas, custo e respostas fora do prazo).
    pub fn tabela_clientes(&self) -> (Vec<String>, Vec<Vec<String>>) {
        let total: u32 = self.clientes.iter().map(|e| e.pecas).sum();
        let cab = [
            "painel-cliente",
            "painel-reclamacoes_col",
            "painel-pecas_col",
            "painel-pct_pecas",
            "painel-expedidas_col",
            "painel-ppm_col",
            "painel-custo_col",
            "painel-fora_do_prazo",
        ];
        let linhas = self
            .clientes
            .iter()
            .map(|e| {
                vec![
                    e.nome.clone(),
                    e.ncs.to_string(),
                    crate::producao::milhar(u64::from(e.pecas)),
                    pct(e.pecas, total),
                    entregues(e.entregues),
                    crate::producao::texto_ppm(e.ppm()),
                    dinheiro(e.custo),
                    e.fora_do_prazo.to_string(),
                ]
            })
            .collect();
        (cab.iter().map(|k| tx(k).to_string()).collect(), linhas)
    }

    /// A tabela por fornecedor: NC, lotes com NC, peças, % das peças e custo.
    pub fn tabela_fornecedores(&self) -> (Vec<String>, Vec<Vec<String>>) {
        let total: u32 = self.fornecedores.iter().map(|e| e.pecas).sum();
        let cab = [
            "painel-fornecedor",
            "painel-ncs_col",
            "painel-lotes_col",
            "painel-pecas_col",
            "painel-pct_pecas",
            "painel-recebidas_col",
            "painel-ppm_col",
            "painel-custo_col",
        ];
        let linhas = self
            .fornecedores
            .iter()
            .map(|e| {
                vec![
                    e.nome.clone(),
                    e.ncs.to_string(),
                    e.lotes.to_string(),
                    crate::producao::milhar(u64::from(e.pecas)),
                    pct(e.pecas, total),
                    entregues(e.entregues),
                    crate::producao::texto_ppm(e.ppm()),
                    dinheiro(e.custo),
                ]
            })
            .collect();
        (cab.iter().map(|k| tx(k).to_string()).collect(), linhas)
    }

    /// Os cartões da faixa "No período".
    pub fn cartoes(&self) -> Vec<Indicador> {
        self.linhas()
            .into_iter()
            .map(|l| {
                let mut detalhe = match (&l.anterior, &l.variacao) {
                    (Some(a), Some(v)) => fx("painel-p_anterior", &[("v", vx(a)), ("d", vx(v))]),
                    _ => tx("painel-p_sem_anterior").to_string(),
                };
                if l.tela == Tela::Cep {
                    detalhe = format!(
                        "{} · {detalhe}",
                        fx("painel-p_de_subgrupos", &[("n", vx(&self.atual.subgrupos))])
                    );
                }
                Indicador {
                    tela: l.tela,
                    titulo: l.titulo.into(),
                    valor: l.valor,
                    detalhe,
                    alerta: l.piorou,
                }
            })
            .collect()
    }
}

/// Um índice de capacidade com duas casas e a marca decimal da língua.
pub fn indice(x: f64) -> String {
    utsim_idiomas::marca_decimal(&format!("{:.2}", x + 0.0))
}

/// O Cpk da última simulação por característica e nó, para o lado do real.
pub fn simulados(app: &App) -> Vec<(String, String, f64)> {
    app.simulacao
        .trabalho
        .ok()
        .map(|r| {
            r.capacidades
                .iter()
                .filter_map(|c| {
                    c.capacidade
                        .as_ref()
                        .map(|k| (c.caracteristica.clone(), c.objeto.clone(), k.cpk.value))
                })
                .filter(|x| x.2.is_finite())
                .collect()
        })
        .unwrap_or_default()
}

/// A parte `p` de `total` em %, com uma casa.
/// As peças entregues (expedidas ou recebidas); sem remessa apontada, "–".
fn entregues(n: u64) -> String {
    if n == 0 {
        "–".into()
    } else {
        crate::producao::milhar(n)
    }
}

fn pct(p: u32, total: u32) -> String {
    if total == 0 {
        return "–".into();
    }
    crate::producao::texto_pct(Some(f64::from(p) / f64::from(total) * 100.0))
}

/// Um número do período, para a tela e para a tabela do relatório.
#[derive(Clone, Debug, PartialEq)]
pub struct LinhaPeriodo {
    pub tela: Tela,
    /// A chave do título, que diz qual número é.
    pub chave: &'static str,
    pub titulo: &'static str,
    pub valor: String,
    pub anterior: Option<String>,
    pub variacao: Option<String>,
    pub piorou: bool,
    /// O contrário de piorou, nos números que têm lado bom.
    pub melhorou: bool,
}

impl LinhaPeriodo {
    /// Sem número no período nem no anterior: não há o que mostrar.
    pub fn vazia(&self) -> bool {
        self.valor == "–" && self.anterior.as_deref().is_none_or(|a| a == "–")
    }
}

/// O nome dos arquivos do painel na pasta de relatórios da unidade (sem a extensão).
pub const ARQUIVO: &str = "painel_qualidade";

/// O painel como documento: os cartões lado a lado, o que pede ação num destaque, a
/// tabela com o valor, o detalhe e a situação de cada assunto e, por fim, o período
/// escolhido comparado com o anterior.
pub fn documento(
    cartoes: &[Indicador],
    periodo: &Comparativo,
    postos: &[utsim_posto::Posto],
    unidade: &str,
    data: &str,
) -> Document {
    let mut doc = Document {
        title: tx("painel-painel_da_qualidade").into(),
        subtitle: fx(
            "painel-subtitulo",
            &[("u", vx(&unidade)), ("d", vx(&crate::datas::dt(data)))],
        ),
        app: crate::TITULO.into(),
        ..Document::default()
    };
    doc.kpis(
        cartoes
            .iter()
            .map(|c| Kpi {
                label: c.titulo.clone(),
                value: c.valor.clone(),
                note: c.detalhe.clone(),
            })
            .collect(),
    );
    let alertas: Vec<String> = cartoes
        .iter()
        .filter(|c| c.alerta)
        .map(|c| format!("{}: {} ({})", c.titulo, c.valor, c.detalhe))
        .collect();
    if alertas.is_empty() {
        doc.callout(
            Tone::Ok,
            tx("painel-pede_acao"),
            tx("painel-nada_pede_acao"),
        );
    } else {
        doc.callout(Tone::Warn, tx("painel-pede_acao"), &alertas.join("; "));
    }
    doc.table(
        tx("painel-painel_da_qualidade"),
        &[
            tx("painel-assunto"),
            tx("painel-valor"),
            tx("painel-detalhe"),
            tx("painel-situacao"),
        ],
        cartoes
            .iter()
            .map(|c| {
                vec![
                    c.titulo.clone(),
                    c.valor.clone(),
                    c.detalhe.clone(),
                    tx(if c.alerta {
                        "painel-situacao_atencao"
                    } else {
                        "painel-situacao_em_dia"
                    })
                    .into(),
                ]
            })
            .collect(),
        &[3.0, 1.2, 4.0, 1.4],
    );
    let titulo = fx("painel-p_titulo", &[("p", vx(&periodo.texto()))]);
    doc.heading(&titulo);
    doc.kpis(
        periodo
            .cartoes()
            .into_iter()
            .map(|c| Kpi {
                label: c.titulo,
                value: c.valor,
                note: c.detalhe,
            })
            .collect(),
    );
    let piorou: Vec<&str> = periodo
        .linhas()
        .iter()
        .filter(|l| l.piorou)
        .map(|l| l.titulo)
        .collect();
    if periodo.anterior.is_some() {
        if piorou.is_empty() {
            doc.callout(
                Tone::Ok,
                tx("painel-p_comparacao"),
                tx("painel-p_nada_piorou"),
            );
        } else {
            doc.callout(
                Tone::Warn,
                tx("painel-p_comparacao"),
                &fx("painel-p_piorou", &[("l", vx(&piorou.join(", ")))]),
            );
        }
    }
    let traco = || "–".to_string();
    doc.table(
        &titulo,
        &[
            tx("painel-p_indicador"),
            tx("painel-p_no_periodo"),
            tx("painel-p_no_anterior"),
            tx("painel-p_variacao"),
        ],
        periodo
            .linhas()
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
    if !periodo.atual.capacidade.is_empty() {
        let (cab, linhas) = periodo.tabela_capacidade(postos);
        doc.table(
            tx("painel-capacidade_real"),
            &cab.iter().map(String::as_str).collect::<Vec<_>>(),
            linhas.into_iter().map(|(l, _)| l).collect(),
            &[2.0, 1.4, 0.9, 0.8, 0.8, 1.0, 0.9, 0.9],
        );
    }
    if !periodo.auditorias.postos.is_empty() {
        let (cab, linhas) = crate::auditorias::tabela_conformidade(&periodo.auditorias, postos);
        doc.table(
            tx("painel-auditorias_no_periodo"),
            &cab.iter().map(String::as_str).collect::<Vec<_>>(),
            linhas,
            &[2.0, 1.4, 1.4, 1.4, 1.4],
        );
    }
    let cartas: Vec<&crate::eficacia::SerieCap> = periodo
        .evolucao
        .iter()
        .filter(|c| c.com_indice().len() >= 2)
        .collect();
    if !cartas.is_empty() {
        doc.heading(&fx(
            "capacidade-ao_longo_do_periodo",
            &[("passo", vx(&periodo.passo.nome()))],
        ));
        doc.para(&fx(
            "capacidade-carta_dica",
            &[("m", vx(&indice(CPK_MINIMO)))],
        ));
        for c in cartas {
            doc.chart(c.carta());
        }
    }
    if !periodo.clientes.is_empty() {
        let (cab, linhas) = periodo.tabela_clientes();
        doc.table(
            tx("painel-por_cliente"),
            &cab.iter().map(String::as_str).collect::<Vec<_>>(),
            linhas,
            &[2.6, 1.2, 1.0, 1.1, 1.2, 1.0, 1.2, 1.2],
        );
    }
    if !periodo.fornecedores.is_empty() {
        let (cab, linhas) = periodo.tabela_fornecedores();
        doc.table(
            tx("painel-por_fornecedor"),
            &cab.iter().map(String::as_str).collect::<Vec<_>>(),
            linhas,
            &[2.6, 0.8, 0.9, 1.0, 1.1, 1.2, 1.0, 1.2],
        );
    }
    doc
}

/// Grava o painel em HTML e PDF nos relatórios da unidade e avisa onde ficou.
pub fn exportar(app: &mut App) -> bool {
    let cartoes = indicadores(app);
    let mut periodo = comparativo(&app.sessao, &app.painel, &util::hoje());
    periodo.simulado = simulados(app);
    let s = &mut app.sessao;
    let Some(u) = s.unidade.as_ref() else {
        return false;
    };
    let data = utsim_estudo::hoje();
    let doc = documento(&cartoes, &periodo, &u.postos(), &u.manifesto.nome, &data);
    let id = crate::identidade();
    let t = utsim_estudo::relatorio::modelo_do_app(&id);
    let emitido = format!("{}, {}", u.autor(), crate::datas::dt(&data));
    let pdf = utsim_estudo::relatorio::pdf(&doc, &t, &emitido);
    let html = utsim_estudo::relatorio::html(&doc, &t, &emitido);
    let r = u
        .gravar_relatorio(&format!("{ARQUIVO}.pdf"), &pdf)
        .and_then(|_| u.gravar_relatorio(&format!("{ARQUIVO}.html"), html.as_bytes()));
    match r {
        Ok(p) => {
            let pasta = p
                .parent()
                .map(|d| d.display().to_string())
                .unwrap_or_default();
            s.avisar(fx("painel-exportado_em", &[("p", vx(&pasta))]));
            true
        }
        Err(e) => {
            s.falhar(e.to_string());
            false
        }
    }
}

/// O que o clique no painel pede.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Acao {
    /// Abrir a tela do cartão.
    Ir(Tela),
    /// Gravar o painel em HTML e PDF.
    Exportar,
    /// Abrir a janela do relatório completo.
    Completo,
}

/// Desenha o painel e a faixa do período. Devolve o que foi pedido: a tela do cartão
/// clicado ou a exportação.
pub fn mostrar(
    ui: &mut egui::Ui,
    cartoes: &[Indicador],
    periodo: &Comparativo,
    estado: &mut EstadoPainel,
    postos: &[utsim_posto::Posto],
) -> Option<Acao> {
    let mut ir = None;
    ui.add_space(24.0);
    ui.horizontal(|ui| {
        titulo(ui, tx("painel-painel_da_qualidade"));
        if ui
            .small_button(tx("painel-exportar"))
            .on_hover_text(tx("painel-exportar_dica"))
            .clicked()
        {
            ir = Some(Acao::Exportar);
        }
        if ui
            .button(tx("completo-botao"))
            .on_hover_text(tx("completo-botao_dica"))
            .clicked()
        {
            ir = Some(Acao::Completo);
        }
    });
    ui.add_space(6.0);
    grade(ui, cartoes, &mut ir);

    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        titulo(ui, tx("painel-p_faixa"));
        escolher_periodo(ui, estado);
    });
    ui.weak(periodo.texto());
    ui.add_space(6.0);
    grade(ui, &periodo.cartoes(), &mut ir);
    if !periodo.atual.capacidade.is_empty() {
        ui.add_space(8.0);
        let (cab, linhas) = periodo.tabela_capacidade(postos);
        ui.vertical(|ui| {
            titulo(ui, tx("painel-capacidade_real"));
            egui::Grid::new("painel_capacidade")
                .striped(true)
                .spacing([14.0, 3.0])
                .show(ui, |ui| {
                    for c in &cab {
                        ui.strong(c);
                    }
                    ui.end_row();
                    for (l, atencao) in &linhas {
                        for (i, c) in l.iter().enumerate() {
                            if *atencao && (i == 3 || i == 6) {
                                ui.colored_label(AMBAR, c);
                            } else {
                                ui.label(c);
                            }
                        }
                        ui.end_row();
                    }
                });
            ui.weak(fx(
                "painel-capacidade_dica",
                &[("m", vx(&indice(CPK_MINIMO)))],
            ));
        });
    }
    if !periodo.auditorias.postos.is_empty() {
        ui.add_space(8.0);
        ui.vertical(|ui| {
            titulo(ui, tx("painel-auditorias_no_periodo"));
            crate::auditorias::grade_conformidade(
                ui,
                "painel_auditorias",
                &periodo.auditorias,
                postos,
            );
        });
    }
    if !periodo.clientes.is_empty() || !periodo.fornecedores.is_empty() {
        ui.add_space(8.0);
        ui.horizontal_top(|ui| {
            if !periodo.clientes.is_empty() {
                let (cab, linhas) = periodo.tabela_clientes();
                tabela(
                    ui,
                    "painel_clientes",
                    tx("painel-por_cliente"),
                    &cab,
                    &linhas,
                    Some(7),
                );
                ui.add_space(24.0);
            }
            if !periodo.fornecedores.is_empty() {
                let (cab, linhas) = periodo.tabela_fornecedores();
                tabela(
                    ui,
                    "painel_fornecedores",
                    tx("painel-por_fornecedor"),
                    &cab,
                    &linhas,
                    None,
                );
            }
        });
    }
    ir
}

/// O seletor do período: semana, mês, mês passado, tudo ou um intervalo de datas.
pub fn escolher_periodo(ui: &mut egui::Ui, estado: &mut EstadoPainel) {
    ui.horizontal_wrapped(|ui| {
        ui.label(tx("nc-periodo"));
        for (p, nome) in [
            (Periodo::Semana, tx("nc-esta_semana")),
            (Periodo::Mes, tx("nc-este_mes")),
            (Periodo::MesPassado, tx("nc-mes_passado")),
            (Periodo::Tudo, tx("nc-tudo")),
            (Periodo::Intervalo, tx("nc-intervalo")),
        ] {
            ui.selectable_value(&mut estado.periodo, p, nome);
        }
        if estado.periodo == Periodo::Intervalo {
            let rotulo = ui.label(tx("nc-de"));
            crate::datas::campo_data(ui, &mut estado.de, None, 100.0).labelled_by(rotulo.id);
            ui.label(tx("nc-ate"));
            let de = estado.de.clone();
            crate::datas::campo_data(ui, &mut estado.ate, Some(&de), 100.0);
        }
    });
}

/// Uma tabela pequena do período; a coluna `alerta`, quando passa de zero, sai em âmbar.
fn tabela(
    ui: &mut egui::Ui,
    id: &str,
    t: &str,
    cab: &[String],
    linhas: &[Vec<String>],
    alerta: Option<usize>,
) {
    ui.vertical(|ui| {
        titulo(ui, t);
        egui::Grid::new(id)
            .striped(true)
            .spacing([14.0, 3.0])
            .show(ui, |ui| {
                for c in cab {
                    ui.strong(c);
                }
                ui.end_row();
                for l in linhas {
                    for (i, c) in l.iter().enumerate() {
                        if Some(i) == alerta && c != "0" {
                            ui.colored_label(AMBAR, c);
                        } else {
                            ui.label(c);
                        }
                    }
                    ui.end_row();
                }
            });
    });
}

fn titulo(ui: &mut egui::Ui, t: &str) {
    ui.label(
        egui::RichText::new(t.to_uppercase())
            .size(12.0)
            .strong()
            .color(ui.visuals().weak_text_color()),
    );
}

/// Os cartões em linhas, com a largura repartida entre eles.
pub(crate) fn grade(ui: &mut egui::Ui, cartoes: &[Indicador], ir: &mut Option<Acao>) {
    let espaco = 10.0;
    let margem = 2.0 * 10.0 + 2.0;
    let largura = ui.available_width().max(200.0);
    let por_linha = (((largura + espaco) / (150.0 + margem + espaco)).floor() as usize).clamp(1, 6);
    let interna = (largura - espaco * (por_linha - 1) as f32) / por_linha as f32 - margem;
    for linha in cartoes.chunks(por_linha) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = espaco;
            for c in linha {
                if cartao(ui, c, interna).clicked() {
                    *ir = Some(Acao::Ir(c.tela));
                }
            }
        });
        ui.add_space(espaco);
    }
}

fn cartao(ui: &mut egui::Ui, c: &Indicador, largura: f32) -> egui::Response {
    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(largura);
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(&c.titulo)
                        .size(12.0)
                        .color(ui.visuals().weak_text_color()),
                );
                let valor = egui::RichText::new(&c.valor).size(22.0).strong();
                ui.label(if c.alerta { valor.color(AMBAR) } else { valor });
                let cor = if c.alerta {
                    AMBAR
                } else {
                    ui.visuals().weak_text_color()
                };
                ui.label(egui::RichText::new(&c.detalhe).size(11.5).color(cor));
            });
        })
        .response
        .interact(egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tx("painel-abrir_a_tela"))
}
