//! Núcleo puro: tipos, vocabulário de eventos e regras. Não toca disco nem relógio.
#![deny(clippy::unwrap_used)]
#![deny(clippy::disallowed_types, clippy::disallowed_methods)]

pub mod agente;
pub mod arvore;
pub mod estado;
pub mod evento;
pub mod fold;
pub mod ids;
pub mod log;
pub mod sessao;

pub use agente::{AgentState, MetaAgente, NoAgente, Origem};
pub use arvore::{Arvore, CaminhoVivo, Chamada, Contagem, Pai, VisaoAgente};
pub use estado::estado;
pub use evento::{Evento, Tokens};
pub use fold::EstadoSessao;
pub use ids::{AgentId, MessageId, SessionId, ToolUseId};
pub use log::{EntradaLog, Log, TipoLog};
pub use sessao::{Turno, sessao_ocupada};
