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
    Nc,
    Acoes,
    Instrumentos,
    Pfmea,
    Producao,
    Remessas,
    Lote,
    Auditorias,
    Revisoes,
    Qualificacoes,
    Controles,
    Importar,
    Aprovadores,
    Analise,
    Copias,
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
    pub nc: crate::nc::TelaNc,
    pub acoes: crate::acoes::TelaAcoes,
    pub instrumentos: crate::instrumentos::TelaInstrumentos,
    pub pfmea: crate::pfmea::TelaPfmea,
    pub producao: crate::producao::TelaProducao,
    pub remessas: crate::remessas::TelaRemessas,
    pub rastreio: crate::rastreio::TelaRastreio,
    pub auditorias: crate::auditorias::TelaAuditorias,
    pub qualificacoes: crate::qualificacoes::TelaQualificacoes,
    pub controles: crate::controles::TelaControles,
    pub importar: crate::importar::TelaImportar,
    pub aprovadores: crate::aprovadores::TelaAprovadores,
    pub analise: crate::analise::TelaAnalise,
    pub completo: crate::completo::TelaCompleto,
    /// O último nome de autor que o app tentou levar à unidade aberta.
    autor_levado: String,
    pub copias: crate::copias::TelaCopias,
    pub teclado: crate::teclado::Teclado,
    /// A janela Créditos (o botão fica no pé da barra lateral).
    pub creditos: utsim_ui_tema::creditos::Creditos,
    pub revisoes: crate::revisoes::TelaRevisoes,
    /// O período da faixa "No período" do painel.
    pub painel: crate::painel::EstadoPainel,
    /// Os números do painel, refeitos só quando a unidade, o período ou o dia mudam.
    painel_feito: crate::comum::Cache<
        (crate::nc::Periodo, String, String, String),
        crate::painel::Comparativo,
    >,
    /// A NC que abriu um 8D ainda não gravado: quando o 8D aparece na unidade, a NC passa a
    /// apontar para ele.
    nc_ligar: Option<(String, String)>,
    /// A tela, a unidade e a opção do gêmeo do último quadro: quando mudam, a tela abriu.
    aberta_antes: Option<(Tela, std::path::PathBuf, bool)>,
    /// O pedido de outro app (`--utsim-pedido`), respondido ao fechar.
    pub pedido: Option<utsim_posto_ui::abrir::Atendido>,
    /// A unidade como documento: começa sem pasta, Salvar, Salvar como e a guarda.
    pub documento: utsim_posto_ui::Documento,
    /// O projeto: o modelo que as telas de análise usam juntas (vazio: estudo avulso).
    pub projeto: crate::projeto::Projeto,
    /// O arquivo que a tela Modelo tinha aberto no último quadro (abrir outro muda o projeto).
    arquivo_do_modelo: Option<PathBuf>,
}

/// As bibliotecas do executável, geradas por `scripts/creditos.sh`.
pub const CREDITOS: &str = include_str!("../creditos.json");

/// Separa `--utsim-unidade=<pasta>` dos outros argumentos da linha de comando.
pub fn unidade_dos_args(args: impl IntoIterator<Item = String>) -> (Option<PathBuf>, Vec<String>) {
    let mut pasta = None;
    let mut resto = Vec::new();
    for a in args {
        match a.strip_prefix("--utsim-unidade=") {
            Some(p) => pasta = Some(PathBuf::from(p)),
            None => resto.push(a),
        }
    }
    (pasta, resto)
}

impl App {
    /// Abre a unidade da pasta (`--utsim-unidade`), em nome do autor guardado ou, na primeira
    /// vez, do usuário do computador. Se ela não abre, a barra de estado diz por quê.
    pub fn abrir_unidade(&mut self, pasta: &std::path::Path) -> bool {
        let mut autor = self.sessao.config.autor.trim().to_string();
        if autor.is_empty() {
            autor = std::env::var("USERNAME")
                .or_else(|_| std::env::var("USER"))
                .unwrap_or_default();
        }
        let abriu = self.sessao.abrir(pasta, &autor);
        if abriu {
            self.projeto.largar();
            self.projeto.sugerir(self.sessao.unidade.as_ref());
        }
        abriu
    }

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
            // O app abre no Início, que oferece os jeitos de começar (estudo avulso, projeto
            // do UTSim, outra unidade); a unidade em branco já está pronta para o trabalho.
            tela: Tela::Inicial,
            projeto: crate::projeto::Projeto::default(),
            arquivo_do_modelo: None,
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
            nc: crate::nc::TelaNc::default(),
            acoes: crate::acoes::TelaAcoes::default(),
            instrumentos: crate::instrumentos::TelaInstrumentos::default(),
            pfmea: crate::pfmea::TelaPfmea::default(),
            producao: crate::producao::TelaProducao::default(),
            remessas: crate::remessas::TelaRemessas::default(),
            rastreio: crate::rastreio::TelaRastreio::default(),
            auditorias: crate::auditorias::TelaAuditorias::default(),
            qualificacoes: crate::qualificacoes::TelaQualificacoes::default(),
            controles: crate::controles::TelaControles::default(),
            importar: crate::importar::TelaImportar::default(),
            aprovadores: crate::aprovadores::TelaAprovadores::default(),
            analise: crate::analise::TelaAnalise::default(),
            completo: Default::default(),
            autor_levado: String::new(),
            copias: crate::copias::TelaCopias::default(),
            teclado: crate::teclado::Teclado::default(),
            creditos: utsim_ui_tema::creditos::Creditos::novo(crate::TITULO, CREDITOS),
            revisoes: crate::revisoes::TelaRevisoes::default(),
            painel: crate::painel::EstadoPainel::default(),
            painel_feito: Default::default(),
            nc_ligar: None,
            aberta_antes: None,
        }
    }

    /// Ao abrir o CEP ou a Produção (ou ao ligar a opção neles), traz o que o gêmeo gravou
    /// de novo, se a unidade pede.
    fn trazer_do_gemeo(&mut self) {
        let agora = self.sessao.unidade.as_ref().map(|u| {
            let ligado = crate::medicoes_gemeo::ligado(&self.sessao);
            (self.tela, u.raiz().to_path_buf(), ligado)
        });
        if agora == self.aberta_antes {
            return;
        }
        let do_gemeo = matches!(agora, Some((Tela::Cep | Tela::Producao, _, _)));
        self.aberta_antes = agora;
        if do_gemeo {
            self.cep.trazer_ao_abrir(&mut self.sessao);
            self.producao.ao_abrir(&self.sessao);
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
        // Fechar e Ctrl+S no meio de um campo do 8D contam com o que já foi escrito.
        if ui.input(|i| {
            i.viewport().close_requested() || (i.modifiers.command && i.key_pressed(egui::Key::S))
        }) {
            self.oito_d.gravar_pendente(&mut self.sessao);
        }
        // A barra do documento, no canto de cima à esquerda: salvamento automático, Salvar e
        // Salvar como. Na tela Modelo o Ctrl+S fica com o editor do modelo.
        egui::Panel::top("documento").show(ui, |ui| {
            ui.add_space(2.0);
            self.documento.barra(ui, &mut self.sessao);
            ui.add_space(2.0);
        });
        self.documento
            .atalhos(ui.ctx(), &mut self.sessao, self.tela != Tela::Modelo);
        self.levar_autor();
        crate::teclado::atalhos(self, &ui.ctx().clone());
        self.telas(ui);
        crate::teclado::janela(self, &ui.ctx().clone());
        crate::completo::janela(self, &ui.ctx().clone());
        // O app não traz de fora nada além das fontes e das bibliotecas: os dados de exemplo,
        // os textos e os ícones são dele.
        self.creditos.janela(ui.ctx(), &[]);
        // Fechar, abrir ou começar com trabalho não salvo: pergunta antes.
        self.documento
            .quadro(ui.ctx(), &mut self.sessao, crate::TITULO);
        if self.documento.trocou() {
            self.inicial = TelaInicial::default();
            self.inicial.sem_pasta = true;
            self.oito_d.fechar();
            self.nc_ligar = None;
            self.projeto.largar();
            self.projeto.sugerir(self.sessao.unidade.as_ref());
            self.tela = self.tela_de_trabalho();
        }
    }

    /// Quem troca o nome no Início passa a gravar com o nome novo: a unidade aberta guarda o
    /// autor de quando foi aberta, então abre de novo. Com trabalho não salvo, espera o Salvar.
    fn levar_autor(&mut self) {
        let autor = self.sessao.config.autor.trim().to_string();
        let Some(u) = self.sessao.unidade.as_ref() else {
            return;
        };
        if autor.is_empty()
            || autor == u.autor()
            || autor == self.autor_levado
            || self.sessao.nao_salvo()
        {
            return;
        }
        self.autor_levado = autor.clone();
        if u.eh_rascunho() {
            self.sessao.rascunho();
        } else {
            let raiz = u.raiz().to_path_buf();
            let aviso = self.sessao.mensagem.clone();
            if self.sessao.abrir(&raiz, &autor) {
                self.sessao.avisar(aviso);
            }
        }
    }

    /// A tela para seguir o trabalho depois de abrir ou continuar uma unidade.
    fn tela_de_trabalho(&self) -> Tela {
        if self.sessao.tem_modelo() {
            Tela::Modelo
        } else {
            Tela::Ferramentas
        }
    }

    /// O projeto acompanha o modelo aberto na tela Modelo, e as telas de análise
    /// acompanham o projeto.
    fn acompanhar_projeto(&mut self) {
        let arquivo = self.modelo.arquivo().map(|p| p.to_path_buf());
        if arquivo != self.arquivo_do_modelo {
            if let Some(a) = &arquivo {
                let caminho = match self.sessao.unidade.as_ref() {
                    Some(u) => utsim_posto_ui::util::caminho_na_unidade(u, a),
                    None => a.display().to_string(),
                };
                self.projeto.usar(caminho);
            }
            self.arquivo_do_modelo = arquivo;
        }
        if let Some(g) = self.projeto.mudou_gravacao() {
            // As Ferramentas puxam da mesma gravação.
            self.ferramentas.gravacao = g.clone();
            self.cep.gravacao = g;
            self.cep.tags.clear();
        }
        if let Some(m) = self.projeto.mudou(self.sessao.unidade.as_ref()) {
            self.simulacao.modelo = m.clone();
            self.custos.modelo = m.clone();
            self.planos.modelo = m.clone();
            self.cep.modelo = m;
            self.cep.caracteristicas = self.projeto.caracteristicas.clone();
            if self.cep.caracteristica_modelo.is_empty()
                && let [c] = self.cep.caracteristicas.as_slice()
            {
                self.cep.caracteristica_modelo = c.nome.clone();
            }
        }
    }

    /// Abre o modelo do projeto na tela Modelo (ou só muda de tela, se já está aberto).
    fn abrir_projeto_no_modelo(&mut self) {
        let Some(u) = self.sessao.unidade.as_ref() else {
            return;
        };
        let caminho = u.caminho_modelo(self.projeto.modelo.trim());
        if self.modelo.arquivo() != Some(caminho.as_path()) {
            let autor = self.sessao.config.autor.clone();
            if let Err(e) = self.modelo.abrir(&caminho, &autor) {
                self.sessao.falhar(e);
                return;
            }
            self.arquivo_do_modelo = Some(caminho);
        }
        self.tela = Tela::Modelo;
    }

    /// O que a tela de não conformidades pediu: abrir o 8D novo da NC (ligado a ela quando
    /// for gravado) ou o 8D que ela já tem.
    pub fn atender_nc(&mut self, p: crate::nc::Pedido) {
        match p {
            crate::nc::Pedido::NovoOitoD { nc, d } => {
                self.nc_ligar = Some((nc, d.id.clone()));
                self.oito_d.abrir_rascunho(*d);
                self.tela = Tela::OitoD;
            }
            crate::nc::Pedido::AbrirOitoD(id) => {
                if let Some(d) = crate::oito_d::TelaOitoD::lista(&self.sessao)
                    .into_iter()
                    .find(|d| d.id == id)
                {
                    self.oito_d.abrir(d);
                    self.tela = Tela::OitoD;
                }
            }
        }
    }

    /// Abre a NC no formulário da tela Não conformidades, para editar.
    pub fn editar_nc(&mut self, id: &str) {
        if let Some(n) = crate::nc::lista(&self.sessao)
            .into_iter()
            .find(|n| n.id == id)
        {
            self.nc.nova = n;
            self.tela = Tela::Nc;
        }
    }

    /// Liga a NC ao 8D que ela abriu, assim que o 8D é gravado.
    fn ligar_nc(&mut self) {
        let Some((nc, d)) = self.nc_ligar.clone() else {
            return;
        };
        let Some(u) = self.sessao.unidade.as_ref() else {
            self.nc_ligar = None;
            return;
        };
        let gravado: Option<utsim_qualidade_core::oito_d::OitoD> =
            u.estado().um(utsim_qualidade_core::oito_d::COLECAO, &d);
        if gravado.is_none() {
            return;
        }
        self.nc_ligar = None;
        let n: Option<crate::nc::NaoConformidade> = u.estado().um(crate::nc::COLECAO, &nc);
        if let Some(mut n) = n
            && n.oito_d.as_deref() != Some(d.as_str())
        {
            n.oito_d = Some(d);
            crate::nc::TelaNc::regravar(&mut self.sessao, &n, tx("app-nc_ligada_ao_8d"));
        }
    }

    fn telas(&mut self, ui: &mut egui::Ui) {
        self.sessao.atualizar_se_preciso(ui.ctx());
        // O app sempre tem uma unidade (a em branco, sem pasta, desde a abertura). Se ela
        // faltar, as telas que gravam nela voltam ao Início, que oferece abrir ou criar uma;
        // o Modelo segue com o arquivo aberto.
        if self.sessao.unidade.is_none()
            && self.tela != Tela::Inicial
            && !(self.tela == Tela::Modelo && self.modelo.aberto())
        {
            self.tela = Tela::Inicial;
        }
        self.acompanhar_projeto();
        self.ligar_nc();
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
        if self.tela != Tela::OitoD {
            self.oito_d.gravar_pendente(&mut self.sessao);
        }
        // A faixa do projeto, no alto das telas que rodam o modelo.
        if matches!(
            self.tela,
            Tela::Simulacao | Tela::Custos | Tela::Cep | Tela::Planos | Tela::Nc
        ) {
            let pedido = egui::Panel::top("projeto")
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    let p = if self.tela != Tela::Simulacao
                        && self.projeto.fechada(self.sessao.unidade.as_ref())
                    {
                        self.projeto.faixa_fechada(ui);
                        None
                    } else {
                        self.projeto.faixa(ui, &self.sessao)
                    };
                    ui.add_space(2.0);
                    p
                })
                .inner;
            if pedido == Some(crate::projeto::Pedido::AbrirNoModelo) {
                self.abrir_projeto_no_modelo();
            }
        }
        // Na tela Modelo, o que a unidade tem do nó escolhido, numa faixa sob o editor.
        let mut ir_no = None;
        if self.tela == Tela::Modelo
            && self.sessao.unidade.is_some()
            && self.modelo.aberto()
            && !self.modelo.selecionado.is_empty()
        {
            let mut n = crate::no::do_no(&self.sessao, &self.modelo, &self.modelo.selecionado);
            let hoje = utsim_posto_ui::util::hoje();
            let (de, ate) = crate::nc::limites_do_periodo(
                self.painel.periodo,
                &hoje,
                &self.painel.de,
                &self.painel.ate,
            );
            n.periodo = crate::nc::texto_periodo(&de, &ate);
            crate::no::com_capacidade(
                &mut n,
                &self.sessao,
                &de,
                &ate,
                &crate::painel::simulados(self),
            );
            ir_no = egui::Panel::bottom("no_na_unidade")
                .resizable(false)
                .show(ui, |ui| crate::no::mostrar(ui, &n))
                .inner;
        }
        self.trazer_do_gemeo();
        let mut pedido_nc = None;
        let mut ir_acao = None;
        let mut ir_auditoria = None;
        let mut ir_instrumento = None;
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
            if self.tela == Tela::OitoD {
                // O alto do 8D fica parado, e a disciplina aberta rola.
                self.oito_d.ui(ui, &mut self.sessao);
                return;
            }
            egui::ScrollArea::both().show(ui, |ui| match self.tela {
                Tela::Inicial => {}
                Tela::Postos => self.postos.ui(ui, &mut self.sessao),
                Tela::Modelo | Tela::Ferramentas | Tela::OitoD => {}
                Tela::Simulacao => self.simulacao.ui(ui, &mut self.sessao),
                Tela::Custos => self.custos.ui(ui, &mut self.sessao),
                Tela::Planos => self.planos.ui(ui, &mut self.sessao),
                Tela::Cep => self.cep.ui(ui, &mut self.sessao),
                Tela::Nc => pedido_nc = self.nc.ui(ui, &mut self.sessao, &self.projeto),
                Tela::Acoes => ir_acao = self.acoes.ui(ui, &mut self.sessao),
                Tela::Qualificacoes => self.qualificacoes.ui(ui, &mut self.sessao),
                Tela::Controles => self.controles.ui(ui, &mut self.sessao),
                Tela::Importar => self.importar.ui(ui, &mut self.sessao),
                Tela::Aprovadores => self.aprovadores.ui(ui, &mut self.sessao),
                Tela::Analise => crate::analise::ui(self, ui),
                Tela::Copias => self.copias.ui(ui, &mut self.sessao),
                Tela::Instrumentos => {
                    ir_instrumento = self.instrumentos.ui(ui, &mut self.sessao);
                }
                Tela::Pfmea => self.pfmea.ui(ui, &mut self.sessao),
                Tela::Producao => self.producao.ui(ui, &mut self.sessao),
                Tela::Remessas => self.remessas.ui(ui, &mut self.sessao),
                Tela::Lote => ir_acao = self.rastreio.ui(ui, &mut self.sessao),
                Tela::Auditorias => ir_auditoria = self.auditorias.ui(ui, &mut self.sessao),
                Tela::Revisoes => self.revisoes.ui(ui, &mut self.sessao),
            });
        });
        if let Some(p) = pedido_nc {
            self.atender_nc(p);
        }
        match ir_acao {
            Some(crate::acoes::Ir::OitoD(id)) => {
                self.atender_nc(crate::nc::Pedido::AbrirOitoD(id));
            }
            Some(crate::acoes::Ir::Nc(id)) => self.editar_nc(&id),
            Some(crate::acoes::Ir::Auditoria(id)) => {
                self.auditorias.aberta = crate::auditorias::da_unidade(&self.sessao)
                    .into_iter()
                    .find(|a| a.id == id);
                self.tela = Tela::Auditorias;
            }
            None => {}
        }
        if let Some(crate::auditorias::Ir::Nc(id)) = ir_auditoria {
            self.editar_nc(&id);
        }
        // Um cartão de reação do CEP registrou a NC do sinal: abre-a para completar.
        if let Some(id) = self.cep.pedido_nc.take() {
            self.editar_nc(&id);
        }
        if let Some(crate::instrumentos::Ir::Estudo { estudo, aplicacao }) = ir_instrumento {
            self.ferramentas.sincronizar(&self.sessao);
            self.ferramentas.abrir_estudo(&mut self.sessao, &estudo);
            self.ferramentas.escolher_aplicacao(&aplicacao);
            self.tela = Tela::Ferramentas;
        }
        // Medições lançadas pelo plano de controle: a fase II e os cartões vão para o CEP.
        if let Some(r) = self.planos.coleta.novo.take() {
            self.cep.mostrar_coleta(r);
        }
        if let Some(r) = self.importar.para_o_cep.take() {
            self.cep.mostrar_coleta(r);
            self.tela = Tela::Cep;
        }
        if let Some(r) = self.controles.coleta.novo.take() {
            self.cep.mostrar_coleta(r);
        }
        if std::mem::take(&mut self.planos.coleta.ver_no_cep)
            | std::mem::take(&mut self.controles.coleta.ver_no_cep)
        {
            self.tela = Tela::Cep;
        }
        // Um sinal do CEP abriu um 8D: vai para a tela 8D, que o grava.
        if let Some(d) = self.cep.pedido_oito_d.take() {
            self.oito_d.abrir_rascunho(d);
            self.tela = Tela::OitoD;
        }
        if let Some(t) = crate::comum::tela_pedida(ui.ctx()) {
            self.tela = t;
        }
        match ir_no {
            Some(crate::no::Ir::Tela(t)) => self.tela = t,
            Some(crate::no::Ir::OitoD(id)) => self.atender_nc(crate::nc::Pedido::AbrirOitoD(id)),
            None => {}
        }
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
                titulo: Some(tx("app-grupo_projeto")),
                itens: vec![
                    Item::novo(Tela::Modelo, tx("app-modelo"))
                        .bloqueado_se(sem && !self.modelo.aberto(), motivo),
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
                    it(Tela::Analise, tx("app-analise_critica")),
                ],
            },
            Grupo {
                titulo: Some(tx("app-acoes_e_registros")),
                itens: vec![
                    it(Tela::Acoes, tx("app-acoes_em_aberto")),
                    it(Tela::Controles, tx("app-controles")),
                    it(Tela::Nc, tx("app-nao_conformidades")),
                    it(Tela::Producao, tx("app-producao")),
                    it(Tela::Remessas, tx("app-remessas")),
                    it(Tela::Lote, tx("app-rastrear_lote")),
                    it(Tela::Planos, tx("app-planos")),
                    it(Tela::Auditorias, tx("app-auditorias")),
                    it(Tela::Pfmea, tx("app-pfmea")),
                    it(Tela::OitoD, tx("app-8d")),
                    it(Tela::Revisoes, tx("app-revisoes")),
                ],
            },
            Grupo {
                titulo: Some(tx("app-grupo_unidade")),
                itens: vec![
                    it(Tela::Postos, tx("app-postos")),
                    it(Tela::Instrumentos, tx("app-instrumentos")),
                    it(Tela::Qualificacoes, tx("app-qualificacoes")),
                    it(Tela::Importar, tx("app-importar")),
                    it(Tela::Aprovadores, tx("app-aprovadores")),
                    it(Tela::Copias, tx("app-copias")),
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
        .mostrar_com_pe(ui, &mut self.tela, |ui| {
            // Lado a lado se couberem, senão um embaixo do outro: a barra não corta nenhum.
            ui.horizontal_wrapped(|ui| {
                crate::completo::botao(ui, &mut self.completo.aberta, !sem);
                self.creditos.botao(ui);
            });
            ui.add_space(4.0);
            self.sessao.seletor_de_idioma(ui);
        });
    }

    /// A abertura: abrir ou criar a unidade, os recentes e onde fica salvo.
    fn abertura(&mut self, ui: &mut egui::Ui) {
        use utsim_ui_tema::abertura::{Acao, Simbolo};
        let extras = [Acao::nova(
            "avulso",
            Simbolo::Planilha,
            tx("app-estudo_avulso"),
            tx("app-estudo_avulso_dica"),
        )];
        // O painel da qualidade, abaixo das ações, com a unidade aberta.
        let (cartoes, periodo) = if self.sessao.unidade.is_some() {
            let hoje = utsim_posto_ui::util::hoje();
            let e = &self.painel;
            let mut p = self
                .painel_feito
                .valor(
                    &self.sessao,
                    (e.periodo, e.de.clone(), e.ate.clone(), hoje.clone()),
                    |s| crate::painel::comparativo(s, e, &hoje),
                )
                .clone();
            p.simulado = crate::painel::simulados(self);
            (crate::painel::indicadores(self), p)
        } else {
            Default::default()
        };
        let postos = self
            .sessao
            .unidade
            .as_ref()
            .map(|u| u.postos())
            .unwrap_or_default();
        let problemas = crate::arquivos::problemas(&self.sessao);
        let passos = crate::comeco::passos(&self.sessao);
        let no_comeco = crate::comeco::no_comeco(&self.sessao, &passos);
        // Sem nada gravado, o painel seria só zeros.
        let sem_nada = no_comeco && passos.iter().all(|p| !p.feito);
        let mut ir = None;
        let estado = &mut self.painel;
        let saida = self
            .inicial
            .ui_com(ui, &mut self.sessao, &marca(), &extras, |ui| {
                crate::arquivos::quadro(ui, &problemas, tx("arquivos-explicacao"));
                if no_comeco {
                    crate::comeco::mostrar(ui, &passos);
                }
                if !cartoes.is_empty() && !sem_nada {
                    ir = crate::painel::mostrar(ui, &cartoes, &periodo, estado, &postos);
                }
            });
        match ir {
            Some(crate::painel::Acao::Ir(t)) => self.tela = t,
            Some(crate::painel::Acao::Exportar) => {
                crate::painel::exportar(self);
            }
            Some(crate::painel::Acao::Completo) => self.completo.aberta = true,
            None => {}
        }
        match saida {
            Some(Saida::Aberta | Saida::Continuar) => {
                self.projeto.sugerir(self.sessao.unidade.as_ref());
                self.tela = self.tela_de_trabalho();
            }
            Some(Saida::Acao("avulso")) => {
                self.projeto.largar();
                self.tela = Tela::Ferramentas;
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
