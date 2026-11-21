## MODIFIED Requirements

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
