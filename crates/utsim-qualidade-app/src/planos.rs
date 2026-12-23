//! Tela dos planos de controle e de inspeção por posto, com o painel de amostragem por
//! atributos (projeto pelos riscos, curva OC, AOQL e relatório HTML).

use crate::texto::{dx, fx, sx, tx, vx};
use eframe::egui;
use egui_plot::{Line, Plot, PlotPoints};
use utsim_idiomas::numero_ou_traco;
use utsim_posto_ui::{Sessao, util};
use utsim_qualidade_core::amostragem::{
    self, Distribuicao, Plano, PlanoCadastrado, Riscos, aoql, curva, desempenho, planos_csv,
};
use utsim_qualidade_core::planos::{
    CARTAS, CONTROLE, INSPECAO, LinhaControle, LinhaInspecao, sugerir,
};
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
            Dist::Binomial => tx("planos-binomial"),
            Dist::Hipergeometrica => tx("planos-hipergeometrica_lote"),
            Dist::Poisson => tx("planos-poisson"),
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
            self.mensagem = tx("planos-informe_o_tamanho_do_lote").into();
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
            None => self.mensagem = tx("planos-nenhum_plano_atende_os_dois").into(),
        }
    }

    /// Usa o `n` e o `c` digitados (plano simples).
    pub fn digitado(&mut self) {
        self.mensagem.clear();
        if self.n == 0 {
            self.mensagem = tx("planos-a_amostra_deve_ter_ao").into();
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
    /// O lançamento de medições numa linha do plano de controle.
    pub coleta: crate::coleta::Coleta,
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
            s.falhar(tx("planos-informe_a_caracteristica"));
            self.controle = Some(l);
            return false;
        }
        l.posto = self.posto.clone();
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let r = u.gravar(CONTROLE, &l.id, &l);
        s.resultado(r, tx("planos-linha_do_plano_de_controle"))
            .is_some()
    }

    /// Grava a linha de inspeção em edição, com o plano do painel quando a linha o pedir.
    pub fn gravar_inspecao(&mut self, s: &mut Sessao) -> bool {
        let Some(mut l) = self.inspecao.take() else {
            return false;
        };
        if l.o_que.trim().is_empty() {
            s.falhar(tx("planos-informe_o_que_e_inspecionado"));
            self.inspecao = Some(l);
            return false;
        }
        l.posto = self.posto.clone();
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let r = u.gravar(INSPECAO, &l.id, &l);
        s.resultado(r, tx("planos-linha_do_plano_de_inspecao"))
            .is_some()
    }

    pub fn remover(&mut self, s: &mut Sessao, colecao: &str, id: &str) {
        let Some(u) = s.unidade.as_mut() else {
            return;
        };
        let r = u.remover(colecao, id);
        s.resultado(r, tx("planos-linha_removida"));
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
        s.avisar(fx(
            "planos-linha_s_de_controle_e",
            &[("c", vx(&c.len())), ("i", vx(&i.len()))],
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
        s.avisar(fx("planos-linha_s_gravada_s", &[("n", vx(&n))]));
        n
    }

    /// Grava o HTML do plano de amostragem do painel em `relatorios/`.
    pub fn gravar_html(&mut self, s: &mut Sessao) -> bool {
        let Some(doc) = self.amostragem.html() else {
            s.falhar(tx("planos-projete_ou_digite_um_plano"));
            return false;
        };
        let Some(u) = s.unidade.as_ref() else {
            return false;
        };
        match u.gravar_relatorio("plano_amostragem.html", doc.as_bytes()) {
            Ok(p) => {
                s.avisar(fx(
                    "planos-relatorio_gravado_em",
                    &[("p", vx(&p.display()))],
                ));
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
        // Sem unidade o app volta ao Início (`App::telas`).
        let Some(u) = s.unidade.as_ref() else {
            return;
        };
        let postos = u.postos();
        crate::comum::cabecalho(
            ui,
            tx("planos-planos_de_controle_e_de"),
            tx("cabecalho-planos"),
            None,
        );
        if postos.is_empty() {
            crate::comum::primeiro_passo_em(
                ui,
                tx("planos-crie_ou_importe_postos_na"),
                &[
                    (crate::app::Tela::Postos, tx("app-postos")),
                    (crate::app::Tela::Importar, tx("app-importar")),
                ],
            );
            return;
        }
        if !postos.iter().any(|p| p.id == self.posto) {
            self.posto = postos[0].id.clone();
        }
        ui.horizontal(|ui| {
            ui.label(tx("planos-posto"));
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
            // O modelo vem do projeto (a faixa do alto).
            if ui
                .add_enabled(
                    !self.modelo.trim().is_empty(),
                    egui::Button::new(tx("planos-sugerir_do_modelo")),
                )
                .on_disabled_hover_text(tx("projeto-escolha_o_projeto_acima"))
                .clicked()
            {
                self.sugerir(s);
            }
        });
        if !self.sugestao_controle.is_empty() || !self.sugestao_inspecao.is_empty() {
            ui.group(|ui| {
                ui.strong(tx("planos-sugestoes_do_modelo"));
                for l in &self.sugestao_controle {
                    ui.label(fx(
                        "planos-controle_lie_lse",
                        &[
                            ("caracteristica", vx(&l.caracteristica)),
                            ("lie", sx(numero_ou_traco(l.lie))),
                            ("lse", sx(numero_ou_traco(l.lse))),
                        ],
                    ));
                }
                for l in &self.sugestao_inspecao {
                    ui.label(fx(
                        "planos-inspecao",
                        &[("o_que", vx(&l.o_que)), ("quando", vx(&l.quando))],
                    ));
                }
                ui.horizontal(|ui| {
                    if ui.button(tx("planos-gravar_as_sugestoes")).clicked() {
                        self.gravar_sugestoes(s);
                    }
                    if ui.button(tx("planos-descartar")).clicked() {
                        self.sugestao_controle.clear();
                        self.sugestao_inspecao.clear();
                    }
                });
            });
        }

        // Plano de controle.
        ui.separator();
        ui.strong(tx("planos-plano_de_controle"));
        let lc = Self::linhas_controle(s, &self.posto);
        let mut remover: Option<(&str, String)> = None;
        let mut editar_c = None;
        if lc.is_empty() {
            ui.weak(tx("planos-nenhuma_linha_neste_posto"));
        } else {
            egui::Grid::new("grade_controle")
                .striped(true)
                .show(ui, |ui| {
                    for c in [
                        tx("planos-caracteristica"),
                        tx("planos-lie"),
                        tx("planos-lse"),
                        tx("planos-alvo"),
                        tx("planos-carta"),
                        tx("planos-reacao"),
                        "",
                    ] {
                        ui.strong(c);
                    }
                    ui.end_row();
                    for l in &lc {
                        ui.label(&l.caracteristica);
                        ui.label(numero_ou_traco(l.lie));
                        ui.label(numero_ou_traco(l.lse));
                        ui.label(numero_ou_traco(l.alvo));
                        ui.label(nome_carta(&l.carta));
                        ui.label(&l.reacao);
                        ui.horizontal(|ui| {
                            if ui
                                .small_button(tx("coleta-lancar_medicoes"))
                                .on_hover_text(tx("coleta-lancar_medicoes_dica"))
                                .clicked()
                            {
                                self.coleta.abrir(&l.id);
                            }
                            if ui.small_button(tx("planos-editar")).clicked() {
                                editar_c = Some(l.clone());
                            }
                            if utsim_ui_tema::campos::botao_confirmado(
                                ui,
                                tx("planos-remover"),
                                ("linha_plano", format!("{CONTROLE}:{}", l.id)),
                            ) {
                                remover = Some((CONTROLE, l.id.clone()));
                            }
                        });
                        ui.end_row();
                    }
                });
        }
        if let Some(l) = lc.iter().find(|l| l.id == self.coleta.linha) {
            self.coleta.ui(ui, s, l);
        }
        if let Some(l) = editar_c {
            self.controle = Some(l);
        }
        if ui.button(tx("planos-nova_linha_de_controle")).clicked() {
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
                campo(ui, tx("planos-caracteristica"), &mut l.caracteristica);
                ui.horizontal(|ui| {
                    opcional(ui, tx("planos-lie"), &mut l.lie);
                    opcional(ui, tx("planos-lse"), &mut l.lse);
                    opcional(ui, tx("planos-alvo"), &mut l.alvo);
                    opcional(ui, tx("planos-sigma_da_medicao"), &mut l.sigma_medicao);
                });
                campo(ui, tx("planos-unidade_de_medida"), &mut l.unidade);
                campo(ui, tx("planos-metodo_e_instrumento"), &mut l.metodo);
                campo(ui, tx("planos-frequencia"), &mut l.frequencia);
                ui.horizontal(|ui| {
                    opcional(ui, tx("planos-intervalo_horas"), &mut l.intervalo_horas);
                    ui.weak(tx("planos-intervalo_horas_dica"));
                });
                ui.horizontal(|ui| {
                    let rotulo = ui.label(tx("planos-tamanho_da_amostra"));
                    ui.add(egui::DragValue::new(&mut l.tamanho_amostra).range(1..=1000))
                        .labelled_by(rotulo.id);
                    ui.label(tx("planos-carta"));
                    // As cartas que o CEP e as ferramentas leem (`planos::CARTAS`).
                    egui::ComboBox::from_id_salt("carta_controle")
                        .selected_text(nome_carta(&l.carta))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut l.carta, String::new(), "–");
                            for c in CARTAS {
                                ui.selectable_value(&mut l.carta, c.to_string(), nome_carta(c));
                            }
                        });
                    let mut msa = l.msa_aprovado.unwrap_or(false);
                    if ui.checkbox(&mut msa, tx("planos-msa_aprovada")).changed() {
                        l.msa_aprovado = Some(msa);
                    }
                });
                campo(ui, tx("planos-reacao_ao_sinal"), &mut l.reacao);
                campo(ui, tx("planos-linha_da_fmea"), &mut l.linha_fmea);
                ui.horizontal(|ui| {
                    gravar_c = ui.button(tx("planos-gravar_linha")).clicked();
                    cancelar_c = ui.button(tx("planos-cancelar")).clicked();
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
        ui.strong(tx("planos-plano_de_inspecao"));
        let li = Self::linhas_inspecao(s, &self.posto);
        let mut editar_i = None;
        if li.is_empty() {
            ui.weak(tx("planos-nenhuma_linha_neste_posto"));
        } else {
            egui::Grid::new("grade_inspecao")
                .striped(true)
                .show(ui, |ui| {
                    for c in [
                        tx("planos-o_que"),
                        tx("planos-como"),
                        tx("planos-quando"),
                        tx("planos-quem"),
                        tx("planos-amostragem"),
                        "",
                    ] {
                        ui.strong(c);
                    }
                    ui.end_row();
                    for l in &li {
                        ui.label(&l.o_que);
                        ui.label(&l.como);
                        ui.label(crate::datas::dt(&l.quando));
                        ui.label(&l.quem);
                        ui.label(match l.amostragem {
                            Some(Plano::Simples { n, c }) => {
                                fx("planos-n_c", &[("n", vx(&n)), ("c", vx(&c))])
                            }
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
                        });
                        ui.horizontal(|ui| {
                            if ui.small_button(tx("planos-editar")).clicked() {
                                editar_i = Some(l.clone());
                            }
                            if utsim_ui_tema::campos::botao_confirmado(
                                ui,
                                tx("planos-remover"),
                                ("linha_plano", format!("{INSPECAO}:{}", l.id)),
                            ) {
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
        if ui.button(tx("planos-nova_linha_de_inspecao")).clicked() {
            self.inspecao = Some(LinhaInspecao::default());
        }
        let mut gravar_i = false;
        let mut cancelar_i = false;
        let mut html = false;
        if self.inspecao.is_some() {
            ui.group(|ui| {
                if let Some(l) = self.inspecao.as_mut() {
                    campo(ui, tx("planos-o_que_e_inspecionado"), &mut l.o_que);
                    campo(ui, tx("planos-como"), &mut l.como);
                    campo(ui, tx("planos-quando"), &mut l.quando);
                    campo(ui, tx("planos-quem"), &mut l.quem);
                }
                self.painel_amostragem(ui);
                ui.horizontal(|ui| {
                    if ui.button(tx("planos-usar_este_plano_na_linha")).clicked()
                        && let Some(l) = self.inspecao.as_mut()
                    {
                        l.amostragem = self.amostragem.plano;
                        l.lote = (self.amostragem.lote > 0).then_some(self.amostragem.lote);
                    }
                    html = ui.button(tx("planos-gravar_html_da_amostragem")).clicked();
                });
                ui.horizontal(|ui| {
                    gravar_i = ui.button(tx("planos-gravar_linha")).clicked();
                    cancelar_i = ui.button(tx("planos-cancelar")).clicked();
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
        ui.strong(tx("planos-amostragem_por_atributos"));
        let a = &mut self.amostragem;
        ui.horizontal(|ui| {
            let rotulo = ui.label(tx("planos-p1"));
            ui.add(
                egui::DragValue::new(&mut a.riscos.p1)
                    .speed(0.001)
                    .range(0.0..=1.0)
                    .custom_parser(utsim_ui_tema::campos::ler_numero),
            )
            .labelled_by(rotulo.id);
            let rotulo = ui.label(tx("planos-alfa"));
            ui.add(
                egui::DragValue::new(&mut a.riscos.alfa)
                    .speed(0.005)
                    .range(0.0..=1.0)
                    .custom_parser(utsim_ui_tema::campos::ler_numero),
            )
            .labelled_by(rotulo.id);
            let rotulo = ui.label(tx("planos-p2"));
            ui.add(
                egui::DragValue::new(&mut a.riscos.p2)
                    .speed(0.001)
                    .range(0.0..=1.0)
                    .custom_parser(utsim_ui_tema::campos::ler_numero),
            )
            .labelled_by(rotulo.id);
            let rotulo = ui.label(tx("planos-beta"));
            ui.add(
                egui::DragValue::new(&mut a.riscos.beta)
                    .speed(0.005)
                    .range(0.0..=1.0)
                    .custom_parser(utsim_ui_tema::campos::ler_numero),
            )
            .labelled_by(rotulo.id);
        });
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("dist_amostragem")
                .selected_text(a.dist.nome())
                .show_ui(ui, |ui| {
                    for d in [Dist::Binomial, Dist::Hipergeometrica, Dist::Poisson] {
                        ui.selectable_value(&mut a.dist, d, d.nome());
                    }
                });
            ui.checkbox(&mut a.duplo, tx("planos-plano_duplo"));
            let rotulo = ui.label(tx("planos-lote"));
            ui.add(egui::DragValue::new(&mut a.lote).range(0..=10_000_000))
                .labelled_by(rotulo.id);
            if ui.button(tx("planos-projetar_pelos_riscos")).clicked() {
                a.projetar();
            }
        });
        ui.horizontal(|ui| {
            let rotulo = ui.label(tx("planos-ou_digite_n"));
            ui.add(egui::DragValue::new(&mut a.n).range(1..=100_000))
                .labelled_by(rotulo.id);
            let rotulo = ui.label(tx("planos-c"));
            ui.add(egui::DragValue::new(&mut a.c).range(0..=100_000))
                .labelled_by(rotulo.id);
            if ui.button(tx("planos-usar_n_e_c")).clicked() {
                a.digitado();
            }
        });
        ui.horizontal(|ui| {
            ui.label(tx("planos-planos_cadastrados_csv"));
            utsim_ui_tema::arquivos::campo(
                ui,
                &mut a.csv,
                utsim_ui_tema::arquivos::Tipo::Abrir,
                tx("planos-escolha_o_arquivo_csv"),
                &[utsim_ui_tema::arquivos::CSV],
                280.0,
            );
            if ui.button(tx("planos-importar")).clicked() {
                let caminho = a.csv.clone();
                a.mensagem = match a.importar_csv(&caminho) {
                    Ok(n) => fx("planos-plano_s_importado_s", &[("n", vx(&n))]),
                    Err(e) => e,
                };
            }
        });
        let mut escolhido = None;
        ui.horizontal_wrapped(|ui| {
            for c in &a.cadastrados {
                if ui
                    .small_button(fx("planos-usar", &[("nome", vx(&c.nome))]))
                    .clicked()
                {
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
                Plano::Simples { n, c } => {
                    fx("planos-plano_simples_n_c", &[("n", vx(&n)), ("c", vx(&c))])
                }
                Plano::Duplo { n1, c1, r1, n2, c2 } => fx(
                    "planos-plano_duplo_n1_c1_r1",
                    &[
                        ("n1", vx(&n1)),
                        ("c1", vx(&c1)),
                        ("r1", vx(&r1)),
                        ("n2", vx(&n2)),
                        ("c2", vx(&c2)),
                    ],
                ),
            });
            if let Some((p1, p2)) = a.pa_nos_riscos() {
                ui.label(fx(
                    "planos-pa_em_p1_pa_em",
                    &[
                        ("p1", dx(format!("{:.4}", p1))),
                        ("p2", dx(format!("{:.4}", p2))),
                    ],
                ));
            }
            if let Some((q, p)) = a.aoql() {
                ui.label(fx(
                    "planos-aoql_em_p_lote",
                    &[
                        ("q", dx(format!("{:.5}", q))),
                        ("p", dx(format!("{:.4}", p))),
                        ("lote", vx(&a.lote)),
                    ],
                ));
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
                .show(ui, |p| p.line(Line::new(tx("planos-pa_curva_oc"), pts)));
        }
    }
}

/// O nome de uma carta de `CARTAS` na língua de agora. Uma carta fora da lista (gravada à
/// mão numa versão antiga) aparece como está.
fn nome_carta(c: &str) -> String {
    match c {
        "" => "–".into(),
        "imr" => tx("planos-carta_imr").into(),
        "xbarr" => tx("planos-carta_xbarr").into(),
        "xbars" => tx("planos-carta_xbars").into(),
        "p" => tx("planos-carta_p").into(),
        "np" => tx("planos-carta_np").into(),
        "c" => tx("planos-carta_c").into(),
        "u" => tx("planos-carta_u").into(),
        outra => outra.into(),
    }
}
