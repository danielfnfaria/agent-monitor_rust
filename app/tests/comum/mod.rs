//! Utilitários de teste: diretório temporário sem dependência extra.
#![allow(dead_code)]

pub mod carga;

use nucleo::Evento;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static CONTADOR: AtomicU64 = AtomicU64::new(0);

pub struct Temporario(pub PathBuf);

impl Temporario {
    pub fn novo() -> Self {
        let n = CONTADOR.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("agent-monitor-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).expect("criar temporário");
        Self(dir)
    }

    pub fn caminho(&self) -> &Path {
        &self.0
    }
}

impl Drop for Temporario {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn fixture(nome: &str) -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "..", "tests", "fixtures", nome]
        .iter()
        .collect()
}

pub fn copiar(origem: &Path, destino: &Path) {
    fs::create_dir_all(destino).expect("criar destino");
    for entrada in fs::read_dir(origem).expect("ler origem") {
        let entrada = entrada.expect("entrada");
        let alvo = destino.join(entrada.file_name());
        if entrada.path().is_dir() {
            copiar(&entrada.path(), &alvo);
        } else {
            fs::copy(entrada.path(), alvo).expect("copiar");
        }
    }
}

/// Linha de prompt do usuário, válida para a camada anticorrupção.
pub fn linha_prompt(texto: &str) -> String {
    format!(
        r#"{{"type":"user","sessionId":"sessao-teste","timestamp":"2026-11-20T18:44:32.754Z","message":{{"role":"user","content":"{texto}"}}}}"#
    )
}

pub fn anexar(caminho: &Path, texto: &str) {
    let mut arquivo = OpenOptions::new()
        .append(true)
        .open(caminho)
        .expect("abrir para anexar");
    arquivo.write_all(texto.as_bytes()).expect("anexar");
}

pub fn prompts(eventos: &[Evento]) -> Vec<String> {
    eventos
        .iter()
        .filter_map(|e| match e {
            Evento::PromptUsuario { resumo, .. } => Some(resumo.clone()),
            _ => None,
        })
        .collect()
}

// --- sessões copiadas para diretório temporário (fase D) ---

pub const SESSAO: &str = "5e55105e-0000-4000-8000-000000000001";
const PROJETO: &str = "projects/-Users-dev-proj-demo";

/// Copia a fixture para um temporário e devolve o caminho do transcript principal.
pub fn copiar_sessao(tmp: &Temporario, fixture_nome: &str) -> PathBuf {
    let root = tmp.caminho().join("claude");
    copiar(&fixture(fixture_nome), &root);
    root.join(PROJETO).join(format!("{SESSAO}.jsonl"))
}

pub fn dir_agentes(transcript: &Path) -> PathBuf {
    transcript.with_extension("").join("subagents")
}

pub fn transcript_agente(transcript: &Path, id: &str) -> PathBuf {
    dir_agentes(transcript).join(format!("agent-{id}.jsonl"))
}

pub fn meta_agente(transcript: &Path, id: &str) -> PathBuf {
    dir_agentes(transcript).join(format!("agent-{id}.meta.json"))
}

/// Define o mtime como "agora - segundos_atras" (só em cópias temporárias).
pub fn mtime_atras(caminho: &Path, segundos_atras: u64) {
    let t = std::time::SystemTime::now() - std::time::Duration::from_secs(segundos_atras);
    let f = OpenOptions::new()
        .write(true)
        .open(caminho)
        .expect("abrir para mtime");
    f.set_times(std::fs::FileTimes::new().set_modified(t))
        .expect("definir mtime");
}

/// Deixa o transcript e o meta do agente "frios" (muito antigos).
pub fn esfriar_agente(transcript: &Path, id: &str) {
    mtime_atras(&transcript_agente(transcript, id), 9_000);
    if meta_agente(transcript, id).exists() {
        mtime_atras(&meta_agente(transcript, id), 9_000);
    }
}

/// Reescreve o meta do agente aplicando `f` ao JSON (o mtime vira "agora").
pub fn reescrever_meta(transcript: &Path, id: &str, f: impl FnOnce(&mut serde_json::Value)) {
    let caminho = meta_agente(transcript, id);
    let mut valor: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&caminho).expect("ler meta"))
            .expect("meta válido");
    f(&mut valor);
    fs::write(
        &caminho,
        serde_json::to_string_pretty(&valor).expect("serializar"),
    )
    .expect("gravar meta");
}

pub fn substituir_arquivo(arq: &Path, novo: &str) {
    let provisorio = arq.with_extension("novo");
    fs::write(&provisorio, novo).expect("gravar provisório");
    fs::rename(&provisorio, arq).expect("substituir");
}
