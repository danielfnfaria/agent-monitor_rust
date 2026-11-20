# Desempenho: por que existe um port

A implementação em Python/Textual gasta **~11% de um núcleo** apenas observando uma
sessão. Para um monitor de texto, é muito — e foi o que motivou este diretório.

> **Confira este número antes de usá-lo como justificativa.** Quando estes documentos
> foram escritos, havia uma otimização em andamento no projeto Python (atalho para texto
> ASCII na medida de largura, e fim da reconstrução do canvas a cada quadro). Se ela tiver
> levado o painel para perto de 3%, o port passa a ser escolha de arquitetura — binário
> único, sem runtime — e não necessidade de desempenho. O projeto original tem um
> indicador de CPU na própria barra de título; rode `uv run opencow` lá e veja o valor
> atual antes de decidir.

Os números abaixo foram medidos com `time.process_time()` sobre `time.perf_counter()`
(CPU do processo contra tempo de parede, percentual de **um** núcleo), observando uma
sessão real com **36 sub-agentes** e log cheio de 1.000 entradas.

## Onde o custo está

| Parte | CPU de um núcleo |
| --- | --- |
| Aplicação inteira | **~11%** |
| **Leitura dos transcripts**, sondagem a 0,2 s | **0,87%** — 1,77 ms por rodada |
| Leitura com sondagem a 0,5 s | 0,34% |
| Carga inicial do histórico | 0,13 s de CPU, uma única vez |
| **Renderização** (diferença) | **~10%** |

A conclusão que mais importa para o port: **a leitura não é o problema**. Ler e traduzir
os transcripts de 36 sub-agentes a cada 200 ms custa menos de 1% em Python puro. Baixar a
frequência de sondagem economizaria meio ponto percentual e pioraria a latência à toa.

**Os 10 pontos estão no desenho.**

## O perfil, em 5 segundos de observação

| Chamadas | Função |
| --- | --- |
| **191.325** | medida de largura de célula |
| 24.999 | `str.translate` (renderização) |
| 14.179 | render de conteúdo da TUI |
| 6.866 | decodificação JSON |
| 4.122 | escrita de célula no canvas |

São ~38 mil medições de largura **por segundo**. Duas causas somadas:

1. o canvas media a largura **caractere a caractere** (correção legítima para emoji e CJK,
   feita da forma cara);
2. o canvas inteiro — ~6.000 células — era reconstruído **8 vezes por segundo**, por causa
   da animação do pulso nos conectores.

## As três lições para qualquer port

1. **Texto ASCII não precisa de medida de célula.** Ele é a esmagadora maioria do que se
   desenha; a largura é 1 por caractere. Faça o caminho caro valer só quando houver
   caractere não-ASCII, decidido uma vez por string.

2. **Não reconstrua o canvas por quadro.** Entre dois quadros da animação mudam apenas
   algumas células (o pulso do conector e a marca de execução). Reconstruir tudo para
   mover um caractere é o grosso do custo.

3. **Questione a taxa de quadros.** Os 8 quadros por segundo foram escolhidos sem medir.
   Se 4 ficarem igualmente fluidos, custam metade.

## Alvo

Abaixo de **3% de um núcleo** nas mesmas condições (36 sub-agentes, sondagem a 0,2 s,
janela de 10 s). Em Rust ou Go, com redesenho incremental, o esperado é bem menos que isso
— o orçamento de leitura inteiro cabe em uma fração do que o Python gasta.

**Meça antes e depois, com o mesmo método.** O painel tem um indicador de CPU próprio na
barra de título justamente para que o número esteja sempre à vista: um monitor que observa
agentes precisa provar que é barato.
