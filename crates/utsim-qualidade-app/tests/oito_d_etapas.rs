//! O 8D por etapas, com salvamento automático, e o calendário, com cliques e teclado.

mod guia;

use guia::Pessoa;
use utsim_idiomas::{Idioma, definir_nesta_thread};
use utsim_qualidade_app::oito_d::TelaOitoD;
use utsim_qualidade_app::{App, Tela};
use utsim_qualidade_core::oito_d::OitoD;

fn com_8d(dir: &std::path::Path) -> Pessoa {
    definir_nesta_thread(Some(Idioma::PtBr));
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("fabrica"), "Fábrica", "Ana"));
    app.tela = Tela::OitoD;
    app.oito_d.novo("");
    app.oito_d.atual.as_mut().unwrap().titulo = "Rebarba na tampa".into();
    let mut p = Pessoa::nova(app, std::env::var_os("UTSIM_CAPTURAS").map(Into::into));
    p.olhar();
    p
}

fn gravado(p: &Pessoa) -> OitoD {
    TelaOitoD::lista(&p.app.sessao).remove(0)
}

#[test]
fn o_8d_se_grava_sozinho_uma_etapa_por_vez() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = com_8d(dir.path());
    assert_eq!(gravado(&p).titulo, "Rebarba na tampa");
    assert!(p.le("Tudo gravado"));

    // Escrevendo, espera uma pausa: uma letra não vira uma gravação.
    let antes = p.app.sessao.unidade.as_ref().unwrap().total_operacoes();
    p.digitar("Líder", "Carla");
    p.digitar_mais(" Dias");
    assert!(p.le("Mudanças não gravadas"));
    assert_eq!(gravado(&p).lider, "");
    for _ in 0..5 {
        p.olhar();
    }
    assert_eq!(gravado(&p).lider, "Carla Dias");
    let u = p.app.sessao.unidade.as_ref().unwrap();
    assert_eq!(u.total_operacoes(), antes + 1);

    // Só a etapa escolhida aparece, e o Gravar continua à vista.
    p.clicar("D3 Contenção [aberta]");
    assert!(p.le("O que protege o cliente"));
    assert!(!p.le("Quem resolve"));
    assert!(p.le("Gravar"));

    // Sair da tela no meio de um campo não perde o que foi escrito.
    p.clicar("Incluir tarefa de contenção");
    p.digitar("ação", "Separar o lote");
    p.app.tela = Tela::Acoes;
    p.olhar();
    assert_eq!(gravado(&p).contencao[0].acao, "Separar o lote");
    definir_nesta_thread(None);
}

#[test]
fn o_8d_encerrado_so_muda_a_pedido() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = com_8d(dir.path());
    let mut d = gravado(&p);
    d.encerrado_em = "2026-12-01".into();
    p.app.oito_d.abrir(d);
    assert!(p.app.oito_d.gravar(&mut p.app.sessao));
    p.app.oito_d.etapa = 0;
    p.olhar();
    assert!(!p.achar("Líder", 0).ativo);
    p.clicar("Editar o 8D encerrado");
    p.escrever("Líder", "Carla");
    let g = gravado(&p);
    assert_eq!(
        (g.lider.as_str(), g.encerrado_em.as_str()),
        ("Carla", "2026-12-01")
    );
    definir_nesta_thread(None);
}

#[test]
fn a_data_se_escolhe_no_calendario_ou_se_escreve() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = com_8d(dir.path());
    p.clicar("D3 Contenção [aberta]");
    p.clicar("Incluir tarefa de contenção");
    p.escrever("prazo", "05/03/2027");
    assert_eq!(gravado(&p).contencao[0].prazo, "2027-03-05");
    // O calendário abre no mês da data.
    p.escolher_dia(0, "2027-04-30");
    assert_eq!(gravado(&p).contencao[0].prazo, "2027-04-30");
    assert_eq!(p.achar("prazo", 0).valor, "30/04/2027");
    p.clicar("Escolher no calendário");
    p.foto("16_calendario", None, &[]);
    p.clicar("Limpar");
    assert_eq!(gravado(&p).contencao[0].prazo, "");
    // Escrita errada fica como está, para corrigir.
    p.escrever("prazo", "31/02/2027");
    assert_eq!(p.achar("prazo", 0).valor, "31/02/2027");
    definir_nesta_thread(None);
}
