# Changelog

## [0.32.2](https://github.com/jolars/panache/compare/panache-formatter-v0.32.1...panache-formatter-v0.32.2) (2027-01-02)

### Bug Fixes

- **parser:** preserve executable code spans inside inline math ([`d4045e4`](https://github.com/jolars/panache/commit/d4045e4a703d28c5f679fff4be2f149d4c7ce4cb)), fixes [#712](https://github.com/jolars/panache/issues/712)

### Dependencies

- updated crates/panache-parser to v0.38.2

## [0.32.1](https://github.com/jolars/panache/compare/panache-formatter-v0.32.0...panache-formatter-v0.32.1) (2026-12-19)

### Bug Fixes

- **formatter:** preserve standalone Quarto include lines ([`73b7a7e`](https://github.com/jolars/panache/commit/73b7a7e085432e4b92d303f5a980d6f6c5d1b8eb)), fixes [#690](https://github.com/jolars/panache/issues/690)

### Dependencies

- updated crates/panache-parser to v0.38.1

## [0.32.0](https://github.com/jolars/panache/compare/panache-formatter-v0.31.1...panache-formatter-v0.32.0) (2026-12-14)

### Features

- **formatter:** add display math and sentence wrapping options ([`e3245b6`](https://github.com/jolars/panache/commit/e3245b65b5d3272ca1bd9ec64ab0021aff6d4596))
- expose config loading and notebook rewriting in the formatter ([`d1707b0`](https://github.com/jolars/panache/commit/d1707b0e11d6f6a1792615668dee2ed56258fa03))
- **lsp:** add pipe table width distribution actions ([`d1513f1`](https://github.com/jolars/panache/commit/d1513f1e48c1bc2c61f038daa2417a34c0def6b0)), refs [#677](https://github.com/jolars/panache/issues/677)
- **lsp:** add a code action to align wide pipe tables ([`4a938af`](https://github.com/jolars/panache/commit/4a938afcfa77ca1a0d9bc70eed2646d5ce721dd7)), closes [#677](https://github.com/jolars/panache/issues/677)

### Bug Fixes

- **cli:** use local configs when walking input paths ([`ff31bba`](https://github.com/jolars/panache/commit/ff31bbac727bee4a0caaac2f60ed57973bcf8462))

### Dependencies

- updated crates/panache-parser to v0.38.0

## [0.31.1](https://github.com/jolars/panache/compare/panache-formatter-v0.31.0...panache-formatter-v0.31.1) (2026-12-08)

### Bug Fixes

- preserve block boundaries under semantic wrapping ([`2c1bf5f`](https://github.com/jolars/panache/commit/2c1bf5f95ed258836877b873f01bf96b9a9c2a8a)), refs [#658](https://github.com/jolars/panache/issues/658)
- **formatter:** preserve literal div marker line breaks ([`ec33878`](https://github.com/jolars/panache/commit/ec3387801b6dfdb3872370621f11ba4eedf33509)), refs [#658](https://github.com/jolars/panache/issues/658)
- preserve Pandoc code fence boundaries ([`7d5420e`](https://github.com/jolars/panache/commit/7d5420ec47ac7e05b3153bd7c12cf74881078e74)), refs [#658](https://github.com/jolars/panache/issues/658)
- preserve table caption attachment ([`3602741`](https://github.com/jolars/panache/commit/3602741d48a05e3baa9177a6aee43cb4bb093b2c)), refs [#658](https://github.com/jolars/panache/issues/658)
- **parser:** handle carriage returns between quote markers ([`459e892`](https://github.com/jolars/panache/commit/459e8921e6158af2346adf9bab5447d6397be9ac)), refs [#658](https://github.com/jolars/panache/issues/658)
- **parser:** preserve Pandoc list item boundaries ([`6fb1db8`](https://github.com/jolars/panache/commit/6fb1db8f772d41f47084506e575f3ea2d2fa03fb)), refs [#658](https://github.com/jolars/panache/issues/658)
- **parser:** preserve definition list boundaries ([`e36fb90`](https://github.com/jolars/panache/commit/e36fb908fa543634fabf23a41bb89fb158bd1d27)), refs [#658](https://github.com/jolars/panache/issues/658)
- **parser:** preserve Pandoc footnote continuation boundaries ([`d2096d7`](https://github.com/jolars/panache/commit/d2096d7e0a4611d24503e9326e100882e6274e1f)), refs [#658](https://github.com/jolars/panache/issues/658)
- **formatter:** preserve spacing around ignore directives ([`8610367`](https://github.com/jolars/panache/commit/8610367c50a916bcf6694f72af40a58cfa1ec8d4)), refs [#658](https://github.com/jolars/panache/issues/658)
- **formatter:** preserve dash runs in multiline table cells ([`2b71d91`](https://github.com/jolars/panache/commit/2b71d912512d94eefa82e97224ff1bde4aa2aeac)), refs [#658](https://github.com/jolars/panache/issues/658)
- **formatter:** preserve literal tabs in CommonMark code spans ([`052aead`](https://github.com/jolars/panache/commit/052aead5093aa7599f7914267498dca2d1e661c6))
- **formatter:** preserve Pandoc tables after bare list markers ([`3317a41`](https://github.com/jolars/panache/commit/3317a413fa134f812f037f6efa218ec511452362))
- **formatter:** preserve paragraphs after quoted lists ([`3b5ecb4`](https://github.com/jolars/panache/commit/3b5ecb412583ac3ab7c647ca944691ee3007dc4f))
- **formatter:** allow overflow in the last multiline table column ([`e27a135`](https://github.com/jolars/panache/commit/e27a135b82772d97f51454b17a9a2fdd1e764bb4)), refs [#663](https://github.com/jolars/panache/issues/663)
- **formatter:** keep indented tables with an unindented caption as tables (#663) ([`085f822`](https://github.com/jolars/panache/commit/085f82272f04005c0079b5a2777acdf8325e4478)), refs [#663](https://github.com/jolars/panache/issues/663)
- **formatter:** preserve multiline code spans in ATX headings ([`8dd5f1e`](https://github.com/jolars/panache/commit/8dd5f1ebcb07cf64f0c6051b43ab815e6ec6361a))
- **formatter:** preserve literal list markers in quoted prose ([`3aa01c7`](https://github.com/jolars/panache/commit/3aa01c73c6e555d0a61e148121925cb8c5bf9606))
- **formatter:** preserve literal Setext markers in semantic wrapping ([`470bdd4`](https://github.com/jolars/panache/commit/470bdd4179031a3601464b6f6b1e8faecda59c75))
- **formatter:** preserve list-indented raw HTML ([`d1d6c5c`](https://github.com/jolars/panache/commit/d1d6c5cc1fdba3c288079014d021d9c8f7519fe2))
- **formatter:** keep indented raw HTML inline ([`43e5756`](https://github.com/jolars/panache/commit/43e575655483efefe040611d6f8cebe80b633c0c))
- **formatter:** preserve prose in quoted HTML divs ([`ae0848b`](https://github.com/jolars/panache/commit/ae0848b0927e528b062eceab15853ce6bdc11446))
- **formatter:** preserve escaped spaces before soft breaks ([`743908f`](https://github.com/jolars/panache/commit/743908fc4043ec7c9a1b334bfb98dc36693d4200))
- **formatter:** preserve lazy quoted code span continuations ([`31973af`](https://github.com/jolars/panache/commit/31973af7b0e2c3d6998746a1f159760746747488))
- **formatter:** preserve indented hash prose after reference definitions ([`3665a69`](https://github.com/jolars/panache/commit/3665a69a8530bb3267c6a4791200c4ad066efd7f))
- **formatter:** preserve literal dashes after reference definitions ([`9e5c32f`](https://github.com/jolars/panache/commit/9e5c32f13c585b7341084710ea7a5bcf1b8c8b8b))
- **formatter:** preserve ordered-marker prose after reference definitions ([`bdf21a2`](https://github.com/jolars/panache/commit/bdf21a20d379cd1f3655c368bb6da19458ee5909))
- **formatter:** preserve indented `>` text after hard breaks ([`8a68dea`](https://github.com/jolars/panache/commit/8a68dea03fe04d174379b2254a8d8dfe967f26d2))
- **formatter:** preserve indented `#` text after hard breaks ([`185f5d7`](https://github.com/jolars/panache/commit/185f5d74eb2f5e3c1d5bb9534bef54d66c1a9dab))
- **formatter:** keep CommonMark lists with fenced code tight ([`a739dd4`](https://github.com/jolars/panache/commit/a739dd4bf6009422694ac8d24064cc5839e8ecfc))
- **parser:** preserve Pandoc Setext headings starting with ordered markers ([`ca9bdba`](https://github.com/jolars/panache/commit/ca9bdba3f28e272a49a939c459bb6a6f7693084b))
- **formatter:** keep CommonMark lists with quotes tight ([`ff61c83`](https://github.com/jolars/panache/commit/ff61c833159913f457e53425a54091d7c2e6635e))
- **formatter:** preserve multiline CommonMark code span spacing ([`9e275b2`](https://github.com/jolars/panache/commit/9e275b2efe49efbf5d334be1a1793cceb19b7b25))
- **formatter:** preserve trailing spaces in Pandoc emphasis ([`6a3bb93`](https://github.com/jolars/panache/commit/6a3bb93f580eccdf6b3eb6a854a9966344a77089))
- **formatter:** preserve hard breaks after backslashes ([`65eafa0`](https://github.com/jolars/panache/commit/65eafa049aeff71f01533b15cbcea1dc1ce0a473))
- **parser:** resolve caret-prefixed CommonMark references ([`8e27a86`](https://github.com/jolars/panache/commit/8e27a863639781b903f598e5f73a3a9f52ed24bf))
- **formatter:** keep definitions with leading comments compact ([`80c2e39`](https://github.com/jolars/panache/commit/80c2e399a9406adcdd6167761586f9ef5f833e43))
- **formatter:** preserve escaped quotes in Markdown attributes ([`6e7233d`](https://github.com/jolars/panache/commit/6e7233d2d92270d15e3c6995e99990be7d65d297))
- **formatter:** preserve YAML block scalars in sequences ([`a3468b8`](https://github.com/jolars/panache/commit/a3468b895172b78c4c73b60696dbcace4fdbf82e))
- **formatter:** keep Setext headings with multiline emphasis ([`e9f0a6d`](https://github.com/jolars/panache/commit/e9f0a6d24f0c4485bc134684c3e54f5b6f85c4b5))
- **formatter:** stabilize nested fences and metadata in fenced divs ([`4794a4c`](https://github.com/jolars/panache/commit/4794a4c77563365e1a4a80325dd6cd5dd42a1b5c))
- **formatter:** preserve implicit reference labels ([`75dd9d4`](https://github.com/jolars/panache/commit/75dd9d45ae5ce324b7287b49f37e067a711ffcea))
- **formatter:** preserve literal TeX verb command payloads ([`2e01d53`](https://github.com/jolars/panache/commit/2e01d5302a46268d5c4f3e9d763783fef0628698))
- **formatter:** preserve adjacent nested emphasis markers ([`de48436`](https://github.com/jolars/panache/commit/de484362f54a25a528aa98ee5b4d27f416ce3095))
- **formatter:** escape quotes in fenced code attributes ([`125aa65`](https://github.com/jolars/panache/commit/125aa656336b83e460cebaa9445f4a2ef0858912))
- **formatter:** avoid duplicating prefixes in preserved display math ([`d1fc458`](https://github.com/jolars/panache/commit/d1fc4584bc08e67ea95846f3d6276b19e7817674))
- **formatter:** use tilde fences for info strings with backticks ([`2828579`](https://github.com/jolars/panache/commit/282857948ea7edabb78176706f890a9202dbd06b))
- **formatter:** preserve quoting in link titles containing double quotes ([`2f95544`](https://github.com/jolars/panache/commit/2f95544110cdbb5ff1a878a1f56bc9c3a9701814))
- **formatter:** preserve example markers in list continuation text ([`5b9eaab`](https://github.com/jolars/panache/commit/5b9eaab846d9033b60119d3a43ed5ed45f9073c2)), fixes [#649](https://github.com/jolars/panache/issues/649)
- **formatter:** preserve nonbreaking spaces and form feeds in reflow ([`bf144fa`](https://github.com/jolars/panache/commit/bf144faf30b34e81029333c01f12d2163b223725)), refs [#647](https://github.com/jolars/panache/issues/647)
- **formatter:** keep slide pause intact with sentence wrap (#647) ([`919522a`](https://github.com/jolars/panache/commit/919522a528ae2d566bd63dfc33b38432437816d7)), closes [#645](https://github.com/jolars/panache/issues/645), refs [#647](https://github.com/jolars/panache/issues/647)

### Dependencies

- updated crates/panache-parser to v0.37.1

## [0.31.0](https://github.com/jolars/panache/compare/panache-formatter-v0.30.0...panache-formatter-v0.31.0) (2026-11-26)

### Features

- add VitePress Markdown flavor ([`fe76596`](https://github.com/jolars/panache/commit/fe76596ecee10185a6d322f197d6eeeea9ed30d3))

### Bug Fixes

- **formatter:** keep a table after a list flush left (#640) ([`72f89ce`](https://github.com/jolars/panache/commit/72f89ce5378780a6955368170b25be31d30edb6e)), refs [#640](https://github.com/jolars/panache/issues/640)
- **formatter:** don't wrap @label. or @label) to a line start (#641) ([`c1561f0`](https://github.com/jolars/panache/commit/c1561f055d2976a422fed78ff249f2377fffbaaa)), refs [#641](https://github.com/jolars/panache/issues/641)

### Dependencies

- updated crates/panache-parser to v0.37.0

## [0.30.0](https://github.com/jolars/panache/compare/panache-formatter-v0.29.0...panache-formatter-v0.30.0) (2026-11-17)

### Features

- support Jupyter notebook Markdown formatting ([`8e07e70`](https://github.com/jolars/panache/commit/8e07e7099d50159b629c4c281cc9299d4f0b8243)), closes [#619](https://github.com/jolars/panache/issues/619)

### Bug Fixes

- **formatter:** add blank line after code blocks before paragraphs ([`de56ebf`](https://github.com/jolars/panache/commit/de56ebfcd0013189c22e31624e6d90adbe9b84bc)), fixes [#626](https://github.com/jolars/panache/issues/626)
- preserve myst directive bodies and fences ([`6ee8f12`](https://github.com/jolars/panache/commit/6ee8f12eb582ff7711aa4a2ecb86e7a5a028bdd9)), fixes [#620](https://github.com/jolars/panache/issues/620)
- **parser:** preserve eval-rst directive bodies (#622) ([`fb920e5`](https://github.com/jolars/panache/commit/fb920e5c746662bfd1e411413fe48f74606b8211)), ref [#620](https://github.com/jolars/panache/issues/620)

### Dependencies

- updated crates/panache-parser to v0.36.0

## [0.29.0](https://github.com/jolars/panache/compare/panache-formatter-v0.28.2...panache-formatter-v0.29.0) (2026-11-11)

### Features

- **cli:** add inspect command ([`1545ef4`](https://github.com/jolars/panache/commit/1545ef4f77e299104c504434170a3fa556579e4d)), closes [#601](https://github.com/jolars/panache/issues/601)
- **formatter:** preserve punctuation by default ([`ca09ecc`](https://github.com/jolars/panache/commit/ca09ecc46f86a56554d345b3abe3a61b75fe28dd)), ref [#605](https://github.com/jolars/panache/issues/605) and [#607](https://github.com/jolars/panache/issues/607)
- **formatter:** add smart punctuation modes ([`38c161e`](https://github.com/jolars/panache/commit/38c161ee428a27813bfcd7bc7c8530f49c3540df)), closes [#605](https://github.com/jolars/panache/issues/605), ref [#607](https://github.com/jolars/panache/issues/607)

### Bug Fixes

- don’t apply `smart` transform to raw/code inline (#610) ([`15502cc`](https://github.com/jolars/panache/commit/15502ccd2f3339c7de218de8875016d2fd75429a))
- **formatter:** preserve list block separators ([`fd9dbf4`](https://github.com/jolars/panache/commit/fd9dbf4c945296f4e38af94ae0e0d301d679092b)), fixes [#602](https://github.com/jolars/panache/issues/602)
- **formatter:** trim excess pipe table padding ([`d77e076`](https://github.com/jolars/panache/commit/d77e076b58f5a90e574e82366ebede92b137e4f3)), fixes [#599](https://github.com/jolars/panache/issues/599)
- **formatter:** keep `et al.` together ([`a5bb5e1`](https://github.com/jolars/panache/commit/a5bb5e11301bb373a2034f3ec3362dd258e50b42)), closes [#593](https://github.com/jolars/panache/issues/593)

### Dependencies

- updated crates/panache-parser to v0.35.0

## [0.28.2](https://github.com/jolars/panache/compare/panache-formatter-v0.28.1...panache-formatter-v0.28.2) (2026-10-30)

### Dependencies

- updated crates/panache-parser to v0.34.2

## [0.28.1](https://github.com/jolars/panache/compare/panache-formatter-v0.28.0...panache-formatter-v0.28.1) (2026-10-26)

### Bug Fixes

- **parser:** expose IDs in raw CommonMark HTML ([`b076c95`](https://github.com/jolars/panache/commit/b076c955aa49d1a4ff9bb32cbc132e83d57b9a04))

### Dependencies

- updated crates/panache-parser to v0.34.1

## [0.28.0](https://github.com/jolars/panache/compare/panache-formatter-v0.27.1...panache-formatter-v0.28.0) (2026-10-16)

### Features

- add Hugo flavor and syntax preservation (#570) ([`7247d79`](https://github.com/jolars/panache/commit/7247d79e8b78f74404fc1f258d89bcf5fe382f91)), closes [#558](https://github.com/jolars/panache/issues/558)

### Bug Fixes

- preserve definition bodies when formatting ([`4e95495`](https://github.com/jolars/panache/commit/4e95495554b9b832279b117562bbbdb9c9e2f463)), fixes [#576](https://github.com/jolars/panache/issues/576)
- **formatter:** normalize unnumbered headings ([`4fe2f30`](https://github.com/jolars/panache/commit/4fe2f308b5e3d8a8c0e7571228ff1465172f748a)), closes [#463](https://github.com/jolars/panache/issues/463)
- **parser:** start HTML blocks after list markers ([`598fd82`](https://github.com/jolars/panache/commit/598fd82deaa627a1a9a76694a8900a2b2e0f736d)), fixes [#559](https://github.com/jolars/panache/issues/559)
- **parser:** require paragraph context for lazy list lines ([`a39a6e7`](https://github.com/jolars/panache/commit/a39a6e7d10437c69421b67cd0e276ff52bf89afe)), fixes [#561](https://github.com/jolars/panache/issues/561)
- **parser:** retain blocks after empty list markers ([`f6d117b`](https://github.com/jolars/panache/commit/f6d117becbf668b6ce4ee1f92643068d64300094)), fixes [#560](https://github.com/jolars/panache/issues/560)
- **parser:** detect HTML blocks at a nested list item's content column (#566) ([`d271057`](https://github.com/jolars/panache/commit/d27105781a8d103a2383ab5e09661435531cf0df))

### Dependencies

- updated crates/panache-parser to v0.34.0

## [0.27.1](https://github.com/jolars/panache/compare/panache-formatter-v0.27.0...panache-formatter-v0.27.1) (2026-10-12)

### Dependencies

- updated crates/panache-parser to v0.33.0

## [0.27.0](https://github.com/jolars/panache/compare/panache-formatter-v0.26.1...panache-formatter-v0.27.0) (2026-10-09)

### Features

- **parser:** support example-list counter resets ([`e28d49b`](https://github.com/jolars/panache/commit/e28d49b7c25d4d3cf3bc9ea5fa314969a24e180b))

### Bug Fixes

- **formatter:** normalize fenced div attribute spacing ([`08599a2`](https://github.com/jolars/panache/commit/08599a2cf4afcaa1af72f10904e154620c8e845e))
- **formatter:** normalize emphasis in preserve mode ([`8e184db`](https://github.com/jolars/panache/commit/8e184db83f2bdc64ac44774dc9b6d23d80d621a1))
- normalize heading prose whitespace ([`7f429d7`](https://github.com/jolars/panache/commit/7f429d7b231c5cab335af49f6ea3e34efe835311)), fixes [#553](https://github.com/jolars/panache/issues/553)

### Dependencies

- updated crates/panache-parser to v0.32.0

## [0.26.1](https://github.com/jolars/panache/compare/panache-formatter-v0.26.0...panache-formatter-v0.26.1) (2026-10-02)

### Dependencies

- updated crates/panache-parser to v0.31.1

## [0.26.0](https://github.com/jolars/panache/compare/panache-formatter-v0.25.0...panache-formatter-v0.26.0) (2026-09-30)

### Features
- support code style metadata ([`88dcc1e`](https://github.com/jolars/panache/commit/88dcc1eba4ea6801c0d4a726e86bf55417333977))
- **lsp:** complete reference link labels ([`035a8b3`](https://github.com/jolars/panache/commit/035a8b3b65dc8bef0c8c4b5bcebb673ecc469f3a))

### Bug Fixes
- **formatter:** preserve leading math sign spacing ([`7f3d427`](https://github.com/jolars/panache/commit/7f3d427772d19b66bee1a098af49c5ad91be5d76))

### Dependencies
- updated crates/panache-parser to v0.31.0

## [0.25.0](https://github.com/jolars/panache/compare/panache-formatter-v0.24.2...panache-formatter-v0.25.0) (2026-09-22)

### Features
- **lsp:** convert to and from grid tables ([`fce260b`](https://github.com/jolars/panache/commit/fce260b89749713ba34be4b0baa62da545d9832c))
- **lsp:** add conversion to pipe tables ([`39ce805`](https://github.com/jolars/panache/commit/39ce8053114801e5138027c6519dc7dcb34a8526))
- **lsp:** add table style conversions ([`5fecfae`](https://github.com/jolars/panache/commit/5fecfae01953218075176753fdd4574c0a2f194a))

### Bug Fixes
- **formatter:** avoid duplicate HTML span prefixes ([`9fe51d8`](https://github.com/jolars/panache/commit/9fe51d80f749c88fd790a1e3984e028c3c236762)), fixes [#542](https://github.com/jolars/panache/issues/542)
- **formatter:** wrap unresolved reference text ([`fae61b1`](https://github.com/jolars/panache/commit/fae61b1a409d02de94cf5b41b9e5ad0fe87d6918)), fixes [#540](https://github.com/jolars/panache/issues/540) and [#541](https://github.com/jolars/panache/issues/541), refs [#542](https://github.com/jolars/panache/issues/542)
- **formatter:** preserve math indentation in lists ([`d45928d`](https://github.com/jolars/panache/commit/d45928d049b03bb2f7a918a01d97dc8a4c0d9673))
- **formatter:** normalize nested table whitespace ([`b7d42be`](https://github.com/jolars/panache/commit/b7d42bea3b0113c0860cd8334aa87ed42c6312eb)), fixes [#538](https://github.com/jolars/panache/issues/538)
- **lint:** include executable inline expressions ([`88639f5`](https://github.com/jolars/panache/commit/88639f58d043c62591ebef19a561b5c877108655))

### Performance Improvements
- **formatter:** defer unnecessary text copies ([`da30065`](https://github.com/jolars/panache/commit/da3006595e3c3b4944c15b7d539852815bd811e5))

### Dependencies
- updated crates/panache-parser to v0.30.0

## [0.24.2](https://github.com/jolars/panache/compare/panache-formatter-v0.24.1...panache-formatter-v0.24.2) (2026-09-16)

### Bug Fixes
- **parser:** keep divs with invalid names raw ([`9a05435`](https://github.com/jolars/panache/commit/9a054356d677d29687a6185bd2888ab08ed0f1ed))
- **formatter:** break sentences after footnotes ([`26fa0df`](https://github.com/jolars/panache/commit/26fa0dfd1fb4b9ef26acb97facd4a18eb4f2d569)), fixes [#536](https://github.com/jolars/panache/issues/536)

### Dependencies
- updated crates/panache-parser to v0.29.2

## [0.24.1](https://github.com/jolars/panache/compare/panache-formatter-v0.24.0...panache-formatter-v0.24.1) (2026-09-11)

### Bug Fixes
- **formatter:** avoid duplicate quote prefixes ([`59fe1ce`](https://github.com/jolars/panache/commit/59fe1ce681cf657493b670473d05ba1638603aac))
- **formatter:** stabilize semantic list wrapping ([`1346dfa`](https://github.com/jolars/panache/commit/1346dfaa31ca3915f61de2b3e7fa0e58d44a9953))
- **formatter:** wrap separate math expressions ([`d7685b7`](https://github.com/jolars/panache/commit/d7685b7ee0d18c554814c95462c689d7c793f53a))

### Performance Improvements
- **formatter:** cache document sentence profiles ([`c7df8a3`](https://github.com/jolars/panache/commit/c7df8a367d2e38185075e9b06023733c82ff9de4))

### Dependencies
- updated crates/panache-parser to v0.29.1

## [0.24.0](https://github.com/jolars/panache/compare/panache-formatter-v0.23.0...panache-formatter-v0.24.0) (2026-09-06)

### Features
- **parser:** add consumer document API ([`23904a5`](https://github.com/jolars/panache/commit/23904a5b46d11029a096b72396165197c483867f))

### Dependencies
- updated crates/panache-parser to v0.29.0

## [0.23.0](https://github.com/jolars/panache/compare/panache-formatter-v0.22.0...panache-formatter-v0.23.0) (2026-08-31)

### Features
- **math:** indent top-level environments ([`f222d44`](https://github.com/jolars/panache/commit/f222d448d74a53eb0d939108e244d560c9fc0e2e))

### Bug Fixes
- **formatter:** preserve math control spaces at line ends ([`b449e66`](https://github.com/jolars/panache/commit/b449e662644835ae8b62db99afa000e47be281ec))
- **formatter:** preserve math control spaces ([`85dd96f`](https://github.com/jolars/panache/commit/85dd96f72ae3d924b2efde5c46baa8c70f7a2f60)), fixes [#522](https://github.com/jolars/panache/issues/522)
- **formatter:** preserve control spaces in math rows ([`2c2e24f`](https://github.com/jolars/panache/commit/2c2e24fc087a6697f4f985d70c5e4478975cddb2)), fixes [#521](https://github.com/jolars/panache/issues/521)

### Dependencies
- updated crates/panache-parser to v0.28.1

## [0.22.0](https://github.com/jolars/panache/compare/panache-formatter-v0.21.3...panache-formatter-v0.22.0) (2026-08-28)

### Features
- put math formatting under `[format]\nmath = "reflow"` etc ([`308188f`](https://github.com/jolars/panache/commit/308188f6e49b6273afe3a82bc67b4f3fde7c6d41))
- **formatter:** stabilize math formatting ([`c7f7256`](https://github.com/jolars/panache/commit/c7f72568acafed3a46dca15a119708da2107b996))
- **formatter:** compose grouped environment prefixes ([`3704afd`](https://github.com/jolars/panache/commit/3704afd6e3daa36dbb0f7b8a8e20774d3fd7dd6c))
- **formatter:** compose delimited environment prefixes ([`2e82b4b`](https://github.com/jolars/panache/commit/2e82b4b5e3109bb2f2ac358eb6fe210fb6f1970c))
- **formatter:** compose operand environment prefixes ([`940b713`](https://github.com/jolars/panache/commit/940b713ab132a6b31d300b34b8cdc6eed70bc3c7))
- **formatter:** compose unary environment prefixes ([`37ce18c`](https://github.com/jolars/panache/commit/37ce18c58f9146f43bec07ed22b6297cd490f3d0))
- **formatter:** format scripted environments ([`8b0c333`](https://github.com/jolars/panache/commit/8b0c33389b0d4fec64c2603aa575d934b092a045))
- **formatter:** compose environment suffix operators ([`5376765`](https://github.com/jolars/panache/commit/5376765281c1bad674846fb4073793d19edcc8d2))
- **formatter:** format trailing environment content ([`8d754ef`](https://github.com/jolars/panache/commit/8d754ef74d737c4619ed5fe7441fd035da1f2ea9))
- **formatter:** format relation-led environments ([`7a1d44c`](https://github.com/jolars/panache/commit/7a1d44c9181789ee90dd68f0898f5280845f65e4))
- **formatter:** format commented display environments ([`bc26f1d`](https://github.com/jolars/panache/commit/bc26f1d99e8158087f94bdfa47e82a0563e56232))
- **formatter:** format commented inline environments ([`615bbe9`](https://github.com/jolars/panache/commit/615bbe92e95f21714f19e02acdab7d2d536bc52c))
- **math:** format punctuated environments ([`5e2adb7`](https://github.com/jolars/panache/commit/5e2adb77bcf288ce1375eb531b1bff11922599fd))
- **math:** format mixed delimited environments ([`d95a857`](https://github.com/jolars/panache/commit/d95a8579f71d4b0aec8f713c3d18fe9da36bfd08))
- **math:** lower display definition relations ([`03beb02`](https://github.com/jolars/panache/commit/03beb02ba31f2b7bc2ba326412b09cb01c976ab4))
- **math:** lower definition relations ([`0cbd359`](https://github.com/jolars/panache/commit/0cbd359d3bf219e63ff0262cb33c85201304804a))
- **math:** lower display wrapping ([`f7fdb7d`](https://github.com/jolars/panache/commit/f7fdb7db5c041dfae76f00853a3065c32efe7e1c))
- **msrv:** reduce MSRV to 1.89 ([`d285e6c`](https://github.com/jolars/panache/commit/d285e6c5117220eb16d6a33ed0f4ec058451b5ad))
- **math:** structure and format TeX math (#513) ([`02aff73`](https://github.com/jolars/panache/commit/02aff73166a9a2e33b0d6d2e71a8024d9cf9f747))

### Bug Fixes
- **formatter:** trim math line endings ([`42e1a2f`](https://github.com/jolars/panache/commit/42e1a2f5ab83a4fbd097727d4452e6828df6404c))
- **formatter:** improve math display breaks ([`f834dfe`](https://github.com/jolars/panache/commit/f834dfe7f52456ea92186c2229b6f9c9c5410a1a))
- **formatter:** preserve signed TeX dimensions ([`b576272`](https://github.com/jolars/panache/commit/b576272bd34ec99e63fa8a73e53ac7988d4eab75))
- **formatter:** keep array arguments attached ([`ebb9ad2`](https://github.com/jolars/panache/commit/ebb9ad241d554a50c21202d4f7879770d529b78e))
- **formatter:** preserve postfix limit signs ([`1d824c5`](https://github.com/jolars/panache/commit/1d824c535dae8b1cd7c11283dc453b54bd018a6f))
- stabilize smoke-test formatting ([`0621456`](https://github.com/jolars/panache/commit/06214564c854e6ae7f399ea4977f1d207e45cc05)), fixes [#520](https://github.com/jolars/panache/issues/520)
- **formatter:** normalize grid cell continuations ([`5ee03d5`](https://github.com/jolars/panache/commit/5ee03d524531f34b44b388d71869801ed48691fc)), fixes [#518](https://github.com/jolars/panache/issues/518)
- **math:** format raw TeX environments idempotently ([`e8ea2f7`](https://github.com/jolars/panache/commit/e8ea2f7fb09cd0eb2c5b85c773c348385b80b04e)), fixes [#517](https://github.com/jolars/panache/issues/517)
- **formatter:** preserve TeX control spaces ([`3f95fa9`](https://github.com/jolars/panache/commit/3f95fa9fe97476f84d7407c3dcb2c746f2d47935)), fixes [#516](https://github.com/jolars/panache/issues/516)
- **formatter:** format inline environment comments ([`afbe920`](https://github.com/jolars/panache/commit/afbe92021bfbd2a4d3c470b9547cfb28504e35ba))
- **math:** reset tight-grid cell indents ([`d278aff`](https://github.com/jolars/panache/commit/d278aff9b7722939519f64ec380a429357e2785f))
- **formatter:** stabilize mixed math fallback ([`dcd5fa0`](https://github.com/jolars/panache/commit/dcd5fa03e862e1e80bd2357c7fd45407d84b66ad)), fixes [#510](https://github.com/jolars/panache/issues/510)

### Dependencies
- updated crates/panache-parser to v0.28.0

## [0.21.3](https://github.com/jolars/panache/compare/panache-formatter-v0.21.2...panache-formatter-v0.21.3) (2026-08-20)

### Bug Fixes
- **formatter:** keep trailing citations with sentences ([`9accb4f`](https://github.com/jolars/panache/commit/9accb4f5e7a7db2960ab5787d4be536a5e4b54fc)), fixes [#505](https://github.com/jolars/panache/issues/505)
- **formatter:** compose embedded math environments ([`43a3b80`](https://github.com/jolars/panache/commit/43a3b801dd463d9f76f7bf759315d2f54f0b2061))
- **formatter:** preserve starred math commands ([`8e73a5c`](https://github.com/jolars/panache/commit/8e73a5c2ab642d5268825f1c456b3ddd3b491f9c))
- **formatter:** escape tildes contextually ([`74d82ad`](https://github.com/jolars/panache/commit/74d82ad309869a79d7b0ce96aed0ad0948ccac10)), fixes [#501](https://github.com/jolars/panache/issues/501)

### Dependencies
- updated crates/panache-parser to v0.27.2

## [0.21.2](https://github.com/jolars/panache/compare/panache-formatter-v0.21.1...panache-formatter-v0.21.2) (2026-08-20)

### Bug Fixes
- **formatter:** preserve R T and F aliases ([`153ea95`](https://github.com/jolars/panache/commit/153ea957138f7be00f3634ec13864da4217fb858))

### Dependencies
- updated crates/panache-parser to v0.27.1

## [0.21.1](https://github.com/jolars/panache/compare/panache-formatter-v0.21.0...panache-formatter-v0.21.1) (2026-08-17)

### Bug Fixes
- **parser:** anchor yaml metadata delimiters at column 0 ([`55e3999`](https://github.com/jolars/panache/commit/55e3999730d4987bc37f369733ed0f420d9e6c40))
- gate heading auto-ids on `auto_identifiers` ([`efd4ae0`](https://github.com/jolars/panache/commit/efd4ae053acdad06f0f559ffdff803fd77348bf8))
- **formatter:** stop trimming heading content hashes ([`cee2dbf`](https://github.com/jolars/panache/commit/cee2dbfe3efa3a240b838aa5dbd4e1f2dba3d1d6))
- **formatter:** keep a load-bearing heading `#` run ([`be48179`](https://github.com/jolars/panache/commit/be481798358fc2722da2a3dbb1241bdb4d27bb80))
- **parser:** fold whitespace into a backslash line break ([`eaf42a0`](https://github.com/jolars/panache/commit/eaf42a00e77fe3bfda14a01e1568605f5b9c2785))
- **formatter:** drop trailing whitespace under `wrap = preserve` ([`d3fdd9f`](https://github.com/jolars/panache/commit/d3fdd9fc1e259112462709cbad91e3135010eb63)), closes [#496](https://github.com/jolars/panache/issues/496)

### Dependencies
- updated crates/panache-parser to v0.27.0

## [0.21.0](https://github.com/jolars/panache/compare/panache-formatter-v0.20.5...panache-formatter-v0.21.0) (2026-08-14)

### Features
- **parser:** tag container prefix as `LINE_PREFIX` ([`1d4ac7c`](https://github.com/jolars/panache/commit/1d4ac7c1720dd51328917b6747f84628d8637bcd))

### Bug Fixes
- **formatter:** strip source container indent from code ([`b6304a5`](https://github.com/jolars/panache/commit/b6304a52959b12fa5bab958d626c66b14c395fc8)), closes [#498](https://github.com/jolars/panache/issues/498)
- **formatter:** collapse pipe-table cell whitespace ([`69c5282`](https://github.com/jolars/panache/commit/69c52825edeeb3a7fabfed0332d1ef53741b6d1b))
- **formatter:** collapse simple-table cell whitespace ([`840562c`](https://github.com/jolars/panache/commit/840562c6a3d9fe50bea4fb3cc52952b91da04d47))
- **parser:** split row bands at hybrid sep lines ([`712fee3`](https://github.com/jolars/panache/commit/712fee3fd3fc2fca3c3323fe66d10dd4e9ab1297))
- **formatter:** align simple tables like pandoc ([`488fa81`](https://github.com/jolars/panache/commit/488fa810f3dfa8c6bf751fe0f094c3b41f2b451c))
- **parser:** nest ordered marker at content column ([`0f50724`](https://github.com/jolars/panache/commit/0f507241a08fbb117d87e2014d4978a6c1cdcadc))
- **formatter:** keep literal `>` in quoted list items ([`d16000d`](https://github.com/jolars/panache/commit/d16000d4cdfc69f07668d7c58c81163e5ab562ee))
- **formatter:** stop quote depth at list item ([`54a6059`](https://github.com/jolars/panache/commit/54a6059cc58c9ed090c3603e9de74d0207bdaba8))
- **formatter:** keep nested list indent in quotes ([`d16845e`](https://github.com/jolars/panache/commit/d16845ef2d10d49b0627ca720ece4b2add1afc3b))
- **parser:** apply table footer rule at run ends ([`89bc3cd`](https://github.com/jolars/panache/commit/89bc3cdb7403fea2fcd53ae06a7abd8dfc1c0e9e))
- **parser:** keep rowspan grids whole in containers ([`2e5ac3b`](https://github.com/jolars/panache/commit/2e5ac3b1f5aec13e97b7a7d26358ee0f54a57124))
- **linter:** dedent code sent to external linters ([`9e374a6`](https://github.com/jolars/panache/commit/9e374a6811a89133c7cb8cb00c8b888e15169395))
- **formatter:** dedent table verbatim fallbacks ([`a5a026d`](https://github.com/jolars/panache/commit/a5a026da5b857e5c81f533e251f53d368374966c))
- **formatter:** lay out grid tables on dedented lines ([`ba20f86`](https://github.com/jolars/panache/commit/ba20f8605f6e942d3f5896cb2508646dd744a1bf))
- **parser:** take pipe table columns from the delimiter row ([`d194da2`](https://github.com/jolars/panache/commit/d194da21162ba97d4a98fec598e69a6d4f097849))
- **parser:** open a container body with a pipe table ([`0e11028`](https://github.com/jolars/panache/commit/0e11028bde7eb5ce82ca0c0fcfa3f32a56e079d7))
- **formatter:** measure table columns past quote prefix ([`2b9f223`](https://github.com/jolars/panache/commit/2b9f223f39b6e5c5e3049d4700165b21c923bef1))
- **formatter:** keep unhandled blocks inside the blockquote ([`82041d5`](https://github.com/jolars/panache/commit/82041d52ef586f45b45d5a8e4ba3e93093fda136))
- **formatter:** prefix `PLAIN` children in quotes ([`fb8b610`](https://github.com/jolars/panache/commit/fb8b61066aa42ccc36da5a5e9e4efa8b74ccaaeb))
- **formatter:** indent nested container tables ([`71d2df9`](https://github.com/jolars/panache/commit/71d2df955b18f5964d22a46b1e76b7d0034c10e2))
- **formatter:** guard definition markers in container bodies ([`8c1535d`](https://github.com/jolars/panache/commit/8c1535d2aa566ebda7d796a012d5fbd1adddd4df))
- **parser:** promote a one-line body to a term ([`952007e`](https://github.com/jolars/panache/commit/952007ecfff515f1ee111d68dc22900ca3c15f8e))
- **parser:** end a definition body block at a `:` marker ([`928af1a`](https://github.com/jolars/panache/commit/928af1a0c1f774995812c15069bcd09a166d0bc1))
- **parser:** end a list item block at a `:` marker ([`d2ed198`](https://github.com/jolars/panache/commit/d2ed1984203d5b8be1ba3fa033ef0b2607a3e4fb))
- **formatter:** drop over-broad citation reflow guard ([`531fb80`](https://github.com/jolars/panache/commit/531fb803841e8b9de334a0fe25e93814fc8b223e))
- **math:** keep `:=` glued as one relation ([`a65bb40`](https://github.com/jolars/panache/commit/a65bb4035a29a31d648f6d041763c60c53a5da47)), closes [#487](https://github.com/jolars/panache/issues/487)
- **formatter:** join a lazy fence run into its code span ([`7081c0c`](https://github.com/jolars/panache/commit/7081c0cd75904b390738be5f5b87a8ce1fa33ce9)), closes [#485](https://github.com/jolars/panache/issues/485)
- **parser:** support `-` as `.unnumbered` shorthand ([`f8f6e67`](https://github.com/jolars/panache/commit/f8f6e67515c4b10a3a4de16c8a8d54d7b8325a47)), closes [#467](https://github.com/jolars/panache/issues/467)
- **parser:** nest a definition list inside its list item ([`c143a96`](https://github.com/jolars/panache/commit/c143a96c9d2fd20292a6c663deca9c061e6aad14))
- **parser:** require a definition term to be a one-line block ([`9ff8596`](https://github.com/jolars/panache/commit/9ff85960fbdd8919e5c8f60acb4b76272ec88c91))
- **formatter:** keep blank after leading list-item block ([`3226741`](https://github.com/jolars/panache/commit/322674199284c19f3a7108b8afc9e2908a1baeab))
- **formatter:** expand code-span tabs from source column ([`ff7dafa`](https://github.com/jolars/panache/commit/ff7dafa924e80cc04e8b2c271151c0bbb7173e7d))

### Dependencies
- updated crates/panache-parser to v0.26.0

## [0.20.5](https://github.com/jolars/panache/compare/panache-formatter-v0.20.4...panache-formatter-v0.20.5) (2026-08-07)

### Bug Fixes
- strip a fenced block's own indent from its payload ([`290e3ab`](https://github.com/jolars/panache/commit/290e3abb1f04dbad29451c3abe70aa6a6f8738e0))
- **formatter:** drop a quoted fence's container indent ([`a7d4d4c`](https://github.com/jolars/panache/commit/a7d4d4c490d1d79a7772134a0ea3273855daaef6))
- **parser:** open a line block on a list-marker line ([`5f55d89`](https://github.com/jolars/panache/commit/5f55d89ab91d29ebfa41a9facf6fb469ed05e1ed))
- **parser:** fold a lazy line into its line block ([`7d732b9`](https://github.com/jolars/panache/commit/7d732b91ab4cecb48d6868edb73d78c0b7b6bf5c))
- **formatter:** keep a line block inside its blockquote ([`8bdf53c`](https://github.com/jolars/panache/commit/8bdf53cbed1f296c3e978cbfeb87903facb5b560))
- **formatter:** indent a line block inside a list item ([`35db18a`](https://github.com/jolars/panache/commit/35db18a5e8e2d135355355524057b2cd0e2ed1cc))

### Dependencies
- updated crates/panache-parser to v0.25.0

## [0.20.4](https://github.com/jolars/panache/compare/panache-formatter-v0.20.3...panache-formatter-v0.20.4) (2026-08-05)

### Bug Fixes
- **parser:** promote figures in list items and definitions ([`05a6358`](https://github.com/jolars/panache/commit/05a63584682ae6dee6319610b589ffb2e5780b33))

### Dependencies
- updated crates/panache-parser to v0.24.0

## [0.20.3](https://github.com/jolars/panache/compare/panache-formatter-v0.20.2...panache-formatter-v0.20.3) (2026-08-03)

### Bug Fixes
- **formatter:** preserve inline code-span whitespace ([`eea7b2e`](https://github.com/jolars/panache/commit/eea7b2ecfdff0fe0c178a757ff0cf0dab2819495))
- **formatter:** keep blockquote definitions prefixed ([`1110029`](https://github.com/jolars/panache/commit/1110029153ecb21f90bc14a51350e9b9809948cf))
- **formatter:** tidy bare-marker definition body ([`0ca8a0c`](https://github.com/jolars/panache/commit/0ca8a0ca12c0b17a38a05704a64e6e85eb5dcf9f))
- **formatter:** keep display math inline in table cells ([`32f45b3`](https://github.com/jolars/panache/commit/32f45b34e4c9ff28d313a8b359b8805e65559713)), closes [#449](https://github.com/jolars/panache/issues/449)

### Dependencies
- updated crates/panache-parser to v0.23.0

## [0.20.2](https://github.com/jolars/panache/compare/panache-formatter-v0.20.1...panache-formatter-v0.20.2) (2026-07-28)

### Bug Fixes
- stabilize divs and code blocks in list items ([`3c47658`](https://github.com/jolars/panache/commit/3c476588af1cbdcf1e9f002a5dc904373fbc800e)), closes [#439](https://github.com/jolars/panache/issues/439)

### Dependencies
- updated crates/panache-parser to v0.22.2

## [0.20.1](https://github.com/jolars/panache/compare/panache-formatter-v0.20.0...panache-formatter-v0.20.1) (2026-07-25)

### Bug Fixes
- **parser:** emit simple table closer as separator ([`0db2620`](https://github.com/jolars/panache/commit/0db2620eb1e34ac86c7e2c0eae070f4d9f39be30))
- **formatter:** guard heading markers in reflow wrap ([`ad8b1a0`](https://github.com/jolars/panache/commit/ad8b1a01278510188faeff0e14e9d8b77b030a91))
- **parser:** track display math inside list items ([`6708303`](https://github.com/jolars/panache/commit/67083031fa8f89429510ae5164b22c9ffc769152))
- **parser:** track bracket display math across lines ([`cb6b70b`](https://github.com/jolars/panache/commit/cb6b70b55c25036415e29dfc4ab27c8e8c2c3f98)), closes [#437](https://github.com/jolars/panache/issues/437)

### Dependencies
- updated crates/panache-parser to v0.22.1

## [0.20.0](https://github.com/jolars/panache/compare/panache-formatter-v0.19.0...panache-formatter-v0.20.0) (2026-07-20)

### Breaking changes
- remove long-deprecated config, CLI, and API surface ([`6af736d`](https://github.com/jolars/panache/commit/6af736d8ab38ecebfaa62d40fbfbe83a2a300adf))

### Features
- **formatter:** add `horizontal-rule-style` format option ([`e2b0abe`](https://github.com/jolars/panache/commit/e2b0abe51cfe62514defa4c476ca4be175ba216b)), closes [#417](https://github.com/jolars/panache/issues/417)
- remove long-deprecated config, CLI, and API surface ([`6af736d`](https://github.com/jolars/panache/commit/6af736d8ab38ecebfaa62d40fbfbe83a2a300adf))
- **parser:** lift HTML block on footnote marker line ([`cab5f61`](https://github.com/jolars/panache/commit/cab5f6125e51c22a07d7cfe3768885f3d4299b45))

### Bug Fixes
- **formatter:** keep space after crossref in footnote ([`bfa9da0`](https://github.com/jolars/panache/commit/bfa9da007ac7c43ac8480abeee0ed28af6fffed7)), closes [#430](https://github.com/jolars/panache/issues/430)
- **parser:** preserve order for interrupting ATX headings ([`6620829`](https://github.com/jolars/panache/commit/662082943cd049aba7427d20975a383abe929839))
- **formatter:** blank line between trailing rule and div fence ([`1abf3f8`](https://github.com/jolars/panache/commit/1abf3f8f35d58e5ccfafe66e0b88b7ca003f6e71))
- **formatter:** indent headings in list items ([`7690f1d`](https://github.com/jolars/panache/commit/7690f1ddf36be642eeeffe04952379e597524504))
- **formatter:** indent horizontal rules in list items ([`2033e2b`](https://github.com/jolars/panache/commit/2033e2b98256e5d8892fa8ff4b218f069570b65b))
- **formatter:** collapse newline inside inline math ([`28266ed`](https://github.com/jolars/panache/commit/28266ed461bc4e551224aa985f40f47cbf3ebd36))
- **formatter:** anchor LHS binary math breaks flush ([`a4a86ec`](https://github.com/jolars/panache/commit/a4a86ec454a7bb564ab6bbfec9c182778b5a433e))

### Dependencies
- updated crates/panache-parser to v0.22.0

## [0.19.0](https://github.com/jolars/panache/compare/panache-formatter-v0.18.0...panache-formatter-v0.19.0) (2026-07-04)

### Features
- **parser:** flag unbalanced `\left`/`\right` in math ([`73750c9`](https://github.com/jolars/panache/commit/73750c9b854e8899fcd2b7180c21f9b2eb7af892))

### Bug Fixes
- **formatter:** route non-reflowable math verbatim ([`bd577dc`](https://github.com/jolars/panache/commit/bd577dcd7884428b83ea9034a048863c97368c28))

### Dependencies
- updated crates/panache-parser to v0.21.0

## [0.18.0](https://github.com/jolars/panache/compare/panache-formatter-v0.17.0...panache-formatter-v0.18.0) (2026-07-01)

### Features
- **parser:** treat standalone Svelte spans as opaque blocks ([`414d441`](https://github.com/jolars/panache/commit/414d441f8990f8874a604b63fd13b50fa5ce0564))
- **parser:** align myst defaults with myst-parser ([`4232185`](https://github.com/jolars/panache/commit/4232185235ffb74b898c0332e9e8400bd98f88a9))
- **formatter:** route myst directive bodies to external tools ([`81c19f6`](https://github.com/jolars/panache/commit/81c19f659b95fdaaa335dec14e11a1c978f24f48))
- **parser:** parse myst verbatim-bodies ([`2d8a516`](https://github.com/jolars/panache/commit/2d8a51622766163b5963626ea4fe38d299179d47))
- **parser:** parse MyST directive option blocks ([`17990eb`](https://github.com/jolars/panache/commit/17990eb07e397762f28e2365c95c064dc590cba1))
- **parser:** add MyST flavor scaffolding ([`b4bdd84`](https://github.com/jolars/panache/commit/b4bdd84f56d8957583b1eb2ca4527d0d4952c1a5))
- add python-markdown admonitions and pymdownx details ([`b37a5cc`](https://github.com/jolars/panache/commit/b37a5cc2887029953eeb44b673a2fed39f3550be)), fixes [#396](https://github.com/jolars/panache/issues/396)

### Bug Fixes
- **formatter:** keep block markers inline in sentence wrap ([`3d8717d`](https://github.com/jolars/panache/commit/3d8717d2d3bbfb69dac24fef7715329d54588df0))
- **formatter:** hoist folded `>-` onto key line ([`0744175`](https://github.com/jolars/panache/commit/07441752bd5ea74e4d2325001112d3f4db4217e1)), fixes [#400](https://github.com/jolars/panache/issues/400)
- **parser:** parse headerless multiline tables with a dash-run closer ([`ab7e7d3`](https://github.com/jolars/panache/commit/ab7e7d315433e6e11d220c2735d2e7d4d884c10a)), fixes [#398](https://github.com/jolars/panache/issues/398)

### Dependencies
- updated crates/panache-parser to v0.20.0

## [0.17.0](https://github.com/jolars/panache/compare/panache-formatter-v0.16.0...panache-formatter-v0.17.0) (2026-06-24)

### Features
- **formatter:** normalize simple table column spacing ([`ff3be98`](https://github.com/jolars/panache/commit/ff3be98f74687f37b80d91a3eb372dbd4d24301a))
- **formatter:** normalize multiline table column spacing ([`bb255a9`](https://github.com/jolars/panache/commit/bb255a9e2f0c85cc07f6d28539771561d74f7b28)), closes [#389](https://github.com/jolars/panache/issues/389)
- **formatter:** fold long double-quoted YAML scalars ([`ad68db1`](https://github.com/jolars/panache/commit/ad68db1d263705c24b344231c2eb68343c9e51cc)), closes [#388](https://github.com/jolars/panache/issues/388)

### Bug Fixes
- **parser:** emit bare URIs as lossless `AUTO_LINK` ([`52226d5`](https://github.com/jolars/panache/commit/52226d59067843251c71620dec29f25ffc9bcb07))
- **formatter:** align headerless simple tables from first row ([`ecdd482`](https://github.com/jolars/panache/commit/ecdd482201cefa800a0553b11ae30b056c4f2765))
- **parser:** stop truncating wide simple-table cells ([`f97694a`](https://github.com/jolars/panache/commit/f97694aeedeaf9913d31853c51025a27565ae68a))
- **parser:** consume top border of single-row multiline tables ([`0872624`](https://github.com/jolars/panache/commit/0872624d745fa56e11aa493ba41dc452b72818da))

### Dependencies
- updated crates/panache-parser to v0.19.1

## [0.16.0](https://github.com/jolars/panache/compare/panache-formatter-v0.15.0...panache-formatter-v0.16.0) (2026-06-23)

### Features
- add `crossref-prefixes` for extension crossrefs ([`0b190cc`](https://github.com/jolars/panache/commit/0b190cc1ad00e1ca146c758226a325b0c7a16017))
- **formatter:** tighten spacing around scripts and groups ([`d0075c3`](https://github.com/jolars/panache/commit/d0075c39ebaa794c0b60e409e78277361b884773))

### Bug Fixes
- **formatter:** drop leading blank line in display math ([`6700a54`](https://github.com/jolars/panache/commit/6700a54b489619040c4cea78e79e917105c9a403)), closes [#381](https://github.com/jolars/panache/issues/381), [#382](https://github.com/jolars/panache/issues/382), and [#383](https://github.com/jolars/panache/issues/383)

### Dependencies
- updated crates/panache-parser to v0.19.0

## [0.15.0](https://github.com/jolars/panache/compare/panache-formatter-v0.14.0...panache-formatter-v0.15.0) (2026-06-21)

### Features
- **lsp:** on-type continuation indent for lists ([`3c9bc3a`](https://github.com/jolars/panache/commit/3c9bc3a827ee9dd0aad8b3dc63fc3f3e0263d41b))
- **parser:** retag comment/PI/verbatim as `HTML_BLOCK_RAW` ([`447d537`](https://github.com/jolars/panache/commit/447d537dcbd6bdff6f55d95cb04b17cd9fd17574))
- **parser:** tokenize table separator rows in the CST ([`3de91a6`](https://github.com/jolars/panache/commit/3de91a623762282b07ede9d249cf3872a5634a5f))

### Bug Fixes
- **formatter:** keep indent on YAML value below its key ([`52d578a`](https://github.com/jolars/panache/commit/52d578a34e5b53b37e94e34a5effd979e2424c03))

### Dependencies
- updated crates/panache-parser to v0.18.0

## [0.14.0](https://github.com/jolars/panache/compare/panache-formatter-v0.13.0...panache-formatter-v0.14.0) (2026-06-17)

### Features
- **formatter:** expose config-enum JsonSchema behind schema feature ([`5062bb5`](https://github.com/jolars/panache/commit/5062bb52db346572748752210e2c6ec22b97e37d))
- **formatter:** add `table-indent` config option ([`1365b80`](https://github.com/jolars/panache/commit/1365b801c48fbb8670ff8343884b20e5b427f1c7)), resolves [#344](https://github.com/jolars/panache/issues/344) and [#352](https://github.com/jolars/panache/issues/352)
- **formatter:** hang math binary continuations flush under the RHS ([`0fae430`](https://github.com/jolars/panache/commit/0fae4303b8a758a7ac3a218170dfc9fb7a0c4409))
- **formatter:** align assignment-led math chains under the RHS ([`e20d0d6`](https://github.com/jolars/panache/commit/e20d0d6c36b4fa7bae295ea41ddc27d770fa4755))

### Bug Fixes
- **formatter:** collapse line breaks inside split citations ([`148f69f`](https://github.com/jolars/panache/commit/148f69fb2d97ba5c42eb0b92645163cdc7ee4602))

### Dependencies
- updated crates/panache-parser to v0.17.2

## [0.13.0](https://github.com/jolars/panache/compare/panache-formatter-v0.12.0...panache-formatter-v0.13.0) (2026-06-15)

### Features
- **formatter:** nest broken binary math continuations by `math-indent` ([`5948ca1`](https://github.com/jolars/panache/commit/5948ca15bb1fa1350e91dbf8fdfc5e11f0e40c32))
- **formatter:** default `math-indent` to 2 ([`3d0422b`](https://github.com/jolars/panache/commit/3d0422b8355e57b2d9e04b0ac86128da414b75b2))

### Bug Fixes
- **formatter:** fix(formatter): charge math-indent against display line-break budget ([`754faaa`](https://github.com/jolars/panache/commit/754faaa451ae418a681237f86bc5ad3d6096c92f))
- **parser:** claim trailing caption for table-first list item ([`a09f066`](https://github.com/jolars/panache/commit/a09f066a9493f3f626b44691023c59c151caafb8))
- **formatter:** re-emit list marker for table-first item ([`9633b86`](https://github.com/jolars/panache/commit/9633b8632a2f075df3d59852cf414933c9aaba44))

### Dependencies
- updated crates/panache-parser to v0.17.1

## [0.12.0](https://github.com/jolars/panache/compare/panache-formatter-v0.11.0...panache-formatter-v0.12.0) (2026-06-13)

### Features
- **formatter:** don't escape `|` in commonmark ([`0092e6c`](https://github.com/jolars/panache/commit/0092e6c342c4900dda952fdce8f31b37d2de5d60)), ref [#367](https://github.com/jolars/panache/issues/367)
- **formatter:** treat `vignette` yaml field as verbatim ([`f9d7c5a`](https://github.com/jolars/panache/commit/f9d7c5adb92df1cc8d364aba14e7a24f2651237a)), closes [#366](https://github.com/jolars/panache/issues/366)
- **formatter:** break math binary chains outside relations ([`dde4511`](https://github.com/jolars/panache/commit/dde4511dc9c58df82fd9fdf762c2e7b2fc35f8d4))
- **formatter:** nest binary breaks under math relation chains ([`0128da4`](https://github.com/jolars/panache/commit/0128da426a5878518efe60533916d669272e34ef))
- **formatter:** break over-width display math at relations ([`9d7c2e5`](https://github.com/jolars/panache/commit/9d7c2e5ba9f0c41ffc50add0c72ed47159e37138))
- **parser:** tokenize math delimiters and punctuation ([`7249710`](https://github.com/jolars/panache/commit/7249710c2c983f651358488b991c15d095b256ba))
- **formatter:** space math command operators ([`1e43f25`](https://github.com/jolars/panache/commit/1e43f251b3f691d1e38bb29f2a2aaa261fac07e9))
- **formatter:** precedence-aware math operator spacing ([`adbebe0`](https://github.com/jolars/panache/commit/adbebe06f1f82fa89b9275dc9a13ff45e0eb8f0b))

### Bug Fixes
- **formatter:** keep blockquote prefix on quoted tables ([`b9f7d2a`](https://github.com/jolars/panache/commit/b9f7d2affe4d8a5bb453144d248163e2c7a0d8f3))
- **formatter:** dedent indented code in list items ([`bf14ecc`](https://github.com/jolars/panache/commit/bf14eccf416453ace37947fefec2716791ad45b7))
- **formatter:** wrap task-item text at content column ([`42ecf70`](https://github.com/jolars/panache/commit/42ecf705b185cbcdb1c02d191c08246f70c3740a))
- **formatter:** nest task-list children at content column ([`d6fb32b`](https://github.com/jolars/panache/commit/d6fb32bd58f87b4bd5de5e5657776f20796cdece))
- **formatter:** drop stray blank line after hashpipe block scalar ([`c56f60f`](https://github.com/jolars/panache/commit/c56f60f17821fa8db24045d33e06b98ed76d1ed5))

### Dependencies
- updated crates/panache-parser to v0.17.0

## [0.11.0](https://github.com/jolars/panache/compare/panache-formatter-v0.10.0...panache-formatter-v0.11.0) (2026-06-10)

### Features
- **formatter:** enable wrap modes for folded yaml scalars ([`327f12c`](https://github.com/jolars/panache/commit/327f12cc8cc8f3d9ce8c48a8237c035811eda8a6))
- **formatter:** wrap folded YAML scalars ([`b8dc1c0`](https://github.com/jolars/panache/commit/b8dc1c07497c0b6f010df58d1a302b775d7171c9))

### Bug Fixes
- **formatter:** don't indent multi-line YAML scalar ([`b9927fa`](https://github.com/jolars/panache/commit/b9927fa1c73e8e3696dcc7bc6e5d0d73f88afb31))
- **formatter:** add span-aware grid table formatting ([`75e5b2e`](https://github.com/jolars/panache/commit/75e5b2e0a49f93e617f5bbf8474de6ce22cca014)), closes [#359](https://github.com/jolars/panache/issues/359)

### Dependencies
- updated crates/panache-parser to v0.16.0

## [0.10.0](https://github.com/jolars/panache/compare/panache-formatter-v0.9.0...panache-formatter-v0.10.0) (2026-06-07)

### Features
- **formatter:** add experimental math content formatter ([`a0e5f51`](https://github.com/jolars/panache/commit/a0e5f51c4ca7cde204eb3fe1f277f74775272571))
- **parser:** parse math content into a structural CST ([`cfb0c45`](https://github.com/jolars/panache/commit/cfb0c45f5173b49a49853660d1f4030debedd26c))
- **parser:** swap YAML parser to our built-in parser ([`4ed243a`](https://github.com/jolars/panache/commit/4ed243ab2c8d9d9d5a0bc404ffaccf44c9b28ea7))
- **formatter:** swap YAML formatting over to our own formatter ([`9e722e5`](https://github.com/jolars/panache/commit/9e722e5b9a9a412bb20d523ab354cee520326a96))
- **extensions:** add `wikilinks_title_after/before_pipe` ([`49500f1`](https://github.com/jolars/panache/commit/49500f12b27851789942b18b13db68d4fd691726))

### Bug Fixes
- **formatter:** preserve full code fence info string ([`e9638be`](https://github.com/jolars/panache/commit/e9638bef4529d43349a51d92293f4d4182a9181b)), closes [#356](https://github.com/jolars/panache/issues/356)
- **parser:** don't strip blockquote markers in `<details>` ([`4579dd8`](https://github.com/jolars/panache/commit/4579dd8204db754ca44451d3accd361b702f1675)), closes [#350](https://github.com/jolars/panache/issues/350)
- **formatter:** align nested pipe tables to container indent (#346) ([`1095aee`](https://github.com/jolars/panache/commit/1095aee302e3b97c9c19958bfc777abb2deb0c96))

### Dependencies
- updated crates/panache-parser to v0.15.0

## [0.9.0](https://github.com/jolars/panache/compare/panache-formatter-v0.8.0...panache-formatter-v0.9.0) (2026-06-02)

### Features
- **config:** abort on unknown extensions, add exts to schema ([`397e1e5`](https://github.com/jolars/panache/commit/397e1e58a83e42a1decfb7692114099702fe681d))
- **cli:** allow `-o extensions.<name>=<bool>` overrides ([`2df73ab`](https://github.com/jolars/panache/commit/2df73ab3153b1f4e009a930536f3f590d1a0ef37))
- **formatter:** add `east_asian_line_breaks` extension ([`4f28716`](https://github.com/jolars/panache/commit/4f2871673d2ba4d00142032d066386db151179e9)), in [#339](https://github.com/jolars/panache/issues/339), closes [#339](https://github.com/jolars/panache/issues/339)

### Bug Fixes
- **formatter:** preserve layout when paragraph swallows a fence shape ([`6458e96`](https://github.com/jolars/panache/commit/6458e96a5e276232866d12225300a61e6e46a8af)), closes [#340](https://github.com/jolars/panache/issues/340)
- **formatter:** keep list marker off reflowed line start ([`68bc1fc`](https://github.com/jolars/panache/commit/68bc1fc8cb43e2e3eea72d7363d8b35c5dad055d))
- **formatter:** keep escaped pipe in table-cell code span ([`0b94ca2`](https://github.com/jolars/panache/commit/0b94ca2537f8b51ddd285468c144c09620b0ecfd))
- **parser:** restrict bare-URI autolinks to known schemes (#337) ([`930db45`](https://github.com/jolars/panache/commit/930db45b8f7bf71f08e3bdb4f036e5a6928936d9)), closes [#336](https://github.com/jolars/panache/issues/336)
- **formatter:** fix panic when formatting `<!--->` ([`b580bb9`](https://github.com/jolars/panache/commit/b580bb9cfa9345787c106a6d3522be2a515fb451))
- **parser:** keep `.class`/`#id` on executable fence info ([`4c8f396`](https://github.com/jolars/panache/commit/4c8f39682b6de5c887f0727a39b0f18b264ec762)), fixes [#334](https://github.com/jolars/panache/issues/334)

### Dependencies
- updated crates/panache-parser to v0.14.0
## [0.8.0](https://github.com/jolars/panache/compare/panache-formatter-v0.7.0...panache-formatter-v0.8.0) (2026-05-29)

### Features
- **formatter:** reflow grid table cells ([`721b110`](https://github.com/jolars/panache/commit/721b1104b609ac9401e0bc8c9faa6dbfb925eaf7)), closes [#323](https://github.com/jolars/panache/issues/323)
- **formatter:** reflow multiline table cells ([`5682db7`](https://github.com/jolars/panache/commit/5682db7e2389f862c90655c55bd2ab1c0cc08248)), ref [#323](https://github.com/jolars/panache/issues/323)

### Bug Fixes
- **parser:** don't swallow space after inline code in emph ([`adf92fa`](https://github.com/jolars/panache/commit/adf92fae91d50c4a9cc82cc10128c8f1232e858b)), closes [#332](https://github.com/jolars/panache/issues/332)
- **formatter:** preserve grid table column widths ([`c4d011b`](https://github.com/jolars/panache/commit/c4d011b4a2b1ca1ab7c2ddc9728f8d3f04724f77))
- keep grid tables at column 0 to match pandoc ([`73016e3`](https://github.com/jolars/panache/commit/73016e3acabdfff0b0c800e8c557ea51a63456b4))

### Dependencies
- updated crates/panache-parser to v0.13.0
## [0.7.0](https://github.com/jolars/panache/compare/panache-formatter-v0.6.1...panache-formatter-v0.7.0) (2026-05-26)

### Features
- **formatter:** add `semantic` wrap mode ([`41f7025`](https://github.com/jolars/panache/commit/41f70254abd7ccbbcfb36cff833c14ed7b81e6f8)), closes [#313](https://github.com/jolars/panache/issues/313)
- **extensions:** support `four-space-rule` extension ([`77768ba`](https://github.com/jolars/panache/commit/77768bab3daec6dbae3a8d1d629add0d4b0700c8)), closes [#308](https://github.com/jolars/panache/issues/308)
- **formatter:** add language-aware and configurable abbrevations ([`ca9b514`](https://github.com/jolars/panache/commit/ca9b5146914cd21141bc6036d48f3e1732085154)), closes [#307](https://github.com/jolars/panache/issues/307)

### Bug Fixes
- **formatter:** keep code spans and autolinks literal under smart ([`7114c5d`](https://github.com/jolars/panache/commit/7114c5d69b600fc39b746b27b606ed838f5110dd))
- **formatter:** normalize smart dashes in headings, guard rule ([`82c9a31`](https://github.com/jolars/panache/commit/82c9a310fc3f88be88b68101e45bcbaa2f7b425c))

### Dependencies
- updated crates/panache-parser to v0.12.0
## [0.6.1](https://github.com/jolars/panache/compare/panache-formatter-v0.6.0...panache-formatter-v0.6.1) (2026-05-20)

### Bug Fixes
- **parser:** strip list+bq prefix on line-block lookahead ([`280c6c1`](https://github.com/jolars/panache/commit/280c6c1774ab2b226c0018fcdc96bb03b4449643))

### Dependencies
- updated crates/panache-parser to v0.11.0
## [0.6.0](https://github.com/jolars/panache/compare/panache-formatter-v0.5.1...panache-formatter-v0.6.0) (2026-05-17)

### Features
- **formatter:** trim trailing blanklines in fenced divs ([`6d2fe6c`](https://github.com/jolars/panache/commit/6d2fe6c55643fcffac29cfa3cda7b96198b71a7b))
- **formatter:** add `""` as configurable external formatter ([`31c0bcb`](https://github.com/jolars/panache/commit/31c0bcb7c1b8d3434bcef78444a6a6ec356c79ad)), closes [#287](https://github.com/jolars/panache/issues/287)

### Bug Fixes
- **formatter:** reflow `BRACKETED_SPAN` content ([`0aac341`](https://github.com/jolars/panache/commit/0aac3414f34136b92b834c55a01effca9a0f0784)), closes [#291](https://github.com/jolars/panache/issues/291)
- **formatter:** collapse blank lines inside fenced divs ([`eb52b1e`](https://github.com/jolars/panache/commit/eb52b1ead93b6bf24a4b44f12a055f09a4d0ba56)), fixes [#286](https://github.com/jolars/panache/issues/286)
- **parser:** lift list-item Comment/PI trailing-text split ([`50b4b45`](https://github.com/jolars/panache/commit/50b4b45db76bbab613322fb8fb71e8ae3ceefa66))
- **parser:** lift same-line HTML block as sole list-item content ([`cb0a2c1`](https://github.com/jolars/panache/commit/cb0a2c1bc707b49a837ce20202eb6b4b59b6b76f))

### Dependencies
- updated crates/panache-parser to v0.10.0
## [0.5.1](https://github.com/jolars/panache/compare/panache-formatter-v0.5.0...panache-formatter-v0.5.1) (2026-05-12)

### Bug Fixes
- **formatter:** don't strip `!expr` in hashpipe yaml ([`f03ca70`](https://github.com/jolars/panache/commit/f03ca702815cbafb54c0066b685ec6497ca968e4)), closes [#280](https://github.com/jolars/panache/issues/280)
- **formatter:** don't skip `PLAIN` in second pass ([`a693f40`](https://github.com/jolars/panache/commit/a693f40488b6fa53726e70260cb66dce2853b5f9)), closes [#279](https://github.com/jolars/panache/issues/279)
- **parser,formatter:** don't escape `[`, `]` ([`26bbb1c`](https://github.com/jolars/panache/commit/26bbb1c5bd539c85108f63e79dbe7c29d24b5222))

### Dependencies
- updated crates/panache-parser to v0.9.0
## [0.5.0](https://github.com/jolars/panache/compare/panache-formatter-v0.4.3...panache-formatter-v0.5.0) (2026-05-09)

### Features
- **parser:** parser inline spans granularly ([`03333d2`](https://github.com/jolars/panache/commit/03333d241000a0cbea6648967bf08fd940b4e0ab))

### Bug Fixes
- **parser,linter:** introduce `HTML_DIV_BLOCK` parsing ([`3962e03`](https://github.com/jolars/panache/commit/3962e0329a83feb5bfbdef84fd3bf52527e7af58)), closes [#263](https://github.com/jolars/panache/issues/263)

### Dependencies
- updated crates/panache-parser to v0.8.0
## [0.4.3](https://github.com/jolars/panache/compare/panache-formatter-v0.4.2...panache-formatter-v0.4.3) (2026-05-06)

### Dependencies
- updated crates/panache-parser to v0.7.1

## [0.4.2](https://github.com/jolars/panache/compare/panache-formatter-v0.4.1...panache-formatter-v0.4.2) (2026-05-05)

### Bug Fixes
- **formatter:** handle nexted list with same line marker ([`8d0653a`](https://github.com/jolars/panache/commit/8d0653a69c1dda3b3a0f07a813c7a44e4efe3766)), closes [#247](https://github.com/jolars/panache/issues/247)
- recursive into linst/blockquote/list ([`175d78e`](https://github.com/jolars/panache/commit/175d78e6ce5287578fe7c7ee5c3c079e674f2663))
- handle pandoc-commonmark divergence on html comments ([`ca301f9`](https://github.com/jolars/panache/commit/ca301f99a4dc74d7d40ad087d59f97928cff5fc4))
- handle same-line block quote marker ([`3c6c3dd`](https://github.com/jolars/panache/commit/3c6c3dd7739ed592d3f6e6c7305a9d616a953fb2))
- **parser:** handle direct list-in-lis correctly ([`5c6a4ae`](https://github.com/jolars/panache/commit/5c6a4ae6ac476232ef6040df586610cfc13f44ef))
- correctly handle definition inside footnote ([`3a30b05`](https://github.com/jolars/panache/commit/3a30b0588acb6a023389fc04604b0ff01d3d6ce4))
- parse and format headings inside lists ([`d7e714e`](https://github.com/jolars/panache/commit/d7e714ebab500156d6e5a3b5887173f9ea1e6402))

## [0.4.1](https://github.com/jolars/panache/compare/panache-formatter-v0.4.0...panache-formatter-v0.4.1) (2026-05-01)

### Bug Fixes
- **formatter:** extend block-token list ([`d087729`](https://github.com/jolars/panache/commit/d08772922a3b983612fb29e3f0a1ed90510a66ff)), closes [#238](https://github.com/jolars/panache/issues/238)
- **parser:** handle Pandoc emphasis on the IR path ([`afa0ef5`](https://github.com/jolars/panache/commit/afa0ef5e3a202dae86ff1b4a282618b35a34f413))
- **parser:** implement IR algorithm ([`bb91c85`](https://github.com/jolars/panache/commit/bb91c850dbf790895ab01e233aacde1debd544a5))
- **formatter,parser:** handle setext in list ([`86494b5`](https://github.com/jolars/panache/commit/86494b57765e2c2a8eae7b1183018774bd99fecc))
- maintain list markers for commonmark ([`084fc87`](https://github.com/jolars/panache/commit/084fc870805fa1fe8b4b36fcfe0c4b06f2a23a43))
- **parser:** support multiline setext headings ([`4b4e1a3`](https://github.com/jolars/panache/commit/4b4e1a3b90e78c8ca0b981051d68dbf33805faad))

## [0.4.0](https://github.com/jolars/panache/compare/panache-formatter-v0.3.1...panache-formatter-v0.4.0) (2026-04-29)

### Features
- add `Dialect` to untangle CommonMark from Pandoc ([`a1cb7df`](https://github.com/jolars/panache/commit/a1cb7df9ca8461f45db2b7f4efb50e57e8febce3))

### Bug Fixes
- **parser:** handle ruler as only list item ([`a1004e6`](https://github.com/jolars/panache/commit/a1004e66c6a4e6404ded859a997405e24d85eb3e))
- **parser:** handle autolinks and blockquotes for cmark ([`b1cedd4`](https://github.com/jolars/panache/commit/b1cedd4f586ea53b7174a039d37f2160c1dcdfab))
- **formatter:** ensure blankline before header in commonmark ([`fd96f2a`](https://github.com/jolars/panache/commit/fd96f2a016d8b3177122d8734bdb96b3db9188dd))
- handle thematic breaks in commonmark correctly ([`f98fca0`](https://github.com/jolars/panache/commit/f98fca002c517d06a67c443d4c1e841ebe087842))

## [0.3.1](https://github.com/jolars/panache/compare/panache-formatter-v0.3.0...panache-formatter-v0.3.1) (2026-04-27)

## [0.3.0](https://github.com/jolars/panache/compare/panache-formatter-v0.2.1...panache-formatter-v0.3.0) (2026-04-27)

### Features
- **cli:** make `--debug` actually useful in release builds ([`92a54ec`](https://github.com/jolars/panache/commit/92a54ecc087a10347a94fccfb7210dfdc345220f))

### Bug Fixes
- **formatter:** avoid quote character collisions ([`3c04c34`](https://github.com/jolars/panache/commit/3c04c3406eb4c84d1e1ef9a4dfe4051b33a6d111)), closes [#225](https://github.com/jolars/panache/issues/225)

## [0.2.1](https://github.com/jolars/panache/compare/panache-formatter-v0.2.0...panache-formatter-v0.2.1) (2026-04-24)

### Bug Fixes
- **formatter:** don't break display math inside emphasis ([`d2eee34`](https://github.com/jolars/panache/commit/d2eee343d1e5099ca28a7a7dec50fb4aa9ca5f0b)), closes [#214](https://github.com/jolars/panache/issues/214)
- **formatter:** handle nested lists with continuation ([`185fa02`](https://github.com/jolars/panache/commit/185fa022db7e4c231bfddbe6efd01062033e948a)), closes [#212](https://github.com/jolars/panache/issues/212)
- properly parse and format blockquote markers in deflist ([`b27eeb7`](https://github.com/jolars/panache/commit/b27eeb77aaf833aba1ab1370504b90b8a6e2d252)), closes [#209](https://github.com/jolars/panache/issues/209)
- **formatter:** strip whitespace from code in list ([`b1b60c0`](https://github.com/jolars/panache/commit/b1b60c0e6e39b12d3143fee605a68b9057310f23))

## [0.2.0](https://github.com/jolars/panache/compare/panache-formatter-v0.1.0...panache-formatter-v0.2.0) (2026-04-22)

### Features
- **formatter:** place table captions after the table ([`7d38d60`](https://github.com/jolars/panache/commit/7d38d604b314d2fb5645aea77fc34b1c2d23bdc7))
- **formatter:** use hanging indent for table captions ([`1234626`](https://github.com/jolars/panache/commit/1234626bce03c7e725426934ef5c289867e53137))
- **formatter:** use `:` as table caption prefix ([`618326a`](https://github.com/jolars/panache/commit/618326a97a5f1c2c178a2e2f508516f15b3d58d0))
- **formatter:** force one blankline after hashpipe options ([`68bba1b`](https://github.com/jolars/panache/commit/68bba1bec56cb0473a1de4b86c0f26f698a5f3fb)), closes [#115](https://github.com/jolars/panache/issues/115)

### Bug Fixes
- greedily consume table captions ([`58afc1c`](https://github.com/jolars/panache/commit/58afc1c2c27182a7e9768a1ff3f3b2b6e82531d5))
- **formatter:** correctly handle blanklines in blockquote ([`834757c`](https://github.com/jolars/panache/commit/834757c21a2844c27b46312a5a0ee0a7a003cc0d)), fixes [#199](https://github.com/jolars/panache/issues/199)
- **formatter:** handle blank line before fenced code ([`e7337fd`](https://github.com/jolars/panache/commit/e7337fdb4cece3a1cab45047b910cb43ac51efbc)), closes [#198](https://github.com/jolars/panache/issues/198)
- **formatter:** strip trailing whitespace in hashpipe flow ([`9757c2f`](https://github.com/jolars/panache/commit/9757c2fd16542f777e28c1cce3ce2b07e4f98d4d)), fixes [#194](https://github.com/jolars/panache/issues/194)
- **formatter:** quote ambiguous labels in hashpipe conversion ([`e473944`](https://github.com/jolars/panache/commit/e4739441e3443dc8f6f50174bea14897a6b16f9a)), closes [#192](https://github.com/jolars/panache/issues/192)
- avoid wrapping on fancy markers in unsafe contexts ([`4de13dd`](https://github.com/jolars/panache/commit/4de13dd0fe44b9bb728d7aa22b772a2267cf060b)), closes [#193](https://github.com/jolars/panache/issues/193)
- **formatter:** handle citation spacing correctly ([`543aa46`](https://github.com/jolars/panache/commit/543aa46cc0ebbe3073e1eeda01b04bb058cd9d66)), ref [#193](https://github.com/jolars/panache/issues/193)
- **formatter:** don't collapse whitespace in hashpipe yaml ([`5d4b5d2`](https://github.com/jolars/panache/commit/5d4b5d2f60ef85a0ba557c62804795bd22f6f378)), closes [#185](https://github.com/jolars/panache/issues/185)
- **formatter:** add list markers to unsafe wrappers ([`a7f1ed5`](https://github.com/jolars/panache/commit/a7f1ed514e33d956ca6892f9e6bf005f7c08ce6a)), closes [#187](https://github.com/jolars/panache/issues/187)
- **formatter:** normalize scalars to avoid idempotency issue ([`da9e3a0`](https://github.com/jolars/panache/commit/da9e3a0117bd152a1bb5407212168f0ed0640b17)), closes [#189](https://github.com/jolars/panache/issues/189)
