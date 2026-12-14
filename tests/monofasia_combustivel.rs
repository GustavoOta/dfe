//! Revenda de gás de cozinha (GLP) com bebidas na mesma nota, Simples puro: o GLP vai com
//! IBS/CBS monofásico retido anteriormente (CST 620 / cClassTrib 620006, `gIBSCBSMono`), os
//! demais com o `gTribSN` do Simples. Cinco itens de R$ 1,00 e 1 unidade, NF-e 55 e NFC-e 65.

use dfe::emissao::simples_nacional::{ItemSimplesNacional, SimplesNacional, TributacaoSimplesNacional};
use dfe::tipos::emissao::{Dest, IbsCbs, MonofasiaIbsCbs};
use dfe::emissao::glp::{self, RevendaGlp};
use dfe::tipos::{Det, Emit, Icms, Ide, Pag, Total, Transp};
use dfe::NFeBuilder;
use rust_decimal::Decimal;

struct Produto {
    codigo: &'static str,
    nome: &'static str,
    ncm: &'static str,
    cfop: u16,
    icms: Icms,
    cst: &'static str,
    class_trib: &'static str,
    /// `tipo_rb_sn` do cClassTrib na tabela oficial: 2 = monofásico, fora da base do DAS.
    tipo_receita: u8,
}

fn produtos() -> Vec<Produto> {
    vec![
        // GLP cadastrado como mercadoria comum (5405, CSOSN 500, UN, IBS/CBS 000): `glp::aplicar`
        // troca para CST 61 (rejeição 960), CFOP 5656, `comb`, KG e IBS/CBS 620/620006.
        Produto { codigo: "1", nome: "GAS GLP P13", ncm: "27111910", cfop: 5405, icms: Icms::sn500(0),
            cst: "000", class_trib: "000001", tipo_receita: 2 },
        Produto { codigo: "2", nome: "AGUA MINERAL 500ML", ncm: "22011000", cfop: 5405, icms: Icms::sn500(0),
            cst: "000", class_trib: "000001", tipo_receita: 1 },
        Produto { codigo: "3", nome: "GELO 5KG", ncm: "22019000", cfop: 5102, icms: Icms::sn102(0, "102"),
            cst: "000", class_trib: "000001", tipo_receita: 1 },
        Produto { codigo: "4", nome: "REFRIGERANTE 2L", ncm: "22021000", cfop: 5405, icms: Icms::sn500(0),
            cst: "000", class_trib: "000001", tipo_receita: 1 },
        Produto { codigo: "5", nome: "AGUA MINERAL GALAO 20L", ncm: "22011000", cfop: 5405, icms: Icms::sn500(0),
            cst: "000", class_trib: "000001", tipo_receita: 1 },
    ]
}

fn item(p: &Produto) -> Det {
    let mut det = item_do_cadastro(p);
    if glp::ncm_glp(&det.ncm) {
        glp::aplicar(&mut det, &RevendaGlp {
            kg_por_unidade: 13.0,
            ad_rem_icms_ret: 1.47,
            uf_cons: "SP".into(),
            // 13 kg × 0,0010 = 0,013 → 0,01; 13 × 0,0070 = 0,091 → 0,09 (ilustrativos).
            v_ibs_kg: Decimal::new(10, 4),
            v_cbs_kg: Decimal::new(70, 4),
        }).unwrap();
    }
    det
}

fn item_do_cadastro(p: &Produto) -> Det {
    Det {
        c_prod: p.codigo.into(),
        x_prod: p.nome.into(),
        ncm: p.ncm.into(),
        cfop: p.cfop,
        u_com: "UN".into(),
        u_trib: "UN".into(),
        q_com: 1.0,
        v_un_com: 1.0,
        v_prod: 1.0,
        q_trib: 1.0,
        v_un_trib: 1.0,
        icms: p.icms.clone(),
        ibs_cbs: Some(IbsCbs {
            cst: p.cst.into(),
            class_trib: p.class_trib.into(),
            v_bc: Decimal::ZERO,
            p_ibs_uf: Decimal::ZERO,
            v_ibs_uf: Decimal::ZERO,
            p_ibs_mun: Decimal::ZERO,
            v_ibs_mun: Decimal::ZERO,
            p_cbs: Decimal::ZERO,
            v_cbs: Decimal::ZERO,
            calcular: true,
            p_red_ibs: None,
            p_red_cbs: None,
            // Valores retidos na etapa anterior, proporcionais à quantidade (ilustrativos).
            monofasia: (p.cst == "620").then(|| MonofasiaIbsCbs::RetidaAnteriormente {
                v_ibs: Decimal::new(1, 2),
                v_cbs: Decimal::new(9, 2),
            }),
        }),
        ..Default::default()
    }
}

/// Simples puro (CRT 1, sem `tpRegimeIBSCBS`): 1ª faixa do Anexo I, como o servidor manda.
fn simples_puro() -> SimplesNacional {
    SimplesNacional {
        tp_regime_ibs_cbs: None,
        itens: produtos()
            .iter()
            .map(|p| ItemSimplesNacional {
                c_ativ_sn: "01".into(),
                tipo_receita_bruta: Some(p.tipo_receita),
                tributacao: Some(TributacaoSimplesNacional {
                    p_ibs_sn: Some(Decimal::new(68, 4)),
                    p_cbs_sn: Some(Decimal::new(6132, 4)),
                    receita_bruta: None,
                }),
            })
            .collect(),
    }
}

fn builder(modelo: u32, dh_emi: &str) -> NFeBuilder {
    builder_com(modelo, dh_emi, produtos().iter().map(item).collect())
}

fn builder_com(modelo: u32, dh_emi: &str, itens: Vec<Det>) -> NFeBuilder {
    let emit = Emit {
        cnpj: Some("11222333000181".into()),
        x_nome: "Revenda de Gas Teste".into(),
        ie: Some("110042490114".into()),
        crt: 1,
        x_lgr: "Rua de Teste".into(),
        nro: "1".into(),
        x_bairro: "Centro".into(),
        c_mun: "3550308".into(),
        x_mun: "São Paulo".into(),
        uf: "SP".into(),
        cep: "01001000".into(),
        ..Default::default()
    };
    let mut builder = NFeBuilder::new()
        .cert("tests/fixtures/cert/sintetico_aes.pfx", "senha-teste-dfe")
        .ide(Ide {
            mod_: modelo,
            tp_imp: if modelo == 65 { 4 } else { 1 },
            dh_emi: Some(dh_emi.into()),
            ..Default::default()
        })
        .emitente(emit)
        .itens(itens)
        .pagamento(Pag { t_pag: "01".into(), v_pag: 5.0, ..Default::default() })
        .total(Total::default())
        .transporte(Transp::default())
        .simples_nacional(simples_puro());
    if modelo == 65 {
        builder = builder.csc("csc-teste").id_csc("1");
    } else {
        builder = builder.destinatario(Dest {
            cpf: Some("12345678909".into()),
            x_nome: Some("Consumidor".into()),
            x_lgr: Some("Rua Teste".into()),
            nro: Some("1".into()),
            x_bairro: Some("Centro".into()),
            c_mun: Some("3550308".into()),
            x_mun: Some("São Paulo".into()),
            uf: Some("SP".into()),
            ..Default::default()
        });
    }
    builder
}

fn trecho<'a>(xml: &'a str, inicio: &str, fim: &str) -> &'a str {
    let a = xml.find(inicio).unwrap_or_else(|| panic!("sem {inicio}"));
    let b = a + xml[a..].find(fim).unwrap_or_else(|| panic!("sem {fim}")) + fim.len();
    &xml[a..b]
}

/// `gerar_xml` já valida contra o XSD oficial (PL_010h); aqui conferimos o conteúdo.
#[tokio::test]
async fn gas_com_bebidas_no_simples_puro_gera_nfe_e_nfce() {
    for modelo in [55, 65] {
        let xml = builder(modelo, "2026-12-14T10:00:00-03:00").gerar_xml().await;
        let xml = xml.unwrap_or_else(|e| panic!("modelo {modelo}: {e}"));

        // Gás: CST 620/620006, cAtivSN 01, gIBSCBSMono (2026: IBS e CBS Ad Valorem), sem gTribSN.
        let gas = trecho(&xml, "<det nItem=\"1\">", "</det>");
        assert!(gas.contains("<cAtivSN>01</cAtivSN>"), "{gas}");
        assert!(gas.contains("<qBCMonoRet>13.0000</qBCMonoRet><adRemICMSRet>1.4700</adRemICMSRet><vICMSMonoRet>19.11</vICMSMonoRet>"), "{gas}");
        assert!(gas.contains(
            "<IBSCBS><CST>620</CST><cClassTrib>620006</cClassTrib><gIBSCBSMono>\
             <gIBSMonoAdValorem><gMonoRet><vIBSMonoRet>0.01</vIBSMonoRet></gMonoRet></gIBSMonoAdValorem>\
             <gCBSMonoAdValorem><gMonoRet><vCBSMonoRet>0.09</vCBSMonoRet></gMonoRet></gCBSMonoAdValorem>\
             <vTotIBSMonoItem>0.00</vTotIBSMonoItem><vTotCBSMonoItem>0.00</vTotCBSMonoItem>\
             </gIBSCBSMono></IBSCBS>"
        ), "modelo {modelo}: {gas}");

        // Bebidas e gelo: 000/000001 com o gTribSN do mês, sem gIBSCBS.
        for n in 2..=5 {
            let det = trecho(&xml, &format!("<det nItem=\"{n}\">"), "</det>");
            assert!(det.contains("<CST>000</CST><cClassTrib>000001</cClassTrib><gTribSN>"), "item {n}: {det}");
            assert!(det.contains("<gCBSSN><pCBSSN>0.6132</pCBSSN><vCBSSN>0.01</vCBSSN></gCBSSN>"), "item {n}: {det}");
            assert!(!det.contains("<gIBSCBS>"), "item {n}");
        }

        // Totais: gMono soma o retido; gTribSN soma só as bebidas e o gelo (4 × R$ 0,01 de CBS).
        let tot = trecho(&xml, "<IBSCBSTot>", "</IBSCBSTot>");
        assert_eq!(
            tot,
            "<IBSCBSTot><vBCIBSCBS>0.00</vBCIBSCBS>\
             <gMono><vIBSMono>0.00</vIBSMono><vCBSMono>0.00</vCBSMono><vIBSMonoReten>0.00</vIBSMonoReten>\
             <vCBSMonoReten>0.00</vCBSMonoReten><vIBSMonoRet>0.01</vIBSMonoRet><vCBSMonoRet>0.09</vCBSMonoRet></gMono>\
             <gTribSN><vIBSSN>0.00</vIBSSN><vCBSSN>0.04</vCBSSN></gTribSN></IBSCBSTot>",
            "modelo {modelo}"
        );
        assert!(xml.contains("<qBCMonoRet>13.00</qBCMonoRet><vICMSMonoRet>19.11</vICMSMonoRet>"), "modelo {modelo}");
        assert!(xml.contains("<vNF>5.00</vNF>"), "modelo {modelo}");
    }
}

/// Em 2027 a CBS monofásica passa a Ad Rem; o IBS segue Ad Valorem até 2028.
#[tokio::test]
async fn em_2027_a_cbs_do_gas_vai_ad_rem() {
    for modelo in [55, 65] {
        let xml = builder(modelo, "2027-01-04T10:00:00-03:00").gerar_xml().await.unwrap();
        assert!(xml.contains("<gIBSMonoAdValorem><gMonoRet><vIBSMonoRet>0.01</vIBSMonoRet></gMonoRet></gIBSMonoAdValorem>\
            <gCBSMonoAdRem><gMonoRet><vCBSMonoRet>0.09</vCBSMonoRet></gMonoRet></gCBSMonoAdRem>"), "modelo {modelo}");
        assert!(!xml.contains("gCBSMonoAdValorem"));
    }
}

/// CST 620 sem os valores retidos, ou monofasia em outro CST, param antes de assinar.
#[tokio::test]
async fn cadastro_incompleto_da_monofasia_e_recusado() {
    let mut itens: Vec<Det> = produtos().iter().map(item).collect();
    itens[0].ibs_cbs.as_mut().unwrap().monofasia = None;
    let erro = builder_com(65, "2026-12-14T10:00:00-03:00", itens).gerar_xml().await.unwrap_err().to_string();
    assert!(erro.contains("Item 1") && erro.contains("CST 620"), "{erro}");

    let mut itens: Vec<Det> = produtos().iter().map(item).collect();
    itens[1].ibs_cbs.as_mut().unwrap().monofasia =
        Some(MonofasiaIbsCbs::RetidaAnteriormente { v_ibs: Decimal::ZERO, v_cbs: Decimal::ZERO });
    let erro = builder_com(65, "2026-12-14T10:00:00-03:00", itens).gerar_xml().await.unwrap_err().to_string();
    assert!(erro.contains("Item 2") && erro.contains("só com CST 620"), "{erro}");
}
