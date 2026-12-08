use crate::error::{DfeError, Result};
use crate::{validate_cnpj, validate_cpf};
use chrono::{DateTime, Datelike, FixedOffset, NaiveDate};
use quick_xml::escape::partial_escape;
use quick_xml::events::{BytesDecl, BytesText, Event};
use quick_xml::Writer;
use rust_decimal::Decimal;
use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ambiente {
    Producao,
    ProducaoRestrita,
}

impl Ambiente {
    /// Versão do leiaute escrita na raiz da DPS e do pedido de evento (`versao`).
    ///
    /// Produção segue no leiaute publicado, **1.01**. A produção restrita (SEFIN Nacional 1.8.0)
    /// passou a recusar `1.00` e `1.01` com E1235 em 07-12-2026 e só aceita **1.02**, com o mesmo
    /// conteúdo, antes de publicar pacote XSD novo. As alterações locais do XSD da produção
    /// restrita estão em `schemas/README.md`.
    pub fn versao_leiaute(self) -> &'static str {
        match self {
            Self::Producao => "1.01",
            Self::ProducaoRestrita => "1.02",
        }
    }

    pub(super) fn codigo(self) -> u8 {
        match self {
            Self::Producao => 1,
            Self::ProducaoRestrita => 2,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Documento {
    /// Onze dígitos, sem máscara.
    Cpf(String),
    /// Quatorze caracteres, sem máscara. Letras são aceitas em produção restrita.
    Cnpj(String),
}

#[derive(Clone, Debug)]
pub struct IdentificacaoDps {
    pub municipio_emissao: String,
    /// Série para aplicativo próprio ou API, de 1 a 49.999.
    pub serie: u32,
    pub numero: u64,
    pub emitida_em: DateTime<FixedOffset>,
    pub competencia: NaiveDate,
    pub versao_aplicativo: String,
}

#[derive(Clone, Copy, Debug)]
pub enum RegimeTributario {
    Mei,
    /// Tributos federais e ISSQN apurados no Simples Nacional.
    SimplesNacional,
}

#[derive(Clone, Debug)]
pub struct Prestador {
    pub documento: Documento,
    pub inscricao_municipal: Option<String>,
    pub regime: RegimeTributario,
}

#[derive(Clone, Debug)]
pub struct Tomador {
    pub documento: Documento,
    pub nome: String,
}

#[derive(Clone, Debug)]
pub struct Servico {
    pub municipio_prestacao: String,
    pub codigo_tributacao_nacional: String,
    pub codigo_tributacao_municipal: Option<String>,
    pub codigo_nbs: Option<String>,
    pub descricao: String,
    pub valor: Decimal,
}

#[derive(Clone, Copy, Debug)]
pub enum TotalTributos {
    NaoInformado,
    PercentualSimplesNacional(Decimal),
}

#[derive(Clone, Copy, Debug)]
pub struct Tributacao {
    pub total: TotalTributos,
}

/// Classificação do IBS e da CBS fornecida pelo cadastro fiscal do serviço.
#[derive(Clone, Debug)]
pub struct TributacaoIbsCbs {
    /// Indicador da operação (cIndOp). Obrigatório no leiaute de produção da NT 004.
    pub codigo_indicador_operacao: Option<String>,
    /// Código de situação tributária (CST), em três dígitos.
    pub cst: String,
    /// Classificação tributária (cClassTrib), em seis dígitos, iniciada pelo CST.
    pub codigo_classificacao_tributaria: String,
    /// Indicador de uso ou consumo pessoal do art. 57 da LC 214/2025.
    pub consumo_pessoal: Option<bool>,
}

/// Código de justificativa da substituição (`subst/cMotivo`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotivoSubstituicao {
    /// 01 — Desenquadramento de NFS-e do Simples Nacional.
    DesenquadramentoSimplesNacional,
    /// 02 — Enquadramento de NFS-e no Simples Nacional.
    EnquadramentoSimplesNacional,
    /// 03 — Inclusão retroativa de imunidade/isenção.
    InclusaoImunidadeIsencao,
    /// 04 — Exclusão retroativa de imunidade/isenção.
    ExclusaoImunidadeIsencao,
    /// 05 — Rejeição pelo tomador ou pelo intermediário responsável pelo recolhimento.
    RejeicaoPeloTomador,
    /// 99 — Outros. Exige [`Substituicao::descricao`] (E0078).
    Outros,
}

impl MotivoSubstituicao {
    fn codigo(self) -> &'static str {
        match self {
            Self::DesenquadramentoSimplesNacional => "01",
            Self::EnquadramentoSimplesNacional => "02",
            Self::InclusaoImunidadeIsencao => "03",
            Self::ExclusaoImunidadeIsencao => "04",
            Self::RejeicaoPeloTomador => "05",
            Self::Outros => "99",
        }
    }
}

/// NFS-e que a nova DPS substitui (grupo `subst`). A SEFIN registra sozinha o evento
/// 105102 (cancelamento por substituição) na nota antiga ao autorizar a substituta.
#[derive(Clone, Debug)]
pub struct Substituicao {
    /// Chave de acesso (50 posições) da NFS-e substituída, do mesmo emitente e município.
    pub chave_substituida: String,
    pub motivo: MotivoSubstituicao,
    /// Descrição com 15 a 255 caracteres. Obrigatória com [`MotivoSubstituicao::Outros`].
    pub descricao: Option<String>,
}

#[derive(Clone, Debug)]
pub struct DpsGerada {
    pub(super) ambiente: Ambiente,
    pub(super) id: String,
    pub(super) xml: String,
}

impl DpsGerada {
    pub fn ambiente(&self) -> Ambiente {
        self.ambiente
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn xml(&self) -> &str {
        &self.xml
    }
}

/// Builder para uma DPS regular, de serviço nacional tributável sem retenção
/// de ISSQN, emitida pelo prestador MEI ou optante do Simples Nacional.
/// A classificação do serviço e o enquadramento fiscal vêm do chamador.
#[derive(Default)]
pub struct NfseBuilder {
    ambiente: Option<Ambiente>,
    identificacao: Option<IdentificacaoDps>,
    prestador: Option<Prestador>,
    tomador: Option<Tomador>,
    servico: Option<Servico>,
    tributacao: Option<Tributacao>,
    ibs_cbs: Option<TributacaoIbsCbs>,
    substituicao: Option<Substituicao>,
    desconto_incondicionado: Decimal,
}

impl NfseBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ambiente(mut self, ambiente: Ambiente) -> Self {
        self.ambiente = Some(ambiente);
        self
    }

    pub fn identificacao(mut self, identificacao: IdentificacaoDps) -> Self {
        self.identificacao = Some(identificacao);
        self
    }

    pub fn prestador(mut self, prestador: Prestador) -> Self {
        self.prestador = Some(prestador);
        self
    }

    pub fn tomador(mut self, tomador: Tomador) -> Self {
        self.tomador = Some(tomador);
        self
    }

    pub fn servico(mut self, servico: Servico) -> Self {
        self.servico = Some(servico);
        self
    }

    pub fn tributacao(mut self, tributacao: Tributacao) -> Self {
        self.tributacao = Some(tributacao);
        self
    }

    /// Declara IBS/CBS em uma DPS de emissão regular.
    ///
    /// Passe a classificação fiscal da operação e informe o NBS em
    /// [`Servico::codigo_nbs`]. Preserve os zeros à esquerda nos códigos.
    pub fn ibs_cbs(mut self, tributacao: TributacaoIbsCbs) -> Self {
        self.ibs_cbs = Some(tributacao);
        self
    }

    /// Faz desta DPS a substituta de uma NFS-e já autorizada.
    ///
    /// A DPS substituta é uma emissão completa, com série e número próprios, transmitida pelo
    /// mesmo [`NfseClient::transmitir`](super::NfseClient::transmitir). A chave precisa ser do
    /// mesmo município emissor e do mesmo prestador desta DPS (E0042).
    pub fn substituicao(mut self, substituicao: Substituicao) -> Self {
        self.substituicao = Some(substituicao);
        self
    }

    /// Desconto em reais. Zero omite o grupo de descontos da DPS.
    pub fn desconto_incondicionado(mut self, valor: Decimal) -> Self {
        self.desconto_incondicionado = valor;
        self
    }

    pub fn gerar_dps(self) -> Result<DpsGerada> {
        let ambiente = self.ambiente.ok_or_else(|| invalido("ambiente"))?;
        let ident = self
            .identificacao
            .ok_or_else(|| invalido("identificação"))?;
        let prestador = self.prestador.ok_or_else(|| invalido("prestador"))?;
        let servico = self.servico.ok_or_else(|| invalido("serviço"))?;
        let tributacao = self.tributacao.ok_or_else(|| invalido("tributação"))?;

        digitos("cLocEmi", &ident.municipio_emissao, 7)?;
        if !(1..=49_999).contains(&ident.serie) {
            return Err(DfeError::Validacao(
                "DPS: a série para emissão via API deve estar entre 1 e 49999 (E0010)".into(),
            ));
        }
        if !(1..=999_999_999_999_999).contains(&ident.numero) {
            return Err(invalido("nDPS"));
        }
        let offset = ident.emitida_em.offset().local_minus_utc();
        if !(2000..=2099).contains(&ident.emitida_em.year())
            || !(-11 * 3600..=12 * 3600).contains(&offset)
            || offset % 3600 != 0
            || ident.emitida_em.timestamp_subsec_nanos() != 0
        {
            return Err(invalido("dhEmi"));
        }
        if !(2000..=2099).contains(&ident.competencia.year()) {
            return Err(invalido("dCompet"));
        }
        if ident.competencia > ident.emitida_em.date_naive() {
            return Err(DfeError::Validacao(
                "DPS: a competência (dCompet) não pode ser posterior à data de emissão (E0015)"
                    .into(),
            ));
        }
        texto("verAplic", &ident.versao_aplicativo, 20)?;
        prestador.documento.validar(ambiente)?;
        if let Some(im) = &prestador.inscricao_municipal {
            texto("IM", im, 15)?;
        }
        if let Some(tomador) = &self.tomador {
            tomador.documento.validar(ambiente)?;
            texto("xNome", &tomador.nome, 300)?;
        }
        digitos("cLocPrestacao", &servico.municipio_prestacao, 7)?;
        digitos("cTribNac", &servico.codigo_tributacao_nacional, 6)?;
        if let Some(codigo) = &servico.codigo_tributacao_municipal {
            digitos("cTribMun", codigo, 3)?;
        }
        if let Some(codigo) = &servico.codigo_nbs {
            digitos("cNBS", codigo, 9)?;
        }
        if let Some(ibs_cbs) = &self.ibs_cbs {
            ibs_cbs.validar(ambiente, &servico, ident.competencia)?;
        }
        texto("xDescServ", &servico.descricao, 2000)?;
        decimal("vServ", servico.valor, 1_000_000_000_000_000)?;
        if servico.valor.is_zero() {
            return Err(DfeError::Validacao(
                "DPS: o valor do serviço (vServ) deve ser maior que zero".into(),
            ));
        }
        let desconto = self.desconto_incondicionado;
        decimal("vDescIncond", desconto, 1_000_000_000_000_000)?;
        if desconto >= servico.valor {
            return Err(DfeError::Validacao(
                "DPS: o desconto incondicionado (vDescIncond) deve ser menor que o valor do serviço"
                    .into(),
            ));
        }
        if let TotalTributos::PercentualSimplesNacional(percentual) = tributacao.total {
            if !matches!(prestador.regime, RegimeTributario::SimplesNacional) {
                return Err(invalido("pTotTribSN requer apuração pelo Simples Nacional"));
            }
            decimal("pTotTribSN", percentual, 100)?;
        }

        let (tipo, inscricao) = match &prestador.documento {
            Documento::Cpf(cpf) => (1, format!("000{cpf}")),
            Documento::Cnpj(cnpj) => (2, cnpj.clone()),
        };
        if let Some(subst) = &self.substituicao {
            subst.validar(ambiente, &ident.municipio_emissao, tipo, &inscricao)?;
        }
        let id = format!(
            "DPS{}{tipo}{inscricao}{:05}{:015}",
            ident.municipio_emissao, ident.serie, ident.numero
        );
        let mut xml = Writer::new(Vec::new());
        xml.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;
        xml.create_element("DPS")
            .with_attribute(("xmlns", "http://www.sped.fazenda.gov.br/nfse"))
            .with_attribute(("versao", ambiente.versao_leiaute()))
            .write_inner_content(|xml| {
                xml.create_element("infDPS")
                    .with_attribute(("Id", id.as_str()))
                    .write_inner_content(|xml| {
                        tag(xml, "tpAmb", &ambiente.codigo().to_string())?;
                        tag(
                            xml,
                            "dhEmi",
                            &ident.emitida_em.format("%Y-%m-%dT%H:%M:%S%:z").to_string(),
                        )?;
                        tag(xml, "verAplic", &ident.versao_aplicativo)?;
                        tag(xml, "serie", &ident.serie.to_string())?;
                        tag(xml, "nDPS", &ident.numero.to_string())?;
                        tag(xml, "dCompet", &ident.competencia.to_string())?;
                        tag(xml, "tpEmit", "1")?;
                        if ambiente == Ambiente::ProducaoRestrita {
                            tag(xml, "finNFSe", "0")?;
                        }
                        tag(xml, "cLocEmi", &ident.municipio_emissao)?;
                        if let Some(subst) = &self.substituicao {
                            subst.escrever(xml)?;
                        }
                        escrever_prestador(xml, &prestador)?;
                        if let Some(tomador) = &self.tomador {
                            xml.create_element("toma").write_inner_content(|xml| {
                                tomador.documento.escrever(xml)?;
                                tag(xml, "xNome", &tomador.nome)
                            })?;
                        }
                        if ambiente == Ambiente::ProducaoRestrita {
                            // Este builder cobre o serviço destinado ao próprio adquirente.
                            tag(xml, "indDest", "0")?;
                        }
                        escrever_servico(xml, ambiente, &servico)?;
                        escrever_valores(xml, servico.valor, desconto, tributacao.total)?;
                        if let Some(ibs_cbs) = &self.ibs_cbs {
                            ibs_cbs.escrever(xml, ambiente)?;
                        }
                        Ok(())
                    })?;
                Ok(())
            })?;
        let xml = String::from_utf8(xml.into_inner()).map_err(|e| DfeError::Xml(e.to_string()))?;
        Ok(DpsGerada { ambiente, id, xml })
    }
}

impl Substituicao {
    /// Confere a chave como a regra E0042: dígito verificador e, nas posições do município
    /// (1–7), do tipo de inscrição (9) e da inscrição (10–23), os mesmos valores do Id da DPS.
    /// A inscrição já foi validada para o ambiente, então as letras do CNPJ alfanumérico só
    /// passam em produção restrita. O código numérico (posições 41–49) também aceita letras só
    /// em produção restrita: a SEFIN 1.8.0 de lá passou a gerá-lo alfanumérico (leiaute 1.02).
    fn validar(
        &self,
        ambiente: Ambiente,
        municipio: &str,
        tipo: u8,
        inscricao: &str,
    ) -> Result<()> {
        let chave = self.chave_substituida.as_str();
        let numerico = |faixa: std::ops::Range<usize>| {
            chave
                .get(faixa)
                .is_some_and(|s| s.bytes().all(|c| c.is_ascii_digit()))
        };
        let dv_confere = || {
            crate::interno::chave_acesso::ChaveAcesso::gerar_dv(&chave[..49])
                .is_ok_and(|dv| chave[49..] == dv.to_string())
        };
        let codigo = chave.get(40..49).is_some_and(|s| {
            s.bytes().all(|c| {
                c.is_ascii_digit()
                    || (ambiente == Ambiente::ProducaoRestrita && c.is_ascii_uppercase())
            })
        });
        if chave.len() != 50
            || !chave.is_ascii()
            || !numerico(7..9)
            || !numerico(23..40)
            || !codigo
            || !numerico(49..50)
        {
            return Err(invalido("chSubstda"));
        }
        if &chave[..7] != municipio
            || chave[8..9] != tipo.to_string()
            || &chave[9..23] != inscricao
        {
            return Err(DfeError::Validacao(
                "DPS: a chave da NFS-e substituída (chSubstda) não é do mesmo município e \
                 prestador desta DPS (E0042)"
                    .into(),
            ));
        }
        if !dv_confere() {
            return Err(DfeError::Validacao(
                "DPS: dígito verificador da chave da NFS-e substituída (chSubstda) inválido (E0042)"
                    .into(),
            ));
        }
        match &self.descricao {
            Some(descricao) => {
                let descricao = descricao.trim();
                texto("xMotivo", descricao, 255)?;
                if descricao.chars().count() < 15 {
                    return Err(DfeError::Validacao(
                        "DPS: a descrição do motivo da substituição (xMotivo) deve ter de 15 a \
                         255 caracteres"
                            .into(),
                    ));
                }
            }
            None if self.motivo == MotivoSubstituicao::Outros => {
                return Err(DfeError::Validacao(
                    "DPS: o motivo 99 (Outros) da substituição exige a descrição (xMotivo) (E0078)"
                        .into(),
                ));
            }
            None => {}
        }
        Ok(())
    }

    fn escrever(&self, xml: &mut Writer<Vec<u8>>) -> io::Result<()> {
        xml.create_element("subst").write_inner_content(|xml| {
            tag(xml, "chSubstda", &self.chave_substituida)?;
            tag(xml, "cMotivo", self.motivo.codigo())?;
            if let Some(descricao) = &self.descricao {
                tag(xml, "xMotivo", descricao.trim())?;
            }
            Ok(())
        })?;
        Ok(())
    }
}

impl TributacaoIbsCbs {
    fn validar(&self, ambiente: Ambiente, servico: &Servico, competencia: NaiveDate) -> Result<()> {
        if competencia.year() < 2026 {
            return Err(DfeError::Validacao(
                "DPS: a declaração de IBS/CBS exige competência a partir de 2026 (E0850)".into(),
            ));
        }
        if servico.codigo_nbs.is_none() {
            return Err(invalido("cNBS para a declaração de IBS/CBS"));
        }
        match &self.codigo_indicador_operacao {
            Some(codigo) => digitos("cIndOp", codigo, 6)?,
            None if ambiente == Ambiente::Producao => return Err(invalido("cIndOp")),
            None => {}
        }
        digitos("CST", &self.cst, 3)?;
        digitos("cClassTrib", &self.codigo_classificacao_tributaria, 6)?;
        if !self.codigo_classificacao_tributaria.starts_with(&self.cst) {
            return Err(DfeError::Validacao(
                "DPS: o cClassTrib informado não pertence ao CST do IBS/CBS (E0959)".into(),
            ));
        }
        Ok(())
    }

    fn escrever(&self, xml: &mut Writer<Vec<u8>>, ambiente: Ambiente) -> io::Result<()> {
        xml.create_element("IBSCBS").write_inner_content(|xml| {
            // Na NT 004, finalidade e destinatário ficam dentro de IBSCBS.
            if ambiente == Ambiente::Producao {
                tag(xml, "finNFSe", "0")?;
            }
            if let Some(consumo_pessoal) = self.consumo_pessoal {
                tag(xml, "indFinal", if consumo_pessoal { "1" } else { "0" })?;
            }
            if let Some(codigo) = &self.codigo_indicador_operacao {
                tag(xml, "cIndOp", codigo)?;
            }
            if ambiente == Ambiente::Producao {
                tag(xml, "indDest", "0")?;
            }
            xml.create_element("valores").write_inner_content(|xml| {
                xml.create_element("trib").write_inner_content(|xml| {
                    let classificar = |xml: &mut Writer<Vec<u8>>| {
                        tag(xml, "CST", &self.cst)?;
                        tag(xml, "cClassTrib", &self.codigo_classificacao_tributaria)
                    };
                    if ambiente == Ambiente::Producao {
                        xml.create_element("gIBSCBS").write_inner_content(classificar)?;
                    } else {
                        classificar(xml)?;
                    }
                    Ok(())
                })?;
                Ok(())
            })?;
            Ok(())
        })?;
        Ok(())
    }
}

impl Documento {
    pub(super) fn validar(&self, ambiente: Ambiente) -> Result<()> {
        match self {
            Self::Cpf(cpf)
                if cpf.len() == 11
                    && cpf.bytes().all(|c| c.is_ascii_digit())
                    && validate_cpf(cpf) =>
            {
                Ok(())
            }
            Self::Cnpj(cnpj)
                if cnpj.len() == 14
                    && cnpj.bytes().all(|c| {
                        c.is_ascii_digit()
                            || (ambiente == Ambiente::ProducaoRestrita && c.is_ascii_uppercase())
                    })
                    && validate_cnpj(cnpj) =>
            {
                Ok(())
            }
            Self::Cpf(_) => Err(invalido("CPF")),
            Self::Cnpj(_) => Err(invalido("CNPJ para o ambiente selecionado")),
        }
    }

    fn escrever(&self, xml: &mut Writer<Vec<u8>>) -> io::Result<()> {
        match self {
            Self::Cpf(cpf) => tag(xml, "CPF", cpf),
            Self::Cnpj(cnpj) => tag(xml, "CNPJ", cnpj),
        }
    }
}

fn escrever_prestador(xml: &mut Writer<Vec<u8>>, prestador: &Prestador) -> io::Result<()> {
    xml.create_element("prest").write_inner_content(|xml| {
        prestador.documento.escrever(xml)?;
        if let Some(im) = &prestador.inscricao_municipal {
            tag(xml, "IM", im)?;
        }
        xml.create_element("regTrib").write_inner_content(|xml| {
            match prestador.regime {
                RegimeTributario::Mei => tag(xml, "opSimpNac", "2")?,
                RegimeTributario::SimplesNacional => {
                    tag(xml, "opSimpNac", "3")?;
                    tag(xml, "regApTribSN", "1")?;
                }
            }
            tag(xml, "regEspTrib", "0")
        })?;
        Ok(())
    })?;
    Ok(())
}

fn escrever_servico(
    xml: &mut Writer<Vec<u8>>,
    ambiente: Ambiente,
    servico: &Servico,
) -> io::Result<()> {
    xml.create_element("serv").write_inner_content(|xml| {
        xml.create_element("locPrest")
            .write_inner_content(|xml| tag(xml, "cLocPrestacao", &servico.municipio_prestacao))?;
        xml.create_element("cServ").write_inner_content(|xml| {
            tag(xml, "cTribNac", &servico.codigo_tributacao_nacional)?;
            if let Some(codigo) = &servico.codigo_tributacao_municipal {
                tag(xml, "cTribMun", codigo)?;
            }
            if ambiente == Ambiente::Producao {
                tag(xml, "xDescServ", &servico.descricao)?;
            }
            if let Some(codigo) = &servico.codigo_nbs {
                tag(xml, "cNBS", codigo)?;
            }
            if ambiente == Ambiente::ProducaoRestrita {
                tag(xml, "xDescServ", &servico.descricao)?;
            }
            Ok(())
        })?;
        Ok(())
    })?;
    Ok(())
}

fn escrever_valores(
    xml: &mut Writer<Vec<u8>>,
    valor: Decimal,
    desconto: Decimal,
    total: TotalTributos,
) -> io::Result<()> {
    xml.create_element("valores").write_inner_content(|xml| {
        xml.create_element("vServPrest")
            .write_inner_content(|xml| tag(xml, "vServ", &format!("{valor:.2}")))?;
        if !desconto.is_zero() {
            xml.create_element("vDescCondIncond")
                .write_inner_content(|xml| tag(xml, "vDescIncond", &format!("{desconto:.2}")))?;
        }
        xml.create_element("trib").write_inner_content(|xml| {
            xml.create_element("tribMun").write_inner_content(|xml| {
                tag(xml, "tribISSQN", "1")?;
                tag(xml, "tpRetISSQN", "1")
            })?;
            xml.create_element("totTrib")
                .write_inner_content(|xml| match total {
                    TotalTributos::NaoInformado => tag(xml, "indTotTrib", "0"),
                    TotalTributos::PercentualSimplesNacional(p) => {
                        tag(xml, "pTotTribSN", &format!("{p:.2}"))
                    }
                })?;
            Ok(())
        })?;
        Ok(())
    })?;
    Ok(())
}

/// Escreve o texto já na forma canônica (C14N): só `&`, `<` e `>` viram entidade, e a quebra
/// de linha sai como LF. O digest da assinatura é calculado sobre este texto; o `&quot;` do
/// escape padrão do `quick-xml` divergiria do C14N que a SEFIN aplica (rejeição E0714).
pub(super) fn tag(xml: &mut Writer<Vec<u8>>, nome: &str, valor: &str) -> io::Result<()> {
    let valor = valor.replace("\r\n", "\n").replace('\r', "\n");
    xml.create_element(nome)
        .write_text_content(BytesText::from_escaped(partial_escape(valor.as_str())))?;
    Ok(())
}

fn invalido(campo: &str) -> DfeError {
    DfeError::Validacao(format!("DPS: {campo} ausente ou inválido"))
}

fn digitos(campo: &str, valor: &str, tamanho: usize) -> Result<()> {
    if valor.len() != tamanho || !valor.bytes().all(|c| c.is_ascii_digit()) {
        return Err(invalido(campo));
    }
    Ok(())
}

fn texto(campo: &str, valor: &str, max: usize) -> Result<()> {
    if valor.trim().is_empty() || valor.chars().count() > max
        || !valor.chars().all(|c| matches!(c,
            '\t' | '\n' | '\r' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}'
        ))
    {
        return Err(invalido(campo));
    }
    Ok(())
}

fn decimal(campo: &str, valor: Decimal, limite: u64) -> Result<()> {
    if valor < Decimal::ZERO || valor >= Decimal::from(limite) || valor.normalize().scale() > 2 {
        return Err(invalido(campo));
    }
    Ok(())
}
