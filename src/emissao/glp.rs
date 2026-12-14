//! Revenda de gás de cozinha (GLP) na NF-e e na NFC-e.
//!
//! O ICMS do GLP é monofásico desde 2023 (LC 192/2022): a revenda não destaca nada e só informa o
//! que foi retido lá atrás. A SEFAZ cobra quatro coisas do item, todas confirmadas em homologação:
//!
//! | Regra | O que a SEFAZ exige |
//! |---|---|
//! | 960 | ICMS monofásico **CST 61**, também no Simples (CSOSN 500 é recusado) |
//! | 854 | unidade tributável **KG** (botijão P13 = `qTrib` 13) |
//! | 855 | `comb` com `pGLP + pGNn + pGNi = 100` (GLP de petróleo: 100 / 0 / 0) |
//! | —   | CFOP de combustível (5656 / 6656) e código ANP 210203001 |
//!
//! [`aplicar`] reescreve o item montado como mercadoria comum (unidade, ICMS e CFOP do cadastro)
//! para essa forma. Item com grupo IBS/CBS sai também com CST 620 / cClassTrib 620006 (monofásica
//! cobrada anteriormente) e os valores retidos proporcionais aos kg (`gIBSCBSMono/gMonoRet`). A unidade comercial, a quantidade e o preço vendidos ficam como estão: o
//! cliente compra 1 botijão; só a parte tributável da nota passa a quilos.

use rust_decimal::prelude::FromPrimitive;
use rust_decimal::Decimal;

use crate::arredondamento::{arred, arred_decimal};
use crate::error::{DfeError, Result};
use crate::tipos::{Comb, Det, Icms, IcmsParametros, MonofasiaIbsCbs};

/// NCM do gás liquefeito de petróleo (2711.19.10).
pub const NCM_GLP: &str = "27111910";
/// Código do GLP na tabela de produtos da ANP.
pub const ANP_GLP: &str = "210203001";

/// O NCM é o do GLP? Aceita com ou sem pontuação.
pub fn ncm_glp(ncm: &str) -> bool {
    ncm.chars().filter(char::is_ascii_digit).collect::<String>() == NCM_GLP
}

/// CFOP de venda de combustível a consumidor final no lugar do CFOP de mercadoria comum.
/// Venda (x101–x104, x401–x405) vira x656, mantendo o 5 (interna) ou o 6 (interestadual).
/// Os CFOPs próprios de combustível e qualquer outro (devolução, remessa) ficam como vieram.
pub fn cfop_glp(cfop: u16) -> u16 {
    let (grupo, resto) = (cfop / 1000, cfop % 1000);
    let venda = matches!(resto, 101..=104 | 401..=405);
    if venda && (grupo == 5 || grupo == 6) {
        grupo * 1000 + 656
    } else {
        cfop
    }
}

/// O que o cadastro precisa dar para a revenda de um botijão.
#[derive(Debug, Clone, PartialEq)]
pub struct RevendaGlp {
    /// Quilos de gás em uma unidade vendida (P13 = 13, P45 = 45).
    pub kg_por_unidade: f64,
    /// ICMS retido anteriormente por quilo (`adRemICMSRet`, R$/kg do convênio vigente).
    pub ad_rem_icms_ret: f64,
    /// UF de consumo (`UFCons`) quando o item não traz uma: normalmente a UF do emitente.
    pub uf_cons: String,
    /// IBS retido anteriormente por kg (R$/kg). Zero enquanto a tabela oficial não sair.
    pub v_ibs_kg: Decimal,
    /// CBS retida anteriormente por kg (R$/kg).
    pub v_cbs_kg: Decimal,
}

/// Reescreve o item para a revenda de GLP: ICMS CST 61, CFOP de combustível, grupo `comb` e
/// unidade tributável KG. A origem da mercadoria do ICMS do cadastro é mantida.
///
/// Erro de validação sem o peso do botijão ou sem o ICMS por quilo: a nota não sai com o item
/// de gás tributado como mercadoria comum.
pub fn aplicar(det: &mut Det, glp: &RevendaGlp) -> Result<()> {
    if !(glp.kg_por_unidade > 0.0) {
        return Err(DfeError::Validacao(format!(
            "{}: gás de cozinha (NCM 2711.19.10) sem o peso do botijão em kg no cadastro.",
            det.x_prod
        )));
    }
    if !(glp.ad_rem_icms_ret > 0.0) {
        return Err(DfeError::Validacao(format!(
            "{}: gás de cozinha sem o ICMS retido por kg (adRemICMSRet).",
            det.x_prod
        )));
    }

    let orig = match &det.icms {
        Icms::Parametros(p) => p.orig,
        _ => 0,
    };
    det.icms = Icms::Parametros(IcmsParametros {
        cst: "61".into(),
        orig,
        ad_rem_icms_ret: Some(glp.ad_rem_icms_ret),
        ..Default::default()
    });
    det.cfop = cfop_glp(det.cfop);

    det.u_trib = "KG".into();
    det.q_trib = arred(det.q_com * glp.kg_por_unidade, 4);
    det.v_un_trib = if det.q_trib > 0.0 { arred(det.v_prod / det.q_trib, 10) } else { 0.0 };

    let uf_cons = det
        .comb
        .as_ref()
        .map(|c| c.uf_cons.trim().to_string())
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| glp.uf_cons.trim().to_string());
    if uf_cons.is_empty() {
        return Err(DfeError::Validacao(format!("{}: gás de cozinha sem a UF de consumo.", det.x_prod)));
    }
    det.comb = Some(Comb {
        c_prod_anp: ANP_GLP.into(),
        desc_anp: "GLP".into(),
        p_glp: Some(100.0),
        p_gnn: Some(0.0),
        p_gni: Some(0.0),
        uf_cons,
        ..Default::default()
    });

    // IBS/CBS: só se o item já leva o grupo (o consumidor decide se a nota tem IBS/CBS).
    if let Some(ib) = det.ibs_cbs.as_mut() {
        if glp.v_ibs_kg < Decimal::ZERO || glp.v_cbs_kg < Decimal::ZERO {
            return Err(DfeError::Validacao(format!("{}: IBS/CBS retido por kg negativo.", det.x_prod)));
        }
        let kg = Decimal::from_f64(det.q_trib).unwrap_or(Decimal::ZERO);
        ib.cst = CST_IBSCBS.into();
        ib.class_trib = CLASS_TRIB_IBSCBS.into();
        ib.monofasia = Some(MonofasiaIbsCbs::RetidaAnteriormente {
            v_ibs: arred_decimal(kg * glp.v_ibs_kg, 2),
            v_cbs: arred_decimal(kg * glp.v_cbs_kg, 2),
        });
    }
    Ok(())
}

/// IBS/CBS da revenda de GLP: monofásica sobre combustível cobrada anteriormente (art. 180).
pub const CST_IBSCBS: &str = "620";
/// cClassTrib da revenda de GLP (tipo de receita do Simples 2: fora da base do DAS).
pub const CLASS_TRIB_IBSCBS: &str = "620006";

#[cfg(test)]
mod tests {
    use super::*;

    fn botijao() -> Det {
        Det {
            x_prod: "GAS P13".into(),
            ncm: "2711.19.10".into(),
            cfop: 5405,
            u_com: "UN".into(),
            q_com: 2.0,
            v_un_com: 110.0,
            v_prod: 220.0,
            u_trib: "UN".into(),
            q_trib: 2.0,
            v_un_trib: 110.0,
            icms: Icms::Parametros(IcmsParametros { cst: "500".into(), orig: 0, ..Default::default() }),
            comb: Some(Comb { uf_cons: "SP".into(), ..Default::default() }),
            ..Default::default()
        }
    }

    fn zero() -> RevendaGlp {
        RevendaGlp { kg_por_unidade: 0.0, ad_rem_icms_ret: 0.0, uf_cons: String::new(), v_ibs_kg: Decimal::ZERO, v_cbs_kg: Decimal::ZERO }
    }

    fn ibs_cbs_comum() -> crate::tipos::IbsCbs {
        crate::tipos::IbsCbs {
            cst: "000".into(), class_trib: "000001".into(),
            v_bc: Decimal::ZERO, p_ibs_uf: Decimal::new(1, 1), v_ibs_uf: Decimal::ZERO,
            p_ibs_mun: Decimal::ZERO, v_ibs_mun: Decimal::ZERO, p_cbs: Decimal::new(9, 1), v_cbs: Decimal::ZERO,
            calcular: true, p_red_ibs: None, p_red_cbs: None, monofasia: None,
        }
    }

    #[test]
    fn com_ibs_cbs_o_gas_vai_620006_com_o_retido_dos_kg() {
        let mut d = botijao();
        d.ibs_cbs = Some(ibs_cbs_comum());
        let glp = RevendaGlp { kg_por_unidade: 13.0, ad_rem_icms_ret: 1.47, uf_cons: "SP".into(),
            v_ibs_kg: Decimal::new(105, 4), v_cbs_kg: Decimal::new(945, 4) };
        aplicar(&mut d, &glp).unwrap();
        let ib = d.ibs_cbs.unwrap();
        assert_eq!((ib.cst.as_str(), ib.class_trib.as_str()), ("620", "620006"));
        // 26 kg × 0,0105 = 0,273 → 0,27; 26 × 0,0945 = 2,457 → 2,46
        assert_eq!(ib.monofasia, Some(MonofasiaIbsCbs::RetidaAnteriormente { v_ibs: Decimal::new(27, 2), v_cbs: Decimal::new(246, 2) }));
    }

    #[test]
    fn sem_grupo_ibs_cbs_nada_e_criado_e_retido_zero_vale() {
        let mut d = botijao();
        aplicar(&mut d, &RevendaGlp { kg_por_unidade: 13.0, ad_rem_icms_ret: 1.47, uf_cons: "SP".into(), ..zero() }).unwrap();
        assert!(d.ibs_cbs.is_none());

        let mut d = botijao();
        d.ibs_cbs = Some(ibs_cbs_comum());
        aplicar(&mut d, &RevendaGlp { kg_por_unidade: 13.0, ad_rem_icms_ret: 1.47, uf_cons: "SP".into(), ..zero() }).unwrap();
        assert_eq!(d.ibs_cbs.unwrap().monofasia, Some(MonofasiaIbsCbs::RetidaAnteriormente { v_ibs: Decimal::ZERO, v_cbs: Decimal::ZERO }));

        let mut d = botijao();
        d.ibs_cbs = Some(ibs_cbs_comum());
        let e = aplicar(&mut d, &RevendaGlp { kg_por_unidade: 13.0, ad_rem_icms_ret: 1.47, uf_cons: "SP".into(),
            v_ibs_kg: Decimal::new(-1, 2), v_cbs_kg: Decimal::ZERO }).unwrap_err();
        assert!(e.to_string().contains("negativo"), "{e}");
    }

    #[test]
    fn reconhece_o_ncm_com_e_sem_pontos() {
        assert!(ncm_glp("27111910"));
        assert!(ncm_glp("2711.19.10"));
        assert!(!ncm_glp("27111100"));
        assert!(!ncm_glp(""));
    }

    #[test]
    fn cfop_de_venda_vira_combustivel_e_o_resto_fica() {
        assert_eq!(cfop_glp(5405), 5656);
        assert_eq!(cfop_glp(5102), 5656);
        assert_eq!(cfop_glp(6102), 6656);
        assert_eq!(cfop_glp(5656), 5656);
        assert_eq!(cfop_glp(5655), 5655);
        assert_eq!(cfop_glp(5202), 5202);
        assert_eq!(cfop_glp(5949), 5949);
    }

    #[test]
    fn dois_p13_saem_com_26_kg_cst_61_e_comb() {
        let mut d = botijao();
        aplicar(&mut d, &RevendaGlp { kg_por_unidade: 13.0, ad_rem_icms_ret: 1.4709, uf_cons: "PR".into(), ..zero() }).unwrap();

        assert_eq!((d.u_com.as_str(), d.q_com, d.v_un_com), ("UN", 2.0, 110.0), "a venda segue em UN");
        assert_eq!((d.u_trib.as_str(), d.q_trib), ("KG", 26.0));
        assert_eq!(d.v_un_trib, arred(220.0 / 26.0, 10));
        assert_eq!(d.cfop, 5656);
        match &d.icms {
            Icms::Parametros(p) => {
                assert_eq!(p.cst, "61");
                assert_eq!(p.ad_rem_icms_ret, Some(1.4709));
            }
            outro => panic!("ICMS inesperado: {outro:?}"),
        }
        let c = d.comb.unwrap();
        assert_eq!((c.c_prod_anp.as_str(), c.desc_anp.as_str()), (ANP_GLP, "GLP"));
        assert_eq!((c.p_glp, c.p_gnn, c.p_gni), (Some(100.0), Some(0.0), Some(0.0)));
        assert_eq!(c.uf_cons, "SP", "a UF de consumo informada é mantida");
    }

    #[test]
    fn sem_peso_ou_sem_icms_por_kg_recusa() {
        let e = aplicar(&mut botijao(), &RevendaGlp { kg_por_unidade: 0.0, ad_rem_icms_ret: 1.47, uf_cons: "SP".into(), ..zero() }).unwrap_err();
        assert!(e.to_string().contains("GAS P13") && e.to_string().contains("peso do botijão"), "{e}");
        let e = aplicar(&mut botijao(), &RevendaGlp { kg_por_unidade: 13.0, ad_rem_icms_ret: 0.0, uf_cons: "SP".into(), ..zero() }).unwrap_err();
        assert!(e.to_string().contains("ICMS retido por kg"), "{e}");
    }

    #[test]
    fn uf_de_consumo_vem_do_item_ou_da_revenda() {
        let mut d = botijao();
        d.comb = None;
        aplicar(&mut d, &RevendaGlp { kg_por_unidade: 13.0, ad_rem_icms_ret: 1.47, uf_cons: "MG".into(), ..zero() }).unwrap();
        assert_eq!(d.comb.unwrap().uf_cons, "MG");

        let mut d = botijao();
        d.comb = None;
        let e = aplicar(&mut d, &RevendaGlp { kg_por_unidade: 13.0, ad_rem_icms_ret: 1.47, uf_cons: " ".into(), ..zero() }).unwrap_err();
        assert!(e.to_string().contains("UF de consumo"), "{e}");
    }
}
