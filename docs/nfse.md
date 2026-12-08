# NFS-e Nacional (feature `nfse`)

Para emitir pela **SEFIN Nacional**, habilite `nfse` na dependência `dfe` do `Cargo.toml`.
A versão 0.8.4 publicada no crates.io monta a DPS com a classificação de IBS/CBS, assina,
valida no XSD do ambiente, transmite, consulta e cancela a NFS-e. [Início rápido](../README.md#nfs-e-nacional).

Escopo atual: prestador **MEI** ou **Simples Nacional**, serviço nacional **sem retenção** de ISSQN.
Esta revisão em desenvolvimento também inclui a substituição, o DANFSe v2.0 pela feature
`danfse` e os ajustes de leiaute 1.02 para produção restrita. [Referência da API](../API.md#nfs-e-nacional--dfenfse-feature-nfse).

### Regras que o builder confere antes de gerar a DPS

- série de emissão por API entre **1 e 49.999** (E0010);
- número da DPS de 1 a 999.999.999.999.999;
- valor do serviço **maior que zero**, com no máximo duas casas;
- competência **até a data local de emissão** (E0015);
- `desconto_incondicionado(Decimal)` menor que o valor bruto — zero omite o grupo de desconto;
- CNPJ alfanumérico só na produção restrita (a produção ainda não aceita).

O XSD de produção publicado tem um defeito no padrão da série (`^`/`$` literais); a crate embute
a versão corrigida dessa única linha — detalhe em `src/nfse/schemas/README.md`.

O Id gerado por `DpsGerada::id()` e `DpsAssinada::id()` já contém o prefixo `DPS`, o código IBGE
do município emissor, o tipo de inscrição e a inscrição federal com 14 posições (CPF com três
zeros à esquerda), a série com cinco dígitos e o número com 15 dígitos.

### Leiaute 1.02 na produção restrita (provisório, 07-12-2026)

Desde 07-12-2026 a produção restrita (`SefinNacional_1.8.0`) só aceita `versao="1.02"` na DPS e
no pedido de evento, e gera chaves com **letras no código numérico** (posições 41–49). A crate
escreve a versão por ambiente (`Ambiente::versao_leiaute()`):

| Ambiente | `versao` |
|---|---|
| Produção | **1.01**, o leiaute publicado. Os endpoints 1.01 seguem em paralelo aos novos 1.02 (NT 009) |
| Produção restrita | **1.02** |

O XSD da produção restrita aceita a 1.02 e a chave nova por uma alteração local documentada em
`src/nfse/schemas/README.md`. Ela é provisória até a publicação do pacote 1.02.

A consulta do evento (`GET /nfse/{chave}/eventos/101101/1`) também mudou na 1.8.0. Agora devolve
`eventos: [{ arquivoXml, tipoEvento, numeroPedidoRegistroEvento, … }]`, com `arquivoXml` = Base64
do texto Base64 do GZip. O formato antigo (`eventoXmlGZipB64` na raiz) continua aceito.

## IBS/CBS na DPS

IBS/CBS faz parte da API pública de emissão de NFS-e. Na emissão regular de serviço nacional
por MEI ou Simples Nacional, declare o grupo com `NfseBuilder::ibs_cbs` sempre que a operação
exigir os campos. A aplicação fornece a classificação aplicável, incluindo quando declarar
o grupo conforme o regime, a competência e a operação. [Cronograma oficial da NFS-e](https://www.gov.br/nfse/pt-br/noticias/cgnfs-e-informa-ato-conjunto-rfb-cgibs-no-7-2026-atualiza-o-cronograma-de-obrigatoriedade-de-emissao-da-nfs-e-para-ibs-e-cbs/).

| Dado no cadastro fiscal | Campo Rust | Formato no XML |
|---|---|---|
| NBS do serviço | `Servico::codigo_nbs` | `cNBS` com 9 dígitos, obrigatório quando se usa `.ibs_cbs(...)` |
| Indicador da operação | `TributacaoIbsCbs::codigo_indicador_operacao` | `cIndOp` com 6 dígitos. Obrigatório no endpoint de produção v1.01 (NT 004). Em homologação use `None` se o indicador for inaplicável à classificação |
| Situação tributária | `TributacaoIbsCbs::cst` | `CST` com 3 dígitos |
| Classificação tributária | `TributacaoIbsCbs::codigo_classificacao_tributaria` | `cClassTrib` com 6 dígitos. Os 3 primeiros correspondem ao CST |
| Uso ou consumo pessoal | `TributacaoIbsCbs::consumo_pessoal` | `indFinal` com `Some(true)` para `1`, `Some(false)` para `0` ou `None` para omitir |

1. Passe os códigos como texto e preserve os zeros à esquerda. Use a classificação fiscal do
   serviço conforme as [tabelas oficiais da reforma tributária](https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/rtc/rtc).
2. Monte a DPS com `NfseBuilder::new()`, preencha o serviço já com NBS e passe
   `.ibs_cbs(TributacaoIbsCbs { ... })` antes de `.gerar_dps()`. Quando a operação puder ser
   declarada sem IBS/CBS, omita o método. [Exemplo do builder](../README.md#nfs-e-nacional).
3. Use o mesmo ambiente no `NfseClient`. `assinar()` aplica a assinatura e valida o XML no XSD
   correspondente. Guarde o ID e a DPS assinada antes de `transmitir()`. Se o retorno for
   indeterminado, consulte esse Id antes de retransmitir. [Recuperação após timeout](../API.md#recuperação-após-timeout).
4. Ao receber a autorização, guarde o XML original da NFS-e devolvido pela SEFIN. Use esse XML
   como fonte do grupo de IBS/CBS e dos totais retornados pelo autorizador.

O cliente seleciona a versão e o endpoint pelo ambiente. Em produção usa o leiaute v1.01 da
NT 004, disponível durante a transição para os endpoints v1.02.
[Comunicado oficial sobre a transição da SEFIN](https://www.gov.br/nfse/pt-br/noticias/releases-1-2-e-3-da-nota-tecnica-009-entram-em-producao-em-07-de-dezembro).

A DPS assinada com IBS/CBS foi validada localmente nos XSDs dos dois ambientes.
Em produção restrita, a SEFIN autorizou e permitiu consultar uma NFS-e de R$ 1,00 com os
campos de IBS/CBS. Para repetir o cenário em homologação, use o teste `nfse_live` e as
variáveis documentadas em [`env.example`](../env.example).

---

## Cancelamento direto

Para cancelar uma NFS-e emitida com IBS/CBS, informe a chave da nota no pedido de evento
101101. Os campos de IBS/CBS ficam no XML autorizado da nota. Guarde o XML do evento junto
dele. [Exemplo de cancelamento](../API.md#cancelamento-direto-da-nfs-e).

O `NfseClient` assina o `pedRegEvento` na versão do ambiente (`Ambiente::versao_leiaute`), valida o XSD do ambiente e envia
`pedidoRegistroEventoXmlGZipB64` em `POST /nfse/{chave}/eventos`. Antes de cada envio consulta
`GET /nfse/{chave}/eventos/101101/1`. Quando a SEFIN devolve o evento, a crate confere o XSD
e o vínculo com a nota, o ambiente e a sequência. Persista esse XML no registro da nota.

Uma resposta 5xx, timeout ou retorno inválido mantém o cancelamento indeterminado. A mensagem
`E0840` também exige conciliação, pois pode indicar outro evento vinculado. O consumidor pode
retomar com o pedido assinado que guardou. O aceite deste fluxo foi verificado em transporte
simulado e o pedido foi validado nos XSDs oficiais com certificado sintético.
[Manual da API de Eventos](https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/producao-restrita/prod-res-manual-municipios-emissor-publico-api-snnfse-v1-2-20261123.pdf).

## Substituição

Disponível no código em desenvolvimento.

`NfseBuilder::substituicao(Substituicao { .. })` escreve o grupo `subst` logo depois de
`cLocEmi`, nos dois leiautes. A DPS substituta é uma emissão completa, com série e número
próprios, transmitida por `transmitir`. Quando a SEFIN autoriza a substituta, ela própria
registra na nota antiga o evento 105102 (cancelamento por substituição), com o motivo tirado da
DPS. O consumidor não assina nem envia evento. Exemplo em
[`API.md`](../API.md#substituição-da-nfs-e).

O builder confere antes de gerar a DPS:

- chave com 50 posições e **dígito verificador** válido (módulo 11, pesos 2 a 9) (E0042);
- município (posições 1–7), tipo de inscrição (9) e CPF/CNPJ (10–23) da chave **iguais** aos do
  Id desta DPS: só se substitui nota do mesmo prestador no mesmo município (E0042);
- motivo `Outros` (99) **com** descrição (E0078); descrição de 15 a 255 caracteres em qualquer
  motivo.

Ficam com a SEFIN, porque dependem da nota antiga ou do município: prazo de substituição
(E0050, exceto motivos 01 e 02), nota já cancelada (E0046), manifestação do tomador (E0070,
E0072), bloqueios do município (E0066, E0076) e os campos que não podem mudar conforme a opção
pelo Simples nas duas notas (E0059–E0064: competência, `cTribNac`, local da prestação, tomador,
valor). A rejeição da nova DPS preserva a situação anterior da nota original.

## Ambientes

| | Nome oficial | Endereço da API (SEFIN) | `tpAmb` | Valor fiscal |
|---|---|---|---|---|
| Testes | **Produção restrita** (é a "homologação" da NFS-e) | `https://sefin.producaorestrita.nfse.gov.br/SefinNacional` | 2 | nenhum |
| Real | Produção | `https://sefin.nfse.gov.br/SefinNacional` | 1 | sim |

`Ambiente::ProducaoRestrita` / `Ambiente::Producao`. O cliente recusa, sem enviar nada, DPS de um
ambiente transmitida por cliente de outro.

A comunicação é REST/JSON com **TLS mútuo**: o certificado A1 (ICP-Brasil, com "Autenticação do
Cliente") vai no TLS e também assina a DPS. Sem certificado, o servidor responde **403 do IIS**
(página HTML), não um erro da API.

---

## Diagnóstico do convênio municipal

A adesão do município é **separada por ambiente**. Um município ativo em produção pode ter outra
situação na produção restrita. A SEFIN avalia o convênio conforme o regime e a competência.

**Como conferir** (só leitura, com o A1 no TLS) — fica no **ADN**, não na SEFIN:

```text
GET https://adn.producaorestrita.nfse.gov.br/parametrizacao/{códigoIBGE}/convenio   (restrita)
GET https://adn.nfse.gov.br/parametrizacao/{códigoIBGE}/convenio                    (produção)
```

```json
{"parametrosConvenio":{"aderenteAmbienteNacional":1,"aderenteEmissorNacional":1,
 "situacaoEmissaoPadraoContribuintesRFB":1,"aderenteMAN":0,"permiteAproveitametoDeCreditos":true},
 "mensagem":"Parâmetros do convênio recuperados com sucesso."}
```

- `aderenteEmissorNacional = 0`: o município não usa o Emissor Nacional naquele ambiente.
- HTTP 404 com *"O convênio do município … ainda não está ativo no Sistema Nacional da NFS-e"*: sem
  convênio naquele ambiente.
- O painel de monitoramento de adesões do gov.br/nfse mostra o mesmo.

### Exceção do MEI (Anexo I oficial)

Pela aba de regras da DPS do Anexo I (produção v1.01-20260209 e produção restrita
v1.01-20261124), as regras de convênio do município emissor **não se aplicam a MEI**
(`opSimpNac = 2`):

| Regra | Exige | Exceção |
|---|---|---|
| E0016 | competência ≥ data de ativação do convênio | MEI |
| E0037 | município emissor no cadastro de convênio | MEI |
| E0038 | convênio "ATIVO" | MEI |
| E0039 | município parametrizado para os emissores públicos nacionais | MEI; na planilha da restrita, também ME/EPP com `regApTribSN = 1` e competência ≥ 01/11/2026 |
| E0041 | MEI emite pelo município do endereço no cadastro CNPJ | — |

Use a checagem de convênio como diagnóstico e considere as exceções das regras de emissão.

### Sem município ativo na produção restrita

1. Pedir à prefeitura que ative o convênio também no ambiente de testes.
2. Testar com uma empresa de outro município ativo na restrita.
3. Validar a DPS localmente com o XSD e o transporte simulado enquanto a homologação estiver
   indisponível.

---

## Problema conhecido: produção restrita respondendo 403 a todo pedido

Em 23-11-2026, a API da produção restrita (`sefin.producaorestrita.nfse.gov.br`) respondeu
**HTTP 403 do IIS** ("You do not have permission to view this directory or page using the
credentials that you supplied") a **todo** pedido, com certificado válido. A crate classifica essa
resposta do `transmitir` como `ErroEnvio::Indeterminado` (não é JSON da API) e o `consultar_dps`
devolve `DfeError::Webservice` com o HTTP 403.

**Diagnóstico** — feito assim, e repetível por quem cair no mesmo caso:

| Teste | Produção restrita | Produção |
|---|---|---|
| `HEAD /SefinNacional/dps/{id}` sem certificado | 403 | 403 |
| `HEAD /SefinNacional/dps/{id}` **com** A1 | **403** | **404** (DPS inexistente — resposta da API) |
| `GET /SefinNacional/docs/index` com A1 | **403** (também em `/API/SefinNacional/docs`) | 200 |
| Servidor pede o certificado no TLS? | **não** (nem em TLS 1.2 com renegociação) | sim |
| Mesmo teste no navegador com o A1 | 403 | — |
| ADN da restrita (`adn.producaorestrita…`) com o A1 | responde normalmente | — |

Ferramentas: o próprio cliente da crate, `openssl s_client` (`-cert`/`-key` em PEM extraído do
PFX, testando `-tls1_2` e o padrão) e o navegador com o certificado instalado. Com os mesmos rede,
máquina e certificado, a **produção** pediu o certificado e atendeu — então rede, certificado e o
endereço `/SefinNacional` estão certos, e o 403 é do servidor da produção restrita, antes da API
(nenhuma regra de negócio chega a rodar: uma rejeição de convênio viria em JSON com `E0039` etc.).

```bash
# Extrair o PEM do PFX (apague o arquivo depois do teste)
openssl pkcs12 -in certificado.pfx -nodes -out cert.pem          # pede a senha
H=sefin.producaorestrita.nfse.gov.br                               # ou sefin.nfse.gov.br
printf "HEAD /SefinNacional/dps/DPS%042d HTTP/1.1\r\nHost: $H\r\nConnection: close\r\n\r\n" 1 \
  | openssl s_client -quiet -connect $H:443 -servername $H -cert cert.pem -key cert.pem
rm cert.pem
```

Leitura do resultado: **403 sem pedir certificado** na restrita e **404 com certificado** na
produção = o caso descrito aqui. Não há o que ajustar do lado do cliente; o caminho é o
**Fale Conosco** do [gov.br/nfse](https://www.gov.br/nfse), informando endereço, horário e que a
produção responde com o mesmo certificado.

**Resposta real da produção para DPS inexistente** (travada em teste da crate):

```json
{ "tipoAmbiente": 0, "dataHoraProcessamento": "2026-11-23T18:21:21.6638409-03:00",
  "erro": { "codigo": "E2404", "descricao": "Não foi gerada uma NFS-e com o identificador de DPS informado" } }
```

O método recebe o Id do XML com prefixo `DPS` e envia os 42 dígitos seguintes na URL. A consulta
de Ids com CNPJ alfanumérico em produção restrita ainda está pendente. HTTP 404 com
`E2404` confirma `ConsultaDps::NaoEncontrada`. O teste de homologação de 07/12/2026 confirmou
`E2400` com prefixo e `E2404` sem prefixo para a mesma DPS ausente. A crate interpreta as
respostas em camelCase ou PascalCase.

---

## Testes

- Offline (`cargo test --features nfse`): assinatura com PFX sintético (XML assinado travado em
  snapshot e conferido à parte com lxml e `openssl dgst -verify`), XSD dos dois ambientes e o
  cliente REST com transporte simulado.
- Ciclo real opt-in, **sempre na produção restrita** (ambiente fixo no código):
  `cargo test --features "sefaz-live nfse" --test nfse_live -- --nocapture`, com
  `DFE_TEST_NFSE_*` no `.env` (ver `env.example`). Serviço de R$ 1,00.

## Referências

- [Manual Integrado do SN NFS-e](https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/manualintegradosnnfse_v1-00-02-producao.pdf) — §6.1.4, padrão de assinatura
- [APIs — Produção Restrita e Produção](https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/apis-prod-restrita-e-producao)
- Anexo I — [produção](https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/documentacao-atual/anexo_i-sefin_adn-dps_nfse-snnfse-v1-01-20260209.xlsx) · [produção restrita](https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/producao-restrita/anexo_i-sefin_adn-dps_nfse-snnfse_prodrest-v1-01-20261124.xlsx)
