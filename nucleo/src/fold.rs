//! Fold dos eventos para o estado da sessão (D5): só o que é append-only é
//! acumulado aqui. O que vem de arquivo reescrito (meta, mtime) é derivado em
//! [`crate::arvore`] e [`crate::estado`].
//!
//! Tudo que o fold acumula é rotulado pela [`Origem`] do evento. É isso que
//! permite **descartar o acumulado de um transcript** quando o leitor sinaliza
//! `reiniciou`: o arquivo recomeça e reentrega todos os eventos, então somá-los
//! de novo duplicaria tokens, log e atividade.

use crate::agente::{NoAgente, Origem};
use crate::arvore::{Arvore, Chamada};
use crate::evento::{Evento, Tokens};
use crate::ids::{AgentId, MessageId, SessionId, ToolUseId};
use crate::log::{Log, TETO_PADRAO, TipoLog};
use crate::sessao::{Turno, sessao_ocupada};
use chrono::{DateTime, TimeDelta, Utc};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct EstadoSessao {
    sessao: Option<SessionId>,
    diretorio: Option<String>,
    ramo_git: Option<String>,
    modelo: Option<String>,
    esforco: Option<String>,
    advisor: Option<String>,
    turno: Turno,
    /// Totais por origem; o total da sessão é a soma.
    tokens: HashMap<Origem, Tokens>,
    /// `message.id` já contados, por origem: o consumo é por mensagem distinta,
    /// não por linha (D5: somar por linha infla o total em ~2,5x).
    mensagens_vistas: HashMap<Origem, HashSet<MessageId>>,
    nao_reconhecidas: HashMap<Origem, u64>,
    atividade: HashMap<AgentId, u64>,
    chamadas: HashMap<ToolUseId, Chamada>,
    log: Log,
}

impl Default for EstadoSessao {
    fn default() -> Self {
        Self::novo(TETO_PADRAO)
    }
}

impl EstadoSessao {
    pub fn novo(teto_log: usize) -> Self {
        Self {
            sessao: None,
            diretorio: None,
            ramo_git: None,
            modelo: None,
            esforco: None,
            advisor: None,
            turno: Turno::novo(),
            tokens: HashMap::new(),
            mensagens_vistas: HashMap::new(),
            nao_reconhecidas: HashMap::new(),
            atividade: HashMap::new(),
            chamadas: HashMap::new(),
            log: Log::com_teto(teto_log),
        }
    }

    pub fn sessao(&self) -> Option<&SessionId> {
        self.sessao.as_ref()
    }
    pub fn diretorio(&self) -> Option<&str> {
        self.diretorio.as_deref()
    }
    pub fn ramo_git(&self) -> Option<&str> {
        self.ramo_git.as_deref()
    }
    /// Modelo do turno mais recente da sessão principal.
    pub fn modelo(&self) -> Option<&str> {
        self.modelo.as_deref()
    }
    pub fn esforco(&self) -> Option<&str> {
        self.esforco.as_deref()
    }
    pub fn advisor(&self) -> Option<&str> {
        self.advisor.as_deref()
    }
    pub fn turno(&self) -> &Turno {
        &self.turno
    }
    pub fn log(&self) -> &Log {
        &self.log
    }
    pub fn chamadas(&self) -> &HashMap<ToolUseId, Chamada> {
        &self.chamadas
    }
    pub fn atividade(&self) -> &HashMap<AgentId, u64> {
        &self.atividade
    }

    /// Totais de tokens da sessão: soma das origens, cada `message.id` uma vez.
    pub fn tokens(&self) -> Tokens {
        self.tokens
            .values()
            .fold(Tokens::ZERO, |total, t| total.somar(*t))
    }

    pub fn tokens_da_origem(&self, origem: &Origem) -> Tokens {
        self.tokens.get(origem).copied().unwrap_or(Tokens::ZERO)
    }

    /// Linhas não reconhecidas, somadas entre os transcripts.
    pub fn nao_reconhecidas(&self) -> u64 {
        self.nao_reconhecidas.values().sum()
    }

    /// O contador vive no tradutor de cada leitor (e zera com ele); aqui só se
    /// registra o valor atual, sem acumular por cima.
    pub fn definir_nao_reconhecidas(&mut self, origem: &Origem, total: u64) {
        self.nao_reconhecidas.insert(origem.clone(), total);
    }

    /// Esquece tudo que veio de `origem`: o transcript recomeçou e vai
    /// reentregar os eventos desde o início (`Rodada::reiniciou`). Para a
    /// sessão principal, isso inclui o que ela define sozinha (identificador,
    /// modelo, turno...).
    pub fn descartar_origem(&mut self, origem: &Origem) {
        self.tokens.remove(origem);
        self.mensagens_vistas.remove(origem);
        self.nao_reconhecidas.remove(origem);
        self.chamadas.retain(|_, c| &c.origem != origem);
        self.log.descartar_origem(origem);
        match origem {
            Origem::Principal => {
                self.sessao = None;
                self.diretorio = None;
                self.ramo_git = None;
                self.modelo = None;
                self.esforco = None;
                self.advisor = None;
                self.turno = Turno::novo();
            }
            Origem::Subagente(id) => {
                self.atividade.remove(id);
            }
        }
    }

    /// Aplica um evento vindo de `origem`.
    ///
    /// Só a sessão principal define identificador, diretório, modelo, esforço e
    /// turno: o prompt e o assistente de um sub-agente não abrem nem fecham o
    /// turno da sessão. Tokens e log somam todas as origens.
    pub fn aplicar(&mut self, origem: &Origem, evento: &Evento) {
        let principal = *origem == Origem::Principal;
        if let Origem::Subagente(id) = origem {
            if !matches!(evento, Evento::InicioSessao { .. }) {
                *self.atividade.entry(id.clone()).or_insert(0) += 1;
            }
        }
        if principal {
            self.turno.aplicar(evento);
        }
        match evento {
            Evento::InicioSessao {
                sessao,
                diretorio,
                ramo_git,
                ..
            } => {
                if principal {
                    self.sessao = Some(sessao.clone());
                    self.diretorio = diretorio.clone();
                    self.ramo_git = ramo_git.clone();
                }
            }
            Evento::PromptUsuario { momento, resumo } => {
                self.log
                    .inserir(*momento, origem.clone(), TipoLog::Prompt, resumo);
            }
            Evento::TurnoAssistente {
                momento,
                modelo,
                esforco,
                advisor,
                mensagem,
                tokens,
            } => {
                if principal {
                    self.modelo = modelo.clone();
                    self.esforco = esforco.clone();
                    self.advisor = advisor.clone();
                }
                self.contar(origem, mensagem.as_ref(), tokens.as_ref());
                let texto = match modelo {
                    Some(m) => format!("assistente ({m})"),
                    None => "assistente".to_owned(),
                };
                self.log
                    .inserir(*momento, origem.clone(), TipoLog::Assistente, &texto);
            }
            Evento::InicioUsoFerramenta {
                momento,
                nome,
                mensagem,
                tokens,
                ..
            } => {
                self.contar(origem, mensagem.as_ref(), tokens.as_ref());
                self.log.inserir(
                    *momento,
                    origem.clone(),
                    TipoLog::Ferramenta,
                    &format!("ferramenta {nome}"),
                );
            }
            Evento::ResultadoFerramenta {
                momento, resumo, ..
            } => {
                self.log
                    .inserir(*momento, origem.clone(), TipoLog::Resultado, resumo);
            }
            Evento::InicioSubagente {
                momento,
                tool_use,
                tipo,
                descricao,
                modelo,
                mensagem,
                tokens,
            } => {
                self.contar(origem, mensagem.as_ref(), tokens.as_ref());
                // Só registra a chamada: o nó vem do disco e nunca daqui (D3).
                self.chamadas.insert(
                    tool_use.clone(),
                    Chamada {
                        origem: origem.clone(),
                        momento: *momento,
                        tipo: tipo.clone(),
                        descricao: descricao.clone(),
                        modelo: modelo.clone(),
                    },
                );
                let texto = format!(
                    "sub-agente {}",
                    descricao
                        .as_deref()
                        .or(tipo.as_deref())
                        .unwrap_or("sem descrição")
                );
                self.log
                    .inserir(*momento, origem.clone(), TipoLog::Agente, &texto);
            }
            Evento::FimSubagente { momento, .. } => {
                self.log.inserir(
                    *momento,
                    origem.clone(),
                    TipoLog::FimAgente,
                    "sub-agente concluído",
                );
            }
            Evento::FimTurno { momento } => {
                self.log
                    .inserir(*momento, origem.clone(), TipoLog::FimTurno, "fim de turno");
            }
        }
    }

    /// Soma o consumo de uma mensagem **uma única vez**: o mesmo `message.id`
    /// aparece em várias linhas com o mesmo `usage`. Sem `message.id` não há
    /// como deduplicar, e a linha conta.
    fn contar(&mut self, origem: &Origem, mensagem: Option<&MessageId>, tokens: Option<&Tokens>) {
        let Some(tokens) = tokens else { return };
        if let Some(id) = mensagem {
            if !self
                .mensagens_vistas
                .entry(origem.clone())
                .or_default()
                .insert(id.clone())
            {
                return;
            }
        }
        let total = self.tokens.entry(origem.clone()).or_insert(Tokens::ZERO);
        *total = total.somar(*tokens);
    }

    /// Sessão ocupada: turno aberto (acumulado) e transcript recente (derivado).
    pub fn ocupada(
        &self,
        mtime_transcript: Option<DateTime<Utc>>,
        agora: DateTime<Utc>,
        intervalo: TimeDelta,
    ) -> bool {
        sessao_ocupada(&self.turno, mtime_transcript, agora, intervalo)
    }

    /// Árvore de agentes derivada nesta rodada a partir dos nós do disco.
    pub fn arvore(&self, nos: &[NoAgente], agora: DateTime<Utc>, intervalo: TimeDelta) -> Arvore {
        Arvore::construir(nos, &self.chamadas, &self.atividade, agora, intervalo)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use chrono::TimeZone;

    fn t(s: i64) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 20, 12, 0, 0)
            .single()
            .expect("data válida")
            + TimeDelta::seconds(s)
    }

    fn turno(s: i64, mensagem: &str, saida: u64) -> Evento {
        Evento::TurnoAssistente {
            momento: t(s),
            modelo: Some("m".into()),
            esforco: Some("high".into()),
            advisor: None,
            mensagem: Some(MessageId::new(mensagem)),
            tokens: Some(Tokens {
                entrada: 1,
                saida,
                cache_leitura: 0,
                cache_criacao: 0,
            }),
        }
    }

    #[test]
    fn mesma_mensagem_em_varias_linhas_conta_uma_vez() {
        let mut estado = EstadoSessao::default();
        for s in 0..3 {
            estado.aplicar(&Origem::Principal, &turno(s, "msg_1", 10));
        }
        estado.aplicar(&Origem::Principal, &turno(5, "msg_2", 7));
        assert_eq!(
            estado.tokens(),
            Tokens {
                entrada: 2,
                saida: 17,
                cache_leitura: 0,
                cache_criacao: 0
            }
        );
    }

    #[test]
    fn subagente_nao_abre_turno_nem_define_modelo_da_sessao() {
        let mut estado = EstadoSessao::default();
        let sub = Origem::Subagente(AgentId::new("a1"));
        estado.aplicar(&sub, &turno(0, "msg_a", 3));
        assert!(!estado.turno().aberto());
        assert_eq!(estado.modelo(), None);
        assert_eq!(estado.tokens().saida, 3, "mas o consumo conta");
        assert_eq!(estado.atividade().get(&AgentId::new("a1")), Some(&1));
    }

    #[test]
    fn descartar_origem_zera_o_acumulado_dela_e_so_dela() {
        let mut estado = EstadoSessao::default();
        let sub = Origem::Subagente(AgentId::new("a1"));
        estado.aplicar(&Origem::Principal, &turno(0, "msg_p", 5));
        estado.aplicar(&sub, &turno(1, "msg_a", 3));
        estado.descartar_origem(&Origem::Principal);
        assert_eq!(estado.tokens().saida, 3);
        assert_eq!(estado.modelo(), None);
        assert_eq!(estado.log().len(), 1);
        // Reentrega: contada de novo, sem duplicar.
        estado.aplicar(&Origem::Principal, &turno(0, "msg_p", 5));
        assert_eq!(estado.tokens().saida, 8);
    }
}
