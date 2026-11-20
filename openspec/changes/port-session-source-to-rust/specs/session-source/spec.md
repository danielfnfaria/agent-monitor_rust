## MODIFIED Requirements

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
