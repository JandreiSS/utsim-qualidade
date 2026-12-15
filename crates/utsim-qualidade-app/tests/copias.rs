//! Cópia de segurança e conferência da unidade: a cópia é um `.zip` datado fora da pasta da
//! unidade, com o SHA-256 de cada arquivo no índice; a conferência acha a operação mudada,
//! a sumida, a de nome trocado, a de data no futuro e a cópia estragada, e diz de quando é
//! a última cópia boa; restaurar abre a cópia numa pasta nova e recusa uma pasta ocupada ou
//! uma cópia com caminho para fora. Com `UTSIM_CAPTURAS=<pasta>` a tela vai para
//! `qualidade_copias.png`.

use std::io::Write;
use std::path::Path;

use eframe::egui::{Context, vec2};
use utsim_qualidade_app::copias::{self, Indice};
use utsim_qualidade_app::nc::{self, NaoConformidade};
use utsim_qualidade_app::{App, Tela};
use utsim_ui_tema::captura::Captura;

fn unidade(dir: &Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    assert!(app.sessao.criar(&dir.join("fabrica"), "Fábrica Sul", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    for (d, q) in [("Rebarba", 3), ("Risco", 5), ("Trinca", 1)] {
        u.gravar(
            nc::COLECAO,
            "",
            &NaoConformidade {
                data: "2026-12-10".into(),
                defeito: d.into(),
                quantidade: q,
                ..NaoConformidade::default()
            },
        )
        .unwrap();
    }
    app.sessao.mudou();
    app
}

fn ops(raiz: &Path) -> Vec<std::path::PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(raiz.join("ops"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    v.sort();
    v
}

#[test]
fn copia_confere_e_restaura() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    let raiz = dir.path().join("fabrica");
    let pasta = copias::pasta_padrao(&raiz);
    assert_eq!(pasta, dir.path().join("fabrica_copias"));

    // Sem cópia: a conferência passa e diz que não há cópia boa.
    let c = copias::conferir(app.sessao.unidade.as_ref().unwrap(), &pasta);
    assert!(c.ok() && c.ultima_boa.is_none(), "{c:?}");
    assert_eq!(c.operacoes, 3);

    // A cópia: fora da unidade, com o índice e uma operação por arquivo de ops.
    let zip = app.copias.copiar(&mut app.sessao).unwrap();
    assert!(zip.starts_with(&pasta));
    let nome = zip.file_name().unwrap().to_string_lossy().to_string();
    assert!(
        nome.starts_with("Fábrica_Sul_") && nome.ends_with(".zip"),
        "{nome}"
    );
    let lista = copias::copias(&pasta);
    assert_eq!(lista.len(), 1);
    assert!(lista[0].boa);
    let i: &Indice = lista[0].indice.as_ref().unwrap();
    assert_eq!((i.operacoes(), i.autor.as_str()), (3, "Ana"));
    assert!(i.arquivos.iter().any(|a| a.caminho == "unidade.json"));
    assert!(i.arquivos.iter().all(|a| a.sha256.len() == 64));
    let c = copias::conferir(app.sessao.unidade.as_ref().unwrap(), &pasta);
    assert!(c.ok(), "{:?}", c.problemas);
    assert!(c.ultima_boa.is_some());

    // Estraga: uma operação mudada, uma sumida, uma cópia com outro nome e conteúdo, uma
    // com data no futuro e uma cópia de segurança que não abre.
    let o = ops(&raiz);
    let texto = std::fs::read_to_string(&o[0]).unwrap();
    std::fs::write(&o[0], texto.replace("Rebarba", "Rebarbas")).unwrap();
    std::fs::write(raiz.join("ops").join("copia (1).json"), &texto).unwrap();
    std::fs::remove_file(&o[1]).unwrap();
    let mut futuro: serde_json::Value = serde_json::from_str(&texto).unwrap();
    futuro["instante_ms"] = serde_json::json!(4_102_444_800_000_i64);
    futuro["id"] = serde_json::json!("f00d");
    std::fs::write(
        raiz.join("ops").join("4102444800000-ana-f00d.json"),
        serde_json::to_string(&futuro).unwrap(),
    )
    .unwrap();
    std::fs::write(pasta.join("estragada.zip"), b"PK\x03\x04 lixo").unwrap();

    app.copias.conferir(&mut app.sessao);
    let c = app.copias.conferencia.clone().unwrap();
    let txt: Vec<String> = c
        .problemas
        .iter()
        .map(|p| format!("{} | {}", p.arquivo, p.problema))
        .collect();
    let tem = |a: &str, p: &str| txt.iter().any(|t| t.contains(a) && t.contains(p));
    let nome0 = o[0].file_name().unwrap().to_string_lossy().to_string();
    let nome1 = o[1].file_name().unwrap().to_string_lossy().to_string();
    assert!(tem(&nome0, "mudou depois da cópia"), "{txt:#?}");
    assert!(tem(&nome1, "sumiu depois da cópia"), "{txt:#?}");
    assert!(
        tem("copia (1).json", "nome do arquivo não confere"),
        "{txt:#?}"
    );
    assert!(tem("copia (1).json", "outro conteúdo"), "{txt:#?}");
    assert!(
        tem("4102444800000-ana-f00d.json", "data no futuro (2100-01-01)"),
        "{txt:#?}"
    );
    assert_eq!(c.copias_ruins, 1);
    assert!(c.ultima_boa.as_ref().unwrap().boa);
    assert_eq!(
        app.sessao.mensagem,
        format!("A conferência achou {} problemas.", c.problemas.len())
    );

    if let Some(cap) = std::env::var_os("UTSIM_CAPTURAS") {
        let cap = std::path::PathBuf::from(cap);
        std::fs::create_dir_all(&cap).unwrap();
        app.tela = Tela::Copias;
        app.copias.restaurando = Some(zip.clone());
        app.copias.destino = dir.path().join("fabrica_restaurada").display().to_string();
        let mut k = Captura::new(Context::default(), vec2(1300.0, 820.0));
        let img = k.imagem(3, |ui| app.draw(ui));
        img.salvar_png(&cap.join("qualidade_copias.png")).unwrap();
    }

    // Restaurar: recusa a pasta com arquivos; numa pasta nova, abre a unidade como era.
    let ocupada = dir.path().join("ocupada");
    std::fs::create_dir_all(&ocupada).unwrap();
    std::fs::write(ocupada.join("x.txt"), "x").unwrap();
    assert!(copias::restaurar(&zip, &ocupada).is_err());
    app.copias.restaurando = Some(zip.clone());
    app.copias.destino = dir.path().join("fabrica_restaurada").display().to_string();
    assert!(app.copias.restaurar(&mut app.sessao));
    let u = app.sessao.unidade.as_ref().unwrap();
    assert_eq!(u.raiz(), dir.path().join("fabrica_restaurada"));
    let mut defeitos: Vec<String> = nc::lista(&app.sessao)
        .into_iter()
        .map(|n| n.defeito)
        .collect();
    defeitos.sort();
    assert_eq!(defeitos, ["Rebarba", "Risco", "Trinca"]);
    // A unidade restaurada confere com a cópia de onde veio.
    let c = copias::conferir(app.sessao.unidade.as_ref().unwrap(), &pasta);
    assert!(c.ok(), "{:?}", c.problemas);
    utsim_idiomas::definir_nesta_thread(None);
}

#[test]
fn a_copia_com_caminho_para_fora_nao_restaura() {
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("ruim.zip");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    z.start_file("../fora.txt", o).unwrap();
    z.write_all(b"x").unwrap();
    z.start_file("copia.json", o).unwrap();
    z.write_all(b"{\"arquivos\": []}").unwrap();
    z.finish().unwrap();
    let e = copias::restaurar(&p, &dir.path().join("nova")).unwrap_err();
    assert!(e.contains("fora da pasta"), "{e}");
    assert!(!dir.path().join("fora.txt").exists());
    let l = copias::copias(dir.path());
    assert!(!l[0].boa);
    utsim_idiomas::definir_nesta_thread(None);
}
