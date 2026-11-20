//! Vocabulário de oito eventos (D9). Nenhum tipo de `serde_json` aqui:
//! a tradução da linha bruta vive em `app/`.

use crate::ids::{MessageId, SessionId, ToolUseId};
use chrono::{DateTime, Utc};

/// Contagem de tokens de um turno do assistente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tokens {
    pub entrada: u64,
    pub saida: u64,
    pub cache_leitura: u64,
    pub cache_criacao: u64,
}

impl Tokens {
    pub const ZERO: Tokens = Tokens {
        entrada: 0,
        saida: 0,
        cache_leitura: 0,
        cache_criacao: 0,
    };

    /// Soma saturante: o total nunca dá a volta.
    pub fn somar(self, outro: Tokens) -> Tokens {
        Tokens {
            entrada: self.entrada.saturating_add(outro.entrada),
            saida: self.saida.saturating_add(outro.saida),
            cache_leitura: self.cache_leitura.saturating_add(outro.cache_leitura),
            cache_criacao: self.cache_criacao.saturating_add(outro.cache_criacao),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Evento {
    InicioSessao {
        momento: DateTime<Utc>,
        sessao: SessionId,
        diretorio: Option<String>,
        ramo_git: Option<String>,
    },
    PromptUsuario {
        momento: DateTime<Utc>,
        /// Resumo de uma linha; nunca o corpo completo (achado 9).
        resumo: String,
    },
    TurnoAssistente {
        momento: DateTime<Utc>,
        modelo: Option<String>,
        esforco: Option<String>,
        advisor: Option<String>,
        /// `message.id`: a chave de deduplicação dos tokens (D5).
        mensagem: Option<MessageId>,
        tokens: Option<Tokens>,
    },
    InicioUsoFerramenta {
        momento: DateTime<Utc>,
        tool_use: ToolUseId,
        nome: String,
        /// A linha com `tool_use` também carrega o `usage` da mensagem; sem
        /// isto, mensagens só com uso de ferramenta ficariam fora do total.
        mensagem: Option<MessageId>,
        tokens: Option<Tokens>,
    },
    ResultadoFerramenta {
        momento: DateTime<Utc>,
        tool_use: ToolUseId,
        resumo: String,
    },
    InicioSubagente {
        momento: DateTime<Utc>,
        tool_use: ToolUseId,
        tipo: Option<String>,
        descricao: Option<String>,
        modelo: Option<String>,
        mensagem: Option<MessageId>,
        tokens: Option<Tokens>,
    },
    FimSubagente {
        momento: DateTime<Utc>,
        tool_use: ToolUseId,
    },
    FimTurno {
        momento: DateTime<Utc>,
    },
}

#[cfg(test)]
mod testes {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn turno_do_assistente_sem_esforco_nem_advisor() {
        let momento = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
        let evento = Evento::TurnoAssistente {
            momento,
            modelo: Some("m".into()),
            esforco: None,
            advisor: None,
            mensagem: None,
            tokens: None,
        };
        match evento {
            Evento::TurnoAssistente {
                esforco, advisor, ..
            } => {
                assert_eq!(esforco, None);
                assert_eq!(advisor, None);
            }
            outro => panic!("variante inesperada: {outro:?}"),
        }
    }
}
