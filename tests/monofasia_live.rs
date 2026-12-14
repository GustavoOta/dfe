//! Homologação: revenda de gás de cozinha (CST 620 / 620006, `gIBSCBSMono` cobrado anteriormente)
//! com água, gelo, refrigerante e água em galão na mesma nota, Simples puro (CRT 1, `gTribSN`) ou
//! Regime Normal (CRT 3, ICMS 60/00 e IBS/CBS regular nos outros itens). Cada variante só roda com o
//! emitente do `.env` no regime dela (`DFE_TEST_CRT`); a outra pula.
//! Cinco itens de R$ 1,00, NF-e 55 e NFC-e 65; cada nota autorizada é cancelada em seguida.
//! Rodar: `cargo test --features sefaz-live --test monofasia_live -- --nocapture --test-threads=1`
#![cfg(feature = "sefaz-live")]

use dfe::emissao::simples_nacional::{ItemSimplesNacional, SimplesNacional, TributacaoSimplesNacional};
use dfe::tipos::emissao::{Dest, IbsCbs, MonofasiaIbsCbs};
use dfe::tipos::{Det, Emit, Icms, IcmsParametros, Ide, Pag, Total, Transp};
use dfe::{CancelarBuilder, NFeBuilder};
use rust_decimal::Decimal;

mod common;

fn n_nf() -> u64 {
    (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 900_000_000 + 1)
        as u64
}

/// ST retido (CSOSN 500): obrigatório na NF-e 55 (rejeição 938).
fn sn500() -> Icms {
    Icms::Sn500 { orig: 0, v_bcst_ret: Some(1.0), p_st: Some(18.0), v_icms_substituto: None, v_icmsst_ret: Some(0.18) }
}

/// ST retido no Regime Normal (CST 60).
fn cst60() -> Icms {
    Icms::Parametros(IcmsParametros {
        cst: "60".into(),
        v_bcst_ret: Some(1.0),
        p_st: Some(18.0),
        v_icms_substituto: Some(0.0),
        v_icmsst_ret: Some(0.18),
        ..Default::default()
    })
}

/// Tributado integralmente no Regime Normal (CST 00, 18%).
fn cst00() -> Icms {
    Icms::Parametros(IcmsParametros { cst: "00".into(), mod_bc: Some(3), p_icms: Some(18.0), ..Default::default() })
}

fn ibs_cbs(cst: &str, class_trib: &str, monofasia: Option<MonofasiaIbsCbs>) -> Option<IbsCbs> {
    // Alíquotas de teste de 2026 (LC 214/2025, art. 343): usadas só no Regime Normal; no Simples
    // puro o grupo regular vai zerado e o valor sai no `gTribSN`.
    let normal = regime_do_env() == 3;
    Some(IbsCbs {
        cst: cst.into(),
        class_trib: class_trib.into(),
        v_bc: Decimal::ZERO,
        p_ibs_uf: if normal { Decimal::new(1, 1) } else { Decimal::ZERO },
        v_ibs_uf: Decimal::ZERO,
        p_ibs_mun: Decimal::ZERO,
        v_ibs_mun: Decimal::ZERO,
        p_cbs: if normal { Decimal::new(9, 1) } else { Decimal::ZERO },
        v_cbs: Decimal::ZERO,
        calcular: true,
        p_red_ibs: None,
        p_red_cbs: None,
        monofasia,
    })
}

fn itens(uf: &str, percentuais_glp: bool) -> Vec<Det> {
    let base = |codigo: &str, nome: &str, ncm: &str, cfop: u16, icms: Icms| Det {
        c_prod: codigo.into(),
        x_prod: nome.into(),
        ncm: ncm.into(),
        cfop,
        u_com: "UN".into(),
        u_trib: "UN".into(),
        q_com: 1.0,
        v_un_com: 1.0,
        v_prod: 1.0,
        q_trib: 1.0,
        v_un_trib: 1.0,
        icms,
        ibs_cbs: ibs_cbs("000", "000001", None),
        ..Default::default()
    };
    // O botijão chega cadastrado como mercadoria comum (5405, ST retido, UN), como o cliente
    // manda hoje; `glp::aplicar` troca para CST 61 (960), CFOP 5656, `comb` (855) e KG (854).
    let normal = regime_do_env() == 3;
    let st = || if normal { cst60() } else { sn500() };
    let tributado = || if normal { cst00() } else { Icms::sn102(0, "102") };
    let mut gas = base("1", "GAS GLP P13", "27111910", 5405, st());
    dfe::emissao::glp::aplicar(
        &mut gas,
        &dfe::emissao::glp::RevendaGlp {
            kg_por_unidade: 13.0,
            ad_rem_icms_ret: 1.47,
            uf_cons: uf.into(),
            v_ibs_kg: Decimal::new(10, 4),
            v_cbs_kg: Decimal::new(70, 4),
        },
    )
    .unwrap();
    if !percentuais_glp {
        let c = gas.comb.as_mut().unwrap();
        (c.p_glp, c.p_gnn, c.p_gni) = (None, None, None);
    }
    vec![
        gas,
        base("2", "AGUA MINERAL 500ML", "22011000", 5405, st()),
        base("3", "GELO 5KG", "22019000", 5102, tributado()),
        base("4", "REFRIGERANTE 2L", "22021000", 5405, st()),
        base("5", "AGUA MINERAL GALAO 20L", "22011000", 5405, st()),
    ]
}

/// CRT do emitente do `.env` (`DFE_TEST_CRT`, padrão 1).
fn regime_do_env() -> u8 {
    common::live_emitente().map(|e| e.crt).unwrap_or(1)
}

fn simples_puro() -> SimplesNacional {
    let tipos = [2u8, 1, 1, 1, 1];
    SimplesNacional {
        tp_regime_ibs_cbs: None,
        itens: tipos
            .iter()
            .map(|tipo| ItemSimplesNacional {
                c_ativ_sn: "01".into(),
                tipo_receita_bruta: Some(*tipo),
                tributacao: Some(TributacaoSimplesNacional {
                    p_ibs_sn: Some(Decimal::new(68, 4)),
                    p_cbs_sn: Some(Decimal::new(6132, 4)),
                    receita_bruta: None,
                }),
            })
            .collect(),
    }
}

fn trecho<'a>(xml: &'a str, abre: &str, fecha: &str) -> &'a str {
    match (xml.find(abre), xml.find(fecha)) {
        (Some(i), Some(f)) => &xml[i..f + fecha.len()],
        _ => "(ausente)",
    }
}

async fn emitir_e_cancelar(mod_: u32, percentuais_glp: bool, crt: u8) -> Option<String> {
    let (Some(env), Some(em)) = (common::live_env(), common::live_emitente()) else {
        eprintln!("skip: .env incompleto");
        return None;
    };
    if em.crt != crt {
        eprintln!("skip: o emitente do .env é CRT {}, este teste é do CRT {crt}", em.crt);
        return None;
    }
    let emit = Emit {
        cnpj: Some(env.cnpj.clone()),
        ie: Some(em.ie.clone()),
        crt,
        x_nome: em.razao.clone(),
        x_lgr: em.logradouro.clone(),
        nro: em.numero.clone(),
        x_cpl: em.complemento.clone(),
        x_bairro: em.bairro.clone(),
        c_mun: em.cod_municipio.clone(),
        x_mun: em.municipio.clone(),
        uf: env.uf.clone(),
        cep: em.cep.clone(),
        ..Default::default()
    };
    let mut b = NFeBuilder::new()
        .cert(&env.cert_path, &env.cert_pass)
        .emitente(emit)
        .itens(itens(&env.uf, percentuais_glp))
        .total(Total::default())
        .transporte(Transp { mod_frete: 9, ..Default::default() })
        .pagamento(Pag { ind_pag: 0, t_pag: "01".into(), v_pag: 5.0, ..Default::default() });
    if crt == 1 {
        b = b.simples_nacional(simples_puro());
    }
    if mod_ == 65 {
        let (id_csc, csc) = common::live_csc()?;
        b = b
            .ide(Ide {
                c_uf: 35, mod_: 65, serie: em.serie, n_nf: n_nf(),
                c_mun_fg: em.cod_municipio.clone(), tp_amb: common::HOMOLOGACAO,
                tp_imp: 4, ind_final: 1, ind_pres: 1, ..Default::default()
            })
            .id_csc(&id_csc)
            .csc(&csc);
    } else {
        b = b
            .ide(Ide {
                c_uf: 35, mod_: 55, serie: em.serie, n_nf: n_nf() + 7,
                c_mun_fg: em.cod_municipio.clone(), tp_amb: common::HOMOLOGACAO,
                ind_final: 1, ..Default::default()
            })
            .destinatario(Dest {
                cpf: Some("11144477735".into()),
                x_nome: Some("NF-E EMITIDA EM AMBIENTE DE HOMOLOGACAO - SEM VALOR FISCAL".into()),
                x_lgr: Some(em.logradouro.clone()),
                nro: Some(em.numero.clone()),
                x_bairro: Some(em.bairro.clone()),
                c_mun: Some(em.cod_municipio.clone()),
                x_mun: Some(em.municipio.clone()),
                uf: Some(env.uf.clone()),
                cep: Some(em.cep.clone()),
                ind_ie_dest: Some(9),
                ..Default::default()
            });
    }
    match b.emitir().await {
        Err(e) => {
            // Erro vira falha do teste (antes devolvia None e o teste passava calado).
            println!("mod {mod_} — erro antes/fora da SEFAZ: {e:?}");
            Some(format!("erro: {e}"))
        }
        Ok(r) => {
            let p = &r.protocolo.inf_prot;
            println!("mod {mod_} — cStat {} — {} — chave {}", p.c_stat, p.x_motivo, p.ch_nfe);
            println!("IBSCBS do gás: {}", trecho(&r.xml, "<IBSCBS><CST>620", "</IBSCBS>"));
            println!("ICMS do gás:   {}", trecho(&r.xml, "<ICMS61>", "</ICMS61>"));
            println!("IBSCBSTot:     {}", trecho(&r.xml, "<IBSCBSTot>", "</IBSCBSTot>"));
            if dfe::cstat_autorizado(p.c_stat) {
                let c = CancelarBuilder::new()
                    .cert(&env.cert_path, &env.cert_pass)
                    .tp_amb(common::HOMOLOGACAO)
                    .chave(&p.ch_nfe)
                    .protocolo(p.n_prot.as_deref().unwrap_or_default())
                    .justificativa("Teste de IBS CBS monofasico em homologacao")
                    .mod_(mod_)
                    .send()
                    .await;
                println!("cancelamento: {:?}", c.map(|c| (c.response.c_stat, c.response.x_motivo)));
            }
            Some(p.c_stat.to_string())
        }
    }
}

#[tokio::test]
async fn live_nfce_65_gas_e_bebidas_simples_puro() {
    if let Some(c_stat) = emitir_e_cancelar(65, true, 1).await {
        assert_eq!(c_stat, "100");
    }
}

#[tokio::test]
async fn live_nfe_55_gas_e_bebidas_simples_puro() {
    if let Some(c_stat) = emitir_e_cancelar(55, true, 1).await {
        assert_eq!(c_stat, "100");
    }
}

#[tokio::test]
async fn live_nfce_65_gas_e_bebidas_regime_normal() {
    if let Some(c_stat) = emitir_e_cancelar(65, true, 3).await {
        assert_eq!(c_stat, "100");
    }
}

#[tokio::test]
async fn live_nfe_55_gas_e_bebidas_regime_normal() {
    if let Some(c_stat) = emitir_e_cancelar(55, true, 3).await {
        assert_eq!(c_stat, "100");
    }
}

/// Sondagem: o grupo `comb` do GLP só com código ANP, descrição e UF (como o servidor manda hoje),
/// sem `pGLP`/`pGNn`/`pGNi`/`vPart`. Mostra o cStat; não reprova.
#[tokio::test]
async fn sondagem_nfce_65_glp_sem_percentuais() {
    let c_stat = emitir_e_cancelar(65, false, regime_do_env()).await;
    println!("GLP sem percentuais: {c_stat:?}");
}
