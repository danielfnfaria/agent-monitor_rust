//! 11.2: a fixture de carga gerada em tempo de teste.

mod comum;

use app::leitor::LeitorIncremental;
use app::nos::descobrir_nos;
use app::observador::{INTERVALO_OBSOLESCENCIA, Observador, TETO_LOG_PADRAO};
use comum::carga::{self, AGENTES};
use comum::*;
use std::fs;
use std::time::Duration;

#[test]
fn carga_tem_36_agentes_sem_linha_malformada_e_36_nos() {
    let tmp = Temporario::novo();
    let transcript = carga::gerar(&tmp.caminho().join("claude"));
    let dir = dir_agentes(&transcript);

    let arquivos: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .filter(|n| n.starts_with("agent-") && n.ends_with(".jsonl"))
        .collect();
    assert_eq!(arquivos.len(), AGENTES);

    // Camada anticorrupção: nenhum transcript (principal ou de agente) tem linha malformada.
    let mut leitor = LeitorIncremental::novo(&transcript);
    leitor.ler_novas().unwrap();
    assert_eq!(leitor.malformadas(), 0, "principal");
    for nome in &arquivos {
        let mut leitor = LeitorIncremental::novo(dir.join(nome));
        leitor.ler_novas().unwrap();
        assert_eq!(leitor.malformadas(), 0, "{nome}");
    }

    assert_eq!(
        descobrir_nos(&dir_da_sessao(&transcript)).unwrap().len(),
        AGENTES
    );
}

#[test]
fn carga_enche_o_log_no_teto_e_produz_36_nos_no_observador() {
    let tmp = Temporario::novo();
    let transcript = carga::gerar(&tmp.caminho().join("claude"));
    let (_, observador) = Observador::iniciar(
        &transcript,
        Duration::from_millis(200),
        INTERVALO_OBSOLESCENCIA,
        TETO_LOG_PADRAO,
    )
    .unwrap();
    assert_eq!(observador.nos().len(), AGENTES);
    assert_eq!(observador.estado().log().len(), TETO_LOG_PADRAO);
}

fn dir_da_sessao(transcript: &std::path::Path) -> std::path::PathBuf {
    transcript.with_extension("")
}

/// Não é teste: gera a fixture de carga no diretório dado por `CARGA_DESTINO`,
/// para a medição do binário `--release` (11.4). `cargo test -- --ignored gerar_carga_para_medicao`.
#[test]
#[ignore = "só para a medição de CPU (11.4)"]
fn gerar_carga_para_medicao() {
    let destino = std::env::var("CARGA_DESTINO").expect("defina CARGA_DESTINO");
    carga::gerar(std::path::Path::new(&destino));
}
