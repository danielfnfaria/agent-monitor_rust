# observer-tui Specification

## Purpose

Apresenta no terminal, ao vivo, o estado de uma sessão do Claude Code: o nó da sessão principal, os sub-agentes em execução, o log de eventos e uma barra de status, num painel denso que se lê de relance e que não aceita entrada de prompt.

## Requirements

### Requirement: Composição da tela

A interface SHALL ocupar a tela inteira do terminal e SHALL apresentar, de cima para baixo, as seguintes regiões: uma barra de título com a identificação da sessão e da fonte observada (`Claude Code` ou `Antigravity`); uma legenda de cores; uma região de grafo com a árvore de agentes ativos, enraizada na sessão principal; uma divisória, em forma de régua, que separa o grafo do log; um painel de log de eventos; e um rodapé com a barra de status.

#### Scenario: Sessão em andamento com sub-agentes

- **WHEN** a sessão observada está ativa e tem sub-agentes em execução
- **THEN** todas as regiões estão visíveis ao mesmo tempo, sem rolagem necessária para enxergar a raiz da árvore, os agentes ativos e a barra de status

#### Scenario: Sessão sem sub-agentes

- **WHEN** a sessão não tem nenhum sub-agente em execução
- **THEN** a região do grafo exibe a sessão principal com um estado vazio explícito e as demais regiões continuam visíveis

#### Scenario: Divisória entre grafo e log

- **WHEN** a interface é desenhada
- **THEN** uma divisória ocupa a largura da tela entre a região do grafo e o painel de log

#### Scenario: Barra de título identifica sessão do Antigravity

- **WHEN** o painel observa uma sessão do Antigravity CLI
- **THEN** a barra de título identifica a fonte como `Antigravity` em vez de `Claude Code`, e campos ausentes continuam tratados conforme o contrato (sem valores inventados)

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

A interface SHALL atribuir uma cor a cada nó conforme a família do modelo que ele usa — cobrindo as famílias Claude (`opus`, `sonnet`, `haiku`), as famílias Gemini (`gemini-pro`, `gemini-flash`, `gemini`) e `unknown` — de forma consistente entre o grafo, o log e a legenda, e a legenda SHALL declarar o significado de cada cor em uso. As cores SHALL vir do tema resolvido, e não de constantes do código.

A informação transmitida pela cor SHALL estar também disponível em texto, para quem não distingue as cores ou usa um terminal monocromático.

#### Scenario: Legenda corresponde ao grafo

- **WHEN** a sessão usa mais de uma família de modelo
- **THEN** a legenda lista cada família presente com a mesma cor usada nos nós e nas entradas de log correspondentes

#### Scenario: Sessão Antigravity com modelos Gemini distintos

- **WHEN** a sessão principal usa um modelo Gemini de camada Pro/Neon (como `gemini-4-neon-high`) e um sub-agente usa um modelo Gemini de camada Flash/Hydrogen (como `gemini-4-hydrogen-tiered-high`)
- **THEN** cada nó recebe a cor da sua família (`gemini-pro` e `gemini-flash`), a legenda lista exatamente essas duas famílias com as mesmas cores, e os nomes de modelo aparecem de forma abreviada e legível em texto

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

A interface SHALL oferecer, no mínimo, atalhos para encerrar o observador, pausar e retomar a rolagem automática do log, alternar a exibição de ajuda com a lista de atalhos, mover a divisória entre o grafo e o log para cima e para baixo, e abrir o console de comandos do painel.

As teclas da divisória SHALL ser `[` (subir uma linha), `]` (descer uma linha), `{` (subir cinco linhas) e `}` (descer cinco linhas). A tecla do console SHALL ser `/`.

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

#### Scenario: Abrir o console

- **WHEN** o usuário aciona `/`
- **THEN** o console de comandos do painel abre e o atalho consta na lista exibida pela ajuda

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

Cada nó da árvore SHALL ser compacto, com no máximo duas linhas de conteúdo, e SHALL apresentar:

1. no título da própria borda, o nome do agente acompanhado de um quadrado na cor da família do modelo e do nome do modelo em texto;
2. como conteúdo, a descrição da tarefa, abreviada para caber, acompanhada de um indicador de execução.

O nó SHALL NOT exibir medidor de atividade, percentual, barra de progresso ou qualquer outro número que o Claude Code não forneça.

Quando o espaço não comportar todos os agentes em execução, o sistema SHALL reduzir a informação de cada nó por ordem de prioridade — primeiro o nome do agente e o modelo no título, depois o que mais for preciso — até restar apenas a descrição abreviada. A redução SHALL ser decidida posicionando de verdade cada etapa candidata e contando os agentes que cada uma esconde, e SHALL NOT ser decidida por estimativa de espaço. Esgotado isso, o sistema SHALL reduzir cada agente a uma **marca na cor da família do modelo**, sem caixa e sem texto, preservando as ligações da árvore. Só depois desse último degrau o sistema SHALL deixar de exibir agentes. A largura do nó SHALL encolher junto com a tela.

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
- **THEN** o nó mostra, no título da borda, o nome do agente com o quadrado na cor do modelo e o nome do modelo em texto e, como conteúdo, a descrição abreviada com o indicador de execução, e nada além disso

#### Scenario: Muitos agentes na tela

- **WHEN** a quantidade de agentes em execução não cabe com os nós completos
- **THEN** os nós perdem o nome do agente e o modelo do título, e depois o que mais for necessário, até restar só a descrição abreviada — e apenas então o indicador de agentes não exibidos é usado

#### Scenario: Conector apontando para o nó

- **WHEN** um nó é ligado ao que o disparou
- **THEN** o conector termina numa seta destacada, alinhada ao centro vertical do nó de destino

### Requirement: Tema aplicado à interface

A interface SHALL obter todas as suas cores do tema resolvido pela configuração, e SHALL NOT depender de cores fixas no código.

A **única exceção** SHALL ser a cor da moldura quando há cor de sessão em efeito, conforme "Cor da moldura segundo a cor da sessão": nesse caso a cor vem da sessão observada ou do console do painel, e prevalece sobre a do tema. Sem cor de sessão, a moldura volta ao tema.

Uma troca do tema do terminal ou da configuração SHALL se refletir no painel sem alteração de código.

Um aviso de problema na configuração de tema SHALL aparecer na própria interface, em uma linha legível, sem impedir a observação.

Sem tema configurado, a interface SHALL herdar frente e fundo do terminal em todas as regiões, **com uma exceção**: a barra de título e a barra de status SHALL receber um fundo próprio, para que os rótulos dessas barras se destaquem do corpo do painel. Esse fundo SHALL ser uma cor **ANSI nomeada**, nunca indexada nem RGB, de modo a continuar vindo da paleta do usuário; e o texto sobre ele SHALL usar uma cor ANSI clara, nunca a cor de reset, porque a cor de reset é escura em terminal de fundo claro e o texto desapareceria. Nenhuma outra região SHALL impor fundo.

#### Scenario: Painel segue o terminal

- **WHEN** o usuário não configurou tema algum
- **THEN** o painel é desenhado com as cores do terminal, e nenhuma região impõe fundo próprio além da barra de título e da barra de status

#### Scenario: Faixa das barras legível em terminal claro e escuro

- **WHEN** o usuário não configurou tema algum e observa o painel
- **THEN** a barra de título e a barra de status aparecem com fundo em cor ANSI nomeada e texto em cor ANSI clara, legíveis tanto em terminal de fundo claro quanto escuro, e o restante do painel permanece com o fundo do terminal

#### Scenario: Tema do usuário em vigor

- **WHEN** há um tema ativo válido na configuração
- **THEN** as cores desse tema aparecem no grafo, no log e na legenda, de forma consistente entre as três regiões

#### Scenario: Cor de sessão prevalece sobre a do tema

- **WHEN** há cor de sessão em efeito e o tema declara outra cor de moldura
- **THEN** a moldura usa a cor da sessão, e as demais cores continuam vindo do tema

#### Scenario: Configuração problemática

- **WHEN** a configuração de tema não pôde ser aplicada
- **THEN** o painel continua observando a sessão, com o tema do terminal, e exibe uma linha explicando o problema

### Requirement: Rodapé com barra de status

O rodapé SHALL exibir uma barra de status com, no mínimo: a contagem de agentes em execução, a contagem de agentes concluídos, o estado da sessão, e os totais de tokens acumulados, separada do painel de log por uma régua.

O rodapé SHALL NOT exibir a linha de comando da sessão observada.

A interface SHALL NOT oferecer campo de entrada de prompt da sessão observada nem qualquer forma de enviar comandos, texto ou sinal para ela. O console de comandos do painel SHALL ser a única entrada de texto, SHALL alterar apenas a apresentação do painel, e SHALL aparecer apenas enquanto estiver aberto.

Enquanto o console está aberto, ele SHALL ocupar a linha da barra de status e SHALL NOT alterar a altura de nenhuma região da tela.

#### Scenario: Usuário digita na tela

- **WHEN** o console está fechado e o usuário digita texto que não corresponde a um atalho
- **THEN** nada é enviado à sessão observada e nenhum campo de entrada aparece

#### Scenario: Console não desloca a tela

- **WHEN** o console é aberto e fechado
- **THEN** as cinco regiões mantêm as mesmas alturas, e a barra de status reaparece ao fechar

#### Scenario: Estado agregado visível

- **WHEN** há sub-agentes em execução
- **THEN** a barra de status mostra quantos estão em execução e quantos já concluíram, e indica que a sessão está ocupada

#### Scenario: Agentes concluídos continuam contados

- **WHEN** todos os sub-agentes terminaram e saíram da árvore
- **THEN** a barra de status continua mostrando quantos concluíram, e a árvore mostra só a sessão principal

### Requirement: Taxa de quadros declarada e configurável

A interface SHALL ter uma **taxa de quadros declarada**, em quadros por segundo, com **padrão explícito de 4 quadros por segundo**, e esse valor SHALL ser configurável pelo usuário. A taxa SHALL NOT ser uma constante escondida: o valor em vigor e o padrão SHALL estar documentados onde o usuário consulta as opções.

A taxa de quadros SHALL ser o ritmo máximo da animação, isto é, do movimento que indica execução. Ela SHALL NOT limitar a latência com que uma mudança de estado chega à tela: uma mudança observada SHALL ser desenhada sem esperar o próximo quadro de animação.

A animação SHALL existir enquanto há **trabalho a mostrar**: a sessão ocupada **ou** pelo menos um agente em execução. O estado da sessão SHALL NOT parar a animação de um agente vivo — quem trabalha se move na tela, seja a sessão ou um agente.

A interface SHALL NOT redesenhar quando nada mudou e nada está animando. Uma região só SHALL ser redesenhada quando o estado exibido mudou, quando o terminal foi redimensionado, ou quando a animação em curso pede um novo quadro. Como consequência observável, o painel com a sessão ociosa e sem eventos novos SHALL custar perto de zero de CPU, e o custo com a sessão ocupada SHALL crescer com a taxa de quadros e com o que muda na tela, não com o tamanho da tela.

Um valor de taxa de quadros inválido (não numérico, zero, negativo ou fora da faixa aceita) SHALL ser ignorado, SHALL fazer a interface usar o padrão, e SHALL ser comunicado na própria interface em uma linha legível, sem impedir a observação.

#### Scenario: Sessão ocupada anima ao ritmo declarado

- **WHEN** a sessão está ocupada e a taxa de quadros em vigor é N quadros por segundo
- **THEN** a indicação de movimento do nó raiz e dos nós em execução avança, e o número de quadros de animação desenhados por segundo não excede N

#### Scenario: Sessão ociosa com agentes em execução

- **WHEN** a sessão não está ocupada e há pelo menos um agente em execução
- **THEN** a indicação de movimento dos nós em execução avança ao ritmo declarado, e o painel redesenha, apesar de a sessão estar ociosa

#### Scenario: Sessão ociosa e sem agentes não redesenha

- **WHEN** a sessão está ociosa, nenhum agente está em execução, a indicação é estática, e nenhum evento novo chega nem o terminal é redimensionado
- **THEN** a interface não redesenha nenhuma região, e o custo de CPU medido do painel parado fica perto de zero

#### Scenario: Mudança de estado com a sessão ociosa

- **WHEN** a sessão está ociosa e um evento novo é lido, ou um agente muda de estado
- **THEN** a região afetada é desenhada em até um segundo, apesar de nenhuma animação estar em curso

#### Scenario: Taxa diferente do padrão

- **WHEN** o usuário configura uma taxa de quadros válida diferente do padrão e observa uma sessão ocupada
- **THEN** a animação passa a avançar à taxa configurada, e a taxa padrão deixa de valer

#### Scenario: Taxa sem configuração

- **WHEN** o usuário não configurou taxa de quadros
- **THEN** a interface usa o padrão de 4 quadros por segundo e não exibe aviso

#### Scenario: Valor de taxa inválido

- **WHEN** a configuração traz uma taxa de quadros inválida, como texto, zero ou um número negativo
- **THEN** a observação continua normalmente com a taxa padrão, e a interface exibe uma linha explicando que o valor foi ignorado

### Requirement: Indicador de custo do próprio observador

A interface SHALL exibir continuamente o **custo de CPU do próprio processo observador**, como percentual de **um núcleo**, medido como tempo de CPU consumido pelo processo sobre o tempo de parede decorrido, de modo que valores de execuções diferentes sejam comparáveis entre si. O indicador SHALL ficar na barra de título e SHALL se atualizar enquanto o painel estiver aberto, em intervalo declarado.

A medida SHALL ser obtida pelo próprio processo, sem depender de ferramenta externa instalada pelo usuário.

O indicador SHALL ser identificado em texto de forma compacta (`cpu N.N%`), sem repetir a palavra "observador" nem a unidade na barra, desde que a **natureza e a unidade** da medida — custo de CPU **do próprio observador**, em percentual de **um núcleo** — estejam declaradas na ajuda da linha de comando (`--help`). O indicador SHALL NOT ser apresentado como progresso de tarefa, de agente ou de sessão: SHALL NOT usar barra, medidor nem percentual de conclusão, e SHALL NOT ser confundível com um número de progresso que o Claude Code não fornece.

Quando a medida não puder ser obtida, o indicador SHALL mostrar o valor como **desconhecido**, e SHALL NOT mostrar zero nem manter um valor antigo como se fosse atual.

#### Scenario: O valor aparece e se atualiza

- **WHEN** o painel está aberto observando uma sessão
- **THEN** a barra de título mostra o custo de CPU do observador como percentual de um núcleo, e o valor é recalculado no intervalo declarado enquanto o painel permanece aberto

#### Scenario: Valor reflete a carga

- **WHEN** o painel passa de sessão ociosa e sem eventos para sessão ocupada com muitos agentes
- **THEN** o valor exibido acompanha a mudança de custo na atualização seguinte

#### Scenario: Não é progresso de tarefa

- **WHEN** o indicador é exibido ao lado do nó da sessão e dos nós de agentes
- **THEN** ele aparece rotulado em texto compacto (`cpu N.N%`), sem barra nem medidor, e nenhum nó exibe esse valor como andamento de trabalho

#### Scenario: Medida indisponível

- **WHEN** o sistema operacional não permite obter o consumo de CPU do processo
- **THEN** o indicador mostra o valor como desconhecido, nunca como zero, e o restante da interface continua atualizando normalmente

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

### Requirement: Console de comandos do painel

A interface SHALL oferecer um console de comandos **do painel**, aberto pela tecla `/`, que altera apenas a apresentação do painel e SHALL NOT enviar nada à sessão observada.

Enquanto o console está aberto, as teclas digitadas SHALL ir para a linha de comando e SHALL NOT acionar atalhos. O console SHALL fechar por `Esc`, por confirmação de uma linha vazia e por apagar com a linha já vazia, e o atalho de encerrar o observador SHALL continuar disponível de dentro dele.

Um comando desconhecido ou um argumento recusado SHALL manter o console aberto com uma mensagem legível e SHALL NOT alterar nada.

#### Scenario: Abrir e digitar

- **WHEN** o usuário aciona `/` e digita texto
- **THEN** uma linha de comando aparece com o que foi digitado, nenhum atalho é acionado e nada é enviado à sessão observada

#### Scenario: Sair de dentro do console

- **WHEN** o console está aberto e o usuário aciona o atalho de encerrar o observador
- **THEN** o observador restaura o terminal e encerra com código de saída zero

#### Scenario: Fechar sem executar

- **WHEN** o console está aberto e o usuário aciona `Esc`
- **THEN** o console fecha, o que foi digitado é descartado e nada no painel muda

#### Scenario: Comando recusado

- **WHEN** o usuário confirma um comando que o painel não reconhece
- **THEN** o console continua aberto, exibe uma mensagem dizendo o que foi recusado, e nenhuma cor nem estado do painel muda

### Requirement: Cor da moldura segundo a cor da sessão

A moldura do painel SHALL ser pintada com a cor da sessão quando houver uma, e com a cor do tema quando não houver.

A cor da sessão SHALL vir de duas fontes, nesta precedência: a escolha feita no console do painel, válida apenas para a execução corrente; e, na ausência dela, a cor que a sessão observada registrou no transcript. O console SHALL oferecer como desfazer a escolha e voltar a seguir o transcript.

Uma cor explicitamente redefinida para o padrão SHALL usar a cor do tema, e SHALL ser distinta de nunca ter havido escolha. Um nome de cor que o painel não conhece SHALL usar a cor do tema e SHALL NOT ser trocado por outra cor.

A cor em efeito SHALL estar disponível **em texto** na barra de status, incluindo o caso em que o painel não pinta aquela cor e mantém a do tema.

#### Scenario: Cor registrada pela sessão observada

- **WHEN** a sessão observada registrou uma cor conhecida e o usuário não escolheu nenhuma no console
- **THEN** a moldura é desenhada nessa cor e a barra de status nomeia a cor em texto

#### Scenario: Escolha do painel sobrepõe a da sessão

- **WHEN** a sessão observada registrou uma cor e o usuário escolhe outra no console
- **THEN** a moldura passa a usar a cor escolhida no console

#### Scenario: Voltar a seguir a sessão observada

- **WHEN** o usuário desfaz, no console, a escolha de cor do painel
- **THEN** a moldura volta à cor registrada pela sessão observada, ou à do tema se não houver

#### Scenario: Nome de cor desconhecido no transcript

- **WHEN** a sessão observada registrou um nome de cor que o painel não conhece
- **THEN** a moldura usa a cor do tema, o painel continua observando sem erro, e a barra de status mostra o nome registrado indicando que não foi aplicado
