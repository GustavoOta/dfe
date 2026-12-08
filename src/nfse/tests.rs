//! Assinatura e cliente REST da NFS-e, offline: PFX sintético de `tests/fixtures/cert/` e
//! transporte simulado (`cliente::testes::Falso`).

use super::cliente::testes::{falha, http};
use super::cliente::{compactar, descompactar, Falha};
use super::*;
use crate::error::DfeError;
use crate::interno::cert::DigestValue;
use chrono::{DateTime, NaiveDate};
use rust_decimal::Decimal;

const SENHA: &str = "senha-teste-dfe";

fn pfx() -> String {
    format!(
        "{}/tests/fixtures/cert/sintetico_aes.pfx",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn dps(ambiente: Ambiente, descricao: &str) -> DpsGerada {
    montar_dps(ambiente, descricao).gerar_dps().unwrap()
}

fn montar_dps(ambiente: Ambiente, descricao: &str) -> NfseBuilder {
    NfseBuilder::new()
        .ambiente(ambiente)
        .identificacao(IdentificacaoDps {
            municipio_emissao: "3529906".into(),
            serie: 42,
            numero: 7,
            emitida_em: DateTime::parse_from_rfc3339("2026-11-23T09:30:00-03:00").unwrap(),
            competencia: NaiveDate::from_ymd_opt(2026, 11, 23).unwrap(),
            versao_aplicativo: "dfe-teste".into(),
        })
        .prestador(Prestador {
            documento: Documento::Cnpj("12345678000195".into()),
            inscricao_municipal: None,
            regime: RegimeTributario::SimplesNacional,
        })
        .tomador(Tomador {
            documento: Documento::Cpf("52998224725".into()),
            nome: "Tomador & Cia".into(),
        })
        .servico(Servico {
            municipio_prestacao: "3529906".into(),
            codigo_tributacao_nacional: "010701".into(),
            codigo_tributacao_municipal: None,
            codigo_nbs: Some("115032000".into()),
            descricao: descricao.into(),
            valor: Decimal::new(12345, 2),
        })
        .tributacao(Tributacao {
            total: TotalTributos::PercentualSimplesNacional(Decimal::new(675, 2)),
        })
}

fn manutencao() -> Servico {
    Servico {
        municipio_prestacao: "3529906".into(),
        codigo_tributacao_nacional: "140101".into(),
        codigo_tributacao_municipal: None,
        codigo_nbs: Some("120013110".into()),
        descricao: "Manutenção de veículo".into(),
        valor: Decimal::ONE,
    }
}

fn ibs_cbs_manutencao() -> TributacaoIbsCbs {
    TributacaoIbsCbs {
        codigo_indicador_operacao: Some("050101".into()),
        cst: "000".into(),
        codigo_classificacao_tributaria: "000001".into(),
        consumo_pessoal: Some(false),
    }
}

#[tokio::test]
async fn ibs_cbs_da_dps_assinada_valida_no_xsd_dos_dois_ambientes() {
    for ambiente in [Ambiente::Producao, Ambiente::ProducaoRestrita] {
        let gerada = montar_dps(ambiente, "Serviço de manutenção")
            .servico(manutencao())
            .ibs_cbs(ibs_cbs_manutencao())
            .gerar_dps()
            .unwrap();
        let (c, _) = cliente(ambiente, vec![]);
        let assinada = c.assinar(&gerada).await.unwrap();
        let xml = assinada.xml();
        assert_eq!(tag(xml, "cNBS"), "120013110");
        assert_eq!(tag(xml, "vServ"), "1.00");
        assert!(xml.contains("</valores><IBSCBS>"));
        assert_eq!(xml.matches("<finNFSe>0</finNFSe>").count(), 1);
        assert_eq!(xml.matches("<indDest>0</indDest>").count(), 1);
        let grupo = tag(xml, "IBSCBS");
        assert_eq!(tag(grupo, "indFinal"), "0");
        assert_eq!(tag(grupo, "cIndOp"), "050101");
        let trib = tag(grupo, "trib");
        let classificacao = "<CST>000</CST><cClassTrib>000001</cClassTrib>";
        match ambiente {
            Ambiente::Producao => {
                assert_eq!(tag(grupo, "finNFSe"), "0");
                assert_eq!(tag(grupo, "indDest"), "0");
                assert_eq!(tag(trib, "gIBSCBS"), classificacao);
            }
            Ambiente::ProducaoRestrita => assert_eq!(trib, classificacao),
        }
    }
}

#[test]
fn ibs_cbs_rejeita_nbs_ausente_e_codigos_invalidos() {
    let mut sem_nbs = manutencao();
    sem_nbs.codigo_nbs = None;
    for (servico, ibs_cbs, campo) in [
        (sem_nbs, ibs_cbs_manutencao(), "cNBS"),
        (
            manutencao(),
            TributacaoIbsCbs {
                codigo_indicador_operacao: Some("50101".into()),
                ..ibs_cbs_manutencao()
            },
            "cIndOp",
        ),
        (
            manutencao(),
            TributacaoIbsCbs {
                cst: "20A".into(),
                ..ibs_cbs_manutencao()
            },
            "CST",
        ),
        (
            manutencao(),
            TributacaoIbsCbs {
                codigo_classificacao_tributaria: "20001".into(),
                ..ibs_cbs_manutencao()
            },
            "cClassTrib",
        ),
        (
            manutencao(),
            TributacaoIbsCbs {
                codigo_classificacao_tributaria: "200001".into(),
                ..ibs_cbs_manutencao()
            },
            "E0959",
        ),
    ] {
        let erro = montar_dps(Ambiente::ProducaoRestrita, "Serviço de manutenção")
            .servico(servico)
            .ibs_cbs(ibs_cbs)
            .gerar_dps()
            .unwrap_err();
        assert!(matches!(erro, DfeError::Validacao(msg) if msg.contains(campo)));
    }
}

#[tokio::test]
async fn ibs_cbs_sem_cindop_quando_nao_aplicavel_no_leiaute_novo() {
    let ibs_cbs = TributacaoIbsCbs {
        codigo_indicador_operacao: None,
        cst: "410".into(),
        codigo_classificacao_tributaria: "410001".into(),
        consumo_pessoal: None,
    };
    let ambiente = Ambiente::ProducaoRestrita;
    let dps = montar_dps(ambiente, "Serviço")
        .ibs_cbs(ibs_cbs.clone())
        .gerar_dps()
        .unwrap();
    let (c, _) = cliente(ambiente, vec![]);
    let assinada = c.assinar(&dps).await.unwrap();
    let grupo = tag(assinada.xml(), "IBSCBS");
    assert!(!grupo.contains("<cIndOp>"));
    assert!(!grupo.contains("<indFinal>"));
    assert_eq!(tag(grupo, "cClassTrib"), "410001");
    let erro = montar_dps(Ambiente::Producao, "Serviço")
        .ibs_cbs(ibs_cbs)
        .gerar_dps()
        .unwrap_err();
    assert!(matches!(erro, DfeError::Validacao(msg) if msg.contains("cIndOp")));
}

/// Chave sintética do prestador de `montar_dps` (Miracatu, CNPJ 12345678000195), com DV
/// calculado à parte: cLocEmi 3529906 · ambGer 2 · tpInsc 2 · CNPJ · nNFSe 3 · 2611 · cNum.
const CHAVE_SUBSTITUIDA: &str = "35299062212345678000195000000000000326111234567899";

fn substituicao(motivo: MotivoSubstituicao, descricao: Option<&str>) -> Substituicao {
    Substituicao {
        chave_substituida: CHAVE_SUBSTITUIDA.into(),
        motivo,
        descricao: descricao.map(Into::into),
    }
}

fn erro_substituicao(ambiente: Ambiente, subst: Substituicao) -> String {
    match montar_dps(ambiente, "Suporte técnico")
        .substituicao(subst)
        .gerar_dps()
    {
        Err(DfeError::Validacao(msg)) => msg,
        outro => panic!("esperava Validacao, veio {outro:?}"),
    }
}

#[tokio::test]
async fn substituicao_sai_apos_cloc_emi_e_valida_no_xsd_dos_dois_ambientes() {
    for ambiente in [Ambiente::Producao, Ambiente::ProducaoRestrita] {
        for (motivo, codigo, descricao) in [
            (MotivoSubstituicao::RejeicaoPeloTomador, "05", None),
            (
                MotivoSubstituicao::Outros,
                "99",
                Some("  Valor do serviço digitado errado  "),
            ),
        ] {
            let gerada = montar_dps(ambiente, "Suporte técnico")
                .substituicao(substituicao(motivo, descricao))
                .gerar_dps()
                .unwrap();
            let (c, _) = cliente(ambiente, vec![]);
            let xml = c
                .assinar(&gerada)
                .await
                .unwrap_or_else(|e| panic!("{ambiente:?} {codigo}: {e}"))
                .xml()
                .to_string();

            let esperado = format!(
                "<cLocEmi>3529906</cLocEmi><subst><chSubstda>{CHAVE_SUBSTITUIDA}</chSubstda>\
                 <cMotivo>{codigo}</cMotivo>{}</subst><prest>",
                descricao
                    .map(|d| format!("<xMotivo>{}</xMotivo>", d.trim()))
                    .unwrap_or_default()
            );
            assert!(xml.contains(&esperado), "{ambiente:?} {codigo}: {xml}");
        }
    }
}

#[tokio::test]
async fn substituicao_aceita_cnpj_alfanumerico_em_producao_restrita() {
    let chave = "35299062212ABC345000188000000000000326111234567898";
    let gerada = montar_dps(Ambiente::ProducaoRestrita, "Suporte técnico")
        .prestador(Prestador {
            documento: Documento::Cnpj("12ABC345000188".into()),
            inscricao_municipal: None,
            regime: RegimeTributario::SimplesNacional,
        })
        .substituicao(Substituicao {
            chave_substituida: chave.into(),
            motivo: MotivoSubstituicao::RejeicaoPeloTomador,
            descricao: None,
        })
        .gerar_dps()
        .unwrap();
    let (c, _) = cliente(Ambiente::ProducaoRestrita, vec![]);
    let xml = c.assinar(&gerada).await.unwrap().xml().to_string();
    assert_eq!(tag(&xml, "chSubstda"), chave);
}

/// Chave sintética no formato da SEFIN 1.8.0 da produção restrita: código numérico com letras,
/// DV pelo módulo 11 (ASCII − 48), o mesmo algoritmo do CNPJ alfanumérico.
fn chave_codigo_alfanumerico() -> String {
    let sem_dv = "3529906221234567800019500000000000012612000ABCDEF";
    let dv = crate::interno::chave_acesso::ChaveAcesso::gerar_dv(sem_dv).unwrap();
    format!("{sem_dv}{dv}")
}

#[test]
fn versao_do_leiaute_por_ambiente() {
    assert_eq!(Ambiente::Producao.versao_leiaute(), "1.01");
    assert_eq!(Ambiente::ProducaoRestrita.versao_leiaute(), "1.02");
    for ambiente in [Ambiente::Producao, Ambiente::ProducaoRestrita] {
        let raiz = format!(
            "<DPS xmlns=\"http://www.sped.fazenda.gov.br/nfse\" versao=\"{}\">",
            ambiente.versao_leiaute()
        );
        assert!(
            dps(ambiente, "Suporte técnico").xml().contains(&raiz),
            "{ambiente:?}"
        );
    }
}

#[tokio::test]
async fn substituicao_de_chave_com_codigo_alfanumerico_so_em_producao_restrita() {
    let chave = chave_codigo_alfanumerico();
    let com = || Substituicao {
        chave_substituida: chave.clone(),
        ..substituicao(MotivoSubstituicao::RejeicaoPeloTomador, None)
    };
    let gerada = montar_dps(Ambiente::ProducaoRestrita, "Suporte técnico")
        .substituicao(com())
        .gerar_dps()
        .unwrap();
    let (c, _) = cliente(Ambiente::ProducaoRestrita, vec![]);
    let xml = c.assinar(&gerada).await.unwrap().xml().to_string();
    assert_eq!(tag(&xml, "chSubstda"), chave);
    assert!(erro_substituicao(Ambiente::Producao, com()).contains("chSubstda"));
    // DV continua conferido com letras no código.
    let mut errada = chave.clone();
    errada.replace_range(49..50, if chave.ends_with('0') { "1" } else { "0" });
    assert!(erro_substituicao(
        Ambiente::ProducaoRestrita,
        Substituicao {
            chave_substituida: errada,
            ..com()
        }
    )
    .contains("dígito verificador"));
}

#[tokio::test]
async fn cancelamento_de_chave_com_codigo_alfanumerico_assina_na_versao_do_ambiente() {
    let chave = chave_codigo_alfanumerico();
    let (c, _) = cliente(Ambiente::ProducaoRestrita, vec![]);
    let pedido = PedidoCancelamento {
        chave_acesso: chave.clone(),
        ..pedido_cancelamento()
    };
    let assinado = c.assinar_cancelamento(&pedido).await.unwrap();
    assert!(assinado
        .xml()
        .contains("<pedRegEvento xmlns=\"http://www.sped.fazenda.gov.br/nfse\" versao=\"1.02\">"));
    assert_eq!(assinado.id(), format!("PRE{chave}101101"));
    let reaberto = PedidoCancelamentoAssinado::from_xml(assinado.xml()).unwrap();
    assert_eq!(reaberto.chave_acesso(), chave);

    // Produção: leiaute 1.01, que não conhece a chave alfanumérica no código.
    let (c, _) = cliente(Ambiente::Producao, vec![]);
    let producao = c
        .assinar_cancelamento(&PedidoCancelamento {
            ambiente: Ambiente::Producao,
            ..pedido.clone()
        })
        .await;
    assert!(
        matches!(producao, Err(DfeError::Validacao(_))),
        "{producao:?}"
    );
    let numerica = c
        .assinar_cancelamento(&PedidoCancelamento {
            ambiente: Ambiente::Producao,
            ..pedido_cancelamento()
        })
        .await
        .unwrap();
    assert!(numerica.xml().contains("versao=\"1.01\">"));
}

#[test]
fn substituicao_recusa_chave_de_outro_emitente_ou_com_dv_errado() {
    let trocar = |pos: usize, c: char| {
        let mut chave = CHAVE_SUBSTITUIDA.to_string();
        chave.replace_range(pos..pos + 1, &c.to_string());
        chave
    };
    let ambiente = Ambiente::Producao;
    let com = |chave: String| Substituicao {
        chave_substituida: chave,
        ..substituicao(MotivoSubstituicao::RejeicaoPeloTomador, None)
    };

    // Município (posição 1–7), tipo de inscrição (9) e CNPJ (10–23) diferentes do Id da DPS.
    for chave in [trocar(6, '7'), trocar(8, '1'), trocar(20, '9')] {
        assert!(erro_substituicao(ambiente, com(chave)).contains("mesmo município e prestador"));
    }
    // Último dígito do cNum alterado: só o DV denuncia.
    assert!(erro_substituicao(ambiente, com(trocar(48, '0'))).contains("dígito verificador"));
    assert!(erro_substituicao(ambiente, com(trocar(49, '0'))).contains("dígito verificador"));
    // Tamanho, letra fora da inscrição e caractere não ASCII.
    for chave in [
        CHAVE_SUBSTITUIDA[..49].to_string(),
        format!("{CHAVE_SUBSTITUIDA}1"),
        trocar(30, 'A'),
        trocar(7, 'X'),
        trocar(40, 'é'),
    ] {
        assert!(
            erro_substituicao(ambiente, com(chave.clone())).contains("chSubstda"),
            "{chave}"
        );
    }
}

#[test]
fn substituicao_recusa_cnpj_alfanumerico_em_producao() {
    let erro = montar_dps(Ambiente::Producao, "Suporte técnico")
        .prestador(Prestador {
            documento: Documento::Cnpj("12ABC345000188".into()),
            inscricao_municipal: None,
            regime: RegimeTributario::SimplesNacional,
        })
        .substituicao(Substituicao {
            chave_substituida: "35299062212ABC345000188000000000000326111234567898".into(),
            motivo: MotivoSubstituicao::RejeicaoPeloTomador,
            descricao: None,
        })
        .gerar_dps()
        .unwrap_err();
    assert!(matches!(erro, DfeError::Validacao(msg) if msg.contains("CNPJ")));
}

#[test]
fn substituicao_exige_descricao_no_motivo_outros_e_confere_o_tamanho() {
    let ambiente = Ambiente::ProducaoRestrita;
    assert!(
        erro_substituicao(ambiente, substituicao(MotivoSubstituicao::Outros, None))
            .contains("E0078")
    );
    for curta in ["Erro digitado", "   Erro digit.   "] {
        assert!(erro_substituicao(
            ambiente,
            substituicao(MotivoSubstituicao::Outros, Some(curta))
        )
        .contains("15 a 255"));
    }
    let longa = "x".repeat(256);
    assert!(erro_substituicao(
        ambiente,
        substituicao(MotivoSubstituicao::RejeicaoPeloTomador, Some(&longa))
    )
    .contains("xMotivo"));

    // Os demais motivos dispensam a descrição; com 15 caracteres exatos ela passa.
    for motivo in [
        MotivoSubstituicao::DesenquadramentoSimplesNacional,
        MotivoSubstituicao::EnquadramentoSimplesNacional,
        MotivoSubstituicao::InclusaoImunidadeIsencao,
        MotivoSubstituicao::ExclusaoImunidadeIsencao,
        MotivoSubstituicao::RejeicaoPeloTomador,
    ] {
        montar_dps(ambiente, "Suporte técnico")
            .substituicao(substituicao(motivo, None))
            .gerar_dps()
            .unwrap();
    }
    montar_dps(ambiente, "Suporte técnico")
        .substituicao(substituicao(
            MotivoSubstituicao::Outros,
            Some("Erro na emissão"),
        ))
        .gerar_dps()
        .unwrap();
}

#[test]
fn dps_sem_substituicao_nao_leva_o_grupo() {
    for ambiente in [Ambiente::Producao, Ambiente::ProducaoRestrita] {
        assert!(!dps(ambiente, "Suporte técnico").xml().contains("<subst>"));
    }
}

fn cliente(
    ambiente: Ambiente,
    respostas: Vec<std::result::Result<cliente::RespostaHttp, Falha>>,
) -> (NfseClient, std::sync::Arc<cliente::testes::Falso>) {
    NfseClient::com_respostas(ambiente, &pfx(), SENHA, respostas)
}

async fn assinada(ambiente: Ambiente) -> DpsAssinada {
    let (c, _) = cliente(ambiente, vec![]);
    c.assinar(&dps(ambiente, "Suporte técnico")).await.unwrap()
}

fn chave() -> String {
    format!("3529906{}", "1".repeat(43))
}

/// `<infDPS>` com o namespace herdado — o que o C14N da SEFIN digere.
fn inf_canonico(xml: &str) -> String {
    let ini = xml.find("<infDPS ").unwrap();
    let fim = xml.find("</infDPS>").unwrap() + "</infDPS>".len();
    xml[ini..fim].replacen(
        "<infDPS ",
        "<infDPS xmlns=\"http://www.sped.fazenda.gov.br/nfse\" ",
        1,
    )
}

fn tag<'a>(xml: &'a str, nome: &str) -> &'a str {
    let ini = xml.find(&format!("<{nome}>")).unwrap() + nome.len() + 2;
    let fim = xml[ini..].find(&format!("</{nome}>")).unwrap() + ini;
    &xml[ini..fim]
}

// ── Assinatura ───────────────────────────────────────────────────────────────

#[tokio::test]
async fn assina_no_perfil_do_manual_e_valida_no_xsd_dos_dois_ambientes() {
    for ambiente in [Ambiente::Producao, Ambiente::ProducaoRestrita] {
        let (c, _) = cliente(ambiente, vec![]);
        let gerada = dps(ambiente, "Suporte técnico");
        let a = c
            .assinar(&gerada)
            .await
            .unwrap_or_else(|e| panic!("{ambiente:?}: {e}"));
        assert_eq!(a.id(), gerada.id());
        assert_eq!(a.ambiente(), ambiente);

        let xml = a.xml();
        let sig = xml
            .find("<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\">")
            .unwrap();
        assert_eq!(
            sig,
            xml.find("</infDPS>").unwrap() + "</infDPS>".len(),
            "Signature logo após o infDPS"
        );
        assert!(xml.ends_with("</Signature></DPS>"));
        for trecho in [
            format!("<Reference URI=\"#{}\">", a.id()),
            "xmldsig#rsa-sha1".into(),
            "xmldsig#sha1".into(),
            "xmldsig#enveloped-signature".into(),
            "REC-xml-c14n-20010315".into(),
        ] {
            assert!(xml.contains(&trecho), "{ambiente:?}: falta {trecho}");
        }
        assert_eq!(
            tag(xml, "DigestValue"),
            DigestValue::sha1(&inf_canonico(xml)).unwrap()
        );
        assert!(
            !xml.contains('\n') && !xml.contains("> <"),
            "sem formatação entre tags"
        );
    }
}

#[tokio::test]
async fn dps_assinada_e_deterministica() {
    // RSA-SHA1 PKCS#1 v1.5 é determinístico: mesmo PFX + mesma DPS = mesmo XML, no CAPI e no
    // OpenSSL. O snapshot trava a montagem; foi conferido à parte com lxml (C14N + SHA-1) e
    // `openssl dgst -sha1 -verify` (ver CHANGELOG).
    let a = assinada(Ambiente::ProducaoRestrita).await;
    insta::assert_snapshot!(a.xml());
}

#[tokio::test]
async fn texto_com_aspas_e_crlf_sai_canonico() {
    let (c, _) = cliente(Ambiente::ProducaoRestrita, vec![]);
    let a = c
        .assinar(&dps(
            Ambiente::ProducaoRestrita,
            "Troca \"rápida\" d'água & <filtro>\r\nlinha 2\rlinha 3",
        ))
        .await
        .unwrap();
    assert!(a.xml().contains(
        "<xDescServ>Troca \"rápida\" d'água &amp; &lt;filtro&gt;\nlinha 2\nlinha 3</xDescServ>"
    ));
    assert!(!a.xml().contains("&quot;") && !a.xml().contains("&apos;") && !a.xml().contains('\r'));
    assert_eq!(
        tag(a.xml(), "DigestValue"),
        DigestValue::sha1(&inf_canonico(a.xml())).unwrap()
    );
}

#[tokio::test]
async fn from_xml_reabre_a_dps_guardada() {
    for ambiente in [Ambiente::Producao, Ambiente::ProducaoRestrita] {
        let a = assinada(ambiente).await;
        let b = DpsAssinada::from_xml(a.xml()).unwrap();
        assert_eq!(
            (b.ambiente(), b.id(), b.xml()),
            (a.ambiente(), a.id(), a.xml())
        );
    }
}

#[tokio::test]
async fn from_xml_recusa_dps_alterada_sem_assinatura_ou_fora_do_padrao() {
    let a = assinada(Ambiente::ProducaoRestrita).await;
    let alterada = a
        .xml()
        .replace("<vServ>123.45</vServ>", "<vServ>123.46</vServ>");
    assert!(
        matches!(DpsAssinada::from_xml(&alterada), Err(DfeError::Assinatura(m)) if m.contains("alterado"))
    );

    let gerada = dps(Ambiente::ProducaoRestrita, "Suporte");
    assert!(
        matches!(DpsAssinada::from_xml(gerada.xml()), Err(DfeError::Assinatura(m)) if m.contains("assinatura ausente"))
    );

    let outra_uri = a
        .xml()
        .replace(&format!("URI=\"#{}\"", a.id()), "URI=\"#outro\"");
    assert!(matches!(
        DpsAssinada::from_xml(&outra_uri),
        Err(DfeError::Assinatura(_))
    ));

    let prefixada = a.xml().replace("<DPS xmlns=", "<n:DPS xmlns:n=");
    assert!(matches!(
        DpsAssinada::from_xml(&prefixada),
        Err(DfeError::Assinatura(_))
    ));
}

#[tokio::test]
async fn recusa_ambiente_trocado_ao_assinar_e_ao_transmitir() {
    let (c, falso) = cliente(Ambiente::Producao, vec![]);
    let erro = c
        .assinar(&dps(Ambiente::ProducaoRestrita, "x"))
        .await
        .unwrap_err();
    assert!(matches!(erro, DfeError::Validacao(m) if m.contains("ProducaoRestrita")));

    let restrita = assinada(Ambiente::ProducaoRestrita).await;
    assert!(matches!(
        c.transmitir(&restrita).await,
        Err(ErroEnvio::Local(DfeError::Validacao(_)))
    ));
    assert!(
        falso.pedidos.lock().unwrap().is_empty(),
        "nada pode ter sido enviado"
    );
}

#[tokio::test]
async fn senha_errada_nao_assina() {
    let c = NfseClient::builder()
        .ambiente(Ambiente::ProducaoRestrita)
        .cert(pfx(), "errada")
        .build()
        .unwrap();
    let erro = c
        .assinar(&dps(Ambiente::ProducaoRestrita, "x"))
        .await
        .unwrap_err();
    assert!(
        matches!(erro, DfeError::Assinatura(_) | DfeError::Certificado(_)),
        "{erro:?}"
    );
}

#[test]
fn builder_do_cliente_exige_ambiente_e_certificado() {
    assert!(matches!(
        NfseClient::builder().cert("a.pfx", "s").build(),
        Err(DfeError::Configuracao(_))
    ));
    assert!(matches!(
        NfseClient::builder()
            .ambiente(Ambiente::ProducaoRestrita)
            .build(),
        Err(DfeError::Configuracao(_))
    ));
    assert!(matches!(
        NfseClient::builder()
            .ambiente(Ambiente::ProducaoRestrita)
            .cert(" ", "s")
            .build(),
        Err(DfeError::Configuracao(_))
    ));
}

// ── Transmissão ──────────────────────────────────────────────────────────────

#[tokio::test]
async fn autorizada_devolve_chave_xml_e_alertas() {
    let a = assinada(Ambiente::ProducaoRestrita).await;
    let nfse = format!(
        "<NFSe xmlns=\"http://www.sped.fazenda.gov.br/nfse\"><chave>{}</chave></NFSe>",
        chave()
    );
    let corpo = serde_json::json!({
        "tipoAmbiente": 2,
        "versaoAplicativo": "SefinNacional_1.0",
        "dataHoraProcessamento": "2026-11-23T09:31:00-03:00",
        "idDps": a.id(),
        "chaveAcesso": chave(),
        "nfseXmlGZipB64": compactar(&nfse).unwrap(),
        "alertas": [{ "codigo": "A0001", "descricao": "Alerta de teste" }]
    });
    let (c, falso) = cliente(
        Ambiente::ProducaoRestrita,
        vec![http(201, &corpo.to_string())],
    );

    let ResultadoEmissao::Autorizada(r) = c.transmitir(&a).await.unwrap() else {
        panic!("esperava autorizada")
    };
    assert_eq!(
        (r.chave_acesso.as_str(), r.id_dps.as_str(), r.xml.as_str()),
        (chave().as_str(), a.id(), nfse.as_str())
    );
    assert_eq!(r.alertas[0].codigo.as_deref(), Some("A0001"));
    assert_eq!(
        r.data_hora_processamento.as_deref(),
        Some("2026-11-23T09:31:00-03:00")
    );

    let pedidos = falso.pedidos.lock().unwrap();
    assert!(pedidos[0].post);
    assert_eq!(
        pedidos[0].url,
        "https://sefin.producaorestrita.nfse.gov.br/SefinNacional/nfse"
    );
    let corpo: serde_json::Value =
        serde_json::from_str(pedidos[0].corpo.as_deref().unwrap()).unwrap();
    assert_eq!(corpo.as_object().unwrap().len(), 1);
    assert_eq!(
        descompactar(corpo["dpsXmlGZipB64"].as_str().unwrap()).unwrap(),
        a.xml()
    );
}

#[tokio::test]
async fn producao_usa_a_url_de_producao() {
    let a = assinada(Ambiente::Producao).await;
    let (c, falso) = cliente(Ambiente::Producao, vec![http(500, "")]);
    let _ = c.transmitir(&a).await;
    assert_eq!(
        falso.pedidos.lock().unwrap()[0].url,
        "https://sefin.nfse.gov.br/SefinNacional/nfse"
    );
}

#[tokio::test]
async fn rejeitada_le_as_mensagens_nas_duas_grafias() {
    let a = assinada(Ambiente::ProducaoRestrita).await;
    let maiuscula = r#"{"idDPS":"X","erros":[{"Codigo":"E0014","Descricao":"DPS já utilizada","Complemento":null}]}"#;
    let minuscula = r#"{"erros":[{"codigo":"E0714","descricao":"Assinatura inválida","complemento":"digest"}]}"#;
    let singular = r#"{"erro":{"Codigo":1234,"Descricao":"Erro"}}"#;
    let (c, _) = cliente(
        Ambiente::ProducaoRestrita,
        vec![
            http(400, maiuscula),
            http(400, minuscula),
            http(422, singular),
        ],
    );

    let ResultadoEmissao::Rejeitada(r) = c.transmitir(&a).await.unwrap() else {
        panic!()
    };
    assert_eq!(r.id_dps, "X");
    assert_eq!(
        r.erros,
        vec![Mensagem {
            codigo: Some("E0014".into()),
            descricao: Some("DPS já utilizada".into()),
            complemento: None,
        }]
    );
    assert_eq!(r.erros[0].to_string(), "E0014 - DPS já utilizada");

    let ResultadoEmissao::Rejeitada(r) = c.transmitir(&a).await.unwrap() else {
        panic!()
    };
    assert_eq!(r.id_dps, a.id(), "sem idDps na resposta, vale o enviado");
    assert_eq!(r.erros[0].complemento.as_deref(), Some("digest"));

    let ResultadoEmissao::Rejeitada(r) = c.transmitir(&a).await.unwrap() else {
        panic!()
    };
    assert_eq!(r.erros[0].codigo.as_deref(), Some("1234"));
}

#[tokio::test]
async fn sem_resposta_conclusiva_e_indeterminado() {
    let a = assinada(Ambiente::ProducaoRestrita).await;
    let (c, _) = cliente(
        Ambiente::ProducaoRestrita,
        vec![
            http(500, r#"{"erros":[{"codigo":"X"}]}"#),
            http(502, "<html>Bad Gateway</html>"),
            http(201, "{}"),
            http(
                201,
                &serde_json::json!({"chaveAcesso": chave(), "nfseXmlGZipB64": "@@"}).to_string(),
            ),
            falha(Falha::Indeterminada("timeout".into())),
        ],
    );
    let mut status = Vec::new();
    for _ in 0..5 {
        match c.transmitir(&a).await {
            Err(ErroEnvio::Indeterminado {
                id_dps,
                status: s,
                motivo,
            }) => {
                assert_eq!(id_dps, a.id());
                status.push((s, motivo));
            }
            outro => panic!("esperava indeterminado, veio {outro:?}"),
        }
    }
    assert_eq!(
        status.iter().map(|(s, _)| *s).collect::<Vec<_>>(),
        vec![Some(500), Some(502), Some(201), Some(201), None]
    );
    assert!(
        status[3].1.contains(&chave()),
        "a chave gerada aparece no motivo: {}",
        status[3].1
    );
}

/// O Swagger oficial do ADN publica as respostas em PascalCase; a SEFIN pode responder igual.
#[tokio::test]
async fn respostas_em_pascal_case_sao_lidas() {
    let a = assinada(Ambiente::ProducaoRestrita).await;
    let nfse = "<NFSe>ok</NFSe>";
    let autorizada = serde_json::json!({
        "TipoAmbiente": "HOMOLOGACAO",
        "IdDps": a.id(),
        "ChaveAcesso": chave(),
        "NfseXmlGZipB64": compactar(nfse).unwrap(),
        "DataHoraProcessamento": "2026-11-23T17:49:21-03:00",
        "Alertas": [{ "Codigo": "A1", "Descricao": "alerta" }],
        "Erros": []
    });
    let rejeitada = r#"{"StatusProcessamento":"REJEICAO","Erros":[{"Codigo":"E0714","Descricao":"Assinatura"}],"Alertas":[]}"#;
    let (c, _) = cliente(
        Ambiente::ProducaoRestrita,
        vec![
            http(201, &autorizada.to_string()),
            http(400, rejeitada),
            http(
                200,
                &serde_json::json!({ "ChaveAcesso": chave() }).to_string(),
            ),
        ],
    );

    let ResultadoEmissao::Autorizada(r) = c.transmitir(&a).await.unwrap() else {
        panic!("esperava autorizada")
    };
    assert_eq!((r.chave_acesso, r.xml.as_str()), (chave(), nfse));
    assert_eq!(r.alertas[0].codigo.as_deref(), Some("A1"));
    assert_eq!(
        r.data_hora_processamento.as_deref(),
        Some("2026-11-23T17:49:21-03:00")
    );

    let ResultadoEmissao::Rejeitada(r) = c.transmitir(&a).await.unwrap() else {
        panic!("esperava rejeitada")
    };
    assert_eq!(r.erros[0].codigo.as_deref(), Some("E0714"));

    assert_eq!(
        c.consultar_dps(a.id()).await.unwrap(),
        ConsultaDps::Encontrada {
            chave_acesso: chave()
        }
    );
}

#[tokio::test]
async fn falha_antes_do_envio_e_local() {
    let a = assinada(Ambiente::ProducaoRestrita).await;
    let (c, _) = cliente(
        Ambiente::ProducaoRestrita,
        vec![falha(Falha::NaoEnviada(DfeError::Webservice(
            "conexão recusada".into(),
        )))],
    );
    assert!(matches!(
        c.transmitir(&a).await,
        Err(ErroEnvio::Local(DfeError::Webservice(_)))
    ));
}

// ── Consultas ────────────────────────────────────────────────────────────────

#[tokio::test]
async fn consulta_dps_encontrada_ausente_e_negada() {
    let a = assinada(Ambiente::ProducaoRestrita).await;
    let (c, falso) = cliente(
        Ambiente::ProducaoRestrita,
        vec![
            http(
                200,
                &serde_json::json!({"idDps": a.id(), "chaveAcesso": chave()}).to_string(),
            ),
            http(404, DPS_INEXISTENTE_SEFIN),
            http(404, "<html>Not Found</html>"),
            http(
                403,
                r#"{"erros":[{"Codigo":"E9999","Descricao":"Certificado não é ator da DPS"}]}"#,
            ),
        ],
    );
    assert_eq!(
        c.consultar_dps(a.id()).await.unwrap(),
        ConsultaDps::Encontrada {
            chave_acesso: chave()
        }
    );
    assert_eq!(
        c.consultar_dps(a.id()).await.unwrap(),
        ConsultaDps::NaoEncontrada
    );
    assert!(matches!(
        c.consultar_dps(a.id()).await,
        Err(DfeError::Webservice(_))
    ));
    let erro = c.consultar_dps(a.id()).await.unwrap_err();
    assert!(
        matches!(&erro, DfeError::Webservice(m) if m.contains("403") && m.contains("E9999")),
        "{erro:?}"
    );

    let pedidos = falso.pedidos.lock().unwrap();
    assert!(!pedidos[0].post);
    assert_eq!(
        pedidos[0].url,
        format!(
            "https://sefin.producaorestrita.nfse.gov.br/SefinNacional/dps/{}",
            &a.id()[3..]
        )
    );
}

/// Corpo literal devolvido pela SEFIN de **produção** em 23-11-2026 a um `GET /dps/{id}` de DPS
/// inexistente (HTTP 404, `application/json`), com A1 de contribuinte. Trava o contrato real:
/// camelCase, `erro` no singular, código E2404.
const DPS_INEXISTENTE_SEFIN: &str = r#"{
  "tipoAmbiente": 0,
  "dataHoraProcessamento": "2026-11-23T18:21:21.6638409-03:00",
  "erro": {
    "codigo": "E2404",
    "descricao": "Não foi gerada uma NFS-e com o identificador de DPS informado"
  }
}"#;

#[tokio::test]
async fn consulta_dps_inexistente_com_a_resposta_real_da_sefin() {
    let a = assinada(Ambiente::Producao).await;
    let (c, falso) = cliente(
        Ambiente::Producao,
        vec![http(404, DPS_INEXISTENTE_SEFIN)],
    );
    assert_eq!(
        c.consultar_dps(a.id()).await.unwrap(),
        ConsultaDps::NaoEncontrada
    );
    assert_eq!(
        falso.pedidos.lock().unwrap()[0].url,
        format!("https://sefin.nfse.gov.br/SefinNacional/dps/{}", &a.id()[3..])
    );
}

#[tokio::test]
async fn consulta_recusa_id_e_chave_fora_do_formato_sem_enviar() {
    let (c, falso) = cliente(Ambiente::ProducaoRestrita, vec![]);
    for id in ["", "DPS123", "../nfse", &format!("DPS{}/", "1".repeat(41))] {
        assert!(
            matches!(c.consultar_dps(id).await, Err(DfeError::Validacao(_))),
            "{id}"
        );
    }
    for chave in ["", "123", &format!("{}/", "1".repeat(49)), &"a".repeat(50)] {
        assert!(
            matches!(c.consultar_nfse(chave).await, Err(DfeError::Validacao(_))),
            "{chave}"
        );
    }
    assert!(falso.pedidos.lock().unwrap().is_empty());
}

#[tokio::test]
async fn consulta_nfse_devolve_o_xml() {
    let nfse = "<NFSe>ok</NFSe>";
    let (c, falso) = cliente(
        Ambiente::Producao,
        vec![
            http(200, &serde_json::json!({"chaveAcesso": chave(), "nfseXmlGZipB64": compactar(nfse).unwrap()}).to_string()),
            http(404, r#"{"erro":{"codigo":"E404","descricao":"NFS-e não encontrada"}}"#),
        ],
    );
    let r = c.consultar_nfse(&chave()).await.unwrap();
    assert_eq!((r.chave_acesso, r.xml.as_str()), (chave(), nfse));
    assert_eq!(
        falso.pedidos.lock().unwrap()[0].url,
        format!("https://sefin.nfse.gov.br/SefinNacional/nfse/{}", chave())
    );
    assert!(
        matches!(c.consultar_nfse(&chave()).await, Err(DfeError::Webservice(m)) if m.contains("E404"))
    );
}

// ── GZip ─────────────────────────────────────────────────────────────────────

#[test]
fn gzip_ida_e_volta_e_limite_da_descompressao() {
    assert_eq!(
        descompactar(&compactar("<a>ç</a>").unwrap()).unwrap(),
        "<a>ç</a>"
    );
    let grande = "0".repeat(9 * 1024 * 1024);
    assert!(
        matches!(descompactar(&compactar(&grande).unwrap()), Err(DfeError::Xml(m)) if m.contains("limite"))
    );
    assert!(matches!(
        descompactar("não é base64"),
        Err(DfeError::Xml(_))
    ));
    assert!(matches!(descompactar("AAAA"), Err(DfeError::Xml(_))));
}

// Cancelamento direto (101101). Chaves, certificado e respostas são sintéticos.

const SEM_EVENTO: &str = r#"{
  "tipoAmbiente": 2,
  "versaoAplicativo": "SefinNacional_1.6.0",
  "dataHoraProcessamento": "2026-12-07T11:00:00-03:00"
}"#;

fn pedido_cancelamento() -> PedidoCancelamento {
    PedidoCancelamento {
        ambiente: Ambiente::ProducaoRestrita,
        chave_acesso: chave(),
        autor: Documento::Cnpj("12345678000195".into()),
        data_hora: DateTime::parse_from_rfc3339("2026-12-07T11:00:00-03:00").unwrap(),
        versao_aplicativo: "dfe-teste".into(),
        motivo: MotivoCancelamento::ServicoNaoPrestado,
        justificativa: "Serviço \"de teste\" & simulação de cancelamento.".into(),
    }
}

async fn evento_simulado(pedido: &PedidoCancelamentoAssinado) -> (String, String) {
    use super::assinatura::{assinar_referencia, NS_NFSE};
    let chave = pedido.chave_acesso();
    let id = format!("EVT{chave}101101001");
    let pedido =
        pedido
            .xml()
            .split_once("?>")
            .unwrap()
            .1
            .replacen(&format!(" xmlns=\"{NS_NFSE}\""), "", 1);
    let inf = format!(
        "<infEvento Id=\"{id}\"><verAplic>SefinNacional_1.6.0</verAplic>\
         <ambGer>2</ambGer><nSeqEvento>1</nSeqEvento><dhProc>2026-12-07T11:00:01-03:00</dhProc>\
         <nDFSe>1</nDFSe>{pedido}</infEvento>"
    );
    let canonico = inf.replacen(
        "<infEvento ",
        &format!("<infEvento xmlns=\"{NS_NFSE}\" "),
        1,
    );
    let assinatura = assinar_referencia(&canonico, &id, &pfx(), SENHA)
        .await
        .unwrap();
    let xml = format!("<evento xmlns=\"{NS_NFSE}\" versao=\"1.01\">{inf}{assinatura}</evento>");
    let json = serde_json::json!({
        "tipoAmbiente": 2,
        "versaoAplicativo": "SefinNacional_1.6.0",
        "dataHoraProcessamento": "2026-12-07T11:00:01-03:00",
        "eventoXmlGZipB64": compactar(&xml).unwrap(),
    })
    .to_string();
    (xml, json)
}

#[tokio::test]
async fn cancelamento_assina_valida_e_reabre_o_mesmo_xml() {
    for (ambiente, autor, autor_xml) in [
        (
            Ambiente::ProducaoRestrita,
            Documento::Cnpj("12345678000195".into()),
            "<CNPJAutor>12345678000195</CNPJAutor>",
        ),
        (
            Ambiente::Producao,
            Documento::Cpf("52998224725".into()),
            "<CPFAutor>52998224725</CPFAutor>",
        ),
    ] {
        let (c, falso) = cliente(ambiente, vec![]);
        let pedido = PedidoCancelamento {
            ambiente,
            autor,
            ..pedido_cancelamento()
        };
        let assinado = c.assinar_cancelamento(&pedido).await.unwrap();
        let xml = assinado.xml();
        assert_eq!(assinado.id(), format!("PRE{}101101", chave()));
        assert!(xml.contains(&format!("<tpAmb>{}</tpAmb>", ambiente.codigo())));
        assert!(xml.contains(autor_xml));
        assert!(xml.contains("<e101101><xDesc>Cancelamento de NFS-e</xDesc><cMotivo>2</cMotivo>"));
        assert!(xml.contains("Serviço \"de teste\" &amp; simulação"));
        assert!(xml.contains("</infPedReg><Signature"));
        let reaberto = PedidoCancelamentoAssinado::from_xml(xml).unwrap();
        assert_eq!(reaberto.ambiente(), ambiente);
        assert_eq!(reaberto.chave_acesso(), chave());
        assert_eq!(reaberto.xml(), xml);
        let alterado = xml.replace("<cMotivo>2</cMotivo>", "<cMotivo>9</cMotivo>");
        assert!(matches!(
            PedidoCancelamentoAssinado::from_xml(&alterado),
            Err(DfeError::Assinatura(_))
        ));
        assert!(falso.pedidos.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn cancelamento_recusa_justificativa_chave_e_ambiente_invalidos_sem_rede() {
    let (c, falso) = cliente(Ambiente::ProducaoRestrita, vec![]);
    let pedido = PedidoCancelamento {
        justificativa: "Curta".into(),
        ..pedido_cancelamento()
    };
    assert!(matches!(
        c.assinar_cancelamento(&pedido).await,
        Err(DfeError::Validacao(_))
    ));
    assert!(matches!(
        c.consultar_cancelamento("../eventos").await,
        Err(DfeError::Validacao(_))
    ));

    let pedido = PedidoCancelamento {
        ambiente: Ambiente::Producao,
        ..pedido_cancelamento()
    };
    assert!(matches!(
        c.assinar_cancelamento(&pedido).await,
        Err(DfeError::Validacao(_))
    ));
    let (prod, _) = cliente(Ambiente::Producao, vec![]);
    let assinado = prod.assinar_cancelamento(&pedido).await.unwrap();
    assert!(matches!(
        c.transmitir_cancelamento(&assinado).await,
        Err(ErroEnvioCancelamento::Local(DfeError::Validacao(_)))
    ));
    assert!(falso.pedidos.lock().unwrap().is_empty());
}

/// Consulta do evento no formato da SEFIN 1.8.0 (produção restrita, 07-12-2026): lista
/// `eventos`, com `arquivoXml` = Base64 do texto Base64 do GZip.
#[tokio::test]
async fn consulta_do_cancelamento_le_a_lista_de_eventos_da_sefin_1_8() {
    use base64::Engine;
    let (assinante, _) = cliente(Ambiente::ProducaoRestrita, vec![]);
    let pedido = assinante
        .assinar_cancelamento(&pedido_cancelamento())
        .await
        .unwrap();
    let (xml, _) = evento_simulado(&pedido).await;
    let b64 = base64::engine::general_purpose::STANDARD;
    let lista = |arquivo: String, tipo: serde_json::Value| {
        serde_json::json!({
            "dataHoraProcessamento": "2026-12-07T22:08:35-03:00",
            "eventos": [{
                "arquivoXml": arquivo,
                "chaveAcesso": chave(),
                "dataHoraRecebimento": "2026-12-07T22:08:14.76",
                "numeroPedidoRegistroEvento": 1,
                "tipoEvento": tipo,
            }],
            "tipoAmbiente": 2,
            "versaoAplicativo": "SefinNacional_1.8.0",
        })
        .to_string()
    };
    let duas_camadas = b64.encode(compactar(&xml).unwrap());
    let (c, _) = cliente(
        Ambiente::ProducaoRestrita,
        vec![
            http(200, &lista(duas_camadas, serde_json::json!(101101))),
            http(
                200,
                &lista(compactar(&xml).unwrap(), serde_json::json!("e101101")),
            ),
            http(200, &lista(b64.encode(&xml), serde_json::json!(101101))),
            http(
                200,
                &lista(
                    b64.encode(compactar(&xml).unwrap()),
                    serde_json::json!(105102),
                ),
            ),
        ],
    );
    for formato in ["duas camadas", "uma camada", "sem compactação"] {
        let evento = c
            .consultar_cancelamento(&chave())
            .await
            .unwrap_or_else(|e| panic!("{formato}: {e}"))
            .unwrap_or_else(|| panic!("{formato}: sem evento"));
        assert_eq!(evento.xml, xml, "{formato}");
        assert_eq!(evento.id, format!("EVT{}101101001", chave()));
    }
    // Lista sem o 101101 não é cancelamento: resposta inesperada, não "ausente".
    assert!(c.consultar_cancelamento(&chave()).await.is_err());
}

#[tokio::test]
async fn cancelamento_registra_e_recupera_evento_existente_sem_outro_post() {
    let (assinante, _) = cliente(Ambiente::ProducaoRestrita, vec![]);
    let pedido = assinante
        .assinar_cancelamento(&pedido_cancelamento())
        .await
        .unwrap();
    let (xml, resposta) = evento_simulado(&pedido).await;
    let (c, falso) = cliente(
        Ambiente::ProducaoRestrita,
        vec![
            http(404, SEM_EVENTO),
            http(201, &resposta),
            http(200, &resposta),
        ],
    );

    for _ in 0..2 {
        let ResultadoCancelamento::Registrado(evento) =
            c.transmitir_cancelamento(&pedido).await.unwrap()
        else {
            panic!("esperava cancelamento registrado");
        };
        assert_eq!(evento.id, format!("EVT{}101101001", chave()));
        assert_eq!(evento.chave_acesso, chave());
        assert_eq!(evento.xml, xml);
    }
    let pedidos = falso.pedidos.lock().unwrap();
    let url = format!(
        "https://sefin.producaorestrita.nfse.gov.br/SefinNacional/nfse/{}/eventos",
        chave()
    );
    assert_eq!(pedidos.len(), 3);
    assert_eq!(pedidos[0].url, format!("{url}/101101/1"));
    assert!(!pedidos[0].post);
    assert_eq!(pedidos[1].url, url);
    assert!(pedidos[1].post);
    let body: serde_json::Value =
        serde_json::from_str(pedidos[1].corpo.as_deref().unwrap()).unwrap();
    assert_eq!(body.as_object().unwrap().len(), 1);
    assert_eq!(
        descompactar(body["pedidoRegistroEventoXmlGZipB64"].as_str().unwrap()).unwrap(),
        pedido.xml()
    );
    assert_eq!(pedidos[2].url, pedidos[0].url);
    assert!(!pedidos[2].post);
}

#[tokio::test]
async fn cancelamento_500_reconsulta_e_reenvia_os_mesmos_bytes_so_se_ausente() {
    let (assinante, _) = cliente(Ambiente::ProducaoRestrita, vec![]);
    let assinado = assinante
        .assinar_cancelamento(&pedido_cancelamento())
        .await
        .unwrap();
    let (_, resposta) = evento_simulado(&assinado).await;
    let (c, falso) = cliente(
        Ambiente::ProducaoRestrita,
        vec![
            http(404, SEM_EVENTO),
            http(
                500,
                r#"{"tipoAmbiente":2,"versaoAplicativo":"SefinNacional_1.6.0","erro":[]}"#,
            ),
            http(404, SEM_EVENTO),
            http(201, &resposta),
        ],
    );

    assert!(matches!(c.transmitir_cancelamento(&assinado).await,
        Err(ErroEnvioCancelamento::Indeterminado { id_pedido, chave_acesso, status: Some(500), .. })
        if id_pedido == assinado.id() && chave_acesso == assinado.chave_acesso()));
    let restaurado = PedidoCancelamentoAssinado::from_xml(assinado.xml()).unwrap();
    assert!(matches!(
        c.transmitir_cancelamento(&restaurado).await,
        Ok(ResultadoCancelamento::Registrado(_))
    ));
    let pedidos = falso.pedidos.lock().unwrap();
    assert_eq!(
        pedidos.iter().map(|r| r.post).collect::<Vec<_>>(),
        [false, true, false, true]
    );
    assert_eq!(pedidos[1].corpo, pedidos[3].corpo);
}

#[tokio::test]
async fn cancelamento_preserva_rejeicao_e_concilia_evento_vinculado() {
    let (assinante, _) = cliente(Ambiente::ProducaoRestrita, vec![]);
    let pedido = assinante
        .assinar_cancelamento(&pedido_cancelamento())
        .await
        .unwrap();
    let (_, resposta) = evento_simulado(&pedido).await;
    let vinculado =
        r#"{"tipoAmbiente":2,"erro":{"codigo":"E0840","descricao":"Evento já vinculado"}}"#;
    let (c, falso) = cliente(
        Ambiente::ProducaoRestrita,
        vec![
            http(404, SEM_EVENTO),
            http(
                400,
                r#"{"TipoAmbiente":2,"Erro":{"Codigo":"E0812","Descricao":"Autor inválido"}}"#,
            ),
            http(404, SEM_EVENTO),
            http(400, vinculado),
            http(404, SEM_EVENTO),
            http(404, SEM_EVENTO),
            http(400, vinculado),
            http(200, &resposta),
        ],
    );

    assert!(matches!(c.transmitir_cancelamento(&pedido).await,
        Ok(ResultadoCancelamento::Rejeitado { erros }) if erros[0].codigo.as_deref() == Some("E0812")));
    assert!(matches!(
        c.transmitir_cancelamento(&pedido).await,
        Err(ErroEnvioCancelamento::Indeterminado {
            status: Some(400),
            ..
        })
    ));
    assert!(matches!(
        c.transmitir_cancelamento(&pedido).await,
        Ok(ResultadoCancelamento::Registrado(_))
    ));
    assert_eq!(
        falso
            .pedidos
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.post)
            .count(),
        3
    );
}

#[tokio::test]
async fn cancelamento_so_envia_apos_404_da_api_e_so_aceita_o_evento_correto() {
    let (assinante, _) = cliente(Ambiente::ProducaoRestrita, vec![]);
    let pedido = assinante
        .assinar_cancelamento(&pedido_cancelamento())
        .await
        .unwrap();
    let outra_chave = format!("{}2", &chave()[..49]);
    let outro = assinante
        .assinar_cancelamento(&PedidoCancelamento {
            chave_acesso: outra_chave,
            ..pedido_cancelamento()
        })
        .await
        .unwrap();
    let (_, outro_evento) = evento_simulado(&outro).await;
    let (c, falso) = cliente(
        Ambiente::ProducaoRestrita,
        vec![
            http(404, "<html>Rota ausente</html>"),
            http(404, SEM_EVENTO),
            http(201, &outro_evento),
            http(404, SEM_EVENTO),
            http(201, r#"{"tipoAmbiente":2}"#),
        ],
    );

    assert!(matches!(
        c.transmitir_cancelamento(&pedido).await,
        Err(ErroEnvioCancelamento::Indeterminado { status: None, .. })
    ));
    for _ in 0..2 {
        assert!(matches!(
            c.transmitir_cancelamento(&pedido).await,
            Err(ErroEnvioCancelamento::Indeterminado {
                status: Some(201),
                ..
            })
        ));
    }
    assert_eq!(
        falso
            .pedidos
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.post)
            .collect::<Vec<_>>(),
        [false, false, true, false, true]
    );
}
