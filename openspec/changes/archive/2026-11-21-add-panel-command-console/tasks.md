## 1. Nome da cor no domínio

- [x] 1.1 Em `domain/src/event.rs`, acrescentar `SessionColor::NAMES` e `name()`. Verificar com teste de ida e volta: todo nome da lista vira variante conhecida e volta ao mesmo nome, e toda variante conhecida tem o nome dentro da lista, na ordem do enum (um `match` exaustivo quebra a compilação se uma variante nova ficar de fora).

## 2. Console puro

- [x] 2.1 Criar `app/src/tui/console.rs` com o redutor puro `step(console, tecla, ctrl)`: abrir, digitar, apagar por **grapheme**, fechar e executar. `Ctrl+C` sai de dentro do console; `Esc`, `Enter` com linha vazia e `Backspace` com linha vazia fecham; teto de 80 graphemes na entrada; qualquer tecla digitada limpa a mensagem da tentativa anterior. Verificar com teste de cada tecla de fechamento, do teto, e de apagar caractere multi-byte.
- [x] 2.2 Parsing de `color`: nome válido, `default`, `auto`, sem argumento, nome recusado e comando desconhecido. A recusa mantém o console aberto **com o texto digitado preservado**, para o usuário corrigir em vez de redigitar. Um nome fora da lista é recusado aqui e SHALL NOT virar `Unknown` — `Unknown` existe para o que o transcript trouxe, não para erro de digitação. Verificar com tabela de entrada e efeito, e com teste de que a lista de nomes da mensagem de uso vem de `SessionColor::NAMES`, não de literal copiado.

## 3. Teclado e terminal

- [x] 3.1 Em `app/src/tui/keys.rs`, acrescentar `/` (`Action::OpenConsole`), `Key::Enter`, `Key::Backspace` e a linha na ajuda. Verificar com o teste que amarra ajuda e redutor, e ajustando o teste de texto livre para pular `/` sem afrouxar o que ele garante.
- [x] 3.2 Em `app/src/tui/terminal.rs`, traduzir `KeyCode::Enter` e `KeyCode::Backspace`. Verificar com teste de unidade da tradução.

## 4. Cor efetiva e desenho

- [x] 4.1 Em `app/src/tui/layout.rs`, levar a cor efetiva ao instantâneo com a precedência em **um único lugar** (`with_color_override`, documentando que `Some(Default)` é escolha de voltar ao tema e não é o mesmo que `None`, que é seguir o transcript) e resolver `Role::Border` por ela via `Snapshot::color(role)`: moldura externa, régua do log e barra de rolagem acompanham juntas, para não ficar régua verde dentro de moldura rosa. Verificar com teste sobre o quadro **renderizado** (não só a struct): moldura e régua mudam juntas, e a precedência console > transcript > tema.
- [x] 4.2 Desenhar a linha do console sobre a linha da barra de status e o campo de cor na barra (` │ color <nome>`, com sufixo ` (theme)` quando o painel não pinta aquele nome, porque dizer só o nome seria mentir sobre o que está na tela). O campo só existe quando há cor em efeito, então o caso comum não paga largura. Verificar com teste de que as cinco alturas não mudam ao abrir e fechar o console, e com teste de que o campo só aparece quando há cor.

## 5. Laço

- [x] 5.1 Em `app/src/tui/event_loop.rs`, rotear a entrada para o console quando aberto (mouse e redimensionamento seguem o caminho de hoje, para a divisória continuar funcionando), aplicar a sobreposição e sair por `Ctrl+C` pelo **mesmo** caminho de saída de `Action::Quit`, com uma contabilidade de regime só. Verificar com testes do laço: `q` com o console aberto não sai, `Ctrl+C` sai, digitar redesenha.

## 6. Fechamento

- [x] 6.1 Atualizar a tabela de teclas do `README.md` com `/` e o parágrafo do console.
- [x] 6.2 Verificação em terminal real (pty), com o binário `--release`: `/` abre a linha de comando, `q` com ela aberta digita um `q` em vez de sair, e `color pink` fecha o console, pinta a moldura em `rgb(196,102,134)` e faz a barra de status dizer `color pink`. Verificar com a tela capturada registrada.
- [x] 6.3 Verificação final: `cargo test --workspace` (34 seções, 343 passaram, 1 ignorado), `./scripts/lint.sh` limpo, `cargo fmt --all --check` limpo e `openspec validate add-panel-command-console --strict` válido.
