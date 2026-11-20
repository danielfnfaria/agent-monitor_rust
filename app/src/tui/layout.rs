//! Layout puro `f(instantaneo, largura, altura) -> Quadro` (D4, D5).
//!
//! Sem `ratatui::Frame`, sem disco, sem relógio, sem terminal: o instante é
//! valor injetado (`Instantaneo::agora`). A tradução do quadro para widgets
//! é de `desenho`.

use super::quadro::{Bloco, Montador, Quadro, Regiao, Retangulo, abreviar};
use super::tema::Tema;
use crate::observador::Observador;
use chrono::{DateTime, Utc};
use nucleo::{AgentState, Arvore, Contagem, EntradaLog, Origem, Pai, Tokens, VisaoAgente};

/// Piso do log na disputa vertical (spec: "Altura disputada").
pub const PISO_LOG: u16 = 4;
const ALTURA_TITULO: u16 = 1;
const ALTURA_LEGENDA: u16 = 1;
/// Régua mais a barra de status.
const ALTURA_RODAPE: u16 = 2;

/// Flags da visão que o usuário controla.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Visao {
    pub rolagem_pausada: bool,
    pub ajuda: bool,
}

/// O que se sabe da sessão principal. Ausente é `None`, nunca um padrão.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessaoPrincipal {
    pub id: Option<String>,
    pub modelo: Option<String>,
    pub esforco: Option<String>,
    pub advisor: Option<String>,
    pub ocupada: bool,
}

/// Instantâneo imutável que o layout consome.
#[derive(Debug, Clone)]
pub struct Instantaneo {
    pub sessao: SessaoPrincipal,
    pub arvore: Arvore,
    pub entradas_log: Vec<EntradaLog>,
    pub contagem: Contagem,
    pub tokens: Tokens,
    pub avisos: Vec<String>,
    pub visao: Visao,
    pub tema: Tema,
    /// Relógio injetado: o layout nunca olha o do sistema.
    pub agora: DateTime<Utc>,
    /// CPU do próprio processo, em % de um núcleo; `None` = indisponível.
    pub cpu: Option<f64>,
}

impl Instantaneo {
    /// Monta o instantâneo a partir do observador. Não toca terminal nem disco
    /// (o observador já leu o que tinha de ler).
    pub fn do_observador(
        observador: &Observador,
        tema: Tema,
        visao: Visao,
        agora: DateTime<Utc>,
        cpu: Option<f64>,
    ) -> Self {
        let estado = observador.estado();
        let arvore = observador.arvore(agora);
        Self {
            sessao: SessaoPrincipal {
                id: estado.sessao().map(|s| s.as_str().to_owned()),
                modelo: estado.modelo().map(str::to_owned),
                esforco: estado.esforco().map(str::to_owned),
                advisor: estado.advisor().map(str::to_owned),
                ocupada: observador.ocupada(agora),
            },
            contagem: arvore.contagem(),
            arvore,
            entradas_log: estado.log().entradas().cloned().collect(),
            tokens: estado.tokens(),
            avisos: observador.falhas().to_vec(),
            visao,
            tema,
            agora,
            cpu,
        }
    }
}

fn texto_estado(estado: AgentState) -> &'static str {
    match estado {
        AgentState::EmExecucao => "em execução",
        AgentState::Concluido => "concluído",
        AgentState::Interrompido => "interrompido",
        AgentState::Desconhecido => "desconhecido",
    }
}

fn ou_desconhecido(valor: &Option<String>) -> &str {
    valor.as_deref().unwrap_or("desconhecido")
}

/// Agentes que entram no grafo, em ordem de árvore, já com a linha de texto.
/// Aqui se posiciona de verdade: a altura do bloco é `linhas.len()` (D6).
fn posicionar_grafo(i: &Instantaneo, largura: usize) -> Vec<String> {
    let s = &i.sessao;
    let mut raiz = Montador::novo();
    raiz.fixo("sessão ")
        .dado(ou_desconhecido(&s.id))
        .fixo(" | modelo ")
        .dado(ou_desconhecido(&s.modelo))
        .fixo(" | esforço ")
        .dado(ou_desconhecido(&s.esforco))
        .fixo(" | advisor ")
        .dado(s.advisor.as_deref().unwrap_or("nenhum"))
        .fixo(if s.ocupada { " | ocupada" } else { " | ociosa" });
    let mut linhas = vec![raiz.ate(largura)];

    let passagem = i.arvore.ancestrais_encerrados_no_caminho();
    let mut visiveis = Vec::new();
    descer(&i.arvore, &Pai::Sessao, &passagem, &mut visiveis);

    if visiveis.is_empty() {
        let mut vazio = Montador::novo();
        vazio.fixo("  (nenhum agente em execução)");
        linhas.push(vazio.ate(largura));
    }
    for a in visiveis {
        // A descrição é abreviada para o que sobra depois do texto fixo (D7).
        let mut no = Montador::novo();
        no.fixo(&"  ".repeat(a.profundidade as usize))
            .fixo("`- ")
            .dado(a.tipo.as_deref().unwrap_or("agente"))
            .fixo(" [")
            .fixo(texto_estado(a.estado))
            .fixo("] (")
            .dado(a.modelo.as_deref().unwrap_or("modelo desconhecido"))
            .fixo(") ");
        let desc = abreviar(
            a.descricao.as_deref().unwrap_or(""),
            largura.saturating_sub(no.largura()),
        );
        no.dado(&desc);
        linhas.push(no.ate(largura));
    }
    linhas
}

fn descer<'a>(
    arvore: &'a Arvore,
    pai: &Pai,
    passagem: &std::collections::BTreeSet<nucleo::AgentId>,
    saida: &mut Vec<&'a VisaoAgente>,
) {
    for filho in arvore.filhos(pai) {
        if filho.estado == AgentState::EmExecucao || passagem.contains(&filho.id) {
            saida.push(filho);
            descer(arvore, &Pai::Agente(filho.id.clone()), passagem, saida);
        }
    }
}

fn linhas_legenda(i: &Instantaneo, largura: usize) -> String {
    let mut modelos: Vec<&str> = i
        .arvore
        .agentes()
        .filter_map(|a| a.modelo.as_deref())
        .chain(i.sessao.modelo.as_deref())
        .collect();
    modelos.sort_unstable();
    modelos.dedup();
    let mut l = Montador::novo();
    l.fixo("legenda: ");
    if modelos.is_empty() {
        l.fixo("nenhum modelo em uso");
    }
    for (n, m) in modelos.iter().enumerate() {
        if n > 0 {
            l.fixo(", ");
        }
        l.dado(m);
    }
    l.ate(largura)
}

fn linhas_log(i: &Instantaneo, largura: usize, altura: usize) -> Vec<String> {
    let inicio = i.entradas_log.len().saturating_sub(altura);
    i.entradas_log[inicio..]
        .iter()
        .map(|e| {
            let origem = match &e.origem {
                Origem::Principal => "principal",
                Origem::Subagente(id) => id.as_str(),
            };
            let mut l = Montador::novo();
            l.fixo(&e.momento.format("%H:%M:%S").to_string())
                .fixo(" ")
                .dado(origem)
                .fixo(" ")
                .dado(&e.texto);
            l.ate(largura)
        })
        .collect()
}

fn linha_status(i: &Instantaneo, largura: usize) -> String {
    let t = i.tokens;
    let mut l = Montador::novo();
    // Só números e texto fixo: nada aqui vem da sessão como texto.
    l.fixo(&format!(
        "em execução: {} | concluídos: {} | sessão: {} | tokens: ent {} sai {} cache {}/{}",
        i.contagem.em_execucao,
        i.contagem.concluidos,
        if i.sessao.ocupada { "ocupada" } else { "ociosa" },
        t.entrada,
        t.saida,
        t.cache_leitura,
        t.cache_criacao,
    ));
    if let Some(cpu) = i.cpu {
        l.fixo(&format!(" | cpu {cpu:.1}%"));
    }
    l.ate(largura)
}

fn bloco(regiao: Regiao, y: u16, largura: u16, altura: u16, mut linhas: Vec<String>) -> Bloco {
    linhas.truncate(altura as usize);
    Bloco {
        regiao,
        area: Retangulo {
            x: 0,
            y,
            largura,
            altura,
        },
        linhas,
    }
}

/// Layout puro: cinco regiões de cima para baixo, a soma das alturas é `altura`.
///
/// Disputa vertical: título, rodapé e legenda primeiro (fixos); depois a árvore
/// recebe o que o seu posicionamento pede, deixando ao log pelo menos
/// [`PISO_LOG`] linhas; o log leva o resto.
pub fn layout(i: &Instantaneo, largura: u16, altura: u16) -> Quadro {
    let larg = largura as usize;
    let mut resta = altura;
    let mut tomar = |quanto: u16| {
        let t = quanto.min(resta);
        resta -= t;
        t
    };
    let h_titulo = tomar(ALTURA_TITULO);
    let h_rodape = tomar(ALTURA_RODAPE);
    let h_legenda = tomar(ALTURA_LEGENDA);

    let grafo = posicionar_grafo(i, larg);
    let necessaria = u16::try_from(grafo.len()).unwrap_or(u16::MAX);
    // A árvore nunca é recolhida por falta de altura: ao menos uma linha.
    let h_grafo = necessaria.min(resta.saturating_sub(PISO_LOG).max(resta.min(1)));
    let h_log = resta - h_grafo;

    let mut t = Montador::novo();
    t.fixo("opencow | sessão ").dado(ou_desconhecido(&i.sessao.id));
    let titulo = t.ate(larg);
    let regua = "─".repeat(larg);

    let y_legenda = h_titulo;
    let y_grafo = y_legenda + h_legenda;
    let y_log = y_grafo + h_grafo;
    let y_rodape = y_log + h_log;
    let blocos = vec![
        bloco(Regiao::Titulo, 0, largura, h_titulo, vec![titulo]),
        bloco(
            Regiao::Legenda,
            y_legenda,
            largura,
            h_legenda,
            vec![linhas_legenda(i, larg)],
        ),
        bloco(Regiao::Grafo, y_grafo, largura, h_grafo, grafo),
        bloco(
            Regiao::Log,
            y_log,
            largura,
            h_log,
            linhas_log(i, larg, h_log as usize),
        ),
        bloco(
            Regiao::Rodape,
            y_rodape,
            largura,
            h_rodape,
            vec![regua, linha_status(i, larg)],
        ),
    ];
    Quadro {
        largura,
        altura,
        blocos,
    }
}
