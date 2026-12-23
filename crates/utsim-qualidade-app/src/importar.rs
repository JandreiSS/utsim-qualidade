//! Importar planilhas: os postos, o plano de controle, o plano de inspeção e os instrumentos a
//! partir de um CSV, para começar a usar o app numa fábrica que já tem tudo em planilha. O
//! arquivo é lido com o separador que tiver (`;`, `,` ou tabulação), em UTF-8 ou no código
//! do Windows; as colunas são ligadas aos campos pelo nome (e podem ser trocadas à mão); a
//! prévia mostra cada linha como nova, atualização ou erro, e "Importar" grava só as que
//! passaram. Uma linha que já existe (o mesmo posto e característica, o mesmo posto e o que
//! se inspeciona, o mesmo código de instrumento, o mesmo nome de posto) é atualizada nos
//! campos que o arquivo traz.

use eframe::egui;
use utsim_posto::Posto;
use utsim_posto_ui::Sessao;
use utsim_qualidade_core::instrumentos::{COLECAO as INSTRUMENTOS, Instrumento};
use utsim_qualidade_core::planos::{
    CONTROLE, INSPECAO, LinhaControle, LinhaInspecao, carta_valida,
};

use crate::cep::LimitesCongelados;
use crate::coleta::{Lancamento, MEDICOES, Resultado, tamanho};

use crate::comum::{AMBAR, VERMELHO};
use crate::nc::dias_de_data;
use crate::texto::{fx, tx, vx};

/// O que o arquivo cadastra.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cadastro {
    Postos,
    #[default]
    PlanoControle,
    PlanoInspecao,
    Instrumentos,
    /// As medições de um equipamento, nos lançamentos do plano de controle.
    Medicoes,
}

/// Um campo do cadastro: a chave do texto, se é obrigatório e os nomes de coluna que o
/// reconhecem (sem acento, maiúscula nem espaço).
#[derive(Clone, Copy, Debug)]
pub struct Campo {
    pub chave: &'static str,
    pub obrigatorio: bool,
    nomes: &'static [&'static str],
}

const fn c(chave: &'static str, obrigatorio: bool, nomes: &'static [&'static str]) -> Campo {
    Campo {
        chave,
        obrigatorio,
        nomes,
    }
}

const POSTO: Campo = c(
    "posto",
    true,
    &[
        "posto",
        "station",
        "workstation",
        "puesto",
        "poste",
        "postazione",
    ],
);
const POSTO_OPCIONAL: Campo = Campo {
    obrigatorio: false,
    ..POSTO
};
const DESCRICAO: Campo = c(
    "descricao",
    false,
    &["descricao", "description", "descripcion", "descrizione"],
);

const POSTOS: &[Campo] = &[
    c(
        "nome",
        true,
        &[
            "nome",
            "posto",
            "name",
            "station",
            "nombre",
            "puesto",
            "nom",
            "poste",
            "postazione",
        ],
    ),
    c(
        "area",
        false,
        &["area", "setor", "sector", "zone", "reparto"],
    ),
    DESCRICAO,
];

const CONTROLES: &[Campo] = &[
    POSTO,
    c(
        "caracteristica",
        true,
        &[
            "caracteristica",
            "characteristic",
            "caracteristique",
            "caratteristica",
        ],
    ),
    c("lie", false, &["lie", "lsl", "lei", "lsi", "lti"]),
    c("lse", false, &["lse", "usl", "les", "lss", "lts"]),
    c(
        "alvo",
        false,
        &["alvo", "target", "nominal", "objetivo", "cible", "nominale"],
    ),
    c(
        "unidade",
        false,
        &["unidade", "unit", "unidad", "unite", "unita"],
    ),
    c(
        "metodo",
        false,
        &[
            "metodo",
            "method",
            "instrumento",
            "methode",
            "metodoeinstrumento",
        ],
    ),
    c(
        "frequencia",
        false,
        &[
            "frequencia",
            "frequency",
            "frecuencia",
            "frequence",
            "frequenza",
        ],
    ),
    c(
        "intervalo_horas",
        false,
        &[
            "intervalo",
            "intervaloh",
            "intervalohoras",
            "interval",
            "intervalh",
            "intervalle",
            "intervallo",
        ],
    ),
    c(
        "tamanho_amostra",
        false,
        &[
            "amostra",
            "tamanhoamostra",
            "tamanhodaamostra",
            "sample",
            "samplesize",
            "muestra",
            "echantillon",
            "campione",
        ],
    ),
    c("carta", false, &["carta", "chart", "grafico", "carte"]),
    c(
        "reacao",
        false,
        &[
            "reacao",
            "reaction",
            "reaccion",
            "reazione",
            "planodereacao",
        ],
    ),
];

const INSPECOES: &[Campo] = &[
    POSTO,
    c(
        "o_que",
        true,
        &["oque", "what", "inspecao", "item", "que", "quoi", "cosa"],
    ),
    c("como", false, &["como", "how", "comment", "come"]),
    c("quando", false, &["quando", "when", "cuando", "quand"]),
    c(
        "quem",
        false,
        &["quem", "who", "quien", "qui", "chi", "responsavel"],
    ),
    c(
        "lote",
        false,
        &["lote", "lot", "lotto", "tamanhodolote", "lotsize"],
    ),
];

const INSTRUMENTOS_C: &[Campo] = &[
    c("codigo", true, &["codigo", "code", "codice", "tag"]),
    DESCRICAO,
    POSTO_OPCIONAL,
    c(
        "calibrado_em",
        false,
        &[
            "calibradoem",
            "calibrado",
            "calibracao",
            "ultimacalibracao",
            "calibration",
            "lastcalibration",
            "calibracion",
            "etalonnage",
            "taratura",
        ],
    ),
    c(
        "intervalo_calibracao",
        false,
        &[
            "intervalocalibracao",
            "intervalodecalibracao",
            "intervalo",
            "intervalodias",
            "calibrationinterval",
            "interval",
        ],
    ),
    c(
        "validade_msa",
        false,
        &["validademsa", "msa", "validadedomsa", "msavalidity"],
    ),
];

const MEDICOES_C: &[Campo] = &[
    POSTO_OPCIONAL,
    c(
        "caracteristica",
        true,
        &[
            "caracteristica",
            "characteristic",
            "caracteristique",
            "caratteristica",
        ],
    ),
    c(
        "data_hora",
        true,
        &[
            "quando",
            "data",
            "datahora",
            "dataehora",
            "date",
            "datetime",
            "timestamp",
            "fecha",
            "fechahora",
            "datetemps",
        ],
    ),
    c("hora", false, &["hora", "time", "heure", "ora"]),
    c(
        "valores",
        true,
        &[
            "valores",
            "valor",
            "medida",
            "medicao",
            "value",
            "values",
            "measurement",
            "valeur",
            "mesure",
            "valore",
            "misura",
        ],
    ),
    c(
        "lote",
        false,
        &[
            "lote",
            "lot",
            "lotto",
            "op",
            "ordem",
            "ordemdeproducao",
            "order",
        ],
    ),
];

impl Cadastro {
    pub const TODOS: [Cadastro; 5] = [
        Cadastro::PlanoControle,
        Cadastro::PlanoInspecao,
        Cadastro::Instrumentos,
        Cadastro::Postos,
        Cadastro::Medicoes,
    ];

    pub fn nome(self) -> &'static str {
        match self {
            Cadastro::Postos => tx("importar-postos"),
            Cadastro::PlanoControle => tx("importar-plano_controle"),
            Cadastro::PlanoInspecao => tx("importar-plano_inspecao"),
            Cadastro::Instrumentos => tx("importar-instrumentos"),
            Cadastro::Medicoes => tx("importar-medicoes"),
        }
    }

    pub fn campos(self) -> &'static [Campo] {
        match self {
            Cadastro::Postos => POSTOS,
            Cadastro::PlanoControle => CONTROLES,
            Cadastro::PlanoInspecao => INSPECOES,
            Cadastro::Instrumentos => INSTRUMENTOS_C,
            Cadastro::Medicoes => MEDICOES_C,
        }
    }

    fn usa_posto(self) -> bool {
        self != Cadastro::Postos
    }

    /// Pode criar o posto que falta (as medições só entram em linhas que existem).
    pub fn cria_postos(self) -> bool {
        !matches!(self, Cadastro::Postos | Cadastro::Medicoes)
    }
}

impl Campo {
    pub fn nome(&self) -> String {
        fx(&format!("importar-campo_{}", self.chave), &[])
    }
}

/// O arquivo lido: o cabeçalho e as linhas (sem as vazias), com o separador achado.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tabela {
    pub separador: char,
    pub cabecalho: Vec<String>,
    /// Cada linha com o número dela no arquivo (o cabeçalho é a 1).
    pub linhas: Vec<(usize, Vec<String>)>,
}

/// O texto do arquivo: UTF-8 (sem a marca do começo) ou, se não for, o código do Windows.
pub fn texto_de(bytes: &[u8]) -> String {
    let b = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(b) {
        Ok(t) => t.to_string(),
        Err(_) => b.iter().map(|&x| char::from(x)).collect(),
    }
}

/// Lê o CSV: o separador é o que mais aparece na primeira linha entre `;`, tabulação e `,`;
/// aspas protegem o separador e as quebras de linha, e `""` é uma aspa.
pub fn ler_csv(texto: &str) -> Tabela {
    let primeira = texto.lines().next().unwrap_or_default();
    let separador = [';', '\t', ',']
        .into_iter()
        .max_by_key(|s| (primeira.matches(*s).count(), *s == ';'))
        .filter(|s| primeira.contains(*s))
        .unwrap_or(';');
    let mut registros: Vec<(usize, Vec<String>)> = Vec::new();
    let mut atual: Vec<String> = Vec::new();
    let mut campo = String::new();
    let mut aspas = false;
    let mut linha = 1;
    let mut inicio = 1;
    let mut cs = texto.chars().peekable();
    while let Some(ch) = cs.next() {
        if aspas {
            match ch {
                '"' if cs.peek() == Some(&'"') => {
                    cs.next();
                    campo.push('"');
                }
                '"' => aspas = false,
                '\n' => {
                    linha += 1;
                    campo.push('\n');
                }
                '\r' => {}
                _ => campo.push(ch),
            }
            continue;
        }
        match ch {
            '"' if campo.trim().is_empty() => {
                campo.clear();
                aspas = true;
            }
            '\r' => {}
            '\n' => {
                atual.push(std::mem::take(&mut campo));
                registros.push((inicio, std::mem::take(&mut atual)));
                linha += 1;
                inicio = linha;
            }
            x if x == separador => atual.push(std::mem::take(&mut campo)),
            _ => campo.push(ch),
        }
    }
    if !campo.is_empty() || !atual.is_empty() {
        atual.push(campo);
        registros.push((inicio, atual));
    }
    let mut it = registros
        .into_iter()
        .filter(|(_, r)| r.iter().any(|x| !x.trim().is_empty()))
        .map(|(n, r)| (n, r.into_iter().map(|x| x.trim().to_string()).collect()));
    let cabecalho = it.next().map(|(_, r)| r).unwrap_or_default();
    Tabela {
        separador,
        cabecalho,
        linhas: it.collect(),
    }
}

/// O nome para comparar: sem acento, sem maiúscula e só com letras e números.
pub fn normalizar(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            x => x,
        })
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

/// A coluna de cada campo, pelo nome do cabeçalho (cada coluna vai a um campo só).
pub fn mapear(c: Cadastro, cabecalho: &[String]) -> Vec<Option<usize>> {
    let cab: Vec<String> = cabecalho.iter().map(|h| normalizar(h)).collect();
    let mut usadas: Vec<usize> = Vec::new();
    c.campos()
        .iter()
        .map(|f| {
            let i = cab
                .iter()
                .enumerate()
                .find(|(i, h)| !usadas.contains(i) && f.nomes.contains(&h.as_str()))
                .map(|(i, _)| i);
            if let Some(i) = i {
                usadas.push(i);
            }
            i
        })
        .collect()
}

/// Um número com ponto ou vírgula decimal; vazio: nenhum.
pub fn numero(s: &str) -> Result<Option<f64>, String> {
    let t = s.trim();
    if t.is_empty() {
        return Ok(None);
    }
    t.replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .map(Some)
        .ok_or_else(|| fx("importar-erro_numero", &[("v", vx(&t))]))
}

/// Um inteiro sem sinal; vazio: nenhum.
pub fn inteiro(s: &str) -> Result<Option<u64>, String> {
    let t = s.trim();
    if t.is_empty() {
        return Ok(None);
    }
    t.parse::<u64>()
        .map(Some)
        .map_err(|_| fx("importar-erro_inteiro", &[("v", vx(&t))]))
}

/// Uma data `AAAA-MM-DD` ou `DD/MM/AAAA`, em `AAAA-MM-DD`; vazio: vazio.
pub fn data(s: &str) -> Result<String, String> {
    let t = s.trim();
    if t.is_empty() {
        return Ok(String::new());
    }
    let d = match t.split('/').collect::<Vec<_>>()[..] {
        [d, m, a] if a.len() == 4 => format!("{a}-{m:0>2}-{d:0>2}"),
        _ => t.get(..10).unwrap_or(t).to_string(),
    };
    // A volta pelos dias recusa o dia que o mês não tem (31/02).
    dias_de_data(&d)
        .filter(|n| utsim_posto_ui::util::data_de_dias(*n) == d)
        .map(|_| d)
        .ok_or_else(|| fx("importar-erro_data", &[("v", vx(&t))]))
}

/// O que uma linha do arquivo vira.
#[derive(Clone, Debug, PartialEq)]
pub enum Registro {
    Posto(Posto),
    Controle(LinhaControle),
    Inspecao(LinhaInspecao),
    Instrumento(Instrumento),
    /// Os valores de uma linha do arquivo para a linha do plano (o lançamento ainda sem
    /// ordem nem autor) e o tamanho do subgrupo dos limites dela.
    Medicao(Lancamento, usize),
}

impl Registro {
    /// O nome da linha na prévia.
    pub fn rotulo(&self) -> String {
        match self {
            Registro::Posto(p) => p.nome.clone(),
            Registro::Controle(l) => l.caracteristica.clone(),
            Registro::Inspecao(l) => l.o_que.clone(),
            Registro::Instrumento(i) => i.codigo.clone(),
            Registro::Medicao(m, _) => format!(
                "{} · {} · {}",
                m.caracteristica,
                crate::datas::dt(&m.quando.get(..16).unwrap_or(&m.quando).replace('T', " ")),
                m.valores
                    .iter()
                    .map(|v| utsim_idiomas::marca_decimal(&v.to_string()))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        }
    }
}

/// Uma linha do arquivo depois de lida.
#[derive(Clone, Debug, PartialEq)]
pub struct Lida {
    /// O número da linha no arquivo.
    pub linha: usize,
    pub resultado: Result<Registro, String>,
    /// Já existe na unidade (o registro leva o id dela).
    pub atualiza: bool,
    /// O nome do posto que ainda não existe e será criado.
    pub posto_novo: Option<String>,
}

/// O que já está na unidade, para ligar os postos e achar o que atualizar.
#[derive(Clone, Debug, Default)]
pub struct Existentes {
    pub postos: Vec<Posto>,
    pub controle: Vec<LinhaControle>,
    pub inspecao: Vec<LinhaInspecao>,
    pub instrumentos: Vec<Instrumento>,
    pub limites: Vec<LimitesCongelados>,
    pub medicoes: Vec<Lancamento>,
}

impl Existentes {
    pub fn da_unidade(s: &Sessao) -> Existentes {
        let Some(u) = s.unidade.as_ref() else {
            return Existentes::default();
        };
        let e = u.estado();
        Existentes {
            postos: u.postos(),
            controle: e.lista(CONTROLE),
            inspecao: e.lista(INSPECAO),
            instrumentos: e.lista(INSTRUMENTOS),
            limites: crate::cep::TelaCep::congelados(s),
            medicoes: e.lista(MEDICOES),
        }
    }
}

fn chave(s: &str) -> String {
    s.trim().to_lowercase()
}

/// Lê as linhas da tabela como `c`, com a coluna de cada campo em `mapa`. Com
/// `criar_postos`, o posto que não existe é criado na importação; sem, é erro.
pub fn interpretar(
    c: Cadastro,
    tab: &Tabela,
    mapa: &[Option<usize>],
    ex: &Existentes,
    criar_postos: bool,
) -> Vec<Lida> {
    let campos = c.campos();
    let mut vistas: Vec<(String, usize)> = Vec::new();
    let v: Vec<Lida> = tab
        .linhas
        .iter()
        .map(|(n, r)| {
            let valor = |k: &str| -> Option<&str> {
                let i = campos.iter().position(|f| f.chave == k)?;
                mapa.get(i)
                    .copied()
                    .flatten()
                    .map(|col| r.get(col).map_or("", String::as_str))
            };
            let mut posto_novo = None;
            let resultado = (|| -> Result<(Registro, bool, String), String> {
                for (f, m) in campos.iter().zip(mapa) {
                    let v = m.and_then(|col| r.get(col)).map_or("", |x| x.trim());
                    if f.obrigatorio && v.is_empty() {
                        return Err(fx("importar-erro_falta", &[("c", vx(&f.nome()))]));
                    }
                }
                // O posto: pelo nome (ou pelo id) entre os cadastrados.
                let mut posto = String::new();
                if c.usa_posto()
                    && let Some(p) = valor("posto").map(str::trim).filter(|p| !p.is_empty())
                {
                    match ex
                        .postos
                        .iter()
                        .find(|x| chave(&x.nome) == chave(p) || x.id == p)
                    {
                        Some(x) => posto = x.id.clone(),
                        None if criar_postos && c.cria_postos() => {
                            posto_novo = Some(p.to_string());
                            posto = format!("novo:{}", chave(p));
                        }
                        None => return Err(fx("importar-erro_posto", &[("p", vx(&p))])),
                    }
                }
                let texto = |k: &str, atual: &mut String| {
                    if let Some(v) = valor(k) {
                        *atual = v.trim().to_string();
                    }
                };
                match c {
                    Cadastro::Postos => {
                        let nome = valor("nome").unwrap_or_default().trim().to_string();
                        let velho = ex.postos.iter().find(|x| chave(&x.nome) == chave(&nome));
                        let mut p = velho.cloned().unwrap_or_default();
                        p.nome = nome.clone();
                        texto("area", &mut p.area);
                        texto("descricao", &mut p.descricao);
                        Ok((Registro::Posto(p), velho.is_some(), chave(&nome)))
                    }
                    Cadastro::PlanoControle => {
                        let car = valor("caracteristica")
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        let velho = ex
                            .controle
                            .iter()
                            .find(|x| x.posto == posto && chave(&x.caracteristica) == chave(&car));
                        let mut l = velho.cloned().unwrap_or_else(|| LinhaControle {
                            carta: "imr".into(),
                            tamanho_amostra: 1,
                            ..LinhaControle::default()
                        });
                        l.posto = posto.clone();
                        l.caracteristica = car.clone();
                        for (k, alvo) in [
                            ("lie", &mut l.lie),
                            ("lse", &mut l.lse),
                            ("alvo", &mut l.alvo),
                        ] {
                            if let Some(v) = valor(k) {
                                *alvo = numero(v)?;
                            }
                        }
                        if let (Some(a), Some(b)) = (l.lie, l.lse)
                            && a > b
                        {
                            return Err(tx("importar-erro_lie_lse").into());
                        }
                        texto("unidade", &mut l.unidade);
                        texto("metodo", &mut l.metodo);
                        texto("frequencia", &mut l.frequencia);
                        texto("reacao", &mut l.reacao);
                        if let Some(v) = valor("intervalo_horas") {
                            l.intervalo_horas = numero(v)?;
                            if l.intervalo_horas.is_some_and(|h| h <= 0.0) {
                                return Err(fx("importar-erro_positivo", &[("v", vx(&v.trim()))]));
                            }
                        }
                        if let Some(v) = valor("tamanho_amostra")
                            && let Some(n) = inteiro(v)?
                        {
                            if n == 0 || n > 1000 {
                                return Err(fx("importar-erro_amostra", &[("v", vx(&n))]));
                            }
                            l.tamanho_amostra = n as u32;
                        }
                        if let Some(v) = valor("carta").map(|v| v.trim().to_lowercase())
                            && !v.is_empty()
                        {
                            let v = v.replace(['-', ' ', '/'], "");
                            if !carta_valida(&v) {
                                return Err(fx("importar-erro_carta", &[("v", vx(&v))]));
                            }
                            l.carta = v;
                        }
                        Ok((
                            Registro::Controle(l),
                            velho.is_some(),
                            format!("{posto}|{}", chave(&car)),
                        ))
                    }
                    Cadastro::PlanoInspecao => {
                        let o = valor("o_que").unwrap_or_default().trim().to_string();
                        let velho = ex
                            .inspecao
                            .iter()
                            .find(|x| x.posto == posto && chave(&x.o_que) == chave(&o));
                        let mut l = velho.cloned().unwrap_or_default();
                        l.posto = posto.clone();
                        l.o_que = o.clone();
                        texto("como", &mut l.como);
                        texto("quando", &mut l.quando);
                        texto("quem", &mut l.quem);
                        if let Some(v) = valor("lote") {
                            l.lote = inteiro(v)?;
                        }
                        Ok((
                            Registro::Inspecao(l),
                            velho.is_some(),
                            format!("{posto}|{}", chave(&o)),
                        ))
                    }
                    Cadastro::Instrumentos => {
                        let cod = valor("codigo").unwrap_or_default().trim().to_string();
                        let velho = ex
                            .instrumentos
                            .iter()
                            .find(|x| chave(&x.codigo) == chave(&cod));
                        let mut i = velho.cloned().unwrap_or_default();
                        i.codigo = cod.clone();
                        texto("descricao", &mut i.descricao);
                        if valor("posto").is_some() {
                            i.posto = posto.clone();
                        }
                        if let Some(v) = valor("calibrado_em") {
                            i.calibrado_em = data(v)?;
                        }
                        for (k, alvo) in [
                            ("intervalo_calibracao", &mut i.intervalo_calibracao),
                            ("validade_msa", &mut i.validade_msa),
                        ] {
                            if let Some(v) = valor(k)
                                && let Some(n) = inteiro(v)?
                            {
                                if n == 0 || n > 36_500 {
                                    return Err(fx("importar-erro_positivo", &[("v", vx(&n))]));
                                }
                                *alvo = n as u32;
                            }
                        }
                        Ok((Registro::Instrumento(i), velho.is_some(), chave(&cod)))
                    }
                    Cadastro::Medicoes => {
                        let car = valor("caracteristica")
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        let candidatas: Vec<&LinhaControle> = ex
                            .controle
                            .iter()
                            .filter(|l| {
                                chave(&l.caracteristica) == chave(&car)
                                    && (posto.is_empty() || l.posto == posto)
                            })
                            .collect();
                        let l = match candidatas[..] {
                            [l] => l,
                            [] => {
                                return Err(fx("importar-erro_sem_linha", &[("c", vx(&car))]));
                            }
                            _ => {
                                return Err(fx("importar-erro_varias_linhas", &[("c", vx(&car))]));
                            }
                        };
                        let reg = utsim_qualidade_core::coleta::limites_da_linha(
                            l,
                            &ex.postos,
                            &ex.limites,
                        )
                        .ok_or_else(|| fx("coleta-sem_limites", &[("c", vx(&l.caracteristica))]))?;
                        let tam = tamanho(&reg.limites)
                            .ok_or_else(|| tx("coleta-carta_por_atributos").to_string())?;
                        let quando = quando(
                            valor("data_hora").unwrap_or_default(),
                            valor("hora").unwrap_or_default(),
                        )?;
                        let valores = crate::coleta::ler_valores(
                            &valor("valores").unwrap_or_default().replace('|', " "),
                        )?;
                        let m = Lancamento {
                            linha: l.id.clone(),
                            caracteristica: l.caracteristica.clone(),
                            objeto: reg.objeto.clone(),
                            quando,
                            valores,
                            lote: valor("lote").unwrap_or_default().trim().to_string(),
                            ..Lancamento::default()
                        };
                        // As linhas de medição se repetem de propósito: a chave é a linha.
                        Ok((Registro::Medicao(m, tam), false, format!("#{n}")))
                    }
                }
            })();
            match resultado {
                Ok((reg, atualiza, k)) => {
                    if let Some((_, antes)) = vistas.iter().find(|(x, _)| *x == k) {
                        return Lida {
                            linha: *n,
                            resultado: Err(fx("importar-erro_repetida", &[("n", vx(antes))])),
                            atualiza: false,
                            posto_novo: None,
                        };
                    }
                    vistas.push((k, *n));
                    Lida {
                        linha: *n,
                        resultado: Ok(reg),
                        atualiza,
                        posto_novo,
                    }
                }
                Err(e) => Lida {
                    linha: *n,
                    resultado: Err(e),
                    atualiza: false,
                    posto_novo: None,
                },
            }
        })
        .collect();
    if c == Cadastro::Medicoes {
        agrupar(v, ex)
    } else {
        v
    }
}

/// O momento de uma medição em `AAAA-MM-DDTHH:MM:SSZ`: a data (`AAAA-MM-DD` ou
/// `DD/MM/AAAA`, com a hora junto ou não) e a hora à parte, se houver. Sem hora, 00:00.
pub fn quando(data_hora: &str, hora: &str) -> Result<String, String> {
    let t = data_hora.trim();
    let (d, mut h) = match t.split_once(['T', ' ']) {
        Some((d, h)) => (d, h.trim().trim_end_matches('Z').to_string()),
        None => (t, String::new()),
    };
    if !hora.trim().is_empty() {
        h = hora.trim().to_string();
    }
    let d = data(d)?;
    if h.is_empty() {
        return Ok(format!("{d}T00:00:00Z"));
    }
    let p: Vec<&str> = h.split(':').collect();
    let num = |i: usize, max: u32| -> Option<u32> {
        match p.get(i) {
            None if i == 2 => Some(0),
            Some(x) => x.trim().parse::<u32>().ok().filter(|v| *v < max),
            None => None,
        }
    };
    match (p.len(), num(0, 24), num(1, 60), num(2, 60)) {
        (2 | 3, Some(hh), Some(mm), Some(ss)) => Ok(format!("{d}T{hh:02}:{mm:02}:{ss:02}Z")),
        _ => Err(fx("importar-erro_hora", &[("v", vx(&h))])),
    }
}

/// As medições lidas viram lançamentos por linha do plano, momento e lote. Cada
/// lançamento tem de fechar subgrupos inteiros; o que já foi lançado igual (a mesma linha,
/// momento e valores) não entra de novo.
fn agrupar(mut v: Vec<Lida>, ex: &Existentes) -> Vec<Lida> {
    let chave_de = |m: &Lancamento| format!("{}|{}|{}", m.linha, m.quando, m.lote);
    let mut grupos: Vec<(String, usize, Vec<f64>, Vec<usize>)> = Vec::new();
    for (i, l) in v.iter().enumerate() {
        if let Ok(Registro::Medicao(m, n)) = &l.resultado {
            let k = chave_de(m);
            match grupos.iter_mut().find(|g| g.0 == k) {
                Some(g) => {
                    g.2.extend(&m.valores);
                    g.3.push(i);
                }
                None => grupos.push((k, *n, m.valores.clone(), vec![i])),
            }
        }
    }
    for (k, n, valores, idx) in grupos {
        let Ok(Registro::Medicao(m, _)) = &v[idx[0]].resultado else {
            continue;
        };
        let erro =
            if ex.medicoes.iter().any(|x| {
                chave_de(x) == k && x.valores.len() == valores.len() && x.valores == valores
            }) {
                Some(fx(
                    "importar-erro_ja_lancado",
                    &[(
                        "q",
                        vx(&crate::datas::dt(
                            &m.quando.replace('T', " ").replace('Z', ""),
                        )),
                    )],
                ))
            } else if !valores.len().is_multiple_of(n) {
                Some(fx(
                    "importar-erro_subgrupo",
                    &[
                        (
                            "q",
                            vx(&crate::datas::dt(
                                &m.quando.replace('T', " ").replace('Z', ""),
                            )),
                        ),
                        ("v", vx(&valores.len())),
                        ("n", vx(&n)),
                    ],
                ))
            } else {
                None
            };
        if let Some(e) = erro {
            for i in idx {
                v[i].resultado = Err(e.clone());
            }
        }
    }
    v
}

/// O que a importação fez.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resumo {
    pub incluidos: usize,
    pub atualizados: usize,
    pub postos_criados: usize,
    pub com_erro: usize,
}

impl Resumo {
    pub fn de(lidas: &[Lida]) -> Resumo {
        let mut postos: Vec<String> = Vec::new();
        let mut r = Resumo::default();
        for l in lidas {
            match &l.resultado {
                Err(_) => r.com_erro += 1,
                Ok(_) if l.atualiza => r.atualizados += 1,
                Ok(_) => r.incluidos += 1,
            }
            if let Some(p) = &l.posto_novo
                && l.resultado.is_ok()
                && !postos.contains(&chave(p))
            {
                postos.push(chave(p));
            }
        }
        r.postos_criados = postos.len();
        r
    }

    pub fn texto(&self) -> String {
        fx(
            "importar-resumo",
            &[
                ("i", vx(&self.incluidos)),
                ("a", vx(&self.atualizados)),
                ("p", vx(&self.postos_criados)),
                ("e", vx(&self.com_erro)),
            ],
        )
    }
}

/// Grava as linhas que passaram (os postos novos primeiro). Devolve o que fez.
pub fn importar(s: &mut Sessao, lidas: &[Lida]) -> Result<Resumo, String> {
    let resumo = Resumo::de(lidas);
    let Some(u) = s.unidade.as_mut() else {
        return Err(tx("importar-sem_unidade").into());
    };
    let mut novos: Vec<(String, String)> = Vec::new();
    for l in lidas.iter().filter(|l| l.resultado.is_ok()) {
        if let Some(p) = &l.posto_novo
            && !novos
                .iter()
                .any(|(k, _)| *k == format!("novo:{}", chave(p)))
        {
            let id = u
                .gravar_posto(&Posto {
                    nome: p.clone(),
                    ..Posto::default()
                })
                .map_err(|e| e.to_string())?;
            novos.push((format!("novo:{}", chave(p)), id));
        }
    }
    let id_do = |p: &str| {
        novos
            .iter()
            .find(|(k, _)| k == p)
            .map_or_else(|| p.to_string(), |(_, id)| id.clone())
    };
    for l in lidas {
        let Ok(r) = &l.resultado else {
            continue;
        };
        let res = match r.clone() {
            Registro::Posto(p) => u.gravar_posto(&p).map(|_| ()),
            Registro::Controle(mut x) => {
                x.posto = id_do(&x.posto);
                let id = x.id.clone();
                u.gravar(CONTROLE, &id, &x).map(|_| ())
            }
            Registro::Inspecao(mut x) => {
                x.posto = id_do(&x.posto);
                let id = x.id.clone();
                u.gravar(INSPECAO, &id, &x).map(|_| ())
            }
            Registro::Instrumento(mut x) => {
                x.posto = id_do(&x.posto);
                let id = x.id.clone();
                u.gravar(INSTRUMENTOS, &id, &x).map(|_| ())
            }
            // As medições vão juntas, depois.
            Registro::Medicao(..) => Ok(()),
        };
        res.map_err(|e| e.to_string())?;
    }
    // As medições: um lançamento por linha do plano, momento e lote, na ordem do arquivo.
    let mut lancs: Vec<Lancamento> = Vec::new();
    for l in lidas {
        if let Ok(Registro::Medicao(m, _)) = &l.resultado {
            match lancs
                .iter_mut()
                .find(|x| x.linha == m.linha && x.quando == m.quando && x.lote == m.lote)
            {
                Some(x) => x.valores.extend(&m.valores),
                None => lancs.push(m.clone()),
            }
        }
    }
    if !lancs.is_empty() {
        let mut ordem: Vec<(String, usize)> = Vec::new();
        let ja: Vec<Lancamento> = u.estado().lista(MEDICOES);
        for mut x in lancs {
            let k = match ordem.iter_mut().find(|(l, _)| *l == x.linha) {
                Some((_, k)) => k,
                None => {
                    let n = ja.iter().filter(|y| y.linha == x.linha).count();
                    ordem.push((x.linha.clone(), n));
                    &mut ordem.last_mut().unwrap().1
                }
            };
            *k += 1;
            x.ordem = *k;
            x.autor = u.autor().to_string();
            u.gravar(MEDICOES, "", &x).map_err(|e| e.to_string())?;
        }
    }
    s.avisar(resumo.texto());
    s.mudou();
    Ok(resumo)
}

/// A fase II das linhas do plano que receberam medições, com os cartões dos subgrupos
/// desde a primeira medição importada de cada uma.
pub fn reavaliar(s: &Sessao, lidas: &[Lida]) -> Vec<Resultado> {
    let mut desde: Vec<(String, String)> = Vec::new();
    for l in lidas {
        if let Ok(Registro::Medicao(m, _)) = &l.resultado {
            match desde.iter_mut().find(|(x, _)| *x == m.linha) {
                Some((_, q)) if m.quando < *q => *q = m.quando.clone(),
                Some(_) => {}
                None => desde.push((m.linha.clone(), m.quando.clone())),
            }
        }
    }
    let linhas = crate::cep::TelaCep::linhas(s);
    desde
        .iter()
        .filter_map(|(id, q)| {
            let l = linhas.iter().find(|l| l.id == *id)?;
            crate::coleta::fase2_desde(s, l, q).ok()
        })
        .collect()
}

/// A tela de importação.
#[derive(Default)]
pub struct TelaImportar {
    pub cadastro: Cadastro,
    pub arquivo: String,
    pub tabela: Option<Tabela>,
    pub mapa: Vec<Option<usize>>,
    /// Cria os postos que o arquivo cita e não existem.
    pub manter_postos: bool,
    /// O que a última importação fez.
    pub feito: Option<Resumo>,
    /// A fase II das linhas que receberam medições na última importação.
    pub resultados: Vec<Resultado>,
    /// Pediu para ver a carta de uma linha no CEP.
    pub para_o_cep: Option<Resultado>,
}

impl TelaImportar {
    /// Lê o arquivo escolhido e liga as colunas aos campos.
    pub fn ler(&mut self, s: &mut Sessao) -> bool {
        let c = self.arquivo.trim();
        match std::fs::read(c) {
            Ok(b) => {
                self.carregar(&texto_de(&b));
                true
            }
            Err(e) => {
                s.falhar(format!("{c}: {e}"));
                false
            }
        }
    }

    /// Usa `texto` como o arquivo.
    pub fn carregar(&mut self, texto: &str) {
        let t = ler_csv(texto);
        self.mapa = mapear(self.cadastro, &t.cabecalho);
        self.tabela = Some(t);
        self.feito = None;
        self.resultados.clear();
    }

    /// Cria os postos que faltam (o contrário de `manter_postos`, que de saída é falso).
    pub fn criar_postos(&self) -> bool {
        !self.manter_postos
    }

    pub fn lidas(&self, s: &Sessao) -> Vec<Lida> {
        match &self.tabela {
            Some(t) => interpretar(
                self.cadastro,
                t,
                &self.mapa,
                &Existentes::da_unidade(s),
                self.criar_postos(),
            ),
            None => Vec::new(),
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        if s.unidade.is_none() {
            return;
        }
        crate::comum::cabecalho(ui, tx("importar-titulo"), tx("importar-explicacao"), None);
        ui.horizontal(|ui| {
            ui.label(tx("importar-cadastro"));
            egui::ComboBox::from_id_salt("importar_cadastro")
                .selected_text(self.cadastro.nome())
                .show_ui(ui, |ui| {
                    for c in Cadastro::TODOS {
                        if ui.selectable_label(self.cadastro == c, c.nome()).clicked() {
                            self.cadastro = c;
                            if let Some(t) = &self.tabela {
                                self.mapa = mapear(c, &t.cabecalho);
                            }
                            self.feito = None;
                        }
                    }
                });
        });
        let colunas: Vec<String> = self.cadastro.campos().iter().map(Campo::nome).collect();
        ui.weak(fx("importar-colunas", &[("c", vx(&colunas.join("; ")))]));
        let mut ler = false;
        ui.horizontal(|ui| {
            use utsim_ui_tema::arquivos::{self, Tipo};
            ui.label(tx("importar-arquivo"));
            arquivos::campo(
                ui,
                &mut self.arquivo,
                Tipo::Abrir,
                tx("importar-escolha"),
                &[arquivos::CSV],
                360.0,
            );
            ler = ui
                .add_enabled(
                    !self.arquivo.trim().is_empty(),
                    egui::Button::new(tx("importar-ler")),
                )
                .clicked();
        });
        if ler {
            self.ler(s);
        }
        if let Some(r) = &self.feito {
            ui.label(egui::RichText::new(r.texto()).strong());
        }
        self.resultados_ui(ui);
        let Some(tab) = self.tabela.clone() else {
            return;
        };
        ui.weak(fx(
            "importar-lido",
            &[
                ("n", vx(&tab.linhas.len())),
                ("c", vx(&tab.cabecalho.len())),
                (
                    "s",
                    vx(&match tab.separador {
                        '\t' => "TAB".to_string(),
                        x => x.to_string(),
                    }),
                ),
            ],
        ));
        ui.add_space(6.0);

        // As colunas.
        ui.strong(tx("importar-colunas_do_arquivo"));
        egui::Grid::new("importar_mapa")
            .striped(true)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                for (k, f) in self.cadastro.campos().iter().enumerate() {
                    if f.obrigatorio {
                        ui.label(format!("{} *", f.nome()));
                    } else {
                        ui.label(f.nome());
                    }
                    let atual = self
                        .mapa
                        .get(k)
                        .copied()
                        .flatten()
                        .and_then(|i| tab.cabecalho.get(i).cloned())
                        .unwrap_or_else(|| "–".into());
                    egui::ComboBox::from_id_salt(("importar_col", k))
                        .selected_text(atual)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(self.mapa[k].is_none(), "–").clicked() {
                                self.mapa[k] = None;
                            }
                            for (i, h) in tab.cabecalho.iter().enumerate() {
                                if ui.selectable_label(self.mapa[k] == Some(i), h).clicked() {
                                    self.mapa[k] = Some(i);
                                }
                            }
                        });
                    ui.end_row();
                }
            });
        if self.cadastro.cria_postos() {
            let mut criar = self.criar_postos();
            if ui
                .checkbox(&mut criar, tx("importar-criar_postos"))
                .changed()
            {
                self.manter_postos = !criar;
            }
        }
        ui.add_space(6.0);

        // A prévia.
        let lidas = self.lidas(s);
        let r = Resumo::de(&lidas);
        ui.horizontal(|ui| {
            ui.strong(tx("importar-previa"));
            ui.label(r.texto());
        });
        let mut importar_agora = false;
        let validas = r.incluidos + r.atualizados;
        if ui
            .add_enabled(
                validas > 0,
                egui::Button::new(fx("importar-importar", &[("n", vx(&validas))])),
            )
            .clicked()
        {
            importar_agora = true;
        }
        egui::Grid::new("importar_previa")
            .striped(true)
            .spacing([14.0, 3.0])
            .show(ui, |ui| {
                for c in [
                    tx("importar-col_linha"),
                    tx("importar-col_registro"),
                    tx("importar-col_situacao"),
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for l in lidas.iter().take(200) {
                    ui.label(l.linha.to_string());
                    match &l.resultado {
                        Ok(reg) => {
                            ui.label(reg.rotulo());
                            let mut t = if l.atualiza {
                                tx("importar-atualiza").to_string()
                            } else {
                                tx("importar-nova").to_string()
                            };
                            if let Some(p) = &l.posto_novo {
                                t = format!("{t} · {}", fx("importar-posto_novo", &[("p", vx(p))]));
                            }
                            if l.posto_novo.is_some() {
                                ui.colored_label(AMBAR, t);
                            } else {
                                ui.label(t);
                            }
                        }
                        Err(e) => {
                            ui.label("");
                            ui.colored_label(VERMELHO, e);
                        }
                    }
                    ui.end_row();
                }
            });
        if lidas.len() > 200 {
            ui.weak(fx("importar-mais", &[("n", vx(&(lidas.len() - 200)))]));
        }
        if importar_agora {
            match importar(s, &lidas) {
                Ok(r) => {
                    self.feito = Some(r);
                    self.tabela = None;
                    self.resultados = reavaliar(s, &lidas);
                }
                Err(e) => s.falhar(e),
            }
        }
    }
}

impl TelaImportar {
    /// O CEP das linhas que receberam medições: os subgrupos novos e os sinais.
    fn resultados_ui(&mut self, ui: &mut egui::Ui) {
        let mut ver = None;
        for (k, r) in self.resultados.iter().enumerate() {
            ui.horizontal(|ui| {
                let t = fx(
                    "importar-cep_da_linha",
                    &[
                        ("c", vx(&r.caracteristica)),
                        ("s", vx(&(r.novos.end() + 1 - r.novos.start()))),
                        ("n", vx(&r.cartoes.len())),
                    ],
                );
                if r.cartoes.is_empty() {
                    ui.label(t);
                } else {
                    ui.colored_label(VERMELHO, t);
                }
                if ui.small_button(tx("importar-ver_no_cep")).clicked() {
                    ver = Some(k);
                }
            });
            for c in &r.cartoes {
                ui.weak(fx(
                    "cep-subgrupo_regra",
                    &[
                        ("subgrupo", vx(&c.subgrupo)),
                        ("painel", vx(&c.painel)),
                        ("regra", vx(&c.regra)),
                    ],
                ));
                if let Some(t) = crate::coleta::texto_suspeitos(r, c.subgrupo) {
                    ui.weak(t);
                }
            }
        }
        if let Some(k) = ver {
            self.para_o_cep = Some(self.resultados[k].clone());
        }
    }
}
