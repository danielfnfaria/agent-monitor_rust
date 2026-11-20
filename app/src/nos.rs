//! Descoberta de nós a partir do disco (D3): um nó por `agent-<id>.jsonl`.
//!
//! A chave é o `<id>` **do nome do arquivo**, nunca o `toolUseId`. Só leitura:
//! lista diretórios, lê o meta e consulta mtimes.

use chrono::{DateTime, Utc};
use nucleo::{AgentId, MetaAgente, NoAgente, ToolUseId};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Um nó e o caminho do transcript que o originou.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoDescoberto {
    pub no: NoAgente,
    pub transcript: PathBuf,
}

/// Diretório dos agentes de uma sessão: o transcript sem a extensão
/// (`<sessao>.jsonl` -> `<sessao>/`).
pub fn diretorio_da_sessao(transcript: &Path) -> PathBuf {
    transcript.with_extension("")
}

fn mtime(caminho: &Path) -> io::Result<DateTime<Utc>> {
    fs::metadata(caminho)?.modified().map(DateTime::<Utc>::from)
}

/// `agent-<id>.jsonl` -> `<id>`. O `.meta.json` não termina em `.jsonl`.
fn id_do_arquivo(nome: &str) -> Option<&str> {
    let id = nome.strip_prefix("agent-")?.strip_suffix(".jsonl")?;
    (!id.is_empty()).then_some(id)
}

fn texto(valor: &Value, chave: &str) -> Option<String> {
    valor.get(chave)?.as_str().map(str::to_owned)
}

/// Chave de invalidação do cache do meta, tirada de um único `stat`.
///
/// Medido em APFS (tarefa 11.5): o mtime tem resolução de nanossegundos e
/// distinguiu 4.000 de 4.000 reescritas imediatas, inclusive de mesmo tamanho.
/// Ainda assim a chave inclui tamanho e inode, sem custo extra (mesmo `stat`),
/// porque outros sistemas de arquivos têm mtime grosseiro (1 s em HFS+/ext3) e
/// uma reescrita na mesma janela passaria despercebida: o agente retomado
/// voltaria a ficar preso em "concluído" (achado nº 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ChaveMeta {
    mtime: DateTime<Utc>,
    tamanho: u64,
    inode: u64,
}

fn chave_do_meta(caminho: &Path) -> io::Result<ChaveMeta> {
    let m = fs::metadata(caminho)?;
    Ok(ChaveMeta {
        mtime: m.modified().map(DateTime::<Utc>::from)?,
        tamanho: m.len(),
        inode: m.ino(),
    })
}

/// Lê o snapshot do meta. Ausente, ilegível ou ainda pela metade vira `None`
/// (campos desconhecidos, não padrões inventados); a próxima rodada relê.
fn ler_meta(caminho: &Path) -> io::Result<Option<MetaAgente>> {
    let conteudo = match fs::read_to_string(caminho) {
        Ok(c) => c,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let Ok(valor) = serde_json::from_str::<Value>(&conteudo) else {
        return Ok(None);
    };
    Ok(Some(MetaAgente {
        tipo: texto(&valor, "agentType"),
        descricao: texto(&valor, "description"),
        tool_use_id: texto(&valor, "toolUseId").map(ToolUseId::new),
        profundidade: valor
            .get("spawnDepth")
            .and_then(Value::as_u64)
            .and_then(|d| u32::try_from(d).ok()),
        pai: texto(&valor, "parentAgentId").map(AgentId::new),
        modelo: texto(&valor, "model"),
        concluido: valor.get("finished").and_then(Value::as_bool),
        interrompido_pelo_usuario: valor.get("stoppedByUser").and_then(Value::as_bool),
    }))
}

/// Cache do snapshot do meta por arquivo (11.5). É **cache, não estado**: só
/// evita reler e reparsear um arquivo que não mudou; o estado do agente segue
/// derivado a cada rodada de (snapshot, mtimes, agora) (D5). Só snapshots
/// legíveis entram: meta pela metade nunca é guardado, e a próxima rodada relê.
#[derive(Debug, Default)]
pub struct Descobridor {
    meta: HashMap<PathBuf, (ChaveMeta, MetaAgente)>,
}

impl Descobridor {
    pub fn novo() -> Self {
        Self::default()
    }

    /// Faz `stat` (barato) e só lê + parseia quando a chave mudou. Devolve o
    /// snapshot e o mtime do meta.
    fn meta(&mut self, caminho: &Path) -> io::Result<(Option<MetaAgente>, Option<DateTime<Utc>>)> {
        let chave = match chave_do_meta(caminho) {
            Ok(c) => c,
            Err(e) => {
                self.meta.remove(caminho);
                return if e.kind() == io::ErrorKind::NotFound {
                    Ok((None, None))
                } else {
                    Err(e)
                };
            }
        };
        if let Some((guardada, meta)) = self.meta.get(caminho) {
            if *guardada == chave {
                return Ok((Some(meta.clone()), Some(chave.mtime)));
            }
        }
        // `stat` antes da leitura: se o arquivo mudar entre os dois, o conteúdo
        // novo fica sob a chave velha e a rodada seguinte relê (erra para o lado seguro).
        let meta = ler_meta(caminho)?;
        match &meta {
            Some(m) => {
                self.meta.insert(caminho.to_owned(), (chave, m.clone()));
            }
            None => {
                self.meta.remove(caminho);
            }
        }
        Ok((meta, Some(chave.mtime)))
    }

    /// Descobre os nós sob `dir_sessao`, em qualquer profundidade. Diretório
    /// inexistente não é erro: a sessão simplesmente não tem agentes. Nó cujo
    /// transcript sumiu no meio da varredura é ignorado (a próxima rodada decide).
    pub fn descobrir(&mut self, dir_sessao: &Path) -> io::Result<Vec<NoDescoberto>> {
        let mut arquivos = Vec::new();
        varrer(dir_sessao, &mut arquivos)?;
        arquivos.sort();
        let mut nos: BTreeMap<AgentId, NoDescoberto> = BTreeMap::new();
        for transcript in arquivos {
            let Some(id) = transcript
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(id_do_arquivo)
            else {
                continue;
            };
            let id = AgentId::new(id);
            if nos.contains_key(&id) {
                continue;
            }
            let mtime_transcript = match mtime(&transcript) {
                Ok(m) => Some(m),
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            };
            let (meta, mtime_meta) = self.meta(&transcript.with_extension("meta.json"))?;
            nos.insert(
                id.clone(),
                NoDescoberto {
                    no: NoAgente {
                        id,
                        meta,
                        mtime_meta,
                        mtime_transcript,
                    },
                    transcript,
                },
            );
        }
        // Meta de agente que sumiu do disco não fica no cache.
        let vivos: std::collections::HashSet<PathBuf> = nos
            .values()
            .map(|n| n.transcript.with_extension("meta.json"))
            .collect();
        self.meta.retain(|caminho, _| vivos.contains(caminho));
        Ok(nos.into_values().collect())
    }
}

fn varrer(dir: &Path, achados: &mut Vec<PathBuf>) -> io::Result<()> {
    let entradas = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for entrada in entradas {
        let entrada = entrada?;
        // `file_type` vem do próprio `readdir`; `Path::is_dir` faria um `stat` por entrada.
        let eh_dir = entrada.file_type()?.is_dir();
        let caminho = entrada.path();
        if eh_dir {
            varrer(&caminho, achados)?;
        } else if caminho
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(id_do_arquivo)
            .is_some()
        {
            achados.push(caminho);
        }
    }
    Ok(())
}

/// Descoberta sem cache (cada chamada relê todos os meta). A observação
/// contínua usa [`Descobridor`].
pub fn descobrir_nos(dir_sessao: &Path) -> io::Result<Vec<NoDescoberto>> {
    Descobridor::novo().descobrir(dir_sessao)
}
