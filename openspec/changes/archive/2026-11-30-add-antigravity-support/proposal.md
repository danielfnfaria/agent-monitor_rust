## Why

O `agent-monitor` hoje observa apenas sessões do Claude Code (`~/.claude/projects/`), com
descoberta, tradução de transcript, descoberta de sub-agentes, famílias de modelo
(`opus`/`sonnet`/`haiku`) e rótulo de barra de título acoplados a esse formato. Quem usa o
**Antigravity CLI (`agy`)** — cujos transcripts ficam em
`~/.gemini/antigravity-cli/brain/<id>/.system_generated/logs/transcript.jsonl` — não consegue
usar o painel para acompanhar sessões nem árvores de sub-agentes do `agy`.

## What Changes

- **Suporte de fonte ao Antigravity CLI (`agy`)**, lendo somente texto plano em
  `~/.gemini/antigravity-cli/` (`history.jsonl` e `brain/<id>/.system_generated/logs/transcript.jsonl`),
  **sem** abrir bancos SQLite (`conversation_summaries.db`) e **sem** chamadas de rede,
  preservando estritamente a invariante somente leitura / sem efeito colateral.
- **Seleção de fonte na CLI (`--source`)**:
  - `--source auto` (padrão): na descoberta por projeto/diretório corrente, compara a sessão
    mais recente do Claude Code com a sessão mais recente do Antigravity CLI e escolhe a
    modificada mais recentemente; em `--session ID`, procura no Claude Code e no Antigravity;
    em `--file PATH`, detecta o formato automaticamente pelo conteúdo/caminho.
  - `--source claude` e `--source antigravity`: restringem a descoberta e o significado de
    `--root` à fonte escolhida.
- **Camada anticorrupção para o JSONL do Antigravity**: traduz `USER_INPUT`, `PLANNER_RESPONSE`
  (incluindo múltiplas `tool_calls` numa linha, deduplicação de tokens por `step_index`, e fim
  de turno quando `status == "DONE"` sem `tool_calls`), `GENERIC` (resultados, `RUNNING` e
  `ERROR`) e `SYSTEM_MESSAGE` para o mesmo vocabulário de `domain::Event`.
- **Sub-agentes do Antigravity em árvore recursiva**: descoberta a partir de chamadas
  `invoke_subagent` e da resposta `GENERIC` com `conversationId` / `logAbsoluteUri`, seguindo os
  transcripts irmãos em `brain/<child-id>/` em qualquer profundidade, com estado derivado do
  turno do próprio sub-agente, sinais de `manage_subagents` (`kill`/`kill_all`) e `mtime`.
- **Famílias de modelos Gemini na TUI e no `config.toml`**: acrescenta `gemini_pro`
  (`gemini-pro`), `gemini_flash` (`gemini-flash`) e `gemini` (`gemini`) ao lado de `opus`,
  `sonnet`, `haiku` e `unknown`, com cores ANSI nomeadas legíveis em terminal claro e escuro,
  abreviação conservadora de nomes `gemini-*`, e identificação da fonte (`Antigravity` /
  `Claude Code`) na barra de título.
- **Documentação empírica e fixtures**: `docs/PLATAFORMA_ANTIGRAVITY.md` (já medido em disco
  sobre `agy 1.5.20`) e fixtures anonimizados sob `tests/fixtures/` cobrindo sessão básica,
  sub-agentes aninhados, agente retomado, agente encerrado/interrompido, linha malformada e
  primeira conversa sem `conversationId` no `history.jsonl`.
- **Fora de escopo**: Antigravity Desktop App / IDE (`~/.gemini/antigravity/`), leitura de
  `conversation_summaries.db` (SQLite WAL), integração HTTP com `ConversationService`, e
  invenção de campos ausentes (`advisor`, `gitBranch`, `version` — e `effort` quando o modelo
  não traz sufixo explícito de esforço — permanecem ausentes quando o transcript não os grava).

## Capabilities

### New Capabilities

Nenhuma.

### Modified Capabilities

- `session-source`: generaliza a descoberta para múltiplas fontes (`auto`, `claude`,
  `antigravity`), acrescenta tradução do formato JSONL do Antigravity CLI, descoberta de
  sub-agentes por referência entre transcripts sob `brain/`, e estende a garantia de
  não-interferência também ao diretório de dados do Antigravity CLI.
- `observer-tui`: estende "Cores por papel" para famílias de modelos Gemini além das famílias
  Claude e qualifica a barra de título para identificar a fonte observada (`Claude Code` ou
  `Antigravity`) sem assumir exclusivamente Claude Code.
- `theme-config`: acrescenta as chaves de cor `gemini_pro`, `gemini_flash` e `gemini` nos temas
  declarados pelo usuário, preservando compatibilidade total com temas parciais existentes.

## Impact

- `docs/PLATAFORMA_ANTIGRAVITY.md`: registro empírico do formato e das 7 armadilhas medidas em
  `agy 1.5.20`.
- `domain/src/event.rs` e `domain/src/fold.rs`: campo opcional de identificação da fonte
  (`SessionSource` ou `provider`) em `Event::SessionStart` / `SessionState`, mantendo o domínio
  100% puro (sem I/O nem relógio).
- `app/src/source.rs` (novo) + `app/src/translation.rs` / `app/src/translation_antigravity.rs`
  (ou submódulo `translation/{mod,claude,antigravity}.rs`): separação limpa entre os dois
  formatos atrás de um único contrato interno.
- `app/src/discovery.rs` e `app/src/cli.rs`: `--source auto|claude|antigravity`, descoberta em
  `~/.gemini/antigravity-cli/` via `history.jsonl` + `brain/`, e seleção do mais recente no
  modo `auto`.
- `app/src/nodes.rs` e `app/src/observer.rs`: descoberta de nós específica por fonte (Claude
  via `subagents/*.meta.json`; Antigravity via `invoke_subagent` → `brain/<child-id>/`).
- `app/src/tui/theme.rs`, `app/src/tui/config.rs`, `app/src/tui/layout.rs`,
  `app/src/tui/graph.rs`: famílias `GeminiPro`/`GeminiFlash`/`Gemini`, abreviação de modelos
  `gemini-*` e rótulo de fonte na barra de título.
- Sem dependência nova (nenhum `rusqlite`, nenhum cliente HTTP).
- Risco principal: regressão na descoberta/tradução do Claude Code ou quebra da invariante
  somente leitura no diretório do `agy` — mitigado mantendo os 343 testes existentes verdes e
  replicando o teste de não-interferência sobre cópia estática de fixtures Antigravity.
