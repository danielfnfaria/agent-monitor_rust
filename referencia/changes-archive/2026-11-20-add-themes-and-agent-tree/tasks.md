## 1. Fixtures com hierarquia e estados de borda

- [x] 1.1 Capturar de sessões reais e anonimizar uma fixture `tests/fixtures/session_deep/` com agentes em três níveis (`spawnDepth` 1, 2 e 3), preservando `parentAgentId`, `toolUseId`, `spawnDepth`, `finished` e `model`; verificar que cada `.jsonl` é JSON válido linha a linha e que a cadeia de parentesco fecha da folha até a sessão principal.
- [x] 1.2 Derivar as fixtures de estado de borda — `session_agent_stopped/` (um `meta.json` com `stoppedByUser: true`) e `session_agent_unknown/` (um `meta.json` sem `finished`) — e um caso de agente de profundidade 2 **sem** `parentAgentId`, para exercitar a reserva por `toolUseId`; verificar com um teste que apenas carrega cada fixture e afirma a particularidade.
- [x] 1.3 Estender o teste de limpeza das fixtures para procurar, além do nome do usuário, os nomes dos outros workspaces e empresas presentes nas sessões de origem; verificar rodando `grep -ril` com a lista completa e exigindo saída vazia.

## 2. Configuração de tema

- [x] 2.1 Implementar a localização do arquivo (`XDG_CONFIG_HOME` quando definido e não vazio, senão `~/.config`, sufixo `opencow/config.toml`); verificar com testes de tabela cobrindo variável definida, vazia e ausente.
- [x] 2.2 Implementar `carregar_config(env, home) -> ThemeLoad` com `tomllib`, devolvendo o tema resolvido e a lista de avisos, **sem nunca levantar**; verificar com os cenários da spec `theme-config`: arquivo ausente, TOML malformado, tema ativo inexistente, cor inválida e arquivo sem permissão.
- [x] 2.3 Implementar a mesclagem de tema parcial sobre o padrão do terminal, com validação por campo via `Color.parse` (um valor inválido derruba só aquele papel); verificar com teste que declara um único papel e afirma que os demais continuam com o valor do terminal, e outro que mistura um papel válido com um inválido.
- [x] 2.4 Escrever um `config.toml` de exemplo comentado em `docs/` e citá-lo no README; verificar que o exemplo carrega sem nenhum aviso.

## 3. `theme.py` resolvido em vez de constantes

- [x] 3.1 Substituir as constantes hexadecimais pelo `ResolvedTheme` (com `color_of`, `family_label` e os papéis `opus`, `sonnet`, `haiku`, `desconhecido`, `erro`, `em_execucao`, `concluido`), mantendo `family_of` como está; verificar que os testes de `family_of` continuam passando sem alteração.
- [x] 3.2 Implementar o tema padrão com nomes ANSI (`ansi_magenta`, `ansi_yellow`, `ansi_blue`, `ansi_bright_black`); verificar com teste que cada cor do padrão é aceita por `Color.parse` e devolve cor com slot ANSI.
- [x] 3.3 Atualizar todos os consumidores das constantes antigas (`widgets/header.py`, `widgets/footer.py`, `widgets/log.py`, `widgets/graph.py`, `widgets/notice.py`) para pedir a cor ao tema resolvido; verificar com `uv run pytest -q` e `ruff check .` limpos.
- [x] 3.4 Ligar o tema ao app: `ansi_color` ativo, tema `ansi-dark`/`ansi-light` como base, tema do usuário registrado quando houver, e `app.tcss` sem cor fixa; verificar com teste headless que o app monta com tema padrão e com tema customizado.
- [x] 3.5 Exibir os avisos de configuração no painel de aviso já existente, sem impedir a observação; verificar com teste headless que um `ThemeLoad` com avisos mostra a linha e a sessão continua sendo observada.

## 4. Parentesco e estado do agente no modelo

- [x] 4.1 Introduzir `AgentStatus` com `EM_EXECUCAO`, `CONCLUIDO`, `INTERROMPIDO` e `DESCONHECIDO`, substituindo o booleano de conclusão em `SubagentNode`; verificar com testes que `stoppedByUser` vira `INTERROMPIDO`, `finished` ausente vira `DESCONHECIDO`, e que só `EM_EXECUCAO` conta como ativo.
- [x] 4.2 Acrescentar `parent_id` e `parent_presumido` a `SubagentNode` e fazer `parse_subagent_meta` ler `parentAgentId` e `stoppedByUser`; verificar com teste sobre a fixture `session_deep` que cada nó aponta para o pai certo.
- [x] 4.3 Implementar no `watcher` a reserva de parentesco por `toolUseId`: registrar de qual transcript veio cada `SubagentStarted` e usá-lo como pai quando o `meta.json` não trouxer `parentAgentId`; verificar com a fixture de profundidade 2 sem `parentAgentId`, exigindo o pai correto e `parent_presumido=False`.
- [x] 4.4 Implementar o parentesco presumido para o que não se resolve (filho da sessão principal, sinalizado); verificar com teste que o sinalizador aparece e que o nó não é apresentado como parentesco conhecido.
- [x] 4.5 Implementar em `SessionState` a montagem da árvore — `arvore_de_agentes(now)` enraizada na sessão principal, contendo os agentes ativos e, como nós de passagem, os ancestrais encerrados no caminho até eles; verificar com testes de três níveis, de ancestral encerrado com descendente vivo, e de nenhum agente ativo.
- [x] 4.6 Atualizar as contagens do estado para contar por `AgentStatus` (ativos, concluídos, interrompidos, desconhecidos); verificar com teste sobre a fixture `session_deep` afirmando cada contagem.

## 5. A árvore na tela

- [x] 5.1 Implementar o widget `AgentTree` desenhando a árvore na horizontal — uma coluna por profundidade, nós empilhados, conectores de caixa ligando cada nó ao pai; verificar com testes de layout puro (árvore conhecida → texto esperado) para um, dois e três níveis.
- [x] 5.2 Implementar o conteúdo do nó (descrição, tipo, modelo, estado, medidor rotulado `atividade`), com cores vindas do tema; verificar com teste que afirma a presença de `atividade` e a ausência de `%`, `progresso` e `progress`.
- [x] 5.3 Implementar o nó de passagem (ancestral encerrado, esmaecido, com o estado real em texto) e garantir que nenhum nó ativo fique sem caminho até a raiz; verificar com teste de ancestral encerrado com descendente vivo.
- [x] 5.4 Implementar a saída do agente concluído da árvore e o transbordo (`+N ativos não exibidos`, cortando pelas colunas mais distantes da raiz); verificar com teste que conclui um agente e exige o desaparecimento dele, e outro com quinze agentes ativos numa área estreita.
- [x] 5.5 Substituir `SubagentLane`/`SubagentCard` por `AgentTree` em `GraphPane` e remover o código morto; verificar com `uv run pytest -q` e `ruff check .` limpos, sem referência remanescente aos widgets removidos.
- [x] 5.6 Atualizar a barra de status para `ativos n · concluídos m` (mais interrompidos e desconhecidos quando houver) e a linha-resumo do modo compacto; verificar com teste headless nos dois modos.

## 6. Ligação, verificação e documentação

- [x] 6.1 Ligar a configuração de tema ao fluxo de abertura (CLI → carregamento → app), mantendo o painel funcional sem arquivo nenhum; verificar rodando `uv run opencow` com e sem `config.toml`, e com um `config.toml` propositalmente quebrado.
- [x] 6.2 Verificação fim a fim com sessão real: abrir o `claude` noutro painel, disparar um sub-agente que por sua vez dispare outro, e confirmar que a árvore mostra os três níveis, que um agente some ao concluir, e que o rodapé mantém a contagem.
- [ ] 6.3 Verificação visual em terminal claro e em terminal escuro, sem configuração, confirmando que o painel acompanha a paleta do terminal nos dois casos; registrar as duas capturas.
- [x] 6.4 Verificação de não interferência: comparar a árvore de `~/.claude` antes e depois de uma observação completa, confirmando que nada foi criado, alterado ou removido.
- [x] 6.5 Regenerar `docs/screenshot.svg` a partir de uma fixture com hierarquia e atualizar no README as seções de tema, configuração e o que o painel mostra; verificar que o README descreve a árvore e o arquivo de configuração, e que a captura não contém dado pessoal.
