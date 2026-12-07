//! Medição de texto em Helvetica/Helvetica-Bold (fontes padrão do PDF, sem TTF embutido).
//!
//! O `printpdf` escreve as fontes padrão em WinAnsiEncoding e descarta em silêncio o caractere
//! que não existe nessa tabela. Por isso todo texto passa por [`winansi`] antes de ser medido e
//! desenhado: o que se mede é exatamente o que sai no PDF.

use super::larguras::LARGURAS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fonte {
    Regular,
    Negrito,
}

/// Ascendente da Helvetica (AFM), em 1/1000 do corpo.
const ASCENDENTE: f32 = 718.0;

/// Troca o que não cabe no WinAnsi: espaços e quebras viram espaço simples, aspas e traços
/// tipográficos sem equivalente viram o caractere ASCII, e o resto vira `?`.
pub(super) fn winansi(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    let mut espaco = false;
    for c in texto.chars() {
        let c = match c {
            c if c.is_whitespace() => ' ',
            '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2212}' => '-',
            '\u{2032}' => '\'',
            '\u{2033}' => '"',
            c if largura_unidades(c, Fonte::Regular).is_some() => c,
            _ => '?',
        };
        // Sequência de espaços conta como um: a quebra de linha só olha para o espaço.
        if c == ' ' {
            if espaco {
                continue;
            }
            espaco = true;
        } else {
            espaco = false;
        }
        saida.push(c);
    }
    saida
}

fn largura_unidades(c: char, fonte: Fonte) -> Option<u16> {
    LARGURAS
        .binary_search_by_key(&c, |(ch, _, _)| *ch)
        .ok()
        .map(|i| match fonte {
            Fonte::Regular => LARGURAS[i].1,
            Fonte::Negrito => LARGURAS[i].2,
        })
}

/// Largura em pontos do texto já normalizado. Caractere fora da tabela mede como `?`.
pub(super) fn largura(texto: &str, fonte: Fonte, corpo: f32) -> f32 {
    let unidades: u32 = texto
        .chars()
        .map(|c| largura_unidades(c, fonte).unwrap_or(556) as u32)
        .sum();
    unidades as f32 / 1000.0 * corpo
}

pub(super) fn ascendente(corpo: f32) -> f32 {
    ASCENDENTE / 1000.0 * corpo
}

pub(super) const RETICENCIAS: &str = "...";

/// Corta o texto no maior prefixo que, com reticências, cabe na largura. Texto que já cabe
/// volta inteiro; se só as reticências couberem, volta vazio.
pub(super) fn truncar(texto: &str, fonte: Fonte, corpo: f32, maximo: f32) -> String {
    if texto.is_empty() || largura(texto, fonte, corpo) <= maximo {
        return texto.to_string();
    }
    let chars: Vec<char> = texto.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len().saturating_sub(1));
    let mut melhor = String::new();
    while lo <= hi {
        let meio = (lo + hi) / 2;
        let prefixo: String = chars[..meio].iter().collect();
        let candidato = format!("{}{RETICENCIAS}", prefixo.trim_end_matches(' '));
        if largura(&candidato, fonte, corpo) <= maximo {
            melhor = candidato;
            lo = meio + 1;
        } else if meio == 0 {
            break;
        } else {
            hi = meio - 1;
        }
    }
    if melhor == RETICENCIAS {
        String::new()
    } else {
        melhor
    }
}

/// Próxima linha que cabe na largura, quebrando no último espaço. Devolve a linha e quantos
/// bytes do texto ela consumiu. Palavra maior que a linha é partida no limite.
fn proxima_linha(texto: &str, fonte: Fonte, corpo: f32, maximo: f32) -> (String, usize) {
    let mut acumulado = 0.0;
    let mut cabe = 0usize;
    for (i, c) in texto.char_indices() {
        let w = largura_unidades(c, fonte).unwrap_or(556) as f32 / 1000.0 * corpo;
        if i > 0 && acumulado + w > maximo {
            break;
        }
        acumulado += w;
        cabe = i + c.len_utf8();
    }
    if cabe >= texto.len() {
        return (texto.trim().to_string(), texto.len());
    }
    match texto[..cabe].rfind(' ') {
        Some(espaco) if espaco > 0 => (texto[..espaco].trim().to_string(), espaco),
        _ => (texto[..cabe].trim().to_string(), cabe),
    }
}

/// Quebra o texto em linhas de até `maximo` pontos.
pub(super) fn linhas(texto: &str, fonte: Fonte, corpo: f32, maximo: f32) -> Vec<String> {
    let mut saida = Vec::new();
    let mut resto = texto.trim();
    while !resto.is_empty() {
        let (linha, consumido) = proxima_linha(resto, fonte, corpo, maximo);
        if consumido == 0 {
            break;
        }
        if !linha.is_empty() {
            saida.push(linha);
        }
        resto = resto[consumido..].trim_start();
    }
    saida
}

/// Quebra em no máximo `max_linhas`; se sobrar texto, a última linha termina em reticências.
pub(super) fn linhas_limitadas(
    texto: &str,
    fonte: Fonte,
    corpo: f32,
    maximo: f32,
    max_linhas: usize,
) -> Vec<String> {
    let mut todas = linhas(texto, fonte, corpo, maximo);
    if todas.len() > max_linhas {
        todas.truncate(max_linhas);
        if let Some(ultima) = todas.last_mut() {
            let com = format!("{}{RETICENCIAS}", ultima.trim_end());
            *ultima = truncar(&com, fonte, corpo, maximo);
            if !ultima.ends_with(RETICENCIAS) {
                // A linha cheia não comportava as reticências: corta até caberem.
                let mut chars: Vec<char> = ultima.chars().collect();
                while !chars.is_empty() {
                    chars.pop();
                    let c: String = chars.iter().collect();
                    let c = format!("{}{RETICENCIAS}", c.trim_end());
                    if largura(&c, fonte, corpo) <= maximo {
                        *ultima = c;
                        break;
                    }
                }
            }
        }
    }
    todas
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn larguras_da_helvetica_conferem_com_o_afm() {
        // Valores do AFM: "a" 556 nas duas; "i" 222 x 278; "ç" 500 x 556; "W" 944.
        assert_eq!(largura("a", Fonte::Regular, 1000.0), 556.0);
        assert_eq!(largura("i", Fonte::Regular, 1000.0), 222.0);
        assert_eq!(largura("i", Fonte::Negrito, 1000.0), 278.0);
        assert_eq!(largura("ç", Fonte::Regular, 1000.0), 500.0);
        assert_eq!(largura("ç", Fonte::Negrito, 1000.0), 556.0);
        assert!((largura("W", Fonte::Regular, 10.0) - 9.44).abs() < 1e-4);
    }

    #[test]
    fn winansi_mantem_acentos_e_troca_o_que_o_pdf_descartaria() {
        assert_eq!(winansi("Manutenção — “ok” …"), "Manutenção — “ok” …");
        assert_eq!(winansi("a\r\n\tb   c"), "a b c");
        assert_eq!(winansi("emoji 🚗 e ✓"), "emoji ? e ?");
        assert_eq!(winansi("fi\u{2011}nal"), "fi-nal");
    }

    #[test]
    fn truncar_poe_reticencias_so_quando_falta_espaco() {
        assert_eq!(truncar("curto", Fonte::Regular, 7.0, 100.0), "curto");
        let cortado = truncar(&"x".repeat(200), Fonte::Regular, 7.0, 50.0);
        assert!(cortado.ends_with("..."));
        assert!(largura(&cortado, Fonte::Regular, 7.0) <= 50.0);
        assert_eq!(truncar("abcdef", Fonte::Regular, 7.0, 6.0), "");
    }

    #[test]
    fn quebra_no_espaco_e_limita_com_reticencias() {
        let texto = "uma duas tres quatro cinco seis sete oito nove dez";
        let todas = linhas(texto, Fonte::Regular, 10.0, 60.0);
        assert!(todas.len() > 2);
        assert!(todas
            .iter()
            .all(|l| largura(l, Fonte::Regular, 10.0) <= 60.0));
        assert_eq!(todas.join(" "), texto);

        let duas = linhas_limitadas(texto, Fonte::Regular, 10.0, 60.0, 2);
        assert_eq!(duas.len(), 2);
        assert!(duas[1].ends_with("..."));
        assert!(largura(&duas[1], Fonte::Regular, 10.0) <= 60.0);

        // Palavra maior que a linha é partida, sem laço infinito.
        let longa = linhas(&"x".repeat(100), Fonte::Regular, 10.0, 30.0);
        assert!(longa.len() > 1 && longa.iter().all(|l| !l.is_empty()));
    }
}
