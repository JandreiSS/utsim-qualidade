//! A janela: tela inicial, postos e simulação de qualidade.

use crate::texto::tx;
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
    /// A unidade como documento: começa sem pasta, Salvar, Salvar como e a guarda.
    pub documento: utsim_posto_ui::Documento,
}

impl App {
    pub fn new(config: Option<PathBuf>) -> App {
        let mut sessao = Sessao::nova(config);
        sessao.usar_idioma_guardado();
        // O app abre numa unidade em branco e já deixa trabalhar: ela vai para uma pasta no
        // primeiro Salvar.
        sessao.rascunho();
        let mut inicial = TelaInicial::default();
        inicial.sem_pasta = true;
        App {
            sessao,
            tela: Tela::Postos,
            documento: utsim_posto_ui::Documento::default(),
            pedido: None,
            inicial,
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
        // A barra do documento, no canto de cima à esquerda: salvamento automático, Salvar e
        // Salvar como. Na tela Modelo o Ctrl+S fica com o editor do modelo.
        egui::Panel::top("documento").show(ui, |ui| {
            ui.add_space(2.0);
            self.documento.barra(ui, &mut self.sessao);
            ui.add_space(2.0);
        });
        self.documento
            .atalhos(ui.ctx(), &mut self.sessao, self.tela != Tela::Modelo);
        self.telas(ui);
        // Fechar, abrir ou começar com trabalho não salvo: pergunta antes.
        self.documento
            .quadro(ui.ctx(), &mut self.sessao, crate::TITULO);
        if self.documento.trocou() {
            self.inicial = TelaInicial::default();
            self.inicial.sem_pasta = true;
            self.tela = if self.sessao.tem_modelo() {
                Tela::Modelo
            } else {
                Tela::Postos
            };
        }
    }

    fn telas(&mut self, ui: &mut egui::Ui) {
        self.sessao.atualizar_se_preciso(ui.ctx());
        egui::Panel::left("navegacao")
            .default_size(utsim_ui_tema::navegacao::LARGURA)
            .resizable(false)
            .show(ui, |ui| self.barra_lateral(ui));
        // Desfazer e Refazer das gravações na unidade, em todas as telas. Na tela Modelo os
        // atalhos ficam com o editor do modelo.
        let atalhos = self.tela != Tela::Modelo;
        egui::Panel::bottom("estado").show(ui, |ui| {
            ui.horizontal(|ui| {
                self.sessao.desfazer_ui(ui, atalhos);
                self.sessao.barra(ui);
            });
        });
        if let Some((modelo, objeto)) = self.modelo.pedido_ferramentas.take() {
            self.ferramentas.abrir_no(&modelo, &objeto);
            self.tela = Tela::Ferramentas;
        }
        self.ferramentas
            .atender_limites(&mut self.sessao, &mut self.modelo);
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
        let motivo = tx("app-abra_uma_unidade_no_inicio");
        let it = |t, nome| Item::novo(t, nome).bloqueado_se(sem, motivo);
        let grupos = [
            Grupo {
                titulo: None,
                itens: vec![Item::novo(Tela::Inicial, tx("app-inicio"))],
            },
            Grupo {
                titulo: Some(tx("app-modelo_e_postos")),
                itens: vec![
                    Item::novo(Tela::Modelo, tx("app-modelo"))
                        .bloqueado_se(sem && !self.modelo.aberto(), motivo),
                    it(Tela::Postos, tx("app-postos")),
                ],
            },
            Grupo {
                titulo: Some(tx("app-ferramentas_e_estudos")),
                itens: vec![it(Tela::Ferramentas, tx("app-ferramentas"))],
            },
            Grupo {
                titulo: Some(tx("app-analises")),
                itens: vec![
                    it(Tela::Simulacao, tx("app-simulacao_de_qualidade")),
                    it(Tela::Custos, tx("app-custo_da_qualidade")),
                    it(Tela::Cep, tx("app-cep")),
                ],
            },
            Grupo {
                titulo: Some(tx("app-acoes_e_registros")),
                itens: vec![
                    it(Tela::Planos, tx("app-planos")),
                    it(Tela::OitoD, tx("app-8d")),
                ],
            },
        ];
        let linhas = utsim_posto_ui::linhas_da_barra(&self.sessao, &self.modelo);
        Barra {
            nome: crate::TITULO,
            cor: COR_APP,
            icone: Some(crate::ICONE),
            linhas: &linhas,
            grupos: &grupos,
        }
        .mostrar(ui, &mut self.tela);
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            self.sessao.seletor_de_idioma(ui);
        });
    }

    /// A abertura: abrir ou criar a unidade, os recentes e onde fica salvo.
    fn abertura(&mut self, ui: &mut egui::Ui) {
        match self.inicial.ui(ui, &mut self.sessao, &marca()) {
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
            Some(Saida::PedirAbrir(p)) => self
                .documento
                .pedir(&mut self.sessao, utsim_posto_ui::Depois::Abrir(p)),
            Some(Saida::PedirNova) => self
                .documento
                .pedir(&mut self.sessao, utsim_posto_ui::Depois::Nova),
            Some(Saida::Acao(_)) | None => {}
        }
    }
}

/// A cor do app (a mesma do lançador).
pub const COR_APP: egui::Color32 = egui::Color32::from_rgb(0x3A, 0x6E, 0xE0);

/// O nome, a cor e o ícone do app na abertura (os mesmos do lançador), na língua de agora.
pub fn marca() -> Marca {
    Marca {
        nome: crate::TITULO,
        subtitulo: tx("app-engenharia_da_qualidade"),
        cor: COR_APP,
        icone: Some(crate::ICONE),
        modelo: tx("app-abra_um_arquivo_ron_do"),
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        utsim_ui_tema::maximizar_no_inicio(ui.ctx());
        self.draw(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        utsim_posto_ui::abrir::ao_fechar(
            &mut self.ferramentas,
            &mut self.sessao,
            self.pedido.as_ref(),
            "qualidade",
            env!("CARGO_PKG_VERSION"),
            Some(capacidade_do_modelo),
        );
    }
}

/// A capacidade simulada de cada característica do modelo do pedido (resultado
/// `capacidade_simulada`), que volta para o app que pediu (o UTSim Produto).
pub fn capacidade_do_modelo(
    caminho: &std::path::Path,
    reps: Option<u32>,
) -> Result<utsim_troca::Resultado, String> {
    let model = utsim_model::Model::load(caminho).map_err(|e| e.to_string())?;
    let dados = utsim_qualidade_core::simulado::capacidade_para_troca(&model, reps)
        .map_err(|e| e.to_string())?;
    Ok(utsim_troca::Resultado {
        ferramenta: "capacidade_simulada".into(),
        formato: 1,
        dados,
    })
}
