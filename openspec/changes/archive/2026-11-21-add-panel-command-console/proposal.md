## Why

O Claude Code grava no transcript a cor que o usuário escolheu com `/color`
(`{"type":"agent-color","agentColor":"<cor>"}`). O painel lê esse evento, guarda a cor no
estado e **não a usa**: desenha a moldura no verde do tema. Observar a sessão e pintar a
moldura de outra cor é inconsistência visível. Fora isso, não existe caminho para o usuário
trocar a cor do painel sem editar configuração e reiniciar.

## What Changes

- A tecla `/` SHALL abrir um **console de comandos do painel**, na linha da barra de status.
- Primeiro e único comando: `color`. `color <nome>` troca a cor da moldura; `color default`
  volta à cor do tema; `color auto` desfaz a escolha e volta a seguir o transcript.
- **Duas fontes, com precedência**: por padrão a moldura segue a cor que o `/color` gravou no
  transcript; a escolha feita no console do painel sobrepõe, só na execução corrente.
- A paleta é a do Claude Code, em RGB: `red #DC2626`, `blue #6A9BCC`, `green #16A34A`,
  `yellow #CA8A04`, `purple #827DBD`, `orange #D97757`, `pink #C46686`, `cyan #0891B2`.
- Um nome fora da lista é **recusado** no console, com mensagem, e não troca a cor. Um nome
  desconhecido vindo do transcript não é erro: a moldura fica na cor do tema.
- A cor em efeito SHALL aparecer **em texto** na barra de status, porque cor não é portador
  único de informação.
- Enquanto o console está aberto não há atalho: `q` digita um `q`. `Ctrl+C` sai sempre.
- O console **ocupa a linha da barra de status** enquanto está aberto: nenhuma região muda de
  altura e a disputa vertical não é reaberta.
- **Fora de escopo**: persistir a cor escolhida (vale só para a execução); qualquer forma de
  enviar algo à sessão observada; outros comandos além de `color`.

## Capabilities

### New Capabilities

Nenhuma.

### Modified Capabilities

- `observer-tui`: adiciona "Console de comandos do painel" e "Cor da moldura segundo a cor da
  sessão"; modifica "Atalhos de teclado" (`/`), "Rodapé com barra de status" (o console ocupa
  a linha da barra, o campo da cor, e o `SHALL NOT` de campo de entrada passa a ser
  qualificado) e "Tema aplicado à interface" (a única exceção em que uma cor não vem do tema).

## Impact

- `domain/src/event.rs`: `SessionColor::NAMES` e `name()` para exibição. Nada mais no domínio.
- `app/src/tui/console.rs` (novo): redutor puro do console e o parsing de `color`.
- `app/src/tui/keys.rs`: `/`, as teclas `Enter` e `Backspace`, e a linha na ajuda.
- `app/src/tui/layout.rs`: cor efetiva no instantâneo, `Role::Border` resolvido por ela, linha
  do console no rodapé e o campo de cor na barra de status.
- `app/src/tui/event_loop.rs`: roteamento da entrada com o console aberto e a sobreposição.
- `app/src/tui/terminal.rs`: tradução de `Enter` e `Backspace`.
- Sem dependência nova e sem chave de configuração nova.
- Risco principal: o console aberto engolir a saída e prender o usuário — por isso `Ctrl+C`
  sai de dentro dele, e `Esc`, `Enter` vazio e `Backspace` vazio fecham.
