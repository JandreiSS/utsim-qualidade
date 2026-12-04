//! A PFMEA ligada ao plano de controle: S, O e D dão a AP (tabela da família) e o NPR; cada
//! modo aponta as linhas do plano que o detectam, e a cobertura mostra a linha do plano sem
//! modo e o modo grave sem controle. Com `UTSIM_CAPTURAS=<pasta>` a tela vai para
//! `qualidade_pfmea.png`.

use eframe::egui::{self, Context, vec2};
use utsim_ferramentas::ap::Ap;
use utsim_posto::Posto;
use utsim_qualidade_app::pfmea::{self, Lacuna, LinhaFmea, lacunas};
use utsim_qualidade_app::{App, Tela, painel};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_ui_tema::captura::Captura;

fn modo(m: &str, s: u8, o: u8, d: u8) -> LinhaFmea {
    LinhaFmea {
        modo: m.into(),
        s,
        o,
        d,
        ..LinhaFmea::default()
    }
}

#[test]
fn ap_npr_e_lacunas() {
    let a = modo("Diâmetro acima", 9, 4, 7);
    assert_eq!(a.ap(), Some(Ap::High));
    assert_eq!(a.npr(), Some(252));
    assert!(a.pede_controle());
    let b = modo("Rebarba", 2, 2, 2);
    assert_eq!(b.ap(), Some(Ap::Low));
    assert!(!b.pede_controle());
    let c = modo("Risco", 5, 0, 3);
    assert_eq!((c.ap(), c.npr()), (None, None));

    let plano = vec![
        LinhaControle {
            id: "l1".into(),
            caracteristica: "diametro".into(),
            ..LinhaControle::default()
        },
        LinhaControle {
            id: "l2".into(),
            caracteristica: "rugosidade".into(),
            ..LinhaControle::default()
        },
    ];
    // O modo grave aponta uma linha que não existe mais: não conta.
    let mut grave = a.clone();
    grave.controles = vec!["apagada".into()];
    let mut coberto = b.clone();
    coberto.controles = vec!["l1".into()];
    let v = lacunas(&[grave.clone(), coberto], &plano);
    assert_eq!(v.len(), 2);
    assert!(matches!(&v[0], Lacuna::PlanoSemModo(l) if l.id == "l2"));
    assert!(matches!(&v[1], Lacuna::ModoSemControle(f) if f.modo == "Diâmetro acima"));
    grave.controles = vec!["l2".into()];
    assert!(
        lacunas(&[grave, b.clone()], &plano)
            .iter()
            .all(|x| matches!(x, Lacuna::PlanoSemModo(l) if l.id == "l1"))
    );

    // Ordem: AP alta e maior NPR primeiro.
    let mut v = vec![b, c, a];
    pfmea::ordenar(&mut v);
    let m: Vec<&str> = v.iter().map(|f| f.modo.as_str()).collect();
    assert_eq!(m, ["Diâmetro acima", "Rebarba", "Risco"]);
}

/// A unidade com o torno, duas linhas no plano de controle e dois modos de falha.
fn com_pfmea(dir: &std::path::Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("unidade"), "Fábrica", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    let posto = u
        .gravar_posto(&Posto {
            nome: "Torno CNC".into(),
            ..Posto::default()
        })
        .unwrap();
    let mut ids = Vec::new();
    for (c, carta, metodo) in [
        ("diametro", "xbarr", "Micrômetro 25 mm"),
        ("rugosidade", "imr", "Rugosímetro"),
    ] {
        let l = LinhaControle {
            posto: posto.clone(),
            caracteristica: c.into(),
            carta: carta.into(),
            metodo: metodo.into(),
            ..LinhaControle::default()
        };
        ids.push(u.gravar(CONTROLE, "", &l).unwrap());
    }
    app.sessao.mudou();
    for f in [
        LinhaFmea {
            posto: posto.clone(),
            etapa: "Tornear o diâmetro".into(),
            caracteristica: "diametro".into(),
            modo: "Diâmetro acima do LSE".into(),
            efeito: "Folga na montagem do rolamento".into(),
            s: 8,
            causa: "Desgaste da ferramenta".into(),
            o: 5,
            prevencao: "Troca da pastilha a cada 400 peças".into(),
            deteccao: "Carta X-barra e R".into(),
            d: 4,
            controles: vec![ids[0].clone()],
            acao: "Compensação automática do desgaste".into(),
            responsavel: "Carla".into(),
            prazo: "2026-12-20".into(),
            ..LinhaFmea::default()
        },
        LinhaFmea {
            posto: posto.clone(),
            etapa: "Fixar a peça".into(),
            modo: "Peça solta na placa".into(),
            efeito: "Peça arremessada: risco ao operador".into(),
            s: 10,
            causa: "Pressão da placa baixa".into(),
            o: 4,
            deteccao: "Pressostato".into(),
            d: 3,
            ..LinhaFmea::default()
        },
    ] {
        app.pfmea.nova = f;
        assert!(app.pfmea.gravar(&mut app.sessao));
    }
    app.tela = Tela::Pfmea;
    app
}

fn texto(app: &mut App, ctx: &egui::Context) -> String {
    let mut saida = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
    saida.textures_delta.clear();
    let mut t = String::new();
    for c in &saida.shapes {
        if let egui::epaint::Shape::Text(x) = &c.shape {
            t.push_str(x.galley.text());
            t.push('\n');
        }
    }
    t
}

#[test]
fn a_tela_liga_a_pfmea_ao_plano() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = com_pfmea(dir.path());

    // Sem o modo de falha, não grava.
    app.pfmea.nova = LinhaFmea::default();
    assert!(!app.pfmea.gravar(&mut app.sessao));

    let v = pfmea::da_unidade(&app.sessao);
    assert_eq!(v.len(), 2);
    // S 10 com O 4 e D 3 dá AP alta e vem primeiro; S 8, O 5 e D 4 dá média.
    assert_eq!(v[0].modo, "Peça solta na placa");
    assert_eq!(v[0].ap(), Some(Ap::High));
    assert_eq!(v[1].ap(), Some(Ap::Medium));
    let plano = pfmea::plano(&app.sessao);
    assert_eq!(pfmea::contagem(&v, &plano), (2, 1, 2));

    let t = texto(&mut app, &ctx);
    assert!(t.contains("Cobertura do plano de controle"), "{t}");
    assert!(
        t.contains("Linha do plano sem modo de falha: rugosidade (imr) · Torno CNC"),
        "{t}"
    );
    assert!(
        t.contains("Modo sem controle no plano: Peça solta na placa (S 10)"),
        "{t}"
    );
    assert!(t.contains("diametro (xbarr)"), "{t}");

    // "Novo modo" na linha sem modo: o posto, a característica e o controle já vêm.
    let rug = plano
        .iter()
        .find(|l| l.caracteristica == "rugosidade")
        .unwrap();
    app.pfmea.novo_para(rug);
    assert_eq!(app.pfmea.nova.controles, std::slice::from_ref(&rug.id));
    assert_eq!(app.pfmea.nova.deteccao, "Rugosímetro");
    app.pfmea.nova.modo = "Rugosidade alta".into();
    app.pfmea.nova.s = 5;
    app.pfmea.nova.o = 4;
    app.pfmea.nova.d = 5;
    assert!(app.pfmea.gravar(&mut app.sessao));
    let v = pfmea::da_unidade(&app.sessao);
    assert_eq!(pfmea::contagem(&v, &plano), (3, 1, 1));

    // O formato gravado: os campos vazios ficam de fora.
    let f = v.iter().find(|f| f.modo == "Rugosidade alta").unwrap();
    let j = serde_json::to_string(f).unwrap();
    assert!(j.contains("\"controles\""), "{j}");
    assert!(!j.contains("\"acao\""), "{j}");
    let de_volta: LinhaFmea = serde_json::from_str(&j).unwrap();
    assert_eq!(&de_volta, f);
}

#[test]
fn pfmea_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_pfmea(dir.path());
    let mut cap = Captura::new(Context::default(), vec2(1600.0, 900.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_pfmea.png")).unwrap();
    }
}

/// Um 8D encerrado no posto da PFMEA, com a causa raiz confirmada.
fn oito_d_encerrado(app: &mut App) -> utsim_qualidade_core::oito_d::OitoD {
    use utsim_qualidade_core::oito_d::{COLECAO, Causa, OitoD};
    let posto = pfmea::da_unidade(&app.sessao)[0].posto.clone();
    let mut d = OitoD {
        titulo: "Diâmetro fora no lote 112".into(),
        posto,
        aberto_em: "2026-11-10".into(),
        encerrado_em: "2026-11-28".into(),
        causas: vec![Causa {
            id: "c1".into(),
            categoria: "Máquina".into(),
            texto: "Folga no fuso do eixo X".into(),
            pai: None,
            confirmada: true,
        }],
        ..OitoD::default()
    };
    let u = app.sessao.unidade.as_mut().unwrap();
    d.id = u.gravar(COLECAO, "", &d).unwrap();
    app.sessao.mudou();
    d
}

#[test]
fn o_8d_encerrado_pede_revisar_a_pfmea() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = com_pfmea(dir.path());
    let d = oito_d_encerrado(&mut app);
    let pendentes = pfmea::a_revisar(&pfmea::da_unidade(&app.sessao), &pfmea::oitos(&app.sessao));
    assert_eq!(pendentes.len(), 1);
    let t = texto(&mut app, &ctx);
    assert!(t.contains("Revisar a PFMEA depois do 8D"), "{t}");
    assert!(
        t.contains("8D Diâmetro fora no lote 112 · Torno CNC, encerrado em 2026-11-28"),
        "{t}"
    );

    // O cartão do painel: AP alta, com as lacunas primeiro.
    let c = painel::indicadores(&app)
        .into_iter()
        .find(|c| c.tela == Tela::Pfmea)
        .unwrap();
    assert_eq!(c.valor, "1");
    assert_eq!(c.detalhe, "2 lacunas no plano de controle");
    assert!(c.alerta);

    // "Novo modo pelo 8D": o problema e a causa raiz confirmada.
    app.pfmea.revisar(&d);
    app.pfmea.novo_pelo_8d();
    assert_eq!(app.pfmea.nova.modo, "Diâmetro fora no lote 112");
    assert_eq!(app.pfmea.nova.causa, "Folga no fuso do eixo X");
    let t = texto(&mut app, &ctx);
    assert!(
        t.contains("Revisando a PFMEA pelo 8D Diâmetro fora no lote 112"),
        "{t}"
    );

    // "Revisada" na linha do diâmetro: as notas não mudam; a linha guarda o 8D e a data, e
    // o 8D fica com a FMEA atualizada.
    let f = pfmea::da_unidade(&app.sessao)
        .into_iter()
        .find(|f| f.modo == "Diâmetro acima do LSE")
        .unwrap();
    assert!(app.pfmea.revisada_sem_mudanca(&mut app.sessao, &f));
    assert!(app.pfmea.revisando.is_none());
    let g = pfmea::da_unidade(&app.sessao)
        .into_iter()
        .find(|x| x.id == f.id)
        .unwrap();
    assert_eq!((g.s, g.o, g.d), (f.s, f.o, f.d));
    assert_eq!(g.oito_d, std::slice::from_ref(&d.id));
    assert_eq!(g.revisada_em, utsim_posto_ui::util::hoje());
    let d2 = pfmea::oitos(&app.sessao)
        .into_iter()
        .find(|x| x.id == d.id)
        .unwrap();
    assert!(d2.prevencao.fmea_atualizado);
    assert!(
        pfmea::a_revisar(&pfmea::da_unidade(&app.sessao), &pfmea::oitos(&app.sessao)).is_empty()
    );
}

#[test]
fn importa_a_fmea_das_ferramentas_e_exporta() {
    use utsim_estudo::exemplo::estudo_demonstracao;
    use utsim_estudo::{ESTUDOS, Ferramenta};
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_pfmea(dir.path());
    let mut e = estudo_demonstracao();
    e.id = String::new();
    e.titulo = "FMEA da furação".into();
    e.aplicacoes.retain(|a| a.ferramenta == Ferramenta::Fmea);
    let linhas = e.aplicacoes[0].tabela.linhas.len();
    let u = app.sessao.unidade.as_mut().unwrap();
    u.gravar(ESTUDOS, "", &e).unwrap();
    app.sessao.mudou();
    let estudos = app.sessao.unidade.as_ref().unwrap().estado().lista(ESTUDOS);
    let fs = pfmea::fmeas_dos_estudos(&estudos);
    assert_eq!(fs.len(), 1);
    let (est, apl, _) = fs[0].clone();

    // Para o posto do formulário; a segunda vez não repete.
    let posto = pfmea::da_unidade(&app.sessao)[0].posto.clone();
    app.pfmea.nova.posto = posto.clone();
    assert_eq!(app.pfmea.importar(&mut app.sessao, &est, &apl), linhas);
    assert_eq!(app.pfmea.importar(&mut app.sessao, &est, &apl), 0);
    let v = pfmea::da_unidade(&app.sessao);
    assert_eq!(v.len(), 2 + linhas);
    let broca = v.iter().find(|f| f.modo == "Broca quebrada").unwrap();
    assert_eq!((broca.s, broca.o, broca.d), (7, 4, 3));
    assert_eq!(broca.posto, posto);
    assert_eq!(broca.deteccao, "Sensor de carga");

    // O relatório: os números, a cobertura e uma linha por modo.
    let plano = pfmea::plano(&app.sessao);
    let postos = app.sessao.unidade.as_ref().unwrap().postos();
    let doc = pfmea::documento(&v, &plano, &postos, "Fábrica", "03/12/2026");
    assert_eq!(doc.title, "PFMEA");
    let tabelas = doc.tables();
    assert_eq!(tabelas.len(), 1);
    assert_eq!(tabelas[0].2.len(), v.len());
    assert_eq!(tabelas[0].2[0][10], "Alta");
    assert!(
        doc.plain_text()
            .contains("Modo sem controle no plano: Peça solta na placa (S 10)")
    );
    assert!(pfmea::exportar(&mut app.sessao));
    assert!(!app.sessao.erro);
    let raiz = app.sessao.unidade.as_ref().unwrap().raiz().to_path_buf();
    let mut achados = Vec::new();
    let mut pilha = vec![raiz];
    while let Some(d) = pilha.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                pilha.push(p);
            } else if p.file_stem().is_some_and(|n| n == pfmea::ARQUIVO) {
                achados.push(p);
            }
        }
    }
    assert_eq!(achados.len(), 2, "{achados:?}");
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        for p in &achados {
            let ext = p.extension().unwrap().to_string_lossy();
            std::fs::copy(p, d.join(format!("qualidade_pfmea.{ext}"))).unwrap();
        }
    }
}

#[test]
fn pfmea_revisao_picture() {
    utsim_idiomas::definir(utsim_idiomas::Idioma::PtBr);
    let dir = tempfile::tempdir().unwrap();
    let mut app = com_pfmea(dir.path());
    let d = oito_d_encerrado(&mut app);
    // Uma FMEA nas Ferramentas, para o menu de importar; a revisão pelo 8D em andamento.
    let mut e = utsim_estudo::exemplo::estudo_demonstracao();
    e.id = String::new();
    e.aplicacoes
        .retain(|a| a.ferramenta == utsim_estudo::Ferramenta::Fmea);
    let u = app.sessao.unidade.as_mut().unwrap();
    u.gravar(utsim_estudo::ESTUDOS, "", &e).unwrap();
    app.sessao.mudou();
    app.pfmea.revisar(&d);
    let mut cap = Captura::new(Context::default(), vec2(1600.0, 1000.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_pfmea_revisao.png"))
            .unwrap();
    }
}
