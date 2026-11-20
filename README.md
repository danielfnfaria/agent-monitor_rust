# agent-monitor (Rust)

Port em Rust do **opencow**: um painel de terminal que observa, ao vivo, uma sessão do
Claude Code — a sessão principal, a árvore de agentes em execução, um log de eventos e uma
barra de status. Somente leitura: lê os transcripts de `~/.claude/projects/` e nunca
escreve neles.

**Aqui ainda não há código.** Este diretório contém o que vale mais que o código: o
contrato de comportamento, os dados de teste e as armadilhas já descobertas.

## O que está aqui

| Caminho | O que é |
| --- | --- |
| `openspec/specs/` | **O contrato.** 3 capabilities, 21 requisitos, 71 cenários — comportamento, não implementação. Agnóstico de linguagem. |
| `tests/fixtures/` | Transcripts reais **anonimizados**: hierarquia de 3 níveis, agente interrompido, agente sem metadados, JSON inválido, linha truncada, tipo desconhecido. |
| `docs/PLATAFORMA.md` | O que o Claude Code grava em disco, medido — e as três armadilhas do formato. |
| `docs/ACHADOS.md` | Os 19 defeitos que a implementação em Python cometeu, com o teste que pega cada um. |
| `docs/DESEMPENHO.md` | Por que este port existe: onde estão os ~11% de CPU, e o alvo. |
| `referencia/changes-archive/` | As duas changes da implementação original (proposta, design, specs, tarefas), como histórico de decisão. |

## Por onde começar

1. **Leia `docs/PLATAFORMA.md` antes de qualquer código.** Metade dos bugs do projeto
   original veio de interpretar errado o formato — inclusive uma regra que eu escrevi na
   spec e tive de corrigir depois de ver uma sessão real.
2. **Leia `openspec/specs/`.** São o critério de aceite. Cada cenário é um teste.
3. **Leia `docs/ACHADOS.md`.** Um port não herda o código, mas herda as armadilhas.
4. Crie a primeira change com `openspec` e planeje a partir das specs, em vez de traduzir
   o Python linha a linha.

## Stack sugerida

- **[ratatui](https://ratatui.rs)** para a TUI, com `crossterm` como backend.
- `serde_json` para os transcripts — com tolerância a campo desconhecido, que é a regra,
  não a exceção.
- `notify` **ou** sondagem simples: a medição do original mostra que a leitura custa
  menos de 1% de um núcleo em Python, então sondagem a 200 ms já é barata o bastante.
  Não complique por causa de um custo que não existe.
- Nada de dependência para medir CPU própria: o equivalente de `getrusage` resolve.

## O que o port **não** deve herdar

- A escolha de reconstruir o canvas inteiro a cada quadro — é a origem dos ~10% de
  renderização. Redesenho incremental desde o início.
- A medida de largura de célula caractere a caractere.
- A linha de comando reconstruída no rodapé, que foi removida por mostrar dedução como se
  fosse observação.

## Regras que não são negociáveis

Vêm das specs e valem em qualquer linguagem:

- **Somente leitura.** Nunca criar, alterar ou remover nada sob `~/.claude`.
- **Nada de progresso inventado.** O Claude Code não informa quanto de uma tarefa foi
  feito; qualquer percentual na tela seria mentira.
- **Campo ausente aparece como desconhecido**, nunca preenchido com um padrão que o faça
  parecer conhecido.
- **A cor nunca sozinha.** Tudo que a cor comunica existe também em texto, com uma única
  exceção documentada no último degrau de degradação.
- **Privacidade.** Prompts e resultados de ferramenta entram no log como resumo de uma
  linha; o corpo integral nunca vai para a tela.
