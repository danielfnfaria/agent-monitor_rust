## Why

Em tela grande, a altura do grafo é calculada e o log fica com o resto; o usuário não tem como dar mais espaço a um ou a outro. A divisória (régua pontilhada, tarefa 18.3 de `add-observer-tui-rust`) já separa as duas regiões e é o ponto natural para ajustar essa proporção arrastando-a com o mouse.

## What Changes

- A divisória entre o grafo e o log passa a poder ser **arrastada com o mouse**, para cima ou para baixo. Arrastar muda a altura do grafo; o log fica com o resto.
- As duas regiões têm **altura mínima**; a divisória não passa dela. O mínimo do log continua sendo o piso de quatro linhas já especificado.
- **Equivalente de teclado** para mover a divisória: o mouse não é o único caminho. O atalho entra na ajuda.
- No **redimensionamento do terminal**, o grafo mantém a altura absoluta escolhida, apenas reapertada contra os novos mínimos. A altura escolhida é lembrada: encolher a janela e voltar ao tamanho original restaura o ajuste.
- A **captura de mouse** é ligada só enquanto o painel roda e desligada em toda saída (`q`, Ctrl-C como tecla, SIGINT/SIGTERM externos, pânico), dentro da garantia de restauração do terminal que já existe.
- Eventos de arrasto são **coalescidos**: no máximo um redesenho por quadro, sem furar a taxa de quadros declarada.
- A degradação da árvore continua por **posicionamento real** (achado 10): a nova altura do grafo passa pelo posicionador existente.
- **Fora de escopo**: persistir a posição da divisória. Ela vale só para a execução atual e não vira chave de configuração.

## Capabilities

### New Capabilities

Nenhuma.

### Modified Capabilities

- `observer-tui`: modifica "Composição da tela" (a divisória passa a ser região explícita), "Atalhos de teclado" (atalho de mover a divisória) e "Comportamento em terminal pequeno" (altura escolhida pelo usuário, mínimos e redimensionamento); adiciona "Divisória ajustável pelo usuário" (arrasto, teclado, coalescência e restauração do terminal).

## Impact

- `app/src/tui/terminal.rs` e `app/tests/tui_binary_pty.rs`: ciclo de vida da captura de mouse e teste de restauração em todas as saídas.
- `app/src/tui/divider.rs` (novo): geometria pura e clamp. `app/src/tui/event_loop.rs`: eventos de mouse e coalescência. `app/src/tui/keys.rs`: atalho de teclado e linha na ajuda.
- `app/src/tui/layout.rs`: integração da altura escolhida ao layout (tarefa pendente de integração).
- `domain/` não muda. Sem dependência nova; nenhuma chave de configuração nova.
- Risco principal: vazar a captura de mouse deixa o terminal cuspindo escape a cada movimento.
