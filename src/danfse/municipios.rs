//! Nome e UF do município pelo código IBGE, para os endereços que o XML traz só com `cMun`.
//!
//! `municipios.txt` é a tabela do gerador de DANFSe da Receita Federal (MIT), uma linha
//! `codigo;Nome` ordenada pelo código; a UF sai dos dois primeiros dígitos.

use std::sync::OnceLock;

const TABELA: &str = include_str!("municipios.txt");

const UFS: &[(u32, &str)] = &[
    (11, "RO"),
    (12, "AC"),
    (13, "AM"),
    (14, "RR"),
    (15, "PA"),
    (16, "AP"),
    (17, "TO"),
    (21, "MA"),
    (22, "PI"),
    (23, "CE"),
    (24, "RN"),
    (25, "PB"),
    (26, "PE"),
    (27, "AL"),
    (28, "SE"),
    (29, "BA"),
    (31, "MG"),
    (32, "ES"),
    (33, "RJ"),
    (35, "SP"),
    (41, "PR"),
    (42, "SC"),
    (43, "RS"),
    (50, "MS"),
    (51, "MT"),
    (52, "GO"),
    (53, "DF"),
];

fn indice() -> &'static [(u32, &'static str)] {
    static INDICE: OnceLock<Vec<(u32, &'static str)>> = OnceLock::new();
    INDICE.get_or_init(|| {
        TABELA
            .lines()
            .filter_map(|l| {
                let (codigo, nome) = l.split_once(';')?;
                Some((codigo.parse().ok()?, nome))
            })
            .collect()
    })
}

/// `(nome, UF)` do município, ou `None` para código desconhecido. O exterior (`9999999`) vem
/// sem UF.
pub(super) fn municipio(codigo: &str) -> Option<(&'static str, &'static str)> {
    let codigo: u32 = codigo.trim().parse().ok()?;
    let tabela = indice();
    let i = tabela.binary_search_by_key(&codigo, |(c, _)| *c).ok()?;
    let uf = UFS
        .iter()
        .find(|(prefixo, _)| *prefixo == codigo / 100_000)
        .map_or("", |(_, uf)| *uf);
    Some((tabela[i].1, uf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_codigo_ibge_com_uf() {
        assert_eq!(municipio("3529906"), Some(("Miracatu", "SP")));
        assert_eq!(municipio("5300108"), Some(("Brasília", "DF")));
        assert_eq!(municipio(" 3550308 "), Some(("São Paulo", "SP")));
        assert_eq!(municipio("1100023"), Some(("Ariquemes", "RO")));
        assert_eq!(municipio("9999999"), Some(("EXTERIOR", "")));
        assert_eq!(municipio("3599999"), None);
        assert_eq!(municipio(""), None);
        assert_eq!(municipio("abc"), None);
    }

    #[test]
    fn tabela_ordenada_e_completa() {
        let t = indice();
        assert!(t.len() > 5500, "{}", t.len());
        assert!(t.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(t
            .iter()
            .all(|(c, _)| *c == 9_999_999 || UFS.iter().any(|(p, _)| *p == c / 100_000)));
    }
}
