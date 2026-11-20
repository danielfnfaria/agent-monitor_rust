//! Modo headless (11.1) e medição de CPU (11.4, D8): observa um transcript,
//! imprime um resumo por rodada e mede o custo da leitura.

use crate::cpu::tempo_cpu_processo;
use crate::observador::{Observador, agora};
use chrono::TimeDelta;
use nucleo::Tokens;
use std::io::{self, Write};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Config {
    pub duracao: Duration,
    pub intervalo: Duration,
    pub obsolescencia: TimeDelta,
    pub teto_log: usize,
    /// `false` pula o estado derivado (árvore, contagens, ocupada) para medir
    /// o custo do recálculo por diferença (D4).
    pub recalcular: bool,
    /// `false` imprime só o resumo final (a impressão também custa CPU).
    pub por_rodada: bool,
}

impl Config {
    pub fn padrao(duracao: Duration) -> Self {
        Self {
            duracao,
            intervalo: crate::sondagem::INTERVALO_SONDAGEM,
            obsolescencia: crate::observador::INTERVALO_OBSOLESCENCIA,
            teto_log: crate::observador::TETO_LOG_PADRAO,
            recalcular: true,
            por_rodada: true,
        }
    }
}

/// Números da medição, no método do Python: CPU do processo sobre tempo de parede.
#[derive(Debug, Clone, Copy)]
pub struct Medicao {
    /// Rodadas de sondagem depois da carga (a carga não conta).
    pub rodadas: u64,
    pub parede: Duration,
    /// CPU do processo na janela inteira (carga incluída).
    pub cpu_total: Duration,
    /// CPU só da carga do histórico (primeira rodada).
    pub cpu_carga: Duration,
    /// CPU gasta dentro das rodadas de sondagem (sem a carga e sem dormir).
    pub cpu_rodadas: Duration,
}

impl Medicao {
    /// Percentual de **um** núcleo na janela: CPU ÷ parede.
    pub fn percentual_de_um_nucleo(&self) -> f64 {
        let parede = self.parede.as_secs_f64();
        if parede == 0.0 {
            0.0
        } else {
            self.cpu_total.as_secs_f64() / parede * 100.0
        }
    }

    pub fn ms_por_rodada(&self) -> f64 {
        if self.rodadas == 0 {
            0.0
        } else {
            self.cpu_rodadas.as_secs_f64() * 1_000.0 / self.rodadas as f64
        }
    }
}

fn linha_de_resumo(rodada: u64, observador: &Observador, recalcular: bool) -> String {
    let t: Tokens = observador.estado().tokens();
    let tokens = format!(
        "tokens entrada={} saída={} cache_leitura={} cache_criação={}",
        t.entrada, t.saida, t.cache_leitura, t.cache_criacao
    );
    let nao_reconhecidas = observador.estado().nao_reconhecidas();
    if !recalcular {
        return format!(
            "rodada {rodada}: (sem recálculo) | {tokens} | não reconhecidas={nao_reconhecidas}"
        );
    }
    let agora = agora();
    let c = observador.arvore(agora).contagem();
    let ocupada = if observador.ocupada(agora) {
        "ocupada"
    } else {
        "ociosa"
    };
    format!(
        "rodada {rodada}: agentes em_execução={} concluídos={} interrompidos={} desconhecidos={} | sessão {ocupada} | {tokens} | não reconhecidas={nao_reconhecidas}",
        c.em_execucao, c.concluidos, c.interrompidos, c.desconhecidos
    )
}

/// Observa `transcript` por `config.duracao`. Erros de leitura da carga
/// inicial são fatais; falhas de rodada são impressas e a observação segue.
pub fn executar(transcript: &Path, config: &Config, saida: &mut impl Write) -> io::Result<Medicao> {
    let inicio_parede = Instant::now();
    let cpu_inicio = tempo_cpu_processo();

    let (mut sondador, mut observador) = Observador::iniciar(
        transcript,
        config.intervalo,
        config.obsolescencia,
        config.teto_log,
    )?;
    let cpu_carga = tempo_cpu_processo().saturating_sub(cpu_inicio);
    if config.por_rodada {
        writeln!(
            saida,
            "{}",
            linha_de_resumo(0, &observador, config.recalcular)
        )?;
    }

    let mut rodadas = 0u64;
    let mut cpu_rodadas = Duration::ZERO;
    while inicio_parede.elapsed() < config.duracao {
        let restante = config.duracao.saturating_sub(inicio_parede.elapsed());
        thread::sleep(config.intervalo.min(restante));

        let cpu_antes = tempo_cpu_processo();
        match sondador.sondar() {
            Ok(rodada) => observador.atualizar(rodada),
            Err(e) => writeln!(saida, "falha ao sondar {}: {e}", transcript.display())?,
        }
        rodadas += 1;
        for falha in observador.falhas() {
            writeln!(saida, "falha de leitura: {falha}")?;
        }
        if config.por_rodada {
            writeln!(
                saida,
                "{}",
                linha_de_resumo(rodadas, &observador, config.recalcular)
            )?;
        }
        cpu_rodadas += tempo_cpu_processo().saturating_sub(cpu_antes);
    }

    let medicao = Medicao {
        rodadas,
        parede: inicio_parede.elapsed(),
        cpu_total: tempo_cpu_processo().saturating_sub(cpu_inicio),
        cpu_carga,
        cpu_rodadas,
    };
    writeln!(
        saida,
        "medição: parede={:.2}s cpu_total={:.1}ms ({:.2}% de um núcleo) cpu_carga={:.1}ms rodadas={} ms_por_rodada={:.3} recálculo={}",
        medicao.parede.as_secs_f64(),
        medicao.cpu_total.as_secs_f64() * 1_000.0,
        medicao.percentual_de_um_nucleo(),
        medicao.cpu_carga.as_secs_f64() * 1_000.0,
        medicao.rodadas,
        medicao.ms_por_rodada(),
        if config.recalcular { "sim" } else { "não" },
    )?;
    Ok(medicao)
}
