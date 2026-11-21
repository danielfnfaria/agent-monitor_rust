# session-source Specification

## Purpose

Descobre qual sessão do Claude Code observar, lê os transcripts dessa sessão e dos seus sub-agentes enquanto são escritos, e expõe um fluxo de eventos estável mais o estado derivado da sessão, isolando o resto do sistema do formato interno e instável desses arquivos.

## Requirements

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

O sistema SHALL detectar os sub-agentes da sessão observada a partir dos transcripts de sub-agente e dos metadados que os acompanham, e SHALL expor para cada um: identificador, tipo do agente, descrição da tarefa, modelo, profundidade, identificador do agente que o disparou, instante de início, estado e volume de atividade observada.

O estado de um sub-agente SHALL ser um de quatro valores: **em execução**, **concluído**, **interrompido** (quando os metadados indicam interrupção pelo usuário) e **desconhecido**.

Os metadados do Claude Code só registram a conclusão **depois** que o agente termina: enquanto ele roda, o campo de conclusão não existe. Portanto a ausência desse campo SHALL ser lida como agente **em execução**, e não como estado indeterminado.

O **sinal de vida** de um sub-agente SHALL ser o mais recente entre o instante da última escrita no transcript dele e o instante da última escrita nos metadados dele. A reescrita dos metadados é, em si, sinal de vida: o Claude Code reescreve os metadados sem o campo de conclusão quando retoma um agente, antes de ele voltar a escrever no transcript.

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

#### Scenario: Interrompido pelo usuário

- **WHEN** os metadados do sub-agente indicam que ele foi interrompido
- **THEN** o estado exposto é "interrompido", distinto de "concluído"

#### Scenario: Agente ainda rodando

- **WHEN** os metadados do sub-agente não registram conclusão e o sinal de vida dele (a escrita mais recente entre transcript e metadados) está dentro do intervalo de obsolescência
- **THEN** o estado exposto é "em execução", e o agente é contado como ativo

#### Scenario: Agente sem sinal de vida

- **WHEN** os metadados do sub-agente não registram conclusão e nem o transcript nem os metadados dele recebem escrita há mais que o intervalo de obsolescência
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

O sistema SHALL abrir todos os arquivos de sessão somente para leitura, SHALL NOT criar, alterar, mover ou remover qualquer arquivo sob o diretório de dados do Claude Code, e SHALL NOT realizar qualquer acesso de rede.

#### Scenario: Diretório de dados intacto

- **WHEN** o observador roda durante uma sessão inteira
- **THEN** nenhum arquivo sob o diretório de dados do Claude Code é criado, modificado ou removido pelo observador

#### Scenario: Transcript sem permissão de leitura

- **WHEN** o transcript alvo não pode ser lido por falta de permissão
- **THEN** o observador relata o erro de forma legível e encerra com código de saída diferente de zero, sem tentar alterar permissões
