//! Uma unidade cheia, para rever as telas e os relatórios com dados de verdade: uma fábrica
//! de eixos com cinco postos, quatro meses de NC, 8D, planos, cartas com medições, PFMEA,
//! produção, remessas, auditorias, qualificações, instrumentos, revisões e uma ata. As datas
//! contam de hoje para trás, e os números saem de uma sequência fixa.
#![allow(dead_code)]

use std::path::Path;

use utsim_posto::Posto;
use utsim_posto_ui::util::hoje;
use utsim_qualidade_app::App;
use utsim_qualidade_app::aprovadores::{self, Doc};
use utsim_qualidade_app::auditorias::{self, Auditoria, Camada, Resposta};
use utsim_qualidade_app::cep::{LIMITES, LimitesCongelados};
use utsim_qualidade_app::coleta::{Lancamento, MEDICOES};
use utsim_qualidade_app::instrumentos::Instrumento;
use utsim_qualidade_app::nc::{self, Disposicao, NaoConformidade, Origem};
use utsim_qualidade_app::pfmea::{self, LinhaFmea};
use utsim_qualidade_app::producao::{self, Apontamento};
use utsim_qualidade_app::qualificacoes::{self, Qualificacao};
use utsim_qualidade_app::remessas::{EXPEDICAO, Expedicao, RECEBIMENTO, Recebimento};
use utsim_qualidade_app::revisoes::{self, Documento};
use utsim_qualidade_core::custos::Categoria;
use utsim_qualidade_core::datas::{data_de_dias, dias_de_data};
use utsim_qualidade_core::oito_d::{AcaoCorretiva, Causa, OitoD, Porque, Problema, Tarefa};
use utsim_qualidade_core::planos::{CONTROLE, INSPECAO, LinhaControle, LinhaInspecao};
use utsim_quality::Limits;
use utsim_quality::charts::ChartKind;

/// A data de `n` dias atrás (negativo: à frente).
pub fn ha(n: i64) -> String {
    data_de_dias(dias_de_data(&hoje()).unwrap() - n)
}

/// Uma sequência fixa em [0, 1).
struct Seq(u64);

impl Seq {
    fn u(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as f64 / (1u64 << 31) as f64
    }

    /// Quase normal, média 0 e desvio 1.
    fn z(&mut self) -> f64 {
        (0..12).map(|_| self.u()).sum::<f64>() - 6.0
    }

    fn ate(&mut self, n: u32) -> u32 {
        (self.u() * f64::from(n)) as u32
    }
}

fn tarefa(acao: &str, quem: &str, prazo: String, feita: bool) -> Tarefa {
    Tarefa {
        acao: acao.into(),
        responsavel: quem.into(),
        prazo,
        feita,
    }
}

/// Cria a unidade cheia em `raiz`, aberta por Ana.
pub fn cheia(cfg: &Path, raiz: &Path) -> App {
    let mut app = App::new(Some(cfg.to_path_buf()));
    assert!(app.sessao.criar(raiz, "Eixos do Sul", "Ana Souza"));
    let mut q = Seq(20261222);
    let mut p = Vec::new();
    {
        let u = app.sessao.unidade.as_mut().unwrap();
        for (nome, area) in [
            ("Torno CNC", "Usinagem"),
            ("Fresa", "Usinagem"),
            ("Retífica", "Acabamento"),
            ("Montagem", "Montagem"),
            ("Inspeção final", "Expedição"),
        ] {
            p.push(
                u.gravar_posto(&Posto {
                    nome: nome.into(),
                    area: area.into(),
                    ..Posto::default()
                })
                .unwrap(),
            );
        }

        // Os planos de controle, os limites e doze semanas de medições.
        type Linha = (
            usize,
            &'static str,
            f64,
            f64,
            f64,
            &'static str,
            &'static str,
            f64,
        );
        let linhas: [Linha; 7] = [
            (
                0,
                "Diâmetro externo",
                49.95,
                50.05,
                0.011,
                "mm",
                "MIC-01",
                8.0,
            ),
            (0, "Comprimento", 119.8, 120.2, 0.045, "mm", "PAQ-02", 8.0),
            (
                1,
                "Largura do rasgo",
                7.97,
                8.03,
                0.0095,
                "mm",
                "MIC-01",
                8.0,
            ),
            (
                2,
                "Diâmetro retificado",
                24.99,
                25.01,
                0.0021,
                "mm",
                "MIC-03",
                4.0,
            ),
            (2, "Rugosidade", 0.2, 0.8, 0.07, "µm", "RUG-01", 24.0),
            (
                3,
                "Torque de aperto",
                38.0,
                46.0,
                1.0,
                "N·m",
                "TOR-01",
                12.0,
            ),
            (4, "Batimento", 0.0, 0.04, 0.006, "mm", "REL-01", 24.0),
        ];
        for (k, (posto, nome, lie, lse, sigma, un, instr, horas)) in linhas.iter().enumerate() {
            let media = (lie + lse) / 2.0;
            let id = u
                .gravar(
                    CONTROLE,
                    "",
                    &LinhaControle {
                        posto: p[*posto].clone(),
                        caracteristica: (*nome).into(),
                        lie: Some(*lie),
                        lse: Some(*lse),
                        alvo: Some(media),
                        unidade: (*un).into(),
                        metodo: (*instr).into(),
                        frequencia: format!("5 peças a cada {horas} h"),
                        intervalo_horas: Some(*horas),
                        tamanho_amostra: 5,
                        carta: "xbarr".into(),
                        reacao:
                            "Parar, separar as peças desde a última amostra boa e chamar o líder"
                                .into(),
                        ..LinhaControle::default()
                    },
                )
                .unwrap();
            if k == 4 {
                continue; // sem limites congelados ainda
            }
            let lc = LimitesCongelados {
                id: String::new(),
                caracteristica: (*nome).into(),
                dados: String::new(),
                hash: String::new(),
                congelado_em: ha(100),
                limites: Limits::Variables {
                    kind: ChartKind::XbarR,
                    n: 5,
                    mean: media,
                    sigma: *sigma,
                },
                modelo: String::new(),
                objeto: String::new(),
            };
            u.gravar(LIMITES, &lc.chave(), &lc).unwrap();
            for d in 0..30usize {
                // O rasgo da fresa desloca nas duas últimas semanas.
                let desvio = if k == 2 && d > 24 { 1.8 * sigma } else { 0.0 };
                let dia = 90 - 3 * d as i64;
                u.gravar(
                    MEDICOES,
                    "",
                    &Lancamento {
                        id: String::new(),
                        linha: id.clone(),
                        caracteristica: (*nome).into(),
                        objeto: String::new(),
                        quando: format!("{}T{:02}:15:00Z", ha(dia), 8 + k),
                        ordem: d + 1,
                        autor: ["Bruno Lima", "Carla Dias", "Davi Melo"][d % 3].into(),
                        valores: (0..5)
                            .map(|_| {
                                let x = media + desvio + sigma * q.z();
                                (x * 1e4).round() / 1e4
                            })
                            .collect(),
                        lote: format!("L-{}", 410 + d),
                    },
                )
                .unwrap();
            }
        }
        for (posto, o_que, como, quando, quem) in [
            (
                0,
                "Rebarba no furo",
                "Visual com lupa",
                "Toda peça",
                "Operador",
            ),
            (3, "Presença do anel", "Visual", "Toda peça", "Operador"),
            (
                4,
                "Aspecto e gravação",
                "Visual, painel de limites",
                "Lote",
                "Inspetor",
            ),
        ] {
            u.gravar(
                INSPECAO,
                "",
                &LinhaInspecao {
                    posto: p[posto].clone(),
                    o_que: o_que.into(),
                    como: como.into(),
                    quando: quando.into(),
                    quem: quem.into(),
                    ..LinhaInspecao::default()
                },
            )
            .unwrap();
        }

        // Produção de segunda a sexta, três postos.
        for d in 1..100i64 {
            let data = ha(d);
            if (dias_de_data(&data).unwrap() + 3).rem_euclid(7) >= 5 {
                continue;
            }
            for posto in [0usize, 2, 3] {
                let produzidas = 180 + q.ate(60);
                u.gravar(
                    producao::COLECAO,
                    "",
                    &Apontamento {
                        data: data.clone(),
                        posto: p[posto].clone(),
                        turno: "A".into(),
                        produzidas,
                        refugo: q.ate(5),
                        retrabalho: q.ate(7),
                        ..Apontamento::default()
                    },
                )
                .unwrap();
            }
        }
        for m in 0..14i64 {
            u.gravar(
                EXPEDICAO,
                "",
                &Expedicao {
                    data: ha(3 + 8 * m),
                    cliente: ["Motores Vale", "Bombas Serra"][(m % 2) as usize].into(),
                    pecas: 1200 + 100 * q.ate(6),
                    documento: format!("NF {}", 8800 - m),
                    ..Expedicao::default()
                },
            )
            .unwrap();
            u.gravar(
                RECEBIMENTO,
                "",
                &Recebimento {
                    data: ha(5 + 8 * m),
                    fornecedor: ["Aços Planalto", "Fixadores Norte"][(m % 2) as usize].into(),
                    lote: format!("F-{}", 300 - m),
                    pecas: 1500 + 100 * q.ate(8),
                    documento: format!("NF {}", 5500 - m),
                    ..Recebimento::default()
                },
            )
            .unwrap();
        }

        // PFMEA.
        for (posto, car, modo, efeito, s, causa, o, d, acao) in [
            (
                0,
                "Diâmetro externo",
                "Diâmetro acima do limite",
                "Eixo não entra no rolamento",
                8,
                "Desgaste do inserto",
                5,
                4,
                "Trocar o inserto por contagem de peças",
            ),
            (
                0,
                "Comprimento",
                "Comprimento curto",
                "Folga axial na montagem",
                6,
                "Batente solto",
                3,
                4,
                "",
            ),
            (
                1,
                "Largura do rasgo",
                "Rasgo largo",
                "Chaveta com folga e ruído",
                7,
                "Fresa montada com batimento",
                6,
                5,
                "Conferir o batimento a cada troca",
            ),
            (
                2,
                "Diâmetro retificado",
                "Conicidade",
                "Aquecimento do mancal",
                8,
                "Rebolo sem dressagem",
                4,
                3,
                "",
            ),
            (
                2,
                "Rugosidade",
                "Superfície áspera",
                "Desgaste do retentor",
                6,
                "Refrigeração fraca",
                4,
                6,
                "Medir a vazão no início do turno",
            ),
            (
                3,
                "Torque de aperto",
                "Torque baixo",
                "Parafuso solto em campo",
                9,
                "Apertadeira descalibrada",
                3,
                5,
                "Conferir a apertadeira por turno",
            ),
            (
                4,
                "Batimento",
                "Batimento alto não visto",
                "Vibração no cliente",
                8,
                "Relógio com folga",
                2,
                7,
                "",
            ),
        ] {
            u.gravar(
                pfmea::COLECAO,
                "",
                &LinhaFmea {
                    posto: p[posto].clone(),
                    etapa: "Processo".into(),
                    caracteristica: car.into(),
                    modo: modo.into(),
                    efeito: efeito.into(),
                    s,
                    causa: causa.into(),
                    o,
                    prevencao: "Instrução de preparação".into(),
                    deteccao: "Carta de controle".into(),
                    d,
                    acao: acao.into(),
                    responsavel: if acao.is_empty() { "" } else { "Davi Melo" }.into(),
                    prazo: if acao.is_empty() {
                        String::new()
                    } else {
                        ha(-20)
                    },
                    revisada_em: ha(120),
                    ..LinhaFmea::default()
                },
            )
            .unwrap();
        }

        // Os 8D: um encerrado, um no meio e um recém-aberto.
        let d1 = u
            .gravar(
                utsim_qualidade_core::oito_d::COLECAO,
                "",
                &OitoD {
                    titulo: "Rebarba no furo do eixo".into(),
                    posto: p[0].clone(),
                    origem: "Reclamação da Motores Vale".into(),
                    aberto_em: ha(95),
                    equipe: vec!["Bruno Lima".into(), "Carla Dias".into()],
                    lider: "Ana Souza".into(),
                    problema: Problema {
                        o_que: "Rebarba na saída do furo de 6 mm".into(),
                        onde: "Torno CNC, face de saída".into(),
                        quando: "Desde a troca de fornecedor da broca".into(),
                        quanto: "12 peças em 1.300".into(),
                        como_percebido: "O cliente cortou a mão na montagem".into(),
                    },
                    contencao: vec![tarefa(
                        "Inspecionar 100 % do estoque",
                        "Carla Dias",
                        ha(93),
                        true,
                    )],
                    causas: vec![Causa {
                        id: "c1".into(),
                        categoria: "Máquina".into(),
                        texto: "Broca sem afiação na contagem certa".into(),
                        pai: None,
                        confirmada: true,
                    }],
                    porques: vec![Porque {
                        id: "q1".into(),
                        pai: None,
                        texto: "Não havia contagem de peças por broca".into(),
                        raiz: true,
                    }],
                    acoes: vec![AcaoCorretiva {
                        tarefa: tarefa(
                            "Trocar a broca a cada 400 peças",
                            "Davi Melo",
                            ha(70),
                            true,
                        ),
                        verificacao: None,
                    }],
                    licoes: "Toda ferramenta de corte precisa de vida em peças.".into(),
                    encerrado_em: ha(55),
                    ..OitoD::default()
                },
            )
            .unwrap();
        let d2 = u
            .gravar(
                utsim_qualidade_core::oito_d::COLECAO,
                "",
                &OitoD {
                    titulo: "Rasgo de chaveta largo".into(),
                    posto: p[1].clone(),
                    aberto_em: ha(16),
                    equipe: vec!["Davi Melo".into(), "Elisa Rocha".into()],
                    lider: "Davi Melo".into(),
                    problema: Problema {
                        o_que: "Largura do rasgo acima de 8,03 mm".into(),
                        onde: "Fresa".into(),
                        quando: "Últimas duas semanas".into(),
                        quanto: "38 peças".into(),
                        como_percebido: "Carta de controle fora do limite".into(),
                    },
                    contencao: vec![
                        tarefa("Separar os lotes L-435 a L-439", "Carla Dias", ha(14), true),
                        tarefa(
                            "Medir 100 % até a troca da fresa",
                            "Bruno Lima",
                            ha(4),
                            false,
                        ),
                    ],
                    causas: vec![
                        Causa {
                            id: "c1".into(),
                            categoria: "Máquina".into(),
                            texto: "Batimento da fresa no mandril".into(),
                            pai: None,
                            confirmada: true,
                        },
                        Causa {
                            id: "c2".into(),
                            categoria: "Método".into(),
                            texto: "Troca sem conferir o batimento".into(),
                            pai: None,
                            confirmada: false,
                        },
                    ],
                    acoes: vec![AcaoCorretiva {
                        tarefa: tarefa("Trocar o mandril da fresa", "Elisa Rocha", ha(-6), false),
                        verificacao: None,
                    }],
                    ..OitoD::default()
                },
            )
            .unwrap();
        u.gravar(
            utsim_qualidade_core::oito_d::COLECAO,
            "",
            &OitoD {
                titulo: "Torque baixo na montagem".into(),
                posto: p[3].clone(),
                aberto_em: ha(3),
                lider: "Carla Dias".into(),
                contencao: vec![tarefa(
                    "Reapertar o lote na expedição",
                    "Carla Dias",
                    ha(-1),
                    false,
                )],
                ..OitoD::default()
            },
        )
        .unwrap();

        // NC de quatro meses.
        let defeitos = [
            ("Rebarba no furo", 0usize, "Aspecto"),
            ("Diâmetro acima do limite", 0, "Diâmetro externo"),
            ("Rasgo largo", 1, "Largura do rasgo"),
            ("Risco na superfície", 2, "Rugosidade"),
            ("Torque baixo", 3, "Torque de aperto"),
            ("Falta do anel", 3, "Montagem"),
        ];
        for i in 0..34i64 {
            let dia = 1 + i * 3 + i64::from(q.ate(3));
            let mut k = [0, 1, 2, 0, 3, 4, 0, 2, 1, 5][(i % 10) as usize];
            if i < 5 {
                k = 2;
            }
            let (defeito, posto, car) = defeitos[k];
            let aberta = i < 6 || i == 11;
            let origem = match i % 9 {
                4 => Origem::Cliente,
                7 => Origem::Fornecedor,
                _ => Origem::Interna,
            };
            u.gravar(
                nc::COLECAO,
                "",
                &NaoConformidade {
                    data: ha(dia),
                    posto: p[posto].clone(),
                    caracteristica: car.into(),
                    defeito: defeito.into(),
                    descricao: "Achado na inspeção do turno.".into(),
                    quantidade: 2 + q.ate(14),
                    origem,
                    disposicao: if i < 4 {
                        Disposicao::Pendente
                    } else {
                        [
                            Disposicao::Refugo,
                            Disposicao::Retrabalho,
                            Disposicao::Concessao,
                        ][(i % 3) as usize]
                    },
                    custo: f64::from(40 + 10 * q.ate(30)),
                    encerrada: !aberta,
                    responsavel: ["Bruno Lima", "Carla Dias", "Davi Melo"][(i % 3) as usize].into(),
                    prazo: ha(dia - 7),
                    oito_d: match k {
                        0 if i > 25 => Some(d1.clone()),
                        2 if i < 5 => Some(d2.clone()),
                        _ => None,
                    },
                    cliente: if origem == Origem::Cliente {
                        "Motores Vale"
                    } else {
                        ""
                    }
                    .into(),
                    reclamacao: if origem == Origem::Cliente {
                        format!("RC-{}", 70 + i)
                    } else {
                        String::new()
                    },
                    dias_resposta: 10,
                    respondida_em: if origem == Origem::Cliente && !aberta {
                        ha(dia - 6)
                    } else {
                        String::new()
                    },
                    fornecedor: if origem == Origem::Fornecedor {
                        "Aços Planalto"
                    } else {
                        ""
                    }
                    .into(),
                    lote: format!("L-{}", 440 - i),
                    operador: "Bruno Lima".into(),
                    autor: "Ana Souza".into(),
                    ..NaoConformidade::default()
                },
            )
            .unwrap();
        }

        // Instrumentos, custos e qualificações.
        for (cod, desc, posto, ha_dias) in [
            ("MIC-01", "Micrômetro 25 a 50 mm", 0usize, 200),
            ("PAQ-02", "Paquímetro 200 mm", 0, 380),
            ("MIC-03", "Micrômetro 0 a 25 mm", 2, 120),
            ("RUG-01", "Rugosímetro", 2, 350),
            ("TOR-01", "Torquímetro 10 a 60 N·m", 3, 90),
            ("REL-01", "Relógio comparador", 4, 410),
        ] {
            u.gravar(
                utsim_qualidade_app::instrumentos::COLECAO,
                "",
                &Instrumento {
                    id: String::new(),
                    codigo: cod.into(),
                    descricao: desc.into(),
                    posto: p[posto].clone(),
                    calibrado_em: ha(ha_dias),
                    intervalo_calibracao: 365,
                    validade_msa: 365,
                },
            )
            .unwrap();
        }
        for (cat, desc, valor) in [
            (Categoria::Prevencao, "Treinamento dos operadores", 2400.0),
            (Categoria::Prevencao, "Revisão da PFMEA", 900.0),
            (Categoria::Avaliacao, "Calibração dos instrumentos", 1850.0),
            (Categoria::Avaliacao, "Inspeção final", 5200.0),
            (Categoria::FalhaExterna, "Frete da devolução", 780.0),
        ] {
            u.gravar(
                utsim_qualidade_app::custos::LANCAMENTOS,
                "",
                &utsim_qualidade_core::custos::Lancamento {
                    id: String::new(),
                    categoria: Some(cat),
                    descricao: desc.into(),
                    valor,
                    posto: String::new(),
                },
            )
            .unwrap();
        }
        let e = utsim_estudo::exemplo::estudo_demonstracao();
        u.gravar(utsim_estudo::ESTUDOS, &e.id, &e).unwrap();
    }
    app.sessao.mudou();
    let controle = utsim_qualidade_app::cep::TelaCep::linhas(&app.sessao);
    let inspecao = auditorias::linhas_de_inspecao(&app.sessao);
    {
        let u = app.sessao.unidade.as_mut().unwrap();
        for (i, l) in controle.iter().enumerate() {
            for (j, pessoa) in ["Bruno Lima", "Carla Dias", "Davi Melo"].iter().enumerate() {
                if (i + j) % 4 == 3 {
                    continue;
                }
                u.gravar(
                    qualificacoes::COLECAO,
                    "",
                    &Qualificacao {
                        pessoa: (*pessoa).into(),
                        posto: l.posto.clone(),
                        linha: l.id.clone(),
                        competencia: l.caracteristica.clone(),
                        treinado_em: ha(300),
                        valido_ate: ha(if (i + j) % 5 == 0 { 8 } else { -60 }),
                        instrutor: "Ana Souza".into(),
                        ..Qualificacao::default()
                    },
                )
                .unwrap();
            }
        }
        // Auditorias em camadas.
        for i in 0..18i64 {
            let posto = &p[(i % 4) as usize];
            let mut itens = auditorias::lista_completa(&controle, &inspecao, posto);
            for (k, it) in itens.iter_mut().enumerate() {
                it.resposta = Resposta::Conforme;
                if (i as usize + k) % 7 == 3 {
                    it.resposta = Resposta::NaoConforme;
                    it.observacao = "Medição do turno sem registro.".into();
                }
            }
            u.gravar(
                auditorias::COLECAO,
                "",
                &Auditoria {
                    data: ha(2 + i * 5),
                    posto: posto.clone(),
                    camada: [Camada::Operador, Camada::Lider, Camada::Gerente][(i % 3) as usize],
                    auditor: ["Bruno Lima", "Elisa Rocha", "Ana Souza"][(i % 3) as usize].into(),
                    operador: "Bruno Lima".into(),
                    itens,
                    ..Auditoria::default()
                },
            )
            .unwrap();
        }
    }
    app.sessao.mudou();
    let s = &mut app.sessao;
    aprovadores::cadastrar(
        s,
        "Ana Souza",
        &[Doc::Revisao, Doc::OitoD, Doc::Auditoria],
        "1234",
        "1234",
    )
    .unwrap();
    for posto in p.iter().take(4) {
        revisoes::revisar_no(s, Documento::PlanoControle, posto, "Primeira emissão");
    }
    // Quem revisa não aprova a própria revisão: as revisões são do Davi.
    let feitas: Vec<revisoes::Revisao> = s
        .unidade
        .as_ref()
        .unwrap()
        .estado()
        .lista(revisoes::COLECAO);
    for mut r in feitas {
        r.autor = "Davi Melo".into();
        let u = s.unidade.as_mut().unwrap();
        u.gravar(revisoes::COLECAO, &r.id, &r).unwrap();
    }
    s.mudou();
    for posto in p.iter().take(3) {
        assert!(
            revisoes::aprovar_no(s, Documento::PlanoControle, posto, "1234"),
            "{}",
            s.mensagem
        );
    }
    revisoes::revisar(s, Documento::Pfmea, "Primeira emissão");
    let mes = utsim_qualidade_app::analise::mes_padrao(&hoje());
    let cartoes = utsim_qualidade_app::painel::indicadores(&app);
    assert!(utsim_qualidade_app::analise::gravar(
        &mut app.sessao,
        &mes,
        "Ana Souza, Davi Melo, Elisa Rocha",
        "Trocar o mandril da fresa neste mês.\nRefazer a calibração do paquímetro.",
        &cartoes,
    ));
    app.sessao.mudou();
    app
}
