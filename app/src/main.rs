use app::descoberta::{Pedido, resolver};
use app::headless::{self, Config};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const USO: &str = "uso: app [--arquivo CAMINHO | --sessao ID | --projeto DIR] [--root DIR]\n       app --headless [--duration S] [--interval MS] [--sem-recalculo] [--silencioso] [ALVO]\n       ALVO: caminho de um transcript .jsonl, ou identificador de sessão";

fn main() -> ExitCode {
    match executar() {
        Ok(()) => ExitCode::SUCCESS,
        Err(mensagem) => {
            eprintln!("{mensagem}");
            ExitCode::from(2)
        }
    }
}

fn executar() -> Result<(), String> {
    let mut pedido = Pedido {
        diretorio_corrente: std::env::current_dir().map_err(|e| e.to_string())?,
        ..Pedido::default()
    };
    let mut root: Option<PathBuf> = None;
    let mut headless = false;
    let mut config = Config::padrao(Duration::from_secs(10));
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut valor = || {
            args.next()
                .ok_or_else(|| format!("{flag} exige um valor\n{USO}"))
        };
        match flag.as_str() {
            "--arquivo" => pedido.arquivo = Some(PathBuf::from(valor()?)),
            "--sessao" => pedido.sessao = Some(valor()?),
            "--projeto" => pedido.projeto = Some(PathBuf::from(valor()?)),
            "--root" => root = Some(PathBuf::from(valor()?)),
            "--headless" => headless = true,
            "--duration" => config.duracao = segundos(&valor()?)?,
            "--interval" => config.intervalo = milissegundos(&valor()?)?,
            "--sem-recalculo" => config.recalcular = false,
            "--silencioso" => config.por_rodada = false,
            alvo if !alvo.starts_with("--") => {
                if Path::new(alvo).is_file() {
                    pedido.arquivo = Some(PathBuf::from(alvo));
                } else {
                    pedido.sessao = Some(alvo.to_owned());
                }
            }
            outro => return Err(format!("argumento desconhecido: {outro}\n{USO}")),
        }
    }
    let root = match root {
        Some(r) => r,
        None => PathBuf::from(std::env::var_os("HOME").ok_or("HOME não definido; use --root")?)
            .join(".claude"),
    };
    let escolhida = resolver(&root, &pedido).map_err(|e| e.to_string())?;
    if headless {
        let saida = &mut std::io::stdout().lock();
        headless::executar(&escolhida.caminho, &config, saida).map_err(|e| match e.kind() {
            std::io::ErrorKind::PermissionDenied => {
                format!(
                    "sem permissão de leitura em {}",
                    escolhida.caminho.display()
                )
            }
            _ => format!("erro ao ler {}: {e}", escolhida.caminho.display()),
        })?;
        return Ok(());
    }
    println!(
        "sessão escolhida: {} ({})",
        escolhida.sessao.as_str(),
        escolhida.caminho.display()
    );
    Ok(())
}

fn segundos(texto: &str) -> Result<Duration, String> {
    texto
        .parse::<f64>()
        .ok()
        .filter(|s| s.is_finite() && *s >= 0.0)
        .map(Duration::from_secs_f64)
        .ok_or_else(|| format!("duração inválida: {texto}\n{USO}"))
}

fn milissegundos(texto: &str) -> Result<Duration, String> {
    texto
        .parse::<u64>()
        .ok()
        .filter(|ms| *ms > 0)
        .map(Duration::from_millis)
        .ok_or_else(|| format!("intervalo inválido: {texto}\n{USO}"))
}
