//! 6.1 a 6.3: nome de diretório, precedências e erros de fronteira.
//! Usa cópias das fixtures em diretório temporário; nunca `~/.claude`.

mod comum;

use app::descoberta::{ErroDescoberta, Origem, Pedido, nome_diretorio_projeto, resolver};
use comum::*;
use std::fs::{self, File, FileTimes};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[test]
fn nome_diretorio_tabela() {
    let casos = [
        ("/Users/dev/proj.demo", "-Users-dev-proj-demo"),
        ("/Users/dev/meu projeto", "-Users-dev-meu-projeto"),
        ("/Users/dev/meu-projeto", "-Users-dev-meu-projeto"),
        ("/Users/dev/ação", "-Users-dev-ação"),
        ("/a//b", "-a--b"),
        ("/tmp/x_y", "-tmp-x-y"),
    ];
    for (entrada, esperado) in casos {
        assert_eq!(nome_diretorio_projeto(entrada), esperado, "{entrada}");
    }
}

fn ajustar_mtime(caminho: &Path, segundos_atras: u64) {
    let t = SystemTime::now() - Duration::from_secs(segundos_atras);
    let f = File::options().write(true).open(caminho).unwrap();
    f.set_times(FileTimes::new().set_modified(t)).unwrap();
}

const ANTIGA: &str = "5e55105e-0000-4000-8000-000000000001";
const MEIO: &str = "5e55105e-0000-4000-8000-000000000002";
const NOVA: &str = "5e55105e-0000-4000-8000-000000000003";

/// Root com duas pastas de projeto: `-Users-dev-proj-demo` (3 sessões) e
/// `-Users-dev-outro` (1 sessão ainda mais recente).
fn montar() -> (Temporario, PathBuf) {
    let tmp = Temporario::novo();
    let root = tmp.caminho().join("claude");
    copiar(&fixture("session_basic"), &root);
    let demo = root.join("projects/-Users-dev-proj-demo");
    fs::copy(
        demo.join(format!("{ANTIGA}.jsonl")),
        demo.join(format!("{MEIO}.jsonl")),
    )
    .unwrap();
    fs::copy(
        demo.join(format!("{ANTIGA}.jsonl")),
        demo.join(format!("{NOVA}.jsonl")),
    )
    .unwrap();
    let outro = root.join("projects/-Users-dev-outro");
    fs::create_dir_all(&outro).unwrap();
    let id_outro = "0e0e0e0e-0000-4000-8000-0000000000aa";
    fs::copy(
        demo.join(format!("{ANTIGA}.jsonl")),
        outro.join(format!("{id_outro}.jsonl")),
    )
    .unwrap();
    ajustar_mtime(&demo.join(format!("{ANTIGA}.jsonl")), 300);
    ajustar_mtime(&demo.join(format!("{MEIO}.jsonl")), 200);
    ajustar_mtime(&demo.join(format!("{NOVA}.jsonl")), 100);
    ajustar_mtime(&outro.join(format!("{id_outro}.jsonl")), 10);
    (tmp, root)
}

fn pedido() -> Pedido {
    Pedido {
        diretorio_corrente: PathBuf::from("/Users/dev/proj.demo"),
        ..Pedido::default()
    }
}

#[test]
fn descoberta_diretorio_corrente_escolhe_a_mais_recente() {
    let (_t, root) = montar();
    let r = resolver(&root, &pedido()).unwrap();
    assert_eq!(r.origem, Origem::DiretorioCorrente);
    assert_eq!(r.sessao.as_str(), NOVA);
    assert!(
        r.caminho
            .ends_with(format!("-Users-dev-proj-demo/{NOVA}.jsonl"))
    );
}

#[test]
fn descoberta_identificador_escolhe_sessao_que_nao_e_a_mais_recente() {
    let (_t, root) = montar();
    let p = Pedido {
        sessao: Some(MEIO.into()),
        ..pedido()
    };
    let r = resolver(&root, &p).unwrap();
    assert_eq!(r.origem, Origem::IdentificadorDeSessao);
    assert_eq!(r.sessao.as_str(), MEIO);
    // Também acha sessão de outro projeto que não é o do diretório corrente.
    let p = Pedido {
        sessao: Some("0e0e0e0e-0000-4000-8000-0000000000aa".into()),
        ..pedido()
    };
    let r = resolver(&root, &p).unwrap();
    assert!(r.caminho.to_string_lossy().contains("-Users-dev-outro"));
}

#[test]
fn descoberta_projeto_explicito_vence_diretorio_corrente() {
    let (_t, root) = montar();
    let p = Pedido {
        projeto: Some(PathBuf::from("/Users/dev/outro")),
        diretorio_corrente: PathBuf::from("/Users/dev/proj.demo"),
        ..Pedido::default()
    };
    let r = resolver(&root, &p).unwrap();
    assert_eq!(r.origem, Origem::DiretorioDeProjeto);
    assert!(r.caminho.to_string_lossy().contains("-Users-dev-outro"));
}

#[test]
fn descoberta_cada_precedencia_vence_a_seguinte() {
    let (_t, root) = montar();
    let demo = root.join("projects/-Users-dev-proj-demo");
    let arquivo = demo.join(format!("{ANTIGA}.jsonl"));
    let tudo = Pedido {
        arquivo: Some(arquivo.clone()),
        sessao: Some(MEIO.into()),
        projeto: Some(PathBuf::from("/Users/dev/outro")),
        diretorio_corrente: PathBuf::from("/Users/dev/proj.demo"),
    };
    let r = resolver(&root, &tudo).unwrap();
    assert_eq!(
        (r.origem, r.caminho.clone()),
        (Origem::ArquivoExplicito, arquivo)
    );

    let r = resolver(
        &root,
        &Pedido {
            arquivo: None,
            ..tudo.clone()
        },
    )
    .unwrap();
    assert_eq!(
        (r.origem, r.sessao.as_str()),
        (Origem::IdentificadorDeSessao, MEIO)
    );

    let r = resolver(
        &root,
        &Pedido {
            arquivo: None,
            sessao: None,
            ..tudo.clone()
        },
    )
    .unwrap();
    assert_eq!(r.origem, Origem::DiretorioDeProjeto);
    assert!(r.caminho.to_string_lossy().contains("-Users-dev-outro"));

    let r = resolver(
        &root,
        &Pedido {
            projeto: None,
            arquivo: None,
            sessao: None,
            ..tudo
        },
    )
    .unwrap();
    assert_eq!(
        (r.origem, r.sessao.as_str()),
        (Origem::DiretorioCorrente, NOVA)
    );
}

#[test]
fn descoberta_ignora_transcripts_de_subagente() {
    let (_t, root) = montar();
    let demo = root.join("projects/-Users-dev-proj-demo");
    // Subagente com mtime novíssimo não pode ser escolhido como sessão.
    let sub = demo.join(format!("{ANTIGA}/subagents/agent-a1b2c3d4e5f607182.jsonl"));
    ajustar_mtime(&sub, 0);
    assert_eq!(resolver(&root, &pedido()).unwrap().sessao.as_str(), NOVA);
}

#[test]
fn erro_nenhuma_sessao_diz_onde_procurou() {
    let tmp = Temporario::novo();
    let root = tmp.caminho().join("claude");
    fs::create_dir_all(root.join("projects")).unwrap();
    let erro = resolver(&root, &pedido()).unwrap_err();
    let procurou = root.join("projects/-Users-dev-proj-demo");
    assert_eq!(
        erro,
        ErroDescoberta::NenhumaSessao {
            procurou: procurou.clone()
        }
    );
    let texto = erro.to_string();
    assert!(texto.contains("não há sessão para observar"), "{texto}");
    assert!(texto.contains(&procurou.display().to_string()), "{texto}");
}

#[test]
fn erro_alvo_explicito_inexistente_sem_cair_para_outra_sessao() {
    let (_t, root) = montar();
    let base = pedido(); // o diretório corrente TEM sessões: não pode ser usado de reserva

    let e = resolver(
        &root,
        &Pedido {
            arquivo: Some("/nao/existe.jsonl".into()),
            ..base.clone()
        },
    )
    .unwrap_err();
    assert!(
        matches!(
            e,
            ErroDescoberta::AlvoInexistente {
                tipo: "arquivo",
                ..
            }
        ),
        "{e:?}"
    );
    assert!(e.to_string().contains("alvo inválido"), "{e}");
    assert!(e.to_string().contains("/nao/existe.jsonl"), "{e}");

    let e = resolver(
        &root,
        &Pedido {
            sessao: Some("fantasma".into()),
            ..base.clone()
        },
    )
    .unwrap_err();
    assert!(
        matches!(
            e,
            ErroDescoberta::AlvoInexistente {
                tipo: "sessão", ..
            }
        ),
        "{e:?}"
    );
    assert!(e.to_string().contains("fantasma"), "{e}");

    let e = resolver(
        &root,
        &Pedido {
            projeto: Some("/x/y".into()),
            ..base.clone()
        },
    )
    .unwrap_err();
    assert!(matches!(
        e,
        ErroDescoberta::AlvoInexistente {
            tipo: "diretório de projeto",
            ..
        }
    ));

    // Identificador com separador não escapa de `projects/`.
    let e = resolver(
        &root,
        &Pedido {
            sessao: Some("../x".into()),
            ..base
        },
    )
    .unwrap_err();
    assert!(matches!(e, ErroDescoberta::AlvoInexistente { .. }));
}
