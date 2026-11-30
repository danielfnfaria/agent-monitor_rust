## MODIFIED Requirements

### Requirement: Temas declarados pelo usuário

O sistema SHALL permitir declarar temas no arquivo de configuração e escolher qual fica ativo. Cada tema SHALL permitir definir, no mínimo, a cor de cada família de modelo (`opus`, `sonnet`, `haiku`, `gemini_pro`, `gemini_flash`, `gemini`, `unknown`) e as cores de estado (erro, em execução, concluído), aceitando tanto nomes de cor do terminal quanto valores hexadecimais.

Um tema SHALL poder ser parcial: toda cor que ele não declarar SHALL continuar vindo do tema padrão herdado do terminal, sem aviso nem erro.

#### Scenario: Tema completo

- **WHEN** a configuração declara um tema com todas as cores e o indica como ativo
- **THEN** o painel usa exatamente essas cores no grafo, no log e na legenda

#### Scenario: Tema parcial

- **WHEN** o tema ativo declara apenas a cor de uma família de modelo (por exemplo apenas `opus`, ou apenas `gemini_pro`)
- **THEN** essa família usa a cor declarada e todas as demais continuam vindo do padrão herdado do terminal

#### Scenario: Tema ativo inexistente

- **WHEN** a configuração indica como ativo um tema que não está declarado
- **THEN** o painel usa o tema do terminal e mostra um aviso legível dizendo qual tema não foi encontrado
