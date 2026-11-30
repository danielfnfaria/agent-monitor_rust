# session-source Specification

## Purpose

Descobre qual sessão do Claude Code observar, lê os transcripts dessa sessão e dos seus sub-agentes enquanto são escritos, e expõe um fluxo de eventos estável mais o estado derivado da sessão, isolando o resto do sistema do formato interno e instável desses arquivos.

## Requirements

### Requirement: Descoberta da sessão alvo

O sistema SHALL resolver, na inicialização, exatamente um transcript de sessão para observar, a partir de — em ordem de precedência — um caminho de arquivo explícito, um identificador de sessão explícito, um diretório de projeto explícito, ou o diretório de trabalho corrente.

O sistema SHALL suportar duas fontes de sessão: **Claude Code** (raiz padrão `~/.claude`) e **Antigravity CLI** (`agy`, raiz padrão `~/.gemini/antigravity-cli`), com seleção controlável por `--source auto|claude|antigravity` e padrão `auto`.

Ao resolver pelo diretório de trabalho ou por um diretório de projeto:
- para Claude Code, o sistema SHALL aplicar a mesma convenção de nomes que o Claude Code usa para derivar o diretório do projeto a partir do caminho, escolhendo a sessão modificada mais recentemente;
- para Antigravity CLI, o sistema SHALL localizar as sessões associadas ao diretório do projeto a partir de `history.jsonl` e `brain/<id>/.system_generated/logs/transcript.jsonl` (incluindo conversas de primeiro turno cujo registro em `history.jsonl` ainda não traz `conversationId`), escolhendo a sessão cujo transcript foi modificado mais recentemente;
- no modo `auto`, quando ambas as fontes tiverem sessões para o projeto, o sistema SHALL escolher a sessão modificada mais recentemente entre as duas fontes.

Ao resolver por arquivo explícito (`--file`), o sistema SHALL identificar o formato do transcript (Claude Code ou Antigravity CLI) sem exigir `--source`.

O sistema SHALL aceitar a opção `--auto` para detectar automaticamente a fonte ativa (**Claude Code** ou **Antigravity CLI**) e a melhor sessão correspondente ao diretório de trabalho corrente (ou ao diretório informado por `--project`) e conectar-se imediatamente a ela, sem exigir seleção manual.

No modo `--auto`:
- o sistema SHALL normalizar e canonicalizar o diretório alvo (resolvendo links simbólicos e barras finais) para encontrar sessões registradas pelo caminho literal ou canônico;
- caso o diretório alvo não tenha sessão direta, o sistema SHALL percorrer diretórios ancestrais até o ancestral mais próximo que possua sessões, parando na raiz do repositório Git (`.git`, inclusive) quando dentro de um repositório e mantendo a busca estritamente abaixo de `$HOME` (sem subir para `$HOME` a partir de um subdiretório);
- o sistema SHALL priorizar sessões ativamente em execução — com turno aberto no transcript principal ou com sub-agente em execução, dentro do intervalo de obsolescência — sobre sessões ociosas modificadas mais recentemente; na ausência de sessão ativa, SHALL recorrer à sessão modificada mais recentemente entre as candidatas encontradas;
- `--auto` SHALL ser combinável com `--source auto|claude|antigravity`, `--project DIR`, `--root DIR`, `--headless` (e suas opções) e `--stats`;
- o sistema SHALL NOT aceitar `--auto` combinado com um alvo explícito (`--file`, `--session` ou argumento posicional `TARGET`): nessa combinação, SHALL informar erro de uso com o resumo de uso e encerrar com código de saída `2`.

#### Scenario: Resolve pelo diretório corrente

- **WHEN** o usuário inicia o observador sem argumentos, dentro de um diretório que tem sessões gravadas
- **THEN** o observador passa a acompanhar a sessão desse projeto com a modificação mais recente e exibe qual sessão escolheu

#### Scenario: Modo auto escolhe a sessão mais recente entre Claude Code e Antigravity

- **WHEN** o usuário inicia o observador sem `--source` (ou com `--source auto`) num diretório que tem tanto sessões do Claude Code quanto do Antigravity CLI
- **THEN** o observador acompanha a sessão com o transcript modificado mais recentemente entre as duas fontes

#### Scenario: Seleção explícita de fonte

- **WHEN** o usuário informa `--source antigravity` (ou `--source claude`) num diretório que tem sessões das duas fontes
- **THEN** o observador considera apenas a fonte pedida e nunca cai para a outra fonte

#### Scenario: Primeira conversa do Antigravity sem conversationId no history

- **WHEN** uma conversa nova do Antigravity CLI tem apenas um turno e a linha correspondente em `history.jsonl` traz `workspace`, `display` e `timestamp` sem `conversationId`
- **THEN** o observador correlaciona essa entrada ao transcript correspondente sob `brain/` pelo instante de criação e texto inicial do primeiro passo, e passa a acompanhá-la normalmente

#### Scenario: Identificador de sessão explícito

- **WHEN** o usuário informa um identificador de sessão
- **THEN** o observador acompanha exatamente essa sessão — no Claude Code ou no Antigravity CLI, conforme a fonte ativa — mesmo que não seja a mais recente nem a do diretório corrente

#### Scenario: Nenhuma sessão encontrada

- **WHEN** não existe transcript para o alvo resolvido
- **THEN** o observador informa, em texto legível, que não há sessão para observar, indica onde procurou, e encerra com código de saída diferente de zero

#### Scenario: Alvo explícito inexistente

- **WHEN** o usuário informa um arquivo, identificador ou diretório que não existe
- **THEN** o observador relata o alvo inválido e encerra com código de saída diferente de zero, sem cair para outra sessão

#### Scenario: Modo --auto detecta fonte e sessão no diretório corrente e conecta imediatamente

- **WHEN** o usuário inicia o observador com `--auto` em um diretório que possui sessão do Claude Code ou do Antigravity CLI
- **THEN** o observador detecta automaticamente a fonte ativa e a melhor sessão correspondente e conecta-se imediatamente a ela, sem exigir seleção manual

#### Scenario: Modo --auto prioriza sessão em execução sobre sessão ociosa mais recente

- **WHEN** o usuário inicia o observador com `--auto` em um diretório que tem uma sessão ociosa modificada recentemente e outra sessão com turno aberto ou sub-agente em execução dentro do intervalo de obsolescência
- **THEN** o observador escolhe e acompanha a sessão ativamente em execução, mesmo que o transcript principal da sessão ociosa tenha data de modificação mais recente

#### Scenario: Modo --auto resolve links simbólicos e subdiretórios até a raiz do repositório

- **WHEN** o usuário inicia o observador com `--auto` a partir de um subdiretório ou caminho com link simbólico dentro de um repositório Git (`.git`) cuja sessão está registrada no diretório raiz do repositório
- **THEN** o observador canonicaliza o caminho, sobe na hierarquia até o ancestral correspondente dentro da raiz do repositório e estritamente abaixo de `$HOME`, e acompanha a sessão desse projeto

#### Scenario: Modo --auto não sobe até $HOME a partir de um subdiretório sem sessão

- **WHEN** o usuário inicia o observador com `--auto` em um subdiretório abaixo de `$HOME` sem sessão própria nem em ancestrais abaixo de `$HOME`, mesmo que `$HOME` possua sessões registradas
- **THEN** o observador não herda a sessão de `$HOME` e encerra com erro informando que nenhuma sessão foi encontrada

#### Scenario: Modo --auto rejeita combinação com alvo explícito

- **WHEN** o usuário inicia o observador combinando `--auto` com `--file`, `--session` ou um argumento posicional `TARGET`
- **THEN** o observador recusa a combinação com mensagem de erro de uso acompanhada do resumo de uso e encerra com código de saída `2`

#### Scenario: Modo --auto combinado com filtros e modos de execução

- **WHEN** o usuário inicia o observador combinando `--auto` com `--source`, `--project`, `--root`, `--headless` ou `--stats`
- **THEN** o observador aceita a combinação, aplica a descoberta automática respeitando a fonte, o diretório e a raiz informados, e executa no modo solicitado

### Requirement: Leitura incremental ao vivo

O sistema SHALL ler o transcript da sessão de forma incremental, entregando novos eventos enquanto o arquivo cresce, sem reler o que já foi processado.

Uma linha ainda incompleta no fim do arquivo SHALL ser retida e reprocessada quando completar, nunca entregue parcialmente nem descartada.

O atraso entre uma linha ser gravada e o evento correspondente ficar disponível SHALL ser de no máximo um segundo em condições normais.

#### Scenario: Novas linhas durante a sessão

- **WHEN** a sessão observada grava novas linhas no transcript
- **THEN** os eventos correspondentes ficam disponíveis em até um segundo, uma única vez cada

#### Scenario: Linha gravada pela metade

- **WHEN** o observador lê o arquivo no instante em que uma linha está parcialmente gravada
- **THEN** nenhum evento é emitido para essa linha, e o evento completo é emitido assim que o restante da linha é gravado

#### Scenario: Transcript truncado ou substituído

- **WHEN** o arquivo observado diminui de tamanho ou é substituído
- **THEN** o observador reinicia a leitura do arquivo a partir do começo e reconstrói o estado, sem travar nem encerrar

### Requirement: Carga do histórico ao iniciar

Ao iniciar sobre uma sessão já em andamento ou já encerrada, o sistema SHALL processar o conteúdo existente do transcript antes de entrar em modo de acompanhamento, de modo que o estado exibido reflita a sessão inteira e não apenas o que acontecer dali em diante.

#### Scenario: Sessão já em andamento

- **WHEN** o observador é iniciado sobre uma sessão que já tem histórico
- **THEN** o estado inicial exibido já contém os sub-agentes, as estatísticas e as últimas entradas de log do histórico, antes de qualquer evento novo

### Requirement: Tradução para um vocabulário de eventos estável

O sistema SHALL traduzir cada linha reconhecida do transcript — seja no formato do Claude Code ou no formato JSONL do Antigravity CLI — num evento de um vocabulário próprio, que no mínimo cobre: início de sessão, prompt do usuário, turno do assistente, início de uso de ferramenta, resultado de ferramenta, início de sub-agente, fim de sub-agente, e fim de turno.

Nenhum consumidor do fluxo de eventos SHALL depender da forma bruta das linhas do transcript.

No formato do Antigravity CLI:
- uma linha `PLANNER_RESPONSE` com múltiplas entradas em `tool_calls` SHALL emitir um evento por chamada sem multiplicar a contagem de tokens daquele passo;
- uma linha `PLANNER_RESPONSE` com `status` concluído e sem `tool_calls` SHALL encerrar o turno;
- campos que o transcript do Antigravity CLI não fornece (como `advisor`, `gitBranch` e versão, ou `effort` quando o identificador do modelo não traz sufixo explícito de nível) SHALL permanecer marcados como ausentes e nunca ser inventados.

#### Scenario: Linha de tipo desconhecido

- **WHEN** o transcript contém uma linha de um tipo que o observador não reconhece
- **THEN** a linha é ignorada sem erro, sem interromper a leitura, e é contabilizada num contador de linhas não reconhecidas

#### Scenario: Linha malformada

- **WHEN** uma linha do transcript não é JSON válido ou não tem os campos esperados para o seu tipo
- **THEN** o observador a descarta, segue lendo as linhas seguintes, e registra a ocorrência

#### Scenario: Campo esperado ausente

- **WHEN** um evento reconhecido não traz um campo opcional (por exemplo o nível de esforço ou o modelo advisor)
- **THEN** o evento é emitido com esse dado marcado como ausente, e nunca com um valor inventado

#### Scenario: Passo do Antigravity com múltiplas ferramentas não multiplica tokens

- **WHEN** um transcript do Antigravity CLI contém uma linha `PLANNER_RESPONSE` com três entradas em `tool_calls` e contadores de tokens
- **THEN** os três usos de ferramenta são emitidos e os tokens desse `step_index` são somados uma única vez

#### Scenario: Fim de turno no Antigravity

- **WHEN** um transcript do Antigravity CLI recebe `USER_INPUT`, seguido de passos com `tool_calls` e por fim um `PLANNER_RESPONSE` com `status: "DONE"` e sem `tool_calls`
- **THEN** a sessão fica ocupada durante os passos intermediários e passa a ociosa ao observar o `PLANNER_RESPONSE` final sem `tool_calls`

### Requirement: Sub-agentes como nós observáveis

O sistema SHALL detectar os sub-agentes da sessão observada — no Claude Code a partir dos transcripts de sub-agente e dos metadados que os acompanham, e no Antigravity CLI a partir das chamadas `invoke_subagent` e dos transcripts irmãos sob `brain/<id>/.system_generated/logs/transcript.jsonl` — e SHALL expor para cada um: identificador, tipo do agente, descrição da tarefa, modelo, profundidade, identificador do agente que o disparou, instante de início, estado e volume de atividade observada.

O estado de um sub-agente SHALL ser um de quatro valores: **em execução**, **concluído**, **interrompido** (quando os metadados ou sinais do pai indicam interrupção pelo usuário) e **desconhecido**.

No Claude Code, os metadados só registram a conclusão **depois** que o agente termina: enquanto ele roda, o campo de conclusão não existe, portanto a ausência desse campo SHALL ser lida como agente **em execução**, e não como estado indeterminado. O sinal de vida SHALL ser o mais recente entre o instante da última escrita no transcript dele e o instante da última escrita nos metadados dele.

No Antigravity CLI, o estado de cada sub-agente SHALL ser derivado do estado de turno do próprio transcript dele, dos sinais de cancelamento/encerramento explícito (`manage_subagents` com `kill`/`kill_all` ou passo cancelado) e da data de modificação do transcript:
- sub-agente com turno encerrado (`PLANNER_RESPONSE` concluído sem `tool_calls`, sem novo estímulo posterior) SHALL aparecer como **concluído**;
- sub-agente com turno aberto e sinal de vida dentro do intervalo de obsolescência SHALL aparecer como **em execução**;
- sub-agente retomado (por exemplo após `send_message` abrir novo passo no transcript dele) SHALL voltar a **em execução**;
- sub-agente interrompido SHALL aparecer como **interrompido**.

Um agente sem registro de conclusão cujo sinal de vida é mais antigo que o **intervalo de obsolescência** SHALL passar a **desconhecido**, para que um agente que morreu sem registrar o fim não permaneça indefinidamente como ativo. O intervalo de obsolescência SHALL ser configurável e SHALL ter como padrão cinco minutos.

O sistema SHALL NOT tratar estado desconhecido como "em execução".

O identificador do agente que o disparou SHALL vir dos metadados quando eles o trouxerem e, na ausência deles, da correlação entre a chamada de ferramenta que criou o agente e o transcript em que essa chamada aparece; um agente cuja chamada aparece no transcript principal SHALL ter a sessão principal como pai.

Sub-agentes que surgirem durante a observação SHALL aparecer sem reinício do observador, em qualquer profundidade.

#### Scenario: Sub-agente novo durante a sessão

- **WHEN** a sessão observada dispara um sub-agente
- **THEN** em até um segundo o sub-agente aparece no estado da sessão, com tipo, descrição e modelo, no estado "em execução"

#### Scenario: Sub-agente conclui

- **WHEN** o sub-agente termina
- **THEN** o estado dele passa a "concluído" e seu volume de atividade para de crescer

#### Scenario: Metadados ainda não gravados

- **WHEN** o transcript de um sub-agente já existe mas seus metadados ainda não
- **THEN** o sub-agente aparece com identificador e estado "em execução", com os campos ainda desconhecidos marcados como ausentes, e é completado quando os metadados aparecem

#### Scenario: Sub-agente de sub-agente

- **WHEN** um sub-agente dispara outro sub-agente
- **THEN** o novo agente é exposto com profundidade maior e com o identificador do agente que o disparou, não o da sessão principal

#### Scenario: Sub-agente do Antigravity com aninhamento e retomada

- **WHEN** uma sessão do Antigravity CLI dispara um sub-agente via `invoke_subagent`, este conclui seu turno e depois recebe uma nova mensagem que reabre seu transcript
- **THEN** o sub-agente passa de "em execução" para "concluído" ao fechar o turno e volta a "em execução" ao ser retomado, mantendo o parentesco real na árvore

#### Scenario: Interrompido pelo usuário

- **WHEN** os metadados do sub-agente (ou a chamada `manage_subagents` de `kill`/`kill_all` no Antigravity CLI) indicam que ele foi interrompido
- **THEN** o estado exposto é "interrompido", distinto de "concluído"

#### Scenario: Agente ainda rodando

- **WHEN** o sub-agente não tem registro de conclusão e seu sinal de vida está dentro do intervalo de obsolescência
- **THEN** o estado exposto é "em execução", e o agente é contado como ativo

#### Scenario: Agente sem sinal de vida

- **WHEN** o sub-agente não tem registro de conclusão e seu sinal de vida é mais antigo que o intervalo de obsolescência
- **THEN** o estado exposto é "desconhecido", e o agente não é contado como em execução

#### Scenario: Agente retomado

- **WHEN** os metadados de um sub-agente já concluído são reescritos sem o registro de conclusão e o transcript dele não recebe escrita há mais que o intervalo de obsolescência, mas a reescrita dos metadados está dentro desse intervalo
- **THEN** o estado exposto é "em execução", e o agente é contado como ativo

### Requirement: Estado derivado da sessão

O sistema SHALL manter, a partir do fluxo de eventos, um estado consultável da sessão contendo no mínimo: identificador da sessão, diretório de trabalho, ramo git quando houver, modelo e nível de esforço do turno mais recente, modelo advisor quando houver, se a sessão está ocupada ou ociosa, totais acumulados de tokens, contagem de sub-agentes por estado, a relação de parentesco entre os agentes, e as entradas de log mais recentes.

A sessão SHALL ser considerada ocupada enquanto houver um turno em andamento, e SHALL deixar de ser ocupada ao ser observado um fim de turno. A ausência de eventos por si só SHALL NOT tornar a sessão ociosa dentro do intervalo de obsolescência.

Um agente cujos metadados deixarem de registrar conclusão depois de já terem registrado SHALL voltar ao estado em execução: é assim que um agente retomado se apresenta.

O sistema SHALL expor o parentesco de forma que seja possível percorrer os agentes como árvore enraizada na sessão principal, em qualquer profundidade, e identificar os ancestrais encerrados que ainda são caminho para um agente em execução.

O sistema SHALL NOT apresentar como progresso qualquer número que o Claude Code não forneça; medidas derivadas pelo próprio observador SHALL ser identificadas como atividade, não como progresso.

#### Scenario: Turno em andamento

- **WHEN** o último evento é um prompt do usuário, um turno do assistente, ou um uso de ferramenta sem resultado correspondente
- **THEN** o estado da sessão é "ocupada"

#### Scenario: Silêncio não é ociosidade

- **WHEN** há um turno em andamento e nenhum evento reconhecível é gravado por um longo intervalo, menor que o intervalo de obsolescência
- **THEN** o estado da sessão continua "ocupada", porque entre o prompt e a resposta o Claude Code pode passar minutos sem gravar nada que o observador reconheça

#### Scenario: Sessão ociosa

- **WHEN** um fim de turno é observado
- **THEN** o estado da sessão é "ociosa"

#### Scenario: Sessão que nunca registrou fim de turno

- **WHEN** há um turno em andamento e o transcript não recebe escrita há mais que o intervalo de obsolescência
- **THEN** o estado da sessão é "ociosa", como salvaguarda para a sessão que terminou sem registrar o fim

#### Scenario: Progresso não disponível

- **WHEN** um consumidor pede o progresso de um sub-agente
- **THEN** o estado expõe apenas volume de atividade e tempo decorrido, e nenhuma fração de conclusão

#### Scenario: Árvore percorrível

- **WHEN** a sessão tem agentes em três níveis de profundidade
- **THEN** o estado permite obter os filhos de cada agente e chegar da sessão principal a qualquer um deles

#### Scenario: Pai desconhecido

- **WHEN** não é possível determinar quem disparou um agente
- **THEN** ele é exposto como filho da sessão principal, e o parentesco desconhecido é sinalizado em vez de inventado

#### Scenario: Caminho até um agente vivo

- **WHEN** um agente em execução tem ancestrais já encerrados
- **THEN** o estado permite identificar esses ancestrais como caminho, distinguindo-os dos agentes em execução

### Requirement: Observação sem efeito colateral

O sistema SHALL abrir todos os arquivos de sessão somente para leitura, SHALL NOT criar, alterar, mover ou remover qualquer arquivo sob o diretório de dados do Claude Code nem sob o diretório de dados do Antigravity CLI (incluindo nunca criar arquivos `-wal`/`-shm` de bancos SQLite), e SHALL NOT realizar qualquer acesso de rede.

#### Scenario: Diretório de dados intacto

- **WHEN** o observador roda durante uma sessão inteira
- **THEN** nenhum arquivo sob o diretório de dados do Claude Code é criado, modificado ou removido pelo observador

#### Scenario: Transcript sem permissão de leitura

- **WHEN** o transcript alvo não pode ser lido por falta de permissão
- **THEN** o observador relata o erro de forma legível e encerra com código de saída diferente de zero, sem tentar alterar permissões

#### Scenario: Nenhuma escrita sob o diretório do Antigravity CLI

- **WHEN** o observador acompanha uma cópia estática de um diretório do Antigravity CLI contendo `history.jsonl`, `brain/` e `conversation_summaries.db`
- **THEN** ao final da observação a árvore de arquivos, seus tamanhos e suas datas de modificação permanecem idênticos, sem criação de arquivos auxiliares
