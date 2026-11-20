## Why

Duas lacunas apareceram assim que o painel foi usado de verdade, ao lado de uma sessão com onze sub-agentes:

1. **As cores são fixas no código.** A paleta hexadecimal do `theme.py` ignora o tema do terminal: num terminal claro ou com paleta própria, o painel destoa de tudo o que está ao lado. E não há como ajustar nada sem editar o código.
2. **A faixa de sub-agentes mostra tudo e não mostra o que importa.** Ela lista agentes concluídos junto com os vivos, e corta os que não cabem — numa sessão real, 10 cartões de agentes já encerrados empurraram para fora o único que estava rodando. Pior: a faixa é plana, então um agente disparado por outro agente aparece como irmão dele. Nesta máquina, dos 667 sub-agentes gravados, **253 têm pai** (`parentAgentId`): 245 em profundidade 2 e 8 em profundidade 3. A hierarquia existe nos dados e é jogada fora na tela.

## What Changes

### Tema

- O tema padrão passa a ser **o do próprio terminal**: as cores viram slots ANSI, então o painel usa a paleta que o usuário já configurou, clara ou escura.
- Um arquivo de configuração em `~/.config/opencow/config.toml` (respeitando `XDG_CONFIG_HOME`) permite definir temas próprios e escolher o ativo. Sem arquivo, o comportamento é o do terminal.
- Um tema pode ser parcial: o que ele não definir continua vindo do terminal.
- Arquivo inválido não derruba o painel — vira um aviso legível na tela e o tema do terminal segue valendo.
- **BREAKING** (interno, sem usuários ainda): a paleta hexadecimal fixa de `theme.py` deixa de ser a fonte das cores.

### Árvore de agentes ativos

- A região do grafo passa a mostrar **apenas os agentes em execução**, numa **árvore na horizontal**: a sessão principal à esquerda, cada nível de delegação numa coluna à direita, ligados por conectores.

```
sessão principal ──┬── executor (haiku) ──┬── search  (haiku)
                   │                      └── grep    (haiku)
                   └── revisor (opus)
```

- A profundidade é a real, não um nível só: sub-agente de sub-agente aparece na terceira coluna, e assim por diante.
- O parentesco vem do `parentAgentId` do `meta.json` quando existe e, quando não existe, da correlação entre o `toolUseId` do agente e a chamada `Agent` no transcript de quem o disparou — profundidade 1 pendura na sessão principal.
- Agente concluído **sai da árvore**. O que ele deixa é o registro no log e a contagem no rodapé.
- Um ancestral já concluído que ainda é caminho para um descendente vivo aparece esmaecido, como passagem — a árvore nunca mostra um galho solto.
- O estado deixa de ser binário: além de `em execução` e `concluído`, passam a existir `interrompido` (o `meta.json` traz `stoppedByUser`) e `desconhecido` (o `meta.json` não traz `finished` — acontece em 24 dos 667 casos desta máquina, e fingir que é "em execução" encheria a árvore de fantasmas).

## Capabilities

### New Capabilities

- `theme-config`: descoberta, leitura e validação do arquivo de configuração de tema, e a resolução do tema ativo a partir dele, do terminal e dos padrões.

### Modified Capabilities

- `observer-tui`: a região do grafo passa de faixa plana de todos os sub-agentes para árvore horizontal só dos ativos; as cores passam a vir do tema resolvido em vez de constantes; a barra de status passa a contar ativos além de concluídos.
- `session-source`: o estado derivado passa a expor o parentesco entre agentes, a profundidade real e um estado de agente com quatro valores em vez de dois.

## Impact

- **Código**: `theme.py` deixa de ser tabela de constantes e vira resolução de tema; `widgets/graph.py` troca a faixa por árvore; `state.py` ganha o parentesco e o estado de quatro valores; `watcher.py` passa a ler `parentAgentId` e `stoppedByUser`; `app.py`/`app.tcss` passam a cores de tema.
- **Dependências**: nenhuma nova. `tomllib` é da biblioteca padrão desde o 3.11 e o projeto exige 3.12; o Textual 8.2.8 já traz os temas `ansi-dark`/`ansi-light` e aceita `Theme` registrado em tempo de execução.
- **Testes**: as fixtures atuais têm um só sub-agente, de profundidade 1. É preciso uma fixture nova com profundidade 3 e com os casos `stoppedByUser` e `finished` ausente, capturada de sessões reais e anonimizada como as existentes.
- **Risco de formato**: `parentAgentId` e `stoppedByUser` são campos internos do Claude Code, sem contrato. A ausência deles cai nas regras de degradação que já existem.
