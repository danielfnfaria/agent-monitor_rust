## Context

Motivação e escopo: ver `proposal.md`. Contrato: `openspec/specs/session-source/spec.md` (mais o delta do sinal de vida). Formato em disco e armadilhas: `docs/PLATAFORMA.md`. Defeitos herdados: `docs/ACHADOS.md`. Números de CPU: `docs/DESEMPENHO.md`.

Fatos que moldam o desenho:

- O formato dos transcripts é **interno e sem contrato**; muda entre versões do Claude Code. Quando mudar, o painel deve mostrar *menos*, nunca quebrar.
- Dois tipos de arquivo se comportam de modo oposto: o `.jsonl` é **append-only**; o `meta.json` de sub-agente é **reescrito** (a chave `finished` só aparece na conclusão e some quando o agente é retomado).
- O `<id>` no nome `agent-<id>.jsonl` existe em 667/667 agentes medidos; o `toolUseId` do meta, em 666/667.
- As fixtures em `tests/fixtures/<caso>/projects/-Users-dev-proj-demo/...` espelham a árvore de `~/.claude/`.
- Não há repositório git e não há código. Esta change cobre só `session-source`, sem terminal.

Medição de referência (Python, 36 sub-agentes, log de 1.000 entradas, `process_time()` sobre `perf_counter()`, percentual de um núcleo): aplicação inteira ~11%; leitura a 200 ms **0,87%** (1,77 ms por rodada); leitura a 500 ms 0,34%; carga inicial 0,13 s de CPU, uma vez; renderização ~10%. Alvo: abaixo de 3%. Ressalva do próprio `DESEMPENHO.md`: o ~11% foi medido antes de uma otimização em andamento no Python e precisa ser reconferido antes de ser usado como justificativa (ver Open Questions).

## Goals / Non-Goals

**Goals:**

- Fazer a direção da dependência ser um fato verificável do `Cargo.toml`, não uma convenção de pasta.
- Tornar inexprimíveis, pela representação, os achados que o Python resolveu com teste.
- Provar a arquitetura por um critério verificável: **os 71 cenários das specs rodam sem terminal e sem `~/.claude`**.
- Estabelecer a medição de CPU do lado Rust com o mesmo método do Python, para que o número "depois" seja comparável.

**Non-Goals:**

- TUI, árvore de agentes desenhada, tema, taxa de quadros e indicador de CPU na tela. Nada disso entra aqui; as decisões D9 e D11 só registram o que já está fechado para a change seguinte.
- Observação por eventos do sistema de arquivos (`notify`); ver D7.
- Mais de dois crates, traits para abstrair o filesystem ou o relógio; ver D2.
- Qualquer escrita sob `~/.claude`.

## Decisions

### D1 — Dois crates, e a dependência como fato do `Cargo.toml`

Workspace com `domain/` e `app/`. `domain/` depende só de `std` e `chrono`. `app/` depende de `domain` mais os adapters (`serde`/`serde_json`, `toml`, `libc`). O núcleo **não consegue** nomear `ratatui`, `serde_json` nem `toml`, porque essas dependências não estão no `Cargo.toml` dele: violar a regra é erro de compilação, não de revisão.

**O que o `Cargo.toml` não barra**, e é preciso dizer em voz alta: `std::fs` e `SystemTime::now()` vivem na `std` e estão ao alcance de qualquer crate. Para esses a guarda é um `clippy.toml` no `domain/`, com `disallowed-types` (`std::fs::File`) e `disallowed-methods` (`std::fs::read_to_string`, `std::fs::metadata`, `std::time::SystemTime::now`, `std::time::Instant::now`) — mecânico e verificável em CI, ao contrário de `grep`. **Verificado na fase A**: o `clippy.toml` por crate É respeitado dentro do workspace — com `std::fs::metadata` e `SystemTime::now` plantados no `domain`, `cargo clippy -p domain -- -D warnings` reprovou os dois com `use of a disallowed method`. A guarda é mecânica de fato, e o `grep` da tarefa 12.2 fica como rede redundante, não como guarda principal.

*Alternativa*: sete crates (um por camada). Rejeitada: é o cheiro oposto, cerimônia sem segunda razão para existir. Dois é o limite.

*Critério de que ficou bom*: os **29 cenários de `session-source`** rodam sem terminal e sem `~/.claude` (os 71 do projeto inteiro só se verificam quando a TUI e o tema existirem). Se algum cenário exigir um deles, a fronteira está no lugar errado.

### D2 — Zero `dyn`: não há segunda implementação real

O adapter de filesystem recebe um **root path**; a fixture é um `~/.claude` de verdade, então nenhum trait é necessário para testar. `agora` e o intervalo de obsolescência entram como **valores injetados** nas funções, não como `trait Clock`. Trait só quando surgir uma segunda implementação de verdade; hoje não há.

*Alternativa*: `trait Clock` e `trait Fs` com duplos de teste. Rejeitada: o duplo seria a única segunda implementação, e a fixture em disco já testa o caminho real, inclusive o que um duplo esconderia (mtime, truncamento, linha pela metade).

### D3 — Identidade do nó vem do disco

A chave do nó é o `<id>` do nome `agent-<id>.jsonl`: total e única (667/667). O `toolUseId` (666/667) **não pode** ser chave. O evento `Agent` do transcript apenas **enriquece** o nó existente com o parentesco; nunca cria nó. Logo, o nó-fantasma sem id de agente e sem caminho de saída (achado 3) não tem como ser construído: não há código que crie nó fora da descoberta em disco.

*Alternativa*: chavear por `toolUseId` e criar nó no evento `Agent` (o que o Python fazia). Rejeitada: é a origem do achado 3, e falha no 1 agente em 667 sem o campo.

### D4 — Estado de agente derivado, não acumulado (decisão central)

O nó guarda **apenas observações cruas**: id, snapshot do meta (campos `Option`), mtime do meta, mtime do transcript. O estado é função pura, sem memória:

```
estado = f(observação, agora, intervalo)
  stoppedByUser          ⇒ interrompido
  finished: true         ⇒ concluído
  senão, vida = max(mtime do transcript, mtime do meta)
    agora − vida < intervalo ⇒ em execução
    senão                    ⇒ desconhecido
```

Recalculada a cada rodada. Consequências:

- **Achado 1** (`finished` ausente lido como indeterminado) ganha dono único: a regra está nessa função e em nenhum outro lugar.
- **Achado 2** (agente retomado preso em concluído) fica **inexprimível**. A função não tem memória: meta reescrito sem conclusão produz "em execução" de novo. Não existe transição que alguém possa proibir por engano, e `finished_at` é **derivado** do meta, não um campo a limpar.
- **Achado 3** fica inexprimível pela chave (D3).
- O `max` com o mtime do meta é o delta de `session-source` da proposta: resolve a contradição entre "agente frio vira desconhecido" e "agente retomado volta a em execução". O retomado reescreveu o meta agora, ainda não escreveu no transcript, e sem o `max` cairia em desconhecido.

*Alternativa*: máquina de estados acumulada com transições (o Python). Rejeitada: cada transição proibida é um bug esperando para ser escrito, e os achados 1 e 2 nasceram exatamente aí.

*Desempenho*: recalcular é uma comparação por agente por rodada; o orçamento vem da medição (D8), não de suposição.

### D5 — A fronteira entre derivar e acumular

Regra: **derive do que é reescrito; acumule só sobre o que é append-only.** O `meta.json` é reescrito, e acumular sobre ele foi o erro dos achados 1, 2 e 3. O `.jsonl` é append-only e cada linha é vista uma vez, então fold ali é seguro.

**Mas append-only não basta: o fold também exige que os eventos sejam distintos.** Medido em 28.695 linhas reais de 25 sessões desta máquina: de 5.011 linhas `assistant`, **1.745 `message.id` aparecem em mais de uma linha repetindo o mesmo `usage`** — 942 em duas linhas, 654 em três, 136 em quatro, e até seis. Em 100% dos casos o `usage` repetido é idêntico, ou seja, é **repetição do mesmo consumo, não consumo novo**. Somar por linha infla o total de tokens em cerca de 2,5×, e um total inflado na tela é exatamente o número que o projeto proíbe. Portanto o fold de tokens é por **`message.id` distinto**, não por linha.

| Derivado (recalculado) | Acumulado (fold sobre eventos) |
| --- | --- |
| estado de cada agente | totais de tokens |
| parentesco / árvore | entradas de log |
| contagens por estado | contador de linhas não reconhecidas |
| | turno aberto/fechado; volume de atividade do agente |

Caso híbrido, e é o que a spec pede: `sessão ocupada = turno_aberto (acumulado dos eventos) && (agora − mtime do transcript < intervalo) (derivado)`. O prompt do usuário abre o turno (achado 6); silêncio dentro do intervalo não fecha nada (achado 5); só o fim de turno fecha, e o intervalo é a salvaguarda para a sessão morta.

A leitura incremental (retenção da linha incompleta; reinício do offset quando o arquivo encolhe ou é substituído, reconstruindo o fold do zero) é parte do adapter em `app/`; o `domain` só vê linhas completas.

### D6 — Três intervalos distintos, que não se confundem

| Intervalo | O que controla | Valor | Natureza |
| --- | --- | --- | --- |
| Sondagem | com que frequência se olha o disco | 200 ms | custo de leitura; a spec exige atraso ≤ 1 s, folga de 5× |
| Taxa de quadros | com que frequência se desenha | **fora desta change** | dial de CPU (~10 dos ~11% no Python) |
| Obsolescência | quando "sem sinal" vira desconhecido / sessão ociosa | 5 min, configurável | **semântica**: muda o que o painel afirma |

Taxa de quadros: **decidida e diferida**. Vira delta de `observer-tui` na change da TUI. Nota para lá: desenhar não precisa acompanhar sondar; `draw` quando `mudou || tique de animação`, e como a spec exige movimento só enquanto a sessão está ocupada, o painel ocioso desenha quase nada. Já fechado para lá: taxa **fixa e configurável**.

### D7 — Sondagem a 200 ms, sem `notify`

Medição do original: leitura a **0,87%** de um núcleo com 36 agentes a 200 ms, em Python. Alvo do Rust: leitura bem abaixo disso (ver D8). `notify` coalesce eventos no macOS, tem latência própria e exigiria fallback por sondagem de todo jeito para detectar truncamento e substituição do arquivo. Não se paga.

*Alternativa*: sondar a 500 ms (0,34% no Python). Rejeitada: economiza ~0,5 ponto e piora a latência à toa; 200 ms deixa folga de 5× sobre o 1 s da spec.

### D8 — Medição de CPU: antes e depois de cada decisão de desempenho

Regra do projeto: toda decisão de desempenho cita o número do Python e o alvo, e diz como será medida do lado Rust.

| Decisão | Antes (Python, medido) | Alvo | Como medir no Rust |
| --- | --- | --- | --- |
| Sondagem 200 ms sem `notify` (D7) | 0,87% de um núcleo, 1,77 ms/rodada, 36 agentes | leitura ≪ 3% do total; esperado bem abaixo de 0,87% | modo headless que sonda uma fixture com 36 agentes por janela de 10 s; CPU do processo ÷ tempo de parede, em % de um núcleo |
| Estado derivado recalculado por rodada (D4) | sem equivalente (Python acumulava) | custo por rodada dentro do mesmo orçamento | mesma execução, comparando a rodada com e sem recálculo; registrar ms/rodada |
| Carga inicial do histórico (D5) | 0,13 s de CPU, uma vez | não maior que isso | tempo de CPU da primeira rodada sobre a fixture grande |
| Aplicação inteira | ~11% (reconferir) | < 3% | só na change da TUI |

Método: o mesmo do Python (CPU do processo sobre tempo de parede, janela de 10 s, 36 sub-agentes, sondagem 200 ms), para os números serem comparáveis. A `std` não expõe o equivalente de `getrusage`, então a CPU do processo vem de `libc::getrusage` (`ru_utime` + `ru_stime`) **no `app/`** — `libc` é a ligação com a chamada de sistema que o próprio `DESEMPENHO.md` nomeia, não um crate de medição de CPU, e o `domain/` continua sem dependência. Medir por fora (`/usr/bin/time -l`) serviria para esta change, mas não para o indicador de CPU na própria barra de título que a change da TUI vai precisar: decidir agora evita decidir duas vezes. O "antes" do Python é **reconferido** antes de virar justificativa. Esta change entrega a leitura; o total fica para a TUI.

### D9 — Camada anticorrupção e vocabulário de oito eventos

Linha de transcript → evento próprio: início de sessão, prompt do usuário, turno do assistente, início de uso de ferramenta, resultado de ferramenta, início de sub-agente, fim de sub-agente, fim de turno. Nenhum consumidor a jusante vê linha bruta, porque o formato é interno e muda entre versões. A tradução vive só em `app/` (é onde está `serde_json`); o `domain` recebe eventos já tipados. Tipos não reconhecidos vão para um **contador**, não para um erro (numa sessão longa real passam de 2.000, e isso é o caso normal). Prompts e resultados de ferramenta viram resumo de uma linha com o tamanho omitido indicado (achado 9); linhas `isMeta: true` não são prompt.

*Alternativa*: expor `serde_json::Value` ao núcleo. Rejeitada: o formato interno vazaria por todo o sistema.

### D10 — Clean code na forma que Rust oferece: estado ilegal inexprimível

| Invariante | Como o tipo a impõe |
| --- | --- |
| campo ausente nunca com padrão disfarçado de real | `Option<T>` em todo campo opcional; `#[serde(default)]` num campo semântico é exatamente o bug que a invariante proíbe |
| nenhum número de progresso | o tipo do nó **não tem** campo de progresso; nenhuma UI consegue inventar um |
| estado do agente | `enum` de 4 valores, não `Option<bool>` circulando |
| achado 3 confundiu dois tipos de id | newtypes `AgentId`, `ToolUseId`, `SessionId`; trocar um pelo outro é erro de compilação |
| achado 4 (timestamp sem fuso) | `DateTime<Utc>` no núcleo: timestamp sem fuso não compara sem conversão explícita, então vira erro de compilação, não exceção em produção |
| linha desconhecida / JSON malformado / linha truncada | **não são erros**: entradas esperadas, com contador. Modelá-las como `Err` polui o caminho inteiro |
| falha de verdade | `Result` só na fronteira: sessão não existe, sem permissão de leitura ⇒ sai com código ≠ 0 |

`clippy` com `unwrap_used` **negado no crate `domain`**.

### D11 — Quais achados morrem de graça, e quais não

| Achado | Destino |
| --- | --- |
| 1, 2, 3 | morrem por representação (D3, D4) |
| 4 | morre por tipo (D10) |
| 8 | morre: contador de revisão monotônico no lugar da assinatura `(quantidade, última entrada)` |
| 14 | morre: laço próprio, sem temporizador destacado para sobreviver ao widget (vale na TUI) |
| 5, 6 | são **regra**, não representação; precisam de teste (D5) |
| 7 | morre se o log for container ordenado por `(timestamp, seq)` em vez de `Vec` com `push` |
| 9 | regra de resumo em D9; teste |
| 17 | processo: verificação de não interferência sobre **cópia estática** |
| 19 | processo: commit de linha de base antes de qualquer teste de regressão |
| 10, 11, 12 | da TUI; ficam para a change seguinte |

Registrado para a change seguinte: chaves do TOML de configuração em **inglês** (fecha a questão aberta do original, que tinha escolhido português); degradação da árvore por **posicionar cada etapa candidata de verdade e contar os ocultos**, valendo a que esconde menos e, no empate, a menos degradada (achados 10 e 11). O 11 é uma **propriedade** (`oculto > 0 ⟹ não cabe mais um`), candidata natural a `proptest`.

## Risks / Trade-offs

- **Formato interno sem contrato** → camada anticorrupção (D9) mais fixtures capturadas; quando o formato mudar, o painel mostra menos, não quebra.
- **mtime como sinal de vida sofre com relógio e NFS** → `SystemTime::duration_since` **retorna `Err`** quando o mtime está no futuro; a leitura segura do erro é "acabou de ser escrito", logo vivo. Nunca `.unwrap()` (reforçado por `unwrap_used` negado no `domain`). Teste com mtime no futuro.
- **Recalcular o estado derivado a cada rodada custa CPU** → o orçamento vem da medição (0,87% só de leitura em Python), não de presunção; medir conforme D8 e, se estourar, reavaliar antes de otimizar.
- **Verificação de não interferência sobre diretório ao vivo acusa falso positivo** (o Claude Code escreve) → rodar sempre sobre **cópia estática** (achado 17).
- **Sem segunda implementação, sem trait (D2)** → se a TUI ou um teste exigir isolar o filesystem, adicionar o trait nesse momento, com a segunda implementação já existindo.
- **O `max` do sinal de vida tolera uma reescrita espúria do meta** (o agente parece vivo por até um intervalo) → aceito: erra para o lado de mostrar "em execução" por pouco tempo, nunca para esconder agente vivo; é o delta da proposta.

## Migration Plan

Sem migração: projeto sem usuários nem dados persistidos; o painel em Python segue existindo como referência de CPU. Ordem de execução:

1. Commit de linha de base (achado 19) antes de qualquer teste de regressão.
2. Workspace com `domain/` e `app/`; deps como em D1.
3. Núcleo: tipos, função de estado (D4), fold (D5), contagens e árvore.
4. Adapters: descoberta, leitura incremental, camada anticorrupção.
5. Cenários das specs sobre as fixtures; mutação de fixture em teste para o agente retomado.
6. Modo headless e medição de CPU (D8).

Rollback: apagar o workspace; nada fora dele é tocado.

## Open Questions

- **Valor padrão da taxa de quadros**: fica para a change da TUI, com medição (D6).
- **Indicador de CPU na tela**: hoje ausente de todas as specs. Entra como delta de `observer-tui` ou como requisito novo? Decide-se na change da TUI.
- **Reconferir o ~11% do Python** antes de usá-lo como justificativa (nota do `DESEMPENHO.md`); se o Python já estiver perto de 3%, o port é escolha de arquitetura, não de desempenho. Não muda o desenho desta change.
- ~~Como obter CPU do processo em Rust~~ — **resolvido**: `libc::getrusage` no `app/`, ver D8. O `domain/` segue sem dependência, e a proposal foi corrigida.
