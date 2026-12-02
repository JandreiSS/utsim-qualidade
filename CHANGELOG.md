# Changelog

As mudanças deste repositório ficam registradas aqui. O histórico de antes da separação
(2026-11-26) está no CHANGELOG.md da família.

## [Não lançado]

### Adicionado
- O projeto do app: um modelo do UTSim escolhido uma vez vale para a Simulação de qualidade, o Custo da qualidade, o CEP e os Planos. Uma faixa no alto dessas telas mostra o modo ("Estudo avulso" ou "Projeto simulado"), o arquivo, "Abrir na tela Modelo" e "Trabalhar sem modelo". Abrir um modelo na tela Modelo também o escolhe, e uma unidade cujos postos apontam todos para o mesmo modelo já começa com ele.
- No CEP, a característica do modelo sai de um menu com as características medidas dele (e o nó de cada uma), em vez de ser digitada.
- O Início ganha "Estudo avulso", que leva às Ferramentas sem modelo.

### Alterado
- O app abre no Início. Continuar ou abrir uma unidade leva à tela Modelo quando há modelo aberto, senão às Ferramentas (era a tela Postos).

### Corrigido
- A língua no pé da barra lateral saía cortada na borda de baixo e, numa janela baixa, por cima das últimas telas. A barra da família ganhou um pé próprio (`Barra::mostrar_com_pe`, família v0.2.2) e o app passa a usá-lo.

### Alterado
- Usa a família pela tag v0.2.2 (era a v0.1.0).

### Alterado
- Repositório próprio, separado do monorepo da família UTSim; usa a família pela tag v0.1.0.
