//! Observador da sessão: junta o leitor do transcript principal, a descoberta
//! de nós no disco e o fold do `nucleo` (7.1, 7.5, 8.x, 9.x).
//!
//! Nada aqui decide estado: o estado e a árvore são **derivados** a cada
//! consulta pelo `nucleo`, com o relógio entrando como valor. O que é acumulado
//! (tokens, log, atividade) vive em [`EstadoSessao`], rotulado por transcript.
//!
//! `Rodada::reiniciou` (transcript encolhido ou substituído) é tratado aqui: o
//! acumulado daquele transcript é **descartado** antes de aplicar a
//! reconstrução, senão tokens, log e atividade dobrariam.

use crate::leitor::{LeitorIncremental, Rodada};
use crate::nos::{Descobridor, diretorio_da_sessao};
use crate::sondagem::Sondador;
use chrono::{DateTime, TimeDelta, Utc};
use nucleo::{AgentId, Arvore, EstadoSessao, NoAgente, Origem};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

/// Intervalo de obsolescência padrão: cinco minutos (D6).
pub const INTERVALO_OBSOLESCENCIA: TimeDelta = TimeDelta::seconds(300);
pub use nucleo::log::TETO_PADRAO as TETO_LOG_PADRAO;

/// O relógio do sistema como `DateTime<Utc>`. Só o `app` olha o relógio; o
/// `nucleo` recebe o valor (a feature `clock` do chrono fica desligada).
pub fn agora() -> DateTime<Utc> {
    DateTime::from(std::time::SystemTime::now())
}

#[derive(Debug)]
pub struct Observador {
    transcript: PathBuf,
    dir_sessao: PathBuf,
    obsolescencia: TimeDelta,
    estado: EstadoSessao,
    leitores: BTreeMap<AgentId, LeitorIncremental>,
    descobridor: Descobridor,
    nos: Vec<NoAgente>,
    mtime_principal: Option<DateTime<Utc>>,
    falhas: Vec<String>,
}

impl Observador {
    pub fn novo(transcript: impl Into<PathBuf>, obsolescencia: TimeDelta, teto_log: usize) -> Self {
        let transcript = transcript.into();
        Self {
            dir_sessao: diretorio_da_sessao(&transcript),
            transcript,
            obsolescencia,
            estado: EstadoSessao::novo(teto_log),
            leitores: BTreeMap::new(),
            descobridor: Descobridor::novo(),
            nos: Vec::new(),
            mtime_principal: None,
            falhas: Vec::new(),
        }
    }

    /// Carrega o histórico (principal e agentes) e devolve o sondador do
    /// transcript principal, pronto para o laço, junto com o observador já
    /// alimentado pela primeira rodada.
    pub fn iniciar(
        transcript: impl Into<PathBuf>,
        sondagem: Duration,
        obsolescencia: TimeDelta,
        teto_log: usize,
    ) -> io::Result<(Sondador, Observador)> {
        let transcript = transcript.into();
        let (sondador, historico) = Sondador::iniciar(&transcript, sondagem)?;
        let mut observador = Observador::novo(transcript, obsolescencia, teto_log);
        observador.atualizar(historico);
        Ok((sondador, observador))
    }

    pub fn estado(&self) -> &EstadoSessao {
        &self.estado
    }

    pub fn nos(&self) -> &[NoAgente] {
        &self.nos
    }

    pub fn obsolescencia(&self) -> TimeDelta {
        self.obsolescencia
    }

    /// Falhas de leitura da última rodada (nunca silenciadas, nunca fatais).
    pub fn falhas(&self) -> &[String] {
        &self.falhas
    }

    /// Árvore e estados derivados agora, a partir dos nós da última rodada.
    pub fn arvore(&self, agora: DateTime<Utc>) -> Arvore {
        self.estado.arvore(&self.nos, agora, self.obsolescencia)
    }

    pub fn ocupada(&self, agora: DateTime<Utc>) -> bool {
        self.estado
            .ocupada(self.mtime_principal, agora, self.obsolescencia)
    }

    /// Aplica a rodada do transcript principal e sonda os agentes do disco.
    pub fn atualizar(&mut self, principal: Rodada) {
        self.falhas.clear();
        self.aplicar(&Origem::Principal, principal);
        self.mtime_principal = fs::metadata(&self.transcript)
            .and_then(|m| m.modified())
            .map(DateTime::<Utc>::from)
            .ok();

        let descobertos = match self.descobridor.descobrir(&self.dir_sessao) {
            Ok(d) => d,
            Err(e) => {
                self.falhas
                    .push(format!("{}: {e}", self.dir_sessao.display()));
                return;
            }
        };

        // Arquivo de agente que sumiu: o nó some e o acumulado dele também.
        let sumidos: Vec<AgentId> = self
            .leitores
            .keys()
            .filter(|id| !descobertos.iter().any(|d| &d.no.id == *id))
            .cloned()
            .collect();
        for id in sumidos {
            self.leitores.remove(&id);
            self.estado.descartar_origem(&Origem::Subagente(id));
        }

        for descoberto in &descobertos {
            let id = &descoberto.no.id;
            let leitor = self
                .leitores
                .entry(id.clone())
                .or_insert_with(|| LeitorIncremental::novo(&descoberto.transcript));
            match leitor.ler_novas() {
                Ok(rodada) => self.aplicar(&Origem::Subagente(id.clone()), rodada),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => self
                    .falhas
                    .push(format!("{}: {e}", descoberto.transcript.display())),
            }
        }
        self.nos = descobertos.into_iter().map(|d| d.no).collect();
    }

    fn aplicar(&mut self, origem: &Origem, rodada: Rodada) {
        if rodada.reiniciou {
            self.estado.descartar_origem(origem);
        }
        for evento in &rodada.eventos {
            self.estado.aplicar(origem, evento);
        }
        self.estado
            .definir_nao_reconhecidas(origem, rodada.nao_reconhecidas);
    }
}
