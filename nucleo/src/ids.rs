//! Identificadores como newtypes: trocar um pelo outro é erro de compilação (D10).

macro_rules! newtype_id {
    ($(#[$meta:meta])* $nome:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $nome(String);

        impl $nome {
            pub fn new(valor: impl Into<String>) -> Self {
                Self(valor.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

newtype_id!(
    /// Identificador do agente: o `<id>` do nome `agent-<id>.jsonl`.
    ///
    /// Passar um `ToolUseId` onde se espera `AgentId` não compila:
    ///
    /// ```compile_fail
    /// use nucleo::{AgentId, ToolUseId};
    ///
    /// fn quer_agente(_: AgentId) {}
    /// quer_agente(ToolUseId::new("toolu_1"));
    /// ```
    AgentId
);

newtype_id!(
    /// Identificador da chamada de ferramenta (`toolUseId`).
    ToolUseId
);

newtype_id!(
    /// Identificador da sessão.
    SessionId
);

newtype_id!(
    /// Identificador da mensagem do assistente (`message.id`). Várias linhas do
    /// transcript repetem o mesmo `message.id` com o mesmo consumo (D5).
    MessageId
);
