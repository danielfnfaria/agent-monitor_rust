//! 11.1: o modo headless imprime o resumo por rodada e termina com código 0.

mod comum;

use comum::*;
use std::process::Command;

#[test]
fn headless_imprime_resumo_e_sai_com_zero() {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, "session_basic");
    let saida = Command::new(env!("CARGO_BIN_EXE_app"))
        .args(["--headless", "--duration", "0.5", "--interval", "100"])
        .arg(&transcript)
        .output()
        .unwrap();
    assert_eq!(
        saida.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&saida.stderr)
    );
    let texto = String::from_utf8_lossy(&saida.stdout);
    for esperado in [
        "rodada 0:",
        "concluídos=1",
        "sessão ociosa",
        "tokens entrada=10",
        "não reconhecidas=38",
        "medição:",
    ] {
        assert!(texto.contains(esperado), "faltou {esperado:?} em:\n{texto}");
    }
}

#[test]
fn headless_sem_recalculo_nao_imprime_estado_derivado() {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, "session_basic");
    let saida = Command::new(env!("CARGO_BIN_EXE_app"))
        .args(["--headless", "--duration", "0.3", "--sem-recalculo"])
        .arg(&transcript)
        .output()
        .unwrap();
    assert_eq!(saida.status.code(), Some(0));
    let texto = String::from_utf8_lossy(&saida.stdout);
    assert!(
        texto.contains("sem recálculo") && !texto.contains("agentes em_execução"),
        "{texto}"
    );
}
