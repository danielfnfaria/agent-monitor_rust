## Context

Ver `proposal.md` para a motivação. Hoje a altura do grafo é uma função pura de estado e área (D4 de `add-observer-tui-rust`); a degradação da árvore usa posicionamento real e nunca estimativa (D6, achado 10); o desenho segue a taxa de quadros declarada (D3) e só ocorre quando algo mudou (D2). A restauração do terminal em toda saída vive em `app/src/tui/terminal.rs` e é testada por `app/tests/tui_binary_pty.rs`. A régua pontilhada é a tarefa 18.3 daquela change.

## Goals / Non-Goals

**Goals:**
- Ajustar a divisória por mouse e por teclado, sem custo perceptível de CPU.
- Nunca deixar o terminal com a captura de mouse ligada.

**Non-Goals:**
- Persistir a posição (nem em `config.toml`): vale só para a execução atual.
- Redimensionar por proporção, ajustar larguras ou outras regiões.

## Decisions

### D-a. Captura de mouse presa ao ciclo de vida do terminal
Ligada junto com a tela alternativa e o modo raw, e desligada pelo mesmo caminho de restauração que já cobre `q`, Ctrl-C como tecla, SIGINT/SIGTERM e pânico. Não há segundo ponto de restauração. O teste de PTY existente ganha a verificação de que a sequência de desligar a captura sai em cada um desses caminhos. *Alternativa*: não capturar mouse e só usar teclado; rejeitada, o pedido é arrastar.

### D-b. Arrastar muda a altura do grafo
O estado guarda a **altura escolhida do grafo**; o log fica com o resto. Um arrasto que começa na linha da divisória e se move para cima ou para baixo define a nova altura a partir da linha do cursor. Ambas as regiões têm altura mínima e o valor é reapertado (clamp) entre elas. Mínimo do log: o piso de quatro linhas já especificado. Mínimo do grafo: constante única em `divider.rs`, suficiente para a raiz e o indicador de agentes ocultos (valor em Open Questions).

### D-c. Altura absoluta, lembrada, reapertada
O valor **escolhido** é guardado sem alteração; o valor **efetivo** é derivado dele a cada quadro por clamp contra os mínimos da área atual. Assim encolher a janela aperta o efetivo e voltar ao tamanho restaura o escolhido. Não é proporcional. *Alternativa*: guardar a fração da tela; rejeitada, muda a altura do grafo a cada redimensionamento sem o usuário pedir.

### D-d. Teclado
Há atalho para subir e para descer a divisória em passos de linha, que passa pelo mesmo clamp e pelo mesmo estado do mouse. Entra na lista única de atalhos de `keys.rs`, que alimenta a ajuda, e portanto o teste existente que prende ajuda e redutor também o cobre.

### D-e. Coalescência de arrasto
Eventos de arrasto chegam em rajada. O laço guarda só o último ponto e marca a visão como suja; o redesenho acontece no máximo uma vez por quadro, dentro da taxa já declarada. Nada de desenho por evento. Sem arrasto e sem mudança, continua zero redesenho. *Alternativa*: desenhar a cada evento; rejeitada, fura o orçamento de CPU do projeto.

### D-f. Sem persistência
Estado só em memória. Nenhuma chave nova de configuração.

### D-g. Posicionamento real
A altura efetiva do grafo entra no layout como entrada. Quantos nós cabem é decidido pelo posicionador existente (etapas candidatas, posicionando de fato), e o indicador de agentes ocultos vem desse resultado. Nenhuma conta nova de capacidade. Quando a altura escolhida é menor que a necessária, a árvore degrada pelos degraus já especificados; a prioridade da árvore sobre o log vale para a altura **automática**, e a escolha explícita do usuário prevalece sobre ela.

### Divisão de implementação
`terminal.rs` + `tui_binary_pty.rs` (captura); `divider.rs` (geometria pura e clamp), `event_loop.rs` (mouse, coalescência), `keys.rs` (teclado); integração em `layout.rs` como tarefa separada.

## Risks / Trade-offs

- [Captura de mouse vazada deixa o terminal imprimindo escape a cada movimento] → restauração única, testada por PTY em todas as saídas, incluindo pânico e sinais.
- [Rajada de arrasto estoura a taxa de quadros] → coalescência (D-e), verificada contando desenhos por segundo durante um arrasto simulado.
- [Usuário esconde o grafo ou o log por engano] → mínimos nas duas regiões e atalho de teclado simétrico.
- [Terminais sem suporte a mouse] → o teclado continua completo (D-d).
- [Escolha do usuário pode deixar agentes ocultos] → o indicador de ocultos continua presente, por posicionamento real.

## Open Questions

- Valor numérico do mínimo de altura do grafo e teclas do atalho: definidos na implementação (`divider.rs`, `keys.rs`), sem afetar spec nem tarefas.
