## 1. Domínio puro: identificação de plataforma

- [x] 1.1 Em `domain/src/event.rs` e `domain/src/fold.rs`, adicionar `SessionPlatform { ClaudeCode, Antigravity }` opcional em `Event::SessionStart` (ou campo `platform: Option<SessionPlatform>`) e expor `SessionState::platform()`. Garantir que `domain/clippy.toml` continua intacto (zero I/O, zero relógio). Verificar com `cargo test -p domain` e `cargo clippy -p domain --all-targets -- -D warnings`.

## 2. Fixtures anonimizados do Antigravity CLI

- [x] 2.1 Criar fixtures reais anonimizados sob `tests/fixtures/` representando sessões do Antigravity CLI (`history.jsonl` + `brain/<id>/.system_generated/logs/transcript.jsonl`):
  - `agy_basic`: sessão multi-turno com `USER_INPUT`, `PLANNER_RESPONSE` (com e sem `tool_calls`), `GENERIC` (`DONE`, `RUNNING`, `ERROR`), sub-agente concluído e sub-agente rodando;
  - `agy_nested`: sub-agente de 2 níveis (`invoke_subagent` dentro de sub-agente), sub-agente retomado após `send_message`, e sub-agente morto via `manage_subagents` (`kill`);
  - `agy_first_turn_no_id`: conversa de 1º turno cuja entrada em `history.jsonl` omite `conversationId`;
  - `agy_malformed_and_unknown`: linha JSON inválida, linha truncada sem `\n`, `created_at` sem timezone e tipo desconhecido;
  - `agy_with_sqlite_stub`: fixture contendo também um arquivo `conversation_summaries.db` para o teste de não-interferência.
  Verificar que nenhum dado sensível/pessoal aparece nos fixtures (busca por caminhos reais de usuário/empresa).

## 3. Camada anticorrupção do Antigravity (`translation`)

- [x] 3.1 Reorganizar `app/src/translation.rs` (ou criar `app/src/translation/{mod,claude,antigravity}.rs`) mantendo a API pública do Claude intacta e adicionando `Format` / `SourceKind` + `AntigravityTranslator` com contexto opcional `(session_id, directory)`.
  - Traduzir `USER_INPUT` (extraindo `<USER_REQUEST>` antes de resumir), `PLANNER_RESPONSE` (múltiplas `tool_calls`, `invoke_subagent` -> `SubagentStart`, `MessageId("step-{step_index}")` para deduplicação de tokens, atualização de `model`, e `TurnEnd` quando `status == "DONE"` e sem `tool_calls`), `GENERIC` (limpando `Created At:`/`Completed At:`, tratando `ERROR`/`RUNNING` -> `ToolResult`) e `SYSTEM_MESSAGE`.
  - Desembrulhar aspas JSON internas em `tool_calls[i].args` para prévia de 1 linha.
  - Verificar com tabela de testes unitários cobrindo todas as variantes, deduplicação de tokens em passo com múltiplas ferramentas, entradas malformadas/sem timezone e resumo de 1 linha (privacidade).

## 4. Leitura incremental e descoberta de sessão (`discovery` + `cli`)

- [x] 4.1 Estender `IncrementalReader` e `Poller` para receberem o formato (`SourceKind`) e contexto inicial da sessão (`SessionId`, `Option<String>` de diretório), mantendo o construtor atual do Claude como atalho/padrão sem quebrar testes existentes. Verificar com testes de leitura incremental, linha truncada e reinício (`restarted`) sobre fixtures do Antigravity.
- [x] 4.2 Em `app/src/discovery.rs`, adicionar `SourceChoice { Auto, Claude, Antigravity }` e `SourceKind { Claude, Antigravity }` em `ChosenSession` (junto com `directory: Option<String>` para o Antigravity).
  - Implementar descoberta no Antigravity CLI via `history.jsonl` (match direto por `conversationId` + correlação de 1º turno sem `conversationId` via `created_at` ±2 s e texto de `display`) + `mtime` mais recente em `brain/<id>/.system_generated/logs/transcript.jsonl`.
  - Implementar `--session ID` e detecção automática de formato em `--file PATH`.
  - Implementar `--source auto` comparando o `mtime` mais recente entre Claude Code e Antigravity CLI, e `--root DIR` com auto-detecção de estrutura no modo `auto`.
  - Verificar com testes de descoberta cobrindo: precedência, empate/mais recente entre Claude e Antigravity, `--source claude`/`--source antigravity`, 1º turno sem `conversationId`, `--file` em ambos os formatos e alvos inexistentes.
- [x] 4.3 Em `app/src/cli.rs` e `app/src/main.rs`, adicionar `--source auto|claude|antigravity`, atualizar `USAGE`, `help_text()` e o encadeamento até `discovery` / `Observer` / `headless`. Verificar com testes de parsing de argumentos em `cli.rs` e testes de binário (`cli_binary.rs`, `discovery_binary.rs`, `headless_binary.rs`).

## 5. Sub-agentes do Antigravity e `Observer`

- [x] 5.1 Criar descoberta de sub-agentes do Antigravity (`app/src/nodes_antigravity.rs` ou submódulo em `nodes.rs`) dirigida pelas linhas lidas dos transcripts:
  - correlacionar `invoke_subagent` (`TypeName`, `Role`, `Model`, `tool_use_id`) com a resposta `GENERIC` (`"Created the following subagent:"` -> `conversationId`), resolvendo `<root>/brain/<child-id>/.system_generated/logs/transcript.jsonl` (com validação de `child-id` sem separadores de caminho);
  - detectar `manage_subagents` (`kill` / `kill_all`) para marcar `stopped_by_user = Some(true)`;
  - rastrear turno aberto/fechado e último `model` real no transcript de cada sub-agente (incluindo retomada após novo `SYSTEM_MESSAGE` / `USER_INPUT` / `PLANNER_RESPONSE`), produzindo `AgentNode` / `AgentMeta` derivados a cada rodada;
  - suportar recursão arbitrária (sub-agente que dispara sub-agente).
  Verificar com testes de unidade e integração sobre `agy_basic` e `agy_nested`: profundidade 2+, transição rodando -> concluído -> retomado -> rodando, interrompido por `kill`, e obsolescência (`Unknown`).
- [x] 5.2 Integrar a estratégia por fonte no `Observer` (`Observer::start_with_source` mantendo `Observer::start` para compatibilidade) e verificar o teste de **não-interferência** (`tests/non_interference.rs`) sobre `agy_with_sqlite_stub`: árvore, tamanhos e `mtime` 100% inalterados após observação completa (nenhum `-wal`/`-shm` criado).

## 6. Famílias Gemini, temas, abreviação e barra de título (TUI)

- [x] 6.1 Em `app/src/tui/theme.rs` e `app/src/tui/config.rs`, adicionar `Family::{GeminiPro, GeminiFlash, Gemini}` com cores ANSI nomeadas padrão (`Magenta`, `Yellow`, `Blue`) e chaves de tema `gemini_pro`, `gemini_flash`, `gemini`. Verificar compatibilidade com temas parciais existentes e novos testes em `tui_theme.rs`.
- [x] 6.2 Em `app/src/tui/layout.rs` e `app/src/tui/graph.rs`:
  - estender `abbreviate_model` para `gemini-<ver>-<variante>[-tiered][-(low|medium|high)]` -> `gem-<ver>-<variante>`, devolvendo nomes não reconhecidos inteiros;
  - estender `legend_line` para incluir `gemini-pro`, `gemini-flash`, `gemini` apenas quando presentes;
  - atualizar `title_line` para mostrar `Antigravity` (ou `Antigravity <v>`) quando `platform == Some(SessionPlatform::Antigravity)` e preservar `Claude Code <v>` para Claude Code.
  Verificar com testes de quadro renderizado em `tui_frames.rs`, `tui_graph.rs` e `tui_layout.rs`.

## 7. Documentação, verificação em sessão real e fechamento

- [x] 7.1 Atualizar `README.md` (menção a Claude Code + Antigravity CLI, `--source`, chaves de tema Gemini, link para `docs/PLATAFORMA_ANTIGRAVITY.md`) e `docs/PLATAFORMA.md` (link cruzado).
- [x] 7.2 Verificação real (headless e pty `--release` com `--stats`) apontando para uma sessão real do `agy` em `~/.gemini/antigravity-cli`, registrando a medição de CPU antes/depois (headless: 0,12% de 1 núcleo, 0,047 ms/rodada, 0 linhas não reconhecidas; PTY `--stats`: 0,06% de 1 núcleo, `Antigravity`, `gemini-pro` e `gem-4-neon` renderizados).
- [x] 7.3 Verificação final: `cargo test --workspace`, `./scripts/lint.sh`, `cargo fmt --all --check` e `openspec validate add-antigravity-support --strict`.
