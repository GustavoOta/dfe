//! Desenho do DANFSe v2.0 em A4, uma página.
//!
//! Porte do renderizador do gerador de DANFSe da Receita Federal (NT 008 v1.02): mesmas
//! coordenadas (em cm a partir do topo), tamanhos de letra, sombreados e regras de
//! supressão. Fontes padrão do PDF (Helvetica e Helvetica-Bold), sem TTF embutido.

use super::apresentacao::{Documento, Parte};
use super::fonte::{self, Fonte};
use crate::error::{DfeError, Result};
use printpdf::{
    Color, ColorBits, ColorSpace, ImageTransform, ImageXObject, IndirectFontRef, Line, Mm,
    PdfDocument, PdfLayerReference, Point, Pt, Px, Rect, Rgb, TextMatrix,
};
use qrcodegen::{QrCode, QrCodeEcc};

const LOGO: &[u8] = include_bytes!("assets/logo-nfse.png");

// ── Página e grade (cm, do topo) ────────────────────────────────────────────

const PAGINA_ALTURA_PT: f32 = 841.89;
const CM: f32 = 72.0 / 2.54;

const PAGINA_ESQ: f32 = 0.15;
const PAGINA_TOPO: f32 = 0.15;
const PAGINA_DIR: f32 = 20.85;
const PAGINA_BASE: f32 = 29.55;

const COL: [f32; 5] = [0.30, 5.41, 10.51, 15.62, 20.70];

const QR_ESQ: f32 = 17.39;
const QR_TOPO: f32 = 1.58;
const QR_LADO: f32 = 1.90;
const QR_TEXTO_TOPO: f32 = 3.53;
const QR_TEXTO_PASSO: f32 = 0.21;
const QR_TEXTO_LARGURA: f32 = 4.72;
const CHAVE_TOPO: f32 = 1.48;
const CHAVE_LARGURA: f32 = 15.30;
const NFSE_TOPO: f32 = 2.27;
const DPS_TOPO: f32 = 2.96;

const RECUO: f32 = 0.08;
const IDENT_ROTULO: f32 = 0.06;
const IDENT_VALOR: f32 = 0.36;
const IDENT_SOMBRA_TOPO: f32 = 0.015;
const IDENT_SOMBRA_ALTURA: f32 = 0.675;
const TITULO_SECAO: f32 = 0.07;
const PASSO_PARTE: f32 = 0.64;
const PASSO_MUNICIPAL: f32 = 0.65;
const PASSO_FEDERAL: f32 = 0.65;
const PASSO_IBS: f32 = 0.64;
const IBS_LINHA2: f32 = 1.29;
const IBS_LINHA3: f32 = 1.94;
const PASSO_TOTAIS: f32 = 0.69;
const SERVICO_TRIBUTACAO: f32 = 0.65;
const SERVICO_DESCRICAO: f32 = 1.05;
const COMPL_CONTEUDO: f32 = 0.41;
const CAMPO_SOMBRA_TOPO: f32 = 0.015;
const CAMPO_SOMBRA_ALTURA: f32 = PASSO_PARTE - CAMPO_SOMBRA_TOPO;

const ROTULO_PT: f32 = 6.0;
const VALOR_PT: f32 = 7.0;
const TITULO_PT: f32 = 7.0;
const COMPL_PT: f32 = 6.5;
/// Correção da linha de base da Helvetica usada pelo gerador da Receita.
const AJUSTE_BASE: f32 = 0.19;

const PASSO_LINHA: f32 = VALOR_PT * 1.2 / CM;
const PASSO_COMPL: f32 = COMPL_PT * 1.2 / CM;
const MIN_LINHAS_COMPL: usize = 12;
const FOLGA_INFO: f32 = 0.10;
const CANHOTO_TOPO: f32 = 28.10;
const CANHOTO_BASE: f32 = 28.77;

const SECAO_ALTURA: f32 = 0.63;
const SECAO_COMPL_ALTURA: f32 = 0.39;
const SECAO_TOTAL_ALTURA: f32 = 0.67;
const PARTE_SUPRIMIDA_ALTURA: f32 = 0.40;
const MUNICIPAL_SUPRIMIDA_ALTURA: f32 = 0.32;
const PARTE_ALTURA: f32 = 1.94;
const MUNICIPAL_ALTURA: f32 = 2.59;

const TOMADOR_TOPO: f32 = 6.92;
const SERVICO_TOPO: f32 = 12.74;
const MUNICIPAL_TOPO: f32 = 14.43;
const FEDERAL_TOPO: f32 = 17.02;
const IBS_TOPO: f32 = 18.32;
const TOTAIS_TOPO: f32 = 20.90;
const COMPL_TOPO: f32 = 22.27;

const PRETO: (f32, f32, f32) = (0.0, 0.0, 0.0);
const CINZA: (f32, f32, f32) = (0.949_019_6, 0.949_019_6, 0.949_019_6);
const VERMELHO: (f32, f32, f32) = (1.0, 0.0, 0.0);
/// Cinza 0,35 a 35% de opacidade sobre o branco, como a marca d'água da Receita.
const MARCA_DAGUA: (f32, f32, f32) = (0.7725, 0.7725, 0.7725);

fn pt(cm: f32) -> f32 {
    cm * CM
}

fn y(topo_cm: f32) -> f32 {
    PAGINA_ALTURA_PT - topo_cm * CM
}

fn mm(pontos: f32) -> Mm {
    Mm(pontos * 25.4 / 72.0)
}

fn col_x(i: usize) -> f32 {
    pt(COL[i])
}

/// Largura em cm de `n` colunas a partir da coluna `i`.
fn largura_cols(i: usize, n: usize) -> f32 {
    COL[i + n] - COL[i]
}

fn corpo_esq() -> f32 {
    pt(COL[0])
}

fn corpo_dir() -> f32 {
    pt(COL[4])
}

#[derive(Clone, Copy)]
struct Estilo {
    rotulo_pt: f32,
    valor_pt: f32,
    rotulo_off: f32,
    valor_off: f32,
    sombra: Option<(f32, f32)>,
}

const CAMPO: Estilo = Estilo {
    rotulo_pt: ROTULO_PT,
    valor_pt: VALOR_PT,
    rotulo_off: 0.0,
    valor_off: 0.30,
    sombra: None,
};
const CAMPO_SOMBREADO: Estilo = Estilo {
    sombra: Some((CAMPO_SOMBRA_TOPO, CAMPO_SOMBRA_ALTURA)),
    ..CAMPO
};
const ACESSO: Estilo = Estilo {
    rotulo_pt: VALOR_PT,
    ..CAMPO
};
const IDENTIFICACAO: Estilo = Estilo {
    rotulo_pt: TITULO_PT,
    valor_pt: VALOR_PT,
    rotulo_off: IDENT_ROTULO,
    valor_off: IDENT_VALOR,
    sombra: None,
};
const IDENTIFICACAO_SOMBREADA: Estilo = Estilo {
    sombra: Some((IDENT_SOMBRA_TOPO, IDENT_SOMBRA_ALTURA)),
    ..IDENTIFICACAO
};

struct Leiaute {
    tomador: f32,
    destinatario: f32,
    intermediario: f32,
    servico: f32,
    municipal: f32,
    federal: f32,
    ibs: f32,
    totais: f32,
    complementares: f32,
}

fn leiaute(doc: &Documento) -> Leiaute {
    let altura = |p: &Parte| {
        if p.supressao.is_none() {
            PARTE_ALTURA
        } else {
            PARTE_SUPRIMIDA_ALTURA
        }
    };
    let tomador = TOMADOR_TOPO;
    let destinatario = tomador + altura(&doc.tomador);
    let intermediario = destinatario + altura(&doc.destinatario);
    let servico = intermediario + altura(&doc.intermediario);
    let municipal = servico + (MUNICIPAL_TOPO - SERVICO_TOPO);
    let municipal_altura = if doc.municipal.supressao.is_none() {
        MUNICIPAL_ALTURA
    } else {
        MUNICIPAL_SUPRIMIDA_ALTURA
    };
    let federal = municipal + municipal_altura;
    let ibs = federal + (IBS_TOPO - FEDERAL_TOPO);
    let totais = ibs + (TOTAIS_TOPO - IBS_TOPO);
    let complementares = totais + (COMPL_TOPO - TOTAIS_TOPO);
    Leiaute {
        tomador,
        destinatario,
        intermediario,
        servico,
        municipal,
        federal,
        ibs,
        totais,
        complementares,
    }
}

/// Quantas linhas a descrição do serviço recebe, quantas sobram para as informações
/// complementares e quanto o bloco de tributos desce. A descrição tem preferência, mas as
/// complementares guardam até 12 linhas.
fn alocar(
    l: &Leiaute,
    canhoto: bool,
    linhas_desc: usize,
    linhas_compl: usize,
) -> (usize, usize, f32) {
    let linhas_desc = linhas_desc.max(1);
    let reserva = linhas_compl.clamp(1, MIN_LINHAS_COMPL);
    let limite = if canhoto { CANHOTO_TOPO } else { CANHOTO_BASE };
    let topo_compl = l.complementares + COMPL_CONTEUDO;
    let disponivel = (limite - topo_compl - FOLGA_INFO).max(0.0);
    let mut desc = linhas_desc;
    let extra = (linhas_desc - 1) as f32 * PASSO_LINHA;
    let pedido_compl = reserva as f32 * PASSO_COMPL;
    if extra + pedido_compl > disponivel {
        let max_extra = (disponivel - pedido_compl).max(0.0);
        let max_desc = 1 + (max_extra / PASSO_LINHA + 1e-6).floor() as usize;
        desc = desc.min(max_desc);
    }
    let desloc = (desc - 1) as f32 * PASSO_LINHA;
    let conteudo = topo_compl + desloc;
    let compl = (((limite - conteudo - FOLGA_INFO) / PASSO_COMPL + 1e-6).floor() as usize).max(1);
    (desc, compl, desloc)
}

struct Pagina {
    camada: PdfLayerReference,
    regular: IndirectFontRef,
    negrito: IndirectFontRef,
}

/// Gera os bytes do PDF.
pub(super) fn gerar(doc: &Documento, canhoto: bool) -> Result<Vec<u8>> {
    let (pdf, pagina, camada) = PdfDocument::new("DANFSe", Mm(210.0), Mm(297.0), "DANFSe");
    let erro = |e: printpdf::Error| DfeError::Configuracao(format!("DANFSe: {e}"));
    let regular = pdf
        .add_builtin_font(printpdf::BuiltinFont::Helvetica)
        .map_err(erro)?;
    let negrito = pdf
        .add_builtin_font(printpdf::BuiltinFont::HelveticaBold)
        .map_err(erro)?;
    let p = Pagina {
        camada: pdf.get_page(pagina).get_layer(camada),
        regular,
        negrito,
    };

    if let Some(texto) = doc.marca_dagua {
        p.marca_dagua(texto);
    }
    let l = leiaute(doc);
    let largura_texto = corpo_dir() - corpo_esq() - 3.0;
    let linhas_desc = fonte::linhas(
        &fonte::winansi(&doc.descricao_servico),
        Fonte::Regular,
        VALOR_PT,
        largura_texto,
    )
    .len();
    let linhas_compl = fonte::linhas(
        &fonte::winansi(&doc.complementares),
        Fonte::Regular,
        COMPL_PT,
        largura_texto,
    )
    .len();
    let (desc, compl, desloc) = alocar(&l, canhoto, linhas_desc, linhas_compl);

    p.cabecalho(doc)?;
    p.acesso(doc);
    p.partes(doc, &l);
    p.servico(doc, &l, desc);
    p.municipal(doc, &l, desloc);
    p.federal(doc, &l, desloc);
    p.ibscbs(doc, &l, desloc);
    p.totais(doc, &l, desloc);
    p.complementares(doc, &l, desloc, compl);
    if canhoto {
        p.canhoto(doc);
    }
    // Moldura da página.
    p.contorno(
        pt(PAGINA_ESQ),
        PAGINA_ALTURA_PT - pt(PAGINA_BASE),
        pt(PAGINA_DIR - PAGINA_ESQ),
        pt(PAGINA_BASE - PAGINA_TOPO),
        1.0,
    );

    pdf.save_to_bytes().map_err(erro)
}

impl Pagina {
    fn fonte(&self, f: Fonte) -> &IndirectFontRef {
        match f {
            Fonte::Regular => &self.regular,
            Fonte::Negrito => &self.negrito,
        }
    }

    fn cor(&self, (r, g, b): (f32, f32, f32)) -> Color {
        Color::Rgb(Rgb::new(r, g, b, None))
    }

    fn base(topo_cm: f32, corpo: f32) -> f32 {
        y(topo_cm) - fonte::ascendente(corpo) - corpo * AJUSTE_BASE
    }

    /// Texto já normalizado, com a linha de base calculada do topo.
    fn escrever(
        &self,
        texto: &str,
        x: f32,
        topo_cm: f32,
        corpo: f32,
        f: Fonte,
        cor: (f32, f32, f32),
    ) {
        if texto.trim().is_empty() {
            return;
        }
        self.camada.set_fill_color(self.cor(cor));
        self.camada.use_text(
            texto,
            corpo,
            mm(x),
            mm(Self::base(topo_cm, corpo)),
            self.fonte(f),
        );
        self.camada.set_fill_color(self.cor(PRETO));
    }

    fn texto(&self, texto: &str, x: f32, topo_cm: f32, corpo: f32, f: Fonte) {
        self.escrever(&fonte::winansi(texto), x, topo_cm, corpo, f, PRETO);
    }

    fn centralizado(
        &self,
        texto: &str,
        (x, largura): (f32, f32),
        topo_cm: f32,
        corpo: f32,
        f: Fonte,
        cor: (f32, f32, f32),
    ) {
        let texto = fonte::winansi(texto);
        let w = fonte::largura(&texto, f, corpo);
        self.escrever(&texto, x + (largura - w) / 2.0, topo_cm, corpo, f, cor);
    }

    fn linha(&self, x1: f32, y1: f32, x2: f32, y2: f32, espessura: f32) {
        self.camada.set_outline_color(self.cor(PRETO));
        self.camada.set_outline_thickness(espessura);
        self.camada.add_line(Line {
            points: vec![
                (Point::new(mm(x1), mm(y1)), false),
                (Point::new(mm(x2), mm(y2)), false),
            ],
            is_closed: false,
        });
    }

    fn linha_h(&self, topo_cm: f32) {
        self.linha(corpo_esq(), y(topo_cm), corpo_dir(), y(topo_cm), 0.5);
    }

    fn linha_v(&self, x_cm: f32, topo_cm: f32, base_cm: f32) {
        self.linha(pt(x_cm), y(topo_cm), pt(x_cm), y(base_cm), 0.5);
    }

    fn contorno(&self, x: f32, y_base: f32, w: f32, h: f32, espessura: f32) {
        self.camada.set_outline_color(self.cor(PRETO));
        self.camada.set_outline_thickness(espessura);
        self.camada.add_line(Line {
            points: vec![
                (Point::new(mm(x), mm(y_base)), false),
                (Point::new(mm(x + w), mm(y_base)), false),
                (Point::new(mm(x + w), mm(y_base + h)), false),
                (Point::new(mm(x), mm(y_base + h)), false),
            ],
            is_closed: true,
        });
    }

    fn preencher(&self, x: f32, y_base: f32, w: f32, h: f32, cor: (f32, f32, f32)) {
        self.camada.set_fill_color(self.cor(cor));
        self.camada
            .add_rect(Rect::new(mm(x), mm(y_base), mm(x + w), mm(y_base + h)));
        self.camada.set_fill_color(self.cor(PRETO));
    }

    fn marca_dagua(&self, texto: &str) {
        let texto = fonte::winansi(texto);
        let corpo = 60.0;
        let w = fonte::largura(&texto, Fonte::Negrito, corpo);
        let (cx, cy) = (pt(21.0) / 2.0, PAGINA_ALTURA_PT / 2.0);
        let (s, c) = 45f32.to_radians().sin_cos();
        // Origem tal que o centro do texto (w/2, corpo*0,35) caia no centro da página.
        let (a, b) = (w / 2.0, corpo * 0.35);
        let (ox, oy) = (cx - (a * c - b * s), cy - (a * s + b * c));
        let f = self.fonte(Fonte::Negrito);
        self.camada.set_fill_color(self.cor(MARCA_DAGUA));
        self.camada.begin_text_section();
        self.camada.set_font(f, corpo);
        self.camada
            .set_text_matrix(TextMatrix::TranslateRotate(Pt(ox), Pt(oy), 45.0));
        self.camada.write_text(texto, f);
        self.camada.end_text_section();
        self.camada.set_fill_color(self.cor(PRETO));
    }

    fn celula(&self, x: f32, topo: f32, largura_cm: f32, rotulo: &str, valor: &str, e: Estilo) {
        let largura = pt(largura_cm) - 2.0 * pt(RECUO);
        if let Some((sombra_topo, sombra_altura)) = e.sombra {
            self.preencher(
                x,
                y(topo + sombra_topo + sombra_altura),
                pt(largura_cm),
                pt(sombra_altura),
                CINZA,
            );
        }
        if !rotulo.is_empty() {
            let r = fonte::truncar(
                &fonte::winansi(rotulo),
                Fonte::Negrito,
                e.rotulo_pt,
                largura,
            );
            self.escrever(
                &r,
                x + pt(RECUO),
                topo + e.rotulo_off,
                e.rotulo_pt,
                Fonte::Negrito,
                PRETO,
            );
        }
        let valor = if valor.trim().is_empty() { "-" } else { valor };
        let v = fonte::truncar(&fonte::winansi(valor), Fonte::Regular, e.valor_pt, largura);
        self.escrever(
            &v,
            x + pt(RECUO),
            topo + e.valor_off,
            e.valor_pt,
            Fonte::Regular,
            PRETO,
        );
    }

    fn campo(&self, coluna: usize, topo: f32, colunas: usize, rotulo: &str, valor: &str) {
        self.celula(
            col_x(coluna),
            topo,
            largura_cols(coluna, colunas),
            rotulo,
            valor,
            CAMPO,
        );
    }

    /// Texto em várias linhas, com o rótulo em cima.
    fn multiplas_linhas(&self, topo: f32, altura_pt: f32, rotulo: &str, valor: &str, corpo: f32) {
        let recuo = pt(RECUO);
        let x = corpo_esq() + recuo;
        if !rotulo.is_empty() {
            self.texto(rotulo, x, topo, ROTULO_PT, Fonte::Negrito);
        }
        let max_linhas = ((altura_pt / (corpo * 1.2)).floor() as usize).max(1);
        let largura = corpo_dir() - corpo_esq() - 2.0 * recuo;
        let passo = corpo * 1.2 / CM;
        let linhas = fonte::linhas_limitadas(
            &fonte::winansi(valor),
            Fonte::Regular,
            corpo,
            largura,
            max_linhas,
        );
        for (i, linha) in linhas.iter().enumerate() {
            self.escrever(
                linha,
                x,
                topo + 0.30 + passo * i as f32,
                corpo,
                Fonte::Regular,
                PRETO,
            );
        }
    }

    fn secao(&self, topo: f32, titulo: &str, altura: f32, sombreada: bool) {
        let h = pt(altura);
        if sombreada {
            self.preencher(corpo_esq(), y(topo) - h, pt(largura_cols(0, 1)), h, CINZA);
        }
        self.texto(
            titulo,
            corpo_esq() + pt(RECUO),
            topo + TITULO_SECAO,
            TITULO_PT,
            Fonte::Negrito,
        );
        self.linha_h(topo);
    }

    fn bloco_suprimido(&self, topo: f32, mensagem: &str, altura: f32) {
        self.linha_h(topo);
        self.linha_h(topo + altura);
        let corpo = 7.5;
        let largura = corpo_dir() - corpo_esq() - 2.0;
        let texto = fonte::truncar(&fonte::winansi(mensagem), Fonte::Regular, corpo, largura);
        let topo_texto = topo + (altura - corpo / CM) / 2.0;
        self.centralizado(
            &texto,
            (corpo_esq() + 1.0, largura),
            topo_texto,
            corpo,
            Fonte::Regular,
            PRETO,
        );
    }

    fn cabecalho(&self, doc: &Documento) -> Result<()> {
        self.preencher(corpo_esq(), y(0.30 + 1.16), pt(20.40), pt(1.16), CINZA);
        self.logo(pt(0.49), y(0.44 + 0.85), pt(4.00), pt(0.85))?;
        let (x, w) = (pt(5.41), pt(10.19));
        self.centralizado(
            "DANFSe v2.0",
            (x, w),
            0.35,
            TITULO_PT + 2.0,
            Fonte::Negrito,
            PRETO,
        );
        self.centralizado(
            "Documento Auxiliar da NFS-e",
            (x, w),
            0.65,
            TITULO_PT + 2.0,
            Fonte::Negrito,
            PRETO,
        );
        if doc.homologacao {
            self.centralizado(
                "NFS-e SEM VALIDADE JURÍDICA",
                (x, w),
                0.95,
                9.0,
                Fonte::Negrito,
                VERMELHO,
            );
        }
        self.texto(
            &format!("Município: {} - {}", doc.municipio, doc.uf),
            col_x(3),
            0.45,
            8.0,
            Fonte::Regular,
        );
        self.texto(
            &format!("Ambiente Gerador: {}", doc.ambiente_gerador),
            col_x(3),
            0.97,
            6.0,
            Fonte::Regular,
        );
        self.texto(
            &format!("Tipo de Ambiente: {}", doc.tipo_ambiente),
            col_x(3),
            1.22,
            6.0,
            Fonte::Regular,
        );
        self.linha(corpo_esq(), y(1.48), corpo_dir(), y(1.48), 0.5);
        Ok(())
    }

    /// Logo oficial da NFS-e, com a transparência composta sobre o cinza do cabeçalho.
    fn logo(&self, x: f32, y_base: f32, w: f32, h: f32) -> Result<()> {
        let img = image::load_from_memory_with_format(LOGO, image::ImageFormat::Png)
            .map_err(|e| DfeError::Configuracao(format!("DANFSe: logo: {e}")))?
            .to_rgba8();
        let fundo = CINZA.0 * 255.0;
        let rgb: Vec<u8> = img
            .pixels()
            .flat_map(|p| {
                let a = p[3] as f32 / 255.0;
                [0, 1, 2].map(|i| (p[i] as f32 * a + fundo * (1.0 - a)).round() as u8)
            })
            .collect();
        let (px_w, px_h) = img.dimensions();
        let dpi = 300.0;
        let natural = |px: u32| px as f32 * 72.0 / dpi;
        let objeto = ImageXObject {
            width: Px(px_w as usize),
            height: Px(px_h as usize),
            color_space: ColorSpace::Rgb,
            bits_per_component: ColorBits::Bit8,
            interpolate: true,
            image_data: rgb,
            image_filter: None,
            clipping_bbox: None,
            smask: None,
        };
        printpdf::Image { image: objeto }.add_to_layer(
            self.camada.clone(),
            ImageTransform {
                translate_x: Some(mm(x)),
                translate_y: Some(mm(y_base)),
                scale_x: Some(w / natural(px_w)),
                scale_y: Some(h / natural(px_h)),
                dpi: Some(dpi),
                ..Default::default()
            },
        );
        Ok(())
    }

    fn acesso(&self, doc: &Documento) {
        self.celula(
            corpo_esq(),
            CHAVE_TOPO,
            CHAVE_LARGURA,
            "CHAVE DE ACESSO DA NFS-E",
            &doc.chave,
            ACESSO,
        );
        self.qr_code(&doc.qr_code);
        let x_texto = pt(QR_ESQ + (QR_LADO - QR_TEXTO_LARGURA) / 2.0);
        for (i, linha) in [
            "A autenticidade desta NFS-e pode ser verificada",
            "pela leitura deste código QR ou pela consulta da",
            "chave de acesso no portal nacional da NFS-e",
        ]
        .iter()
        .enumerate()
        {
            self.texto(
                linha,
                x_texto,
                QR_TEXTO_TOPO + i as f32 * QR_TEXTO_PASSO,
                6.0,
                Fonte::Regular,
            );
        }
        let campos = [
            (NFSE_TOPO, "NÚMERO DA NFS-E", &doc.numero_nfse),
            (NFSE_TOPO, "COMPETÊNCIA DA NFS-E", &doc.competencia),
            (
                NFSE_TOPO,
                "DATA E HORA DA EMISSÃO DA NFS-E",
                &doc.emissao_nfse,
            ),
            (DPS_TOPO, "NÚMERO DA DPS", &doc.numero_dps),
            (DPS_TOPO, "SÉRIE DA DPS", &doc.serie_dps),
            (DPS_TOPO, "DATA E HORA DA EMISSÃO DA DPS", &doc.emissao_dps),
        ];
        for (i, (topo, rotulo, valor)) in campos.iter().enumerate() {
            let c = i % 3;
            self.celula(col_x(c), *topo, largura_cols(c, 1), rotulo, valor, ACESSO);
        }
    }

    fn qr_code(&self, conteudo: &str) {
        let Ok(qr) = QrCode::encode_text(conteudo, QrCodeEcc::Medium) else {
            return;
        };
        let n = qr.size();
        let modulo = pt(QR_LADO) / n as f32;
        let (x0, topo) = (pt(QR_ESQ), y(QR_TOPO));
        for linha in 0..n {
            let mut coluna = 0;
            while coluna < n {
                if !qr.get_module(coluna, linha) {
                    coluna += 1;
                    continue;
                }
                let inicio = coluna;
                while coluna < n && qr.get_module(coluna, linha) {
                    coluna += 1;
                }
                let yb = topo - (linha + 1) as f32 * modulo;
                self.preencher(
                    x0 + inicio as f32 * modulo,
                    yb,
                    (coluna - inicio) as f32 * modulo,
                    modulo,
                    PRETO,
                );
            }
        }
    }

    fn partes(&self, doc: &Documento, l: &Leiaute) {
        let ident = [
            (
                "EMITENTE DA NFS-e",
                &doc.tipo_emitente,
                IDENTIFICACAO_SOMBREADA,
            ),
            ("SITUAÇÃO DA NFS-e", &doc.situacao, IDENTIFICACAO),
            ("FINALIDADE", &doc.finalidade, IDENTIFICACAO),
        ];
        for (i, (rotulo, valor, estilo)) in ident.iter().enumerate() {
            self.celula(col_x(i), 3.65, largura_cols(i, 1), rotulo, valor, *estilo);
        }
        self.parte(
            4.34,
            "PRESTADOR / FORNECEDOR",
            &doc.emitente,
            Variante::Prestador,
        );
        for (topo, titulo, parte, variante) in [
            (
                l.tomador,
                "TOMADOR / ADQUIRENTE",
                &doc.tomador,
                Variante::Tomador,
            ),
            (
                l.destinatario,
                "DESTINATÁRIO DA OPERAÇÃO",
                &doc.destinatario,
                Variante::Destinatario,
            ),
            (
                l.intermediario,
                "INTERMEDIÁRIO DA OPERAÇÃO",
                &doc.intermediario,
                Variante::Tomador,
            ),
        ] {
            match &parte.supressao {
                Some(msg) => self.bloco_suprimido(topo, msg, PARTE_SUPRIMIDA_ALTURA),
                None => self.parte(topo, titulo, parte, variante),
            }
        }
    }

    fn parte(&self, topo: f32, titulo: &str, p: &Parte, v: Variante) {
        self.secao(topo, titulo, SECAO_ALTURA, true);
        let colunas_doc = if v == Variante::Destinatario { 2 } else { 1 };
        self.campo(1, topo, colunas_doc, "CNPJ / CPF / NIF", &p.documento);
        if v != Variante::Destinatario {
            self.campo(
                2,
                topo,
                1,
                "Indicador Municipal (Inscrição)",
                &p.inscricao_municipal,
            );
        }
        self.campo(3, topo, 1, "Telefone", &p.telefone);
        let t2 = topo + PASSO_PARTE;
        self.campo(0, t2, 2, "Nome / Nome Empresarial", &p.nome);
        self.campo(2, t2, 1, "Município / Sigla UF", &p.municipio_uf);
        self.campo(3, t2, 1, "Código IBGE / CEP", &p.ibge_cep);
        let t3 = topo + 2.0 * PASSO_PARTE;
        self.campo(0, t3, 2, "Endereço", &p.endereco);
        self.campo(2, t3, 2, "E-mail", &p.email);
        if v == Variante::Prestador {
            let t4 = topo + 3.0 * PASSO_PARTE;
            self.campo(
                0,
                t4,
                2,
                "Simples Nacional na Data de Competência",
                &p.simples_nacional,
            );
            self.campo(
                2,
                t4,
                2,
                "Regime de Apuração Tributária pelo SN",
                &p.regime_apuracao_sn,
            );
        }
    }

    fn servico(&self, doc: &Documento, l: &Leiaute, linhas_desc: usize) {
        let topo = l.servico;
        self.secao(topo, "SERVIÇO PRESTADO", SECAO_ALTURA, true);
        self.campo(
            1,
            topo,
            1,
            "Código de Tributação Nacional / Municipal",
            &doc.codigo_tributacao,
        );
        self.campo(2, topo, 1, "Código da NBS", &doc.nbs);
        self.campo(
            3,
            topo,
            1,
            "Local da Prestação / Sigla UF / País",
            &doc.local_prestacao,
        );
        let largura = corpo_dir() - corpo_esq() - pt(0.15);
        let trib = fonte::truncar(
            &fonte::winansi(&doc.descricao_tributacao),
            Fonte::Regular,
            VALOR_PT,
            largura,
        );
        self.escrever(
            &trib,
            corpo_esq() + pt(RECUO),
            topo + SERVICO_TRIBUTACAO,
            VALOR_PT,
            Fonte::Regular,
            PRETO,
        );
        self.multiplas_linhas(
            topo + SERVICO_DESCRICAO,
            linhas_desc as f32 * PASSO_LINHA * CM,
            "Descrição do Serviço",
            &doc.descricao_servico,
            VALOR_PT,
        );
    }

    fn municipal(&self, doc: &Documento, l: &Leiaute, desloc: f32) {
        let m = &doc.municipal;
        let topo = l.municipal + desloc;
        if let Some(msg) = &m.supressao {
            self.bloco_suprimido(topo, msg, MUNICIPAL_SUPRIMIDA_ALTURA);
            return;
        }
        self.secao(topo, "TRIBUTAÇÃO MUNICIPAL (ISSQN)", SECAO_ALTURA, true);
        self.campo(1, topo, 1, "Tipo de Tributação do ISSQN", &m.trib_issqn);
        self.campo(
            2,
            topo,
            2,
            "Município / Sigla UF / País de Incidência do ISSQN",
            &m.municipio_incidencia,
        );
        let linhas: [[(&str, &str); 4]; 3] = [
            [
                ("Regime Especial de Tributação do ISSQN", &m.reg_esp_trib),
                ("Tipo de Imunidade do ISSQN", &m.tp_imunidade),
                ("Suspensão da Exigibilidade do ISSQN", &m.suspensao),
                ("Número Processo Suspensão", &m.processo_suspensao),
            ],
            [
                ("Benefício Municipal", &m.beneficio),
                ("Cálculo do BM", &m.calculo_bm),
                ("Total Deduções/Reduções", &m.deducoes),
                ("Desconto Incondicionado", &m.desconto_incond),
            ],
            [
                ("BC ISSQN", &m.bc_issqn),
                ("Alíquota Aplicada", &m.aliquota),
                ("Retenção do ISSQN", &m.retencao),
                ("ISSQN Apurado", &m.issqn),
            ],
        ];
        for (i, linha) in linhas.iter().enumerate() {
            let t = topo + (i + 1) as f32 * PASSO_MUNICIPAL;
            for (c, (rotulo, valor)) in linha.iter().enumerate() {
                self.campo(c, t, 1, rotulo, valor);
            }
        }
    }

    fn federal(&self, doc: &Documento, l: &Leiaute, desloc: f32) {
        let f = &doc.federal;
        let topo = l.federal + desloc;
        self.secao(topo, "TRIBUTAÇÃO FEDERAL (EXCETO CBS)", SECAO_ALTURA, true);
        self.campo(1, topo, 1, "IRRF", &f.irrf);
        self.campo(
            2,
            topo,
            1,
            "Contribuição Previdenciária - Retida",
            &f.contrib_previd,
        );
        self.campo(
            3,
            topo,
            1,
            "Contribuições Sociais - Retidas",
            &f.contrib_sociais,
        );
        if f.exibir_pis_cofins {
            let t = topo + PASSO_FEDERAL;
            self.campo(0, t, 1, "PIS - Débito Apuração Própria", &f.pis);
            self.campo(1, t, 1, "COFINS - Débito Apuração Própria", &f.cofins);
            self.campo(
                2,
                t,
                2,
                "Descrição Contrib. Sociais - Retidas",
                &f.descricao_retencao,
            );
        }
    }

    fn ibscbs(&self, doc: &Documento, l: &Leiaute, desloc: f32) {
        let i = &doc.ibscbs;
        let topo = l.ibs + desloc;
        self.secao(topo, "TRIBUTAÇÃO IBS / CBS", SECAO_ALTURA, true);
        self.campo(1, topo, 1, "CST / cClassTrib", &i.cst_class_trib);
        self.campo(
            2,
            topo,
            2,
            "Indicador de Operação / Código IBGE Incidência / Município Incidência / Sigla UF",
            &i.ind_op_localidade,
        );
        let linhas: [(f32, [(&str, &str); 4]); 3] = [
            (
                PASSO_IBS,
                [
                    ("Exclusões e Reduções da Base de Cálculo", &i.exclusoes),
                    ("Base de Cálculo Após Exclusões e Reduções", &i.bc),
                    ("Red. Alíquota IBS / Red. Alíquota CBS", &i.reducoes),
                    ("Alíquota IBS UF / IBS Mun", &i.aliquotas_ibs),
                ],
            ),
            (
                IBS_LINHA2,
                [
                    ("Alíq. Efetiva Municipal - IBS", &i.efetiva_mun),
                    ("Valor Apurado Municipal - IBS", &i.valor_mun),
                    ("Alíq. Efetiva Estadual - IBS", &i.efetiva_uf),
                    ("Valor Apurado Estadual - IBS", &i.valor_uf),
                ],
            ),
            (
                IBS_LINHA3,
                [
                    ("Valor Total Apurado - IBS", &i.total_ibs),
                    ("Alíquota - CBS", &i.aliquota_cbs),
                    ("Alíquota Efetiva - CBS", &i.efetiva_cbs),
                    ("Valor Total Apurado - CBS", &i.total_cbs),
                ],
            ),
        ];
        for (offset, linha) in linhas {
            for (c, (rotulo, valor)) in linha.iter().enumerate() {
                self.campo(c, topo + offset, 1, rotulo, valor);
            }
        }
    }

    fn totais(&self, doc: &Documento, l: &Leiaute, desloc: f32) {
        let t = &doc.totais;
        let topo = l.totais + desloc;
        self.secao(topo, "VALOR TOTAL DA NFS-E", SECAO_TOTAL_ALTURA, true);
        self.campo(1, topo, 1, "VALOR DA OPERAÇÃO / SERVIÇO", &t.valor_servico);
        self.campo(2, topo, 1, "Desconto Incondicionado", &t.desconto_incond);
        self.campo(3, topo, 1, "Desconto Condicionado", &t.desconto_cond);
        let t2 = topo + PASSO_TOTAIS;
        self.campo(
            0,
            t2,
            1,
            "Total das Retenções (ISSQN / Federais)",
            &t.retencoes,
        );
        self.campo(1, t2, 1, "VALOR LÍQUIDO DA NFS-e", &t.liquido);
        self.campo(2, t2, 1, "Total do IBS/CBS", &t.total_ibscbs);
        self.celula(
            col_x(3),
            t2,
            largura_cols(3, 1),
            "VALOR LÍQUIDO DA NFS-e + IBS/CBS",
            &t.liquido_ibscbs,
            CAMPO_SOMBREADO,
        );
    }

    fn complementares(&self, doc: &Documento, l: &Leiaute, desloc: f32, linhas: usize) {
        let topo = l.complementares + desloc;
        self.secao(
            topo,
            "INFORMAÇÕES COMPLEMENTARES",
            SECAO_COMPL_ALTURA,
            false,
        );
        let largura = corpo_dir() - corpo_esq() - 3.0;
        let conteudo = ajustar_complementares(
            &fonte::winansi(&doc.complementares),
            &fonte::winansi(&doc.linha_tributos),
            largura,
            linhas,
        );
        self.multiplas_linhas(
            topo + COMPL_CONTEUDO,
            linhas as f32 * PASSO_COMPL * CM,
            "",
            &conteudo,
            COMPL_PT,
        );
    }

    fn canhoto(&self, doc: &Documento) {
        self.linha_h(CANHOTO_TOPO);
        self.linha_h(CANHOTO_BASE);
        for x in [COL[0], COL[1], COL[2], COL[4]] {
            self.linha_v(x, CANHOTO_TOPO, CANHOTO_BASE);
        }
        self.texto(
            "DATA CIENTIFICAÇÃO:",
            corpo_esq() + 2.0,
            28.17,
            6.0,
            Fonte::Negrito,
        );
        self.texto(
            "IDENTIFICAÇÃO E ASSINATURA",
            col_x(1) + 2.0,
            28.17,
            6.0,
            Fonte::Negrito,
        );
        self.texto(
            "Nº NFS-e / CHAVE NFS-e",
            col_x(2) + 2.0,
            28.17,
            6.0,
            Fonte::Negrito,
        );
        let texto = fonte::winansi(&format!("{} / {}", doc.numero_nfse, doc.chave));
        let largura = corpo_dir() - col_x(2);
        for (i, linha) in fonte::linhas_limitadas(&texto, Fonte::Regular, 6.5, largura, 2)
            .iter()
            .enumerate()
        {
            self.escrever(
                linha,
                col_x(2) + 2.0,
                28.47 + 6.5 * 1.2 * i as f32 / CM,
                6.5,
                Fonte::Regular,
                PRETO,
            );
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Variante {
    Prestador,
    Tomador,
    Destinatario,
}

/// Cabe nas linhas? Fica. Não cabe e termina na linha de tributos? Corta o começo e preserva a
/// linha inteira (`prefixo... | linha`). Senão, corta com reticências.
fn ajustar_complementares(
    texto: &str,
    linha_tributos: &str,
    largura: f32,
    max_linhas: usize,
) -> String {
    let cabe = |t: &str| fonte::linhas(t, Fonte::Regular, COMPL_PT, largura).len() <= max_linhas;
    if cabe(texto) {
        return texto.to_string();
    }
    if !linha_tributos.is_empty() && texto.ends_with(linha_tributos) {
        let prefixo: Vec<char> = texto[..texto.len() - linha_tributos.len()]
            .chars()
            .collect();
        let sufixo = format!(" | {linha_tributos}");
        let (mut lo, mut hi) = (0usize, prefixo.len());
        let mut melhor: Option<String> = None;
        while lo < hi {
            let meio = (lo + hi) / 2;
            let corte: String = prefixo[..meio].iter().collect();
            let candidato = format!("{}{}{sufixo}", corte.trim_end(), fonte::RETICENCIAS);
            if cabe(&candidato) {
                melhor = Some(candidato);
                lo = meio + 1;
            } else {
                hi = meio;
            }
        }
        return melhor.unwrap_or_else(|| linha_tributos.to_string());
    }
    fonte::linhas_limitadas(texto, Fonte::Regular, COMPL_PT, largura, max_linhas).join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alocacao_da_preferencia_a_descricao_sem_zerar_as_complementares() {
        let doc = Documento::default();
        let l = leiaute(&doc);
        let (desc, compl, desloc) = alocar(&l, true, 1, 1);
        assert_eq!((desc, desloc), (1, 0.0));
        assert!(compl >= MIN_LINHAS_COMPL, "{compl}");

        // Descrição enorme: cresce até deixar 12 linhas às complementares.
        let (desc, compl, desloc) = alocar(&l, true, 500, 50);
        assert!(desc > 1 && desc < 500);
        assert!(compl >= MIN_LINHAS_COMPL, "{compl}");
        assert!(desloc > 0.0);

        // Sem canhoto, sobra mais espaço.
        let (_, sem_canhoto, _) = alocar(&l, false, 1, 1);
        assert!(sem_canhoto > alocar(&l, true, 1, 1).1);
    }

    #[test]
    fn complementares_preservam_a_linha_de_tributos_ao_cortar() {
        let linha = "Totais aproximados dos Tributos cfe. Lei nº 12.741/2012: Federais: R$ 0,00;";
        let texto = format!("{} | {linha}", "palavra ".repeat(400).trim_end());
        let largura = corpo_dir() - corpo_esq() - 3.0;
        let r = ajustar_complementares(&texto, linha, largura, 3);
        assert!(r.ends_with(&format!("... | {linha}")), "{r}");
        assert!(fonte::linhas(&r, Fonte::Regular, COMPL_PT, largura).len() <= 3);
        assert_eq!(ajustar_complementares("curto", linha, largura, 3), "curto");
    }
}
