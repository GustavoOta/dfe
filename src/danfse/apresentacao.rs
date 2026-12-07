//! Do XML lido para os textos do DANFSe: o que vai em cada campo, já formatado.
//!
//! Porte do apresentador do gerador de DANFSe da Receita Federal (NT 008 v1.02), com as mesmas
//! regras de traço, supressão de blocos e montagem das informações complementares.

use super::municipios::municipio;
use super::xml::{Nfse, Pessoa, Txt};
use super::SituacaoDanfse;
use rust_decimal::{Decimal, RoundingStrategy};
use std::str::FromStr;

const URL_CONSULTA_PUBLICA: &str = "https://www.nfse.gov.br/ConsultaPublica/?tpc=1&chave=";
const MAX_DESCRICAO: usize = 1300;
const MAX_INFO_COMPL: usize = 2000;
const TRACO: &str = "-";

#[derive(Default, Debug)]
pub(super) struct Parte {
    pub documento: String,
    pub inscricao_municipal: String,
    pub telefone: String,
    pub nome: String,
    pub municipio_uf: String,
    pub ibge_cep: String,
    pub endereco: String,
    pub email: String,
    pub simples_nacional: String,
    pub regime_apuracao_sn: String,
    /// `None`: bloco desenhado. `Some(msg)`: bloco suprimido com a mensagem.
    pub supressao: Option<String>,
}

#[derive(Default, Debug)]
pub(super) struct Municipal {
    pub trib_issqn: String,
    pub municipio_incidencia: String,
    pub reg_esp_trib: String,
    pub tp_imunidade: String,
    pub suspensao: String,
    pub processo_suspensao: String,
    pub beneficio: String,
    pub calculo_bm: String,
    pub deducoes: String,
    pub desconto_incond: String,
    pub bc_issqn: String,
    pub aliquota: String,
    pub retencao: String,
    pub issqn: String,
    pub supressao: Option<String>,
}

#[derive(Default, Debug)]
pub(super) struct Federal {
    pub irrf: String,
    pub contrib_previd: String,
    pub contrib_sociais: String,
    pub pis: String,
    pub cofins: String,
    pub descricao_retencao: String,
    pub exibir_pis_cofins: bool,
}

#[derive(Default, Debug)]
pub(super) struct IbsCbs {
    pub cst_class_trib: String,
    pub ind_op_localidade: String,
    pub exclusoes: String,
    pub bc: String,
    pub reducoes: String,
    pub aliquotas_ibs: String,
    pub efetiva_mun: String,
    pub valor_mun: String,
    pub efetiva_uf: String,
    pub valor_uf: String,
    pub total_ibs: String,
    pub aliquota_cbs: String,
    pub efetiva_cbs: String,
    pub total_cbs: String,
}

#[derive(Default, Debug)]
pub(super) struct Totais {
    pub valor_servico: String,
    pub desconto_incond: String,
    pub desconto_cond: String,
    pub retencoes: String,
    pub liquido: String,
    pub total_ibscbs: String,
    pub liquido_ibscbs: String,
}

/// Tudo o que o PDF imprime, já em texto.
#[derive(Default, Debug)]
pub(super) struct Documento {
    pub marca_dagua: Option<&'static str>,
    pub municipio: String,
    pub uf: String,
    pub ambiente_gerador: String,
    pub tipo_ambiente: String,
    pub homologacao: bool,

    pub chave: String,
    pub qr_code: String,
    pub numero_nfse: String,
    pub competencia: String,
    pub emissao_nfse: String,
    pub numero_dps: String,
    pub serie_dps: String,
    pub emissao_dps: String,
    pub tipo_emitente: String,
    pub situacao: String,
    pub finalidade: String,

    pub emitente: Parte,
    pub tomador: Parte,
    pub destinatario: Parte,
    pub intermediario: Parte,

    pub codigo_tributacao: String,
    pub nbs: String,
    pub local_prestacao: String,
    pub descricao_tributacao: String,
    pub descricao_servico: String,

    pub municipal: Municipal,
    pub federal: Federal,
    pub ibscbs: IbsCbs,
    pub totais: Totais,

    /// Informações complementares, com a linha de totais de tributos no fim.
    pub complementares: String,
    pub linha_tributos: String,
}

pub(super) fn apresentar(nota: &Nfse, situacao: SituacaoDanfse) -> Documento {
    let inf = &nota.inf;
    let dps = &inf.dps.inf;
    let chave = txt(&inf.id).replace("NFS", "");
    let (municipio_emit, uf_emit) = nome_municipio(&inf.emit.ender_nac.c_mun)
        .unwrap_or_else(|| (String::new(), txt(&inf.emit.ender_nac.uf)));
    let tp_amb = txt(&dps.tp_amb);
    let finalidade = dps
        .ibscbs
        .as_ref()
        .and_then(|i| i.fin_nfse.clone())
        .or_else(|| dps.fin_nfse.clone());

    let mut doc = Documento {
        marca_dagua: situacao.marca_dagua(),
        municipio: municipio_emit.clone(),
        uf: uf_emit.clone(),
        ambiente_gerador: mapa(&inf.amb_ger, AMBIENTE_GERADOR),
        tipo_ambiente: mapa(&dps.tp_amb, TIPO_AMBIENTE),
        homologacao: tp_amb == "2",
        qr_code: format!("{URL_CONSULTA_PUBLICA}{chave}"),
        chave: traco(&chave),
        numero_nfse: traco(&txt(&inf.n_nfse)),
        competencia: data(&dps.d_compet),
        emissao_nfse: data_hora(&inf.dh_proc),
        numero_dps: traco(&txt(&dps.n_dps)),
        serie_dps: traco(&txt(&dps.serie)),
        emissao_dps: data_hora(&dps.dh_emi),
        tipo_emitente: mapa(&dps.tp_emit, TIPO_EMITENTE),
        situacao: situacao_cstat(&inf.c_stat),
        finalidade: finalidade
            .map(|f| mapa(&Some(f), FINALIDADE))
            .unwrap_or_else(|| TRACO.into()),
        ..Default::default()
    };

    // Partes
    let emit = &inf.emit;
    let end = &emit.ender_nac;
    let reg = dps.prest.as_ref().map(|p| &p.reg_trib);
    doc.emitente = Parte {
        documento: traco(&documento(&[&emit.cnpj, &emit.cpf, &emit.nif])),
        inscricao_municipal: traco(&txt(&emit.im)),
        telefone: traco(&telefone(&txt(&emit.fone))),
        nome: traco(&txt(&emit.x_nome)),
        municipio_uf: municipio_uf(&municipio_emit, &uf_emit),
        ibge_cep: ibge_cep(&txt(&end.c_mun), &txt(&end.cep)),
        endereco: endereco(&[&end.x_lgr, &end.nro, &end.x_cpl, &end.x_bairro]),
        email: traco(&txt(&emit.email)),
        simples_nacional: reg
            .map(|r| mapa(&r.op_simp_nac, OPCAO_SIMPLES))
            .unwrap_or_else(|| TRACO.into()),
        regime_apuracao_sn: reg
            .map(|r| mapa(&r.reg_ap_trib_sn, REGIME_APURACAO_SN))
            .unwrap_or_else(|| TRACO.into()),
        supressao: None,
    };
    doc.tomador = match &dps.toma {
        Some(t) => parte(t),
        None => suprimida("TOMADOR/ADQUIRENTE DA OPERAÇÃO NÃO IDENTIFICADO NA NFS-e"),
    };
    let dest = dps.ibscbs.as_ref().and_then(|i| i.dest.as_ref());
    doc.destinatario = match dest {
        Some(d) if mesma_pessoa(dps.toma.as_ref(), d) => {
            suprimida("O DESTINATÁRIO É O PRÓPRIO TOMADOR/ADQUIRENTE DA OPERAÇÃO")
        }
        Some(d) => Parte {
            inscricao_municipal: String::new(),
            ..parte(d)
        },
        None => suprimida("DESTINATÁRIO DA OPERAÇÃO NÃO IDENTIFICADO NA NFS-e"),
    };
    doc.intermediario = match &dps.interm {
        Some(i) => parte(i),
        None => suprimida("INTERMEDIÁRIO DA OPERAÇÃO NÃO IDENTIFICADO NA NFS-e"),
    };

    // Serviço
    let cserv = &dps.serv.c_serv;
    let uf_prestacao = nome_municipio(&dps.serv.loc_prest.c_loc_prestacao)
        .map(|(_, uf)| uf)
        .unwrap_or_default();
    doc.codigo_tributacao = traco(&codigo_tributacao(
        &txt(&cserv.c_trib_nac),
        &txt(&cserv.c_trib_mun),
    ));
    doc.nbs = traco(&nbs(&txt(&cserv.c_nbs)));
    doc.local_prestacao = com_barra(&[
        txt(&inf.x_loc_prestacao),
        uf_prestacao,
        pais(&dps.serv.loc_prest.c_pais_prestacao),
    ]);
    doc.descricao_tributacao = traco(
        &[txt(&inf.x_trib_mun), txt(&inf.x_trib_nac)]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or_default(),
    );
    doc.descricao_servico = limitar(txt(&dps.serv.c_serv.x_desc_serv).trim(), MAX_DESCRICAO);

    doc.municipal = municipal(nota);
    doc.federal = federal(nota);
    doc.ibscbs = ibscbs(nota);
    doc.totais = totais(nota);

    doc.linha_tributos = linha_tributos(nota);
    doc.complementares = complementares(&texto_complementar(nota), &doc.linha_tributos);
    doc
}

fn municipal(nota: &Nfse) -> Municipal {
    let inf = &nota.inf;
    let dps = &inf.dps.inf;
    let vazio = Default::default();
    let trib = dps.valores.trib.trib_mun.as_ref().unwrap_or(&vazio);
    let v = &inf.valores;
    let calculo_bm = num(&v.v_calc_bm)
        .filter(|d| !d.is_zero())
        .or_else(|| num(&trib.bm.v_red_bc_bm));
    let reg_esp = dps
        .prest
        .as_ref()
        .and_then(|p| p.reg_trib.reg_esp_trib.clone());
    let (x_loc_incid, uf_incid) =
        nome_municipio(&inf.c_loc_incid).unwrap_or_else(|| (txt(&inf.x_loc_incid), String::new()));
    let exibir_opcionais = inteiro(&v.tp_bm) > 0
        || positivo(&v.v_calc_bm)
        || positivo(&dps.valores.v_ded_red.v_dr)
        || positivo(&dps.valores.v_desc.v_desc_incond);

    let mut m = Municipal {
        trib_issqn: mapa(&trib.trib_issqn, TRIBUTACAO_ISSQN),
        municipio_incidencia: com_barra(&[
            x_loc_incid.clone(),
            uf_incid.clone(),
            pais(&trib.c_pais_result),
        ]),
        reg_esp_trib: mapa(
            &Some(reg_esp.clone().unwrap_or_else(|| "0".into())),
            REGIME_ESPECIAL,
        ),
        tp_imunidade: mapa(&trib.tp_imunidade, TIPO_IMUNIDADE),
        suspensao: mapa(&trib.exig_susp.tp_susp, SUSPENSAO),
        processo_suspensao: traco(&txt(&trib.exig_susp.n_processo)),
        beneficio: mapa(&v.tp_bm, BENEFICIO_MUNICIPAL),
        calculo_bm: moeda_ou_traco(calculo_bm),
        deducoes: moeda_ou_traco(num(&dps.valores.v_ded_red.v_dr)),
        desconto_incond: moeda_ou_traco(num(&dps.valores.v_desc.v_desc_incond)),
        bc_issqn: moeda_ou_traco(num(&v.v_bc)),
        aliquota: num(&v.p_aliq_aplic)
            .filter(|d| !d.is_zero())
            .map(decimal_br)
            .unwrap_or_else(|| TRACO.into()),
        retencao: mapa(&trib.tp_ret_issqn, RETENCAO_ISSQN),
        issqn: moeda_ou_traco(num(&v.v_issqn)),
        supressao: None,
    };
    if !exibir_opcionais {
        m.beneficio = TRACO.into();
        m.calculo_bm = TRACO.into();
        m.deducoes = TRACO.into();
        m.desconto_incond = TRACO.into();
    }

    let tem_dados = dps.valores.trib.trib_mun.is_some()
        && (inteiro(&trib.trib_issqn) != 0
            || !x_loc_incid.is_empty()
            || !uf_incid.is_empty()
            || !txt(&trib.c_pais_result).is_empty()
            || reg_esp
                .as_deref()
                .is_some_and(|r| r.trim() != "0" && !r.trim().is_empty())
            || inteiro(&trib.tp_imunidade) != 0
            || inteiro(&trib.exig_susp.tp_susp) != 0
            || !txt(&trib.exig_susp.n_processo).is_empty()
            || inteiro(&v.tp_bm) != 0
            || calculo_bm.is_some_and(|d| !d.is_zero())
            || positivo(&dps.valores.v_ded_red.v_dr)
            || positivo(&dps.valores.v_desc.v_desc_incond)
            || positivo(&v.v_bc)
            || v.p_aliq_aplic.is_some()
            || inteiro(&trib.tp_ret_issqn) != 0
            || positivo(&v.v_issqn));
    if !tem_dados {
        m.supressao = Some("TRIBUTAÇÃO MUNICIPAL (ISSQN) - OPERAÇÃO NÃO SUJEITA AO ISSQN".into());
    }
    m
}

fn federal(nota: &Nfse) -> Federal {
    let dps = &nota.inf.dps.inf;
    let vazio = Default::default();
    let trib = dps.valores.trib.trib_fed.as_ref().unwrap_or(&vazio);
    let mut f = Federal {
        irrf: moeda_ou_traco(num(&trib.v_ret_irrf)),
        contrib_previd: moeda_ou_traco(num(&trib.v_ret_cp)),
        contrib_sociais: moeda_ou_traco(num(&trib.v_ret_csll)),
        pis: TRACO.into(),
        cofins: TRACO.into(),
        descricao_retencao: TRACO.into(),
        // PIS/COFINS próprios saem do DANFSe a partir de 2027 (NT 008).
        exibir_pis_cofins: txt(&dps.d_compet)
            .get(..10)
            .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
            .is_none_or(|d| d <= chrono::NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()),
    };
    if let Some(pc) = &trib.piscofins {
        let tp = inteiro(&pc.tp_ret_pis_cofins);
        if tp == 1 {
            // NT 008 §2.4.5: retidos → débito próprio zero e soma nas contribuições retidas.
            f.pis = moeda(Decimal::ZERO);
            f.cofins = moeda(Decimal::ZERO);
            let soma = [&trib.v_ret_csll, &pc.v_pis, &pc.v_cofins]
                .into_iter()
                .filter_map(num)
                .sum();
            f.contrib_sociais = moeda(soma);
        } else {
            f.pis = moeda_ou_traco(num(&pc.v_pis));
            f.cofins = moeda_ou_traco(num(&pc.v_cofins));
        }
        f.descricao_retencao = mapa(&Some(tp.to_string()), RETENCAO_PIS_COFINS);
    }
    f
}

fn ibscbs(nota: &Nfse) -> IbsCbs {
    let inf = &nota.inf;
    let dps = &inf.dps.inf;
    let vazio = Default::default();
    let calc = inf.ibscbs.as_ref().unwrap_or(&vazio);
    let (mut cst, mut class, mut ind_op) =
        (TRACO.to_string(), TRACO.to_string(), TRACO.to_string());
    if let (Some(_), Some(d)) = (&inf.ibscbs, &dps.ibscbs) {
        let t = &d.valores.trib;
        let (c, cl) = match &t.g_ibscbs {
            Some(g) => (txt(&g.cst), txt(&g.c_class_trib)),
            None => (txt(&t.cst), txt(&t.c_class_trib)),
        };
        cst = traco(&c);
        class = traco(&cl);
        ind_op = traco(&txt(&d.c_ind_op));
    }
    let (x_localidade, uf) = nome_municipio(&calc.c_localidade_incid)
        .unwrap_or_else(|| (txt(&calc.x_localidade_incid), String::new()));
    let val = &calc.valores;
    IbsCbs {
        cst_class_trib: valores_com_barra(&[cst, class]),
        ind_op_localidade: valores_com_barra(&[
            ind_op,
            traco(&txt(&calc.c_localidade_incid)),
            traco(&x_localidade),
            traco(&uf),
        ]),
        exclusoes: moeda_ou_traco(Some(exclusoes_reducoes(nota))),
        bc: moeda_ou_traco(num(&val.v_bc)),
        reducoes: valores_com_barra(&[
            percentual_ou_traco(num(&val.uf.reducao)),
            percentual_ou_traco(num(&val.mun.reducao)),
            percentual_ou_traco(num(&val.fed.reducao)),
        ]),
        aliquotas_ibs: valores_com_barra(&[
            percentual_ou_traco(num(&val.uf.aliquota)),
            percentual_ou_traco(num(&val.mun.aliquota)),
        ]),
        efetiva_mun: percentual_ou_traco(num(&val.mun.efetiva)),
        valor_mun: moeda_ou_traco(num(&calc.tot.g_ibs.mun.valor)),
        efetiva_uf: percentual_ou_traco(num(&val.uf.efetiva)),
        valor_uf: moeda_ou_traco(num(&calc.tot.g_ibs.uf.valor)),
        total_ibs: moeda_ou_traco(num(&calc.tot.g_ibs.v_ibs_tot)),
        aliquota_cbs: percentual_ou_traco(num(&val.fed.aliquota)),
        efetiva_cbs: percentual_ou_traco(num(&val.fed.efetiva)),
        total_cbs: moeda_ou_traco(num(&calc.tot.g_cbs.v_cbs)),
    }
}

/// Desconto incondicionado + ISSQN + deduções + reembolsos + PIS/COFINS (NT 008).
fn exclusoes_reducoes(nota: &Nfse) -> Decimal {
    let inf = &nota.inf;
    let dps = &inf.dps.inf.valores;
    let mut total = [
        &dps.v_desc.v_desc_incond,
        &inf.valores.v_issqn,
        &inf.valores.v_calc_dr,
    ]
    .into_iter()
    .filter_map(num)
    .sum::<Decimal>();
    if let Some(ibscbs) = &inf.ibscbs {
        total += num(&ibscbs.valores.v_calc_ree_rep_res).unwrap_or_default();
    }
    if let Some(pc) = dps
        .trib
        .trib_fed
        .as_ref()
        .and_then(|f| f.piscofins.as_ref())
    {
        total += num(&pc.v_pis).unwrap_or_default() + num(&pc.v_cofins).unwrap_or_default();
    }
    total
}

fn totais(nota: &Nfse) -> Totais {
    let inf = &nota.inf;
    let dps = &inf.dps.inf.valores;
    let (total_ibscbs, liquido_ibscbs) = match &inf.ibscbs {
        None => (TRACO.into(), TRACO.into()),
        Some(i) => {
            let soma = num(&i.tot.g_ibs.v_ibs_tot).unwrap_or_default()
                + num(&i.tot.g_cbs.v_cbs).unwrap_or_default();
            (
                moeda_ou_traco(Some(soma)),
                moeda_ou_traco(num(&i.tot.v_tot_nf)),
            )
        }
    };
    Totais {
        valor_servico: moeda(num(&dps.v_serv_prest.v_serv).unwrap_or_default()),
        desconto_incond: moeda_ou_traco(num(&dps.v_desc.v_desc_incond)),
        desconto_cond: moeda_ou_traco(num(&dps.v_desc.v_desc_cond)),
        retencoes: moeda_ou_traco(num(&inf.valores.v_total_ret)),
        liquido: moeda(num(&inf.valores.v_liq).unwrap_or_default()),
        total_ibscbs,
        liquido_ibscbs,
    }
}

/// Linha fixa da Lei 12.741/2012: valores se houver algum positivo, senão percentuais, senão
/// zeros.
fn linha_tributos(nota: &Nfse) -> String {
    let tot = &nota.inf.dps.inf.valores.trib.tot_trib;
    let prefixo = "Totais aproximados dos Tributos cfe. Lei nº 12.741/2012:";
    let v = [
        &tot.v_tot_trib.fed,
        &tot.v_tot_trib.est,
        &tot.v_tot_trib.mun,
    ]
    .map(|x| num(x).unwrap_or_default());
    if v.iter().any(|d| *d > Decimal::ZERO) {
        return format!(
            "{prefixo} Federais: {}; Estaduais: {}; Municipais: {};",
            moeda(v[0]),
            moeda(v[1]),
            moeda(v[2])
        );
    }
    let p = [
        &tot.p_tot_trib.fed,
        &tot.p_tot_trib.est,
        &tot.p_tot_trib.mun,
    ]
    .map(|x| num(x).unwrap_or_default());
    if p.iter().any(|d| *d > Decimal::ZERO) {
        return format!(
            "{prefixo} Federais: {}; Estaduais: {}; Municipais: {};",
            percentual(p[0]),
            percentual(p[1]),
            percentual(p[2])
        );
    }
    format!("{prefixo} Federais: R$ 0,00; Estaduais: R$ 0,00; Municipais: R$ 0,00;")
}

fn texto_complementar(nota: &Nfse) -> String {
    let dps = &nota.inf.dps.inf;
    let serv = &dps.serv;
    let ic = &serv.info_compl;
    let mut insc_imob = txt(&serv.obra.insc_imob_fisc);
    if insc_imob.is_empty() {
        if let Some(imovel) = dps.ibscbs.as_ref().and_then(|i| i.imovel.as_ref()) {
            insc_imob = txt(&imovel.insc_imob_fisc);
        }
    }
    let itens: Vec<String> = ic
        .g_item_ped
        .x_item_ped
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let campos = [
        ("Inf. Cont.:", txt(&ic.x_inf_comp)),
        (
            "NFS-e Subst.:",
            dps.subst
                .as_ref()
                .map(|s| txt(&s.ch_substda))
                .unwrap_or_default(),
        ),
        ("Doc. Ref.:", txt(&ic.doc_ref)),
        ("Cod. Obra:", txt(&serv.obra.c_obra)),
        ("Insc. Imob.:", insc_imob),
        ("Cod. Evt.:", txt(&serv.atv_evento.id_atv_evt)),
        ("Doc. Tec.:", txt(&ic.id_doc_tec)),
        ("Núm. Ped.:", txt(&ic.x_ped)),
        ("Item Ped.:", itens.join(", ")),
        ("Inf. A. T. Mun.:", txt(&ic.x_out_inf)),
    ];
    campos
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(rotulo, v)| format!("{rotulo} {v}"))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Texto base limitado a 1.997 caracteres + " | " + linha de tributos, que nunca é cortada.
fn complementares(base: &str, linha_tributos: &str) -> String {
    if base.is_empty() {
        return linha_tributos.to_string();
    }
    format!("{} | {linha_tributos}", limitar(base, MAX_INFO_COMPL))
}

fn limitar(texto: &str, maximo: usize) -> String {
    if texto.chars().count() <= maximo - 3 {
        return texto.to_string();
    }
    let corte: String = texto.chars().take(maximo - 3).collect();
    format!("{}...", corte.trim_end())
}

fn parte(p: &Pessoa) -> Parte {
    let (municipio_uf, ibge_cep, endereco_txt) = match &p.end {
        None => (TRACO.into(), TRACO.into(), TRACO.into()),
        Some(e) => {
            let (mun, cep) = match &e.end_nac {
                Some(n) => {
                    let (nome, uf) = nome_municipio(&n.c_mun).unwrap_or_default();
                    (
                        municipio_uf(&nome, &uf),
                        ibge_cep(&txt(&n.c_mun), &txt(&n.cep)),
                    )
                }
                None => (TRACO.into(), TRACO.into()),
            };
            (
                mun,
                cep,
                endereco(&[&e.x_lgr, &e.nro, &e.x_cpl, &e.x_bairro]),
            )
        }
    };
    Parte {
        documento: traco(&documento(&[&p.cnpj, &p.cpf, &p.nif])),
        inscricao_municipal: traco(&txt(&p.im)),
        telefone: traco(&telefone(&txt(&p.fone))),
        nome: traco(&txt(&p.x_nome)),
        municipio_uf,
        ibge_cep,
        endereco: endereco_txt,
        email: traco(&txt(&p.email)),
        ..Default::default()
    }
}

fn suprimida(mensagem: &str) -> Parte {
    Parte {
        supressao: Some(mensagem.into()),
        ..Default::default()
    }
}

fn mesma_pessoa(tomador: Option<&Pessoa>, dest: &Pessoa) -> bool {
    let Some(t) = tomador else { return false };
    [
        (&t.cnpj, &dest.cnpj),
        (&t.cpf, &dest.cpf),
        (&t.nif, &dest.nif),
    ]
    .iter()
    .any(|(a, b)| !txt(a).is_empty() && txt(a) == txt(b))
}

// ── Formatadores ────────────────────────────────────────────────────────────

fn txt(v: &Txt) -> String {
    v.as_deref().map(str::trim).unwrap_or_default().to_string()
}

fn traco(s: &str) -> String {
    if s.trim().is_empty() {
        TRACO.into()
    } else {
        s.trim().to_string()
    }
}

fn num(v: &Txt) -> Option<Decimal> {
    v.as_deref().and_then(|s| Decimal::from_str(s.trim()).ok())
}

fn positivo(v: &Txt) -> bool {
    num(v).is_some_and(|d| !d.is_zero())
}

fn inteiro(v: &Txt) -> i64 {
    v.as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

fn nome_municipio(c_mun: &Txt) -> Option<(String, String)> {
    municipio(&txt(c_mun)).map(|(n, uf)| (n.to_string(), uf.to_string()))
}

/// "1.234,56" com duas casas, meio para cima (regra fiscal do ecossistema).
fn decimal_br(v: Decimal) -> String {
    let v = v.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
    let texto = format!("{:.2}", v.abs());
    let (inteira, frac) = texto.split_once('.').unwrap_or((&texto, "00"));
    let mut agrupada = String::new();
    for (i, c) in inteira.chars().enumerate() {
        if i > 0 && (inteira.len() - i) % 3 == 0 {
            agrupada.push('.');
        }
        agrupada.push(c);
    }
    let sinal = if v.is_sign_negative() && !v.is_zero() {
        "-"
    } else {
        ""
    };
    format!("{sinal}{agrupada},{frac}")
}

fn moeda(v: Decimal) -> String {
    format!("R$ {}", decimal_br(v))
}

fn moeda_ou_traco(v: Option<Decimal>) -> String {
    match v {
        Some(d) if !d.is_zero() => moeda(d),
        _ => TRACO.into(),
    }
}

fn percentual(v: Decimal) -> String {
    let v = v.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
    format!("{:.2}%", v).replace('.', ",")
}

fn percentual_ou_traco(v: Option<Decimal>) -> String {
    match v {
        Some(d) if !d.is_zero() => percentual(d),
        _ => TRACO.into(),
    }
}

fn data(v: &Txt) -> String {
    let s = txt(v);
    match (s.get(0..4), s.get(5..7), s.get(8..10)) {
        (Some(a), Some(m), Some(d))
            if s.len() == 10
                && [a, m, d]
                    .iter()
                    .all(|p| p.bytes().all(|b| b.is_ascii_digit())) =>
        {
            format!("{d}/{m}/{a}")
        }
        _ => traco(&s),
    }
}

fn data_hora(v: &Txt) -> String {
    let s = txt(v);
    if s.len() == 10 {
        return data(v);
    }
    let (Some(dia), Some(hora)) = (s.get(..10), s.get(11..19)) else {
        return traco(&s);
    };
    if s.as_bytes().get(10) != Some(&b'T') {
        return s;
    }
    let dia_br = data(&Some(dia.to_string()));
    let hora_ok = hora.bytes().enumerate().all(|(i, b)| {
        if i == 2 || i == 5 {
            b == b':'
        } else {
            b.is_ascii_digit()
        }
    });
    if dia_br == dia || !hora_ok {
        return s;
    }
    format!("{dia_br} {hora}")
}

fn documento(opcoes: &[&Txt]) -> String {
    let doc = opcoes
        .iter()
        .map(|o| txt(o))
        .find(|s| !s.is_empty())
        .unwrap_or_default();
    if !doc.is_ascii() {
        return doc;
    }
    match doc.len() {
        11 => format!(
            "{}.{}.{}-{}",
            &doc[0..3],
            &doc[3..6],
            &doc[6..9],
            &doc[9..11]
        ),
        14 => format!(
            "{}.{}.{}/{}-{}",
            &doc[0..2],
            &doc[2..5],
            &doc[5..8],
            &doc[8..12],
            &doc[12..14]
        ),
        _ => doc,
    }
}

fn telefone(fone: &str) -> String {
    let d: String = fone.chars().filter(|c| c.is_ascii_digit()).collect();
    match d.len() {
        10 => format!("({}) {}-{}", &d[0..2], &d[2..6], &d[6..10]),
        11 => format!("({}) {}-{}", &d[0..2], &d[2..7], &d[7..11]),
        _ => d,
    }
}

fn municipio_uf(nome: &str, uf: &str) -> String {
    match (nome.trim(), uf.trim()) {
        ("", "") => TRACO.into(),
        (n, "") => n.into(),
        ("", u) => u.into(),
        (n, u) => format!("{n} / {u}"),
    }
}

fn ibge_cep(ibge: &str, cep: &str) -> String {
    let cep = if cep.len() == 8 && cep.is_ascii() {
        format!("{}.{}-{}", &cep[0..2], &cep[2..5], &cep[5..8])
    } else {
        cep.to_string()
    };
    match (ibge.trim(), cep.trim()) {
        ("", "") => TRACO.into(),
        (i, "") => i.into(),
        ("", c) => c.into(),
        (i, c) => format!("{i} / {c}"),
    }
}

fn endereco(partes: &[&Txt]) -> String {
    let v: Vec<String> = partes
        .iter()
        .map(|p| txt(p))
        .filter(|s| !s.is_empty())
        .collect();
    if v.is_empty() {
        TRACO.into()
    } else {
        v.join(", ")
    }
}

fn codigo_tributacao(nacional: &str, municipal: &str) -> String {
    let nacional = if nacional.len() == 6 && nacional.is_ascii() {
        format!(
            "{}.{}.{}",
            &nacional[0..2],
            &nacional[2..4],
            &nacional[4..6]
        )
    } else {
        nacional.to_string()
    };
    match (nacional.is_empty(), municipal.is_empty()) {
        (true, _) => municipal.to_string(),
        (false, true) => nacional,
        (false, false) => format!("{nacional} / {municipal}"),
    }
}

fn nbs(codigo: &str) -> String {
    let d: String = codigo.chars().filter(|c| c.is_ascii_digit()).collect();
    if d.len() != 9 {
        return codigo.to_string();
    }
    format!("{}.{}.{}.{}", &d[..1], &d[1..5], &d[5..7], &d[7..])
}

fn pais(c_pais: &Txt) -> String {
    let p = txt(c_pais).to_uppercase();
    if p.is_empty() {
        "BR".into()
    } else {
        p
    }
}

/// Cada parte vira traço se vazia; tudo traço → um traço só.
fn com_barra(partes: &[String]) -> String {
    let v: Vec<String> = partes.iter().map(|p| traco(p)).collect();
    if v.iter().all(|p| p == TRACO) {
        TRACO.into()
    } else {
        v.join(" / ")
    }
}

/// Como [`com_barra`], para valores já formatados.
fn valores_com_barra(partes: &[String]) -> String {
    com_barra(partes)
}

fn situacao_cstat(c_stat: &Txt) -> String {
    let c = txt(c_stat);
    match c.as_str() {
        "" => TRACO.into(),
        "100" => "NFS-e Regular".into(),
        "101" => "NFS-e Cancelada".into(),
        "102" => "NFS-e Substituída".into(),
        "103" => "NFS-e de Decisão Judicial ou Administrativa".into(),
        "104" => "NFS-e Emitida em Contingência".into(),
        "105" => "NFS-e de Ajuste".into(),
        _ => c,
    }
}

fn mapa(v: &Txt, tabela: &[(&str, &str)]) -> String {
    let chave = txt(v);
    let chave = chave.trim_start_matches('0');
    let chave = if chave.is_empty() && !txt(v).is_empty() {
        "0"
    } else {
        chave
    };
    tabela
        .iter()
        .find(|(k, _)| *k == chave)
        .map(|(_, d)| (*d).to_string())
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| TRACO.into())
}

const AMBIENTE_GERADOR: &[(&str, &str)] = &[
    ("1", "Ambiente de Produção"),
    ("2", "Ambiente de Homologação"),
];
const TIPO_AMBIENTE: &[(&str, &str)] = &[("1", "Produção"), ("2", "Homologação")];
const TIPO_EMITENTE: &[(&str, &str)] =
    &[("1", "Prestador"), ("2", "Tomador"), ("3", "Intermediário")];
const FINALIDADE: &[(&str, &str)] = &[
    ("0", "NFS-e regular"),
    ("1", "NFS-e de substituição"),
    ("2", "NFS-e de ajuste"),
];
const OPCAO_SIMPLES: &[(&str, &str)] = &[
    ("1", "1 - Não Optante"),
    ("2", "2 - Optante - MEI"),
    ("3", "3 - Optante - ME/EPP"),
];
const REGIME_APURACAO_SN: &[(&str, &str)] = &[
    (
        "1",
        "1 - Regime de apuração dos tributos federais e municipal pelo SN",
    ),
    (
        "2",
        "2 - Regime de apuração dos tributos federais pelo SN e ISSQN por fora do SN",
    ),
];
const TRIBUTACAO_ISSQN: &[(&str, &str)] = &[
    ("1", "Operação Tributável"),
    ("2", "Imunidade"),
    ("3", "Exportação de Serviço"),
    ("4", "Não Incidência"),
];
const REGIME_ESPECIAL: &[(&str, &str)] = &[
    ("0", "Nenhum"),
    ("1", "Ato Cooperado (Cooperativa)"),
    ("2", "Estimativa"),
    ("3", "Microempresa Municipal"),
    ("4", "Notário ou Registrador"),
    ("5", "Profissional Autônomo"),
    ("6", "Sociedade de Profissionais"),
    ("9", "Outros"),
];
const TIPO_IMUNIDADE: &[(&str, &str)] = &[
    ("0", ""),
    ("1", "Patrimônio, renda ou serviços, uns dos outros (CF88, Art 150, VI, a)"),
    ("2", "Templos de qualquer culto (CF88, Art 150, VI, b)"),
    ("3", "Patrimônio, renda ou serviços dos partidos políticos, inclusive suas fundações, das entidades sindicais dos trabalhadores, das instituições de educação e de assistência social, sem fins lucrativos, atendidos os requisitos da lei (CF88, Art 150, VI, c)"),
    ("4", "Livros, jornais, periódicos e o papel destinado a sua impressão (CF88, Art 150, VI, d)"),
    ("5", "Fonogramas e videofonogramas musicais produzidos no Brasil contendo obras musicais ou literomusicais de autores brasileiros e/ou obras em geral interpretadas por artistas brasileiros bem como os suportes materiais ou arquivos digitais que os contenham, salvo na etapa de replicação industrial de mídias ópticas de leitura a laser. (CF88, Art 150, VI, e)"),
];
const SUSPENSAO: &[(&str, &str)] = &[
    ("1", "Exigibilidade Suspensa por Decisão Judicial"),
    ("2", "Exigibilidade Suspensa por Processo Administrativo"),
];
const BENEFICIO_MUNICIPAL: &[(&str, &str)] = &[
    ("1", "Isenção"),
    ("2", "Redução da BC em 'ppBM' %'"),
    ("3", "Redução da BC em R$ 'vInfoBM'"),
    ("4", "Alíquota Diferenciada de 'aliqDifBM' %"),
];
const RETENCAO_ISSQN: &[(&str, &str)] = &[
    ("1", "Não Retido"),
    ("2", "Retido pelo Tomador"),
    ("3", "Retido pelo Intermediário"),
];
const RETENCAO_PIS_COFINS: &[(&str, &str)] = &[
    ("0", "PIS/COFINS/CSLL Não Retidos"),
    ("1", "PIS/COFINS Retidos"),
    ("2", "PIS/COFINS Não Retidos"),
    ("3", "PIS/COFINS/CSLL Retidos"),
    ("4", "PIS/COFINS Retidos, CSLL Não Retido"),
    ("5", "PIS Retido, COFINS/CSLL Não Retido"),
    ("6", "COFINS Retido, PIS/CSLL Não Retido"),
    ("7", "PIS Não Retido, COFINS/CSLL Retidos"),
    ("8", "PIS/COFINS Não Retidos, CSLL Retido"),
    ("9", "COFINS Não Retido, PIS/CSLL Retidos"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatadores_seguem_o_gerador_da_receita() {
        assert_eq!(moeda(Decimal::new(123456789, 2)), "R$ 1.234.567,89");
        assert_eq!(moeda(Decimal::new(100, 2)), "R$ 1,00");
        assert_eq!(moeda(Decimal::new(5, 3)), "R$ 0,01"); // meio para cima
        assert_eq!(moeda_ou_traco(Some(Decimal::ZERO)), "-");
        assert_eq!(percentual(Decimal::new(1120, 2)), "11,20%");
        assert_eq!(data(&Some("2026-12-07".into())), "07/12/2026");
        assert_eq!(
            data_hora(&Some("2026-12-07T10:57:34-03:00".into())),
            "07/12/2026 10:57:34"
        );
        assert_eq!(data_hora(&None), "-");
        assert_eq!(
            documento(&[&Some("12345678000195".into())]),
            "12.345.678/0001-95"
        );
        assert_eq!(
            documento(&[&None, &Some("52998224725".into())]),
            "529.982.247-25"
        );
        assert_eq!(telefone("13996145730"), "(13) 99614-5730");
        assert_eq!(ibge_cep("3529906", "11850000"), "3529906 / 11.850-000");
        assert_eq!(codigo_tributacao("140101", ""), "14.01.01");
        assert_eq!(codigo_tributacao("140101", "001"), "14.01.01 / 001");
        assert_eq!(nbs("120013110"), "1.2001.31.10");
        assert_eq!(com_barra(&["".into(), "".into()]), "-");
        assert_eq!(
            com_barra(&["Miracatu".into(), "SP".into(), "BR".into()]),
            "Miracatu / SP / BR"
        );
        assert_eq!(mapa(&Some("0".into()), REGIME_ESPECIAL), "Nenhum");
        assert_eq!(mapa(&Some("0".into()), TIPO_IMUNIDADE), "-");
        assert_eq!(mapa(&None, TIPO_AMBIENTE), "-");
    }

    #[test]
    fn complementares_limita_o_texto_e_preserva_a_linha_de_tributos() {
        let linha = "Totais aproximados ...;";
        assert_eq!(complementares("", linha), linha);
        assert_eq!(
            complementares("Inf. Cont.: x", linha),
            "Inf. Cont.: x | Totais aproximados ...;"
        );
        let longo = "a".repeat(3000);
        let r = complementares(&longo, linha);
        assert!(r.ends_with(&format!("... | {linha}")));
        assert_eq!(r.chars().count(), 1997 + 3 + 3 + linha.chars().count());
        assert_eq!(limitar(&"b".repeat(1297), MAX_DESCRICAO), "b".repeat(1297));
        assert_eq!(
            limitar(&"b".repeat(1298), MAX_DESCRICAO).chars().count(),
            1300
        );
    }
}
