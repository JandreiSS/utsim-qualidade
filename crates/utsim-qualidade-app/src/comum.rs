//! Pequenos campos usados pelas telas de qualidade.

use eframe::egui;

pub const VERMELHO: egui::Color32 = egui::Color32::from_rgb(230, 90, 80);
pub const AMBAR: egui::Color32 = egui::Color32::from_rgb(230, 160, 40);

/// Campo de texto de uma linha com rótulo.
pub use utsim_ui_tema::campos::texto_com_rotulo as campo;

/// Número opcional: caixa para ligar e valor ao lado.
pub fn opcional(ui: &mut egui::Ui, rotulo: &str, v: &mut Option<f64>) {
    utsim_ui_tema::campos::numero_opcional(ui, rotulo, v, None);
}

/// A cor do selo "Simulado" (dados do modelo, não da fábrica).
pub const SIMULADO: egui::Color32 = AMBAR;

/// O cabeçalho igual em todas as telas: o título, o selo da origem dos dados (quando a tela
/// tem uma só) e uma linha sobre o que a tela faz. É o da família, o mesmo de Ferramentas e
/// Postos.
pub use utsim_ui_tema::cabecalho::tela as cabecalho;

/// O estado vazio de uma tela: o que fazer primeiro, num quadro discreto.
pub fn primeiro_passo(ui: &mut egui::Ui, texto: &str) {
    ui.add_space(8.0);
    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_max_width(640.0);
            ui.label(
                egui::RichText::new(crate::texto::tx("comum-primeiro_passo").to_uppercase())
                    .small()
                    .strong()
                    .color(ui.visuals().weak_text_color()),
            );
            ui.label(texto);
        });
}

/// O que identifica o estado da unidade para um cache: a versão da sessão (abrir, fechar,
/// gravar), o número de operações e as aplicadas (gravar, desfazer, ler as de outra
/// pessoa). Qualquer mudança muda a marca.
pub fn marca(s: &utsim_posto_ui::Sessao) -> (u64, usize, usize) {
    match &s.unidade {
        Some(u) => (s.versao, u.total_operacoes(), u.estado().aplicadas),
        None => (s.versao, 0, 0),
    }
}

/// Um valor calculado da unidade guardado entre os quadros: refeito só quando a unidade
/// muda ([`marca`]) ou a chave `K` (um filtro, um período) muda.
pub struct Cache<K, T> {
    feito: Option<((u64, usize, usize), K, T)>,
}

impl<K, T> Default for Cache<K, T> {
    fn default() -> Self {
        Cache { feito: None }
    }
}

impl<K: PartialEq, T> Cache<K, T> {
    /// O valor para a unidade de agora e `chave`, calculado por `f` se preciso.
    pub fn valor(
        &mut self,
        s: &utsim_posto_ui::Sessao,
        chave: K,
        f: impl FnOnce(&utsim_posto_ui::Sessao) -> T,
    ) -> &T {
        let m = marca(s);
        let velho = !matches!(&self.feito, Some((mm, k, _)) if *mm == m && *k == chave);
        if velho {
            self.feito = Some((m, chave, f(s)));
        }
        &self.feito.as_ref().expect("feito").2
    }

    /// Esquece o valor (o próximo [`Cache::valor`] recalcula).
    pub fn limpar(&mut self) {
        self.feito = None;
    }
}

/// Um valor guardado: a pasta da unidade, a marca de quando foi feito e o valor.
type Guardado = (std::path::PathBuf, Vec<u64>, std::rc::Rc<dyn std::any::Any>);

thread_local! {
    static GUARDADOS: std::cell::RefCell<
        std::collections::HashMap<(&'static str, std::any::TypeId), Guardado>,
    > = Default::default();
}

/// O valor guardado com o nome `nome` enquanto a marca for `m`; senão, `f` o refaz.
fn guardar<T: Default + 'static>(
    s: &utsim_posto_ui::Sessao,
    nome: &'static str,
    m: Vec<u64>,
    f: impl FnOnce(&utsim_posto::Unidade) -> T,
) -> std::rc::Rc<T> {
    let Some(u) = &s.unidade else {
        return std::rc::Rc::new(T::default());
    };
    let chave = (nome, std::any::TypeId::of::<T>());
    let achado = GUARDADOS.with(|g| {
        g.borrow().get(&chave).and_then(|(r, mm, v)| {
            (r == u.raiz() && *mm == m)
                .then(|| v.clone().downcast::<T>().ok())
                .flatten()
        })
    });
    if let Some(v) = achado {
        return v;
    }
    // Calculado fora do empréstimo: `f` pode pedir outros valores guardados.
    let v = std::rc::Rc::new(f(u));
    GUARDADOS.with(|g| {
        g.borrow_mut()
            .insert(chave, (u.raiz().to_path_buf(), m, v.clone()));
    });
    v
}

/// Um valor calculado da unidade aberta, guardado com o nome `nome` e refeito só quando a
/// unidade muda ([`marca`]): o que depende de muitas coleções. Sem unidade, `f` não roda e
/// vem o valor padrão.
pub fn guardado<T: Default + 'static>(
    s: &utsim_posto_ui::Sessao,
    nome: &'static str,
    f: impl FnOnce(&utsim_posto::Unidade) -> T,
) -> std::rc::Rc<T> {
    let (a, b, c) = marca(s);
    guardar(s, nome, vec![a, b as u64, c as u64], f)
}

/// Como [`guardado`], refeito só quando muda uma das coleções `de`: gravar uma NC não
/// descarta os lançamentos lidos.
pub fn guardado_de<T: Default + 'static>(
    s: &utsim_posto_ui::Sessao,
    nome: &'static str,
    de: &[&str],
    f: impl FnOnce(&utsim_posto::Unidade) -> T,
) -> std::rc::Rc<T> {
    let m = s
        .unidade
        .as_ref()
        .map(|u| de.iter().map(|c| u.estado().versao(c)).collect())
        .unwrap_or_default();
    guardar(s, nome, m, f)
}

/// Os registros da coleção `colecao` da unidade aberta, lidos uma vez a cada mudança dela
/// e repartidos entre as telas e os quadros ([`guardado_de`]).
pub fn lista<T: serde::de::DeserializeOwned + 'static>(
    s: &utsim_posto_ui::Sessao,
    colecao: &'static str,
) -> std::rc::Rc<Vec<T>> {
    guardado_de(s, colecao, &[colecao], |u| u.estado().lista::<T>(colecao))
}

/// Os postos da unidade aberta (por nome), como [`lista`].
pub fn postos(s: &utsim_posto_ui::Sessao) -> std::rc::Rc<Vec<utsim_posto::Posto>> {
    guardado_de(s, "postos:por_nome", &[utsim_posto::POSTOS], |u| u.postos())
}

/// Quantas linhas uma lista longa mostra de cada vez.
pub const LINHAS: usize = 100;

/// Debaixo de uma lista longa: "Mostrando 100 de 5000" e o botão que mostra mais
/// [`LINHAS`]. Nada quando tudo já aparece.
pub fn mais_linhas(ui: &mut egui::Ui, total: usize, mostrar: &mut usize) {
    if total <= *mostrar {
        return;
    }
    ui.horizontal(|ui| {
        ui.weak(crate::texto::fx(
            "comum-mostrando",
            &[
                ("n", crate::texto::vx(mostrar)),
                ("t", crate::texto::vx(&total)),
            ],
        ));
        if ui
            .small_button(crate::texto::fx(
                "comum-mostrar_mais",
                &[("n", crate::texto::vx(&LINHAS.min(total - *mostrar)))],
            ))
            .clicked()
        {
            *mostrar += LINHAS;
        }
    });
}
