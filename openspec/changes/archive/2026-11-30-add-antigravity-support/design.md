## Context

O `agent-monitor` já tem uma fronteira arquitetural limpa entre `domain/` (puro, agnóstico de
formato) e `app/` (adaptadores de disco, JSON, CLI e TUI). Quase toda a especificidade do
Claude Code está concentrada em quatro lugares de `app/`:

1. `app/src/discovery.rs` + `app/src/cli.rs` (`~/.claude/projects/<projeto>/<id>.jsonl`);
2. `app/src/translation.rs` (JSONL do Claude Code -> `domain::Event`);
3. `app/src/nodes.rs` + `app/src/observer.rs` (`<sessão>/subagents/agent-<id>.{jsonl,meta.json}`);
4. `app/src/tui/{theme,config,layout,graph}.rs` (famílias `opus`/`sonnet`/`haiku`, abreviação
   `claude-*`, rótulo `"Claude Code"` na barra de título).

O levantamento empírico em `docs/PLATAFORMA_ANTIGRAVITY.md` (medido sobre `agy 1.5.20`)
mostrou que o Antigravity CLI grava transcripts JSONL ao vivo sob
`~/.gemini/antigravity-cli/brain/<conversation-id>/.system_generated/logs/transcript.jsonl`,
e revelou armadilhas importantes (principalmente o SQLite WAL em `conversation_summaries.db` e
a ausência de `conversationId` no primeiro prompt de uma conversa nova em `history.jsonl`).

## Goals / Non-Goals

**Goals**

- Observar ao vivo sessões do Antigravity CLI (`agy`) — sessão principal, sub-agentes em
  qualquer profundidade, log, tokens e barra de status — com o mesmo painel, mesmos atalhos e
  mesmas invariantes (somente leitura, sem progresso inventado, sem campos inventados, cor
  nunca como único portador).
- Manter 100% do comportamento existente do Claude Code sem regressão.
- Escolher automaticamente, no modo padrão (`--source auto`), a sessão mais recente do projeto
  entre Claude Code e Antigravity CLI, com `--source claude|antigravity|auto` disponível na CLI.
- Colorir e abreviar modelos Gemini de forma legível em terminais claros e escuros, com
  configuração opcional no `config.toml`.
- Manter o custo de CPU do observador na mesma faixa medida hoje (~0,08%–0,20% de 1 núcleo,
  muito abaixo do teto de 3%).

**Non-Goals**

- Suportar Antigravity Desktop App / IDE (`~/.gemini/antigravity/`) nesta change.
- Abrir `conversation_summaries.db` ou `conversations/*.db` (SQLite WAL).
- Consultar a API HTTP local (`ConversationService`) do Antigravity.
- Deduzir `advisor`, `gitBranch` ou `version` a partir de arquivos externos fora da raiz
  observada: se o transcript não declara, fica `None` (desconhecido/omitido). Para `effort`,
  o Antigravity codifica o nível escolhido no sufixo de `PLANNER_RESPONSE.model`
  (`-low`/`-medium`/`-high`/`-xhigh`/`-max`); só extraímos quando esse sufixo explícito
  existe, mantendo `None` nos demais modelos.

## Decisions

### D1. Somente texto plano: nunca abrir SQLite do Antigravity

`conversation_summaries.db` opera em modo WAL (`writer version 2, read version 2`). Medição
direta em `agy 1.5.20` mostrou que:
- `SQLITE_OPEN_READONLY` falha com `SQLITE_CANTOPEN (14)` sem `-shm`;
- abrir leitura-escrita criaria `-shm`/`-wal` sob `~/.gemini/antigravity-cli/`, violando a
  invariante de não-interferência;
- `?immutable=1` ignora o `-wal` ativo (ficou parado em `step_count=39` sem ver o sub-agente
  em execução enquanto `transcript.jsonl` já estava no `step_index=65`).

Portanto o adaptador lê **apenas** `history.jsonl` e `transcript.jsonl`, sem nenhuma
dependência de SQLite.

### D2. Identificação de fonte (`SourceKind`) e detecção de formato

Introduzimos um enum pequeno e explícito `SourceKind { Claude, Antigravity }` no `app/` (e um
`SessionPlatform { ClaudeCode, Antigravity }` opcional em `domain::Event::SessionStart` /
`SessionState` apenas para rotulagem da barra de título — sem nenhuma lógica de formato no
`domain`).

- Na CLI: `--source auto | claude | antigravity` (padrão: `auto`).
- Significado de `--root DIR`:
  - Com `--source claude`: `DIR` é a raiz do Claude Code (equivalente a `~/.claude`, 100%
    compatível com todos os testes atuais).
  - Com `--source antigravity`: `DIR` é a raiz do Antigravity CLI (equivalente a
    `~/.gemini/antigravity-cli`).
  - Com `--source auto` e `--root DIR` explícito: detecta pela estrutura de `DIR` (`projects/`
    vs `brain/` ou `history.jsonl`; se ambos existirem ou nenhum, tenta ambos). Sem `--root`,
    usa `$HOME/.claude` e `$HOME/.gemini/antigravity-cli` em conjunto.
- Em `--file PATH`: inspeciona o caminho (`.../.system_generated/logs/transcript.jsonl`) e/ou a
  primeira linha JSON não-vazia (`step_index` + `created_at` => Antigravity; `type` em
  minúsculas + `timestamp` => Claude). Em arquivo vazio, cai pelo padrão de caminho (e Claude
  como fallback neutro, preservando compatibilidade com testes de arquivo vazio).

### D3. Descoberta por projeto no Antigravity (`history.jsonl` + correlação de 1º turno)

Dado um diretório de projeto `P` (normalizado sem barra final supérflua):
1. Lê `<root>/history.jsonl` (ausência do arquivo => nenhuma sessão encontrada, sem erro fatal).
2. Coleta todos os `conversationId` das linhas cujo `workspace == P` e cujo arquivo
   `<root>/brain/<id>/.system_generated/logs/transcript.jsonl` existe.
3. Para linhas com `workspace == P`, sem `conversationId` e `type != "slash_command"` (armadilha
   2: primeira mensagem de conversa nova), escaneia `<root>/brain/*/.system_generated/logs/transcript.jsonl`
   ainda não associados, lê apenas a **primeira linha** (`step_index == 0`, `type == "USER_INPUT"`),
   e associa se `|created_at - timestamp_ms| <= 2s` e `content` contém `display`.
4. Escolhe a conversa cujo `transcript.jsonl` tem o maior `mtime` (desempate pelo maior caminho).

No modo `--source auto`, compara o `mtime` do candidato Claude Code com o do candidato
Antigravity CLI e escolhe o mais recente. Se apenas uma fonte tiver sessão para o projeto,
usa essa sem reclamar da outra. Se nenhuma tiver, relata ambos os diretórios procurados e
encerra com código 1.

Em `--session ID`:
- Valida `ID` sem separadores (`/`, `\`, `.`, `..`).
- No Antigravity, verifica diretamente `<root>/brain/<ID>/.system_generated/logs/transcript.jsonl`.
- No modo `auto`, procura no Claude Code e no Antigravity (ambos os IDs são UUIDs disjuntos).

### D4. Camada anticorrupção do Antigravity (`translation/antigravity.rs`)

`IncrementalReader` passa a carregar um `Translator` parametrizado por `SourceKind` (ou enum
`FormatTranslator::{Claude(ClaudeTranslator), Antigravity(AntigravityTranslator)}`) com
contexto opcional de sessão (`session_id`, `directory`) injetado na criação — porque, ao
contrário do Claude Code, as linhas do `transcript.jsonl` do Antigravity não repetem
`sessionId` nem `cwd`.

Mapeamento de linhas do Antigravity para `domain::Event`:

- **Primeira linha reconhecida** emite `Event::SessionStart { timestamp, session, directory, git_branch: None, version: None, platform: Some(SessionPlatform::Antigravity) }` (uma única vez por arquivo).
- `type == "USER_INPUT"`: extrai o corpo entre `<USER_REQUEST>` e `</USER_REQUEST>` (se
  presente), resume em 1 linha -> `Event::UserPrompt`.
- `type == "PLANNER_RESPONSE"`:
  - `message_id = Some(MessageId::new(format!("step-{step_index}")))` (garante contagem única
    de tokens mesmo quando uma linha gera vários eventos de `tool_calls`).
  - `tokens`: presente quando `input_tokens` e `output_tokens` existem (`cache_read = cache_read_tokens.unwrap_or(0)`, `cache_creation = 0`).
  - Se `tool_calls` está presente e não-vazio:
    - Para cada chamada `i` (com `tool_use = ToolUseId::new(format!("step-{step_index}-call-{i}"))`):
      - Se `name == "invoke_subagent"`: emite `Event::SubagentStart` com `kind = arg("TypeName")`,
        `description = arg("Role")`, `model = arg("Model")` (se diferente de `"inherit"`).
      - Caso contrário: emite `Event::ToolUseStart` com `name` e `argument` (desembrulhando
        aspas JSON internas das strings em `args`, testando campos comuns como `CommandLine`,
        `Path`, `Query`, `query`, `Prompt`, `toolSummary`, `Action`, `Target`, etc.).
    - Se a linha também traz `model`, atualiza o modelo da sessão principal (emitindo um
      `AssistantTurn` leve **ou** aplicando `model` antes das chamadas — importante: um
      `AssistantTurn` com o mesmo `message_id` + `ToolUseStart` com o mesmo `message_id` não
      duplica tokens graças à deduplicação em `SessionState::count`, mas adiciona entrada extra
      no log; alternativa ainda mais limpa: `Event::ToolUseStart` / `SubagentStart` preservam o
      contrato atual e emitimos `Event::AssistantTurn` quando `model` mudou ou não há
      `tool_calls`, **ou** emitimos `AssistantTurn` sempre antes de `tool_calls`? Vamos conferir:
      no Claude Code, o modelo vem na linha `assistant` de texto/thinking antes do `tool_use`,
      enquanto no Antigravity uma linha `PLANNER_RESPONSE` combina thinking + model + tokens +
      `tool_calls`. Emitir `AssistantTurn` **apenas** quando não há `tool_calls` deixaria
      `state.model()` como `None` enquanto a sessão só faz tool calls! Solução limpa e sem
      ruído no log: adicionar `model: Option<String>` opcional em `ToolUseStart` ou atualizar
      `self.model` via um `AssistantTurn` apenas na primeira vez / mudança de modelo? Melhor
      ainda: emitir `Event::AssistantTurn` quando `tool_calls` está vazio **ou** quando `model`
      ainda não foi anunciado/mudou na sessão! Assim o nó raiz mostra o modelo imediatamente no
      1º passo, tokens nunca duplicam graças a `step-{step_index}`, e o log não fica poluído
      com entradas `assistant` repetidas a cada tool call!).
  - Se `tool_calls` está ausente ou vazio e `status == "DONE"`:
    - Emite `Event::AssistantTurn` (com `model`, `effort: None`, `advisor: None`, `message`,
      `tokens`) seguido de `Event::TurnEnd { timestamp }`.
- `type == "GENERIC"`:
  - Remove linhas iniciais `Created At: ...` / `Completed At: ...` antes de resumir.
  - Se `status == "ERROR"` e houver `error`, resume `error`; senão resume `content` (e se
    `status == "RUNNING"`, inclui indicação de execução em andamento).
  - Emite `Event::ToolResult { timestamp, tool_use, summary }`.
- `type == "SYSTEM_MESSAGE"`:
  - Se vier com `sender=<child-id>` (mensagem de sub-agente para o pai), emite `Event::SubagentEnd`
    ou `Event::ToolResult`? Atenção: uma mensagem de sub-agente pode ser uma pergunta ou entrega
    parcial, **não** necessariamente o fim definitivo; o estado do sub-agente vem do próprio
    transcript dele (D5). Portanto `SYSTEM_MESSAGE` com `sender=` entra no log como `ToolResult`
    resumido (sem encerrar o sub-agente à força) e demais `SYSTEM_MESSAGE` no pai contam como
    `UnknownType` (exceto no transcript de um sub-agente, onde abrem o turno do sub-agente para
    efeito de estado!).
- Outros tipos desconhecidos -> `Translation::UnknownType` (contados); JSON inválido ou sem
  `type` / `created_at` RFC 3339 -> `Translation::Malformed` (contados, nunca erro fatal).

### D5. Descoberta e estado de sub-agentes do Antigravity (recursiva, sem `meta.json`)

No `Observer`, extraímos a estratégia de descoberta de sub-agentes para um enum/adaptador por
fonte:
- `ClaudeNodes`: mantém o `Discoverer` atual (0 alterações no caminho Claude).
- `AntigravityNodes`:
  - A partir das linhas lidas de qualquer transcript observado (principal ou sub-agente, em
    qualquer profundidade), detecta:
    1. Chamadas `invoke_subagent` (guarda `TypeName`, `Role`, `Model`, timestamp e `tool_use_id`
       em fila pendente do pai);
    2. Respostas `GENERIC` cujo `content` contém `Created the following subagent:` com o JSON
       embutido `{"conversationId": "<child-id>", "logAbsoluteUri": "file://..."}`: extrai
       `<child-id>` e resolve o caminho `<root>/brain/<child-id>/.system_generated/logs/transcript.jsonl`
       (usando `<root>/brain/<child-id>/...` em vez de confiar cegamente em caminho arbitrário
       fora da raiz, garantindo funcionamento com fixtures portáveis e segurança de path!);
    3. Chamadas `manage_subagents` com `Action == "kill"` (extrai `ConversationIds`) ou
       `Action == "kill_all"` (marca todos os filhos diretos daquele pai como interrompidos).
  - Para cada sub-agente descoberto, lê seu `transcript.jsonl` incrementalmente com o mesmo
    `IncrementalReader` (que também alimenta o `SessionState`: log, tokens, atividade, e
    recursivamente descobre netos se o filho também chamar `invoke_subagent`!).
  - Constrói `AgentNode` com `AgentMeta` derivado **a cada rodada** (nunca preso em estado
    antigo):
    - `kind`: `TypeName` da chamada `invoke_subagent`;
    - `description`: `Role` da chamada `invoke_subagent`;
    - `model`: último `model` visto em `PLANNER_RESPONSE` do próprio filho, ou fallback para
      `Model` do `invoke_subagent` (se ≠ `"inherit"`);
    - `parent`: `None` se filho da sessão principal (com `tool_use_id` correlacionando ao `Call`
      de `Origin::Main`), ou `Some(parent_agent_id)` se filho de outro sub-agente;
    - `stopped_by_user`: `Some(true)` se morto por `manage_subagents` ou se o filho terminou com
      `status == "CANCELLED"`;
    - `finished`: `Some(true)` **se e somente se** o último evento relevante do turno do filho
      fechou o turno (`PLANNER_RESPONSE` `status == "DONE"` sem `tool_calls`) e nenhum novo
      `SYSTEM_MESSAGE` / `USER_INPUT` / `PLANNER_RESPONSE` o reabriu; caso contrário `None`!
    - `transcript_mtime`: `mtime` do `transcript.jsonl` do filho; `meta_mtime`: timestamp do
      spawn quando o arquivo do filho ainda não apareceu em disco (evita falso `Unknown` nos
      milissegundos iniciais).
  - Assim `domain::state::state()` e `domain::Tree::build()` funcionam **intactos**, incluindo:
    - sub-agente rodando -> `Running`;
    - sub-agente concluiu turno -> `Completed`;
    - sub-agente retomado por `send_message` -> novo `SYSTEM_MESSAGE` reabre turno -> `finished`
      volta a `None` -> `Running`;
    - sub-agente morto -> `Interrupted`;
    - sub-agente travado sem escrita além do intervalo de obsolescência -> `Unknown`.

### D6. Famílias Gemini no tema, legenda e abreviação

Em `app/src/tui/theme.rs`:
- `Family` ganha três variantes: `GeminiPro`, `GeminiFlash`, `Gemini` (além de `Opus`, `Sonnet`,
  `Haiku`, `Unknown`).
- Regras em `Family::from_model` (case-insensitive):
  - `opus` -> `Opus`
  - `sonnet` -> `Sonnet`
  - `haiku` -> `Haiku`
  - contém `gemini` e (`pro` | `neon` | `ultra`) -> `GeminiPro`
  - contém `gemini` e (`flash` | `hydrogen` | `lite`) -> `GeminiFlash`
  - contém `gemini` -> `Gemini`
  - qualquer outro / ausente -> `Unknown`
- Cores padrão (ANSI nomeadas, 100% legíveis em fundo claro e escuro):
  - `gemini_pro`: `Color::Magenta`
  - `gemini_flash`: `Color::Yellow`
  - `gemini`: `Color::Blue`
- Chaves em `config.toml` (`[themes.<nome>]`): `gemini_pro`, `gemini_flash`, `gemini`. Temas
  parciais que não declaram essas chaves herdam o padrão sem aviso nem erro.
- Legenda: ordem fixa `opus`, `sonnet`, `haiku`, `gemini-pro`, `gemini-flash`, `gemini`,
  `unknown` — exibindo **apenas** as famílias efetivamente presentes na sessão.
- Abreviação em `abbreviate_model`:
  - Mantém exatamente a regra atual para `claude-(opus|sonnet|haiku)-...`.
  - Para `gemini-<ver>-<variante>[-tiered][-(low|medium|high)]`, onde `<ver>` é `<N>` ou
    `<N>.<M>` (1–2 dígitos por componente) e `<variante>` é um de `pro`, `flash`, `flash-lite`,
    `ultra`, `neon`, `hydrogen`: abrevia para `gem-<ver>-<variante>` (ex.: `gemini-4-neon-high`
    -> `gem-4-neon`, `gemini-4-hydrogen-tiered-high` -> `gem-4-hydrogen`, `gemini-2.5-pro` ->
    `gem-2.5-pro`). Qualquer outro nome `gemini-*` (por exemplo com data no fim ou variante
    desconhecida) volta **inteiro**.

### D7. Desempenho (medição antes e depois)

Baseline atual registrado no `README.md` (medido via `getrusage(RUSAGE_SELF)` em sessão Claude
Code):
- Sessão ociosa sem agentes vivos: **0,08%** de 1 núcleo (2 draws / 12 s)
- Sessão ociosa com agentes rodando: **0,20%** de 1 núcleo (48 draws / 12 s)
- Sessão ocupada: **0,20%** de 1 núcleo (48 draws / 12 s)

O adaptador Antigravity reutiliza exatamente o mesmo `IncrementalReader` com atalho de `stat`
`(dev, inode, size)` antes de `open`, sem abrir SQLite e sem reler arquivos inalterados, e a
descoberta de sub-agentes é dirigida por eventos (não varre o diretório `brain/` inteiro a cada
tick de 200 ms!). Na tarefa de fechamento mediremos `--stats` sobre uma sessão Antigravity real
e sobre carga sintética equivalente para confirmar permanência bem abaixo de 3% (meta: < 0,5%).

## Risks / Trade-offs

- **Formato interno do `agy` pode mudar**: o `invoke_subagent` e o bloco `"Created the following
  subagent:"` são strings de texto no `GENERIC.content`, não um schema versionado. Mitigação:
  toda a extração fica isolada em `app/src/translation/antigravity.rs` + `app/src/nodes_antigravity.rs`,
  com fixtures capturados; se o formato mudar, sub-agentes ou campos ausentes degradam sem
  derrubar o painel.
- **Sub-agente spawned antes de o pai receber `GENERIC` ou retomado em sessão já existente**:
  como carregamos o histórico completo do transcript principal antes de iniciar o loop, todos os
  `invoke_subagent` + `GENERIC` já ocorridos são correlacionados na carga inicial.
- **Correlação de 1º turno sem `conversationId` no `history.jsonl`**: se duas sessões novas
  forem abertas no mesmo segundo com o mesmo texto exato em dois terminais, o desempate pelo
  `transcript.jsonl` mais recente ainda escolhe uma sessão válida daquele workspace.
- **Dependência de `domain` limpa**: `domain` continua só com `chrono` e todas as proibições de
  `domain/clippy.toml` intactas.

## Open Questions

Nenhuma. Todas as decisões de produto (modo `auto` + `--source`, escopo `agy` em
`~/.gemini/antigravity-cli`, famílias Gemini no tema/abreviação, e fluxo OpenSpec) foram
alinhadas com o usuário.
