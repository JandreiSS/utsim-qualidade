//! A janela: tela inicial, postos e simulação de qualidade.

use std::path::PathBuf;

use eframe::egui;

use std::sync::Arc;

use utsim_posto_ui::{
    FnSimular, Marca, Saida, Sessao, TelaFerramentas, TelaInicial, TelaModelo, TelaPostos,
};

use crate::cep::TelaCep;
use crate::custos::TelaCustos;
use crate::oito_d::TelaOitoD;
use crate::planos::TelaPlanos;
use crate::simulacao::TelaSimulacao;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tela {
    Inicial,
    Postos,
    Modelo,
    Ferramentas,
    Simulacao,
    Custos,
    Planos,
    OitoD,
    Cep,
}

pub struct App {
    pub sessao: Sessao,
    pub tela: Tela,
    pub inicial: TelaInicial,
    pub postos: TelaPostos,
    pub modelo: TelaModelo,
    pub ferramentas: TelaFerramentas,
    pub simulacao: TelaSimulacao,
    pub custos: TelaCustos,
    pub planos: TelaPlanos,
    pub oito_d: TelaOitoD,
    pub cep: TelaCep,
    /// O pedido de outro app (`--utsim-pedido`), respondido ao fechar.
    pub pedido: Option<utsim_posto_ui::abrir::Atendido>,
}

impl App {
    pub fn new(config: Option<PathBuf>) -> App {
        App {
            sessao: Sessao::nova(config),
            tela: Tela::Inicial,
            pedido: None,
            inicial: TelaInicial::default(),
            postos: TelaPostos::default(),
            modelo: crate::modelo::tela(),
            ferramentas: TelaFerramentas::nova(
                utsim_estudo::App::Qualidade,
                crate::identidade(),
                Some(FnSimular {
                    leituras: Arc::new(utsim_qualidade_core::estudo::leituras),
                    puxar: Arc::new(utsim_qualidade_core::estudo::puxar),
                    limites: Some(Arc::new(utsim_qualidade_core::estudo::limites)),
                }),
            ),
            simulacao: TelaSimulacao::default(),
            custos: TelaCustos::default(),
            planos: TelaPlanos::default(),
            oito_d: TelaOitoD::default(),
            cep: TelaCep::novo(),
        }
    }

    /// Atende o pedido da linha de comando (`--utsim-abrir`, seção 2.2 do plano de
    /// integração): o modelo no nó, ou os dados numa ferramenta.
    pub fn atender(&mut self, a: &utsim_posto_ui::Abrir) {
        let destino = utsim_posto_ui::abrir::atender(
            a,
            &mut self.sessao,
            &mut self.modelo,
            &mut self.ferramentas,
        );
        self.pedido = utsim_posto_ui::abrir::Atendido::de(a, &self.ferramentas);
        match destino {
            Some(utsim_posto_ui::Destino::Modelo) => self.tela = Tela::Modelo,
            Some(utsim_posto_ui::Destino::Ferramentas) => self.tela = Tela::Ferramentas,
            None => {}
        }
    }

    pub fn draw(&mut self, ui: &mut egui::Ui) {
        self.sessao.atualizar_se_preciso(ui.ctx());
        egui::Panel::left("navegacao")
            .default_size(utsim_ui_tema::navegacao::LARGURA)
            .resizable(false)
            .show(ui, |ui| self.barra_lateral(ui));
        egui::Panel::bottom("estado").show(ui, |ui| self.sessao.barra(ui));
        if let Some((modelo, objeto)) = self.modelo.pedido_ferramentas.take() {
            self.ferramentas.abrir_no(&modelo, &objeto);
            self.tela = Tela::Ferramentas;
        }
        if self.tela != Tela::Ferramentas {
            self.ferramentas.gravar_pendente(&mut self.sessao);
        }
        egui::CentralPanel::default().show(ui, |ui| {
            if self.tela == Tela::Ferramentas {
                // A tela tem as próprias barras de rolagem (lista e ferramenta).
                self.ferramentas.ui(ui, &mut self.sessao);
                return;
            }
            if self.tela == Tela::Modelo {
                // Três zonas, cada uma com a própria rolagem.
                self.modelo.ui(ui, &mut self.sessao);
                return;
            }
            if self.tela == Tela::Inicial {
                self.abertura(ui);
                return;
            }
            egui::ScrollArea::both().show(ui, |ui| match self.tela {
                Tela::Inicial => {}
                Tela::Postos => self.postos.ui(ui, &mut self.sessao),
                Tela::Modelo | Tela::Ferramentas => {}
                Tela::Simulacao => self.simulacao.ui(ui, &mut self.sessao),
                Tela::Custos => self.custos.ui(ui, &mut self.sessao),
                Tela::Planos => self.planos.ui(ui, &mut self.sessao),
                Tela::OitoD => self.oito_d.ui(ui, &mut self.sessao),
                Tela::Cep => self.cep.ui(ui, &mut self.sessao),
            });
        });
    }
}

impl App {
    /// A barra lateral: o app, a unidade aberta e as telas em grupos. Sem unidade, só o
    /// Início fica ativo (e o Modelo, quando há um modelo aberto pelo 3D).
    fn barra_lateral(&mut self, ui: &mut egui::Ui) {
        use utsim_ui_tema::navegacao::{Barra, Grupo, Item};
        let sem = self.sessao.unidade.is_none();
        let motivo = "Abra uma unidade no Início.";
        let it = |t, nome| Item::novo(t, nome).bloqueado_se(sem, motivo);
        let grupos = [
            Grupo {
                titulo: None,
                itens: vec![Item::novo(Tela::Inicial, "Início")],
            },
            Grupo {
                titulo: Some("Modelo e postos"),
                itens: vec![
                    Item::novo(Tela::Modelo, "Modelo")
                        .bloqueado_se(sem && !self.modelo.aberto(), motivo),
                    it(Tela::Postos, "Postos"),
                ],
            },
            Grupo {
                titulo: Some("Ferramentas e estudos"),
                itens: vec![it(Tela::Ferramentas, "Ferramentas")],
            },
            Grupo {
                titulo: Some("Análises"),
                itens: vec![
                    it(Tela::Simulacao, "Simulação de qualidade"),
                    it(Tela::Custos, "Custo da qualidade"),
                    it(Tela::Cep, "CEP"),
                ],
            },
            Grupo {
                titulo: Some("Ações e registros"),
                itens: vec![it(Tela::Planos, "Planos"), it(Tela::OitoD, "8D")],
            },
        ];
        let linhas = utsim_posto_ui::linhas_da_barra(&self.sessao, &self.modelo);
        Barra {
            nome: crate::TITULO,
            cor: MARCA.cor,
            icone: MARCA.icone,
            linhas: &linhas,
            grupos: &grupos,
        }
        .mostrar(ui, &mut self.tela);
    }

    /// A abertura: abrir ou criar a unidade, os recentes e onde fica salvo.
    fn abertura(&mut self, ui: &mut egui::Ui) {
        match self.inicial.ui(ui, &mut self.sessao, &MARCA) {
            Some(Saida::Aberta | Saida::Continuar) => {
                self.tela = if self.sessao.tem_modelo() {
                    Tela::Modelo
                } else {
                    Tela::Postos
                };
            }
            Some(Saida::Modelo(p)) => {
                let autor = self.sessao.config.autor.clone();
                match self.modelo.abrir(&p, &autor) {
                    Ok(()) => self.tela = Tela::Modelo,
                    Err(e) => self.sessao.falhar(e),
                }
            }
            Some(Saida::Acao(_)) | None => {}
        }
    }
}

/// O nome, a cor e o ícone do app na abertura (os mesmos do lançador).
pub const MARCA: Marca = Marca {
    nome: crate::TITULO,
    subtitulo: "Engenharia da qualidade",
    cor: egui::Color32::from_rgb(0x3A, 0x6E, 0xE0),
    icone: Some(crate::ICONE),
    modelo: "Abra um arquivo .ron do simulador para ver e editar a qualidade de cada nó.",
};

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        utsim_ui_tema::maximizar_no_inicio(ui.ctx());
        self.draw(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.ferramentas.gravar_pendente(&mut self.sessao);
        if let Some(p) = &self.pedido
            && let Some(Err(e)) = p.responder(
                &self.ferramentas,
                &self.sessao,
                "qualidade",
                env!("CARGO_PKG_VERSION"),
            )
        {
            eprintln!("resposta do pedido: {e}");
        }
    }
}
