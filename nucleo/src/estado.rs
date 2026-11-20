//! Estado derivado do agente (D4): função pura, sem memória.
//!
//! O nó guarda só observações cruas; o estado é recalculado a cada rodada.
//! Por isso "agente retomado preso em concluído" (achado 2) é inexprimível.

use crate::agente::{AgentState, NoAgente};
use chrono::{DateTime, TimeDelta, Utc};

/// Estado de um agente. `agora` e `intervalo` são valores injetados.
///
/// - `stoppedByUser` => interrompido; `finished: true` => concluído;
/// - senão, sinal de vida = `max(mtime do transcript, mtime do meta)`:
///   dentro do intervalo => em execução (a chave `finished` só aparece na
///   conclusão, achado 1); fora, ou sem nenhum sinal => desconhecido.
///
/// Sinal de vida no futuro (relógio torto, NFS) é lido como "acabou de ser
/// escrito", logo vivo. Não há `unwrap`: a diferença negativa já é o caso.
pub fn estado(no: &NoAgente, agora: DateTime<Utc>, intervalo: TimeDelta) -> AgentState {
    let meta = no.meta.as_ref();
    if meta.and_then(|m| m.interrompido_pelo_usuario) == Some(true) {
        return AgentState::Interrompido;
    }
    if meta.and_then(|m| m.concluido) == Some(true) {
        return AgentState::Concluido;
    }
    match no.mtime_transcript.max(no.mtime_meta) {
        Some(vida) if agora.signed_duration_since(vida) < intervalo => AgentState::EmExecucao,
        _ => AgentState::Desconhecido,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::agente::MetaAgente;
    use crate::ids::AgentId;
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

    fn meta(concluido: Option<bool>, interrompido: Option<bool>) -> Option<MetaAgente> {
        Some(MetaAgente {
            tipo: None,
            descricao: None,
            tool_use_id: None,
            profundidade: None,
            pai: None,
            modelo: None,
            concluido,
            interrompido_pelo_usuario: interrompido,
        })
    }

    fn no(
        meta: Option<MetaAgente>,
        mtime_meta: Option<DateTime<Utc>>,
        mtime_transcript: Option<DateTime<Utc>>,
    ) -> NoAgente {
        NoAgente {
            id: AgentId::new("a1"),
            meta,
            mtime_meta,
            mtime_transcript,
        }
    }

    #[test]
    fn estado_agente_tabela() {
        use AgentState::*;
        let casos = [
            (
                "interrompido",
                no(meta(None, Some(true)), atras(10), atras(10)),
                Interrompido,
            ),
            (
                "interrompido vence concluído",
                no(meta(Some(true), Some(true)), atras(10), atras(10)),
                Interrompido,
            ),
            (
                "concluído",
                no(meta(Some(true), None), atras(10), atras(10)),
                Concluido,
            ),
            (
                "concluído mesmo frio",
                no(meta(Some(true), None), atras(9_000), atras(9_000)),
                Concluido,
            ),
            (
                "sem finished, transcript quente (achado 1)",
                no(meta(None, None), atras(9_000), atras(3)),
                EmExecucao,
            ),
            (
                "sem finished, ambos frios",
                no(meta(None, None), atras(600), atras(900)),
                Desconhecido,
            ),
            (
                "finished false não é conclusão",
                no(meta(Some(false), None), atras(600), atras(600)),
                Desconhecido,
            ),
            (
                "mtime do transcript no futuro",
                no(meta(None, None), atras(9_000), atras(-60)),
                EmExecucao,
            ),
            (
                "mtime do meta no futuro",
                no(meta(None, None), atras(-60), atras(9_000)),
                EmExecucao,
            ),
            (
                "meta quente, transcript frio: retomado (achado 2)",
                no(meta(None, None), atras(5), atras(9_000)),
                EmExecucao,
            ),
            (
                "meta ainda não gravado, transcript quente",
                no(None, None, atras(5)),
                EmExecucao,
            ),
            (
                "meta ainda não gravado, transcript frio",
                no(None, None, atras(900)),
                Desconhecido,
            ),
            ("sem nenhum sinal", no(None, None, None), Desconhecido),
            (
                "exatamente no intervalo já é frio",
                no(meta(None, None), None, atras(300)),
                Desconhecido,
            ),
        ];
        for (nome, no, esperado) in casos {
            assert_eq!(estado(&no, agora(), INTERVALO), esperado, "{nome}");
        }
    }

    #[test]
    fn estado_agente_retomado_volta_a_em_execucao_sem_memoria() {
        let concluido = no(meta(Some(true), None), atras(10), atras(9_000));
        assert_eq!(
            estado(&concluido, agora(), INTERVALO),
            AgentState::Concluido
        );
        let retomado = no(meta(None, None), atras(2), atras(9_000));
        assert_eq!(
            estado(&retomado, agora(), INTERVALO),
            AgentState::EmExecucao
        );
    }
}
