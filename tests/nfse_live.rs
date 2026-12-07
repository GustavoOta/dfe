//! Ciclo real da NFS-e na **produção restrita** da SEFIN Nacional (opt-in).
//!
//! Precisa de um prestador habilitado no Emissor Nacional, com o A1 e os dados em
//! `DFE_TEST_NFSE_*` no `.env` (ver `env.example`). Sem eles, pula. O ambiente é
//! `common::HOMOLOGACAO_NFSE`, fixo no código.
//!
//! `cargo test --features "sefaz-live nfse" --test nfse_live -- --nocapture --test-threads=1`
#![cfg(all(feature = "sefaz-live", feature = "nfse"))]

mod common;

use chrono::{FixedOffset, Utc};
use dfe::nfse::{
    ConsultaDps, Documento, ErroEnvio, IdentificacaoDps, NfseBuilder, NfseClient, Prestador,
    RegimeTributario, ResultadoEmissao, Servico, TotalTributos, Tributacao, TributacaoIbsCbs,
};
use rust_decimal::Decimal;
use std::io::Write;
use std::path::PathBuf;

fn guardar_xml(nome: &str, xml: &str) {
    let Some(pasta) = std::env::var_os("DFE_TEST_NFSE_EVIDENCIAS") else {
        return;
    };
    let pasta = PathBuf::from(pasta);
    std::fs::create_dir_all(&pasta).expect("pasta de evidências");
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(pasta.join(nome))
        .and_then(|mut arquivo| arquivo.write_all(xml.as_bytes()))
        .expect("guardar XML da homologação sem sobrescrever arquivo");
}

fn variavel(nome: &str) -> Option<String> {
    std::env::var(nome).ok().filter(|valor| !valor.is_empty())
}

fn conferir_ibscbs(xml: &str, nbs: &str, ibs_cbs: &TributacaoIbsCbs) {
    assert!(xml.contains("<IBSCBS>"));
    assert!(xml.contains(&format!("<cNBS>{nbs}</cNBS>")));
    assert!(xml.contains(&format!("<CST>{}</CST>", ibs_cbs.cst)));
    assert!(xml.contains(&format!(
        "<cClassTrib>{}</cClassTrib>",
        ibs_cbs.codigo_classificacao_tributaria
    )));
    if let Some(codigo) = &ibs_cbs.codigo_indicador_operacao {
        assert!(xml.contains(&format!("<cIndOp>{codigo}</cIndOp>")));
    }
}

#[tokio::test]
async fn live_nfse_emite_e_consulta_na_producao_restrita() {
    let Some(nfse) = common::live_nfse() else {
        eprintln!("SKIP: DFE_TEST_NFSE_* não configurados");
        return;
    };
    let documento = if nfse.documento.len() == 11 {
        Documento::Cpf(nfse.documento.clone())
    } else {
        Documento::Cnpj(nfse.documento.clone())
    };
    let agora = Utc::now().with_timezone(&FixedOffset::west_opt(3 * 3600).unwrap());
    let agora = agora - chrono::Duration::nanoseconds(agora.timestamp_subsec_nanos().into());
    let numero = (Utc::now().timestamp() % 900_000_000 + 1) as u64;
    let total = if nfse.mei {
        TotalTributos::NaoInformado
    } else {
        let percentual = std::env::var("DFE_TEST_NFSE_P_TOT_TRIB_SN")
            .expect("informe o percentual aproximado de tributos do prestador ME/EPP");
        TotalTributos::PercentualSimplesNacional(percentual.parse().expect("percentual decimal"))
    };

    let codigo_nbs = variavel("DFE_TEST_NFSE_NBS");
    let ibs_cbs = variavel("DFE_TEST_NFSE_CST_IBSCBS").map(|cst| TributacaoIbsCbs {
        codigo_indicador_operacao: variavel("DFE_TEST_NFSE_CINDOP"),
        cst,
        codigo_classificacao_tributaria: variavel("DFE_TEST_NFSE_CCLASSTRIB")
            .expect("informe DFE_TEST_NFSE_CCLASSTRIB para o teste de IBS/CBS"),
        consumo_pessoal: variavel("DFE_TEST_NFSE_INDFINAL").map(|valor| match valor.as_str() {
            "0" => false,
            "1" => true,
            _ => panic!("DFE_TEST_NFSE_INDFINAL deve ser 0 ou 1"),
        }),
    });
    let builder = NfseBuilder::new()
        .ambiente(common::HOMOLOGACAO_NFSE)
        .identificacao(IdentificacaoDps {
            municipio_emissao: nfse.municipio.clone(),
            serie: nfse.serie,
            numero,
            emitida_em: agora,
            competencia: agora.date_naive(),
            versao_aplicativo: "dfe-live".into(),
        })
        .prestador(Prestador {
            documento,
            inscricao_municipal: nfse.inscricao_municipal.clone(),
            regime: if nfse.mei {
                RegimeTributario::Mei
            } else {
                RegimeTributario::SimplesNacional
            },
        })
        .servico(Servico {
            municipio_prestacao: nfse.municipio.clone(),
            codigo_tributacao_nacional: nfse.codigo_tributacao_nacional.clone(),
            codigo_tributacao_municipal: nfse.codigo_tributacao_municipal.clone(),
            codigo_nbs: codigo_nbs.clone(),
            descricao: "Servico de teste \"dfe\" em producao restrita".into(),
            // Teste com prestador real: exatamente R$ 1,00.
            valor: Decimal::new(100, 2),
        })
        .tributacao(Tributacao { total });
    let builder = match &ibs_cbs {
        Some(ibs_cbs) => builder.ibs_cbs(ibs_cbs.clone()),
        None => builder,
    };
    let dps = builder.gerar_dps().expect("DPS");
    let classificacao = codigo_nbs.as_deref().zip(ibs_cbs.as_ref());

    let cliente = NfseClient::builder()
        .ambiente(common::HOMOLOGACAO_NFSE)
        .cert(nfse.cert_path.clone(), nfse.cert_pass.clone())
        .build()
        .unwrap();
    let assinada = cliente.assinar(&dps).await.expect("assinatura");
    assert!(assinada.xml().contains("<tpAmb>2</tpAmb>"));
    assert!(assinada.xml().contains("<vServ>1.00</vServ>"));
    if let Some((nbs, ibs_cbs)) = classificacao {
        conferir_ibscbs(assinada.xml(), nbs, ibs_cbs);
    }
    assert_eq!(
        cliente
            .consultar_dps(assinada.id())
            .await
            .expect("consulta da série/número"),
        ConsultaDps::NaoEncontrada
    );
    guardar_xml(&format!("{}-dps.xml", assinada.id()), assinada.xml());
    eprintln!("DPS {}", assinada.id());

    match cliente.transmitir(&assinada).await {
        Ok(ResultadoEmissao::Autorizada(n)) => {
            eprintln!(
                "AUTORIZADA chave {} alertas {:?}",
                n.chave_acesso, n.alertas
            );
            assert!(n.xml.contains(&n.chave_acesso));
            assert!(n.xml.contains("<tpAmb>2</tpAmb>"));
            assert!(n.xml.contains("<vServ>1.00</vServ>"));
            assert_eq!(n.chave_acesso.len(), 50);
            assert!(n
                .chave_acesso
                .bytes()
                .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase()));
            guardar_xml(&format!("{}-nfse.xml", n.chave_acesso), &n.xml);
            if let Some((nbs, ibs_cbs)) = classificacao {
                conferir_ibscbs(&n.xml, nbs, ibs_cbs);
            }
            assert_eq!(
                cliente.consultar_dps(assinada.id()).await.unwrap(),
                ConsultaDps::Encontrada {
                    chave_acesso: n.chave_acesso.clone()
                }
            );
            let consultada = cliente.consultar_nfse(&n.chave_acesso).await.unwrap();
            assert!(consultada.xml.contains(assinada.id()));
            assert!(consultada.xml.contains("<tpAmb>2</tpAmb>"));
            assert!(consultada.xml.contains("<vServ>1.00</vServ>"));
            if let Some((nbs, ibs_cbs)) = classificacao {
                conferir_ibscbs(&consultada.xml, nbs, ibs_cbs);
            }
        }
        Ok(ResultadoEmissao::Rejeitada(r)) => {
            panic!(
                "REJEITADA: {}",
                r.erros
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" | ")
            )
        }
        Err(ErroEnvio::Indeterminado { .. }) => {
            let consulta = cliente.consultar_dps(assinada.id()).await;
            panic!("indeterminado; consulta da DPS: {consulta:?}");
        }
        Err(e) => panic!("{e}"),
    }
}

/// Substituição real: emite uma NFS-e de R$ 1,00 e a substitui por outra com a descrição
/// corrigida; confere que a substituta aponta a antiga. Opt-in além do `.env` da NFS-e:
/// `DFE_TEST_NFSE_SUBSTITUICAO=1` (são duas notas por rodada).
#[tokio::test]
async fn live_nfse_substitui_na_producao_restrita() {
    use dfe::nfse::{MotivoSubstituicao, Substituicao};

    let Some(nfse) = common::live_nfse() else {
        eprintln!("SKIP: DFE_TEST_NFSE_* não configurados");
        return;
    };
    if variavel("DFE_TEST_NFSE_SUBSTITUICAO").as_deref() != Some("1") {
        eprintln!("SKIP: DFE_TEST_NFSE_SUBSTITUICAO=1 não informado");
        return;
    }
    let cliente = NfseClient::builder()
        .ambiente(common::HOMOLOGACAO_NFSE)
        .cert(nfse.cert_path.clone(), nfse.cert_pass.clone())
        .build()
        .unwrap();
    let agora = Utc::now().with_timezone(&FixedOffset::west_opt(3 * 3600).unwrap());
    let agora = agora - chrono::Duration::nanoseconds(agora.timestamp_subsec_nanos().into());
    let total = if nfse.mei {
        TotalTributos::NaoInformado
    } else {
        TotalTributos::PercentualSimplesNacional(
            std::env::var("DFE_TEST_NFSE_P_TOT_TRIB_SN")
                .expect("percentual aproximado de tributos")
                .parse()
                .expect("percentual decimal"),
        )
    };
    let ibs_cbs = variavel("DFE_TEST_NFSE_CST_IBSCBS").map(|cst| TributacaoIbsCbs {
        codigo_indicador_operacao: variavel("DFE_TEST_NFSE_CINDOP"),
        cst,
        codigo_classificacao_tributaria: variavel("DFE_TEST_NFSE_CCLASSTRIB")
            .expect("DFE_TEST_NFSE_CCLASSTRIB"),
        consumo_pessoal: variavel("DFE_TEST_NFSE_INDFINAL").map(|v| v == "1"),
    });
    let montar = |numero: u64, descricao: &str, substituicao: Option<Substituicao>| {
        let builder = NfseBuilder::new()
            .ambiente(common::HOMOLOGACAO_NFSE)
            .identificacao(IdentificacaoDps {
                municipio_emissao: nfse.municipio.clone(),
                serie: nfse.serie,
                numero,
                emitida_em: agora,
                competencia: agora.date_naive(),
                versao_aplicativo: "dfe-live".into(),
            })
            .prestador(Prestador {
                documento: if nfse.documento.len() == 11 {
                    Documento::Cpf(nfse.documento.clone())
                } else {
                    Documento::Cnpj(nfse.documento.clone())
                },
                inscricao_municipal: nfse.inscricao_municipal.clone(),
                regime: if nfse.mei {
                    RegimeTributario::Mei
                } else {
                    RegimeTributario::SimplesNacional
                },
            })
            .servico(Servico {
                municipio_prestacao: nfse.municipio.clone(),
                codigo_tributacao_nacional: nfse.codigo_tributacao_nacional.clone(),
                codigo_tributacao_municipal: nfse.codigo_tributacao_municipal.clone(),
                codigo_nbs: variavel("DFE_TEST_NFSE_NBS"),
                descricao: descricao.into(),
                valor: Decimal::new(100, 2),
            })
            .tributacao(Tributacao { total });
        let builder = match &ibs_cbs {
            Some(i) => builder.ibs_cbs(i.clone()),
            None => builder,
        };
        let builder = match substituicao {
            Some(s) => builder.substituicao(s),
            None => builder,
        };
        builder.gerar_dps().expect("DPS")
    };
    let autorizar = |resultado: Result<ResultadoEmissao, ErroEnvio>| match resultado {
        Ok(ResultadoEmissao::Autorizada(n)) => n,
        Ok(ResultadoEmissao::Rejeitada(r)) => panic!(
            "REJEITADA: {}",
            r.erros
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" | ")
        ),
        Err(e) => panic!("{e}"),
    };

    let numero = (Utc::now().timestamp() % 900_000_000 + 1) as u64;
    let original = cliente
        .assinar(&montar(
            numero,
            "Servico de teste dfe (sera substituido)",
            None,
        ))
        .await
        .expect("assinatura da original");
    let antiga = autorizar(cliente.transmitir(&original).await);
    eprintln!("ORIGINAL chave {}", antiga.chave_acesso);
    guardar_xml(
        &format!("{}-nfse-original.xml", antiga.chave_acesso),
        &antiga.xml,
    );

    let substituta = cliente
        .assinar(&montar(
            numero + 1,
            "Servico de teste dfe (descricao corrigida)",
            Some(Substituicao {
                chave_substituida: antiga.chave_acesso.clone(),
                motivo: MotivoSubstituicao::Outros,
                descricao: Some("Descricao do servico corrigida no teste".into()),
            }),
        ))
        .await
        .expect("assinatura da substituta");
    assert!(substituta
        .xml()
        .contains(&format!("<chSubstda>{}</chSubstda>", antiga.chave_acesso)));
    guardar_xml(
        &format!("{}-dps-substituta.xml", substituta.id()),
        substituta.xml(),
    );
    let nova = autorizar(cliente.transmitir(&substituta).await);
    eprintln!("SUBSTITUTA chave {}", nova.chave_acesso);
    guardar_xml(
        &format!("{}-nfse-substituta.xml", nova.chave_acesso),
        &nova.xml,
    );
    assert_ne!(nova.chave_acesso, antiga.chave_acesso);
    assert!(
        nova.xml.contains(&antiga.chave_acesso),
        "substituta aponta a antiga"
    );
}
