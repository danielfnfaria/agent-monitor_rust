## ADDED Requirements

### Requirement: Taxa de quadros declarada e configurável

A interface SHALL ter uma **taxa de quadros declarada**, em quadros por segundo, com **padrão explícito de 4 quadros por segundo**, e esse valor SHALL ser configurável pelo usuário. A taxa SHALL NOT ser uma constante escondida: o valor em vigor e o padrão SHALL estar documentados onde o usuário consulta as opções.

A taxa de quadros SHALL ser o ritmo máximo da animação, isto é, do movimento que indica execução. Ela SHALL NOT limitar a latência com que uma mudança de estado chega à tela: uma mudança observada SHALL ser desenhada sem esperar o próximo quadro de animação.

A interface SHALL NOT redesenhar quando nada mudou e nada está animando. Uma região só SHALL ser redesenhada quando o estado exibido mudou, quando o terminal foi redimensionado, ou quando a animação em curso pede um novo quadro. Como consequência observável, o painel com a sessão ociosa e sem eventos novos SHALL custar perto de zero de CPU, e o custo com a sessão ocupada SHALL crescer com a taxa de quadros e com o que muda na tela, não com o tamanho da tela.

Um valor de taxa de quadros inválido (não numérico, zero, negativo ou fora da faixa aceita) SHALL ser ignorado, SHALL fazer a interface usar o padrão, e SHALL ser comunicado na própria interface em uma linha legível, sem impedir a observação.

#### Scenario: Sessão ocupada anima ao ritmo declarado

- **WHEN** a sessão está ocupada e a taxa de quadros em vigor é N quadros por segundo
- **THEN** a indicação de movimento do nó raiz e dos nós em execução avança, e o número de quadros de animação desenhados por segundo não excede N

#### Scenario: Sessão ociosa não redesenha

- **WHEN** a sessão está ociosa, a indicação é estática, e nenhum evento novo chega nem o terminal é redimensionado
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

O indicador SHALL ser identificado em texto como CPU do observador e SHALL NOT ser apresentado como progresso de tarefa, de agente ou de sessão: SHALL NOT usar barra, medidor nem percentual de conclusão, e SHALL NOT ser confundível com um número de progresso que o Claude Code não fornece.

Quando a medida não puder ser obtida, o indicador SHALL mostrar o valor como **desconhecido**, e SHALL NOT mostrar zero nem manter um valor antigo como se fosse atual.

#### Scenario: O valor aparece e se atualiza

- **WHEN** o painel está aberto observando uma sessão
- **THEN** a barra de título mostra o custo de CPU do observador como percentual de um núcleo, e o valor é recalculado no intervalo declarado enquanto o painel permanece aberto

#### Scenario: Valor reflete a carga

- **WHEN** o painel passa de sessão ociosa e sem eventos para sessão ocupada com muitos agentes
- **THEN** o valor exibido acompanha a mudança de custo na atualização seguinte

#### Scenario: Não é progresso de tarefa

- **WHEN** o indicador é exibido ao lado do nó da sessão e dos nós de agentes
- **THEN** ele aparece rotulado em texto como CPU do observador, sem barra nem medidor, e nenhum nó exibe esse valor como andamento de trabalho

#### Scenario: Medida indisponível

- **WHEN** o sistema operacional não permite obter o consumo de CPU do processo
- **THEN** o indicador mostra o valor como desconhecido, nunca como zero, e o restante da interface continua atualizando normalmente
