## 1. Esqueleto do projeto

- [x] 1.1 Criar `pyproject.toml` (Python ≥ 3.12, `uv`, layout `src/opencow/`, runtime `textual`, dev `pytest`/`pytest-asyncio`/`ruff`) e o pacote `src/opencow/__init__.py`; verificar com `uv sync` seguido de `uv run python -c "import opencow"` sem erro.
- [x] 1.2 Adicionar o entry point de console `opencow = "opencow.cli:main"` com um `main` que só imprime a versão; verificar com `uv run opencow --version`.
- [x] 1.3 Configurar `ruff` (lint + format) e `pytest` no `pyproject.toml`; verificar com `uv run ruff check .` e `uv run pytest` passando num repositório ainda sem testes de comportamento.

## 2. Fixtures de transcript

- [x] 2.1 Capturar uma sessão real curta com sub-agente e gravar em `tests/fixtures/session_basic/` o transcript principal, o diretório `subagents/` com `agent-*.jsonl` e `agent-*.meta.json`, anonimizando caminhos e conteúdo de prompts; verificar que os arquivos existem e são JSONL válido linha a linha.
- [x] 2.2 Derivar fixtures de borda a partir da anterior — linha truncada no fim do arquivo, linha de JSON inválido, linha de tipo desconhecido, sub-agente sem `meta.json`, sessão sem diretório `subagents/` — cada uma num diretório próprio; verificar com um teste que apenas carrega cada fixture e conta linhas.
- [x] 2.3 Registrar no `README.md` a versão do Claude Code usada para capturar as fixtures; verificar que a versão citada bate com `claude --version`.

## 3. Descoberta da sessão

- [x] 3.1 Implementar a conversão de caminho de projeto para diretório de dados do Claude Code (não alfanumérico → `-`); verificar com testes de tabela incluindo caminho com ponto, espaço e hífen.
- [x] 3.2 Implementar a resolução do alvo com a precedência arquivo > id de sessão > diretório de projeto > `cwd`, escolhendo a sessão de modificação mais recente; verificar com testes sobre um diretório temporário com várias sessões.
- [x] 3.3 Implementar os erros de descoberta (nenhuma sessão, alvo explícito inexistente, transcript sem permissão de leitura) como exceções de domínio com mensagem legível; verificar com testes que cobrem os três cenários da spec `session-source`.

## 4. Leitura incremental

- [x] 4.1 Implementar o tailer assíncrono por arquivo: offset persistido em memória, `os.stat` antes de ler, buffer de cauda parcial, emissão só de linhas completas; verificar com teste que escreve uma linha em dois pedaços e exige exatamente uma emissão, após a segunda escrita.
- [x] 4.2 Implementar a detecção de truncamento e rotação (tamanho menor que o offset ou inode diferente) com releitura do zero; verificar com teste que sobrescreve o arquivo e exige reconstrução completa sem duplicar eventos.
- [x] 4.3 Implementar a carga do histórico na inicialização seguida da transição para acompanhamento, sem reprocessar linhas; verificar com teste que carrega uma fixture, acrescenta duas linhas e exige exatamente dois eventos novos.
- [x] 4.4 Garantir que todos os arquivos são abertos somente para leitura e que nada é escrito sob o diretório de dados; verificar com teste que compara a árvore e os mtimes do diretório de fixture antes e depois de uma observação completa.

## 5. Tradução para eventos de domínio

- [x] 5.1 Definir o vocabulário de eventos (`SessionStarted`, `UserPrompt`, `AssistantTurn`, `ToolCallStarted`, `ToolCallFinished`, `SubagentStarted`, `SubagentFinished`, `TurnFinished`, `UnknownLine`) como tipos imutáveis, com campos opcionais explicitamente ausentes em vez de preenchidos por padrão; verificar com teste que um evento sem `effort` reporta ausência e não um valor.
- [x] 5.2 Implementar o parser de linha do transcript principal cobrindo modelo, esforço, advisor, skill de atribuição, uso de tokens, uso de ferramenta e resultado de ferramenta; verificar com teste que roda a fixture básica e compara a sequência de eventos com uma esperada.
- [x] 5.3 Implementar a tolerância a entrada ruim: JSON inválido, tipo desconhecido, campo esperado ausente — cada caso descartado ou marcado, com contador de linhas não reconhecidas; verificar com as fixtures de borda e os cenários da spec.
- [x] 5.4 Implementar o parser dos transcripts e metadados de sub-agente (`agentType`, `description`, `model`, `spawnDepth`, `finished`), incluindo o caso de `meta.json` ausente; verificar com testes sobre as fixtures correspondentes.

## 6. Estado derivado da sessão

- [x] 6.1 Implementar `SessionState` como redução pura de eventos: identificador, cwd, branch, modelo e esforço do último turno, advisor, ocupada/ociosa, totais de tokens, contadores de linhas desconhecidas; verificar com teste que reduz a fixture básica e afirma cada campo.
- [x] 6.2 Implementar o registro de sub-agentes no estado (entrada, atualização, conclusão) com volume de atividade por contagem de chamadas de ferramenta e tempo decorrido, sem qualquer fração de conclusão; verificar com teste que exige ausência de campo de progresso e crescimento da atividade.
- [x] 6.3 Implementar a transição ocupada/ociosa com o intervalo de ociosidade de 10 s configurável; verificar com teste de relógio simulado nos dois sentidos.
- [x] 6.4 Implementar o buffer de log com limite de 1.000 entradas e resumo de uma linha por evento, truncando prompts e resultados de ferramenta com indicação do tamanho omitido; verificar com teste que insere 1.100 entradas e exige descarte das mais antigas e nenhum corpo completo.

## 7. Interface: estrutura e rodapé

- [x] 7.1 Montar o app Textual com a árvore de widgets de `design.md` e dados estáticos de exemplo; verificar com teste headless (`run_test()`) que afirma a presença das cinco regiões.
- [x] 7.2 Implementar `TitleBar` e `LegendBar` a partir do estado, com a legenda listando apenas as famílias de modelo em uso; verificar com teste headless sobre dois estados com conjuntos de modelos diferentes.
- [x] 7.3 Implementar `CommandLine` como texto inerte com o comando reconstruído e marcado como tal, e `StatusBar` com sub-agentes concluídos sobre total, estado da sessão, tokens e linhas desconhecidas; verificar com teste headless que digitar texto não produz nenhum campo de entrada nem efeito.
- [x] 7.4 Implementar a tabela de cores por família de modelo e garantir o equivalente textual de toda informação de cor; verificar com teste que renderiza sem cor e ainda encontra modelo e estado em texto.

## 8. Interface: grafo e log

- [x] 8.1 Implementar `MainSessionNode` com modelo, barra de esforço, advisor quando houver e indicador de ocupada/ociosa, omitindo o que estiver ausente; verificar com teste headless sobre um estado sem advisor e outro com.
- [x] 8.2 Implementar `SubagentLane` e o cartão de sub-agente com descrição, tipo, modelo, medidor rotulado como atividade e estado; verificar com teste headless nos estados em execução e concluído.
- [x] 8.3 Implementar a priorização quando há mais sub-agentes do que cabem (em execução primeiro, indicador de quantos ficaram de fora); verificar com teste headless com doze sub-agentes numa área estreita.
- [x] 8.4 Implementar `EventLogPane` com hora, ator colorido, resumo de uma linha e rolagem automática; verificar com teste headless que o evento mais novo fica visível.
- [x] 8.5 Implementar os conectores visuais entre o nó principal e a faixa de sub-agentes; verificar visualmente com `opencow` rodando sobre uma sessão real com sub-agentes.

## 9. Interação e robustez da interface

- [x] 9.1 Implementar os atalhos de encerrar, pausar/retomar a rolagem automática e alternar a ajuda, com indicação visível de rolagem pausada; verificar com teste headless acionando cada atalho e com o encerramento devolvendo código de saída zero.
- [x] 9.2 Implementar o breakpoint de terminal pequeno (abaixo de 100 colunas ou 30 linhas, grafo recolhe e o log ocupa o espaço, com aviso) e a reação a redimensionamento sem perda de estado; verificar com teste headless em três tamanhos de tela.
- [x] 9.3 Implementar o painel de erro na própria interface para falha de leitura e desaparecimento do transcript, preservando o último estado e mantendo os atalhos ativos, sem rastreamento de pilha na tela; verificar com teste que remove o arquivo observado durante a execução.

## 10. Ligação fim a fim e entrega

- [x] 10.1 Ligar descoberta, tailers, parser, estado e interface numa aplicação única, com a carga inicial em tarefa assíncrona e a tela já desenhada em estado "carregando"; verificar rodando `uv run opencow` num diretório com sessão real e observando o painel preencher.
- [x] 10.2 Implementar os argumentos de linha de comando `--session`, `--project`, `--file`, `--interval` e `--version`, com mensagens de erro legíveis; verificar executando cada um e conferindo o alvo escolhido e o código de saída.
- [x] 10.3 Verificação fim a fim com sessão real: abrir o `claude` noutro painel, disparar dois sub-agentes, e confirmar que ambos aparecem em até um segundo, mudam para concluído ao terminar, e que o log, a barra de status e os totais de tokens acompanham.
- [x] 10.4 Verificação de não interferência: rodar o observador durante uma sessão inteira e confirmar que nenhum arquivo sob `~/.claude` foi criado, alterado ou removido pelo observador, comparando a árvore antes e depois.
- [x] 10.5 Escrever o `README.md` com propósito, instalação via `uv`, uso, a captura de tela do painel, a versão do Claude Code suportada e a lista explícita do que o painel não mostra e por quê; verificar que um leitor consegue instalar e rodar seguindo só o README.
