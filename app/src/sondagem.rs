//! Carga do histórico e laço de sondagem (5.3, 5.4; D7: sem `notify`).

use crate::leitor::{LeitorIncremental, Rodada};
use std::io;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

/// Intervalo padrão de sondagem (D6/D7). É só o valor padrão: o intervalo é
/// sempre um parâmetro.
pub const INTERVALO_SONDAGEM: Duration = Duration::from_millis(200);

#[derive(Debug)]
pub struct Sondador {
    leitor: LeitorIncremental,
    intervalo: Duration,
}

impl Sondador {
    /// Carrega o histórico inteiro e só então devolve o sondador, pronto para
    /// o acompanhamento. A rodada devolvida é o estado inicial.
    pub fn iniciar(caminho: impl Into<PathBuf>, intervalo: Duration) -> io::Result<(Self, Rodada)> {
        let mut leitor = LeitorIncremental::novo(caminho);
        let historico = leitor.ler_novas()?;
        Ok((Self { leitor, intervalo }, historico))
    }

    pub fn intervalo(&self) -> Duration {
        self.intervalo
    }

    pub fn leitor(&self) -> &LeitorIncremental {
        &self.leitor
    }

    /// Uma rodada de sondagem, sem esperar.
    pub fn sondar(&mut self) -> io::Result<Rodada> {
        self.leitor.ler_novas()
    }

    /// Dorme o intervalo, sonda, e entrega a rodada (mesmo vazia) a
    /// `ao_receber`, até ela devolver `Break`.
    pub fn laco(
        &mut self,
        mut ao_receber: impl FnMut(Rodada) -> ControlFlow<()>,
    ) -> io::Result<()> {
        loop {
            thread::sleep(self.intervalo);
            if ao_receber(self.sondar()?).is_break() {
                return Ok(());
            }
        }
    }
}
