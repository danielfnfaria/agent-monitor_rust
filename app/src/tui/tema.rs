//! Tema resolvido (D8). Nesta fase só o tipo que o layout consome, com o
//! padrão herdado: tudo `Color::Reset`, a cor do próprio terminal. Leitura do
//! TOML e avisos de cor inválida são das tarefas 8.x.

use ratatui::style::Color;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tema {
    pub texto: Color,
    pub fundo: Color,
    pub borda: Color,
}

impl Default for Tema {
    fn default() -> Self {
        Self {
            texto: Color::Reset,
            fundo: Color::Reset,
            borda: Color::Reset,
        }
    }
}
