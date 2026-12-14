//! IBS/CBS monofásico de combustível (CST 620, grupo `gIBSCBSMono`): NT 2025.002-RTC, UB84 a
//! UB105b, e NT 2026.005 §2.3 (no Simples, o grupo vai no lugar do `gTribSN`).
//!
//! Hoje a crate monta só a parte **cobrada anteriormente** (`gMonoRet`, cClassTrib 620006), da
//! revenda ao consumidor, como o gás de cozinha. A tributação na refinaria/importação
//! (`gMonoPadrao`), a retenção (`gMonoReten`) e a mistura de etanol (`gpBioDiferenca`) ficam de fora.

use rust_decimal::Decimal;

use super::det_process::entity::{
    DetProcess, GIBSCBSMono, GMonoCbs, GMonoIbs, GMonoRetCbs, GMonoRetIbs,
};
use super::rtc::fmt_rtc;
use crate::error::{DfeError, Result};
use crate::tipos::{Det, MonofasiaIbsCbs};

/// CST do IBS/CBS que exige o `gIBSCBSMono` (`ind_gIBSCBSMono = 1` na tabela de CST).
pub(super) fn cst_monofasico(cst: &str) -> bool {
    cst.trim() == "620"
}

/// IBS Ad Valorem até 2028 (UB90-10/UB85a-10); Ad Rem a partir de 2029.
fn ibs_ad_valorem(ano_emissao: i32) -> bool {
    ano_emissao <= 2028
}

/// CBS Ad Valorem só em 2026 (UB100-10/UB95a-10); Ad Rem a partir de 2027.
fn cbs_ad_valorem(ano_emissao: i32) -> bool {
    ano_emissao <= 2026
}

fn valor(v: Decimal, nome: &str, item: usize) -> Result<String> {
    if v.is_sign_negative() {
        return Err(DfeError::Validacao(format!(
            "Item {item}: {nome} retido anteriormente não pode ser negativo."
        )));
    }
    Ok(fmt_rtc(v, 2))
}

fn grupo(monofasia: &MonofasiaIbsCbs, ano_emissao: i32, item: usize) -> Result<GIBSCBSMono> {
    match monofasia {
        MonofasiaIbsCbs::RetidaAnteriormente { v_ibs, v_cbs } => {
            let ibs = GMonoIbs { g_mono_ret: GMonoRetIbs { v_ibs_mono_ret: valor(*v_ibs, "IBS", item)? } };
            let cbs = GMonoCbs { g_mono_ret: GMonoRetCbs { v_cbs_mono_ret: valor(*v_cbs, "CBS", item)? } };
            let (ibs_ad_rem, ibs_ad_valorem) =
                if ibs_ad_valorem(ano_emissao) { (None, Some(ibs)) } else { (Some(ibs), None) };
            let (cbs_ad_rem, cbs_ad_valorem) =
                if cbs_ad_valorem(ano_emissao) { (None, Some(cbs)) } else { (Some(cbs), None) };
            Ok(GIBSCBSMono {
                g_ibs_ad_rem: ibs_ad_rem,
                g_ibs_ad_valorem: ibs_ad_valorem,
                g_cbs_ad_rem: cbs_ad_rem,
                g_cbs_ad_valorem: cbs_ad_valorem,
                // UB105a/b: vIBSMono + vIBSMonoReten — nenhum dos dois existe na revenda.
                v_tot_ibs: fmt_rtc(Decimal::ZERO, 2),
                v_tot_cbs: fmt_rtc(Decimal::ZERO, 2),
            })
        }
    }
}

/// Monta o `gIBSCBSMono` dos itens com CST 620. `ano_emissao` = ano do `dhEmi`, que decide
/// Ad Rem × Ad Valorem. Monofasia em outro CST, ou CST 620 sem ela, é erro de cadastro.
pub(super) fn aplicar(entradas: &[Det], dets: &mut [DetProcess], ano_emissao: i32) -> Result<()> {
    for (indice, (entrada, det)) in entradas.iter().zip(dets.iter_mut()).enumerate() {
        let item = indice + 1;
        let Some(origem) = entrada.ibs_cbs.as_ref() else { continue };
        let Some(ibs) = det.imposto.ibs_cbs.as_mut() else { continue };
        match (cst_monofasico(&ibs.cst), origem.monofasia.as_ref()) {
            (true, Some(monofasia)) => {
                ibs.g_ibscbs = None;
                ibs.g_ibscbs_mono = Some(grupo(monofasia, ano_emissao, item)?);
            }
            (true, None) => {
                return Err(DfeError::Validacao(format!(
                    "Item {item}: CST 620 (monofásico de combustível) exige os valores de IBS e CBS retidos anteriormente."
                )))
            }
            (false, Some(_)) => {
                return Err(DfeError::Validacao(format!(
                    "Item {item}: monofasia de combustível só com CST 620 (recebido {}).",
                    ibs.cst
                )))
            }
            (false, None) => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn retida() -> MonofasiaIbsCbs {
        MonofasiaIbsCbs::RetidaAnteriormente { v_ibs: Decimal::new(13, 2), v_cbs: Decimal::new(117, 2) }
    }

    #[test]
    fn o_ano_da_emissao_escolhe_ad_valorem_ou_ad_rem() {
        let casos = [(2026, true, true), (2027, true, false), (2028, true, false), (2029, false, false)];
        for (ano, ibs_valorem, cbs_valorem) in casos {
            let g = grupo(&retida(), ano, 1).unwrap();
            assert_eq!(g.g_ibs_ad_valorem.is_some(), ibs_valorem, "{ano}");
            assert_eq!(g.g_ibs_ad_rem.is_some(), !ibs_valorem, "{ano}");
            assert_eq!(g.g_cbs_ad_valorem.is_some(), cbs_valorem, "{ano}");
            assert_eq!(g.g_cbs_ad_rem.is_some(), !cbs_valorem, "{ano}");
            assert_eq!((g.v_tot_ibs.as_str(), g.v_tot_cbs.as_str()), ("0.00", "0.00"));
        }
    }

    #[test]
    fn valores_saem_com_duas_casas_e_negativo_e_recusado() {
        let g = grupo(&retida(), 2027, 1).unwrap();
        let xml = quick_xml::se::to_string(&g).unwrap();
        assert!(xml.contains(
            "<gIBSMonoAdValorem><gMonoRet><vIBSMonoRet>0.13</vIBSMonoRet></gMonoRet></gIBSMonoAdValorem>\
             <gCBSMonoAdRem><gMonoRet><vCBSMonoRet>1.17</vCBSMonoRet></gMonoRet></gCBSMonoAdRem>\
             <vTotIBSMonoItem>0.00</vTotIBSMonoItem><vTotCBSMonoItem>0.00</vTotCBSMonoItem>"
        ), "{xml}");
        let negativo = MonofasiaIbsCbs::RetidaAnteriormente { v_ibs: Decimal::new(-1, 2), v_cbs: Decimal::ZERO };
        assert!(grupo(&negativo, 2027, 3).unwrap_err().to_string().contains("Item 3"));
    }
}
