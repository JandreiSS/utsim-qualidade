//! O retrato da unidade na hora da ata: os cartões do painel, os documentos por revisar ou
//! aprovar e as ações em aberto, com a data em que foi tirado. Fica gravado na análise
//! crítica do mês ([`crate::analise::AnaliseCritica::retrato`]), e o relatório de um mês
//! passado mostra o que a reunião viu, e não o estado de hoje. A análise seguinte compara
//! as ações dos dois retratos ([`seguimento`]).
//!
//! Os textos ficam na língua em que o retrato foi tirado.

use serde::{Deserialize, Serialize};
use utsim_posto_ui::Sessao;

use crate::Tela;
use crate::acoes::{Acao, Onde, Tipo};
use crate::painel::Indicador;
use crate::texto::Nome;

/// Um cartão do painel, como estava.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cartao {
    #[serde(default)]
    pub titulo: String,
    #[serde(default)]
    pub valor: String,
    #[serde(default)]
    pub detalhe: String,
    #[serde(default)]
    pub alerta: bool,
}

/// Um documento por revisar ou aprovar.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DocumentoPendente {
    #[serde(default)]
    pub posto: String,
    #[serde(default)]
    pub documento: String,
    #[serde(default)]
    pub situacao: String,
}

/// Uma ação em aberto.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AcaoAberta {
    /// O 8D, a NC ou a auditoria de onde ela veio, o tipo e a posição na lista: o que a
    /// identifica de um mês para o outro, mesmo que o texto mude.
    #[serde(default)]
    pub registro: String,
    #[serde(default)]
    pub tipo: String,
    #[serde(default)]
    pub indice: usize,
    /// O tipo e o que fazer, por extenso.
    #[serde(default)]
    pub acao: String,
    #[serde(default)]
    pub responsavel: String,
    /// `AAAA-MM-DD`, ou vazio.
    #[serde(default)]
    pub prazo: String,
    #[serde(default)]
    pub origem: String,
}

impl AcaoAberta {
    fn de(a: &Acao) -> AcaoAberta {
        let (registro, indice) = match &a.onde {
            Onde::OitoD { id, indice } => (format!("8d:{id}"), *indice),
            Onde::Nc(id) => (format!("nc:{id}"), 0),
            Onde::Auditoria { id, indice } => (format!("auditoria:{id}"), *indice),
        };
        AcaoAberta {
            registro,
            tipo: match a.tipo {
                Tipo::Contencao => "contencao",
                Tipo::Corretiva => "corretiva",
                Tipo::Preventiva => "preventiva",
                Tipo::Disposicao => "disposicao",
                Tipo::Resposta => "resposta",
                Tipo::Auditoria => "auditoria",
            }
            .into(),
            indice,
            acao: format!("{}: {}", a.tipo.nome(), a.acao),
            responsavel: a.responsavel.clone(),
            prazo: a.prazo.clone(),
            origem: a.origem.clone(),
        }
    }

    fn mesma_lista(&self, b: &AcaoAberta) -> bool {
        self.registro == b.registro && self.tipo == b.tipo
    }
}

/// O estado da unidade num dia.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Retrato {
    /// O dia em que foi tirado (`AAAA-MM-DD`).
    #[serde(default)]
    pub em: String,
    #[serde(default)]
    pub cartoes: Vec<Cartao>,
    #[serde(default)]
    pub documentos: Vec<DocumentoPendente>,
    #[serde(default)]
    pub acoes: Vec<AcaoAberta>,
}

impl Retrato {
    /// Tira o retrato da unidade como ela está, com a data `em`.
    pub fn tirar(s: &Sessao, cartoes: &[Indicador], em: &str) -> Retrato {
        let postos = crate::comum::postos(s);
        Retrato {
            em: em.into(),
            cartoes: cartoes
                .iter()
                .map(|c| Cartao {
                    titulo: c.titulo.clone(),
                    valor: c.valor.clone(),
                    detalhe: c.detalhe.clone(),
                    alerta: c.alerta,
                })
                .collect(),
            documentos: crate::revisoes::lista_mestra(s)
                .into_iter()
                .filter(|l| l.situacao.pede_acao())
                .map(|l| DocumentoPendente {
                    posto: crate::revisoes::nome_na_lista(&postos, &l.posto),
                    documento: l.documento.nome().into(),
                    situacao: l.situacao.texto(),
                })
                .collect(),
            acoes: crate::acoes::da_unidade(s)
                .iter()
                .map(AcaoAberta::de)
                .collect(),
        }
    }

    /// Os cartões para o relatório do painel (a tela de cada um não conta ali).
    pub fn indicadores(&self) -> Vec<Indicador> {
        self.cartoes
            .iter()
            .map(|c| Indicador {
                tela: Tela::Analise,
                titulo: c.titulo.clone(),
                valor: c.valor.clone(),
                detalhe: c.detalhe.clone(),
                alerta: c.alerta,
            })
            .collect()
    }

    /// Quantas ações estavam em aberto e quantas já tinham passado do prazo naquele dia.
    pub fn contagem(&self) -> (usize, usize) {
        let atrasadas = self
            .acoes
            .iter()
            .filter(|a| crate::acoes::situacao(&a.prazo, &self.em).atrasada())
            .count();
        (self.acoes.len(), atrasadas)
    }
}

/// O que houve com as ações de um retrato até o seguinte.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seguimento {
    /// O mês da análise anterior e o dia do retrato dela.
    pub mes: String,
    pub em: String,
    /// Quantas estavam em aberto nela.
    pub antes: usize,
    /// As que não estão mais em aberto (feitas, encerradas ou tiradas).
    pub fechadas: Vec<AcaoAberta>,
    /// Quantas apareceram depois dela.
    pub novas: usize,
}

impl Seguimento {
    pub fn continuam(&self) -> usize {
        self.antes - self.fechadas.len()
    }
}

/// Compara as ações de dois retratos. A ação é a mesma quando está no mesmo registro, é do
/// mesmo tipo e tem o mesmo texto ou, se o texto mudou, a mesma posição.
pub fn seguimento(mes: &str, antes: &Retrato, agora: &Retrato) -> Seguimento {
    let mut livres: Vec<&AcaoAberta> = agora.acoes.iter().collect();
    let mut faltam: Vec<&AcaoAberta> = antes.acoes.iter().collect();
    // Primeiro pelo texto, para a posição não casar com outra ação quando uma foi tirada.
    for pelo_texto in [true, false] {
        faltam.retain(|a| {
            let achou = livres.iter().position(|b| {
                a.mesma_lista(b)
                    && if pelo_texto {
                        a.acao == b.acao
                    } else {
                        a.indice == b.indice
                    }
            });
            achou.map(|i| livres.remove(i)).is_none()
        });
    }
    Seguimento {
        mes: mes.into(),
        em: antes.em.clone(),
        antes: antes.acoes.len(),
        fechadas: faltam.into_iter().cloned().collect(),
        novas: livres.len(),
    }
}
