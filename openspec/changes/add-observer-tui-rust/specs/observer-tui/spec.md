## ADDED Requirements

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

## MODIFIED Requirements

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
