## Purpose

Descobre qual sessão do Claude Code observar, lê os transcripts dessa sessão e dos seus sub-agentes enquanto são escritos, e expõe um fluxo de eventos estável mais o estado derivado da sessão, isolando o resto do sistema do formato interno e instável desses arquivos.

## ADDED Requirements

### Requirement: Descoberta da sessão alvo

O sistema SHALL resolver, na inicialização, exatamente um transcript de sessão para observar, a partir de — em ordem de precedência — um caminho de arquivo explícito, um identificador de sessão explícito, um diretório de projeto explícito, ou o diretório de trabalho corrente.

Ao resolver pelo diretório de trabalho ou por um diretório de projeto, o sistema SHALL aplicar a mesma convenção de nomes que o Claude Code usa para derivar o diretório do projeto a partir do caminho, e SHALL escolher a sessão modificada mais recentemente.

#### Scenario: Resolve pelo diretório corrente

- **WHEN** o usuário inicia o observador sem argumentos, dentro de um diretório que tem sessões gravadas
- **THEN** o observador passa a acompanhar a sessão desse projeto com a modificação mais recente e exibe qual sessão escolheu

#### Scenario: Identificador de sessão explícito

- **WHEN** o usuário informa um identificador de sessão
- **THEN** o observador acompanha exatamente essa sessão, mesmo que não seja a mais recente nem a do diretório corrente

#### Scenario: Nenhuma sessão encontrada

- **WHEN** não existe transcript para o alvo resolvido
- **THEN** o observador informa, em texto legível, que não há sessão para observar, indica onde procurou, e encerra com código de saída diferente de zero

#### Scenario: Alvo explícito inexistente

- **WHEN** o usuário informa um arquivo, identificador ou diretório que não existe
- **THEN** o observador relata o alvo inválido e encerra com código de saída diferente de zero, sem cair para outra sessão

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

O sistema SHALL traduzir cada linha reconhecida do transcript num evento de um vocabulário próprio, que no mínimo cobre: início de sessão, prompt do usuário, turno do assistente, início de uso de ferramenta, resultado de ferramenta, início de sub-agente, fim de sub-agente, e fim de turno.

Nenhum consumidor do fluxo de eventos SHALL depender da forma bruta das linhas do transcript.

#### Scenario: Linha de tipo desconhecido

- **WHEN** o transcript contém uma linha de um tipo que o observador não reconhece
- **THEN** a linha é ignorada sem erro, sem interromper a leitura, e é contabilizada num contador de linhas não reconhecidas

#### Scenario: Linha malformada

- **WHEN** uma linha do transcript não é JSON válido ou não tem os campos esperados para o seu tipo
- **THEN** o observador a descarta, segue lendo as linhas seguintes, e registra a ocorrência

#### Scenario: Campo esperado ausente

- **WHEN** um evento reconhecido não traz um campo opcional (por exemplo o nível de esforço ou o modelo advisor)
- **THEN** o evento é emitido com esse dado marcado como ausente, e nunca com um valor inventado

### Requirement: Sub-agentes como nós observáveis

O sistema SHALL detectar os sub-agentes da sessão observada a partir dos transcripts de sub-agente e dos metadados que os acompanham, e SHALL expor para cada um: identificador, tipo do agente, descrição da tarefa, modelo, profundidade, instante de início, estado (em execução ou concluído) e volume de atividade observada.

Sub-agentes que surgirem durante a observação SHALL aparecer sem reinício do observador.

#### Scenario: Sub-agente novo durante a sessão

- **WHEN** a sessão observada dispara um sub-agente
- **THEN** em até um segundo o sub-agente aparece no estado da sessão, com tipo, descrição e modelo, no estado "em execução"

#### Scenario: Sub-agente conclui

- **WHEN** o sub-agente termina
- **THEN** o estado dele passa a "concluído" e seu volume de atividade para de crescer

#### Scenario: Metadados ainda não gravados

- **WHEN** o transcript de um sub-agente já existe mas seus metadados ainda não
- **THEN** o sub-agente aparece com identificador e estado "em execução", com os campos ainda desconhecidos marcados como ausentes, e é completado quando os metadados aparecem

### Requirement: Estado derivado da sessão

O sistema SHALL manter, a partir do fluxo de eventos, um estado consultável da sessão contendo no mínimo: identificador da sessão, diretório de trabalho, ramo git quando houver, modelo e nível de esforço do turno mais recente, modelo advisor quando houver, se a sessão está ocupada ou ociosa, totais acumulados de tokens, contagem de sub-agentes em execução e concluídos, e as entradas de log mais recentes.

O sistema SHALL NOT apresentar como progresso qualquer número que o Claude Code não forneça; medidas derivadas pelo próprio observador SHALL ser identificadas como atividade, não como progresso.

#### Scenario: Turno em andamento

- **WHEN** o último evento é um turno do assistente ou um uso de ferramenta sem resultado correspondente
- **THEN** o estado da sessão é "ocupada"

#### Scenario: Sessão ociosa

- **WHEN** o último evento é um fim de turno e nenhum evento novo chega dentro do intervalo de ociosidade
- **THEN** o estado da sessão é "ociosa"

#### Scenario: Progresso não disponível

- **WHEN** um consumidor pede o progresso de um sub-agente
- **THEN** o estado expõe apenas volume de atividade e tempo decorrido, e nenhuma fração de conclusão

### Requirement: Observação sem efeito colateral

O sistema SHALL abrir todos os arquivos de sessão somente para leitura, SHALL NOT criar, alterar, mover ou remover qualquer arquivo sob o diretório de dados do Claude Code, e SHALL NOT realizar qualquer acesso de rede.

#### Scenario: Diretório de dados intacto

- **WHEN** o observador roda durante uma sessão inteira
- **THEN** nenhum arquivo sob o diretório de dados do Claude Code é criado, modificado ou removido pelo observador

#### Scenario: Transcript sem permissão de leitura

- **WHEN** o transcript alvo não pode ser lido por falta de permissão
- **THEN** o observador relata o erro de forma legível e encerra com código de saída diferente de zero, sem tentar alterar permissões
