//! Tela do 8D: lista, edição das oito disciplinas e envio para a carteira do Seis Sigma.

use crate::nc::TextosNc;
use crate::texto::{Texto, fx, tx, vx};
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

/// O nome e o texto da disciplina `i` (0 a 7) na língua de agora. `DISCIPLINAS` do núcleo
/// guarda os de português.
pub fn disciplina(i: usize) -> (&'static str, &'static str) {
    const CHAVES: [(&str, &str); 8] = [
        ("oito-d-d1_nome", "oito-d-d1_texto"),
        ("oito-d-d2_nome", "oito-d-d2_texto"),
        ("oito-d-d3_nome", "oito-d-d3_texto"),
        ("oito-d-d4_nome", "oito-d-d4_texto"),
        ("oito-d-d5_nome", "oito-d-d5_texto"),
        ("oito-d-d6_nome", "oito-d-d6_texto"),
        ("oito-d-d7_nome", "oito-d-d7_texto"),
        ("oito-d-d8_nome", "oito-d-d8_texto"),
    ];
    let (n, t) = CHAVES[i.min(7)];
    (tx(n), tx(t))
}

/// Quantos segundos sem escrever até o salvamento automático gravar o campo em edição.
const PAUSA: f64 = 1.5;

/// De onde o 8D nasceu, por extenso.
fn nome_da_origem(origem: &str) -> &str {
    match origem {
        "nc" => tx("oito-d-origem_nc"),
        "carta" => tx("oito-d-origem_carta"),
        "manual" => tx("oito-d-origem_manual"),
        _ => origem,
    }
}

/// O andamento: as oito disciplinas numa linha, com a feita marcada, a seguinte em âmbar e
/// a aberta em destaque. Um clique abre a disciplina.
fn andamento_ui(ui: &mut egui::Ui, etapa: &mut usize, completas: &[bool], prox: Option<usize>) {
    const FOLGA: f32 = 4.0;
    let largura = ((ui.available_width() - 7.0 * FOLGA) / 8.0).clamp(72.0, 180.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = FOLGA;
        for i in 0..DISCIPLINAS.len() {
            let (nome, texto) = disciplina(i);
            let feita = completas.get(i).copied().unwrap_or(false);
            let aberta = *etapa == i;
            let (area, r) = ui.allocate_exact_size(egui::vec2(largura, 38.0), egui::Sense::click());
            let marca = if feita {
                tx("oito-d-feita-2")
            } else {
                tx("oito-d-aberta")
            };
            r.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Button,
                    true,
                    aberta,
                    format!("{nome} {marca}"),
                )
            });
            let v = ui.style().interact_selectable(&r, aberta);
            let contorno = if prox == Some(i) {
                egui::Stroke::new(1.0, AMBAR)
            } else {
                v.bg_stroke
            };
            ui.painter().rect(
                area,
                4.0,
                v.weak_bg_fill,
                contorno,
                egui::StrokeKind::Inside,
            );
            let (numero, curto) = nome.split_once(' ').unwrap_or((nome, ""));
            let curto = if i == 5 { tx("oito-d-d6_curto") } else { curto };
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = largura - 14.0;
            job.wrap.max_rows = 2;
            job.wrap.break_anywhere = true;
            let formato = |tamanho: f32, cor| egui::TextFormat {
                font_id: egui::FontId::proportional(tamanho),
                color: cor,
                ..Default::default()
            };
            let cor = v.text_color();
            let alto = if feita {
                format!("{numero} ✔\n")
            } else {
                format!("{numero}\n")
            };
            job.append(&alto, 0.0, formato(13.0, cor));
            job.append(curto, 0.0, formato(10.5, cor));
            let g = ui.painter().layout_job(job);
            let onde = egui::pos2(area.left() + 8.0, area.center().y - g.size().y / 2.0);
            ui.painter().galley(onde, g, cor);
            if r.on_hover_text(format!("{nome}. {texto}")).clicked() {
                *etapa = i;
            }
        }
    });
}

#[derive(Default)]
pub struct TelaOitoD {
    /// O 8D aberto para edição (cópia). Vai para a unidade sozinho ([`Self::acompanhar`]) ou
    /// ao clicar em Gravar.
    pub atual: Option<OitoD>,
    pub nova_pessoa: String,
    /// Pasta da carteira do Seis Sigma.
    pub carteira: String,
    pub nome: String,
    pub email: String,
    /// A disciplina aberta na tela (0 a 7).
    pub etapa: usize,
    /// O 8D encerrado foi liberado para edição, a pedido.
    pub editar_encerrado: bool,
    /// O 8D do quadro anterior e a hora da última mudança, para o salvamento automático.
    visto: Option<OitoD>,
    mexido: f64,
    /// O campo com o foco no quadro anterior: sair dele grava.
    foco: Option<egui::Id>,
    /// Id da pessoa nesta sessão (um só para todos os envios).
    pessoa: Option<Id>,
    /// O 8D como estava ao abrir ou gravar (para saber se há mudanças não gravadas).
    base: Option<OitoD>,
    /// A versão da unidade da última conferência do 8D aberto (`sincronizar`).
    versao_vista: u64,
    /// O 8D gravado mudou (Desfazer, Refazer ou outra pessoa) enquanto o rascunho tinha
    /// mudanças: a tela avisa e oferece recarregar.
    pub conflito: bool,
    /// O PIN de quem aprova o encerramento (nunca gravado).
    pub pin_encerramento: String,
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
                .hint_text(tx("oito-d-acao"))
                .desired_width(260.0),
        );
        ui.add(
            egui::TextEdit::singleline(&mut t.responsavel)
                .hint_text(tx("oito-d-responsavel"))
                .desired_width(120.0),
        );
        crate::datas::campo_data_com_dica(
            ui,
            &mut t.prazo,
            None,
            110.0,
            tx("oito-d-prazo_aaaa_mm_dd"),
        );
        ui.checkbox(&mut t.feita, tx("oito-d-feita"));
        if atrasada {
            ui.colored_label(VERMELHO, tx("oito-d-atrasada"));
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
        self.base = self.atual.clone();
        self.ao_abrir();
    }

    /// O 8D acabou de abrir: a tela mostra a disciplina seguinte (ou a D8, no completo).
    fn ao_abrir(&mut self) {
        self.conflito = false;
        self.editar_encerrado = false;
        self.visto = None;
        self.etapa = self.atual.as_ref().and_then(|d| d.proxima()).unwrap_or(7);
    }

    /// Fecha o 8D e volta à lista, sem gravar.
    pub fn fechar(&mut self) {
        self.atual = None;
        self.base = None;
        self.ao_abrir();
    }

    /// Abre um 8D que ainda não está na unidade (o que nasce de uma não conformidade). Ele
    /// já tem título, então a tela o grava em seguida, com o id que ele traz.
    pub fn abrir_rascunho(&mut self, d: OitoD) {
        self.base = None;
        self.atual = Some(d);
        self.ao_abrir();
    }

    /// Abre um 8D da lista para edição.
    pub fn abrir(&mut self, d: OitoD) {
        self.base = Some(d.clone());
        self.atual = Some(d);
        self.ao_abrir();
    }

    /// O 8D aberto como está gravado na unidade agora (`None`: novo, ou saiu da unidade).
    fn gravado(&self, s: &Sessao) -> Option<OitoD> {
        let id = &self.atual.as_ref()?.id;
        if id.is_empty() {
            return None;
        }
        s.unidade.as_ref()?.estado().um(COLECAO, id)
    }

    /// Acompanha a unidade enquanto o 8D está aberto. Depois de um Desfazer, de um Refazer
    /// ou de uma gravação de outra pessoa, o 8D gravado pode não ser mais o da tela. Sem
    /// mudanças no rascunho, ele recarrega. Com mudanças, fica, e a tela avisa, porque
    /// gravar traria de volta o que foi desfeito.
    pub fn sincronizar(&mut self, s: &mut Sessao) {
        if self.versao_vista == s.versao {
            return;
        }
        self.versao_vista = s.versao;
        if self.atual.as_ref().is_none_or(|d| d.id.is_empty()) {
            return;
        }
        let gravado = self.gravado(s);
        if gravado == self.base {
            return;
        }
        if self.tem_mudancas() {
            self.conflito = true;
        } else {
            let saiu = gravado.is_none();
            self.recarregar(gravado);
            s.avisar(if saiu {
                tx("oito-d-8d_saiu")
            } else {
                tx("oito-d-8d_recarregado")
            });
        }
    }

    /// Põe na tela o 8D gravado, descartando o rascunho. Se ele saiu da unidade (o Desfazer
    /// da criação), a tela volta à lista: mantê-lo aberto gravaria de novo o que foi desfeito.
    fn recarregar(&mut self, gravado: Option<OitoD>) {
        self.conflito = false;
        match gravado {
            Some(g) => {
                self.base = Some(g.clone());
                self.atual = Some(g);
            }
            None => self.fechar(),
        }
    }

    /// O 8D aberto tem mudanças que não foram para a unidade.
    pub fn tem_mudancas(&self) -> bool {
        self.atual.is_some() && self.atual != self.base
    }

    /// O salvamento automático: a mudança vai para a unidade quando a pessoa sai do campo,
    /// ou depois de [`PAUSA`] sem escrever. Sem título, ou com o gravado diferente da tela
    /// ([`Self::conflito`]), espera a pessoa.
    fn acompanhar(&mut self, ctx: &egui::Context, s: &mut Sessao) {
        let foco = ctx.memory(|m| m.focused());
        let saiu = std::mem::replace(&mut self.foco, foco) != foco;
        if !self.tem_mudancas() {
            self.visto = None;
            return;
        }
        if !self.pode_gravar_sozinho() {
            return;
        }
        let agora = ctx.input(|i| i.time);
        if self.visto != self.atual {
            self.visto = self.atual.clone();
            self.mexido = agora;
        }
        let escrevendo = ctx.egui_wants_keyboard_input() || ctx.dragged_id().is_some();
        let falta = PAUSA - (agora - self.mexido);
        if escrevendo && !saiu && falta > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(falta));
            return;
        }
        self.gravar_sem_aviso(s);
    }

    fn pode_gravar_sozinho(&self) -> bool {
        !self.conflito
            && self
                .atual
                .as_ref()
                .is_some_and(|d| !d.titulo.trim().is_empty())
    }

    /// Leva à unidade o que falta gravar, sem esperar a pausa: ao sair da tela, ao salvar e
    /// ao fechar.
    pub fn gravar_pendente(&mut self, s: &mut Sessao) {
        if !self.tem_mudancas() {
            return;
        }
        self.sincronizar(s);
        if self.tem_mudancas() && self.pode_gravar_sozinho() {
            self.gravar_sem_aviso(s);
        }
    }

    /// Grava o 8D em edição e avisa. Devolve se gravou.
    pub fn gravar(&mut self, s: &mut Sessao) -> bool {
        let ok = self.gravar_sem_aviso(s);
        if ok {
            s.avisar(tx("oito-d-8d_gravado"));
        }
        ok
    }

    fn gravar_sem_aviso(&mut self, s: &mut Sessao) -> bool {
        let Some(d) = self.atual.as_mut() else {
            return false;
        };
        if d.titulo.trim().is_empty() {
            s.falhar(tx("oito-d-informe_o_titulo_do_8d"));
            return false;
        }
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        match u.gravar(COLECAO, &d.id.clone(), d) {
            Ok(id) => {
                d.id = id;
                self.base = Some(d.clone());
                self.conflito = false;
                s.mudou();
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
        self.fechar();
        if d.id.is_empty() {
            return;
        }
        if let Some(u) = s.unidade.as_mut() {
            let r = u.remover(COLECAO, &d.id);
            s.resultado(r, tx("oito-d-8d_removido"));
        }
    }

    /// Fecha o 8D com a data de hoje e grava, só quando D1 a D7 estão feitas. Se a
    /// gravação falha, o 8D continua aberto como estava.
    pub fn encerrar(&mut self, s: &mut Sessao) -> bool {
        let Some(d) = self.atual.as_mut() else {
            return false;
        };
        if !d.pode_encerrar() {
            s.falhar(tx("oito-d-o_8d_so_encerra_com"));
            return false;
        }
        let antes = std::mem::replace(&mut d.encerrado_em, util::hoje());
        if self.gravar(s) {
            self.editar_encerrado = false;
            s.avisar(tx("oito-d-8d_encerrado_e_gravado"));
            true
        } else {
            if let Some(d) = self.atual.as_mut() {
                d.encerrado_em = antes;
            }
            false
        }
    }

    /// Aprova o encerramento do 8D aberto (já gravado e encerrado) em nome de quem está com
    /// a unidade aberta, com o PIN de [`Self::pin_encerramento`].
    pub fn aprovar_encerramento(&mut self, s: &mut Sessao) -> bool {
        let pin = std::mem::take(&mut self.pin_encerramento);
        let Some(d) = self.atual.as_ref() else {
            return false;
        };
        if d.encerrado_em.is_empty() {
            return false;
        }
        match crate::aprovadores::aprovar(s, crate::aprovadores::Doc::OitoD, &d.id, "", &pin) {
            Ok(a) => {
                s.avisar(crate::aprovadores::texto(&a));
                true
            }
            Err(e) => {
                s.falhar(e);
                false
            }
        }
    }

    /// Confere a ação corretiva `k` pelo CEP: a característica dela antes e depois da data
    /// em que passou a valer (sem data, o prazo da ação), com os mesmos limites congelados.
    /// O resultado vai para a verificação.
    pub fn verificar_com_cep(&mut self, s: &mut Sessao, k: usize) -> bool {
        let Some(a) = self.atual.as_mut().and_then(|d| d.acoes.get_mut(k)) else {
            return false;
        };
        let prazo = a.tarefa.prazo.clone();
        let Some(v) = a.verificacao.as_mut() else {
            return false;
        };
        if v.desde.trim().is_empty() {
            v.desde = prazo;
        }
        if v.caracteristica.trim().is_empty() {
            s.falhar(tx("eficacia-escolha_a_caracteristica"));
            return false;
        }
        match crate::eficacia::comparar(s, &v.caracteristica, &v.objeto, &v.desde, &util::hoje()) {
            Ok(c) => {
                let ok = crate::eficacia::eficaz(&c);
                crate::eficacia::aplicar(v, c);
                s.avisar(if ok {
                    tx("eficacia-acao_eficaz")
                } else {
                    tx("eficacia-acao_nao_eficaz")
                });
                true
            }
            Err(e) => {
                s.falhar(e);
                false
            }
        }
    }

    /// Envia o 8D (já gravado) como ideia da carteira do Seis Sigma.
    pub fn enviar(&mut self, s: &mut Sessao) -> Result<Envio, String> {
        let r = self.enviar_interno(s);
        match &r {
            Ok(e) => s.avisar(fx(
                "oito-d-8d_enviado_a_carteira_ideia",
                &[("ideia", vx(&e.ideia))],
            )),
            Err(m) => s.falhar(m.clone()),
        }
        r
    }

    fn enviar_interno(&mut self, s: &Sessao) -> Result<Envio, String> {
        let Some(d) = self.atual.as_mut() else {
            return Err(tx("oito-d-abra_um_8d").into());
        };
        if d.id.is_empty() {
            return Err(tx("oito-d-grave_o_8d_antes_de").into());
        }
        if self.carteira.trim().is_empty() {
            return Err(tx("oito-d-informe_a_pasta_da_carteira").into());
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
        // Sem unidade o app volta ao Início (`App::telas`).
        if s.unidade.is_none() {
            return;
        }
        crate::comum::cabecalho(ui, tx("oito-d-8d"), tx("cabecalho-8d"), None);
        self.sincronizar(s);
        if self.conflito {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(VERMELHO, tx("oito-d-o_8d_gravado_mudou"));
                if ui.button(tx("oito-d-recarregar_o_gravado")).clicked() {
                    let g = self.gravado(s);
                    self.recarregar(g);
                }
                if ui.button(tx("oito-d-manter_a_tela")).clicked() {
                    self.gravar(s);
                }
            });
        }
        if self.atual.is_none() {
            egui::ScrollArea::both().show(ui, |ui| self.lista_ui(ui, s));
            return;
        }
        self.editor_ui(ui, s);
        self.acompanhar(ui.ctx(), s);
    }

    fn lista_ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        let hoje = util::hoje();
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let mut lista = Self::lista(s);
        // Os abertos primeiro, do mais novo para o mais antigo.
        lista.sort_by(|a, b| {
            let chave = |d: &OitoD| !d.encerrado_em.is_empty();
            chave(a)
                .cmp(&chave(b))
                .then_with(|| b.aberto_em.cmp(&a.aberto_em))
        });
        if ui.button(tx("oito-d-novo_8d")).clicked() {
            self.novo(postos.first().map_or("", |p| p.id.as_str()));
        }
        if lista.is_empty() && self.atual.is_none() {
            crate::comum::primeiro_passo_em(
                ui,
                tx("passo-8d"),
                &[(crate::app::Tela::Nc, tx("app-nao_conformidades"))],
            );
        }
        if lista.is_empty() {
            return;
        }
        let mut abrir = None;
        egui::Grid::new("lista_8d").striped(true).show(ui, |ui| {
            for c in [
                tx("oito-d-titulo"),
                tx("oito-d-posto"),
                tx("oito-d-aberto_em"),
                tx("oito-d-proxima_disciplina"),
                tx("oito-d-alertas"),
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
                ui.label(crate::datas::dt(&d.aberto_em));
                if d.encerrado_em.is_empty() {
                    ui.label(match d.proxima() {
                        Some(i) => disciplina(i).0,
                        None => tx("oito-d-todas_feitas"),
                    });
                } else {
                    ui.weak(fx(
                        "oito-d-encerrado_em",
                        &[("encerrado_em", vx(&crate::datas::dt(&d.encerrado_em)))],
                    ));
                }
                let n = d.contencao_atrasada(&hoje).len();
                if n > 0 {
                    ui.colored_label(
                        VERMELHO,
                        fx("oito-d-contencao_oes_atrasada_s", &[("n", vx(&n))]),
                    );
                } else {
                    ui.label("");
                }
                if ui.small_button(tx("oito-d-abrir")).clicked() {
                    abrir = Some(d.clone());
                }
                ui.end_row();
            }
        });
        if let Some(d) = abrir {
            self.abrir(d);
        }
    }

    fn editor_ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        let hoje = util::hoje();
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let mut gravar = false;
        let mut fechar = false;
        let mut remover = false;
        let mut encerrar = false;
        let mut aprovar_encerramento = false;
        let nao_salvo = s.nao_salvo();
        let quem = crate::aprovadores::autor(s);
        let aprovacao_enc = self
            .atual
            .as_ref()
            .and_then(|d| crate::aprovadores::aprovacao(s, crate::aprovadores::Doc::OitoD, &d.id));
        let enviar;
        let pares = crate::eficacia::pares(s);
        let mut pedido_cep: Option<usize> = None;
        // A reclamação de cliente que abriu este 8D: os prazos do cliente no alto.
        let reclamacao = self.atual.as_ref().and_then(|d| {
            (!d.id.is_empty())
                .then(|| {
                    crate::nc::lista(s).into_iter().find(|n| {
                        n.oito_d.as_deref() == Some(d.id.as_str())
                            && n.origem == crate::nc::Origem::Cliente
                    })
                })
                .flatten()
        });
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
            let mudado = Some(&*d) != self.base.as_ref();
            let sozinho = !self.conflito && !d.titulo.trim().is_empty();

            // O alto fica parado; só a disciplina aberta rola.
            ui.horizontal(|ui| {
                gravar = ui
                    .add_enabled(mudado, egui::Button::new(tx("oito-d-gravar")))
                    .clicked();
                let situacao = if d.titulo.trim().is_empty() {
                    Some(tx("oito-d-falta_o_titulo"))
                } else if mudado {
                    Some(tx("oito-d-mudancas_nao_gravadas"))
                } else {
                    None
                };
                match situacao {
                    Some(t) => ui.colored_label(AMBAR, t),
                    None if nao_salvo => ui.weak(tx("oito-d-espera_o_salvar")),
                    None => ui.weak(tx("oito-d-tudo_gravado")),
                };
                ui.separator();
                // Só o que não dá para gravar sozinho se perde ao voltar.
                fechar = if mudado && !sozinho {
                    utsim_ui_tema::campos::botao_confirmado_com_aviso(
                        ui,
                        tx("oito-d-voltar_a_lista"),
                        tx("oito-d-voltar_sem_gravar_aviso"),
                        ("oito_d_voltar", &d.id),
                    )
                } else {
                    ui.button(tx("oito-d-voltar_a_lista")).clicked()
                };
                remover = utsim_ui_tema::campos::botao_confirmado(
                    ui,
                    tx("oito-d-remover_este_8d"),
                    ("oito_d", &d.id),
                );
                if !d.encerrado_em.is_empty() && !self.editar_encerrado {
                    self.editar_encerrado = ui
                        .button(tx("oito-d-editar_encerrado"))
                        .on_hover_text(tx("oito-d-editar_encerrado_dica"))
                        .clicked();
                }
            });
            let editavel = d.encerrado_em.is_empty() || self.editar_encerrado;
            ui.horizontal(|ui| {
                ui.add_enabled_ui(editavel, |ui| {
                    let r = ui.label(tx("oito-d-titulo"));
                    let largura = (ui.available_width() - 330.0).clamp(200.0, 620.0);
                    ui.add(egui::TextEdit::singleline(&mut d.titulo).desired_width(largura))
                        .labelled_by(r.id);
                    let r = ui.label(tx("oito-d-posto"));
                    let nome = postos
                        .iter()
                        .find(|p| p.id == d.posto)
                        .map_or(tx("oito-d-nenhum"), |p| p.nome.as_str());
                    egui::ComboBox::from_id_salt("posto_8d")
                        .selected_text(nome)
                        .show_ui(ui, |ui| {
                            for p in &postos {
                                ui.selectable_value(&mut d.posto, p.id.clone(), &p.nome);
                            }
                        })
                        .response
                        .labelled_by(r.id);
                });
            });
            ui.weak(fx(
                "oito-d-origem_aberto_em",
                &[
                    ("origem", vx(&nome_da_origem(&d.origem))),
                    ("aberto_em", vx(&crate::datas::dt(&d.aberto_em))),
                ],
            ));
            if let Some(n) = &reclamacao {
                reclamacao_ui(ui, n, d, &hoje);
            }
            ui.add_space(4.0);
            andamento_ui(ui, &mut self.etapa, &completas, prox);
            ui.horizontal(|ui| {
                match prox {
                    Some(i) => {
                        ui.colored_label(
                            AMBAR,
                            fx("oito-d-disciplina_seguinte", &[("i", vx(&disciplina(i).0))]),
                        );
                    }
                    None => {
                        ui.label(tx("oito-d-todas_as_disciplinas_estao_completas"));
                    }
                }
                if n_atrasadas > 0 {
                    ui.colored_label(
                        VERMELHO,
                        fx(
                            "oito-d-contencao_atrasada_tarefa_s_passaram",
                            &[("n_atrasadas", vx(&n_atrasadas))],
                        ),
                    );
                }
            });
            ui.separator();

            enviar = egui::ScrollArea::both()
                .id_salt(("disciplina_8d", self.etapa))
                .auto_shrink(false)
                .show(ui, |ui| {
                    let i = self.etapa.min(7);
                    let (nome, texto) = disciplina(i);
                    ui.strong(RichText::new(nome).size(16.0));
                    ui.scope(|ui| {
                        // O encerrado só muda a pedido; a aprovação, na D8, continua à mão.
                        if !editavel && i != 7 {
                            ui.disable();
                        }
                        ui.weak(texto);
                        match i {
                            0 => {
                                campo(ui, tx("oito-d-lider"), &mut d.lider);
                                let mut tira = None;
                                for (k, p) in d.equipe.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        ui.label(p);
                                        if ui.small_button(tx("oito-d-tirar")).clicked() {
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
                                            .hint_text(tx("oito-d-nome_do_membro"))
                                            .desired_width(200.0),
                                    );
                                    if ui.button(tx("oito-d-incluir_na_equipe")).clicked()
                                        && !self.nova_pessoa.trim().is_empty()
                                    {
                                        d.equipe.push(self.nova_pessoa.trim().to_string());
                                        self.nova_pessoa.clear();
                                    }
                                });
                            }
                            1 => {
                                campo(ui, tx("oito-d-o_que"), &mut d.problema.o_que);
                                campo(ui, tx("oito-d-onde"), &mut d.problema.onde);
                                crate::datas::campo_quando(
                                    ui,
                                    tx("oito-d-quando"),
                                    &mut d.problema.quando,
                                );
                                campo(ui, tx("oito-d-quanto"), &mut d.problema.quanto);
                                campo(
                                    ui,
                                    tx("oito-d-como_foi_percebido"),
                                    &mut d.problema.como_percebido,
                                );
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
                                        if utsim_ui_tema::campos::botao_confirmado(
                                            ui,
                                            tx("oito-d-remover"),
                                            ("contencao_8d", k),
                                        ) {
                                            tira = Some(k);
                                        }
                                    });
                                }
                                if let Some(k) = tira {
                                    d.contencao.remove(k);
                                }
                                if ui
                                    .button(tx("oito-d-incluir_tarefa_de_contencao"))
                                    .clicked()
                                {
                                    d.contencao.push(Tarefa::default());
                                }
                            }
                            3 => causas_ui(ui, d),
                            4 | 5 => acoes_ui(ui, d, i == 5, &hoje, &pares, &mut pedido_cep),
                            6 => {
                                ui.checkbox(
                                    &mut d.prevencao.fmea_atualizado,
                                    tx("oito-d-fmea_atualizada"),
                                );
                                ui.checkbox(
                                    &mut d.prevencao.plano_controle_atualizado,
                                    tx("oito-d-plano_de_controle_atualizado"),
                                );
                                campo(
                                    ui,
                                    tx("oito-d-outros_processos"),
                                    &mut d.prevencao.outros_processos,
                                );
                                let mut tira = None;
                                for (k, t) in d.prevencao.acoes.iter_mut().enumerate() {
                                    ui.horizontal(|ui| {
                                        let atrasada = crate::acoes::tarefa_atrasada(t, &hoje);
                                        tarefa_ui(ui, t, atrasada);
                                        if utsim_ui_tema::campos::botao_confirmado(
                                            ui,
                                            tx("oito-d-remover"),
                                            ("preventiva_8d", k),
                                        ) {
                                            tira = Some(k);
                                        }
                                    });
                                }
                                if let Some(k) = tira {
                                    d.prevencao.acoes.remove(k);
                                }
                                if ui
                                    .button(tx("oito-d-incluir_acao_preventiva"))
                                    .on_hover_text(tx("oito-d-incluir_acao_preventiva_dica"))
                                    .clicked()
                                {
                                    d.prevencao.acoes.push(Tarefa::default());
                                }
                            }
                            _ => {
                                let rotulo = ui.label(tx("oito-d-licoes_aprendidas"));
                                ui.add_enabled(
                                    editavel,
                                    egui::TextEdit::multiline(&mut d.licoes)
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(3),
                                )
                                .labelled_by(rotulo.id);
                                if d.encerrado_em.is_empty() {
                                    ui.horizontal(|ui| {
                                        encerrar = ui
                                            .add_enabled(
                                                pode_encerrar,
                                                egui::Button::new(tx("oito-d-encerrar_o_8d")),
                                            )
                                            .clicked();
                                        if !pode_encerrar {
                                            ui.weak(tx("oito-d-so_encerra_com_d1_a"));
                                        }
                                    });
                                } else {
                                    ui.label(fx(
                                        "oito-d-encerrado_em",
                                        &[("encerrado_em", vx(&crate::datas::dt(&d.encerrado_em)))],
                                    ));
                                    // O encerramento aprovado por quem está na unidade.
                                    match &aprovacao_enc {
                                        Some(a) => {
                                            ui.label(crate::aprovadores::texto(a));
                                        }
                                        None => {
                                            ui.weak(tx("oito-d-encerramento_a_aprovar"));
                                            aprovar_encerramento = crate::aprovadores::pin_ui(
                                                ui,
                                                &quem,
                                                &mut self.pin_encerramento,
                                                "oito_d_pin",
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if i > 0 && ui.button(format!("◀ {}", disciplina(i - 1).0)).clicked() {
                            self.etapa = i - 1;
                        }
                        if i < 7 && ui.button(format!("{} ▶", disciplina(i + 1).0)).clicked() {
                            self.etapa = i + 1;
                        }
                    });
                    ui.add_space(12.0);
                    if let Some(id) = &d.ideia_seis_sigma {
                        ui.label(fx("oito-d-enviado_como_ideia", &[("id", vx(&id))]));
                    }
                    egui::CollapsingHeader::new(tx("oito-d-carteira_do_seis_sigma"))
                        .id_salt("carteira_8d")
                        .show(ui, |ui| {
                            if d.ideia_seis_sigma.is_none() {
                                ui.weak(tx("oito-d-ainda_nao_enviado_use_quando"));
                            }
                            campo(ui, tx("oito-d-pasta_da_carteira"), &mut self.carteira);
                            ui.horizontal(|ui| {
                                let rotulo = ui.label(tx("oito-d-nome"));
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.nome).desired_width(180.0),
                                )
                                .labelled_by(rotulo.id);
                                let rotulo = ui.label(tx("oito-d-e_mail"));
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.email)
                                        .desired_width(220.0),
                                )
                                .labelled_by(rotulo.id);
                            });
                            ui.add_enabled(
                                !d.id.is_empty(),
                                egui::Button::new(tx("oito-d-enviar_para_a_carteira_do")),
                            )
                            .on_disabled_hover_text(tx("oito-d-grave_o_8d_antes_de"))
                            .clicked()
                        })
                        .body_returned
                        .unwrap_or(false)
                })
                .inner;
        }
        if let Some(k) = pedido_cep {
            self.verificar_com_cep(s, k);
        }
        if encerrar {
            self.encerrar(s);
        }
        if aprovar_encerramento {
            self.aprovar_encerramento(s);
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
            self.gravar_pendente(s);
            self.fechar();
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
                    for (chave, _) in SIX_M {
                        let nome = utsim_ferramentas::ishikawa::category_name(chave);
                        ui.selectable_value(&mut c.categoria, chave.to_string(), nome);
                    }
                });
            ui.add(
                egui::TextEdit::singleline(&mut c.texto)
                    .hint_text(tx("oito-d-causa_dica"))
                    .desired_width(300.0),
            );
            ui.checkbox(&mut c.confirmada, tx("oito-d-confirmada_por_dado"));
            if utsim_ui_tema::campos::botao_confirmado_com_aviso(
                ui,
                tx("oito-d-remover_causa"),
                tx("oito-d-remover_causa_aviso"),
                ("causa_8d", &c.id),
            ) {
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
        ui.label(RichText::new(fx("oito-d-porques_de", &[("texto", vx(&texto))])).italics());
        let mut ordem = Vec::new();
        ordem_porques(d, cid, 0, &mut ordem);
        for (i, nivel) in ordem {
            let w = &mut d.porques[i];
            ui.horizontal(|ui| {
                ui.add_space(16.0 * nivel as f32);
                let rotulo = ui.label(fx("oito-d-o_porque", &[("nivel", vx(&(nivel + 1)))]));
                ui.add(egui::TextEdit::singleline(&mut w.texto).desired_width(280.0))
                    .labelled_by(rotulo.id);
                ui.checkbox(&mut w.raiz, tx("oito-d-raiz"));
                if ui.small_button(tx("oito-d-sob_este")).clicked() {
                    mais_porque = Some(w.id.clone());
                }
                if utsim_ui_tema::campos::botao_confirmado_com_aviso(
                    ui,
                    tx("oito-d-tirar"),
                    tx("oito-d-tirar_porque_aviso"),
                    ("porque_8d", &w.id),
                ) {
                    tira_porque = Some(w.id.clone());
                }
            });
        }
        if ui
            .small_button(tx("oito-d-incluir_porque_desta_causa"))
            .clicked()
        {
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
    if ui.button(tx("oito-d-incluir_causa")).clicked() {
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

/// O nome mostrado do método de verificação (o valor gravado continua "carta" ou "modelo").
fn nome_metodo(m: &str) -> &str {
    match m {
        "carta" => tx("oito-d-metodo_carta"),
        "modelo" => tx("oito-d-metodo_modelo"),
        _ => m,
    }
}

/// D5 (ações) e D6 (a mesma lista com a verificação por dado).
fn acoes_ui(
    ui: &mut egui::Ui,
    d: &mut OitoD,
    verificar: bool,
    hoje: &str,
    pares: &[(String, String)],
    pedido_cep: &mut Option<usize>,
) {
    let mut tira = None;
    for (k, a) in d.acoes.iter_mut().enumerate() {
        ui.group(|ui| {
            let atrasada = crate::acoes::tarefa_atrasada(&a.tarefa, hoje);
            tarefa_ui(ui, &mut a.tarefa, atrasada);
            if verificar {
                let mut tem = a.verificacao.is_some();
                if ui
                    .checkbox(&mut tem, tx("oito-d-com_verificacao_por_dado"))
                    .changed()
                {
                    a.verificacao = tem.then(|| Verificacao {
                        metodo: "carta".into(),
                        ..Verificacao::default()
                    });
                }
                if let Some(v) = a.verificacao.as_mut() {
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt(("metodo_verif", k))
                            .selected_text(nome_metodo(&v.metodo))
                            .show_ui(ui, |ui| {
                                for m in ["carta", "modelo"] {
                                    ui.selectable_value(
                                        &mut v.metodo,
                                        m.to_string(),
                                        nome_metodo(m),
                                    );
                                }
                            });
                        ui.add(
                            egui::TextEdit::singleline(&mut v.indicador)
                                .hint_text(tx("oito-d-indicador"))
                                .desired_width(140.0),
                        );
                        let rotulo = ui.label(tx("oito-d-antes"));
                        ui.add(
                            egui::DragValue::new(&mut v.antes)
                                .speed(0.01)
                                .custom_parser(utsim_ui_tema::campos::ler_numero),
                        )
                        .labelled_by(rotulo.id);
                        let rotulo = ui.label(tx("oito-d-depois"));
                        ui.add(
                            egui::DragValue::new(&mut v.depois)
                                .speed(0.01)
                                .custom_parser(utsim_ui_tema::campos::ler_numero),
                        )
                        .labelled_by(rotulo.id);
                        ui.checkbox(&mut v.confirmada, tx("oito-d-melhora_confirmada"));
                    });
                    campo(ui, tx("oito-d-nota"), &mut v.nota);
                    if v.metodo == "carta" {
                        cep_ui(ui, k, v, pares, pedido_cep);
                    }
                }
            } else if utsim_ui_tema::campos::botao_confirmado(
                ui,
                tx("oito-d-remover_acao"),
                ("acao_8d", k),
            ) {
                tira = Some(k);
            }
        });
    }
    if let Some(k) = tira {
        d.acoes.remove(k);
    }
    if !verificar && ui.button(tx("oito-d-incluir_acao_corretiva")).clicked() {
        d.acoes.push(AcaoCorretiva::default());
    }
}

/// A conferência pelo CEP de uma ação com verificação por carta: a característica (com o nó)
/// das medições lançadas, a data em que a ação passou a valer, o botão e a comparação.
fn cep_ui(
    ui: &mut egui::Ui,
    k: usize,
    v: &mut Verificacao,
    pares: &[(String, String)],
    pedido_cep: &mut Option<usize>,
) {
    use crate::eficacia::{decimal, eficaz, nome_do_par, resumo};
    if v.caracteristica.is_empty()
        && let [(c, o)] = pares
    {
        v.caracteristica = c.clone();
        v.objeto = o.clone();
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(tx("eficacia-caracteristica"));
        let nome = if v.caracteristica.is_empty() {
            tx("eficacia-escolha").to_string()
        } else {
            nome_do_par(&v.caracteristica, &v.objeto)
        };
        egui::ComboBox::from_id_salt(("cep_8d", k))
            .selected_text(nome)
            .show_ui(ui, |ui| {
                for (c, o) in pares {
                    let marcado = &v.caracteristica == c && &v.objeto == o;
                    if ui.selectable_label(marcado, nome_do_par(c, o)).clicked() {
                        v.caracteristica = c.clone();
                        v.objeto = o.clone();
                    }
                }
            });
        ui.label(tx("eficacia-desde"));
        crate::datas::campo_data_com_dica(ui, &mut v.desde, None, 110.0, tx("eficacia-desde_dica"));
        let pode = !v.caracteristica.is_empty();
        if ui
            .add_enabled(pode, egui::Button::new(tx("eficacia-verificar_com_o_cep")))
            .on_hover_text(tx("eficacia-verificar_dica"))
            .on_disabled_hover_text(if pares.is_empty() {
                tx("eficacia-sem_medicoes")
            } else {
                tx("eficacia-escolha_a_caracteristica")
            })
            .clicked()
        {
            *pedido_cep = Some(k);
        }
    });
    if pares.is_empty() {
        ui.weak(tx("eficacia-sem_medicoes"));
    }
    let Some(c) = &v.cep else {
        return;
    };
    egui::Grid::new(("cep_8d_tabela", k))
        .striped(true)
        .spacing([16.0, 2.0])
        .show(ui, |ui| {
            ui.label("");
            ui.strong(tx("oito-d-antes"));
            ui.strong(tx("oito-d-depois"));
            ui.end_row();
            ui.label(tx("eficacia-subgrupos"));
            ui.label(c.subgrupos_antes.to_string());
            ui.label(c.subgrupos_depois.to_string());
            ui.end_row();
            ui.label(tx("eficacia-media"));
            ui.label(decimal(c.media_antes, 4));
            ui.label(decimal(c.media_depois, 4));
            ui.end_row();
            ui.label(tx("eficacia-com_sinal"));
            ui.label(c.sinais_antes.to_string());
            ui.label(c.sinais_depois.to_string());
            ui.end_row();
            let k = |x: Option<f64>| x.map_or_else(|| "–".to_string(), |x| decimal(x, 2));
            ui.label("Cpk");
            ui.label(k(c.cpk_antes));
            ui.label(k(c.cpk_depois));
            ui.end_row();
        });
    let texto = resumo(c);
    if eficaz(c) {
        ui.label(egui::RichText::new(format!("✔ {texto}")).strong());
    } else {
        ui.colored_label(AMBAR, texto);
    }
    if c.sinais_depois > 0 && eficaz(c) {
        ui.weak(tx("eficacia-recalcular_limites"));
    }
    ui.weak(fx(
        "eficacia-conferido",
        &[
            ("d", vx(&crate::datas::dt(&c.conferido_em))),
            ("l", vx(&crate::datas::dt(&c.limites_de))),
        ],
    ));
}

/// Os prazos da reclamação de cliente no 8D: a contenção em 24 h e a resposta com o 8D no
/// prazo do cliente, cada um com a situação.
fn reclamacao_ui(
    ui: &mut egui::Ui,
    n: &crate::nc::NaoConformidade,
    d: &utsim_qualidade_core::oito_d::OitoD,
    hoje: &str,
) {
    use crate::acoes::{Situacao, situacao};
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.strong(fx(
            "oito-d-reclamacao",
            &[("c", vx(&n.origem_por_extenso()))],
        ));
        ui.horizontal_wrapped(|ui| {
            let c = n.prazo_contencao().unwrap_or_default();
            let t = fx("oito-d-contencao_ate", &[("d", vx(&crate::datas::dt(&c)))]);
            if !d.contencao.is_empty() && d.contencao.iter().all(|x| x.feita) {
                ui.label(format!("{t} · {}", tx("oito-d-contencao_feita")));
            } else if situacao(&c, hoje).atrasada() {
                ui.colored_label(
                    VERMELHO,
                    format!("{t} · {}", tx("oito-d-contencao_vencida")),
                );
            } else {
                ui.colored_label(AMBAR, t);
            }
            ui.separator();
            let r = n.prazo_resposta().unwrap_or_default();
            let t = fx(
                "oito-d-resposta_ate",
                &[
                    ("d", vx(&crate::datas::dt(&r))),
                    ("n", vx(&n.dias_para_responder())),
                ],
            );
            if !n.respondida_em.is_empty() {
                ui.label(format!(
                    "{t} · {}",
                    fx(
                        "oito-d-respondida_em",
                        &[("d", vx(&crate::datas::dt(&n.respondida_em)))]
                    )
                ));
            } else {
                let sit = situacao(&r, hoje);
                let txt = format!("{t} · {}", sit.texto());
                match sit {
                    Situacao::Atrasada(_) => {
                        ui.colored_label(VERMELHO, txt);
                    }
                    Situacao::VenceHoje => {
                        ui.colored_label(AMBAR, txt);
                    }
                    _ => {
                        ui.label(txt);
                    }
                }
            }
        });
    });
}
