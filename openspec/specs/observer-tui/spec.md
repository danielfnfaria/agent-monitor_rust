# observer-tui Specification

## Purpose

Apresenta no terminal, ao vivo, o estado de uma sessão do Claude Code: o nó da sessão principal, os sub-agentes em execução, o log de eventos e uma barra de status, num painel denso que se lê de relance e que não aceita entrada de prompt.

## Requirements

### Requirement: Composição da tela

A interface SHALL ocupar a tela inteira do terminal e SHALL apresentar, de cima para baixo, as seguintes regiões: uma barra de título com a identificação da sessão; uma legenda de cores; uma região de grafo com a árvore de agentes ativos, enraizada na sessão principal; um painel de log de eventos; e um rodapé com a barra de status.

#### Scenario: Sessão em andamento com sub-agentes

- **WHEN** a sessão observada está ativa e tem sub-agentes em execução
- **THEN** todas as regiões estão visíveis ao mesmo tempo, sem rolagem necessária para enxergar a raiz da árvore, os agentes ativos e a barra de status

#### Scenario: Sessão sem sub-agentes

- **WHEN** a sessão não tem nenhum sub-agente em execução
- **THEN** a região do grafo exibe a sessão principal com um estado vazio explícito e as demais regiões continuam visíveis

### Requirement: Nó da sessão principal

O nó da sessão principal SHALL exibir o modelo do turno mais recente, o nível de esforço, o modelo advisor quando houver, e se a sessão está ocupada ou ociosa.

Um dado ausente no estado SHALL ser exibido como desconhecido, e nunca substituído por um valor padrão que o faça parecer conhecido.

#### Scenario: Turno com esforço e advisor

- **WHEN** o turno mais recente declara modelo, nível de esforço e modelo advisor
- **THEN** o nó principal mostra os três, com o nível de esforço representado também de forma gráfica

#### Scenario: Advisor ausente

- **WHEN** a sessão não usa modelo advisor
- **THEN** o nó principal omite o advisor em vez de mostrar um valor vazio ou inventado

### Requirement: Cores por papel

A interface SHALL atribuir uma cor a cada nó conforme a família do modelo que ele usa, de forma consistente entre o grafo, o log e a legenda, e a legenda SHALL declarar o significado de cada cor em uso. As cores SHALL vir do tema resolvido, e não de constantes do código.

A informação transmitida pela cor SHALL estar também disponível em texto, para quem não distingue as cores ou usa um terminal monocromático.

#### Scenario: Legenda corresponde ao grafo

- **WHEN** a sessão usa mais de uma família de modelo
- **THEN** a legenda lista cada família presente com a mesma cor usada nos nós e nas entradas de log correspondentes

#### Scenario: Terminal sem cor

- **WHEN** o terminal não suporta cor ou a cor está desabilitada
- **THEN** modelo e estado continuam legíveis em texto, sem perda de informação

#### Scenario: Troca de tema

- **WHEN** o tema ativo muda e a sessão é observada de novo
- **THEN** a cor de cada família muda junto, e a legenda continua correspondendo ao que está desenhado

### Requirement: Painel de log de eventos

O log SHALL exibir as entradas mais recentes em ordem cronológica, cada uma com hora, ator, e um resumo de uma linha do evento, com rolagem automática para a entrada mais nova.

O log SHALL incluir os eventos observados nos transcripts dos **sub-agentes**, e não apenas os da sessão principal, identificando o agente como ator da entrada. É nele que o trabalho de um sub-agente fica visível, já que o nó da árvore passou a ser compacto.

O log SHALL truncar o conteúdo de prompts e de resultados de ferramenta a um resumo de uma linha, e SHALL NOT exibir o corpo completo de um resultado.

O log SHALL ser limitado a um número máximo de entradas em memória, descartando as mais antigas.

#### Scenario: Evento novo

- **WHEN** um evento novo é lido do transcript
- **THEN** ele aparece no fim do log em até um segundo, com hora, ator colorido conforme o modelo e resumo de uma linha

#### Scenario: Resultado de ferramenta extenso

- **WHEN** um resultado de ferramenta tem muitas linhas
- **THEN** o log mostra apenas um resumo de uma linha, indicando o tamanho omitido

#### Scenario: Trabalho de um sub-agente

- **WHEN** um sub-agente em execução usa uma ferramenta
- **THEN** o log recebe uma entrada com esse agente como ator e um resumo de uma linha do que ele fez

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

A árvore de agentes SHALL ter prioridade sobre o log na disputa por espaço vertical: o log SHALL encolher até um piso de **quatro linhas** antes de a árvore perder espaço, e a árvore SHALL NOT ser ocultada por falta de altura.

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

### Requirement: Erros visíveis sem travar

Falhas de leitura, linhas não reconhecidas e perda do arquivo observado SHALL ser comunicadas na própria interface, sem derrubar a aplicação nem poluir a tela com rastreamento de pilha.

#### Scenario: Arquivo observado some

- **WHEN** o transcript observado é removido durante a observação
- **THEN** a interface indica que a sessão deixou de estar disponível, preserva o último estado exibido, e continua respondendo aos atalhos

#### Scenario: Linhas não reconhecidas

- **WHEN** o observador encontra linhas que não sabe interpretar
- **THEN** a barra de status mostra um contador dessas linhas, sem interromper a atualização das demais regiões

### Requirement: Árvore de agentes ativos

A região do grafo SHALL apresentar os agentes **em execução** da sessão observada como uma árvore disposta na horizontal: a sessão principal na coluna mais à esquerda, e cada nível de delegação numa coluna à sua direita, ligados por conectores visíveis.

A profundidade exibida SHALL ser a profundidade real: um agente disparado por outro agente SHALL aparecer na coluna seguinte à do agente que o disparou, e assim sucessivamente, sem limite fixo de níveis.

Cada nó da árvore SHALL ser compacto, com no máximo duas linhas de conteúdo:

1. a descrição da tarefa, abreviada para caber, acompanhada de um indicador de execução;
2. o nome do agente, acompanhado de um quadrado na cor da família do modelo.

O nó SHALL NOT exibir medidor de atividade, percentual, barra de progresso ou qualquer outro número que o Claude Code não forneça.

Quando o espaço não comportar todos os agentes em execução, o sistema SHALL reduzir a informação de cada nó por ordem de prioridade — primeiro a linha do nome do agente, depois o que mais for preciso — até restar apenas a descrição abreviada. Esgotado isso, o sistema SHALL reduzir cada agente a uma **marca na cor da família do modelo**, sem caixa e sem texto, preservando as ligações da árvore. Só depois desse último degrau o sistema SHALL deixar de exibir agentes. A largura do nó SHALL encolher junto com a tela.

Nesse último degrau a árvore comunica estrutura e quantidade, não identidade: a identificação de cada agente permanece disponível no log, e as contagens por estado, no rodapé. É a única situação em que a cor fica sem equivalente textual no próprio nó, e ela existe para caber mais agentes na tela em vez de escondê-los.

O sistema SHALL NOT deixar espaço livre suficiente para mais um nó enquanto houver agente em execução não exibido.

Um agente que deixou de estar em execução SHALL sair da árvore; o registro dele permanece no log e na contagem do rodapé.

Um agente já encerrado que ainda é caminho para um descendente em execução SHALL ser exibido como nó de passagem, visualmente distinto de um nó ativo, para que nenhum galho apareça solto.

O nó raiz SHALL usar a **mesma indicação de movimento** dos nós em execução enquanto a sessão estiver ocupada, e indicação estática quando ela estiver ociosa: quem trabalha se mexe na tela, seja a sessão ou um agente.

#### Scenario: Delegação em três níveis

- **WHEN** a sessão tem um sub-agente em execução que por sua vez disparou outro sub-agente em execução
- **THEN** a árvore mostra três colunas — sessão principal, o sub-agente e o sub-sub-agente — com os conectores ligando cada nó ao que o disparou

#### Scenario: Agente conclui durante a observação

- **WHEN** um agente que estava na árvore termina
- **THEN** ele desaparece da árvore em até um segundo, e a contagem de concluídos no rodapé aumenta

#### Scenario: Ancestral encerrado com descendente vivo

- **WHEN** um agente termina enquanto um descendente dele continua em execução
- **THEN** o ancestral continua desenhado como nó de passagem, distinto de um nó ativo, e o descendente permanece ligado à sessão principal pela árvore

#### Scenario: Nenhum agente em execução

- **WHEN** nenhum sub-agente está em execução
- **THEN** a árvore mostra apenas a sessão principal e um estado vazio explícito, e as demais regiões continuam visíveis

#### Scenario: Mais agentes ativos do que cabem

- **WHEN** a quantidade de agentes em execução excede a área disponível
- **THEN** são exibidos os níveis mais próximos da sessão principal e um indicador de quantos agentes ativos não estão sendo mostrados

#### Scenario: Estado do agente não é binário

- **WHEN** um agente está interrompido, ou seu estado não pode ser determinado
- **THEN** o nó mostra esse estado em texto, distinto de "em execução" e de "concluído", e não é tratado como ativo para efeito de permanência na árvore

#### Scenario: Nó compacto

- **WHEN** um agente em execução é exibido com espaço suficiente
- **THEN** o nó mostra a descrição abreviada com o indicador de execução e, abaixo, o nome do agente com o quadrado na cor do modelo, e nada além disso

#### Scenario: Muitos agentes na tela

- **WHEN** a quantidade de agentes em execução não cabe com os nós completos
- **THEN** os nós perdem a linha do nome do agente, e depois o que mais for necessário, até restar só a descrição abreviada — e apenas então o indicador de agentes não exibidos é usado

#### Scenario: Conector apontando para o nó

- **WHEN** um nó é ligado ao que o disparou
- **THEN** o conector termina numa seta destacada, alinhada ao centro vertical do nó de destino

### Requirement: Tema aplicado à interface

A interface SHALL obter todas as suas cores do tema resolvido pela configuração, e SHALL NOT depender de cores fixas no código.

Uma troca do tema do terminal ou da configuração SHALL se refletir no painel sem alteração de código.

Um aviso de problema na configuração de tema SHALL aparecer na própria interface, em uma linha legível, sem impedir a observação.

#### Scenario: Painel segue o terminal

- **WHEN** o usuário não configurou tema algum
- **THEN** o painel é desenhado com as cores do terminal, incluindo o fundo

#### Scenario: Tema do usuário em vigor

- **WHEN** há um tema ativo válido na configuração
- **THEN** as cores desse tema aparecem no grafo, no log e na legenda, de forma consistente entre as três regiões

#### Scenario: Configuração problemática

- **WHEN** a configuração de tema não pôde ser aplicada
- **THEN** o painel continua observando a sessão, com o tema do terminal, e exibe uma linha explicando o problema

### Requirement: Rodapé com barra de status

O rodapé SHALL exibir uma barra de status com, no mínimo: a contagem de agentes em execução, a contagem de agentes concluídos, o estado da sessão, e os totais de tokens acumulados, separada do painel de log por uma régua.

O rodapé SHALL NOT exibir a linha de comando da sessão observada.

A interface SHALL NOT oferecer campo de entrada de prompt nem qualquer forma de enviar comandos para a sessão observada.

#### Scenario: Usuário digita na tela

- **WHEN** o usuário digita texto que não corresponde a um atalho
- **THEN** nada é enviado à sessão observada e nenhum campo de entrada aparece

#### Scenario: Estado agregado visível

- **WHEN** há sub-agentes em execução
- **THEN** a barra de status mostra quantos estão em execução e quantos já concluíram, e indica que a sessão está ocupada

#### Scenario: Agentes concluídos continuam contados

- **WHEN** todos os sub-agentes terminaram e saíram da árvore
- **THEN** a barra de status continua mostrando quantos concluíram, e a árvore mostra só a sessão principal
