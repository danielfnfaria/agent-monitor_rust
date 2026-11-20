//! 6.3: o binário sai com código diferente de zero nos erros de fronteira.

mod comum;

use comum::*;
use std::fs;
use std::process::Command;

fn binario() -> Command {
    Command::new(env!("CARGO_BIN_EXE_app"))
}

#[test]
fn binario_diretorio_vazio_sai_com_erro() {
    let tmp = Temporario::novo();
    let root = tmp.caminho().join("claude");
    fs::create_dir_all(root.join("projects")).unwrap();
    let saida = binario()
        .current_dir(tmp.caminho())
        .args(["--root", &root.to_string_lossy()])
        .output()
        .unwrap();
    assert_ne!(saida.status.code(), Some(0));
    let erro = String::from_utf8_lossy(&saida.stderr);
    assert!(erro.contains("não há sessão para observar"), "{erro}");
}

#[test]
fn binario_alvo_inexistente_sai_com_erro() {
    let tmp = Temporario::novo();
    let root = tmp.caminho().join("claude");
    copiar(&fixture("session_basic"), &root);
    let saida = binario()
        .args(["--root", &root.to_string_lossy(), "--sessao", "fantasma"])
        .output()
        .unwrap();
    assert_ne!(saida.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&saida.stderr).contains("alvo inválido"));
}

#[test]
fn binario_sessao_existente_sai_com_zero() {
    let tmp = Temporario::novo();
    let root = tmp.caminho().join("claude");
    copiar(&fixture("session_basic"), &root);
    let saida = binario()
        .args([
            "--root",
            &root.to_string_lossy(),
            "--projeto",
            "/Users/dev/proj.demo",
        ])
        .output()
        .unwrap();
    assert_eq!(saida.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&saida.stdout).contains("sessão escolhida"));
}
