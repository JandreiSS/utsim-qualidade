//! Tela do 8D: lista, edição das oito disciplinas e envio para a carteira do Seis Sigma.

use std::path::Path;

use eframe::egui::{self, RichText};
use utsim_ferramentas::ishikawa::SIX_M;
use utsim_lss_core::Id;
use utsim_lss_store::{Clock, Identity, SystemClock};
use utsim_posto_ui::{Sessao, util};
use utsim_qualidade_core::oito_d::{
    AcaoCorretiva, COLECAO, Causa, DISCIPLINAS, OitoD, Porque, Tarefa, Verificacao,
};
use utsim_qualidade_core::seis_sigma::{self, Envio};

use crate::comum::{AMBAR, VERMELHO, campo};

#[derive(Default)]
pub struct TelaOitoD {
    /// O 8D aberto para edição (cópia; só vai para a unidade ao clicar em Gravar).
    pub atual: Option<OitoD>,
    pub nova_pessoa: String,
    /// Pasta da carteira do Seis Sigma.
    pub carteira: String,
    pub nome: String,
    pub email: String,
    /// Id da pessoa nesta sessão (um só para todos os envios).
    pessoa: Option<Id>,
}

fn proximo_id(prefixo: &str, existentes: &[&str]) -> String {
    (1..)
        .map(|n| format!("{prefixo}{n}"))
        .find(|id| !existentes.iter().any(|e| e == id))
        .expect("sempre há um id livre")
}

/// Porquês sob `pai`, em profundidade: (posição na lista, nível).
fn ordem_porques(d: &OitoD, pai: &str, nivel: usize, out: &mut Vec<(usize, usize)>) {
    if nivel > 20 {
        return;
    }
    for (i, w) in d.porques.iter().enumerate() {
        if w.pai.as_deref() == Some(pai) {
            out.push((i, nivel));
            ordem_porques(d, &w.id, nivel + 1, out);
        }
    }
}

fn remover_porque(d: &mut OitoD, id: &str) {
    let mut sob = Vec::new();
    ordem_porques(d, id, 0, &mut sob);
    let mut ids: Vec<String> = sob.iter().map(|(i, _)| d.porques[*i].id.clone()).collect();
    ids.push(id.to_string());
    d.porques.retain(|w| !ids.contains(&w.id));
}

fn remover_causa(d: &mut OitoD, id: &str) {
    let mut sob = Vec::new();
    ordem_porques(d, id, 0, &mut sob);
    let ids: Vec<String> = sob.iter().map(|(i, _)| d.porques[*i].id.clone()).collect();
    d.porques.retain(|w| !ids.contains(&w.id));
    d.causas.retain(|c| c.id != id);
}

fn tarefa_ui(ui: &mut egui::Ui, t: &mut Tarefa, atrasada: bool) {
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut t.acao)
                .hint_text("ação")
                .desired_width(260.0),
        );
        ui.add(
            egui::TextEdit::singleline(&mut t.responsavel)
                .hint_text("responsável")
                .desired_width(120.0),
        );
        ui.add(
            egui::TextEdit::singleline(&mut t.prazo)
                .hint_text("prazo AAAA-MM-DD")
                .desired_width(110.0),
        );
        ui.checkbox(&mut t.feita, "feita");
        if atrasada {
            ui.colored_label(VERMELHO, "ATRASADA");
        }
    });
}

impl TelaOitoD {
    pub fn lista(s: &Sessao) -> Vec<OitoD> {
        let mut v: Vec<OitoD> = s
            .unidade
            .as_ref()
            .map(|u| u.estado().lista(COLECAO))
            .unwrap_or_default();
        v.sort_by(|a, b| a.aberto_em.cmp(&b.aberto_em).then(a.id.cmp(&b.id)));
        v
    }

    pub fn novo(&mut self, posto: &str) {
        self.atual = Some(OitoD {
            origem: "manual".into(),
            aberto_em: util::hoje(),
            posto: posto.to_string(),
            ..OitoD::default()
        });
    }

    /// Grava o 8D em edição. Devolve se gravou.
    pub fn gravar(&mut self, s: &mut Sessao) -> bool {
        let Some(d) = self.atual.as_mut() else {
            return false;
        };
        if d.titulo.trim().is_empty() {
            s.falhar("Informe o título do 8D.");
            return false;
        }
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        match u.gravar(COLECAO, &d.id.clone(), d) {
            Ok(id) => {
                d.id = id;
                s.mudou();
                s.avisar("8D gravado.");
                true
            }
            Err(e) => {
                s.falhar(e.to_string());
                false
            }
        }
    }

    pub fn remover(&mut self, s: &mut Sessao) {
        let Some(d) = self.atual.take() else {
            return;
        };
        if d.id.is_empty() {
            return;
        }
        if let Some(u) = s.unidade.as_mut() {
            let r = u.remover(COLECAO, &d.id);
            s.resultado(r, "8D removido.");
        }
    }

    /// Fecha o 8D com a data de hoje, só quando D1 a D7 estão feitas.
    pub fn encerrar(&mut self, s: &mut Sessao) -> bool {
        let Some(d) = self.atual.as_mut() else {
            return false;
        };
        if !d.pode_encerrar() {
            s.falhar("O 8D só encerra com D1 a D7 completas.");
            return false;
        }
        d.encerrado_em = util::hoje();
        s.avisar("8D encerrado. Grave para guardar.");
        true
    }

    /// Envia o 8D (já gravado) como ideia da carteira do Seis Sigma.
    pub fn enviar(&mut self, s: &mut Sessao) -> Result<Envio, String> {
        let r = self.enviar_interno(s);
        match &r {
            Ok(e) => s.avisar(format!(
                "8D enviado à carteira (ideia {}). Clique em Gravar para guardar o vínculo.",
                e.ideia
            )),
            Err(m) => s.falhar(m.clone()),
        }
        r
    }

    fn enviar_interno(&mut self, s: &Sessao) -> Result<Envio, String> {
        let Some(d) = self.atual.as_mut() else {
            return Err("Abra um 8D.".into());
        };
        if d.id.is_empty() {
            return Err("Grave o 8D antes de enviar.".into());
        }
        if self.carteira.trim().is_empty() {
            return Err("Informe a pasta da carteira do Seis Sigma.".into());
        }
        Identity::validate(&self.nome, &self.email)?;
        let pessoa = *self.pessoa.get_or_insert_with(|| SystemClock.new_id());
        let me = Identity {
            person: pessoa,
            name: self.nome.trim().to_string(),
            email: self.email.trim().to_string(),
        };
        let posto = s
            .unidade
            .as_ref()
            .and_then(|u| u.postos().into_iter().find(|p| p.id == d.posto))
            .map_or_else(|| d.posto.clone(), |p| p.nome);
        let envio = seis_sigma::enviar(
            Path::new(self.carteira.trim()),
            &me,
            &SystemClock,
            d,
            &posto,
        )?;
        d.ideia_seis_sigma = Some(envio.ideia.to_string());
        Ok(envio)
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        if s.unidade.is_none() {
            ui.label("Abra uma unidade na tela inicial.");
            return;
        }
        ui.heading("8D");
        if self.atual.is_none() {
            self.lista_ui(ui, s);
            return;
        }
        self.editor_ui(ui, s);
    }

    fn lista_ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        let hoje = util::hoje();
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let lista = Self::lista(s);
        if ui.button("Novo 8D").clicked() {
            self.novo(postos.first().map_or("", |p| p.id.as_str()));
        }
        if lista.is_empty() {
            ui.weak("Nenhum 8D nesta unidade.");
        }
        let mut abrir = None;
        egui::Grid::new("lista_8d").striped(true).show(ui, |ui| {
            for c in [
                "Título",
                "Posto",
                "Aberto em",
                "Próxima disciplina",
                "Alertas",
                "",
            ] {
                ui.strong(c);
            }
            ui.end_row();
            for d in &lista {
                ui.label(&d.titulo);
                ui.label(
                    postos
                        .iter()
                        .find(|p| p.id == d.posto)
                        .map_or(d.posto.as_str(), |p| p.nome.as_str()),
                );
                ui.label(&d.aberto_em);
                ui.label(match d.proxima() {
                    Some(i) => DISCIPLINAS[i].0,
                    None => "todas feitas",
                });
                let n = d.contencao_atrasada(&hoje).len();
                if n > 0 {
                    ui.colored_label(VERMELHO, format!("{n} contenção(ões) atrasada(s)"));
                } else {
                    ui.label("");
                }
                if ui.small_button("Abrir").clicked() {
                    abrir = Some(d.clone());
                }
                ui.end_row();
            }
        });
        if let Some(d) = abrir {
            self.atual = Some(d);
        }
    }

    fn editor_ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        let hoje = util::hoje();
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let mut gravar = false;
        let mut fechar = false;
        let mut remover = false;
        let mut encerrar = false;
        let enviar;
        {
            let Some(d) = self.atual.as_mut() else {
                return;
            };
            let completas = d.completas();
            let prox = d.proxima();
            let atr = d.contencao_atrasada(&hoje);
            let atrasadas: Vec<bool> = d
                .contencao
                .iter()
                .map(|t| atr.iter().any(|a| std::ptr::eq(*a, t)))
                .collect();
            let n_atrasadas = atrasadas.iter().filter(|a| **a).count();
            let pode_encerrar = d.pode_encerrar();

            ui.horizontal(|ui| {
                gravar = ui.button("Gravar").clicked();
                fechar = ui.button("Voltar à lista").clicked();
                remover = ui.button("Remover este 8D").clicked();
            });
            campo(ui, "Título", &mut d.titulo);
            ui.horizontal(|ui| {
                ui.label("Posto");
                let nome = postos
                    .iter()
                    .find(|p| p.id == d.posto)
                    .map_or("(nenhum)", |p| p.nome.as_str());
                egui::ComboBox::from_id_salt("posto_8d")
                    .selected_text(nome)
                    .show_ui(ui, |ui| {
                        for p in &postos {
                            ui.selectable_value(&mut d.posto, p.id.clone(), &p.nome);
                        }
                    });
                ui.label(format!("Origem: {} · aberto em {}", d.origem, d.aberto_em));
            });
            match prox {
                Some(i) => {
                    ui.colored_label(AMBAR, format!("Disciplina seguinte: {}", DISCIPLINAS[i].0));
                }
                None => {
                    ui.label("Todas as disciplinas estão completas.");
                }
            }
            if n_atrasadas > 0 {
                ui.colored_label(
                    VERMELHO,
                    format!("Contenção atrasada: {n_atrasadas} tarefa(s) passaram do prazo."),
                );
            }

            for (i, (nome, texto)) in DISCIPLINAS.iter().enumerate() {
                let marca = if completas[i] { "[feita]" } else { "[aberta]" };
                let mut titulo = RichText::new(format!("{nome} {marca}")).strong();
                if prox == Some(i) {
                    titulo = titulo.color(AMBAR);
                }
                egui::CollapsingHeader::new(titulo)
                    .id_salt(("disciplina_8d", i))
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.weak(*texto);
                        match i {
                            0 => {
                                campo(ui, "Líder", &mut d.lider);
                                let mut tira = None;
                                for (k, p) in d.equipe.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        ui.label(p);
                                        if ui.small_button("tirar").clicked() {
                                            tira = Some(k);
                                        }
                                    });
                                }
                                if let Some(k) = tira {
                                    d.equipe.remove(k);
                                }
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.nova_pessoa)
                                            .hint_text("nome do membro")
                                            .desired_width(200.0),
                                    );
                                    if ui.button("Incluir na equipe").clicked()
                                        && !self.nova_pessoa.trim().is_empty()
                                    {
                                        d.equipe.push(self.nova_pessoa.trim().to_string());
                                        self.nova_pessoa.clear();
                                    }
                                });
                            }
                            1 => {
                                campo(ui, "O que", &mut d.problema.o_que);
                                campo(ui, "Onde", &mut d.problema.onde);
                                campo(ui, "Quando", &mut d.problema.quando);
                                campo(ui, "Quanto", &mut d.problema.quanto);
                                campo(ui, "Como foi percebido", &mut d.problema.como_percebido);
                            }
                            2 => {
                                let mut tira = None;
                                for (k, t) in d.contencao.iter_mut().enumerate() {
                                    ui.horizontal(|ui| {
                                        tarefa_ui(
                                            ui,
                                            t,
                                            atrasadas.get(k).copied().unwrap_or(false),
                                        );
                                        if ui.small_button("remover").clicked() {
                                            tira = Some(k);
                                        }
                                    });
                                }
                                if let Some(k) = tira {
                                    d.contencao.remove(k);
                                }
                                if ui.button("Incluir tarefa de contenção").clicked() {
                                    d.contencao.push(Tarefa::default());
                                }
                            }
                            3 => causas_ui(ui, d),
                            4 | 5 => acoes_ui(ui, d, i == 5),
                            6 => {
                                ui.checkbox(&mut d.prevencao.fmea_atualizado, "FMEA atualizada");
                                ui.checkbox(
                                    &mut d.prevencao.plano_controle_atualizado,
                                    "Plano de controle atualizado",
                                );
                                campo(ui, "Outros processos", &mut d.prevencao.outros_processos);
                            }
                            _ => {
                                ui.label("Lições aprendidas");
                                ui.add(
                                    egui::TextEdit::multiline(&mut d.licoes)
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(3),
                                );
                                if d.encerrado_em.is_empty() {
                                    ui.horizontal(|ui| {
                                        encerrar = ui
                                            .add_enabled(
                                                pode_encerrar,
                                                egui::Button::new("Encerrar o 8D"),
                                            )
                                            .clicked();
                                        if !pode_encerrar {
                                            ui.weak("Só encerra com D1 a D7 completas.");
                                        }
                                    });
                                } else {
                                    ui.label(format!("Encerrado em {}", d.encerrado_em));
                                }
                            }
                        }
                    });
            }

            ui.separator();
            ui.strong("Carteira do Seis Sigma");
            match &d.ideia_seis_sigma {
                Some(id) => {
                    ui.label(format!("Enviado como ideia {id}."));
                }
                None => {
                    ui.weak("Ainda não enviado. Use quando a causa não aparece.");
                }
            }
            campo(ui, "Pasta da carteira", &mut self.carteira);
            ui.horizontal(|ui| {
                ui.label("Nome");
                ui.add(egui::TextEdit::singleline(&mut self.nome).desired_width(180.0));
                ui.label("E-mail");
                ui.add(egui::TextEdit::singleline(&mut self.email).desired_width(220.0));
            });
            enviar = ui
                .add_enabled(
                    !d.id.is_empty(),
                    egui::Button::new("Enviar para a carteira do Seis Sigma"),
                )
                .on_disabled_hover_text("Grave o 8D antes de enviar.")
                .clicked();
        }
        if encerrar {
            self.encerrar(s);
        }
        if gravar {
            self.gravar(s);
        }
        if enviar {
            let _ = self.enviar(s);
        }
        if remover {
            self.remover(s);
        } else if fechar {
            self.atual = None;
        }
    }
}

fn causas_ui(ui: &mut egui::Ui, d: &mut OitoD) {
    let mut tira = None;
    let mut mais_porque: Option<String> = None;
    let mut tira_porque: Option<String> = None;
    for (k, c) in d.causas.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt(("cat_causa", k))
                .selected_text(utsim_ferramentas::ishikawa::category_name(&c.categoria))
                .show_ui(ui, |ui| {
                    for (chave, nome) in SIX_M {
                        ui.selectable_value(&mut c.categoria, chave.to_string(), nome);
                    }
                });
            ui.add(egui::TextEdit::singleline(&mut c.texto).desired_width(300.0));
            ui.checkbox(&mut c.confirmada, "confirmada por dado");
            if ui.small_button("remover causa").clicked() {
                tira = Some(c.id.clone());
            }
        });
    }
    // Porquês sob cada causa.
    let causas: Vec<String> = d.causas.iter().map(|c| c.id.clone()).collect();
    for cid in &causas {
        let texto = d
            .causas
            .iter()
            .find(|c| &c.id == cid)
            .map(|c| c.texto.clone())
            .unwrap_or_default();
        ui.label(RichText::new(format!("Porquês de: {texto}")).italics());
        let mut ordem = Vec::new();
        ordem_porques(d, cid, 0, &mut ordem);
        for (i, nivel) in ordem {
            let w = &mut d.porques[i];
            ui.horizontal(|ui| {
                ui.add_space(16.0 * nivel as f32);
                ui.label(format!("{}º porquê", nivel + 1));
                ui.add(egui::TextEdit::singleline(&mut w.texto).desired_width(280.0));
                ui.checkbox(&mut w.raiz, "raiz");
                if ui.small_button("+ sob este").clicked() {
                    mais_porque = Some(w.id.clone());
                }
                if ui.small_button("tirar").clicked() {
                    tira_porque = Some(w.id.clone());
                }
            });
        }
        if ui.small_button("Incluir porquê desta causa").clicked() {
            mais_porque = Some(cid.clone());
        }
    }
    if let Some(id) = tira {
        remover_causa(d, &id);
    }
    if let Some(id) = tira_porque {
        remover_porque(d, &id);
    }
    if let Some(pai) = mais_porque {
        let ids: Vec<&str> = d
            .causas
            .iter()
            .map(|c| c.id.as_str())
            .chain(d.porques.iter().map(|w| w.id.as_str()))
            .collect();
        let id = proximo_id("w", &ids);
        d.porques.push(Porque {
            id,
            pai: Some(pai),
            ..Porque::default()
        });
    }
    if ui.button("Incluir causa").clicked() {
        let ids: Vec<&str> = d
            .causas
            .iter()
            .map(|c| c.id.as_str())
            .chain(d.porques.iter().map(|w| w.id.as_str()))
            .collect();
        let id = proximo_id("c", &ids);
        d.causas.push(Causa {
            id,
            categoria: SIX_M[0].0.to_string(),
            ..Causa::default()
        });
    }
}

/// D5 (ações) e D6 (a mesma lista com a verificação por dado).
fn acoes_ui(ui: &mut egui::Ui, d: &mut OitoD, verificar: bool) {
    let mut tira = None;
    for (k, a) in d.acoes.iter_mut().enumerate() {
        ui.group(|ui| {
            tarefa_ui(ui, &mut a.tarefa, false);
            if verificar {
                let mut tem = a.verificacao.is_some();
                if ui.checkbox(&mut tem, "com verificação por dado").changed() {
                    a.verificacao = tem.then(|| Verificacao {
                        metodo: "carta".into(),
                        ..Verificacao::default()
                    });
                }
                if let Some(v) = a.verificacao.as_mut() {
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt(("metodo_verif", k))
                            .selected_text(&v.metodo)
                            .show_ui(ui, |ui| {
                                for m in ["carta", "modelo"] {
                                    ui.selectable_value(&mut v.metodo, m.to_string(), m);
                                }
                            });
                        ui.add(
                            egui::TextEdit::singleline(&mut v.indicador)
                                .hint_text("indicador")
                                .desired_width(140.0),
                        );
                        ui.label("antes");
                        ui.add(egui::DragValue::new(&mut v.antes).speed(0.01));
                        ui.label("depois");
                        ui.add(egui::DragValue::new(&mut v.depois).speed(0.01));
                        ui.checkbox(&mut v.confirmada, "melhora confirmada");
                    });
                    campo(ui, "Nota", &mut v.nota);
                }
            } else if ui.small_button("remover ação").clicked() {
                tira = Some(k);
            }
        });
    }
    if let Some(k) = tira {
        d.acoes.remove(k);
    }
    if !verificar && ui.button("Incluir ação corretiva").clicked() {
        d.acoes.push(AcaoCorretiva::default());
    }
}
