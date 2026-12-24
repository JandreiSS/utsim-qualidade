# Changelog

As mudanças deste repositório ficam registradas aqui. O histórico de antes da separação
(2026-11-26) está no CHANGELOG.md da família.

## [0.68.0] - 2026-12-24

### Adicionado
- Auditorias em camadas: o item não conforme tem responsável e prazo, e pode ser dado como corrigido sem abrir NC.

### Alterado
- Ações em aberto: os itens não conformes das auditorias entram na lista, com os filtros, as contagens e o "Feita" das outras ações. Também contam no cartão "Ações vencidas", na análise crítica do mês e no relatório completo. O item de uma auditoria antiga entra sem prazo e sem responsável, até alguém os preencher.
- Usa a família 0.30.0, e o calendário dos campos de data passa a ser o dela, igual nos outros apps.

### Corrigido
- Início: os cartões crescem com o texto, e nenhuma frase sai cortada, nas 5 línguas.

## [0.67.0] - 2026-12-23

### Adicionado
- Análise crítica do mês: gravar a ata guarda um retrato datado dos cartões, dos documentos por revisar ou aprovar e das ações em aberto. A tela e o relatório de um mês passado mostram o retrato, e não o estado de hoje; "Refazer o retrato" o troca pelo de hoje.
- Análise crítica do mês: "Desde a análise anterior" diz quantas ações fecharam, quantas continuam e quantas são novas, e lista as que fecharam, na tela e no relatório.
- Linha de comando: `--utsim-unidade=<pasta>` abre o app já na unidade da pasta.
- Gêmeo: a opção "Trazer sozinho ao abrir", da unidade inteira, faz o CEP e a Produção trazerem ao abrir as medições novas das gravações, com o aviso do que entrou. A Produção diz quantas peças novas há, e as duas telas mostram a hora da última leitura gravada.
- Relatório completo da unidade, no pé da barra lateral e ao lado do painel: capa, sumário, resumo de uma página para a direção e até dez seções, em HTML e PDF. A pessoa escolhe o período e as seções; a seção sem dados sai, e o fim do relatório diz quais ficaram de fora.
- CEP: a tela abre com um quadro de todas as características medidas, com os últimos 30 subgrupos, os sinais e o Cpk de cada uma. Quem está fora de controle agora vem primeiro.
- Início: "Comece por aqui" diz os cinco primeiros passos de uma unidade nova, com um botão para cada um, no lugar do painel de zeros.
- Rastrear lote: a lista dos lotes recentes, com as NC abertas de cada um.
- As telas ainda sem registros trazem o botão que leva ao primeiro passo.
- Guia de uso "Da não conformidade ao relatório", em `docs/guias/fluxo-principal`. O `scripts/guia.sh` segue os passos no app, refaz as capturas e gera o HTML e o PDF.
- Datas: um calendário ao lado de cada campo de data.
- Créditos: o botão no pé da barra lateral abre a janela com as fontes embutidas e as bibliotecas Rust do executável, cada uma com autoria, licença, endereço e o texto da licença, nas 5 línguas. O texto se seleciona, tem busca e "Copiar tudo".

### Alterado
- 8D: uma etapa aberta por vez, com as oito à vista no alto. O alto fica parado, com o Gravar e a situação.
- 8D: o que se escreve é gravado sozinho, como no resto do app. O que nasce de uma não conformidade ou de um sinal do CEP já entra na unidade ao abrir. Encerrar e aprovar continuam sendo atos da pessoa, e o 8D encerrado só muda com "Editar o 8D encerrado".
- Datas: aparecem no formato da língua nas telas e nos relatórios (22/12/2026 em português). O arquivo guarda a data como antes.
- Análise crítica do mês: os seis números principais em cartões, o Pareto em barras e a ata ao lado do que está pendente. Os indicadores sem dado ficam numa linha só.
- Custo da qualidade: mostra o que a unidade já registrou, por categoria, sem precisar de modelo.
- CEP, NC, PFMEA e Instrumentos: os formulários e as fases com arquivo ficam recolhidos quando já há registros.
- NC e Ações em aberto: os botões e a situação vêm no começo da linha e não somem à direita numa tela estreita.
- 8D: os abertos vêm primeiro, e o encerrado diz a data.
- Análise crítica do mês: numa unidade nova, só com registros deste mês, a tela abre no mês atual.
- NC: depois do primeiro registro, o formulário se recolhe e a lista aparece.
- A faixa do projeto fica recolhida enquanto não há modelo escolhido.
- Os valores em dinheiro saem com separador de milhar.
- A descrição do executável nas propriedades do arquivo e a do app no launcher são mais curtas.

### Corrigido
- Início: os textos de "Estudo avulso" e "Abrir modelo do UTSim" cabem no cartão. Com a fonte do Windows, a terceira linha saía cortada.
- Um número já escrito com separador de milhar, como "9.401", não aparece mais como "9,401" nas frases.
- A variação que some no arredondamento aparece como "igual", e não como "-0,0".
- Trocar o nome no Início vale na hora para a unidade aberta. Antes, os registros seguintes saíam com o nome antigo.
- Gêmeo: um Desfazer tira de uma vez todas as medições trazidas; antes saía um subgrupo por vez.

## [0.66.0] - 2026-12-15

### Adicionado
- Teclado: Ctrl+PageDown e Ctrl+PageUp trocam de tela na ordem da barra lateral, Alt+1 a Alt+9 abrem as nove primeiras, Ctrl+F leva ao Rastrear lote com o cursor na busca, F1 mostra a lista dos atalhos e Esc, fora de um campo, cancela o que está aberto na tela.
- Enter no campo do PIN aprova, como o botão Aprovar.
- Leitor de tela: o app passa a conversar com o leitor de tela do sistema, e cada campo de texto ou de número das telas diz o rótulo ao lado dele.

## [0.65.0] - 2026-12-15

### Adicionado
- Cópias e conferência (grupo Unidade): "Copiar a unidade" grava um `.zip` datado com toda a pasta da unidade e o SHA-256 de cada arquivo, fora da pasta da unidade. "Conferir a unidade" acha a operação ilegível, a de nome trocado, a duplicada com outro conteúdo, a de data no futuro, os registros que não se leem e, contra a última cópia boa, a operação que mudou ou sumiu, e diz de quando é essa cópia. "Restaurar…" abre uma cópia numa pasta nova, conferindo cada arquivo, sem tocar na unidade de agora.

## [0.64.0] - 2026-12-15

### Adicionado
- Nenhum arquivo ruim derruba o app: o Início mostra o quadro "Arquivos com problema" quando uma operação da unidade não se lê ou uma coleção tem registros que não se leem, com o arquivo, o problema e o que fazer; o resto da unidade segue normal. Um teste abre, um por vez, a configuração corrompida, a unidade com operações ilegíveis e registros de tipo errado em todas as coleções, o manifesto corrompido e de formato mais novo, o modelo do projeto corrompido, a gravação do gêmeo cortada e CSVs quebrados, e desenha todas as telas.

## [0.63.0] - 2026-12-14

### Adicionado
- Análise crítica do mês (grupo Análises): os números do mês comparados com o mês anterior inteiro, o Pareto das NC por defeito, o que está pendente e a ata da reunião (participantes e decisões, coleção nova `analises_criticas`, uma por mês). "Exportar HTML e PDF" grava o relatório `analise_critica_AAAA-MM`, com a capacidade real, os clientes e fornecedores, as auditorias, os documentos por revisar e as ações em aberto.

## [0.62.0] - 2026-12-14

### Adicionado
- Aprovação por quem está na unidade: a tela nova Aprovadores (grupo Unidade) diz quem aprova revisões, o encerramento do 8D e auditorias, cada um com um PIN de 4 a 8 algarismos guardado só como hash com sal (coleção nova `aprovadores`). Aprova quem está com a unidade aberta, confirmando o PIN; o primeiro aprovador se cadastra a si mesmo e os seguintes são cadastrados por um aprovador. Cinco PINs errados travam a pessoa até o programa ser aberto de novo.
- O encerramento do 8D e as auditorias em camadas passam a ser aprovados (coleção nova `aprovacoes`); o auditor não aprova a própria auditoria.

### Alterado
- A revisão dos documentos não pede mais o nome de quem aprova: aprova quem está com a unidade aberta, se é aprovador de revisões, com o seu PIN.

## [0.61.0] - 2026-12-14

### Adicionado
- Medições lidas do gêmeo no CEP: "Trazer as medições do gêmeo" lê as gravações da unidade e lança, na linha do plano de controle do posto ligado ao nó, cada subgrupo completo do que a linha mede de cada característica (a medida `Characteristic` do gêmeo), com a fase II, os sinais e os cartões de reação. O subgrupo incompleto espera; trazer de novo não repete nada; as características sem linha do plano são ditas.
- "Registrar NC" no cartão de reação do CEP: grava a não conformidade do sinal (posto, característica, regra, peças do subgrupo e lotes suspeitos) e a abre para completar.

### Alterado
- Família v0.26.0.

## [0.60.0] - 2026-12-14

### Alterado
- Consistência das telas: a Não conformidades, a Revisões e, sem modelo, a Simulação e o Custo da qualidade mostram o que fazer primeiro no mesmo quadro das outras telas; um teste confere que toda tela de registro numa unidade vazia tem esse quadro.
- O mesmo nome para a mesma coisa: em inglês, posto é sempre "workstation" (havia "station" e "work station"); em francês e italiano, a sigla NC não leva plural.
- Números: a Simulação de qualidade escreve os números com a marca decimal da língua e o mesmo traço das outras telas quando não há valor; o dinheiro sai de uma função só em todas as telas.
- Os textos não citam mais o formato do arquivo do modelo (".ron"): "Abra um modelo do simulador", "Segundo modelo".
- Família v0.25.2: a abertura não cita mais os apps pelos nomes em português dentro das outras línguas.

## [0.59.0] - 2026-12-14

### Alterado
- Um teste confere os textos nas cinco línguas: as mesmas chaves com as mesmas variáveis, nenhuma chave repetida, todo plural com a variante do zero e plural em todas as línguas, toda chave pedida no código existindo e toda chave do arquivo em uso.

### Corrigido
- O zero nos plurais: 41 textos com contagem diziam o 0 no singular em pt-BR e em francês ("0 peça não conforme", "0 pièce"); agora todos têm a variante do zero, nas cinco línguas. "Nenhum subgrupo antes da data" em vez de "Só 0 subgrupos", a dica de valores com subgrupo de 1 e "subgrupo(s)" na origem do CEP com plural de verdade.

## [0.58.0] - 2026-12-14

### Alterado
- Desempenho com dados grandes (5 anos de lançamentos, 5 mil NC, 300 postos e 20 mil remessas): as telas leem cada coleção da unidade uma vez a cada mudança dela e repartem o que leram, a capacidade do painel não recalcula mais os intervalos de confiança que não mostra, os controles e a capacidade agrupam os lançamentos por linha numa passada só, e o painel guarda os números do período entre os quadros. Com esses dados o painel caiu de 2,6 s para 22 ms por quadro e as outras telas ficam abaixo de 35 ms; gravar uma NC não descarta mais os lançamentos lidos. O registro das NC mostra as 100 mais recentes, com "Mostrar mais". Usa a família v0.25.1.

## [0.57.0] - 2026-12-14

### Adicionado
- Importar planilhas: as medições de um equipamento por CSV. Cada linha diz a característica (e o posto, se precisar), a data e a hora, os valores e o lote; as do mesmo momento e lote viram um lançamento da linha do plano, que tem de fechar subgrupos inteiros; o que já foi lançado não entra de novo. Depois de importar, a tela mostra a fase II de cada linha, com os sinais e os lotes suspeitos, e abre a carta no CEP.

## [0.56.0] - 2026-12-14

### Adicionado
- Importar planilhas: a tela nova (grupo Unidade) traz de um CSV os postos, o plano de controle, o plano de inspeção e os instrumentos. O separador e o código do texto são achados sozinhos, as colunas são ligadas aos campos pelo nome (e podem ser trocadas), a prévia mostra cada linha como nova, atualização ou erro, e só o que passou é gravado; o posto que falta pode ser criado. Uma linha que já existe é atualizada só nos campos que o arquivo traz.

## [0.55.0] - 2026-12-12

### Adicionado
- Controles do posto: a linha do plano de controle ganhou o intervalo em horas, e a tela nova (grupo Ações e registros) diz o que medir agora em cada posto, com o último lançamento, o próximo e a situação (atrasado em vermelho; nunca medido e vence na próxima hora em âmbar), e "Lançar" ali mesmo. O painel do Início ganhou o cartão "Controles atrasados". Usa a família v0.25.0.

## [0.54.0] - 2026-12-11

### Adicionado
- Revisão por posto: o plano de controle, o plano de inspeção (novo nas revisões) e a PFMEA têm a revisão de cada posto, sem mexer nos outros postos. Um posto sem revisão própria fica com a parte dele da última revisão da unidade inteira, e a primeira revisão dele continua a numeração. A tela Revisões ganhou a lista mestra dos documentos (o que está aprovado, aguardando ou mudado depois da revisão, por posto), exportável em HTML e PDF, e o cartão "Documentos a revisar" conta os documentos da lista mestra. O rodapé dos relatórios diz a revisão de cada posto. A coleção `revisoes` ganhou o campo `posto`, opcional.

## [0.53.0] - 2026-12-11

### Adicionado
- Qualificação dos operadores: a tela nova (grupo Unidade) mostra a matriz de cada posto, com quem está treinado em cada linha do plano de controle e em cada instrução do plano de inspeção e até quando, o vencido em âmbar, e registra o treinamento numa linha ou em todas, com a validade em meses e o instrutor. O painel do Início ganhou o cartão "Qualificações vencidas". A auditoria em camadas ganhou o operador (na camada do operador, o próprio auditor) e cada item diz se ele estava qualificado na linha; a NC ganhou o operador, com a qualificação dele na data ao lado, e a NC aberta de um item de auditoria já vem com ele. Usa a família v0.24.0. Fica na coleção `qualificacoes` da unidade.

## [0.52.0] - 2026-12-11

### Adicionado
- Auditorias em camadas completas, etapa 2: a lista de verificação de um posto traz também as linhas do plano de inspeção (como, quando, quem e a amostragem), marcadas "Plano de inspeção"; o posto só com plano de inspeção entra na agenda, e o item de inspeção não conforme abre a NC "Inspeção não seguida". O item guarda de que plano veio (campo `plano`, fora do arquivo no plano de controle; as auditorias de antes abrem iguais).

## [0.51.0] - 2026-12-11

### Adicionado
- Auditorias em camadas completas, etapa 1: a tela Auditorias em camadas ganhou a conformidade por posto e por camada no período escolhido (itens conformes em % e quantas auditorias, o que ficou abaixo de 100 % em âmbar) e "Exportar HTML e PDF" (`relatorios/auditorias_camadas`), com os números, a conformidade, a agenda, as auditorias feitas e os itens não conformes. A faixa "No período" do Início ganhou a "Conformidade das auditorias" (piora quando cai) e a tabela por posto e camada, também no relatório do painel. As Ações em aberto ganharam os itens de auditoria não conformes sem NC, com "Abrir NC".

### Corrigido
- A faixa do nó dizia "1 registrada" quando o nó não tinha NC (em pt-BR e em francês o 0 cai no singular).

## [0.50.0] - 2026-12-11

### Adicionado
- Capacidade ao longo do tempo: a tela CEP ganhou a seção "Capacidade real ao longo do tempo", com o Cpk e o Ppk da linha do plano escolhida por semana ou por mês (das medições lançadas), a linha do mínimo de 1,33 e quantos períodos ficaram abaixo. O relatório do painel leva a mesma carta para cada característica no período escolhido (por semana até 92 dias, por mês acima). A faixa "Na unidade" do nó, na tela Modelo, ganhou o "Cpk real" do período do painel ao lado do simulado.

## [0.49.0] - 2026-12-11

### Adicionado
- Rastrear lote: a tela nova (grupo Ações e registros, depois de Expedição e recebimento) busca um lote ou OP, também por parte do número, e junta numa linha do tempo o recebimento, as medições do plano de controle com o sinal ou a suspeita na carta, as NC, os 8D e as contenções que o citam, com "Abrir" para a NC ou o 8D e o relatório em HTML e PDF. Não grava nada na unidade.

## [0.48.0] - 2026-12-04

### Adicionado
- Produção lida do gêmeo: a tela Produção ganhou a seção "Produção lida do gêmeo". Das gravações listadas, as peças produzidas, o refugo e o retrabalho de cada nó por dia entram com o selo Real, no posto ligado ao nó, sem gravar na coleção `producao`; num posto e dia que o gêmeo mediu, os apontamentos à mão saem da soma. O PPM interno, o refugo e o retrabalho do painel passam a sair da linha. Usa a família v0.23.0 (contadores `Scrap` e `Rework` do gêmeo). Fica na coleção `producao_gemeo` da unidade.

## [0.47.0] - 2026-12-04

### Adicionado
- Ficha do fornecedor: no lado Recebimento da tela Expedição e recebimento, "Ficha" grava em HTML e PDF, para o período escolhido, as peças recebidas, o PPM com o do período anterior e a tendência, as NC com o 8D de cada uma, os lotes com NC e o custo, e os lotes recebidos.

## [0.46.0] - 2026-12-04

### Adicionado
- Expedição e recebimento: a tela nova (grupo Ações e registros) aponta as peças expedidas a cada cliente e as recebidas de cada fornecedor, com o lote e o documento, e mostra no período o PPM de cada um. O PPM de cliente do painel passa a ser por milhão de peças expedidas (sem expedição apontada, continua pelas produzidas), a faixa "No período" ganhou o PPM de fornecedor (pelas recebidas), e as tabelas por cliente e por fornecedor, na tela e no relatório, ganharam as peças entregues e o PPM.

## [0.45.0] - 2026-12-04

### Alterado
- Usa a família pela tag v0.22.0 (era a v0.18.0).
- As regras do que o app grava na unidade foram para o núcleo da família (0.22.0), para o simulador ler com as mesmas regras: o registro da NC e o que está aberto, as ações em aberto, os limites congelados e os lançamentos do CEP (os limites da linha e o corte em subgrupos), os instrumentos e o que a unidade tem de um nó. O formato gravado não muda.

## [0.44.0] - 2026-12-04

### Adicionado
- Capacidade real no painel: a faixa "No período" do Início ganhou o "Menor Cpk real" e a tabela "Capacidade real no período", com o Cpk e o Ppk de cada característica do plano de controle calculados das medições lançadas no período, contra a especificação da linha, o Cpk do período anterior, a variação e o Cpk simulado ao lado. O Cpk abaixo de 1,33 ou em queda fica em âmbar, e o relatório do painel leva a mesma tabela.

### Corrigido
- O destaque do relatório do painel dizia "Subiu" para tudo o que piorou; agora diz "Piorou".

## [0.43.0] - 2026-12-04

### Adicionado
- Revisão e aprovação dos documentos: a tela nova Revisões dá ao plano de controle, à PFMEA e aos limites congelados do CEP o número de revisão, a data, o autor, o motivo e quem aprovou (outra pessoa, não quem revisou). Cada revisão guarda o retrato do documento, e o que mudou sai da comparação com a anterior; a tela avisa o documento que mudou depois da última revisão. O plano de controle e os limites ganharam o relatório em HTML e PDF, e os três relatórios saem com a revisão no rodapé. O painel do Início ganhou o cartão "Documentos a revisar".

## [0.42.0] - 2026-12-04

### Adicionado
- Auditorias de processo em camadas: a tela nova Auditorias em camadas (grupo Ações e registros) monta, para cada posto com plano de controle, a lista de verificação das linhas do plano (método, frequência, amostra e reação) e agenda as auditorias do operador, do líder e do gerente, cada camada na sua frequência (1, 7 e 30 dias de saída, ajustáveis). Cada item fica conforme, não conforme ou não se aplica, com observação; "Abrir NC" no item não conforme registra a não conformidade ligada a ele. O painel do Início ganhou o cartão "Auditorias atrasadas".

## [0.41.0] - 2026-12-04

### Adicionado
- Rastreabilidade por lote: o lançamento de medições pelo plano de controle guarda o lote ou a ordem de produção, e a NC ganhou o "Lote ou OP" em todas as origens (o de fornecedor continua sendo o lote recebido). Num sinal, o quadro de lançamento e o cartão de reação do CEP mostram os lotes suspeitos (do subgrupo depois do último sem sinal até o último lançado), e o 8D aberto do sinal já vem com a contenção "Segregar os lotes" e os lotes no "Quanto". O 8D aberto de uma NC com lote vem com a contenção do lote.

## [0.40.0] - 2026-12-04

### Adicionado
- Clientes e fornecedores no período: a faixa "No período" do Início ganhou as reclamações de cliente, o PPM de cliente (peças reclamadas por milhão de produzidas) e as NC de fornecedor, comparados com o período anterior, e as tabelas por cliente (reclamações, peças, % das peças, custo e respostas fora do prazo) e por fornecedor (NC, lotes com NC, peças, % das peças e custo). O relatório do painel leva as mesmas tabelas.

## [0.39.0] - 2026-12-03

### Adicionado
- Reclamação de cliente e NC de fornecedor: a NC de origem Cliente guarda o cliente, o número da reclamação, o prazo de resposta combinado (sem acordo, 10 dias) e a data em que foi respondida; a de origem Fornecedor guarda o fornecedor e o lote recebido. A reclamação mostra a contenção até 24 h depois e a resposta até o prazo; a resposta entra nas Ações em aberto ("Respondida" grava a data), o 8D aberto dela mostra os dois prazos com a situação e o "como foi percebido" já vem com o cliente e a reclamação, e o painel do Início ganhou o cartão "Reclamações sem resposta", em âmbar com resposta vencida.

### Corrigido
- Textos com plural que diziam "1" com zero (por exemplo "de 1 subgrupo" sem nenhum lançado) e os inteiros do "No período" sem o separador de milhar.

## [0.38.0] - 2026-12-03

### Adicionado
- PPM e taxa de refugo: a tela nova Produção (grupo Ações e registros) aponta, por posto e dia (ou turno), as peças produzidas, o refugo e o retrabalho, e mostra no período o PPM interno, o refugo e o retrabalho em %, a primeira passada (FPY) e a tabela por posto. A faixa "No período" do Início ganhou as peças produzidas, o PPM, o refugo e o retrabalho, comparados com o período anterior (as taxas em pontos percentuais), também no relatório do painel. Fica na coleção `producao` da unidade.

## [0.37.0] - 2026-12-03

### Adicionado
- PFMEA, etapa 2: o 8D encerrado pede revisar a PFMEA do posto dele ("Revisar", "Novo modo pelo 8D" com o problema e a causa raiz, "Revisada" na linha sem mudança); a linha guarda o 8D e a data, e o 8D fica com a FMEA atualizada. "Importar da FMEA das Ferramentas" traz a FMEA de um estudo para o posto escolhido, sem repetir linhas. "Exportar HTML e PDF" grava `relatorios/pfmea.html` e `.pdf`. O painel do Início ganhou o cartão "PFMEA: AP alta", em âmbar com lacunas no plano ou 8D a revisar.

## [0.36.0] - 2026-12-03

### Adicionado
- PFMEA ligada ao plano de controle: a tela nova PFMEA (grupo Ações e registros) registra, por posto, os modos de falha com efeito, causa, controles de prevenção e de detecção, S, O e D, a prioridade de ação (AP, pela tabela da família) e o NPR, e a ação recomendada com responsável e prazo. Cada modo marca as linhas do plano de controle que o detectam; a cobertura mostra em âmbar a linha do plano sem modo de falha ("Novo modo" já preenche o posto, a característica e o controle) e o modo de severidade 9 ou 10 (ou AP alta) sem controle no plano. Fica na coleção `pfmea` da unidade.

## [0.35.0] - 2026-12-03

### Adicionado
- Painel por período: a faixa "No período" do Início escolhe o período (esta semana, este mês, mês passado, tudo ou um intervalo) e conta as NC registradas, as peças e o custo delas, os subgrupos do CEP com sinal (dos lançamentos pelo plano de controle, contra os limites congelados) e os 8D abertos e encerrados, cada um com o número do período anterior de mesmo tamanho e a diferença; o que subiu fica em âmbar. O relatório do painel (HTML e PDF) leva a mesma comparação, com a tabela período, anterior e variação.

## [0.34.0] - 2026-12-03

### Adicionado
- Validade do MSA e da calibração: a tela nova Instrumentos (grupo Unidade) cadastra cada instrumento com a última calibração, o intervalo e a validade do MSA, e liga os estudos de MSA das Ferramentas pelo instrumento que cada um diz (família 0.21.0). Por instrumento, a próxima calibração, o último MSA com o resultado (aprovado, condicional ou reprovado) e até quando vale, com o vencido em âmbar; "Calibrado hoje" e "Abrir o MSA". O painel do Início ganhou o cartão "Instrumentos vencidos".

## [0.33.0] - 2026-12-03

### Adicionado
- Eficácia do 8D pelo CEP: na D6, "Verificar com o CEP" compara a característica de uma ação antes e depois da data em que ela passou a valer, com as medições lançadas pelo plano de controle e os mesmos limites congelados (subgrupos, média, subgrupos com sinal e Cpk contra a especificação do plano). O resultado preenche a verificação e marca a melhora confirmada quando o Cpk sobe e chega a 1,33 (sem especificação, quando cai a fração com sinal). A comparação fica gravada no 8D (família 0.20.0).

## [0.32.0] - 2026-12-03

### Adicionado
- Ações em aberto: uma tela nova lista o que falta fazer nos 8D abertos (contenção, corretivas e preventivas) e nas NC abertas (decidir a disposição, cumprir e encerrar), pelo prazo, com a situação de cada uma, a atrasada em âmbar, filtros por responsável, tipo e só as atrasadas, "Feita" (grava no 8D ou encerra a NC) e "Abrir". A NC ganhou responsável e prazo, o 8D ganhou as ações preventivas na D7 (família 0.19.0), e o painel do Início ganhou o cartão "Ações vencidas".

### Corrigido
- O painel e a tela Não conformidades mostravam "-0,00" de custo quando não havia nenhum custo lançado.

## [0.31.0] - 2026-12-03

### Adicionado
- Pareto das NC por período: a tela Não conformidades escolhe o período (esta semana, este mês, mês passado, tudo ou um intervalo de datas), agrupa por defeito, posto, nó ou origem e soma peças ou custo, com % e % acumulado de cada grupo. "Exportar HTML e PDF" grava `relatorios/pareto_nc.html` e `.pdf` na unidade, com os números do período, o gráfico de Pareto e a tabela.

## [0.30.0] - 2026-12-03

### Adicionado
- Coleta pelo plano de controle: "Lançar medições" em cada linha do plano recebe o subgrupo do turno digitado, guarda o lançamento na unidade (coleção `cep_medicoes`) e aplica os limites congelados da característica sobre todos os lançamentos da linha. O quadro mostra a carta; um sinal num subgrupo novo abre o cartão de reação com a reação da linha, vai para o CEP e acende o painel. Sem CSV.

## [0.29.0] - 2026-12-03

### Adicionado
- O gêmeo na dispersão e na estratificação (família 0.18.0): a dispersão puxa duas tags da gravação (cada leitura do eixo Y faz par com a última do eixo X até o mesmo instante) e a estratificação puxa uma tag por nó, com o nó como estrato. A seção do gêmeo abre sozinha quando a gravação do projeto já está escolhida.

## [0.28.0] - 2026-12-03

### Alterado
- Ferramentas e Postos com o cabeçalho comum (título e uma linha sobre o que a tela faz), o mesmo das outras telas, que agora vem da família (`utsim_ui_tema::cabecalho`, família 0.17.0).
- Sem as mensagens "Abra uma unidade na tela inicial": o app sempre tem a unidade em branco da abertura, e se ela faltar as telas voltam ao Início, que oferece abrir ou criar uma.

## [0.27.0] - 2026-12-03

### Adicionado
- Painel do Início em HTML e PDF: "Exportar HTML e PDF" grava `relatorios/painel_qualidade.html` e `.pdf` na unidade, com os cartões, o que pede ação em destaque e a tabela com a situação de cada assunto.

## [0.26.0] - 2026-12-03

### Adicionado
- Limites do CEP ligados ao modelo e ao nó: num projeto, "Congelar limites" guarda os limites com o modelo e o nó da característica, e uma característica que aparece em vários nós ganha um registro por nó, escolhido no menu "Nó". A fase II, a gravação do gêmeo, o 8D e a faixa "Na unidade" da tela Modelo usam os limites do nó; o estudo avulso usa os limites sem nó.

## [0.25.0] - 2026-12-03

### Adicionado
- 8D a partir de um sinal do CEP: "Abrir 8D" no cartão de reação da fase II começa um 8D com o problema descrito pela carta (característica, regra, subgrupo, dados com a origem e data dos limites congelados), o posto da linha do plano e a reação do plano como primeira ação de contenção. O cartão fica tratado.

## [0.24.0] - 2026-12-02

### Alterado
- Acabamento das telas: Simulação de qualidade, Custo da qualidade, CEP, Planos, Não conformidades e 8D começam com o mesmo cabeçalho (título, selo "Simulado" quando os dados são do modelo e uma linha sobre o que a tela faz), e a tela ainda vazia mostra o "Primeiro passo". Na barra lateral, o Modelo fica no grupo Projeto e os Postos descem para o grupo Unidade, no fim.

## [0.23.0] - 2026-12-02

### Adicionado
- A unidade no nó: na tela Modelo, a faixa "Na unidade" sob o editor mostra, do nó escolhido, os postos ligados a ele, as linhas do plano de controle, os limites congelados do CEP, as não conformidades abertas e os 8D abertos, com "Abrir" para a tela de cada parte e o 8D aberto direto pelo título.

## [0.22.0] - 2026-12-02

### Adicionado
- Origem Gêmeo nas Ferramentas: histograma, capacidade, carta de controle e MSA tipo 1 puxam os valores de uma tag da gravação do gêmeo digital, como puxam da simulação, com a sessão, a tag e o SHA-256 da gravação na origem. Com o projeto Gêmeo digital, a gravação já vem escolhida.

### Alterado
- Usa a família pela tag v0.16.0 (era a v0.15.0).

## [0.21.0] - 2026-12-02

### Adicionado
- MSA completo nas Ferramentas: além do R&R, o estudo tipo 1 (viés com teste t, Cg e Cgk contra a tolerância, aceito a partir de 1,33), a linearidade e viés (viés por referência e a reta do viés ao longo da faixa) e a concordância por atributos (cada avaliador consigo e com o padrão, entre todos, kappa de Fleiss e de Cohen, com o avaliador que discorda do padrão em destaque). Cada um tem exemplo, importa CSV pelo cabeçalho e entra no relatório.

### Alterado
- Usa a família pela tag v0.15.0 (era a v0.13.0), que traz os novos estudos de MSA.

## [0.20.0] - 2026-12-02

### Adicionado
- Painel da qualidade no Início, com a unidade aberta. Os cartões mostram as não conformidades abertas, os 8D abertos, as características com limites congelados no CEP, o menor Cpk da última simulação, o custo da qualidade e as linhas dos planos. Fica em âmbar o que pede ação: NC sem disposição, 8D com contenção atrasada, sinal do CEP sem tratamento e Cpk abaixo de 1,33. Clicar num cartão abre a tela dele.

## [0.19.0] - 2026-12-02

### Adicionado
- Projeto Gêmeo Digital: a faixa do projeto ganha a "Gravação do gêmeo" (a pasta que o gêmeo gravou, a pasta das sessões ou um `.jsonl`). Com ela, o selo passa a "Gêmeo digital".
- CEP com os sensores da fábrica: "Ler a gravação" lista as tags com valores numéricos (e o nó de cada uma, quando o mapeamento liga), e "Calcular com a gravação" faz a fase I com os valores da tag escolhida, na origem Gêmeo e com o SHA-256 da gravação. Leituras ruins ou incertas ficam de fora, com aviso. "Aplicar à gravação" lê a gravação de novo (uma sessão em andamento traz as leituras novas) e aplica os limites congelados. A comparação com o simulado vale para esses dados também.

### Alterado
- Usa a família pela tag v0.13.0 (era a v0.2.2), que traz a crate `utsim-gemeo`.

## [0.18.0] - 2026-12-02

### Adicionado
- Registro de não conformidades (tela "Não conformidades", em Ações e registros): data, posto, nó do modelo, característica, defeito, quantidade, origem (interna, cliente, fornecedor), disposição (pendente, refugo, retrabalho, concessão, devolução), custo e descrição. No projeto, o nó, a característica e o defeito vêm de menus do modelo. A tela mostra as abertas, as peças, o custo e as que ainda não têm disposição, e o Pareto das peças por defeito, por posto ou por origem. Encerrar pede a disposição antes, e editar, reabrir e remover passam pelo Desfazer.
- "Abrir 8D" numa NC começa um 8D com o problema já descrito (o quê, onde, quando, quanto). Ao gravar o 8D, a NC aponta para ele, e "Ver 8D" o abre.
- O custo das não conformidades entra no Custo da qualidade ao rodar: a reclamação do cliente como falha externa, o resto como falha interna.

## [0.17.0] - 2026-12-02

### Adicionado
- O projeto do app: um modelo do UTSim escolhido uma vez vale para a Simulação de qualidade, o Custo da qualidade, o CEP e os Planos. Uma faixa no alto dessas telas mostra o modo ("Estudo avulso" ou "Projeto simulado"), o arquivo, "Abrir na tela Modelo" e "Trabalhar sem modelo". Abrir um modelo na tela Modelo também o escolhe, e uma unidade cujos postos apontam todos para o mesmo modelo já começa com ele.
- No CEP, a característica do modelo sai de um menu com as características medidas dele (e o nó de cada uma), em vez de ser digitada.
- O Início ganha "Estudo avulso", que leva às Ferramentas sem modelo.

### Alterado
- O app abre no Início. Continuar ou abrir uma unidade leva à tela Modelo quando há modelo aberto, senão às Ferramentas (era a tela Postos).

## [0.16.3] - 2026-11-30

### Alterado
- Usa a família pela tag v0.2.2 (era a v0.1.0).

### Corrigido
- A língua no pé da barra lateral saía cortada na borda de baixo e, numa janela baixa, por cima das últimas telas. A barra da família ganhou um pé próprio (`Barra::mostrar_com_pe`, família v0.2.2) e o app passa a usá-lo.

## [0.16.2] - 2026-11-26

### Alterado
- Repositório próprio, separado do monorepo da família UTSim; usa a família pela tag v0.1.0.
