//! Interface de terminal. O layout é função pura sobre um instantâneo
//! imutável (D4); só `desenho`, `terminal` e `laco` tocam `ratatui`/`crossterm`.

pub mod config;
pub mod desenho;
pub mod laco;
pub mod layout;
pub mod medidor_cpu;
pub mod quadro;
pub mod terminal;
pub mod tema;
