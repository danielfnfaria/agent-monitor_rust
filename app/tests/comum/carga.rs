//! Fixture de carga (11.2): 36 sub-agentes e log de 1.000 entradas, gerada em
//! tempo de teste num diretório temporário, a partir de `session_deep`.
//! Nada é acrescentado a `tests/fixtures/`.

use super::{SESSAO, copiar, dir_agentes, fixture};
use std::fs;
use std::path::{Path, PathBuf};

pub const AGENTES: usize = 36;
/// Pares prompt + resposta acrescentados ao transcript principal; com o que a
/// fixture-base já traz, ultrapassam o teto de 1.000 entradas do log.
const PARES: usize = 520;
const PROJETO: &str = "projects/-Users-dev-proj-demo";

fn id_sintetico(n: usize) -> String {
    format!("a{n:016}")
}

/// Gera a sessão de carga sob `raiz` (que será o `--root`) e devolve o
/// caminho do transcript principal.
pub fn gerar(raiz: &Path) -> PathBuf {
    copiar(&fixture("session_deep"), raiz);
    let transcript = raiz.join(PROJETO).join(format!("{SESSAO}.jsonl"));
    let dir = dir_agentes(&transcript);

    // Molde: o primeiro agente da fixture-base (transcript e meta).
    let molde_id = "a0000000000000001";
    let molde_jsonl =
        fs::read_to_string(dir.join(format!("agent-{molde_id}.jsonl"))).expect("molde jsonl");
    let molde_meta =
        fs::read_to_string(dir.join(format!("agent-{molde_id}.meta.json"))).expect("molde meta");

    let existentes = fs::read_dir(&dir)
        .expect("ler subagents")
        .filter(|e| {
            e.as_ref()
                .ok()
                .and_then(|e| e.file_name().into_string().ok())
                .is_some_and(|n| n.starts_with("agent-") && n.ends_with(".jsonl"))
        })
        .count();
    for n in 100..(100 + AGENTES - existentes) {
        let id = id_sintetico(n);
        fs::write(
            dir.join(format!("agent-{id}.jsonl")),
            molde_jsonl.replace(molde_id, &id),
        )
        .expect("gravar agente");
        let meta = molde_meta.replace(molde_id, &id).replace(
            "toolu_21ae632410a1223d94ea36d1",
            &format!("toolu_carga_{n}"),
        );
        fs::write(dir.join(format!("agent-{id}.meta.json")), meta).expect("gravar meta");
    }

    let mut corpo = fs::read_to_string(&transcript).expect("ler principal");
    if !corpo.ends_with('\n') {
        corpo.push('\n');
    }
    for i in 0..PARES {
        let minutos = i / 60;
        let segundos = i % 60;
        let carimbo = format!("2026-11-10T08:{minutos:02}:{segundos:02}.000Z");
        corpo.push_str(&format!(
            r#"{{"type":"user","sessionId":"{SESSAO}","timestamp":"{carimbo}","message":{{"role":"user","content":"pergunta {i}"}}}}"#
        ));
        corpo.push('\n');
        corpo.push_str(&format!(
            r#"{{"type":"assistant","sessionId":"{SESSAO}","timestamp":"{carimbo}","message":{{"id":"msg_carga_{i}","role":"assistant","model":"claude-opus-5","content":[{{"type":"text","text":"resposta {i}"}}],"stop_reason":"end_turn","usage":{{"input_tokens":2,"output_tokens":10,"cache_read_input_tokens":100,"cache_creation_input_tokens":5}}}}}}"#
        ));
        corpo.push('\n');
    }
    fs::write(&transcript, corpo).expect("gravar principal");
    transcript
}
