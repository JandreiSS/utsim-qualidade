//! A expedição e o recebimento: as peças expedidas a cada cliente e as recebidas de cada
//! fornecedor, apontadas por dia. Com elas o PPM de cliente sai das peças reclamadas por
//! milhão de expedidas a ele, e o de fornecedor, das peças das NC dele por milhão de
//! recebidas dele. A tela aponta, mostra o período por cliente e por fornecedor com o PPM e
//! a lista; o painel e o relatório levam o PPM nas tabelas.

use eframe::egui;
use serde::{Deserialize, Serialize};
use utsim_ferramentas::relatorios::{Document, Kpi, Tone};
use utsim_posto_ui::{Sessao, util};

use crate::comum::AMBAR;
use crate::nc::{self, Periodo, dias_de_data, limites_do_periodo, texto_periodo};
use crate::painel::EstadoPainel;
use crate::producao::{milhar, texto_ppm};
use crate::texto::{Nome, fx, tx, vx};

/// Coleção das expedições na unidade.
pub const EXPEDICAO: &str = "expedicao";
/// Coleção dos recebimentos na unidade.
pub const RECEBIMENTO: &str = "recebimento";

/// Peças expedidas a um cliente num dia.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Expedicao {
    #[serde(default)]
    pub id: String,
    /// `AAAA-MM-DD`.
    pub data: String,
    pub cliente: String,
    pub pecas: u32,
    /// A nota ou o documento da remessa (fora do arquivo quando vazio).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub documento: String,
}

/// Peças recebidas de um fornecedor num dia.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Recebimento {
    #[serde(default)]
    pub id: String,
    /// `AAAA-MM-DD`.
    pub data: String,
    pub fornecedor: String,
    /// O lote recebido (fora do arquivo quando vazio).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lote: String,
    pub pecas: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub documento: String,
}

/// O lado da tela.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sentido {
    #[default]
    Expedicao,
    Recebimento,
}

/// Uma remessa dos dois lados, para a tela e as somas: `quem` é o cliente ou o fornecedor.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Remessa {
    pub id: String,
    pub data: String,
    pub quem: String,
    pub lote: String,
    pub pecas: u32,
    pub documento: String,
}

impl From<&Expedicao> for Remessa {
    fn from(e: &Expedicao) -> Self {
        Remessa {
            id: e.id.clone(),
            data: e.data.clone(),
            quem: e.cliente.clone(),
            lote: String::new(),
            pecas: e.pecas,
            documento: e.documento.clone(),
        }
    }
}

impl From<&Recebimento> for Remessa {
    fn from(r: &Recebimento) -> Self {
        Remessa {
            id: r.id.clone(),
            data: r.data.clone(),
            quem: r.fornecedor.clone(),
            lote: r.lote.clone(),
            pecas: r.pecas,
            documento: r.documento.clone(),
        }
    }
}

/// O nome como chave: sem espaços nas pontas e sem diferença de maiúsculas (a NC e a
/// remessa digitam o mesmo cliente de jeitos diferentes).
pub fn chave(nome: &str) -> String {
    nome.trim().to_lowercase()
}

fn no_intervalo(data: &str, de: &str, ate: &str) -> bool {
    !data.is_empty() && (de.is_empty() || data >= de) && (ate.is_empty() || data <= ate)
}

/// As remessas de um lado, das mais recentes para as mais antigas.
pub fn da_unidade(s: &Sessao, lado: Sentido) -> Vec<Remessa> {
    da_unidade_rc(s, lado).as_ref().clone()
}

/// Como [`da_unidade`], repartida entre as telas ([`crate::comum::guardado`]).
pub fn da_unidade_rc(s: &Sessao, lado: Sentido) -> std::rc::Rc<Vec<Remessa>> {
    let ordenar = |mut v: Vec<Remessa>| {
        v.sort_by(|a, b| b.data.cmp(&a.data).then(a.quem.cmp(&b.quem)));
        v
    };
    match lado {
        Sentido::Expedicao => {
            crate::comum::guardado_de(s, "remessas:expedicao", &[EXPEDICAO], |u| {
                ordenar(
                    u.estado()
                        .lista::<Expedicao>(EXPEDICAO)
                        .iter()
                        .map(Remessa::from)
                        .collect(),
                )
            })
        }
        Sentido::Recebimento => {
            crate::comum::guardado_de(s, "remessas:recebimento", &[RECEBIMENTO], |u| {
                ordenar(
                    u.estado()
                        .lista::<Recebimento>(RECEBIMENTO)
                        .iter()
                        .map(Remessa::from)
                        .collect(),
                )
            })
        }
    }
}

/// As peças de cada cliente ou fornecedor no período `[de, ate]`, pelo nome como foi
/// digitado na primeira remessa, da maior quantidade para a menor.
pub fn por_quem(remessas: &[Remessa], de: &str, ate: &str) -> Vec<(String, u64)> {
    let mut v: Vec<(String, u64)> = Vec::new();
    let mut em_ordem: Vec<&Remessa> = remessas
        .iter()
        .filter(|r| no_intervalo(&r.data, de, ate))
        .collect();
    em_ordem.sort_by(|a, b| a.data.cmp(&b.data));
    for r in em_ordem {
        let k = chave(&r.quem);
        match v.iter_mut().find(|(n, _)| chave(n) == k) {
            Some((_, p)) => *p += u64::from(r.pecas),
            None => v.push((r.quem.trim().to_string(), u64::from(r.pecas))),
        }
    }
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

/// O total de peças no período.
pub fn total(remessas: &[Remessa], de: &str, ate: &str) -> u64 {
    remessas
        .iter()
        .filter(|r| no_intervalo(&r.data, de, ate))
        .map(|r| u64::from(r.pecas))
        .sum()
}

/// Peças com problema por milhão de entregues (`None` sem entregas).
pub fn ppm(pecas: u64, entregues: u64) -> Option<f64> {
    (entregues > 0).then(|| pecas as f64 / entregues as f64 * 1e6)
}

pub struct TelaRemessas {
    pub lado: Sentido,
    /// A remessa no formulário (id vazio: nova).
    pub nova: Remessa,
    /// O período (este mês, de saída).
    pub periodo: EstadoPainel,
}

impl Default for TelaRemessas {
    fn default() -> Self {
        Self {
            lado: Sentido::Expedicao,
            nova: Remessa::default(),
            periodo: EstadoPainel {
                periodo: Periodo::Mes,
                ..EstadoPainel::default()
            },
        }
    }
}

impl TelaRemessas {
    /// Grava a remessa do formulário no lado escolhido (sem data, vale hoje). Devolve se
    /// gravou.
    pub fn gravar(&mut self, s: &mut Sessao) -> bool {
        let r = &mut self.nova;
        if r.data.trim().is_empty() {
            r.data = util::hoje();
        }
        r.data = r.data.trim().to_string();
        r.quem = r.quem.trim().to_string();
        r.lote = r.lote.trim().to_string();
        r.documento = r.documento.trim().to_string();
        if dias_de_data(&r.data).is_none() {
            s.falhar(tx("remessas-data_invalida"));
            return false;
        }
        if r.quem.is_empty() {
            s.falhar(match self.lado {
                Sentido::Expedicao => tx("remessas-informe_cliente"),
                Sentido::Recebimento => tx("remessas-informe_fornecedor"),
            });
            return false;
        }
        if r.pecas == 0 {
            s.falhar(tx("remessas-informe_pecas"));
            return false;
        }
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let r = self.nova.clone();
        let res = match self.lado {
            Sentido::Expedicao => u.gravar(
                EXPEDICAO,
                &r.id,
                &Expedicao {
                    id: r.id.clone(),
                    data: r.data.clone(),
                    cliente: r.quem.clone(),
                    pecas: r.pecas,
                    documento: r.documento.clone(),
                },
            ),
            Sentido::Recebimento => u.gravar(
                RECEBIMENTO,
                &r.id,
                &Recebimento {
                    id: r.id.clone(),
                    data: r.data.clone(),
                    fornecedor: r.quem.clone(),
                    lote: r.lote.clone(),
                    pecas: r.pecas,
                    documento: r.documento.clone(),
                },
            ),
        }
        .map(|_| ());
        let ok = res.is_ok();
        s.resultado(res, tx("remessas-gravado"));
        if ok {
            // A próxima começa no mesmo dia.
            self.nova = Remessa {
                data: r.data,
                ..Remessa::default()
            };
        }
        ok
    }

    /// Remove da unidade a remessa do formulário.
    pub fn remover(&mut self, s: &mut Sessao) {
        let r = std::mem::take(&mut self.nova);
        let col = match self.lado {
            Sentido::Expedicao => EXPEDICAO,
            Sentido::Recebimento => RECEBIMENTO,
        };
        if let Some(u) = s.unidade.as_mut() {
            let res = u.remover(col, &r.id);
            s.resultado(res, tx("remessas-removido"));
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        // Sem unidade o app volta ao Início (`App::telas`).
        if s.unidade.is_none() {
            return;
        }
        crate::comum::cabecalho(ui, tx("remessas-titulo"), tx("remessas-explicacao"), None);
        ui.horizontal(|ui| {
            for (l, nome) in [
                (Sentido::Expedicao, tx("remessas-expedicao")),
                (Sentido::Recebimento, tx("remessas-recebimento")),
            ] {
                if ui.selectable_label(self.lado == l, nome).clicked() && self.lado != l {
                    self.lado = l;
                    self.nova = Remessa::default();
                }
            }
        });
        ui.add_space(4.0);
        let todas = da_unidade(s, self.lado);
        let ncs = nc::lista(s);
        self.formulario(ui, s, &todas);
        ui.add_space(8.0);
        if todas.is_empty() {
            crate::comum::primeiro_passo(
                ui,
                match self.lado {
                    Sentido::Expedicao => tx("remessas-primeiro_passo_expedicao"),
                    Sentido::Recebimento => tx("remessas-primeiro_passo_recebimento"),
                },
            );
            return;
        }

        ui.horizontal_wrapped(|ui| {
            ui.label(tx("nc-periodo"));
            for (p, nome) in [
                (Periodo::Semana, tx("nc-esta_semana")),
                (Periodo::Mes, tx("nc-este_mes")),
                (Periodo::MesPassado, tx("nc-mes_passado")),
                (Periodo::Tudo, tx("nc-tudo")),
                (Periodo::Intervalo, tx("nc-intervalo")),
            ] {
                ui.selectable_value(&mut self.periodo.periodo, p, nome);
            }
            if self.periodo.periodo == Periodo::Intervalo {
                let rotulo = ui.label(tx("nc-de"));
                crate::datas::campo_data(ui, &mut self.periodo.de, None, 100.0)
                    .labelled_by(rotulo.id);
                ui.label(tx("nc-ate"));
                let de = self.periodo.de.clone();
                crate::datas::campo_data(ui, &mut self.periodo.ate, Some(&de), 100.0);
            }
        });
        let (de, ate) = limites_do_periodo(
            self.periodo.periodo,
            &util::hoje(),
            &self.periodo.de,
            &self.periodo.ate,
        );
        ui.weak(texto_periodo(&de, &ate));
        ui.add_space(4.0);

        // Por cliente ou fornecedor: as peças entregues, as das NC e o PPM.
        let origem = match self.lado {
            Sentido::Expedicao => nc::Origem::Cliente,
            Sentido::Recebimento => nc::Origem::Fornecedor,
        };
        let ruins = |quem: &str| -> u64 {
            nc::no_periodo(&ncs, &de, &ate)
                .iter()
                .filter(|n| n.origem == origem)
                .filter(|n| {
                    let q = if origem == nc::Origem::Cliente {
                        &n.cliente
                    } else {
                        &n.fornecedor
                    };
                    chave(q) == chave(quem)
                })
                .map(|n| u64::from(n.quantidade))
                .sum()
        };
        let pq = por_quem(&todas, &de, &ate);
        let geral = ppm(
            pq.iter().map(|(q, _)| ruins(q)).sum(),
            total(&todas, &de, &ate),
        );
        ui.strong(match self.lado {
            Sentido::Expedicao => tx("remessas-por_cliente"),
            Sentido::Recebimento => tx("remessas-por_fornecedor"),
        });
        let mut pedir_ficha: Option<String> = None;
        egui::Grid::new("remessas_por_quem")
            .striped(true)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    match self.lado {
                        Sentido::Expedicao => tx("remessas-cliente"),
                        Sentido::Recebimento => tx("remessas-fornecedor"),
                    },
                    match self.lado {
                        Sentido::Expedicao => tx("remessas-expedidas"),
                        Sentido::Recebimento => tx("remessas-recebidas"),
                    },
                    match self.lado {
                        Sentido::Expedicao => tx("remessas-reclamadas"),
                        Sentido::Recebimento => tx("remessas-com_nc"),
                    },
                    tx("remessas-ppm"),
                ] {
                    ui.strong(c);
                }
                if self.lado == Sentido::Recebimento {
                    ui.label("");
                }
                ui.end_row();
                for (q, p) in &pq {
                    let r = ruins(q);
                    ui.label(q);
                    ui.label(milhar(*p));
                    ui.label(milhar(r));
                    let x = ppm(r, *p);
                    let acima = matches!((x, geral), (Some(a), Some(g)) if a > g);
                    if acima {
                        ui.colored_label(AMBAR, texto_ppm(x));
                    } else {
                        ui.label(texto_ppm(x));
                    }
                    if self.lado == Sentido::Recebimento
                        && ui
                            .small_button(tx("remessas-ficha"))
                            .on_hover_text(tx("remessas-ficha_dica"))
                            .clicked()
                    {
                        pedir_ficha = Some(q.clone());
                    }
                    ui.end_row();
                }
            });
        ui.weak(fx("remessas-ppm_geral", &[("p", vx(&texto_ppm(geral)))]));
        if let Some(nome) = pedir_ficha {
            let p = self.periodo.clone();
            exportar_ficha(s, &nome, &p);
        }
        ui.add_space(8.0);

        ui.strong(tx("remessas-lista"));
        let mut editar = None;
        egui::Grid::new("remessas_lista")
            .striped(true)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                let mut cab = vec![
                    "",
                    tx("remessas-data"),
                    match self.lado {
                        Sentido::Expedicao => tx("remessas-cliente"),
                        Sentido::Recebimento => tx("remessas-fornecedor"),
                    },
                ];
                if self.lado == Sentido::Recebimento {
                    cab.push(tx("remessas-lote"));
                }
                cab.extend([tx("remessas-pecas"), tx("remessas-documento")]);
                for c in cab {
                    ui.strong(c);
                }
                ui.end_row();
                for r in todas.iter().filter(|r| no_intervalo(&r.data, &de, &ate)) {
                    if ui.small_button(tx("remessas-editar")).clicked() {
                        editar = Some(r.clone());
                    }
                    ui.label(crate::datas::dt(&r.data));
                    ui.label(&r.quem);
                    if self.lado == Sentido::Recebimento {
                        ui.label(&r.lote);
                    }
                    ui.label(milhar(u64::from(r.pecas)));
                    ui.label(&r.documento);
                    ui.end_row();
                }
            });
        if let Some(r) = editar {
            self.nova = r;
        }
    }

    fn formulario(&mut self, ui: &mut egui::Ui, s: &mut Sessao, todas: &[Remessa]) {
        let editando = !self.nova.id.is_empty();
        let lado = self.lado;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(match (lado, editando) {
                (Sentido::Expedicao, false) => tx("remessas-nova_expedicao"),
                (Sentido::Recebimento, false) => tx("remessas-novo_recebimento"),
                (_, true) => tx("remessas-editar_remessa"),
            });
            let r = &mut self.nova;
            ui.horizontal_wrapped(|ui| {
                let rotulo = ui.label(tx("remessas-data"));
                crate::datas::campo_data_com_dica(
                    ui,
                    &mut r.data,
                    None,
                    100.0,
                    tx("remessas-data_dica"),
                )
                .labelled_by(rotulo.id);
                let rotulo = ui.label(match lado {
                    Sentido::Expedicao => tx("remessas-cliente"),
                    Sentido::Recebimento => tx("remessas-fornecedor"),
                });
                ui.add(egui::TextEdit::singleline(&mut r.quem).desired_width(160.0))
                    .labelled_by(rotulo.id);
                // Os nomes já usados, para não digitar o mesmo cliente de dois jeitos.
                let mut nomes: Vec<String> = Vec::new();
                for x in todas {
                    if !nomes.iter().any(|n| chave(n) == chave(&x.quem)) {
                        nomes.push(x.quem.clone());
                    }
                }
                if !nomes.is_empty() {
                    egui::ComboBox::from_id_salt("remessas_nomes")
                        .selected_text(tx("remessas-ja_usados"))
                        .show_ui(ui, |ui| {
                            for n in &nomes {
                                if ui.selectable_label(false, n).clicked() {
                                    r.quem = n.clone();
                                }
                            }
                        });
                }
                if lado == Sentido::Recebimento {
                    let rotulo = ui.label(tx("remessas-lote"));
                    ui.add(egui::TextEdit::singleline(&mut r.lote).desired_width(90.0))
                        .labelled_by(rotulo.id);
                }
            });
            ui.horizontal_wrapped(|ui| {
                let rotulo = ui.label(tx("remessas-pecas"));
                ui.add(egui::DragValue::new(&mut r.pecas).range(0..=100_000_000))
                    .labelled_by(rotulo.id);
                let rotulo = ui.label(tx("remessas-documento"));
                ui.add(
                    egui::TextEdit::singleline(&mut r.documento)
                        .hint_text(tx("remessas-documento_dica"))
                        .desired_width(120.0),
                )
                .labelled_by(rotulo.id);
            });
            ui.horizontal(|ui| {
                let botao = if editando {
                    tx("remessas-gravar")
                } else {
                    tx("remessas-apontar")
                };
                let pronto = self.nova.pecas > 0 && !self.nova.quem.trim().is_empty();
                if ui.add_enabled(pronto, egui::Button::new(botao)).clicked() {
                    self.gravar(s);
                }
                if editando {
                    if ui.button(tx("remessas-cancelar")).clicked() {
                        self.nova = Remessa::default();
                    }
                    if utsim_ui_tema::campos::botao_confirmado(
                        ui,
                        tx("remessas-remover"),
                        ("remessas", &self.nova.id),
                    ) {
                        self.remover(s);
                    }
                }
            });
        });
    }
}

/// A ficha de um fornecedor num período: o que se recebeu dele, as NC dele, o PPM e o do
/// período anterior, para a reunião com o fornecedor.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ficha {
    /// O nome como foi digitado no primeiro recebimento (ou na NC).
    pub nome: String,
    pub de: String,
    pub ate: String,
    /// Os recebimentos do período, do mais antigo para o mais recente.
    pub recebimentos: Vec<Remessa>,
    /// As NC dele no período, das mais novas para as mais antigas.
    pub ncs: Vec<nc::NaoConformidade>,
    /// Os 8D das NC dele: (id, título, encerrado em).
    pub oito_d: Vec<(String, String, String)>,
    /// O período anterior: início, fim, recebidas e peças com NC.
    pub anterior: Option<(String, String, u64, u64)>,
}

impl Ficha {
    pub fn recebidas(&self) -> u64 {
        self.recebimentos.iter().map(|r| u64::from(r.pecas)).sum()
    }

    pub fn pecas_com_nc(&self) -> u64 {
        self.ncs.iter().map(|n| u64::from(n.quantidade)).sum()
    }

    pub fn ppm(&self) -> Option<f64> {
        ppm(self.pecas_com_nc(), self.recebidas())
    }

    pub fn ppm_anterior(&self) -> Option<f64> {
        self.anterior.as_ref().and_then(|(_, _, r, p)| ppm(*p, *r))
    }

    pub fn custo(&self) -> f64 {
        self.ncs
            .iter()
            .map(|n| n.custo)
            .filter(|c| c.is_finite())
            .sum::<f64>()
            + 0.0
    }

    /// Os lotes distintos com NC.
    pub fn lotes_com_nc(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for n in &self.ncs {
            let l = n.lote.trim();
            if !l.is_empty() && !v.iter().any(|x| x == l) {
                v.push(l.to_string());
            }
        }
        v
    }
}

fn do_fornecedor(
    ncs: &[nc::NaoConformidade],
    nome: &str,
    de: &str,
    ate: &str,
) -> Vec<nc::NaoConformidade> {
    nc::no_periodo(ncs, de, ate)
        .into_iter()
        .filter(|n| n.origem == nc::Origem::Fornecedor && chave(&n.fornecedor) == chave(nome))
        .collect()
}

/// A ficha do fornecedor `nome` no período `p` (com o anterior de mesmo tamanho), contado de
/// `hoje`.
pub fn ficha(s: &Sessao, nome: &str, p: &EstadoPainel, hoje: &str) -> Ficha {
    let (de, ate) = limites_do_periodo(p.periodo, hoje, &p.de, &p.ate);
    let todos = da_unidade(s, Sentido::Recebimento);
    let ncs = nc::lista(s);
    let k = chave(nome);
    let dele = |de: &str, ate: &str| -> Vec<Remessa> {
        let mut v: Vec<Remessa> = todos
            .iter()
            .filter(|r| chave(&r.quem) == k && no_intervalo(&r.data, de, ate))
            .cloned()
            .collect();
        v.sort_by(|a, b| a.data.cmp(&b.data));
        v
    };
    let recebimentos = dele(&de, &ate);
    let do_periodo = do_fornecedor(&ncs, nome, &de, &ate);
    let anterior = crate::painel::anterior(p.periodo, &de, &ate).map(|(a, b)| {
        let r: u64 = dele(&a, &b).iter().map(|x| u64::from(x.pecas)).sum();
        let pc: u64 = do_fornecedor(&ncs, nome, &a, &b)
            .iter()
            .map(|n| u64::from(n.quantidade))
            .sum();
        (a, b, r, pc)
    });
    let oitos = crate::oito_d::TelaOitoD::lista(s);
    let oito_d = do_periodo
        .iter()
        .filter_map(|n| n.oito_d.as_deref())
        .filter_map(|id| oitos.iter().find(|d| d.id == id))
        .map(|d| (d.id.clone(), d.titulo.clone(), d.encerrado_em.clone()))
        .collect();
    let nome = recebimentos
        .first()
        .map(|r| r.quem.clone())
        .or_else(|| do_periodo.last().map(|n| n.fornecedor.trim().to_string()))
        .unwrap_or_else(|| nome.trim().to_string());
    Ficha {
        nome,
        de,
        ate,
        recebimentos,
        ncs: do_periodo,
        oito_d,
        anterior,
    }
}

/// A ficha como documento (HTML e PDF).
pub fn documento_ficha(f: &Ficha, unidade: &str, data: &str) -> Document {
    let mut doc = Document {
        title: fx("remessas-ficha_titulo", &[("f", vx(&f.nome))]),
        subtitle: fx(
            "remessas-ficha_subtitulo",
            &[
                ("u", vx(&unidade)),
                ("p", vx(&texto_periodo(&f.de, &f.ate))),
                ("d", vx(&crate::datas::dt(data))),
            ],
        ),
        app: crate::TITULO.into(),
        ..Document::default()
    };
    let ppm_ant = f.ppm_anterior();
    let lotes = f.lotes_com_nc();
    doc.kpis(vec![
        Kpi {
            label: tx("remessas-recebidas").into(),
            value: milhar(f.recebidas()),
            note: fx(
                "remessas-ficha_n_recebimentos",
                &[("n", vx(&f.recebimentos.len()))],
            ),
        },
        Kpi {
            label: tx("remessas-ppm").into(),
            value: texto_ppm(f.ppm()),
            note: match &f.anterior {
                Some(_) => fx("remessas-ficha_antes", &[("v", vx(&texto_ppm(ppm_ant)))]),
                None => String::new(),
            },
        },
        Kpi {
            label: tx("remessas-ficha_ncs").into(),
            value: f.ncs.len().to_string(),
            note: fx(
                "remessas-ficha_pecas_com_nc",
                &[("n", vx(&milhar(f.pecas_com_nc())))],
            ),
        },
        Kpi {
            label: tx("remessas-ficha_lotes_com_nc").into(),
            value: lotes.len().to_string(),
            note: lotes.join(", "),
        },
        Kpi {
            label: tx("remessas-ficha_custo").into(),
            value: crate::painel::dinheiro(f.custo()),
            note: String::new(),
        },
    ]);
    // A tendência do PPM.
    match (f.ppm(), ppm_ant) {
        (Some(a), Some(b)) if a > b => doc.callout(
            Tone::Warn,
            tx("remessas-ficha_tendencia"),
            &fx(
                "remessas-ficha_subiu",
                &[
                    ("a", vx(&texto_ppm(Some(b)))),
                    ("b", vx(&texto_ppm(Some(a)))),
                ],
            ),
        ),
        (Some(a), Some(b)) => doc.callout(
            Tone::Ok,
            tx("remessas-ficha_tendencia"),
            &fx(
                "remessas-ficha_nao_subiu",
                &[
                    ("a", vx(&texto_ppm(Some(b)))),
                    ("b", vx(&texto_ppm(Some(a)))),
                ],
            ),
        ),
        (None, _) => doc.callout(
            Tone::Info,
            tx("remessas-ficha_tendencia"),
            tx("remessas-ficha_sem_recebimento"),
        ),
        (Some(_), None) => doc.callout(
            Tone::Info,
            tx("remessas-ficha_tendencia"),
            tx("remessas-ficha_sem_anterior"),
        ),
    };
    if !f.ncs.is_empty() {
        let oito = |n: &nc::NaoConformidade| -> String {
            let Some(id) = n.oito_d.as_deref() else {
                return "–".into();
            };
            match f.oito_d.iter().find(|d| d.0 == id) {
                Some((_, t, enc)) if enc.is_empty() => {
                    fx("remessas-ficha_8d_aberto", &[("t", vx(t))])
                }
                Some((_, t, enc)) => fx(
                    "remessas-ficha_8d_encerrado",
                    &[("t", vx(t)), ("d", vx(enc))],
                ),
                None => "–".into(),
            }
        };
        doc.heading(tx("remessas-ficha_ncs_do_periodo"));
        doc.table(
            tx("remessas-ficha_ncs_do_periodo"),
            &[
                tx("remessas-data"),
                tx("remessas-lote"),
                tx("remessas-ficha_defeito"),
                tx("remessas-pecas"),
                tx("remessas-ficha_disposicao"),
                tx("remessas-ficha_custo"),
                tx("remessas-ficha_8d"),
            ],
            f.ncs
                .iter()
                .map(|n| {
                    vec![
                        crate::datas::dt(&n.data),
                        n.lote.clone(),
                        n.defeito.clone(),
                        milhar(u64::from(n.quantidade)),
                        n.disposicao.nome().to_string(),
                        crate::painel::dinheiro(n.custo),
                        oito(n),
                    ]
                })
                .collect(),
            &[1.1, 1.0, 2.0, 0.8, 1.1, 1.0, 2.2],
        );
    }
    if !f.recebimentos.is_empty() {
        doc.heading(tx("remessas-ficha_recebimentos"));
        doc.table(
            tx("remessas-ficha_recebimentos"),
            &[
                tx("remessas-data"),
                tx("remessas-lote"),
                tx("remessas-pecas"),
                tx("remessas-documento"),
                tx("remessas-ficha_com_nc"),
            ],
            f.recebimentos
                .iter()
                .map(|r| {
                    let com_nc = !r.lote.is_empty() && lotes.contains(&r.lote);
                    vec![
                        crate::datas::dt(&r.data),
                        r.lote.clone(),
                        milhar(u64::from(r.pecas)),
                        r.documento.clone(),
                        if com_nc {
                            tx("remessas-ficha_sim").to_string()
                        } else {
                            String::new()
                        },
                    ]
                })
                .collect(),
            &[1.1, 1.2, 1.0, 1.6, 0.8],
        );
    }
    doc
}

/// O nome do arquivo da ficha: `ficha_fornecedor_<nome>` em minúsculas, sem espaços nem
/// pontuação.
pub fn arquivo_da_ficha(nome: &str) -> String {
    let mut t = String::new();
    for c in nome.trim().to_lowercase().chars() {
        if c.is_alphanumeric() {
            t.push(c);
        } else if !t.ends_with('_') {
            t.push('_');
        }
    }
    format!("ficha_fornecedor_{}", t.trim_matches('_'))
}

/// Grava a ficha do fornecedor `nome` no período `p` em HTML e PDF nos relatórios da
/// unidade e avisa onde ficou.
pub fn exportar_ficha(s: &mut Sessao, nome: &str, p: &EstadoPainel) -> bool {
    let data = utsim_estudo::hoje();
    let f = ficha(s, nome, p, &util::hoje());
    let Some(u) = s.unidade.as_ref() else {
        return false;
    };
    let doc = documento_ficha(&f, &u.manifesto.nome, &data);
    let t = utsim_estudo::relatorio::modelo_do_app(&crate::identidade());
    let emitido = format!("{}, {}", u.autor(), crate::datas::dt(&data));
    let pdf = utsim_estudo::relatorio::pdf(&doc, &t, &emitido);
    let html = utsim_estudo::relatorio::html(&doc, &t, &emitido);
    let arquivo = arquivo_da_ficha(&f.nome);
    let r = u
        .gravar_relatorio(&format!("{arquivo}.pdf"), &pdf)
        .and_then(|_| u.gravar_relatorio(&format!("{arquivo}.html"), html.as_bytes()));
    match r {
        Ok(p) => {
            s.avisar(fx(
                "remessas-ficha_gravada",
                &[("p", vx(&p.with_extension("pdf").display()))],
            ));
            true
        }
        Err(e) => {
            s.falhar(e.to_string());
            false
        }
    }
}
