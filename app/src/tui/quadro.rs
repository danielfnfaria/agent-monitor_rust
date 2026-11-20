//! O `Quadro` produzido pelo layout e a medida de largura em células (D4, D5).
//!
//! O quadro é dado puro: regiões com retângulo e linhas de texto já
//! posicionadas, sem `ratatui::Frame`. É o que os testes inspecionam.

use std::cell::Cell;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retangulo {
    pub x: u16,
    pub y: u16,
    pub largura: u16,
    pub altura: u16,
}

/// As cinco regiões, na ordem vertical da spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Regiao {
    Titulo,
    Legenda,
    Grafo,
    Log,
    Rodape,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bloco {
    pub regiao: Regiao,
    pub area: Retangulo,
    /// No máximo `area.altura` linhas, cada uma com no máximo `area.largura` células.
    pub linhas: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quadro {
    pub largura: u16,
    pub altura: u16,
    /// De cima para baixo: título, legenda, grafo, log, rodapé.
    pub blocos: Vec<Bloco>,
}

impl Quadro {
    pub fn bloco(&self, regiao: Regiao) -> Option<&Bloco> {
        self.blocos.iter().find(|b| b.regiao == regiao)
    }

    /// Texto de uma região, linhas separadas por `\n` (vazio se a região não existe).
    pub fn texto(&self, regiao: Regiao) -> String {
        self.bloco(regiao)
            .map(|b| b.linhas.join("\n"))
            .unwrap_or_default()
    }

    pub fn texto_total(&self) -> String {
        self.blocos
            .iter()
            .flat_map(|b| b.linhas.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

// ------------------------------------------------------------ largura (D5)

thread_local! {
    // Por thread: cada teste roda na sua e afirma sobre o próprio contador.
    static CAMINHO_CARO: Cell<u64> = const { Cell::new(0) };
}

/// Quantas strings entraram no caminho caro (por grafema) nesta thread.
pub fn strings_no_caminho_caro() -> u64 {
    CAMINHO_CARO.with(Cell::get)
}

pub fn zerar_contador_caminho_caro() {
    CAMINHO_CARO.with(|c| c.set(0));
}

/// Largura de um grafema em células (0, 1 ou 2).
///
/// Grafema ASCII (inclusive `\r\n`, que é um grafema só) mede um por byte,
/// igual ao atalho de [`largura`]; o resto vai à tabela do `unicode-width`.
fn largura_grafema(g: &str) -> usize {
    if g.is_ascii() { g.len() } else { g.width().min(2) }
}

/// Caminho caro: soma por grafema. Referência da propriedade do atalho.
pub fn largura_por_grafema(texto: &str) -> usize {
    texto.graphemes(true).map(largura_grafema).sum()
}

/// Largura em células. `is_ascii()` uma vez por string: ASCII é `len()`;
/// só o restante paga o caminho por grafema.
pub fn largura(texto: &str) -> usize {
    if texto.is_ascii() {
        texto.len()
    } else {
        CAMINHO_CARO.with(|c| c.set(c.get() + 1));
        largura_por_grafema(texto)
    }
}

/// Corta `texto` para caber em `max` células, terminando em `…` se cortou.
/// Usa a mesma medida que [`largura`].
///
/// Pré-filtro: uma célula nunca ocupa menos de um byte (os caracteres de
/// largura 2 têm 3 ou 4 bytes), então `len() <= max` já garante que cabe e
/// dispensa medir. Vale para o texto fixo da interface, que tem acento.
pub fn abreviar(texto: &str, max: usize) -> String {
    if texto.len() <= max {
        return texto.to_owned();
    }
    if max == 0 {
        return String::new();
    }
    if texto.is_ascii() {
        let mut saida = String::with_capacity(max);
        saida.push_str(&texto[..max - 1]);
        saida.push('…');
        return saida;
    }
    CAMINHO_CARO.with(|c| c.set(c.get() + 1));
    if largura_por_grafema(texto) <= max {
        return texto.to_owned();
    }
    let mut saida = String::new();
    let mut usado = 0;
    for g in texto.graphemes(true) {
        let l = largura_grafema(g);
        if usado + l > max - 1 {
            break;
        }
        usado += l;
        saida.push_str(g);
    }
    saida.push('…');
    saida
}

/// Largura de texto fixo da interface (constantes em português, com acento):
/// medida por grafema **sem** entrar no contador, que acompanha só dado
/// vindo da sessão observada.
pub fn largura_fixa(texto: &str) -> usize {
    if texto.is_ascii() {
        texto.len()
    } else {
        largura_por_grafema(texto)
    }
}

/// Corta `texto` para `max` células, grafema a grafema, **sem** contar.
fn cortar_sem_contar(texto: &str, max: usize) -> String {
    let mut saida = String::new();
    let mut usado = 0;
    for g in texto.graphemes(true) {
        let l = largura_grafema(g);
        if usado + l > max {
            break;
        }
        usado += l;
        saida.push_str(g);
    }
    saida
}

/// Monta uma linha somando a largura de cada pedaço, separando o texto fixo
/// da interface do dado da sessão. Uma linha que cabe nunca é remedida; uma
/// que não cabe é cortada pedaço a pedaço, e só o dado não-ASCII paga o
/// caminho caro (o texto fixo, mesmo com acento, não conta).
#[derive(Debug, Default)]
pub struct Montador {
    pedacos: Vec<(String, usize, bool)>,
    largura: usize,
}

impl Montador {
    pub fn novo() -> Self {
        Self::default()
    }

    pub fn fixo(&mut self, texto: &str) -> &mut Self {
        let l = largura_fixa(texto);
        self.largura += l;
        self.pedacos.push((texto.to_owned(), l, true));
        self
    }

    pub fn dado(&mut self, texto: &str) -> &mut Self {
        let l = largura(texto);
        self.largura += l;
        self.pedacos.push((texto.to_owned(), l, false));
        self
    }

    pub fn largura(&self) -> usize {
        self.largura
    }

    /// A linha, cortada para `max` células (terminando em `…`) só se passou.
    pub fn ate(self, max: usize) -> String {
        if self.largura <= max {
            return self.pedacos.into_iter().map(|(t, _, _)| t).collect();
        }
        if max == 0 {
            return String::new();
        }
        let mut resta = max - 1;
        let mut saida = String::new();
        for (texto, l, fixo) in self.pedacos {
            if l <= resta {
                resta -= l;
                saida.push_str(&texto);
                continue;
            }
            // Este pedaço não cabe inteiro: corta aqui e para.
            if fixo || texto.is_ascii() {
                saida.push_str(&cortar_sem_contar(&texto, resta));
            } else {
                let c = abreviar(&texto, resta + 1);
                saida.push_str(c.strip_suffix('…').unwrap_or(&c));
            }
            break;
        }
        saida.push('…');
        saida
    }
}
