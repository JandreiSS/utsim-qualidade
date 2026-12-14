//! Os textos nas cinco línguas: os arquivos de `idiomas/` têm as mesmas chaves com as mesmas
//! variáveis (a conferência da família), nenhuma chave aparece duas vezes num arquivo, todo
//! plural tem a variante `[0]` (em pt-BR, fr e it o 0 cai no singular: "0 registrada") e é
//! plural em todas as línguas, toda chave pedida no código existe e toda chave do arquivo é
//! usada em algum lugar.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use fluent_syntax::ast::{
    Entry, Expression, InlineExpression, Pattern, PatternElement, VariantKey,
};

const LINGUAS: [&str; 5] = ["pt-BR", "en", "es", "fr", "it"];
/// As chaves montadas no código (`format!` + a chave do campo).
const PREFIXOS_MONTADOS: [&str; 1] = ["importar-campo_"];

fn raiz() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn arquivo(lingua: &str) -> String {
    std::fs::read_to_string(raiz().join("idiomas").join(lingua).join("qualidade.ftl")).unwrap()
}

/// Como os plurais de cada chave estão: para cada seleção por categoria de plural, as
/// variantes que ela tem.
fn plurais(fonte: &str) -> BTreeMap<String, Vec<BTreeSet<String>>> {
    let r = fluent_syntax::parser::parse(fonte).unwrap_or_else(|(r, _)| r);
    let mut out = BTreeMap::new();
    for e in &r.body {
        if let Entry::Message(m) = e {
            let mut v = Vec::new();
            if let Some(p) = &m.value {
                no_padrao(p, &mut v);
            }
            for a in &m.attributes {
                no_padrao(&a.value, &mut v);
            }
            out.insert(m.id.name.to_string(), v);
        }
    }
    out
}

fn no_padrao(p: &Pattern<&str>, v: &mut Vec<BTreeSet<String>>) {
    for e in &p.elements {
        if let PatternElement::Placeable { expression } = e {
            na_expressao(expression, v);
        }
    }
}

fn na_expressao(e: &Expression<&str>, v: &mut Vec<BTreeSet<String>>) {
    match e {
        Expression::Select { variants, .. } => {
            let chaves: BTreeSet<String> = variants
                .iter()
                .map(|x| match &x.key {
                    VariantKey::Identifier { name } => name.to_string(),
                    VariantKey::NumberLiteral { value } => value.to_string(),
                })
                .collect();
            let categorias = ["zero", "one", "two", "few", "many", "other"];
            if chaves.iter().any(|k| categorias[..5].contains(&k.as_str())) {
                v.push(chaves);
            }
            for x in variants {
                no_padrao(&x.value, v);
            }
        }
        Expression::Inline(InlineExpression::Placeable { expression }) => {
            na_expressao(expression, v)
        }
        Expression::Inline(_) => {}
    }
}

/// As chaves que aparecem duas vezes no arquivo.
fn repetidas(fonte: &str) -> Vec<String> {
    let mut vistas = BTreeSet::new();
    let mut rep = Vec::new();
    for linha in fonte.lines() {
        if let Some((k, _)) = linha.split_once(" =")
            && !k.starts_with([' ', '#', '['])
            && !k.is_empty()
            && !vistas.insert(k.to_string())
        {
            rep.push(k.to_string());
        }
    }
    rep
}

/// O texto de todo o código do app.
fn codigo() -> String {
    let mut s = String::new();
    for e in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "rs") {
            // Sem os comentários: eles citam chaves de exemplo.
            for l in std::fs::read_to_string(p).unwrap().lines() {
                if !l.trim_start().starts_with("//") {
                    s.push_str(l);
                    s.push('\n');
                }
            }
        }
    }
    s
}

/// As chaves pedidas no código: o primeiro argumento literal de `tx(` e `fx(`.
fn pedidas(codigo: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for marca in ["tx(\"", "fx(\""] {
        for (i, _) in codigo.match_indices(marca) {
            let resto = &codigo[i + marca.len()..];
            if let Some(fim) = resto.find('"') {
                out.insert(resto[..fim].to_string());
            }
        }
    }
    out
}

#[test]
fn as_cinco_linguas_conferem_com_o_portugues() {
    let r = utsim_idiomas::conferencia::conferir(&raiz().join("idiomas"));
    let ruins: Vec<_> = r.iter().filter(|x| !x.vazio()).cloned().collect();
    assert!(
        ruins.is_empty(),
        "{}",
        utsim_idiomas::conferencia::texto(&ruins)
    );
}

#[test]
fn nenhuma_chave_repetida() {
    for l in LINGUAS {
        assert_eq!(repetidas(&arquivo(l)), Vec::<String>::new(), "{l}");
    }
}

#[test]
fn todo_plural_tem_o_zero_e_e_plural_em_todas() {
    let base = plurais(&arquivo("pt-BR"));
    let mut erros = Vec::new();
    for l in LINGUAS {
        let p = plurais(&arquivo(l));
        for (k, selecoes) in &p {
            for s in selecoes {
                if !s.contains("0") {
                    erros.push(format!("{l} {k}: plural sem [0] ({s:?})"));
                }
                if !s.contains("other") {
                    erros.push(format!("{l} {k}: plural sem [other] ({s:?})"));
                }
            }
            let n_base = base.get(k).map_or(0, Vec::len);
            if selecoes.len() != n_base {
                erros.push(format!(
                    "{l} {k}: {} plurais, e pt-BR tem {n_base}",
                    selecoes.len()
                ));
            }
        }
    }
    assert!(erros.is_empty(), "{}", erros.join("\n"));
}

#[test]
fn toda_chave_pedida_existe_e_toda_chave_e_usada() {
    let base = utsim_idiomas::conferencia::chaves(&arquivo("pt-BR")).unwrap();
    let codigo = codigo();
    let faltam: Vec<String> = pedidas(&codigo)
        .into_iter()
        .filter(|k| !base.contains_key(k))
        .collect();
    assert!(faltam.is_empty(), "pedidas e não existem: {faltam:?}");
    let sem_uso: Vec<&String> = base
        .keys()
        .filter(|k| !codigo.contains(&format!("\"{k}\"")))
        .filter(|k| !PREFIXOS_MONTADOS.iter().any(|p| k.starts_with(p)))
        .collect();
    assert!(
        sem_uso.is_empty(),
        "{} chaves sem uso: {sem_uso:?}",
        sem_uso.len()
    );
}

/// O painel em francês numa unidade com uma NC encerrada e nada aberto: as contagens com
/// zero no plural. Com `UTSIM_CAPTURAS=<pasta>` vai para `qualidade_textos_zero_fr.png`.
#[test]
fn zero_no_plural_picture() {
    use eframe::egui::{Context, vec2};
    use utsim_qualidade_app::{App, Tela};
    use utsim_qualidade_core::nc::{COLECAO, NaoConformidade};
    let dir = tempfile::tempdir().unwrap();
    utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::Fr));
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(app.sessao.criar(&dir.path().join("u"), "Usine", "Ana"));
    let u = app.sessao.unidade.as_mut().unwrap();
    u.gravar(
        COLECAO,
        "",
        &NaoConformidade {
            data: utsim_posto_ui::util::hoje(),
            defeito: "Bavure".into(),
            quantidade: 2,
            encerrada: true,
            ..NaoConformidade::default()
        },
    )
    .unwrap();
    app.sessao.mudou();
    app.tela = Tela::Inicial;
    let mut cap = utsim_ui_tema::captura::Captura::new(Context::default(), vec2(1300.0, 1000.0));
    let img = cap.imagem(3, |ui| app.draw(ui));
    // O 0 no plural, e não no singular como o francês faria sem a variante [0].
    let zero = utsim_qualidade_app::texto::fx(
        "painel-nc_pecas",
        &[("n", utsim_qualidade_app::texto::vx(&0))],
    );
    utsim_idiomas::definir_nesta_thread(None);
    assert_eq!(zero, "0 pièces non conformes");
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        img.salvar_png(&d.join("qualidade_textos_zero_fr.png"))
            .unwrap();
    }
}
