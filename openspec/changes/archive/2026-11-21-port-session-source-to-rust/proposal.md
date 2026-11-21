## Why

Este diretório tem o contrato (3 capabilities, 21 requisitos, 71 cenários), as fixtures e
as 19 armadilhas já descobertas — e nenhuma linha de código. O port existe por dois
motivos, e o segundo é o mais forte:

1. **Binário único, sem runtime.** Um observador de sessão instalado com um arquivo.
2. **Seis dos 19 achados deixam de ser testes de regressão e passam a ser escolha de
   representação.** Estado de agente derivado em vez de acumulado torna os achados 1, 2 e
   3 inexprimíveis; `DateTime<Utc>` torna o 4 um erro de compilação; o laço próprio da TUI
   dispensa o temporizador do 14; contador de revisão mata o 8. Não é "o mesmo painel mais
   rápido": é o mesmo comportamento com uma classe de bug removida do espaço de estados.

O desempenho entra como **resultado medido**, não como premissa: o número do Python
(~11% de um núcleo, dos quais 0,87% é leitura) é o ponto de comparação, e esta change
estabelece a medição do lado Rust com o mesmo método.

Esta é a primeira de duas ou três changes. Ela cobre `session-source` inteira, **sem
terminal** — a capability onde moram 12 dos 19 achados e que as 10 fixtures já cobrem.
A TUI, a árvore e o tema vêm depois.

## What Changes

- **Workspace Cargo com dois crates**, e a direção da dependência como fato do
  `Cargo.toml`: `core/` (deps: `std`, `chrono`) não consegue nomear `ratatui`, `serde_json`
  nem tocar o filesystem; `app/` depende de `core` e concentra os adapters.
- **Camada anticorrupção**: linha de transcript → evento de um vocabulário próprio de oito
  eventos. Nenhum consumidor a jusante vê linha bruta. É o que o `PLATAFORMA.md` exige por
  o formato ser interno e mudar entre versões.
- **Estado de agente derivado, não acumulado**: `f(snapshot do meta, mtime do transcript,
  mtime do meta, agora, intervalo de obsolescência) → estado`. Função pura, sem memória,
  recalculada a cada rodada.
- **Identidade do nó vinda do disco**: a chave é o `<id>` do nome `agent-<id>.jsonl`
  (667/667 nas medições), nunca o `toolUseId` (666/667). O evento `Agent` apenas enriquece
  o nó com o parentesco; não cria nó.
- **Fronteira entre derivar e acumular**: derivar do que é reescrito (`meta.json`),
  acumular só sobre o que é append-only (`.jsonl`). Tokens, log, contador de linhas não
  reconhecidas e turno aberto/fechado são fold; estado de agente, parentesco e contagens
  são derivados.
- **Leitura incremental por sondagem a 200 ms**, com retenção de linha incompleta e
  reinício da leitura quando o arquivo encolhe ou é substituído. A medição do original
  mostra que a leitura custa menos de 1% de um núcleo; `notify` não se paga.
- **Medição de CPU headless**, com o mesmo método do Python (CPU do processo sobre tempo de
  parede, percentual de um núcleo), sobre uma fixture com muitos agentes.
- **Commit de linha de base** antes de qualquer teste de regressão (achado 19): hoje não há
  repositório git, e sem ele nenhum teste consegue provar que falhava antes.
- **Não entra nesta change**: TUI, árvore de agentes, tema, taxa de quadros e o indicador
  de CPU na tela. Taxa de quadros e indicador de CPU não existem em nenhuma spec hoje e
  serão delta de `observer-tui` na change da TUI.

## Capabilities

### New Capabilities

Nenhuma. As três capabilities já existem e são o critério de aceite desta change.

### Modified Capabilities

- `session-source`: o **sinal de vida** de um sub-agente passa a ser o mais recente entre o
  mtime do transcript e o mtime do `meta.json`, e não apenas o do transcript.

  Hoje a spec se contradiz no caso do agente retomado: o requisito "Sub-agentes como nós
  observáveis" manda um agente sem registro de conclusão com transcript frio há mais que o
  intervalo de obsolescência passar a **desconhecido**, enquanto "Estado derivado da sessão"
  manda um agente cujo meta deixou de registrar conclusão voltar a **em execução**. Um
  agente retomado satisfaz os dois: o Claude Code reescreve o `meta.json` sem a chave de
  conclusão e o agente ainda não escreveu no transcript. O `PLATAFORMA.md` (armadilha nº 2)
  já registra que a reescrita do meta é, ela mesma, sinal de vida; a spec não diz isso.

  O delta torna o sinal de vida explícito e resolve o conflito sem mudar nenhum dos quatro
  estados nem o padrão de cinco minutos.

## Impact

- **Novo**: `Cargo.toml` de workspace, `core/`, `app/`, e o repositório git do projeto.
- **Dependências**: `chrono` no núcleo; `serde`/`serde_json`, `toml` e `libc` nos adapters.
  Nenhum crate de medição de CPU: a `std` não expõe o equivalente de `getrusage`, então a
  medição usa `libc::getrusage` no `app/` — a ligação com a chamada de sistema, não uma
  biblioteca de métricas. O núcleo fica sem dependência nenhuma além de `std` e `chrono`.
  `ratatui`/`crossterm` só entram na change da TUI.
- **Specs**: um delta em `session-source`, sem efeito sobre `observer-tui` nem
  `theme-config`.
- **Fixtures**: as 10 existentes bastam para os cenários desta change; o caso do agente
  retomado (meta com conclusão, depois meta sem ela) é uma mutação de fixture em tempo de
  teste, não uma fixture nova.
- **Sem migração**: projeto sem usuários e sem dados persistidos. O painel em Python
  continua existindo e serve de referência para a comparação de CPU.
