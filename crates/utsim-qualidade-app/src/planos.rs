//! Tela dos planos de controle e de inspeção por posto, com o painel de amostragem por
//! atributos (projeto pelos riscos, curva OC, AOQL e relatório HTML).

use eframe::egui;
use egui_plot::{Line, Plot, PlotPoints};
use utsim_posto_ui::{Sessao, util};
use utsim_qualidade_core::amostragem::{
    self, Distribuicao, Plano, PlanoCadastrado, Riscos, aoql, curva, desempenho, planos_csv,
};
use utsim_qualidade_core::planos::{CONTROLE, INSPECAO, LinhaControle, LinhaInspecao, sugerir};
use utsim_qualidade_core::relatorio::html_amostragem;

use crate::comum::{VERMELHO, campo, opcional};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dist {
    Binomial,
    Hipergeometrica,
    Poisson,
}

impl Dist {
    fn nome(self) -> &'static str {
        match self {
            Dist::Binomial => "Binomial",
            Dist::Hipergeometrica => "Hipergeométrica (lote)",
            Dist::Poisson => "Poisson",
        }
    }
}

/// Painel de amostragem da linha de inspeção em edição.
pub struct PainelAmostragem {
    pub riscos: Riscos,
    pub dist: Dist,
    pub duplo: bool,
    pub lote: u64,
    pub n: u64,
    pub c: u64,
    pub plano: Option<Plano>,
    pub mensagem: String,
    pub csv: String,
    pub cadastrados: Vec<PlanoCadastrado>,
}

impl Default for PainelAmostragem {
    fn default() -> Self {
        PainelAmostragem {
            riscos: Riscos {
                p1: 0.01,
                alfa: 0.05,
                p2: 0.08,
                beta: 0.10,
            },
            dist: Dist::Binomial,
            duplo: false,
            lote: 1000,
            n: 50,
            c: 1,
            plano: None,
            mensagem: String::new(),
            csv: String::new(),
            cadastrados: Vec::new(),
        }
    }
}

impl PainelAmostragem {
    pub fn distribuicao(&self) -> Distribuicao {
        match self.dist {
            Dist::Binomial => Distribuicao::Binomial,
            Dist::Hipergeometrica => Distribuicao::Hipergeometrica { lote: self.lote },
            Dist::Poisson => Distribuicao::Poisson,
        }
    }

    /// Projeta o plano pelos quatro números (p1, alfa, p2, beta).
    pub fn projetar(&mut self) {
        self.mensagem.clear();
        let problemas = self.riscos.problemas();
        if !problemas.is_empty() {
            self.mensagem = problemas.join(". ");
            return;
        }
        if self.dist == Dist::Hipergeometrica && self.lote == 0 {
            self.mensagem = "Informe o tamanho do lote.".into();
            return;
        }
        let d = self.distribuicao();
        let p = if self.duplo {
            amostragem::projetar_duplo(&self.riscos, d)
        } else {
            amostragem::projetar_simples(&self.riscos, d)
        };
        match p {
            Some(p) => self.plano = Some(p),
            None => {
                self.mensagem = "Nenhum plano atende os dois riscos até o limite de busca.".into()
            }
        }
    }

    /// Usa o `n` e o `c` digitados (plano simples).
    pub fn digitado(&mut self) {
        self.mensagem.clear();
        if self.n == 0 {
            self.mensagem = "A amostra deve ter ao menos uma peça.".into();
            return;
        }
        self.plano = Some(Plano::Simples {
            n: self.n,
            c: self.c,
        });
    }

    /// Lê o CSV de planos cadastrados.
    pub fn importar_csv(&mut self, caminho: &str) -> Result<usize, String> {
        let texto =
            std::fs::read_to_string(caminho.trim()).map_err(|e| format!("{caminho}: {e}"))?;
        self.cadastrados = planos_csv(&texto)?;
        Ok(self.cadastrados.len())
    }

    /// Pa em p1 e em p2.
    pub fn pa_nos_riscos(&self) -> Option<(f64, f64)> {
        let plano = self.plano?;
        let d = self.distribuicao();
        Some((
            desempenho(plano, self.riscos.p1, d, None).pa,
            desempenho(plano, self.riscos.p2, d, None).pa,
        ))
    }

    /// AOQL com o lote informado.
    pub fn aoql(&self) -> Option<(f64, f64)> {
        let plano = self.plano?;
        (self.lote > 0).then(|| aoql(plano, self.distribuicao(), self.lote))
    }

    pub fn html(&self) -> Option<String> {
        let plano = self.plano?;
        let lote = (self.lote > 0).then_some(self.lote);
        Some(html_amostragem(
            plano,
            self.distribuicao(),
            lote,
            Some(&self.riscos),
        ))
    }
}

#[derive(Default)]
pub struct TelaPlanos {
    /// Id do posto escolhido.
    pub posto: String,
    pub modelo: String,
    pub sugestao_controle: Vec<LinhaControle>,
    pub sugestao_inspecao: Vec<LinhaInspecao>,
    pub controle: Option<LinhaControle>,
    pub inspecao: Option<LinhaInspecao>,
    pub amostragem: PainelAmostragem,
}

impl TelaPlanos {
    pub fn linhas_controle(s: &Sessao, posto: &str) -> Vec<LinhaControle> {
        s.unidade
            .as_ref()
            .map(|u| u.estado().lista::<LinhaControle>(CONTROLE))
            .unwrap_or_default()
            .into_iter()
            .filter(|l| l.posto == posto)
            .collect()
    }

    pub fn linhas_inspecao(s: &Sessao, posto: &str) -> Vec<LinhaInspecao> {
        s.unidade
            .as_ref()
            .map(|u| u.estado().lista::<LinhaInspecao>(INSPECAO))
            .unwrap_or_default()
            .into_iter()
            .filter(|l| l.posto == posto)
            .collect()
    }

    /// Grava a linha de controle em edição.
    pub fn gravar_controle(&mut self, s: &mut Sessao) -> bool {
        let Some(mut l) = self.controle.take() else {
            return false;
        };
        if l.caracteristica.trim().is_empty() {
            s.falhar("Informe a característica.");
            self.controle = Some(l);
            return false;
        }
        l.posto = self.posto.clone();
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let r = u.gravar(CONTROLE, &l.id, &l);
        s.resultado(r, "Linha do plano de controle gravada.")
            .is_some()
    }

    /// Grava a linha de inspeção em edição, com o plano do painel quando a linha o pedir.
    pub fn gravar_inspecao(&mut self, s: &mut Sessao) -> bool {
        let Some(mut l) = self.inspecao.take() else {
            return false;
        };
        if l.o_que.trim().is_empty() {
            s.falhar("Informe o que é inspecionado.");
            self.inspecao = Some(l);
            return false;
        }
        l.posto = self.posto.clone();
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let r = u.gravar(INSPECAO, &l.id, &l);
        s.resultado(r, "Linha do plano de inspeção gravada.")
            .is_some()
    }

    pub fn remover(&mut self, s: &mut Sessao, colecao: &str, id: &str) {
        let Some(u) = s.unidade.as_mut() else {
            return;
        };
        let r = u.remover(colecao, id);
        s.resultado(r, "Linha removida.");
    }

    /// Sugere as linhas do modelo, ligadas aos postos pelo objeto.
    pub fn sugerir(&mut self, s: &mut Sessao) {
        let Some(u) = s.unidade.as_ref() else {
            return;
        };
        let modelo = match util::carregar_modelo(u, &self.modelo) {
            Ok(m) => m,
            Err(e) => {
                s.falhar(e);
                return;
            }
        };
        let postos = u.postos();
        let (c, i) = sugerir(&modelo, |obj| {
            postos
                .iter()
                .find(|p| p.objeto.as_deref() == Some(obj))
                .map(|p| p.id.clone())
        });
        s.avisar(format!(
            "{} linha(s) de controle e {} de inspeção sugeridas. Confira e grave.",
            c.len(),
            i.len()
        ));
        self.sugestao_controle = c;
        self.sugestao_inspecao = i;
    }

    /// Grava as sugestões (as sem posto vão para o posto escolhido). Devolve quantas.
    pub fn gravar_sugestoes(&mut self, s: &mut Sessao) -> usize {
        let Some(u) = s.unidade.as_mut() else {
            return 0;
        };
        let mut n = 0;
        let posto = self.posto.clone();
        for mut l in std::mem::take(&mut self.sugestao_controle) {
            if l.posto.is_empty() {
                l.posto = posto.clone();
            }
            if u.gravar(CONTROLE, "", &l).is_ok() {
                n += 1;
            }
        }
        for mut l in std::mem::take(&mut self.sugestao_inspecao) {
            if l.posto.is_empty() {
                l.posto = posto.clone();
            }
            if u.gravar(INSPECAO, "", &l).is_ok() {
                n += 1;
            }
        }
        s.mudou();
        s.avisar(format!("{n} linha(s) gravada(s)."));
        n
    }

    /// Grava o HTML do plano de amostragem do painel em `relatorios/`.
    pub fn gravar_html(&mut self, s: &mut Sessao) -> bool {
        let Some(doc) = self.amostragem.html() else {
            s.falhar("Projete ou digite um plano antes.");
            return false;
        };
        let Some(u) = s.unidade.as_ref() else {
            return false;
        };
        match u.gravar_relatorio("plano_amostragem.html", doc.as_bytes()) {
            Ok(p) => {
                s.avisar(format!("Relatório gravado em {}", p.display()));
                true
            }
            Err(e) => {
                s.falhar(e.to_string());
                false
            }
        }
    }

    /// Começa a editar uma linha de inspeção (leva o plano dela ao painel).
    pub fn editar_inspecao(&mut self, l: LinhaInspecao) {
        if let Some(p) = l.amostragem {
            self.amostragem.plano = Some(p);
            if let Plano::Simples { n, c } = p {
                self.amostragem.n = n;
                self.amostragem.c = c;
            }
        }
        if let Some(lote) = l.lote {
            self.amostragem.lote = lote;
        }
        self.inspecao = Some(l);
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        let Some(u) = s.unidade.as_ref() else {
            ui.label("Abra uma unidade na tela inicial.");
            return;
        };
        let postos = u.postos();
        ui.heading("Planos de controle e de inspeção");
        if postos.is_empty() {
            ui.label("Crie ou importe postos na tela Postos.");
            return;
        }
        if !postos.iter().any(|p| p.id == self.posto) {
            self.posto = postos[0].id.clone();
        }
        ui.horizontal(|ui| {
            ui.label("Posto:");
            let nome = postos
                .iter()
                .find(|p| p.id == self.posto)
                .map_or("?", |p| p.nome.as_str());
            egui::ComboBox::from_id_salt("posto_planos")
                .selected_text(nome)
                .show_ui(ui, |ui| {
                    for p in &postos {
                        ui.selectable_value(&mut self.posto, p.id.clone(), &p.nome);
                    }
                });
            ui.label("Modelo (.ron):");
            utsim_posto_ui::util::campo_modelo(ui, &mut self.modelo, s.unidade.as_ref(), 320.0);
            if ui
                .add_enabled(
                    !self.modelo.trim().is_empty(),
                    egui::Button::new("Sugerir do modelo"),
                )
                .clicked()
            {
                self.sugerir(s);
            }
        });
        if !self.sugestao_controle.is_empty() || !self.sugestao_inspecao.is_empty() {
            ui.group(|ui| {
                ui.strong("Sugestões do modelo");
                for l in &self.sugestao_controle {
                    ui.label(format!(
                        "Controle: {} (LIE {:?}, LSE {:?})",
                        l.caracteristica, l.lie, l.lse
                    ));
                }
                for l in &self.sugestao_inspecao {
                    ui.label(format!("Inspeção: {} ({})", l.o_que, l.quando));
                }
                ui.horizontal(|ui| {
                    if ui.button("Gravar as sugestões").clicked() {
                        self.gravar_sugestoes(s);
                    }
                    if ui.button("Descartar").clicked() {
                        self.sugestao_controle.clear();
                        self.sugestao_inspecao.clear();
                    }
                });
            });
        }

        // Plano de controle.
        ui.separator();
        ui.strong("Plano de controle");
        let lc = Self::linhas_controle(s, &self.posto);
        let mut remover: Option<(&str, String)> = None;
        let mut editar_c = None;
        if lc.is_empty() {
            ui.weak("Nenhuma linha neste posto.");
        } else {
            egui::Grid::new("grade_controle")
                .striped(true)
                .show(ui, |ui| {
                    for c in [
                        "Característica",
                        "LIE",
                        "LSE",
                        "Alvo",
                        "Carta",
                        "Reação",
                        "",
                    ] {
                        ui.strong(c);
                    }
                    ui.end_row();
                    for l in &lc {
                        ui.label(&l.caracteristica);
                        ui.label(l.lie.map_or("–".into(), |v| v.to_string()));
                        ui.label(l.lse.map_or("–".into(), |v| v.to_string()));
                        ui.label(l.alvo.map_or("–".into(), |v| v.to_string()));
                        ui.label(&l.carta);
                        ui.label(&l.reacao);
                        ui.horizontal(|ui| {
                            if ui.small_button("Editar").clicked() {
                                editar_c = Some(l.clone());
                            }
                            if ui.small_button("Remover").clicked() {
                                remover = Some((CONTROLE, l.id.clone()));
                            }
                        });
                        ui.end_row();
                    }
                });
        }
        if let Some(l) = editar_c {
            self.controle = Some(l);
        }
        if ui.button("Nova linha de controle").clicked() {
            self.controle = Some(LinhaControle {
                carta: "imr".into(),
                tamanho_amostra: 1,
                ..LinhaControle::default()
            });
        }
        let mut gravar_c = false;
        let mut cancelar_c = false;
        if let Some(l) = self.controle.as_mut() {
            ui.group(|ui| {
                campo(ui, "Característica", &mut l.caracteristica);
                ui.horizontal(|ui| {
                    opcional(ui, "LIE", &mut l.lie);
                    opcional(ui, "LSE", &mut l.lse);
                    opcional(ui, "Alvo", &mut l.alvo);
                    opcional(ui, "Sigma da medição", &mut l.sigma_medicao);
                });
                campo(ui, "Unidade de medida", &mut l.unidade);
                campo(ui, "Método e instrumento", &mut l.metodo);
                campo(ui, "Frequência", &mut l.frequencia);
                ui.horizontal(|ui| {
                    ui.label("Tamanho da amostra");
                    ui.add(egui::DragValue::new(&mut l.tamanho_amostra).range(1..=1000));
                    ui.label("Carta");
                    ui.add(egui::TextEdit::singleline(&mut l.carta).desired_width(80.0));
                    let mut msa = l.msa_aprovado.unwrap_or(false);
                    if ui.checkbox(&mut msa, "MSA aprovada").changed() {
                        l.msa_aprovado = Some(msa);
                    }
                });
                campo(ui, "Reação ao sinal", &mut l.reacao);
                campo(ui, "Linha da FMEA", &mut l.linha_fmea);
                ui.horizontal(|ui| {
                    gravar_c = ui.button("Gravar linha").clicked();
                    cancelar_c = ui.button("Cancelar").clicked();
                });
            });
        }
        if gravar_c {
            self.gravar_controle(s);
        }
        if cancelar_c {
            self.controle = None;
        }

        // Plano de inspeção.
        ui.separator();
        ui.strong("Plano de inspeção");
        let li = Self::linhas_inspecao(s, &self.posto);
        let mut editar_i = None;
        if li.is_empty() {
            ui.weak("Nenhuma linha neste posto.");
        } else {
            egui::Grid::new("grade_inspecao")
                .striped(true)
                .show(ui, |ui| {
                    for c in ["O que", "Como", "Quando", "Quem", "Amostragem", ""] {
                        ui.strong(c);
                    }
                    ui.end_row();
                    for l in &li {
                        ui.label(&l.o_que);
                        ui.label(&l.como);
                        ui.label(&l.quando);
                        ui.label(&l.quem);
                        ui.label(match l.amostragem {
                            Some(Plano::Simples { n, c }) => format!("n={n}, c={c}"),
                            Some(Plano::Duplo { n1, c1, r1, n2, c2 }) => {
                                format!("n1={n1} c1={c1} r1={r1} n2={n2} c2={c2}")
                            }
                            None => "–".into(),
                        });
                        ui.horizontal(|ui| {
                            if ui.small_button("Editar").clicked() {
                                editar_i = Some(l.clone());
                            }
                            if ui.small_button("Remover").clicked() {
                                remover = Some((INSPECAO, l.id.clone()));
                            }
                        });
                        ui.end_row();
                    }
                });
        }
        if let Some(l) = editar_i {
            self.editar_inspecao(l);
        }
        if ui.button("Nova linha de inspeção").clicked() {
            self.inspecao = Some(LinhaInspecao::default());
        }
        let mut gravar_i = false;
        let mut cancelar_i = false;
        let mut html = false;
        if self.inspecao.is_some() {
            ui.group(|ui| {
                if let Some(l) = self.inspecao.as_mut() {
                    campo(ui, "O que é inspecionado", &mut l.o_que);
                    campo(ui, "Como", &mut l.como);
                    campo(ui, "Quando", &mut l.quando);
                    campo(ui, "Quem", &mut l.quem);
                }
                self.painel_amostragem(ui);
                ui.horizontal(|ui| {
                    if ui.button("Usar este plano na linha").clicked()
                        && let Some(l) = self.inspecao.as_mut()
                    {
                        l.amostragem = self.amostragem.plano;
                        l.lote = (self.amostragem.lote > 0).then_some(self.amostragem.lote);
                    }
                    html = ui.button("Gravar HTML da amostragem").clicked();
                });
                ui.horizontal(|ui| {
                    gravar_i = ui.button("Gravar linha").clicked();
                    cancelar_i = ui.button("Cancelar").clicked();
                });
            });
        }
        if html {
            self.gravar_html(s);
        }
        if gravar_i {
            self.gravar_inspecao(s);
        }
        if cancelar_i {
            self.inspecao = None;
        }
        if let Some((col, id)) = remover {
            self.remover(s, col, &id);
        }
    }

    fn painel_amostragem(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.strong("Amostragem por atributos");
        let a = &mut self.amostragem;
        ui.horizontal(|ui| {
            ui.label("p1");
            ui.add(
                egui::DragValue::new(&mut a.riscos.p1)
                    .speed(0.001)
                    .range(0.0..=1.0),
            );
            ui.label("alfa");
            ui.add(
                egui::DragValue::new(&mut a.riscos.alfa)
                    .speed(0.005)
                    .range(0.0..=1.0),
            );
            ui.label("p2");
            ui.add(
                egui::DragValue::new(&mut a.riscos.p2)
                    .speed(0.001)
                    .range(0.0..=1.0),
            );
            ui.label("beta");
            ui.add(
                egui::DragValue::new(&mut a.riscos.beta)
                    .speed(0.005)
                    .range(0.0..=1.0),
            );
        });
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("dist_amostragem")
                .selected_text(a.dist.nome())
                .show_ui(ui, |ui| {
                    for d in [Dist::Binomial, Dist::Hipergeometrica, Dist::Poisson] {
                        ui.selectable_value(&mut a.dist, d, d.nome());
                    }
                });
            ui.checkbox(&mut a.duplo, "plano duplo");
            ui.label("Lote");
            ui.add(egui::DragValue::new(&mut a.lote).range(0..=10_000_000));
            if ui.button("Projetar pelos riscos").clicked() {
                a.projetar();
            }
        });
        ui.horizontal(|ui| {
            ui.label("ou digite n");
            ui.add(egui::DragValue::new(&mut a.n).range(1..=100_000));
            ui.label("c");
            ui.add(egui::DragValue::new(&mut a.c).range(0..=100_000));
            if ui.button("Usar n e c").clicked() {
                a.digitado();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Planos cadastrados (CSV):");
            utsim_ui_tema::arquivos::campo(
                ui,
                &mut a.csv,
                utsim_ui_tema::arquivos::Tipo::Abrir,
                "Escolha o arquivo CSV",
                &[utsim_ui_tema::arquivos::CSV],
                280.0,
            );
            if ui.button("Importar").clicked() {
                let caminho = a.csv.clone();
                a.mensagem = match a.importar_csv(&caminho) {
                    Ok(n) => format!("{n} plano(s) importado(s)."),
                    Err(e) => e,
                };
            }
        });
        let mut escolhido = None;
        ui.horizontal_wrapped(|ui| {
            for c in &a.cadastrados {
                if ui.small_button(format!("Usar {}", c.nome)).clicked() {
                    escolhido = Some(c.plano);
                }
            }
        });
        if escolhido.is_some() {
            a.plano = escolhido;
        }
        if !a.mensagem.is_empty() {
            ui.colored_label(VERMELHO, &a.mensagem);
        }
        if let Some(plano) = a.plano {
            ui.label(match plano {
                Plano::Simples { n, c } => format!("Plano simples: n = {n}, c = {c}"),
                Plano::Duplo { n1, c1, r1, n2, c2 } => {
                    format!("Plano duplo: n1 = {n1}, c1 = {c1}, r1 = {r1}, n2 = {n2}, c2 = {c2}")
                }
            });
            if let Some((p1, p2)) = a.pa_nos_riscos() {
                ui.label(format!("Pa em p1 = {p1:.4}, Pa em p2 = {p2:.4}"));
            }
            if let Some((q, p)) = a.aoql() {
                ui.label(format!("AOQL = {q:.5} (em p = {p:.4}, lote {})", a.lote));
            }
            let pts: PlotPoints = curva(
                plano,
                a.distribuicao(),
                (a.lote > 0).then_some(a.lote),
                (a.riscos.p2 * 2.0).clamp(0.05, 1.0),
                101,
            )
            .iter()
            .map(|d| [d.p, d.pa])
            .collect();
            Plot::new("curva_oc")
                .height(200.0)
                .allow_scroll(false)
                .include_y(0.0)
                .include_y(1.0)
                .show(ui, |p| p.line(Line::new("Pa (curva OC)", pts)));
        }
    }
}
