# XSDs oficiais da DPS e dos eventos v1.01

Embutidos na crate (`src/nfse/xsd.rs`, `include_bytes!`) para validar a DPS, o pedido de
registro e o evento retornado. A pasta `eventos` reúne três arquivos equivalentes nos dois
ZIPs (`pedRegEvento`, `evento` e `tiposEventos`), com espaços finais e quebras de linha
normalizados. Cada ambiente fornece seus próprios tipos simples e esquema de assinatura.

| Pasta | Pacote | SHA-256 do ZIP |
|---|---|---|
| `prod` | [Produção v1.01-20260209](https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/documentacao-atual/esquemas-xsd-v1.01-20260209.zip) | `e7935cbd9470527c6cc32984c1b2263e614183bf0139ce2733eaaed2de9a8072` |
| `rest` | [Produção restrita v1.01-20261124](https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/producao-restrita/esquemas-xsd-producao-restrita-20261124.zip) | `1ca83c1a7929f6d5684c9a17700fe3d3a375e4ea12b7ccb832bfc369768902c0` |

## Única alteração: `TSSerieDPS` no pacote de produção

O original de produção usa `^0{0,4}\d{1,5}$` em `TSSerieDPS` (`prod/tiposSimples_v1.01.xsd`).
Na sintaxe de expressão regular do XSD, `^` e `$` **não são âncoras**: o padrão já casa com o
valor inteiro, e o libxml2 lê os dois como caracteres literais. Com o original, toda DPS de
produção era reprovada na série. A linha passou a `0{0,4}\d{1,5}`, que é o que o padrão quer
dizer. A pasta `rest` usa os esquemas oficiais com normalização de quebras de linha e remoção
de uma tabulação final de linha.

| Arquivo (LF) | SHA-256 |
|---|---|
| `prod/tiposSimples_v1.01.xsd` original | `a2769845a367fdee495eb5a6ea6343639d36e0e5474ff65eb7b79a763fba9341` |
| `prod/tiposSimples_v1.01.xsd` corrigido | `70f16e2b638ab64658a7e05605274bc715d140aaf31e9b16f7bc1fba95f385fc` |

Travado por `nfse::xsd::tests::xsd_de_producao_tem_a_serie_sem_ancoras_literais`. Pacote novo
de produção: conferir se a SEFIN corrigiu o padrão antes de reaplicar a correção.

## Provisório: leiaute 1.02 na produção restrita (07-12-2026)

Em 07-12-2026 a produção restrita (`SefinNacional_1.8.0`) passou a recusar toda DPS e todo
pedido de evento com `versao` 1.00 ou 1.01: `E1235 … TVerNFSe - The Pattern constraint
failed`. Com o mesmo conteúdo e `versao="1.02"`, autorizou a DPS e registrou o cancelamento.
As notas autorizadas trazem o **código numérico da chave (posições 41–49) com letras**, por
exemplo `…2612` + `00900FZOM` + DV. O DV continua sendo o módulo 11 sobre ASCII − 48.

O pacote oficial 1.02 (NT 009, releases 1–3) ainda não foi publicado. O
[comunicado](https://www.gov.br/nfse/pt-br/noticias/releases-1-2-e-3-da-nota-tecnica-009-entram-em-producao-em-07-de-dezembro)
anuncia layouts e schemas 1.02 em endpoints novos a partir de 08-12-2026, em paralelo aos
endpoints 1.01 de produção. Até sair, `rest/tiposSimples_v1.01.xsd` tem seis padrões
alterados à mão:

| Tipo | Original | Alterado |
|---|---|---|
| `TVerNFSe` | `1\.00\|1\.01` | `1\.00\|1\.01\|1\.02` |
| `TSIdNFSe` | `NFS[0-9]{9}[0-9A-Z]{14}[0-9]{27}` | `…[0-9]{17}[0-9A-Z]{9}[0-9]` |
| `TSChaveNFSe` | `[0-9]{6}([0-9A-Z]{14})[0-9]{30}` | `…[0-9]{20}[0-9A-Z]{9}[0-9]` |
| Id do pedido (`PRE`) | `…[0-9]{33}` | `…[0-9]{17}[0-9A-Z]{9}[0-9]{7}` |
| `TSIdEvento` (`EVT`) | `…[0-9]{36}` | `…[0-9]{17}[0-9A-Z]{9}[0-9]{10}` |
| `TSIdNumEvento` | `…[0-9]{33}` | `…[0-9]{17}[0-9A-Z]{9}[0-9]{7}` |

| Arquivo (LF) | SHA-256 |
|---|---|
| `rest/tiposSimples_v1.01.xsd` do pacote 20261124 | `1b3bb0aa7600540fba4ec21fae0d30fd9468fe12dd85670f859b68da8fd85d50` |
| `rest/tiposSimples_v1.01.xsd` alterado | `e388c28d9962bc0baf81992e67519d20fca3b9cc26251f021805c578a22e584a` |

A versão escrita sai de `Ambiente::versao_leiaute()`: produção **1.01**, produção restrita
**1.02**. Os testes `xsd_da_producao_restrita_aceita_a_versao_1_02_e_o_codigo_alfanumerico` e
`versao_do_leiaute_por_ambiente` travam essa escolha. **Quando o pacote 1.02 sair:** trocar a
pasta `rest` pelo pacote oficial e conferir se mudou mais do que versão e chave. Também é
preciso decidir quando produção passa para os endpoints 1.02.
