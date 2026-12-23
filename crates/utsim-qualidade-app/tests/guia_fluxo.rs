//! O guia "Da não conformidade ao relatório" (`docs/guias/fluxo-principal`), seguido do
//! começo ao fim por uma pessoa simulada, com cliques e teclado: cada passo do guia está
//! aqui, na mesma ordem e com os mesmos valores, e cada "você deve ver" é conferido.
//! Com `UTSIM_GUIA=<pasta>` as capturas do guia vão para lá.

mod guia;

use eframe::egui::{Rect, pos2, vec2};
use guia::Pessoa;
use utsim_idiomas::{Idioma, definir_nesta_thread};
use utsim_qualidade_app::App;

/// Uma faixa da tela, para a captura.
fn faixa(x0: f32, y0: f32, x1: f32, y1: f32) -> Option<Rect> {
    Some(Rect::from_min_max(pos2(x0, y0), pos2(x1, y1)))
}

/// A data de daqui a `n` dias.
fn daqui(n: i64) -> String {
    use utsim_posto_ui::util;
    let hoje = util::hoje();
    let dia = (0..)
        .find(|d| util::data_de_dias(20_000 + d) == hoje)
        .unwrap();
    util::data_de_dias(20_000 + dia + n)
}

#[test]
fn da_nao_conformidade_ao_relatorio() {
    definir_nesta_thread(Some(Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let app = App::new(Some(dir.path().join("cfg.json")));
    let fotos = std::env::var_os("UTSIM_GUIA").map(std::path::PathBuf::from);
    // A pasta que aparece nas capturas; sem ela, uma temporária.
    let pasta = std::env::var_os("UTSIM_GUIA_PASTA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| dir.path().to_path_buf());
    let mut p = Pessoa::nova(app, fotos);

    // 1. Criar a unidade.
    p.clicar("Trocar");
    p.escrever("seu nome", "Ana Souza");
    p.clicar("Pronto");
    assert!(p.le("autor: Ana Souza"));
    let m = [
        ("1", p.achar("Trocar", 0).onde),
        ("2", p.achar("Salvar como…", 0).onde),
    ];
    p.foto("0_inicio", faixa(0.0, 0.0, 950.0, 768.0), &m);
    p.clicar("Salvar como…");
    p.escrever_perto("Nome da unidade", vec2(40.0, 25.0), "Fábrica Modelo");
    let campo = "pasta: escreva ou clique em Procurar…";
    p.escrever(campo, &pasta.display().to_string());
    let (nome, onde, salvar) = (
        p.texto("Nome da unidade"),
        p.achar("Procurar…", 0).onde,
        p.achar("Salvar", 1).onde,
    );
    let nome = Rect::from_min_size(nome.left_top() + vec2(0.0, 18.0), vec2(558.0, 20.0));
    p.foto(
        "1_salvar_como",
        faixa(380.0, 280.0, 990.0, 490.0),
        &[("1", nome), ("2", onde), ("3", salvar)],
    );
    p.clicar_n("Salvar", 1);
    assert!(p.le("Unidade salva em"));
    assert!(p.le("autor: Ana Souza"));

    // 2. Cadastrar o posto.
    p.clicar("Ir para Postos");
    p.clicar("Novo posto");
    p.escrever_perto("Nome", vec2(200.0, 8.0), "Torno CNC");
    let (novo, gravar) = (p.achar("Novo posto", 0).onde, p.achar("Gravar", 0).onde);
    let nome = p.texto("Nome");
    let nome = Rect::from_min_size(nome.left_top() + vec2(164.0, 0.0), vec2(282.0, 17.0));
    p.foto(
        "2_posto",
        faixa(228.0, 30.0, 1366.0, 370.0),
        &[("1", novo), ("2", nome), ("3", gravar)],
    );
    p.clicar("Gravar");
    assert!(p.le("1 posto na unidade"));

    // 3. Registrar a não conformidade.
    p.menu("Não conformidades");
    p.escolher("(nenhum)", 0, "Torno CNC");
    p.escrever("Defeito", "Diâmetro acima do limite");
    p.escrever("Quantidade", "12");
    p.escrever("Responsável", "Bruno Lima");
    p.escolher_dia(1, &daqui(3));
    p.escrever("Lote ou OP", "L-101");
    let m = [
        ("1", p.achar("Torno CNC", 0).onde),
        ("2", p.achar("Defeito", 0).onde),
        ("3", p.achar("Quantidade", 0).onde),
        ("4", p.achar("Responsável", 0).onde),
        ("5", p.achar("Escolher no calendário", 1).onde),
        ("6", p.achar("Lote ou OP", 0).onde),
        ("7", p.achar("Registrar", 0).onde),
    ];
    p.foto("3_nc", faixa(228.0, 56.0, 830.0, 440.0), &m);
    p.clicar("Registrar");
    assert!(p.le("Não conformidade registrada."));
    let abrir = p.achar("Abrir 8D", 0).onde;
    p.foto(
        "4_registro",
        faixa(228.0, 56.0, 1240.0, 300.0),
        &[("1", abrir)],
    );

    // 4. Tratar no 8D.
    p.clicar("Abrir 8D");
    p.escrever("Líder", "Carla Dias");
    p.escrever("nome do membro", "Bruno Lima");
    p.clicar("Incluir na equipe");
    let m = [
        ("1", p.achar("Líder", 0).onde.with_max_x(620.0)),
        ("2", p.achar("Incluir na equipe", 0).onde),
        ("3", p.achar("D4 Causa raiz [aberta]", 0).onde),
    ];
    p.foto("5_equipe", faixa(228.0, 30.0, 1366.0, 390.0), &m);
    p.clicar("D4 Causa raiz [aberta]");
    p.clicar("Incluir causa");
    p.escolher("Mão de obra", 0, "Método");
    p.escrever(
        "o que causou o problema",
        "Inserto gasto, sem troca prevista",
    );
    p.clicar("confirmada por dado");
    let causa = p.achar("o que causou o problema", 0).onde;
    let m = [
        ("1", p.achar("Incluir causa", 0).onde),
        ("2", causa),
        ("3", p.achar("confirmada por dado", 0).onde),
        ("4", p.achar("D5 Ações corretivas ▶", 0).onde),
    ];
    p.foto("6_causa", faixa(228.0, 128.0, 1366.0, 430.0), &m);
    p.clicar("D5 Ações corretivas ▶");
    p.clicar("Incluir ação corretiva");
    p.escrever("ação", "Trocar o inserto a cada 200 peças");
    p.escrever("responsável", "Elisa Rocha");
    p.escolher_dia(0, &daqui(7));
    let m = [
        ("1", p.achar("Incluir ação corretiva", 0).onde),
        ("2", p.achar("Escolher no calendário", 0).onde),
    ];
    p.foto("7_acao", faixa(228.0, 30.0, 1366.0, 370.0), &m);
    // Ninguém clicou em Gravar.
    assert!(p.le("Tudo gravado"));
    assert!(p.le("Disciplina seguinte: D6"));

    // 5. Acompanhar as ações.
    p.menu("Ações em aberto");
    let m = [
        ("1", p.na_linha("Segregar o lote", "Feita")),
        ("2", p.na_linha("Decidir a disposição", "Abrir")),
    ];
    p.foto("8_acoes", faixa(228.0, 30.0, 1366.0, 270.0), &m);
    p.clicar_na_linha("Segregar o lote", "Feita");
    assert!(p.le("Ação marcada como feita."));
    p.clicar_na_linha("Decidir a disposição", "Abrir");
    p.escolher("Pendente", 0, "Refugo");
    p.escrever("Custo", "180");
    p.clicar("Gravar");
    p.menu("Ações em aberto");
    p.clicar("Encerrar NC");
    assert!(!p.le("Disposição: "));
    p.clicar_na_linha("Trocar o inserto", "Feita");
    assert!(!p.le("Trocar o inserto"));

    // 6. Encerrar o 8D.
    p.menu("8D");
    p.clicar("D6 Implementação e verificação [aberta]");
    p.clicar("com verificação por dado");
    p.escrever("indicador", "Peças fora por lote");
    p.escrever("antes", "12");
    p.escrever("depois", "0");
    p.clicar("melhora confirmada");
    let m = [
        ("1", p.achar("com verificação por dado", 0).onde),
        ("2", p.achar("melhora confirmada", 0).onde),
    ];
    p.foto("9_verificacao", faixa(228.0, 128.0, 1366.0, 400.0), &m);
    p.clicar("D7 Prevenção ▶");
    p.clicar("FMEA atualizada");
    p.clicar("Plano de controle atualizado");
    p.clicar("D8 Encerramento ▶");
    p.escrever(
        "Lições aprendidas",
        "Todo inserto precisa de troca por contagem de peças.",
    );
    let licoes = p.achar("Lições aprendidas", 0).onde.with_max_x(900.0);
    let m = [("1", licoes), ("2", p.achar("Encerrar o 8D", 0).onde)];
    p.foto("10_encerrar", faixa(228.0, 30.0, 1366.0, 400.0), &m);
    p.clicar("Encerrar o 8D");
    assert!(p.le("8D encerrado e gravado."));

    // 7. A análise crítica do mês.
    p.menu("Análise crítica do mês");
    p.escrever("Participantes", "Ana Souza, Bruno Lima, Carla Dias");
    p.escrever(
        "Decisões",
        "Trocar o inserto por contagem em todos os tornos.",
    );
    let ata = p.achar("Gravar a ata", 0).onde;
    p.foto(
        "11_analise",
        faixa(228.0, 30.0, 1366.0, 590.0),
        &[("1", ata)],
    );
    p.clicar("Gravar a ata");
    assert!(p.le(" gravada."));

    // 8. O relatório completo.
    p.clicar("Relatório completo");
    let gravar = p.achar("Gravar HTML e PDF", 0).onde;
    p.foto(
        "12_relatorio",
        faixa(400.0, 225.0, 966.0, 550.0),
        &[("1", gravar)],
    );
    p.clicar("Gravar HTML e PDF");
    assert!(p.le("Mostrar na pasta"));
    let relatorios = pasta.join("Fábrica Modelo").join("relatorios");
    let mut tipos: Vec<_> = std::fs::read_dir(&relatorios)
        .unwrap()
        .filter_map(|e| Some(e.ok()?.path().extension()?.to_str()?.to_string()))
        .collect();
    tipos.sort();
    assert_eq!(tipos, ["html", "pdf"]);

    // 9. A unidade de exemplo. A escolha da pasta é uma janela do sistema, que o teste não
    // clica: aqui a pasta vem pronta.
    if let Some(d) = std::env::var_os("UTSIM_GUIA_EXEMPLO") {
        let mut app = App::new(Some(dir.path().join("cfg2.json")));
        assert!(app.abrir_unidade(std::path::Path::new(&d)));
        app.tela = utsim_qualidade_app::Tela::Inicial;
        let mut p = Pessoa::nova(app, p.fotos.clone());
        p.trazer("PAINEL DA QUALIDADE");
        p.rolar(700.0, -260.0);
        let alto = p.texto("PAINEL DA QUALIDADE").min.y - 10.0;
        p.foto("13_exemplo", faixa(228.0, alto, 1366.0, alto + 195.0), &[]);
    }
    definir_nesta_thread(None);
}

/// Trocar o nome no Início vale para a unidade que já está salva e aberta: o que se grava
/// depois sai com o nome novo, e o que já estava gravado fica.
#[test]
fn trocar_o_nome_vale_para_a_unidade_aberta() {
    definir_nesta_thread(Some(Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(
        app.sessao
            .criar(&dir.path().join("fabrica"), "Fábrica Modelo", "Bruno Lima")
    );
    app.nc.nova.defeito = "Rebarba".into();
    assert!(app.nc.registrar(&mut app.sessao));
    let mut p = Pessoa::nova(app, None);
    p.clicar("Trocar");
    p.escrever("seu nome", "Ana Souza");
    p.clicar("Pronto");
    let u = p.app.sessao.unidade.as_ref().unwrap();
    assert_eq!(u.autor(), "Ana Souza");
    assert_eq!(utsim_qualidade_app::nc::lista(&p.app.sessao).len(), 1);
    definir_nesta_thread(None);
}
