//! Cliente da SEFIN Nacional: assinatura, `POST /nfse`, `GET /dps/{id}` e `GET /nfse/{chave}`.
//!
//! Contrato: Manual dos Contribuintes da API do Emissor Público Nacional (v1.2) e Manual
//! Integrado do SN NFS-e (§6.1). Os nomes dos campos JSON (`dpsXmlGZipB64`, `chaveAcesso`,
//! `nfseXmlGZipB64`, `erros` com `codigo`/`Codigo`…) vêm do Swagger, que recusa acesso
//! automatizado; foram conferidos em três clientes abertos que falam com a SEFIN. A mensagem de
//! erro é lida nas duas grafias.
//!
//! mTLS com o A1, lido do arquivo a cada operação. O cliente HTTP nasce de
//! `interno::connection::WebService` (cadeia ICP-Brasil fora do Windows, timeout de 30 s).

use super::assinatura::{self, DpsAssinada};
use super::cancelamento;
use super::{
    ErroEnvioCancelamento, EventoCancelamento, PedidoCancelamento, PedidoCancelamentoAssinado,
    ResultadoCancelamento,
};
use super::{Ambiente, DpsGerada};
use crate::error::{DfeError, Result};
use crate::interno::cert::Cert;
use crate::interno::connection::WebService;
use base64::{engine::general_purpose::STANDARD, Engine};
use flate2::read::{GzDecoder, GzEncoder};
use flate2::Compression;
use serde::Deserialize;
use std::fmt;
use std::io::Read;
use std::time::Duration;

/// Teto do XML descompactado de uma resposta (a NFS-e tem poucos KB).
const LIMITE_XML: u64 = 8 * 1024 * 1024;

fn base(ambiente: Ambiente) -> &'static str {
    match ambiente {
        Ambiente::Producao => "https://sefin.nfse.gov.br/SefinNacional",
        Ambiente::ProducaoRestrita => "https://sefin.producaorestrita.nfse.gov.br/SefinNacional",
    }
}

/// Mensagem da SEFIN (item de `erros` ou de `alertas`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mensagem {
    pub codigo: Option<String>,
    pub descricao: Option<String>,
    pub complemento: Option<String>,
}

impl fmt::Display for Mensagem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let partes: Vec<&str> = [&self.codigo, &self.descricao, &self.complemento]
            .into_iter()
            .filter_map(|p| p.as_deref())
            .filter(|p| !p.is_empty())
            .collect();
        f.write_str(&partes.join(" - "))
    }
}

/// NFS-e gerada pela SEFIN a partir da DPS.
#[derive(Clone, Debug)]
pub struct NfseAutorizada {
    pub id_dps: String,
    pub chave_acesso: String,
    /// XML da NFS-e (descompactado), com a DPS e a assinatura da SEFIN.
    pub xml: String,
    pub alertas: Vec<Mensagem>,
    pub data_hora_processamento: Option<String>,
}

/// DPS recusada pelas regras de negócio: nenhuma NFS-e foi gerada.
#[derive(Clone, Debug)]
pub struct Rejeicao {
    pub id_dps: String,
    pub erros: Vec<Mensagem>,
    pub alertas: Vec<Mensagem>,
}

/// Resposta conclusiva do `POST /nfse`.
#[derive(Clone, Debug)]
pub enum ResultadoEmissao {
    Autorizada(NfseAutorizada),
    Rejeitada(Rejeicao),
}

/// Falha no envio da DPS.
#[derive(Clone, Debug)]
pub enum ErroEnvio {
    /// A DPS **não chegou** à SEFIN: certificado ilegível, ambiente trocado, falha ao abrir a
    /// conexão. Pode ser reenviada.
    Local(DfeError),
    /// A DPS pode ter sido processada (timeout, conexão caída depois do envio, HTTP 5xx,
    /// resposta ilegível). **Não reenviar às cegas:** consultar por
    /// [`NfseClient::consultar_dps`] com este `id_dps`; só a ausência confirmada libera o
    /// reenvio do mesmo XML.
    Indeterminado {
        id_dps: String,
        status: Option<u16>,
        motivo: String,
    },
}

impl fmt::Display for ErroEnvio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErroEnvio::Local(e) => write!(f, "DPS não enviada: {e}"),
            ErroEnvio::Indeterminado {
                id_dps,
                status,
                motivo,
            } => match status {
                Some(s) => write!(
                    f,
                    "resultado indeterminado da DPS {id_dps} (HTTP {s}): {motivo}"
                ),
                None => write!(f, "resultado indeterminado da DPS {id_dps}: {motivo}"),
            },
        }
    }
}

impl std::error::Error for ErroEnvio {}

impl From<DfeError> for ErroEnvio {
    fn from(e: DfeError) -> Self {
        ErroEnvio::Local(e)
    }
}

/// Resultado do `GET /dps/{id}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConsultaDps {
    /// Existe NFS-e gerada a partir da DPS.
    Encontrada { chave_acesso: String },
    /// A SEFIN confirmou que não há NFS-e para a DPS (HTTP 404, E2404).
    NaoEncontrada,
}

/// Resultado do `GET /nfse/{chave}`.
#[derive(Clone, Debug)]
pub struct NfseConsultada {
    pub chave_acesso: String,
    pub xml: String,
}

/// Cliente da SEFIN Nacional, com ambiente fixo e o A1 do prestador.
///
/// ```no_run
/// # async fn exemplo(dps: dfe::nfse::DpsGerada) -> Result<(), Box<dyn std::error::Error>> {
/// use dfe::nfse::{Ambiente, NfseClient, ResultadoEmissao};
///
/// let cliente = NfseClient::builder()
///     .ambiente(Ambiente::ProducaoRestrita)
///     .cert("C:/certificados/empresa.pfx", "senha")
///     .build()?;
/// let assinada = cliente.assinar(&dps).await?;
/// // Persistir assinada.id() e assinada.xml() antes do envio.
/// match cliente.transmitir(&assinada).await? {
///     ResultadoEmissao::Autorizada(nfse) => println!("chave {}", nfse.chave_acesso),
///     ResultadoEmissao::Rejeitada(r) => println!("{:?}", r.erros),
/// }
/// # Ok(()) }
/// ```
pub struct NfseClient {
    ambiente: Ambiente,
    cert_path: String,
    cert_pass: String,
    #[cfg(test)]
    falso: Option<std::sync::Arc<testes::Falso>>,
}

#[derive(Default)]
pub struct NfseClientBuilder {
    ambiente: Option<Ambiente>,
    cert: Option<(String, String)>,
}

impl NfseClientBuilder {
    pub fn ambiente(mut self, ambiente: Ambiente) -> Self {
        self.ambiente = Some(ambiente);
        self
    }

    /// Caminho do `.pfx` (A1) e senha. O arquivo é lido a cada operação.
    pub fn cert(mut self, caminho: impl Into<String>, senha: impl Into<String>) -> Self {
        self.cert = Some((caminho.into(), senha.into()));
        self
    }

    pub fn build(self) -> Result<NfseClient> {
        let ambiente = self
            .ambiente
            .ok_or_else(|| DfeError::Configuracao("NFS-e: ambiente não informado".into()))?;
        let (cert_path, cert_pass) = self
            .cert
            .filter(|(caminho, _)| !caminho.trim().is_empty())
            .ok_or_else(|| DfeError::Configuracao("NFS-e: certificado A1 não informado".into()))?;
        Ok(NfseClient {
            ambiente,
            cert_path,
            cert_pass,
            #[cfg(test)]
            falso: None,
        })
    }
}

impl NfseClient {
    pub fn builder() -> NfseClientBuilder {
        NfseClientBuilder::default()
    }

    pub fn ambiente(&self) -> Ambiente {
        self.ambiente
    }

    /// Assina a DPS e confere no XSD do ambiente. Recusa DPS de outro ambiente.
    pub async fn assinar(&self, dps: &DpsGerada) -> Result<DpsAssinada> {
        self.conferir_ambiente(dps.ambiente())?;
        assinatura::assinar(dps, &self.cert_path, &self.cert_pass).await
    }

    /// Assina e valida no XSD o pedido de cancelamento direto (101101).
    pub async fn assinar_cancelamento(
        &self,
        pedido: &PedidoCancelamento,
    ) -> Result<PedidoCancelamentoAssinado> {
        self.conferir_ambiente(pedido.ambiente)?;
        cancelamento::assinar(pedido, &self.cert_path, &self.cert_pass).await
    }

    /// Consulta o evento 101101, sequência 1, da NFS-e. A resposta 404 da API para o ambiente
    /// escolhido indica ausência deste evento específico.
    pub async fn consultar_cancelamento(&self, chave: &str) -> Result<Option<EventoCancelamento>> {
        cancelamento::validar_chave(chave)?;
        let url = format!(
            "{}/nfse/{chave}/eventos/{}/1",
            base(self.ambiente),
            cancelamento::CODIGO
        );
        let resposta = self
            .requisitar(Requisicao::get(url))
            .await
            .map_err(Falha::em_erro)?;
        let json: RespostaEventoJson = ler_json(&resposta)?;
        if json.tipo_ambiente != Some(self.ambiente.codigo()) {
            return Err(inesperada(&resposta));
        }
        match resposta.status {
            200 => evento_cancelamento(self.ambiente, chave, &json, &resposta).map(Some),
            404 if json.evento_xml_gzip_b64.is_none()
                && json
                    .versao_aplicativo
                    .as_deref()
                    .is_some_and(|v| !v.trim().is_empty())
                && json
                    .comum
                    .data_hora_processamento
                    .as_deref()
                    .is_some_and(|v| !v.trim().is_empty()) =>
            {
                Ok(None)
            }
            _ => Err(inesperada(&resposta)),
        }
    }

    /// Envia o XML assinado do evento 101101. A consulta prévia protege a retentativa com o
    /// mesmo XML e recupera o evento quando ele já existe. HTTP 5xx, timeout e resposta
    /// ilegível são inconclusivos. Persista o pedido e consulte novamente nesses casos.
    pub async fn transmitir_cancelamento(
        &self,
        pedido: &PedidoCancelamentoAssinado,
    ) -> std::result::Result<ResultadoCancelamento, ErroEnvioCancelamento> {
        self.conferir_ambiente(pedido.ambiente())
            .map_err(ErroEnvioCancelamento::Local)?;
        let chave = pedido.chave_acesso();
        let indeterminado = |status, motivo| ErroEnvioCancelamento::Indeterminado {
            id_pedido: pedido.id().to_string(),
            chave_acesso: chave.to_string(),
            status,
            motivo,
        };
        if let Some(evento) = self
            .consultar_cancelamento(chave)
            .await
            .map_err(|e| indeterminado(None, format!("falha na consulta prévia: {e}")))?
        {
            return Ok(ResultadoCancelamento::Registrado(evento));
        }

        let xml = compactar(pedido.xml()).map_err(ErroEnvioCancelamento::Local)?;
        let corpo = serde_json::json!({ "pedidoRegistroEventoXmlGZipB64": xml }).to_string();
        let url = format!("{}/nfse/{chave}/eventos", base(self.ambiente));
        let resposta = self
            .requisitar(Requisicao::post(url, corpo))
            .await
            .map_err(|e| match e {
                Falha::NaoEnviada(e) => ErroEnvioCancelamento::Local(e),
                Falha::Indeterminada(motivo) => indeterminado(None, motivo),
            })?;
        let status = Some(resposta.status);
        if resposta.status >= 500 {
            return Err(indeterminado(status, inesperada(&resposta).to_string()));
        }
        let json: RespostaEventoJson =
            ler_json(&resposta).map_err(|e| indeterminado(status, e.to_string()))?;
        if json.tipo_ambiente != Some(self.ambiente.codigo()) {
            return Err(indeterminado(
                status,
                "ambiente divergente na resposta da SEFIN".into(),
            ));
        }
        if (200..=299).contains(&resposta.status) {
            return evento_cancelamento(self.ambiente, chave, &json, &resposta)
                .map(ResultadoCancelamento::Registrado)
                .map_err(|e| indeterminado(status, e.to_string()));
        }

        let mut erros = mensagens(json.comum.erros);
        erros.extend(json.comum.erro.map(Mensagem::from));
        erros.retain(|e| !e.to_string().is_empty());
        if (400..=499).contains(&resposta.status) && !erros.is_empty() {
            // E0840 também pode indicar um pedido em análise. Exigir o próprio 101101.
            if erros
                .iter()
                .any(|e| matches!(e.codigo.as_deref(), Some("E0840" | "E0802")))
            {
                return match self.consultar_cancelamento(chave).await {
                    Ok(Some(evento)) => Ok(ResultadoCancelamento::Registrado(evento)),
                    Ok(None) => Err(indeterminado(
                        status,
                        "SEFIN indicou evento vinculado sem confirmar o 101101".into(),
                    )),
                    Err(e) => Err(indeterminado(
                        status,
                        format!("falha ao consultar o evento vinculado: {e}"),
                    )),
                };
            }
            return Ok(ResultadoCancelamento::Rejeitado { erros });
        }
        Err(indeterminado(status, inesperada(&resposta).to_string()))
    }

    /// `POST /nfse`: envia a DPS (GZip + Base64) e devolve a NFS-e ou a rejeição.
    pub async fn transmitir(
        &self,
        dps: &DpsAssinada,
    ) -> std::result::Result<ResultadoEmissao, ErroEnvio> {
        self.conferir_ambiente(dps.ambiente())?;
        let corpo = serde_json::json!({ "dpsXmlGZipB64": compactar(dps.xml())? }).to_string();
        let url = format!("{}/nfse", base(self.ambiente));
        match self.requisitar(Requisicao::post(url, corpo)).await {
            Ok(resposta) => classificar_emissao(dps.id(), resposta),
            Err(Falha::NaoEnviada(e)) => Err(ErroEnvio::Local(e)),
            Err(Falha::Indeterminada(motivo)) => Err(ErroEnvio::Indeterminado {
                id_dps: dps.id().to_string(),
                status: None,
                motivo,
            }),
        }
    }

    /// `GET /dps/{id}`: chave da NFS-e gerada a partir da DPS. Recebe o Id do XML (com `DPS`),
    /// e envia só os dígitos à SEFIN. O certificado deve ser de um ator da nota.
    pub async fn consultar_dps(&self, id_dps: &str) -> Result<ConsultaDps> {
        if id_dps.len() != 45
            || !id_dps.starts_with("DPS")
            || !id_dps[3..].bytes().all(|c| c.is_ascii_digit())
        {
            return Err(DfeError::Validacao(format!(
                "NFS-e: Id de DPS inválido: {id_dps}"
            )));
        }
        let url = format!("{}/dps/{}", base(self.ambiente), &id_dps[3..]);
        let resposta = self
            .requisitar(Requisicao::get(url))
            .await
            .map_err(Falha::em_erro)?;
        match resposta.status {
            404 => {
                let json: RespostaJson = ler_json(&resposta)?;
                let erro = json.erro.map(Mensagem::from);
                if erro.and_then(|e| e.codigo).as_deref() == Some("E2404") {
                    Ok(ConsultaDps::NaoEncontrada)
                } else {
                    Err(inesperada(&resposta))
                }
            }
            200..=299 => {
                let json: RespostaJson = ler_json(&resposta)?;
                let chave_acesso = json
                    .chave_acesso
                    .filter(|c| !c.is_empty())
                    .ok_or_else(|| inesperada(&resposta))?;
                Ok(ConsultaDps::Encontrada { chave_acesso })
            }
            _ => Err(inesperada(&resposta)),
        }
    }

    /// `GET /nfse/{chave}`: XML da NFS-e.
    pub async fn consultar_nfse(&self, chave_acesso: &str) -> Result<NfseConsultada> {
        if chave_acesso.len() != 50
            || !chave_acesso
                .bytes()
                .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
        {
            return Err(DfeError::Validacao(format!(
                "NFS-e: chave de acesso inválida: {chave_acesso}"
            )));
        }
        let url = format!("{}/nfse/{chave_acesso}", base(self.ambiente));
        let resposta = self
            .requisitar(Requisicao::get(url))
            .await
            .map_err(Falha::em_erro)?;
        if !(200..=299).contains(&resposta.status) {
            return Err(inesperada(&resposta));
        }
        let json: RespostaJson = ler_json(&resposta)?;
        let xml = json
            .nfse_xml_gzip_b64
            .as_deref()
            .ok_or_else(|| inesperada(&resposta))
            .and_then(descompactar)?;
        Ok(NfseConsultada {
            chave_acesso: json
                .chave_acesso
                .unwrap_or_else(|| chave_acesso.to_string()),
            xml,
        })
    }

    fn conferir_ambiente(&self, ambiente: Ambiente) -> Result<()> {
        if ambiente != self.ambiente {
            return Err(DfeError::Validacao(format!(
                "NFS-e: documento de {ambiente:?} num cliente de {:?}",
                self.ambiente
            )));
        }
        Ok(())
    }

    async fn requisitar(&self, req: Requisicao) -> std::result::Result<RespostaHttp, Falha> {
        #[cfg(test)]
        if let Some(falso) = &self.falso {
            return falso.responder(req);
        }
        mtls(&self.cert_path, &self.cert_pass, req).await
    }
}

#[derive(Debug)]
pub(super) struct Requisicao {
    pub(super) post: bool,
    pub(super) url: String,
    pub(super) corpo: Option<String>,
}

impl Requisicao {
    fn get(url: String) -> Self {
        Self {
            post: false,
            url,
            corpo: None,
        }
    }

    fn post(url: String, corpo: String) -> Self {
        Self {
            post: true,
            url,
            corpo: Some(corpo),
        }
    }
}

#[derive(Debug)]
pub(super) struct RespostaHttp {
    pub(super) status: u16,
    pub(super) corpo: String,
}

#[derive(Debug)]
pub(super) enum Falha {
    /// Nada saiu da máquina (certificado, conexão recusada, TLS).
    NaoEnviada(DfeError),
    /// A requisição pode ter chegado (timeout, conexão caída, corpo ilegível).
    Indeterminada(String),
}

impl Falha {
    fn em_erro(self) -> DfeError {
        match self {
            Falha::NaoEnviada(e) => e,
            Falha::Indeterminada(m) => DfeError::Webservice(format!("NFS-e: {m}")),
        }
    }
}

async fn mtls(
    cert_path: &str,
    cert_pass: &str,
    req: Requisicao,
) -> std::result::Result<RespostaHttp, Falha> {
    let cert = Cert::from_pfx(cert_path, cert_pass).map_err(Falha::NaoEnviada)?;
    let cliente = WebService::builder()
        .identity(cert.identity)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| Falha::NaoEnviada(e.into()))?;
    let pedido = match req.corpo {
        Some(corpo) if req.post => cliente
            .post(&req.url)
            .header("Content-Type", "application/json")
            .body(corpo),
        _ => cliente.get(&req.url),
    };
    let pedido = pedido.header("Accept", "application/json");
    let resposta = pedido.send().await.map_err(|e| {
        if e.is_connect() {
            Falha::NaoEnviada(DfeError::Webservice(format!(
                "NFS-e: falha ao conectar: {e}"
            )))
        } else {
            Falha::Indeterminada(format!("falha durante a requisição: {e}"))
        }
    })?;
    let status = resposta.status().as_u16();
    let corpo = resposta
        .text()
        .await
        .map_err(|e| Falha::Indeterminada(format!("falha ao ler a resposta: {e}")))?;
    Ok(RespostaHttp { status, corpo })
}

/// Campos das respostas da SEFIN (emissão e consultas). Os clientes abertos leem camelCase; o
/// Swagger oficial do ADN (mesma plataforma) publica PascalCase (`Erros`, `Alertas`,
/// `ChaveAcesso`) — as duas grafias valem.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RespostaJson {
    #[serde(alias = "idDPS", alias = "IdDps", alias = "IdDPS")]
    id_dps: Option<String>,
    #[serde(alias = "ChaveAcesso")]
    chave_acesso: Option<String>,
    #[serde(rename = "nfseXmlGZipB64", alias = "NfseXmlGZipB64")]
    nfse_xml_gzip_b64: Option<String>,
    #[serde(alias = "DataHoraProcessamento")]
    data_hora_processamento: Option<String>,
    #[serde(default, alias = "Alertas")]
    alertas: Option<Vec<MensagemJson>>,
    #[serde(default, alias = "Erros")]
    erros: Option<Vec<MensagemJson>>,
    #[serde(default, alias = "Erro")]
    erro: Option<MensagemJson>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RespostaEventoJson {
    #[serde(alias = "TipoAmbiente")]
    tipo_ambiente: Option<u8>,
    #[serde(alias = "VersaoAplicativo")]
    versao_aplicativo: Option<String>,
    #[serde(rename = "eventoXmlGZipB64", alias = "EventoXmlGZipB64")]
    evento_xml_gzip_b64: Option<String>,
    /// Consulta do evento na SEFIN 1.8.0 (produção restrita, 07-12-2026): lista em vez de
    /// `eventoXmlGZipB64` na raiz.
    #[serde(default, alias = "Eventos")]
    eventos: Vec<EventoListadoJson>,
    #[serde(flatten)]
    comum: RespostaJson,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EventoListadoJson {
    #[serde(alias = "ArquivoXml")]
    arquivo_xml: Option<String>,
    #[serde(alias = "TipoEvento")]
    tipo_evento: Option<serde_json::Value>,
    #[serde(alias = "NumeroPedidoRegistroEvento")]
    numero_pedido_registro_evento: Option<u32>,
}

impl EventoListadoJson {
    /// Evento 101101, sequência 1 (o tipo vem como número na 1.8.0; aceita texto também).
    fn e_cancelamento(&self) -> bool {
        let tipo = match &self.tipo_evento {
            Some(serde_json::Value::Number(n)) => n.to_string(),
            Some(serde_json::Value::String(s)) => s.trim().trim_start_matches('e').to_string(),
            _ => return false,
        };
        tipo == cancelamento::CODIGO && self.numero_pedido_registro_evento.unwrap_or(1) == 1
    }
}

/// `arquivoXml` da lista de eventos. Na 1.8.0 vem o Base64 do texto Base64 do GZip; aceita
/// também uma camada só ou o XML sem compactação, já que o formato não está publicado.
fn arquivo_xml(texto: &str) -> Result<String> {
    let bytes = STANDARD
        .decode(texto.trim())
        .map_err(|e| DfeError::Xml(format!("NFS-e: Base64 inválido: {e}")))?;
    if bytes.starts_with(&[0x1f, 0x8b]) {
        return descompactar(texto);
    }
    let interno =
        String::from_utf8(bytes).map_err(|_| DfeError::Xml("NFS-e: XML fora de UTF-8".into()))?;
    if interno.trim_start().starts_with('<') {
        Ok(interno)
    } else {
        descompactar(&interno)
    }
}

fn evento_cancelamento(
    ambiente: Ambiente,
    chave: &str,
    json: &RespostaEventoJson,
    resposta: &RespostaHttp,
) -> Result<EventoCancelamento> {
    let xml = match json.evento_xml_gzip_b64.as_deref() {
        Some(b64) => descompactar(b64)?,
        None => json
            .eventos
            .iter()
            .find(|e| e.e_cancelamento())
            .and_then(|e| e.arquivo_xml.as_deref())
            .ok_or_else(|| inesperada(resposta))
            .and_then(arquivo_xml)?,
    };
    cancelamento::ler_evento(ambiente, chave, xml)
}

#[derive(Deserialize)]
struct MensagemJson {
    #[serde(alias = "Codigo")]
    codigo: Option<serde_json::Value>,
    #[serde(alias = "Descricao")]
    descricao: Option<serde_json::Value>,
    #[serde(alias = "Complemento")]
    complemento: Option<serde_json::Value>,
}

impl From<MensagemJson> for Mensagem {
    fn from(m: MensagemJson) -> Self {
        let texto = |v: Option<serde_json::Value>| match v {
            None | Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::String(s)) => Some(s),
            Some(outro) => Some(outro.to_string()),
        };
        Mensagem {
            codigo: texto(m.codigo),
            descricao: texto(m.descricao),
            complemento: texto(m.complemento),
        }
    }
}

fn mensagens(lista: Option<Vec<MensagemJson>>) -> Vec<Mensagem> {
    lista
        .unwrap_or_default()
        .into_iter()
        .map(Mensagem::from)
        .collect()
}

fn classificar_emissao(
    id_dps: &str,
    resposta: RespostaHttp,
) -> std::result::Result<ResultadoEmissao, ErroEnvio> {
    let indeterminado = |motivo: String| ErroEnvio::Indeterminado {
        id_dps: id_dps.to_string(),
        status: Some(resposta.status),
        motivo,
    };
    let json: RespostaJson = serde_json::from_str(&resposta.corpo).map_err(|_| {
        indeterminado(format!(
            "resposta fora do formato: {}",
            trecho(&resposta.corpo)
        ))
    })?;

    let sucesso = (200..=299).contains(&resposta.status);
    if sucesso {
        if let (Some(chave), Some(b64)) = (&json.chave_acesso, &json.nfse_xml_gzip_b64) {
            let xml = descompactar(b64)
                .map_err(|e| indeterminado(format!("NFS-e {chave} gerada, XML ilegível: {e}")))?;
            return Ok(ResultadoEmissao::Autorizada(NfseAutorizada {
                id_dps: json.id_dps.unwrap_or_else(|| id_dps.to_string()),
                chave_acesso: chave.clone(),
                xml,
                alertas: mensagens(json.alertas),
                data_hora_processamento: json.data_hora_processamento,
            }));
        }
    }

    let mut erros = mensagens(json.erros);
    erros.extend(json.erro.map(Mensagem::from));
    if (sucesso || (400..=499).contains(&resposta.status)) && !erros.is_empty() {
        return Ok(ResultadoEmissao::Rejeitada(Rejeicao {
            id_dps: json.id_dps.unwrap_or_else(|| id_dps.to_string()),
            erros,
            alertas: mensagens(json.alertas),
        }));
    }
    Err(indeterminado(format!(
        "resposta sem NFS-e nem erros: {}",
        trecho(&resposta.corpo)
    )))
}

fn ler_json<T: serde::de::DeserializeOwned>(resposta: &RespostaHttp) -> Result<T> {
    serde_json::from_str(&resposta.corpo).map_err(|_| inesperada(resposta))
}

fn inesperada(resposta: &RespostaHttp) -> DfeError {
    let json: RespostaJson = serde_json::from_str(&resposta.corpo).unwrap_or_default();
    let mut erros = mensagens(json.erros);
    erros.extend(json.erro.map(Mensagem::from));
    let detalhe = if erros.is_empty() {
        trecho(&resposta.corpo)
    } else {
        erros
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    };
    DfeError::Webservice(format!("NFS-e: HTTP {}: {detalhe}", resposta.status))
}

fn trecho(texto: &str) -> String {
    texto.chars().take(300).collect()
}

pub(super) fn compactar(xml: &str) -> Result<String> {
    let mut gz = Vec::new();
    GzEncoder::new(xml.as_bytes(), Compression::default())
        .read_to_end(&mut gz)
        .map_err(|e| DfeError::Xml(format!("NFS-e: falha ao compactar: {e}")))?;
    Ok(STANDARD.encode(gz))
}

pub(super) fn descompactar(b64: &str) -> Result<String> {
    let bytes = STANDARD
        .decode(b64.trim())
        .map_err(|e| DfeError::Xml(format!("NFS-e: Base64 inválido: {e}")))?;
    let mut xml = Vec::new();
    GzDecoder::new(bytes.as_slice())
        .take(LIMITE_XML + 1)
        .read_to_end(&mut xml)
        .map_err(|e| DfeError::Xml(format!("NFS-e: GZip inválido: {e}")))?;
    if xml.len() as u64 > LIMITE_XML {
        return Err(DfeError::Xml(
            "NFS-e: XML descompactado acima do limite".into(),
        ));
    }
    String::from_utf8(xml).map_err(|_| DfeError::Xml("NFS-e: XML fora de UTF-8".into()))
}

#[cfg(test)]
pub(super) mod testes {
    use super::*;
    use std::sync::Mutex;

    /// Transporte simulado: devolve as respostas em ordem e guarda as requisições.
    pub(in crate::nfse) struct Falso {
        respostas: Mutex<Vec<std::result::Result<RespostaHttp, Falha>>>,
        pub(in crate::nfse) pedidos: Mutex<Vec<Requisicao>>,
    }

    impl Falso {
        pub(in crate::nfse) fn responder(
            &self,
            req: Requisicao,
        ) -> std::result::Result<RespostaHttp, Falha> {
            self.pedidos.lock().unwrap().push(req);
            self.respostas.lock().unwrap().remove(0)
        }
    }

    pub(in crate::nfse) fn http(
        status: u16,
        corpo: &str,
    ) -> std::result::Result<RespostaHttp, Falha> {
        Ok(RespostaHttp {
            status,
            corpo: corpo.to_string(),
        })
    }

    pub(in crate::nfse) fn falha(f: Falha) -> std::result::Result<RespostaHttp, Falha> {
        Err(f)
    }

    impl NfseClient {
        pub(in crate::nfse) fn com_respostas(
            ambiente: Ambiente,
            cert_path: &str,
            cert_pass: &str,
            respostas: Vec<std::result::Result<RespostaHttp, Falha>>,
        ) -> (Self, std::sync::Arc<Falso>) {
            let falso = std::sync::Arc::new(Falso {
                respostas: Mutex::new(respostas),
                pedidos: Mutex::new(Vec::new()),
            });
            let cliente = NfseClient {
                ambiente,
                cert_path: cert_path.to_string(),
                cert_pass: cert_pass.to_string(),
                falso: Some(falso.clone()),
            };
            (cliente, falso)
        }
    }
}
