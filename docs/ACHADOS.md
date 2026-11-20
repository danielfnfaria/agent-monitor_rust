# Achados: os bugs que a implementação em Python cometeu

Cada item abaixo foi um defeito **real**, encontrado em revisão de código ou usando o
painel de verdade. Todos passaram despercebidos por uma suíte verde — por isso cada um
vem com o teste que o pega.

Um port não herda o código, mas herda as armadilhas. Esta é a lista delas.

---

## Modelo de dados e leitura

### 1. `finished` ausente tratado como estado indeterminado
**Sintoma**: `ativos 0 · desconhecidos 2` com dois agentes demonstravelmente rodando.
**Causa**: a chave só é escrita quando o agente termina. Ver `PLATAFORMA.md`, armadilha nº 1.
**Teste**: meta sem `finished` com transcript escrito agora ⇒ em execução; com transcript
parado há mais que o intervalo ⇒ desconhecido.

### 2. Agente retomado preso em "concluído"
**Sintoma**: agente trabalhando não aparece na árvore.
**Causa**: o observador parava de reler o `meta.json` depois da primeira conclusão, e o
estado proibia reabrir um nó terminal. Ao retomar, o Claude Code reescreve o meta **sem**
a marca de conclusão.
**Teste**: aplicar meta com `finished: true`, depois meta sem a chave ⇒ nó volta a em
execução, com `finished_at` limpo.

### 3. Agente virando dois nós, um deles fantasma permanente
**Sintoma**: contagem de ativos dobrada; um nó "em execução" que nunca sai.
**Causa**: um `meta.json` sem `toolUseId` criava nó chaveado pelo próprio id do agente; o
evento da chamada `Agent` não casava com ele e criava um segundo. O nó extra ficava sem
identificador de agente, então o sinal de vida nunca o encontrava e ele não tinha caminho
para sair de "em execução".
**Teste**: aplicar o meta **antes** do evento de criação ⇒ um nó só; e todo nó precisa ter
caminho para virar concluído ou desconhecido.

### 4. Timestamp sem fuso derrubando a aplicação
**Sintoma**: `TypeError` ao comparar datas, com a TUI caindo.
**Causa**: data lida do transcript sem fuso comparada com "agora" com fuso.
**Teste**: linha com timestamp sem fuso não quebra nenhuma comparação.

### 5. Silêncio confundido com ociosidade
**Sintoma**: sessão marcada como ociosa enquanto o modelo pensava.
**Causa**: regra "N segundos sem evento ⇒ ociosa", com N curto. Ver `PLATAFORMA.md`,
armadilha nº 3.
**Teste**: turno aberto, 90 s de silêncio ⇒ continua ocupada; fim de turno ⇒ ociosa.

### 6. Prompt do usuário *fechando* o turno
**Sintoma**: a sessão aparecia ociosa logo depois de você enviar uma mensagem.
**Causa**: o prompt era tratado como "não é turno do assistente".
**Teste**: prompt do usuário ⇒ sessão ocupada.

---

## Log

### 7. Duas fontes, ordem errada
**Sintoma**: o histórico dos sub-agentes aparecia todo depois do da sessão principal.
**Causa**: entradas anexadas na ordem de **leitura**, não de carimbo de hora.
**Teste**: eventos intercalados de dois transcripts ⇒ log em ordem cronológica, com o teto
de entradas respeitado.

### 8. Entrada atrasada que nunca aparece na tela
**Sintoma**: a entrada existe no estado e não é desenhada.
**Causa**: a assinatura que decide se o painel mudou era `(quantidade, última entrada)`,
que **não muda** quando o log está cheio e a inserção acontece no meio.
**Teste**: log cheio, inserção fora de ordem ⇒ painel redesenha.

### 9. Vazamento de conteúdo
Nunca aconteceu, mas é a regra que evitou: prompts e resultados de ferramenta entram no
log como **resumo de uma linha**, com o tamanho omitido indicado. A tela pode acabar numa
gravação ou num compartilhamento.

---

## Interface

### 10. Degradação escolhida por estimativa que discorda do desenho
**Sintoma**: nós ainda em tamanho cheio **e** `+4 ativos não exibidos` ao mesmo tempo.
**Causa**: a etapa de degradação era escolhida por uma conta de altura; o posicionamento
depois escondia agentes mesmo assim, e ninguém reconciliava.
**Correção**: posicione de verdade cada etapa candidata e **conte os ocultos**. Vale a
etapa que esconde menos; no empate, a menos degradada.

### 11. Esconder componente com espaço livre na tela
**Sintoma**: `+3 ativos não exibidos` com 4 linhas em branco embaixo.
**Causa**: o corte derrubava o galho inteiro do irmão seguinte em vez de encaixar os nós
que ainda cabiam.
**Teste** (propriedade, vale para qualquer layout): se algum componente está oculto, então
**não há espaço para mais um** — nunca linhas livres com algo escondido.

### 12. Largura medida em caracteres, não em células
**Sintoma**: emoji e CJK estouram a borda da caixa.
**Causa**: `len()` em vez da largura de célula do terminal.
**Cuidado de desempenho**: medir célula a célula custa caro (ver `DESEMPENHO.md`). O
caminho é um atalho para texto ASCII, que é quase tudo.

### 13. Conteúdo do cartão cortado quando o título quebra
**Sintoma**: estado e medidor sumiam dos cartões cujo título ocupava duas linhas.
**Causa**: altura do bloco calculada sem contar a quebra do título.
**Teste**: descrição de 60+ caracteres e modelo de nome longo ⇒ todas as informações do
cartão continuam presentes.

### 14. Temporizador disparando depois do desmonte da tela
**Sintoma**: falha intermitente em ~12% das execuções; na vida real, exceção ao sair.
**Causa**: o tique continuava consultando widgets já removidos.
**Correção**: pare o temporizador no desmonte e saia cedo do tique quando a aplicação
estiver encerrando. Depois: **0 falhas em 40 execuções**.

### 15. Cor com vocabulário trocado entre bibliotecas
**Sintoma**: a aplicação **caía na inicialização** com um valor que a validação tinha
aceitado.
**Causa**: no stack Python havia dois vocabulários de cor — o da renderização (`magenta`,
`bright_black`, `default`) e o do CSS (`ansi_magenta`…) — e a validação usava um enquanto
o desenho usava o outro.
**Lição para o port**: se a TUI escolhida tiver mais de uma forma de nomear cor, **valide
no mesmo vocabulário em que vai desenhar**, e teste com nome em maiúscula (`"Red"`), com
espaços (`" blue "`) e com hexadecimal curto (`#fff`).

### 16. A cor sozinha carregando informação
Regra que a spec impõe: tudo que a cor comunica precisa existir **também em texto**. A
única exceção permitida é o último degrau de degradação, em que cada agente vira uma marca
— e ali a identificação continua disponível no log e as contagens no rodapé.

---

## Processo

### 17. Verificação de não interferência sobre diretório ao vivo
Comparar a árvore de `~/.claude` antes e depois **de uma sessão ativa** sempre acusa
diferença, porque o próprio Claude Code está escrevendo. A verificação tem de rodar sobre
uma **cópia estática**.

### 18. Captura headless não prova aparência em terminal claro
A exportação de imagem de uma TUI resolve as cores ANSI com a paleta da própria
biblioteca, não com a do emulador. Herança de tema **só se verifica rodando num terminal
real** — foi a única tarefa do projeto que ficou em aberto por isso.

### 19. Sem commit, nada é demonstrável
Vários testes de regressão não puderam ser provados como "falhavam antes" porque o
projeto não tinha nenhum commit para comparar. Comece o port com um commit de linha de
base.
