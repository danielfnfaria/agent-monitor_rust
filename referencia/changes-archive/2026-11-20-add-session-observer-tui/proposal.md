## Why

Uma sessão do Claude Code que delega trabalho a sub-agentes vira uma caixa preta: o terminal mostra uma coluna de texto, e quem está acompanhando não consegue ver, de relance, quantos agentes estão vivos, qual modelo cada um usa, quem já terminou e o que acabou de acontecer. Os dados existem — o Claude Code grava o transcript da sessão e um transcript por sub-agente em `~/.claude/projects/` —, mas ninguém os lê.

O `opencow` é uma TUI que lê esses arquivos ao vivo e desenha a sessão como um painel: o nó da sessão principal, as faixas de sub-agentes com estado, um log de eventos e uma barra de status. Só observa; não executa nada, não escreve nada, não substitui o `claude`.

## What Changes

- Novo projeto Python (`opencow`), TUI em [Textual], executável como `opencow` num terminal ao lado do `claude`.
- **Descoberta de sessão**: sem argumentos, resolve o diretório de projeto a partir do `cwd` (regra do Claude Code: caracteres não alfanuméricos → `-`) e escolhe a sessão mais recente; `--session <id>`, `--project <path>` e `--file <path.jsonl>` fixam o alvo.
- **Leitura ao vivo**: tail incremental do transcript da sessão e de `…/<session-id>/subagents/agent-*.jsonl`, com os respectivos `agent-*.meta.json`; linhas parciais e tipos desconhecidos são tolerados.
- **Camada anticorrupção**: o JSONL do Claude Code é formato interno e sem contrato de estabilidade. Um único módulo traduz linhas cruas num vocabulário próprio de eventos; o resto do app nunca vê o JSON bruto.
- **A view**, espelhando o mockup aprovado: barra de título, legenda de cores por modelo, nó da sessão principal (modelo, nível de esforço, advisor), faixa de sub-agentes (um cartão por agente, com tipo, modelo, medidor de atividade e estado), painel de log de eventos com carimbo de hora, e rodapé com a linha de comando da sessão mais a barra de status.
- **Cores por papel**, derivadas do modelo de cada nó: opus → roxo, sonnet → laranja, haiku → azul.
- **Somente leitura, por contrato**: abre arquivos em modo leitura, nunca grava em `~/.claude`, não faz rede, não envia prompt.

### Fora de escopo (explícito)

- Digitar prompt e enviar para a sessão observada. A escolha foi "observador read-only": o rodapé mostra a linha de comando da sessão como texto, não como entrada.
- Anexar-se a uma sessão interativa por API — não existe. A fonte é o transcript em disco. (`claude agents --json` só enxerga sessões em background; fica para uma change futura.)
- Os painéis "fork layer" e as barras de progresso percentuais do mockup. O Claude Code não emite progresso de sub-agente nem nada equivalente a "forks"; inventar esse número seria mentir na tela. No lugar entra um **medidor de atividade** (chamadas de ferramenta e tempo decorrido), rotulado como atividade.
- Histórico, busca, replay, métricas agregadas entre sessões, exportação.

## Capabilities

### New Capabilities

- `session-source`: descoberta da sessão alvo, leitura incremental dos transcripts (principal e de sub-agentes), tradução das linhas cruas em eventos estáveis e manutenção do estado derivado da sessão.
- `observer-tui`: a aplicação de terminal — layout, painéis, cores, log, barra de status, atalhos, comportamento em terminal pequeno e tratamento de erro visível ao usuário.

### Modified Capabilities

Nenhuma — projeto novo, sem specs existentes.

## Impact

- **Repositório**: hoje só tem `openspec/`. Passa a ter um pacote Python (`src/opencow/`), `pyproject.toml` gerido por `uv`, testes com fixtures de transcript e um `README.md`.
- **Dependências**: `textual` (TUI) e `rich` (vem junto). Nada mais em runtime; o parsing usa só a stdlib.
- **Acoplamento externo**: o formato do JSONL do Claude Code é interno e muda entre versões (verificado na v2.1.329). O risco fica confinado ao módulo de tradução e é coberto por fixtures; quando o formato muda, a TUI degrada para "evento desconhecido" em vez de quebrar.
- **Privacidade**: o conteúdo de prompts e resultados de ferramenta aparece na tela. O log mostra resumos truncados por padrão, nunca o corpo completo de um resultado.
