## Context

Motivação: ver `proposal.md`. Requisitos: `specs/theme-config/spec.md`, `specs/observer-tui/spec.md` e `specs/session-source/spec.md`. O que já existe está descrito em `openspec/specs/` e implementado em `src/opencow/`.

Fatos apurados antes de desenhar, todos verificados nesta máquina:

- **Textual 8.2.8** traz os temas `ansi-dark` e `ansi-light`, `App.ansi_color` e `Color.parse("ansi_red")` devolvendo cor com slot ANSI (`Color(128, 0, 0, ansi=1)`). Ou seja: herdar a paleta do terminal é recurso nativo, não precisa de truque.
- `textual.theme.Theme` é um dataclass com `name, primary, secondary, warning, error, success, accent, foreground, background, surface, panel, boost, dark, variables, ansi` — mapeia direto num TOML, e `App.register_theme()` aceita um em tempo de execução.
- `tomllib` é da biblioteca padrão desde o 3.11; o projeto exige 3.12.
- **667 `meta.json` de sub-agente** gravados nesta máquina: `spawnDepth` 1 em 414, 2 em 245 e 3 em 8. `parentAgentId` aparece em **253** — exatamente os de profundidade ≥ 2. `toolUseId` aparece em 666 dos 667. `stoppedByUser` em 16. `finished` **falta em 24**.
- Todos os transcripts de sub-agente ficam **lado a lado** em `<sessão>/subagents/`, sem aninhamento de diretórios, qualquer que seja a profundidade. A hierarquia está nos campos, não no sistema de arquivos.

## Goals / Non-Goals

**Goals:**

- Tema como dado resolvido em um ponto só, nunca constante espalhada pelos widgets.
- Hierarquia de agentes derivada de campo explícito (`parentAgentId`) com um caminho de reserva verificável (`toolUseId` ↔ chamada `Agent`), nunca de heurística por horário ou por ordem no diretório.
- Profundidade arbitrária, sem limite codificado.
- Configuração que erra não tira o painel do ar.

**Non-Goals:**

- Trocar de tema por atalho em tempo de execução, ou recarregar a configuração sem reiniciar. A configuração é lida uma vez, na abertura.
- Expor a paleta inteira do Textual ao usuário. O TOML cobre os papéis que o painel usa e as cores de base; o resto é do tema do terminal.
- Histórico ou linha do tempo dos agentes já encerrados. Eles saem da árvore e ficam no log, como hoje.

## Decisions

### D1 — O padrão é o terminal: cores ANSI, não hexadecimal

O tema padrão passa a ser `ansi-dark`/`ansi-light` do Textual, com `App.ansi_color = True`, e os papéis viram nomes ANSI: opus → `ansi_magenta`, sonnet → `ansi_yellow`, haiku → `ansi_blue`, desconhecido → `ansi_bright_black`.

*Por quê*: é o pedido — "o tema deve ser o mesmo deste terminal" — e é o único jeito de acertar fundo claro, fundo escuro e paletas personalizadas sem adivinhar. Slot ANSI significa que quem escolhe a cor final é o emulador do usuário.

*Alternativa*: consultar o fundo do terminal por OSC 11 e escolher uma paleta hexadecimal. Exige acesso cru ao TTY, nem todo emulador responde, e continuaria impondo nossas cores por cima das dele.

*Custo assumido*: o laranja do mockup não existe na paleta de 16 cores; sonnet vira amarelo. Quem quiser o laranja declara um tema.

### D2 — `theme.py` deixa de ser tabela e vira resolução

```python
@dataclass(frozen=True)
class ResolvedTheme:
    name: str
    roles: dict[str, str]          # "opus" | "sonnet" | "haiku" | "desconhecido" | "erro" | ...
    base: dict[str, str]           # background/foreground/surface, quando declarados
    def color_of(self, model: str | None) -> str
    def family_label(self, model: str | None) -> str

@dataclass(frozen=True)
class ThemeLoad:
    theme: ResolvedTheme
    warnings: list[str]            # vazio no caminho feliz
```

A função `family_of` continua como está — a família é derivada do id do modelo e não tem nada a ver com cor. O que sai são as constantes hexadecimais.

*Por quê*: os widgets passam a pedir a cor a um objeto, e o teste de tema vira um teste de função pura, sem subir a interface.

### D3 — Configuração: um TOML, lido uma vez, que nunca levanta

Arquivo em `${XDG_CONFIG_HOME:-~/.config}/opencow/config.toml`:

```toml
theme = "meu-tema"          # opcional; sem isto, o tema é o do terminal

[themes.meu-tema]
opus = "magenta"            # nome ANSI, nome de cor ou #hexadecimal
sonnet = "#e8a87c"
haiku = "ansi_blue"
erro = "red"
em_execucao = "blue"
concluido = "green"
background = "#0e1117"      # opcional
foreground = "#c9d1d9"      # opcional
```

`carregar_config(env, home) -> ThemeLoad` nunca levanta: TOML inválido, tema ativo inexistente, cor irreconhecível ou arquivo sem permissão viram entradas em `warnings`, e o que não foi entendido cai para o terminal. Cada cor é validada isoladamente com `Color.parse`, então um valor errado derruba só aquele papel.

*Por quê*: a spec exige que a configuração jamais interrompa a observação. Erro coletado como aviso, e não como exceção, torna isso estrutural em vez de depender de um `try` bem colocado lá na frente.

*Alternativa*: validar com um esquema e recusar o arquivo inteiro ao primeiro erro. Mais simples de escrever, e pior: uma vírgula errada num papel apagaria o tema todo.

### D4 — O parentesco vem do campo, com reserva verificável

Ordem de resolução do pai de um agente:

1. `parentAgentId` do `meta.json`, quando presente (253 dos 667 casos aqui — todos os de profundidade ≥ 2).
2. Senão, o dono do transcript onde aparece a chamada `Agent` cujo `tool_use_id` é igual ao `toolUseId` do agente. Como o `watcher` já alimenta o parser com o transcript de cada sub-agente, basta registrar de qual fluxo veio cada `SubagentStarted`.
3. Senão, a sessão principal, com o parentesco marcado como presumido — nunca como conhecido.

*Por quê*: o campo explícito é a fonte certa; a correlação por `toolUseId` é verificável nos dados (666 dos 667 têm o campo) e é exatamente a mesma regra que já liga `meta.json` ao nó existente. Ordem de diretório e horário de criação não entram: dois agentes disparados no mesmo segundo por pais diferentes quebrariam a árvore em silêncio.

### D5 — Estado do agente com quatro valores, e o que a ausência de `finished` significa

`AgentStatus`: `EM_EXECUCAO`, `CONCLUIDO` (`finished: true`), `INTERROMPIDO` (`stoppedByUser`), `DESCONHECIDO`. Só `EM_EXECUCAO` conta como ativo.

**Correção feita durante a implementação.** A primeira versão deste design dizia que `finished` ausente significava estado indeterminado. Está errado, e a observação de uma sessão real provou: o `meta.json` só ganha a chave `finished` **quando o agente termina**. Medido ao vivo, com dois agentes demonstravelmente rodando:

| agente | `finished` | profundidade | última escrita no transcript |
| --- | --- | --- | --- |
| executor encerrado | `true` | 1 | 769 s atrás |
| revisor rodando | ausente | 2 | 3 s atrás |
| revisor rodando | ausente | 2 | 5 s atrás |

Com a regra antiga, o painel mostrou `ativos 0 · desconhecidos 2` enquanto os dois rodavam — o oposto do propósito da change. Os 24 `meta.json` sem `finished` que eu havia contado não eram agentes indeterminados: eram agentes **em execução no instante da medição**.

Regra correta: ausência de `finished` é **em execução**; o estado só vira `DESCONHECIDO` quando, além disso, o transcript do agente está parado há mais que o **intervalo de obsolescência** (padrão de 5 minutos, configurável). A escrita no transcript é o sinal de vida disponível, e 5 minutos cobre um agente pensando ou preso numa ferramenta longa sem deixar um agente morto fantasmando para sempre.

### D6 — A árvore é um canvas de texto, não uma árvore de widgets

Um widget `AgentTree` substitui `SubagentLane`/`SubagentCard` e desenha tudo como texto: calcula a árvore (raiz = sessão principal), atribui uma coluna por profundidade, empilha os nós de cada coluna, e liga pai e filho com caracteres de caixa.

```
sessão principal ──┬── executor (haiku) ──┬── search  (haiku)
                   │                      └── grep    (haiku)
                   └── revisor (opus)
```

*Por quê*: profundidade arbitrária com conectores que dependem da posição dos vizinhos é um problema de layout, não de composição. Com widgets aninhados seria preciso medir e reposicionar a cada atualização; com um canvas, o desenho é uma função pura de (árvore, largura, altura) — testável sem terminal, que é como o resto do projeto já é testado.

*Custo*: perde-se o CSS por cartão; cor e estilo passam a ser aplicados por marcação no texto.

**Transbordo**: cabendo menos do que a árvore inteira, mostram-se as colunas mais próximas da raiz e um indicador `+N ativos não exibidos` — o que está perto da raiz explica melhor a sessão do que folhas soltas.

### D7 — Nó de passagem para ancestral encerrado

Ancestral que já terminou mas tem descendente vivo é desenhado esmaecido, com o rótulo do estado real. Em `SessionState`, a árvore é montada a partir dos agentes ativos, subindo pelos pais até a raiz e marcando cada ancestral como passagem.

*Por quê*: sem isso, um agente de profundidade 3 cujo pai acabou apareceria pendurado em nada, ou sumiria junto com o pai. A spec exige que nenhum galho fique solto.

### D8 — Fixtures novas, com a mesma anonimização

É preciso uma fixture de profundidade 3 e casos de `stoppedByUser` e de `finished` ausente. A matéria-prima existe nesta máquina, mas em sessões de **outro workspace de trabalho**: a anonimização tem de remover nome de empresa, caminhos e descrições de tarefa, e o teste de limpeza precisa procurar também por esses termos, não só pelo nome do usuário.

## Risks / Trade-offs

- **Paletas ANSI ruins**: num terminal onde azul e magenta quase se confundem, a cor deixa de distinguir modelos → o texto sempre carrega a mesma informação (requisito já existente), e quem quiser precisão declara um tema.
- **`ansi_color` do Textual pode não cobrir todo o CSS existente** (bordas, painéis) → a migração de `app.tcss` sai junto, e o critério de aceite inclui ver o painel em terminal claro e escuro.
- **Agentes em estado desconhecido acumulando** → eles não entram na árvore; aparecem só na contagem do rodapé, com o rótulo do estado.
- **Profundidade grande em terminal estreito**: com quatro ou mais níveis, cada coluna fica curta demais → o transbordo corta pelas colunas mais distantes da raiz, e o breakpoint de terminal pequeno que já existe continua valendo.
- **Campos internos sem contrato** (`parentAgentId`, `stoppedByUser`): podem sumir numa versão nova do Claude Code → cada um tem caminho de reserva definido em D4 e D5; a ausência degrada para "presumido" ou "desconhecido", nunca para erro.
- **A captura do README fica desatualizada** na hora em que a árvore substituir a faixa → regenerar a partir da fixture, como foi feito.

## Migration Plan

Projeto sem usuários externos e sem dados persistidos: não há migração de dados. A troca de `theme.py` é interna e a compilação quebra em quem usa as constantes antigas — o que é desejável, porque mostra todos os pontos a atualizar. Sem configuração nenhuma, o painel continua funcionando, agora com as cores do terminal.

## Open Questions

- Nomes das chaves do TOML em português (`em_execucao`, `concluido`) ou em inglês. Escolhi português por coerência com o resto do projeto; trocar depois é uma linha no leitor.
- Largura do nó na árvore (24 colunas como ponto de partida) e quantos níveis cabem antes do transbordo — ajustável com uso real, sem efeito sobre spec ou tarefas.
