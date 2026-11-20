//! CPU consumida pelo próprio processo (D8, 11.3).
//!
//! A `std` não expõe o equivalente de `getrusage`; `libc` é só a ligação com
//! essa chamada de sistema. Vive no `app/`: o `nucleo/` segue sem dependência.
//!
//! `RUSAGE_SELF` soma o processo inteiro, todas as threads (em Linux e em
//! macOS). O tempo de CPU é `ru_utime + ru_stime`.

use std::time::Duration;

fn de_timeval(tv: libc::timeval) -> Duration {
    // `tv_sec`/`tv_usec` nunca são negativos para tempo de CPU; o piso em zero
    // evita qualquer conversão com sinal.
    let segundos = u64::try_from(tv.tv_sec).unwrap_or(0);
    let micros = u32::try_from(tv.tv_usec).unwrap_or(0);
    Duration::new(segundos, micros.saturating_mul(1_000))
}

/// Tempo de CPU (usuário + sistema) consumido pelo processo até agora.
pub fn tempo_cpu_processo() -> Duration {
    // SAFETY: `rusage` é um struct de inteiros, válido zerado; `getrusage`
    // só escreve nele e `RUSAGE_SELF` é um argumento sempre válido.
    let mut uso: libc::rusage = unsafe { std::mem::zeroed() };
    let codigo = unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut uso) };
    if codigo != 0 {
        return Duration::ZERO;
    }
    de_timeval(uso.ru_utime) + de_timeval(uso.ru_stime)
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::time::Instant;

    fn ocupar(duracao: Duration) -> u64 {
        let inicio = Instant::now();
        let mut acumulador = 0u64;
        while inicio.elapsed() < duracao {
            acumulador = std::hint::black_box(acumulador.wrapping_mul(31).wrapping_add(7));
        }
        acumulador
    }

    #[test]
    fn cpu_cresce_com_trabalho_mensuravel() {
        let antes = tempo_cpu_processo();
        std::hint::black_box(ocupar(Duration::from_millis(50)));
        let depois = tempo_cpu_processo();
        assert!(depois > antes, "antes={antes:?} depois={depois:?}");
    }

    #[test]
    fn cpu_inclui_o_trabalho_de_outras_threads() {
        let antes = tempo_cpu_processo();
        let fio = std::thread::spawn(|| ocupar(Duration::from_millis(100)));
        std::hint::black_box(fio.join().expect("thread"));
        let consumido = tempo_cpu_processo() - antes;
        // A thread principal dormiu em `join`: o que subiu veio da outra thread.
        assert!(
            consumido >= Duration::from_millis(50),
            "consumido={consumido:?}"
        );
    }
}
