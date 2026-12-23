//! UTSim Qualidade (stage QS8 of `docs/plano_qualidade_e_seguranca.md`): postos de
//! trabalho da unidade e qualidade simulada de um modelo. Janela nativa (eframe/egui).

pub mod acoes;
pub mod analise;
pub mod app;
pub mod aprovadores;
pub mod arquivos;
pub mod auditorias;
pub mod cep;
pub mod cep_quadro;
pub mod coleta;
pub mod comeco;
pub mod completo;
pub mod comum;
pub mod controles;
pub mod copias;
pub mod custos;
pub mod datas;
pub mod eficacia;
pub mod gemeo;
pub mod importar;
pub mod instrumentos;
pub mod medicoes_gemeo;
pub mod modelo;
pub mod nc;
pub mod no;
pub mod oito_d;
pub mod painel;
pub mod pfmea;
pub mod planos;
pub mod producao;
pub mod projeto;
pub mod qualificacoes;
pub mod rastreio;
pub mod remessas;
pub mod retrato;
pub mod revisoes;
pub mod simulacao;
pub mod teclado;
pub mod texto;

pub use app::{App, Tela};

pub const TITULO: &str = "UTSim Qualidade";
/// A cor do app (capa dos relatórios e launcher).
pub const COR: &str = "#3A6EE0";
/// O ícone do app (o mesmo do lançador), na janela, na abertura e na capa dos relatórios.
pub const ICONE: &[u8] = include_bytes!("../../../assets/icone/familia/qualidade_256.png");

/// A identidade do app nos relatórios dos estudos.
pub fn identidade() -> utsim_estudo::relatorio::Identidade {
    utsim_estudo::relatorio::Identidade {
        app: TITULO.into(),
        cor: COR.into(),
        icone_png: ICONE.to_vec(),
    }
}
