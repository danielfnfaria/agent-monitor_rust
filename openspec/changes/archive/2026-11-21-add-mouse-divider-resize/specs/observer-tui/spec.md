## MODIFIED Requirements

### Requirement: Composição da tela

A interface SHALL ocupar a tela inteira do terminal e SHALL apresentar, de cima para baixo, as seguintes regiões: uma barra de título com a identificação da sessão; uma legenda de cores; uma região de grafo com a árvore de agentes ativos, enraizada na sessão principal; uma divisória, em forma de régua, que separa o grafo do log; um painel de log de eventos; e um rodapé com a barra de status.

#### Scenario: Sessão em andamento com sub-agentes

- **WHEN** a sessão observada está ativa e tem sub-agentes em execução
- **THEN** todas as regiões estão visíveis ao mesmo tempo, sem rolagem necessária para enxergar a raiz da árvore, os agentes ativos e a barra de status

#### Scenario: Sessão sem sub-agentes

- **WHEN** a sessão não tem nenhum sub-agente em execução
- **THEN** a região do grafo exibe a sessão principal com um estado vazio explícito e as demais regiões continuam visíveis

#### Scenario: Divisória entre grafo e log

- **WHEN** a interface é desenhada
- **THEN** uma divisória ocupa a largura da tela entre a região do grafo e o painel de log

### Requirement: Atalhos de teclado

A interface SHALL oferecer, no mínimo, atalhos para encerrar o observador, pausar e retomar a rolagem automática do log, alternar a exibição de ajuda com a lista de atalhos, e mover a divisória entre o grafo e o log para cima e para baixo.

As teclas da divisória SHALL ser `[` (subir uma linha), `]` (descer uma linha), `{` (subir cinco linhas) e `}` (descer cinco linhas).

#### Scenario: Encerrar

- **WHEN** o usuário aciona o atalho de encerrar
- **THEN** o observador restaura o terminal ao estado anterior e encerra com código de saída zero

#### Scenario: Rolagem pausada

- **WHEN** o usuário pausa a rolagem automática
- **THEN** novas entradas continuam sendo acumuladas, a posição de leitura não se move, e a interface indica que a rolagem está pausada

#### Scenario: Mover a divisória pelo teclado

- **WHEN** o usuário aciona `[` ou `]`
- **THEN** a altura do grafo muda em uma linha na direção pedida, respeitando as alturas mínimas, e o atalho consta na lista exibida pela ajuda

#### Scenario: Mover a divisória de cinco em cinco linhas

- **WHEN** o usuário aciona `{` ou `}`
- **THEN** a altura do grafo muda em cinco linhas na direção pedida, respeitando as alturas mínimas, e o atalho consta na lista exibida pela ajuda

### Requirement: Comportamento em terminal pequeno

A interface SHALL permanecer legível em terminais estreitos ou baixos, reduzindo regiões por ordem de prioridade em vez de cortar conteúdo de forma arbitrária, e SHALL reagir a redimensionamento sem reinício.

Enquanto o usuário não ajustou a divisória, a árvore de agentes SHALL ter prioridade sobre o log na disputa por espaço vertical: o log SHALL encolher até um piso de **quatro linhas** antes de a árvore perder espaço, e a árvore SHALL NOT ser ocultada por falta de altura.

Quando o usuário ajustou a divisória, a altura do grafo SHALL ser a altura escolhida, reapertada contra os mínimos da área atual, e a escolha do usuário SHALL prevalecer sobre a prioridade automática da árvore.

Quando a área que o grafo e o log dividem não comportar os dois mínimos da divisória, a divisória SHALL sair de cena e valem as regras de redução automática acima: a divisória SHALL NOT criar caso novo de terminal pequeno.

#### Scenario: Altura disputada

- **WHEN** a árvore precisa de mais altura do que sobra na tela
- **THEN** o log encolhe até quatro linhas e a árvore ocupa o resto, em vez de a árvore ser recolhida

#### Scenario: Árvore maior que a tela inteira

- **WHEN** nem com o log no piso de quatro linhas a árvore cabe
- **THEN** a árvore mostra o que cabe e indica quantos agentes ativos não estão sendo exibidos, permanecendo visível

#### Scenario: Terminal estreito

- **WHEN** a largura do terminal fica abaixo do necessário para todas as colunas da árvore
- **THEN** a árvore continua visível com as colunas mais próximas da raiz e o indicador de quantos agentes ativos ficaram de fora

#### Scenario: Redimensionamento

- **WHEN** o terminal é redimensionado durante a observação
- **THEN** o layout se reorganiza sem perder o estado da sessão nem o conteúdo do log, e a árvore é redesenhada na largura nova

#### Scenario: Redimensionamento com divisória ajustada

- **WHEN** o usuário ajustou a divisória e o terminal é redimensionado
- **THEN** o grafo mantém a mesma altura absoluta escolhida, reapertada contra os novos mínimos, sem reescalar em proporção

#### Scenario: Divisória ajustada em área menor que os dois mínimos

- **WHEN** o usuário ajustou a divisória e a área do grafo e do log fica menor que a soma dos dois mínimos
- **THEN** valem as regras de redução automática, com o grafo na primeira linha e o log no piso, e a altura escolhida continua guardada para quando a área voltar a comportá-la

## ADDED Requirements

### Requirement: Divisória ajustável pelo usuário

O usuário SHALL poder ajustar a divisória entre o grafo e o log arrastando-a com o mouse para cima ou para baixo. Arrastar SHALL mudar a altura da região do grafo, e o log SHALL ficar com o restante da altura.

As duas regiões SHALL ter altura mínima e a divisória SHALL NOT ultrapassá-las: o grafo SHALL manter ao menos **três linhas** e o log SHALL manter ao menos **três linhas**.

Deve existir um equivalente de teclado para mover a divisória; o mouse SHALL NOT ser o único caminho.

A altura escolhida SHALL ser lembrada durante a execução: depois de o terminal encolher e voltar ao tamanho anterior, o grafo SHALL recuperar a altura escolhida. A posição da divisória SHALL valer apenas para a execução atual e SHALL NOT ser persistida.

Quando a altura do grafo mudar, quantos agentes cabem SHALL ser decidido por posicionamento real, como nos demais casos de degradação da árvore, e nunca por estimativa.

Eventos de arrasto SHALL ser coalescidos: durante um arrasto a interface SHALL redesenhar no máximo uma vez por quadro, sem exceder a taxa de quadros declarada.

A captura de mouse SHALL estar ligada somente enquanto o painel roda e SHALL ser desligada em toda saída: encerramento pelo atalho, Ctrl-C como tecla, SIGINT ou SIGTERM externos e pânico.

#### Scenario: Arrastar para cima

- **WHEN** o usuário arrasta a divisória para cima
- **THEN** a região do grafo fica mais baixa, o log fica mais alto, e a divisória acompanha o cursor

#### Scenario: Arrastar para baixo

- **WHEN** o usuário arrasta a divisória para baixo
- **THEN** a região do grafo fica mais alta, o log fica mais baixo, e a divisória acompanha o cursor

#### Scenario: Limite mínimo do log

- **WHEN** o usuário arrasta a divisória para baixo além do ponto em que o log teria menos de três linhas
- **THEN** a divisória para onde o log tem três linhas e o log não fica menor que isso

#### Scenario: Limite mínimo do grafo

- **WHEN** o usuário arrasta a divisória para cima além do ponto em que o grafo teria menos de três linhas
- **THEN** a divisória para onde o grafo tem três linhas e o grafo não fica menor que isso

#### Scenario: Altura escolhida lembrada no redimensionamento

- **WHEN** o usuário ajusta a divisória, o terminal encolhe de modo que a altura escolhida não cabe, e depois volta ao tamanho anterior
- **THEN** durante o encolhimento o grafo é reapertado contra os mínimos, e ao voltar recupera exatamente a altura escolhida

#### Scenario: Teclado como alternativa ao mouse

- **WHEN** o terminal não oferece mouse e o usuário aciona os atalhos de mover a divisória
- **THEN** a divisória se move entre os mesmos limites do arrasto

#### Scenario: Árvore redistribuída pela nova altura

- **WHEN** a altura do grafo muda e a quantidade de agentes em execução deixa de caber, ou passa a caber
- **THEN** a árvore é reposicionada de fato e o indicador de agentes não exibidos reflete o resultado

#### Scenario: Rajada de arrasto

- **WHEN** chegam muitos eventos de arrasto dentro do intervalo de um quadro
- **THEN** a interface redesenha no máximo uma vez nesse quadro, com a posição mais recente do cursor

#### Scenario: Posição não persiste

- **WHEN** o observador é encerrado e iniciado de novo
- **THEN** a divisória começa na altura automática, sem lembrar o ajuste anterior

#### Scenario: Terminal restaurado após encerrar

- **WHEN** o observador encerra por `q`, por Ctrl-C como tecla, por SIGINT ou SIGTERM externos, ou por pânico
- **THEN** a captura de mouse está desligada e o terminal volta ao estado anterior, sem emitir escapes de mouse a cada movimento
