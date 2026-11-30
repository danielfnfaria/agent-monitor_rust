# theme-config Specification

## Purpose

Resolve qual tema o painel usa: por padrão a paleta do próprio terminal, e quando o usuário quiser, um tema próprio declarado num arquivo de configuração, sem que um arquivo errado derrube a observação.

## Requirements

### Requirement: Localização do arquivo de configuração

O sistema SHALL procurar a configuração em `<diretório de configuração>/agent-monitor/config.toml`, onde o diretório de configuração é o declarado pela variável de ambiente `XDG_CONFIG_HOME` quando definida e não vazia, e `~/.config` caso contrário.

A ausência do arquivo SHALL ser o caso normal, não um erro.

#### Scenario: Sem arquivo de configuração

- **WHEN** o arquivo não existe
- **THEN** o painel abre normalmente com o tema do terminal, sem aviso de erro

#### Scenario: Diretório de configuração redefinido

- **WHEN** `XDG_CONFIG_HOME` aponta para um diretório que contém `agent-monitor/config.toml`
- **THEN** é esse arquivo que vale, e não o de `~/.config`

### Requirement: Tema padrão herdado do terminal

Na ausência de tema configurado, o sistema SHALL usar as cores do terminal do usuário, de modo que o painel acompanhe a paleta e a luminosidade já configuradas ali, em vez de impor cores próprias. Frente e fundo SHALL ser herdados do terminal em **todas as regiões, exceto a barra de título e a barra de status**.

A barra de título e a barra de status SHALL receber um fundo próprio, que destaca os rótulos do resto do painel. Esse fundo SHALL ser uma cor **ANSI nomeada**, nunca indexada nem RGB, de modo que ainda venha da paleta do usuário. O texto sobre ele SHALL usar uma cor ANSI clara e SHALL NOT usar a cor de reset, para que a faixa continue legível em terminal de fundo claro.

#### Scenario: Terminal claro

- **WHEN** o terminal usa fundo claro e o usuário não configurou tema
- **THEN** o painel é renderizado com as cores do terminal, legível sobre fundo claro

#### Scenario: Paleta personalizada do terminal

- **WHEN** o usuário troca a paleta do emulador de terminal
- **THEN** o painel passa a usar as cores novas, sem alteração de configuração do próprio painel

#### Scenario: Faixa de título e de status legível em qualquer terminal

- **WHEN** o usuário não configurou tema e o terminal usa fundo claro ou escuro
- **THEN** a barra de título e a barra de status têm fundo de cor ANSI nomeada e texto de cor ANSI clara, nunca de reset, e continuam legíveis; todas as demais regiões mantêm frente e fundo do terminal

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

### Requirement: Configuração inválida não interrompe a observação

Erro de sintaxe no arquivo, valor de cor inválido ou campo desconhecido SHALL resultar em aviso legível na interface e na manutenção do tema do terminal. O sistema SHALL NOT encerrar, SHALL NOT exibir rastreamento de pilha e SHALL NOT deixar de observar a sessão por causa da configuração.

#### Scenario: TOML malformado

- **WHEN** o arquivo não é TOML válido
- **THEN** o painel abre com o tema do terminal e exibe uma linha dizendo que a configuração não pôde ser lida

#### Scenario: Cor inválida

- **WHEN** um tema declara um valor que não é uma cor reconhecível
- **THEN** essa cor específica é ignorada e substituída pela do terminal, com aviso que identifica o campo

#### Scenario: Arquivo ilegível

- **WHEN** o arquivo existe mas não pode ser lido por falta de permissão
- **THEN** o painel abre com o tema do terminal e avisa, sem encerrar
