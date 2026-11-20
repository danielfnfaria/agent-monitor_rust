//! 8.1 e 8.4: fold do estado da sessão (tokens por `message.id` distinto,
//! reinício do leitor sem duplicar) e log de uma linha em ordem cronológica.
//! Nada aqui lê `~/.claude`.

mod comum;

use app::observador::{INTERVALO_OBSOLESCENCIA, Observador, TETO_LOG_PADRAO};
use app::traducao::Tradutor;
use chrono::{DateTime, Utc};
use comum::*;
use nucleo::{AgentId, EstadoSessao, Evento, Origem, SessionId, Tokens};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

fn principal_da_fixture(nome: &str) -> PathBuf {
    fixture(nome).join(format!("projects/-Users-dev-proj-demo/{SESSAO}.jsonl"))
}

fn eventos_do_arquivo(caminho: &std::path::Path) -> (Vec<Evento>, Tradutor) {
    let mut tradutor = Tradutor::novo();
    let eventos = fs::read_to_string(caminho)
        .unwrap()
        .lines()
        .flat_map(|l| tradutor.alimentar(l))
        .collect();
    (eventos, tradutor)
}

fn tokens(entrada: u64, saida: u64, cache_leitura: u64, cache_criacao: u64) -> Tokens {
    Tokens {
        entrada,
        saida,
        cache_leitura,
        cache_criacao,
    }
}

/// Soma **por linha** (o erro que o D5 proíbe), só para mostrar o tamanho dele.
fn soma_por_linha(eventos: &[Evento]) -> Tokens {
    eventos.iter().fold(Tokens::ZERO, |total, e| match e {
        Evento::TurnoAssistente {
            tokens: Some(t), ..
        }
        | Evento::InicioUsoFerramenta {
            tokens: Some(t), ..
        }
        | Evento::InicioSubagente {
            tokens: Some(t), ..
        } => total.somar(*t),
        _ => total,
    })
}

#[test]
fn fold_session_basic_cada_campo() {
    let (eventos, tradutor) = eventos_do_arquivo(&principal_da_fixture("session_basic"));
    let mut estado = EstadoSessao::default();
    for e in &eventos {
        estado.aplicar(&Origem::Principal, e);
    }
    estado.definir_nao_reconhecidas(&Origem::Principal, tradutor.nao_reconhecidas);

    assert_eq!(estado.sessao(), Some(&SessionId::new(SESSAO)));
    assert_eq!(estado.diretorio(), Some("/Users/dev/proj-demo"));
    assert_eq!(estado.ramo_git(), Some("main"));
    assert_eq!(estado.modelo(), Some("claude-opus-5"));
    assert_eq!(estado.esforco(), Some("high"));
    assert_eq!(estado.advisor(), Some("claude-opus-5-5"));
    assert_eq!(estado.nao_reconhecidas(), 20);
    assert!(
        !estado.turno().aberto(),
        "a sessão terminou com fim de turno"
    );

    // Soma feita à mão, por `message.id` distinto (3 mensagens, 7 linhas):
    //   msg_239c…: in 2  out 645  cache_leitura 28079  cache_criacao 28227
    //   msg_f42d…: in 2  out 149  cache_leitura 56306  cache_criacao 888
    //   msg_5c62…: in 2  out 3990 cache_leitura 57897  cache_criacao 597
    let a_mao = tokens(6, 4_784, 142_282, 29_712);
    assert_eq!(estado.tokens(), a_mao);

    // O erro proibido: somar por linha infla o total (aqui, 13.558 de saída contra 4.784).
    let por_linha = soma_por_linha(&eventos);
    assert_eq!(por_linha.saida, 645 * 2 + 149 * 2 + 3_990 * 3);
    assert_ne!(
        por_linha, a_mao,
        "a fixture tem message.id repetido, então a soma por linha difere"
    );
    assert!(por_linha.saida > 2 * a_mao.saida);
}

#[test]
fn fold_session_basic_tokens_do_agente_tambem_por_mensagem() {
    let (_sondador, observador) = Observador::iniciar(
        principal_da_fixture("session_basic"),
        Duration::from_millis(10),
        INTERVALO_OBSOLESCENCIA,
        TETO_LOG_PADRAO,
    )
    .unwrap();
    let estado = observador.estado();
    let agente = Origem::Subagente(AgentId::new("a1b2c3d4e5f607182"));
    // msg_4a62…: out 437, cc 25330; msg_cdd1…: out 1408, cr 25330, cc 5842 (in 2 cada).
    assert_eq!(
        estado.tokens_da_origem(&agente),
        tokens(4, 1_845, 25_330, 31_172)
    );
    assert_eq!(
        estado.tokens_da_origem(&Origem::Principal),
        tokens(6, 4_784, 142_282, 29_712)
    );
    assert_eq!(estado.tokens(), tokens(10, 6_629, 167_612, 60_884));
    assert_eq!(
        estado.modelo(),
        Some("claude-opus-5"),
        "o modelo da sessão é o da principal, não o do agente"
    );
}

#[test]
fn fold_mesma_mensagem_sintetica_em_varias_linhas_conta_uma_vez() {
    let tmp = Temporario::novo();
    let arq = tmp.caminho().join("t.jsonl");
    let linha = |s: u32, bloco: &str| {
        format!(
            r#"{{"type":"assistant","timestamp":"2026-11-20T18:00:{s:02}Z","message":{{"id":"msg_x","model":"m","content":[{bloco}],"usage":{{"input_tokens":3,"output_tokens":10}}}}}}"#
        ) + "\n"
    };
    // Mensagem que só tem linhas de uso de ferramenta: o consumo não pode se perder.
    let tool = r#"{"type":"tool_use","id":"toolu_1","name":"Bash","input":{}}"#;
    fs::write(&arq, linha(1, tool) + &linha(2, tool) + &linha(3, tool)).unwrap();
    let (eventos, _) = eventos_do_arquivo(&arq);
    let mut estado = EstadoSessao::default();
    for e in &eventos {
        estado.aplicar(&Origem::Principal, e);
    }
    assert_eq!(estado.tokens(), tokens(3, 10, 0, 0));
}

// ------------------------------------------------- Rodada.reiniciou

fn iniciar(transcript: &std::path::Path) -> (app::sondagem::Sondador, Observador) {
    Observador::iniciar(
        transcript,
        Duration::from_millis(10),
        INTERVALO_OBSOLESCENCIA,
        TETO_LOG_PADRAO,
    )
    .unwrap()
}

type Instantaneo = (Tokens, usize, u64, u64, Vec<(DateTime<Utc>, String)>);

fn instantaneo(o: &Observador) -> Instantaneo {
    let atividade = o.estado().atividade().values().sum();
    let log = o
        .estado()
        .log()
        .entradas()
        .map(|e| (e.momento, e.texto.clone()))
        .collect();
    (
        o.estado().tokens(),
        o.estado().log().len(),
        atividade,
        o.estado().nao_reconhecidas(),
        log,
    )
}

/// O leitor reentrega tudo quando o transcript é substituído; o fold tem de
/// descartar o acumulado, senão tokens, log e atividade dobram.
#[test]
fn reinicio_principal_substituido_nao_duplica() {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, "session_basic");
    let (mut sondador, mut observador) = iniciar(&transcript);
    let antes = instantaneo(&observador);
    assert!(antes.0.saida > 0 && antes.1 > 0 && antes.2 > 0);

    let conteudo = fs::read_to_string(&transcript).unwrap();
    substituir_arquivo(&transcript, &conteudo); // mesmo conteúdo, outro arquivo
    let rodada = sondador.sondar().unwrap();
    assert!(rodada.reiniciou, "o leitor sinaliza o reinício");
    observador.atualizar(rodada);
    assert_eq!(instantaneo(&observador), antes, "nada duplicou");

    // Rodadas seguintes sem novidade também não mexem.
    observador.atualizar(sondador.sondar().unwrap());
    assert_eq!(instantaneo(&observador), antes);
}

#[test]
fn reinicio_principal_truncado_reflete_so_o_que_sobrou() {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, "session_basic");
    let (mut sondador, mut observador) = iniciar(&transcript);
    let completo = instantaneo(&observador);

    let conteudo = fs::read_to_string(&transcript).unwrap();
    let metade: String = conteudo
        .lines()
        .take(20)
        .map(|l| format!("{l}\n"))
        .collect();
    // Truncamento no lugar (mesmo inode, tamanho menor).
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(&transcript)
        .unwrap();
    f.set_len(metade.len() as u64).unwrap();
    drop(f);
    let rodada = sondador.sondar().unwrap();
    assert!(rodada.reiniciou);
    observador.atualizar(rodada);

    // Referência independente: um observador novo sobre o arquivo já truncado.
    let (_, referencia) = iniciar(&transcript);
    assert_eq!(instantaneo(&observador), instantaneo(&referencia));
    assert!(
        observador.estado().tokens().saida < completo.0.saida,
        "o total encolheu junto"
    );
}

#[test]
fn reinicio_agente_substituido_nao_duplica() {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, "session_basic");
    let (mut sondador, mut observador) = iniciar(&transcript);
    let antes = instantaneo(&observador);

    let arq = transcript_agente(&transcript, "a1b2c3d4e5f607182");
    let conteudo = fs::read_to_string(&arq).unwrap();
    substituir_arquivo(&arq, &conteudo);
    observador.atualizar(sondador.sondar().unwrap());
    assert_eq!(
        instantaneo(&observador),
        antes,
        "tokens, log e atividade do agente não duplicam"
    );
}

#[test]
fn reinicio_agente_que_some_leva_o_acumulado_dele() {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, "session_basic");
    let (mut sondador, mut observador) = iniciar(&transcript);
    let com_agente = observador.estado().tokens();
    fs::remove_file(transcript_agente(&transcript, "a1b2c3d4e5f607182")).unwrap();
    observador.atualizar(sondador.sondar().unwrap());
    assert!(observador.nos().is_empty());
    assert_eq!(
        observador.estado().tokens(),
        tokens(6, 4_784, 142_282, 29_712)
    );
    assert!(observador.estado().tokens().saida < com_agente.saida);
}

// ------------------------------------------------------------- 8.4

fn log_do(fixture_nome: &str) -> Vec<nucleo::EntradaLog> {
    let (_, observador) = iniciar(&principal_da_fixture(fixture_nome));
    observador.estado().log().entradas().cloned().collect()
}

#[test]
fn log_session_deep_uma_linha_e_ordem_cronologica_global() {
    let entradas = log_do("session_deep");
    assert!(entradas.len() > 10);
    for e in &entradas {
        assert!(!e.texto.contains('\n') && !e.texto.contains('\r'), "{e:?}");
    }
    let chaves: Vec<_> = entradas.iter().map(|e| (e.momento, e.seq)).collect();
    assert!(
        chaves.windows(2).all(|w| w[0] <= w[1]),
        "ordem cronológica global"
    );
    // O histórico dos agentes entra com os carimbos reais, de origens diferentes.
    let origens: HashSet<_> = entradas.iter().map(|e| e.origem.clone()).collect();
    assert!(origens.contains(&Origem::Principal));
    assert_eq!(
        origens
            .iter()
            .filter(|o| matches!(o, Origem::Subagente(_)))
            .count(),
        5
    );
    let primeiro_do_a1 = entradas
        .iter()
        .find(|e| e.origem == Origem::Subagente(AgentId::new("a0000000000000001")))
        .expect("entrada do agente 1");
    assert_eq!(
        primeiro_do_a1.momento.to_rfc3339(),
        "2026-11-10T07:43:03.472+00:00"
    );
}

#[test]
fn log_session_basic_intercala_principal_e_agente() {
    let entradas = log_do("session_basic");
    let eh_agente = |e: &nucleo::EntradaLog| matches!(e.origem, Origem::Subagente(_));
    let primeiro = entradas
        .iter()
        .position(eh_agente)
        .expect("entradas de agente");
    let ultimo = entradas
        .iter()
        .rposition(eh_agente)
        .expect("entradas de agente");
    assert!(
        entradas[..primeiro].iter().any(|e| !eh_agente(e)),
        "principal antes do agente"
    );
    assert!(
        entradas[ultimo..].iter().any(|e| !eh_agente(e)),
        "principal depois do agente"
    );
    assert!(
        entradas[primeiro..ultimo].iter().any(|e| !eh_agente(e))
            || ultimo - primeiro + 1 == entradas.iter().filter(|e| eh_agente(e)).count(),
        "o agente aparece no meio da principal, não anexado ao fim"
    );
}

#[test]
fn log_prompt_enorme_de_agente_entra_como_resumo_de_uma_linha() {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, "session_deep");
    let corpo = format!("{}\\n{}", "a".repeat(2_500), "b".repeat(2_500));
    let arq = transcript_agente(&transcript, "a0000000000000003");
    let separador = if fs::read_to_string(&arq).unwrap().ends_with('\n') {
        ""
    } else {
        "\n"
    };
    anexar(&arq, &format!("{separador}{}\n", linha_prompt(&corpo)));
    let (_, observador) = iniciar(&transcript);
    let omitidas: Vec<_> = observador
        .estado()
        .log()
        .entradas()
        .filter(|e| e.texto.contains("omitidos"))
        .collect();
    assert_eq!(omitidas.len(), 1);
    assert!(omitidas[0].texto.chars().count() < 200);
    assert!(!omitidas[0].texto.contains('\n'));
    assert!(
        observador
            .estado()
            .log()
            .entradas()
            .all(|e| !e.texto.contains(&"a".repeat(200)))
    );
}
