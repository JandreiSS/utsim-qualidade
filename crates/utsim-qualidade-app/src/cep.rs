//! Tela do controle estatístico de processo sobre dados reais: carta de fase I, limites
//! congelados, fase II, cartões de reação e comparação com o simulado. A origem do dado
//! fica sempre visível.

use crate::texto::{dx, fx, tx, vx};
use eframe::egui;
use egui_plot::{Line, Plot, PlotPoints};
use utsim_posto_ui::{Sessao, Trabalho, util};
use utsim_qualidade_core::cep::{
    Cartao, Comparacao, Conjunto, Origem, cartoes, comparar, fase1, fase2,
};
use utsim_qualidade_core::nc::NaoConformidade;
use utsim_qualidade_core::oito_d::{OitoD, Problema, Tarefa};
use utsim_qualidade_core::planos::{CONTROLE, LinhaControle};
use utsim_quality::{Chart, Limits, RuleSet};

use crate::comum::{AMBAR, VERMELHO};

// Os limites congelados (o registro e a chave) ficam no núcleo da família, com a coleta.
pub use utsim_qualidade_core::coleta::{LIMITES, LimitesCongelados};

#[derive(Default)]
pub struct TelaCep {
    /// Dados do estudo (fase I).
    pub csv: String,
    /// Dados novos (fase II).
    pub csv2: String,
    /// 0 = valores individuais.
    pub subgrupo: usize,
    pub caracteristica: String,
    pub conjunto: Option<Conjunto>,
    pub carta1: Option<Chart>,
    pub limites: Option<Limits>,
    pub conjunto2: Option<Conjunto>,
    pub carta2: Option<Chart>,
    pub cartoes: Vec<Cartao>,
    /// Id da linha do plano de controle cuja reação vale para os cartões.
    pub linha: String,
    // Comparação com o simulado.
    pub modelo: String,
    pub caracteristica_modelo: String,
    /// As características medidas do modelo do projeto (o menu da comparação).
    pub caracteristicas: Vec<crate::projeto::Caracteristica>,
    pub replicacoes: u32,
    pub trabalho: Trabalho<Vec<f64>>,
    pub comparacao: Option<Comparacao>,
    // O gêmeo digital: a gravação do projeto, as tags dela e a escolhida.
    pub gravacao: String,
    pub tags: Vec<crate::gemeo::Tag>,
    pub tag: String,
    /// O lote de cada subgrupo da fase II, quando ela veio da coleta pelo plano.
    pub lotes: Vec<String>,
    /// O 8D que um cartão de reação pediu para abrir (o app o leva à tela 8D).
    pub pedido_oito_d: Option<OitoD>,
    /// O nó do modelo escolhido para a característica (quando ela existe em mais de um nó)
    /// ou o nó da tag do gêmeo.
    pub objeto: String,
    /// A capacidade ao longo do tempo da linha escolhida: por semana ou por mês.
    pub passo: crate::eficacia::Passo,
    /// O que a última leitura das medições do gêmeo trouxe.
    pub do_gemeo: Option<crate::medicoes_gemeo::Trazidas>,
    /// O que o app traz sozinho das gravações do gêmeo.
    pub sozinho: crate::medicoes_gemeo::Sozinho,
    /// A NC que um cartão de reação registrou (o app a abre na tela Não conformidades).
    pub pedido_nc: Option<String>,
}

fn ler_conjunto(caminho: &str, subgrupo: usize) -> Result<Conjunto, String> {
    let c = caminho.trim();
    let bytes = std::fs::read(c).map_err(|e| format!("{c}: {e}"))?;
    let nome = std::path::Path::new(c)
        .file_name()
        .map_or(c.to_string(), |n| n.to_string_lossy().to_string());
    Conjunto::de_csv(
        &nome,
        Origem::Real,
        &bytes,
        (subgrupo > 0).then_some(subgrupo),
    )
}

impl TelaCep {
    pub fn novo() -> TelaCep {
        TelaCep {
            replicacoes: 5,
            ..TelaCep::default()
        }
    }

    pub fn linhas(s: &Sessao) -> Vec<LinhaControle> {
        crate::comum::lista(s, CONTROLE).as_ref().clone()
    }

    pub fn congelados(s: &Sessao) -> Vec<LimitesCongelados> {
        crate::comum::lista(s, LIMITES).as_ref().clone()
    }

    /// O 8D de um sinal da fase II: o problema descrito pela carta (característica, regra,
    /// subgrupo, dados e limites), o posto da linha do plano e a reação do plano como a
    /// primeira ação de contenção.
    /// Ao abrir o CEP ou a Produção, com a opção da unidade ligada: traz as medições novas
    /// do gêmeo e avisa o que entrou.
    pub fn trazer_ao_abrir(&mut self, s: &mut Sessao) {
        match self.sozinho.ao_abrir(s) {
            Some(Ok(t)) => {
                if t.novos > 0 {
                    s.avisar(fx("medicoes_gemeo-entraram", &[("resumo", vx(&t.texto()))]));
                }
                self.do_gemeo = Some(t);
            }
            Some(Err(e)) => s.falhar(e),
            None => {}
        }
    }

    /// As medições lidas do gêmeo: o botão que as traz das gravações da unidade e o que a
    /// última vez trouxe, linha por linha, com os sinais. Só aparece com gravações.
    fn do_gemeo_ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        if crate::producao::gravacoes(s).is_empty() {
            return;
        }
        ui.horizontal(|ui| {
            crate::projeto::selo(ui, tx("cep-medicoes_do_gemeo"), crate::projeto::GEMEO);
            if ui
                .button(tx("cep-trazer_do_gemeo"))
                .on_hover_text(tx("cep-trazer_do_gemeo_dica"))
                .clicked()
            {
                match crate::medicoes_gemeo::trazer(s) {
                    Ok(t) => {
                        s.avisar(t.texto());
                        self.sozinho.anotar(&t);
                        self.do_gemeo = Some(t);
                    }
                    Err(e) => s.falhar(e),
                }
            }
            crate::medicoes_gemeo::opcao_ui(ui, s);
        });
        let Some(t) = &self.do_gemeo else {
            return;
        };
        ui.weak(t.texto());
        for (g, ms) in &t.ultimas {
            let h = crate::medicoes_gemeo::hora_da_leitura(*ms);
            ui.weak(format!(
                "{g} · {}",
                fx("medicoes_gemeo-ultima", &[("h", vx(&h))])
            ));
        }
        if !t.sem_linha.is_empty() {
            ui.colored_label(
                AMBAR,
                fx("cep-gemeo_sem_linha", &[("l", vx(&t.sem_linha.join(", ")))]),
            );
        }
        if t.fora > 0 {
            ui.weak(fx("gemeo-leituras_fora", &[("n", vx(&t.fora))]));
        }
        for e in &t.erros {
            ui.colored_label(VERMELHO, e);
        }
        let mut ver = None;
        for (k, r) in t.resultados.iter().enumerate() {
            ui.horizontal(|ui| {
                let texto = fx(
                    "cep-gemeo_da_linha",
                    &[
                        ("c", vx(&r.caracteristica)),
                        ("s", vx(&(r.novos.end() + 1 - r.novos.start()))),
                        ("n", vx(&r.cartoes.len())),
                    ],
                );
                if r.cartoes.is_empty() {
                    ui.label(texto);
                } else {
                    ui.colored_label(VERMELHO, texto);
                }
                if ui.small_button(tx("cep-ver_a_carta")).clicked() {
                    ver = Some(k);
                }
            });
        }
        if let Some(k) = ver {
            let r = t.resultados[k].clone();
            self.mostrar_coleta(r);
        }
        ui.add_space(4.0);
    }

    /// A NC de um sinal da fase II: o posto e a característica da linha do plano, a regra
    /// violada, as peças do subgrupo e os lotes suspeitos. Ainda não gravada.
    pub fn nc_do_sinal(&self, s: &Sessao, c: &Cartao) -> NaoConformidade {
        let linha = Self::linhas(s).into_iter().find(|l| l.id == self.linha);
        let caracteristica = if self.caracteristica.trim().is_empty() {
            linha
                .as_ref()
                .map_or(String::new(), |l| l.caracteristica.clone())
        } else {
            self.caracteristica.trim().to_string()
        };
        let pecas = self
            .conjunto2
            .as_ref()
            .and_then(|d| d.subgrupos.get(c.subgrupo.saturating_sub(1)))
            .map_or(1, |g| g.len().max(1));
        let lote = self
            .lotes_suspeitos(c.subgrupo)
            .map_or(String::new(), |(_, _, l)| l.join(", "));
        NaoConformidade {
            data: util::hoje(),
            posto: linha.as_ref().map_or(String::new(), |l| l.posto.clone()),
            objeto: self.objeto.clone(),
            caracteristica: caracteristica.clone(),
            defeito: fx(
                "cep-nc_defeito",
                &[("c", vx(&caracteristica)), ("regra", vx(&c.regra))],
            ),
            descricao: fx(
                "cep-nc_descricao",
                &[("subgrupo", vx(&c.subgrupo)), ("painel", vx(&c.painel))],
            ),
            quantidade: u32::try_from(pecas).unwrap_or(u32::MAX),
            lote,
            autor: s
                .unidade
                .as_ref()
                .map_or(String::new(), |u| u.autor().to_string()),
            ..NaoConformidade::default()
        }
    }

    pub fn oito_d_do_sinal(&self, s: &Sessao, c: &Cartao) -> OitoD {
        let linha = Self::linhas(s).into_iter().find(|l| l.id == self.linha);
        let caracteristica = if self.caracteristica.trim().is_empty() {
            linha
                .as_ref()
                .map_or(String::new(), |l| l.caracteristica.clone())
        } else {
            self.caracteristica.trim().to_string()
        };
        let posto = linha.as_ref().map_or(String::new(), |l| l.posto.clone());
        let onde = s
            .unidade
            .as_ref()
            .and_then(|u| u.postos().into_iter().find(|p| p.id == posto))
            .map_or(String::new(), |p| p.nome);
        let dados = self.conjunto2.as_ref().map_or(String::new(), |d| {
            fx(
                "cep-8d_dados",
                &[("nome", vx(&d.nome)), ("origem", vx(&d.origem.nome()))],
            )
        });
        let congelado = self.vigentes(s).map(|l| l.congelado_em).unwrap_or_default();
        let mut contencao = Vec::new();
        if !c.reacao.trim().is_empty() {
            contencao.push(Tarefa {
                acao: c.reacao.trim().to_string(),
                prazo: util::hoje(),
                ..Tarefa::default()
            });
        }
        // Os lotes entre o último subgrupo bom e o último lançado: segregar e inspecionar.
        let suspeitos = self.lotes_suspeitos(c.subgrupo);
        if let Some((de, ate, lotes)) = &suspeitos {
            contencao.push(Tarefa {
                acao: fx(
                    "cep-8d_segregar_lotes",
                    &[("l", vx(&lotes.join(", "))), ("a", vx(de)), ("b", vx(ate))],
                ),
                prazo: util::hoje(),
                ..Tarefa::default()
            });
        }
        OitoD {
            id: utsim_posto::pasta::novo_id(),
            titulo: fx("cep-8d_titulo", &[("c", vx(&caracteristica))]),
            posto,
            origem: "carta".into(),
            aberto_em: util::hoje(),
            problema: Problema {
                o_que: fx(
                    "cep-8d_o_que",
                    &[
                        ("c", vx(&caracteristica)),
                        ("regra", vx(&c.regra)),
                        ("painel", vx(&c.painel)),
                    ],
                ),
                onde,
                quando: util::hoje(),
                quanto: {
                    let q = fx(
                        "cep-8d_quanto",
                        &[("subgrupo", vx(&c.subgrupo)), ("dados", vx(&dados))],
                    );
                    match &suspeitos {
                        Some((_, _, lotes)) => format!(
                            "{q} · {}",
                            fx("cep-8d_lotes", &[("l", vx(&lotes.join(", ")))])
                        ),
                        None => q,
                    }
                },
                como_percebido: fx("cep-8d_como", &[("data", vx(&congelado))]),
            },
            contencao,
            ..OitoD::default()
        }
    }

    /// Os lotes suspeitos do sinal no subgrupo `sinal` (o primeiro e o último subgrupo do
    /// trecho e os lotes), quando a fase II veio da coleta e o trecho tem lote.
    pub fn lotes_suspeitos(&self, sinal: usize) -> Option<(usize, usize, Vec<String>)> {
        let carta = self.carta2.as_ref()?;
        let sinais = crate::coleta::subgrupos_com_sinal(carta);
        let r = crate::coleta::suspeitos(&self.lotes, &sinais, sinal);
        (!r.2.is_empty()).then_some(r)
    }

    /// Os nós do modelo do projeto que medem a característica digitada.
    pub fn nos_da_caracteristica(&self) -> Vec<String> {
        let nome = self.caracteristica.trim();
        let mut v: Vec<String> = self
            .caracteristicas
            .iter()
            .filter(|c| c.nome == nome)
            .map(|c| c.objeto.clone())
            .collect();
        v.dedup();
        v
    }

    /// O nó da característica: o escolhido entre os do modelo, o único deles, ou o da tag do
    /// gêmeo. Vazio no estudo avulso ou quando há vários nós e nenhum foi escolhido.
    pub fn no(&self) -> String {
        if self.modelo.trim().is_empty() {
            return String::new();
        }
        let nos = self.nos_da_caracteristica();
        if nos.is_empty() || nos.contains(&self.objeto) {
            self.objeto.clone()
        } else if let [n] = nos.as_slice() {
            n.clone()
        } else {
            String::new()
        }
    }

    /// Os limites congelados que valem para a característica agora: os do mesmo nó e modelo
    /// do projeto; sem nó, os sem nó (estudo avulso ou de versões anteriores) ou, se só
    /// houver um registro da característica, esse.
    pub fn vigentes(&self, s: &Sessao) -> Option<LimitesCongelados> {
        let nome = self.caracteristica.trim();
        let todos: Vec<LimitesCongelados> = Self::congelados(s)
            .into_iter()
            .filter(|r| r.caracteristica == nome)
            .collect();
        let no = self.no();
        if !no.is_empty() {
            let modelo = self.modelo.trim();
            if let Some(r) = todos
                .iter()
                .find(|r| r.objeto == no && (r.modelo.is_empty() || r.modelo == modelo))
            {
                return Some(r.clone());
            }
        }
        if let Some(r) = todos.iter().find(|r| r.objeto.is_empty()) {
            return Some(r.clone());
        }
        match todos.as_slice() {
            [r] if no.is_empty() => Some(r.clone()),
            _ => None,
        }
    }

    fn reacao(&self, s: &Sessao) -> String {
        Self::linhas(s)
            .into_iter()
            .find(|l| l.id == self.linha)
            .map(|l| l.reacao)
            .unwrap_or_default()
    }

    /// Lê o CSV do estudo e calcula a carta de fase I.
    pub fn importar(&mut self, s: &mut Sessao) -> bool {
        self.carta1 = None;
        self.carta2 = None;
        self.lotes.clear();
        self.cartoes.clear();
        match ler_conjunto(&self.csv, self.subgrupo) {
            Ok(c) => {
                if self.caracteristica.trim().is_empty() {
                    self.caracteristica = c.nome.trim_end_matches(".csv").to_string();
                }
                self.conjunto = Some(c);
            }
            Err(e) => {
                self.conjunto = None;
                s.falhar(e);
                return false;
            }
        }
        self.calcular_fase1(s)
    }

    pub fn calcular_fase1(&mut self, s: &mut Sessao) -> bool {
        let Some(c) = &self.conjunto else {
            return false;
        };
        match fase1(c, &RuleSet::western_electric(), &[]) {
            Ok(ch) => {
                self.limites = Some(ch.limits.clone());
                self.cartoes = cartoes(&ch, &self.reacao(s));
                self.carta1 = Some(ch);
                self.lotes.clear();
                s.avisar(tx("cep-carta_de_fase_i_calculada"));
                true
            }
            Err(e) => {
                s.falhar(e);
                false
            }
        }
    }

    /// Guarda os limites da fase I na unidade.
    pub fn congelar(&mut self, s: &mut Sessao) -> bool {
        let (Some(l), Some(c)) = (self.limites.clone(), self.conjunto.as_ref()) else {
            s.falhar(tx("cep-calcule_a_carta_de_fase"));
            return false;
        };
        let objeto = self.no();
        let reg = LimitesCongelados {
            id: String::new(),
            caracteristica: self.caracteristica.trim().to_string(),
            dados: c.nome.clone(),
            hash: c.hash.clone(),
            congelado_em: util::hoje(),
            limites: l,
            modelo: if objeto.is_empty() {
                String::new()
            } else {
                self.modelo.trim().to_string()
            },
            objeto,
        };
        let id = reg.chave();
        let Some(u) = s.unidade.as_mut() else {
            return false;
        };
        let r = u.gravar(LIMITES, &id, &reg);
        s.resultado(r, tx("cep-limites_congelados_na_unidade"))
            .is_some()
    }

    /// Fase II: aplica os limites congelados da característica aos dados novos.
    pub fn calcular_fase2(&mut self, s: &mut Sessao) -> bool {
        let Some(reg) = self.vigentes(s) else {
            s.falhar(tx("cep-nao_ha_limites_congelados_para"));
            return false;
        };
        let c = match ler_conjunto(&self.csv2, self.subgrupo) {
            Ok(c) => c,
            Err(e) => {
                s.falhar(e);
                return false;
            }
        };
        self.aplicar_fase2(s, &reg, c)
    }

    /// Lê a gravação do gêmeo e lista as tags com valores numéricos.
    pub fn ler_gravacao(&mut self, s: &mut Sessao) -> bool {
        match crate::gemeo::abrir(&self.gravacao) {
            Ok(rec) => {
                self.tags = crate::gemeo::tags(&rec);
                if !self.tags.iter().any(|t| t.tag == self.tag) {
                    self.tag = self.tags.first().map(|t| t.tag.clone()).unwrap_or_default();
                }
                s.avisar(fx("cep-gravacao_lida", &[("n", vx(&self.tags.len()))]));
                true
            }
            Err(e) => {
                self.tags.clear();
                s.falhar(fx("cep-nao_consegui_ler_a_gravacao", &[("e", vx(&e))]));
                false
            }
        }
    }

    /// Os valores da tag escolhida, lidos de novo da gravação (uma sessão em andamento traz
    /// as leituras novas).
    fn conjunto_do_gemeo(&self) -> Result<Conjunto, String> {
        let rec = crate::gemeo::abrir(&self.gravacao)
            .map_err(|e| fx("cep-nao_consegui_ler_a_gravacao", &[("e", vx(&e))]))?;
        crate::gemeo::conjunto(&rec, &self.tag, self.subgrupo)
    }

    /// Fase I com os valores da tag na gravação do gêmeo.
    pub fn importar_gemeo(&mut self, s: &mut Sessao) -> bool {
        self.carta1 = None;
        self.carta2 = None;
        self.lotes.clear();
        self.cartoes.clear();
        match self.conjunto_do_gemeo() {
            Ok(c) => {
                if self.caracteristica.trim().is_empty() {
                    self.caracteristica = self.tag.clone();
                }
                // O nó a que o mapeamento do gêmeo liga a tag vale para os limites.
                if let Some(o) = self
                    .tags
                    .iter()
                    .find(|t| t.tag == self.tag)
                    .and_then(|t| t.objeto.clone())
                {
                    self.objeto = o;
                }
                self.conjunto = Some(c);
            }
            Err(e) => {
                self.conjunto = None;
                s.falhar(e);
                return false;
            }
        }
        self.calcular_fase1(s)
    }

    /// Fase II: os limites congelados da característica sobre a gravação do gêmeo.
    pub fn fase2_gemeo(&mut self, s: &mut Sessao) -> bool {
        let Some(reg) = self.vigentes(s) else {
            s.falhar(tx("cep-nao_ha_limites_congelados_para"));
            return false;
        };
        match self.conjunto_do_gemeo() {
            Ok(c) => self.aplicar_fase2(s, &reg, c),
            Err(e) => {
                s.falhar(e);
                false
            }
        }
    }

    /// Mostra a fase II de um lançamento pelo plano de controle: a carta sobre os
    /// lançamentos da linha e os cartões dos subgrupos novos (que acendem o painel).
    pub fn mostrar_coleta(&mut self, r: crate::coleta::Resultado) {
        self.caracteristica = r.caracteristica;
        self.linha = r.linha;
        if !r.objeto.is_empty() {
            self.objeto = r.objeto;
        }
        self.carta2 = Some(r.carta);
        self.conjunto2 = Some(r.conjunto);
        self.lotes = r.lotes;
        self.cartoes = r.cartoes;
    }

    fn aplicar_fase2(&mut self, s: &mut Sessao, reg: &LimitesCongelados, c: Conjunto) -> bool {
        match fase2(&reg.limites, &c, &RuleSet::western_electric()) {
            Ok(ch) => {
                self.cartoes = cartoes(&ch, &self.reacao(s));
                self.carta2 = Some(ch);
                self.conjunto2 = Some(c);
                self.lotes.clear();
                s.avisar(tx("cep-fase_ii_calculada_com_os"));
                true
            }
            Err(e) => {
                s.falhar(e);
                false
            }
        }
    }

    /// Roda o modelo no fio de trabalho e junta os valores da característica.
    pub fn rodar_modelo(&mut self, s: &mut Sessao) {
        let Some(u) = s.unidade.as_ref() else {
            return;
        };
        let modelo = match util::carregar_modelo(u, &self.modelo) {
            Ok(m) => m,
            Err(e) => {
                s.falhar(e);
                return;
            }
        };
        let nome = self.caracteristica_modelo.trim().to_string();
        let reps = self.replicacoes.max(1);
        s.avisar(tx("cep-simulando_o_modelo"));
        self.trabalho.iniciar(move || {
            let r = utsim_qualidade_core::rodar(&modelo, Some(reps)).map_err(|e| e.to_string())?;
            let mut med: Vec<_> = r
                .medicoes
                .iter()
                .filter(|m| m.caracteristica == nome)
                .collect();
            med.sort_by(|a, b| {
                a.replicacao
                    .cmp(&b.replicacao)
                    .then(a.instante.total_cmp(&b.instante))
            });
            if med.is_empty() {
                return Err(fx("cep-o_modelo_nao_mediu_a", &[("nome", vx(&nome))]));
            }
            Ok(med.iter().map(|m| m.valor).collect())
        });
    }

    /// Compara o conjunto real com o simulado que chegou.
    pub fn comparar(&mut self, s: &mut Sessao) -> bool {
        let Some(valores) = self.trabalho.ok() else {
            return false;
        };
        let real = self.conjunto2.as_ref().or(self.conjunto.as_ref()).cloned();
        let Some(real) = real else {
            s.falhar(tx("cep-importe_os_dados_reais_antes"));
            return false;
        };
        let sim = Conjunto::simulado(&self.caracteristica_modelo, valores);
        match comparar(&real, &sim) {
            Ok(c) => {
                self.comparacao = Some(c);
                true
            }
            Err(e) => {
                s.falhar(e);
                false
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao) {
        // Sem unidade o app volta ao Início (`App::telas`).
        if s.unidade.is_none() {
            return;
        }
        if self.replicacoes == 0 {
            self.replicacoes = 5;
        }
        if self.trabalho.sondar(ui.ctx()) {
            match self.trabalho.erro() {
                Some(e) => s.falhar(e.to_string()),
                None => {
                    if self.comparar(s) {
                        s.avisar(tx("cep-comparacao_pronta"));
                    }
                }
            }
        }
        crate::comum::cabecalho(
            ui,
            tx("cep-controle_estatistico_do_processo"),
            tx("cabecalho-cep"),
            None,
        );
        if self.conjunto.is_none() && Self::congelados(s).is_empty() {
            crate::comum::primeiro_passo(ui, tx("passo-cep"));
        }
        self.do_gemeo_ui(ui, s);
        // As características medidas, com a carta de cada uma a um clique.
        let quadro = crate::cep_quadro::resumos(s);
        if !quadro.is_empty() {
            if let Some(id) = crate::cep_quadro::mostrar(ui, &quadro, &self.linha)
                && let Some(l) = Self::linhas(s).into_iter().find(|l| l.id == id)
            {
                match crate::coleta::da_linha(s, &l) {
                    Ok(r) => self.mostrar_coleta(r),
                    Err(e) => s.falhar(e),
                }
            }
            ui.separator();
        }
        ui.horizontal(|ui| {
            let rotulo = ui.label(tx("cep-caracteristica"));
            ui.add(egui::TextEdit::singleline(&mut self.caracteristica).desired_width(160.0))
                .labelled_by(rotulo.id);
            // No projeto, o nó da característica: escolhido quando ela está em mais de um.
            let nos = self.nos_da_caracteristica();
            if nos.len() > 1 {
                ui.label(tx("cep-no"));
                let atual = self.no();
                egui::ComboBox::from_id_salt("no_cep")
                    .selected_text(if atual.is_empty() {
                        tx("cep-escolha_o_no").to_string()
                    } else {
                        atual
                    })
                    .show_ui(ui, |ui| {
                        for n in &nos {
                            ui.selectable_value(&mut self.objeto, n.clone(), n);
                        }
                    });
            } else {
                let no = self.no();
                if !no.is_empty() {
                    ui.weak(fx("cep-no_da_caracteristica", &[("no", vx(&no))]));
                }
            }
            ui.label(tx("cep-linha_do_plano_de_controle"));
            let linhas = Self::linhas(s);
            let nome = linhas
                .iter()
                .find(|l| l.id == self.linha)
                .map_or(tx("cep-nenhuma").to_string(), |l| l.caracteristica.clone());
            egui::ComboBox::from_id_salt("linha_cep")
                .selected_text(nome)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.linha, String::new(), tx("cep-nenhuma"));
                    for l in &linhas {
                        ui.selectable_value(&mut self.linha, l.id.clone(), &l.caracteristica);
                    }
                });
        });

        if let Some(c) = &self.conjunto2 {
            ui.label(fx(
                "cep-origem_subgrupo_s",
                &[
                    ("origem", vx(&c.origem.nome())),
                    ("conjunto", vx(&c.nome)),
                    ("subgrupos", vx(&c.subgrupos.len())),
                ],
            ));
        }
        if let Some(ch) = &self.carta2 {
            desenhar_carta(ui, "carta_fase2", ch);
        }

        // Cartões de reação.
        if !self.cartoes.is_empty() {
            ui.separator();
            ui.strong(tx("cep-cartoes_de_reacao"));
            let mut abrir = None;
            let mut registrar = None;
            let suspeitos: Vec<_> = self
                .cartoes
                .iter()
                .map(|c| self.lotes_suspeitos(c.subgrupo))
                .collect();
            for (i, c) in self.cartoes.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.colored_label(
                        VERMELHO,
                        fx(
                            "cep-subgrupo_regra",
                            &[
                                ("subgrupo", vx(&c.subgrupo)),
                                ("painel", vx(&c.painel)),
                                ("regra", vx(&c.regra)),
                            ],
                        ),
                    );
                    ui.label(if c.reacao.is_empty() {
                        tx("cep-sem_reacao_cadastrada_no_plano")
                    } else {
                        c.reacao.as_str()
                    });
                    if let Some((a, b, l)) = &suspeitos[i] {
                        ui.colored_label(
                            AMBAR,
                            fx(
                                "coleta-lotes_suspeitos",
                                &[("l", vx(&l.join(", "))), ("a", vx(a)), ("b", vx(b))],
                            ),
                        );
                    }
                    ui.checkbox(&mut c.tratado, tx("cep-tratado"));
                    if ui
                        .button(tx("cep-abrir_8d"))
                        .on_hover_text(tx("cep-abrir_8d_dica"))
                        .clicked()
                    {
                        abrir = Some(i);
                    }
                    if ui
                        .button(tx("cep-registrar_nc"))
                        .on_hover_text(tx("cep-registrar_nc_dica"))
                        .clicked()
                    {
                        registrar = Some(i);
                    }
                });
            }
            if let Some(i) = registrar {
                let n = self.nc_do_sinal(s, &self.cartoes[i]);
                if let Some(u) = s.unidade.as_mut() {
                    match u.gravar(utsim_qualidade_core::nc::COLECAO, "", &n) {
                        Ok(id) => {
                            self.cartoes[i].tratado = true;
                            s.mudou();
                            self.pedido_nc = Some(id);
                        }
                        Err(e) => s.falhar(e.to_string()),
                    }
                }
            }
            if let Some(i) = abrir {
                let d = self.oito_d_do_sinal(s, &self.cartoes[i]);
                self.cartoes[i].tratado = true;
                self.pedido_oito_d = Some(d);
            }
        }

        // Capacidade ao longo do tempo.
        if !self.linha.is_empty() {
            ui.separator();
            self.capacidade_ui(ui, s);
        }

        // O estudo dos limites, os dados de arquivo e a comparação: abertos quando ainda não
        // há o que acompanhar.
        let aberta = quadro.is_empty() || self.carta1.is_some() || self.conjunto.is_some();
        crate::comum::secao(
            ui,
            "cep_fase1",
            tx("cep-fase_i_estimar_os_limites"),
            aberta,
            |ui| {
                csv_campo(ui, tx("cep-csv_do_estudo"), &mut self.csv);
                ui.horizontal(|ui| {
                    let rotulo = ui.label(tx("cep-tamanho_do_subgrupo_0_valores"));
                    ui.add(egui::DragValue::new(&mut self.subgrupo).range(0..=25))
                        .labelled_by(rotulo.id);
                    if ui
                        .add_enabled(
                            !self.csv.trim().is_empty(),
                            egui::Button::new(tx("cep-importar_e_calcular")),
                        )
                        .clicked()
                    {
                        self.importar(s);
                    }
                });
                self.gemeo_ui(ui, s, false);
                if let Some(c) = &self.conjunto {
                    ui.label(fx(
                        "cep-origem_subgrupo_s_sha_256",
                        &[
                            ("origem", vx(&c.origem.nome())),
                            ("conjunto", vx(&c.nome)),
                            ("subgrupos", vx(&c.subgrupos.len())),
                            ("hash", vx(&c.hash.get(..12).unwrap_or(""))),
                        ],
                    ));
                    for a in &c.avisos {
                        ui.colored_label(VERMELHO, a);
                    }
                }
                if let Some(ch) = &self.carta1 {
                    ui.label(if ch.in_control() {
                        tx("cep-processo_sob_controle_na_fase")
                    } else {
                        tx("cep-ha_sinais_na_fase_i")
                    });
                    desenhar_carta(ui, "carta_fase1", ch);
                    if ui.button(tx("cep-congelar_limites")).clicked() {
                        self.congelar(s);
                    }
                }
                if let Some(r) = self.vigentes(s) {
                    ui.label(fx(
                        "cep-limites_congelados_de_em_dados",
                        &[
                            ("caracteristica", vx(&r.caracteristica)),
                            ("congelado_em", vx(&crate::datas::dt(&r.congelado_em))),
                            ("dados", vx(&r.dados)),
                        ],
                    ));
                    if !r.objeto.is_empty() {
                        ui.weak(fx("cep-limites_do_no", &[("no", vx(&r.objeto))]));
                    }
                }
            },
        );
        let aberta =
            !self.csv2.is_empty() || (quadro.is_empty() && !Self::congelados(s).is_empty());
        crate::comum::secao(
            ui,
            "cep_fase2",
            tx("cep-fase_ii_dados_novos_com"),
            aberta,
            |ui| {
                csv_campo(ui, tx("cep-csv_novo"), &mut self.csv2);
                if ui
                    .add_enabled(
                        !self.csv2.trim().is_empty(),
                        egui::Button::new(tx("cep-aplicar_limites_congelados")),
                    )
                    .clicked()
                {
                    self.calcular_fase2(s);
                }
                self.gemeo_ui(ui, s, true);
            },
        );
        let aberta = !self.modelo.trim().is_empty();
        crate::comum::secao(
            ui,
            "cep_comparar",
            tx("cep-comparar_com_o_simulado"),
            aberta,
            |ui| {
                if self.modelo.trim().is_empty() {
                    crate::projeto::sem_projeto(ui);
                }
                ui.horizontal(|ui| {
                    // O modelo vem do projeto (a faixa do alto); a característica, da lista dele.
                    let rotulo = ui.label(tx("cep-caracteristica_do_modelo"));
                    if self.caracteristicas.is_empty() {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.caracteristica_modelo)
                                .desired_width(120.0),
                        )
                        .labelled_by(rotulo.id);
                    } else {
                        let atual = if self.caracteristica_modelo.is_empty() {
                            tx("cep-escolha").to_string()
                        } else {
                            self.caracteristica_modelo.clone()
                        };
                        egui::ComboBox::from_id_salt("cep_caracteristica_do_modelo")
                            .selected_text(atual)
                            .show_ui(ui, |ui| {
                                for c in &self.caracteristicas {
                                    ui.selectable_value(
                                        &mut self.caracteristica_modelo,
                                        c.nome.clone(),
                                        fx(
                                            "cep-caracteristica_no_objeto",
                                            &[("c", vx(&c.nome)), ("o", vx(&c.objeto))],
                                        ),
                                    );
                                }
                            });
                    }
                    let rotulo = ui.label(tx("cep-replicacoes"));
                    ui.add(egui::DragValue::new(&mut self.replicacoes).range(1..=1000))
                        .labelled_by(rotulo.id);
                    let livre = !self.trabalho.ocupado()
                        && !self.modelo.trim().is_empty()
                        && !self.caracteristica_modelo.trim().is_empty();
                    if ui
                        .add_enabled(livre, egui::Button::new(tx("cep-simular_e_comparar")))
                        .clicked()
                    {
                        self.rodar_modelo(s);
                    }
                    if self.trabalho.ocupado() {
                        ui.spinner();
                    }
                });
                if let Some(c) = &self.comparacao {
                    ui.label(tx("cep-origens_real_contra_simulado"));
                    ui.label(fx(
                        "cep-real_n_media_desvio_simulado",
                        &[
                            ("n_real", vx(&c.n_real)),
                            ("media_real", dx(format!("{:.4}", c.media_real))),
                            ("dp_real", dx(format!("{:.4}", c.dp_real))),
                            ("n_simulado", vx(&c.n_simulado)),
                            ("media_simulada", dx(format!("{:.4}", c.media_simulada))),
                            ("dp_simulado", dx(format!("{:.4}", c.dp_simulado))),
                        ],
                    ));
                    ui.label(fx(
                        "cep-diferenca_das_medias_ic_95",
                        &[
                            ("diferenca", dx(format!("{:.4}", c.diferenca))),
                            ("ic_de", dx(format!("{:.4}", c.ic95.0))),
                            ("ic_ate", dx(format!("{:.4}", c.ic95.1))),
                            ("p_valor", dx(format!("{:.4}", c.p_valor))),
                            ("razao_dp", dx(format!("{:.3}", c.razao_dp))),
                        ],
                    ));
                    ui.label(if c.media_compativel {
                        tx("cep-o_modelo_reproduz_a_media")
                    } else {
                        tx("cep-o_modelo_nao_reproduz_a")
                    });
                    if let Some(i) = c.deriva_em {
                        ui.colored_label(
                            VERMELHO,
                            fx("cep-deriva_a_partir_do_valor", &[("i", vx(&i))]),
                        );
                    }
                    let pts: PlotPoints = c
                        .ewma_residuos
                        .iter()
                        .enumerate()
                        .map(|(i, v)| [(i + 1) as f64, *v])
                        .collect();
                    Plot::new("ewma_residuos")
                        .height(140.0)
                        .allow_scroll(false)
                        .show(ui, |p| p.line(Line::new(tx("cep-ewma_dos_residuos"), pts)));
                }
            },
        );
    }
}

impl TelaCep {
    /// A capacidade real da linha escolhida ao longo do tempo (das medições lançadas pela
    /// coleta): por semana ou por mês, o Cpk e o Ppk com a linha do mínimo, e quantos
    /// períodos ficaram abaixo dele.
    pub fn capacidade_ui(&mut self, ui: &mut egui::Ui, s: &Sessao) {
        use crate::eficacia::{CPK_MINIMO, Passo, capacidade_ao_longo};
        use crate::painel::indice;
        ui.horizontal(|ui| {
            ui.strong(tx("capacidade-ao_longo_do_tempo"));
            for p in [Passo::Semana, Passo::Mes] {
                ui.selectable_value(&mut self.passo, p, p.nome());
            }
        });
        if self.linha.is_empty() {
            ui.weak(tx("capacidade-escolha_a_linha"));
            return;
        }
        let Some(serie) = capacidade_ao_longo(s, "", "", self.passo)
            .into_iter()
            .find(|c| c.linha == self.linha)
        else {
            ui.weak(tx("capacidade-sem_medicoes"));
            return;
        };
        let pts = serie.com_indice();
        if pts.len() < 2 {
            ui.weak(fx("capacidade-poucos_periodos", &[("n", vx(&pts.len()))]));
            return;
        }
        let rotulos: Vec<String> = pts.iter().map(|p| p.periodo.clone()).collect();
        let linha = |f: fn(&crate::eficacia::PontoCap) -> Option<f64>| -> PlotPoints {
            pts.iter()
                .enumerate()
                .filter_map(|(i, p)| f(p).map(|v| [i as f64, v]))
                .collect()
        };
        let (cpk, ppk) = (linha(|p| p.cpk), linha(|p| p.ppk));
        let n = rotulos.len();
        Plot::new("cep_capacidade_no_tempo")
            .height(180.0)
            .allow_scroll(false)
            .allow_zoom(false)
            .allow_drag(false)
            .include_y(0.0)
            .include_y(CPK_MINIMO + 0.5)
            .legend(egui_plot::Legend::default())
            .x_axis_formatter(move |marca, _| {
                let k = marca.value.round();
                if (marca.value - k).abs() < 1e-6 && k >= 0.0 && (k as usize) < n {
                    rotulos[k as usize].clone()
                } else {
                    String::new()
                }
            })
            .show(ui, |p| {
                p.hline(
                    egui_plot::HLine::new(
                        fx("capacidade-minimo_de", &[("m", vx(&indice(CPK_MINIMO)))]),
                        CPK_MINIMO,
                    )
                    .color(AMBAR)
                    .style(egui_plot::LineStyle::dashed_loose()),
                );
                p.line(Line::new("Cpk", cpk).width(2.0));
                p.line(Line::new("Ppk", ppk));
            });
        let abaixo = serie.abaixo();
        let texto = fx(
            "capacidade-abaixo_do_minimo",
            &[("n", vx(&abaixo.len())), ("m", vx(&indice(CPK_MINIMO)))],
        );
        if abaixo.is_empty() {
            ui.weak(texto);
        } else {
            ui.colored_label(AMBAR, texto);
        }
    }
}

/// Um gráfico por painel da carta: pontos, linha central, limites e sinais.
pub fn desenhar_carta(ui: &mut egui::Ui, id: &str, ch: &Chart) {
    let estilo = utsim_posto_ui::carta::Estilo {
        altura: 170.0,
        valores: "valores",
        lsc: tx("cep-lsc"),
        lic: tx("cep-lic"),
        nome_do_painel: true,
        sinais: true,
    };
    utsim_posto_ui::carta::desenhar(ui, id, ch, &estilo);
}

/// Campo de CSV com o botão "Procurar…".
impl TelaCep {
    /// A linha do gêmeo numa fase: a tag da gravação e o botão que lê e calcula. Sem
    /// gravação no projeto, a dica de onde escolhê-la.
    fn gemeo_ui(&mut self, ui: &mut egui::Ui, s: &mut Sessao, fase2: bool) {
        if self.gravacao.trim().is_empty() {
            if !fase2 {
                ui.weak(tx("cep-gemeo_sem_gravacao"));
            }
            return;
        }
        ui.horizontal(|ui| {
            ui.colored_label(crate::projeto::GEMEO, tx("cep-gemeo"));
            if self.tags.is_empty() {
                if ui.button(tx("cep-ler_a_gravacao")).clicked() {
                    self.ler_gravacao(s);
                }
                return;
            }
            if !fase2 {
                ui.label(tx("cep-tag"));
                let atual = self
                    .tags
                    .iter()
                    .find(|t| t.tag == self.tag)
                    .map_or(self.tag.clone(), rotulo_tag);
                egui::ComboBox::from_id_salt("cep_tag_gemeo")
                    .selected_text(atual)
                    .show_ui(ui, |ui| {
                        for t in &self.tags {
                            ui.selectable_value(&mut self.tag, t.tag.clone(), rotulo_tag(t));
                        }
                    });
                if ui
                    .add_enabled(
                        !self.tag.is_empty(),
                        egui::Button::new(tx("cep-calcular_com_a_gravacao")),
                    )
                    .clicked()
                {
                    self.importar_gemeo(s);
                }
                if ui
                    .small_button("↻")
                    .on_hover_text(tx("cep-ler_a_gravacao_de_novo"))
                    .clicked()
                {
                    self.ler_gravacao(s);
                }
            } else if ui
                .add_enabled(
                    !self.tag.is_empty(),
                    egui::Button::new(fx("cep-aplicar_a_gravacao", &[("tag", vx(&self.tag))])),
                )
                .on_hover_text(tx("cep-aplicar_a_gravacao_dica"))
                .clicked()
            {
                self.fase2_gemeo(s);
            }
        });
    }
}

fn rotulo_tag(t: &crate::gemeo::Tag) -> String {
    match &t.objeto {
        Some(o) => fx(
            "cep-tag_no_objeto",
            &[("tag", vx(&t.tag)), ("o", vx(o)), ("n", vx(&t.n))],
        ),
        None => fx("cep-tag_n", &[("tag", vx(&t.tag)), ("n", vx(&t.n))]),
    }
}

fn csv_campo(ui: &mut egui::Ui, rotulo: &str, texto: &mut String) {
    use utsim_ui_tema::arquivos::{self, Tipo};
    ui.horizontal(|ui| {
        ui.label(rotulo);
        arquivos::campo(
            ui,
            texto,
            Tipo::Abrir,
            tx("cep-escolha_o_arquivo_csv"),
            &[arquivos::CSV],
            360.0,
        );
    });
}
