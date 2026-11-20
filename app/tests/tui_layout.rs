//! Tarefas 1.4 e 2.x: instantâneo e layout puro, sem terminal e sem tocar o
//! `~/.claude` (fixtures copiadas para temporário).

mod comum;

use app::observador::{INTERVALO_OBSOLESCENCIA, Observador, TETO_LOG_PADRAO, agora};
use app::tui::layout::{Instantaneo, PISO_LOG, Visao, layout};
use app::tui::quadro::{
    Quadro, Regiao, abreviar, largura, largura_por_grafema, strings_no_caminho_caro,
    zerar_contador_caminho_caro,
};
use app::tui::tema::Tema;
use comum::*;
use proptest::prelude::*;
use std::path::{Path, PathBuf};
use std::time::Duration;

const AGENTES_DEEP: [&str; 5] = [
    "a0000000000000001",
    "a0000000000000002",
    "a0000000000000003",
    "a0000000000000004",
    "a0000000000000005",
];

const REGIOES: [Regiao; 5] = [
    Regiao::Titulo,
    Regiao::Legenda,
    Regiao::Grafo,
    Regiao::Log,
    Regiao::Rodape,
];

fn copia(nome: &str) -> (Temporario, PathBuf) {
    let tmp = Temporario::novo();
    let transcript = copiar_sessao(&tmp, nome);
    (tmp, transcript)
}

fn ativar(transcript: &Path, id: &str) {
    reescrever_meta(transcript, id, |m| {
        m.as_object_mut().expect("objeto").remove("finished");
    });
    esfriar_agente(transcript, id);
    mtime_atras(&transcript_agente(transcript, id), 2);
}

fn concluir(transcript: &Path, id: &str) {
    reescrever_meta(transcript, id, |m| m["finished"] = true.into());
    esfriar_agente(transcript, id);
}

fn instantaneo(transcript: &Path) -> Instantaneo {
    let (_, observador) = Observador::iniciar(
        transcript,
        Duration::from_millis(10),
        INTERVALO_OBSOLESCENCIA,
        TETO_LOG_PADRAO,
    )
    .expect("observador");
    Instantaneo::do_observador(&observador, Tema::default(), Visao::default(), agora(), None)
}

fn deep_ativa() -> (Temporario, Instantaneo) {
    let (tmp, transcript) = copia("session_deep");
    for id in AGENTES_DEEP {
        ativar(&transcript, id);
    }
    mtime_atras(&transcript, 2);
    let i = instantaneo(&transcript);
    (tmp, i)
}

fn confere_geometria(q: &Quadro) {
    let ordem: Vec<Regiao> = q.blocos.iter().map(|b| b.regiao).collect();
    assert_eq!(ordem, REGIOES, "ordem vertical das regiões");
    let mut y = 0;
    for b in &q.blocos {
        assert_eq!(b.area.y, y, "{:?} começa onde a anterior termina", b.regiao);
        assert_eq!(b.area.largura, q.largura);
        assert!(b.linhas.len() <= b.area.altura as usize, "{:?}", b.regiao);
        for l in &b.linhas {
            assert!(
                largura_por_grafema(l) <= q.largura as usize,
                "{:?} estoura a borda: {l}",
                b.regiao
            );
        }
        y += b.area.altura;
    }
    assert_eq!(y, q.altura, "soma das alturas = altura da tela");
}

// ---------------------------------------------------------------- 1.4

#[test]
fn instantaneo_monta_a_partir_do_observador_sobre_session_deep() {
    let (_tmp, transcript) = copia("session_deep");
    let i = instantaneo(&transcript);
    assert_eq!(i.arvore.len(), 5);
    assert_eq!(i.contagem.total(), 5);
    assert!(i.cpu.is_none(), "medidor ausente continua ausente");
    assert!(!i.entradas_log.is_empty());
    assert!(i.sessao.id.is_some());
    assert_eq!(i.visao, Visao::default());
}

// ---------------------------------------------------------------- 2.1

#[test]
fn regioes_na_ordem_com_raiz_agentes_e_status_sem_rolagem() {
    let (_tmp, i) = deep_ativa();
    assert_eq!(i.contagem.em_execucao, 5);
    let q = layout(&i, 120, 40);
    confere_geometria(&q);

    let grafo = q.texto(Regiao::Grafo);
    assert!(grafo.starts_with("sessão "), "raiz primeiro: {grafo}");
    assert_eq!(q.bloco(Regiao::Grafo).expect("grafo").linhas.len(), 6, "raiz + 5 ativos");
    assert_eq!(grafo.matches("[em execução]").count(), 5);

    let rodape = q.texto(Regiao::Rodape);
    assert!(rodape.contains("em execução: 5"), "{rodape}");
    assert!(rodape.contains("sessão: ocupada"), "{rodape}");
    assert!(q.texto(Regiao::Titulo).contains("opencow"));
}

// ---------------------------------------------------------------- 2.2

#[test]
fn estado_vazio_sem_diretorio_de_subagentes() {
    let (_tmp, transcript) = copia("session_no_subagents_dir");
    let q = layout(&instantaneo(&transcript), 100, 30);
    confere_geometria(&q);
    assert!(q.texto(Regiao::Grafo).contains("nenhum agente em execução"));
    assert!(q.texto(Regiao::Grafo).starts_with("sessão "));
}

#[test]
fn estado_vazio_com_todos_os_agentes_concluidos() {
    let (_tmp, transcript) = copia("session_basic");
    concluir(&transcript, "a1b2c3d4e5f607182");
    let i = instantaneo(&transcript);
    assert_eq!(i.contagem.em_execucao, 0);
    assert_eq!(i.contagem.concluidos, 1);
    let q = layout(&i, 100, 30);
    confere_geometria(&q);
    assert!(q.texto(Regiao::Grafo).contains("nenhum agente em execução"));
    assert!(q.texto(Regiao::Rodape).contains("concluídos: 1"));
}

// ---------------------------------------------------------------- 2.3

#[test]
fn largura_tabela_e_nada_estoura_a_borda() {
    let casos: [(&str, usize); 6] = [
        ("abc", 3),
        ("ação", 4),
        ("😀", 2),
        ("日本語", 6),
        ("👨‍👩‍👧", 2),
        ("a😀日b", 6),
    ];
    for (texto, esperado) in casos {
        assert_eq!(largura(texto), esperado, "{texto}");
        for max in 0..=8 {
            let curto = abreviar(texto, max);
            assert!(
                largura_por_grafema(&curto) <= max,
                "{texto:?} em {max}: {curto:?}"
            );
        }
    }
    assert_eq!(abreviar("日本語", 5), "日本…");
    assert_eq!(abreviar("abcdef", 4), "abc…");
    assert_eq!(abreviar("abc", 3), "abc");
}

proptest! {
    #[test]
    fn atalho_ascii_igual_ao_caminho_caro(s in "[ -~]{0,80}") {
        prop_assert_eq!(largura(&s), largura_por_grafema(&s));
    }

    #[test]
    fn atalho_ascii_igual_ao_caminho_caro_qualquer_ascii(bytes in proptest::collection::vec(0u8..128, 0..80)) {
        let s = String::from_utf8(bytes).expect("ascii");
        prop_assert_eq!(largura(&s), largura_por_grafema(&s));
    }

    #[test]
    fn abreviar_nunca_estoura(s in "\\PC{0,40}", max in 0usize..30) {
        prop_assert!(largura_por_grafema(&abreviar(&s, max)) <= max);
    }
}

#[test]
fn contador_do_caminho_caro_em_fixture_ascii_e_em_fixture_com_emoji_e_cjk() {
    // ASCII: nada entra no caminho caro, em larguras em que as linhas cabem.
    let (_tmp, i) = deep_ativa();
    zerar_contador_caminho_caro();
    for larg in [120, 100] {
        confere_geometria(&layout(&i, larg, 30));
    }
    assert_eq!(strings_no_caminho_caro(), 0, "fixture ASCII");

    // Emoji e CJK, gerados aqui (fora de tests/fixtures).
    let (_tmp2, transcript) = copia("session_deep");
    for id in AGENTES_DEEP {
        ativar(&transcript, id);
        reescrever_meta(&transcript, id, |m| {
            m["description"] = format!("{}😀", "日本語".repeat(20)).into();
        });
    }
    let i = instantaneo(&transcript);
    zerar_contador_caminho_caro();
    let q = layout(&i, 120, 30);
    confere_geometria(&q);
    assert!(strings_no_caminho_caro() > 0, "fixture com emoji/CJK");
    for larg in [1u16, 5, 20, 41, 80] {
        confere_geometria(&layout(&i, larg, 30));
    }
}

// ---------------------------------------------------------------- 2.4

#[test]
fn altura_disputada_log_no_piso_e_arvore_com_o_resto() {
    let (_tmp, i) = deep_ativa();
    // Árvore pede 6 linhas; fixos = 4 (título, legenda, régua+status).
    for altura in (10..=40u16).rev() {
        let q = layout(&i, 100, altura);
        confere_geometria(&q);
        let grafo = q.bloco(Regiao::Grafo).expect("grafo").area.altura;
        let log = q.bloco(Regiao::Log).expect("log").area.altura;
        let resta = altura - 4;
        if resta >= 6 + PISO_LOG {
            assert_eq!(grafo, 6, "altura {altura}: árvore inteira");
            assert_eq!(log, resta - 6, "altura {altura}: log leva o resto");
        } else {
            assert_eq!(log, PISO_LOG, "altura {altura}: log no piso");
            assert_eq!(grafo, resta - PISO_LOG, "altura {altura}: árvore leva o resto");
        }
        assert!(grafo >= 1, "árvore nunca recolhida (altura {altura})");
    }
}
