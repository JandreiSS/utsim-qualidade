//! Quem aprova na unidade. A revisão de um documento, o encerramento de um 8D e uma
//! auditoria são aprovados pela pessoa com quem a unidade está aberta (o autor da sessão),
//! desde que ela esteja na lista de aprovadores daquele documento e confirme o seu PIN.
//! Ninguém digita o nome de outra pessoa.
//!
//! O PIN nunca é guardado: a unidade guarda um sal aleatório e o SHA-256 repetido de sal e
//! PIN ([`hash_pin`]). Quem confere calcula o mesmo e compara. Um PIN tem de 4 a 8
//! algarismos; cinco erros seguidos da mesma pessoa travam a aprovação até o programa
//! ser aberto de novo.
//!
//! A lista começa vazia: o primeiro aprovador se cadastra a si mesmo. Depois, só quem já
//! é aprovador (com o seu PIN) cadastra, muda ou tira alguém. As aprovações do 8D e da
//! auditoria ficam na coleção [`APROVACOES`], uma por documento; a da revisão fica na
//! própria revisão, como antes.

use eframe::egui;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utsim_posto_ui::{Sessao, util};

use crate::texto::{fx, tx, vx};

/// Coleção dos aprovadores.
pub const COLECAO: &str = "aprovadores";
/// Coleção das aprovações do 8D e da auditoria.
pub const APROVACOES: &str = "aprovacoes";

/// Quantas vezes o SHA-256 é repetido: torna cada tentativa de adivinhar mais lenta.
const RODADAS: u32 = 20_000;
/// Erros seguidos de PIN que travam a pessoa até o programa ser aberto de novo.
const ERROS_MAX: u32 = 5;

/// O documento que se aprova.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Doc {
    /// A revisão do plano de controle, do plano de inspeção, da PFMEA ou dos limites.
    Revisao,
    /// O encerramento de um 8D.
    OitoD,
    /// Uma auditoria em camadas.
    Auditoria,
}

impl Doc {
    pub const TODOS: [Doc; 3] = [Doc::Revisao, Doc::OitoD, Doc::Auditoria];

    pub fn nome(self) -> &'static str {
        match self {
            Doc::Revisao => tx("aprovadores-doc_revisao"),
            Doc::OitoD => tx("aprovadores-doc_8d"),
            Doc::Auditoria => tx("aprovadores-doc_auditoria"),
        }
    }

    fn chave(self) -> &'static str {
        match self {
            Doc::Revisao => "revisao",
            Doc::OitoD => "oito_d",
            Doc::Auditoria => "auditoria",
        }
    }
}

/// Uma pessoa que pode aprovar, com o hash do seu PIN.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Aprovador {
    #[serde(default)]
    pub id: String,
    /// O nome com que a pessoa abre a unidade.
    pub nome: String,
    /// Os documentos que ela aprova.
    #[serde(default)]
    pub documentos: Vec<Doc>,
    /// Sal aleatório (hex).
    pub sal: String,
    /// [`hash_pin`] do sal e do PIN (hex).
    pub hash: String,
    /// Quem cadastrou ou mudou por último, e quando (`AAAA-MM-DD`).
    #[serde(default)]
    pub cadastrado_por: String,
    #[serde(default)]
    pub cadastrado_em: String,
}

impl Aprovador {
    pub fn aprova(&self, d: Doc) -> bool {
        self.documentos.contains(&d)
    }

    pub fn confere(&self, pin: &str) -> bool {
        !self.sal.is_empty() && hash_pin(&self.sal, pin.trim()) == self.hash
    }
}

/// A aprovação de um 8D ou de uma auditoria.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Aprovacao {
    #[serde(default)]
    pub id: String,
    pub documento: Option<Doc>,
    /// O id do 8D ou da auditoria.
    pub alvo: String,
    pub por: String,
    /// `AAAA-MM-DD`.
    pub em: String,
}

/// O SHA-256 repetido [`RODADAS`] vezes do sal e do PIN, em hex.
pub fn hash_pin(sal: &str, pin: &str) -> String {
    let mut h: [u8; 32] = Sha256::new()
        .chain_update(sal.as_bytes())
        .chain_update(b"|")
        .chain_update(pin.as_bytes())
        .finalize()
        .into();
    for _ in 1..RODADAS {
        h = Sha256::new()
            .chain_update(h)
            .chain_update(sal.as_bytes())
            .finalize()
            .into();
    }
    h.iter().map(|b| format!("{b:02x}")).collect()
}

/// Um PIN aceito: de 4 a 8 algarismos.
pub fn pin_valido(pin: &str) -> bool {
    let p = pin.trim();
    (4..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_digit())
}

fn novo_sal() -> String {
    format!(
        "{}{}",
        utsim_posto::pasta::novo_id(),
        utsim_posto::pasta::novo_id()
    )
}

/// Os aprovadores da unidade, por nome.
pub fn lista(s: &Sessao) -> Vec<Aprovador> {
    let mut v: Vec<Aprovador> = crate::comum::lista(s, COLECAO).as_ref().clone();
    v.sort_by_key(|a| a.nome.to_lowercase());
    v
}

/// O nome com que a unidade está aberta.
pub fn autor(s: &Sessao) -> String {
    s.unidade
        .as_ref()
        .map_or(String::new(), |u| u.autor().trim().to_string())
}

fn mesmo_nome(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// O cadastro de quem está com a unidade aberta, se é aprovador.
pub fn do_autor(s: &Sessao) -> Option<Aprovador> {
    let a = autor(s);
    lista(s).into_iter().find(|x| mesmo_nome(&x.nome, &a))
}

/// Os erros seguidos de PIN de cada pessoa, nesta abertura do programa.
static ERROS: std::sync::Mutex<Option<std::collections::HashMap<String, u32>>> =
    std::sync::Mutex::new(None);

fn erros(nome: &str) -> u32 {
    let g = ERROS.lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref()
        .and_then(|m| m.get(&nome.to_lowercase()).copied())
        .unwrap_or(0)
}

fn contar_erro(nome: &str, errou: bool) {
    let mut g = ERROS.lock().unwrap_or_else(|e| e.into_inner());
    let m = g.get_or_insert_with(Default::default);
    if errou {
        *m.entry(nome.to_lowercase()).or_default() += 1;
    } else {
        m.remove(&nome.to_lowercase());
    }
}

/// Confere que quem está com a unidade aberta aprova `d` e que o PIN é o seu. Devolve o
/// nome de quem aprova, ou o motivo da recusa.
pub fn conferir(s: &Sessao, d: Option<Doc>, pin: &str) -> Result<String, String> {
    let nome = autor(s);
    if nome.is_empty() {
        return Err(tx("aprovadores-sem_autor").to_string());
    }
    let Some(a) = do_autor(s) else {
        return Err(if lista(s).is_empty() {
            tx("aprovadores-lista_vazia").to_string()
        } else {
            fx("aprovadores-nao_e_aprovador", &[("n", vx(&nome))])
        });
    };
    if let Some(d) = d
        && !a.aprova(d)
    {
        return Err(fx(
            "aprovadores-nao_aprova",
            &[("n", vx(&a.nome)), ("d", vx(&d.nome()))],
        ));
    }
    if erros(&a.nome) >= ERROS_MAX {
        return Err(tx("aprovadores-travado").to_string());
    }
    let ok = a.confere(pin);
    contar_erro(&a.nome, !ok);
    if ok {
        Ok(a.nome)
    } else {
        Err(tx("aprovadores-pin_errado").to_string())
    }
}

/// Cadastra `nome` (ou muda os documentos e, com `pin_novo`, o PIN de quem já está na
/// lista). Com a lista vazia, só quem está com a unidade aberta se cadastra, e o seu PIN
/// novo vale como confirmação; depois, quem cadastra confirma com o próprio PIN.
pub fn cadastrar(
    s: &mut Sessao,
    nome: &str,
    documentos: &[Doc],
    pin_novo: &str,
    pin_de_quem_cadastra: &str,
) -> Result<(), String> {
    let nome = nome.trim();
    if nome.is_empty() {
        return Err(tx("aprovadores-informe_nome").to_string());
    }
    let todos = lista(s);
    let quem = if todos.is_empty() {
        if !mesmo_nome(nome, &autor(s)) {
            return Err(fx("aprovadores-primeiro_e_voce", &[("n", vx(&autor(s)))]));
        }
        autor(s)
    } else {
        conferir(s, None, pin_de_quem_cadastra)?
    };
    let existente = todos.into_iter().find(|a| mesmo_nome(&a.nome, nome));
    let mut a = existente.clone().unwrap_or_else(|| Aprovador {
        nome: nome.to_string(),
        ..Aprovador::default()
    });
    if !pin_novo.trim().is_empty() || existente.is_none() {
        if !pin_valido(pin_novo) {
            return Err(tx("aprovadores-pin_invalido").to_string());
        }
        a.sal = novo_sal();
        a.hash = hash_pin(&a.sal, pin_novo.trim());
    }
    let mut docs: Vec<Doc> = documentos.to_vec();
    docs.sort();
    docs.dedup();
    a.documentos = docs;
    a.cadastrado_por = quem;
    a.cadastrado_em = util::hoje();
    let u = s
        .unidade
        .as_mut()
        .ok_or_else(|| tx("coleta-sem_unidade").to_string())?;
    let id = a.id.clone();
    u.gravar(COLECAO, &id, &a).map_err(|e| e.to_string())?;
    s.mudou();
    Ok(())
}

/// Tira `id` da lista, confirmado pelo PIN de quem está com a unidade aberta.
pub fn remover(s: &mut Sessao, id: &str, pin: &str) -> Result<(), String> {
    conferir(s, None, pin)?;
    let u = s
        .unidade
        .as_mut()
        .ok_or_else(|| tx("coleta-sem_unidade").to_string())?;
    u.remover(COLECAO, id).map_err(|e| e.to_string())?;
    s.mudou();
    Ok(())
}

/// A aprovação de um 8D ou de uma auditoria, se há.
pub fn aprovacao(s: &Sessao, d: Doc, alvo: &str) -> Option<Aprovacao> {
    crate::comum::lista::<Aprovacao>(s, APROVACOES)
        .iter()
        .find(|a| a.documento == Some(d) && a.alvo == alvo)
        .cloned()
}

/// Aprova o 8D ou a auditoria `alvo` em nome de quem está com a unidade aberta, conferido
/// o PIN. `nao_pode` é quem não pode aprovar (o auditor da própria auditoria).
pub fn aprovar(
    s: &mut Sessao,
    d: Doc,
    alvo: &str,
    nao_pode: &str,
    pin: &str,
) -> Result<Aprovacao, String> {
    if aprovacao(s, d, alvo).is_some() {
        return Err(tx("aprovadores-ja_aprovado").to_string());
    }
    let por = conferir(s, Some(d), pin)?;
    if !nao_pode.trim().is_empty() && mesmo_nome(&por, nao_pode) {
        return Err(tx("aprovadores-mesma_pessoa").to_string());
    }
    let a = Aprovacao {
        id: format!("{}-{alvo}", d.chave()),
        documento: Some(d),
        alvo: alvo.to_string(),
        por,
        em: util::hoje(),
    };
    let u = s
        .unidade
        .as_mut()
        .ok_or_else(|| tx("coleta-sem_unidade").to_string())?;
    u.gravar(APROVACOES, &a.id, &a).map_err(|e| e.to_string())?;
    s.mudou();
    Ok(a)
}

/// "Aprovado por Ana em 2026-12-14".
pub fn texto(a: &Aprovacao) -> String {
    fx(
        "aprovadores-aprovado_por",
        &[("a", vx(&a.por)), ("e", vx(&crate::datas::dt(&a.em)))],
    )
}

/// O PIN e o botão de aprovar em nome de quem está com a unidade aberta. Devolve `true`
/// quando o botão foi clicado (com algo no PIN).
pub fn pin_ui(
    ui: &mut egui::Ui,
    autor: &str,
    pin: &mut String,
    id: impl std::hash::Hash + std::fmt::Debug,
) -> bool {
    let mut clicou = false;
    ui.horizontal(|ui| {
        ui.push_id(id, |ui| {
            let rotulo = ui.label(fx("aprovadores-aprovar_como", &[("n", vx(&autor))]));
            let campo = ui
                .add(
                    egui::TextEdit::singleline(pin)
                        .password(true)
                        .hint_text(tx("aprovadores-pin"))
                        .desired_width(70.0),
                )
                .labelled_by(rotulo.id);
            // Enter no campo do PIN aprova, como o botão.
            let enter = campo.lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                && !pin.trim().is_empty();
            let botao = ui
                .add_enabled(
                    !pin.trim().is_empty(),
                    egui::Button::new(tx("aprovadores-aprovar")),
                )
                .on_hover_text(tx("aprovadores-aprovar_dica"))
                .clicked();
            clicou = enter || botao;
        });
    });
    clicou
}

/// A tela dos aprovadores: quem aprova o quê e o cadastro.
#[derive(Default)]
pub struct TelaAprovadores {
    pub nome: String,
    pub documentos: Vec<Doc>,
    pub pin_novo: String,
    /// O PIN de quem está com a unidade aberta, que confirma o cadastro.
    pub meu_pin: String,
}

impl TelaAprovadores {
    /// Grava o formulário.
    pub fn gravar(&mut self, s: &mut Sessao) -> bool {
        match cadastrar(
            s,
            &self.nome,
            &self.documentos,
            &self.pin_novo,
            &self.meu_pin,
        ) {
            Ok(()) => {
                s.avisar(fx("aprovadores-gravado", &[("n", vx(&self.nome.trim()))]));
                *self = TelaAprovadores::default();
                true
            }
            Err(e) => {
                s.falhar(e);
                self.meu_pin.clear();
                false
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        crate::comum::cabecalho(
            ui,
            tx("aprovadores-titulo"),
            tx("aprovadores-explicacao"),
            None,
        );
        if s.unidade.is_none() {
            return;
        }
        let todos = lista(s);
        let vazia = todos.is_empty();
        if vazia {
            crate::comum::primeiro_passo(
                ui,
                &fx("aprovadores-primeiro_passo", &[("n", vx(&autor(s)))]),
            );
            if self.nome.trim().is_empty() {
                self.nome = autor(s);
            }
        } else {
            let mut editar = None;
            let mut tirar = None;
            egui::Grid::new("aprovadores_lista")
                .striped(true)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    ui.strong(tx("aprovadores-nome"));
                    for d in Doc::TODOS {
                        ui.strong(d.nome());
                    }
                    ui.strong(tx("aprovadores-cadastrado"));
                    ui.label("");
                    ui.end_row();
                    for a in &todos {
                        ui.label(&a.nome);
                        for d in Doc::TODOS {
                            ui.label(if a.aprova(d) { "✔" } else { "–" });
                        }
                        ui.weak(fx(
                            "aprovadores-cadastrado_por",
                            &[
                                ("a", vx(&a.cadastrado_por)),
                                ("e", vx(&crate::datas::dt(&a.cadastrado_em))),
                            ],
                        ));
                        ui.horizontal(|ui| {
                            if ui.small_button(tx("aprovadores-editar")).clicked() {
                                editar = Some(a.clone());
                            }
                            if ui.small_button(tx("aprovadores-tirar")).clicked() {
                                tirar = Some(a.id.clone());
                            }
                        });
                        ui.end_row();
                    }
                });
            if let Some(a) = editar {
                self.nome = a.nome;
                self.documentos = a.documentos;
                self.pin_novo.clear();
            }
            if let Some(id) = tirar {
                match remover(s, &id, &self.meu_pin) {
                    Ok(()) => s.avisar(tx("aprovadores-tirado")),
                    Err(e) => s.falhar(e),
                }
                self.meu_pin.clear();
            }
            ui.add_space(8.0);
        }
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(tx("aprovadores-cadastrar"));
            egui::Grid::new("aprovadores_form")
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    let r = ui.label(tx("aprovadores-nome"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.nome)
                            .hint_text(tx("aprovadores-nome_dica"))
                            .desired_width(200.0),
                    )
                    .labelled_by(r.id);
                    ui.end_row();
                    ui.label(tx("aprovadores-aprova"));
                    ui.horizontal(|ui| {
                        for d in Doc::TODOS {
                            let mut sim = self.documentos.contains(&d);
                            if ui.checkbox(&mut sim, d.nome()).changed() {
                                if sim {
                                    self.documentos.push(d);
                                } else {
                                    self.documentos.retain(|x| *x != d);
                                }
                            }
                        }
                    });
                    ui.end_row();
                    let r = ui.label(tx("aprovadores-pin_novo"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.pin_novo)
                            .password(true)
                            .hint_text(tx("aprovadores-pin_novo_dica"))
                            .desired_width(90.0),
                    )
                    .labelled_by(r.id);
                    ui.end_row();
                    if !vazia {
                        let r = ui.label(fx("aprovadores-seu_pin", &[("n", vx(&autor(s)))]));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.meu_pin)
                                .password(true)
                                .hint_text(tx("aprovadores-seu_pin_dica"))
                                .desired_width(90.0),
                        )
                        .labelled_by(r.id);
                        ui.end_row();
                    }
                });
            if ui.button(tx("aprovadores-gravar")).clicked() {
                self.gravar(s);
            }
        });
        ui.weak(tx("aprovadores-como_guarda"));
    }
}
