//! Nó de agente: só observações cruas; o estado é derivado (D4).

use crate::ids::{AgentId, ToolUseId};
use chrono::{DateTime, Utc};

/// Estado do agente. Quatro valores, nunca `Option<bool>` circulando (D10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AgentState {
    EmExecucao,
    Concluido,
    Interrompido,
    Desconhecido,
}

/// Snapshot do `meta.json`. Todo campo é `Option`: ausente é ausente,
/// nunca um padrão disfarçado de real.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaAgente {
    pub tipo: Option<String>,
    pub descricao: Option<String>,
    pub tool_use_id: Option<ToolUseId>,
    pub profundidade: Option<u32>,
    pub pai: Option<AgentId>,
    pub modelo: Option<String>,
    /// Chave `finished` do meta; some quando o agente é retomado.
    pub concluido: Option<bool>,
    /// Chave `stoppedByUser` do meta.
    pub interrompido_pelo_usuario: Option<bool>,
}

/// Nó da árvore de agentes. Não há campo de progresso: nenhuma UI consegue
/// inventar um número que a fonte não fornece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoAgente {
    /// Chave: o `<id>` do nome do arquivo `agent-<id>.jsonl`.
    pub id: AgentId,
    /// `None` enquanto o meta ainda não foi gravado.
    pub meta: Option<MetaAgente>,
    pub mtime_meta: Option<DateTime<Utc>>,
    pub mtime_transcript: Option<DateTime<Utc>>,
}

/// De qual transcript veio um evento: o da sessão principal ou o de um agente.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Origem {
    Principal,
    Subagente(AgentId),
}
