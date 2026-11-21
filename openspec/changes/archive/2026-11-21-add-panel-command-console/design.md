## Context

O painel já lê o evento `agent-color` que o `/color` do Claude Code grava no transcript e
guarda a cor em `SessionState::session_color()`, last-wins. A cor nunca chegava à tela: a
moldura era pintada com `theme.border`. A paleta RGB do Claude Code já estava em
`theme::outline_color`, sem ninguém chamando.

O painel é **somente leitura** e a spec dizia, sem qualificação, que ele não oferece campo de
entrada. Um console de comandos obriga a distinguir duas coisas que até aqui eram a mesma:
entrada que comanda **a sessão observada** (proibida, e continua proibida) e entrada que
comanda **o painel**.

## Goals / Non-Goals

**Goals**

- Uma tecla abre uma linha de comando do painel, e o primeiro comando troca a cor da moldura.
- O painel respeita a cor que a sessão observada escolheu, sem o usuário pedir nada.
- O usuário pode sobrepor essa cor, e pode desfazer a sobreposição.
- A cor em efeito é legível em texto.

**Non-Goals**

- Persistir a cor: ela vale para a execução corrente e não vira chave de configuração.
- Enviar qualquer coisa à sessão observada — texto, comando ou sinal.
- Outros comandos além de `color`. O console é a moldura do próximo comando, não um shell.
- Histórico de comandos, completar com Tab, cursor que anda pela linha.

## Decisions

### D-a. O console ocupa a linha da barra de status

Enquanto aberto, o console **substitui** a linha da barra de status; não cria linha. Criar uma
linha reabriria a disputa vertical (11.1) e a degradação por posicionamento real, e um console
modal e passageiro não justifica mexer na geometria de todas as regiões. As linhas de aviso de
configuração e de falha, acima da barra, continuam intocadas — é delas que vêm os erros.

Consequência aceita: a barra de status desaparece enquanto se digita. É o comportamento da
linha de comando do `vim`, e o console fecha em uma tecla.

### D-b. A precedência mora em um lugar só

`Snapshot::with_color_override` é o único ponto que decide entre a escolha do console e a do
transcript. `Some(cor)` sobrepõe; `None` segue o transcript. Em particular
`Some(SessionColor::Default)` — "quero o tema" — **não** é o mesmo que `None` — "quero o que a
sessão escolher". Confundir os dois tornaria a escolha do usuário indistinguível de não ter
escolhido.

### D-c. Tudo que é `Role::Border` acompanha

A cor da sessão resolve o papel `Role::Border` inteiro, por `Snapshot::color(role)`: moldura
externa, régua pontilhada do log e barra de rolagem. Pintar só a moldura externa deixaria uma
régua verde dentro de uma moldura rosa — o usuário leria isso como defeito, e estaria certo.
Nenhum outro papel muda: família de modelo, execução, erro e esforço continuam vindo do tema.

### D-d. `color auto` existe porque a escolha tem de ser reversível

Sem `auto`, sobrepor a cor seria irreversível até reiniciar o painel. `auto` limpa a
sobreposição e a moldura volta a seguir o transcript. É o inverso de `D-b`: `default` escolhe o
tema, `auto` escolhe não escolher.

### D-e. Nome recusado no console, `Unknown` só do transcript

`SessionColor::Unknown` existe para preservar o que a sessão observada gravou e o painel não
conhece — nunca vira outra cor, e a moldura fica no tema. Um nome digitado errado no console é
**recusado**: o console fica aberto, com a mensagem e com o texto preservado para corrigir.
Aceitar o erro de digitação como `Unknown` esconderia o erro atrás de um comportamento válido.

### D-f. A cor em texto na barra de status

Cor não é portador único de informação (achado 16). A barra ganha ` │ color <nome>`, e
` │ color <nome> (theme)` quando o painel não pinta aquele nome — dizer só o nome seria mentir
sobre o que está na tela. O campo só existe quando há cor em efeito: sem `/color` em lugar
nenhum, não custa uma coluna.

### D-g. Com o console aberto não há atalho

A tecla digitada vira texto: `q` digita um `q`. A exceção é `Ctrl+C`, que sai de dentro do
console pelo **mesmo** caminho de saída do atalho, com uma contabilidade de regime só. Mouse e
redimensionamento seguem o caminho normal, então a divisória continua funcionando com o
console aberto.

### Divisão de implementação

`console.rs` é puro (sem terminal, sem relógio, sem `crossterm`), como `divider.rs` e
`keys.rs`: `step(console, tecla, ctrl) -> (console, efeito)`. O laço só roteia e aplica o
efeito. O parsing do comando e o desenho da linha ficam em lados diferentes — o console não
sabe desenhar, o layout não sabe parsear.

## Risks / Trade-offs

- **Prender o usuário no console** é o risco real: uma linha de comando que engole o `q` e não
  tem saída óbvia. Mitigado por quatro saídas (`Esc`, `Enter` vazio, `Backspace` vazio,
  `Ctrl+C`) e pela linha na ajuda do `?`.
- **Perder a barra de status enquanto digita** (D-a): aceito, em troca de não mexer na
  geometria.
- **A entrada cresce sem limite** se uma tecla ficar presa: teto de 80 graphemes.
- **Apagar por byte** quebraria caractere multi-byte: o `Backspace` apaga por grapheme, como o
  resto do painel mede.

## Open Questions

Nenhuma. As duas decisões que eram do usuário — seguir o transcript, sobrepor pelo console, ou
as duas; e a paleta em RGB — foram respondidas: **as duas fontes**, com o console sobrepondo, e
os valores RGB do Claude Code.
