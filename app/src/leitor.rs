//! Leitura incremental de um arquivo de transcript (5.1, 5.2, 5.3).
//!
//! Somente leitura: o arquivo é aberto com `OpenOptions` sem `write`, `create`
//! nem `append`. Guarda o offset, devolve só linhas completas e retém a cauda
//! sem `\n` até ela completar. Detecta arquivo encolhido ou substituído
//! (identidade `dev` + `inode`) e recomeça do zero.

use crate::traducao::Tradutor;
use nucleo::Evento;
use std::fs::OpenOptions;
use std::io::{self, Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Resultado de uma rodada de leitura.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Rodada {
    /// Eventos novos, cada um entregue uma única vez.
    pub eventos: Vec<Evento>,
    /// O arquivo encolheu ou foi substituído: a leitura recomeçou do zero e
    /// `eventos` é a reconstrução completa. Quem acumula estado deve descartá-lo.
    pub reiniciou: bool,
    /// Linhas não reconhecidas do arquivo até o fim desta rodada (o contador
    /// zera junto com o tradutor quando a leitura reinicia).
    pub nao_reconhecidas: u64,
}

#[derive(Debug)]
pub struct LeitorIncremental {
    caminho: PathBuf,
    /// Bytes já lidos do arquivo, incluindo a cauda retida.
    offset: u64,
    /// Cauda sem `\n` ainda incompleta.
    retido: Vec<u8>,
    /// `(dev, inode)` do arquivo lido na rodada anterior.
    identidade: Option<(u64, u64)>,
    tradutor: Tradutor,
}

impl LeitorIncremental {
    pub fn novo(caminho: impl Into<PathBuf>) -> Self {
        Self {
            caminho: caminho.into(),
            offset: 0,
            retido: Vec::new(),
            identidade: None,
            tradutor: Tradutor::novo(),
        }
    }

    pub fn caminho(&self) -> &Path {
        &self.caminho
    }

    pub fn offset(&self) -> u64 {
        self.offset
    }

    pub fn nao_reconhecidas(&self) -> u64 {
        self.tradutor.nao_reconhecidas
    }

    pub fn malformadas(&self) -> u64 {
        self.tradutor.malformadas
    }

    /// Lê o que foi acrescentado desde a rodada anterior. A primeira chamada
    /// processa o arquivo inteiro (carga do histórico).
    ///
    /// Um `stat` barato vem antes do `open`: se a identidade `(dev, inode)` e o
    /// tamanho são os da rodada anterior, não há nada novo e o arquivo nem é
    /// aberto (11.5). É só um atalho: qualquer diferença (arquivo substituído,
    /// encolhido ou crescido) cai no caminho completo abaixo, que decide.
    pub fn ler_novas(&mut self) -> io::Result<Rodada> {
        if let (Some(identidade), Ok(m)) = (self.identidade, std::fs::metadata(&self.caminho)) {
            if (m.dev(), m.ino()) == identidade && m.len() == self.offset {
                return Ok(Rodada {
                    nao_reconhecidas: self.tradutor.nao_reconhecidas,
                    ..Rodada::default()
                });
            }
        }
        let mut arquivo = OpenOptions::new().read(true).open(&self.caminho)?;
        let meta = arquivo.metadata()?;
        let identidade = (meta.dev(), meta.ino());

        let substituido = self.identidade.is_some_and(|antiga| antiga != identidade);
        let encolheu = meta.len() < self.offset;
        let reiniciou = substituido || encolheu;
        if reiniciou {
            self.offset = 0;
            self.retido.clear();
            self.tradutor = Tradutor::novo();
        }
        self.identidade = Some(identidade);

        arquivo.seek(SeekFrom::Start(self.offset))?;
        let mut novos = Vec::new();
        arquivo.read_to_end(&mut novos)?;
        self.offset += novos.len() as u64;

        let mut buffer = std::mem::take(&mut self.retido);
        buffer.extend_from_slice(&novos);

        let mut eventos = Vec::new();
        let mut inicio = 0;
        while let Some(pos) = buffer[inicio..].iter().position(|&b| b == b'\n') {
            let fim = inicio + pos;
            let linha = String::from_utf8_lossy(&buffer[inicio..fim]);
            let linha = linha.trim_end_matches('\r');
            if !linha.trim().is_empty() {
                eventos.extend(self.tradutor.alimentar(linha));
            }
            inicio = fim + 1;
        }
        self.retido = buffer.split_off(inicio);

        Ok(Rodada {
            eventos,
            reiniciou,
            nao_reconhecidas: self.tradutor.nao_reconhecidas,
        })
    }
}
