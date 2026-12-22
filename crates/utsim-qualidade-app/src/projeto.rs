//! O projeto do app: o modelo `.ron` do UTSim que as telas de análise usam juntas
//! (Simulação de qualidade, Custo da qualidade, CEP e Planos). Ele é escolhido uma vez, na
//! faixa do alto dessas telas ou abrindo o modelo na tela Modelo. Sem projeto, o app trabalha
//! em estudo avulso: o CEP, os Planos e as Ferramentas funcionam com dados digitados ou
//! importados.

use eframe::egui;
use utsim_posto::Unidade;
use utsim_posto_ui::Sessao;

use crate::comum::AMBAR;
use crate::texto::{fx, tx, vx};

/// Uma característica medida do modelo do projeto e o nó que a mede.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caracteristica {
    pub nome: String,
    pub objeto: String,
}

/// O que a faixa pede ao app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pedido {
    /// Abrir o modelo do projeto na tela Modelo.
    AbrirNoModelo,
}

#[derive(Default)]
pub struct Projeto {
    /// O caminho do modelo como a unidade guarda (relativo à pasta da unidade quando o
    /// arquivo está dentro dela). Vazio: estudo avulso.
    pub modelo: String,
    /// O caminho já passado às telas (para saber quando mudou).
    propagado: String,
    /// A gravação do gêmeo digital (a pasta da sessão, a pasta das sessões ou um `.jsonl`):
    /// os dados reais dos sensores. Vazia: sem gêmeo.
    pub gravacao: String,
    gravacao_propagada: String,
    /// As características medidas do modelo, lidas quando o projeto muda.
    pub caracteristicas: Vec<Caracteristica>,
    /// Os nós do modelo e os tipos de defeito que ele gera (os menus das não conformidades).
    pub objetos: Vec<String>,
    pub defeitos: Vec<String>,
    /// O erro ao ler o modelo do projeto, se houve.
    pub erro: Option<String>,
    /// A pessoa pediu para ver a faixa sem ter modelo nem gravação.
    pub aberta: bool,
}

impl Projeto {
    /// Sem modelo, gravação nem posto ligado a um modelo, a faixa fica numa linha até a
    /// pessoa pedir.
    pub fn fechada(&self, u: Option<&Unidade>) -> bool {
        !self.aberta && self.avulso() && !self.gemeo() && modelos_dos_postos(u).is_empty()
    }

    /// A faixa fechada: o botão que a abre.
    pub fn faixa_fechada(&mut self, ui: &mut egui::Ui) {
        if ui
            .add(
                egui::Button::new(
                    egui::RichText::new(tx("projeto-abrir_faixa"))
                        .color(ui.visuals().weak_text_color()),
                )
                .frame(false),
            )
            .on_hover_text(tx("projeto-abrir_faixa_dica"))
            .clicked()
        {
            self.aberta = true;
        }
    }

    /// Sem modelo: estudo avulso.
    pub fn avulso(&self) -> bool {
        self.modelo.trim().is_empty()
    }

    /// Há gravação do gêmeo: o projeto é um Gêmeo Digital.
    pub fn gemeo(&self) -> bool {
        !self.gravacao.trim().is_empty()
    }

    /// A gravação mudou desde a última vez? Devolve a nova, que o app passa ao CEP.
    pub fn mudou_gravacao(&mut self) -> Option<String> {
        if self.gravacao == self.gravacao_propagada {
            return None;
        }
        self.gravacao_propagada = self.gravacao.clone();
        Some(self.gravacao.trim().to_string())
    }

    /// Usa este modelo como projeto.
    pub fn usar(&mut self, modelo: impl Into<String>) {
        self.modelo = modelo.into();
    }

    /// Sem projeto: estudo avulso (sem modelo e sem gravação do gêmeo).
    pub fn largar(&mut self) {
        self.modelo.clear();
        self.gravacao.clear();
    }

    /// Quando a unidade ainda não tem projeto e todos os postos com modelo apontam para o
    /// mesmo arquivo, ele vira o projeto.
    pub fn sugerir(&mut self, u: Option<&Unidade>) {
        if !self.avulso() {
            return;
        }
        let modelos = modelos_dos_postos(u);
        if let [unico] = modelos.as_slice() {
            self.modelo = unico.clone();
        }
    }

    /// O projeto mudou desde a última vez? Se mudou, relê as características do modelo e
    /// devolve o caminho novo, que o app passa às telas.
    pub fn mudou(&mut self, u: Option<&Unidade>) -> Option<String> {
        if self.modelo == self.propagado {
            return None;
        }
        self.propagado = self.modelo.clone();
        self.caracteristicas.clear();
        self.objetos.clear();
        self.defeitos.clear();
        self.erro = None;
        if let (false, Some(u)) = (self.avulso(), u) {
            match utsim_posto_ui::util::carregar_modelo(u, &self.modelo) {
                Ok(m) => {
                    self.caracteristicas = caracteristicas(&m);
                    self.objetos = m.objects.iter().map(|o| o.name.clone()).collect();
                    let mut d: Vec<String> = m
                        .objects
                        .iter()
                        .flat_map(|o| o.quality.iter())
                        .flat_map(|q| q.defects.iter().map(|d| d.name.clone()))
                        .collect();
                    d.sort();
                    d.dedup();
                    self.defeitos = d;
                }
                Err(e) => self.erro = Some(e),
            }
        }
        Some(self.modelo.trim().to_string())
    }

    /// A faixa do projeto, no alto das telas de análise: o modo (estudo avulso ou projeto
    /// simulado), o arquivo do modelo e as ações.
    pub fn faixa(&mut self, ui: &mut egui::Ui, s: &Sessao) -> Option<Pedido> {
        let mut pedido = None;
        let modelos = modelos_dos_postos(s.unidade.as_ref());
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(tx("projeto-projeto"))
                    .small()
                    .strong()
                    .color(ui.visuals().weak_text_color()),
            );
            if self.gemeo() {
                selo(ui, tx("projeto-gemeo_digital"), GEMEO)
                    .on_hover_text(tx("projeto-gemeo_digital_dica"));
            } else if self.avulso() {
                let cor = ui.visuals().weak_text_color();
                selo(ui, tx("projeto-estudo_avulso"), cor)
                    .on_hover_text(tx("projeto-estudo_avulso_dica"));
            } else {
                selo(ui, tx("projeto-projeto_simulado"), AMBAR)
                    .on_hover_text(tx("projeto-projeto_simulado_dica"));
            }
            utsim_posto_ui::util::campo_modelo(ui, &mut self.modelo, s.unidade.as_ref(), 380.0);
            if !modelos.is_empty() {
                egui::ComboBox::from_id_salt("projeto_modelos_dos_postos")
                    .selected_text(tx("projeto-modelos_dos_postos"))
                    .show_ui(ui, |ui| {
                        for m in &modelos {
                            ui.selectable_value(&mut self.modelo, m.clone(), m);
                        }
                    });
            }
            if !self.avulso() || self.gemeo() {
                if !self.avulso()
                    && ui
                        .button(tx("projeto-abrir_na_tela_modelo"))
                        .on_hover_text(tx("projeto-abrir_na_tela_modelo_dica"))
                        .clicked()
                {
                    pedido = Some(Pedido::AbrirNoModelo);
                }
                if ui
                    .button(tx("projeto-trabalhar_avulso"))
                    .on_hover_text(tx("projeto-trabalhar_avulso_dica"))
                    .clicked()
                {
                    self.largar();
                }
            }
        });
        // A gravação do gêmeo: os dados reais que o CEP lê.
        ui.horizontal(|ui| {
            let rotulo = ui.label(
                egui::RichText::new(tx("projeto-gravacao_do_gemeo"))
                    .small()
                    .color(ui.visuals().weak_text_color()),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.gravacao)
                    .hint_text(tx("projeto-gravacao_dica"))
                    .desired_width(380.0),
            )
            .labelled_by(rotulo.id);
            if ui
                .button(utsim_ui_tema::arquivos::Textos::atual().procurar)
                .on_hover_text(tx("projeto-procurar_gravacao_dica"))
                .clicked()
            {
                let inicio = if self.gemeo() {
                    self.gravacao.clone()
                } else {
                    s.unidade
                        .as_ref()
                        .map(|u| u.raiz().display().to_string())
                        .unwrap_or_default()
                };
                if let Some(p) = utsim_ui_tema::arquivos::procurar(
                    utsim_ui_tema::arquivos::Tipo::Pasta,
                    tx("projeto-escolha_a_gravacao"),
                    &[],
                    &inicio,
                ) {
                    self.gravacao = p.display().to_string();
                }
            }
            if self.gemeo() && ui.button(tx("projeto-sem_gravacao")).clicked() {
                self.gravacao.clear();
            }
        });
        if let Some(e) = &self.erro {
            ui.colored_label(
                ui.visuals().error_fg_color,
                fx("projeto-nao_consegui_ler_o_modelo", &[("e", vx(e))]),
            );
        } else if !self.avulso() && self.modelo == self.propagado {
            ui.label(
                egui::RichText::new(fx(
                    "projeto-caracteristicas_medidas",
                    &[("n", vx(&self.caracteristicas.len()))],
                ))
                .small()
                .color(ui.visuals().weak_text_color()),
            );
        }
        pedido
    }
}

/// A cor do Gêmeo Digital (dados reais dos sensores).
pub const GEMEO: egui::Color32 = egui::Color32::from_rgb(70, 180, 150);

/// O selo do modo: texto em maiúsculas com borda na cor dele.
pub fn selo(ui: &mut egui::Ui, texto: &str, cor: egui::Color32) -> egui::Response {
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, cor.gamma_multiply(0.75)))
        .corner_radius(3.0)
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(texto.to_uppercase())
                    .small()
                    .strong()
                    .color(cor),
            )
        })
        .response
}

/// Os modelos ligados aos postos da unidade, sem repetir.
pub fn modelos_dos_postos(u: Option<&Unidade>) -> Vec<String> {
    let mut v: Vec<String> = u
        .map(|u| u.postos())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.modelo)
        .filter(|m| !m.trim().is_empty())
        .collect();
    v.sort();
    v.dedup();
    v
}

/// As características medidas do modelo, na ordem dos nós.
pub fn caracteristicas(m: &utsim_model::Model) -> Vec<Caracteristica> {
    m.objects
        .iter()
        .flat_map(|o| {
            o.quality.iter().flat_map(move |q| {
                q.characteristics.iter().map(move |c| Caracteristica {
                    nome: c.name.clone(),
                    objeto: o.name.clone(),
                })
            })
        })
        .collect()
}

/// A dica das telas que precisam de um modelo quando o app está em estudo avulso.
pub fn sem_projeto(ui: &mut egui::Ui) {
    ui.label(
        egui::RichText::new(tx("projeto-esta_tela_roda_o_modelo"))
            .color(ui.visuals().weak_text_color()),
    );
}

/// [`sem_projeto`] numa tela que só existe com o modelo: no quadro do primeiro passo.
pub fn sem_projeto_passo(ui: &mut egui::Ui) {
    crate::comum::primeiro_passo(ui, tx("projeto-esta_tela_roda_o_modelo"));
}
