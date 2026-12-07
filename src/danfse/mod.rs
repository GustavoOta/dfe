//! DANFSe v2.0 (NT 008 v1.02) em PDF, a partir do XML autorizado da NFS-e Nacional.
//!
//! Feature `danfse`. Geração local, sem rede, certificado nem `libxml`: lê o `NFSe/infNFSe`
//! (com a DPS embutida) devolvido pela SEFIN e desenha uma página A4 com o leiaute oficial,
//! o logo da NFS-e e o QR Code da consulta pública. Funciona com ou sem a feature `nfse`.
//!
//! ```no_run
//! use dfe::{DanfseBuilder, DfeError};
//!
//! # async fn exemplo(xml_autorizado: &str) -> Result<(), DfeError> {
//! // Base64 do PDF (sem prefixo data URI), para o visualizador.
//! let base64 = DanfseBuilder::new().xml(xml_autorizado).as_base64().build().await?;
//!
//! // Ou grava o arquivo e devolve o caminho.
//! let caminho = DanfseBuilder::new()
//!     .xml("./nfse-autorizada.xml")
//!     .as_file("./danfse.pdf")
//!     .build()
//!     .await?;
//! # Ok(())
//! # }
//! ```
//!
//! O leiaute, as regras de supressão e de truncamento e a tabela de municípios foram portados
//! do gerador de DANFSe da Receita Federal do Brasil
//! (<https://github.com/ReceitaFederal/calculadora-rtc-gerador-danfse>), distribuído sob a
//! licença MIT — aviso em `src/danfse/LICENCA-RECEITA.txt`. O logo é o oficial da NFS-e.

mod apresentacao;
mod fonte;
mod larguras;
mod municipios;
mod pdf;
mod xml;

#[cfg(test)]
mod tests;

use crate::error::{DfeError, Result};
use base64::Engine;

/// Situação da nota no momento da impressão. O XML autorizado não traz eventos posteriores:
/// quem sabe que a nota foi cancelada ou substituída é o sistema que guardou o evento.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SituacaoDanfse {
    /// Sem marca d'água.
    #[default]
    Valida,
    /// Marca d'água "CANCELADA".
    Cancelada,
    /// Marca d'água "SUBSTITUÍDA".
    Substituida,
}

impl SituacaoDanfse {
    fn marca_dagua(self) -> Option<&'static str> {
        match self {
            Self::Valida => None,
            Self::Cancelada => Some("CANCELADA"),
            Self::Substituida => Some("SUBSTITUÍDA"),
        }
    }
}

/// Builder do DANFSe. Saída padrão: Base64 do PDF.
#[derive(Clone, Debug)]
pub struct DanfseBuilder {
    xml: Option<String>,
    arquivo: Option<String>,
    situacao: SituacaoDanfse,
    canhoto: bool,
}

impl Default for DanfseBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl DanfseBuilder {
    pub fn new() -> Self {
        Self {
            xml: None,
            arquivo: None,
            situacao: SituacaoDanfse::Valida,
            canhoto: true,
        }
    }

    /// XML autorizado da NFS-e (`<NFSe>`), em texto ou pelo caminho do arquivo. Texto que
    /// começa com `<` é tratado como XML; o resto, como caminho.
    pub fn xml(mut self, xml: impl Into<String>) -> Self {
        self.xml = Some(xml.into());
        self
    }

    /// Devolve o PDF em Base64 padrão, sem prefixo de data URI (é o padrão).
    pub fn as_base64(mut self) -> Self {
        self.arquivo = None;
        self
    }

    /// Grava o PDF no caminho e devolve o caminho.
    pub fn as_file(mut self, caminho: impl Into<String>) -> Self {
        self.arquivo = Some(caminho.into());
        self
    }

    /// Marca d'água de nota cancelada ou substituída.
    pub fn situacao(mut self, situacao: SituacaoDanfse) -> Self {
        self.situacao = situacao;
        self
    }

    /// Omite o canhoto; o espaço fica para as informações complementares.
    pub fn sem_canhoto(mut self) -> Self {
        self.canhoto = false;
        self
    }

    /// Gera os bytes do PDF.
    pub fn gerar_pdf(&self) -> Result<Vec<u8>> {
        let entrada = self
            .xml
            .as_deref()
            .ok_or_else(|| DfeError::Validacao("DANFSe: XML não informado".into()))?;
        let entrada = entrada.trim_start_matches('\u{feff}');
        if entrada.trim().is_empty() {
            return Err(DfeError::Validacao("DANFSe: XML vazio".into()));
        }
        let conteudo = if entrada.trim_start().starts_with('<') {
            entrada.to_string()
        } else {
            let caminho = entrada.trim();
            let tamanho = std::fs::metadata(caminho)
                .map_err(|e| DfeError::Io(format!("DANFSe: XML {caminho}: {e}")))?
                .len();
            if tamanho > xml::TAMANHO_MAXIMO as u64 {
                return Err(DfeError::Validacao("DANFSe: XML maior que 5 MiB".into()));
            }
            std::fs::read_to_string(caminho)
                .map_err(|e| DfeError::Io(format!("DANFSe: XML {caminho}: {e}")))?
                .trim_start_matches('\u{feff}')
                .to_string()
        };
        let nota = xml::ler(&conteudo)?;
        let doc = apresentacao::apresentar(&nota, self.situacao);
        pdf::gerar(&doc, self.canhoto)
    }

    /// Gera o PDF e devolve o Base64 ou, com [`as_file`](Self::as_file), o caminho gravado.
    pub async fn build(self) -> Result<String> {
        let bytes = self.gerar_pdf()?;
        match &self.arquivo {
            Some(caminho) => {
                std::fs::write(caminho, &bytes)
                    .map_err(|e| DfeError::Io(format!("DANFSe: gravar {caminho}: {e}")))?;
                Ok(caminho.clone())
            }
            None => Ok(base64::engine::general_purpose::STANDARD.encode(bytes)),
        }
    }
}
