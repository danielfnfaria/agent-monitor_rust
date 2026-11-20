//! Camada anticorrupção (D9): linha bruta de transcript -> `Evento`.
//!
//! Único lugar que conhece o formato interno do Claude Code e o `serde_json`.
//! Linha de tipo desconhecido, JSON malformado e linha truncada **não são
//! erros**: são entradas esperadas, e viram contador.

use crate::resumo::resumir;
use chrono::{DateTime, Utc};
use nucleo::{Evento, MessageId, SessionId, Tokens, ToolUseId};
use serde_json::Value;

/// Resultado da tradução de uma linha. Nenhuma variante é um erro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Traducao {
    Reconhecida(Evento),
    /// Tipo que o observador não traduz (inclui `isMeta: true`); contabilizado.
    TipoDesconhecido,
    /// JSON inválido, linha truncada ou tipo conhecido sem os campos esperados.
    Malformada,
}

/// Traduz uma linha, sem estado. Cobre sete das oito variantes; o
/// `InicioSessao` não nasce de uma linha própria e vem do [`Tradutor`].
pub fn traduzir_linha(linha: &str) -> Traducao {
    match serde_json::from_str::<Value>(linha) {
        Ok(valor) => traduzir_valor(&valor),
        Err(_) => Traducao::Malformada,
    }
}

/// Tradutor de um arquivo: aplica [`traduzir_linha`], conta o que não traduz e
/// emite o `InicioSessao` uma única vez, a partir da primeira linha reconhecida.
#[derive(Debug, Default)]
pub struct Tradutor {
    sessao_iniciada: bool,
    pub nao_reconhecidas: u64,
    pub malformadas: u64,
}

impl Tradutor {
    pub fn novo() -> Self {
        Self::default()
    }

    /// Devolve os eventos da linha (vazio se não reconhecida).
    pub fn alimentar(&mut self, linha: &str) -> Vec<Evento> {
        let valor = match serde_json::from_str::<Value>(linha) {
            Ok(valor) => valor,
            Err(_) => {
                self.malformadas += 1;
                return Vec::new();
            }
        };
        match traduzir_valor(&valor) {
            Traducao::Reconhecida(evento) => {
                let mut eventos = Vec::with_capacity(2);
                if !self.sessao_iniciada {
                    if let Some(inicio) = inicio_sessao(&valor) {
                        eventos.push(inicio);
                        self.sessao_iniciada = true;
                    }
                }
                eventos.push(evento);
                eventos
            }
            Traducao::TipoDesconhecido => {
                self.nao_reconhecidas += 1;
                Vec::new()
            }
            Traducao::Malformada => {
                self.malformadas += 1;
                Vec::new()
            }
        }
    }
}

fn traduzir_valor(valor: &Value) -> Traducao {
    let Some(tipo) = valor.get("type").and_then(Value::as_str) else {
        return Traducao::Malformada;
    };
    match tipo {
        "user" => traduzir_usuario(valor),
        "assistant" => traduzir_assistente(valor),
        "system" => traduzir_sistema(valor),
        _ => Traducao::TipoDesconhecido,
    }
}

/// Instante da linha. Exige fuso (RFC 3339): timestamp sem fuso é linha
/// malformada, nunca um valor comparável por engano (achado 4).
fn momento(valor: &Value) -> Option<DateTime<Utc>> {
    let texto = valor.get("timestamp")?.as_str()?;
    DateTime::parse_from_rfc3339(texto)
        .ok()
        .map(|d| d.with_timezone(&Utc))
}

fn texto_opcional(valor: &Value, chave: &str) -> Option<String> {
    valor.get(chave)?.as_str().map(str::to_owned)
}

fn inicio_sessao(valor: &Value) -> Option<Evento> {
    Some(Evento::InicioSessao {
        momento: momento(valor)?,
        sessao: SessionId::new(valor.get("sessionId")?.as_str()?),
        diretorio: texto_opcional(valor, "cwd"),
        ramo_git: texto_opcional(valor, "gitBranch"),
    })
}

/// Junta o texto de um `content` que é string ou lista de blocos `text`.
fn texto_do_conteudo(conteudo: &Value) -> Option<String> {
    match conteudo {
        Value::String(texto) => Some(texto.clone()),
        Value::Array(blocos) => {
            let partes: Vec<&str> = blocos
                .iter()
                .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|b| b.get("text").and_then(Value::as_str))
                .collect();
            if partes.is_empty() {
                None
            } else {
                Some(partes.join(" "))
            }
        }
        _ => None,
    }
}

fn traduzir_usuario(valor: &Value) -> Traducao {
    // Lembrete de sistema, não prompt do usuário.
    if valor.get("isMeta").and_then(Value::as_bool) == Some(true) {
        return Traducao::TipoDesconhecido;
    }
    let (Some(momento), Some(conteudo)) = (
        momento(valor),
        valor.get("message").and_then(|m| m.get("content")),
    ) else {
        return Traducao::Malformada;
    };
    if let Value::String(texto) = conteudo {
        return Traducao::Reconhecida(Evento::PromptUsuario {
            momento,
            resumo: resumir(texto),
        });
    }
    let Some(blocos) = conteudo.as_array() else {
        return Traducao::Malformada;
    };
    let resultado = blocos
        .iter()
        .find(|b| b.get("type").and_then(Value::as_str) == Some("tool_result"));
    if let Some(bloco) = resultado {
        let Some(id) = bloco.get("tool_use_id").and_then(Value::as_str) else {
            return Traducao::Malformada;
        };
        let tool_use = ToolUseId::new(id);
        // Agente síncrono devolve o resultado com `agentId` e status concluído.
        let concluiu_agente = valor.get("toolUseResult").is_some_and(|r| {
            r.get("agentId").is_some()
                && r.get("status").and_then(Value::as_str) == Some("completed")
        });
        if concluiu_agente {
            return Traducao::Reconhecida(Evento::FimSubagente { momento, tool_use });
        }
        let corpo = bloco
            .get("content")
            .and_then(texto_do_conteudo)
            .unwrap_or_default();
        return Traducao::Reconhecida(Evento::ResultadoFerramenta {
            momento,
            tool_use,
            resumo: resumir(&corpo),
        });
    }
    match texto_do_conteudo(conteudo) {
        Some(texto) => Traducao::Reconhecida(Evento::PromptUsuario {
            momento,
            resumo: resumir(&texto),
        }),
        None => Traducao::TipoDesconhecido,
    }
}

fn traduzir_assistente(valor: &Value) -> Traducao {
    let (Some(momento), Some(mensagem)) = (momento(valor), valor.get("message")) else {
        return Traducao::Malformada;
    };
    let Some(blocos) = mensagem.get("content").and_then(Value::as_array) else {
        return Traducao::Malformada;
    };
    // Cada linha grava um bloco; se houver uso de ferramenta, ele define o evento.
    let uso = blocos
        .iter()
        .find(|b| b.get("type").and_then(Value::as_str) == Some("tool_use"));
    if let Some(bloco) = uso {
        let (Some(id), Some(nome)) = (
            bloco.get("id").and_then(Value::as_str),
            bloco.get("name").and_then(Value::as_str),
        ) else {
            return Traducao::Malformada;
        };
        let tool_use = ToolUseId::new(id);
        let mensagem_id = mensagem_id(mensagem);
        let consumo = mensagem.get("usage").and_then(tokens);
        if nome == "Agent" {
            let entrada = bloco.get("input");
            let campo = |chave: &str| entrada.and_then(|e| texto_opcional(e, chave));
            return Traducao::Reconhecida(Evento::InicioSubagente {
                momento,
                tool_use,
                tipo: campo("subagent_type"),
                descricao: campo("description"),
                modelo: campo("model"),
                mensagem: mensagem_id,
                tokens: consumo,
            });
        }
        return Traducao::Reconhecida(Evento::InicioUsoFerramenta {
            momento,
            tool_use,
            nome: nome.to_owned(),
            mensagem: mensagem_id,
            tokens: consumo,
        });
    }
    // Esforço do turno tem precedência sobre o esforço da sessão.
    let esforco =
        texto_opcional(valor, "perTurnEffort").or_else(|| texto_opcional(valor, "effort"));
    Traducao::Reconhecida(Evento::TurnoAssistente {
        momento,
        modelo: texto_opcional(mensagem, "model")
            .or_else(|| texto_opcional(valor, "requestedModel")),
        esforco,
        advisor: texto_opcional(valor, "advisorModel"),
        mensagem: mensagem_id(mensagem),
        tokens: mensagem.get("usage").and_then(tokens),
    })
}

fn mensagem_id(mensagem: &Value) -> Option<MessageId> {
    texto_opcional(mensagem, "id").map(MessageId::new)
}

/// Entrada e saída são obrigatórias; os contadores de cache, quando ausentes,
/// significam que não houve uso de cache naquele turno.
fn tokens(uso: &Value) -> Option<Tokens> {
    let contador = |chave: &str| uso.get(chave).and_then(Value::as_u64);
    Some(Tokens {
        entrada: contador("input_tokens")?,
        saida: contador("output_tokens")?,
        cache_leitura: contador("cache_read_input_tokens").unwrap_or(0),
        cache_criacao: contador("cache_creation_input_tokens").unwrap_or(0),
    })
}

/// A única linha `system` traduzida é a de duração do turno, que marca o fim
/// do turno; as demais são ignoradas e contadas.
fn traduzir_sistema(valor: &Value) -> Traducao {
    if valor.get("subtype").and_then(Value::as_str) != Some("turn_duration") {
        return Traducao::TipoDesconhecido;
    }
    match momento(valor) {
        Some(momento) => Traducao::Reconhecida(Evento::FimTurno { momento }),
        None => Traducao::Malformada,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;

    fn t(s: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 20, 18, 0, s)
            .single()
            .expect("data válida")
    }

    fn ts(s: u32) -> String {
        format!("2026-11-20T18:00:{s:02}Z")
    }

    #[test]
    fn tabela_um_caso_por_tipo_do_vocabulario() {
        let casos: Vec<(&str, Value, Evento)> = vec![
            (
                "prompt do usuário",
                json!({"type":"user","timestamp":ts(1),"message":{"role":"user","content":"faça x"}}),
                Evento::PromptUsuario {
                    momento: t(1),
                    resumo: "faça x".into(),
                },
            ),
            (
                "turno do assistente",
                json!({"type":"assistant","timestamp":ts(2),"effort":"high","perTurnEffort":"medium",
                  "advisorModel":"adv","message":{"model":"m","content":[{"type":"text","text":"oi"}],
                  "usage":{"input_tokens":1,"output_tokens":2,"cache_read_input_tokens":3,"cache_creation_input_tokens":4}}}),
                Evento::TurnoAssistente {
                    momento: t(2),
                    modelo: Some("m".into()),
                    esforco: Some("medium".into()),
                    advisor: Some("adv".into()),
                    mensagem: None,
                    tokens: Some(Tokens {
                        entrada: 1,
                        saida: 2,
                        cache_leitura: 3,
                        cache_criacao: 4,
                    }),
                },
            ),
            (
                "início de uso de ferramenta",
                json!({"type":"assistant","timestamp":ts(3),"message":{"content":[{"type":"tool_use","id":"toolu_1","name":"Bash","input":{}}]}}),
                Evento::InicioUsoFerramenta {
                    momento: t(3),
                    tool_use: ToolUseId::new("toolu_1"),
                    nome: "Bash".into(),
                    mensagem: None,
                    tokens: None,
                },
            ),
            (
                "resultado de ferramenta",
                json!({"type":"user","timestamp":ts(4),"message":{"content":[{"type":"tool_result","tool_use_id":"toolu_1","content":"saída\ncom linhas"}]}}),
                Evento::ResultadoFerramenta {
                    momento: t(4),
                    tool_use: ToolUseId::new("toolu_1"),
                    resumo: "saída com linhas".into(),
                },
            ),
            (
                "início de sub-agente",
                json!({"type":"assistant","timestamp":ts(5),"message":{"content":[{"type":"tool_use","id":"toolu_2","name":"Agent",
                  "input":{"subagent_type":"executor","description":"tarefa"}}]}}),
                Evento::InicioSubagente {
                    momento: t(5),
                    tool_use: ToolUseId::new("toolu_2"),
                    tipo: Some("executor".into()),
                    descricao: Some("tarefa".into()),
                    modelo: None,
                    mensagem: None,
                    tokens: None,
                },
            ),
            (
                "fim de sub-agente",
                json!({"type":"user","timestamp":ts(6),"toolUseResult":{"agentId":"a1","status":"completed"},
                  "message":{"content":[{"type":"tool_result","tool_use_id":"toolu_2","content":"pronto"}]}}),
                Evento::FimSubagente {
                    momento: t(6),
                    tool_use: ToolUseId::new("toolu_2"),
                },
            ),
            (
                "fim de turno",
                json!({"type":"system","subtype":"turn_duration","timestamp":ts(7),"durationMs":10}),
                Evento::FimTurno { momento: t(7) },
            ),
        ];
        for (nome, linha, esperado) in casos {
            assert_eq!(
                traduzir_linha(&linha.to_string()),
                Traducao::Reconhecida(esperado),
                "{nome}"
            );
        }
    }

    #[test]
    fn inicio_de_sessao_sai_uma_vez_da_primeira_linha_reconhecida() {
        let mut tradutor = Tradutor::novo();
        let linha =
            json!({"type":"user","timestamp":ts(1),"sessionId":"s1","cwd":"/x","gitBranch":"main",
            "message":{"content":"oi"}})
            .to_string();
        let eventos = tradutor.alimentar(&linha);
        assert_eq!(
            eventos[0],
            Evento::InicioSessao {
                momento: t(1),
                sessao: SessionId::new("s1"),
                diretorio: Some("/x".into()),
                ramo_git: Some("main".into()),
            }
        );
        assert_eq!(eventos.len(), 2);
        assert_eq!(tradutor.alimentar(&linha).len(), 1);
    }

    #[test]
    fn turno_sem_esforco_nem_advisor_nem_usage() {
        let linha = json!({"type":"assistant","timestamp":ts(1),"message":{"content":[{"type":"text","text":"x"}]}});
        assert_eq!(
            traduzir_linha(&linha.to_string()),
            Traducao::Reconhecida(Evento::TurnoAssistente {
                momento: t(1),
                modelo: None,
                esforco: None,
                advisor: None,
                mensagem: None,
                tokens: None
            })
        );
    }

    #[test]
    fn entradas_ruins_nao_sao_erro_nem_panico() {
        let sem_fuso =
            json!({"type":"user","timestamp":"2026-11-20T18:00:01","message":{"content":"x"}});
        let casos = [
            ("{\"type\": \"user\", \"mess", Traducao::Malformada),
            ("", Traducao::Malformada),
            ("[1,2]", Traducao::Malformada),
            ("{\"sem\":\"tipo\"}", Traducao::Malformada),
            ("{\"type\":\"user\"}", Traducao::Malformada),
            (
                "{\"type\":\"assistant\",\"timestamp\":\"2026-11-20T18:00:01Z\"}",
                Traducao::Malformada,
            ),
            (&sem_fuso.to_string(), Traducao::Malformada),
            ("{\"type\":\"coisa-nova\"}", Traducao::TipoDesconhecido),
            (
                "{\"type\":\"mode\",\"mode\":\"normal\"}",
                Traducao::TipoDesconhecido,
            ),
            (
                "{\"type\":\"system\",\"subtype\":\"outro\",\"timestamp\":\"2026-11-20T18:00:01Z\"}",
                Traducao::TipoDesconhecido,
            ),
        ];
        for (linha, esperado) in casos {
            assert_eq!(traduzir_linha(linha), esperado, "{linha}");
        }
    }

    #[test]
    fn linha_meta_nao_vira_prompt() {
        let linha =
            json!({"type":"user","isMeta":true,"timestamp":ts(1),"message":{"content":"lembrete"}});
        assert_eq!(
            traduzir_linha(&linha.to_string()),
            Traducao::TipoDesconhecido
        );
    }

    #[test]
    fn prompt_e_resultado_entram_como_resumo_de_uma_linha() {
        let corpo = "x".repeat(5_000);
        let linha =
            json!({"type":"user","timestamp":ts(1),"message":{"content":corpo}}).to_string();
        let Traducao::Reconhecida(Evento::PromptUsuario { resumo, .. }) = traduzir_linha(&linha)
        else {
            panic!("esperava prompt");
        };
        assert!(!resumo.contains('\n'));
        assert!(resumo.chars().count() < 200);
        assert!(resumo.contains("omitidos"));
        assert!(!linha.is_empty() && !resumo.contains(&corpo));
        let linha = json!({"type":"user","timestamp":ts(1),"message":{"content":[
            {"type":"tool_result","tool_use_id":"t","content":corpo}]}})
        .to_string();
        let Traducao::Reconhecida(Evento::ResultadoFerramenta { resumo, .. }) =
            traduzir_linha(&linha)
        else {
            panic!("esperava resultado");
        };
        assert!(resumo.contains("4920 caracteres omitidos"));
    }
}
