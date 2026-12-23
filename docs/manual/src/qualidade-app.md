# UTSim Qualidade

O UTSim Qualidade é um aplicativo da família UTSim com janela própria. Ele organiza os postos de trabalho de uma unidade (fábrica ou laboratório) e mostra os indicadores de qualidade que a simulação de um modelo produz. Funciona sem internet e sem servidor, e a equipe trabalha numa pasta compartilhada pelo Drive.

Pela linha de comando, `utsim-qualidade` abre a janela.

## A pasta de unidade

A unidade é uma pasta que a equipe compartilha. Cada alteração vira um pequeno arquivo novo dentro dela, que ninguém edita depois. Assim duas pessoas podem trabalhar ao mesmo tempo sem perder alterações. A mesma pasta serve ao UTSim Segurança do Trabalho: os postos que você cria aqui aparecem lá.

O app abre no Início com uma unidade nova, que ainda não tem pasta, pronta para o trabalho: dá para cadastrar postos, rodar a simulação e usar as outras telas na hora. A barra do canto de cima à esquerda tem a chave "Salvamento automático" e os botões Salvar (Ctrl+S) e Salvar como (Ctrl+Shift+S), com o aviso "Não salvo" ou "Salvo". O primeiro Salvar pede o nome da unidade e onde fica a pasta, e cria a pasta com tudo o que já foi feito. Ele nunca passa por cima de uma pasta que já tem arquivos.

Depois de salva, a unidade grava sozinha cada alteração, como sempre. Com a chave desligada, as alterações ficam esperando o Salvar, e o aviso volta para "Não salvo". A escolha fica guardada para cada unidade. Fechar a janela, abrir outra unidade ou começar uma nova com trabalho não salvo pergunta antes: Salvar, Não salvar ou Cancelar. "Salvar como" numa unidade já salva copia a pasta inteira para um lugar novo e passa a trabalhar na cópia.

No Início, "Abrir unidade" e as unidades recentes abrem uma pasta que já existe (as unidades de versões anteriores abrem como sempre), e "Nova unidade" começa outra em branco. O seu nome, o autor de cada alteração, vem do usuário do computador e pode ser trocado no Início. O programa lembra o seu nome e as últimas pastas num arquivo de configuração no seu computador.

## Os jeitos de trabalhar

O app abre no Início. Dali dá para seguir de três jeitos:

- **Estudo avulso:** uma ferramenta da qualidade com dados digitados ou importados, sem modelo do UTSim. O botão "Estudo avulso" leva às Ferramentas. O CEP e os Planos também funcionam assim.
- **Projeto simulado:** "Abrir modelo do UTSim" escolhe o `.ron` do simulador como o projeto do app. A tela Modelo edita a qualidade de cada nó, e as telas de análise rodam esse modelo.
- **Continuar** na unidade aberta: vai para a tela Modelo quando há modelo aberto, senão para as Ferramentas.

A barra lateral separa as telas em grupos: Projeto (Modelo), Ferramentas e estudos, Análises (Simulação de qualidade, Custo da qualidade, CEP), Ações e registros (Ações em aberto, Não conformidades, Produção, Expedição e recebimento, Rastrear lote, Planos, Auditorias em camadas, PFMEA, 8D, Revisões) e Unidade (Postos). Toda tela começa igual, Ferramentas e Postos inclusive: o título, o selo da origem quando os dados vêm todos do modelo ("Simulado") e uma linha sobre o que ela faz. Uma tela ainda vazia mostra o "Primeiro passo". O app abre sempre com uma unidade em branco, que vai para uma pasta no primeiro Salvar; por isso as telas não pedem para abrir uma unidade.

### O painel da qualidade

Com uma unidade aberta, o Início mostra, abaixo das ações, o painel da qualidade. Cada cartão traz um número e uma linha de detalhe:

- **Não conformidades abertas**, com quantas estão sem disposição ou quantas peças somam;
- **Reclamações sem resposta**, as reclamações de cliente ainda sem resposta, com quantas passaram do prazo (em âmbar);
- **8D abertos**, com quantos têm contenção atrasada;
- **Ações vencidas**, das ações em aberto (dos 8D e das NC) as que passaram do prazo;
- **Instrumentos vencidos**, com a calibração ou o MSA vencido, ou com o MSA reprovado;
- **Controles atrasados**, as linhas do plano de controle com intervalo que passaram do prazo ou nunca foram medidas, com quantas vencem na próxima hora;
- **Qualificações vencidas**, os treinamentos vencidos nas matrizes de qualificação dos postos, com quantos vencem em 30 dias;
- **Limites congelados (CEP)**, com os sinais da última fase II ainda sem tratamento;
- **Menor Cpk simulado**, da última simulação de qualidade desta sessão, e a característica e o nó dele;
- **Custo da qualidade**, do último cálculo ou, antes de rodar, o que já está lançado e o custo das NC;
- **PFMEA: AP alta**, os modos de falha de prioridade alta, com as lacunas no plano de controle ou os 8D encerrados a revisar (em âmbar);
- **Documentos a revisar**, os documentos da lista mestra (o plano de controle, o plano de inspeção e a PFMEA de cada posto, e os limites do CEP) sem revisão, com mudanças depois da última revisão ou à espera de aprovação;
- **Auditorias atrasadas**, da agenda das auditorias em camadas, com quantas estão previstas;
- **Linhas dos planos**, de controle e de inspeção.

O que pede ação fica em âmbar: NC sem disposição, reclamação com a resposta vencida, 8D com contenção atrasada, sinal do CEP sem tratamento e Cpk abaixo de 1,33. Clicar num cartão abre a tela dele.

Abaixo, a faixa **No período** conta o que aconteceu no período escolhido (esta semana, este mês, mês passado, tudo ou um intervalo de datas; de saída, este mês) e compara com o período anterior de mesmo tamanho:

- **NC registradas**, **Peças não conformes** e **Custo das NC**, pela data da NC;
- **Subgrupos do CEP com sinal**, dos lançamentos feitos pelo plano de controle no período, contra os limites congelados da característica, com quantos subgrupos foram lançados;
- **8D abertos** e **8D encerrados**, pela data de abertura e de encerramento;
- **Peças produzidas**, **PPM interno**, **Refugo** e **Retrabalho** (em %), da produção apontada no período (veja Produção). Sem produção, a taxa fica "–";
- **Reclamações de cliente**, **PPM de cliente**, **NC de fornecedor** e **PPM de fornecedor**. O PPM de cliente são as peças das reclamações por milhão de peças expedidas no período (veja Expedição e recebimento); sem expedição apontada no período, por milhão de peças produzidas. O PPM de fornecedor são as peças das NC de fornecedor por milhão de peças recebidas; sem recebimento apontado, fica "–";
- **Menor Cpk real**, o menor Cpk das características medidas pelo plano de controle no período, com quantos subgrupos entraram. Ao contrário dos outros, piora quando cai;
- **Conformidade das auditorias**, os itens conformes das auditorias em camadas feitas no período, em % dos que valem. Também piora quando cai.

Quando há medições lançadas pelo plano de controle no período, vem a tabela **Capacidade real no período**, uma linha por característica (linha do plano), da menor capacidade para a maior: o posto, os subgrupos lançados, o Cpk e o Ppk contra o LIE e o LSE da linha, o Cpk do período anterior, a variação e o Cpk simulado da característica na última simulação de qualidade desta sessão. O tamanho do subgrupo é o dos limites congelados da característica ou, sem eles, a amostra da linha; com menos de dois subgrupos ou sem especificação, os índices ficam "–". O Cpk abaixo de 1,33 ou em queda fica em âmbar. O cartão "Menor Cpk simulado" continua mostrando o da simulação.

Quando há auditorias em camadas no período, vem a tabela **Auditorias em camadas no período**, com a conformidade de cada posto por camada e no total (veja Auditorias em camadas); o relatório do painel leva a mesma tabela.

Quando há reclamações, NC de fornecedor, expedições ou recebimentos no período, vêm abaixo duas tabelas. **Por cliente**: as reclamações, as peças, a parte das peças reclamadas, as peças expedidas a ele, o PPM dele, o custo e quantas foram respondidas depois do prazo ou estão vencidas sem resposta (em âmbar). **Por fornecedor**: as NC, os lotes distintos com NC, as peças, a parte das peças, as peças recebidas dele, o PPM dele e o custo. A NC e a remessa casam pelo nome, sem diferença de maiúsculas nem de espaços nas pontas. A NC sem o nome do cliente ou do fornecedor entra como "(sem nome)", e quem só teve remessas, sem NC, entra com zero. As duas tabelas vão da maior quantidade de peças com NC para a menor.

O anterior de "esta semana" é a semana anterior até o mesmo dia; o de "este mês", o mês anterior até o mesmo dia (ou até o fim dele, quando é mais curto); o de "mês passado", o mês antes dele; o de um intervalo, os mesmos dias logo antes. Cada cartão diz o número do anterior e a diferença (nas taxas em %, em pontos percentuais); NC, peças, custo, sinais, PPM, refugo, retrabalho, reclamações, PPM de cliente e NC de fornecedor que subiram ficam em âmbar. "Tudo" não tem anterior.

"Exportar HTML e PDF", ao lado do título do painel, grava `relatorios/painel_qualidade.html` e `relatorios/painel_qualidade.pdf` na unidade: os mesmos cartões, um destaque com o que pede ação e uma tabela com o valor, o detalhe e a situação (Atenção ou Em dia) de cada assunto. Depois vem o período escolhido: os cartões dele, um destaque com o que piorou em relação ao anterior e a tabela com o indicador, o valor no período, no anterior e a variação, e as tabelas da capacidade real, por cliente e por fornecedor, quando há. Com medições em mais de um período, o relatório leva também a seção **Capacidade real ao longo do período**: uma carta por característica com o Cpk e o Ppk de cada semana (período de até 92 dias) ou de cada mês (período maior ou todo o histórico) e a linha do mínimo. O PDF é feito pelo próprio programa, sem navegador, e o rodapé diz quem gravou e quando.

### Começar uma unidade nova

Enquanto a unidade tem pouco gravado, o Início mostra "Comece por aqui": cadastrar os postos, dizer o que se controla em cada um, congelar os limites da carta, lançar as medições do dia e apontar a produção. Cada passo tem um botão para a tela dele e fica marcado quando está feito. O painel aparece quando há o que mostrar. As telas ainda sem registros dizem o primeiro passo e trazem o botão que leva a ele.

### Relatório completo

"Relatório completo", no pé da barra lateral e ao lado do título do painel, junta num documento só o que a unidade tem. Escolha o período (como no painel) e as seções: Indicadores, Não conformidades, 8D, CEP e capacidade, Custo da qualidade, Auditorias em camadas, PFMEA, Planos de controle e de inspeção, Documentos e revisões e Ações em aberto. "Gravar HTML e PDF" escreve `relatorios/relatorio_completo_<data>.html` e `.pdf`, e "Mostrar na pasta" abre a pasta com o arquivo.

O documento começa pela capa, com a unidade, o período, o autor e a data, e pelo sumário. Depois vem o resumo de uma página para a direção: o que melhorou e o que piorou em relação ao período anterior, os seis números principais, o defeito que mais pesa e o que pede decisão agora. Uma seção sem dados aparece apagada na janela e não entra no relatório; a última parte, "Fora deste relatório", diz quais ficaram sem dados e quais foram tiradas por quem emitiu.

O período vale para os indicadores, as NC, a capacidade e as auditorias. As cartas mostram os últimos 30 subgrupos, e o custo, a PFMEA, os planos, os documentos e as ações são os de hoje. Quando a faixa entre os limites é menor que 1, a carta sai em milésimos a partir da linha central, e os limites, na unidade da característica, ficam na tabela antes das cartas. A PFMEA leva as colunas que decidem, da prioridade mais alta para a mais baixa; a tabela inteira sai no relatório da tela PFMEA.

### O projeto

O projeto é o modelo do UTSim que a Simulação de qualidade, o Custo da qualidade, o CEP e os Planos usam juntos. Sem modelo escolhido, a faixa fica recolhida no texto "Usar um modelo ou a gravação do gêmeo", no alto dessas telas; clique nele para abri-la. Ela mostra o modo: "Estudo avulso" (sem modelo) ou "Projeto simulado". Na faixa você escolhe o arquivo (pelo caminho, por "Procurar…" ou pela lista dos modelos dos postos), abre o modelo na tela Modelo ou volta a trabalhar sem modelo. Abrir um modelo na tela Modelo também o escolhe como projeto, e uma unidade cujos postos apontam todos para o mesmo modelo já começa com ele. A faixa diz quantas características medidas o modelo tem, e o CEP as oferece num menu, com o nó de cada uma.

Num projeto **Gêmeo Digital**, a fábrica tem sensores ligados ao UTSim, e o gêmeo grava as leituras numa pasta. Na linha "Gravação do gêmeo" da faixa, escolha essa pasta (a sessão mais recente dela é lida), a pasta de uma sessão ou um arquivo `.jsonl`. O selo passa a "Gêmeo digital", e o CEP lê os dados reais dessa gravação. "Sem gravação" volta ao projeto simulado, e "Trabalhar sem modelo" larga o modelo e a gravação.

## Teclado e leitor de tela

O app inteiro anda sem mouse. F1 abre a lista dos atalhos:

| Tecla | O que faz |
|---|---|
| Ctrl+PageDown, Ctrl+PageUp | a tela seguinte ou a anterior da barra lateral |
| Alt+1 a Alt+9 | as nove primeiras telas da barra (Alt+1 é o Início) |
| Ctrl+F | Rastrear lote, com o cursor na busca |
| Ctrl+S, Ctrl+Shift+S | salvar, salvar como |
| Ctrl+Z, Ctrl+Y | desfazer, refazer |
| Tab, Shift+Tab | o campo ou botão seguinte, o anterior |
| Enter, Espaço | aperta o botão com o foco; Enter no campo do PIN aprova |
| Esc | sai do campo; fora dele, cancela o que está aberto na tela (a aprovação, a auditoria em preenchimento, a restauração de uma cópia, o cadastro de aprovador) |

Telas que ainda pedem uma unidade aberta ficam de fora do Ctrl+PageDown. Na tela Modelo, o editor do modelo fica com o Ctrl+S, o Ctrl+Z e o Ctrl+Y dele.

O app conversa com o leitor de tela do sistema: botões, listas e campos chegam a ele com o nome. Cada campo de texto ou de número diz o rótulo que está ao lado dele ("Lote ou OP", "Aprovar como Bruno"); os campos de arquivo e o filtro das ferramentas dizem a dica escrita dentro deles.

## Instrumentos

A tela Instrumentos, no grupo Unidade, é o cadastro dos instrumentos de medição: o código (o mesmo que os estudos de MSA usam), a descrição, o posto, a data da última calibração, de quantos em quantos dias calibrar e por quantos dias um estudo de MSA vale (365 dias, se não mudar). A tabela mostra, por instrumento, a próxima calibração, o último MSA (a data; o estudo e a ferramenta aparecem ao passar o mouse), o resultado dele (aprovado, condicional ou reprovado, o veredito do próprio estudo) e até quando ele vale. O último MSA é o de data mais recente entre os estudos de MSA das Ferramentas que dizem o instrumento, sem diferença de maiúsculas. Um instrumento que só aparece num estudo entra como "não cadastrado", e "Cadastrar" o leva ao formulário. O vencido sai em âmbar, como o que vence nos próximos 30 dias e o que não tem data. "Calibrado hoje" registra a calibração com a data de hoje, "Abrir o MSA" leva ao estudo nas Ferramentas, e "Remover" fica no formulário de um instrumento em edição.

No alto ficam quantos instrumentos há, quantos estão com a calibração vencida, quantos com o MSA vencido ou reprovado e quantos vencem em 30 dias. No Início, o cartão "Instrumentos vencidos" conta os instrumentos com a calibração ou o MSA vencido, ou com o MSA reprovado, e acende quando há algum.

## Controles do posto

A tela Controles do posto, no grupo Ações e registros, diz o que medir agora. Cada linha do plano de controle com o **intervalo em horas** (o campo "Intervalo (h)" da linha, na tela Planos, ao lado da frequência) aparece com o posto, a característica, a frequência, o último lançamento, o próximo (o último mais o intervalo) e a situação: "atrasado há 1 h 0 min" em vermelho, "nunca medido" e "vence em 30 min" (na próxima hora) em âmbar, ou "em dia". As linhas vêm da mais urgente para a menos, e o posto pode ser escolhido no alto (de saída, todos). As horas são em UTC, como as dos lançamentos. Uma linha sem intervalo não aparece: a frequência sozinha é texto para as pessoas.

"Lançar" abre ali mesmo o quadro da coleta da linha, o mesmo da tela Planos: os valores vão para os lançamentos e o CEP aplica os limites congelados, com os sinais e o cartão de reação. No alto ficam quantos controles estão atrasados, nunca medidos, vencem na próxima hora e quantas linhas têm intervalo; no Início, o cartão "Controles atrasados" conta os atrasados e os nunca medidos e acende quando há algum.

## Importar planilhas

A tela Importar planilhas, no grupo Unidade, traz de uma planilha salva em CSV os **postos**, o **plano de controle**, o **plano de inspeção** e os **instrumentos**, para começar a usar o app numa fábrica que já tem tudo em planilha. Escolha o que importar, o arquivo e "Ler". O separador é o que o arquivo usa (`;`, `,` ou tabulação), o texto pode estar em UTF-8 ou no código do Windows, e as aspas protegem o separador e as quebras de linha dentro de um campo.

As colunas do arquivo são ligadas aos campos pelo nome do cabeçalho, sem contar acentos nem maiúsculas ("Característica", "caracteristica", "LIE", "LSL", "Intervalo (h)"...), e cada ligação pode ser trocada no menu ao lado do campo; os campos com `*` são obrigatórios. Os números aceitam vírgula ou ponto decimal, as datas `AAAA-MM-DD` ou `DD/MM/AAAA`, e a carta é uma das que o CEP conhece (`I-MR` vira `imr`, `Xbar-R` vira `xbarr`). O posto é achado pelo nome; com "Criar os postos que o arquivo cita e não estão cadastrados" marcado (de saída), o posto que falta é criado na importação, e desmarcado ele é erro.

A prévia mostra cada linha do arquivo como **nova**, **atualiza a que existe** ou o erro dela (falta um campo, número ou data que não se lê, LIE maior que o LSE, amostra fora de 1 a 1000, carta desconhecida, linha repetida no arquivo), e o resumo no alto. "Importar N linhas" grava só as que passaram. Uma linha que já existe (o mesmo posto e característica no plano de controle, o mesmo posto e o que no plano de inspeção, o mesmo código de instrumento, o mesmo nome de posto) é atualizada só nos campos que o arquivo traz: um arquivo com o posto, a característica e o LSE muda só o LSE.

### Medições de um equipamento

Com "Medições (lançamentos do CEP)" a tela traz as medições que um equipamento (uma máquina de medir, um calibrador eletrônico, um sistema de visão) salva em CSV, uma medida por linha ou várias na mesma célula, separadas por espaço ou `|`. Cada linha diz a **característica**, a **data e hora** (a data com a hora junto, como `2026-12-10 08:30`, ou a hora numa coluna à parte), os **valores** e, se quiser, o **posto** e o **lote**. A característica acha a linha do plano de controle; o posto só é preciso quando ela está em mais de uma linha. A linha do plano precisa dos limites congelados na tela CEP, como no lançamento à mão.

As linhas do arquivo com a mesma linha do plano, o mesmo momento e o mesmo lote formam um lançamento, que tem de fechar subgrupos inteiros do tamanho dos limites; senão todas as linhas dele ficam com erro na prévia. Um lançamento igual a um que já está gravado (a mesma linha do plano, momento, lote e valores) não entra de novo, então importar o mesmo arquivo duas vezes não duplica nada. Aqui o posto que falta é sempre erro.

Depois de "Importar", a tela mostra a fase II de cada linha do plano que recebeu medições, com os subgrupos desde a primeira medição importada, os sinais e os lotes suspeitos, e "Ver no CEP" abre a carta da linha.

## Arquivos com problema

Um arquivo ruim não derruba o app. Se uma operação da unidade não se lê (cortada no meio, ou ainda chegando pela pasta sincronizada) ou se um registro de uma coleção não tem o formato que o app espera (por exemplo, gravado por uma versão mais nova do app), a unidade abre do mesmo jeito: o arquivo ou o registro fica de fora e o resto segue normal. O Início mostra então o quadro "Arquivos com problema", com o arquivo (ou a coleção), o problema e o que fazer: esperar a sincronização ou tirar a operação da pasta `ops` (guardando uma cópia), e atualizar o app quando os registros vêm de uma versão mais nova.

A configuração do app corrompida volta ao padrão. O manifesto da unidade corrompido, ou de um formato mais novo, não abre a unidade, e a mensagem diz qual arquivo e por quê. O modelo do projeto corrompido, a gravação do gêmeo cortada e o CSV com linhas quebradas viram mensagens na tela de onde vieram.

## Cópias e conferência

A tela Cópias e conferência (grupo Unidade) guarda a unidade num arquivo único e confere se nada se estragou.

"Copiar a unidade" grava um `.zip` datado com tudo o que está na pasta da unidade, mais um índice com o código de conferência (SHA-256) de cada arquivo. De saída, as cópias vão para uma pasta ao lado da unidade, com o mesmo nome terminado em `_copias`, fora da pasta sincronizada; o campo "Pasta das cópias" escolhe outra (outro disco, por exemplo). Com o salvamento automático desligado, salve antes de copiar.

"Conferir a unidade" lê cada operação da pasta `ops` e diz:

- a operação que não se lê;
- o arquivo cujo nome não confere com a operação dentro dele (copiado ou renomeado à mão);
- a mesma operação em dois arquivos com conteúdos diferentes;
- a operação com data no futuro (relógio adiantado);
- os registros que não se leem;
- comparando com a última cópia boa: a operação que mudou ou sumiu depois dela. As operações são gravadas uma vez e nunca mudam, então qualquer diferença é um arquivo estragado ou mexido à mão.

A conferência diz também de quando é a última cópia boa (a mais nova que abre e cujos arquivos conferem com o índice) e quantas cópias da pasta não abrem.

A lista mostra cada cópia, com a data (UTC), o número de operações e a situação. "Restaurar…" abre a cópia numa pasta nova (de saída, ao lado da unidade, com `_restaurada_` e a data), conferindo cada arquivo; a unidade de agora não é tocada. A pasta nova tem de não existir ou estar vazia.

## Análise crítica do mês

A tela Análise crítica do mês (grupo Análises) prepara a reunião mensal da qualidade com a direção. Ela abre no mês anterior ao de hoje; as setas e o campo `AAAA-MM` trocam o mês, e os botões de "Gravadas" voltam aos meses que já têm ata.

Na tela ficam:

- os seis números principais em cartões (PPM de cliente, reclamações, PPM interno, custo das NC, menor Cpk real e conformidade das auditorias), com o mês anterior inteiro e a variação, em âmbar o que piorou;
- os outros números numa tabela; os que não têm dado nos dois meses ficam juntos numa linha só, no fim;
- o Pareto das peças não conformes do mês por defeito, com a parte de cada um e o acumulado;
- o que está pendente, isto é, os cartões do Início que pedem ação: os de hoje ou, depois de gravada a ata, os do retrato dela;
- as ações em aberto na análise anterior que fecharam desde então, as que continuam e as novas;
- a ata da reunião: os participantes e as decisões.

"Gravar a ata" guarda os participantes e as decisões do mês na coleção `analises_criticas`, uma por mês, com quem gravou e quando. "Exportar HTML e PDF" grava a ata e o relatório `analise_critica_AAAA-MM` nos relatórios da unidade. O relatório traz os cartões do painel, o mês comparado com o anterior, a capacidade real, as auditorias, os clientes e os fornecedores (como o relatório do painel), e depois o Pareto, os documentos por revisar ou aprovar, as ações em aberto com o prazo e a ata.

Ao gravar a ata, a unidade guarda com ela um retrato datado: os cartões, os documentos por revisar ou aprovar e as ações em aberto naquele dia. O relatório de um mês passado mostra o retrato, e não o estado de hoje. Corrigir a ata ou exportar de novo em outro dia não troca o retrato; "Refazer o retrato" troca. Os números do mês e o Pareto são sempre calculados do mês escolhido.

A comparação usa a análise anterior mais recente que tem retrato. Uma ação que mudou de texto ou de prazo continua a mesma; a que sumiu da lista conta como fechada, tenha sido feita, encerrada ou tirada. As atas gravadas antes da versão 0.67.0 não têm retrato: elas mostram o estado de hoje até a ata ser gravada de novo, e o retrato fica com a data desse dia.

## Aprovadores

A tela Aprovadores (grupo Unidade) diz quem aprova a **revisão dos documentos**, o **encerramento do 8D** e as **auditorias**. Aprova sempre quem está com a unidade aberta (o nome com que ela foi aberta), confirmando o seu PIN, de 4 a 8 algarismos; ninguém digita o nome de outra pessoa.

A lista começa vazia, e o primeiro aprovador é quem está com a unidade aberta: ele se cadastra com o seu PIN e os documentos que aprova. Depois, cada aprovador novo é cadastrado (ou mudado, ou tirado) por alguém que já está na lista, que confirma com o próprio PIN em "Seu PIN". Para trocar o PIN de alguém, use "Editar" e digite um PIN novo; deixar o PIN novo vazio mantém o de antes.

O PIN não fica na unidade: ela guarda um sal aleatório e um código calculado do sal e do PIN (SHA-256 repetido), que não permite descobri-lo; a conferência calcula o mesmo e compara. Cinco PINs errados seguidos da mesma pessoa travam a aprovação dela até o programa ser aberto de novo.

Onde se aprova:

- **Revisões**: "Aprovar como ..." na revisão a aprovar. Quem fez a revisão não a aprova.
- **8D**: depois de encerrado, a D8 mostra "Encerramento a aprovar" e o PIN; aprovado, diz por quem e quando.
- **Auditorias em camadas**: a lista das auditorias feitas ganhou a coluna Aprovação, com "Aprovar". O auditor não aprova a própria auditoria.

As aprovações do 8D e da auditoria ficam na coleção `aprovacoes`, uma por documento; a da revisão fica na própria revisão, como antes. As revisões aprovadas antes, com o nome digitado, continuam como estavam.

## Qualificação dos operadores

A tela Qualificação dos operadores, no grupo Unidade, mostra quem está treinado em cada posto. A matriz de um posto tem uma coluna por linha do plano de controle (a característica) e por instrução do plano de inspeção (o que se inspeciona, com "(inspeção)"), e uma linha por pessoa treinada em alguma delas. Cada célula diz até quando a pessoa está qualificada, pelo último treinamento naquela linha: "até 2027-12-11", "qualificada" quando o treinamento não vence, "vencida em …" em âmbar forte, e "–" sem treinamento. O que vence nos próximos 30 dias também sai em âmbar.

"Registrar treinamento" grava, para a pessoa, a linha escolhida ou todas as linhas do posto de uma vez, a data, a validade em meses (0: não vence; de saída, 12) e o instrutor. Um treinamento novo na mesma linha passa por cima do anterior a partir da data dele. Abaixo vêm os treinamentos registrados do posto, com "Remover" para desfazer um lançamento errado. No alto ficam quantas pessoas estão nas matrizes, quantas qualificações estão vencidas e quantas vencem em 30 dias; no Início, o cartão "Qualificações vencidas" acende quando há alguma.

A auditoria em camadas e a NC dizem se quem fazia a operação estava qualificado. Na auditoria, o campo "Operador" vem com o próprio auditor na camada do operador (nas outras, escreva quem operava o posto), e cada item mostra o estado dessa pessoa naquela linha na data da auditoria, em âmbar quando vencida ou sem treinamento; os itens não conformes também. Na NC, o campo "Operador" mostra ao lado o estado da pessoa na data da NC: na linha da característica, quando o posto tem uma, ou o pior estado entre as linhas do posto. A NC aberta de um item de auditoria já vem com o operador da auditoria.

## Postos

A tela Postos lista os postos da unidade. Cada posto tem nome, área, descrição, atividades, pessoas expostas por turno, equipamentos de proteção, o modelo `.ron` e o objeto do modelo que ele representa.

- **Novo posto** e **Gravar** criam ou alteram um posto. **Remover** apaga o posto da unidade.
- **Importar postos do modelo** lê um arquivo `.ron` e sugere um posto para cada processador, combinador ou separador que ainda não tem posto. Marque os que quiser e use "Criar os postos marcados".
- **Atualizar** lê as alterações que outras pessoas gravaram. O programa também atualiza sozinho a cada cinco segundos.

## Simulação de qualidade

A tela roda o modelo do projeto. Escolha o número de replicações e use "Rodar". A simulação roda em segundo plano e a janela continua respondendo. O rótulo "Origem: Simulado" fica sempre visível, porque tudo o que aparece aqui vem do modelo e não de medições da fábrica.

O resultado traz:

- **Resumo** com a média e o intervalo de confiança de 95 % de cada indicador: concluídos, entregues, refugados, rendimento de primeira passagem, rendimento acumulado, percentual de refugo e de retrabalho, escape de defeitos ao cliente, defeitos por unidade, DPMO e eficácia da inspeção.
- **Pareto** dos defeitos por tipo e por posto.
- **Capacidade** das características medidas no modelo (Cp, Cpk, Pp e Ppk).

Os botões "Gravar relatório HTML" e "Gravar CSV das medições" escrevem os arquivos na pasta `relatorios/` da unidade.

## Custo da qualidade

No alto fica o que a unidade registrou, sem precisar de modelo: a soma dos lançamentos e do custo das não conformidades, a parte das falhas e uma barra por categoria.

Abaixo, "Calcular com o modelo do simulador" usa o modelo do projeto. Escolha o número de replicações e use "Rodar". O cálculo roda em segundo plano. Os custos do modelo aparecem com o rótulo "Origem: Simulado". A tabela mostra, para as quatro categorias (prevenção, avaliação, falha interna e falha externa), a média, o intervalo de confiança de 95 %, os lançamentos digitados e o total. Abaixo ficam os custos por posto e por defeito.

Os **lançamentos digitados** (treinamento, calibração, garantia, devoluções) têm categoria, descrição, valor e posto, e ficam gravados na unidade. Eles entram no total na próxima vez que você rodar, junto com o custo das não conformidades. Um lançamento digitado errado sai com "Remover", na própria linha, e o total muda ao rodar de novo.

Remover pede confirmação em todas as telas do app: o primeiro clique troca o botão por "Confirmar" (em vermelho) e "Cancelar", e só o segundo apaga. Vale para os lançamentos, as linhas dos planos e o 8D.

Desfazer e Refazer, na barra de baixo, valem em todas as telas que gravam na unidade. Desfazer volta a sua última gravação feita desde que o app abriu (um registro gravado, alterado ou removido volta ao que era). Fora dos campos de texto, Ctrl+Z desfaz e Ctrl+Y ou Ctrl+Shift+Z refazem. Na tela Modelo os atalhos ficam com o editor do modelo. Se outra pessoa mudou o mesmo registro depois, nada é desfeito e a barra avisa.

"Rodar e comparar" calcula um segundo modelo com os mesmos números aleatórios e mostra a diferença entre os totais e se ela é significativa. "Gravar HTML do custo da qualidade" escreve `relatorios/custo_qualidade.html`.

## Ações em aberto

A tela Ações em aberto junta numa lista o que ainda falta fazer: as tarefas de contenção (D3), as ações corretivas (D5 e D6) e as ações preventivas (D7) dos 8D abertos, e cada não conformidade aberta, que pede decidir a disposição e, depois, cumpri-la e encerrar, cada reclamação de cliente ainda sem resposta, com o prazo do cliente, e cada item não conforme de auditoria. A lista vai pelo prazo, da mais antiga à mais nova, com as sem prazo no fim. Cada linha diz o prazo, a situação ("atrasada há 3 dias", "vence hoje", "vence em 5 dias"), a ação, o tipo, o responsável, a origem (o 8D ou a NC) e o posto. O que venceu, o que vence hoje e o que não tem prazo ou responsável saem em âmbar.

No alto ficam quantas estão em aberto, quantas atrasadas, quantas vencem nos próximos 7 dias e quantas estão sem prazo ou responsável. Os filtros escolhem um responsável, um tipo ou só as atrasadas, para a conversa com cada pessoa. "Feita" marca a tarefa como feita e grava no 8D; numa NC, "Encerrar NC" encerra, e só fica ativo com a disposição decidida. "Abrir" leva ao 8D ou ao formulário da NC, para mudar o prazo, o responsável ou o texto. No Início, o cartão "Ações vencidas" conta as atrasadas e acende quando há alguma.

O item não conforme de uma auditoria em camadas, enquanto não tem NC, é uma ação do tipo **Auditoria**, com o responsável e o prazo dados na auditoria. "Feita" grava no item o dia em que ele foi corrigido; "Abrir NC" registra a NC ligada ao item, que segue na lista como as outras; "Abrir" leva à auditoria.

## Não conformidades

A tela Não conformidades é o registro do que saiu fora do especificado. Cada não conformidade (NC) tem a data, o posto, o nó do modelo, a característica (quando é medida), o defeito, a quantidade de peças, a origem (interna, cliente ou fornecedor), a disposição (pendente, refugo, retrabalho, concessão ou devolução), o custo, uma descrição e, para a lista de ações em aberto, o responsável e o prazo para encerrar, e quem fazia a operação (o operador, com a qualificação dele ao lado; veja Qualificação dos operadores). Com um projeto aberto, o nó, a característica e o defeito também podem sair dos menus ao lado de cada campo, com o que o modelo tem. Sem projeto, digite.

A origem externa ganha campos próprios. Uma **reclamação de cliente** guarda o cliente, o número da reclamação, em quantos dias o cliente quer a resposta (sem acordo, 10) e a data em que foi respondida. O formulário mostra os dois prazos que contam da data da NC: a contenção em 24 h e a resposta com o 8D. A resposta pendente entra nas Ações em aberto, com o prazo, e "Respondida" lá grava a data de hoje; na tabela das NC, a origem diz o cliente e a reclamação e fica em âmbar quando a resposta venceu. Uma **NC de fornecedor** guarda o fornecedor e o lote recebido. Nas outras origens, o campo **Lote ou OP** guarda o lote ou a ordem de produção das peças; na tabela, ele aparece junto da origem. Os clientes e os fornecedores já usados aparecem no menu ao lado do campo.

No alto ficam as NC abertas, as peças, o custo total e as que ainda não têm disposição (em âmbar). "Nova não conformidade" abre o formulário, que fica recolhido quando já há registros. "Registrar" grava a NC, e "Editar" numa linha traz a NC de volta ao formulário para corrigir. Com muitas NC, o registro mostra as 100 mais recentes ("Mostrando 100 de 5000" no alto), e "Mostrar mais 100", no fim da lista, traz as seguintes. Uma NC só encerra com a disposição decidida, e "Reabrir" volta atrás. Remover pede confirmação, e Desfazer vale para tudo.

Abaixo do registro, o Pareto das NC mostra onde agir primeiro. Escolha o período (esta semana, este mês, o mês passado, todo o histórico ou um intervalo de datas), o agrupamento (por defeito, por posto, por nó ou por origem) e o que somar (peças ou custo). Ao lado do gráfico, a tabela dá o valor, a % e a % acumulada de cada grupo, com os grupos até 80 % em destaque, e a linha de baixo diz quanto o maior grupo representa. "Exportar HTML e PDF" grava `relatorios/pareto_nc.html` e `relatorios/pareto_nc.pdf` na unidade, com as NC, as peças e o custo do período, o gráfico com a curva acumulada e a tabela, para levar à reunião da semana ou do mês.

"Abrir 8D" começa um 8D com o problema já descrito: o defeito, onde, quando e quantas peças. Com o lote preenchido, a contenção já vem com "Segregar o lote", com o responsável da NC e o prazo de hoje. Numa reclamação de cliente ou NC de fornecedor, o "como foi percebido" já vem com o cliente e a reclamação, ou o fornecedor e o lote. Quando o 8D é gravado, a NC passa a apontar para ele, e o botão vira "Ver 8D". O custo das NC entra no Custo da qualidade na próxima vez que você rodar: a reclamação do cliente como falha externa e o resto como falha interna.

## Produção

A tela Produção (grupo Ações e registros) recebe o apontamento de cada posto por dia, ou por turno: as peças produzidas (boas e ruins) e, delas, as refugadas e as retrabalhadas. Sem data, vale hoje; o refugo e o retrabalho não podem passar das produzidas. Com a produção, as perdas viram taxa:

- **PPM interno**: peças refugadas e retrabalhadas por milhão produzido;
- **Refugo** e **Retrabalho**, em % das produzidas;
- **Primeira passada (FPY)**: as peças que saíram boas sem retrabalho, em %.

A tela escolhe o período (o mesmo seletor do painel) e mostra as taxas dele, a tabela por posto (do maior PPM para o menor, com o posto acima do PPM do período em âmbar) e os apontamentos do período, cada um com "Editar". A faixa "No período" do Início compara as taxas com o período anterior.

**Produção lida do gêmeo.** Na seção "Produção lida do gêmeo", "Acrescentar" guarda o caminho de uma gravação do gêmeo digital (a pasta da sessão, a pasta das sessões, que dá a mais recente, ou um `.jsonl`; relativo à pasta da unidade ou absoluto). Da gravação saem, por nó e por dia, as peças produzidas (o contador `Outputs` do nó), o refugo (`Scrap`) e o retrabalho (`Rework`), com o selo Real e sem gravar nada nos apontamentos. Cada nó vai para o posto da unidade ligado a ele; o nó sem posto aparece pelo nome, com aviso. Num posto e dia que o gêmeo mediu, ele vale: os apontamentos à mão daquele posto e dia saem da soma, na tela e no painel. A gravação é lida de novo quando os arquivos mudam, então uma sessão em andamento vai somando. "Tirar" tira a gravação da lista, e os arquivos ficam.

## Rastrear lote

A tela Rastrear lote (grupo Ações e registros) responde, numa busca só, "o que aconteceu com este lote?", para uma reclamação ou para decidir um recall. Digite o lote ou a OP; a busca ignora maiúsculas e espaços nas pontas e aceita parte do número (`L-010` acha `L-0101`, `L-0102` e `L-0103`). A linha do tempo junta, por data:

- o **recebimento** do lote (fornecedor, peças e documento);
- as **medições** lançadas pelo plano de controle com esse lote, com a situação na carta: "sinal no subgrupo k" quando um subgrupo do lançamento deu sinal, "suspeito" quando um sinal depois pôs o lote sob suspeita (como no cartão de reação) e "sem sinal";
- as **NC** com o lote, com a disposição;
- os **8D** das NC do lote e os que citam o lote no problema ou numa contenção, e cada **contenção** que o cita, feita ou pendente.

O que pede atenção (sinal, suspeita, NC ou 8D abertos, contenção pendente) sai em âmbar, e "Abrir" leva à NC ou ao 8D. "Exportar HTML e PDF" grava `relatorios/rastreio_lote_<lote>.html` e `.pdf`. A tela não grava nada na unidade.

Antes da busca, "Lotes recentes" lista os últimos lotes que a unidade conhece, com as NC abertas de cada um; clique num deles para rastreá-lo.

## Expedição e recebimento

A tela Expedição e recebimento (grupo Ações e registros, depois de Produção) tem dois lados. Na **Expedição**, cada remessa diz o dia, o cliente, as peças expedidas e, se quiser, a nota ou o romaneio. No **Recebimento**, o dia, o fornecedor, o lote recebido, as peças e o documento. Sem data, vale hoje; o menu "já usados" ao lado do nome traz os clientes ou fornecedores já digitados, para não escrever o mesmo de dois jeitos.

No período escolhido, a tela mostra a tabela por cliente (expedidas, peças reclamadas e PPM) ou por fornecedor (recebidas, peças com NC e PPM), com quem está acima do PPM do período em âmbar, e a lista das remessas, cada uma com "Editar". As remessas dão a base do PPM de cliente e do de fornecedor no painel do Início e no relatório dele.

No lado Recebimento, "Ficha" em cada fornecedor grava `relatorios/ficha_fornecedor_<nome>.html` e `.pdf` na unidade, para a reunião com ele. A ficha traz, no período escolhido: as peças recebidas, o PPM e o do período anterior, as NC e as peças delas, os lotes com NC e o custo; um destaque com a tendência do PPM (em âmbar quando subiu); a tabela das NC do período, com o lote, o defeito, a disposição, o custo e o 8D de cada uma (aberto ou encerrado); e a tabela dos lotes recebidos, com os que tiveram NC marcados.

## Planos

A tela Planos guarda, por posto, o plano de controle (característica, limites, método de medição, frequência, carta e a reação ao sinal) e o plano de inspeção (o que, como, quando e quem). Cada linha pode ser incluída, editada e removida. A carta é escolhida num menu com as cartas que o CEP e as ferramentas leem (I-MR, X̄-R, X̄-S, p, np, c, u), e os limites e o alvo aparecem com a vírgula decimal da língua. O botão "Sugerir do modelo" lê o modelo do projeto e propõe uma linha de controle para cada característica com limites e uma linha de inspeção para cada estação de inspeção, ligadas ao posto pelo objeto. As sugestões só vão para a unidade quando você clica em "Gravar as sugestões".

**Lançar medições** em cada linha do plano de controle é a coleta do dia a dia. Ao lado dos valores, o campo **Lote** diz o lote ou a ordem de produção das peças medidas; ele fica para os lançamentos seguintes, até você trocar. Digite o subgrupo do turno (os valores separados por espaço ou ponto e vírgula, com vírgula ou ponto decimal) e use "Lançar": o lançamento fica guardado na unidade e os limites congelados da característica no CEP são aplicados na hora, sobre todos os lançamentos da linha em ordem (fase II). O quadro mostra a carta, e um sinal num subgrupo novo aparece em vermelho com a reação da linha, abre o cartão de reação na tela CEP e acende o painel do Início. Os limites usados são os do nó da linha (o do modelo de onde ela veio ou o do posto) e, sem esses, os sem nó. O número de valores tem de fechar subgrupos inteiros do tamanho dos limites. Sem limites congelados, o quadro pede para congelá-los na tela CEP; uma característica com carta por atributos não se lança por valores. "Ver a carta no CEP" leva à tela CEP com a carta e os cartões.

Num sinal, o quadro e o cartão de reação no CEP dizem os **lotes suspeitos**: os lotes dos subgrupos depois do último subgrupo sem sinal antes dele até o último lançado, por exemplo "Lotes suspeitos: L-0103 (subgrupos 3 a 4)". É a resposta para "quais lotes foram afetados entre o último subgrupo bom e o sinal". "Abrir 8D" no cartão leva esses lotes ao 8D: a contenção ganha "Segregar os lotes", depois da reação do plano, e o "Quanto" da D2 diz os lotes. Os subgrupos lançados sem lote não entram na lista.

Ao editar uma linha de inspeção aparece o painel de amostragem por atributos. Você pode projetar o plano pelos quatro números (p1, alfa, p2 e beta, simples ou duplo) ou digitar n e c. A tela mostra a probabilidade de aceitação em p1 e em p2, o AOQL para o lote informado e a curva característica de operação. "Usar este plano na linha" leva o plano para a linha, e "Gravar HTML da amostragem" escreve `relatorios/plano_amostragem.html`. Planos de uma tabela que a empresa tenha o direito de usar entram por CSV (`nome;n;c` ou `nome;n1;c1;r1;n2;c2`).

## Auditorias em camadas

A tela Auditorias em camadas confere, no chão de fábrica, que o plano de controle está sendo seguido. Cada posto com plano de controle ou de inspeção é auditado em três camadas: o **operador**, o **líder** e o **gerente**, cada uma na sua frequência (de saída, todo dia, toda semana e todo mês; mude os dias no alto da tela e use "Gravar as frequências").

A **agenda** traz, para cada posto e camada, a última auditoria, a próxima (a última mais a frequência; quem nunca auditou, hoje) e a situação. A atrasada fica em âmbar e entra no cartão "Auditorias atrasadas" do Início. "Auditar" começa a auditoria de hoje com a lista de verificação do posto: um item por linha do plano de controle, que pergunta se a característica está sendo medida com o método, na frequência e na amostra do plano e registrada, e lembra a reação da linha, para o auditor conferir que o operador sabe o que fazer. Depois vêm as linhas do plano de inspeção do posto, marcadas "Plano de inspeção": cada uma pergunta se o que a linha manda inspecionar está sendo inspecionado do jeito, na hora, por quem e com a amostragem do plano, e registrado. Um posto só com plano de inspeção também entra na agenda, e o item de inspeção não conforme abre a NC com o defeito "Inspeção não seguida" e sai nas listas com "(inspeção)". Cada item fica conforme, não conforme ou não se aplica, com uma observação. O auditor de saída é o autor da unidade, e a data pode ser mudada para lançar uma auditoria feita em papel.

Abaixo vêm as **auditorias feitas**, com quantos itens ficaram conformes (os que não se aplicam não contam), e os **itens não conformes**. "Abrir NC" num item registra a não conformidade com o posto, a característica, o defeito "Controle não seguido" e a observação, e abre o formulário dela para completar; o item fica ligado à NC, e o botão vira "Ver NC". Na auditoria, o item marcado como não conforme pede quem corrige e até quando, e "já corrigido" o encerra sem NC. Até lá, ele fica nas Ações em aberto.

A **conformidade por posto e camada** mostra, no período escolhido (esta semana, este mês, mês passado, tudo ou um intervalo), os itens conformes em % dos que valem e quantas auditorias, para cada posto em cada camada e no total, com a linha da unidade quando há mais de um posto. O posto de menor conformidade vem primeiro, e o que ficou abaixo de 100 % sai em âmbar. "Exportar HTML e PDF" grava `relatorios/auditorias_camadas.html` e `.pdf`: os números do período (auditorias, itens conformes, itens não conformes com quantos estão sem NC e as atrasadas na agenda), um destaque com o que pede atenção, a conformidade por posto e camada, a agenda, as auditorias feitas e os itens não conformes com a NC de cada um.

## PFMEA

A tela PFMEA (grupo Ações e registros) é a FMEA de processo da unidade, ligada ao plano de controle. Cada linha é um modo de falha de um posto, com a etapa, a característica, o efeito e a severidade (S), a causa e a ocorrência (O), o controle de prevenção, o controle de detecção e a detecção (D), e a ação recomendada com responsável e prazo. Com S, O e D de 1 a 10, a tela calcula a prioridade de ação (AP: alta, média ou baixa, pela tabela AIAG-VDA da família, a mesma da ferramenta FMEA) e o NPR (S × O × D). A lista vem por posto, com a AP alta e o maior NPR primeiro; a AP alta sai em vermelho e a média em âmbar.

Em "Controles do plano", o modo marca as linhas do plano de controle do posto que fazem a detecção dele. A cobertura, em âmbar, mostra o que falta nessa ligação:

- **linha do plano sem modo de falha**: nenhum modo aponta para ela. "Novo modo" começa um modo com o posto, a característica, o método da linha como controle de detecção e a linha já marcada;
- **modo sem controle no plano**: severidade 9 ou 10, ou AP alta, sem nenhuma linha do plano que o detecte.

Os indicadores no alto contam os modos de falha, os de AP alta e as lacunas no plano.

**Revisar depois do 8D.** Todo 8D encerrado aparece em "Revisar a PFMEA depois do 8D" até revisar alguma linha da PFMEA. "Revisar" filtra a lista pelo posto do 8D e abre a revisão: edite a ocorrência e a detecção do modo de falha que as ações mudaram e grave, use "Novo modo pelo 8D" (o problema do 8D como modo e a causa raiz confirmada como causa) ou marque "Revisada" na linha que não mudou. A linha guarda o 8D e a data da revisão, e o 8D fica com a FMEA atualizada (D7).

**Importar da FMEA das Ferramentas.** Uma FMEA feita num estudo das Ferramentas entra na PFMEA pelo menu "Importar da FMEA das Ferramentas", no posto escolhido no formulário, com etapa, modo, efeito, S, causa, O, prevenção, detecção, D e ação. Uma linha com o mesmo posto, modo e causa de uma que já existe fica de fora.

**Exportar HTML e PDF** grava `relatorios/pfmea.html` e `relatorios/pfmea.pdf` na unidade: os números, a cobertura do plano num destaque e a tabela de todas as linhas.

## Revisões

A tela Revisões controla as revisões dos documentos: o **plano de controle**, o **plano de inspeção** e a **PFMEA** de cada posto, e os **limites congelados do CEP** da unidade. Cada revisão tem o número (1, 2, 3...), a data, o autor, o motivo, o que mudou desde a anterior e quem aprovou.

No alto fica a **lista mestra dos documentos**: cada documento de cada posto com conteúdo, e os limites do CEP da unidade inteira, com a situação (sem revisão, mudou depois da rev. N, aguardando aprovação ou aprovada, em âmbar quando pede alguém), a revisão que vale, a data e quem aprovou. "Abrir" leva ao posto da linha, e "Exportar HTML e PDF" grava a lista em `lista_mestra`. Abaixo, escolha o posto: a tela mostra o plano de controle, o plano de inspeção e a PFMEA dele, cada um com a sua revisão, e depois os limites do CEP.

Cada posto revisa os seus documentos sem mexer nos dos outros. Um posto que ainda não tem revisão própria fica com a parte dele da última revisão da unidade inteira (as revisões feitas antes desta versão valiam para a unidade inteira): a revisão aparece como "1 (unidade)", e a primeira revisão do posto continua a numeração, como rev. 2.

Ao criar uma revisão, o app guarda o retrato do documento naquele momento. O que mudou sai da comparação com o retrato da revisão anterior, sem ser escrito à mão: "incluído", "removido" e "alterado", com os campos que mudaram. Se o documento muda depois da última revisão, a tela diz "mudou depois da rev. N" em âmbar, com a lista das mudanças, e pede o motivo da revisão nova. Sem mudanças, não há revisão nova.

A revisão nova fica "a aprovar". Aprova quem está com a unidade aberta, se está na lista de aprovadores de revisões (tela Aprovadores): ele digita o seu PIN em "Aprovar como ..." e usa "Aprovar"; ninguém digita o nome de outra pessoa. Quem fez a revisão não pode aprovar a própria, e um documento que mudou depois da revisão pede outra revisão antes de aprovar. No Início, o cartão "Documentos a revisar" conta os documentos sem revisão, com mudanças por revisar ou à espera de aprovação.

"Exportar HTML e PDF" grava o documento nos relatórios da unidade (`plano_controle`, `plano_inspecao`, `pfmea` e `limites_cep`), com a revisão no rodapé: "Rev. 3 de 2026-12-04, aprovada por Bruno em 2026-12-05", ou "aguardando aprovação", ou "com mudanças depois da revisão". Com revisões por posto, o rodapé diz a de cada posto: "Fresa: rev. 1 aprovada; Torno CNC: rev. 2 aprovada". O relatório da PFMEA exportado pela tela dela também leva a revisão.

## Datas

As datas aparecem no formato da língua: 22/12/2026 em português, espanhol, francês e italiano; 2026-12-22 em inglês. Num campo de data, escreva ou clique no calendário ao lado. Campo vermelho é data que não existe ou que vem antes da outra do período. No arquivo a data continua `AAAA-MM-DD`.

## 8D

A tela 8D lista os 8D da unidade e abre um para edição. As oito disciplinas ficam numa linha no alto, com ✔ nas feitas e a seguinte em destaque; clique numa delas para abri-la embaixo, com o texto que explica o que ela pede. O alto não rola: o Gravar, a situação e o andamento ficam sempre à vista. A contenção atrasada em relação a hoje é avisada em vermelho. O 8D aberto de uma reclamação de cliente mostra no alto a reclamação e os dois prazos dela: a contenção até 24 h depois (feita quando todas as tarefas da D3 estão feitas, vencida em vermelho) e a resposta ao cliente até o prazo combinado, com a situação ("atrasada há 2 dias", "vence hoje") ou a data em que foi respondida. Na causa raiz, cada causa tem a categoria dos 6M e a marca de confirmada por dado, e sob cada causa ficam os porquês. As ações têm verificação por dado (carta ou estudo no modelo) e a prevenção registra a atualização da FMEA e do plano de controle e as ações preventivas (o mesmo padrão em outra linha, um treinamento), com prazo e responsável como as tarefas de contenção; a D7 só fica completa com todas feitas. Contenção, ações corretivas e preventivas vencidas aparecem em vermelho no 8D e na lista de ações em aberto.

Na D6, uma ação com verificação por "carta de controle" pode ser conferida pelo CEP. Escolha a característica (com o nó) entre as que têm medições lançadas pelo plano de controle e limites congelados, e a data em que a ação passou a valer (vazia, vale o prazo da ação). "Verificar com o CEP" divide as medições nessa data e passa os dois lados pela fase II com os mesmos limites congelados: a tabela mostra, antes e depois, os subgrupos, a média, quantos subgrupos têm sinal e o Cpk contra a especificação da linha do plano. A ação é dada como eficaz quando o Cpk sobe e chega a 1,33; sem LIE nem LSE no plano, quando cai a fração de subgrupos com sinal. O resultado preenche o indicador, o antes, o depois e a marca de melhora confirmada, que você ainda pode mudar. São precisos ao menos 2 subgrupos de cada lado. Se a ação melhorou e ainda há sinais depois dela com os limites de antes, o processo mudou: a tela lembra de congelar limites novos no CEP. O 8D só encerra quando D1 a D7 estão completas, com o botão "Encerrar o 8D". O resto se grava sozinho: quando você sai do campo ou para de escrever por um instante, a mudança vai para a unidade ("Tudo gravado"). "Gravar" faz o mesmo na hora. Sem título, o 8D não é gravado. Com o salvamento automático da unidade desligado, as mudanças do 8D esperam o Salvar, como as das outras telas. O 8D encerrado fica travado; "Editar o 8D encerrado" libera os campos, e a data de encerramento e a aprovação continuam as mesmas. Se o 8D gravado muda com o 8D aberto (Desfazer, Refazer ou outra pessoa), a tela recarrega quando não há mudanças por gravar. Quando há, o rascunho fica, um aviso em vermelho diz que gravar troca o gravado pela tela, e você escolhe entre "Recarregar o gravado" e "Gravar o que está na tela". Desfazer a criação de um 8D aberto volta à lista.

Quando a causa não aparece, o botão "Enviar para a carteira do UTSim LSS" pede a pasta da carteira, o nome e o e-mail, e cria uma ideia na carteira com o 8D anexado. O número da ideia fica guardado no 8D.

## CEP

A tela abre com o quadro das características medidas pelo plano de controle, uma por linha: os últimos 30 subgrupos num traço pequeno com os limites, os sinais, o Cpk e a data da última medição. Quem está fora de controle agora vem primeiro. "Ver carta" abre a carta da característica, com os cartões de reação e a capacidade ao longo do tempo. As fases I e II com arquivo e a comparação com o simulado ficam recolhidas abaixo; clique no título para abrir.

A tela CEP importa o CSV de uma característica (valores individuais ou subgrupos), calcula a carta de fase I com as regras de Western Electric e mostra os sinais. "Congelar limites" guarda os limites na unidade. A fase II aplica esses limites a dados novos, e cada subgrupo com sinal abre um cartão de reação com a reação escrita na linha do plano de controle escolhida. "Abrir 8D" no cartão começa um 8D com o problema já descrito (a característica, a regra, o subgrupo, os dados e a data dos limites), o posto da linha do plano e a reação do plano como a primeira ação de contenção, e marca o cartão como tratado. A origem do dado (Real ou Simulado) fica sempre visível.

Num projeto, os limites congelados ficam ligados ao modelo e ao nó da característica. Quando a mesma característica aparece em mais de um nó, o menu "Nó" escolhe qual, e cada nó guarda os seus limites; a linha "Limites do nó ..." sob os limites diz de qual nó eles são. A fase II, a gravação do gêmeo e o 8D usam os limites do nó escolhido. Sem projeto (estudo avulso), valem os limites guardados sem nó, como antes.

Num projeto com gravação do gêmeo, os dados podem vir dos sensores. "Ler a gravação" lista as tags com valores numéricos, com o nó do modelo de cada uma quando o mapeamento do gêmeo liga a tag a ele e o número de leituras. Escolha a tag e use "Calcular com a gravação": a fase I usa as leituras boas daquela tag, na ordem gravada e cortadas no tamanho do subgrupo, com a origem Gêmeo e o SHA-256 da gravação. Leituras ruins, incertas ou sem número ficam de fora, e um aviso diz quantas. Na fase II, "Aplicar à gravação" lê a gravação de novo, de modo que uma sessão em andamento traz as leituras que chegaram depois, e aplica os limites congelados da característica. O botão ↻ relê a lista de tags.

**Medições do gêmeo.** Quando a unidade tem gravações do gêmeo (as da tela Produção) e o mapeamento do gêmeo tem regras com a medida `Characteristic` (`Caracteristica`), o que a linha mede de cada característica entra sozinho nos lançamentos do plano de controle. "Trazer as medições do gêmeo", no alto da tela, lê as gravações: o nó da regra vai para o posto ligado a ele (o do mesmo modelo, quando há mais de um) e o nome em `characteristic` vai para a linha desse posto com o mesmo nome, sem diferença de maiúsculas. As leituras de cada linha formam subgrupos do tamanho dos limites congelados, na ordem gravada, e cada subgrupo completo vira um lançamento com o autor "gêmeo" e a hora da última leitura. O subgrupo incompleto do fim espera as próximas leituras. Cada lançamento leva um código tirado da gravação, da linha e da hora da primeira leitura, de modo que trazer de novo, ou outra pessoa da equipe trazer a mesma gravação, não lança nada duas vezes. A tela diz quantos subgrupos são novos, quantos já estavam lançados e quantas leituras esperam, e lista os nós e características sem linha do plano com limites congelados. Cada linha que recebeu subgrupos mostra a fase II com os sinais, e "Ver a carta" a abre com os cartões de reação. Os lançamentos do gêmeo valem como os digitados: nos Controles do posto, na capacidade ao longo do tempo, na eficácia do 8D e no rastreio de lote.

**Trazer sozinho.** A caixa "Trazer sozinho ao abrir", ao lado do botão no CEP e na seção do gêmeo da Produção, vale para a unidade inteira e nasce desligada. Ligada, abrir uma das duas telas traz os subgrupos novos das gravações, e a barra de estado diz o que entrou; a Produção diz também quantas peças as gravações têm a mais do que na última vez que ela abriu. Desfazer tira tudo o que entrou de uma vez, e o que se desfez não volta sozinho enquanto o app estiver aberto; o botão traz. Depois de fechar e abrir o app, volta a entrar: para deixar uma medição de fora, desligue a opção. A gravação só é lida de novo quando os arquivos dela, os postos, o plano de controle ou os limites mudam. As duas telas mostram a hora (UTC) da última leitura gravada.

**Registrar NC** no cartão de reação grava uma não conformidade com o posto e a característica da linha, a regra violada, as peças do subgrupo e os lotes suspeitos, e a abre na tela Não conformidades para completar (disposição, custo, responsável). O cartão fica tratado.

A seção **Capacidade real ao longo do tempo** mostra, para a linha do plano de controle escolhida no alto da tela, o Cpk e o Ppk de cada semana ou de cada mês ("Por semana", "Por mês"), calculados das medições lançadas pela coleta contra o LIE e o LSE da linha, com a linha tracejada do mínimo de 1,33. A semana começa na segunda-feira. Um período com menos de dois subgrupos fica de fora, e a carta pede ao menos dois períodos com índice. Embaixo, quantos períodos ficaram abaixo do mínimo, em âmbar quando há algum.

Para comparar com o simulado, escolha a característica do modelo do projeto no menu. A comparação vale tanto para os dados do CSV quanto para os do gêmeo. O modelo roda em segundo plano e a tela mostra as médias, o teste da diferença, a razão dos desvios e a curva EWMA dos resíduos, que mostra a deriva do processo real em relação ao modelo.

## Ferramentas e estudos

A aba **Ferramentas** reúne os estudos da unidade. Um estudo junta as ferramentas aplicadas a um assunto: um nó do modelo, um posto ou um problema solto. Ele fica gravado na pasta de unidade (coleção `estudos`) e os dois apps o leem.

As ferramentas são folha de verificação, estratificação, Pareto, histograma, diagrama de dispersão, carta de controle (I-MR, X̄-R, X̄-S, p, np, c, u), capacidade, MSA (estudo de R&R, estudo tipo 1 com viés, Cg e Cgk, linearidade e viés, concordância por atributos com kappa), Ishikawa, 5 porquês, FMEA, A3, QFD (casa da qualidade), empilhamento de tolerâncias e poka-yoke. O estudo tipo 1 lê uma coluna de medições da mesma peça padrão e pede a referência dela e a tolerância: o Cg compara 20 % da tolerância com seis desvios, o Cgk desconta o viés de 10 % da tolerância, e o instrumento serve com os dois a partir de 1,33. A linearidade lê a referência e a medição de cada leitura e diz se o viés muda ao longo da faixa. A concordância por atributos lê peça, avaliador, resposta e, quando há, a resposta padrão, e dá a concordância de cada avaliador consigo e com o padrão, a concordância entre todos e o kappa (de 0,75 para cima é bom, de 0,9 para cima é excelente). Nos quatro estudos de MSA, os parâmetros têm o instrumento (código ou nome) e a data do estudo, que vem com a data de hoje quando o instrumento é preenchido: com eles, a tela Instrumentos do UTSim Qualidade sabe até quando o MSA de cada instrumento vale. O UTSim Segurança do Trabalho oferece as que servem a acidentes e exposições: folha de verificação, estratificação, Pareto, histograma, dispersão, Ishikawa, 5 porquês, FMEA, A3 e poka-yoke.

Toda ferramenta funciona com ou sem simulação. Os dados podem ser:

- **Manual:** digitados na grade da ferramenta;
- **Importado:** de um CSV (`;` com vírgula decimal, tabulação ou `,`) ou de uma aba de um xlsx, com o nome do arquivo, a aba e o SHA-256 guardados na origem;
- **Simulado:** puxados de uma rodada do modelo do nó (só no UTSim Qualidade), como os defeitos do nó por tipo, os defeitos do modelo, os defeitos por nó, as medições de uma característica ou duas características medidas na mesma peça.
- **Gêmeo:** os valores de uma tag da gravação do gêmeo digital (os sensores da fábrica), em "Puxar da gravação do gêmeo", no histograma, na capacidade, na carta de controle e no MSA tipo 1. Escolha a pasta que o gêmeo gravou (a da sessão ou a das sessões, que dá a mais recente) e a tag; as tags ligadas ao nó do estudo vêm primeiro. Entram as leituras boas e numéricas, na ordem gravada (a carta corta os subgrupos pelo tamanho escolhido), e a origem guarda a sessão, a tag, quantas leituras entraram e o SHA-256 da gravação. Leituras ruins ou incertas ficam de fora, com aviso. No UTSim Qualidade, a gravação do projeto Gêmeo digital já vem preenchida. Na **dispersão**, escolha a tag do eixo X e a do eixo Y: os sensores não leem juntos, então cada leitura do Y faz par com a última leitura do X até o mesmo instante, e as leituras do Y antes da primeira do X ficam de fora, com aviso. Na **estratificação**, marque uma tag por nó (por exemplo, o diâmetro de cada torno): cada nó vira um estrato, e uma tag sem nó entra com o próprio nome. A origem dessas duas guarda as tags usadas.

Editar à mão uma tabela importada ou simulada muda a origem para Manual, e a tela avisa.

Três ferramentas de projeto e de prevenção têm tabelas próprias, explicadas acima da grade:

- **QFD:** uma linha por necessidade do cliente, com a importância de 1 a 5 e, se quiser, a nota atual, a do concorrente, a meta e o ponto de venda. Cada coluna depois de "Ponto de venda" é um requisito técnico (use "+ coluna"), com a relação 0, 1, 3 ou 9 na célula. A tabela "Requisitos técnicos" dá a unidade, o sentido (maior, menor ou alvo) e o alvo de cada requisito pelo nome da coluna. O "Telhado" traz as correlações entre dois requisitos (++, +, - ou --). O resultado ordena os requisitos pelo peso, mostra a matriz com ● ○ △ e aponta a necessidade sem requisito, o requisito sem necessidade ou sem alvo e o conflito entre os mais importantes.
- **Empilhamento de tolerâncias:** uma linha por cota, com o nominal, as tolerâncias, o coeficiente (1 soma, -1 subtrai) e a distribuição (normal, normal 4, uniforme ou triangular). Com o LIE e o LSE do resultado, a ferramenta dá o pior caso, a raiz da soma dos quadrados e 100 mil montagens simuladas sempre com a mesma semente, com PPM, Cp, Cpk e a contribuição de cada cota.
- **Poka-yoke:** uma linha por dispositivo, com o tipo (contato, valor fixo ou sequência), a função (controle ou alerta), a etapa e o modo de falha do FMEA e as notas O e D antes e depois. A tabela "Verificações" guarda cada teste, com data e se funcionou. O resultado diz o que cada dispositivo baixou no FMEA, quando é a próxima verificação e quais pedem atenção (verificação atrasada ou que falhou).

### Trabalhar em cima do desenho

As ferramentas de análise de causa e de priorização se editam no próprio desenho. Os dados continuam gravados no estudo como antes, e o relatório sai igual.

- **Ishikawa:** a espinha de peixe ocupa a largura da tela, com o efeito na cabeça e uma categoria em cada osso (metade em cima, metade embaixo). Clique num osso, fora dos cartões, para acrescentar uma causa: escreva e tecle Enter, e o campo já abre a próxima causa do mesmo osso (Esc desiste). Duplo clique num cartão edita o texto, e apagar o texto remove a causa. Arraste um cartão para outro osso para mudar a categoria. Duplo clique no nome do osso renomeia a categoria, e "+ categoria" cria outra. O botão direito num cartão abre o menu: editar, mover para outra categoria, remover e **começar um 5 porquês com esta causa**. Remover uma causa, uma categoria (com as causas dela) ou um porquê (com os que estão abaixo dele) pede confirmação junto do desenho. Essa última opção leva a causa para o primeiro 5 porquês do estudo (cria um, se não houver), como o primeiro porquê de uma cadeia, e passa para ele. As causas que já começam uma cadeia ficam com o selo "5P".
- **5 porquês:** as cadeias aparecem como uma árvore, da esquerda para a direita, com o problema na raiz (vermelho), os porquês no meio e a ação de cada ramo na ponta (verde). Cadeias que começam com os mesmos porquês dividem os nós até onde se separam. O "+" à direita de um nó acrescenta um porquê abaixo dele: no fim da cadeia, quando o nó é o último dela, ou num ramo novo, quando ele já tem filhos. Duplo clique edita. Editar um porquê do tronco muda todas as cadeias que passam por ele, e o aviso ao passar o mouse diz quantas são. Remover um porquê corta o ramo dali para baixo.
- **A3:** a folha tem as seções em duas colunas, como no papel: Contexto, Condição atual, Objetivo e Análise à esquerda; Contramedidas, Plano e Acompanhamento à direita. A barra no alto conta as seções preenchidas, e a seção com texto ganha a borda colorida e a marca ✔. Na Análise aparecem, em miniatura, o Pareto e o Ishikawa do mesmo estudo.
- **FMEA:** a grade continua, e cada linha com S, O e D ganha um selo na cor do risco, com a ação prioritária e o NPR (por exemplo "3 H · 240"). Ao lado, a **matriz severidade × ocorrência** mostra cada modo de falha como um ponto. O fundo de cada célula é a faixa de S × O, e o ponto tem a cor do pior risco da célula. Em "Cor por", escolha AP (alta em vermelho, média em âmbar, baixa em verde) ou NPR (200 ou mais em vermelho, de 100 a 199 em âmbar). Clique num ponto para ir à linha na grade, que fica com a borda azul. Clicar de novo na mesma célula passa para a próxima linha dela.
- **Pareto:** o gráfico ao lado dos dados é vivo e muda enquanto você digita. As poucas vitais ficam na cor de destaque, a curva acumulada em âmbar, a linha de 80 % tracejada em vermelho e o corte das poucas vitais marcado. Clique numa barra para filtrar a tabela de dados só com as linhas daquela categoria (a barra "Outros" mostra as categorias que ela junta). Clique de novo, ou em "Mostrar todas", para tirar o filtro.
- **QFD:** acima das tabelas fica a casa da qualidade. Clique numa célula da matriz para trocar a relação (vazia, círculo cheio para 9, círculo vazio para 3, triângulo para 1, vazia) e num losango do telhado para trocar a correlação entre dois requisitos (vazia, ++, +, −, −−). A tabela e o telhado mudam junto, e embaixo de cada requisito aparece o peso dele.

Os mesmos desenhos estão no UTSim Segurança do Trabalho e nos entregáveis do LSS.

O resultado aparece ao lado dos dados, com os indicadores, os achados (o que o resultado mostra), os gráficos, as tabelas e os avisos. O relatório imprime o mesmo resultado. "Relatório desta ferramenta" gera um PDF e um HTML com capa. "Relatório do estudo" gera o consolidado com capa, sumário, resumo do estudo, uma seção por ferramenta escolhida e a conclusão. Os arquivos ficam em `relatorios/` da pasta de unidade.

Na tela **Modelo**, o painel do nó mostra quantos estudos o nó tem, e "Abrir em Ferramentas" leva aos estudos dele (ou prepara um estudo novo do nó).

O caminho de volta também existe. No histograma e na capacidade com dados simulados de uma característica, "Gravar LIE e LSE no nó" grava os limites dos parâmetros na característica do modelo (aba Qualidade do nó). O app toma a trava do modelo só durante a gravação. Se outra pessoa ou outro app edita o modelo, nada muda e a barra de estado diz quem edita. Um limite em branco apaga o do nó.

## Abrir pelo UTSim e pelo Ensino

Outros programas da família abrem o UTSim Qualidade já no lugar certo:

- **Do UTSim 3D**, "Abrir no UTSim Qualidade" nas abas do nó abre a tela Modelo com o nó escolhido, mesmo sem unidade aberta. O UTSim grava o que estiver pendente e entrega a edição. Se outra pessoa ou outro programa estiver editando, o modelo abre só para leitura, com o aviso de quem edita.
- **Do UTSim Ensino**, "Analisar no UTSim Qualidade" abre os dados da missão (CSV ou xlsx) num estudo novo, "Análise de ...", com a ferramenta da missão e os limites já preenchidos. O estudo fica na última unidade aberta ou, sem unidade, na unidade "Análises avulsas", que o aplicativo cria sozinho. Os dados ficam com a origem Importado. Se a missão não diz a ferramenta, a tela Ferramentas pergunta qual usar.

Na linha de comando, o mesmo se faz com `utsim-qualidade --utsim-abrir=<modelo.ron> --utsim-no=<nó>` ou `utsim-qualidade --utsim-abrir=<dados.csv> --utsim-ferramenta=capacidade --utsim-lie=24,985 --utsim-lse=25,015`. Outro app da família também pode mandar um pedido (`--utsim-pedido=<arquivo>`): o UTSim Qualidade confere se os arquivos de dados são os mesmos do pedido, abre o estudo e, ao fechar, grava a resposta com os indicadores de cada aplicação para o app que pediu. Quando o pedido traz um modelo e nenhum dado (é o caso do UTSim Produto), a resposta leva a capacidade simulada de cada característica do modelo como ele está no disco ao fechar, com LIE, LSE, média, desvio, Cp, Cpk e o intervalo dele, Pp, Ppk e PPM (resultado `capacidade_simulada`, até 30 replicações). `utsim-qualidade --utsim-unidade=<pasta>` abre o app já na unidade da pasta. As opções aparecem em `utsim-qualidade --ajuda`.

## Créditos

O botão Créditos, no pé da barra lateral, abre a lista do que o app usa de outras pessoas: as fontes que vão dentro do executável e as bibliotecas Rust, com a autoria, a licença, o endereço, onde são usadas e o texto da licença. O texto se seleciona; "Copiar tudo" leva a lista inteira para a área de transferência. Esc fecha.

## Limites desta versão

O UTSim Qualidade trabalha com estudos: as ferramentas, os relatórios em PDF e HTML, o CEP, os planos e o 8D. A gestão de um projeto de melhoria inteiro (as fases do DMAIC, os portões com aprovação, o cronograma, os ganhos validados e o painel do MBB) fica no UTSim LSS, que usa os mesmos desenhos das ferramentas. A simulação de qualidade roda o modelo do disco; para mudar o processo, edite o modelo no UTSim ou na tela Modelo.

## Modelo (mão dupla com o UTSim)

A aba "Modelo" é a tela de entrada quando a unidade tem modelo ligado a algum posto. Ela abre o mesmo arquivo `.ron` que o UTSim usa: escolha um dos modelos dos postos ou digite o caminho. A lista à esquerda mostra os objetos do modelo, com filtro por nome, o que cada um tem (qualidade, inspeção, retrabalho, EPI, perigos, quebras) e um número-chave do resultado simulado. Ao escolher um objeto, os resultados da simulação daquele nó aparecem primeiro, marcados como "Simulado", e "Simular de novo" refaz a simulação. Abaixo ficam as abas de campos: a aba Qualidade mostra os campos do próprio nó (defeitos, características medidas, inspeção, retrabalho e custos) e a aba Manutenção mostra os dados de quebras só para leitura. Num nó com quebras, a aba Manutenção começa pela manutenção simulada, marcada como "Simulado": disponibilidade, OEE, falhas e preventivas por replicação, MTBF e MTTR simulados, tempo parado em corretiva e em preventiva, espera média pelo técnico e custo, na média de até 5 replicações e com os tempos na unidade do modelo. Cada campo editado vale na hora, com erro de faixa ao lado do campo, e há desfazer e refazer (Ctrl+Z e Ctrl+Y).

Com uma unidade aberta, uma faixa "Na unidade" sob o editor mostra o que a unidade guarda sobre o nó escolhido: os postos ligados a ele, as linhas do plano de controle (de um posto do nó ou de uma característica dele), os limites congelados do CEP das características dele, as não conformidades abertas do nó e os 8D abertos (de um posto do nó ou nascidos de uma NC dele, com a contenção atrasada em âmbar). "Abrir" leva à tela de cada parte, e o título de um 8D o abre direto. A última parte, **Cpk real**, mostra o menor Cpk real das características do nó no período escolhido no painel do Início e, para cada uma, o real ao lado do simulado da última simulação de qualidade desta sessão; o real abaixo de 1,33 fica em âmbar, e "Abrir" leva ao CEP.

Nada vai para o arquivo antes de "Gravar no modelo" (ou Ctrl+S). A gravação troca o arquivo inteiro de uma vez, e o UTSim enxerga a mudança. O que se edita no UTSim aparece aqui: quando o arquivo muda no disco e você não tem mudança sem gravar, a aba recarrega sozinha. Se tiver, ela avisa e deixa você escolher entre recarregar e manter.

Só uma pessoa edita o modelo por vez. Ao abrir, a aba grava uma trava ao lado do arquivo e a renova a cada minuto. Se o UTSim, o UTSim Segurança do Trabalho ou outra pessoa já edita, a aba abre só para leitura e avisa "Em edição por ... no ... desde ...". O botão "Tentar editar" tenta de novo, e a trava de um programa que travou vence sozinha em cinco minutos.

À direita ficam os resultados da simulação do mesmo modelo, por nó: defeitos gerados, rendimento da inspeção e, para o modelo inteiro, refugo, retrabalho e escape. Eles são sempre marcados como "Simulado".
