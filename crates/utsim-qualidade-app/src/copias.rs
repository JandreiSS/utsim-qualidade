//! Cópia de segurança e conferência da unidade.
//!
//! "Copiar a unidade" grava um arquivo único datado (`.zip`) com tudo o que está na pasta
//! da unidade e, dentro dele, um índice (`copia.json`) com o SHA-256 de cada arquivo.
//! "Conferir a unidade" lê cada operação (se se lê, se o nome confere com o conteúdo, se a
//! mesma operação aparece duas vezes com conteúdos diferentes, se a data está no futuro),
//! os registros que não se leem e, contra a última cópia boa (a mais nova que abre e cujos
//! arquivos conferem com o índice), as operações que mudaram ou sumiram depois dela: as
//! operações são gravadas uma vez e nunca mudam. "Restaurar" abre a cópia numa pasta nova,
//! sem tocar na unidade de agora.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use eframe::egui;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utsim_posto::Unidade;
use utsim_posto_ui::{Sessao, util};

use crate::arquivos::Problema;
use crate::texto::{fx, tx, vx};

/// O índice dentro da cópia.
pub const INDICE: &str = "copia.json";

/// Um arquivo da cópia.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ArquivoCopiado {
    /// Relativo à pasta da unidade, com `/`.
    pub caminho: String,
    pub sha256: String,
    pub tamanho: u64,
}

/// O índice de uma cópia.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Indice {
    #[serde(default)]
    pub unidade: String,
    #[serde(default)]
    pub autor: String,
    /// `AAAA-MM-DDTHH:MM:SSZ`.
    #[serde(default)]
    pub criada_em: String,
    #[serde(default)]
    pub arquivos: Vec<ArquivoCopiado>,
}

impl Indice {
    /// Quantas operações a cópia tem.
    pub fn operacoes(&self) -> usize {
        self.arquivos
            .iter()
            .filter(|a| a.caminho.starts_with("ops/"))
            .count()
    }
}

/// Uma cópia encontrada na pasta das cópias.
#[derive(Clone, Debug, PartialEq)]
pub struct Copia {
    pub caminho: PathBuf,
    /// O índice, se a cópia abre.
    pub indice: Option<Indice>,
    /// Abre e cada arquivo confere com o índice.
    pub boa: bool,
    /// Por que não é boa.
    pub problema: String,
}

impl Copia {
    pub fn quando(&self) -> String {
        self.indice
            .as_ref()
            .map_or_else(String::new, |i| quando(&i.criada_em))
    }
}

/// `AAAA-MM-DDTHH:MM:SSZ` para a tela: a data no formato da língua, a hora e UTC.
pub fn quando(iso: &str) -> String {
    match (iso.get(..10), iso.get(11..16)) {
        (Some(d), Some(h)) => format!("{} {h} UTC", crate::datas::dt(d)),
        _ => iso.to_string(),
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn sha256(b: &[u8]) -> String {
    hex(&Sha256::digest(b))
}

/// A pasta das cópias de saída: ao lado da unidade, `<pasta>_copias`. Fora da pasta da
/// unidade, para a cópia não ir junto na sincronização nem copiar a si mesma.
pub fn pasta_padrao(raiz: &Path) -> PathBuf {
    let nome = raiz
        .file_name()
        .map_or_else(|| "unidade".into(), |n| n.to_string_lossy().to_string());
    raiz.parent().unwrap_or(raiz).join(format!("{nome}_copias"))
}

/// Os arquivos da pasta da unidade (relativos, com `/`), em ordem.
fn arquivos_da_pasta(raiz: &Path) -> std::io::Result<Vec<String>> {
    let mut v = Vec::new();
    let mut pilha = vec![raiz.to_path_buf()];
    while let Some(p) = pilha.pop() {
        for e in std::fs::read_dir(&p)? {
            let e = e?;
            let q = e.path();
            if e.file_type()?.is_dir() {
                pilha.push(q);
            } else if let Ok(r) = q.strip_prefix(raiz) {
                v.push(r.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    v.sort();
    Ok(v)
}

/// Um nome de arquivo sem os caracteres que o sistema não aceita.
fn seguro(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if t.is_empty() { "unidade".into() } else { t }
}

/// Grava a cópia da unidade em `pasta` e devolve o caminho dela. As operações que esperam
/// a gravação (salvamento automático desligado) não entram: salve antes.
pub fn copiar(u: &Unidade, pasta: &Path) -> Result<PathBuf, String> {
    let raiz = u.raiz();
    std::fs::create_dir_all(pasta).map_err(|e| format!("{}: {e}", pasta.display()))?;
    let agora = util::agora_iso();
    let carimbo = agora
        .replace([':', '-'], "")
        .replace('T', "_")
        .replace('Z', "");
    let mut destino = pasta.join(format!("{}_{carimbo}.zip", seguro(&u.manifesto.nome)));
    let mut n = 1;
    while destino.exists() {
        n += 1;
        destino = pasta.join(format!("{}_{carimbo}_{n}.zip", seguro(&u.manifesto.nome)));
    }
    let provisorio = destino.with_extension("zip.parcial");
    let r = (|| -> Result<(), String> {
        let f = std::fs::File::create(&provisorio).map_err(|e| e.to_string())?;
        let mut z = zip::ZipWriter::new(f);
        let opcoes = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut indice = Indice {
            unidade: u.manifesto.nome.clone(),
            autor: u.autor().to_string(),
            criada_em: agora.clone(),
            arquivos: Vec::new(),
        };
        for c in arquivos_da_pasta(raiz).map_err(|e| e.to_string())? {
            let bytes = std::fs::read(raiz.join(&c)).map_err(|e| format!("{c}: {e}"))?;
            z.start_file(c.as_str(), opcoes)
                .map_err(|e| e.to_string())?;
            z.write_all(&bytes).map_err(|e| e.to_string())?;
            indice.arquivos.push(ArquivoCopiado {
                sha256: sha256(&bytes),
                tamanho: bytes.len() as u64,
                caminho: c,
            });
        }
        let texto = serde_json::to_string_pretty(&indice).map_err(|e| e.to_string())?;
        z.start_file(INDICE, opcoes).map_err(|e| e.to_string())?;
        z.write_all(texto.as_bytes()).map_err(|e| e.to_string())?;
        z.finish().map_err(|e| e.to_string())?;
        Ok(())
    })();
    match r {
        Ok(()) => {
            std::fs::rename(&provisorio, &destino).map_err(|e| e.to_string())?;
            Ok(destino)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&provisorio);
            Err(e)
        }
    }
}

/// Abre a cópia e confere cada arquivo com o índice. Devolve o índice e os arquivos, ou o
/// problema.
fn ler_copia(p: &Path) -> Result<(Indice, BTreeMap<String, Vec<u8>>), String> {
    let nao_abre = |e: String| fx("copias-nao_abre", &[("e", vx(&e))]);
    let f = std::fs::File::open(p).map_err(|e| nao_abre(e.to_string()))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| nao_abre(e.to_string()))?;
    let mut arquivos = BTreeMap::new();
    let mut indice: Option<Indice> = None;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        if e.is_dir() {
            continue;
        }
        // Só nomes que ficam dentro da pasta (nada de `..` nem caminho absoluto).
        let Some(nome) = e
            .enclosed_name()
            .map(|n| n.to_string_lossy().replace('\\', "/"))
        else {
            return Err(fx("copias-nome_fora", &[("n", vx(&e.name()))]));
        };
        let mut b = Vec::new();
        e.read_to_end(&mut b).map_err(|e| e.to_string())?;
        if nome == INDICE {
            indice = Some(serde_json::from_slice(&b).map_err(|e| e.to_string())?);
        } else {
            arquivos.insert(nome, b);
        }
    }
    let indice = indice.ok_or_else(|| tx("copias-sem_indice").to_string())?;
    for a in &indice.arquivos {
        match arquivos.get(&a.caminho) {
            None => return Err(fx("copias-falta_arquivo", &[("a", vx(&a.caminho))])),
            Some(b) if sha256(b) != a.sha256 => {
                return Err(fx("copias-arquivo_mudou", &[("a", vx(&a.caminho))]));
            }
            _ => {}
        }
    }
    Ok((indice, arquivos))
}

/// As cópias da pasta, da mais nova para a mais antiga, cada uma conferida.
pub fn copias(pasta: &Path) -> Vec<Copia> {
    let Ok(rd) = std::fs::read_dir(pasta) else {
        return Vec::new();
    };
    let mut v: Vec<Copia> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")))
        .map(|p| match ler_copia(&p) {
            Ok((i, _)) => Copia {
                caminho: p,
                indice: Some(i),
                boa: true,
                problema: String::new(),
            },
            Err(e) => Copia {
                caminho: p,
                indice: None,
                boa: false,
                problema: e,
            },
        })
        .collect();
    v.sort_by(|a, b| {
        let d = |c: &Copia| c.indice.as_ref().map(|i| i.criada_em.clone());
        d(b).cmp(&d(a)).then(b.caminho.cmp(&a.caminho))
    });
    v
}

/// O resultado da conferência.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Conferencia {
    /// Operações lidas sem problema.
    pub operacoes: usize,
    pub problemas: Vec<Problema>,
    /// A cópia boa mais nova, se houver.
    pub ultima_boa: Option<Copia>,
    /// Cópias que não abrem ou não conferem.
    pub copias_ruins: usize,
}

impl Conferencia {
    pub fn ok(&self) -> bool {
        self.problemas.is_empty()
    }
}

/// Lê o nome de um arquivo de operação: `<instante>-<autor>-<id>.json`.
fn partes_do_nome(nome: &str) -> Option<(i64, String)> {
    let base = nome.strip_suffix(".json")?;
    let (resto, id) = base.rsplit_once('-')?;
    let (instante, _) = resto.split_once('-')?;
    Some((instante.parse().ok()?, id.to_string()))
}

/// Confere a unidade (e a compara com a última cópia boa em `pasta`).
pub fn conferir(u: &Unidade, pasta: &Path) -> Conferencia {
    let raiz = u.raiz();
    let mut c = Conferencia::default();
    let problema = |arquivo: String, chave: &str, args: &[(&str, utsim_idiomas::Valor)]| Problema {
        arquivo,
        problema: fx(chave, args),
        o_que_fazer: String::new(),
    };
    let agora_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    let dia_ms = 86_400_000;
    let mut por_id: BTreeMap<String, (String, String)> = BTreeMap::new();
    let ops = raiz.join(utsim_posto::pasta::OPS);
    let mut nomes: Vec<String> = std::fs::read_dir(&ops)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().is_file())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    nomes.sort();
    for nome in nomes {
        let arquivo = format!("{}/{nome}", utsim_posto::pasta::OPS);
        let lido = std::fs::read(ops.join(&nome))
            .map_err(|e| e.to_string())
            .and_then(|b| {
                serde_json::from_slice::<utsim_posto::Operacao>(&b)
                    .map(|op| (op, sha256(&b)))
                    .map_err(|e| e.to_string())
            });
        let (op, hash) = match lido {
            Ok(x) => x,
            Err(e) => {
                c.problemas.push(Problema {
                    o_que_fazer: tx("arquivos-operacao_fazer").into(),
                    ..problema(arquivo, "arquivos-operacao_ilegivel", &[("e", vx(&e))])
                });
                continue;
            }
        };
        let mut ok = true;
        match partes_do_nome(&nome) {
            Some((instante, id)) if instante == op.instante_ms && id == op.id => {}
            _ => {
                ok = false;
                c.problemas.push(Problema {
                    o_que_fazer: tx("copias-nome_fazer").into(),
                    ..problema(arquivo.clone(), "copias-nome_nao_confere", &[])
                });
            }
        }
        if op.instante_ms > agora_ms + dia_ms {
            ok = false;
            c.problemas.push(Problema {
                o_que_fazer: tx("copias-futuro_fazer").into(),
                ..problema(
                    arquivo.clone(),
                    "copias-no_futuro",
                    &[(
                        "d",
                        vx(&util::data_de_dias(op.instante_ms.div_euclid(dia_ms))),
                    )],
                )
            });
        }
        if let Some((outro, h)) = por_id.get(&op.id) {
            if *h != hash {
                ok = false;
                c.problemas.push(Problema {
                    o_que_fazer: tx("copias-duas_fazer").into(),
                    ..problema(arquivo.clone(), "copias-duas_versoes", &[("o", vx(outro))])
                });
            }
        } else {
            por_id.insert(op.id.clone(), (arquivo.clone(), hash));
        }
        if ok {
            c.operacoes += 1;
        }
    }
    for (col, n) in crate::arquivos::registros_ilegiveis(u) {
        c.problemas.push(Problema {
            arquivo: fx("arquivos-colecao", &[("c", vx(&col))]),
            problema: fx("arquivos-registros_ilegiveis", &[("n", vx(&n))]),
            o_que_fazer: tx("arquivos-registros_fazer").into(),
        });
    }

    // Contra a última cópia boa: uma operação não muda nem some depois de gravada.
    let todas = copias(pasta);
    c.copias_ruins = todas.iter().filter(|x| !x.boa).count();
    if let Some(boa) = todas.into_iter().find(|x| x.boa) {
        if let Ok((indice, _)) = ler_copia(&boa.caminho) {
            for a in indice
                .arquivos
                .iter()
                .filter(|a| a.caminho.starts_with("ops/"))
            {
                match std::fs::read(raiz.join(&a.caminho)) {
                    Err(_) => c.problemas.push(Problema {
                        o_que_fazer: tx("copias-restaurar_fazer").into(),
                        ..problema(
                            a.caminho.clone(),
                            "copias-sumiu",
                            &[("q", vx(&boa.quando()))],
                        )
                    }),
                    Ok(b) if sha256(&b) != a.sha256 => c.problemas.push(Problema {
                        o_que_fazer: tx("copias-restaurar_fazer").into(),
                        ..problema(
                            a.caminho.clone(),
                            "copias-mudou",
                            &[("q", vx(&boa.quando()))],
                        )
                    }),
                    _ => {}
                }
            }
        }
        c.ultima_boa = Some(boa);
    }
    c
}

/// Abre a cópia `zip` na pasta nova `destino` (que não pode existir, ou tem de estar
/// vazia), conferindo cada arquivo com o índice. Devolve quantos arquivos escreveu.
pub fn restaurar(zip: &Path, destino: &Path) -> Result<usize, String> {
    if destino.exists() && std::fs::read_dir(destino).map_or(true, |mut rd| rd.next().is_some()) {
        return Err(fx(
            "copias-destino_ocupado",
            &[("p", vx(&destino.display().to_string()))],
        ));
    }
    let (indice, arquivos) = ler_copia(zip)?;
    let mut n = 0;
    for a in &indice.arquivos {
        let b = &arquivos[&a.caminho];
        let p = destino.join(&a.caminho);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        std::fs::write(&p, b).map_err(|e| format!("{}: {e}", p.display()))?;
        n += 1;
    }
    Ok(n)
}

/// A pasta de saída para restaurar uma cópia: ao lado da unidade, com a data da cópia.
pub fn destino_padrao(raiz: &Path, c: &Copia) -> PathBuf {
    let nome = raiz
        .file_name()
        .map_or_else(|| "unidade".into(), |n| n.to_string_lossy().to_string());
    let data = c
        .indice
        .as_ref()
        .map(|i| {
            i.criada_em
                .replace([':', '-'], "")
                .replace('T', "_")
                .replace('Z', "")
        })
        .unwrap_or_default();
    raiz.parent()
        .unwrap_or(raiz)
        .join(format!("{nome}_restaurada_{data}"))
}

/// A tela Cópias e conferência.
#[derive(Default)]
pub struct TelaCopias {
    /// A pasta das cópias (vazia: a de saída, ao lado da unidade).
    pub pasta: String,
    /// A última conferência.
    pub conferencia: Option<Conferencia>,
    /// A cópia escolhida para restaurar e a pasta nova.
    pub restaurando: Option<PathBuf>,
    pub destino: String,
    /// As cópias da pasta, lidas ao abrir a tela e depois de copiar.
    lista: Option<(PathBuf, Vec<Copia>)>,
}

impl TelaCopias {
    /// A pasta das cópias da unidade aberta.
    pub fn pasta_de(&self, s: &Sessao) -> Option<PathBuf> {
        let u = s.unidade.as_ref()?;
        Some(if self.pasta.trim().is_empty() {
            pasta_padrao(u.raiz())
        } else {
            PathBuf::from(self.pasta.trim())
        })
    }

    /// Grava uma cópia agora. Devolve o caminho.
    pub fn copiar(&mut self, s: &mut Sessao) -> Option<PathBuf> {
        let pasta = self.pasta_de(s)?;
        let u = s.unidade.as_ref()?;
        if u.por_gravar() > 0 {
            s.falhar(tx("copias-salve_antes"));
            return None;
        }
        self.lista = None;
        match copiar(u, &pasta) {
            Ok(p) => {
                s.avisar(fx("copias-copiada", &[("p", vx(&p.display().to_string()))]));
                Some(p)
            }
            Err(e) => {
                s.falhar(e);
                None
            }
        }
    }

    /// Confere a unidade aberta.
    pub fn conferir(&mut self, s: &mut Sessao) -> Option<&Conferencia> {
        let pasta = self.pasta_de(s)?;
        let c = conferir(s.unidade.as_ref()?, &pasta);
        s.avisar(if c.ok() {
            tx("copias-tudo_certo").to_string()
        } else {
            fx("copias-com_problemas", &[("n", vx(&c.problemas.len()))])
        });
        self.lista = None;
        self.conferencia = Some(c);
        self.conferencia.as_ref()
    }

    /// Restaura a cópia escolhida na pasta [`Self::destino`] e a abre.
    pub fn restaurar(&mut self, s: &mut Sessao) -> bool {
        let Some(zip) = self.restaurando.clone() else {
            return false;
        };
        let destino = PathBuf::from(self.destino.trim());
        if self.destino.trim().is_empty() {
            return false;
        }
        let autor = s
            .unidade
            .as_ref()
            .map(|u| u.autor().to_string())
            .unwrap_or_default();
        match restaurar(&zip, &destino) {
            Ok(_) => {
                self.restaurando = None;
                self.conferencia = None;
                self.lista = None;
                if s.abrir(&destino, &autor) {
                    s.avisar(fx(
                        "copias-restaurada",
                        &[("p", vx(&destino.display().to_string()))],
                    ));
                    true
                } else {
                    false
                }
            }
            Err(e) => {
                s.falhar(e);
                false
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        crate::comum::cabecalho(ui, tx("copias-titulo"), tx("copias-explicacao"), None);
        let Some(pasta) = self.pasta_de(s) else {
            return;
        };
        if self.lista.as_ref().is_none_or(|(p, _)| *p != pasta) {
            self.lista = Some((pasta.clone(), copias(&pasta)));
        }
        let lista = self
            .lista
            .as_ref()
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        if lista.is_empty() {
            crate::comum::primeiro_passo(ui, tx("copias-primeiro_passo"));
        }
        ui.horizontal(|ui| {
            let r = ui.label(tx("copias-pasta"));
            ui.add(
                egui::TextEdit::singleline(&mut self.pasta)
                    .desired_width(460.0)
                    .hint_text(pasta.display().to_string()),
            )
            .labelled_by(r.id)
            .on_hover_text(tx("copias-pasta_dica"));
        });
        ui.horizontal(|ui| {
            if ui
                .button(tx("copias-copiar"))
                .on_hover_text(tx("copias-copiar_dica"))
                .clicked()
            {
                self.copiar(s);
            }
            if ui
                .button(tx("copias-conferir"))
                .on_hover_text(tx("copias-conferir_dica"))
                .clicked()
            {
                self.conferir(s);
            }
        });

        if let Some(c) = &self.conferencia {
            ui.add_space(8.0);
            ui.strong(tx("copias-conferencia"));
            ui.label(fx("copias-operacoes_lidas", &[("n", vx(&c.operacoes))]));
            match &c.ultima_boa {
                Some(b) => ui.label(fx("copias-ultima_boa", &[("q", vx(&b.quando()))])),
                None => ui.colored_label(crate::comum::AMBAR, tx("copias-sem_copia_boa")),
            };
            if c.copias_ruins > 0 {
                ui.colored_label(
                    crate::comum::AMBAR,
                    fx("copias-copias_ruins", &[("n", vx(&c.copias_ruins))]),
                );
            }
            if c.ok() {
                ui.label(tx("copias-tudo_certo"));
            } else {
                crate::arquivos::quadro(ui, &c.problemas, tx("copias-problemas_explicacao"));
            }
        }

        ui.add_space(8.0);
        ui.strong(tx("copias-copias"));
        if lista.is_empty() {
            ui.weak(tx("copias-nenhuma"));
            return;
        }
        let raiz = s.unidade.as_ref().map(|u| u.raiz().to_path_buf());
        egui::Grid::new("copias_lista")
            .striped(true)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    tx("copias-quando"),
                    tx("copias-arquivo"),
                    tx("copias-operacoes"),
                    tx("copias-situacao"),
                    "",
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for c in &lista {
                    ui.label(c.quando());
                    ui.label(
                        c.caminho
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default(),
                    );
                    ui.label(
                        c.indice
                            .as_ref()
                            .map_or_else(String::new, |i| i.operacoes().to_string()),
                    );
                    if c.boa {
                        ui.label(tx("copias-boa"));
                        if ui.small_button(tx("copias-restaurar")).clicked() {
                            self.restaurando = Some(c.caminho.clone());
                            if let Some(r) = &raiz {
                                self.destino = destino_padrao(r, c).display().to_string();
                            }
                        }
                    } else {
                        ui.colored_label(crate::comum::AMBAR, &c.problema);
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
        if let Some(z) = self.restaurando.clone() {
            ui.add_space(6.0);
            ui.label(fx(
                "copias-restaurar_em",
                &[(
                    "c",
                    vx(&z
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default()),
                )],
            ));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.destino).desired_width(460.0))
                    .on_hover_text(tx("copias-destino_dica"));
                if ui.button(tx("copias-restaurar_abrir")).clicked() {
                    self.restaurar(s);
                }
                if ui.small_button(tx("copias-cancelar")).clicked() {
                    self.restaurando = None;
                }
            });
        }
    }
}
