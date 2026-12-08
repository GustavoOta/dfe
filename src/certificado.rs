use crate::error::{DfeError, Result};
use crate::CertInfo;
use chrono::{NaiveDate, Utc};
use std::path::PathBuf;

/// Situação do vencimento em dias de calendário UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SituacaoVencimento {
    /// A data de vencimento é anterior a hoje.
    Vencido,
    /// A data de vencimento é hoje.
    VenceHoje,
    /// O vencimento está dentro da antecedência configurada.
    AVencer,
    /// O vencimento está além da antecedência configurada.
    NoPrazo,
}

/// Metadados e situação de vencimento do certificado folha de um arquivo PFX.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VencimentoCertificado {
    /// Titular, emissor, início e fim da validade do certificado folha.
    pub metadados: CertInfo,
    /// Data de vencimento em UTC.
    pub data_vencimento: NaiveDate,
    /// Diferença entre a data de vencimento e a data UTC da consulta. Negativa após o vencimento.
    pub dias_restantes: i64,
    pub situacao: SituacaoVencimento,
}

impl VencimentoCertificado {
    fn calcular(metadados: CertInfo, hoje: NaiveDate, dias_aviso: u32) -> Result<Self> {
        let data_vencimento =
            NaiveDate::parse_from_str(&metadados.valid_to, "%Y/%m/%d").map_err(|erro| {
                DfeError::Certificado(format!("Data de vencimento inválida: {erro}"))
            })?;
        let dias_restantes = (data_vencimento - hoje).num_days();
        let situacao = match dias_restantes {
            ..=-1 => SituacaoVencimento::Vencido,
            0 => SituacaoVencimento::VenceHoje,
            dias if dias <= i64::from(dias_aviso) => SituacaoVencimento::AVencer,
            _ => SituacaoVencimento::NoPrazo,
        };
        Ok(Self {
            metadados,
            data_vencimento,
            dias_restantes,
            situacao,
        })
    }
}

/// Lê os metadados de um certificado A1 local e calcula seu vencimento.
///
/// A classificação usa datas em UTC. No dia do vencimento, `VenceHoje` identifica a data
/// e a autenticação continua sujeita ao horário gravado no certificado.
///
/// ```no_run
/// use dfe::{DfeError, VencimentoCertificadoBuilder};
///
/// # fn exemplo(senha: &str) -> Result<(), DfeError> {
/// let vencimento = VencimentoCertificadoBuilder::new()
///     .cert("empresa.pfx", senha)
///     .dias_aviso(30)
///     .build()?;
/// println!("Titular: {}", vencimento.metadados.subject);
/// println!("{}: {:?}", vencimento.data_vencimento, vencimento.situacao);
/// # Ok(())
/// # }
/// ```
pub struct VencimentoCertificadoBuilder {
    certificado: Option<(PathBuf, String)>,
    dias_aviso: u32,
}

impl Default for VencimentoCertificadoBuilder {
    fn default() -> Self {
        Self {
            certificado: None,
            dias_aviso: 30,
        }
    }
}

impl VencimentoCertificadoBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Define o caminho do arquivo PFX e sua senha.
    pub fn cert(mut self, caminho: impl Into<PathBuf>, senha: impl Into<String>) -> Self {
        self.certificado = Some((caminho.into(), senha.into()));
        self
    }

    /// Define a antecedência do aviso em dias, com limite inclusivo. O padrão é 30 dias.
    pub fn dias_aviso(mut self, dias: u32) -> Self {
        self.dias_aviso = dias;
        self
    }

    /// Abre o PFX e devolve os metadados, a data, os dias restantes e a situação calculada.
    pub fn build(self) -> Result<VencimentoCertificado> {
        let (caminho, senha) = self.certificado.ok_or_else(|| {
            DfeError::Configuracao("Informe o certificado A1 com .cert(caminho, senha)".into())
        })?;
        let metadados = CertInfo::from_pfx_path(&caminho, &senha)?;
        VencimentoCertificado::calcular(metadados, Utc::now().date_naive(), self.dias_aviso)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeDelta;

    #[test]
    fn calcula_dias_e_situacao_com_antecedencia_inclusiva() {
        let vencimento = NaiveDate::from_ymd_opt(2027, 1, 10).unwrap();
        let metadados = CertInfo {
            subject: String::new(),
            issuer: String::new(),
            valid_from: "2026/01/10".into(),
            valid_to: "2027/01/10".into(),
        };
        let dias_aviso = VencimentoCertificadoBuilder::new().dias_aviso;
        assert_eq!(dias_aviso, 30);

        for (dias, situacao) in [
            (31, SituacaoVencimento::NoPrazo),
            (30, SituacaoVencimento::AVencer),
            (1, SituacaoVencimento::AVencer),
            (0, SituacaoVencimento::VenceHoje),
            (-1, SituacaoVencimento::Vencido),
        ] {
            let hoje = vencimento - TimeDelta::days(dias);
            let resultado =
                VencimentoCertificado::calcular(metadados.clone(), hoje, dias_aviso).unwrap();
            assert_eq!(resultado.dias_restantes, dias);
            assert_eq!(resultado.situacao, situacao);
        }
    }

    #[test]
    fn builder_devolve_metadados_do_pfx_e_aplica_antecedencia_configurada() {
        let caminho =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cert/sintetico_aes.pfx");
        let antes = Utc::now().date_naive();
        let resultado = VencimentoCertificadoBuilder::new()
            .cert(caminho, "senha-teste-dfe")
            .dias_aviso(u32::MAX)
            .build()
            .unwrap();
        let depois = Utc::now().date_naive();
        let vencimento = NaiveDate::from_ymd_opt(2126, 10, 22).unwrap();

        assert_eq!(
            resultado.metadados,
            CertInfo {
                subject: "EMPRESA TESTE DFE LTDA:12345678000195".into(),
                issuer: "AC SINTETICA DFE".into(),
                valid_from: "2026/11/15".into(),
                valid_to: "2126/10/22".into(),
            }
        );
        assert_eq!(resultado.data_vencimento, vencimento);
        let dias_esperados = (vencimento - depois).num_days()..=(vencimento - antes).num_days();
        assert!(dias_esperados.contains(&resultado.dias_restantes));
        assert_eq!(resultado.situacao, SituacaoVencimento::AVencer);
    }

    #[test]
    fn builder_exige_pfx_e_preserva_erro_de_arquivo() {
        assert!(matches!(
            VencimentoCertificadoBuilder::new().build(),
            Err(DfeError::Configuracao(_))
        ));
        let caminho =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cert/nao_existe.pfx");
        assert!(matches!(
            VencimentoCertificadoBuilder::new()
                .cert(caminho, "senha-teste-dfe")
                .build(),
            Err(DfeError::Io(_))
        ));
    }
}
