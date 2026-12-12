//! Texto de elemento XML já na forma canônica (C14N).
//!
//! A assinatura é calculada sobre o XML que a crate monta, com a C14N só simulada
//! ([`crate::interno::cleaner`]); a SEFAZ aplica a C14N de verdade. Na C14N, em texto, só `&`,
//! `<` e `>` viram entidade e a quebra de linha é LF. O `BytesText::new` do `quick-xml` escapa
//! também `'` e `"` (`&apos;`/`&quot;`): o digest deixa de bater e a nota volta 297
//! ("Assinatura difere do calculado") — achado em homologação SP com um destinatário de
//! apóstrofo no endereço (11-12-2026). A NFS-e já escrevia assim (E0714).

use quick_xml::escape::partial_escape;
use quick_xml::events::BytesText;

/// Texto do elemento na forma canônica: `&`, `<`, `>` escapados; `'` e `"` crus; CR → LF.
pub fn texto_c14n(valor: &str) -> BytesText<'static> {
    let valor = valor.replace("\r\n", "\n").replace('\r', "\n");
    BytesText::from_escaped(partial_escape(valor.as_str()).into_owned())
}

#[cfg(test)]
mod tests {
    use super::texto_c14n;

    #[test]
    fn so_e_comercial_menor_e_maior_viram_entidade() {
        let t = texto_c14n("D'AVILA \"X\" & <Y>\r\nfim\r");
        assert_eq!(&*t, "D'AVILA \"X\" &amp; &lt;Y&gt;\nfim\n".as_bytes());
    }
}
