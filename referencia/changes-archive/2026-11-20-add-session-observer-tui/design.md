## Context

Motivação e escopo: ver `proposal.md`. Requisitos: ver `specs/session-source/spec.md` e `specs/observer-tui/spec.md`.

O que foi apurado sobre a plataforma, verificado no Claude Code 2.1.329 e em transcripts desta máquina:

- **Não existe API pública para anexar-se a uma sessão interativa** do `claude` aberta num terminal. As superfícies documentadas (`claude agents --json`, `claude logs`, `claude attach`) só enxergam sessões em background. Sobra o transcript em disco — que é exatamente a fonte de que precisamos para um observador.
- **Transcript da sessão**: `~/.claude/projects/<cwd-com-não-alfanuméricos-trocados-por-hífen>/<session-id>.jsonl`, uma linha JSON por evento, escrita ao longo da sessão.
- **Sub-agentes**: `~/.claude/projects/<proj>/<session-id>/subagents/agent-<agentId>.jsonl` mais um irmão `agent-<agentId>.meta.json`. O meta traz, confirmado em arquivo real: `agentType`, `description`, `model`, `spawnDepth`, `toolUseId`, `requestShape`, `finished`.
- **Campos úteis nas linhas `assistant` do transcript principal**, confirmados: `requestedModel`, `effort`, `perTurnEffort`, `advisorModel`, `attributionSkill`, `thinkingDurationMs`, e `message.usage` com `input_tokens`, `output_tokens`, `cache_read_input_tokens`, `cache_creation_input_tokens`. Linhas `user` com `toolUseResult` trazem o resultado de ferramenta e `permissionDecision`.
- **O formato é interno.** A documentação diz, com todas as letras, que muda entre versões e não é contrato. Há tipos de linha não documentados em uso hoje (`api-request`, `api-request-blob`, `attachment`, `queue-operation`, `ai-title`, `file-history-snapshot`, `mode`, `permission-mode`).
- **O mockup tem elementos sem fonte de dados**: a camada "jev · fork layer", os números de "forks" e as barras percentuais de progresso por sub-agente. O Claude Code não emite nada equivalente. O painel do advisor, ao contrário, tem fonte real (`advisorModel`), ainda que sem o detalhe de "conselhos" mostrado no mockup.

## Goals / Non-Goals

**Goals:**

- Uma fronteira única e estreita com o formato do Claude Code, para que uma quebra de versão fique contida num módulo e coberta por fixtures.
- Caminho de dados assíncrono de ponta a ponta: a leitura de arquivo nunca bloqueia o desenho da tela.
- Layout fiel ao mockup no que tem dado real por trás, e honesto no que não tem.
- Testável sem terminal: o estado derivado é calculável a partir de um transcript de fixture, sem subir a TUI.

**Non-Goals:**

- Abstrair outras fontes além do transcript em disco (por exemplo `claude agents --json`, hooks via HTTP, OpenTelemetry). A interface interna de fonte fica desenhada para admitir uma segunda implementação depois, mas só há uma nesta change.
- Suportar versões antigas do Claude Code. Nesta change o alvo é a versão instalada; versões cujo formato divergir caem na degradação por linha desconhecida.
- Reproduzir o conteúdo de um turno (texto do assistente, diffs, saídas completas). O log é de uma linha por evento.

## Decisions

### D1 — Fonte de dados: tail do transcript, não SDK nem hooks

Transcript em disco, lido de forma incremental.

*Por quê*: é a única fonte que enxerga uma sessão interativa que o usuário abriu no próprio terminal, que é o caso de uso escolhido (observador read-only, lado a lado).

*Alternativas*: o **Agent SDK** (`claude-agent-sdk`) daria eventos tipados e estáveis, mas exige que o observador seja quem hospeda a sessão — o que é o papel "cliente completo", descartado. **Hooks** (`type: "http"` com `async: true`) dariam um fluxo de eventos push bem definido, incluindo `SubagentStart`/`SubagentStop`, mas exigem alterar o `settings.json` do usuário, valem só para sessões iniciadas depois disso, e `--bare` as desliga — cedo demais para impor isso. **`claude agents --json`** só vê sessões em background. Hooks ficam registrados como a evolução natural para precisão de eventos.

### D2 — Camada anticorrupção explícita, com vocabulário próprio

Um módulo `transcript/` traduz linhas cruas em eventos de domínio (`SessionStarted`, `UserPrompt`, `AssistantTurn`, `ToolCallStarted`, `ToolCallFinished`, `SubagentStarted`, `SubagentFinished`, `TurnFinished`, `UnknownLine`). Nenhum outro módulo importa chaves do JSON do Claude Code.

*Por quê*: o formato é declaradamente instável. Com a fronteira estreita, uma quebra vira "linhas desconhecidas aumentando" na barra de status e um teste vermelho num só lugar, em vez de exceções espalhadas pela UI.

*Alternativa*: passar os dicionários brutos até os widgets. Mais rápido de escrever, e deixa a UI inteira acoplada a um formato que muda sem aviso.

### D3 — Pipeline em três camadas, com o estado no meio

```
discovery → tailer → parser → SessionState → widgets
            (async)  (puro)    (puro)         (Textual)
```

`tailer` é a única parte que toca o sistema de arquivos; `parser` e `SessionState` são funções puras sobre linhas e eventos; os widgets só leem o estado. O app observa o estado reativo do Textual e redesenha.

*Por quê*: torna todo o comportamento especificado testável sem TTY — alimenta-se um fixture e verifica-se o estado. Também garante que a leitura de arquivo não bloqueie o loop de eventos da TUI.

### D4 — Polling de 200 ms com `os.stat`, não notificação de sistema de arquivos

Uma tarefa assíncrona por arquivo observado, acordando a cada 200 ms: compara `st_size`/`st_ino`, lê o delta a partir do offset guardado, mantém um buffer da cauda parcial e só emite linhas terminadas em `\n`.

*Por quê*: atende o limite de um segundo da spec com folga, é trivialmente previsível, e evita uma dependência nativa. `watchfiles`/`inotify` adicionam dependência e, em macOS com `FSEvents`, não dão garantia melhor para o caso de arquivo que só cresce. Inode diferente ou tamanho menor que o offset ⇒ rotação/truncamento ⇒ reinicia do zero e reconstrói o estado (requisito da spec).

### D5 — Descoberta de sub-agentes por varredura do diretório

O mesmo laço de 200 ms varre `…/<session-id>/subagents/` em busca de `agent-*.jsonl` novos e relê os `*.meta.json` enquanto `finished` for falso. Cada transcript de sub-agente ganha seu próprio tailer.

*Por quê*: o `meta.json` entrega de graça tipo, descrição, modelo, profundidade e conclusão — exatamente os campos do cartão no mockup. O transcript do sub-agente entrega o volume de atividade. O caso "transcript existe, meta ainda não" é real e está especificado.

### D6 — Medidor de atividade no lugar da barra de progresso

Cada cartão de sub-agente mostra uma barra cuja origem é declarada: número de chamadas de ferramenta observadas e tempo decorrido, normalizados contra o maior valor entre os agentes vivos, com rótulo "atividade". Agente em execução recebe animação; agente concluído recebe barra cheia e marca de concluído.

*Por quê*: o mockup mostra "98%", "10%", "32%" — números que o Claude Code não fornece e que, inventados, seriam mentira na tela de quem confia no painel. A spec proíbe apresentá-los como progresso.

### D7 — Cor derivada da família do modelo

`claude-opus-*` → roxo, `claude-sonnet-*` → laranja, `claude-haiku-*` → azul, desconhecido → cinza. Uma única tabela, usada por grafo, log e legenda. Toda informação transmitida por cor aparece também como texto (nome do modelo no cartão, ator no log).

*Por quê*: é o código de cores do mockup, e é o único agrupamento que existe de fato nos dados. Acessibilidade: a cor nunca é o único portador de informação.

### D8 — Layout com Textual, grid fixo e um breakpoint

Árvore de widgets:

```
Screen
├── TitleBar            (sessão, cwd, branch, versão)
├── LegendBar           (famílias de modelo em uso)
├── GraphPane           (altura flexível, mínimo 12 linhas)
│   ├── MainSessionNode (modelo, esforço, advisor, ocupada/ociosa)
│   ├── Connector
│   └── SubagentLane    (cartões em linha, rolagem horizontal)
├── EventLogPane        (altura flexível, mínimo 6 linhas)
└── Footer
    ├── CommandLine     (cwd + comando da sessão, texto inerte)
    └── StatusBar       (n/m sub-agentes, estado, tokens, linhas desconhecidas)
```

Um breakpoint: abaixo de 100 colunas ou 30 linhas, `GraphPane` recolhe para uma linha-resumo e `EventLogPane` ocupa o espaço — o log e o status são o que precisa sobreviver.

*Por quê*: Textual já resolve resize, cores, foco e teste headless (`run_test()`), que é o que permite testar a UI sem TTY. Um breakpoint só, em vez de um sistema responsivo completo, mantém a complexidade proporcional.

### D9 — Linha de comando do rodapé é reconstruída, e dito que é

O transcript não guarda o `argv` da sessão. O rodapé mostra `<cwd> $ claude` acrescido do que dá para derivar (`--model`, `--advisor` quando `advisorModel` existe), marcado como reconstruído.

*Por quê*: o mockup tem essa linha e ela é útil como cabeçalho de contexto; apresentá-la como o comando literal seria afirmar algo que não foi observado.

### D10 — Empacotamento

Python ≥ 3.12, `uv` para dependências e execução, layout `src/opencow/`, entry point de console `opencow`. Runtime: só `textual` (que traz `rich`). Desenvolvimento: `pytest`, `pytest-asyncio`, `ruff`.

*Por quê*: `uv` já é o padrão de fato para CLIs Python e dá `uvx opencow` sem instalação global. Parsing com a stdlib mantém a superfície de dependências mínima para uma ferramenta que lê dados sensíveis do usuário.

### D11 — Privacidade por padrão

O log trunca prompt e resultado de ferramenta num resumo de uma linha, com indicação do tamanho omitido. O observador não grava nada em disco — sem arquivo de log próprio nesta change; erros vão para um painel na própria interface.

*Por quê*: a tela pode ficar visível em compartilhamento de tela ou gravação. O conteúdo integral não acrescenta nada ao propósito do painel.

## Risks / Trade-offs

- **O formato do JSONL muda entre versões do Claude Code** → fronteira única (D2), fixtures versionadas de transcript real, degradação por linha desconhecida com contador visível na barra de status, e a versão testada registrada no README. A TUI nunca quebra por um campo novo ou renomeado; ela mostra menos.
- **O layout dos transcripts de sub-agente (`<session-id>/subagents/`) foi confirmado por observação, não por documentação** → o código trata o diretório como opcional: se não existir, a faixa de sub-agentes fica no estado vazio e o resto do painel funciona.
- **Polling a 200 ms × N arquivos custa CPU numa sessão com muitos sub-agentes** → só os `.jsonl` com atividade recente são lidos; agentes com `finished: true` saem do laço; `os.stat` barato antes de qualquer leitura. Se ainda pesar, o intervalo vira configurável.
- **Escrita concorrente**: a leitura pode pegar uma linha pela metade → buffer de cauda parcial (D4), especificado e testado.
- **Reler o histórico de uma sessão longa na inicialização pode demorar** → a carga inicial roda numa tarefa assíncrona com a tela já desenhada em estado "carregando"; o limite de entradas de log em memória impede crescimento sem teto.
- **Fidelidade ao mockup vs. honestidade dos dados**: o painel não terá a camada de "forks" nem percentuais de conclusão. É uma diferença visível em relação à imagem de referência, assumida de propósito.
- **Terminal muito pequeno**: abaixo do breakpoint o grafo some. Preferiu-se perder o grafo a espremer os cartões até ficarem ilegíveis.

## Migration Plan

Projeto novo, sem nada em produção e sem dados a migrar. A entrega é um pacote instalável e um comando; desinstalar é remover o pacote. Nenhuma alteração em configuração do Claude Code, em `settings.json` ou no diretório `~/.claude`.

## Open Questions

- Qual intervalo de ociosidade define "sessão ociosa" na barra de status (5 s? 30 s?). Dá para começar com 10 s e ajustar com uso real; não muda spec, arquitetura nem tarefas.
- Limite de entradas do log em memória (1.000 como ponto de partida).
