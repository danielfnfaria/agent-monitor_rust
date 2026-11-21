## ADDED Requirements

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

## MODIFIED Requirements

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
