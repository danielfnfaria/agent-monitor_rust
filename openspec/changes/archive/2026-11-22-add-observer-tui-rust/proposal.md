## Why

A change `port-session-source-to-rust` entregou a camada de dados: descoberta da sessão,
leitura incremental, tradução, estado derivado dos agentes, árvore, tokens e log — tudo
verificado contra os 28 cenários de `session-source`, e medido em **0,41% de um núcleo**
observando uma sessão real, contra 0,87% do Python.

Só que ela não desenha nada. Hoje o binário imprime uma linha de texto por rodada, e quem
roda `./app` sem argumento leva uma linha só. **O projeto existe para ser um painel**, e as
specs da tela estão escritas e validadas desde antes do port: `observer-tui` (33 cenários) e
`theme-config` (10). Esta change as implementa.

É também aqui que o orçamento de desempenho fecha. No projeto Python, **~10 dos ~11 pontos
de CPU estavam na renderização**, não na leitura — o alvo de **< 3% para a aplicação inteira**
só pode ser verificado quando existir o que renderizar.

## What Changes

- **TUI em `ratatui` + `crossterm`**, num crate ou módulo do `app/`; o `domain/` continua
  puro, sem conhecer terminal.
- **Composição da tela**: nó da sessão principal, árvore de agentes em execução, painel de
  log e rodapé com barra de status.
- **Árvore horizontal** com uma coluna por nível de delegação, conectores, nó de passagem
  para ancestral encerrado, e a **degradação por etapas** — reduzir o nó, depois reduzir a
  marca, e só então esconder agente.
- **Tema resolvido da configuração**, com o padrão herdado do terminal; `theme-config`
  define onde o arquivo mora e que um arquivo errado nunca derruba a observação.
- **Desenho sob demanda**: `draw` quando o estado mudou ou quando a animação pede quadro.
  Com a sessão ociosa a indicação é estática, então o painel parado desenha quase nada.
- **Medição de CPU na própria barra de título**, com o mesmo método já implementado
  (`libc::getrusage`), para o custo ficar à vista durante o uso.
- **CLI de verdade**, substituindo o andaime: o comando principal passa a abrir o painel,
  o modo headless vira uma opção, e `--help` passa a existir.
- **Não entra**: nenhuma mudança na camada de dados além do que a tela exigir.

## Capabilities

### New Capabilities

Nenhuma. As duas capabilities da tela já existem e são o critério de aceite.

### Modified Capabilities

- `observer-tui`: duas adições que hoje não existem em spec nenhuma.
  1. **Taxa de quadros fixa e configurável.** A spec exige movimento enquanto a sessão está
     ocupada e indicação estática quando ociosa, mas não diz a que ritmo. No projeto Python
     os 8 quadros por segundo foram escolhidos **sem medir**, e a renderização virou 10 dos
     11 pontos de CPU. A taxa precisa ser um valor declarado e ajustável, não uma constante
     escondida no código.
  2. **Indicador de CPU do próprio observador.** O `DESEMPENHO.md` descreve esse indicador
     como existente no projeto original e como a razão de o custo ficar sempre à vista — mas
     nenhuma das três specs o menciona. Um monitor que observa agentes precisa provar que é
     barato.

- `theme-config`: nenhuma mudança prevista. Se o leitor de configuração precisar hospedar a
  taxa de quadros, o requisito de localização do arquivo pode precisar de ajuste; a decisão
  registrada na exploração é que **cada capability declara os próprios ajustes** — o intervalo
  de obsolescência já mora em `session-source` —, então a taxa de quadros é de `observer-tui`.

## Impact

- **Novo**: `ratatui` e `crossterm` no `app/`, mais `proptest` como **dev-dependency** (a
  propriedade da degradação — "se algo está oculto, não há espaço para mais um" — é o teste
  que pega os achados 10 e 11); módulos de layout, desenho e tema.
- **Inalterado**: o `domain/` segue com `chrono` como única dependência e sem acesso a
  terminal, disco ou relógio. A direção da dependência continua sendo fato do `Cargo.toml`.
- **Substituído**: a CLI provisória de `main.rs`; os quatro testes que usam
  `CARGO_BIN_EXE_app` acompanham. O binário passa a ter nome próprio em vez de `app`.
- **Desempenho**: é a change que fecha o alvo de < 3% da aplicação inteira, com o mesmo
  método de medição já em uso.
- **Verificação**: a herança de tema **só se verifica rodando num terminal real** (achado 18);
  captura headless resolve cores com a paleta da biblioteca, não com a do emulador.
