//! Os instrumentos de medição: o cadastro com a calibração (a última e o intervalo) e a
//! validade do MSA, ligada aos estudos de MSA das Ferramentas pelo instrumento que cada
//! estudo diz. A tela mostra, por instrumento, o vencimento da calibração e o do MSA, com o
//! resultado do último estudo; o vencido sai em âmbar e acende o cartão do painel.

use eframe::egui;
use utsim_estudo::{ESTUDOS, Estudo};
use utsim_ferramentas::relatorios::Tone;
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};

use crate::comum::{AMBAR, VERMELHO};
use crate::texto::{Texto, fx, tx, vx};

// O cadastro, os estudos de MSA de cada instrumento, os prazos e as linhas ficam no núcleo
// da família (o simulador lê os mesmos instrumentos); os textos ficam aqui.
pub use utsim_qualidade_core::datas::somar_dias;
pub use utsim_qualidade_core::instrumentos::{
    AVISO_DIAS, COLECAO, Instrumento, Linha, Msa, Prazo, chave, linhas, msas_dos_estudos,
};

impl Texto for Prazo {
    fn texto(self) -> String {
        match self {
            Prazo::Vencido(n) => fx("instrumentos-vencido_ha", &[("n", vx(&n))]),
            Prazo::VenceHoje => tx("instrumentos-vence_hoje").into(),
            Prazo::Vence(n) => fx("instrumentos-vence_em", &[("n", vx(&n))]),
            Prazo::SemData => tx("instrumentos-sem_data").into(),
        }
    }
}

/// As linhas da unidade.
pub fn da_unidade(s: &Sessao) -> Vec<Linha> {
    let Some(u) = s.unidade.as_ref() else {
        return Vec::new();
    };
    let e = u.estado();
    let cadastro: Vec<Instrumento> = e.lista(COLECAO);
    let estudos: Vec<Estudo> = e.lista(ESTUDOS);
    linhas(&cadastro, &msas_dos_estudos(&estudos))
}

/// Quantos pedem ação e quantos vencem nos próximos dias.
pub fn contagem(v: &[Linha], hoje: &str) -> (usize, usize) {
    (
        v.iter().filter(|l| l.alerta(hoje)).count(),
        v.iter().filter(|l| l.a_vencer(hoje)).count(),
    )
}

fn nome_veredito(t: Option<Tone>) -> &'static str {
    match t {
        Some(Tone::Ok) => tx("instrumentos-aprovado"),
        Some(Tone::Warn) => tx("instrumentos-condicional"),
        Some(Tone::Danger) => tx("instrumentos-reprovado"),
        _ => tx("instrumentos-sem_veredito"),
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
    /// Abrir o estudo de MSA nas Ferramentas, na aplicação do MSA.
    Estudo { estudo: String, aplicacao: String },
}

#[derive(Default)]
pub struct TelaInstrumentos {
    /// O instrumento no formulário (id vazio: novo).
    pub novo: Instrumento,
}

impl TelaInstrumentos {
    /// Grava o instrumento do formulário. Devolve se gravou.
    pub fn gravar(&mut self, s: &mut Sessao) -> bool {
        let codigo = self.novo.codigo.trim().to_string();
        if codigo.is_empty() {
            s.falhar(tx("instrumentos-informe_o_codigo"));
            return false;
        }
        let ja = da_unidade(s).into_iter().any(|l| {
            l.cadastrado
                && chave(&l.instrumento.codigo) == chave(&codigo)
                && l.instrumento.id != self.novo.id
        });
        if ja {
            s.falhar(fx("instrumentos-codigo_repetido", &[("c", vx(&codigo))]));
            return false;
        }
        self.novo.codigo = codigo;
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let i = self.novo.clone();
        let r = u.gravar(COLECAO, &i.id, &i).map(|_| ());
        let ok = r.is_ok();
        s.resultado(r, tx("instrumentos-gravado"));
        if ok {
            self.novo = Instrumento::default();
        }
        ok
    }

    /// Remove da unidade o instrumento do formulário.
    pub fn remover(&mut self, s: &mut Sessao) {
        let id = std::mem::take(&mut self.novo).id;
        if let Some(u) = s.unidade.as_mut() {
            let r = u.remover(COLECAO, &id);
            s.resultado(r, tx("instrumentos-removido"));
        }
    }

    /// Registra a calibração de hoje no instrumento cadastrado.
    pub fn calibrado_hoje(s: &mut Sessao, i: &Instrumento) -> bool {
        let mut i = i.clone();
        i.calibrado_em = util::hoje();
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let r = u.gravar(COLECAO, &i.id, &i).map(|_| ());
        let ok = r.is_ok();
        s.resultado(r, tx("instrumentos-calibracao_registrada"));
        ok
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) -> Option<Ir> {
        // Sem unidade o app volta ao Início (`App::telas`).
        s.unidade.as_ref()?;
        crate::comum::cabecalho(
            ui,
            tx("instrumentos-titulo"),
            tx("instrumentos-explicacao"),
            None,
        );
        let hoje = util::hoje();
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let v = da_unidade(s);
        if !v.is_empty() {
            indicadores(ui, &v, &hoje);
            ui.add_space(6.0);
        }
        let ja = v.is_empty() || !self.novo.id.is_empty() || !self.novo.codigo.is_empty();
        let titulo = tx("instrumentos-novo_instrumento");
        if crate::comum::formulario_aberto(ui, "instrumentos", titulo, ja) {
            self.formulario(ui, s, &postos);
        }
        ui.add_space(8.0);
        if v.is_empty() {
            crate::comum::primeiro_passo(ui, tx("instrumentos-primeiro_passo"));
            return None;
        }
        let mut ir = None;
        let mut editar = None;
        let mut calibrar = None;
        egui::Grid::new("instrumentos")
            .striped(true)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    tx("instrumentos-codigo"),
                    tx("instrumentos-descricao"),
                    tx("instrumentos-posto"),
                    tx("instrumentos-calibrado_em"),
                    tx("instrumentos-proxima_calibracao"),
                    tx("instrumentos-ultimo_msa"),
                    tx("instrumentos-resultado"),
                    tx("instrumentos-msa_vale_ate"),
                    "",
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for (k, l) in v.iter().enumerate() {
                    let i = &l.instrumento;
                    ui.label(&i.codigo);
                    if l.cadastrado {
                        ui.label(&i.descricao);
                    } else {
                        ui.colored_label(AMBAR, tx("instrumentos-nao_cadastrado"));
                    }
                    ui.label(if i.posto.is_empty() {
                        String::new()
                    } else {
                        nome_do_posto(&postos, &i.posto)
                    });
                    ui.label(if i.calibrado_em.is_empty() {
                        "–".to_string()
                    } else {
                        crate::datas::dt(&i.calibrado_em)
                    });
                    prazo_ui(ui, &l.calibrar_ate, l.calibracao(&hoje));
                    match &l.ultimo_msa {
                        Some(m) => {
                            ui.label(if m.data.is_empty() {
                                "–".to_string()
                            } else {
                                crate::datas::dt(&m.data)
                            })
                            .on_hover_text(format!(
                                "{}\n{}",
                                m.titulo,
                                m.ferramenta.nome()
                            ));
                            let n = nome_veredito(m.veredito);
                            match m.veredito {
                                Some(Tone::Danger) => {
                                    ui.colored_label(VERMELHO, n);
                                }
                                Some(Tone::Warn) => {
                                    ui.colored_label(AMBAR, n);
                                }
                                _ => {
                                    ui.label(n);
                                }
                            }
                        }
                        None => {
                            ui.colored_label(AMBAR, tx("instrumentos-sem_msa"));
                            ui.label("");
                        }
                    }
                    if l.ultimo_msa.is_some() {
                        prazo_ui(ui, &l.msa_ate, l.msa(&hoje));
                    } else {
                        ui.label("");
                    }
                    ui.horizontal(|ui| {
                        if l.cadastrado {
                            if ui.small_button(tx("instrumentos-editar")).clicked() {
                                editar = Some(k);
                            }
                            if ui
                                .small_button(tx("instrumentos-calibrado_hoje"))
                                .on_hover_text(tx("instrumentos-calibrado_hoje_dica"))
                                .clicked()
                            {
                                calibrar = Some(k);
                            }
                        } else if ui
                            .small_button(tx("instrumentos-cadastrar"))
                            .on_hover_text(tx("instrumentos-cadastrar_dica"))
                            .clicked()
                        {
                            editar = Some(k);
                        }
                        if let Some(m) = &l.ultimo_msa
                            && ui
                                .small_button(tx("instrumentos-abrir_msa"))
                                .on_hover_text(tx("instrumentos-abrir_msa_dica"))
                                .clicked()
                        {
                            ir = Some(Ir::Estudo {
                                estudo: m.estudo.clone(),
                                aplicacao: m.aplicacao.clone(),
                            });
                        }
                    });
                    ui.end_row();
                }
            });
        if let Some(k) = editar {
            self.novo = v[k].instrumento.clone();
        }
        if let Some(k) = calibrar {
            Self::calibrado_hoje(s, &v[k].instrumento);
        }
        ir
    }

    fn formulario(&mut self, ui: &mut egui::Ui, s: &mut Sessao, postos: &[Posto]) {
        let editando = !self.novo.id.is_empty();
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(if editando {
                tx("instrumentos-editar_instrumento")
            } else {
                tx("instrumentos-novo_instrumento")
            });
            egui::Grid::new("instrumento_formulario")
                .num_columns(4)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    let rotulo = ui.label(tx("instrumentos-codigo"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.novo.codigo)
                            .hint_text(tx("instrumentos-codigo_dica"))
                            .desired_width(140.0),
                    )
                    .labelled_by(rotulo.id);
                    let rotulo = ui.label(tx("instrumentos-descricao"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.novo.descricao).desired_width(240.0),
                    )
                    .labelled_by(rotulo.id);
                    ui.end_row();

                    ui.label(tx("instrumentos-posto"));
                    let nome = if self.novo.posto.is_empty() {
                        tx("instrumentos-nenhum").to_string()
                    } else {
                        nome_do_posto(postos, &self.novo.posto)
                    };
                    egui::ComboBox::from_id_salt("instrumento_posto")
                        .selected_text(nome)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.novo.posto,
                                String::new(),
                                tx("instrumentos-nenhum"),
                            );
                            for p in postos {
                                ui.selectable_value(&mut self.novo.posto, p.id.clone(), &p.nome);
                            }
                        });
                    let rotulo = ui.label(tx("instrumentos-calibrado_em"));
                    crate::datas::campo_data_com_dica(
                        ui,
                        &mut self.novo.calibrado_em,
                        None,
                        110.0,
                        tx("instrumentos-data_dica"),
                    )
                    .labelled_by(rotulo.id);
                    ui.end_row();

                    let rotulo = ui.label(tx("instrumentos-calibrar_a_cada"));
                    ui.add(
                        egui::DragValue::new(&mut self.novo.intervalo_calibracao)
                            .range(1..=3650)
                            .suffix(format!(" {}", tx("instrumentos-dias"))),
                    )
                    .labelled_by(rotulo.id);
                    let rotulo = ui.label(tx("instrumentos-msa_vale_por"));
                    ui.add(
                        egui::DragValue::new(&mut self.novo.validade_msa)
                            .range(1..=3650)
                            .suffix(format!(" {}", tx("instrumentos-dias"))),
                    )
                    .labelled_by(rotulo.id)
                    .on_hover_text(tx("instrumentos-msa_vale_por_dica"));
                    ui.end_row();
                });
            ui.horizontal(|ui| {
                let botao = if editando {
                    tx("instrumentos-gravar")
                } else {
                    tx("instrumentos-cadastrar")
                };
                if ui
                    .add_enabled(
                        !self.novo.codigo.trim().is_empty(),
                        egui::Button::new(botao),
                    )
                    .clicked()
                {
                    self.gravar(s);
                }
                if (editando || !self.novo.codigo.is_empty())
                    && ui.button(tx("instrumentos-cancelar")).clicked()
                {
                    self.novo = Instrumento::default();
                }
                if editando
                    && utsim_ui_tema::campos::botao_confirmado(
                        ui,
                        tx("instrumentos-remover"),
                        ("instrumento", &self.novo.id),
                    )
                {
                    self.remover(s);
                }
            });
        });
    }
}

fn prazo_ui(ui: &mut egui::Ui, data: &str, p: Prazo) {
    let t = if data.is_empty() {
        p.texto()
    } else {
        format!("{} ({})", crate::datas::dt(data), p.texto())
    };
    if p.vencido() {
        ui.label(egui::RichText::new(t).color(AMBAR).strong());
    } else if p.a_vencer() || p == Prazo::SemData {
        ui.colored_label(AMBAR, t);
    } else {
        ui.label(t);
    }
}

fn indicadores(ui: &mut egui::Ui, v: &[Linha], hoje: &str) {
    let calib = v
        .iter()
        .filter(|l| l.cadastrado && l.calibracao(hoje).vencido())
        .count();
    let msa = v
        .iter()
        .filter(|l| l.msa(hoje).vencido() || l.reprovado())
        .count();
    let (_, a_vencer) = contagem(v, hoje);
    ui.horizontal(|ui| {
        for (rotulo, valor, alerta) in [
            (tx("instrumentos-instrumentos"), v.len(), false),
            (tx("instrumentos-calibracao_vencida"), calib, calib > 0),
            (tx("instrumentos-msa_vencido_ou_reprovado"), msa, msa > 0),
            (tx("instrumentos-vencem_em_30_dias"), a_vencer, false),
        ] {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(rotulo)
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );
                    let t = egui::RichText::new(valor.to_string()).size(18.0).strong();
                    ui.label(if alerta { t.color(AMBAR) } else { t });
                });
            });
        }
    });
}
