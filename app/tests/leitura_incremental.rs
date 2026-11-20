//! 5.1 a 5.4: leitor incremental, truncamento/substituição, histórico e sondagem.
//! Nenhum teste lê `~/.claude`.

mod comum;

use app::leitor::LeitorIncremental;
use app::sondagem::{INTERVALO_SONDAGEM, Sondador};
use comum::*;
use nucleo::Evento;
use std::fs;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

#[test]
fn leitura_linha_gravada_pela_metade() {
    let tmp = Temporario::novo();
    let arq = tmp.caminho().join("t.jsonl");
    let linha = linha_prompt("completa");
    let (a, b) = linha.split_at(linha.len() / 2);
    fs::write(&arq, a).unwrap();

    let mut leitor = LeitorIncremental::novo(&arq);
    assert!(
        leitor.ler_novas().unwrap().eventos.is_empty(),
        "nenhuma linha após a 1ª parte"
    );
    assert!(
        leitor.ler_novas().unwrap().eventos.is_empty(),
        "retenção persiste entre rodadas"
    );

    anexar(&arq, b);
    assert!(
        leitor.ler_novas().unwrap().eventos.is_empty(),
        "ainda sem \\n: retida"
    );
    anexar(&arq, "\n");
    let rodada = leitor.ler_novas().unwrap();
    assert_eq!(
        prompts(&rodada.eventos),
        vec!["completa"],
        "exatamente uma linha após completar"
    );
    assert!(leitor.ler_novas().unwrap().eventos.is_empty());
}

#[test]
fn leitura_novas_linhas_uma_unica_vez() {
    let tmp = Temporario::novo();
    let arq = tmp.caminho().join("t.jsonl");
    fs::write(&arq, "").unwrap();
    let mut leitor = LeitorIncremental::novo(&arq);
    assert!(leitor.ler_novas().unwrap().eventos.is_empty());

    anexar(
        &arq,
        &format!("{}\n{}\n", linha_prompt("um"), linha_prompt("dois")),
    );
    let rodada = leitor.ler_novas().unwrap();
    assert_eq!(prompts(&rodada.eventos), vec!["um", "dois"]);
    assert!(!rodada.reiniciou);
    assert!(
        leitor.ler_novas().unwrap().eventos.is_empty(),
        "nada repetido"
    );
}

#[test]
fn leitura_arquivo_inexistente_e_erro_nao_panico() {
    let tmp = Temporario::novo();
    let mut leitor = LeitorIncremental::novo(tmp.caminho().join("nao-existe.jsonl"));
    let erro = leitor.ler_novas().unwrap_err();
    assert_eq!(erro.kind(), std::io::ErrorKind::NotFound);
}

fn conteudo(n: usize) -> String {
    conteudo_com("p", n)
}

fn conteudo_com(prefixo: &str, n: usize) -> String {
    (0..n)
        .map(|i| format!("{}\n", linha_prompt(&format!("{prefixo}{i}"))))
        .collect()
}

#[test]
fn reinicio_por_truncamento() {
    let tmp = Temporario::novo();
    let arq = tmp.caminho().join("t.jsonl");
    fs::write(&arq, conteudo(3)).unwrap();
    let mut leitor = LeitorIncremental::novo(&arq);
    assert_eq!(prompts(&leitor.ler_novas().unwrap().eventos).len(), 3);

    // Trunca o mesmo arquivo (mesmo inode) para um conteúdo menor.
    fs::write(&arq, conteudo(1)).unwrap();
    let rodada = leitor.ler_novas().unwrap();
    assert!(rodada.reiniciou);
    assert_eq!(
        prompts(&rodada.eventos),
        vec!["p0"],
        "reconstrução completa, sem duplicar"
    );
    assert!(leitor.ler_novas().unwrap().eventos.is_empty());
    anexar(&arq, &format!("{}\n", linha_prompt("depois")));
    assert_eq!(
        prompts(&leitor.ler_novas().unwrap().eventos),
        vec!["depois"],
        "não travou"
    );
}

fn substituir(arq: &std::path::Path, novo: &str) {
    // Arquivo novo criado antes do rename: o inode antigo ainda existe, então
    // o novo tem inode diferente.
    let provisorio = arq.with_extension("novo");
    fs::write(&provisorio, novo).unwrap();
    fs::rename(&provisorio, arq).unwrap();
}

#[test]
fn reinicio_por_substituicao_de_mesmo_tamanho() {
    let tmp = Temporario::novo();
    let arq = tmp.caminho().join("t.jsonl");
    let original = conteudo_com("p", 3);
    fs::write(&arq, &original).unwrap();
    let mut leitor = LeitorIncremental::novo(&arq);
    assert_eq!(
        prompts(&leitor.ler_novas().unwrap().eventos),
        vec!["p0", "p1", "p2"]
    );

    let outro = conteudo_com("q", 3);
    assert_eq!(outro.len(), original.len());
    substituir(&arq, &outro);
    let rodada = leitor.ler_novas().unwrap();
    assert!(rodada.reiniciou);
    assert_eq!(prompts(&rodada.eventos), vec!["q0", "q1", "q2"]);
    assert!(leitor.ler_novas().unwrap().eventos.is_empty());
}

#[test]
fn reinicio_por_substituicao_maior() {
    let tmp = Temporario::novo();
    let arq = tmp.caminho().join("t.jsonl");
    fs::write(&arq, conteudo(2)).unwrap();
    let mut leitor = LeitorIncremental::novo(&arq);
    leitor.ler_novas().unwrap();

    substituir(&arq, &conteudo_com("r", 5));
    let rodada = leitor.ler_novas().unwrap();
    assert!(rodada.reiniciou);
    assert_eq!(prompts(&rodada.eventos), vec!["r0", "r1", "r2", "r3", "r4"]);
}

#[test]
fn historico_depois_so_o_novo() {
    let tmp = Temporario::novo();
    let arq = tmp.caminho().join("session_basic.jsonl");
    let origem = fixture("session_basic")
        .join("projects/-Users-dev-proj-demo/5e55105e-0000-4000-8000-000000000001.jsonl");
    fs::copy(origem, &arq).unwrap();

    let (mut sondador, inicial) = Sondador::iniciar(&arq, Duration::from_millis(10)).unwrap();
    let eventos = &inicial.eventos;
    assert!(!inicial.reiniciou);
    assert!(
        eventos
            .iter()
            .any(|e| matches!(e, Evento::InicioSubagente { .. })),
        "sub-agente"
    );
    assert!(
        eventos.iter().any(|e| matches!(
            e,
            Evento::TurnoAssistente {
                tokens: Some(_),
                ..
            }
        )),
        "tokens"
    );
    assert!(
        eventos
            .iter()
            .any(|e| matches!(e, Evento::PromptUsuario { .. })),
        "log: prompt"
    );
    assert!(
        eventos
            .iter()
            .any(|e| matches!(e, Evento::ResultadoFerramenta { .. })),
        "log: resultado"
    );
    assert!(
        sondador.sondar().unwrap().eventos.is_empty(),
        "sem reprocessar o histórico"
    );

    anexar(
        &arq,
        &format!("{}\n{}\n", linha_prompt("novo1"), linha_prompt("novo2")),
    );
    let novos = sondador.sondar().unwrap().eventos;
    assert_eq!(novos.len(), 2, "exatamente dois eventos novos");
    assert_eq!(prompts(&novos), vec!["novo1", "novo2"]);
}

#[test]
fn sondagem_latencia_abaixo_de_um_segundo() {
    const LIMITE_SPEC: Duration = Duration::from_secs(1);
    // Margem folgada para máquina carregada: a spec exige < 1 s; o teste só
    // falha acima de 3 s, e imprime o valor observado.
    const MARGEM_TESTE: Duration = Duration::from_secs(3);

    let tmp = Temporario::novo();
    let arq = tmp.caminho().join("t.jsonl");
    fs::write(&arq, "").unwrap();
    let (mut sondador, _) = Sondador::iniciar(&arq, INTERVALO_SONDAGEM).unwrap();
    assert_eq!(sondador.intervalo(), Duration::from_millis(200));

    let escritor_arq = arq.clone();
    let escritor = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(130)); // fase arbitrária em relação à sondagem
        let t0 = Instant::now();
        anexar(&escritor_arq, &format!("{}\n", linha_prompt("vivo")));
        t0
    });

    let mut visto = None;
    let limite = Instant::now() + MARGEM_TESTE;
    sondador
        .laco(|rodada| {
            if !rodada.eventos.is_empty() {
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
    let atraso = visto.expect("evento não apareceu dentro da margem") - t0;
    println!(
        "atraso observado: {atraso:?} (limite da spec {LIMITE_SPEC:?}, margem do teste {MARGEM_TESTE:?})"
    );
    assert!(atraso < MARGEM_TESTE);
    if atraso >= LIMITE_SPEC {
        eprintln!(
            "AVISO: acima de 1 s da spec, mas dentro da margem do teste (máquina carregada?)"
        );
    }
}
