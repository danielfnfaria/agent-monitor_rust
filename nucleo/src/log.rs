//! Log ordenado por `(timestamp, seq)` com teto e contador de revisão (D5).
//!
//! Não é um `Vec` com `push` (achado 7): a ordem é a do carimbo de hora, então o
//! histórico de dois transcripts intercala certo. E a mudança é sinalizada por
//! um contador **monotônico**, não por `(quantidade, última entrada)` (achado 8):
//! com o log cheio, uma inserção no meio não altera nenhum dos dois.

use crate::agente::Origem;
use chrono::{DateTime, Utc};
use std::collections::BTreeMap;

/// Teto padrão de entradas.
pub const TETO_PADRAO: usize = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoLog {
    Prompt,
    Assistente,
    Ferramenta,
    Resultado,
    Agente,
    FimAgente,
    FimTurno,
}

/// Uma entrada do log. `texto` é sempre uma única linha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntradaLog {
    pub momento: DateTime<Utc>,
    /// Ordem de chegada; desempata carimbos iguais.
    pub seq: u64,
    pub origem: Origem,
    pub tipo: TipoLog,
    pub texto: String,
}

/// Reduz qualquer texto a uma linha: quebras e controles viram espaço.
fn uma_linha(texto: &str) -> String {
    texto
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|parte| !parte.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone)]
pub struct Log {
    entradas: BTreeMap<(DateTime<Utc>, u64), EntradaLog>,
    teto: usize,
    proximo_seq: u64,
    revisao: u64,
}

impl Default for Log {
    fn default() -> Self {
        Self::com_teto(TETO_PADRAO)
    }
}

impl Log {
    pub fn com_teto(teto: usize) -> Self {
        Self {
            entradas: BTreeMap::new(),
            teto,
            proximo_seq: 0,
            revisao: 0,
        }
    }

    pub fn teto(&self) -> usize {
        self.teto
    }

    pub fn len(&self) -> usize {
        self.entradas.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entradas.is_empty()
    }

    /// Contador monotônico: muda sempre que o conteúdo visível muda, inclusive
    /// numa inserção fora de ordem com o log cheio.
    pub fn revisao(&self) -> u64 {
        self.revisao
    }

    /// Entradas em ordem cronológica (mais antiga primeiro).
    pub fn entradas(&self) -> impl Iterator<Item = &EntradaLog> {
        self.entradas.values()
    }

    /// Insere na posição do carimbo. Passando do teto, descarta as mais antigas.
    /// Uma entrada mais antiga que todas num log cheio é descartada na hora e
    /// não muda nada (a revisão fica).
    pub fn inserir(&mut self, momento: DateTime<Utc>, origem: Origem, tipo: TipoLog, texto: &str) {
        let seq = self.proximo_seq;
        self.proximo_seq += 1;
        let chave = (momento, seq);
        let entrada = EntradaLog {
            momento,
            seq,
            origem,
            tipo,
            texto: uma_linha(texto),
        };
        self.entradas.insert(chave, entrada);
        let mut visivel = true;
        while self.entradas.len() > self.teto {
            if let Some((descartada, _)) = self.entradas.pop_first() {
                if descartada == chave {
                    visivel = false;
                }
            }
        }
        if visivel {
            self.revisao += 1;
        }
    }

    /// Remove as entradas de uma origem (o transcript dela foi reiniciado e
    /// vai reentregar os eventos).
    pub fn descartar_origem(&mut self, origem: &Origem) {
        let antes = self.entradas.len();
        self.entradas.retain(|_, e| &e.origem != origem);
        if self.entradas.len() != antes {
            self.revisao += 1;
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::ids::AgentId;
    use chrono::{TimeDelta, TimeZone};

    fn t(s: i64) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 20, 12, 0, 0)
            .single()
            .expect("data válida")
            + TimeDelta::seconds(s)
    }

    fn textos(log: &Log) -> Vec<String> {
        log.entradas().map(|e| e.texto.clone()).collect()
    }

    fn agente() -> Origem {
        Origem::Subagente(AgentId::new("a1"))
    }

    /// Achado 7: dois transcripts lidos um depois do outro saem intercalados
    /// por carimbo, com o teto respeitado e os mais antigos descartados.
    #[test]
    fn log_intercala_dois_transcripts_em_ordem_cronologica_com_teto() {
        let mut log = Log::com_teto(5);
        // Primeiro o transcript principal inteiro...
        for s in [1, 3, 5, 7] {
            log.inserir(t(s), Origem::Principal, TipoLog::Prompt, &format!("p{s}"));
        }
        // ...depois o do sub-agente, com carimbos no meio.
        for s in [2, 4, 6, 8] {
            log.inserir(t(s), agente(), TipoLog::Resultado, &format!("a{s}"));
        }
        // Oito entradas, teto cinco: ficam as cinco mais recentes, em ordem.
        assert_eq!(textos(&log), ["a4", "p5", "a6", "p7", "a8"]);
        assert_eq!(log.len(), 5);
    }

    #[test]
    fn log_carimbos_iguais_mantem_ordem_de_chegada() {
        let mut log = Log::default();
        for nome in ["x", "y", "z"] {
            log.inserir(t(1), Origem::Principal, TipoLog::Prompt, nome);
        }
        assert_eq!(textos(&log), ["x", "y", "z"]);
    }

    /// Achado 8: log cheio, inserção no meio. Quantidade e última entrada não
    /// mudam (a assinatura ingênua não vê nada), mas a revisão muda.
    #[test]
    fn log_insercao_fora_de_ordem_com_log_cheio_incrementa_revisao() {
        let mut log = Log::com_teto(3);
        for s in [10, 20, 30] {
            log.inserir(t(s), Origem::Principal, TipoLog::Prompt, &format!("e{s}"));
        }
        let assinatura_ingenua = |l: &Log| (l.len(), l.entradas().last().map(|e| e.texto.clone()));
        let antes = (assinatura_ingenua(&log), log.revisao());

        log.inserir(t(25), agente(), TipoLog::Resultado, "atrasada");

        let depois = (assinatura_ingenua(&log), log.revisao());
        assert_eq!(antes.0, depois.0, "premissa: a assinatura ingênua NÃO muda");
        assert_eq!(textos(&log), ["e20", "atrasada", "e30"]);
        assert!(depois.1 > antes.1, "a revisão tem de mudar");
    }

    #[test]
    fn log_revisao_e_monotonica() {
        let mut log = Log::com_teto(2);
        let mut anterior = log.revisao();
        for s in [5, 1, 9, 3, 7] {
            log.inserir(t(s), Origem::Principal, TipoLog::Prompt, "x");
            assert!(log.revisao() >= anterior);
            anterior = log.revisao();
        }
    }

    #[test]
    fn log_entrada_mais_antiga_que_todas_num_log_cheio_nao_muda_nada() {
        let mut log = Log::com_teto(2);
        log.inserir(t(10), Origem::Principal, TipoLog::Prompt, "a");
        log.inserir(t(20), Origem::Principal, TipoLog::Prompt, "b");
        let rev = log.revisao();
        log.inserir(t(1), Origem::Principal, TipoLog::Prompt, "velha");
        assert_eq!(textos(&log), ["a", "b"]);
        assert_eq!(log.revisao(), rev);
    }

    #[test]
    fn log_texto_sempre_uma_linha() {
        let mut log = Log::default();
        log.inserir(t(1), Origem::Principal, TipoLog::Prompt, "a\nb\r\n\tc");
        assert_eq!(textos(&log), ["a b c"]);
    }

    #[test]
    fn log_descartar_origem_remove_so_ela() {
        let mut log = Log::default();
        log.inserir(t(1), Origem::Principal, TipoLog::Prompt, "p");
        log.inserir(t(2), agente(), TipoLog::Prompt, "a");
        let rev = log.revisao();
        log.descartar_origem(&agente());
        assert_eq!(textos(&log), ["p"]);
        assert!(log.revisao() > rev);
    }
}
