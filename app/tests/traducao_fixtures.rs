//! 4.2 e 4.3: a camada anticorrupção sobre as fixtures reais.
//! Nenhum teste lê `~/.claude`.

use app::traducao::Tradutor;
use chrono::{TimeZone, Utc};
use nucleo::{Evento, SessionId, Tokens};
use std::fs;
use std::path::PathBuf;

const SESSAO: &str = "5e55105e-0000-4000-8000-000000000001";

fn transcript(fixture: &str) -> String {
    let caminho: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "..",
        "tests",
        "fixtures",
        fixture,
        "projects",
        "-Users-dev-proj-demo",
        &format!("{SESSAO}.jsonl"),
    ]
    .iter()
    .collect();
    fs::read_to_string(&caminho).unwrap_or_else(|e| panic!("{}: {e}", caminho.display()))
}

fn traduzir(fixture: &str) -> (Vec<Evento>, Tradutor) {
    let mut tradutor = Tradutor::novo();
    let eventos = transcript(fixture)
        .lines()
        .flat_map(|linha| tradutor.alimentar(linha))
        .collect();
    (eventos, tradutor)
}

fn nome(evento: &Evento) -> &'static str {
    match evento {
        Evento::InicioSessao { .. } => "sessao",
        Evento::PromptUsuario { .. } => "prompt",
        Evento::TurnoAssistente { .. } => "turno",
        Evento::InicioUsoFerramenta { .. } => "uso",
        Evento::ResultadoFerramenta { .. } => "resultado",
        Evento::InicioSubagente { .. } => "agente",
        Evento::FimSubagente { .. } => "fim_agente",
        Evento::FimTurno { .. } => "fim_turno",
    }
}

#[test]
fn tradução_basic() {
    let (eventos, tradutor) = traduzir("session_basic");
    let sequencia: Vec<_> = eventos.iter().map(nome).collect();
    assert_eq!(
        sequencia,
        [
            "sessao",
            "prompt",
            "turno",
            "uso",
            "resultado",
            "turno",
            "uso",
            "resultado",
            "turno",
            "agente",
            "uso",
            "resultado",
            "resultado",
            "fim_turno"
        ]
    );
    // O lembrete `isMeta: true` não virou prompt; ficou entre as não reconhecidas.
    assert_eq!(eventos.iter().filter(|e| nome(e) == "prompt").count(), 1);
    assert_eq!(tradutor.nao_reconhecidas, 20);
    assert_eq!(tradutor.malformadas, 0);

    assert_eq!(
        eventos[0],
        Evento::InicioSessao {
            momento: Utc
                .with_ymd_and_hms(2026, 11, 20, 18, 44, 32)
                .single()
                .expect("data")
                + chrono::TimeDelta::milliseconds(754),
            sessao: SessionId::new(SESSAO),
            diretorio: Some("/Users/dev/proj-demo".into()),
            ramo_git: Some("main".into()),
        }
    );

    let turnos: Vec<_> = eventos
        .iter()
        .filter_map(|e| match e {
            Evento::TurnoAssistente {
                modelo,
                esforco,
                advisor,
                tokens,
                ..
            } => Some((modelo.clone(), esforco.clone(), advisor.clone(), *tokens)),
            _ => None,
        })
        .collect();
    assert_eq!(turnos.len(), 3);
    for (modelo, esforco, advisor, _) in &turnos {
        assert_eq!(modelo.as_deref(), Some("claude-opus-5"));
        assert_eq!(esforco.as_deref(), Some("high"));
        assert_eq!(advisor.as_deref(), Some("claude-opus-5-5"));
    }
    let soma = turnos
        .iter()
        .filter_map(|(.., t)| *t)
        .fold((0, 0, 0, 0), |a, t: Tokens| {
            (
                a.0 + t.entrada,
                a.1 + t.saida,
                a.2 + t.cache_leitura,
                a.3 + t.cache_criacao,
            )
        });
    assert_eq!(soma, (6, 4_784, 142_282, 29_712));
}

#[test]
fn tolerancia_json_invalido() {
    let (eventos, tradutor) = traduzir("session_invalid_json");
    // Uma linha de uso de ferramenta do `session_basic` virou lixo: 14 - 1 eventos.
    assert_eq!(tradutor.malformadas, 1);
    assert_eq!(eventos.len(), 13);
    assert_eq!(tradutor.nao_reconhecidas, 20);
}

#[test]
fn tolerancia_cauda_truncada() {
    let (eventos, tradutor) = traduzir("session_truncated_tail");
    // A última linha (fim de turno) foi cortada: 14 - 1 eventos.
    assert_eq!(tradutor.malformadas, 1);
    assert_eq!(eventos.len(), 13);
    assert_eq!(tradutor.nao_reconhecidas, 20);
}

#[test]
fn tolerancia_tipo_desconhecido() {
    let (eventos, tradutor) = traduzir("session_unknown_type");
    assert_eq!(tradutor.malformadas, 0);
    assert_eq!(eventos.len(), 14);
    assert_eq!(tradutor.nao_reconhecidas, 21);
}

#[test]
fn tolerancia_conhecido_sem_campos_esperados_e_malformado() {
    let mut tradutor = Tradutor::novo();
    assert!(
        tradutor
            .alimentar(r#"{"type":"assistant","timestamp":"2026-11-20T18:00:00Z"}"#)
            .is_empty()
    );
    assert!(
        tradutor
            .alimentar(r#"{"type":"user","message":{"content":"x"}}"#)
            .is_empty()
    );
    assert_eq!(tradutor.malformadas, 2);
    assert_eq!(tradutor.nao_reconhecidas, 0);
}
