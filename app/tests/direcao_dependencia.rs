//! Teste de fumaça da direção da dependência (D1): o `nucleo` não pode
//! declarar nenhum adapter nem biblioteca de TUI no seu `Cargo.toml`.

const PROIBIDAS: [&str; 5] = ["serde_json", "serde", "toml", "ratatui", "crossterm"];
const TABELAS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

#[test]
fn core_nao_depende_de_adapters_nem_tui() {
    let caminho = concat!(env!("CARGO_MANIFEST_DIR"), "/../nucleo/Cargo.toml");
    let texto = std::fs::read_to_string(caminho).expect("nucleo/Cargo.toml legível");
    let manifesto: toml::Table = texto.parse().expect("nucleo/Cargo.toml é TOML válido");

    let mut violacoes = Vec::new();
    for tabela in TABELAS {
        if let Some(deps) = manifesto.get(tabela).and_then(|v| v.as_table()) {
            for nome in PROIBIDAS {
                if deps.contains_key(nome) {
                    violacoes.push(format!("[{tabela}] {nome}"));
                }
            }
        }
    }
    assert!(
        violacoes.is_empty(),
        "nucleo/Cargo.toml declara dependência proibida: {violacoes:?}"
    );
}
