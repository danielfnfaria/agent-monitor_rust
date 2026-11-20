//! 10.1 a 10.3: observação sem efeito colateral. Sempre sobre cópia estática
//! (achado 17); nada aqui toca o `~/.claude` real.

mod comum;

use app::descoberta::{Pedido, resolver};
use app::observador::{INTERVALO_OBSOLESCENCIA, Observador, TETO_LOG_PADRAO, agora};
use comum::*;
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

// --- 10.1: auditoria de acesso ---

fn fontes(dir: &Path, achados: &mut Vec<PathBuf>) {
    for entrada in fs::read_dir(dir).unwrap() {
        let caminho = entrada.unwrap().path();
        if caminho.is_dir() {
            fontes(&caminho, achados);
        } else if caminho.extension().is_some_and(|e| e == "rs") {
            achados.push(caminho);
        }
    }
}

#[test]
fn nao_interferencia_auditoria_so_abre_para_leitura() {
    let mut arquivos = Vec::new();
    fontes(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut arquivos,
    );
    assert!(!arquivos.is_empty());
    let proibidos = [
        "File::create",
        "fs::write",
        "fs::remove",
        "fs::rename",
        "fs::copy",
        "fs::create_dir",
        "fs::set_permissions",
        ".write(true)",
        ".append(true)",
        ".create(true)",
        ".create_new(true)",
        ".truncate(true)",
        "std::net",
    ];
    for arquivo in arquivos {
        let texto = fs::read_to_string(&arquivo).unwrap();
        for proibido in proibidos {
            assert!(
                !texto.contains(proibido),
                "{} usa {proibido}",
                arquivo.display()
            );
        }
        // Todo OpenOptions declara `.read(true)`.
        if texto.contains("OpenOptions::new()") {
            assert!(
                texto.contains(".read(true)"),
                "{}: OpenOptions sem read",
                arquivo.display()
            );
        }
    }
}

#[test]
fn nao_interferencia_sem_crate_de_rede_no_lock() {
    let lock = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("Cargo.lock"),
    )
    .unwrap();
    let nomes: Vec<&str> = lock
        .lines()
        .filter_map(|l| l.strip_prefix("name = \"")?.strip_suffix('"'))
        .collect();
    let rede = [
        "tokio",
        "hyper",
        "reqwest",
        "ureq",
        "h2",
        "mio",
        "socket2",
        "openssl",
        "rustls",
        "native-tls",
        "curl",
        "isahc",
        "surf",
        "attohttpc",
        "async-std",
        "smol",
        "tonic",
        "http",
    ];
    for nome in nomes {
        assert!(!rede.contains(&nome), "crate de rede no Cargo.lock: {nome}");
    }
}

// --- 10.2: não interferência sobre cópia estática ---

#[derive(Debug, PartialEq, Eq)]
struct Retrato {
    diretorio: bool,
    tamanho: u64,
    mtime: Option<SystemTime>,
    modo: u32,
    conteudo: Option<Vec<u8>>,
}

fn retratar(raiz: &Path) -> BTreeMap<PathBuf, Retrato> {
    let mut mapa = BTreeMap::new();
    fn visitar(raiz: &Path, atual: &Path, mapa: &mut BTreeMap<PathBuf, Retrato>) {
        for entrada in fs::read_dir(atual).unwrap() {
            let caminho = entrada.unwrap().path();
            let meta = fs::metadata(&caminho).unwrap();
            let relativo = caminho.strip_prefix(raiz).unwrap().to_path_buf();
            mapa.insert(
                relativo,
                Retrato {
                    diretorio: meta.is_dir(),
                    tamanho: meta.len(),
                    mtime: meta.modified().ok(),
                    modo: meta.mode(),
                    conteudo: (!meta.is_dir()).then(|| fs::read(&caminho).unwrap()),
                },
            );
            if meta.is_dir() {
                visitar(raiz, &caminho, mapa);
            }
        }
    }
    visitar(raiz, raiz, &mut mapa);
    mapa
}

fn fixtures() -> Vec<String> {
    let mut nomes: Vec<String> = fs::read_dir(fixture(""))
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    nomes.sort();
    nomes
}

#[test]
fn nao_interferencia_diretorio_de_dados_intacto_em_todas_as_fixtures() {
    let nomes = fixtures();
    assert!(nomes.len() >= 10, "{nomes:?}");
    for nome in nomes {
        let tmp = Temporario::novo();
        let root = tmp.caminho().join("claude");
        copiar(&fixture(&nome), &root);
        let antes = retratar(&root);
        assert!(!antes.is_empty(), "{nome}");

        let pedido = Pedido {
            diretorio_corrente: tmp.caminho().to_path_buf(),
            ..Pedido::default()
        };
        let escolhida = resolver(
            &root,
            &Pedido {
                sessao: Some(SESSAO.into()),
                ..pedido
            },
        )
        .unwrap_or_else(|e| panic!("{nome}: {e}"));
        let (mut sondador, mut observador) = Observador::iniciar(
            &escolhida.caminho,
            Duration::from_millis(10),
            INTERVALO_OBSOLESCENCIA,
            TETO_LOG_PADRAO,
        )
        .unwrap_or_else(|e| panic!("{nome}: {e}"));
        for _ in 0..3 {
            let rodada = sondador.sondar().unwrap();
            observador.atualizar(rodada);
            let agora = agora();
            let _ = observador.arvore(agora).contagem();
            let _ = observador.ocupada(agora);
        }

        let depois = retratar(&root);
        assert_eq!(antes, depois, "a observação alterou a cópia de {nome}");
    }
}

// --- 10.3: transcript sem permissão de leitura ---

struct RestauraPermissao(PathBuf, u32);

impl Drop for RestauraPermissao {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(self.1));
    }
}

#[test]
fn nao_interferencia_transcript_sem_permissao_de_leitura() {
    // SAFETY: `geteuid` não tem pré-condições.
    if unsafe { libc::geteuid() } == 0 {
        eprintln!("pulado: rodando como root, chmod 000 não impede a leitura");
        return;
    }
    let tmp = Temporario::novo();
    let root = tmp.caminho().join("claude");
    let transcript = copiar_sessao(&tmp, "session_basic");
    let modo_original = fs::metadata(&transcript).unwrap().mode() & 0o7777;
    let _restaura = RestauraPermissao(transcript.clone(), modo_original);
    fs::set_permissions(&transcript, fs::Permissions::from_mode(0o000)).unwrap();

    // O modo headless é o que lê o transcript; sem `--headless` o binário só resolve a sessão.
    let saida = Command::new(env!("CARGO_BIN_EXE_app"))
        .args(["--root", &root.to_string_lossy()])
        .args(["--headless", "--duration", "0.2", "--sessao", SESSAO])
        .output()
        .unwrap();
    assert_ne!(saida.status.code(), Some(0));
    let erro = String::from_utf8_lossy(&saida.stderr);
    assert!(erro.contains("sem permissão de leitura"), "{erro}");
    assert!(erro.contains(&*transcript.to_string_lossy()), "{erro}");
    // `ls -l` igual antes e depois: o binário não mexeu na permissão.
    assert_eq!(fs::metadata(&transcript).unwrap().mode() & 0o7777, 0o000);
}
