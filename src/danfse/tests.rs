//! Testes do DANFSe com XML sintético (emitente, tomador e chave fictícios).

use super::apresentacao::apresentar;
use super::xml::ler;
use super::*;
use printpdf::lopdf;

const ID: &str = "NFS35503081212345678000195000000000000126121234567890";

/// Opções da nota sintética.
#[derive(Clone)]
struct Nota {
    tp_amb: &'static str,
    toma: bool,
    dest: Option<&'static str>,
    interm: bool,
    trib_mun: bool,
    ibscbs_producao: Option<bool>,
    subst: bool,
    descricao: String,
    v_serv: &'static str,
    v_liq: &'static str,
    d_compet: &'static str,
    inf_comp: String,
}

impl Default for Nota {
    fn default() -> Self {
        Self {
            tp_amb: "2",
            toma: true,
            dest: None,
            interm: false,
            trib_mun: true,
            ibscbs_producao: None,
            subst: false,
            descricao: "Manutencao de equipamento de informatica".into(),
            v_serv: "1500.00",
            v_liq: "1425.00",
            d_compet: "2026-12-07",
            inf_comp: String::new(),
        }
    }
}

fn pessoa(tag: &str, doc: &str, nome: &str) -> String {
    format!(
        "<{tag}><CNPJ>{doc}</CNPJ><xNome>{nome}</xNome><end><endNac><cMun>3304557</cMun>\
         <CEP>20040002</CEP></endNac><xLgr>Avenida Rio Branco</xLgr><nro>100</nro>\
         <xBairro>Centro</xBairro></end><fone>2133334444</fone><email>contato@exemplo.com.br</email></{tag}>"
    )
}

fn xml(n: &Nota) -> String {
    let toma = if n.toma {
        pessoa("toma", "98765432000110", "TOMADOR FICTICIO LTDA")
    } else {
        String::new()
    };
    let interm = if n.interm {
        pessoa("interm", "11222333000181", "INTERMEDIARIO FICTICIO SA")
    } else {
        String::new()
    };
    let trib_mun = if n.trib_mun {
        "<tribMun><tribISSQN>1</tribISSQN><tpRetISSQN>1</tpRetISSQN></tribMun>"
    } else {
        ""
    };
    let subst = if n.subst {
        "<subst><chSubstda>35503081212345678000195000000000000126119999999991</chSubstda>\
         <cMotivo>01</cMotivo></subst>"
    } else {
        ""
    };
    let inf_comp = if n.inf_comp.is_empty() {
        String::new()
    } else {
        format!("<infoCompl><xInfComp>{}</xInfComp></infoCompl>", n.inf_comp)
    };
    let (ibscbs_nfse, ibscbs_dps, fin_restrita) = match n.ibscbs_producao {
        None => (String::new(), String::new(), ""),
        Some(producao) => {
            let dest = n
                .dest
                .map(|d| pessoa("dest", d, "DESTINATARIO FICTICIO ME"))
                .unwrap_or_default();
            let class = if producao {
                "<gIBSCBS><CST>000</CST><cClassTrib>000001</cClassTrib></gIBSCBS>"
            } else {
                "<CST>000</CST><cClassTrib>000001</cClassTrib>"
            };
            let fin = if producao { "<finNFSe>0</finNFSe>" } else { "" };
            (
                "<IBSCBS><cLocalidadeIncid>3550308</cLocalidadeIncid><xLocalidadeIncid>Sao Paulo\
                 </xLocalidadeIncid><valores><vBC>1500.00</vBC><uf><pIBSUF>0.10</pIBSUF>\
                 <pAliqEfetUF>0.10</pAliqEfetUF></uf><mun><pIBSMun>0.00</pIBSMun>\
                 <pAliqEfetMun>0.00</pAliqEfetMun></mun><fed><pCBS>0.90</pCBS>\
                 <pAliqEfetCBS>0.90</pAliqEfetCBS></fed></valores><totCIBS><vTotNF>1440.00\
                 </vTotNF><gIBS><vIBSTot>1.50</vIBSTot><gIBSUFTot><vIBSUF>1.50</vIBSUF>\
                 </gIBSUFTot><gIBSMunTot><vIBSMun>0.00</vIBSMun></gIBSMunTot></gIBS><gCBS>\
                 <vCBS>13.50</vCBS></gCBS></totCIBS></IBSCBS>"
                    .to_string(),
                format!(
                    "<IBSCBS>{fin}<indFinal>0</indFinal><cIndOp>100301</cIndOp>{dest}<valores>\
                     <trib>{class}</trib></valores></IBSCBS>"
                ),
                if producao { "" } else { "<finNFSe>0</finNFSe>" },
            )
        }
    };
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><NFSe versao="1.01" xmlns="http://www.sped.fazenda.gov.br/nfse"><infNFSe Id="{ID}"><xLocEmi>Sao Paulo</xLocEmi><xLocPrestacao>Sao Paulo</xLocPrestacao><nNFSe>1</nNFSe><cLocIncid>3550308</cLocIncid><xLocIncid>Sao Paulo</xLocIncid><xTribNac>Suporte tecnico em informatica</xTribNac><ambGer>2</ambGer><tpEmis>1</tpEmis><cStat>100</cStat><dhProc>2026-12-07T10:57:34-03:00</dhProc><nDFSe>1</nDFSe><emit><CNPJ>12345678000195</CNPJ><IM>12345</IM><xNome>PRESTADOR FICTICIO LTDA</xNome><enderNac><xLgr>Rua das Flores</xLgr><nro>10</nro><xBairro>Centro</xBairro><cMun>3550308</cMun><UF>SP</UF><CEP>01001000</CEP></enderNac><fone>11999998888</fone><email>prestador@exemplo.com.br</email></emit><valores><vBC>1500.00</vBC><pAliqAplic>5.00</pAliqAplic><vISSQN>75.00</vISSQN><vTotalRet>75.00</vTotalRet><vLiq>{v_liq}</vLiq></valores>{ibscbs_nfse}<DPS versao="1.01"><infDPS Id="DPS355030821234567800019500001000000000000001"><tpAmb>{tp_amb}</tpAmb><dhEmi>2026-12-07T10:57:00-03:00</dhEmi><verAplic>teste</verAplic><serie>1</serie><nDPS>1</nDPS><dCompet>{d_compet}</dCompet><tpEmit>1</tpEmit>{fin_restrita}<cLocEmi>3550308</cLocEmi>{subst}<prest><CNPJ>12345678000195</CNPJ><regTrib><opSimpNac>3</opSimpNac><regApTribSN>1</regApTribSN><regEspTrib>0</regEspTrib></regTrib></prest>{toma}{interm}<serv><locPrest><cLocPrestacao>3550308</cLocPrestacao></locPrest><cServ><cTribNac>010701</cTribNac><xDescServ>{descricao}</xDescServ><cNBS>115013000</cNBS></cServ>{inf_comp}</serv><valores><vServPrest><vServ>{v_serv}</vServ></vServPrest><trib>{trib_mun}<totTrib><vTotTrib><vTotTribFed>10.00</vTotTribFed><vTotTribEst>0.00</vTotTribEst><vTotTribMun>75.00</vTotTribMun></vTotTrib></totTrib></trib></valores>{ibscbs_dps}</infDPS></DPS></infNFSe></NFSe>"#,
        tp_amb = n.tp_amb,
        v_liq = n.v_liq,
        v_serv = n.v_serv,
        d_compet = n.d_compet,
        descricao = n.descricao,
    )
}

fn pdf(n: &Nota, b: DanfseBuilder) -> Vec<u8> {
    b.xml(xml(n)).gerar_pdf().expect("PDF")
}

/// Texto de todas as páginas: cada `Tj` decodificado em WinAnsi (a única codificação que o
/// DANFSe usa), um por linha. O `extract_text` do lopdf 0.31 não segue o `/Font` por referência
/// que o printpdf grava e cairia na StandardEncoding.
fn texto(bytes: &[u8]) -> (usize, String) {
    let doc = lopdf::Document::load_mem(bytes).expect("PDF legível");
    let paginas = doc.get_pages();
    let mut texto = String::new();
    for pagina in paginas.values() {
        let conteudo = doc.get_and_decode_page_content(*pagina).expect("conteúdo");
        for op in conteudo.operations {
            if op.operator == "Tj" {
                if let Some(lopdf::Object::String(b, _)) = op.operands.first() {
                    texto.push_str(&lopdf::Document::decode_text(Some("WinAnsiEncoding"), b));
                    texto.push('\n');
                }
            }
        }
    }
    (paginas.len(), texto)
}

/// Nomes das fontes da página (o `/Font` vem por referência).
fn fontes(doc: &lopdf::Document, pagina: lopdf::ObjectId) -> Vec<String> {
    let dict = |o: &lopdf::Object| match o {
        lopdf::Object::Reference(id) => doc.get_dictionary(*id).unwrap().clone(),
        o => o.as_dict().unwrap().clone(),
    };
    let pagina = doc.get_dictionary(pagina).unwrap();
    let recursos = dict(pagina.get(b"Resources").unwrap());
    let mut nomes: Vec<String> = dict(recursos.get(b"Font").unwrap())
        .iter()
        .map(|(_, f)| {
            let f = dict(f);
            String::from_utf8_lossy(f.get(b"BaseFont").unwrap().as_name().unwrap()).into_owned()
        })
        .collect();
    nomes.sort();
    nomes
}

fn sem_espacos(s: &str) -> String {
    s.split_whitespace().collect()
}

fn contem(texto: &str, trecho: &str) -> bool {
    sem_espacos(texto).contains(&sem_espacos(trecho))
}

#[test]
fn gera_uma_pagina_a4_so_com_as_fontes_padrao() {
    let bytes = pdf(&Nota::default(), DanfseBuilder::new());
    assert!(bytes.starts_with(b"%PDF-"));
    let doc = lopdf::Document::load_mem(&bytes).unwrap();
    let paginas = doc.get_pages();
    assert_eq!(paginas.len(), 1);
    let pagina = *paginas.values().next().unwrap();
    assert_eq!(fontes(&doc, pagina), ["Helvetica", "Helvetica-Bold"]);
    let midia = doc
        .get_object(pagina)
        .unwrap()
        .as_dict()
        .unwrap()
        .get(b"MediaBox")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_float().unwrap_or_else(|_| v.as_i64().unwrap() as f32))
        .collect::<Vec<_>>();
    assert!(
        (midia[2] - 595.28).abs() < 0.5 && (midia[3] - 841.89).abs() < 0.5,
        "{midia:?}"
    );
}

#[test]
fn imprime_os_campos_principais_formatados() {
    let (_, t) = texto(&pdf(&Nota::default(), DanfseBuilder::new()));
    for trecho in [
        "DANFSe v2.0",
        "Documento Auxiliar da NFS-e",
        "Município: São Paulo - SP",
        "3550308121234567800019500000000000012612123456789 0",
        "07/12/2026 10:57:34",
        "12.345.678/0001-95",
        "PRESTADOR FICTICIO LTDA",
        "TOMADOR FICTICIO LTDA",
        "98.765.432/0001-10",
        "Rio de Janeiro / RJ",
        "3304557 / 20.040-002",
        "(21) 3333-4444",
        "01.07.01",
        "1.1501.30.00",
        "São Paulo / SP / BR",
        "Manutencao de equipamento de informatica",
        "3 - Optante - ME/EPP",
        "Operação Tributável",
        "5,00",
        "R$ 75,00",
        "NFS-e Regular",
        "Federais: R$ 10,00; Estaduais: R$ 0,00; Municipais: R$ 75,00;",
    ] {
        assert!(contem(&t, trecho), "faltou {trecho:?} em:\n{t}");
    }
}

#[test]
fn valor_do_servico_vem_da_dps_e_o_liquido_da_nfse() {
    let n = Nota {
        v_serv: "2000.00",
        v_liq: "1900.00",
        ..Default::default()
    };
    let doc = apresentar(&ler(&xml(&n)).unwrap(), SituacaoDanfse::Valida);
    assert_eq!(doc.totais.valor_servico, "R$ 2.000,00");
    assert_eq!(doc.totais.liquido, "R$ 1.900,00");
    assert_eq!(doc.totais.retencoes, "R$ 75,00");
    assert_eq!(doc.totais.total_ibscbs, "-");
}

#[test]
fn tarja_sem_validade_so_em_homologacao() {
    let tarja = "NFS-e SEM VALIDADE JURÍDICA";
    let (_, homologacao) = texto(&pdf(&Nota::default(), DanfseBuilder::new()));
    assert!(contem(&homologacao, tarja));
    assert!(contem(&homologacao, "Tipo de Ambiente: Homologação"));
    let producao = Nota {
        tp_amb: "1",
        ..Default::default()
    };
    let (_, producao) = texto(&pdf(&producao, DanfseBuilder::new()));
    assert!(!contem(&producao, tarja));
    assert!(contem(&producao, "Tipo de Ambiente: Produção"));
}

#[test]
fn blocos_sem_dados_sao_suprimidos_com_a_mensagem_da_nt() {
    let n = Nota {
        toma: false,
        trib_mun: false,
        ..Default::default()
    };
    let (_, t) = texto(&pdf(&n, DanfseBuilder::new()));
    for msg in [
        "TOMADOR/ADQUIRENTE DA OPERAÇÃO NÃO IDENTIFICADO NA NFS-e",
        "DESTINATÁRIO DA OPERAÇÃO NÃO IDENTIFICADO NA NFS-e",
        "INTERMEDIÁRIO DA OPERAÇÃO NÃO IDENTIFICADO NA NFS-e",
        "TRIBUTAÇÃO MUNICIPAL (ISSQN) - OPERAÇÃO NÃO SUJEITA AO ISSQN",
    ] {
        assert!(contem(&t, msg), "faltou {msg:?}");
    }
    assert!(!t.lines().any(|l| l.trim() == "TOMADOR / ADQUIRENTE"));

    let completo = Nota {
        interm: true,
        ibscbs_producao: Some(true),
        dest: Some("55666777000199"),
        ..Default::default()
    };
    let (_, t) = texto(&pdf(&completo, DanfseBuilder::new()));
    assert!(contem(&t, "INTERMEDIARIO FICTICIO SA"));
    assert!(contem(&t, "DESTINATARIO FICTICIO ME"));
    assert!(contem(&t, "55.666.777/0001-99"));
    assert!(!contem(&t, "NÃO IDENTIFICADO"));
}

#[test]
fn destinatario_igual_ao_tomador_vira_mensagem() {
    let n = Nota {
        ibscbs_producao: Some(true),
        dest: Some("98765432000110"),
        ..Default::default()
    };
    let doc = apresentar(&ler(&xml(&n)).unwrap(), SituacaoDanfse::Valida);
    assert_eq!(
        doc.destinatario.supressao.as_deref(),
        Some("O DESTINATÁRIO É O PRÓPRIO TOMADOR/ADQUIRENTE DA OPERAÇÃO")
    );
}

#[test]
fn ibscbs_le_o_leiaute_de_producao_e_o_da_producao_restrita() {
    for producao in [true, false] {
        let n = Nota {
            ibscbs_producao: Some(producao),
            ..Default::default()
        };
        let doc = apresentar(&ler(&xml(&n)).unwrap(), SituacaoDanfse::Valida);
        assert_eq!(
            doc.ibscbs.cst_class_trib, "000 / 000001",
            "produção = {producao}"
        );
        assert_eq!(
            doc.ibscbs.ind_op_localidade,
            "100301 / 3550308 / São Paulo / SP"
        );
        assert_eq!(doc.ibscbs.aliquotas_ibs, "0,10% / -");
        assert_eq!(doc.ibscbs.total_cbs, "R$ 13,50");
        assert_eq!(doc.ibscbs.exclusoes, "R$ 75,00");
        assert_eq!(doc.totais.total_ibscbs, "R$ 15,00");
        assert_eq!(doc.totais.liquido_ibscbs, "R$ 1.440,00");
        assert_eq!(doc.finalidade, "NFS-e regular");
    }
}

#[test]
fn substituta_mostra_a_chave_substituida_nas_complementares() {
    let n = Nota {
        subst: true,
        inf_comp: "Pedido interno 42".into(),
        ..Default::default()
    };
    let doc = apresentar(&ler(&xml(&n)).unwrap(), SituacaoDanfse::Valida);
    assert!(doc.complementares.starts_with(
        "Inf. Cont.: Pedido interno 42 | NFS-e Subst.: 35503081212345678000195000000000000126119999999991 | Totais"
    ));
}

#[test]
fn marca_dagua_da_situacao_informada() {
    let n = Nota::default();
    let (_, valida) = texto(&pdf(&n, DanfseBuilder::new()));
    assert!(!contem(&valida, "CANCELADA") && !contem(&valida, "SUBSTITUÍDA"));
    let (_, cancelada) = texto(&pdf(
        &n,
        DanfseBuilder::new().situacao(SituacaoDanfse::Cancelada),
    ));
    assert!(contem(&cancelada, "CANCELADA"));
    let (_, substituida) = texto(&pdf(
        &n,
        DanfseBuilder::new().situacao(SituacaoDanfse::Substituida),
    ));
    assert!(contem(&substituida, "SUBSTITUÍDA"));
}

#[test]
fn canhoto_pode_ser_omitido() {
    let n = Nota::default();
    let (_, com) = texto(&pdf(&n, DanfseBuilder::new()));
    assert!(contem(&com, "DATA CIENTIFICAÇÃO:"));
    let (_, sem) = texto(&pdf(&n, DanfseBuilder::new().sem_canhoto()));
    assert!(!contem(&sem, "DATA CIENTIFICAÇÃO:"));
}

#[test]
fn descricao_e_complementares_enormes_cabem_em_uma_pagina() {
    let n = Nota {
        descricao: "servico detalhado ".repeat(80),
        inf_comp: "observacao longa ".repeat(110),
        ..Default::default()
    };
    let (paginas, t) = texto(&pdf(&n, DanfseBuilder::new()));
    assert_eq!(paginas, 1);
    // A linha da Lei 12.741 nunca é cortada.
    assert!(contem(&t, "Municipais: R$ 75,00;"), "{t}");
}

#[test]
fn pis_cofins_proprios_somem_a_partir_de_2027() {
    let em_2026 = apresentar(
        &ler(&xml(&Nota::default())).unwrap(),
        SituacaoDanfse::Valida,
    );
    assert!(em_2026.federal.exibir_pis_cofins);
    let n = Nota {
        d_compet: "2027-01-04",
        ..Default::default()
    };
    let em_2027 = apresentar(&ler(&xml(&n)).unwrap(), SituacaoDanfse::Valida);
    assert!(!em_2027.federal.exibir_pis_cofins);
}

#[test]
fn recusa_o_que_nao_e_nfse_autorizada() {
    let casos = [
        ("".to_string(), "vazio"),
        ("<DPS><infDPS/></DPS>".to_string(), "<DPS>"),
        ("<nfeProc><NFe/></nfeProc>".to_string(), "<nfeProc>"),
        (
            "<!DOCTYPE NFSe [<!ENTITY x \"y\">]><NFSe><infNFSe Id=\"NFS1\"/></NFSe>".to_string(),
            "DOCTYPE",
        ),
        ("<NFSe><infNFSe></infNFSe></NFSe>".to_string(), "Id"),
        (
            "<NFSe><infNFSe Id=\"NFS1\"><nNFSe>1</infNFSe>".to_string(),
            "",
        ),
        ("C:/nao/existe/nfse.xml".to_string(), "nfse.xml"),
    ];
    for (entrada, trecho) in casos {
        let erro = DanfseBuilder::new()
            .xml(entrada.clone())
            .gerar_pdf()
            .expect_err(&entrada)
            .to_string();
        assert!(erro.contains(trecho), "{entrada:?} → {erro}");
    }
    let erro = DanfseBuilder::new().gerar_pdf().unwrap_err().to_string();
    assert!(erro.contains("XML não informado"), "{erro}");
    let grande = format!("<NFSe>{}</NFSe>", " ".repeat(xml::TAMANHO_MAXIMO));
    assert!(DanfseBuilder::new()
        .xml(grande)
        .gerar_pdf()
        .unwrap_err()
        .to_string()
        .contains("5 MiB"));
}

#[tokio::test]
async fn base64_e_arquivo_entregam_o_mesmo_pdf() {
    let pasta = std::env::temp_dir().join(format!("dfe-danfse-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let entrada = pasta.join("nfse.xml");
    std::fs::write(&entrada, format!("\u{feff}{}", xml(&Nota::default()))).unwrap();
    let saida = pasta.join("danfse.pdf");

    let b64 = DanfseBuilder::new()
        .xml(entrada.to_string_lossy())
        .build()
        .await
        .unwrap();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .unwrap();
    let caminho = DanfseBuilder::new()
        .xml(entrada.to_string_lossy())
        .as_file(saida.to_string_lossy())
        .build()
        .await
        .unwrap();
    assert_eq!(caminho, saida.to_string_lossy());
    let arquivo = std::fs::read(&saida).unwrap();
    let _ = std::fs::remove_dir_all(&pasta);

    // Datas e IDs do PDF mudam a cada geração; o conteúdo da página não.
    assert_eq!(texto(&bytes), texto(&arquivo));
    assert!(contem(&texto(&arquivo).1, "PRESTADOR FICTICIO LTDA"));
}

#[test]
fn qr_code_aponta_para_a_consulta_publica_com_a_chave() {
    let doc = apresentar(
        &ler(&xml(&Nota::default())).unwrap(),
        SituacaoDanfse::Valida,
    );
    assert_eq!(doc.chave, &ID[3..]);
    assert_eq!(
        doc.qr_code,
        format!(
            "https://www.nfse.gov.br/ConsultaPublica/?tpc=1&chave={}",
            &ID[3..]
        )
    );
}
