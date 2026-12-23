//! As auditorias de processo em camadas: cada posto com plano de controle é auditado pelo
//! operador, pelo líder e pelo gerente, cada camada na sua frequência. A lista de
//! verificação sai das linhas do plano de controle do posto (o controle é feito como o plano
//! diz, com o método, a frequência e a reação de cada uma). Cada item fica conforme, não
//! conforme ou não se aplica, e o item não conforme abre uma não conformidade. A agenda diz
//! quando cada camada audita cada posto, e o painel conta as atrasadas.

use eframe::egui;
use serde::{Deserialize, Serialize};
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};
use utsim_qualidade_core::amostragem::Plano;
use utsim_qualidade_core::planos::{INSPECAO, LinhaControle, LinhaInspecao};

use crate::acoes::{Situacao, situacao};
use crate::comum::{AMBAR, VERMELHO};
use crate::nc::{self, NaoConformidade, dias_de_data};
use crate::texto::{Texto, fx, tx, vx};

/// Coleção das auditorias feitas.
pub const COLECAO: &str = "auditorias";
/// Coleção das frequências por camada (um registro só, [`ID_FREQUENCIAS`]).
pub const FREQUENCIAS: &str = "auditoria_frequencias";
pub const ID_FREQUENCIAS: &str = "camadas";

/// Quem audita.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Camada {
    #[default]
    Operador,
    Lider,
    Gerente,
}

impl Camada {
    pub const TODAS: [Camada; 3] = [Camada::Operador, Camada::Lider, Camada::Gerente];

    pub fn nome(self) -> &'static str {
        match self {
            Camada::Operador => tx("auditorias-camada_operador"),
            Camada::Lider => tx("auditorias-camada_lider"),
            Camada::Gerente => tx("auditorias-camada_gerente"),
        }
    }
}

/// De quantos em quantos dias cada camada audita cada posto.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frequencias {
    pub operador: u32,
    pub lider: u32,
    pub gerente: u32,
}

impl Default for Frequencias {
    /// Todo dia, toda semana e todo mês.
    fn default() -> Self {
        Frequencias {
            operador: 1,
            lider: 7,
            gerente: 30,
        }
    }
}

impl Frequencias {
    pub fn dias(&self, c: Camada) -> u32 {
        match c {
            Camada::Operador => self.operador,
            Camada::Lider => self.lider,
            Camada::Gerente => self.gerente,
        }
        .max(1)
    }

    fn dias_mut(&mut self, c: Camada) -> &mut u32 {
        match c {
            Camada::Operador => &mut self.operador,
            Camada::Lider => &mut self.lider,
            Camada::Gerente => &mut self.gerente,
        }
    }
}

/// A resposta de um item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Resposta {
    #[default]
    Conforme,
    NaoConforme,
    NaoSeAplica,
}

impl Resposta {
    pub const TODAS: [Resposta; 3] = [
        Resposta::Conforme,
        Resposta::NaoConforme,
        Resposta::NaoSeAplica,
    ];

    pub fn nome(self) -> &'static str {
        match self {
            Resposta::Conforme => tx("auditorias-conforme"),
            Resposta::NaoConforme => tx("auditorias-nao_conforme"),
            Resposta::NaoSeAplica => tx("auditorias-nao_se_aplica"),
        }
    }
}

/// De que plano vem um item da lista de verificação.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoPlano {
    #[default]
    Controle,
    Inspecao,
}

impl DoPlano {
    pub fn e_controle(&self) -> bool {
        *self == DoPlano::Controle
    }
}

/// Um item da lista de verificação, tirado de uma linha do plano de controle ou do plano de
/// inspeção.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Item {
    /// Id da linha do plano (de controle ou de inspeção, conforme [`Item::plano`]).
    #[serde(default)]
    pub linha: String,
    /// O plano da linha (fora do arquivo quando é o de controle, como nas auditorias de
    /// antes).
    #[serde(default, skip_serializing_if = "DoPlano::e_controle")]
    pub plano: DoPlano,
    pub caracteristica: String,
    /// O que verificar (texto feito da linha na hora da auditoria).
    pub pergunta: String,
    /// A reação do plano, para o auditor conferir que o operador sabe o que fazer.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reacao: String,
    #[serde(default)]
    pub resposta: Resposta,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub observacao: String,
    /// A NC aberta a partir do item não conforme (id na coleção `nc`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub nc: String,
    /// Quem corrige o item não conforme, e até quando (`AAAA-MM-DD`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub responsavel: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prazo: String,
    /// O dia em que o item não conforme foi corrigido sem abrir NC (`AAAA-MM-DD`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub resolvido_em: String,
}

impl Item {
    /// O item está não conforme, sem NC e sem ter sido corrigido: é uma ação em aberto.
    pub fn pendente(&self) -> bool {
        self.resposta == Resposta::NaoConforme && self.nc.is_empty() && self.resolvido_em.is_empty()
    }

    /// O nome do item nas listas: a característica, ou o que se inspeciona com
    /// "(inspeção)".
    pub fn nome(&self) -> String {
        match self.plano {
            DoPlano::Controle => self.caracteristica.clone(),
            DoPlano::Inspecao => fx(
                "auditorias-item_inspecao",
                &[("c", vx(&self.caracteristica))],
            ),
        }
    }
}

/// Uma auditoria feita.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Auditoria {
    #[serde(default)]
    pub id: String,
    /// `AAAA-MM-DD`.
    pub data: String,
    pub posto: String,
    pub camada: Camada,
    #[serde(default)]
    pub auditor: String,
    /// Quem fazia a operação no posto durante a auditoria (fora do arquivo quando vazio;
    /// na camada do operador, de saída, o próprio auditor).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub operador: String,
    pub itens: Vec<Item>,
}

impl Auditoria {
    /// Quantos itens valem (fora os que não se aplicam) e quantos deles estão conformes.
    pub fn conformes(&self) -> (usize, usize) {
        let validos = self
            .itens
            .iter()
            .filter(|i| i.resposta != Resposta::NaoSeAplica);
        let n = validos.clone().count();
        let ok = validos.filter(|i| i.resposta == Resposta::Conforme).count();
        (ok, n)
    }

    pub fn reprovados(&self) -> usize {
        self.itens
            .iter()
            .filter(|i| i.resposta == Resposta::NaoConforme)
            .count()
    }
}

/// A lista de verificação de um posto: um item por linha do plano de controle dele.
pub fn lista_do_posto(linhas: &[LinhaControle], posto: &str) -> Vec<Item> {
    linhas
        .iter()
        .filter(|l| l.posto == posto)
        .map(|l| {
            let traco = |t: &str| {
                if t.trim().is_empty() {
                    "–".to_string()
                } else {
                    t.trim().to_string()
                }
            };
            Item {
                linha: l.id.clone(),
                caracteristica: l.caracteristica.clone(),
                pergunta: fx(
                    "auditorias-pergunta",
                    &[
                        ("c", vx(&l.caracteristica)),
                        ("m", vx(&traco(&l.metodo))),
                        ("f", vx(&traco(&l.frequencia))),
                        ("n", vx(&l.tamanho_amostra.max(1))),
                    ],
                ),
                reacao: l.reacao.trim().to_string(),
                ..Item::default()
            }
        })
        .collect()
}

/// Os itens do plano de inspeção de um posto: um por linha, que pergunta se a inspeção é
/// feita como o plano diz (como, quando, quem e a amostragem).
pub fn lista_de_inspecao(linhas: &[LinhaInspecao], posto: &str) -> Vec<Item> {
    let traco = |t: &str| {
        if t.trim().is_empty() {
            "–".to_string()
        } else {
            t.trim().to_string()
        }
    };
    linhas
        .iter()
        .filter(|l| l.posto == posto)
        .map(|l| Item {
            linha: l.id.clone(),
            plano: DoPlano::Inspecao,
            caracteristica: l.o_que.clone(),
            pergunta: fx(
                "auditorias-pergunta_inspecao",
                &[
                    ("o", vx(&l.o_que)),
                    ("como", vx(&traco(&l.como))),
                    ("quando", vx(&traco(&l.quando))),
                    ("quem", vx(&traco(&l.quem))),
                    ("a", vx(&amostra(l.amostragem))),
                ],
            ),
            ..Item::default()
        })
        .collect()
}

/// A amostragem de uma linha de inspeção por extenso ("–" sem plano).
fn amostra(p: Option<Plano>) -> String {
    match p {
        Some(Plano::Simples { n, c }) => fx("planos-n_c", &[("n", vx(&n)), ("c", vx(&c))]),
        Some(Plano::Duplo { n1, c1, r1, n2, c2 }) => fx(
            "planos-n1_c1_r1_n2_c2",
            &[
                ("n1", vx(&n1)),
                ("c1", vx(&c1)),
                ("r1", vx(&r1)),
                ("n2", vx(&n2)),
                ("c2", vx(&c2)),
            ],
        ),
        None => "–".into(),
    }
}

/// A lista de verificação completa de um posto: as linhas do plano de controle e, depois,
/// as do plano de inspeção.
pub fn lista_completa(
    controle: &[LinhaControle],
    inspecao: &[LinhaInspecao],
    posto: &str,
) -> Vec<Item> {
    let mut v = lista_do_posto(controle, posto);
    v.extend(lista_de_inspecao(inspecao, posto));
    v
}

/// As linhas do plano de inspeção da unidade.
pub fn linhas_de_inspecao(s: &Sessao) -> Vec<LinhaInspecao> {
    s.unidade
        .as_ref()
        .map(|u| u.estado().lista(INSPECAO))
        .unwrap_or_default()
}

/// Quando uma camada audita um posto: a última auditoria, a próxima e a situação.
#[derive(Clone, Debug, PartialEq)]
pub struct Devida {
    pub posto: String,
    pub camada: Camada,
    /// A data da última auditoria (vazia: nunca).
    pub ultima: String,
    /// A data da próxima: a última mais a frequência; nunca auditado, hoje.
    pub proxima: String,
    pub situacao: Situacao,
}

/// A agenda: para cada posto com plano de controle e cada camada, a próxima auditoria, das
/// atrasadas há mais tempo para as que vencem depois.
pub fn agenda(
    postos: &[String],
    auditorias: &[Auditoria],
    f: &Frequencias,
    hoje: &str,
) -> Vec<Devida> {
    let mut v = Vec::new();
    for p in postos {
        for c in Camada::TODAS {
            let ultima = auditorias
                .iter()
                .filter(|a| &a.posto == p && a.camada == c)
                .map(|a| a.data.clone())
                .max()
                .unwrap_or_default();
            let proxima = match dias_de_data(&ultima) {
                Some(d) => util::data_de_dias(d + i64::from(f.dias(c))),
                None => hoje.to_string(),
            };
            v.push(Devida {
                posto: p.clone(),
                camada: c,
                situacao: situacao(&proxima, hoje),
                ultima,
                proxima,
            });
        }
    }
    v.sort_by(|a, b| a.proxima.cmp(&b.proxima).then(a.posto.cmp(&b.posto)));
    v
}

/// As auditorias da unidade, da mais recente para a mais antiga.
pub fn da_unidade(s: &Sessao) -> Vec<Auditoria> {
    let mut v: Vec<Auditoria> = s
        .unidade
        .as_ref()
        .map(|u| u.estado().lista(COLECAO))
        .unwrap_or_default();
    v.sort_by(|a, b| b.data.cmp(&a.data).then(a.posto.cmp(&b.posto)));
    v
}

/// As frequências gravadas na unidade (ou as de costume).
pub fn frequencias(s: &Sessao) -> Frequencias {
    s.unidade
        .as_ref()
        .and_then(|u| u.estado().um(FREQUENCIAS, ID_FREQUENCIAS))
        .unwrap_or_default()
}

/// Os postos com alguma linha no plano de controle ou no de inspeção, na ordem do cadastro
/// de postos.
pub fn postos_com_plano(s: &Sessao) -> Vec<String> {
    let linhas = crate::cep::TelaCep::linhas(s);
    let inspecao = linhas_de_inspecao(s);
    let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
    postos
        .into_iter()
        .map(|p| p.id)
        .filter(|id| {
            linhas.iter().any(|l| &l.posto == id) || inspecao.iter().any(|l| &l.posto == id)
        })
        .collect()
}

/// A agenda da unidade em `hoje`.
pub fn agenda_da_unidade(s: &Sessao, hoje: &str) -> Vec<Devida> {
    agenda(&postos_com_plano(s), &da_unidade(s), &frequencias(s), hoje)
}

/// A NC de um item não conforme: o posto, a característica e o que o auditor viu.
pub fn nc_do_item(a: &Auditoria, item: &Item) -> NaoConformidade {
    let mut descricao = fx(
        "auditorias-nc_descricao",
        &[
            ("camada", vx(&a.camada.nome())),
            ("data", vx(&crate::datas::dt(&a.data))),
        ],
    );
    if !item.observacao.trim().is_empty() {
        descricao = format!("{descricao} {}", item.observacao.trim());
    }
    NaoConformidade {
        data: a.data.clone(),
        posto: a.posto.clone(),
        caracteristica: item.caracteristica.clone(),
        defeito: fx(
            match item.plano {
                DoPlano::Controle => "auditorias-nc_defeito",
                DoPlano::Inspecao => "auditorias-nc_defeito_inspecao",
            },
            &[("c", vx(&item.caracteristica))],
        ),
        descricao,
        quantidade: 1,
        responsavel: if item.responsavel.trim().is_empty() {
            a.auditor.clone()
        } else {
            item.responsavel.trim().to_string()
        },
        prazo: item.prazo.clone(),
        operador: a.operador.clone(),
        ..NaoConformidade::default()
    }
}

/// Abre a NC do item `i` da auditoria gravada `id` e liga o item a ela. Devolve o id da NC.
pub fn abrir_nc(s: &mut Sessao, id: &str, i: usize) -> Option<String> {
    let u = s.unidade.as_mut()?;
    let mut a: Auditoria = u.estado().um(COLECAO, id)?;
    let item = a.itens.get(i)?.clone();
    if !item.pendente() {
        return None;
    }
    let mut n = nc_do_item(&a, &item);
    n.autor = u.autor().to_string();
    let r = u.gravar(nc::COLECAO, "", &n);
    let nid = match r {
        Ok(x) => x,
        Err(e) => {
            s.falhar(e.to_string());
            return None;
        }
    };
    a.itens[i].nc = nid.clone();
    let r = u.gravar(COLECAO, id, &a).map(|_| ());
    s.resultado(r, tx("auditorias-nc_aberta"));
    Some(nid)
}

/// A conformidade de um conjunto de auditorias: quantas, e os itens conformes entre os que
/// valem (fora os que não se aplicam).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Taxa {
    pub auditorias: usize,
    pub conformes: usize,
    pub validos: usize,
}

impl Taxa {
    pub fn somar(&mut self, a: &Auditoria) {
        let (ok, n) = a.conformes();
        self.auditorias += 1;
        self.conformes += ok;
        self.validos += n;
    }

    /// Os itens conformes em % dos que valem (sem item que valha, nada).
    pub fn pct(&self) -> Option<f64> {
        (self.validos > 0).then(|| 100.0 * self.conformes as f64 / self.validos as f64)
    }

    /// "92,3 % (4 auditorias)", ou "–" sem auditoria.
    pub fn texto(&self) -> String {
        if self.auditorias == 0 {
            return "–".into();
        }
        fx(
            "auditorias-taxa",
            &[
                ("p", vx(&crate::producao::texto_pct(self.pct()))),
                ("n", vx(&self.auditorias)),
            ],
        )
    }

    /// Abaixo de 100 %: algum item não conforme.
    pub fn alerta(&self) -> bool {
        self.conformes < self.validos
    }
}

/// A conformidade de um posto por camada e no todo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TaxaPosto {
    /// Id do posto (vazio no total da unidade).
    pub posto: String,
    /// Na ordem de [`Camada::TODAS`].
    pub camadas: [Taxa; 3],
    pub total: Taxa,
}

impl TaxaPosto {
    fn somar(&mut self, a: &Auditoria) {
        let i = Camada::TODAS
            .iter()
            .position(|c| *c == a.camada)
            .unwrap_or(0);
        self.camadas[i].somar(a);
        self.total.somar(a);
    }
}

/// A conformidade das auditorias de um período, por posto e por camada.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Conformidade {
    /// Da menor conformidade para a maior.
    pub postos: Vec<TaxaPosto>,
    /// A unidade inteira.
    pub total: TaxaPosto,
}

/// As auditorias com data entre `de` e `ate` (inclusivos; vazio fica aberto).
pub fn no_periodo(auditorias: &[Auditoria], de: &str, ate: &str) -> Vec<Auditoria> {
    auditorias
        .iter()
        .filter(|a| {
            (de.is_empty() || a.data.as_str() >= de) && (ate.is_empty() || a.data.as_str() <= ate)
        })
        .cloned()
        .collect()
}

/// A conformidade das auditorias feitas entre `de` e `ate`.
pub fn conformidade(auditorias: &[Auditoria], de: &str, ate: &str) -> Conformidade {
    let mut c = Conformidade::default();
    for a in no_periodo(auditorias, de, ate) {
        match c.postos.iter_mut().find(|p| p.posto == a.posto) {
            Some(p) => p.somar(&a),
            None => {
                let mut p = TaxaPosto {
                    posto: a.posto.clone(),
                    ..TaxaPosto::default()
                };
                p.somar(&a);
                c.postos.push(p);
            }
        }
        c.total.somar(&a);
    }
    c.postos.sort_by(|a, b| {
        a.total
            .pct()
            .unwrap_or(101.0)
            .total_cmp(&b.total.pct().unwrap_or(101.0))
            .then(a.posto.cmp(&b.posto))
    });
    c
}

/// Os itens não conformes que ainda não abriram NC nem foram corrigidos: a auditoria e o
/// índice do item, da mais antiga para a mais recente.
pub fn sem_nc(auditorias: &[Auditoria]) -> Vec<(Auditoria, usize)> {
    let mut v: Vec<(Auditoria, usize)> = auditorias
        .iter()
        .flat_map(|a| {
            a.itens
                .iter()
                .enumerate()
                .filter(|(_, i)| i.pendente())
                .map(move |(k, _)| (a.clone(), k))
        })
        .collect();
    v.sort_by(|a, b| a.0.data.cmp(&b.0.data).then(a.1.cmp(&b.1)));
    v
}

/// O cabeçalho e as linhas da conformidade por posto e camada (o total por último).
pub fn tabela_conformidade(c: &Conformidade, postos: &[Posto]) -> (Vec<String>, Vec<Vec<String>>) {
    let mut cab = vec![tx("auditorias-posto").to_string()];
    cab.extend(Camada::TODAS.iter().map(|c| c.nome().to_string()));
    cab.push(tx("auditorias-total").into());
    let linha = |nome: String, p: &TaxaPosto| {
        let mut l = vec![nome];
        l.extend(p.camadas.iter().map(Taxa::texto));
        l.push(p.total.texto());
        l
    };
    let mut linhas: Vec<Vec<String>> = c
        .postos
        .iter()
        .map(|p| linha(nome_do_posto(postos, &p.posto), p))
        .collect();
    if c.postos.len() > 1 {
        linhas.push(linha(tx("auditorias-unidade").into(), &c.total));
    }
    (cab, linhas)
}

/// A conformidade por posto e camada numa grade, com o que ficou abaixo de 100 % em âmbar.
pub fn grade_conformidade(ui: &mut egui::Ui, id: &str, c: &Conformidade, postos: &[Posto]) {
    let (cab, linhas) = tabela_conformidade(c, postos);
    let mut taxas: Vec<&TaxaPosto> = c.postos.iter().collect();
    if c.postos.len() > 1 {
        taxas.push(&c.total);
    }
    egui::Grid::new(id)
        .striped(true)
        .spacing([14.0, 4.0])
        .show(ui, |ui| {
            for t in &cab {
                ui.strong(t);
            }
            ui.end_row();
            for (l, p) in linhas.iter().zip(&taxas) {
                ui.label(&l[0]);
                let todas = p.camadas.iter().chain(std::iter::once(&p.total));
                for (texto, t) in l[1..].iter().zip(todas) {
                    if t.alerta() {
                        ui.colored_label(AMBAR, texto);
                    } else {
                        ui.label(texto);
                    }
                }
                ui.end_row();
            }
        });
}

/// O relatório das auditorias em camadas no período `de`..`ate`: os números, a conformidade
/// por posto e camada, a agenda em `hoje`, as auditorias feitas e os itens não conformes.
pub fn documento(
    auditorias: &[Auditoria],
    agenda: &[Devida],
    postos: &[Posto],
    de: &str,
    ate: &str,
    unidade: &str,
    data: &str,
) -> utsim_ferramentas::relatorios::Document {
    use utsim_ferramentas::relatorios::{Document, Kpi, Tone};
    let periodo = nc::texto_periodo(de, ate);
    let mut doc = Document {
        title: tx("auditorias-titulo").into(),
        subtitle: fx(
            "auditorias-relatorio_subtitulo",
            &[
                ("u", vx(&unidade)),
                ("p", vx(&periodo)),
                ("d", vx(&crate::datas::dt(data))),
            ],
        ),
        app: crate::TITULO.into(),
        ..Document::default()
    };
    let feitas = no_periodo(auditorias, de, ate);
    let c = conformidade(auditorias, de, ate);
    let reprovados: Vec<(Auditoria, usize)> = feitas
        .iter()
        .flat_map(|a| {
            a.itens
                .iter()
                .enumerate()
                .filter(|(_, i)| i.resposta == Resposta::NaoConforme)
                .map(move |(k, _)| (a.clone(), k))
        })
        .collect();
    let sem = reprovados
        .iter()
        .filter(|(a, k)| a.itens[*k].pendente())
        .count();
    let atrasadas = agenda.iter().filter(|d| d.situacao.atrasada()).count();
    doc.kpis(vec![
        Kpi {
            label: tx("auditorias-k_feitas").into(),
            value: feitas.len().to_string(),
            note: periodo.clone(),
        },
        Kpi {
            label: tx("auditorias-k_conformidade").into(),
            value: crate::producao::texto_pct(c.total.total.pct()),
            note: fx(
                "auditorias-conformes_de",
                &[
                    ("c", vx(&c.total.total.conformes)),
                    ("n", vx(&c.total.total.validos)),
                ],
            ),
        },
        Kpi {
            label: tx("auditorias-itens_nao_conformes").into(),
            value: reprovados.len().to_string(),
            note: fx("auditorias-k_sem_nc", &[("n", vx(&sem))]),
        },
        Kpi {
            label: tx("auditorias-k_atrasadas").into(),
            value: atrasadas.to_string(),
            note: fx("auditorias-k_previstas", &[("n", vx(&agenda.len()))]),
        },
    ]);
    if sem > 0 || atrasadas > 0 {
        doc.callout(
            Tone::Warn,
            tx("auditorias-pede_atencao"),
            &fx(
                "auditorias-pede_atencao_texto",
                &[("s", vx(&sem)), ("a", vx(&atrasadas))],
            ),
        );
    } else if !feitas.is_empty() {
        doc.callout(
            Tone::Ok,
            tx("auditorias-em_dia"),
            tx("auditorias-em_dia_texto"),
        );
    }
    if !c.postos.is_empty() {
        let (cab, linhas) = tabela_conformidade(&c, postos);
        doc.heading(tx("auditorias-conformidade_por_posto"));
        doc.table(
            tx("auditorias-conformidade_por_posto"),
            &cab.iter().map(String::as_str).collect::<Vec<_>>(),
            linhas,
            &[2.0, 1.4, 1.4, 1.4, 1.4],
        );
    }
    if !agenda.is_empty() {
        doc.heading(tx("auditorias-agenda"));
        doc.table(
            tx("auditorias-agenda"),
            &[
                tx("auditorias-posto"),
                tx("auditorias-camada"),
                tx("auditorias-ultima"),
                tx("auditorias-proxima"),
                tx("auditorias-situacao"),
            ],
            agenda
                .iter()
                .map(|d| {
                    vec![
                        nome_do_posto(postos, &d.posto),
                        d.camada.nome().into(),
                        if d.ultima.is_empty() {
                            tx("auditorias-nunca").into()
                        } else {
                            crate::datas::dt(&d.ultima)
                        },
                        crate::datas::dt(&d.proxima),
                        d.situacao.texto(),
                    ]
                })
                .collect(),
            &[2.0, 1.2, 1.2, 1.2, 1.4],
        );
    }
    if !feitas.is_empty() {
        doc.heading(tx("auditorias-feitas"));
        doc.table(
            tx("auditorias-feitas"),
            &[
                tx("auditorias-data"),
                tx("auditorias-posto"),
                tx("auditorias-camada"),
                tx("auditorias-auditor"),
                tx("auditorias-resultado"),
            ],
            feitas
                .iter()
                .map(|a| {
                    let (ok, n) = a.conformes();
                    vec![
                        crate::datas::dt(&a.data),
                        nome_do_posto(postos, &a.posto),
                        a.camada.nome().into(),
                        a.auditor.clone(),
                        fx("auditorias-conformes_de", &[("c", vx(&ok)), ("n", vx(&n))]),
                    ]
                })
                .collect(),
            &[1.1, 2.0, 1.1, 1.4, 1.4],
        );
    }
    if !reprovados.is_empty() {
        doc.heading(tx("auditorias-itens_nao_conformes"));
        doc.table(
            tx("auditorias-itens_nao_conformes"),
            &[
                tx("auditorias-data"),
                tx("auditorias-posto"),
                tx("auditorias-camada"),
                tx("auditorias-item"),
                tx("auditorias-observacao"),
                tx("auditorias-nc"),
            ],
            reprovados
                .iter()
                .map(|(a, k)| {
                    let i = &a.itens[*k];
                    vec![
                        crate::datas::dt(&a.data),
                        nome_do_posto(postos, &a.posto),
                        a.camada.nome().into(),
                        i.nome(),
                        i.observacao.clone(),
                        if !i.nc.is_empty() {
                            tx("auditorias-com_nc").into()
                        } else if i.pendente() {
                            tx("auditorias-sem_nc").into()
                        } else {
                            fx(
                                "auditorias-resolvido",
                                &[("d", vx(&crate::datas::dt(&i.resolvido_em)))],
                            )
                        },
                    ]
                })
                .collect(),
            &[1.1, 1.6, 1.0, 1.4, 2.4, 0.9],
        );
    }
    doc
}

/// O nome do arquivo do relatório (sem extensão), em `relatorios/`.
pub const ARQUIVO: &str = "auditorias_camadas";

/// Grava o relatório das auditorias do período em HTML e PDF e avisa onde ficou.
pub fn exportar(s: &mut Sessao, p: &crate::painel::EstadoPainel) -> bool {
    let hoje = util::hoje();
    let (de, ate) = nc::limites_do_periodo(p.periodo, &hoje, &p.de, &p.ate);
    let auditorias = da_unidade(s);
    let ag = agenda_da_unidade(s, &hoje);
    let Some(u) = s.unidade.as_ref() else {
        return false;
    };
    let data = utsim_estudo::hoje();
    let doc = documento(
        &auditorias,
        &ag,
        &u.postos(),
        &de,
        &ate,
        &u.manifesto.nome,
        &data,
    );
    let t = utsim_estudo::relatorio::modelo_do_app(&crate::identidade());
    let emitido = format!("{}, {}", u.autor(), crate::datas::dt(&data));
    let pdf = utsim_estudo::relatorio::pdf(&doc, &t, &emitido);
    let html = utsim_estudo::relatorio::html(&doc, &t, &emitido);
    let g = u
        .gravar_relatorio(&format!("{ARQUIVO}.pdf"), &pdf)
        .and_then(|_| u.gravar_relatorio(&format!("{ARQUIVO}.html"), html.as_bytes()));
    match g {
        Ok(c) => {
            s.avisar(fx(
                "auditorias-gravado",
                &[("p", vx(&c.with_extension("pdf").display()))],
            ));
            true
        }
        Err(e) => {
            s.falhar(e.to_string());
            false
        }
    }
}

fn nome_do_posto(postos: &[Posto], id: &str) -> String {
    postos
        .iter()
        .find(|p| p.id == id)
        .map_or_else(|| id.to_string(), |p| p.nome.clone())
}

/// O que a tela pede ao app.
#[derive(Clone, Debug, PartialEq)]
pub enum Ir {
    /// Abrir a NC no formulário.
    Nc(String),
}

#[derive(Default)]
pub struct TelaAuditorias {
    /// A auditoria em preenchimento (id vazio: nova).
    pub aberta: Option<Auditoria>,
    /// As frequências na tela, antes de gravar.
    pub frequencias: Option<Frequencias>,
    /// O período da conformidade e do relatório (de saída, este mês).
    pub periodo: crate::painel::EstadoPainel,
    /// A auditoria gravada que está sendo aprovada, e o PIN (nunca gravado).
    pub aprovando: Option<String>,
    pub pin: String,
}

impl TelaAuditorias {
    /// Aprova a auditoria [`Self::aprovando`] em nome de quem está com a unidade aberta,
    /// que não pode ser o auditor dela.
    pub fn aprovar(&mut self, s: &mut Sessao) -> bool {
        let pin = std::mem::take(&mut self.pin);
        let Some(id) = self.aprovando.clone() else {
            return false;
        };
        let Some(a) = da_unidade(s).into_iter().find(|a| a.id == id) else {
            return false;
        };
        match crate::aprovadores::aprovar(
            s,
            crate::aprovadores::Doc::Auditoria,
            &id,
            &a.auditor,
            &pin,
        ) {
            Ok(x) => {
                s.avisar(crate::aprovadores::texto(&x));
                self.aprovando = None;
                true
            }
            Err(e) => {
                s.falhar(e);
                false
            }
        }
    }

    /// Começa a auditoria de hoje de uma camada num posto, com a lista do plano.
    pub fn auditar(&mut self, s: &Sessao, posto: &str, camada: Camada) {
        let linhas = crate::cep::TelaCep::linhas(s);
        let inspecao = linhas_de_inspecao(s);
        let auditor = s
            .unidade
            .as_ref()
            .map(|u| u.autor().to_string())
            .unwrap_or_default();
        self.aberta = Some(Auditoria {
            data: util::hoje(),
            posto: posto.to_string(),
            camada,
            operador: if camada == Camada::Operador {
                auditor.clone()
            } else {
                String::new()
            },
            auditor,
            itens: lista_completa(&linhas, &inspecao, posto),
            ..Auditoria::default()
        });
    }

    /// Grava a auditoria aberta. Devolve se gravou.
    pub fn gravar(&mut self, s: &mut Sessao) -> bool {
        let Some(a) = self.aberta.as_mut() else {
            return false;
        };
        a.data = a.data.trim().to_string();
        if dias_de_data(&a.data).is_none() {
            s.falhar(tx("auditorias-data_invalida"));
            return false;
        }
        for i in a.itens.iter_mut().filter(|i| i.pendente()) {
            i.prazo = i.prazo.trim().to_string();
            if !i.prazo.is_empty() && dias_de_data(&i.prazo).is_none() {
                s.falhar(tx("auditorias-data_invalida"));
                return false;
            }
        }
        if a.itens.is_empty() {
            s.falhar(tx("auditorias-sem_itens"));
            return false;
        }
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let a = a.clone();
        let r = u.gravar(COLECAO, &a.id, &a).map(|_| ());
        let ok = r.is_ok();
        let msg = if a.reprovados() == 0 {
            tx("auditorias-gravada").to_string()
        } else {
            fx(
                "auditorias-gravada_com_reprovados",
                &[("n", vx(&a.reprovados()))],
            )
        };
        s.resultado(r, &msg);
        if ok {
            self.aberta = None;
        }
        ok
    }

    /// Grava as frequências da tela.
    pub fn gravar_frequencias(&mut self, s: &mut Sessao) -> bool {
        let Some(f) = self.frequencias else {
            return false;
        };
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let r = u.gravar(FREQUENCIAS, ID_FREQUENCIAS, &f).map(|_| ());
        let ok = r.is_ok();
        s.resultado(r, tx("auditorias-frequencias_gravadas"));
        if ok {
            self.frequencias = None;
        }
        ok
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) -> Option<Ir> {
        s.unidade.as_ref()?;
        crate::comum::cabecalho(
            ui,
            tx("auditorias-titulo"),
            tx("auditorias-explicacao"),
            None,
        );
        let hoje = util::hoje();
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let com_plano = postos_com_plano(s);
        if com_plano.is_empty() {
            crate::comum::primeiro_passo_em(
                ui,
                tx("auditorias-primeiro_passo"),
                &[(crate::app::Tela::Planos, tx("app-planos"))],
            );
            return None;
        }
        let mut ir = None;

        // As frequências por camada.
        let gravadas = frequencias(s);
        let f = self.frequencias.get_or_insert(gravadas);
        ui.horizontal_wrapped(|ui| {
            ui.label(tx("auditorias-frequencias"));
            for c in Camada::TODAS {
                let rotulo = ui.label(c.nome());
                ui.add(
                    egui::DragValue::new(f.dias_mut(c))
                        .range(1..=365)
                        .custom_formatter(|v, _| fx("auditorias-n_dias", &[("n", vx(&(v as u32)))]))
                        .custom_parser(|t| {
                            t.chars()
                                .filter(char::is_ascii_digit)
                                .collect::<String>()
                                .parse::<f64>()
                                .ok()
                        }),
                )
                .labelled_by(rotulo.id);
            }
        });
        let mudou = self.frequencias.is_some_and(|f| {
            (f.operador, f.lider, f.gerente)
                != (gravadas.operador, gravadas.lider, gravadas.gerente)
        });
        if mudou && ui.button(tx("auditorias-gravar_frequencias")).clicked() {
            self.gravar_frequencias(s);
        }
        ui.add_space(8.0);

        // A auditoria em preenchimento.
        if self.aberta.is_some() {
            self.formulario(ui, s, &postos);
            ui.add_space(8.0);
        }

        // A agenda.
        let auditorias = da_unidade(s);
        let ag = agenda(&com_plano, &auditorias, &frequencias(s), &hoje);
        let atrasadas = ag.iter().filter(|d| d.situacao.atrasada()).count();
        ui.horizontal(|ui| {
            ui.strong(tx("auditorias-agenda"));
            if atrasadas > 0 {
                ui.colored_label(
                    AMBAR,
                    fx("auditorias-atrasadas_n", &[("n", vx(&atrasadas))]),
                );
            }
        });
        let mut auditar = None;
        egui::Grid::new("auditorias_agenda")
            .striped(true)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    tx("auditorias-posto"),
                    tx("auditorias-camada"),
                    tx("auditorias-ultima"),
                    tx("auditorias-proxima"),
                    tx("auditorias-situacao"),
                    "",
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for d in &ag {
                    ui.label(nome_do_posto(&postos, &d.posto));
                    ui.label(d.camada.nome());
                    ui.label(if d.ultima.is_empty() {
                        tx("auditorias-nunca").to_string()
                    } else {
                        crate::datas::dt(&d.ultima)
                    });
                    ui.label(crate::datas::dt(&d.proxima));
                    match d.situacao {
                        Situacao::Atrasada(_) => {
                            ui.colored_label(AMBAR, d.situacao.texto());
                        }
                        _ => {
                            ui.label(d.situacao.texto());
                        }
                    }
                    if ui
                        .add_enabled(
                            self.aberta.is_none(),
                            egui::Button::new(tx("auditorias-auditar")),
                        )
                        .clicked()
                    {
                        auditar = Some((d.posto.clone(), d.camada));
                    }
                    ui.end_row();
                }
            });
        if let Some((p, c)) = auditar {
            self.auditar(s, &p, c);
        }
        ui.add_space(8.0);

        // As auditorias feitas e os itens não conformes.
        if auditorias.is_empty() {
            return ir;
        }

        // A conformidade no período, por posto e camada, e o relatório.
        ui.horizontal(|ui| {
            ui.strong(tx("auditorias-conformidade_por_posto"));
            if ui.button(tx("auditorias-exportar")).clicked() {
                let p = self.periodo.clone();
                exportar(s, &p);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tx("nc-periodo"));
            for (p, nome) in [
                (nc::Periodo::Semana, tx("nc-esta_semana")),
                (nc::Periodo::Mes, tx("nc-este_mes")),
                (nc::Periodo::MesPassado, tx("nc-mes_passado")),
                (nc::Periodo::Tudo, tx("nc-tudo")),
                (nc::Periodo::Intervalo, tx("nc-intervalo")),
            ] {
                ui.selectable_value(&mut self.periodo.periodo, p, nome);
            }
            if self.periodo.periodo == nc::Periodo::Intervalo {
                let rotulo = ui.label(tx("nc-de"));
                crate::datas::campo_data(ui, &mut self.periodo.de, None, 100.0)
                    .labelled_by(rotulo.id);
                ui.label(tx("nc-ate"));
                let de = self.periodo.de.clone();
                crate::datas::campo_data(ui, &mut self.periodo.ate, Some(&de), 100.0);
            }
        });
        let (de, ate) = nc::limites_do_periodo(
            self.periodo.periodo,
            &hoje,
            &self.periodo.de,
            &self.periodo.ate,
        );
        ui.weak(nc::texto_periodo(&de, &ate));
        let c = conformidade(&auditorias, &de, &ate);
        if c.postos.is_empty() {
            ui.weak(tx("auditorias-nenhuma_no_periodo"));
        } else {
            grade_conformidade(ui, "auditorias_conformidade", &c, &postos);
        }
        ui.add_space(8.0);
        ui.strong(tx("auditorias-feitas"));
        let mut editar = None;
        egui::Grid::new("auditorias_feitas")
            .striped(true)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    "",
                    tx("auditorias-data"),
                    tx("auditorias-posto"),
                    tx("auditorias-camada"),
                    tx("auditorias-auditor"),
                    tx("auditorias-resultado"),
                    tx("auditorias-aprovacao"),
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for a in &auditorias {
                    if ui
                        .add_enabled(
                            self.aberta.is_none(),
                            egui::Button::new(tx("auditorias-editar")).small(),
                        )
                        .clicked()
                    {
                        editar = Some(a.clone());
                    }
                    ui.label(crate::datas::dt(&a.data));
                    ui.label(nome_do_posto(&postos, &a.posto));
                    ui.label(a.camada.nome());
                    ui.label(&a.auditor);
                    let (ok, n) = a.conformes();
                    let t = fx("auditorias-conformes_de", &[("c", vx(&ok)), ("n", vx(&n))]);
                    if ok < n {
                        ui.colored_label(AMBAR, t);
                    } else {
                        ui.label(t);
                    }
                    match crate::aprovadores::aprovacao(
                        s,
                        crate::aprovadores::Doc::Auditoria,
                        &a.id,
                    ) {
                        Some(x) => {
                            ui.label(crate::aprovadores::texto(&x));
                        }
                        None => {
                            if ui.small_button(tx("auditorias-aprovar")).clicked() {
                                self.aprovando = Some(a.id.clone());
                                self.pin.clear();
                            }
                        }
                    }
                    ui.end_row();
                }
            });
        if let Some(a) = editar {
            self.aberta = Some(a);
        }
        if let Some(id) = self.aprovando.clone() {
            let a = auditorias.iter().find(|a| a.id == id);
            ui.horizontal(|ui| {
                if let Some(a) = a {
                    ui.label(fx(
                        "auditorias-aprovando",
                        &[
                            ("d", vx(&crate::datas::dt(&a.data))),
                            ("p", vx(&nome_do_posto(&postos, &a.posto))),
                        ],
                    ));
                }
                if ui
                    .small_button(tx("auditorias-cancelar_aprovacao"))
                    .clicked()
                {
                    self.aprovando = None;
                }
            });
            if crate::aprovadores::pin_ui(
                ui,
                &crate::aprovadores::autor(s),
                &mut self.pin,
                "aud_pin",
            ) {
                self.aprovar(s);
            }
        }

        let reprovados: Vec<(&Auditoria, usize, &Item)> = auditorias
            .iter()
            .flat_map(|a| {
                a.itens
                    .iter()
                    .enumerate()
                    .filter(|(_, i)| i.resposta == Resposta::NaoConforme)
                    .map(move |(k, i)| (a, k, i))
            })
            .collect();
        if !reprovados.is_empty() {
            let quals = crate::qualificacoes::da_unidade(s);
            ui.add_space(8.0);
            ui.strong(tx("auditorias-itens_nao_conformes"));
            let mut abrir = None;
            egui::Grid::new("auditorias_reprovados")
                .striped(true)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    for c in [
                        tx("auditorias-data"),
                        tx("auditorias-posto"),
                        tx("auditorias-item"),
                        tx("auditorias-observacao"),
                        tx("auditorias-operador"),
                        "",
                    ] {
                        ui.strong(c);
                    }
                    ui.end_row();
                    for (a, k, i) in &reprovados {
                        ui.label(crate::datas::dt(&a.data));
                        ui.label(nome_do_posto(&postos, &a.posto));
                        ui.colored_label(VERMELHO, i.nome());
                        ui.label(&i.observacao);
                        if a.operador.trim().is_empty() || i.linha.is_empty() {
                            ui.label("");
                        } else {
                            let e = crate::qualificacoes::estado(
                                &quals,
                                &a.operador,
                                i.plano,
                                &i.linha,
                                &a.data,
                            );
                            crate::qualificacoes::rotulo_quem_fez(ui, &e, a.operador.trim());
                        }
                        if i.pendente() {
                            if ui
                                .button(tx("auditorias-abrir_nc"))
                                .on_hover_text(tx("auditorias-abrir_nc_dica"))
                                .clicked()
                            {
                                abrir = Some((a.id.clone(), *k));
                            }
                        } else if i.nc.is_empty() {
                            ui.label(fx(
                                "auditorias-resolvido",
                                &[("d", vx(&crate::datas::dt(&i.resolvido_em)))],
                            ));
                        } else if ui.button(tx("auditorias-ver_nc")).clicked() {
                            ir = Some(Ir::Nc(i.nc.clone()));
                        }
                        ui.end_row();
                    }
                });
            if let Some((id, k)) = abrir
                && let Some(n) = abrir_nc(s, &id, k)
            {
                ir = Some(Ir::Nc(n));
            }
        }
        ir
    }

    fn formulario(&mut self, ui: &mut egui::Ui, s: &mut Sessao, postos: &[Posto]) {
        let mut gravar = false;
        let mut cancelar = false;
        let mut remover = false;
        let quals = crate::qualificacoes::da_unidade(s);
        let Some(a) = self.aberta.as_mut() else {
            return;
        };
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(fx(
                "auditorias-auditoria_de",
                &[
                    ("camada", vx(&a.camada.nome())),
                    ("posto", vx(&nome_do_posto(postos, &a.posto))),
                ],
            ));
            ui.horizontal(|ui| {
                let rotulo = ui.label(tx("auditorias-data"));
                crate::datas::campo_data(ui, &mut a.data, None, 100.0).labelled_by(rotulo.id);
                let rotulo = ui.label(tx("auditorias-auditor"));
                ui.add(egui::TextEdit::singleline(&mut a.auditor).desired_width(150.0))
                    .labelled_by(rotulo.id);
                let rotulo = ui.label(tx("auditorias-operador"));
                ui.add(
                    egui::TextEdit::singleline(&mut a.operador)
                        .hint_text(tx("auditorias-operador_dica"))
                        .desired_width(150.0),
                )
                .labelled_by(rotulo.id);
            });
            if a.itens.is_empty() {
                ui.colored_label(AMBAR, tx("auditorias-sem_itens"));
            }
            egui::Grid::new("auditorias_itens")
                .striped(true)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    for c in [
                        tx("auditorias-item"),
                        tx("auditorias-resposta"),
                        tx("auditorias-observacao"),
                    ] {
                        ui.strong(c);
                    }
                    ui.end_row();
                    for (k, i) in a.itens.iter_mut().enumerate() {
                        ui.vertical(|ui| {
                            ui.set_max_width(560.0);
                            if i.plano == DoPlano::Inspecao {
                                ui.label(
                                    egui::RichText::new(tx("auditorias-do_plano_de_inspecao"))
                                        .small()
                                        .weak(),
                                );
                            }
                            ui.label(&i.pergunta);
                            if !i.reacao.is_empty() {
                                ui.weak(fx("auditorias-reacao", &[("r", vx(&i.reacao))]));
                            }
                            if !a.operador.trim().is_empty() && !i.linha.is_empty() {
                                let e = crate::qualificacoes::estado(
                                    &quals,
                                    &a.operador,
                                    i.plano,
                                    &i.linha,
                                    &a.data,
                                );
                                crate::qualificacoes::rotulo_quem_fez(ui, &e, a.operador.trim());
                            }
                        });
                        ui.horizontal(|ui| {
                            for r in Resposta::TODAS {
                                ui.push_id(k, |ui| {
                                    ui.radio_value(&mut i.resposta, r, r.nome());
                                });
                            }
                        });
                        ui.vertical(|ui| {
                            ui.add_sized(
                                [300.0, 20.0],
                                egui::TextEdit::singleline(&mut i.observacao)
                                    .hint_text(tx("auditorias-observacao_dica")),
                            );
                            if i.resposta == Resposta::NaoConforme && i.nc.is_empty() {
                                ui.push_id(("correcao", k), |ui| correcao_ui(ui, i));
                            }
                        });
                        ui.end_row();
                    }
                });
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !a.itens.is_empty(),
                        egui::Button::new(tx("auditorias-gravar")),
                    )
                    .clicked()
                {
                    gravar = true;
                }
                if ui.button(tx("auditorias-cancelar")).clicked() {
                    cancelar = true;
                }
                if !a.id.is_empty()
                    && utsim_ui_tema::campos::botao_confirmado(
                        ui,
                        tx("auditorias-remover"),
                        ("auditoria", &a.id),
                    )
                {
                    remover = true;
                }
            });
        });
        if gravar {
            self.gravar(s);
        } else if cancelar {
            self.aberta = None;
        } else if remover
            && let Some(a) = self.aberta.take()
            && let Some(u) = s.unidade.as_mut()
        {
            let r = u.remover(COLECAO, &a.id);
            s.resultado(r, tx("auditorias-removida"));
        }
    }
}

/// Quem corrige o item não conforme, até quando, e se já foi corrigido.
fn correcao_ui(ui: &mut egui::Ui, i: &mut Item) {
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut i.responsavel)
                .hint_text(tx("auditorias-quem_corrige"))
                .desired_width(120.0),
        );
        crate::datas::campo_data_com_dica(
            ui,
            &mut i.prazo,
            None,
            100.0,
            tx("auditorias-prazo_dica"),
        );
    });
    let mut feito = !i.resolvido_em.is_empty();
    let rotulo = if feito {
        fx(
            "auditorias-resolvido",
            &[("d", vx(&crate::datas::dt(&i.resolvido_em)))],
        )
    } else {
        tx("auditorias-ja_corrigido").to_string()
    };
    if ui.checkbox(&mut feito, rotulo).changed() {
        i.resolvido_em = if feito { util::hoje() } else { String::new() };
    }
}
