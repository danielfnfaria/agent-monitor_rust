//! Descoberta da sessão alvo (6.1, 6.2, 6.3). Somente leitura.
//!
//! O root do `~/.claude` é parâmetro: os testes passam a árvore da fixture.

use nucleo::SessionId;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Converte um caminho de trabalho no nome do diretório de projeto:
/// todo caractere não alfanumérico (Unicode) vira `-`, um por caractere.
pub fn nome_diretorio_projeto(caminho: &str) -> String {
    caminho
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect()
}

/// O que o usuário pediu, em ordem de precedência.
#[derive(Debug, Clone, Default)]
pub struct Pedido {
    pub arquivo: Option<PathBuf>,
    pub sessao: Option<String>,
    /// Caminho de trabalho do projeto (convertido por [`nome_diretorio_projeto`]).
    pub projeto: Option<PathBuf>,
    pub diretorio_corrente: PathBuf,
}

/// Qual precedência resolveu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origem {
    ArquivoExplicito,
    IdentificadorDeSessao,
    DiretorioDeProjeto,
    DiretorioCorrente,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessaoEscolhida {
    pub caminho: PathBuf,
    pub sessao: SessionId,
    pub origem: Origem,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErroDescoberta {
    /// Alvo explícito que não existe: nunca cai para outra sessão.
    AlvoInexistente {
        tipo: &'static str,
        alvo: String,
        procurou: PathBuf,
    },
    /// O alvo resolveu, mas não há transcript nele.
    NenhumaSessao {
        procurou: PathBuf,
    },
    /// Existe, mas não pode ser lido.
    SemPermissao {
        caminho: PathBuf,
    },
    Io {
        caminho: PathBuf,
        mensagem: String,
    },
}

impl fmt::Display for ErroDescoberta {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlvoInexistente {
                tipo,
                alvo,
                procurou,
            } => write!(
                f,
                "alvo inválido: {tipo} '{alvo}' não existe (procurei em {})",
                procurou.display()
            ),
            Self::NenhumaSessao { procurou } => write!(
                f,
                "não há sessão para observar (procurei em {})",
                procurou.display()
            ),
            Self::SemPermissao { caminho } => {
                write!(f, "sem permissão de leitura em {}", caminho.display())
            }
            Self::Io { caminho, mensagem } => {
                write!(f, "erro ao ler {}: {mensagem}", caminho.display())
            }
        }
    }
}

impl std::error::Error for ErroDescoberta {}

fn erro_io(caminho: &Path, e: std::io::Error) -> ErroDescoberta {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        ErroDescoberta::SemPermissao {
            caminho: caminho.to_path_buf(),
        }
    } else {
        ErroDescoberta::Io {
            caminho: caminho.to_path_buf(),
            mensagem: e.to_string(),
        }
    }
}

fn sessao_do_arquivo(caminho: &Path) -> SessionId {
    SessionId::new(
        caminho
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default(),
    )
}

/// Resolve exatamente um transcript. `root` é o equivalente de `~/.claude`.
pub fn resolver(root: &Path, pedido: &Pedido) -> Result<SessaoEscolhida, ErroDescoberta> {
    let projetos = root.join("projects");
    if let Some(arquivo) = &pedido.arquivo {
        match fs::metadata(arquivo) {
            Ok(m) if m.is_file() => {}
            Ok(_) => {
                return Err(ErroDescoberta::AlvoInexistente {
                    tipo: "arquivo",
                    alvo: arquivo.display().to_string(),
                    procurou: arquivo.clone(),
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(ErroDescoberta::AlvoInexistente {
                    tipo: "arquivo",
                    alvo: arquivo.display().to_string(),
                    procurou: arquivo.clone(),
                });
            }
            Err(e) => return Err(erro_io(arquivo, e)),
        }
        return Ok(SessaoEscolhida {
            caminho: arquivo.clone(),
            sessao: sessao_do_arquivo(arquivo),
            origem: Origem::ArquivoExplicito,
        });
    }
    if let Some(id) = &pedido.sessao {
        let nome = format!("{id}.jsonl");
        // Um identificador nunca contém separador: evita escapar de `projects/`.
        let valido = !id.is_empty() && !id.contains(['/', '\\']) && id != "." && id != "..";
        if valido {
            for dir in listar_diretorios(&projetos)? {
                let candidato = dir.join(&nome);
                if candidato.is_file() {
                    return Ok(SessaoEscolhida {
                        caminho: candidato,
                        sessao: SessionId::new(id.clone()),
                        origem: Origem::IdentificadorDeSessao,
                    });
                }
            }
        }
        return Err(ErroDescoberta::AlvoInexistente {
            tipo: "sessão",
            alvo: id.clone(),
            procurou: projetos,
        });
    }
    if let Some(projeto) = &pedido.projeto {
        let dir = projetos.join(nome_diretorio_projeto(&projeto.to_string_lossy()));
        if !dir.is_dir() {
            return Err(ErroDescoberta::AlvoInexistente {
                tipo: "diretório de projeto",
                alvo: projeto.display().to_string(),
                procurou: dir,
            });
        }
        return mais_recente(&dir, Origem::DiretorioDeProjeto);
    }
    let dir = projetos.join(nome_diretorio_projeto(
        &pedido.diretorio_corrente.to_string_lossy(),
    ));
    mais_recente(&dir, Origem::DiretorioCorrente)
}

fn listar_diretorios(projetos: &Path) -> Result<Vec<PathBuf>, ErroDescoberta> {
    let entradas = match fs::read_dir(projetos) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(erro_io(projetos, e)),
    };
    let mut dirs: Vec<PathBuf> = entradas
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    Ok(dirs)
}

/// Transcript `*.jsonl` de modificação mais recente (empate: maior nome).
/// Só olha o nível do diretório: `subagents/` fica fora.
fn mais_recente(dir: &Path, origem: Origem) -> Result<SessaoEscolhida, ErroDescoberta> {
    let nenhuma = || ErroDescoberta::NenhumaSessao {
        procurou: dir.to_path_buf(),
    };
    let entradas = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(nenhuma()),
        Err(e) => return Err(erro_io(dir, e)),
    };
    let mut melhor: Option<(SystemTime, PathBuf)> = None;
    for entrada in entradas.filter_map(Result::ok) {
        let caminho = entrada.path();
        if caminho.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        let Ok(mtime) = entrada.metadata().and_then(|m| m.modified()) else {
            continue;
        };
        if !caminho.is_file() {
            continue;
        }
        if melhor
            .as_ref()
            .is_none_or(|(m, p)| (mtime, &caminho) > (*m, p))
        {
            melhor = Some((mtime, caminho));
        }
    }
    let (_, caminho) = melhor.ok_or_else(nenhuma)?;
    Ok(SessaoEscolhida {
        sessao: sessao_do_arquivo(&caminho),
        caminho,
        origem,
    })
}
