//! "Comece por aqui": os passos que põem uma unidade nova para funcionar, com o que já foi
//! feito e o botão que leva a cada um. Some quando a unidade já está em uso.

use eframe::egui;
use utsim_posto_ui::Sessao;
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};

use crate::app::Tela;
use crate::texto::{fx, tx, vx};

/// Um passo: a tela onde ele é feito, o nome dela, o que fazer e se já foi feito.
#[derive(Clone, Debug, PartialEq)]
pub struct Passo {
    pub tela: Tela,
    pub nome: &'static str,
    pub texto: &'static str,
    pub feito: bool,
}

/// Os passos, na ordem.
pub fn passos(s: &Sessao) -> Vec<Passo> {
    let tem = |c: &str| {
        s.unidade
            .as_ref()
            .is_some_and(|u| !u.estado().lista::<serde_json::Value>(c).is_empty())
    };
    let plano = crate::comum::lista::<LinhaControle>(s, CONTROLE);
    let p = |tela, nome, texto, feito| Passo {
        tela,
        nome: tx(nome),
        texto: tx(texto),
        feito,
    };
    vec![
        p(
            Tela::Postos,
            "app-postos",
            "comeco-postos",
            !crate::comum::postos(s).is_empty(),
        ),
        p(
            Tela::Planos,
            "app-planos",
            "comeco-plano",
            !plano.is_empty(),
        ),
        p(
            Tela::Cep,
            "app-cep",
            "comeco-limites",
            tem(crate::cep::LIMITES),
        ),
        p(
            Tela::Controles,
            "app-controles",
            "comeco-medir",
            tem(crate::coleta::MEDICOES),
        ),
        p(
            Tela::Producao,
            "app-producao",
            "comeco-producao",
            tem(crate::producao::COLECAO),
        ),
    ]
}

/// A unidade ainda está no começo: poucos passos feitos e nenhuma NC nem 8D.
pub fn no_comeco(s: &Sessao, passos: &[Passo]) -> bool {
    s.unidade.is_some()
        && passos.iter().filter(|p| p.feito).count() < 4
        && crate::nc::lista(s).is_empty()
        && crate::oito_d::TelaOitoD::lista(s).is_empty()
}

/// Desenha os passos.
pub fn mostrar(ui: &mut egui::Ui, passos: &[Passo]) {
    let feitos = passos.iter().filter(|p| p.feito).count();
    ui.add_space(24.0);
    ui.label(
        egui::RichText::new(tx("comeco-titulo").to_uppercase())
            .size(12.0)
            .strong()
            .color(ui.visuals().weak_text_color()),
    );
    ui.weak(fx(
        "comeco-feitos",
        &[("n", vx(&feitos)), ("t", vx(&passos.len()))],
    ));
    ui.add_space(6.0);
    let proximo = passos.iter().position(|p| !p.feito);
    egui::Grid::new("comeco")
        .num_columns(3)
        .spacing([14.0, 8.0])
        .show(ui, |ui| {
            for (k, p) in passos.iter().enumerate() {
                if p.feito {
                    ui.colored_label(crate::projeto::GEMEO, "✔");
                } else {
                    ui.strong((k + 1).to_string());
                }
                if Some(k) == proximo {
                    ui.strong(p.texto);
                } else if p.feito {
                    ui.weak(p.texto);
                } else {
                    ui.label(p.texto);
                }
                crate::comum::botao_da_tela(ui, p.tela, p.nome);
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.weak(tx("comeco-planilha"));
        crate::comum::botao_da_tela(ui, Tela::Importar, tx("app-importar"));
    });
}
