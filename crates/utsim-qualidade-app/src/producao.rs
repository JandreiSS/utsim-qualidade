//! A produção da unidade, apontada por posto e por dia (ou turno): as peças produzidas e,
//! delas, as refugadas e as retrabalhadas. Com ela as perdas viram taxa: o PPM interno
//! (peças com defeito por milhão produzido), o refugo e o retrabalho em % e o rendimento de
//! primeira passada (FPY). A tela mostra as taxas do período, por posto, e o painel compara
//! o período com o anterior.
//!
//! A produção também é lida das gravações do gêmeo que a unidade lista (coleção
//! [`GRAVACOES`]): as peças de cada nó por dia, com o selo Real, sem gravar nada em
//! [`COLECAO`]. Num posto e dia que a linha mediu, o gêmeo vale e os apontamentos à mão
//! daquele posto e dia ficam de fora da soma ([`da_linha`]).

use eframe::egui;
use serde::{Deserialize, Serialize};
use utsim_gemeo::Recording;
use utsim_posto::Posto;
use utsim_posto_ui::{Sessao, util};

use crate::comum::AMBAR;
use crate::nc::{Periodo, dias_de_data, limites_do_periodo, texto_periodo};
use crate::painel::EstadoPainel;
use crate::texto::{fx, tx, vx};

/// Coleção dos apontamentos na unidade.
pub const COLECAO: &str = "producao";

/// Um apontamento: o que um posto produziu num dia (ou turno).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Apontamento {
    #[serde(default)]
    pub id: String,
    /// `AAAA-MM-DD`.
    pub data: String,
    /// O posto (id na unidade).
    #[serde(default)]
    pub posto: String,
    /// O turno, quando a unidade aponta por turno.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub turno: String,
    /// Todas as peças que saíram do posto, boas e ruins.
    pub produzidas: u32,
    /// Das produzidas, as refugadas.
    #[serde(default)]
    pub refugo: u32,
    /// Das produzidas, as retrabalhadas.
    #[serde(default)]
    pub retrabalho: u32,
    /// Lido da gravação do gêmeo (selo Real); nunca é gravado.
    #[serde(skip)]
    pub real: bool,
}

/// Coleção das gravações do gêmeo de onde a produção é lida.
pub const GRAVACOES: &str = "producao_gemeo";

/// Uma gravação do gêmeo de onde a produção é lida.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GravacaoProducao {
    #[serde(default)]
    pub id: String,
    /// A pasta da sessão, a pasta das sessões (vale a mais recente) ou um `.jsonl`;
    /// relativa à pasta da unidade ou absoluta.
    pub caminho: String,
}

/// O que se leu de uma gravação.
#[derive(Clone, Debug, PartialEq)]
pub struct Lida {
    /// A pasta da sessão lida.
    pub sessao: String,
    /// Um por nó e dia, com o selo Real.
    pub apontamentos: Vec<Apontamento>,
    /// Os nós sem posto ligado na unidade.
    pub nos_sem_posto: Vec<String>,
    /// A sessão ainda está sendo gravada.
    pub em_gravacao: bool,
    /// O relógio da última leitura gravada.
    pub ultima: Option<u64>,
}

/// Uma gravação e o resultado da leitura.
#[derive(Clone, Debug, PartialEq)]
pub struct Leitura {
    pub gravacao: GravacaoProducao,
    pub resultado: Result<Lida, String>,
}

/// A soma de apontamentos, com as taxas.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Taxas {
    pub produzidas: u32,
    pub refugo: u32,
    pub retrabalho: u32,
}

impl Taxas {
    fn fracao(&self, n: u32) -> Option<f64> {
        (self.produzidas > 0).then(|| f64::from(n) / f64::from(self.produzidas))
    }

    /// Peças com defeito (refugo e retrabalho) por milhão produzido.
    pub fn ppm(&self) -> Option<f64> {
        self.fracao(self.refugo + self.retrabalho).map(|f| f * 1e6)
    }

    /// O refugo em %.
    pub fn refugo_pct(&self) -> Option<f64> {
        self.fracao(self.refugo).map(|f| f * 100.0)
    }

    /// O retrabalho em %.
    pub fn retrabalho_pct(&self) -> Option<f64> {
        self.fracao(self.retrabalho).map(|f| f * 100.0)
    }

    /// O rendimento de primeira passada em %: as peças boas sem retrabalho.
    pub fn fpy(&self) -> Option<f64> {
        self.fracao(
            self.produzidas
                .saturating_sub(self.refugo + self.retrabalho),
        )
        .map(|f| f * 100.0)
    }

    fn somar(&mut self, a: &Apontamento) {
        self.produzidas += a.produzidas;
        self.refugo += a.refugo;
        self.retrabalho += a.retrabalho;
    }
}

fn no_intervalo(data: &str, de: &str, ate: &str) -> bool {
    !data.is_empty() && (de.is_empty() || data >= de) && (ate.is_empty() || data <= ate)
}

/// A soma dos apontamentos com data em `[de, ate]` (inclusivos; vazio fica aberto).
pub fn somar(aps: &[Apontamento], de: &str, ate: &str) -> Taxas {
    let mut t = Taxas::default();
    for a in aps.iter().filter(|a| no_intervalo(&a.data, de, ate)) {
        t.somar(a);
    }
    t
}

/// As taxas por posto no período, do maior PPM para o menor (sem produção por último).
pub fn por_posto(aps: &[Apontamento], de: &str, ate: &str) -> Vec<(String, Taxas)> {
    let mut v: Vec<(String, Taxas)> = Vec::new();
    for a in aps.iter().filter(|a| no_intervalo(&a.data, de, ate)) {
        match v.iter_mut().find(|(p, _)| p == &a.posto) {
            Some((_, t)) => t.somar(a),
            None => {
                let mut t = Taxas::default();
                t.somar(a);
                v.push((a.posto.clone(), t));
            }
        }
    }
    v.sort_by(|a, b| {
        b.1.ppm()
            .unwrap_or(-1.0)
            .total_cmp(&a.1.ppm().unwrap_or(-1.0))
            .then(a.0.cmp(&b.0))
    });
    v
}

/// Os apontamentos da unidade, do mais recente para o mais antigo.
pub fn da_unidade(s: &Sessao) -> Vec<Apontamento> {
    let mut v: Vec<Apontamento> = s
        .unidade
        .as_ref()
        .map(|u| u.estado().lista(COLECAO))
        .unwrap_or_default();
    v.sort_by(|a, b| {
        b.data
            .cmp(&a.data)
            .then(a.posto.cmp(&b.posto))
            .then(a.turno.cmp(&b.turno))
    });
    v
}

/// As gravações do gêmeo da unidade, por caminho.
pub fn gravacoes(s: &Sessao) -> Vec<GravacaoProducao> {
    let mut v: Vec<GravacaoProducao> = s
        .unidade
        .as_ref()
        .map(|u| u.estado().lista(GRAVACOES))
        .unwrap_or_default();
    v.sort_by(|a, b| a.caminho.cmp(&b.caminho));
    v
}

/// O caminho de uma gravação: relativo à pasta da unidade, ou absoluto.
pub fn caminho_da_gravacao(s: &Sessao, caminho: &str) -> std::path::PathBuf {
    let p = std::path::PathBuf::from(caminho.trim());
    match s.unidade.as_ref() {
        Some(u) if p.is_relative() => u.raiz().join(p),
        _ => p,
    }
}

/// O tamanho e a hora dos arquivos da gravação: muda quando o gêmeo grava mais.
pub(crate) fn marca(p: &std::path::Path) -> Option<(u64, std::time::SystemTime)> {
    let pasta = if p.is_file() {
        return std::fs::metadata(p)
            .ok()
            .map(|m| (m.len(), m.modified().unwrap_or(std::time::UNIX_EPOCH)));
    } else {
        utsim_gemeo::record::sessions(p).ok()?.pop()?
    };
    let mut tam = 0;
    let mut hora = std::time::UNIX_EPOCH;
    for e in std::fs::read_dir(&pasta).ok()?.flatten() {
        if let Ok(m) = e.metadata() {
            tam += m.len();
            hora = hora.max(m.modified().unwrap_or(std::time::UNIX_EPOCH));
        }
    }
    Some((tam, hora))
}

type Cache = std::collections::HashMap<
    (std::path::PathBuf, Vec<String>),
    ((u64, std::time::SystemTime), Result<Lida, String>),
>;

/// As leituras guardadas: a gravação só é lida de novo quando os arquivos mudam.
static LIDAS: std::sync::Mutex<Option<Cache>> = std::sync::Mutex::new(None);

/// Lê uma gravação (ou a pega da memória, se os arquivos não mudaram).
fn ler(p: &std::path::Path, postos: &[Posto]) -> Result<Lida, String> {
    let Some(m) = marca(p) else {
        return Err(fx("producao-gravacao_nao_encontrada", &[]));
    };
    let chave_postos: Vec<String> = postos
        .iter()
        .map(|x| format!("{}|{:?}|{:?}", x.id, x.objeto, x.modelo))
        .collect();
    let chave = (p.to_path_buf(), chave_postos);
    let mut cache = LIDAS.lock().unwrap_or_else(|e| e.into_inner());
    let cache = cache.get_or_insert_with(Cache::new);
    if let Some((mm, r)) = cache.get(&chave)
        && *mm == m
    {
        return r.clone();
    }
    let r = Recording::open(p)
        .map_err(|e| e.to_string())
        .and_then(|rec| {
            let (apontamentos, nos_sem_posto) = crate::gemeo::producao(&rec, postos)?;
            Ok(Lida {
                sessao: rec
                    .session
                    .file_name()
                    .map_or(String::new(), |n| n.to_string_lossy().to_string()),
                apontamentos,
                nos_sem_posto,
                em_gravacao: rec.truncated,
                ultima: rec.observations().map(|o| o.wall_ms).max(),
            })
        });
    cache.insert(chave, (m, r.clone()));
    r
}

/// Cada gravação da unidade e o que se leu dela.
pub fn leituras(s: &Sessao) -> Vec<Leitura> {
    let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
    gravacoes(s)
        .into_iter()
        .map(|g| {
            let resultado = ler(&caminho_da_gravacao(s, &g.caminho), &postos);
            Leitura {
                gravacao: g,
                resultado,
            }
        })
        .collect()
}

/// Os apontamentos à mão e os lidos do gêmeo juntos: num posto e dia que o gêmeo mediu, os
/// apontamentos à mão daquele posto e dia saem. Do mais recente para o mais antigo.
pub fn mesclar(manuais: Vec<Apontamento>, lidos: Vec<Apontamento>) -> Vec<Apontamento> {
    let medidos: std::collections::BTreeSet<(String, String)> = lidos
        .iter()
        .map(|a| (a.posto.clone(), a.data.clone()))
        .collect();
    let mut v: Vec<Apontamento> = manuais
        .into_iter()
        .filter(|a| !medidos.contains(&(a.posto.clone(), a.data.clone())))
        .chain(lidos)
        .collect();
    v.sort_by(|a, b| {
        b.data
            .cmp(&a.data)
            .then(a.posto.cmp(&b.posto))
            .then(a.turno.cmp(&b.turno))
    });
    v
}

/// A produção da linha: a apontada à mão e a lida das gravações do gêmeo ([`mesclar`]).
pub fn da_linha(s: &Sessao) -> Vec<Apontamento> {
    let lidos: Vec<Apontamento> = leituras(s)
        .into_iter()
        .filter_map(|l| l.resultado.ok())
        .flat_map(|l| l.apontamentos)
        .collect();
    mesclar(da_unidade(s), lidos)
}

/// O PPM com o separador de milhar da língua, sem casas.
pub fn texto_ppm(v: Option<f64>) -> String {
    v.map_or_else(|| "–".into(), |x| milhar(x.round() as u64))
}

/// Um % com uma casa e a marca decimal da língua.
pub fn texto_pct(v: Option<f64>) -> String {
    v.map_or_else(
        || "–".into(),
        |x| utsim_idiomas::marca_decimal(&format!("{:.1}", x + 0.0)) + " %",
    )
}

/// Um inteiro com o separador de milhar da língua (o ponto onde a vírgula é decimal).
pub fn milhar(n: u64) -> String {
    let sep = if utsim_idiomas::marca_decimal("0.5") == "0,5" {
        '.'
    } else {
        ','
    };
    let t = n.to_string();
    let mut s = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i).is_multiple_of(3) {
            s.push(sep);
        }
        s.push(c);
    }
    s
}

fn nome_do_posto(postos: &[Posto], id: &str) -> String {
    if id.is_empty() {
        return tx("producao-sem_posto").to_string();
    }
    postos
        .iter()
        .find(|p| p.id == id)
        .map_or_else(|| id.to_string(), |p| p.nome.clone())
}

pub struct TelaProducao {
    /// O apontamento no formulário (id vazio: novo).
    pub novo: Apontamento,
    /// O período das taxas (este mês, de saída).
    pub periodo: EstadoPainel,
    /// O caminho da gravação do gêmeo a acrescentar.
    pub nova_gravacao: String,
    /// As peças de cada gravação na última vez que a tela abriu.
    vistas: std::collections::BTreeMap<std::path::PathBuf, u32>,
    /// O que as gravações tinham de novo ao abrir a tela.
    pub novidade: Option<String>,
}

impl Default for TelaProducao {
    fn default() -> Self {
        Self {
            novo: Apontamento::default(),
            periodo: EstadoPainel {
                periodo: Periodo::Mes,
                ..EstadoPainel::default()
            },
            nova_gravacao: String::new(),
            vistas: Default::default(),
            novidade: None,
        }
    }
}

impl TelaProducao {
    /// Grava o apontamento do formulário (sem data, vale hoje). Devolve se gravou.
    pub fn gravar(&mut self, s: &mut Sessao) -> bool {
        let a = &mut self.novo;
        if a.data.trim().is_empty() {
            a.data = util::hoje();
        }
        a.data = a.data.trim().to_string();
        if dias_de_data(&a.data).is_none() {
            s.falhar(tx("producao-data_invalida"));
            return false;
        }
        if a.produzidas == 0 {
            s.falhar(tx("producao-informe_produzidas"));
            return false;
        }
        if a.refugo + a.retrabalho > a.produzidas {
            s.falhar(tx("producao-perdas_acima"));
            return false;
        }
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let a = self.novo.clone();
        let r = u.gravar(COLECAO, &a.id, &a).map(|_| ());
        let ok = r.is_ok();
        s.resultado(r, tx("producao-gravado"));
        if ok {
            // O próximo apontamento começa no mesmo dia e posto.
            self.novo = Apontamento {
                data: a.data,
                posto: a.posto,
                ..Apontamento::default()
            };
        }
        ok
    }

    /// Remove da unidade o apontamento do formulário.
    pub fn remover(&mut self, s: &mut Sessao) {
        let a = std::mem::take(&mut self.novo);
        if let Some(u) = s.unidade.as_mut() {
            let r = u.remover(COLECAO, &a.id);
            s.resultado(r, tx("producao-removido"));
        }
    }

    /// Acrescenta à unidade a gravação do campo. Devolve se gravou.
    pub fn acrescentar_gravacao(&mut self, s: &mut Sessao) -> bool {
        let caminho = self.nova_gravacao.trim().to_string();
        if caminho.is_empty() || gravacoes(s).iter().any(|g| g.caminho == caminho) {
            return false;
        }
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let g = GravacaoProducao {
            id: String::new(),
            caminho,
        };
        let r = u.gravar(GRAVACOES, "", &g).map(|_| ());
        let ok = r.is_ok();
        s.resultado(r, tx("producao-gravacao_acrescentada"));
        if ok {
            self.nova_gravacao.clear();
        }
        ok
    }

    /// Tira a gravação da lista da unidade (os arquivos do gêmeo ficam).
    pub fn tirar_gravacao(&mut self, s: &mut Sessao, id: &str) {
        if let Some(u) = s.unidade.as_mut() {
            let r = u.remover(GRAVACOES, id);
            s.resultado(r, tx("producao-gravacao_tirada"));
        }
    }

    /// Ao abrir a tela, com a opção de trazer sozinho ligada: diz quantas peças as gravações
    /// têm a mais do que na última vez (a produção do gêmeo se lê, não se grava).
    pub fn ao_abrir(&mut self, s: &Sessao) {
        self.novidade = None;
        if !crate::medicoes_gemeo::ligado(s) {
            return;
        }
        let mut novas = 0;
        for l in leituras(s) {
            let p = caminho_da_gravacao(s, &l.gravacao.caminho);
            let Ok(r) = &l.resultado else {
                // Uma sessão que ainda não contou peças não se lê: as próximas são novas.
                self.vistas.entry(p).or_insert(0);
                continue;
            };
            let n: u32 = r.apontamentos.iter().map(|a| a.produzidas).sum();
            let antes = self.vistas.insert(p, n);
            novas += antes.map_or(0, |a| n.saturating_sub(a));
        }
        if novas > 0 {
            self.novidade = Some(fx("producao-gemeo_novas", &[("n", vx(&novas))]));
        }
    }

    fn gemeo(&mut self, ui: &mut egui::Ui, s: &mut Sessao, leituras: &[Leitura]) {
        let mut tirar = None;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.colored_label(crate::projeto::GEMEO, tx("producao-do_gemeo"));
                crate::projeto::selo(ui, tx("producao-real"), crate::projeto::GEMEO);
                if !leituras.is_empty() {
                    crate::medicoes_gemeo::opcao_ui(ui, s);
                }
            });
            if let Some(n) = &self.novidade {
                ui.label(n);
            }
            ui.weak(fx(
                "producao-do_gemeo_explicacao",
                &[
                    ("saidas", vx(&tx("gemeo-medida_saidas"))),
                    ("refugo", vx(&tx("gemeo-medida_refugo"))),
                    ("retrabalho", vx(&tx("gemeo-medida_retrabalho"))),
                ],
            ));
            for l in leituras {
                ui.horizontal_wrapped(|ui| {
                    ui.monospace(&l.gravacao.caminho);
                    match &l.resultado {
                        Ok(r) => {
                            let nos: std::collections::BTreeSet<&str> =
                                r.apontamentos.iter().map(|a| a.posto.as_str()).collect();
                            let dias: std::collections::BTreeSet<&str> =
                                r.apontamentos.iter().map(|a| a.data.as_str()).collect();
                            ui.weak(fx(
                                "producao-gravacao_lida",
                                &[
                                    ("sessao", vx(&r.sessao)),
                                    ("nos", vx(&nos.len())),
                                    ("dias", vx(&dias.len())),
                                ],
                            ));
                            if let Some(ms) = r.ultima {
                                let h = crate::medicoes_gemeo::hora_da_leitura(ms);
                                ui.weak(fx("medicoes_gemeo-ultima", &[("h", vx(&h))]));
                            }
                            if r.em_gravacao {
                                ui.colored_label(AMBAR, tx("gemeo-sessao_em_gravacao"));
                            }
                            if !r.nos_sem_posto.is_empty() {
                                ui.colored_label(
                                    AMBAR,
                                    fx(
                                        "producao-nos_sem_posto",
                                        &[("nos", vx(&r.nos_sem_posto.join(", ")))],
                                    ),
                                );
                            }
                        }
                        Err(e) => {
                            ui.colored_label(AMBAR, e);
                        }
                    }
                    if utsim_ui_tema::campos::botao_confirmado(
                        ui,
                        tx("producao-tirar"),
                        ("producao_gemeo", &l.gravacao.id),
                    ) {
                        tirar = Some(l.gravacao.id.clone());
                    }
                });
            }
            ui.horizontal(|ui| {
                let rotulo = ui.label(tx("producao-gravacao"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.nova_gravacao)
                        .hint_text(tx("producao-gravacao_dica"))
                        .desired_width(320.0),
                )
                .labelled_by(rotulo.id);
                if ui
                    .add_enabled(
                        !self.nova_gravacao.trim().is_empty(),
                        egui::Button::new(tx("producao-acrescentar")),
                    )
                    .clicked()
                {
                    self.acrescentar_gravacao(s);
                }
            });
        });
        if let Some(id) = tirar {
            self.tirar_gravacao(s, &id);
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        // Sem unidade o app volta ao Início (`App::telas`).
        if s.unidade.is_none() {
            return;
        }
        crate::comum::cabecalho(ui, tx("producao-titulo"), tx("producao-explicacao"), None);
        let postos = s.unidade.as_ref().map(|u| u.postos()).unwrap_or_default();
        let leituras = leituras(s);
        let lidos: Vec<Apontamento> = leituras
            .iter()
            .filter_map(|l| l.resultado.as_ref().ok())
            .flat_map(|l| l.apontamentos.iter().cloned())
            .collect();
        let todos = mesclar(da_unidade(s), lidos);
        self.formulario(ui, s, &postos);
        ui.add_space(8.0);
        self.gemeo(ui, s, &leituras);
        ui.add_space(8.0);
        if todos.is_empty() {
            crate::comum::primeiro_passo(ui, tx("producao-primeiro_passo"));
            return;
        }

        // O período e as taxas dele.
        ui.horizontal_wrapped(|ui| {
            ui.label(tx("nc-periodo"));
            for (p, nome) in [
                (Periodo::Semana, tx("nc-esta_semana")),
                (Periodo::Mes, tx("nc-este_mes")),
                (Periodo::MesPassado, tx("nc-mes_passado")),
                (Periodo::Tudo, tx("nc-tudo")),
                (Periodo::Intervalo, tx("nc-intervalo")),
            ] {
                ui.selectable_value(&mut self.periodo.periodo, p, nome);
            }
            if self.periodo.periodo == Periodo::Intervalo {
                let rotulo = ui.label(tx("nc-de"));
                crate::datas::campo_data(ui, &mut self.periodo.de, None, 100.0)
                    .labelled_by(rotulo.id);
                ui.label(tx("nc-ate"));
                let de = self.periodo.de.clone();
                crate::datas::campo_data(ui, &mut self.periodo.ate, Some(&de), 100.0);
            }
        });
        let (de, ate) = limites_do_periodo(
            self.periodo.periodo,
            &util::hoje(),
            &self.periodo.de,
            &self.periodo.ate,
        );
        ui.weak(texto_periodo(&de, &ate));
        let t = somar(&todos, &de, &ate);
        indicadores(ui, &t);
        ui.add_space(8.0);

        let pp = por_posto(&todos, &de, &ate);
        if !pp.is_empty() {
            ui.strong(tx("producao-por_posto"));
            egui::Grid::new("producao_por_posto")
                .striped(true)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    for c in [
                        tx("producao-posto"),
                        tx("producao-produzidas"),
                        tx("producao-refugo"),
                        tx("producao-retrabalho"),
                        tx("producao-ppm"),
                        tx("producao-fpy"),
                    ] {
                        ui.strong(c);
                    }
                    ui.end_row();
                    let geral = t.ppm();
                    for (p, x) in &pp {
                        ui.label(nome_do_posto(&postos, p));
                        ui.label(milhar(u64::from(x.produzidas)));
                        ui.label(format!(
                            "{} ({})",
                            milhar(u64::from(x.refugo)),
                            texto_pct(x.refugo_pct())
                        ));
                        ui.label(format!(
                            "{} ({})",
                            milhar(u64::from(x.retrabalho)),
                            texto_pct(x.retrabalho_pct())
                        ));
                        // O posto acima do PPM geral do período sai em âmbar.
                        let acima = matches!((x.ppm(), geral), (Some(a), Some(g)) if a > g);
                        let ppm = texto_ppm(x.ppm());
                        if acima {
                            ui.colored_label(AMBAR, ppm);
                        } else {
                            ui.label(ppm);
                        }
                        ui.label(texto_pct(x.fpy()));
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
        }

        ui.strong(tx("producao-apontamentos"));
        let mut editar = None;
        egui::Grid::new("producao_lista")
            .striped(true)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                for c in [
                    "",
                    tx("producao-data"),
                    tx("producao-posto"),
                    tx("producao-turno"),
                    tx("producao-produzidas"),
                    tx("producao-refugo"),
                    tx("producao-retrabalho"),
                    tx("producao-ppm"),
                ] {
                    ui.strong(c);
                }
                ui.end_row();
                for a in todos.iter().filter(|a| no_intervalo(&a.data, &de, &ate)) {
                    if a.real {
                        crate::projeto::selo(ui, tx("producao-real"), crate::projeto::GEMEO)
                            .on_hover_text(tx("producao-real_dica"));
                    } else if ui.small_button(tx("producao-editar")).clicked() {
                        editar = Some(a.clone());
                    }
                    ui.label(crate::datas::dt(&a.data));
                    ui.label(nome_do_posto(&postos, &a.posto));
                    ui.label(&a.turno);
                    ui.label(milhar(u64::from(a.produzidas)));
                    ui.label(milhar(u64::from(a.refugo)));
                    ui.label(milhar(u64::from(a.retrabalho)));
                    let t = Taxas {
                        produzidas: a.produzidas,
                        refugo: a.refugo,
                        retrabalho: a.retrabalho,
                    };
                    ui.label(texto_ppm(t.ppm()));
                    ui.end_row();
                }
            });
        if let Some(a) = editar {
            self.novo = a;
        }
    }

    fn formulario(&mut self, ui: &mut egui::Ui, s: &mut Sessao, postos: &[Posto]) {
        let editando = !self.novo.id.is_empty();
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(if editando {
                tx("producao-editar_apontamento")
            } else {
                tx("producao-novo_apontamento")
            });
            let a = &mut self.novo;
            ui.horizontal_wrapped(|ui| {
                let rotulo = ui.label(tx("producao-data"));
                crate::datas::campo_data_com_dica(
                    ui,
                    &mut a.data,
                    None,
                    100.0,
                    tx("producao-data_dica"),
                )
                .labelled_by(rotulo.id);
                ui.label(tx("producao-posto"));
                let nome = nome_do_posto(postos, &a.posto);
                egui::ComboBox::from_id_salt("producao_posto")
                    .selected_text(nome)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut a.posto, String::new(), tx("producao-sem_posto"));
                        for p in postos {
                            ui.selectable_value(&mut a.posto, p.id.clone(), &p.nome);
                        }
                    });
                let rotulo = ui.label(tx("producao-turno"));
                ui.add(
                    egui::TextEdit::singleline(&mut a.turno)
                        .hint_text(tx("producao-turno_dica"))
                        .desired_width(70.0),
                )
                .labelled_by(rotulo.id);
            });
            ui.horizontal_wrapped(|ui| {
                let rotulo = ui.label(tx("producao-produzidas"));
                ui.add(egui::DragValue::new(&mut a.produzidas).range(0..=10_000_000))
                    .labelled_by(rotulo.id)
                    .on_hover_text(tx("producao-produzidas_dica"));
                let rotulo = ui.label(tx("producao-refugo"));
                ui.add(egui::DragValue::new(&mut a.refugo).range(0..=10_000_000))
                    .labelled_by(rotulo.id);
                let rotulo = ui.label(tx("producao-retrabalho"));
                ui.add(egui::DragValue::new(&mut a.retrabalho).range(0..=10_000_000))
                    .labelled_by(rotulo.id);
                if a.refugo + a.retrabalho > a.produzidas {
                    ui.colored_label(AMBAR, tx("producao-perdas_acima"));
                }
            });
            ui.horizontal(|ui| {
                let botao = if editando {
                    tx("producao-gravar")
                } else {
                    tx("producao-apontar")
                };
                if ui
                    .add_enabled(self.novo.produzidas > 0, egui::Button::new(botao))
                    .clicked()
                {
                    self.gravar(s);
                }
                if editando {
                    if ui.button(tx("producao-cancelar")).clicked() {
                        self.novo = Apontamento::default();
                    }
                    if utsim_ui_tema::campos::botao_confirmado(
                        ui,
                        tx("producao-remover"),
                        ("producao", &self.novo.id),
                    ) {
                        self.remover(s);
                    }
                }
            });
        });
    }
}

fn indicadores(ui: &mut egui::Ui, t: &Taxas) {
    ui.horizontal(|ui| {
        for (rotulo, valor) in [
            (tx("producao-produzidas"), milhar(u64::from(t.produzidas))),
            (tx("producao-ppm_interno"), texto_ppm(t.ppm())),
            (tx("producao-refugo"), texto_pct(t.refugo_pct())),
            (tx("producao-retrabalho"), texto_pct(t.retrabalho_pct())),
            (tx("producao-fpy"), texto_pct(t.fpy())),
        ] {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(rotulo)
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );
                    ui.label(egui::RichText::new(valor).size(18.0).strong());
                });
            });
        }
    });
    if t.produzidas == 0 {
        ui.weak(tx("producao-sem_producao_no_periodo"));
    } else {
        ui.weak(fx(
            "producao-resumo",
            &[
                ("r", vx(&milhar(u64::from(t.refugo)))),
                ("t", vx(&milhar(u64::from(t.retrabalho)))),
                ("p", vx(&milhar(u64::from(t.produzidas)))),
            ],
        ));
    }
}
