//! Montagem e assinatura do XML da NF-e/NFC-e (sem envio). Extraído do `mod.rs` na fase A7 (§2.1).

use chrono::{DateTime, Datelike};
use crate::arredondamento::fmt_dec;
use crate::error::{DfeError, Result};
use crate::interno::cert::{DigestValue, RawPubKey, Sign};
use crate::interno::chave_acesso::ChaveAcesso;
use crate::interno::chave_acesso_props::ChaveAcessoProps;
use crate::interno::cleaner;
use crate::interno::cleaner::Strings;
use crate::interno::dates::get_current_date_time;
use crate::interno::dest_xml::DestTAG;
use crate::interno::entrega_xml::EntregaTAG;
use crate::interno::validation::is_xml_valid;
use crate::tipos::Dest;
use quick_xml::se::to_string;

use super::det::{det_process, tirar_grupo_ibscbs};
use super::emit::{limitar_x_nome, EmitProcess, EnderEmitProcess};
use super::ide::*;
use super::inf_adic::inf_adic_process;
use super::pag::pag_process;
use super::total::total_process;
use super::transp::transp_process;
use super::types::{NFeInterno, SignedNfe};

// Constrói e assina o XML da NF-e sem enviar à SEFAZ.
pub(super) async fn build_signed_xml(nfe: NFeInterno) -> Result<SignedNfe> {
    if nfe.emit.crt == 4 && nfe.det.iter().any(|item| item.ibs_cbs.is_some()) {
        return Err(DfeError::Validacao("MEI (CRT 4) não informa o grupo IBSCBS.".into()));
    }
    let cert_path = nfe.cert_path.clone();
    let cert_pass = nfe.cert_pass.clone();
    let ide_mod = nfe.ide.mod_;
    let ide_tp_amb = nfe.ide.tp_amb;
    let ide_c_uf = nfe.ide.c_uf;
    let id_csc = nfe.id_csc.clone();
    let csc = nfe.csc.clone();
    let inf_adic = nfe.inf_adic.clone();
    let referencias = nfe.referencias.clone();
    let tp_emis = nfe.ide.tp_emis;
    let dest_para_qrcode = nfe.dest.clone();

    let codigo_numerico = ChaveAcesso::gerar_codigo_numerico(nfe.ide.c_nf.clone());
    let doc = match (nfe.emit.cnpj.as_ref(), nfe.emit.cpf.as_ref()) {
        (Some(cnpj), _) => cnpj.clone(),
        (None, Some(cpf)) => cpf.clone(),
        (None, None) => String::new(),
    };

    let ch_acc = ChaveAcesso::gerar_chave_acesso(ChaveAcessoProps {
        uf: nfe.ide.c_uf,
        doc,
        modelo: nfe.ide.mod_,
        serie: nfe.ide.serie,
        numero: nfe.ide.n_nf,
        tp_emis: nfe.ide.tp_emis,
        codigo_numerico: codigo_numerico.clone(),
    })?;
    let chave_acesso = ch_acc.chave;
    let dv = ch_acc.dv;

    let dh_emi = nfe.ide.dh_emi.clone().unwrap_or_else(get_current_date_time);
    let dh_emi_para_qrcode = dh_emi.clone();
    // Ad Rem × Ad Valorem da monofasia vão pelo ano do dhEmi (NT 2025.002-RTC, UB85a/UB95a).
    let ano_emissao = DateTime::parse_from_rfc3339(&dh_emi)
        .map(|data| data.year())
        .unwrap_or_else(|_| chrono::Local::now().year());
    let ano_fato_gerador = nfe.data_fato_gerador.map(|data| data.year()).or_else(|| {
        DateTime::parse_from_rfc3339(&dh_emi).ok().map(|data| data.year())
    });
    let dh_sai_ent = nfe.ide.dh_sai_ent.clone().unwrap_or_else(get_current_date_time);

    let mut ide_process = IdeProcess {
        c_uf: nfe.ide.c_uf,
        c_nf: Some(codigo_numerico.clone()),
        nat_op: nfe.ide.nat_op.clone(),
        ind_pag: nfe.ide.ind_pag,
        mod_: nfe.ide.mod_.clone(),
        serie: nfe.ide.serie,
        n_nf: nfe.ide.n_nf,
        dh_emi: Some(dh_emi.clone()),
        dh_sai_ent: Some(dh_sai_ent),
        tp_nf: nfe.ide.tp_nf,
        id_dest: nfe.ide.id_dest,
        c_mun_fg: nfe.ide.c_mun_fg.clone(),
        tp_imp: nfe.ide.tp_imp,
        tp_emis: nfe.ide.tp_emis,
        c_dv: Some(dv),
        tp_amb: nfe.ide.tp_amb,
        fin_nfe: nfe.ide.fin_nfe,
        ind_final: nfe.ide.ind_final,
        ind_pres: nfe.ide.ind_pres,
        ind_intermed: nfe.ind_intermed,
        proc_emi: nfe.ide.proc_emi,
        ver_proc: nfe.ide.ver_proc.clone(),
        dh_cont: nfe.ide.dh_cont.clone(),
        x_just: nfe.ide.x_just.clone(),
    };
    if nfe.ide.mod_ == 65 {
        ide_process.dh_sai_ent = None;
        ide_process.c_nf = Some(codigo_numerico);
        ide_process.dh_emi = Some(dh_emi);
    }

    // Serializa <ide> e injeta tags <NFref> antes de </ide> quando houver referências
    let nf_refs_xml: String = referencias
        .iter()
        .map(|ch| format!("<NFref><refNFe>{}</refNFe></NFref>", ch))
        .collect();
    let ide_xml = {
        let base = to_string(&ide_process).unwrap_or_default();
        if nf_refs_xml.is_empty() {
            base
        } else {
            base.replace("</ide>", &format!("{}</ide>", nf_refs_xml))
        }
    };

    let emit_process = EmitProcess {
        cnpj: nfe.emit.cnpj.clone(),
        cpf: nfe.emit.cpf.clone(),
        x_nome: limitar_x_nome(&nfe.emit.x_nome),
        x_fant: nfe.emit.x_fant.as_deref().map(limitar_x_nome),
        ender_emit: EnderEmitProcess {
            x_lgr: nfe.emit.x_lgr.clone(),
            nro: nfe.emit.nro.clone(),
            x_bairro: nfe.emit.x_bairro.clone(),
            c_mun: nfe.emit.c_mun.clone(),
            x_mun: nfe.emit.x_mun.clone(),
            uf: nfe.emit.uf.clone(),
            cep: nfe.emit.cep.clone(),
            c_pais: nfe.emit.c_pais,
            x_pais: nfe.emit.x_pais.clone(),
        },
        ie: nfe.emit.ie.clone(),
        crt: nfe.emit.crt,
        tp_regime_ibs_cbs: nfe.simples_nacional.as_ref().and_then(|dados| dados.tp_regime_ibs_cbs),
    };

    let dest_string = DestTAG::build(&nfe.dest, &nfe.ide)?;
    // <entrega> vem logo após <dest> na ordem do XSD (delivery / indPres=4).
    let entrega_string = EntregaTAG::build(&nfe.entrega)?;

    let mut dets = det_process(
        nfe.det.clone(), nfe.ide.mod_, nfe.ide.tp_amb,
        nfe.desconto_rateio.clone(), nfe.frete_rateio.clone(), nfe.outro_rateio.clone(),
        ano_fato_gerador,
    )?;
    tirar_grupo_ibscbs(&mut dets, &nfe.ibscbs_sem_grupo);
    super::monofasia::aplicar(&nfe.det, &mut dets, ano_emissao)?;
    if let Some(simples) = &nfe.simples_nacional {
        simples.aplicar(nfe.emit.crt, nfe.ide.fin_nfe, &mut dets)?;
    }
    let dets_total = dets.clone();

    let mut det_string = String::new();
    for (i, det) in dets.iter().enumerate() {
        let prod    = to_string(&det.prod).unwrap_or_default();
        let imposto = det.imposto.to_xml();
        let inf_ad  = det.inf_ad_prod.as_ref().map(|v| format!("<infAdProd>{}</infAdProd>", v)).unwrap_or_default();
        det_string.push_str(&format!(r#"<det nItem="{}">{}{}{}</det>"#, i + 1, prod, imposto, inf_ad));
    }

    let total_process_result = total_process(nfe.total.clone(), dets_total, nfe.ide.tp_amb, nfe.active_ibs_cbs.clone())?;
    let v_nf: f64 = total_process_result.icms_tot.v_nf.parse().unwrap_or(0.0);
    let transp_process_result = transp_process(nfe.transp.clone())?;
    let inf_adic_process_result = inf_adic_process(inf_adic)?;

    // pag_process recebe NFeInterno por valor — chamado por último
    let pag_process_result = pag_process(nfe, v_nf)?;

    let xml = format!(
        "<infNFe xmlns=\"http://www.portalfiscal.inf.br/nfe\" Id=\"NFe{}\" versao=\"4.00\">{}{}{}{}{}{}{}{}{}{}",
        chave_acesso,
        ide_xml,
        to_string(&emit_process).unwrap_or_default(),
        dest_string, entrega_string, det_string,
        to_string(&total_process_result).unwrap_or_default(),
        to_string(&transp_process_result).unwrap_or_default(),
        to_string(&pag_process_result).unwrap_or_default(),
        to_string(&inf_adic_process_result).unwrap_or_default(),
        "</infNFe>"
    );

    let xml = Strings::clear_xml_string(&xml);
    let digest_value = DigestValue::sha1(&xml)?;
    let x509_cert = RawPubKey::get_from_file(&cert_path, &cert_pass).await?;

    // A3b: montagem unificada em `interno::assinatura` (idêntica byte-a-byte à anterior;
    // Reference URI `#NFe{chave}`).
    let signed_info =
        crate::interno::assinatura::signed_info_xml(&format!("#NFe{}", chave_acesso), &digest_value);

    let signature_base64 = Sign::xml_string(&signed_info, &cert_path, &cert_pass).await?;
    let signature_xml =
        crate::interno::assinatura::signature_xml(&signed_info, &signature_base64, &x509_cert);

    let mut qrcode = String::new();
    if ide_mod == 65 {
        let url_consulta = if ide_tp_amb == 2 {
            "https://www.homologacao.nfce.fazenda.sp.gov.br/consulta"
        } else {
            "https://www.nfce.fazenda.sp.gov.br/consulta"
        };
        let qr_p = if tp_emis == 9 {
            // Contingência off-line (NT 2025.001 / Manual DANFE NFC-e QR Code v6.00):
            // sem contato com a SEFAZ, então o QR não pode depender do CSC — é assinado
            // com o certificado do emitente.
            let url_base = if ide_tp_amb == 2 {
                "https://www.homologacao.nfce.fazenda.sp.gov.br/NFCeConsultaPublica/Paginas/ConsultaQRCode.aspx"
            } else {
                "https://www.nfce.fazenda.sp.gov.br/qrcode"
            };
            let payload = qrcode_v3_offline(
                &chave_acesso, ide_tp_amb, &dh_emi_para_qrcode, v_nf,
                &dest_para_qrcode, &cert_path, &cert_pass,
            ).await?;
            format!("{url_base}?p={payload}")
        } else {
            let url_base = if ide_tp_amb == 2 {
                "https://www.homologacao.nfce.fazenda.sp.gov.br/NFCeConsultaPublica/Paginas/ConsultaQRCode.aspx"
            } else {
                "https://www.nfce.fazenda.sp.gov.br/qrcode"
            };
            let id_csc = id_csc.ok_or_else(|| DfeError::Validacao("ID do CSC não foi informado.".to_string()))?;
            let csc = csc.ok_or_else(|| DfeError::Validacao("CSC não foi informado.".to_string()))?;
            let payload = qrcode_v2_online_payload(&chave_acesso, ide_tp_amb, &id_csc, &csc)?;
            format!("{url_base}?p={payload}")
        };
        qrcode = cleaner::Strings::clear_xml_string(&format!(
            r#"<infNFeSupl><qrCode><![CDATA[{qr_p}]]></qrCode><urlChave>{url_consulta}</urlChave></infNFeSupl>"#
        ));
    }

    let nfe_xml = "<NFe xmlns=\"http://www.portalfiscal.inf.br/nfe\">".to_string()
        + &xml + &qrcode + &signature_xml + "</NFe>";

    let validated_xml = match is_xml_valid(&nfe_xml) {
        Ok(x) => x,
        Err(e) => return Err(DfeError::Validacao(format!("is_xml_valid: [{}]", e))),
    };

    Ok(SignedNfe { validated_xml, cert_path, cert_pass, ide_mod, ide_tp_amb, ide_c_uf })
}

/// Texto de `p=` do QR Code v2 da NFC-e emitida on-line: `chave|2|tpAmb|cIdToken|cHashQRCode`.
///
/// O `cIdToken` (identificador do CSC) vai **sem zeros à esquerda** — o portal da SEFAZ mostra
/// `000001`, mas o manual do QR Code e o XSD (`(0|[1-9][0-9]{0,5})`) exigem `1`. Com o zero, toda
/// NFC-e falhava na validação local. O hash usa o mesmo valor normalizado que vai na URL.
pub(super) fn qrcode_v2_online_payload(chave_acesso: &str, tp_amb: u8, id_csc: &str, csc: &str) -> Result<String> {
    let id = id_csc.trim();
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return Err(DfeError::Validacao(format!(
            "ID do CSC inválido: \"{id_csc}\" (só números, como o portal da SEFAZ mostra — ex.: 000001)"
        )));
    }
    let id = match id.trim_start_matches('0') {
        "" => "0",
        sem_zeros => sem_zeros,
    };
    if id.len() > 6 {
        return Err(DfeError::Validacao(format!("ID do CSC inválido: \"{id_csc}\" (até 6 dígitos)")));
    }
    let ambiente = tp_amb.to_string();
    let c_hash = qrcode_hash(chave_acesso, "2", &ambiente, id, csc.trim())?;
    Ok(format!("{chave_acesso}|2|{ambiente}|{id}|{c_hash}"))
}

pub(super) fn qrcode_hash(chave_acesso: &str, versao_qr: &str, ambiente: &str, id_csc: &str, csc: &str) -> Result<String> {
    use sha1::{Digest, Sha1};
    let mut hasher = Sha1::new();
    hasher.update(format!("{chave_acesso}|{versao_qr}|{ambiente}|{id_csc}{csc}").as_bytes());
    Ok(format!("{:x}", hasher.finalize()))
}

/// Payload do QR Code v3 para NFC-e emitida em contingência off-line (`tpEmis=9`), a partir do
/// texto de `p=` da URL de consulta (NT 2025.001 / Manual DANFE NFC-e QR Code v6.00):
/// `chave|3|tpAmb|dia|vNF|tpIdDest|cDest|assinatura`. Sem CSC (a nota nunca foi vista pela
/// SEFAZ) — a autenticidade vem de uma assinatura RSA-SHA1 do emitente sobre os campos
/// anteriores, mesmo algoritmo já usado para assinar o XML (`Sign::xml_string`).
pub(super) async fn qrcode_v3_offline(
    chave_acesso: &str,
    tp_amb: u8,
    dh_emi: &str,
    v_nf: f64,
    dest: &Option<Dest>,
    cert_path: &str,
    cert_pass: &str,
) -> Result<String> {
    let payload_sem_assinatura =
        qrcode_v3_offline_payload_sem_assinatura(chave_acesso, tp_amb, dh_emi, v_nf, dest)?;
    let assinatura = Sign::xml_string(&payload_sem_assinatura, cert_path, cert_pass).await?;

    Ok(format!("{payload_sem_assinatura}|{assinatura}"))
}

// Montagem pura (sem I/O) do payload de contingência antes da assinatura — extraída à parte
// pra ser testável sem certificado. A assinatura em si (`Sign::xml_string`) é testada em
// `interno/cert.rs` com os PFX sintéticos de `tests/fixtures/cert/`, no Windows e no Linux.
fn qrcode_v3_offline_payload_sem_assinatura(
    chave_acesso: &str,
    tp_amb: u8,
    dh_emi: &str,
    v_nf: f64,
    dest: &Option<Dest>,
) -> Result<String> {
    let dia = DateTime::parse_from_rfc3339(dh_emi)
        .map(|d| d.day())
        .map_err(|e| DfeError::Validacao(format!("dhEmi inválido para o QRCode de contingência: {e}")))?;
    let valor = fmt_dec(v_nf, 2);

    // tpIdDest/cDest: 1=CNPJ, 2=CPF, 3=idEstrangeiro. Sem destinatário identificado (venda comum
    // sem CPF/CNPJ na nota) ou destinatário estrangeiro, os dois campos ficam vazios — só o
    // separador "|" é mantido (Manual DANFE NFC-e QR Code v6.00: cDest não é preenchido nesses
    // casos; para "sem destinatário" nenhum dos dois campos se aplica).
    let (tp_id_dest, c_dest): (&str, String) = match dest {
        Some(d) if d.cnpj.as_deref().is_some_and(|v| !v.is_empty()) => {
            ("1", d.cnpj.clone().unwrap_or_default())
        }
        Some(d) if d.cpf.as_deref().is_some_and(|v| !v.is_empty()) => {
            ("2", d.cpf.clone().unwrap_or_default())
        }
        Some(d) if d.id_estrangeiro.as_deref().is_some_and(|v| !v.is_empty()) => ("3", String::new()),
        _ => ("", String::new()),
    };

    Ok(format!("{chave_acesso}|3|{tp_amb}|{dia:02}|{valor}|{tp_id_dest}|{c_dest}"))
}

#[cfg(test)]
mod qrcode_v2_online_tests {
    use super::*;

    /// CNPJ fictício (11.222.333/0001-81); nunca o do certificado de teste — a crate é pública.
    const CHAVE: &str = "35261111222333000181650998947703461187964483";
    /// Alternativa do `qrCode` para v2 on-line, copiada de `schemas/leiauteNFe_v4.00.xsd`.
    const PADRAO_XSD: &str = r"^((HTTPS?|https?)://.*\?p=([0-9]{34}(1|3|4)[0-9]{9})\|[2]\|[1-2]\|(0|[1-9]{1}([0-9]{1,5})?)\|[A-Fa-f0-9]{40})$";

    fn passa_no_xsd(payload: &str) -> bool {
        regex::Regex::new(PADRAO_XSD).unwrap().is_match(&format!("https://exemplo.teste/qr?p={payload}"))
    }

    /// Regressão (15-11-2026): `000001`, como o portal da SEFAZ mostra, saía na URL com os zeros e
    /// a NFC-e era recusada pela validação local — em homologação a partir do Linux e do Windows.
    #[test]
    fn id_do_csc_com_zeros_a_esquerda_sai_sem_eles_e_passa_no_xsd() {
        let p = qrcode_v2_online_payload(CHAVE, 2, "000001", "CSC-TESTE").unwrap();
        assert!(p.starts_with(&format!("{CHAVE}|2|2|1|")), "{p}");
        assert!(passa_no_xsd(&p), "fora do padrão do XSD: {p}");
    }

    #[test]
    fn id_com_e_sem_zeros_dao_o_mesmo_qr_inclusive_o_hash() {
        let com = qrcode_v2_online_payload(CHAVE, 1, " 000001 ", "CSC-TESTE").unwrap();
        let sem = qrcode_v2_online_payload(CHAVE, 1, "1", "CSC-TESTE").unwrap();
        assert_eq!(com, sem);
        // hash = SHA-1(chave|2|tpAmb|cIdToken + CSC), com o cIdToken já sem zeros
        let esperado = qrcode_hash(CHAVE, "2", "1", "1", "CSC-TESTE").unwrap();
        assert!(sem.ends_with(&format!("|{esperado}")), "{sem}");
    }

    #[test]
    fn id_do_csc_invalido_e_erro_de_validacao() {
        for ruim in ["", "  ", "A1", "0000001x", "1234567"] {
            let r = qrcode_v2_online_payload(CHAVE, 2, ruim, "CSC-TESTE");
            assert!(matches!(r, Err(DfeError::Validacao(_))), "{ruim:?}: {r:?}");
        }
    }
}

#[cfg(test)]
mod qrcode_v3_offline_tests {
    use super::*;

    const CHAVE: &str = "35000000000000000000650010000000001000000001";

    #[test]
    fn sem_destinatario_deixa_tp_id_dest_e_c_dest_vazios() {
        let payload = qrcode_v3_offline_payload_sem_assinatura(
            CHAVE, 2, "2026-07-08T10:00:00-03:00", 123.4, &None,
        ).unwrap();
        assert_eq!(payload, format!("{CHAVE}|3|2|08|123.40||"));
    }

    #[test]
    fn destinatario_cnpj_preenche_tp_id_dest_1() {
        let dest = Dest { cnpj: Some("11222333000181".to_string()), ..Default::default() };
        let payload = qrcode_v3_offline_payload_sem_assinatura(
            CHAVE, 1, "2026-01-05T08:00:00-03:00", 10.0, &Some(dest),
        ).unwrap();
        assert_eq!(payload, format!("{CHAVE}|3|1|05|10.00|1|11222333000181"));
    }

    #[test]
    fn destinatario_cpf_preenche_tp_id_dest_2() {
        let dest = Dest { cpf: Some("12345678909".to_string()), ..Default::default() };
        let payload = qrcode_v3_offline_payload_sem_assinatura(
            CHAVE, 1, "2026-01-31T23:59:00-03:00", 999.99, &Some(dest),
        ).unwrap();
        assert_eq!(payload, format!("{CHAVE}|3|1|31|999.99|2|12345678909"));
    }

    #[test]
    fn destinatario_estrangeiro_preenche_tp_id_dest_3_com_c_dest_vazio() {
        let dest = Dest { id_estrangeiro: Some("PASSPORT123".to_string()), ..Default::default() };
        let payload = qrcode_v3_offline_payload_sem_assinatura(
            CHAVE, 1, "2026-01-01T00:00:00-03:00", 1.0, &Some(dest),
        ).unwrap();
        assert_eq!(payload, format!("{CHAVE}|3|1|01|1.00|3|"));
    }

    #[test]
    fn dh_emi_invalido_falha_fail_fast() {
        let err = qrcode_v3_offline_payload_sem_assinatura(
            CHAVE, 2, "data-invalida", 1.0, &None,
        ).unwrap_err();
        assert!(matches!(err, DfeError::Validacao(_)));
    }
}
