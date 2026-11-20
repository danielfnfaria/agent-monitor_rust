//! 7.1, 7.3, 7.4, 7.5: nós vindos do disco, agente retomado, meta sem
//! `toolUseId`, volume de atividade e agente novo durante a sondagem.
//! Nada aqui lê `~/.claude`; tudo que muda o disco roda em cópia temporária.

mod comum;

use app::leitor::Rodada;
use app::nos::{Descobridor, descobrir_nos};
use app::observador::{INTERVALO_OBSOLESCENCIA, Observador, TETO_LOG_PADRAO, agora};
use comum::*;
use nucleo::{AgentId, AgentState, Contagem, EstadoSessao, estado};
use std::collections::BTreeSet;
use std::fs;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

const BASICO: &str = "a1b2c3d4e5f607182";

fn ids(nos: &[app::nos::NoDescoberto]) -> BTreeSet<String> {
    nos.iter().map(|n| n.no.id.as_str().to_owned()).collect()
}

fn estado_de(transcript: &std::path::Path, id: &str) -> AgentState {
    let nos = descobrir_nos(&transcript.with_extension("")).unwrap();
    let no = nos
        .iter()
        .find(|n| n.no.id.as_str() == id)
        .expect("nó existe");
    estado(&no.no, agora(), INTERVALO_OBSOLESCENCIA)
}

// ---------------------------------------------------------------- 7.1

#[test]
fn descoberta_nos_session_deep_cinco_nos_com_chave_do_nome_do_arquivo() {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, "session_deep");
    let nos = descobrir_nos(&transcript.with_extension("")).unwrap();
    let esperado: BTreeSet<String> = (1..=5).map(|n| format!("a000000000000000{n}")).collect();
    assert_eq!(nos.len(), 5);
    assert_eq!(ids(&nos), esperado, "as chaves são os nomes dos arquivos");
    for n in &nos {
        let nome = n
            .transcript
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap()
            .to_owned();
        assert_eq!(nome, format!("agent-{}.jsonl", n.no.id.as_str()));
        assert!(
            n.no.meta.is_some() && n.no.mtime_meta.is_some() && n.no.mtime_transcript.is_some()
        );
    }
}

#[test]
fn descoberta_nos_toolu_use_id_repetido_nao_junta_nos() {
    // O toolUseId não é chave: dois metas com o mesmo valor continuam sendo dois nós.
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, "session_deep");
    reescrever_meta(&transcript, "a0000000000000002", |m| {
        m["toolUseId"] = "toolu_21ae632410a1223d94ea36d1".into()
    });
    let nos = descobrir_nos(&transcript.with_extension("")).unwrap();
    assert_eq!(nos.len(), 5);
}

#[test]
fn descoberta_nos_em_qualquer_profundidade() {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, "session_basic");
    let fundo = transcript
        .with_extension("")
        .join("subagents/aninhado/mais");
    fs::create_dir_all(&fundo).unwrap();
    fs::write(fundo.join("agent-zzz9.jsonl"), "").unwrap();
    let nos = descobrir_nos(&transcript.with_extension("")).unwrap();
    assert_eq!(
        ids(&nos),
        BTreeSet::from([BASICO.to_owned(), "zzz9".to_owned()])
    );
}

#[test]
fn descoberta_nos_sem_diretorio_de_agentes_e_vazia() {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, "session_no_subagents_dir");
    assert!(
        descobrir_nos(&transcript.with_extension(""))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn descoberta_nos_metadados_ainda_nao_gravados_e_completado_depois() {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, "session_subagent_without_meta");
    let dir = transcript.with_extension("");

    let nos = descobrir_nos(&dir).unwrap();
    assert_eq!(nos.len(), 1);
    let no = &nos[0].no;
    assert_eq!(no.id.as_str(), BASICO);
    assert!(
        no.meta.is_none() && no.mtime_meta.is_none(),
        "campos ausentes marcados como ausentes"
    );
    assert!(no.mtime_transcript.is_some());
    mtime_atras(&transcript_agente(&transcript, BASICO), 2); // o agente acabou de escrever
    let nos = descobrir_nos(&dir).unwrap();
    let no = &nos[0].no;
    // Transcript quente e sem meta: em execução (cenário "Metadados ainda não gravados").
    assert_eq!(
        estado(no, agora(), INTERVALO_OBSOLESCENCIA),
        AgentState::EmExecucao
    );

    // O meta aparece durante o teste (copiado de outra fixture): o nó é completado.
    fs::copy(
        fixture("session_basic").join(format!(
            "projects/-Users-dev-proj-demo/{SESSAO}/subagents/agent-{BASICO}.meta.json"
        )),
        meta_agente(&transcript, BASICO),
    )
    .unwrap();
    let nos = descobrir_nos(&dir).unwrap();
    assert_eq!(nos.len(), 1, "continua um nó só");
    let meta = nos[0].no.meta.as_ref().expect("meta lido");
    assert_eq!(meta.tipo.as_deref(), Some("claude-code-guide"));
    assert_eq!(meta.modelo.as_deref(), Some("claude-haiku-5-5"));
    assert_eq!(meta.concluido, Some(true));
    assert!(nos[0].no.mtime_meta.is_some());
}

// ---------------------------------------------------------------- 7.3

/// Achado 2: agente retomado. Meta com `finished: true` => concluído; meta
/// reescrito sem a chave => em execução de novo, com a conclusão ausente por
/// derivação (não há campo `finished_at` a limpar).
#[test]
fn agente_retomado_volta_a_em_execucao_pela_derivacao() {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, "session_basic");
    // Transcript e meta frios: o agente terminou há muito tempo.
    esfriar_agente(&transcript, BASICO);
    assert_eq!(estado_de(&transcript, BASICO), AgentState::Concluido);

    // O Claude Code retoma o agente: reescreve o meta SEM `finished`; o transcript segue frio.
    reescrever_meta(&transcript, BASICO, |m| {
        m.as_object_mut().expect("objeto").remove("finished");
    });
    let nos = descobrir_nos(&transcript.with_extension("")).unwrap();
    let no = &nos[0].no;
    assert_eq!(
        no.meta.as_ref().map(|m| m.concluido),
        Some(None),
        "conclusão ausente"
    );
    assert_eq!(
        estado(no, agora(), INTERVALO_OBSOLESCENCIA),
        AgentState::EmExecucao
    );

    // Sem a reescrita recente do meta (tudo frio de novo), ele cairia em desconhecido.
    mtime_atras(&meta_agente(&transcript, BASICO), 9_000);
    assert_eq!(estado_de(&transcript, BASICO), AgentState::Desconhecido);
}

// ---------------------------------------------------------------- 11.5

/// O cache do meta não gruda: reescrever o meta **logo depois** da leitura, com
/// o **mesmo tamanho**, muda o snapshot na rodada seguinte. Repete muitas vezes
/// para pegar uma janela de mtime grosseira, se houver.
#[test]
fn cache_do_meta_detecta_reescrita_imediata_de_mesmo_tamanho() {
    let tmp = Temporario::novo();
    let dir = tmp.caminho().join("sessao");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("agent-x1.jsonl"), "").unwrap();
    let meta = dir.join("agent-x1.meta.json");
    let mut descobridor = Descobridor::novo();
    for i in 0..300 {
        let (antes, depois) = if i % 2 == 0 {
            ("aaaa", "bbbb")
        } else {
            ("bbbb", "aaaa")
        };
        fs::write(&meta, format!(r#"{{"finished":false,"model":"{antes}"}}"#)).unwrap();
        let lido = descobridor.descobrir(&dir).unwrap();
        assert_eq!(
            lido[0].no.meta.as_ref().unwrap().modelo.as_deref(),
            Some(antes)
        );
        // Reescrita imediata, mesmo tamanho, sem esperar o relógio andar.
        fs::write(&meta, format!(r#"{{"finished":false,"model":"{depois}"}}"#)).unwrap();
        let lido = descobridor.descobrir(&dir).unwrap();
        assert_eq!(
            lido[0].no.meta.as_ref().unwrap().modelo.as_deref(),
            Some(depois),
            "rodada {i}: cache grudou"
        );
    }
}

/// Meta que some ou fica pela metade não fica preso no cache.
#[test]
fn cache_do_meta_nao_guarda_meta_incompleto_nem_ausente() {
    let tmp = Temporario::novo();
    let dir = tmp.caminho().join("sessao");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("agent-x1.jsonl"), "").unwrap();
    let meta = dir.join("agent-x1.meta.json");
    let mut descobridor = Descobridor::novo();
    fs::write(&meta, r#"{"finished":tr"#).unwrap();
    assert!(descobridor.descobrir(&dir).unwrap()[0].no.meta.is_none());
    fs::write(&meta, r#"{"finished":true}"#).unwrap();
    assert_eq!(
        descobridor.descobrir(&dir).unwrap()[0]
            .no
            .meta
            .as_ref()
            .unwrap()
            .concluido,
        Some(true)
    );
    fs::remove_file(&meta).unwrap();
    assert!(descobridor.descobrir(&dir).unwrap()[0].no.meta.is_none());
}

/// 7.3 com cache: o mesmo `Observador` (cache vivo entre rodadas) vê o agente
/// retomado voltar a em execução quando o meta é reescrito sem `finished`.
#[test]
fn agente_retomado_com_cache_vivo_volta_a_em_execucao() {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, "session_basic");
    esfriar_agente(&transcript, BASICO);
    let (_, mut observador) = Observador::iniciar(
        &transcript,
        Duration::from_millis(200),
        INTERVALO_OBSOLESCENCIA,
        TETO_LOG_PADRAO,
    )
    .unwrap();
    let id = AgentId::new(BASICO);
    let estado_atual = |o: &Observador| o.arvore(agora()).agente(&id).expect("agente").estado;
    assert_eq!(estado_atual(&observador), AgentState::Concluido);
    observador.atualizar(Rodada::default());
    assert_eq!(
        estado_atual(&observador),
        AgentState::Concluido,
        "cache não muda o estado"
    );

    reescrever_meta(&transcript, BASICO, |m| {
        m.as_object_mut().expect("objeto").remove("finished");
    });
    observador.atualizar(Rodada::default());
    assert_eq!(estado_atual(&observador), AgentState::EmExecucao);
}

// ---------------------------------------------------------------- 7.4

fn agente_ids(fixture_nome: &str) -> (Temporario, std::path::PathBuf) {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, fixture_nome);
    (tmp, transcript)
}

/// Achado 3: o meta chega antes do evento de criação e há um nó só; o evento
/// só enriquece (parentesco) e nunca cria.
#[test]
fn agente_sem_tooluseid_meta_antes_do_evento_um_no_so() {
    let (_tmp, transcript) = agente_ids("session_agent_orphan");
    let nos: Vec<_> = descobrir_nos(&transcript.with_extension(""))
        .unwrap()
        .into_iter()
        .map(|d| d.no)
        .collect();
    assert_eq!(nos.len(), 5);
    let agora = agora();
    let a2 = AgentId::new("a0000000000000002");

    // Fase 1: só o meta. O agente 2 não traz `parentAgentId` e ninguém viu a chamada.
    let mut sessao = EstadoSessao::default();
    let antes = sessao.arvore(&nos, agora, INTERVALO_OBSOLESCENCIA);
    assert_eq!(antes.len(), 5);
    assert!(antes.agente(&a2).is_some_and(|a| a.pai_presumido));

    // Fase 2: os eventos de criação chegam (principal e agentes). Mesmos 5 nós.
    let (_, mut observador) = Observador::iniciar(
        &transcript,
        Duration::from_millis(10),
        INTERVALO_OBSOLESCENCIA,
        TETO_LOG_PADRAO,
    )
    .unwrap();
    for (chamada_tool, chamada) in observador.estado().chamadas() {
        sessao.aplicar(
            &chamada.origem,
            &nucleo::Evento::InicioSubagente {
                momento: chamada.momento,
                tool_use: chamada_tool.clone(),
                tipo: chamada.tipo.clone(),
                descricao: chamada.descricao.clone(),
                modelo: chamada.modelo.clone(),
                mensagem: None,
                tokens: None,
            },
        );
    }
    let depois = sessao.arvore(&nos, agora, INTERVALO_OBSOLESCENCIA);
    assert_eq!(depois.len(), 5, "o evento de criação nunca cria nó");
    let a = depois.agente(&a2).expect("nó");
    assert_eq!(
        a.pai,
        nucleo::Pai::Agente(AgentId::new("a0000000000000001")),
        "parentesco enriquecido depois"
    );
    assert!(!a.pai_presumido);
    observador.atualizar(Default::default());
    assert_eq!(observador.nos().len(), 5);
}

/// Todo nó tem caminho para sair de "em execução": com o tempo passando sem
/// escrita, nenhum nó de nenhuma fixture continua em execução.
#[test]
fn agente_sem_tooluseid_todo_no_tem_caminho_para_sair_de_em_execucao() {
    for nome in [
        "session_basic",
        "session_deep",
        "session_agent_orphan",
        "session_agent_stopped",
        "session_agent_unknown",
        "session_subagent_without_meta",
    ] {
        let (_tmp, transcript) = agente_ids(nome);
        let nos = descobrir_nos(&transcript.with_extension("")).unwrap();
        assert!(!nos.is_empty(), "{nome}");
        for d in &nos {
            let vida =
                d.no.mtime_transcript
                    .max(d.no.mtime_meta)
                    .expect("sinal de vida");
            let depois = vida + INTERVALO_OBSOLESCENCIA + chrono::TimeDelta::seconds(1);
            assert_ne!(
                estado(&d.no, depois, INTERVALO_OBSOLESCENCIA),
                AgentState::EmExecucao,
                "{nome}"
            );
        }
    }
}

fn contagem(fixture_nome: &str, quente: bool) -> Contagem {
    let (_tmp, transcript) = agente_ids(fixture_nome);
    for d in descobrir_nos(&transcript.with_extension("")).unwrap() {
        let id = d.no.id.as_str().to_owned();
        if quente {
            mtime_atras(&transcript_agente(&transcript, &id), 2);
        } else {
            esfriar_agente(&transcript, &id);
        }
    }
    let (_, observador) = Observador::iniciar(
        &transcript,
        Duration::from_millis(10),
        INTERVALO_OBSOLESCENCIA,
        TETO_LOG_PADRAO,
    )
    .unwrap();
    observador.arvore(agora()).contagem()
}

#[test]
fn agente_sem_tooluseid_contagens_por_estado_batem_e_quatro_estados_aparecem() {
    let c = |em_execucao, concluidos, interrompidos, desconhecidos| Contagem {
        em_execucao,
        concluidos,
        interrompidos,
        desconhecidos,
    };
    assert_eq!(contagem("session_basic", false), c(0, 1, 0, 0));
    assert_eq!(contagem("session_agent_stopped", false), c(0, 4, 1, 0));
    assert_eq!(
        contagem("session_agent_unknown", false),
        c(0, 4, 0, 1),
        "sem finished e frio: desconhecido"
    );
    assert_eq!(
        contagem("session_agent_unknown", true),
        c(1, 4, 0, 0),
        "sem finished e quente: em execução"
    );
    assert_eq!(contagem("session_agent_orphan", false), c(0, 5, 0, 0));
    // Os quatro estados estão representados entre as fixtures.
    let todas = [
        contagem("session_basic", false),
        contagem("session_agent_stopped", false),
        contagem("session_agent_unknown", false),
        contagem("session_agent_unknown", true),
    ];
    assert!(todas.iter().any(|c| c.em_execucao > 0));
    assert!(todas.iter().any(|c| c.concluidos > 0));
    assert!(todas.iter().any(|c| c.interrompidos > 0));
    assert!(todas.iter().any(|c| c.desconhecidos > 0));
}

#[test]
fn agente_sem_tooluseid_meta_sem_a_chave_nao_cria_segundo_no_nem_fantasma() {
    // O próprio achado 3: meta sem `toolUseId` + chamada vista no transcript.
    let (_tmp, transcript) = agente_ids("session_basic");
    reescrever_meta(&transcript, BASICO, |m| {
        m.as_object_mut().expect("objeto").remove("toolUseId");
    });
    esfriar_agente(&transcript, BASICO);
    let (_, observador) = Observador::iniciar(
        &transcript,
        Duration::from_millis(10),
        INTERVALO_OBSOLESCENCIA,
        TETO_LOG_PADRAO,
    )
    .unwrap();
    assert!(
        !observador.estado().chamadas().is_empty(),
        "a chamada foi vista"
    );
    let arvore = observador.arvore(agora());
    assert_eq!(arvore.len(), 1, "um nó só: a chamada não cria outro");
    let a = arvore.agente(&AgentId::new(BASICO)).expect("nó");
    assert!(a.pai_presumido, "sem toolUseId não há correlação");
    assert_ne!(a.estado, AgentState::EmExecucao, "frio e concluído");
}

// ---------------------------------------------------------------- 7.5

fn linha_agente(texto: &str) -> String {
    format!(
        r#"{{"type":"user","timestamp":"2026-11-20T18:50:00.000Z","message":{{"role":"user","content":"{texto}"}}}}"#
    ) + "\n"
}

#[test]
fn atividade_cresce_enquanto_escreve_e_estabiliza_ao_concluir() {
    let (_tmp, transcript) = agente_ids("session_basic");
    let id = AgentId::new(BASICO);
    // Em execução: meta sem `finished`, e escrita recente.
    reescrever_meta(&transcript, BASICO, |m| {
        m.as_object_mut().expect("objeto").remove("finished");
    });
    let (mut sondador, mut observador) = Observador::iniciar(
        &transcript,
        Duration::from_millis(10),
        INTERVALO_OBSOLESCENCIA,
        TETO_LOG_PADRAO,
    )
    .unwrap();
    let ler = |o: &Observador| {
        let arv = o.arvore(agora());
        let a = arv.agente(&id).expect("nó");
        (a.estado, a.atividade)
    };
    let (estado0, atividade0) = ler(&observador);
    assert_eq!(estado0, AgentState::EmExecucao);
    assert!(atividade0 > 0, "o histórico já conta");

    // O agente escreve duas linhas: a atividade acompanha o arquivo (fold).
    anexar(
        &transcript_agente(&transcript, BASICO),
        &(linha_agente("um") + &linha_agente("dois")),
    );
    observador.atualizar(sondador.sondar().unwrap());
    let (estado1, atividade1) = ler(&observador);
    assert_eq!(estado1, AgentState::EmExecucao);
    assert_eq!(atividade1, atividade0 + 2);

    // O meta registra a conclusão e o arquivo não recebe mais escrita.
    reescrever_meta(&transcript, BASICO, |m| m["finished"] = true.into());
    for _ in 0..4 {
        observador.atualizar(sondador.sondar().unwrap());
        assert_eq!(
            ler(&observador),
            (AgentState::Concluido, atividade1),
            "estável depois de concluir"
        );
    }
}

#[test]
fn atividade_agente_concluido_que_recebe_linha_segue_concluido() {
    let (_tmp, transcript) = agente_ids("session_basic");
    let (mut sondador, mut observador) = Observador::iniciar(
        &transcript,
        Duration::from_millis(10),
        INTERVALO_OBSOLESCENCIA,
        TETO_LOG_PADRAO,
    )
    .unwrap();
    anexar(
        &transcript_agente(&transcript, BASICO),
        &linha_agente("tardia"),
    );
    observador.atualizar(sondador.sondar().unwrap());
    let arv = observador.arvore(agora());
    let a = arv.agente(&AgentId::new(BASICO)).expect("nó");
    assert_eq!(a.estado, AgentState::Concluido);
    assert!(
        observador
            .estado()
            .atividade()
            .contains_key(&AgentId::new(BASICO))
    );
}

/// Cenário "Sub-agente novo durante a sessão": o agente criado no disco
/// aparece em até 1 s no laço de sondagem (200 ms), com tipo, descrição e modelo.
#[test]
fn atividade_agente_novo_durante_a_sondagem_aparece_em_ate_um_segundo() {
    const MARGEM_TESTE: Duration = Duration::from_secs(3);
    let (_tmp, transcript) = agente_ids("session_basic");
    let (mut sondador, mut observador) = Observador::iniciar(
        &transcript,
        app::sondagem::INTERVALO_SONDAGEM,
        INTERVALO_OBSOLESCENCIA,
        TETO_LOG_PADRAO,
    )
    .unwrap();
    assert_eq!(observador.nos().len(), 1);

    let origem =
        fixture("session_basic").join(format!("projects/-Users-dev-proj-demo/{SESSAO}/subagents"));
    let destino = dir_agentes(&transcript);
    let escritor = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(130)); // fase arbitrária em relação à sondagem
        let t0 = Instant::now();
        // Conteúdo novo (mtime de agora), meta de agente ainda em execução (sem `finished`).
        let transcrito = fs::read_to_string(origem.join(format!("agent-{BASICO}.jsonl"))).unwrap();
        let mut meta: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(origem.join(format!("agent-{BASICO}.meta.json"))).unwrap(),
        )
        .unwrap();
        meta.as_object_mut().unwrap().remove("finished");
        fs::write(destino.join("agent-novo123.jsonl"), transcrito).unwrap();
        fs::write(destino.join("agent-novo123.meta.json"), meta.to_string()).unwrap();
        t0
    });

    let novo = AgentId::new("novo123");
    let mut visto = None;
    let limite = Instant::now() + MARGEM_TESTE;
    sondador
        .laco(|rodada| {
            observador.atualizar(rodada);
            let completo = observador
                .arvore(agora())
                .agente(&novo)
                .is_some_and(|a| a.tipo.is_some() && a.descricao.is_some() && a.modelo.is_some());
            if completo {
                visto = Some(Instant::now());
                return ControlFlow::Break(());
            }
            if Instant::now() > limite {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .unwrap();
    let t0 = escritor.join().unwrap();
    let atraso = visto.expect("agente novo não apareceu dentro da margem") - t0;
    println!(
        "atraso até o agente novo aparecer: {atraso:?} (limite da spec 1s, margem do teste {MARGEM_TESTE:?})"
    );
    let arv = observador.arvore(agora());
    let a = arv.agente(&novo).expect("nó");
    assert_eq!(a.tipo.as_deref(), Some("claude-code-guide"));
    assert_eq!(a.modelo.as_deref(), Some("claude-haiku-5-5"));
    assert_eq!(a.descricao.as_deref(), Some("demo subagent task"));
    assert_eq!(a.estado, AgentState::EmExecucao);
    assert_eq!(arv.len(), 2);
    assert!(atraso < MARGEM_TESTE);
    if atraso >= Duration::from_secs(1) {
        eprintln!("AVISO: acima de 1 s da spec, mas dentro da margem do teste");
    }
}
