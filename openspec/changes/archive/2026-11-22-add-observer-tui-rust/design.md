## Context

Motivação e escopo: ver `proposal.md`. Contrato: `openspec/specs/observer-tui/spec.md` (33 cenários) e `openspec/specs/theme-config/spec.md` (10), mais os dois acréscimos de `observer-tui` listados na proposta (taxa de quadros e indicador de CPU). Armadilhas herdadas: `docs/ACHADOS.md` (aqui valem 8, 10 a 16 e 18). Números: `docs/DESEMPENHO.md`. Decisões da camada de dados, que esta change **não reabre**: `openspec/changes/port-session-source-to-rust/design.md`.

Fatos que moldam o desenho:

- A camada de dados está pronta e medida: `domain/` (`chrono` como única dependência; `clippy.toml` reprova `std::fs::*`, `SystemTime::now` e `Instant::now`) e `app/` (descoberta, leitor incremental, tradução, `Observador`, `Sondador`, headless, `cpu.rs` com `libc::getrusage`).
- O que a tela consome já existe: `Observador::arvore(agora)` devolve a `Arvore` com `VisaoAgente` (estado, descrição, modelo, profundidade, pai, `pai_presumido`), `Contagem` por estado e `caminhos_vivos()` / `ancestrais_encerrados_no_caminho()` (nó de passagem); `Log::entradas()` em ordem; totais de tokens e `ocupada(agora)`; `Observador::falhas()`.
- O `Log` tem um **contador de revisão monotônico** (`Log::revisao()`), incrementado em toda inserção, inclusive fora de ordem com o log cheio, e em `descartar_origem`. Esse é o sinal que matou o achado 8. Ver a ressalva em D2: ele cobre o log, não o estado inteiro.
- O `main.rs` atual é andaime: uma linha de texto por rodada, `USO` manual, binário chamado `app`.
- Estado do projeto: não há `ratatui` nem `crossterm` no `Cargo.toml` ainda; esta change os adiciona **só ao `app/`**.

Medição de referência (Python/Textual, 36 sub-agentes, log de 1.000 entradas, sondagem 200 ms, janela de 10 s, CPU do processo sobre tempo de parede, percentual de **um** núcleo): aplicação inteira **~11%**; leitura **0,87%**; renderização **~10%**. Perfil de 5 s: **191.325** medidas de largura de célula (~38 mil/s), 24.999 `str.translate`, canvas de ~6.000 células reconstruído **8 vezes por segundo**. Em Rust, medido: camada de dados **0,41%** em sessão real e **0,63%** na fixture sintética de 36 agentes.

## Goals / Non-Goals

**Goals:**

- Fechar o alvo **< 3% de um núcleo para a aplicação inteira**, nas condições do `DESEMPENHO.md`. Sobra ~2,4 pontos depois da leitura (0,63%), e é tudo orçamento de renderização.
- Tornar os 43 cenários de tela **verificáveis sem terminal**, pela mesma razão que os 28 de `session-source` o são sem `~/.claude` (D4).
- Tornar inexprimíveis, ou mecanicamente testáveis, os defeitos de interface herdados (8, 10 a 16).
- Garantir que o terminal volte ao estado anterior em qualquer saída, inclusive pânico (D9).

**Non-Goals:**

- Mudar a camada de dados, o `domain/` ou as decisões D1 a D11 da change anterior. O `domain/` não passa a conhecer terminal, cor nem largura.
- Entrada de prompt, mouse, seleção de sessão em tela, ou qualquer forma de enviar algo à sessão observada.
- Rolagem da árvore; a spec manda **degradar e indicar ocultos**, não rolar.
- Abstrair o terminal com trait: o teste de layout é função pura (D4), e o `TestBackend` da própria biblioteca cobre a saída. Sem `dyn` (mesma razão da D2 anterior).
- Medir fora do método do `DESEMPENHO.md`; número com método diferente não conta.

## Decisions

### D1 — `ratatui` é immediate mode, e isso reescreve a lição do `DESEMPENHO.md`

A lição 2 do Python é "não reconstrua o canvas por quadro". Em `ratatui` o modelo **é** reconstruir o buffer inteiro a cada `draw` e **diffar contra o anterior**, escrevendo no terminal só as células que mudaram. Os ~10 pontos do Python eram a arquitetura do Textual — CSS resolvido por cartão, árvore de widgets, `str.translate`, medida de largura caractere a caractere —, não o ato de reconstruir. O "redesenho incremental" que o README pede **já é o que a biblioteca faz**, uma camada abaixo, e não há o que implementar para obtê-lo.

As alavancas reais, portanto, são três: **quando chamar `draw`** (D2), **a taxa de quadros** (D3) e **o custo de medir largura** (D5). Qualquer outra "otimização" é presumida e fica fora até a medição pedir.

*Alternativas*: (a) manter um canvas próprio com diff manual — rejeitada, duplica o que a biblioteca faz e reintroduz a classe de bug do achado 8; (b) outra biblioteca retained-mode — rejeitada, o stack já está fixado em `config.yaml` e o modelo retained foi justamente a origem do custo.

*Desempenho* — antes: ~10% (Python, reconstrução de ~6.000 células a 8 Hz com ~38 mil medidas/s). Depois, alvo: renderização ≤ ~2,4 pontos, total < 3%. Medir: ver D11.

### D2 — Desenhar só quando `mudou || tique de animação`

O laço (D9) só chama `terminal.draw` se uma de três coisas for verdadeira: o estado mudou, o terminal foi redimensionado ou uma tecla alterou a visão, ou há **tique de animação** pendente. O sinalizador de mudança é o **contador de revisão monotônico** da camada de dados. A assinatura `(quantidade, última entrada)` é precisamente o que **não** serve (achado 8: não muda com o log cheio e inserção no meio).

Como a spec exige movimento **só enquanto a sessão está ocupada** (nó raiz e nós em execução com a mesma indicação, estática quando ociosa), o tique de animação só existe com a sessão ocupada. **Painel ocioso desenha quase nada** — só em mudança real, redimensionamento ou tecla. É a principal economia estrutural: o caso mais comum de um monitor deixado aberto custa próximo de zero além da sondagem.

**Ressalva a resolver na implementação, não deixada ao acaso.** O contador existente é do `Log`. A tela também depende de coisas que não passam pelo log: totais de tokens, mtime/meta dos agentes, avisos de leitura, e sobretudo o **estado derivado por tempo** (D4 da change anterior: `estado = f(observação, agora, intervalo)`). Um agente cruza o intervalo de obsolescência **sem que nenhum byte chegue ao disco**, então nenhum contador de dados sobe. Decisão: o `Observador` ganha **uma revisão própria, monotônica, incrementada por `atualizar` quando a rodada trouxe qualquer coisa** (a do log entra nela, não a substitui como assinatura), e a **transição por tempo** é coberta comparando, a cada tique de sondagem, a tupla barata `(Contagem, ocupada)` — duas comparações de inteiros, não uma assinatura do conteúdo. Se a tupla mudar, conta como mudança. Isso é uma adição ao `app/`, não ao `domain/`.

*Alternativa*: desenhar sempre a taxa de quadros fixa. Rejeitada: é o comportamento que custou os 10 pontos, e o ocioso pagaria por nada.

*Desempenho* — antes: 8 reconstruções/s, incondicionais (Python). Depois: 0 desenhos/s com sessão ociosa e sem mudança; ≤ taxa de quadros (D3) ocupada. Medir: CPU por regime (ocioso, ocupado sem mudança de dados, ocupado com atividade) na fixture de 36 agentes; contar chamadas a `draw` por segundo com um contador no laço.

### D3 — Taxa de quadros fixa e configurável; padrão de 4 quadros/s, a confirmar com medição

Delta de `observer-tui` já previsto na proposta: a taxa é um valor **declarado e ajustável**, não constante escondida. Reside na configuração de `observer-tui` (chave em inglês, D10), não em `theme-config`. Os 8 quadros/s do Python foram escolhidos sem medir; aqui o padrão é **4 quadros/s, como declara o delta de `observer-tui`** (a spec é a fonte do valor), e a medição final **confirma** esse número contra o alvo de < 3% em vez de escolhê-lo (Open Questions). 4 quadros/s custam metade de 8 e devem ser igualmente fluidos para um pulso de conector; isso é o que a curva abaixo precisa mostrar.

**A taxa limita a animação, não a latência de uma mudança de estado.** O delta de `observer-tui` é explícito: *"Ela SHALL NOT limitar a latência com que uma mudança de estado chega à tela: uma mudança observada SHALL ser desenhada sem esperar o próximo quadro de animação."* Uma versão anterior deste D3 dizia que o `draw` por mudança de dados era limitado pela mesma taxa — isso **contradizia a spec** e foi corrigido aqui; a spec é o contrato.

Logo há duas fontes de quadro, com regras diferentes:

| Fonte do quadro | Quando desenha |
| --- | --- |
| **mudança de estado** (revisão mudou, terminal redimensionado) | **imediatamente**, no máximo uma vez por rodada de sondagem (200 ms), sem esperar o tique |
| **animação** (pulso do conector, marca de execução) | no ritmo da taxa declarada, e só enquanto a sessão está ocupada |

O teto natural do primeiro caso é a própria sondagem: o estado não muda mais de 5 vezes por segundo porque não é lido mais que isso. Então "desenhar sem esperar o quadro" não é um custo ilimitado — é, no pior caso, 5 quadros/s, e só quando há mudança de verdade.

A taxa mínima aceitável é 1 quadro/s; abaixo disso o valor é rejeitado na leitura da configuração, com aviso, como os demais inválidos.

*Desempenho* — antes: 8 Hz fixo, sem medição. Depois: curva CPU × taxa (1, 2, 4, 8, 15 Hz) medida na fixture de 36 agentes, ocupada; 4 é o padrão declarado; a curva confirma que, a 4, o movimento ainda se lê como contínuo e o total fica < 3% com folga. Se não confirmar, o valor volta ao usuário como delta da spec, não é trocado aqui.

### D4 — Layout como função pura `f(estado, largura, altura) -> quadro`

Toda a decisão de **o que vai onde** é uma função pura que recebe um instantâneo imutável (`Arvore`, entradas do log, contagens, tokens, avisos, flags de visão, tema resolvido, instante `agora` injetado) e a área, e devolve um **quadro**: retângulos e conteúdo já posicionados, ainda sem tocar `ratatui::Frame`. O desenho propriamente dito é uma tradução fina do quadro para widgets. A função não lê disco, relógio nem terminal.

É o que torna os 43 cenários verificáveis: cada um vira um teste que monta estado, escolhe uma área e afirma sobre o quadro (texto presente, ocultos contados, piso de quatro linhas, conector terminando em seta alinhada ao centro). Complementa-se com testes de `TestBackend` para a integração e fixture real para o caminho de dados. Mesma lógica de D1/D2 da change anterior: testar a coisa real, sem duplo.

*Alternativa*: layout calculado dentro dos `render` dos widgets. Rejeitada: só se testa com terminal simulado e mistura decisão com pintura, que é como o Python acabou com a estimativa discordando do desenho (achado 10).

### D5 — Largura em células, com atalho ASCII decidido uma vez por string

Medir célula a célula é correto para emoji e CJK (achado 12) e foi a conta mais cara do Python (191.325 medidas em 5 s). Regra: para cada string a desenhar, **uma verificação `is_ascii()`**; se for ASCII, a largura é `len()` em bytes e cortar/abreviar é indexar; só quando houver caractere não-ASCII entra o caminho caro por grafema (`unicode-width`, que `ratatui` já traz). A decisão é **por string**, não por caractere, e vale também para abreviar a descrição e quebrar o título. O resultado da medida pode ser guardado junto da string no instantâneo do log, que é a parte repetida a cada quadro.

*Alternativa*: sempre medir por célula. Rejeitada: é a causa direta do número do perfil. *Alternativa 2*: nunca medir. Rejeitada: estoura a borda com emoji e CJK, achado 12.

*Desempenho* — antes: 191.325 medidas de largura em 5 s (~38 mil/s), Python. Depois, alvo: medidas no caminho caro próximas de zero em transcript típico (quase tudo ASCII), e custo proporcional ao conteúdo não-ASCII. Medir: contador de strings que entraram no caminho caro por segundo, em fixture ASCII e em fixture com emoji/CJK; mais um teste de que a largura do atalho coincide com a do caminho caro para entradas ASCII.

### D6 — Degradação por posicionamento real, não por estimativa

Achados 10 e 11. O desenho **posiciona cada etapa candidata de verdade** e **conta os ocultos**. As etapas, na ordem da spec: nó completo (duas linhas) → sem linha do nome → só descrição abreviada → **marca** por agente (sem caixa, sem texto) → ocultar agentes. Para cada candidata, o posicionador roda o layout completo no espaço disponível e devolve `(ocultos, etapa)`; vale a que **esconde menos**. No empate a regra depende de haver oculto ou não, e a spec decide: ela exige que *"só depois desse último degrau o sistema SHALL deixar de exibir agentes"*. Logo, **empate com zero ocultos → a menos degradada** (mostra mais informação pelo mesmo preço); **empate com ocultos > 0 → a marca**, porque esconder agente antes de esgotar o degrau da marca viola a spec, por mais que a etapa menos degradada esconda o mesmo número. Nunca uma conta de altura que escolhe a etapa e depois é desmentida pelo posicionamento.

**Propriedade a garantir, para qualquer layout:** se algum agente em execução está oculto, então **não há espaço para mais um nó** — nunca linhas livres com algo escondido. O corte, quando inevitável, **encaixa os nós que ainda cabem** em vez de derrubar o galho inteiro do irmão seguinte (a causa do achado 11). A spec exige também que os níveis mais próximos da raiz sejam os mostrados (terminal estreito/árvore maior que a tela) e que o indicador diga **quantos** ficaram de fora.

Prioridade vertical: o log encolhe até o piso de **quatro linhas** antes de a árvore perder espaço; a árvore não é recolhida por falta de altura. A altura do bloco da árvore sai do posicionamento, não de uma fórmula.

Candidata natural a **`proptest`** (única dependência de dev nova prevista): para estados e áreas gerados, `ocultos > 0 ⟹ não cabe mais um nó` e `a etapa escolhida esconde ≤ o de qualquer etapa menos degradada`. Os cenários da spec cobrem os exemplos; a propriedade cobre o resto do espaço.

*Alternativa*: estimar a etapa por contagem de linhas e posicionar uma vez. Rejeitada: é literalmente o achado 10.

*Desempenho*: posicionar até 5 etapas é custo por quadro, não por segundo, e só roda quando o D2 manda desenhar (e o instantâneo da árvore não mudou entre dois quadros de animação, então o resultado pode ser reaproveitado). *Antes*: sem equivalente medido no Python. *Depois*: tempo do layout por quadro com 36 agentes, em µs, medido em teste; entra no orçamento de renderização (D11).

### D7 — Altura do bloco conta a quebra do título

Achado 13: calcular a altura do nó sem contar a quebra sumia com estado e medidor nos cartões de título longo. Aqui o nó tem no máximo duas linhas por spec, então a regra vira: **a descrição é abreviada para caber numa linha na largura do nó**, e a largura usa a medida do D5. A altura que o posicionador do D6 reserva é a **final**, depois de abreviar, nunca a de um texto ainda não medido. Teste: descrição de 60+ caracteres e modelo de nome longo ⇒ nome do agente e quadrado de cor continuam presentes quando há espaço (cenário "Nó compacto").

### D8 — Um vocabulário de cor só; parsing tolerante; cor nunca sozinha

**Vocabulário.** Achado 15 nasceu de dois vocabulários no Python. `ratatui` tem um único `Color`, então a classe de bug quase some. Resta o **parsing** do TOML (`theme-config`), que precisa aceitar maiúscula (`"Red"`), espaços (`" blue "`) e hexadecimal curto (`#fff`) além do longo (`#ffffff`), e **falhar sem derrubar**: valor inválido ⇒ aquela cor cai para a do terminal e entra um aviso que **identifica o campo** (cenário "Cor inválida"). Uma função só converte texto em `Color`; é ela que a validação chama e é ela que o desenho consome, então validar e desenhar não podem divergir.

**Padrão herdado.** Sem tema, a cor é a de **reset** do terminal (`Color::Reset`, incluindo o fundo), não uma paleta própria. Tema parcial: cada cor não declarada continua sendo reset. Tema ativo inexistente, TOML malformado e arquivo ilegível produzem aviso numa linha e o tema do terminal; o arquivo ausente não produz aviso.

**Cor nunca sozinha (achado 16).** Todo significado carregado por cor existe também em texto: modelo (nome da família), estado (texto no nó, incluindo interrompido e desconhecido), ator do log (nome), legenda por família com a mesma cor do grafo e do log. **Única exceção documentada:** o último degrau da degradação (D6), em que cada agente vira uma marca colorida; ali a identificação continua no log e as contagens, no rodapé. Terminal sem cor ou cor desabilitada: o conteúdo continua legível (cenário "Terminal sem cor"); o nó de passagem é distinto por **forma** (estilo da caixa), não só por tom.

*Alternativa*: paleta própria como padrão. Rejeitada: a spec manda herdar, e uma paleta imposta quebra fundo claro.

### D9 — Laço próprio, sem temporizador destacado; terminal restaurado mesmo em pânico

Achado 14: o tique do Python continuava consultando widgets já removidos e falhava de forma intermitente em ~12% das execuções (0 em 40 depois da correção). Um **laço único dono do terminal** não tem esse modo de falha: a cada volta ele espera por tecla/redimensionamento com `poll` de timeout igual ao próximo prazo (próxima sondagem ou próximo tique de animação), atualiza o `Observador`, decide pelo D2 e desenha. Não há temporizador que sobreviva à tela, nem segunda thread tocando o estado de desenho. A sondagem continua no `Sondador` existente; se rodar em thread própria, ela só **envia rodadas** por canal e nunca toca o terminal.

**Restauração.** Entrar em tela alternada e modo raw é efeito colateral global, então a saída tem de desfazê-lo **em todos os caminhos**: saída normal (atalho de encerrar, código 0), erro de leitura propagado e **pânico**. Mecanismo: um guarda com `Drop` que restaura o terminal, mais um `panic hook` que restaura **antes** de imprimir a mensagem, para o rastreamento não sair dentro da tela alternada nem ficar o terminal em modo raw. Teste: um pânico forçado leva a um terminal restaurado e a código de saída ≠ 0.

A spec pede também que erros de leitura, linhas não reconhecidas e perda do arquivo observado apareçam **na interface** (barra de status com o contador; mensagem de sessão indisponível preservando o último estado), sem derrubar nem exibir rastreamento. O laço trata essas falhas como estado a desenhar, nunca como `Err` que o encerra.

### D10 — Chaves do TOML em inglês e onde mora cada ajuste

Fecha a questão aberta do original (que tinha escolhido português): **chaves em inglês** (`theme`, `themes`, `frame_rate`, e as cores por papel). Cada capability declara os próprios ajustes: a taxa de quadros é de `observer-tui`; o intervalo de obsolescência segue de `session-source`; as cores e o tema ativo, de `theme-config`. O arquivo é um só (`<config>/agent-monitor/config.toml`, `XDG_CONFIG_HOME` quando definida e não vazia). Campo desconhecido é aviso, não erro fatal. A leitura do arquivo e o `toml` ficam em `app/`, onde já estão.

### D11 — Medição de CPU: antes e depois de cada decisão de desempenho

Regra do projeto (`config.yaml`, `rules.design`): toda decisão de desempenho cita o número do Python, o número já medido em Rust, e como será medida depois.

Método único, o do `DESEMPENHO.md` e o já em uso: CPU do processo sobre tempo de parede, em % de **um** núcleo, `libc::getrusage` (`ru_utime` + `ru_stime`, `app/src/cpu.rs`), **36 sub-agentes**, sondagem **200 ms**, janela de **10 s**.

| Decisão | Antes (Python / Rust medido) | Alvo | Como medir depois |
| --- | --- | --- | --- |
| Aplicação inteira | Python ~**11%**; Rust só dados 0,41% (sessão real), 0,63% (36 agentes) | **< 3%** | binário com a TUI sobre a fixture de 36 agentes, 10 s, `getrusage`; também o indicador da barra de título |
| Renderização (D1) | Python ~**10%**; Rust: não medido ainda | ≲ **2,4 pontos** (orçamento = 3 − 0,63) | CPU total menos a da camada de dados medida isoladamente, mesma janela |
| `draw` só com mudança ou tique (D2) | 8 desenhos/s incondicionais | **0 desenhos/s** ocioso; ≈ 0 CPU extra no ocioso | contador de `draw` por segundo e CPU em ocioso, ocupado sem dados, ocupado com atividade |
| Taxa de quadros (D3) | 8 Hz sem medição | 4 Hz declarado na spec, confirmado por curva | CPU para 1, 2, 4, 8, 15 Hz, regime ocupado; confirmar que 4 Hz segue fluido com total < 3% da aplicação inteira; se não, o valor volta como delta de spec |
| Atalho ASCII (D5) | **191.325** medidas de largura em 5 s (~38 mil/s) | caminho caro ≈ 0 em texto ASCII | contador de strings no caminho caro por segundo, fixtures ASCII e emoji/CJK |
| Posicionar etapas candidatas (D6) | sem equivalente | µs por quadro, dentro da renderização | microbenchmark do layout com 36 agentes |
| Leitura (inalterada, 0,87% → 0,41–0,63%) | Python 0,87% | não regredir | headless existente, antes e depois de acrescentar a TUI |

Duas ressalvas de método. Primeiro, o ~11% do Python **precisa ser reconferido** antes de ser usado como justificativa (nota do `DESEMPENHO.md`; já é pendência da change anterior). Segundo, o número do "depois" só vale se medido **em terminal real**, não em `TestBackend`, porque a escrita de bytes no emulador é parte do custo. A medição é decisão da change, mas **a entrega do número é critério de aceite**, não promessa.

## Risks / Trade-offs

- **Paleta ANSI em que azul e magenta se confundem** → a cor nunca é a única portadora (D8): família e estado existem em texto, e a legenda os nomeia. A exceção do último degrau é aceita e documentada.
- **Terminal sem cor** → o texto basta; nó de passagem distinto por forma, não por tom. Verificar com `NO_COLOR` e com o tema todo em reset.
- **Herança de tema só se verifica em terminal real (achado 18)** → captura headless resolve cores com a paleta da biblioteca, não com a do emulador, e foi a **única** tarefa do projeto original que ficou em aberto por isso. Não se promete verificação automática: a tarefa de tema declara verificação **manual** em terminal de fundo claro e em terminal de fundo escuro, com o comportamento observável (texto legível, fundo do emulador mantido, troca de paleta refletida sem mexer na configuração). `TestBackend` prova que o estilo é `Reset`, não que o resultado é legível.
- **Profundidade grande em terminal estreito** → a árvore mostra as colunas mais próximas da raiz e conta os ocultos (D6); a largura do nó encolhe junto com a tela. O teste de propriedade cobre larguras pequenas, incluindo menores que uma coluna.
- **O sinalizador de mudança perder um evento** → D2: a revisão do log não cobre o estado inteiro nem a transição por tempo. Mitigação: revisão própria do `Observador` mais a tupla `(Contagem, ocupada)`; teste de que um agente que fica obsoleto sem novo byte provoca redesenho.
- **Pânico deixa o terminal em modo raw** → guarda com `Drop` mais `panic hook` (D9), com teste.
- **Medição em `TestBackend` subestimar o custo real** → o número oficial é em terminal real (D11).
- **Taxa de quadros baixa demais parecer travada** → piso de 1 quadro/s imposto pela spec (≤ 1 s para um evento novo) e curva medida para confirmar o padrão de 4 quadros/s declarado na spec (D3); se não confirmar, o valor volta como delta de spec.
- **Trade-off aceito**: reconstruir o buffer inteiro a cada `draw` custa mais do que atualizar células à mão, em troca de um modelo sem estado de tela para ficar inconsistente. A medição decide se o preço cabe; o D2 reduz quantas vezes ele é pago.

## Migration Plan

Sem migração: projeto sem usuários nem dados persistidos, e o painel em Python segue como referência de CPU. Ordem de execução:

1. Commit de linha de base (achado 19) antes de qualquer teste de regressão.
2. Adicionar `ratatui` e `crossterm` ao `app/` (e `proptest` como dev-dependency). O `domain/` não muda; conferir pelo `Cargo.toml` e pelo `clippy` que continua sem elas.
3. Tema e configuração: parsing de cor, resolução com avisos, localização do arquivo (cenários de `theme-config`).
4. Layout puro (D4, D6, D7) com os cenários e a propriedade de ocultos.
5. Desenho e laço (D2, D3, D9): guarda de terminal, atalhos, rolagem pausável, `draw` condicional, revisão do `Observador`.
6. CLI de verdade: o painel como comando principal, headless como opção, `--help`; renomear o binário e atualizar os quatro testes que usam `CARGO_BIN_EXE_app`.
7. Medição de CPU conforme D11, em terminal real, e registro do "antes/depois" na própria change.
8. Verificação manual de herança de tema em terminal claro e escuro (achado 18).

Rollback: reverter ao commit de linha de base; a camada de dados e o modo headless seguem funcionando sozinhos, porque a TUI só consome o que já existe.

## Open Questions

- **Confirmar 4 quadros/s como padrão da taxa de quadros.** O valor está declarado na spec; resta **confirmá-lo contra o alvo de < 3%** (D3, D11) com a curva CPU × taxa na fixture de 36 agentes. Se a medição não sustentar 4, a mudança do padrão exige delta na spec, não decisão local.
- **Nome do binário.** Hoje é `app`, que é ruim; quatro testes usam `CARGO_BIN_EXE_app`. **Resolvido:** o usuário confirmou `agent-monitor` em 2026-11-21, e o diretório de configuração da spec acompanha (`<config>/agent-monitor/config.toml`). Os testes usam `CARGO_BIN_EXE_agent-monitor`. Não muda o comportamento.
- **Como o `Observador` expõe a revisão geral** (D2): contador novo no `Observador` ou combinação das revisões de `Log`, fold e nós. Detalhe de implementação, dentro da decisão tomada.
- **Reconferir o ~11% do Python** antes de usá-lo como justificativa. Se já estiver perto de 3%, o port é escolha de arquitetura e não de desempenho; não muda este desenho.
