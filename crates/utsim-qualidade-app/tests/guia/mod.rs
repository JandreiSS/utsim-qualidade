//! Uma pessoa simulada para os guias de uso: acha os botões e os campos pelo nome que o
//! leitor de tela lê, clica, digita e rola a tela, e fotografa com as marcas dos passos.
//! Nada aqui mexe no estado do app por fora: se um passo do guia não dá, o teste falha.

use std::path::PathBuf;

use eframe::egui::accesskit::{self, Role};
use eframe::egui::{
    self, Align2, Color32, Context, Event, FontId, Key, Modifiers, MouseWheelUnit, PointerButton,
    Pos2, RawInput, Rect, Stroke, StrokeKind, TouchPhase, Vec2, pos2, vec2,
};
use utsim_qualidade_app::App;
use utsim_ui_tema::captura::Captura;

const TELA: Vec2 = vec2(1366.0, 768.0);
/// O que as capturas têm de pontos por ponto de tela, para sair nítido no papel.
const NITIDEZ: f32 = 1.5;
const MARCA: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x1F);

pub struct Pessoa {
    pub app: App,
    ctx: Context,
    tempo: f64,
    arvore: Vec<(accesskit::NodeId, accesskit::Node)>,
    /// O texto pintado e onde: a barra lateral e os cartões da abertura não têm nome na
    /// árvore de acessibilidade.
    pintado: Vec<(String, Rect)>,
    /// Onde ficam as capturas (`None`: o teste só segue os passos).
    pub fotos: Option<PathBuf>,
}

/// Um controle na tela: o nome que se lê, o que é e onde está.
#[derive(Debug, Clone)]
pub struct Controle {
    pub nome: String,
    pub valor: String,
    pub papel: Role,
    pub onde: Rect,
    pub ativo: bool,
}

// Cada arquivo de teste usa uma parte destas ações.
#[allow(dead_code)]
impl Pessoa {
    pub fn nova(app: App, fotos: Option<PathBuf>) -> Self {
        let ctx = Context::default();
        utsim_ui_tema::install(&ctx);
        utsim_ui_tema::usar_cor_do_app(&ctx, utsim_qualidade_app::app::COR_APP);
        ctx.enable_accesskit();
        let mut p = Self {
            app,
            ctx,
            tempo: 0.0,
            arvore: Vec::new(),
            pintado: Vec::new(),
            fotos,
        };
        p.olhar();
        p
    }

    fn quadro(&mut self, events: Vec<Event>) {
        let entrada = RawInput {
            events,
            time: Some(self.tempo),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, TELA)),
            ..RawInput::default()
        };
        self.tempo += 1.0 / 30.0;
        let app = &mut self.app;
        let mut saida = self.ctx.run_ui(entrada, |ui| app.draw(ui));
        saida.textures_delta.clear();
        self.pintado = saida
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::epaint::Shape::Text(t) => Some((
                    t.galley.text().to_string(),
                    t.galley.rect.translate(t.pos.to_vec2()),
                )),
                _ => None,
            })
            .collect();
        if let Some(t) = saida.platform_output.accesskit_update {
            self.arvore = t.nodes;
        }
    }

    /// Alguns quadros sem fazer nada: as animações e a disposição se assentam.
    pub fn olhar(&mut self) {
        for _ in 0..12 {
            self.quadro(Vec::new());
        }
    }

    pub fn controles(&self) -> Vec<Controle> {
        let no = |id: accesskit::NodeId| self.arvore.iter().find(|(i, _)| *i == id).map(|n| &n.1);
        self.arvore
            .iter()
            .filter_map(|(_, n)| {
                let b = n.bounds()?;
                let mut nome = n.label().unwrap_or_default().to_string();
                for r in n.labelled_by() {
                    if let Some(x) = no(*r) {
                        nome.push_str(x.label().or(x.value()).unwrap_or_default());
                    }
                }
                if nome.is_empty() {
                    nome = n.placeholder().unwrap_or_default().to_string();
                }
                Some(Controle {
                    nome,
                    valor: n.value().unwrap_or_default().to_string(),
                    papel: n.role(),
                    onde: Rect::from_min_max(
                        pos2(b.x0 as f32, b.y0 as f32),
                        pos2(b.x1 as f32, b.y1 as f32),
                    ),
                    ativo: !n.is_disabled(),
                })
            })
            .collect()
    }

    /// Onde está um texto da tela (o primeiro que começa assim).
    pub fn texto(&self, comeco: &str) -> Rect {
        self.pintado
            .iter()
            .find(|(t, _)| t.starts_with(comeco))
            .unwrap_or_else(|| panic!("não li \"{comeco}\" em:\n{}", self.lista()))
            .1
    }

    /// Rola até o texto ficar no meio da tela e diz onde ele está. O que está fora da tela
    /// não é pintado: procura descendo a partir do alto.
    pub fn trazer(&mut self, comeco: &str) -> Rect {
        for passo in 0..20 {
            let r = self
                .pintado
                .iter()
                .find(|(t, _)| t.starts_with(comeco))
                .map(|x| x.1);
            match r {
                Some(r) if (60.0..620.0).contains(&r.center().y) => return r,
                Some(r) => self.rolar(700.0, 300.0 - r.center().y),
                None if passo == 0 => self.rolar(700.0, 5000.0),
                None => self.rolar(700.0, -300.0),
            }
        }
        self.texto(comeco)
    }

    /// O que se lê na tela, para a mensagem de erro e para explorar.
    pub fn lista(&self) -> String {
        self.controles()
            .iter()
            .filter(|c| !matches!(c.papel, Role::TextRun | Role::Label))
            .filter(|c| !(c.nome.is_empty() && c.valor.is_empty()))
            .map(|c| {
                format!(
                    "{:?} [{}] ={}= {:.0?}{}\n",
                    c.papel,
                    c.nome,
                    c.valor,
                    c.onde,
                    if c.ativo { "" } else { " apagado" }
                )
            })
            .collect()
    }

    /// Os controles com este nome (ou, sem nome, com este valor), na ordem da tela.
    fn candidatos(&self, nome: &str) -> Vec<Controle> {
        let mut v: Vec<_> = self
            .controles()
            .into_iter()
            .filter(|c| {
                !matches!(
                    c.papel,
                    Role::Label | Role::Window | Role::TextRun | Role::GenericContainer
                )
            })
            .filter(|c| c.nome == nome || (c.nome.is_empty() && c.valor == nome))
            .collect();
        if v.is_empty() {
            v.extend(
                self.pintado
                    .iter()
                    .filter(|(t, _)| t == nome)
                    .map(|(t, r)| Controle {
                        nome: t.clone(),
                        valor: String::new(),
                        papel: Role::Unknown,
                        onde: *r,
                        ativo: true,
                    }),
            );
        }
        v.sort_by(|a, b| {
            (a.onde.min.y, a.onde.min.x)
                .partial_cmp(&(b.onde.min.y, b.onde.min.x))
                .unwrap()
        });
        v
    }

    /// O enésimo controle com este nome, rolando a tela até ele aparecer.
    pub fn achar(&mut self, nome: &str, n: usize) -> Controle {
        for _ in 0..80 {
            let v = self.candidatos(nome);
            let c = v
                .get(n)
                .unwrap_or_else(|| panic!("não achei \"{nome}\" ({n}) em:\n{}", self.lista()))
                .clone();
            // A barra do alto e a de baixo cobrem o que rola por trás delas.
            let (alto, baixo) = (34.0, TELA.y - 34.0);
            let na_barra = c.onde.min.y >= 3.0 && c.onde.max.y <= 32.0;
            let dy = if na_barra {
                return c;
            } else if c.onde.center().y < alto {
                60.0
            } else if c.onde.center().y > baixo {
                -60.0
            } else {
                return c;
            };
            let x = if c.onde.max.x < 228.0 { 100.0 } else { 700.0 };
            self.rolar(x, dy);
        }
        panic!("\"{nome}\" não aparece nem rolando a tela");
    }

    /// Abre uma tela pelo menu da esquerda, rolando-o se ela estiver abaixo.
    pub fn menu(&mut self, tela: &str) {
        self.rolar(100.0, 2000.0);
        for _ in 0..20 {
            let r = self
                .pintado
                .iter()
                .find(|(t, r)| t == tela && r.max.x < 228.0 && r.max.y < 700.0)
                .map(|x| x.1);
            if let Some(r) = r {
                return self.clicar_em(r.center());
            }
            self.rolar(100.0, -80.0);
        }
        panic!("o menu não tem \"{tela}\"");
    }

    pub fn rolar(&mut self, x: f32, dy: f32) {
        self.quadro(vec![
            Event::PointerMoved(pos2(x, 400.0)),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, dy),
                phase: TouchPhase::Move,
                modifiers: Modifiers::NONE,
            },
        ]);
        self.olhar();
    }

    fn clicar_em(&mut self, pos: Pos2) {
        self.quadro(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.quadro(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.olhar();
    }

    pub fn clicar(&mut self, nome: &str) {
        self.clicar_n(nome, 0);
    }

    /// O botão que está na mesma linha de um texto da tela.
    pub fn na_linha(&mut self, texto: &str, botao: &str) -> Rect {
        let y = self.texto(texto).center().y;
        self.candidatos(botao)
            .into_iter()
            .find(|c| (c.onde.center().y - y).abs() < 10.0)
            .unwrap_or_else(|| panic!("a linha \"{texto}\" não tem \"{botao}\""))
            .onde
    }

    pub fn clicar_na_linha(&mut self, texto: &str, botao: &str) {
        let r = self.na_linha(texto, botao);
        self.clicar_em(r.center());
    }

    pub fn clicar_n(&mut self, nome: &str, n: usize) {
        let c = self.achar(nome, n);
        assert!(c.ativo, "\"{nome}\" está apagado");
        self.clicar_em(c.onde.center());
    }

    fn tecla(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.quadro(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
    }

    /// Clica no campo, troca o que havia nele e sai com Tab.
    pub fn escrever(&mut self, campo: &str, texto: &str) {
        self.escrever_n(campo, 0, texto);
    }

    pub fn escrever_n(&mut self, campo: &str, n: usize, texto: &str) {
        self.clicar_n(campo, n);
        self.tecla(Key::A, Modifiers::COMMAND);
        self.quadro(vec![Event::Text(texto.into())]);
        self.tecla(Key::Tab, Modifiers::NONE);
        self.olhar();
    }

    /// O campo de texto logo à direita ou abaixo de um texto da tela.
    pub fn campo_perto(&mut self, texto: &str) -> Rect {
        let r = self.trazer(texto);
        let longe = |c: &Rect| {
            let desce = (c.center().y - r.center().y).max(0.0);
            desce * 10.0 + (c.min.x - r.min.x)
        };
        self.controles()
            .into_iter()
            .filter(|c| matches!(c.papel, Role::TextInput | Role::MultilineTextInput))
            .map(|c| c.onde)
            .filter(|c| c.center().y > r.min.y && c.min.x > r.min.x - 10.0)
            .min_by(|a, b| longe(a).total_cmp(&longe(b)))
            .unwrap_or_else(|| panic!("não há campo perto de \"{texto}\""))
    }

    /// Escreve no campo perto de um texto (os que o leitor de tela ainda não sabe nomear).
    pub fn escrever_perto(&mut self, texto: &str, valor: &str) {
        let r = self.campo_perto(texto);
        self.clicar_em(r.center());
        self.tecla(Key::A, Modifiers::COMMAND);
        self.quadro(vec![Event::Text(valor.into())]);
        self.tecla(Key::Tab, Modifiers::NONE);
        self.olhar();
    }

    /// Escolhe um item de um menu suspenso, que hoje mostra `atual`.
    pub fn escolher(&mut self, atual: &str, n: usize, item: &str) {
        self.clicar_n(atual, n);
        let v = self.candidatos(item);
        let c = v
            .last()
            .unwrap_or_else(|| panic!("o menu não tem \"{item}\":\n{}", self.lista()))
            .clone();
        self.clicar_em(c.onde.center());
    }

    /// Escolhe uma data (`AAAA-MM-DD`, deste mês em diante) no enésimo calendário da tela.
    pub fn escolher_dia(&mut self, n: usize, data: &str) {
        self.clicar_n("Escolher no calendário", n);
        let dia = utsim_qualidade_app::datas::dt(data);
        for _ in 0..24 {
            if let Some(c) = self
                .candidatos(&dia)
                .last()
                .filter(|c| c.papel == Role::Button)
            {
                let onde = c.onde.center();
                return self.clicar_em(onde);
            }
            self.clicar("Mês seguinte");
        }
        panic!("o calendário não tem {dia}:\n{}", self.lista());
    }

    /// Escreve sem sair do campo.
    pub fn digitar(&mut self, campo: &str, texto: &str) {
        self.clicar(campo);
        self.quadro(vec![Event::Text(texto.into())]);
    }

    /// Continua escrevendo no mesmo campo.
    pub fn digitar_mais(&mut self, texto: &str) {
        self.quadro(vec![Event::Text(texto.into())]);
    }

    /// Se o texto está escrito em algum lugar da tela.
    pub fn le(&self, texto: &str) -> bool {
        self.pintado.iter().any(|(t, _)| t.contains(texto))
    }

    /// Fotografa a faixa da tela (`None`: ela toda), com um número em cada marca.
    pub fn foto(&mut self, nome: &str, faixa: Option<Rect>, marcas: &[(&str, Rect)]) {
        let Some(pasta) = self.fotos.clone() else {
            return;
        };
        let tela = Rect::from_min_size(Pos2::ZERO, TELA);
        // O mouse sai de cima dos botões.
        self.quadro(vec![Event::PointerGone]);
        self.olhar();
        // Outro contexto com a mesma memória: a captura precisa das próprias fontes.
        let ctx = Context::default();
        let mut memoria = self.ctx.memory(|m| m.clone());
        // Os ícones também são do outro contexto: este carrega os seus.
        memoria.data.remove_by_type::<egui::TextureHandle>();
        ctx.memory_mut(|m| *m = memoria.clone());
        // Depois da memória, que guarda o pedido das fontes.
        utsim_ui_tema::install(&ctx);
        utsim_ui_tema::usar_cor_do_app(&ctx, utsim_qualidade_app::app::COR_APP);
        let mut cap = Captura::new(ctx.clone(), TELA);
        cap.pixels_per_point = NITIDEZ;
        cap.time = self.tempo;
        let app = &mut self.app;
        // O primeiro quadro mede tudo de novo e perde a rolagem: volta a memória depois dele.
        cap.quadro(Vec::new(), |ui| app.draw(ui));
        ctx.memory_mut(|m| *m = memoria);
        let img = cap.imagem(3, |ui| {
            app.draw(ui);
            let p = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Debug,
                egui::Id::new("marcas_do_guia"),
            ));
            for (n, r) in marcas {
                let r = r.expand(3.0);
                p.rect_stroke(r, 4.0, Stroke::new(2.5, MARCA), StrokeKind::Outside);
                let c = pos2(r.max.x + 3.0, (r.min.y - 3.0).max(11.0));
                p.circle_filled(c, 10.0, MARCA);
                p.text(
                    c,
                    Align2::CENTER_CENTER,
                    n,
                    FontId::proportional(14.0),
                    Color32::BLACK,
                );
            }
        });
        // A faixa cresce até caber cada marca inteira.
        let f = marcas
            .iter()
            .fold(faixa.unwrap_or(tela), |f, (_, r)| {
                f.union(Rect::from_min_max(
                    r.min - vec2(5.0, 16.0),
                    r.max + vec2(16.0, 8.0),
                ))
            })
            .intersect(tela);
        let px = |v: f32, max: usize| ((v * NITIDEZ).round().max(0.0) as usize).min(max);
        let (x0, x1) = (px(f.min.x, img.width), px(f.max.x, img.width));
        let (y0, y1) = (px(f.min.y, img.height), px(f.max.y, img.height));
        let recorte = utsim_ui_tema::captura::Imagem {
            width: x1 - x0,
            height: y1 - y0,
            rgba: (y0..y1)
                .flat_map(|y| img.rgba[y * img.width + x0..y * img.width + x1].to_vec())
                .collect(),
        };
        recorte
            .salvar_png(&pasta.join(format!("{nome}.png")))
            .unwrap();
    }
}
