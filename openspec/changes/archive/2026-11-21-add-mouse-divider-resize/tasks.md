## 1. Captura de mouse no ciclo de vida do terminal

- [x] 1.1 Ligar a captura de mouse na entrada e desligá-la no mesmo caminho de restauração de `app/src/tui/terminal.rs`, cobrindo `q`, Ctrl-C como tecla, SIGINT/SIGTERM e pânico. Verificar com teste de unidade da sequência de entrada e saída.
- [x] 1.2 Estender `app/tests/tui_binary_pty.rs` para afirmar que a sequência de desligar a captura sai em cada uma das saídas da 1.1. Verificar com `cargo test --test tui_binario_pty` passando.

## 2. Geometria da divisória

- [x] 2.1 Criar `app/src/tui/divider.rs` com a geometria pura: altura escolhida, altura efetiva por clamp contra os mínimos (três linhas para o grafo e três para o log) e conversão de linha do cursor em altura. Verificar com testes de arrastar para cima, para baixo, os dois limites e valores degenerados de área.
- [x] 2.2 Garantir que a altura escolhida é guardada intacta e a efetiva derivada por quadro. Verificar com teste de encolher e voltar o terminal que recupera o valor escolhido, e com teste de que não há proporcionalidade.

## 3. Laço e atalhos

- [x] 3.1 Em `app/src/tui/event_loop.rs`, tratar eventos de mouse (início, arrasto, fim) e coalescê-los em no máximo um redesenho por quadro. Verificar com teste que injeta uma rajada de arrasto e conta um único desenho no quadro.
- [x] 3.2 Em `app/src/tui/keys.rs`, adicionar atalhos de subir e descer a divisória e a linha correspondente na ajuda. Verificar com o teste que prende ajuda e redutor e com teste dos limites pelo teclado.

## 4. Integração

- [x] 4.1 Em `app/src/tui/layout.rs`, receber a altura efetiva do grafo e entregá-la ao posicionador existente, sem estimativa de capacidade, e desenhar a divisória na altura resultante. Verificar com teste de que a nova altura muda quantos nós cabem e o indicador de ocultos, e com os testes de degradação existentes inalterados.
- [x] 4.2 Verificação final: `cargo test --workspace`, `cargo clippy --workspace` e `openspec validate add-mouse-divider-resize --strict`; conferir que `domain/` não importa ratatui nem crossterm e que não há chave nova de configuração.
