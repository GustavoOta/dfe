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
