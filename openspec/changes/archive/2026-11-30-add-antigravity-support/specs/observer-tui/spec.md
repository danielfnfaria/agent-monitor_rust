## MODIFIED Requirements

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
