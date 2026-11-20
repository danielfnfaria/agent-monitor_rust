## Purpose

Apresenta no terminal, ao vivo, o estado de uma sessão do Claude Code: o nó da sessão principal, os sub-agentes em execução, o log de eventos e uma barra de status, num painel denso que se lê de relance e que não aceita entrada de prompt.

## ADDED Requirements

### Requirement: Composição da tela

A interface SHALL ocupar a tela inteira do terminal e SHALL apresentar, de cima para baixo, as seguintes regiões: uma barra de título com a identificação da sessão; uma legenda de cores; uma região de grafo com o nó da sessão principal e a faixa de sub-agentes; um painel de log de eventos; e um rodapé com a linha de comando da sessão e a barra de status.

#### Scenario: Sessão em andamento com sub-agentes

- **WHEN** a sessão observada está ativa e tem sub-agentes
- **THEN** todas as regiões estão visíveis ao mesmo tempo, sem rolagem necessária para enxergar o nó principal, a faixa de sub-agentes e a barra de status

#### Scenario: Sessão sem sub-agentes

- **WHEN** a sessão não tem nenhum sub-agente
- **THEN** a faixa de sub-agentes exibe um estado vazio explícito e as demais regiões continuam visíveis

### Requirement: Nó da sessão principal

O nó da sessão principal SHALL exibir o modelo do turno mais recente, o nível de esforço, o modelo advisor quando houver, e se a sessão está ocupada ou ociosa.

Um dado ausente no estado SHALL ser exibido como desconhecido, e nunca substituído por um valor padrão que o faça parecer conhecido.

#### Scenario: Turno com esforço e advisor

- **WHEN** o turno mais recente declara modelo, nível de esforço e modelo advisor
- **THEN** o nó principal mostra os três, com o nível de esforço representado também de forma gráfica

#### Scenario: Advisor ausente

- **WHEN** a sessão não usa modelo advisor
- **THEN** o nó principal omite o advisor em vez de mostrar um valor vazio ou inventado

### Requirement: Faixa de sub-agentes

Cada sub-agente SHALL ser apresentado como um cartão com a descrição da tarefa, o tipo do agente, o modelo, um medidor de atividade e o estado (em execução ou concluído), e SHALL ser visualmente ligado ao nó da sessão principal.

O medidor SHALL ser rotulado como atividade e SHALL NOT ser apresentado como percentual de conclusão.

Quando houver mais sub-agentes do que cabem na região, a interface SHALL mostrar primeiro os que estão em execução e indicar quantos ficaram de fora.

#### Scenario: Sub-agente em execução

- **WHEN** um sub-agente está em execução
- **THEN** o cartão o marca como em execução, com indicação visual de movimento, e o medidor de atividade cresce conforme o agente trabalha

#### Scenario: Sub-agente concluído

- **WHEN** um sub-agente termina
- **THEN** o cartão passa ao estado concluído, com indicação visual distinta de um agente em execução

#### Scenario: Mais sub-agentes do que cabem

- **WHEN** a quantidade de sub-agentes excede a área disponível
- **THEN** são exibidos os em execução e um indicador de quantos sub-agentes não estão sendo mostrados

### Requirement: Cores por papel

A interface SHALL atribuir uma cor a cada nó conforme a família do modelo que ele usa, de forma consistente entre o grafo, o log e a legenda, e a legenda SHALL declarar o significado de cada cor em uso.

A informação transmitida pela cor SHALL estar também disponível em texto, para quem não distingue as cores ou usa um terminal monocromático.

#### Scenario: Legenda corresponde ao grafo

- **WHEN** a sessão usa mais de uma família de modelo
- **THEN** a legenda lista cada família presente com a mesma cor usada nos cartões e nas entradas de log correspondentes

#### Scenario: Terminal sem cor

- **WHEN** o terminal não suporta cor ou a cor está desabilitada
- **THEN** modelo e estado continuam legíveis em texto, sem perda de informação

### Requirement: Painel de log de eventos

O log SHALL exibir as entradas mais recentes em ordem cronológica, cada uma com hora, ator, e um resumo de uma linha do evento, com rolagem automática para a entrada mais nova.

O log SHALL truncar o conteúdo de prompts e de resultados de ferramenta a um resumo de uma linha, e SHALL NOT exibir o corpo completo de um resultado.

O log SHALL ser limitado a um número máximo de entradas em memória, descartando as mais antigas.

#### Scenario: Evento novo

- **WHEN** um evento novo é lido do transcript
- **THEN** ele aparece no fim do log em até um segundo, com hora, ator colorido conforme o modelo e resumo de uma linha

#### Scenario: Resultado de ferramenta extenso

- **WHEN** um resultado de ferramenta tem muitas linhas
- **THEN** o log mostra apenas um resumo de uma linha, indicando o tamanho omitido

### Requirement: Rodapé com linha de comando e status

O rodapé SHALL exibir o diretório de trabalho e a linha de comando que originou a sessão observada, como texto não editável, e uma barra de status com, no mínimo: a contagem de sub-agentes concluídos sobre o total, o estado da sessão, e os totais de tokens acumulados.

A interface SHALL NOT oferecer campo de entrada de prompt nem qualquer forma de enviar comandos para a sessão observada.

#### Scenario: Usuário digita na tela

- **WHEN** o usuário digita texto que não corresponde a um atalho
- **THEN** nada é enviado à sessão observada e nenhum campo de entrada aparece

#### Scenario: Estado agregado visível

- **WHEN** há sub-agentes em execução
- **THEN** a barra de status mostra quantos já concluíram sobre o total e indica que a sessão está ocupada

### Requirement: Atalhos de teclado

A interface SHALL oferecer, no mínimo, atalhos para encerrar o observador, pausar e retomar a rolagem automática do log, e alternar a exibição de ajuda com a lista de atalhos.

#### Scenario: Encerrar

- **WHEN** o usuário aciona o atalho de encerrar
- **THEN** o observador restaura o terminal ao estado anterior e encerra com código de saída zero

#### Scenario: Rolagem pausada

- **WHEN** o usuário pausa a rolagem automática
- **THEN** novas entradas continuam sendo acumuladas, a posição de leitura não se move, e a interface indica que a rolagem está pausada

### Requirement: Comportamento em terminal pequeno

A interface SHALL permanecer legível em terminais estreitos ou baixos, reduzindo regiões por ordem de prioridade em vez de cortar conteúdo de forma arbitrária, e SHALL reagir a redimensionamento sem reinício.

#### Scenario: Terminal estreito

- **WHEN** a largura do terminal fica abaixo do mínimo para o layout completo
- **THEN** a interface passa a um layout reduzido que preserva o log e a barra de status, informando que o grafo foi recolhido

#### Scenario: Redimensionamento

- **WHEN** o terminal é redimensionado durante a observação
- **THEN** o layout se reorganiza sem perder o estado da sessão nem o conteúdo do log

### Requirement: Erros visíveis sem travar

Falhas de leitura, linhas não reconhecidas e perda do arquivo observado SHALL ser comunicadas na própria interface, sem derrubar a aplicação nem poluir a tela com rastreamento de pilha.

#### Scenario: Arquivo observado some

- **WHEN** o transcript observado é removido durante a observação
- **THEN** a interface indica que a sessão deixou de estar disponível, preserva o último estado exibido, e continua respondendo aos atalhos

#### Scenario: Linhas não reconhecidas

- **WHEN** o observador encontra linhas que não sabe interpretar
- **THEN** a barra de status mostra um contador dessas linhas, sem interromper a atualização das demais regiões
