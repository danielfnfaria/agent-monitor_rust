//! Turno aberto/fechado e sessão ocupada/ociosa (D5, achados 5 e 6).
//!
//! `turno_aberto` é acumulado dos eventos; a salvaguarda de obsolescência é
//! derivada do mtime do transcript, que entra como valor injetado.

use crate::evento::Evento;
use chrono::{DateTime, TimeDelta, Utc};

/// Se há turno em andamento. Só eventos o alteram; silêncio não fecha turno.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Turno {
    aberto: bool,
}

impl Turno {
    pub fn novo() -> Self {
        Self::default()
    }

    pub fn aberto(&self) -> bool {
        self.aberto
    }

    /// Prompt do usuário abre o turno (achado 6); turno do assistente e uso de
    /// ferramenta mantêm aberto; o fim de turno é o único que fecha.
    pub fn aplicar(&mut self, evento: &Evento) {
        match evento {
            Evento::PromptUsuario { .. }
            | Evento::TurnoAssistente { .. }
            | Evento::InicioUsoFerramenta { .. }
            | Evento::InicioSubagente { .. } => self.aberto = true,
            Evento::FimTurno { .. } => self.aberto = false,
            Evento::InicioSessao { .. }
            | Evento::ResultadoFerramenta { .. }
            | Evento::FimSubagente { .. } => {}
        }
    }
}

/// Sessão ocupada = `turno_aberto && (agora - mtime do transcript < intervalo)`.
/// Sem mtime conhecido não há sinal de vida: ociosa. mtime no futuro é lido
/// como "acabou de ser escrito" (diferença negativa < intervalo).
pub fn sessao_ocupada(
    turno: &Turno,
    mtime_transcript: Option<DateTime<Utc>>,
    agora: DateTime<Utc>,
    intervalo: TimeDelta,
) -> bool {
    turno.aberto()
        && mtime_transcript.is_some_and(|mtime| agora.signed_duration_since(mtime) < intervalo)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::ids::ToolUseId;
    use chrono::TimeZone;

    const INTERVALO: TimeDelta = TimeDelta::seconds(300);

    fn agora() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 20, 12, 0, 0)
            .single()
            .expect("data válida")
    }

    fn atras(segundos: i64) -> Option<DateTime<Utc>> {
        Some(agora() - TimeDelta::seconds(segundos))
    }

    fn turno_apos(eventos: &[Evento]) -> Turno {
        let mut turno = Turno::novo();
        for evento in eventos {
            turno.aplicar(evento);
        }
        turno
    }

    fn prompt() -> Evento {
        Evento::PromptUsuario {
            momento: agora(),
            resumo: "x".into(),
        }
    }

    fn assistente() -> Evento {
        Evento::TurnoAssistente {
            momento: agora(),
            modelo: None,
            esforco: None,
            advisor: None,
            mensagem: None,
            tokens: None,
        }
    }

    fn uso() -> Evento {
        Evento::InicioUsoFerramenta {
            momento: agora(),
            tool_use: ToolUseId::new("t"),
            nome: "Bash".into(),
            mensagem: None,
            tokens: None,
        }
    }

    fn fim() -> Evento {
        Evento::FimTurno { momento: agora() }
    }

    #[test]
    fn sessao_ocupada_tabela() {
        let casos = [
            (
                "prompt abre o turno (achado 6)",
                vec![prompt()],
                atras(1),
                true,
            ),
            (
                "turno do assistente",
                vec![prompt(), assistente()],
                atras(1),
                true,
            ),
            ("assistente sozinho", vec![assistente()], atras(1), true),
            (
                "ferramenta sem resultado",
                vec![prompt(), assistente(), uso()],
                atras(1),
                true,
            ),
            (
                "90 s de silêncio, intervalo de 5 min (achado 5)",
                vec![prompt(), assistente()],
                atras(90),
                true,
            ),
            (
                "fim de turno",
                vec![prompt(), assistente(), fim()],
                atras(1),
                false,
            ),
            (
                "novo prompt reabre depois do fim",
                vec![prompt(), fim(), prompt()],
                atras(1),
                true,
            ),
            (
                "turno aberto, transcript frio além do intervalo",
                vec![prompt(), assistente()],
                atras(301),
                false,
            ),
            (
                "turno aberto, mtime no futuro",
                vec![prompt()],
                atras(-30),
                true,
            ),
            ("sem eventos", vec![], atras(1), false),
            ("sem mtime conhecido", vec![prompt()], None, false),
        ];
        for (nome, eventos, mtime, esperado) in casos {
            let turno = turno_apos(&eventos);
            assert_eq!(
                sessao_ocupada(&turno, mtime, agora(), INTERVALO),
                esperado,
                "{nome}"
            );
        }
    }

    #[test]
    fn sessao_ocupada_resultado_de_ferramenta_nao_fecha() {
        let resultado = Evento::ResultadoFerramenta {
            momento: agora(),
            tool_use: ToolUseId::new("t"),
            resumo: "ok".into(),
        };
        let turno = turno_apos(&[prompt(), uso(), resultado]);
        assert!(sessao_ocupada(&turno, atras(1), agora(), INTERVALO));
    }
}
