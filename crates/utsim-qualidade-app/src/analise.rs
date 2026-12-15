//! A análise crítica do mês: um relatório para a reunião mensal da qualidade com a
//! direção. Junta o que o app já calcula (os números do painel no mês comparados com o mês
//! anterior, a capacidade real, os clientes e fornecedores, as auditorias), o Pareto das
//! NC do mês, os documentos por revisar ou aprovar e as ações em aberto, e guarda com ele
//! os participantes e as decisões da reunião (coleção `analises_criticas`, uma por mês).

use eframe::egui;
use serde::{Deserialize, Serialize};
use utsim_ferramentas::relatorios::{Document, Tone};
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};

use crate::App;
use crate::nc::{self, Periodo, Por, dias_de_data};
use crate::painel::{Comparativo, EstadoPainel, Indicador};
use crate::texto::{Nome, Texto, fx, tx, vx};

/// A coleção das análises gravadas (id: o mês, `AAAA-MM`).
pub const COLECAO: &str = "analises_criticas";

/// Quantos grupos o Pareto do relatório mostra.
const PARETO_MAX: usize = 10;

/// A ata da reunião de um mês.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AnaliseCritica {
    /// `AAAA-MM`.
    #[serde(default)]
    pub mes: String,
    /// Quem esteve na reunião.
    #[serde(default)]
    pub participantes: String,
    /// O que a reunião decidiu.
    #[serde(default)]
    pub decisoes: String,
    /// Quem gravou e quando (`AAAA-MM-DD`).
    #[serde(default)]
    pub autor: String,
    #[serde(default)]
    pub gravado_em: String,
}

/// `AAAA-MM` é um mês válido.
pub fn mes_valido(mes: &str) -> bool {
    dias_de_data(&format!("{}-01", mes.trim())).is_some() && mes.trim().len() == 7
}

/// O mês seguinte a `AAAA-MM`.
pub fn mes_seguinte(mes: &str) -> String {
    let (a, m) = ano_mes(mes);
    if m >= 12 {
        format!("{:04}-01", a + 1)
    } else {
        format!("{a:04}-{:02}", m + 1)
    }
}

/// O mês anterior a `AAAA-MM`.
pub fn mes_anterior(mes: &str) -> String {
    let (a, m) = ano_mes(mes);
    if m <= 1 {
        format!("{:04}-12", a - 1)
    } else {
        format!("{a:04}-{:02}", m - 1)
    }
}

fn ano_mes(mes: &str) -> (i32, u32) {
    let a = mes.get(..4).and_then(|x| x.parse().ok()).unwrap_or(1970);
    let m = mes.get(5..7).and_then(|x| x.parse().ok()).unwrap_or(1);
    (a, m)
}

/// O mês que a reunião costuma analisar: o anterior ao de `hoje`.
pub fn mes_padrao(hoje: &str) -> String {
    mes_anterior(hoje.get(..7).unwrap_or(hoje))
}

/// O primeiro e o último dia do mês.
pub fn limites(mes: &str) -> (String, String) {
    nc::limites_do_periodo(
        Periodo::MesPassado,
        &format!("{}-01", mes_seguinte(mes)),
        "",
        "",
    )
}

/// Os números do mês, comparados com o mês anterior inteiro.
pub fn comparativo(s: &Sessao, mes: &str) -> Comparativo {
    let e = EstadoPainel {
        periodo: Periodo::MesPassado,
        ..EstadoPainel::default()
    };
    crate::painel::comparativo(s, &e, &format!("{}-01", mes_seguinte(mes)))
}

/// Uma linha do Pareto: o defeito, as peças, a parte do total e o acumulado (em %).
#[derive(Clone, Debug, PartialEq)]
pub struct LinhaPareto {
    pub grupo: String,
    pub pecas: f64,
    pub parte: f64,
    pub acumulado: f64,
}

/// O Pareto das peças não conformes do mês por defeito, com a parte e o acumulado.
pub fn pareto(s: &Sessao, mes: &str, postos: &[Posto]) -> Vec<LinhaPareto> {
    let (de, ate) = limites(mes);
    let ncs = nc::no_periodo(&nc::lista(s), &de, &ate);
    let v = nc::pareto(&ncs, Por::Defeito, postos);
    let total: f64 = v.iter().map(|(_, x)| x).sum();
    let mut acumulado = 0.0;
    v.into_iter()
        .map(|(grupo, pecas)| {
            let parte = if total > 0.0 {
                pecas / total * 100.0
            } else {
                0.0
            };
            acumulado += parte;
            LinhaPareto {
                grupo: if grupo.is_empty() { "?".into() } else { grupo },
                pecas,
                parte,
                acumulado,
            }
        })
        .collect()
}

/// A análise gravada do mês, se houver.
pub fn do_mes(s: &Sessao, mes: &str) -> Option<AnaliseCritica> {
    s.unidade.as_ref()?.estado().um(COLECAO, mes)
}

/// Todas as análises gravadas, do mês mais recente ao mais antigo.
pub fn gravadas(s: &Sessao) -> Vec<AnaliseCritica> {
    let mut v: Vec<AnaliseCritica> = crate::comum::lista::<AnaliseCritica>(s, COLECAO)
        .iter()
        .cloned()
        .collect();
    v.sort_by(|a, b| b.mes.cmp(&a.mes));
    v
}

/// Grava os participantes e as decisões do mês (o id é o mês). Devolve se gravou.
pub fn gravar(s: &mut Sessao, mes: &str, participantes: &str, decisoes: &str) -> bool {
    let mes = mes.trim();
    if !mes_valido(mes) {
        s.falhar(tx("analise-mes_invalido"));
        return false;
    }
    let Some(u) = s.unidade.as_mut() else {
        return false;
    };
    let a = AnaliseCritica {
        mes: mes.into(),
        participantes: participantes.trim().into(),
        decisoes: decisoes.trim().into(),
        autor: u.autor().into(),
        gravado_em: util::hoje(),
    };
    let r = u.gravar(COLECAO, mes, &a).map(|_| ());
    s.mudou();
    s.resultado(r, &fx("analise-gravada", &[("m", vx(&mes))]))
        .is_some()
}

fn pct(x: f64) -> String {
    crate::producao::texto_pct(Some(x))
}

/// A análise crítica como documento: os números do painel no mês e a comparação com o
/// anterior (com a capacidade, as auditorias, os clientes e os fornecedores), o Pareto,
/// os documentos e as ações pendentes e, por fim, a ata.
pub fn documento(
    cartoes: &[Indicador],
    periodo: &Comparativo,
    pareto: &[LinhaPareto],
    s: &Sessao,
    ata: &AnaliseCritica,
    unidade: &str,
    data: &str,
) -> Document {
    let postos = crate::comum::postos(s);
    let mut doc = crate::painel::documento(cartoes, periodo, &postos, unidade, data);
    doc.title = fx("analise-titulo_mes", &[("m", vx(&ata.mes))]);

    doc.heading(tx("analise-pareto"));
    if pareto.is_empty() {
        doc.para(tx("analise-sem_nc"));
    } else {
        doc.table(
            tx("analise-pareto"),
            &[
                tx("analise-defeito"),
                tx("analise-pecas"),
                tx("analise-parte"),
                tx("analise-acumulado"),
            ],
            pareto
                .iter()
                .take(PARETO_MAX)
                .map(|l| {
                    vec![
                        l.grupo.clone(),
                        format!("{:.0}", l.pecas),
                        pct(l.parte),
                        pct(l.acumulado),
                    ]
                })
                .collect(),
            &[3.0, 1.0, 1.0, 1.0],
        );
    }

    let hoje = util::hoje();
    let docs: Vec<_> = crate::revisoes::lista_mestra(s)
        .into_iter()
        .filter(|l| l.situacao.pede_acao())
        .collect();
    doc.heading(tx("analise-documentos"));
    if docs.is_empty() {
        doc.para(tx("analise-documentos_em_dia"));
    } else {
        doc.table(
            tx("analise-documentos"),
            &[
                tx("revisoes-col_posto"),
                tx("revisoes-col_documento"),
                tx("revisoes-col_situacao"),
            ],
            docs.iter()
                .map(|l| {
                    vec![
                        crate::revisoes::nome_na_lista(&postos, &l.posto),
                        l.documento.nome().to_string(),
                        l.situacao.texto(),
                    ]
                })
                .collect(),
            &[1.4, 1.4, 2.4],
        );
    }

    let acoes = crate::acoes::da_unidade(s);
    let (n, atrasadas) = crate::acoes::contagem(&acoes, &hoje);
    doc.heading(tx("analise-acoes"));
    if acoes.is_empty() {
        doc.para(tx("analise-sem_acoes"));
    } else {
        doc.para(&fx(
            "analise-acoes_resumo",
            &[("n", vx(&n)), ("a", vx(&atrasadas))],
        ));
        doc.table(
            tx("analise-acoes"),
            &[
                tx("analise-acao"),
                tx("analise-responsavel"),
                tx("analise-prazo"),
                tx("analise-origem"),
            ],
            acoes
                .iter()
                .map(|a| {
                    vec![
                        format!("{}: {}", a.tipo.nome(), a.acao),
                        a.responsavel.clone(),
                        if a.prazo.is_empty() {
                            crate::acoes::situacao(&a.prazo, &hoje).texto()
                        } else {
                            format!(
                                "{} ({})",
                                a.prazo,
                                crate::acoes::situacao(&a.prazo, &hoje).texto()
                            )
                        },
                        a.origem.clone(),
                    ]
                })
                .collect(),
            &[3.0, 1.2, 1.6, 2.0],
        );
    }

    doc.heading(tx("analise-ata"));
    let participantes = if ata.participantes.is_empty() {
        tx("analise-nao_informado").to_string()
    } else {
        ata.participantes.clone()
    };
    doc.para(&fx(
        "analise-participantes_sao",
        &[("p", vx(&participantes))],
    ));
    if ata.decisoes.is_empty() {
        doc.callout(
            Tone::Warn,
            tx("analise-decisoes"),
            tx("analise-sem_decisoes"),
        );
    } else {
        doc.callout(Tone::Ok, tx("analise-decisoes"), &ata.decisoes);
    }
    if !ata.gravado_em.is_empty() {
        doc.para(&fx(
            "analise-gravada_por",
            &[("a", vx(&ata.autor)), ("e", vx(&ata.gravado_em))],
        ));
    }
    doc
}

/// O nome do relatório do mês, sem a extensão.
pub fn arquivo(mes: &str) -> String {
    format!("analise_critica_{mes}")
}

/// A tela da análise crítica.
#[derive(Default)]
pub struct TelaAnalise {
    /// O mês na tela (`AAAA-MM`); vazio: o anterior ao de hoje.
    pub mes: String,
    pub participantes: String,
    pub decisoes: String,
    /// O mês cuja ata está nos campos (para recarregar ao trocar de mês).
    carregado: Option<String>,
}

impl TelaAnalise {
    /// Põe o mês na tela e carrega a ata gravada dele.
    pub fn escolher(&mut self, s: &Sessao, mes: &str) {
        self.mes = mes.to_string();
        let a = do_mes(s, mes).unwrap_or_default();
        self.participantes = a.participantes;
        self.decisoes = a.decisoes;
        self.carregado = Some(mes.to_string());
    }

    /// Grava a ata e o relatório do mês em HTML e PDF. Devolve se gravou.
    pub fn exportar(
        &mut self,
        app_cartoes: &[Indicador],
        simulado: Vec<(String, String, f64)>,
        s: &mut Sessao,
    ) -> bool {
        if !gravar(s, &self.mes, &self.participantes, &self.decisoes) {
            return false;
        }
        let mes = self.mes.trim().to_string();
        let mut periodo = comparativo(s, &mes);
        periodo.simulado = simulado;
        let postos = crate::comum::postos(s);
        let par = pareto(s, &mes, &postos);
        let ata = do_mes(s, &mes).unwrap_or_default();
        let Some(u) = s.unidade.as_ref() else {
            return false;
        };
        let data = utsim_estudo::hoje();
        let doc = documento(
            app_cartoes,
            &periodo,
            &par,
            s,
            &ata,
            &u.manifesto.nome,
            &data,
        );
        let id = crate::identidade();
        let t = utsim_estudo::relatorio::modelo_do_app(&id);
        let emitido = format!("{}, {data}", u.autor());
        let pdf = utsim_estudo::relatorio::pdf(&doc, &t, &emitido);
        let html = utsim_estudo::relatorio::html(&doc, &t, &emitido);
        let nome = arquivo(&mes);
        let r = u
            .gravar_relatorio(&format!("{nome}.pdf"), &pdf)
            .and_then(|_| u.gravar_relatorio(&format!("{nome}.html"), html.as_bytes()));
        match r {
            Ok(p) => {
                let pasta = p
                    .parent()
                    .map(|d| d.display().to_string())
                    .unwrap_or_default();
                s.avisar(fx("analise-exportada_em", &[("p", vx(&pasta))]));
                true
            }
            Err(e) => {
                s.falhar(e.to_string());
                false
            }
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        s: &mut Sessao,
        cartoes: &[Indicador],
        simulado: Vec<(String, String, f64)>,
    ) {
        crate::comum::cabecalho(ui, tx("analise-titulo"), tx("analise-explicacao"), None);
        if s.unidade.is_none() {
            return;
        }
        let hoje = util::hoje();
        if self.mes.is_empty() {
            self.escolher(s, &mes_padrao(&hoje));
        } else if self.carregado.as_deref() != Some(self.mes.trim()) && mes_valido(&self.mes) {
            let m = self.mes.trim().to_string();
            self.escolher(s, &m);
        }
        let ja: Vec<AnaliseCritica> = gravadas(s);
        if ja.is_empty() {
            crate::comum::primeiro_passo(ui, tx("analise-primeiro_passo"));
        }

        ui.horizontal(|ui| {
            let rotulo_mes = ui.label(tx("analise-mes")).id;
            if ui
                .small_button("◀")
                .on_hover_text(tx("analise-mes_anterior"))
                .clicked()
            {
                let m = mes_anterior(&self.mes);
                self.escolher(s, &m);
            }
            ui.add(egui::TextEdit::singleline(&mut self.mes).desired_width(70.0))
                .on_hover_text(tx("analise-mes_dica"))
                .labelled_by(rotulo_mes);
            if ui
                .small_button("▶")
                .on_hover_text(tx("analise-mes_seguinte"))
                .clicked()
            {
                let m = mes_seguinte(&self.mes);
                self.escolher(s, &m);
            }
            if !ja.is_empty() {
                ui.separator();
                ui.weak(tx("analise-gravadas"));
                for a in ja.iter().take(6) {
                    if ui.small_button(&a.mes).clicked() {
                        let m = a.mes.clone();
                        self.escolher(s, &m);
                    }
                }
            }
        });
        if !mes_valido(&self.mes) {
            ui.colored_label(crate::comum::AMBAR, tx("analise-mes_invalido"));
            return;
        }
        let mes = self.mes.trim().to_string();
        let periodo = comparativo(s, &mes);
        ui.add_space(6.0);
        ui.strong(fx("analise-no_mes", &[("p", vx(&periodo.texto()))]));
        egui::Grid::new("analise_numeros")
            .striped(true)
            .spacing([18.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    tx("painel-p_indicador"),
                    tx("painel-p_no_periodo"),
                    tx("painel-p_no_anterior"),
                    tx("painel-p_variacao"),
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for l in periodo.linhas() {
                    ui.label(l.titulo);
                    if l.piorou {
                        ui.colored_label(crate::comum::AMBAR, &l.valor);
                    } else {
                        ui.label(&l.valor);
                    }
                    ui.label(l.anterior.unwrap_or_else(|| "–".into()));
                    ui.label(l.variacao.unwrap_or_else(|| "–".into()));
                    ui.end_row();
                }
            });

        let postos = crate::comum::postos(s);
        let par = pareto(s, &mes, &postos);
        ui.add_space(8.0);
        ui.strong(tx("analise-pareto"));
        if par.is_empty() {
            ui.weak(tx("analise-sem_nc"));
        } else {
            egui::Grid::new("analise_pareto")
                .striped(true)
                .spacing([18.0, 4.0])
                .show(ui, |ui| {
                    for c in [
                        tx("analise-defeito"),
                        tx("analise-pecas"),
                        tx("analise-parte"),
                        tx("analise-acumulado"),
                    ] {
                        ui.strong(c);
                    }
                    ui.end_row();
                    for l in par.iter().take(PARETO_MAX) {
                        ui.label(&l.grupo);
                        ui.label(format!("{:.0}", l.pecas));
                        ui.label(pct(l.parte));
                        ui.label(pct(l.acumulado));
                        ui.end_row();
                    }
                });
        }

        // O que está pendente hoje: os cartões do painel que pedem ação.
        ui.add_space(8.0);
        ui.strong(tx("analise-pendente_hoje"));
        let alertas: Vec<&Indicador> = cartoes.iter().filter(|c| c.alerta).collect();
        if alertas.is_empty() {
            ui.weak(tx("painel-nada_pede_acao"));
        } else {
            for c in alertas {
                ui.colored_label(
                    crate::comum::AMBAR,
                    format!("{}: {} ({})", c.titulo, c.valor, c.detalhe),
                );
            }
        }

        ui.add_space(10.0);
        ui.strong(tx("analise-ata"));
        egui::Grid::new("analise_ata")
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                let r = ui.label(tx("analise-participantes"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.participantes)
                        .desired_width(520.0)
                        .hint_text(tx("analise-participantes_dica")),
                )
                .labelled_by(r.id);
                ui.end_row();
                let r = ui.label(tx("analise-decisoes"));
                ui.add(
                    egui::TextEdit::multiline(&mut self.decisoes)
                        .desired_width(520.0)
                        .desired_rows(5)
                        .hint_text(tx("analise-decisoes_dica")),
                )
                .labelled_by(r.id);
                ui.end_row();
            });
        if let Some(a) = do_mes(s, &mes) {
            ui.weak(fx(
                "analise-gravada_por",
                &[("a", vx(&a.autor)), ("e", vx(&a.gravado_em))],
            ));
        }
        ui.horizontal(|ui| {
            if ui.button(tx("analise-gravar")).clicked() {
                gravar(s, &mes, &self.participantes, &self.decisoes);
            }
            if ui
                .button(tx("painel-exportar"))
                .on_hover_text(tx("analise-exportar_dica"))
                .clicked()
            {
                self.exportar(cartoes, simulado, s);
            }
        });
    }
}

/// Desenha a tela da análise com os cartões e a simulação do app.
pub fn ui(app: &mut App, ui: &mut egui::Ui) {
    let cartoes = crate::painel::indicadores(app);
    let simulado = crate::painel::simulados(app);
    app.analise.ui(ui, &mut app.sessao, &cartoes, simulado);
}
