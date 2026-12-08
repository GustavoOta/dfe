use super::assinatura::{assinar_referencia, NS_NFSE};
use super::builder::tag;
use super::{xsd, Ambiente, Documento, Mensagem};
use crate::error::{DfeError, Result};
use crate::interno::cert::DigestValue;
use chrono::{DateTime, FixedOffset};
use quick_xml::Writer;
use serde::{de::IgnoredAny, Deserialize};

pub(super) const CODIGO: &str = "101101";

/// Motivo de cancelamento direto pelo emitente, no leiaute da NFS-e Nacional.
#[derive(Clone, Copy, Debug)]
pub enum MotivoCancelamento {
    ErroNaEmissao,
    ServicoNaoPrestado,
    Outros,
}

impl MotivoCancelamento {
    fn codigo(self) -> &'static str {
        match self {
            Self::ErroNaEmissao => "1",
            Self::ServicoNaoPrestado => "2",
            Self::Outros => "9",
        }
    }
}

/// Dados do evento 101101. Use o ambiente e a chave da nota fiscal autorizada.
#[derive(Clone, Debug)]
pub struct PedidoCancelamento {
    pub ambiente: Ambiente,
    pub chave_acesso: String,
    pub autor: Documento,
    pub data_hora: DateTime<FixedOffset>,
    pub versao_aplicativo: String,
    pub motivo: MotivoCancelamento,
    /// Justificativa com 15 a 255 caracteres.
    pub justificativa: String,
}

/// XML assinado do pedido de registro. Persista o Id e o XML antes do envio.
#[derive(Clone, Debug)]
pub struct PedidoCancelamentoAssinado {
    ambiente: Ambiente,
    chave_acesso: String,
    id: String,
    xml: String,
}

impl PedidoCancelamentoAssinado {
    pub fn ambiente(&self) -> Ambiente {
        self.ambiente
    }

    pub fn chave_acesso(&self) -> &str {
        &self.chave_acesso
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn xml(&self) -> &str {
        &self.xml
    }

    /// Reabre os bytes guardados pela aplicação. A estrutura e o digest do pedido são conferidos
    /// localmente. A SEFIN verifica a assinatura RSA na recepção.
    pub fn from_xml(xml: &str) -> Result<Self> {
        let pedido: PedidoAssinadoXml = ler_xml(xml)?;
        let dados = pedido.inf_ped_reg;
        let ambiente = match dados.tp_amb {
            1 => Ambiente::Producao,
            2 => Ambiente::ProducaoRestrita,
            _ => return Err(invalido("tpAmb inválido")),
        };
        validar_chave(&dados.ch_nfse)?;
        dados.conferir(ambiente, &dados.ch_nfse)?;
        xsd::validar_pedido_evento(ambiente, xml)?;

        let inf = xml
            .strip_prefix(&abertura_pedido(ambiente))
            .ok_or_else(assinatura_invalida)?;
        let (inf, _) = inf
            .split_once("</infPedReg>")
            .ok_or_else(assinatura_invalida)?;
        let inf = format!("{inf}</infPedReg>");
        let referencia = pedido.assinatura.signed_info.reference;
        if !inf.starts_with(&format!("<infPedReg Id=\"{}\">", dados.id))
            || referencia.uri != format!("#{}", dados.id)
            || DigestValue::sha1(&canonico(&inf))? != referencia.digest_value
        {
            return Err(assinatura_invalida());
        }

        Ok(Self {
            ambiente,
            chave_acesso: dados.ch_nfse,
            id: dados.id,
            xml: xml.to_string(),
        })
    }
}

/// Evento 101101 registrado, com o XML assinado retornado pela SEFIN.
#[derive(Clone, Debug)]
pub struct EventoCancelamento {
    pub id: String,
    pub chave_acesso: String,
    pub data_hora_processamento: String,
    pub xml: String,
}

/// Resultado conclusivo da tentativa de cancelamento direto.
#[derive(Clone, Debug)]
pub enum ResultadoCancelamento {
    Registrado(EventoCancelamento),
    Rejeitado { erros: Vec<Mensagem> },
}

/// Resultado inconclusivo ou falha local no envio do pedido 101101.
#[derive(Clone, Debug)]
pub enum ErroEnvioCancelamento {
    Local(DfeError),
    Indeterminado {
        id_pedido: String,
        chave_acesso: String,
        status: Option<u16>,
        motivo: String,
    },
}

impl std::fmt::Display for ErroEnvioCancelamento {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Local(e) => write!(f, "pedido de cancelamento não enviado: {e}"),
            Self::Indeterminado {
                id_pedido, motivo, ..
            } => {
                write!(f, "cancelamento indeterminado para {id_pedido}: {motivo}")
            }
        }
    }
}

impl std::error::Error for ErroEnvioCancelamento {}

pub(super) async fn assinar(
    pedido: &PedidoCancelamento,
    cert_path: &str,
    cert_pass: &str,
) -> Result<PedidoCancelamentoAssinado> {
    validar_chave(&pedido.chave_acesso)?;
    pedido.autor.validar(pedido.ambiente)?;
    if !(1..=20).contains(&pedido.versao_aplicativo.trim().chars().count()) {
        return Err(invalido("verAplic deve ter de 1 a 20 caracteres"));
    }
    let justificativa = pedido.justificativa.trim();
    if !(15..=255).contains(&justificativa.chars().count()) {
        return Err(invalido("justificativa deve ter de 15 a 255 caracteres"));
    }

    let id = id_pedido(&pedido.chave_acesso);
    let mut xml = Writer::new(Vec::new());
    xml.create_element("infPedReg")
        .with_attribute(("Id", id.as_str()))
        .write_inner_content(|xml| {
            tag(xml, "tpAmb", &pedido.ambiente.codigo().to_string())?;
            tag(xml, "verAplic", pedido.versao_aplicativo.trim())?;
            tag(
                xml,
                "dhEvento",
                &pedido.data_hora.format("%Y-%m-%dT%H:%M:%S%:z").to_string(),
            )?;
            match &pedido.autor {
                Documento::Cpf(cpf) => tag(xml, "CPFAutor", cpf)?,
                Documento::Cnpj(cnpj) => tag(xml, "CNPJAutor", cnpj)?,
            }
            tag(xml, "chNFSe", &pedido.chave_acesso)?;
            xml.create_element("e101101").write_inner_content(|xml| {
                tag(xml, "xDesc", "Cancelamento de NFS-e")?;
                tag(xml, "cMotivo", pedido.motivo.codigo())?;
                tag(xml, "xMotivo", justificativa)
            })?;
            Ok::<(), std::io::Error>(())
        })?;
    let inf = String::from_utf8(xml.into_inner()).map_err(|e| DfeError::Xml(e.to_string()))?;
    let assinatura = assinar_referencia(&canonico(&inf), &id, cert_path, cert_pass).await?;
    let xml = format!(
        "{}{inf}{assinatura}</pedRegEvento>",
        abertura_pedido(pedido.ambiente)
    );
    xsd::validar_pedido_evento(pedido.ambiente, &xml)?;
    Ok(PedidoCancelamentoAssinado {
        ambiente: pedido.ambiente,
        chave_acesso: pedido.chave_acesso.clone(),
        id,
        xml,
    })
}

pub(super) fn ler_evento(
    ambiente: Ambiente,
    chave: &str,
    xml: String,
) -> Result<EventoCancelamento> {
    xsd::validar_evento(ambiente, &xml)?;
    let evento: EventoXml = ler_xml(&xml)?;
    let inf = evento.inf_evento;
    inf.ped_reg_evento.inf_ped_reg.conferir(ambiente, chave)?;
    if inf.n_seq_evento != 1 || inf.id != format!("EVT{chave}{CODIGO}001") {
        return Err(invalido("identificador ou sequência do evento divergente"));
    }
    Ok(EventoCancelamento {
        id: inf.id,
        chave_acesso: chave.to_string(),
        data_hora_processamento: inf.dh_proc,
        xml,
    })
}

#[derive(Deserialize)]
struct PedidoXml {
    #[serde(rename = "infPedReg")]
    inf_ped_reg: InfPedido,
}

#[derive(Deserialize)]
struct PedidoAssinadoXml {
    #[serde(rename = "infPedReg")]
    inf_ped_reg: InfPedido,
    #[serde(rename = "Signature")]
    assinatura: AssinaturaXml,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AssinaturaXml {
    signed_info: SignedInfoXml,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SignedInfoXml {
    reference: ReferenceXml,
}

#[derive(Deserialize)]
struct ReferenceXml {
    #[serde(rename = "@URI")]
    uri: String,
    #[serde(rename = "DigestValue")]
    digest_value: String,
}

#[derive(Deserialize)]
struct InfPedido {
    #[serde(rename = "@Id")]
    id: String,
    #[serde(rename = "tpAmb")]
    tp_amb: u8,
    #[serde(rename = "chNFSe")]
    ch_nfse: String,
    #[serde(rename = "e101101")]
    _cancelamento: IgnoredAny,
}

impl InfPedido {
    fn conferir(&self, ambiente: Ambiente, chave: &str) -> Result<()> {
        if self.tp_amb != ambiente.codigo() || self.ch_nfse != chave || self.id != id_pedido(chave)
        {
            return Err(invalido("ambiente, chave ou Id do pedido divergente"));
        }
        Ok(())
    }
}

#[derive(Deserialize)]
struct EventoXml {
    #[serde(rename = "infEvento")]
    inf_evento: InfEvento,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InfEvento {
    #[serde(rename = "@Id")]
    id: String,
    n_seq_evento: u32,
    dh_proc: String,
    ped_reg_evento: PedidoXml,
}

fn ler_xml<'a, T: Deserialize<'a>>(xml: &'a str) -> Result<T> {
    quick_xml::de::from_str(xml).map_err(|e| DfeError::Xml(format!("Cancelamento da NFS-e: {e}")))
}

pub(super) fn validar_chave(chave: &str) -> Result<()> {
    if chave.len() != 50
        || !chave
            .bytes()
            .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
    {
        return Err(invalido("chave de acesso inválida"));
    }
    Ok(())
}

fn abertura_pedido(ambiente: Ambiente) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><pedRegEvento xmlns=\"{NS_NFSE}\" versao=\"{}\">",
        ambiente.versao_leiaute()
    )
}

fn id_pedido(chave: &str) -> String {
    format!("PRE{chave}{CODIGO}")
}

fn canonico(inf: &str) -> String {
    inf.replacen(
        "<infPedReg ",
        &format!("<infPedReg xmlns=\"{NS_NFSE}\" "),
        1,
    )
}

fn invalido(motivo: &str) -> DfeError {
    DfeError::Validacao(format!("Cancelamento da NFS-e: {motivo}"))
}

fn assinatura_invalida() -> DfeError {
    DfeError::Assinatura("pedido de cancelamento sem assinatura correspondente ao infPedReg".into())
}
