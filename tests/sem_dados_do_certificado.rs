//! Trava: **dado do emitente real dos testes não entra no repositório.**
//!
//! A crate é pública (GitHub + crates.io). CNPJ, IE e CSC do certificado de teste ficam só no
//! `.env` (ignorado no git). Em 11-12-2026 o CNPJ do certificado foi achado numa chave de acesso
//! copiada de uma NFC-e de homologação para um teste do QR Code (`src/emissao/xml.rs`, desde a
//! 0.8.0). Este teste lê esses valores do `.env` e varre os arquivos versionados
//! (`git ls-files`); sem `.env` ou sem git (CI, pacote do crates.io) ele não tem o que conferir.
//! A mensagem de falha mostra só arquivo e linha, nunca o valor.

use std::path::Path;
use std::process::Command;

fn digitos(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Valores sensíveis do `.env`, já na forma em que costumam aparecer no código.
fn valores_do_env() -> Vec<(&'static str, String)> {
    if dotenvy::dotenv().is_err() {
        return Vec::new();
    }
    let ler = |k: &str| {
        std::env::var(k)
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let mut valores = Vec::new();
    if let Some(cnpj) = ler("DFE_TEST_CNPJ")
        .map(|v| digitos(&v))
        .filter(|v| v.len() == 14)
    {
        let f = format!(
            "{}.{}.{}/{}-{}",
            &cnpj[..2],
            &cnpj[2..5],
            &cnpj[5..8],
            &cnpj[8..12],
            &cnpj[12..]
        );
        valores.push(("CNPJ (formatado)", f));
        valores.push(("CNPJ", cnpj));
    }
    if let Some(ie) = ler("DFE_TEST_IE")
        .map(|v| digitos(&v))
        .filter(|v| v.len() >= 8)
    {
        valores.push(("IE", ie));
    }
    if let Some(csc) = ler("DFE_TEST_CSC").filter(|v| v.len() >= 16) {
        valores.push(("CSC", csc));
    }
    valores
}

#[test]
fn arquivos_versionados_nao_trazem_cnpj_ie_nem_csc_do_certificado() {
    let valores = valores_do_env();
    if valores.is_empty() {
        eprintln!("sem .env com DFE_TEST_CNPJ/IE/CSC: nada a conferir");
        return;
    }
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let Ok(saida) = Command::new("git")
        .arg("ls-files")
        .arg("-z")
        .current_dir(raiz)
        .output()
    else {
        eprintln!("git indisponível: nada a conferir");
        return;
    };
    if !saida.status.success() {
        eprintln!("fora de um repositório git: nada a conferir");
        return;
    }

    let mut achados = Vec::new();
    for arquivo in saida.stdout.split(|&b| b == 0).filter(|a| !a.is_empty()) {
        let arquivo = String::from_utf8_lossy(arquivo).to_string();
        let Ok(bytes) = std::fs::read(raiz.join(&arquivo)) else {
            continue;
        };
        let texto = String::from_utf8_lossy(&bytes);
        for (n, linha) in texto.lines().enumerate() {
            for (nome, valor) in &valores {
                if linha.contains(valor.as_str()) {
                    achados.push(format!("{arquivo}:{} contém o {nome} do .env", n + 1));
                }
            }
        }
    }
    assert!(
        achados.is_empty(),
        "dado do certificado de teste em arquivo versionado (a crate é pública), troque por valor fictício:\n{}",
        achados.join("\n")
    );
}
