//! Resumo de uma linha para prompts e resultados de ferramenta (achado 9).
//! O corpo integral nunca sai daqui: a tela pode acabar numa gravação.

/// Máximo de caracteres do texto original que o resumo preserva.
pub const LIMITE_CARACTERES: usize = 80;

/// Reduz `texto` a uma única linha de no máximo [`LIMITE_CARACTERES`] caracteres
/// do original, indicando quantos caracteres foram omitidos.
pub fn resumir(texto: &str) -> String {
    let normalizado = texto
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|parte| !parte.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let total = normalizado.chars().count();
    if total <= LIMITE_CARACTERES {
        return normalizado;
    }
    let mantido: String = normalizado.chars().take(LIMITE_CARACTERES).collect();
    let omitidos = total - LIMITE_CARACTERES;
    format!("{}… [{omitidos} caracteres omitidos]", mantido.trim_end())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn prompt_de_cinco_mil_caracteres_vira_uma_linha_limitada() {
        let corpo = format!("{}\n{}", "a".repeat(2_500), "b ".repeat(1_250));
        let resumo = resumir(&corpo);
        assert!(!resumo.contains('\n'));
        assert!(resumo.chars().count() <= LIMITE_CARACTERES + 40);
        assert!(resumo.contains("omitidos"));
        let normalizado = corpo.split_whitespace().collect::<Vec<_>>().join(" ");
        let esperado = normalizado.chars().count() - LIMITE_CARACTERES;
        assert!(resumo.contains(&format!("{esperado} caracteres omitidos")));
        assert!(!resumo.contains(&corpo));
    }

    #[test]
    fn texto_curto_passa_inteiro_numa_linha() {
        assert_eq!(resumir("olá\n\tmundo  \r\n"), "olá mundo");
        assert!(!resumir("olá").contains("omitidos"));
    }

    #[test]
    fn texto_vazio_vira_vazio() {
        assert_eq!(resumir(""), "");
    }
}
