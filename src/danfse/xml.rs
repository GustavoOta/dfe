//! Leitura do XML autorizado da NFS-e (`NFSe/infNFSe` v1.01, com a DPS embutida).
//!
//! Só os caminhos que o DANFSe imprime. Folhas são `Option<String>`: a apresentação decide o
//! traço e o formato. Os leiautes de produção e de produção restrita convivem aqui (ex.: o CST
//! do IBS/CBS fica em `trib/gIBSCBS` na produção e direto em `trib` na restrita).

use crate::error::{DfeError, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use serde::Deserialize;

/// Teto do XML de entrada, o mesmo do gerador da Receita.
pub(super) const TAMANHO_MAXIMO: usize = 5 * 1024 * 1024;

pub(super) type Txt = Option<String>;

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct Nfse {
    #[serde(rename = "infNFSe")]
    pub inf: InfNfse,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct InfNfse {
    #[serde(rename = "@Id")]
    pub id: Txt,
    #[serde(rename = "xLocPrestacao")]
    pub x_loc_prestacao: Txt,
    #[serde(rename = "nNFSe")]
    pub n_nfse: Txt,
    #[serde(rename = "cLocIncid")]
    pub c_loc_incid: Txt,
    #[serde(rename = "xLocIncid")]
    pub x_loc_incid: Txt,
    #[serde(rename = "xTribNac")]
    pub x_trib_nac: Txt,
    #[serde(rename = "xTribMun")]
    pub x_trib_mun: Txt,
    #[serde(rename = "ambGer")]
    pub amb_ger: Txt,
    #[serde(rename = "cStat")]
    pub c_stat: Txt,
    #[serde(rename = "dhProc")]
    pub dh_proc: Txt,
    pub emit: Emitente,
    pub valores: ValoresNfse,
    #[serde(rename = "IBSCBS")]
    pub ibscbs: Option<IbsCbsNfse>,
    #[serde(rename = "DPS")]
    pub dps: Dps,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct Emitente {
    #[serde(rename = "CNPJ")]
    pub cnpj: Txt,
    #[serde(rename = "CPF")]
    pub cpf: Txt,
    #[serde(rename = "NIF")]
    pub nif: Txt,
    #[serde(rename = "IM")]
    pub im: Txt,
    #[serde(rename = "xNome")]
    pub x_nome: Txt,
    pub fone: Txt,
    pub email: Txt,
    #[serde(rename = "enderNac")]
    pub ender_nac: EnderecoNacional,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct EnderecoNacional {
    #[serde(rename = "xLgr")]
    pub x_lgr: Txt,
    pub nro: Txt,
    #[serde(rename = "xCpl")]
    pub x_cpl: Txt,
    #[serde(rename = "xBairro")]
    pub x_bairro: Txt,
    #[serde(rename = "cMun")]
    pub c_mun: Txt,
    #[serde(rename = "UF")]
    pub uf: Txt,
    #[serde(rename = "CEP")]
    pub cep: Txt,
}

/// Tomador, intermediário e destinatário (`TCInfoPessoa`).
#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct Pessoa {
    #[serde(rename = "CNPJ")]
    pub cnpj: Txt,
    #[serde(rename = "CPF")]
    pub cpf: Txt,
    #[serde(rename = "NIF")]
    pub nif: Txt,
    #[serde(rename = "IM")]
    pub im: Txt,
    #[serde(rename = "xNome")]
    pub x_nome: Txt,
    pub fone: Txt,
    pub email: Txt,
    pub end: Option<Endereco>,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct Endereco {
    #[serde(rename = "endNac")]
    pub end_nac: Option<EndNac>,
    #[serde(rename = "xLgr")]
    pub x_lgr: Txt,
    pub nro: Txt,
    #[serde(rename = "xCpl")]
    pub x_cpl: Txt,
    #[serde(rename = "xBairro")]
    pub x_bairro: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct EndNac {
    #[serde(rename = "cMun")]
    pub c_mun: Txt,
    #[serde(rename = "CEP")]
    pub cep: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct ValoresNfse {
    #[serde(rename = "vCalcDR")]
    pub v_calc_dr: Txt,
    #[serde(rename = "tpBM")]
    pub tp_bm: Txt,
    #[serde(rename = "vCalcBM")]
    pub v_calc_bm: Txt,
    #[serde(rename = "vBC")]
    pub v_bc: Txt,
    #[serde(rename = "pAliqAplic")]
    pub p_aliq_aplic: Txt,
    #[serde(rename = "vISSQN")]
    pub v_issqn: Txt,
    #[serde(rename = "vTotalRet")]
    pub v_total_ret: Txt,
    #[serde(rename = "vLiq")]
    pub v_liq: Txt,
}

/// IBS/CBS calculado pela SEFIN (`infNFSe/IBSCBS`).
#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct IbsCbsNfse {
    #[serde(rename = "cLocalidadeIncid")]
    pub c_localidade_incid: Txt,
    #[serde(rename = "xLocalidadeIncid")]
    pub x_localidade_incid: Txt,
    pub valores: ValoresIbsCbs,
    #[serde(rename = "totCIBS")]
    pub tot: TotIbsCbs,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct ValoresIbsCbs {
    #[serde(rename = "vBC")]
    pub v_bc: Txt,
    #[serde(rename = "vCalcReeRepRes")]
    pub v_calc_ree_rep_res: Txt,
    pub uf: AliquotaIbsCbs,
    pub mun: AliquotaIbsCbs,
    pub fed: AliquotaIbsCbs,
}

/// Os três grupos (`uf`, `mun`, `fed`) com os nomes de cada um.
#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct AliquotaIbsCbs {
    #[serde(rename = "pIBSUF", alias = "pIBSMun", alias = "pCBS")]
    pub aliquota: Txt,
    #[serde(rename = "pAliqEfetUF", alias = "pAliqEfetMun", alias = "pAliqEfetCBS")]
    pub efetiva: Txt,
    #[serde(rename = "pRedAliqUF", alias = "pRedAliqMun", alias = "pRedAliqCBS")]
    pub reducao: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct TotIbsCbs {
    #[serde(rename = "vTotNF")]
    pub v_tot_nf: Txt,
    #[serde(rename = "gIBS")]
    pub g_ibs: TotIbs,
    #[serde(rename = "gCBS")]
    pub g_cbs: TotCbs,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct TotIbs {
    #[serde(rename = "vIBSTot")]
    pub v_ibs_tot: Txt,
    #[serde(rename = "gIBSUFTot")]
    pub uf: TotIbsUf,
    #[serde(rename = "gIBSMunTot")]
    pub mun: TotIbsMun,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct TotIbsUf {
    #[serde(rename = "vIBSUF")]
    pub valor: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct TotIbsMun {
    #[serde(rename = "vIBSMun")]
    pub valor: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct TotCbs {
    #[serde(rename = "vCBS")]
    pub v_cbs: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct Dps {
    #[serde(rename = "infDPS")]
    pub inf: InfDps,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct InfDps {
    #[serde(rename = "tpAmb")]
    pub tp_amb: Txt,
    #[serde(rename = "dhEmi")]
    pub dh_emi: Txt,
    pub serie: Txt,
    #[serde(rename = "nDPS")]
    pub n_dps: Txt,
    #[serde(rename = "dCompet")]
    pub d_compet: Txt,
    #[serde(rename = "tpEmit")]
    pub tp_emit: Txt,
    /// Leiaute da produção restrita: `finNFSe` direto no `infDPS`.
    #[serde(rename = "finNFSe")]
    pub fin_nfse: Txt,
    pub subst: Option<Subst>,
    pub prest: Option<Prestador>,
    pub toma: Option<Pessoa>,
    pub interm: Option<Pessoa>,
    pub serv: Servico,
    pub valores: ValoresDps,
    #[serde(rename = "IBSCBS")]
    pub ibscbs: Option<IbsCbsDps>,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct Subst {
    #[serde(rename = "chSubstda")]
    pub ch_substda: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct Prestador {
    #[serde(rename = "regTrib")]
    pub reg_trib: RegTrib,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct RegTrib {
    #[serde(rename = "opSimpNac")]
    pub op_simp_nac: Txt,
    #[serde(rename = "regApTribSN")]
    pub reg_ap_trib_sn: Txt,
    #[serde(rename = "regEspTrib")]
    pub reg_esp_trib: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct Servico {
    #[serde(rename = "locPrest")]
    pub loc_prest: LocPrest,
    #[serde(rename = "cServ")]
    pub c_serv: CServ,
    pub obra: Obra,
    #[serde(rename = "atvEvento")]
    pub atv_evento: AtvEvento,
    #[serde(rename = "infoCompl")]
    pub info_compl: InfoCompl,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct LocPrest {
    #[serde(rename = "cLocPrestacao")]
    pub c_loc_prestacao: Txt,
    #[serde(rename = "cPaisPrestacao")]
    pub c_pais_prestacao: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct CServ {
    #[serde(rename = "cTribNac")]
    pub c_trib_nac: Txt,
    #[serde(rename = "cTribMun")]
    pub c_trib_mun: Txt,
    #[serde(rename = "xDescServ")]
    pub x_desc_serv: Txt,
    #[serde(rename = "cNBS")]
    pub c_nbs: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct Obra {
    #[serde(rename = "cObra")]
    pub c_obra: Txt,
    #[serde(rename = "inscImobFisc")]
    pub insc_imob_fisc: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct AtvEvento {
    #[serde(rename = "idAtvEvt")]
    pub id_atv_evt: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct InfoCompl {
    #[serde(rename = "idDocTec")]
    pub id_doc_tec: Txt,
    #[serde(rename = "docRef")]
    pub doc_ref: Txt,
    #[serde(rename = "xPed")]
    pub x_ped: Txt,
    #[serde(rename = "gItemPed")]
    pub g_item_ped: ItemPed,
    #[serde(rename = "xInfComp")]
    pub x_inf_comp: Txt,
    #[serde(rename = "xOutInf")]
    pub x_out_inf: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct ItemPed {
    #[serde(rename = "xItemPed")]
    pub x_item_ped: Vec<String>,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct ValoresDps {
    #[serde(rename = "vServPrest")]
    pub v_serv_prest: VServPrest,
    #[serde(rename = "vDescCondIncond")]
    pub v_desc: VDesc,
    #[serde(rename = "vDedRed")]
    pub v_ded_red: VDedRed,
    pub trib: Trib,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct VServPrest {
    #[serde(rename = "vServ")]
    pub v_serv: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct VDesc {
    #[serde(rename = "vDescIncond")]
    pub v_desc_incond: Txt,
    #[serde(rename = "vDescCond")]
    pub v_desc_cond: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct VDedRed {
    #[serde(rename = "vDR")]
    pub v_dr: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct Trib {
    #[serde(rename = "tribMun")]
    pub trib_mun: Option<TribMun>,
    #[serde(rename = "tribFed")]
    pub trib_fed: Option<TribFed>,
    #[serde(rename = "totTrib")]
    pub tot_trib: TotTrib,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct TribMun {
    #[serde(rename = "tribISSQN")]
    pub trib_issqn: Txt,
    #[serde(rename = "cPaisResult")]
    pub c_pais_result: Txt,
    #[serde(rename = "tpImunidade")]
    pub tp_imunidade: Txt,
    #[serde(rename = "exigSusp")]
    pub exig_susp: ExigSusp,
    #[serde(rename = "BM")]
    pub bm: Bm,
    #[serde(rename = "tpRetISSQN")]
    pub tp_ret_issqn: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct ExigSusp {
    #[serde(rename = "tpSusp")]
    pub tp_susp: Txt,
    #[serde(rename = "nProcesso")]
    pub n_processo: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct Bm {
    #[serde(rename = "vRedBCBM")]
    pub v_red_bc_bm: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct TribFed {
    pub piscofins: Option<PisCofins>,
    #[serde(rename = "vRetCP")]
    pub v_ret_cp: Txt,
    #[serde(rename = "vRetIRRF")]
    pub v_ret_irrf: Txt,
    #[serde(rename = "vRetCSLL")]
    pub v_ret_csll: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct PisCofins {
    #[serde(rename = "vPis")]
    pub v_pis: Txt,
    #[serde(rename = "vCofins")]
    pub v_cofins: Txt,
    #[serde(rename = "tpRetPisCofins")]
    pub tp_ret_pis_cofins: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct TotTrib {
    #[serde(rename = "vTotTrib")]
    pub v_tot_trib: TotTribValores,
    #[serde(rename = "pTotTrib")]
    pub p_tot_trib: TotTribPercentuais,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct TotTribValores {
    #[serde(rename = "vTotTribFed")]
    pub fed: Txt,
    #[serde(rename = "vTotTribEst")]
    pub est: Txt,
    #[serde(rename = "vTotTribMun")]
    pub mun: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct TotTribPercentuais {
    #[serde(rename = "pTotTribFed")]
    pub fed: Txt,
    #[serde(rename = "pTotTribEst")]
    pub est: Txt,
    #[serde(rename = "pTotTribMun")]
    pub mun: Txt,
}

/// IBS/CBS declarado na DPS (`infDPS/IBSCBS`).
#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct IbsCbsDps {
    /// Leiaute de produção: `finNFSe` dentro do grupo.
    #[serde(rename = "finNFSe")]
    pub fin_nfse: Txt,
    #[serde(rename = "cIndOp")]
    pub c_ind_op: Txt,
    pub imovel: Option<Imovel>,
    pub dest: Option<Pessoa>,
    pub valores: ValoresIbsCbsDps,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct Imovel {
    #[serde(rename = "inscImobFisc")]
    pub insc_imob_fisc: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct ValoresIbsCbsDps {
    pub trib: TribIbsCbsDps,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct TribIbsCbsDps {
    /// Produção: `trib/gIBSCBS/{CST,cClassTrib}`.
    #[serde(rename = "gIBSCBS")]
    pub g_ibscbs: Option<ClassificacaoIbsCbs>,
    /// Produção restrita: `trib/{CST,cClassTrib}`.
    #[serde(rename = "CST")]
    pub cst: Txt,
    #[serde(rename = "cClassTrib")]
    pub c_class_trib: Txt,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub(super) struct ClassificacaoIbsCbs {
    #[serde(rename = "CST")]
    pub cst: Txt,
    #[serde(rename = "cClassTrib")]
    pub c_class_trib: Txt,
}

/// Lê o XML autorizado. Recusa entrada vazia, grande demais, com DOCTYPE, raiz diferente de
/// `NFSe` (DPS solta, NF-e) ou sem o `Id` do `infNFSe`.
pub(super) fn ler(xml: &str) -> Result<Nfse> {
    if xml.trim().is_empty() {
        return Err(invalido("XML vazio"));
    }
    if xml.len() > TAMANHO_MAXIMO {
        return Err(invalido("XML maior que 5 MiB"));
    }
    let raiz = raiz(xml)?;
    if raiz != "NFSe" {
        return Err(invalido(&format!(
            "a raiz do XML é <{raiz}>; o DANFSe é gerado do XML autorizado da NFS-e (<NFSe>)"
        )));
    }
    let nfse: Nfse =
        quick_xml::de::from_str(xml).map_err(|e| DfeError::Xml(format!("DANFSe: {e}")))?;
    let id = nfse.inf.id.as_deref().map(str::trim).unwrap_or_default();
    if id.is_empty() {
        return Err(invalido("infNFSe sem o atributo Id"));
    }
    Ok(nfse)
}

fn raiz(xml: &str) -> Result<String> {
    let mut leitor = Reader::from_str(xml);
    loop {
        match leitor.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                return Ok(String::from_utf8_lossy(e.local_name().as_ref()).into_owned())
            }
            Ok(Event::DocType(_)) => return Err(invalido("XML com DOCTYPE não é aceito")),
            Ok(Event::Eof) => return Err(invalido("XML sem elemento raiz")),
            Ok(_) => {}
            Err(e) => return Err(DfeError::Xml(format!("DANFSe: {e}"))),
        }
    }
}

fn invalido(motivo: &str) -> DfeError {
    DfeError::Validacao(format!("DANFSe: {motivo}"))
}
