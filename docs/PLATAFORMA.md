# A plataforma: o que o Claude Code grava, e o que isso significa

Tudo aqui foi **verificado em disco** numa máquina com o Claude Code **2.1.329**, não
deduzido da documentação. Onde a medição e a documentação divergiram, vale a medição —
e o ponto está marcado.

> ⚠️ **Nada disto é contrato.** A documentação oficial diz, com todas as letras, que o
> formato dos transcripts é interno e muda entre versões. Por isso a implementação em
> Python confinou toda a tradução num módulo só (camada anticorrupção), coberto por
> fixtures capturadas. Um port deve fazer o mesmo: quando o formato mudar, o painel
> mostra *menos*, nunca quebra.

## Onde ficam os arquivos

```
~/.claude/projects/<projeto>/<session-id>.jsonl                    ← transcript da sessão
~/.claude/projects/<projeto>/<session-id>/subagents/agent-<id>.jsonl       ← por sub-agente
~/.claude/projects/<projeto>/<session-id>/subagents/agent-<id>.meta.json   ← metadados
```

`<projeto>` é o caminho de trabalho com **todo caractere não alfanumérico trocado por
`-`**. Exemplo: `/Users/dev/proj.demo` → `-Users-dev-proj-demo`.

Os transcripts de sub-agente ficam **todos lado a lado**, qualquer que seja a
profundidade. A hierarquia está nos campos, não no sistema de arquivos.

## `meta.json` de sub-agente

Campos observados em 667 arquivos reais:

| Campo | Presença | Observação |
| --- | --- | --- |
| `agentType` | 667/667 | `executor`, `revisor`, `general-purpose`… |
| `description` | 667/667 | a tarefa, em uma linha |
| `toolUseId` | 666/667 | id da chamada `Agent` que criou o agente |
| `spawnDepth` | 667/667 | **1: 414, 2: 245, 3: 8** |
| `parentAgentId` | 253/667 | **existe só em profundidade ≥ 2** |
| `finished` | 643/667 | ver a armadilha abaixo |
| `stoppedByUser` | 16/667 | interrompido pelo usuário |
| `model` | 298/667 | ausente é comum; há também `pickedEffortModel` |
| `worktreePath` | 7/667 | agente rodando em worktree próprio |

### Armadilha nº 1: `finished` ausente significa **em execução**

A chave `finished` **só é escrita quando o agente termina**. Enquanto ele roda, ela não
existe. Medido ao vivo, com dois agentes demonstravelmente trabalhando:

| agente | `finished` | profundidade | última escrita no transcript |
| --- | --- | --- | --- |
| executor encerrado | `true` | 1 | 769 s atrás |
| revisor rodando | ausente | 2 | 3 s atrás |
| revisor rodando | ausente | 2 | 5 s atrás |

A primeira versão da spec dizia que ausência significava "estado indeterminado". Com essa
regra o painel mostrou `ativos 0 · desconhecidos 2` **enquanto os dois rodavam** — o
oposto do propósito. Os 24 arquivos sem `finished` na contagem acima não eram agentes
indeterminados: eram agentes **em execução no instante da medição**.

**Regra correta**, e é a que a spec `session-source` exige hoje:

- `finished: true` → concluído;
- `stoppedByUser: true` → interrompido;
- sem registro de conclusão **e** transcript escrito há menos que o intervalo de
  obsolescência (padrão 5 min) → **em execução**;
- sem registro de conclusão **e** transcript parado há mais que isso → desconhecido.

O mtime do `.jsonl` do agente é o sinal de vida disponível.

### Armadilha nº 2: agente retomado reaparece sem `finished`

Ao retomar um agente, o Claude Code **reescreve o `meta.json` sem a chave `finished`**.
Quem parar de reler o meta depois da primeira conclusão deixa o nó preso em "concluído"
para sempre, e o agente some da árvore enquanto volta a trabalhar.

Duas consequências para o port:

1. releia o meta sempre que o **mtime dele** mudar, não só até a primeira conclusão;
2. a **reescrita do meta é em si um sinal de vida** — um agente retomado ainda não
   escreveu no transcript, e sem isso ele cai direto em "desconhecido".

### Parentesco

1. `parentAgentId`, quando presente (todos os de profundidade ≥ 2);
2. senão, o dono do transcript onde aparece a chamada `Agent` cujo `tool_use_id` é igual
   ao `toolUseId` do agente — verificável, já que 666 dos 667 têm o campo;
3. senão, a sessão principal, com o parentesco marcado como **presumido**, nunca como
   conhecido.

Ordem de diretório e horário de criação **não** servem: dois agentes disparados no mesmo
segundo por pais diferentes quebrariam a árvore em silêncio.

## Transcript da sessão

Uma linha JSON por evento. Tipos **reconhecidos** e traduzidos:

- `assistant` — traz `requestedModel`, `effort`, `perTurnEffort`, `advisorModel`,
  `attributionSkill`, `thinkingDurationMs`, e `message.usage` com `input_tokens`,
  `output_tokens`, `cache_read_input_tokens`, `cache_creation_input_tokens`.
  Blocos `tool_use` dentro de `message.content`; `name: "Agent"` é o que cria sub-agente.
- `user` — prompt do usuário, ou `tool_result` (com `toolUseResult` e `permissionDecision`).
  Linhas com `isMeta: true` são lembretes de sistema, não prompt do usuário.

Tipos a **ignorar** sem erro, contabilizando num contador de linhas não reconhecidas:
`mode`, `permission-mode`, `session-owner`, `atis-latch`, `file-history-snapshot`,
`attachment`, `api-request`, `api-request-shape`, `api-request-blob`, `last-prompt`,
`ai-title`, `tools-used`, `queue-operation`, `system`.

Numa sessão longa real, as linhas não reconhecidas passam de 2.000 — é o caso normal, não
um sintoma.

### Armadilha nº 3: silêncio não é ociosidade

Entre o prompt e a resposta o Claude Code pode passar **minutos** sem gravar nada que um
observador reconheça (as linhas `api-request` são ignoradas). Uma regra do tipo "N segundos
sem evento ⇒ ociosa" marca a sessão como parada justamente enquanto ela trabalha.

A sessão está ocupada enquanto há turno em andamento — prompt do usuário, turno do
assistente, ou chamada de ferramenta sem resultado — e só fica ociosa ao ser observado um
**fim de turno**. A salvaguarda para sessão que morreu sem registrar o fim é o mesmo
intervalo de obsolescência.

## O que **não** existe

- **Não há API pública para anexar-se a uma sessão interativa** do `claude` aberta num
  terminal. `claude agents --json`, `claude logs` e `claude attach` só enxergam sessões em
  background. O transcript em disco é a única fonte para observar uma sessão interativa.
- O transcript **não guarda o `argv`** da sessão. Qualquer linha de comando exibida é
  reconstrução, e deve ser rotulada como tal — ou omitida.
- **Não há progresso de sub-agente.** Nenhum campo diz quanto de uma tarefa já foi feito.
  Qualquer percentual na tela seria inventado.

## Não interferência

O observador abre tudo somente para leitura e **nunca** escreve em `~/.claude`. O teste
que garante isso compara um retrato da árvore (caminhos, tamanhos e mtimes) antes e depois
de uma observação completa.

Atenção ao medir: num diretório de sessão **ao vivo** o retrato muda sozinho, porque o
próprio Claude Code está escrevendo. A verificação precisa rodar sobre uma **cópia
estática**, senão acusa falso positivo.
