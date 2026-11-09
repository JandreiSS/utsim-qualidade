//! Tela do controle estatístico de processo sobre dados reais: carta de fase I, limites
//! congelados, fase II, cartões de reação e comparação com o simulado. A origem do dado
//! fica sempre visível.

use eframe::egui;
use egui_plot::{Line, Plot, PlotPoints, Points};
use serde::{Deserialize, Serialize};
use utsim_posto_ui::{Sessao, Trabalho, util};
use utsim_qualidade_core::cep::{
    Cartao, Comparacao, Conjunto, Origem, cartoes, comparar, fase1, fase2,
};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_quality::{Chart, Limits, RuleSet};

use crate::comum::VERMELHO;

/// Coleção dos limites congelados.
pub const LIMITES: &str = "cep_limites";

/// Limites de uma fase I guardados na unidade.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LimitesCongelados {
    #[serde(default)]
    pub id: String,
    pub caracteristica: String,
    /// Arquivo (ou nome) dos dados do estudo e o SHA-256 deles.
    pub dados: String,
    pub hash: String,
    pub congelado_em: String,
    pub limites: Limits,
}

#[derive(Default)]
pub struct TelaCep {
    /// Dados do estudo (fase I).
    pub csv: String,
    /// Dados novos (fase II).
    pub csv2: String,
    /// 0 = valores individuais.
    pub subgrupo: usize,
    pub caracteristica: String,
    pub conjunto: Option<Conjunto>,
    pub carta1: Option<Chart>,
    pub limites: Option<Limits>,
    pub conjunto2: Option<Conjunto>,
    pub carta2: Option<Chart>,
    pub cartoes: Vec<Cartao>,
    /// Id da linha do plano de controle cuja reação vale para os cartões.
    pub linha: String,
    // Comparação com o simulado.
    pub modelo: String,
    pub caracteristica_modelo: String,
    pub replicacoes: u32,
    pub trabalho: Trabalho<Vec<f64>>,
    pub comparacao: Option<Comparacao>,
}

fn ler_conjunto(caminho: &str, subgrupo: usize) -> Result<Conjunto, String> {
    let c = caminho.trim();
    let bytes = std::fs::read(c).map_err(|e| format!("{c}: {e}"))?;
    let nome = std::path::Path::new(c)
        .file_name()
        .map_or(c.to_string(), |n| n.to_string_lossy().to_string());
    Conjunto::de_csv(
        &nome,
        Origem::Real,
        &bytes,
        (subgrupo > 0).then_some(subgrupo),
    )
}

impl TelaCep {
    pub fn novo() -> TelaCep {
        TelaCep {
            replicacoes: 5,
            ..TelaCep::default()
        }
    }

    pub fn linhas(s: &Sessao) -> Vec<LinhaControle> {
        s.unidade
            .as_ref()
            .map(|u| u.estado().lista(CONTROLE))
            .unwrap_or_default()
    }

    pub fn congelados(s: &Sessao) -> Vec<LimitesCongelados> {
        s.unidade
            .as_ref()
            .map(|u| u.estado().lista(LIMITES))
            .unwrap_or_default()
    }

    fn reacao(&self, s: &Sessao) -> String {
        Self::linhas(s)
            .into_iter()
            .find(|l| l.id == self.linha)
            .map(|l| l.reacao)
            .unwrap_or_default()
    }

    /// Lê o CSV do estudo e calcula a carta de fase I.
    pub fn importar(&mut self, s: &mut Sessao) -> bool {
        self.carta1 = None;
        self.carta2 = None;
        self.cartoes.clear();
        match ler_conjunto(&self.csv, self.subgrupo) {
            Ok(c) => {
                if self.caracteristica.trim().is_empty() {
                    self.caracteristica = c.nome.trim_end_matches(".csv").to_string();
                }
                self.conjunto = Some(c);
            }
            Err(e) => {
                self.conjunto = None;
                s.falhar(e);
                return false;
            }
        }
        self.calcular_fase1(s)
    }

    pub fn calcular_fase1(&mut self, s: &mut Sessao) -> bool {
        let Some(c) = &self.conjunto else {
            return false;
        };
        match fase1(c, &RuleSet::western_electric(), &[]) {
            Ok(ch) => {
                self.limites = Some(ch.limits.clone());
                self.cartoes = cartoes(&ch, &self.reacao(s));
                self.carta1 = Some(ch);
                s.avisar("Carta de fase I calculada.");
                true
            }
            Err(e) => {
                s.falhar(e);
                false
            }
        }
    }

    /// Guarda os limites da fase I na unidade.
    pub fn congelar(&mut self, s: &mut Sessao) -> bool {
        let (Some(l), Some(c)) = (self.limites.clone(), self.conjunto.as_ref()) else {
            s.falhar("Calcule a carta de fase I antes de congelar.");
            return false;
        };
        let reg = LimitesCongelados {
            id: String::new(),
            caracteristica: self.caracteristica.trim().to_string(),
            dados: c.nome.clone(),
            hash: c.hash.clone(),
            congelado_em: util::hoje(),
            limites: l,
        };
        let id = reg.caracteristica.clone();
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let r = u.gravar(LIMITES, &id, &reg);
        s.resultado(r, "Limites congelados na unidade.").is_some()
    }

    /// Fase II: aplica os limites congelados da característica aos dados novos.
    pub fn calcular_fase2(&mut self, s: &mut Sessao) -> bool {
        let Some(reg) = Self::congelados(s)
            .into_iter()
            .find(|r| r.caracteristica == self.caracteristica.trim())
        else {
            s.falhar("Não há limites congelados para esta característica.");
            return false;
        };
        let c = match ler_conjunto(&self.csv2, self.subgrupo) {
            Ok(c) => c,
            Err(e) => {
                s.falhar(e);
                return false;
            }
        };
        match fase2(&reg.limites, &c, &RuleSet::western_electric()) {
            Ok(ch) => {
                self.cartoes = cartoes(&ch, &self.reacao(s));
                self.carta2 = Some(ch);
                self.conjunto2 = Some(c);
                s.avisar("Fase II calculada com os limites congelados.");
                true
            }
            Err(e) => {
                s.falhar(e);
                false
            }
        }
    }

    /// Roda o modelo no fio de trabalho e junta os valores da característica.
    pub fn rodar_modelo(&mut self, s: &mut Sessao) {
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
        let nome = self.caracteristica_modelo.trim().to_string();
        let reps = self.replicacoes.max(1);
        s.avisar("Simulando o modelo...");
        self.trabalho.iniciar(move || {
            let r = utsim_qualidade_core::rodar(&modelo, Some(reps)).map_err(|e| e.to_string())?;
            let mut med: Vec<_> = r
                .medicoes
                .iter()
                .filter(|m| m.caracteristica == nome)
                .collect();
            med.sort_by(|a, b| {
                a.replicacao
                    .cmp(&b.replicacao)
                    .then(a.instante.total_cmp(&b.instante))
            });
            if med.is_empty() {
                return Err(format!("o modelo não mediu a característica '{nome}'"));
            }
            Ok(med.iter().map(|m| m.valor).collect())
        });
    }

    /// Compara o conjunto real com o simulado que chegou.
    pub fn comparar(&mut self, s: &mut Sessao) -> bool {
        let Some(valores) = self.trabalho.ok() else {
            return false;
        };
        let real = self.conjunto2.as_ref().or(self.conjunto.as_ref()).cloned();
        let Some(real) = real else {
            s.falhar("Importe os dados reais antes de comparar.");
            return false;
        };
        let sim = Conjunto::simulado(&self.caracteristica_modelo, valores);
        match comparar(&real, &sim) {
            Ok(c) => {
                self.comparacao = Some(c);
                true
            }
            Err(e) => {
                s.falhar(e);
                false
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        if s.unidade.is_none() {
            ui.label("Abra uma unidade na tela inicial.");
            return;
        }
        if self.replicacoes == 0 {
            self.replicacoes = 5;
        }
        if self.trabalho.sondar(ui.ctx()) {
            match self.trabalho.erro() {
                Some(e) => s.falhar(e.to_string()),
                None => {
                    if self.comparar(s) {
                        s.avisar("Comparação pronta.");
                    }
                }
            }
        }
        ui.heading("Controle estatístico do processo");
        ui.horizontal(|ui| {
            ui.label("Característica:");
            ui.add(egui::TextEdit::singleline(&mut self.caracteristica).desired_width(160.0));
            ui.label("Linha do plano de controle (reação):");
            let linhas = Self::linhas(s);
            let nome = linhas
                .iter()
                .find(|l| l.id == self.linha)
                .map_or("(nenhuma)".to_string(), |l| l.caracteristica.clone());
            egui::ComboBox::from_id_salt("linha_cep")
                .selected_text(nome)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.linha, String::new(), "(nenhuma)");
                    for l in &linhas {
                        ui.selectable_value(&mut self.linha, l.id.clone(), &l.caracteristica);
                    }
                });
        });

        // Fase I.
        ui.separator();
        ui.strong("Fase I: estimar os limites");
        csv_campo(ui, "CSV do estudo", &mut self.csv);
        ui.horizontal(|ui| {
            ui.label("Tamanho do subgrupo (0: valores individuais)");
            ui.add(egui::DragValue::new(&mut self.subgrupo).range(0..=25));
            if ui
                .add_enabled(
                    !self.csv.trim().is_empty(),
                    egui::Button::new("Importar e calcular"),
                )
                .clicked()
            {
                self.importar(s);
            }
        });
        if let Some(c) = &self.conjunto {
            ui.label(format!(
                "Origem: {} · {} · {} subgrupo(s) · SHA-256 {}",
                c.origem.nome(),
                c.nome,
                c.subgrupos.len(),
                c.hash.get(..12).unwrap_or("")
            ));
            for a in &c.avisos {
                ui.colored_label(VERMELHO, a);
            }
        }
        if let Some(ch) = &self.carta1 {
            ui.label(if ch.in_control() {
                "Processo sob controle na fase I."
            } else {
                "Há sinais na fase I: ache a causa antes de congelar."
            });
            desenhar_carta(ui, "carta_fase1", ch);
            if ui.button("Congelar limites").clicked() {
                self.congelar(s);
            }
        }
        let congelados = Self::congelados(s);
        if let Some(r) = congelados
            .iter()
            .find(|r| r.caracteristica == self.caracteristica.trim())
        {
            ui.label(format!(
                "Limites congelados de '{}' em {} (dados {}).",
                r.caracteristica, r.congelado_em, r.dados
            ));
        }

        // Fase II.
        ui.separator();
        ui.strong("Fase II: dados novos com os limites congelados");
        csv_campo(ui, "CSV novo", &mut self.csv2);
        if ui
            .add_enabled(
                !self.csv2.trim().is_empty(),
                egui::Button::new("Aplicar limites congelados"),
            )
            .clicked()
        {
            self.calcular_fase2(s);
        }
        if let Some(c) = &self.conjunto2 {
            ui.label(format!(
                "Origem: {} · {} · {} subgrupo(s)",
                c.origem.nome(),
                c.nome,
                c.subgrupos.len()
            ));
        }
        if let Some(ch) = &self.carta2 {
            desenhar_carta(ui, "carta_fase2", ch);
        }

        // Cartões de reação.
        if !self.cartoes.is_empty() {
            ui.separator();
            ui.strong("Cartões de reação");
            for c in &mut self.cartoes {
                ui.horizontal(|ui| {
                    ui.colored_label(
                        VERMELHO,
                        format!("Subgrupo {} ({}, regra {})", c.subgrupo, c.painel, c.regra),
                    );
                    ui.label(if c.reacao.is_empty() {
                        "sem reação cadastrada no plano de controle"
                    } else {
                        c.reacao.as_str()
                    });
                    ui.checkbox(&mut c.tratado, "tratado");
                });
            }
        }

        // Comparação com o simulado.
        ui.separator();
        ui.strong("Comparar com o simulado");
        ui.horizontal(|ui| {
            ui.label("Modelo (.ron):");
            utsim_posto_ui::util::campo_modelo(ui, &mut self.modelo, s.unidade.as_ref(), 300.0);
            ui.label("Característica do modelo:");
            ui.add(
                egui::TextEdit::singleline(&mut self.caracteristica_modelo).desired_width(120.0),
            );
            ui.label("Replicações:");
            ui.add(egui::DragValue::new(&mut self.replicacoes).range(1..=1000));
            let livre = !self.trabalho.ocupado()
                && !self.modelo.trim().is_empty()
                && !self.caracteristica_modelo.trim().is_empty();
            if ui
                .add_enabled(livre, egui::Button::new("Simular e comparar"))
                .clicked()
            {
                self.rodar_modelo(s);
            }
            if self.trabalho.ocupado() {
                ui.spinner();
            }
        });
        if let Some(c) = &self.comparacao {
            ui.label("Origens: Real contra Simulado.");
            ui.label(format!(
                "Real: n = {}, média {:.4}, desvio {:.4}. Simulado: n = {}, média {:.4}, desvio {:.4}.",
                c.n_real, c.media_real, c.dp_real, c.n_simulado, c.media_simulada, c.dp_simulado
            ));
            ui.label(format!(
                "Diferença das médias {:.4} (IC 95 % {:.4} a {:.4}), p = {:.4}. Razão dos desvios {:.3}.",
                c.diferenca, c.ic95.0, c.ic95.1, c.p_valor, c.razao_dp
            ));
            ui.label(if c.media_compativel {
                "O modelo reproduz a média real."
            } else {
                "O modelo não reproduz a média real."
            });
            if let Some(i) = c.deriva_em {
                ui.colored_label(VERMELHO, format!("Deriva a partir do valor real {i}."));
            }
            let pts: PlotPoints = c
                .ewma_residuos
                .iter()
                .enumerate()
                .map(|(i, v)| [(i + 1) as f64, *v])
                .collect();
            Plot::new("ewma_residuos")
                .height(140.0)
                .allow_scroll(false)
                .show(ui, |p| p.line(Line::new("EWMA dos resíduos", pts)));
        }
    }
}

/// Um gráfico por painel da carta: pontos, linha central, limites e sinais.
pub fn desenhar_carta(ui: &mut egui::Ui, id: &str, ch: &Chart) {
    for (k, p) in ch.panels.iter().enumerate() {
        ui.label(&p.name);
        let valores: Vec<[f64; 2]> = p
            .values
            .iter()
            .enumerate()
            .filter_map(|(i, v)| v.map(|v| [(i + 1) as f64, v]))
            .collect();
        let linha = |v: &[f64]| -> PlotPoints {
            v.iter()
                .enumerate()
                .map(|(i, y)| [(i + 1) as f64, *y])
                .collect()
        };
        let sinais: Vec<[f64; 2]> = p
            .violations
            .iter()
            .filter_map(|v| {
                p.values
                    .get(v.index)
                    .copied()
                    .flatten()
                    .map(|y| [(v.index + 1) as f64, y])
            })
            .collect();
        Plot::new(format!("{id}_{k}"))
            .height(170.0)
            .allow_scroll(false)
            .show(ui, |pl| {
                pl.line(Line::new("valores", PlotPoints::new(valores)));
                pl.line(Line::new("central", linha(&p.center)));
                pl.line(Line::new("LSC", linha(&p.ucl)));
                pl.line(Line::new("LIC", linha(&p.lcl)));
                if !sinais.is_empty() {
                    pl.points(Points::new("sinais", PlotPoints::new(sinais)).radius(5.0));
                }
            });
    }
}

/// Campo de CSV com o botão "Procurar…".
fn csv_campo(ui: &mut egui::Ui, rotulo: &str, texto: &mut String) {
    use utsim_ui_tema::arquivos::{self, Tipo};
    ui.horizontal(|ui| {
        ui.label(rotulo);
        arquivos::campo(
            ui,
            texto,
            Tipo::Abrir,
            "Escolha o arquivo CSV",
            &[arquivos::CSV],
            360.0,
        );
    });
}
