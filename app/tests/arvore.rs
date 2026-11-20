//! 9.1 a 9.4: parentesco derivado, pai presumido, ancestral como caminho e
//! contagem por estado, sobre as fixtures com `subagents/`.
//! Mutações de fixture acontecem só em cópia temporária.

mod comum;

use app::nos::descobrir_nos;
use app::observador::{INTERVALO_OBSOLESCENCIA, Observador, TETO_LOG_PADRAO, agora};
use comum::*;
use nucleo::{AgentId, AgentState, Arvore, Contagem, Pai};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

const A1: &str = "a0000000000000001";
const A2: &str = "a0000000000000002";
const A3: &str = "a0000000000000003";
const A4: &str = "a0000000000000004";
const A5: &str = "a0000000000000005";

fn id(s: &str) -> AgentId {
    AgentId::new(s)
}

fn arvore_de(transcript: &Path) -> Arvore {
    let (_, observador) = Observador::iniciar(
        transcript,
        Duration::from_millis(10),
        INTERVALO_OBSOLESCENCIA,
        TETO_LOG_PADRAO,
    )
    .unwrap();
    observador.arvore(agora())
}

fn copia(nome: &str) -> (Temporario, PathBuf) {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, nome);
    (tmp, transcript)
}

fn ids_de(v: Vec<&nucleo::VisaoAgente>) -> Vec<String> {
    v.into_iter().map(|a| a.id.as_str().to_owned()).collect()
}

/// Põe o agente num estado conhecido, mexendo só no meta e nos mtimes da cópia.
fn por_estado(transcript: &Path, agente: &str, estado: AgentState) {
    match estado {
        AgentState::Concluido => {
            reescrever_meta(transcript, agente, |m| m["finished"] = true.into());
            esfriar_agente(transcript, agente);
        }
        AgentState::Interrompido => {
            reescrever_meta(transcript, agente, |m| m["stoppedByUser"] = true.into());
            esfriar_agente(transcript, agente);
        }
        AgentState::Desconhecido | AgentState::EmExecucao => {
            reescrever_meta(transcript, agente, |m| {
                m.as_object_mut().expect("objeto").remove("finished");
            });
            esfriar_agente(transcript, agente);
            if estado == AgentState::EmExecucao {
                mtime_atras(&transcript_agente(transcript, agente), 2);
            }
        }
    }
}

// ---------------------------------------------------------------- 9.1

#[test]
fn parentesco_session_deep_tres_niveis() {
    let (_tmp, transcript) = copia("session_deep");
    let arvore = arvore_de(&transcript);
    assert_eq!(arvore.len(), 5);

    // Da sessão principal a qualquer agente, descendo pelos filhos.
    assert_eq!(ids_de(arvore.filhos(&Pai::Sessao)), [A1]);
    // Filhos em ordem de criação (instante da chamada): A3 foi chamado antes de A2, A5 antes de A4.
    assert_eq!(ids_de(arvore.filhos(&Pai::Agente(id(A1)))), [A3, A2]);
    assert_eq!(ids_de(arvore.filhos(&Pai::Agente(id(A2)))), [A5, A4]);
    assert!(arvore.filhos(&Pai::Agente(id(A3))).is_empty());

    let prof = |a: &str| arvore.agente(&id(a)).map(|v| v.profundidade);
    assert_eq!(
        [prof(A1), prof(A2), prof(A3), prof(A4), prof(A5)],
        [Some(1), Some(2), Some(2), Some(3), Some(3)]
    );
    // O pai do agente de terceiro nível é o agente que o disparou, não a sessão.
    for (filho, pai) in [(A2, A1), (A3, A1), (A4, A2), (A5, A2)] {
        assert_eq!(
            arvore.agente(&id(filho)).map(|v| &v.pai),
            Some(&Pai::Agente(id(pai))),
            "{filho}"
        );
    }
    for a in arvore.agentes() {
        let caminho = arvore.caminho_ate(&a.id).expect("alcançável");
        assert_eq!(caminho.len() as u32, a.profundidade, "{}", a.id.as_str());
        assert_eq!(caminho.last().map(|v| &v.id), Some(&a.id));
        assert!(!a.pai_presumido);
    }
    assert_eq!(ids_de(arvore.caminho_ate(&id(A5)).unwrap()), [A1, A2, A5]);
}

#[test]
fn parentesco_e_derivado_a_cada_rodada_nao_acumulado() {
    let (_tmp, transcript) = copia("session_deep");
    let (mut sondador, mut observador) = Observador::iniciar(
        &transcript,
        Duration::from_millis(10),
        INTERVALO_OBSOLESCENCIA,
        TETO_LOG_PADRAO,
    )
    .unwrap();
    assert_eq!(
        observador
            .arvore(agora())
            .agente(&id(A3))
            .map(|v| v.profundidade),
        Some(2)
    );

    // O meta passa a dizer que o pai do A3 é o A2: a árvore muda na rodada seguinte.
    reescrever_meta(&transcript, A3, |m| m["parentAgentId"] = A2.into());
    observador.atualizar(sondador.sondar().unwrap());
    let depois = observador.arvore(agora());
    assert_eq!(
        depois.agente(&id(A3)).map(|v| (&v.pai, v.profundidade)),
        Some((&Pai::Agente(id(A2)), 3))
    );
    assert_eq!(ids_de(depois.filhos(&Pai::Agente(id(A1)))), [A2]);

    // E volta: nada ficou preso do estado anterior.
    reescrever_meta(&transcript, A3, |m| m["parentAgentId"] = A1.into());
    observador.atualizar(sondador.sondar().unwrap());
    let volta = observador.arvore(agora());
    assert_eq!(
        volta.agente(&id(A3)).map(|v| (&v.pai, v.profundidade)),
        Some((&Pai::Agente(id(A1)), 2))
    );
}

// ---------------------------------------------------------------- 9.2

/// `session_agent_orphan` não traz `parentAgentId` nos agentes 1 e 2, mas a
/// chamada que criou cada um aparece num transcript (o principal e o do
/// agente 1): pela regra da spec o pai é determinável por correlação, então o
/// parentesco NÃO é presumido. Esta é a árvore do `session_deep`.
#[test]
fn pai_presumido_session_agent_orphan_resolve_por_correlacao() {
    let (_tmp, transcript) = copia("session_agent_orphan");
    let arvore = arvore_de(&transcript);
    let a1 = arvore.agente(&id(A1)).unwrap();
    let a2 = arvore.agente(&id(A2)).unwrap();
    assert_eq!(
        (&a1.pai, a1.pai_presumido),
        (&Pai::Sessao, false),
        "chamada vista no transcript principal"
    );
    assert_eq!(
        (&a2.pai, a2.pai_presumido),
        (&Pai::Agente(id(A1)), false),
        "chamada vista no transcript do agente 1"
    );
    assert!(arvore.agentes().all(|a| !a.pai_presumido));
}

/// O caso do pai realmente indeterminável: sem `parentAgentId` e sem
/// `toolUseId` no meta, nada correlaciona. Construído em tempo de teste.
#[test]
fn pai_presumido_orphan_sem_tooluseid_e_sinalizado() {
    let (_tmp, transcript) = copia("session_agent_orphan");
    reescrever_meta(&transcript, A2, |m| {
        m.as_object_mut().expect("objeto").remove("toolUseId");
    });
    let arvore = arvore_de(&transcript);
    let a2 = arvore.agente(&id(A2)).unwrap();
    assert_eq!(
        a2.pai,
        Pai::Sessao,
        "aparece como filho da sessão principal"
    );
    assert!(
        a2.pai_presumido,
        "marcado como presumido, não como pai real"
    );
    assert_eq!(arvore.len(), 5);
    // Quem tem pai conhecido segue com a flag desligada.
    let conhecido = arvore.agente(&id(A4)).unwrap();
    assert_eq!(conhecido.pai, Pai::Agente(id(A2)));
    assert!(!conhecido.pai_presumido);
}

#[test]
fn pai_presumido_subagente_sem_meta_e_filho_presumido_da_sessao() {
    let (_tmp, transcript) = copia("session_subagent_without_meta");
    let arvore = arvore_de(&transcript);
    let a = arvore
        .agente(&id("a1b2c3d4e5f607182"))
        .expect("nó do disco");
    assert_eq!(a.pai, Pai::Sessao);
    assert!(a.pai_presumido);
    assert_eq!(a.profundidade, 1);
    // Com o meta, a chamada correlaciona (toolUseId) e o parentesco passa a ser real.
    std::fs::copy(
        fixture("session_basic").join(format!(
            "projects/-Users-dev-proj-demo/{SESSAO}/subagents/agent-a1b2c3d4e5f607182.meta.json"
        )),
        meta_agente(&transcript, "a1b2c3d4e5f607182"),
    )
    .unwrap();
    let completo = arvore_de(&transcript);
    let a = completo.agente(&id("a1b2c3d4e5f607182")).unwrap();
    assert_eq!((&a.pai, a.pai_presumido), (&Pai::Sessao, false));
}

#[test]
fn pai_presumido_pai_do_meta_inexistente_ou_em_ciclo_nao_e_inventado() {
    let (_tmp, transcript) = copia("session_deep");
    // Pai fantasma; e A4 <-> A5 apontando um para o outro (sem toolUseId para correlacionar).
    reescrever_meta(&transcript, A3, |m| {
        m["parentAgentId"] = "nao_existe".into();
        m.as_object_mut().expect("objeto").remove("toolUseId");
    });
    reescrever_meta(&transcript, A4, |m| {
        m["parentAgentId"] = A5.into();
        m.as_object_mut().expect("objeto").remove("toolUseId");
    });
    reescrever_meta(&transcript, A5, |m| {
        m["parentAgentId"] = A4.into();
        m.as_object_mut().expect("objeto").remove("toolUseId");
    });
    let arvore = arvore_de(&transcript);
    for a in [A3, A4, A5] {
        let v = arvore.agente(&id(a)).unwrap();
        assert_eq!(
            (&v.pai, v.pai_presumido, v.profundidade),
            (&Pai::Sessao, true, 1),
            "{a}"
        );
        assert!(arvore.caminho_ate(&id(a)).is_some(), "sem galho solto: {a}");
    }
}

// ---------------------------------------------------------------- 9.3

#[test]
fn caminho_vivo_session_deep_combinacoes_de_estado() {
    use AgentState::*;
    type Caso = (
        &'static str,
        [(&'static str, AgentState); 5],
        Vec<&'static str>,
    );
    let casos: Vec<Caso> = vec![
        (
            "avô concluído, pai desconhecido, neto em execução",
            [
                (A1, Concluido),
                (A2, Desconhecido),
                (A3, Concluido),
                (A4, EmExecucao),
                (A5, Concluido),
            ],
            vec![A1, A2],
        ),
        (
            "só o irmão em execução: o pai desconhecido não é caminho",
            [
                (A1, Concluido),
                (A2, Desconhecido),
                (A3, EmExecucao),
                (A4, Concluido),
                (A5, Concluido),
            ],
            vec![A1],
        ),
        (
            "avô interrompido e pai concluído até o neto vivo",
            [
                (A1, Interrompido),
                (A2, Concluido),
                (A3, Concluido),
                (A4, Concluido),
                (A5, EmExecucao),
            ],
            vec![A1, A2],
        ),
        (
            "pai em execução também leva o avô",
            [
                (A1, Concluido),
                (A2, EmExecucao),
                (A3, Concluido),
                (A4, Concluido),
                (A5, Concluido),
            ],
            vec![A1],
        ),
        (
            "ninguém em execução: nenhum ancestral é caminho",
            [
                (A1, Concluido),
                (A2, Desconhecido),
                (A3, Concluido),
                (A4, Concluido),
                (A5, Interrompido),
            ],
            vec![],
        ),
    ];
    for (nome, estados, esperado) in casos {
        let (_tmp, transcript) = copia("session_deep");
        for (agente, estado) in estados {
            por_estado(&transcript, agente, estado);
        }
        let arvore = arvore_de(&transcript);
        for (agente, estado) in estados {
            assert_eq!(
                arvore.agente(&id(agente)).map(|v| v.estado),
                Some(estado),
                "{nome}: {agente}"
            );
        }
        let encontrado: BTreeSet<String> = arvore
            .ancestrais_encerrados_no_caminho()
            .into_iter()
            .map(|a| a.as_str().to_owned())
            .collect();
        let esperado: BTreeSet<String> = esperado.iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(encontrado, esperado, "{nome}");
        // Em execução não se confunde com ancestral encerrado.
        for a in arvore.agentes() {
            assert_eq!(
                arvore.eh_caminho(&a.id),
                esperado.contains(a.id.as_str()),
                "{nome}: {}",
                a.id.as_str()
            );
            if a.estado == EmExecucao {
                assert!(!arvore.eh_caminho(&a.id), "{nome}");
            }
        }
    }
}

#[test]
fn caminho_vivo_distingue_encerrado_de_em_execucao_no_caminho() {
    use AgentState::*;
    let (_tmp, transcript) = copia("session_deep");
    for (agente, estado) in [
        (A1, Concluido),
        (A2, EmExecucao),
        (A3, Concluido),
        (A4, EmExecucao),
        (A5, Concluido),
    ] {
        por_estado(&transcript, agente, estado);
    }
    let caminhos = arvore_de(&transcript).caminhos_vivos();
    assert_eq!(caminhos.len(), 2);
    let do_a4 = caminhos.iter().find(|c| c.agente == id(A4)).unwrap();
    assert_eq!(
        do_a4.ancestrais,
        vec![(id(A1), Concluido), (id(A2), EmExecucao)]
    );
    let do_a2 = caminhos.iter().find(|c| c.agente == id(A2)).unwrap();
    assert_eq!(do_a2.ancestrais, vec![(id(A1), Concluido)]);
}

// ---------------------------------------------------------------- 9.4

const COM_AGENTES: [&str; 8] = [
    "session_basic",
    "session_deep",
    "session_agent_orphan",
    "session_agent_stopped",
    "session_agent_unknown",
    "session_subagent_without_meta",
    "session_invalid_json",
    "session_truncated_tail",
];

#[test]
fn contagem_soma_das_contagens_e_o_total_de_nos_em_todas_as_fixtures() {
    // (fixture, tem `subagents/`) -- a soma é o total de arquivos agent-*.jsonl.
    for nome in COM_AGENTES
        .iter()
        .chain(["session_unknown_type", "session_no_subagents_dir"].iter())
    {
        let (_tmp, transcript) = copia(nome);
        let arquivos = descobrir_nos(&transcript.with_extension("")).unwrap().len();
        let esperado = std::fs::read_dir(dir_agentes(&transcript))
            .map(|d| {
                d.filter_map(Result::ok)
                    .filter(|e| e.file_name().to_string_lossy().ends_with(".jsonl"))
                    .count()
            })
            .unwrap_or(0);
        let c = arvore_de(&transcript).contagem();
        assert_eq!(arquivos, esperado, "{nome}");
        assert_eq!(c.total(), esperado, "{nome}");
    }
}

#[test]
fn contagem_desconhecido_nunca_entra_em_em_execucao() {
    // Sem nenhum sinal de vida, todo agente sem `finished` é desconhecido.
    for nome in COM_AGENTES {
        let (_tmp, transcript) = copia(nome);
        for d in descobrir_nos(&transcript.with_extension("")).unwrap() {
            let agente = d.no.id.as_str().to_owned();
            if meta_agente(&transcript, &agente).exists() {
                reescrever_meta(&transcript, &agente, |m| {
                    m.as_object_mut().expect("objeto").remove("finished");
                    m.as_object_mut().expect("objeto").remove("stoppedByUser");
                });
            }
            esfriar_agente(&transcript, &agente);
        }
        let c = arvore_de(&transcript).contagem();
        assert_eq!(c.em_execucao, 0, "{nome}");
        assert_eq!(c.desconhecidos, c.total(), "{nome}");
    }
    // E o caso exato do cenário: um agente sem `finished`, frio, ao lado de um quente.
    let (_tmp, transcript) = copia("session_agent_unknown");
    esfriar_agente(&transcript, A5);
    let c = arvore_de(&transcript).contagem();
    assert_eq!(
        c,
        Contagem {
            em_execucao: 0,
            concluidos: 4,
            interrompidos: 0,
            desconhecidos: 1
        }
    );
}
