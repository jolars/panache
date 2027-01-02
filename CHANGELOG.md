# Changelog

## [3.21.2](https://github.com/jolars/panache/compare/v3.21.1...v3.21.2) (2027-01-02)

### Bug Fixes

- **parser:** preserve executable code spans inside inline math ([`d4045e4`](https://github.com/jolars/panache/commit/d4045e4a703d28c5f679fff4be2f149d4c7ce4cb)), fixes [#712](https://github.com/jolars/panache/issues/712)

### Dependencies

- updated crates/panache-formatter to v0.32.2
- updated crates/panache-parser to v0.38.2

## [3.21.1](https://github.com/jolars/panache/compare/v3.21.0...v3.21.1) (2026-12-19)

### Bug Fixes

- **lsp:** accept VS Code notebook formatting options ([`14906a8`](https://github.com/jolars/panache/commit/14906a8912c19610c7161e7d73023fb3087ee158)), fixes [#693](https://github.com/jolars/panache/issues/693)
- **deps:** update rust crate salsa to 0.29.0 (#695) ([`ea92742`](https://github.com/jolars/panache/commit/ea92742f7e9909f7ef8e84cfb65b9250ce822498))
- **formatter:** preserve standalone Quarto include lines ([`73b7a7e`](https://github.com/jolars/panache/commit/73b7a7e085432e4b92d303f5a980d6f6c5d1b8eb)), fixes [#690](https://github.com/jolars/panache/issues/690)

### Dependencies

- updated crates/panache-formatter to v0.32.1
- updated crates/panache-parser to v0.38.1

## [3.21.0](https://github.com/jolars/panache/compare/v3.20.1...v3.21.0) (2026-12-14)

### Features

- **formatter:** add display math and sentence wrapping options ([`e3245b6`](https://github.com/jolars/panache/commit/e3245b65b5d3272ca1bd9ec64ab0021aff6d4596))
- expose config loading and notebook rewriting in the formatter ([`d1707b0`](https://github.com/jolars/panache/commit/d1707b0e11d6f6a1792615668dee2ed56258fa03))
- **lsp:** add pipe table width distribution actions ([`d1513f1`](https://github.com/jolars/panache/commit/d1513f1e48c1bc2c61f038daa2417a34c0def6b0)), refs [#677](https://github.com/jolars/panache/issues/677)
- **lsp:** add a code action to align wide pipe tables ([`4a938af`](https://github.com/jolars/panache/commit/4a938afcfa77ca1a0d9bc70eed2646d5ce721dd7)), closes [#677](https://github.com/jolars/panache/issues/677)

### Bug Fixes

- **lint:** skip Quarto chunks with disabled evaluation ([`997f89c`](https://github.com/jolars/panache/commit/997f89c441a20053194313738c9fb34a1923017d)), fixes [#681](https://github.com/jolars/panache/issues/681)
- **cli:** use local configs when walking input paths ([`ff31bba`](https://github.com/jolars/panache/commit/ff31bbac727bee4a0caaac2f60ed57973bcf8462))
- **lsp:** preserve multiline link text during conversion ([`a2f0c42`](https://github.com/jolars/panache/commit/a2f0c42d0090f592331f74f6252d77e96dba1b67)), fixes [#680](https://github.com/jolars/panache/issues/680)
- **parser:** parse headed single-column multiline tables ([`db1837a`](https://github.com/jolars/panache/commit/db1837a0796661694e876f26aab2e288d81340cb)), fixes [#679](https://github.com/jolars/panache/issues/679)

### Dependencies

- updated crates/panache-formatter to v0.32.0
- updated crates/panache-parser to v0.38.0

## [3.20.1](https://github.com/jolars/panache/compare/v3.20.0...v3.20.1) (2026-12-08)

### Bug Fixes

- preserve block boundaries under semantic wrapping ([`2c1bf5f`](https://github.com/jolars/panache/commit/2c1bf5f95ed258836877b873f01bf96b9a9c2a8a)), refs [#658](https://github.com/jolars/panache/issues/658)
- **parser:** validate MultiMarkdown title keys ([`d8b0ebf`](https://github.com/jolars/panache/commit/d8b0ebf9a64a948f235383aa036493f545b2e8dc)), refs [#658](https://github.com/jolars/panache/issues/658)
- **formatter:** preserve literal div marker line breaks ([`ec33878`](https://github.com/jolars/panache/commit/ec3387801b6dfdb3872370621f11ba4eedf33509)), refs [#658](https://github.com/jolars/panache/issues/658)
- preserve Pandoc code fence boundaries ([`7d5420e`](https://github.com/jolars/panache/commit/7d5420ec47ac7e05b3153bd7c12cf74881078e74)), refs [#658](https://github.com/jolars/panache/issues/658)
- preserve table caption attachment ([`3602741`](https://github.com/jolars/panache/commit/3602741d48a05e3baa9177a6aee43cb4bb093b2c)), refs [#658](https://github.com/jolars/panache/issues/658)
- **parser:** handle carriage returns between quote markers ([`459e892`](https://github.com/jolars/panache/commit/459e8921e6158af2346adf9bab5447d6397be9ac)), refs [#658](https://github.com/jolars/panache/issues/658)
- **parser:** preserve Pandoc list item boundaries ([`6fb1db8`](https://github.com/jolars/panache/commit/6fb1db8f772d41f47084506e575f3ea2d2fa03fb)), refs [#658](https://github.com/jolars/panache/issues/658)
- **parser:** preserve definition list boundaries ([`e36fb90`](https://github.com/jolars/panache/commit/e36fb908fa543634fabf23a41bb89fb158bd1d27)), refs [#658](https://github.com/jolars/panache/issues/658)
- **parser:** preserve Pandoc footnote continuation boundaries ([`d2096d7`](https://github.com/jolars/panache/commit/d2096d7e0a4611d24503e9326e100882e6274e1f)), refs [#658](https://github.com/jolars/panache/issues/658)
- **formatter:** preserve spacing around ignore directives ([`8610367`](https://github.com/jolars/panache/commit/8610367c50a916bcf6694f72af40a58cfa1ec8d4)), refs [#658](https://github.com/jolars/panache/issues/658)
- **parser:** recognize VitePress rules after reference definitions ([`47aa868`](https://github.com/jolars/panache/commit/47aa8686d649da81db4e7ac05e3c8b0c388d6762)), refs [#658](https://github.com/jolars/panache/issues/658)
- **parser:** recognize lazy quoted definitions after HTML ([`de35afa`](https://github.com/jolars/panache/commit/de35afa0db591ddf157a8d4414c2d35f2657be85)), refs [#658](https://github.com/jolars/panache/issues/658)
- **parser:** recognize comments after bare list markers ([`c054ad4`](https://github.com/jolars/panache/commit/c054ad4b1ded398c96ff05f368e9cab06a6d78bb)), refs [#658](https://github.com/jolars/panache/issues/658)
- **formatter:** preserve dash runs in multiline table cells ([`2b71d91`](https://github.com/jolars/panache/commit/2b71d912512d94eefa82e97224ff1bde4aa2aeac)), refs [#658](https://github.com/jolars/panache/issues/658)
- **parser:** preserve tab-indented Pandoc line blocks ([`b67f781`](https://github.com/jolars/panache/commit/b67f781370d572cced942e63780230193b07d4eb))
- **formatter:** preserve literal tabs in CommonMark code spans ([`052aead`](https://github.com/jolars/panache/commit/052aead5093aa7599f7914267498dca2d1e661c6))
- **parser:** preserve GFM display math in containers ([`69179f0`](https://github.com/jolars/panache/commit/69179f0a54bba59a9767f0ee7e03b905309f748a))
- **formatter:** preserve Pandoc tables after bare list markers ([`3317a41`](https://github.com/jolars/panache/commit/3317a413fa134f812f037f6efa218ec511452362))
- **parser:** preserve indented code after HTML divs ([`6a078f2`](https://github.com/jolars/panache/commit/6a078f2c02c2feae849cb81edf7b69358781e6c3))
- **parser:** preserve multiline link titles in ATX headings ([`0a334de`](https://github.com/jolars/panache/commit/0a334de2e409995b894475442b05488a39cf969f))
- **formatter:** preserve paragraphs after quoted lists ([`3b5ecb4`](https://github.com/jolars/panache/commit/3b5ecb412583ac3ab7c647ca944691ee3007dc4f))
- **formatter:** allow overflow in the last multiline table column ([`e27a135`](https://github.com/jolars/panache/commit/e27a135b82772d97f51454b17a9a2fdd1e764bb4)), refs [#663](https://github.com/jolars/panache/issues/663)
- **formatter:** keep indented tables with an unindented caption as tables (#663) ([`085f822`](https://github.com/jolars/panache/commit/085f82272f04005c0079b5a2777acdf8325e4478)), refs [#663](https://github.com/jolars/panache/issues/663)
- **formatter:** preserve multiline code spans in ATX headings ([`8dd5f1e`](https://github.com/jolars/panache/commit/8dd5f1ebcb07cf64f0c6051b43ab815e6ec6361a))
- **formatter:** preserve literal list markers in quoted prose ([`3aa01c7`](https://github.com/jolars/panache/commit/3aa01c73c6e555d0a61e148121925cb8c5bf9606))
- **formatter:** preserve literal Setext markers in semantic wrapping ([`470bdd4`](https://github.com/jolars/panache/commit/470bdd4179031a3601464b6f6b1e8faecda59c75))
- **parser:** keep inline attributes inside headings ([`afb768e`](https://github.com/jolars/panache/commit/afb768e2714aa7f394f9d20f72145d2b281a74ea))
- **formatter:** preserve list-indented raw HTML ([`d1d6c5c`](https://github.com/jolars/panache/commit/d1d6c5cc1fdba3c288079014d021d9c8f7519fe2))
- **formatter:** keep indented raw HTML inline ([`43e5756`](https://github.com/jolars/panache/commit/43e575655483efefe040611d6f8cebe80b633c0c))
- **formatter:** preserve prose in quoted HTML divs ([`ae0848b`](https://github.com/jolars/panache/commit/ae0848b0927e528b062eceab15853ce6bdc11446))
- **parser:** recognize indented Pandoc Setext text ([`a844776`](https://github.com/jolars/panache/commit/a8447766e90a39fb97e0c3404705e5c6ff84294a))
- **parser:** preserve empty alphabetic list items ([`9df4dd6`](https://github.com/jolars/panache/commit/9df4dd632da25cd1fbfe064faf5891fdd464e91e))
- **formatter:** preserve escaped spaces before soft breaks ([`743908f`](https://github.com/jolars/panache/commit/743908fc4043ec7c9a1b334bfb98dc36693d4200))
- **parser:** preserve indented code after Pandoc blockquotes ([`1859bd1`](https://github.com/jolars/panache/commit/1859bd13a5f69d5f618f06df819763c81b072f5f))
- **parser:** preserve Pandoc lazy quoted code span content ([`36a3c6d`](https://github.com/jolars/panache/commit/36a3c6dce50d56283227c9224e9518422a3bbec5))
- **formatter:** preserve lazy quoted code span continuations ([`31973af`](https://github.com/jolars/panache/commit/31973af7b0e2c3d6998746a1f159760746747488))
- **formatter:** preserve indented hash prose after reference definitions ([`3665a69`](https://github.com/jolars/panache/commit/3665a69a8530bb3267c6a4791200c4ad066efd7f))
- **formatter:** preserve literal dashes after reference definitions ([`9e5c32f`](https://github.com/jolars/panache/commit/9e5c32f13c585b7341084710ea7a5bcf1b8c8b8b))
- **formatter:** preserve ordered-marker prose after reference definitions ([`bdf21a2`](https://github.com/jolars/panache/commit/bdf21a20d379cd1f3655c368bb6da19458ee5909))
- **formatter:** preserve indented `>` text after hard breaks ([`8a68dea`](https://github.com/jolars/panache/commit/8a68dea03fe04d174379b2254a8d8dfe967f26d2))
- **formatter:** preserve indented `#` text after hard breaks ([`185f5d7`](https://github.com/jolars/panache/commit/185f5d74eb2f5e3c1d5bb9534bef54d66c1a9dab))
- **formatter:** keep CommonMark lists with fenced code tight ([`a739dd4`](https://github.com/jolars/panache/commit/a739dd4bf6009422694ac8d24064cc5839e8ecfc))
- **parser:** preserve Pandoc Setext headings starting with ordered markers ([`ca9bdba`](https://github.com/jolars/panache/commit/ca9bdba3f28e272a49a939c459bb6a6f7693084b))
- **formatter:** keep CommonMark lists with quotes tight ([`ff61c83`](https://github.com/jolars/panache/commit/ff61c833159913f457e53425a54091d7c2e6635e))
- **parser:** preserve reference images in links ([`708e36c`](https://github.com/jolars/panache/commit/708e36c0821419d5b47f984481ad8aa8fa1dcb91)), fixes [#652](https://github.com/jolars/panache/issues/652)
- **formatter:** preserve multiline CommonMark code span spacing ([`9e275b2`](https://github.com/jolars/panache/commit/9e275b2efe49efbf5d334be1a1793cceb19b7b25))
- **formatter:** preserve trailing spaces in Pandoc emphasis ([`6a3bb93`](https://github.com/jolars/panache/commit/6a3bb93f580eccdf6b3eb6a854a9966344a77089))
- **formatter:** preserve hard breaks after backslashes ([`65eafa0`](https://github.com/jolars/panache/commit/65eafa049aeff71f01533b15cbcea1dc1ce0a473))
- **parser:** resolve caret-prefixed CommonMark references ([`8e27a86`](https://github.com/jolars/panache/commit/8e27a863639781b903f598e5f73a3a9f52ed24bf))
- **formatter:** keep definitions with leading comments compact ([`80c2e39`](https://github.com/jolars/panache/commit/80c2e399a9406adcdd6167761586f9ef5f833e43))
- **formatter:** preserve escaped quotes in Markdown attributes ([`6e7233d`](https://github.com/jolars/panache/commit/6e7233d2d92270d15e3c6995e99990be7d65d297))
- **formatter:** preserve YAML block scalars in sequences ([`a3468b8`](https://github.com/jolars/panache/commit/a3468b895172b78c4c73b60696dbcace4fdbf82e))
- **formatter:** keep Setext headings with multiline emphasis ([`e9f0a6d`](https://github.com/jolars/panache/commit/e9f0a6d24f0c4485bc134684c3e54f5b6f85c4b5))
- **parser:** keep unmatched backticks in lazy quote prose ([`f9c6759`](https://github.com/jolars/panache/commit/f9c67595ee3e16e346282c9eb1a05c1f5f72072f))
- **parser:** recognize lazy fenced div closers inside quotes ([`4fa1e29`](https://github.com/jolars/panache/commit/4fa1e29bee52129a2aae3dce04969fce1c0a7e6f))
- **formatter:** keep empty YAML front matter empty ([`fbcb1b7`](https://github.com/jolars/panache/commit/fbcb1b79d127bf0dbf719e89de2f3d1397eec5c3))
- **parser:** attach table captions across multiple blank lines ([`30b09c4`](https://github.com/jolars/panache/commit/30b09c4013c110c7f2a009229d3a7d759b27e52f))
- **parser:** recognize lazy pipe tables after a quoted blank line ([`52c1a68`](https://github.com/jolars/panache/commit/52c1a68878f5bdffb57d0c5ae5f4c8fbf62fd639))
- **formatter:** stabilize nested fences and metadata in fenced divs ([`4794a4c`](https://github.com/jolars/panache/commit/4794a4c77563365e1a4a80325dd6cd5dd42a1b5c))
- **formatter:** preserve implicit reference labels ([`75dd9d4`](https://github.com/jolars/panache/commit/75dd9d45ae5ce324b7287b49f37e067a711ffcea))
- **formatter:** preserve literal TeX verb command payloads ([`2e01d53`](https://github.com/jolars/panache/commit/2e01d5302a46268d5c4f3e9d763783fef0628698))
- **formatter:** preserve adjacent nested emphasis markers ([`de48436`](https://github.com/jolars/panache/commit/de484362f54a25a528aa98ee5b4d27f416ce3095))
- **formatter:** escape quotes in fenced code attributes ([`125aa65`](https://github.com/jolars/panache/commit/125aa656336b83e460cebaa9445f4a2ef0858912))
- **parser:** end lazy footnotes before a reference label ([`7ee0c55`](https://github.com/jolars/panache/commit/7ee0c55ed877333f1bad4a9323f7626c2dac918f))
- **formatter:** avoid duplicating prefixes in preserved display math ([`d1fc458`](https://github.com/jolars/panache/commit/d1fc4584bc08e67ea95846f3d6276b19e7817674))
- **formatter:** use tilde fences for info strings with backticks ([`2828579`](https://github.com/jolars/panache/commit/282857948ea7edabb78176706f890a9202dbd06b))
- **formatter:** preserve quoting in link titles containing double quotes ([`2f95544`](https://github.com/jolars/panache/commit/2f95544110cdbb5ff1a878a1f56bc9c3a9701814))
- **formatter:** preserve example markers in list continuation text ([`5b9eaab`](https://github.com/jolars/panache/commit/5b9eaab846d9033b60119d3a43ed5ed45f9073c2)), fixes [#649](https://github.com/jolars/panache/issues/649)
- **formatter:** preserve nonbreaking spaces and form feeds in reflow ([`bf144fa`](https://github.com/jolars/panache/commit/bf144faf30b34e81029333c01f12d2163b223725)), refs [#647](https://github.com/jolars/panache/issues/647)
- **formatter:** keep slide pause intact with sentence wrap (#647) ([`919522a`](https://github.com/jolars/panache/commit/919522a528ae2d566bd63dfc33b38432437816d7)), closes [#645](https://github.com/jolars/panache/issues/645), refs [#647](https://github.com/jolars/panache/issues/647)
- **parser:** preserve line endings in raw TeX blocks ([`a687dd0`](https://github.com/jolars/panache/commit/a687dd05c423079ced811438e210d5a0af2a48a7)), fixes [#646](https://github.com/jolars/panache/issues/646)

### Dependencies

- updated crates/panache-formatter to v0.31.1
- updated crates/panache-parser to v0.37.1

## [3.20.0](https://github.com/jolars/panache/compare/v3.19.0...v3.20.0) (2026-11-26)

### Features

- add VitePress Markdown flavor ([`fe76596`](https://github.com/jolars/panache/commit/fe76596ecee10185a6d322f197d6eeeea9ed30d3))

### Bug Fixes

- **formatter:** keep a table after a list flush left (#640) ([`72f89ce`](https://github.com/jolars/panache/commit/72f89ce5378780a6955368170b25be31d30edb6e)), refs [#640](https://github.com/jolars/panache/issues/640)
- **formatter:** don't wrap @label. or @label) to a line start (#641) ([`c1561f0`](https://github.com/jolars/panache/commit/c1561f055d2976a422fed78ff249f2377fffbaaa)), refs [#641](https://github.com/jolars/panache/issues/641)
- **linter:** preserve Arity project config discovery ([`fb57e2f`](https://github.com/jolars/panache/commit/fb57e2f653b371e782f717f70b5f707cb181b4af))
- discover `jarl.toml` from the document path ([`cdb138d`](https://github.com/jolars/panache/commit/cdb138d5373c9e66df4fbc7b85364c67b56cad6f)), fixes [#639](https://github.com/jolars/panache/issues/639)
- **parser:** keep dedented markers in nested lists ([`6287ec1`](https://github.com/jolars/panache/commit/6287ec1d32537cbb55e9d6ba718be63277656c61)), fixes [#635](https://github.com/jolars/panache/issues/635)
- stop bare URIs at footnote markers ([`799feae`](https://github.com/jolars/panache/commit/799feae12b1172dbe90d73c50bc22a5598cee8fd)), fixes [#634](https://github.com/jolars/panache/issues/634)
- stop inline math at invalid dollar delimiters ([`7f5f76d`](https://github.com/jolars/panache/commit/7f5f76d1c36c8b255725e4640cdad4339205055c)), fixes [#632](https://github.com/jolars/panache/issues/632)

### Dependencies

- updated crates/panache-formatter to v0.31.0
- updated crates/panache-parser to v0.37.0

## [3.19.0](https://github.com/jolars/panache/compare/v3.18.0...v3.19.0) (2026-11-17)

### Highlights

This release brings formatting support for Jupyter notebooks! Linter support hasn't been added yet, but will eventually be added. Now, by default, Panache will format `.ipynb` files from your editor or when run on the command line.

### Features

- support Jupyter notebook Markdown formatting ([`8e07e70`](https://github.com/jolars/panache/commit/8e07e7099d50159b629c4c281cc9299d4f0b8243)), closes [#619](https://github.com/jolars/panache/issues/619)

### Bug Fixes

- **parser:** preserve multiline HTML tag closer indentation ([`0665baa`](https://github.com/jolars/panache/commit/0665baa705341be4c0933beb4c8cfc97e26d5818)), fixes [#628](https://github.com/jolars/panache/issues/628)
- **linter:** recognize myst targets as anchors ([`067b4c5`](https://github.com/jolars/panache/commit/067b4c5af8cb1120af6ba67f4805ee55085d9c3e)), fixes [#627](https://github.com/jolars/panache/issues/627)
- **formatter:** add blank line after code blocks before paragraphs ([`de56ebf`](https://github.com/jolars/panache/commit/de56ebfcd0013189c22e31624e6d90adbe9b84bc)), fixes [#626](https://github.com/jolars/panache/issues/626)
- **lsp:** extend heading symbol ranges over their sections (#625) ([`239fa13`](https://github.com/jolars/panache/commit/239fa13cb4fdaa13db19e9964740180dd6057305))
- use consistent man page footer metadata ([`2c156a7`](https://github.com/jolars/panache/commit/2c156a7cb7f2a31b29703c74a170a282267d05d3)), fixes [#623](https://github.com/jolars/panache/issues/623)
- preserve myst directive bodies and fences ([`6ee8f12`](https://github.com/jolars/panache/commit/6ee8f12eb582ff7711aa4a2ecb86e7a5a028bdd9)), fixes [#620](https://github.com/jolars/panache/issues/620)
- **parser:** preserve eval-rst directive bodies (#622) ([`fb920e5`](https://github.com/jolars/panache/commit/fb920e5c746662bfd1e411413fe48f74606b8211)), ref [#620](https://github.com/jolars/panache/issues/620)

### Dependencies

- updated crates/panache-formatter to v0.30.0
- updated crates/panache-parser to v0.36.0

## [3.18.0](https://github.com/jolars/panache/compare/v3.17.2...v3.18.0) (2026-11-11)

### Highlights

As of this release, Panache no longer converts unicode "smart" punctuation to ASCII punctuation by default. There is now a new configuration option:

```toml
[format]
smart-punctuation = "preserve" # or "ascii" or "unicode"
```

This now defaults to "preserve", to avoid breaking some valid types of quotes and dashes. It also makes Panache behave more consistently across Pandoc and CommonMark-based flavors. Pick `"ascii"` if you want to retain the old behavior.

### Features

- **cli:** add JSON output to inspect ([`bc048b2`](https://github.com/jolars/panache/commit/bc048b22fc37e17c10ad56911d8f1eee2e986294)), ref [#601](https://github.com/jolars/panache/issues/601)
- **cli:** add inspect command ([`1545ef4`](https://github.com/jolars/panache/commit/1545ef4f77e299104c504434170a3fa556579e4d)), closes [#601](https://github.com/jolars/panache/issues/601)
- **formatter:** preserve punctuation by default ([`ca09ecc`](https://github.com/jolars/panache/commit/ca09ecc46f86a56554d345b3abe3a61b75fe28dd)), ref [#605](https://github.com/jolars/panache/issues/605) and [#607](https://github.com/jolars/panache/issues/607)
- **formatter:** add smart punctuation modes ([`38c161e`](https://github.com/jolars/panache/commit/38c161ee428a27813bfcd7bc7c8530f49c3540df)), closes [#605](https://github.com/jolars/panache/issues/605), ref [#607](https://github.com/jolars/panache/issues/607)

### Bug Fixes

- **linter:** don't flag bare task checkbox as undefined reference (#615) ([`a749c97`](https://github.com/jolars/panache/commit/a749c976102cd65c510b3f745287465a17bbee1c)), closes [#614](https://github.com/jolars/panache/issues/614), fixes [#614](https://github.com/jolars/panache/issues/614)
- **parser:** keep empty markers in paragraphs ([`4ee1d82`](https://github.com/jolars/panache/commit/4ee1d82939cef263f0b5b34f6114d6f3dd186e75)), fixes [#612](https://github.com/jolars/panache/issues/612)
- **parser:** allow ordered lists after headings ([`d0ab49e`](https://github.com/jolars/panache/commit/d0ab49ece3bfd345637d386fc71d8b927cc54ea6)), fixes [#613](https://github.com/jolars/panache/issues/613)
- **parser:** end list items before blockquotes ([`6764249`](https://github.com/jolars/panache/commit/6764249d50ece93361547b9716a9ec8c988679d7)), fixes [#611](https://github.com/jolars/panache/issues/611)
- **parser:** preserve spaces in chunk option expressions ([`297968b`](https://github.com/jolars/panache/commit/297968b6f540da7adaa9c6ef1cf8c21b601238cc)), fixes [#609](https://github.com/jolars/panache/issues/609)
- **cli:** reject unknown extension overrides ([`5ce0483`](https://github.com/jolars/panache/commit/5ce0483a6965c5e1f290f1de05bdf883c640a1fd)), fixes [#600](https://github.com/jolars/panache/issues/600)
- **formatter:** preserve list block separators ([`fd9dbf4`](https://github.com/jolars/panache/commit/fd9dbf4c945296f4e38af94ae0e0d301d679092b)), fixes [#602](https://github.com/jolars/panache/issues/602)
- **formatter:** trim excess pipe table padding ([`d77e076`](https://github.com/jolars/panache/commit/d77e076b58f5a90e574e82366ebede92b137e4f3)), fixes [#599](https://github.com/jolars/panache/issues/599)
- **formatter:** keep `et al.` together ([`a5bb5e1`](https://github.com/jolars/panache/commit/a5bb5e11301bb373a2034f3ec3362dd258e50b42)), closes [#593](https://github.com/jolars/panache/issues/593)

### Dependencies

- updated crates/panache-formatter to v0.29.0
- updated crates/panache-parser to v0.35.0

## [3.17.2](https://github.com/jolars/panache/compare/v3.17.1...v3.17.2) (2026-10-30)

### Bug Fixes

- **lint:** validate custom cross-reference targets ([`f4f3a1d`](https://github.com/jolars/panache/commit/f4f3a1db60ec5ee2d537c72c60668426d696ecd9)), closes [#591](https://github.com/jolars/panache/issues/591)
- **parser:** capture narrative citation suffixes ([`3b50e47`](https://github.com/jolars/panache/commit/3b50e47a2ccbae75974ab1926a24825b4c4f1c18)), fixes [#590](https://github.com/jolars/panache/issues/590)
- **lint:** avoid list warnings on wrapped prose numbers ([`ea2b67a`](https://github.com/jolars/panache/commit/ea2b67a1433866b2c0f67a7f38f948b55abac196))
- **lint:** use Jarl byte ranges for diagnostic spans ([`7673719`](https://github.com/jolars/panache/commit/767371946653447aa970cdd94cebe32e7319a055))
- **docs:** repair indexing signals and redirects ([`77928c7`](https://github.com/jolars/panache/commit/77928c744974848cffc5f685032622c6c99669c4))
- **lint:** retain diagnostics spanning code chunks ([`10ec7c1`](https://github.com/jolars/panache/commit/10ec7c173ce450f76b115ceb327a02da05990c3e)), fixes [#586](https://github.com/jolars/panache/issues/586)
- **lint:** respect R chunk error options ([`f8a557d`](https://github.com/jolars/panache/commit/f8a557d76dc92b92bc578301c3afcd11fc6c2389)), ref [#586](https://github.com/jolars/panache/issues/586)

### Dependencies

- updated crates/panache-formatter to v0.28.2
- updated crates/panache-parser to v0.34.2

## [3.17.1](https://github.com/jolars/panache/compare/v3.17.0...v3.17.1) (2026-10-26)

### Bug Fixes

- use backslash escaping in yaml oracle script ([`fb6a0eb`](https://github.com/jolars/panache/commit/fb6a0eb614db469e9e1a66d84a64e6dd67887f5c))
- **parser:** reject trailing div attribute blocks ([`8f88555`](https://github.com/jolars/panache/commit/8f88555b61cc4edaaf2e2a8a74a6267953f47600)), refs [#584](https://github.com/jolars/panache/issues/584)
- **linter:** preserve html context and raw labels ([`1655cf0`](https://github.com/jolars/panache/commit/1655cf067c19b7dd4f8e6f8dde080e3e03275a63))
- **parser:** expose IDs in raw CommonMark HTML ([`b076c95`](https://github.com/jolars/panache/commit/b076c955aa49d1a4ff9bb32cbc132e83d57b9a04))
- **linter:** accept knitr expr schema values (#581) ([`174e3ee`](https://github.com/jolars/panache/commit/174e3ee79b175d9fd447343df61dba45d989ebc3))
- **linter:** support jarl json fix shapes (#582) ([`73692a2`](https://github.com/jolars/panache/commit/73692a2b00159fd683b89a86123380cb253180ba))

### Dependencies

- updated crates/panache-formatter to v0.28.1
- updated crates/panache-parser to v0.34.1

## [3.17.0](https://github.com/jolars/panache/compare/v3.16.0...v3.17.0) (2026-10-16)

### Highlights

#### Hugo Support

[Hugo](https://gohugo.io/) is now supported as a flavor, and can be selected with the following configuration line:

```toml
flavor = "hugo"
```

Supported features are still minimal, but this will be expanded in future releases. Thanks to @umweltinfo for the suggestion and for testing this out.

#### Linter Preset Configuration

Linter presets are now configurable via a `[linters.<linter-name>]` table in the configuration. For example:

```toml
[linters]
r = "arity"

[linters.arity]
append-args = ["--ignore", "undefined-symbol"]
```

### Features

- **lint:** warn on unclosed HTML attributes ([`2aa27d9`](https://github.com/jolars/panache/commit/2aa27d969ff2d62081a2aa3174505284f17f3d4c)), closes [#464](https://github.com/jolars/panache/issues/464)
- add Hugo flavor and syntax preservation (#570) ([`7247d79`](https://github.com/jolars/panache/commit/7247d79e8b78f74404fc1f258d89bcf5fe382f91)), closes [#558](https://github.com/jolars/panache/issues/558)

### Bug Fixes

- preserve definition bodies when formatting ([`4e95495`](https://github.com/jolars/panache/commit/4e95495554b9b832279b117562bbbdb9c9e2f463)), fixes [#576](https://github.com/jolars/panache/issues/576)
- **parser:** preserve definition HTML indentation ([`12c77b0`](https://github.com/jolars/panache/commit/12c77b08298fca4e87647cf3f99e65eaad8144c7)), fixes [#577](https://github.com/jolars/panache/issues/577)
- **formatter:** normalize unnumbered headings ([`4fe2f30`](https://github.com/jolars/panache/commit/4fe2f308b5e3d8a8c0e7571228ff1465172f748a)), closes [#463](https://github.com/jolars/panache/issues/463)
- **linter:** reuse project tool configuration ([`8350961`](https://github.com/jolars/panache/commit/8350961e2f60f2b11c5fc8c7a1f15366d367d754)), fixes [#569](https://github.com/jolars/panache/issues/569)
- **parser:** start HTML blocks after list markers ([`598fd82`](https://github.com/jolars/panache/commit/598fd82deaa627a1a9a76694a8900a2b2e0f736d)), fixes [#559](https://github.com/jolars/panache/issues/559)
- **parser:** require paragraph context for lazy list lines ([`a39a6e7`](https://github.com/jolars/panache/commit/a39a6e7d10437c69421b67cd0e276ff52bf89afe)), fixes [#561](https://github.com/jolars/panache/issues/561)
- **parser:** retain blocks after empty list markers ([`f6d117b`](https://github.com/jolars/panache/commit/f6d117becbf668b6ce4ee1f92643068d64300094)), fixes [#560](https://github.com/jolars/panache/issues/560)
- **parser:** close lists after HTML blocks ([`fc6fb2b`](https://github.com/jolars/panache/commit/fc6fb2b12f1da83f0626b394afed0cf5bb97b412))
- **parser:** detect HTML blocks at a nested list item's content column (#566) ([`d271057`](https://github.com/jolars/panache/commit/d27105781a8d103a2383ab5e09661435531cf0df))
- **parser:** close lists before following blockquotes ([`0b852ef`](https://github.com/jolars/panache/commit/0b852ef7414dac94d50960d3e2c5886647518e16)), fixes [#562](https://github.com/jolars/panache/issues/562)
- **parser:** require start 1 for interrupting sublists ([`2592b04`](https://github.com/jolars/panache/commit/2592b04f071c2fa29196977200d2544a34950a87)), fixes [#563](https://github.com/jolars/panache/issues/563)
- **parser:** read a backslash before CRLF as a hard line break ([`d0e255d`](https://github.com/jolars/panache/commit/d0e255d63d2b24b226d2db5fc776289b6058e227))

### Dependencies

- updated crates/panache-formatter to v0.28.0
- updated crates/panache-parser to v0.34.0

## [3.16.0](https://github.com/jolars/panache/compare/v3.15.0...v3.16.0) (2026-10-12)

### Highlights

The linter has been refactored to use a new rule selection system. Configure
rules with `[lint] select`, `extend-select`, and `ignore`. `select` replaces
the defaults, `extend-select` adds rules, and `ignore` disables rules. The CLI
also accepts `--select`, `--extend-select`, and `--ignore`.

The old `[lint.rules]` boolean tables still work but emit a deprecation
warning. Use `extend-select = ["rule-name"]` instead of `rule-name = true` and
`ignore = ["rule-name"]` instead of `rule-name = false`. Boolean tables will be
removed in the next major release on or after April 12, 2027.

### Features

- **lint:** add rule selection settings ([`1bdefc3`](https://github.com/jolars/panache/commit/1bdefc3509ffef9ca559c567b558a5e64af911bf))
- **lint:** detect malformed citations ([`b8598d1`](https://github.com/jolars/panache/commit/b8598d1d94c886f80bbac8867e1aae1ded404c85))

### Bug Fixes

- **parser:** keep headerless tables separate ([`835e8bb`](https://github.com/jolars/panache/commit/835e8bbd34a94689ab065118e742108c6d552258)), fixes [#557](https://github.com/jolars/panache/issues/557)
- **lsp:** load configuration for standalone files ([`8f82e9a`](https://github.com/jolars/panache/commit/8f82e9a476b36d8658dd3b555cd6cacd698700b7)), fixes [#555](https://github.com/jolars/panache/issues/555)

### Dependencies

- updated crates/panache-formatter to v0.27.1
- updated crates/panache-parser to v0.33.0

## [3.15.0](https://github.com/jolars/panache/compare/v3.14.0...v3.15.0) (2026-10-09)

### Features

- **parser:** support example-list counter resets ([`e28d49b`](https://github.com/jolars/panache/commit/e28d49b7c25d4d3cf3bc9ea5fa314969a24e180b))
- **docs:** negotiate Markdown for agents ([`50dc1d0`](https://github.com/jolars/panache/commit/50dc1d0882a82b38e96c58b01023fde1f90a5749))
- **linter:** enable punctuation spacing lint by default ([`1bd1203`](https://github.com/jolars/panache/commit/1bd12039298c894f2cb01e77180ace60a3e9dca8)), closes [#549](https://github.com/jolars/panache/issues/549)
- **linter:** add optional punctuation spacing rule ([`5af5a04`](https://github.com/jolars/panache/commit/5af5a0413afa0fe59c44688d81f5dc1b79a066be)), closes [#549](https://github.com/jolars/panache/issues/549)

### Bug Fixes

- **formatter:** normalize fenced div attribute spacing ([`08599a2`](https://github.com/jolars/panache/commit/08599a2cf4afcaa1af72f10904e154620c8e845e))
- **formatter:** normalize emphasis in preserve mode ([`8e184db`](https://github.com/jolars/panache/commit/8e184db83f2bdc64ac44774dc9b6d23d80d621a1))
- **ci:** correct docs lint and Dependabot roots ([`dc980f4`](https://github.com/jolars/panache/commit/dc980f42b1eb0a2fe16611cf7565df60ac89599d))
- normalize heading prose whitespace ([`7f429d7`](https://github.com/jolars/panache/commit/7f429d7b231c5cab335af49f6ea3e34efe835311)), fixes [#553](https://github.com/jolars/panache/issues/553)
- **parser:** match native span closing boundaries ([`58466c4`](https://github.com/jolars/panache/commit/58466c403856f6f3ae9b8f52b9c00446eddee94e))
- **parser:** reject invalid names on unclosed divs ([`5cf0108`](https://github.com/jolars/panache/commit/5cf0108593e6cc07faeaf7457f3891dff336a20c))
- **parser:** reject invalid span attribute names ([`3c43614`](https://github.com/jolars/panache/commit/3c436145c81feb66b1adbcafe3272711e10a86da))
- **parser:** update pandoc compatibility to 3.12 ([`3a87023`](https://github.com/jolars/panache/commit/3a87023f3651f98dbdc2ac9090629f0e5e2d6009))
- **parser:** stop raw divs at quoted tag boundaries ([`e407d24`](https://github.com/jolars/panache/commit/e407d2411c3b2236f4554145d72aaa045c57a3b5))
- **parser:** keep invalid self-closing divs raw ([`f5363d6`](https://github.com/jolars/panache/commit/f5363d6c293b4bead96e537082a064117b99b4ed))
- **parser:** close fenced div after nested list ([`042dfbb`](https://github.com/jolars/panache/commit/042dfbbf7c0e1afecbf37f63756a8ea014b08ac5)), fixes [#551](https://github.com/jolars/panache/issues/551)

### Dependencies

- updated crates/panache-formatter to v0.27.0
- updated crates/panache-parser to v0.32.0

## [3.14.0](https://github.com/jolars/panache/compare/v3.13.0...v3.14.0) (2026-10-02)

### Features

- **lsp:** honor excludes for diagnostics ([`1dd1bb5`](https://github.com/jolars/panache/commit/1dd1bb55e8bee39ffc587f41dd1978b7c301da4d)), closes [#546](https://github.com/jolars/panache/issues/546)

### Bug Fixes

- avoid forward symlink in source archives ([`479e9ad`](https://github.com/jolars/panache/commit/479e9ad63ab7f2ce5f268bbd4aff550d99e4f0ad))

### Dependencies

- updated crates/panache-formatter to v0.26.1
- updated crates/panache-parser to v0.31.1

## [3.13.0](https://github.com/jolars/panache/compare/v3.12.0...v3.13.0) (2026-09-30)

### Highlights

You can now configure code style options per document and per code block:

```yaml
code-style:
  line-width: 80
  indent-width: 2
```

Or, for a code block:

````qmd
```{{r}}
#| code-style:
#|   line-width: 40
#|   indent-width: 2

result <- some_function(first_argument, second_argument)
```
````

Setting code block options will override the document-level options, which in turn override global options.

Currently only formatters Arity, Black, Prettier, and Ruff are supported, but eventually this will be extended to all formatters that support code style options.

At the moment, this also supports only `line-width` and `indent-width`, but more options will be added in the future.

### Features
- support code style metadata ([`88dcc1e`](https://github.com/jolars/panache/commit/88dcc1eba4ea6801c0d4a726e86bf55417333977))
- **lsp:** complete reference link labels ([`035a8b3`](https://github.com/jolars/panache/commit/035a8b3b65dc8bef0c8c4b5bcebb673ecc469f3a))

### Bug Fixes
- **linter:** resolve anchors in Quarto includes ([`160839c`](https://github.com/jolars/panache/commit/160839c1700a9715163be4f9a864a0df384ecb42))
- **formatter:** preserve leading math sign spacing ([`7f3d427`](https://github.com/jolars/panache/commit/7f3d427772d19b66bee1a098af49c5ad91be5d76))
- **deps:** require `salsa` 0.28.5 ([`df19d46`](https://github.com/jolars/panache/commit/df19d46581fb948bd9c44cf33c654585239fbf78))

### Performance Improvements
- **lsp:** avoid temporary schema subtree allocations ([`5bf406d`](https://github.com/jolars/panache/commit/5bf406d7aa3b305e8f18a5aec28b0c0578a3d3da))

### Dependencies
- updated crates/panache-formatter to v0.26.0
- updated crates/panache-parser to v0.31.0

## [3.12.0](https://github.com/jolars/panache/compare/v3.11.0...v3.12.0) (2026-09-22)

### Highlights

This release brings code actions for converting between table styles! You can now convert to and from pipe tables, simple tables, multiline tables, and grid tables. These conversions automatically detect unsafe conversions and will stop you from losing information. But please let me know if you find any edge cases that are not handled correctly.

### Features
- **lsp:** convert to and from grid tables ([`fce260b`](https://github.com/jolars/panache/commit/fce260b89749713ba34be4b0baa62da545d9832c))
- **lsp:** preview reference link definitions ([`c232e63`](https://github.com/jolars/panache/commit/c232e63969db315eefffcdd3cfa98d5285bda235))
- **lsp:** add conversion to pipe tables ([`39ce805`](https://github.com/jolars/panache/commit/39ce8053114801e5138027c6519dc7dcb34a8526))
- **lsp:** add table style conversions ([`5fecfae`](https://github.com/jolars/panache/commit/5fecfae01953218075176753fdd4574c0a2f194a))

### Bug Fixes
- **formatter:** avoid duplicate HTML span prefixes ([`9fe51d8`](https://github.com/jolars/panache/commit/9fe51d80f749c88fd790a1e3984e028c3c236762)), fixes [#542](https://github.com/jolars/panache/issues/542)
- **formatter:** wrap unresolved reference text ([`fae61b1`](https://github.com/jolars/panache/commit/fae61b1a409d02de94cf5b41b9e5ad0fe87d6918)), fixes [#540](https://github.com/jolars/panache/issues/540) and [#541](https://github.com/jolars/panache/issues/541), refs [#542](https://github.com/jolars/panache/issues/542)
- **lsp:** rename reference link labels ([`89e828c`](https://github.com/jolars/panache/commit/89e828cc0f50f39d4ea59a4ddf3187d777300b4d))
- **linter:** isolate displayed Quarto code examples ([`16ac6e0`](https://github.com/jolars/panache/commit/16ac6e09906244cfc97be7b361c47f7cc1795642))
- **linter:** lint includes in execution context ([`ed7c731`](https://github.com/jolars/panache/commit/ed7c73194b171f75c7f32ca3de1b376f49a287b6))
- **formatter:** preserve math indentation in lists ([`d45928d`](https://github.com/jolars/panache/commit/d45928d049b03bb2f7a918a01d97dc8a4c0d9673))
- **formatter:** normalize nested table whitespace ([`b7d42be`](https://github.com/jolars/panache/commit/b7d42bea3b0113c0860cd8334aa87ed42c6312eb)), fixes [#538](https://github.com/jolars/panache/issues/538)
- **lint:** include executable inline expressions ([`88639f5`](https://github.com/jolars/panache/commit/88639f58d043c62591ebef19a561b5c877108655))
- **cli:** highlight diagnostic spans independently ([`ef82e79`](https://github.com/jolars/panache/commit/ef82e79c6bd0ef0bb9c208bd9650c5c1ae64f280))

### Performance Improvements
- **parser:** gate blockquote precedence probes ([`d4c36b9`](https://github.com/jolars/panache/commit/d4c36b91694256506f1599fafe4a60a2d3fd04dd))
- optimize release code generation ([`5fd86b4`](https://github.com/jolars/panache/commit/5fd86b402250bf78a741c39c62a0e8944d77403f))
- **formatter:** defer unnecessary text copies ([`da30065`](https://github.com/jolars/panache/commit/da3006595e3c3b4944c15b7d539852815bd811e5))

### Dependencies
- updated crates/panache-formatter to v0.25.0
- updated crates/panache-parser to v0.30.0

## [3.11.0](https://github.com/jolars/panache/compare/v3.10.0...v3.11.0) (2026-09-16)

### Features
- **config:** support `PANACHE_CONFIG` fallback ([`4077915`](https://github.com/jolars/panache/commit/40779159c44c7a0824e3fa5d1762b4c5a5bb4f5b)), closes [#534](https://github.com/jolars/panache/issues/534)

### Bug Fixes
- **parser:** keep divs with invalid names raw ([`9a05435`](https://github.com/jolars/panache/commit/9a054356d677d29687a6185bd2888ab08ed0f1ed))
- **formatter:** break sentences after footnotes ([`26fa0df`](https://github.com/jolars/panache/commit/26fa0dfd1fb4b9ef26acb97facd4a18eb4f2d569)), fixes [#536](https://github.com/jolars/panache/issues/536)
- **parser:** keep `<div/>` bodies inside the div ([`04c9582`](https://github.com/jolars/panache/commit/04c9582314966adee5819fa43173dfce0e7a28a0))

### Dependencies
- updated crates/panache-formatter to v0.24.2
- updated crates/panache-parser to v0.29.2

## [3.10.0](https://github.com/jolars/panache/compare/v3.9.0...v3.10.0) (2026-09-11)

This release deprecates the `[flavor-overrides`\] section of the configuration,
which was previously used to override the `flavor` setting on a per-document
basis. Instead, we are introducing a new seciont `[flavors]`, which looks like
this:

```toml
[flavors]
gfm = ["TODO.md", "CONTRIBUTING.md"]
pandoc = ["docs/index.md"]
```

Using the now-deprecated `[flavor-overrides]`, the config above would have
looked like this:

```toml
[flavor-overrides]
"TODO.md" = "gfm"
"CONTRIBUTING.md" = "gfm"
"docs/index.md" = "pandoc"
```

### Features
- **config:** group paths under flavors ([`2de3bd8`](https://github.com/jolars/panache/commit/2de3bd84802d0681d7d1a04c78be69345a15034c))
- **linter:** warn on unspaced list markers ([`7ab22b5`](https://github.com/jolars/panache/commit/7ab22b5904f3f8684874845dad038a4851bf4797)), refs [#530](https://github.com/jolars/panache/issues/530)

### Bug Fixes
- **formatter:** avoid duplicate quote prefixes ([`59fe1ce`](https://github.com/jolars/panache/commit/59fe1ce681cf657493b670473d05ba1638603aac))
- **parser:** place outdented restricted markers ([`8fe935f`](https://github.com/jolars/panache/commit/8fe935ff3f1d42a8217ffe03dc7021a8aec80397))
- **formatter:** stabilize semantic list wrapping ([`1346dfa`](https://github.com/jolars/panache/commit/1346dfaa31ca3915f61de2b3e7fa0e58d44a9953))
- **formatter:** wrap separate math expressions ([`d7685b7`](https://github.com/jolars/panache/commit/d7685b7ee0d18c554814c95462c689d7c793f53a))

### Dependencies
- updated crates/panache-formatter to v0.24.1
- updated crates/panache-parser to v0.29.1

## [3.9.0](https://github.com/jolars/panache/compare/v3.8.0...v3.9.0) (2026-09-06)

### Features
- **parser:** add consumer document API ([`23904a5`](https://github.com/jolars/panache/commit/23904a5b46d11029a096b72396165197c483867f))

### Dependencies
- updated crates/panache-formatter to v0.24.0
- updated crates/panache-parser to v0.29.0

## [3.8.0](https://github.com/jolars/panache/compare/v3.7.0...v3.8.0) (2026-08-31)

### Features
- **lint:** flag inline math line breaks ([`d486e02`](https://github.com/jolars/panache/commit/d486e02355decbd9caa654039dce3ffe81bde254))
- **math:** indent top-level environments ([`f222d44`](https://github.com/jolars/panache/commit/f222d448d74a53eb0d939108e244d560c9fc0e2e))
- **lint:** flag display math blank lines ([`d5b6021`](https://github.com/jolars/panache/commit/d5b6021244aefc725695355ed88aaa2d7b6bd3e0))

### Bug Fixes
- **math:** report unescaped dollar ([`8083731`](https://github.com/jolars/panache/commit/80837318919cfe318eebd8c8b83a43db13ab2be6))
- **formatter:** preserve math control spaces at line ends ([`b449e66`](https://github.com/jolars/panache/commit/b449e662644835ae8b62db99afa000e47be281ec))
- **formatter:** preserve math control spaces ([`85dd96f`](https://github.com/jolars/panache/commit/85dd96f72ae3d924b2efde5c46baa8c70f7a2f60)), fixes [#522](https://github.com/jolars/panache/issues/522)
- **formatter:** preserve control spaces in math rows ([`2c2e24f`](https://github.com/jolars/panache/commit/2c2e24fc087a6697f4f985d70c5e4478975cddb2)), fixes [#521](https://github.com/jolars/panache/issues/521)

### Dependencies
- updated crates/panache-formatter to v0.23.0
- updated crates/panache-parser to v0.28.1

## [3.7.0](https://github.com/jolars/panache/compare/v3.6.1...v3.7.0) (2026-08-28)

The experimental math formatting option has now been made stable and is activated by default:

```toml
[format]
math = "reflow" # or "preserve", "verbatim", "single-line"
```

This means that Panache will now take care of formatting of math content for you, including line breaks, indentation, spacing, and alignment. Please read the documentation for the various options.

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
- **ci:** pin math census to LF ([`a7bcd08`](https://github.com/jolars/panache/commit/a7bcd08ef9117865063262442ee73cca789faaf7))
- **lsp:** stop watcher events from loading unreferenced files (#515) ([`e615f6a`](https://github.com/jolars/panache/commit/e615f6a21b1ca499c7d0f622565ef5822331ab8a))
- **formatter:** format inline environment comments ([`afbe920`](https://github.com/jolars/panache/commit/afbe92021bfbd2a4d3c470b9547cfb28504e35ba))
- **math:** reset tight-grid cell indents ([`d278aff`](https://github.com/jolars/panache/commit/d278aff9b7722939519f64ec380a429357e2785f))
- **formatter:** stabilize mixed math fallback ([`dcd5fa0`](https://github.com/jolars/panache/commit/dcd5fa03e862e1e80bd2357c7fd45407d84b66ad)), fixes [#510](https://github.com/jolars/panache/issues/510)
- apply formatter flavor in isolated mode ([`d0fce59`](https://github.com/jolars/panache/commit/d0fce59a197a802142e618b064085c7acc4eba61)), fixes [#509](https://github.com/jolars/panache/issues/509)

### Performance Improvements
- **lsp:** stop interning definition labels ([`15fbe12`](https://github.com/jolars/panache/commit/15fbe124a2ccbddd9f863fecf9d999314fda443f))

### Dependencies
- updated crates/panache-formatter to v0.22.0
- updated crates/panache-parser to v0.28.0

## [3.6.1](https://github.com/jolars/panache/compare/v3.6.0...v3.6.1) (2026-08-20)

### Bug Fixes
- **formatter:** keep trailing citations with sentences ([`9accb4f`](https://github.com/jolars/panache/commit/9accb4f5e7a7db2960ab5787d4be536a5e4b54fc)), fixes [#505](https://github.com/jolars/panache/issues/505)
- **formatter:** compose embedded math environments ([`43a3b80`](https://github.com/jolars/panache/commit/43a3b801dd463d9f76f7bf759315d2f54f0b2061))
- **formatter:** preserve starred math commands ([`8e73a5c`](https://github.com/jolars/panache/commit/8e73a5c2ab642d5268825f1c456b3ddd3b491f9c))
- **config:** discover Windows user config ([`c667947`](https://github.com/jolars/panache/commit/c667947c2836e9a20ec1024f57caca7e62ddb085)), fixes [#503](https://github.com/jolars/panache/issues/503)
- **formatter:** escape tildes contextually ([`74d82ad`](https://github.com/jolars/panache/commit/74d82ad309869a79d7b0ce96aed0ad0948ccac10)), fixes [#501](https://github.com/jolars/panache/issues/501)

### Dependencies
- updated crates/panache-formatter to v0.21.3
- updated crates/panache-parser to v0.27.2

## [3.6.0](https://github.com/jolars/panache/compare/v3.5.0...v3.6.0) (2026-08-20)

### Features
- **linter:** flag split inline footnotes ([`36429c0`](https://github.com/jolars/panache/commit/36429c00b5dc6a55b532195a15d32806cb1bc6db))

### Bug Fixes
- **formatter:** preserve R T and F aliases ([`153ea95`](https://github.com/jolars/panache/commit/153ea957138f7be00f3634ec13864da4217fb858))
- **parser:** trim bare URI punctuation ([`1c468d6`](https://github.com/jolars/panache/commit/1c468d6a3c46a71807726fe7404668f30807cd27))
- regenerate panache schema ([`d97818d`](https://github.com/jolars/panache/commit/d97818d953fb2b7c82a04441df8aafa0025c68ab))

### Performance Improvements
- **parser:** share block parser registry ([`7681de4`](https://github.com/jolars/panache/commit/7681de440923900c9ad7805bc63694f7f00c0181))
- **lsp:** carry edits into reparsing ([`72d86cf`](https://github.com/jolars/panache/commit/72d86cfbbbbe3e2bed4d84fd17a8c0cef5018ab6))
- **lsp:** defer refdef scans until fallback ([`f0be83a`](https://github.com/jolars/panache/commit/f0be83a1cbd0722cf19b77f42457c442bf148eaa))

### Dependencies
- updated crates/panache-formatter to v0.21.2
- updated crates/panache-parser to v0.27.1

## [3.5.0](https://github.com/jolars/panache/compare/v3.4.0...v3.5.0) (2026-08-17)

The major new change in this version is that incremental parsing is on by default. It was previously opt-in and controlled by `experimental.incrementalParsing`, but that setting is now true by default and deprecated. Please let me know if you encounter any issues with this change.

### Features
- **parser:** add a bounded region tier, tried last ([`be854b2`](https://github.com/jolars/panache/commit/be854b2bcc4d6dbbe2c739b65f69a88d111ea898))
- **lsp:** deprecate `experimental.incrementalParsing` ([`81520e8`](https://github.com/jolars/panache/commit/81520e880bc84c9f96e3caecd7563a2d978530fb))
- **lsp:** parse incrementally by default ([`72eb2da`](https://github.com/jolars/panache/commit/72eb2da0256887f1badf727211bfb7684ca78ad6))

### Bug Fixes
- **parser:** decline splices below a retained definition list ([`c60535c`](https://github.com/jolars/panache/commit/c60535c2617cea92b4faddda7d5be32c4131290e))
- **lsp:** clamp and normalize out-of-range `didChange` ranges ([`4ff7dc0`](https://github.com/jolars/panache/commit/4ff7dc03f937b7c2c37e40152fd58744c1e9f2c2))
- **lsp:** re-admit the reparse base when config reloads ([`749c3ae`](https://github.com/jolars/panache/commit/749c3aeea01a48a526c24dbfdd770f5afc8b7bc7))
- **cli:** name the offending file in `io::Error`s ([`70f79db`](https://github.com/jolars/panache/commit/70f79db21a6631c2402e1f6feeede4c5b5a03f52))
- **cli:** print top-level errors via `Display` ([`f631502`](https://github.com/jolars/panache/commit/f631502487cc67fbacd36591535ee03858d3eceb))
- **pandoc-ast:** gate smart typography on the flavor ([`23bb54a`](https://github.com/jolars/panache/commit/23bb54a47ca784c5af28389dc58b021dd50cb1ee))
- **parser:** anchor yaml metadata delimiters at column 0 ([`55e3999`](https://github.com/jolars/panache/commit/55e3999730d4987bc37f369733ed0f420d9e6c40))
- **config:** disable `auto-identifiers` for `mdsvex` ([`21818ec`](https://github.com/jolars/panache/commit/21818ec918c55d8b38005e2cd279e844dd25891d))
- gate heading auto-ids on `auto_identifiers` ([`efd4ae0`](https://github.com/jolars/panache/commit/efd4ae053acdad06f0f559ffdff803fd77348bf8))
- **parser:** gate heading attrs on `header_attributes` ([`1291394`](https://github.com/jolars/panache/commit/1291394ee4edce57b65766119eacd4afd9e509c2))
- **formatter:** stop trimming heading content hashes ([`cee2dbf`](https://github.com/jolars/panache/commit/cee2dbfe3efa3a240b838aa5dbd4e1f2dba3d1d6))
- **parser:** read heading attrs after `#` run ([`52147de`](https://github.com/jolars/panache/commit/52147de9874eea75020ebcfd8cbbf5c301745731))
- **parser:** enable `escaped_line_breaks` for `gfm` ([`6a9c0f6`](https://github.com/jolars/panache/commit/6a9c0f6cd29579158b5c4e429167f393f183df09))
- **parser:** keep an escaped space out of the attribute gap ([`241310e`](https://github.com/jolars/panache/commit/241310ec9355c4f5ea058f66441015881730e6e7))
- **parser:** fold whitespace into a backslash line break ([`eaf42a0`](https://github.com/jolars/panache/commit/eaf42a00e77fe3bfda14a01e1568605f5b9c2785))
- **parser:** read a heading's trailing `\` as a line break ([`3ba1faf`](https://github.com/jolars/panache/commit/3ba1faf1624453560778175341ce6ae9e44f5c27))
- **parser:** keep trailing `\` literal in CommonMark ([`cab28d3`](https://github.com/jolars/panache/commit/cab28d3a857eb7a85640dc264a95c2c5ab8f9be9))
- **formatter:** drop trailing whitespace under `wrap = preserve` ([`d3fdd9f`](https://github.com/jolars/panache/commit/d3fdd9fc1e259112462709cbad91e3135010eb63)), closes [#496](https://github.com/jolars/panache/issues/496)

### Performance Improvements
- **lsp:** publish diagnostics with one line index ([`7b1bb0d`](https://github.com/jolars/panache/commit/7b1bb0da91e60d0c1339df3a8e9503afdfad4e3b))
- **lsp:** serve one line index to both phases ([`86bea8f`](https://github.com/jolars/panache/commit/86bea8f1a355fdb3e556f2cebc16652766a02bc0))
- **lsp:** reuse the write phase's line index ([`56beaf5`](https://github.com/jolars/panache/commit/56beaf522bc31607738749f5796f68095ce94f7e))
- **parser:** promote the region tier ahead of the windows ([`1868fb0`](https://github.com/jolars/panache/commit/1868fb0509ffdeecc713349cabff0bb297e691a9))
- **bench:** measure the region tier and calibrate its floors ([`9e47933`](https://github.com/jolars/panache/commit/9e479338bd97963244ae149d7548af713e204487))
- **bench:** calibrate the token tier's floors from a measured gate ([`b5dd291`](https://github.com/jolars/panache/commit/b5dd29149ea5ae65f851f000c4215a3eb9fbf643))
- **bench:** measure the token tier, and keep the cutoff pair honest ([`6bedeb3`](https://github.com/jolars/panache/commit/6bedeb3e61abf377a02caac725472e0e0c6964bd))
- **lsp:** splice once through one index per `didChange` ([`4a3588f`](https://github.com/jolars/panache/commit/4a3588ffaec0757dfc32d6e2b9aa381be5d0abe7))
- **lsp:** index lines over the text instead of a wide-char table ([`0c82fa0`](https://github.com/jolars/panache/commit/0c82fa0ec27b491c87694b045628cd21fbd42b6a))
- **salsa:** skip writes that store what is already there ([`f44edd9`](https://github.com/jolars/panache/commit/f44edd9f5e65a31424febad6ff4b34c141581d5e))
- **lsp:** stop resolving config on every keystroke ([`fea6d54`](https://github.com/jolars/panache/commit/fea6d544632c3e4fe9bebe41d176fc2aa96bcacc))

### Dependencies
- updated crates/panache-formatter to v0.21.1
- updated crates/panache-parser to v0.27.0

## [3.4.0](https://github.com/jolars/panache/compare/v3.3.0...v3.4.0) (2026-08-14)

This update add a compatibility layer for Pandoc 3.10. Panache now parses Pandoc
markdown at this version by default. Otherwise, this is overwhelmingly a bug
fix release, which addresses a large number of edge cases in the parser and formatter.

### Features
- **parser:** add pandoc 3.10 compat target ([`81a955b`](https://github.com/jolars/panache/commit/81a955b10a7c3e96dca165dec8731ad371bf3a7a))
- **parser:** tag container prefix as `LINE_PREFIX` ([`1d4ac7c`](https://github.com/jolars/panache/commit/1d4ac7c1720dd51328917b6747f84628d8637bcd))
- **linter:** add `table-column-count` ([`9ce65ee`](https://github.com/jolars/panache/commit/9ce65ee3465d8a03420d82d9cbc399d5b774f00e))

### Bug Fixes
- **parser:** keep indent on a nested term line ([`b928aff`](https://github.com/jolars/panache/commit/b928affb049d16063bbe0c33b9270d1fd43340b5)), closes [#499](https://github.com/jolars/panache/issues/499)
- **formatter:** strip source container indent from code ([`b6304a5`](https://github.com/jolars/panache/commit/b6304a52959b12fa5bab958d626c66b14c395fc8)), closes [#498](https://github.com/jolars/panache/issues/498)
- **parser:** open every quote marker on a list marker line ([`db197f3`](https://github.com/jolars/panache/commit/db197f3e357055c01682bbd931a3a25eec888795))
- **parser:** lift marker-line table in quoted item ([`ab1d0b2`](https://github.com/jolars/panache/commit/ab1d0b29b1b876dab52997e88a5b38128283f6a3))
- **parser:** keep a blank line's newline out of the prefix ([`58f3e20`](https://github.com/jolars/panache/commit/58f3e20f6aff489628fb9946c1d90fc8ffa8eb2c))
- **parser:** emit sibling item for drifted markers ([`74abcd5`](https://github.com/jolars/panache/commit/74abcd5773089159d4530fbca037d8dc19720aa3))
- **formatter:** collapse pipe-table cell whitespace ([`69c5282`](https://github.com/jolars/panache/commit/69c52825edeeb3a7fabfed0332d1ef53741b6d1b))
- **formatter:** collapse simple-table cell whitespace ([`840562c`](https://github.com/jolars/panache/commit/840562c6a3d9fe50bea4fb3cc52952b91da04d47))
- **parser:** split row bands at hybrid sep lines ([`712fee3`](https://github.com/jolars/panache/commit/712fee3fd3fc2fca3c3323fe66d10dd4e9ab1297))
- **formatter:** align simple tables like pandoc ([`488fa81`](https://github.com/jolars/panache/commit/488fa810f3dfa8c6bf751fe0f094c3b41f2b451c))
- **parser:** align nested definition body frames ([`bb1ead7`](https://github.com/jolars/panache/commit/bb1ead7cc661d75b5774a50f0b82fba8d3d0af32))
- **parser:** reject blank line under multiline opener ([`c8a8688`](https://github.com/jolars/panache/commit/c8a8688ca9d2189525e86123a0a8c8ba72a56d5f))
- **parser:** open multiline table on spaced border ([`f895545`](https://github.com/jolars/panache/commit/f895545f84f02656836e6f610e1273b4cccbc1d7))
- **parser:** nest ordered marker at content column ([`0f50724`](https://github.com/jolars/panache/commit/0f507241a08fbb117d87e2014d4978a6c1cdcadc))
- **formatter:** keep literal `>` in quoted list items ([`d16000d`](https://github.com/jolars/panache/commit/d16000d4cdfc69f07668d7c58c81163e5ab562ee))
- **formatter:** stop quote depth at list item ([`54a6059`](https://github.com/jolars/panache/commit/54a6059cc58c9ed090c3603e9de74d0207bdaba8))
- **formatter:** keep nested list indent in quotes ([`d16845e`](https://github.com/jolars/panache/commit/d16845ef2d10d49b0627ca720ece4b2add1afc3b))
- **parser:** widen list-start fence to nested bands ([`f26180d`](https://github.com/jolars/panache/commit/f26180d691cd7b2bb0a8f9a0ddd7feabaa764ff8))
- **parser:** apply table footer rule at run ends ([`89bc3cd`](https://github.com/jolars/panache/commit/89bc3cdb7403fea2fcd53ae06a7abd8dfc1c0e9e))
- **parser:** open blocks on non-bare note marker lines ([`75a5637`](https://github.com/jolars/panache/commit/75a5637125f5d7ec7f3de76d5685cb13fd0dc640))
- **parser:** keep rowspan grids whole in containers ([`2e5ac3b`](https://github.com/jolars/panache/commit/2e5ac3b1f5aec13e97b7a7d26358ee0f54a57124))
- **parser:** lift ATX and HTML in quoted items ([`72101b8`](https://github.com/jolars/panache/commit/72101b858ca9dc1289b439f2fe6379e91ce97d79))
- **linter:** dedent code sent to external linters ([`9e374a6`](https://github.com/jolars/panache/commit/9e374a6811a89133c7cb8cb00c8b888e15169395))
- **formatter:** dedent table verbatim fallbacks ([`a5a026d`](https://github.com/jolars/panache/commit/a5a026da5b857e5c81f533e251f53d368374966c))
- **formatter:** lay out grid tables on dedented lines ([`ba20f86`](https://github.com/jolars/panache/commit/ba20f8605f6e942d3f5896cb2508646dd744a1bf))
- **parser:** lift a quoted item's marker-line table ([`f4cf348`](https://github.com/jolars/panache/commit/f4cf3481b0ae13c8a0a69fff6cfb03cd57fa56b0))
- **parser:** take pipe table columns from the delimiter row ([`d194da2`](https://github.com/jolars/panache/commit/d194da21162ba97d4a98fec598e69a6d4f097849))
- **parser:** let a marker-shaped delimiter row finish its table ([`6f4787e`](https://github.com/jolars/panache/commit/6f4787e92ed8c6dcaebd7c7a7725c382bb61da8d))
- **parser:** bound pipe table rows at `nonindentSpaces` ([`a7c3e9b`](https://github.com/jolars/panache/commit/a7c3e9b3e28c33e6110111e83591acfbe5b5d8dc))
- **parser:** open a container body with a pipe table ([`0e11028`](https://github.com/jolars/panache/commit/0e11028bde7eb5ce82ca0c0fcfa3f32a56e079d7))
- **parser:** match pandoc's `alignType` in the projector ([`1c81dfd`](https://github.com/jolars/panache/commit/1c81dfd2daaa36f936663beaed12d9a6e5385872))
- **formatter:** measure table columns past quote prefix ([`2b9f223`](https://github.com/jolars/panache/commit/2b9f223f39b6e5c5e3049d4700165b21c923bef1))
- **formatter:** keep unhandled blocks inside the blockquote ([`82041d5`](https://github.com/jolars/panache/commit/82041d52ef586f45b45d5a8e4ba3e93093fda136))
- **parser:** stop `ListAdvance` eating content bytes ([`036d786`](https://github.com/jolars/panache/commit/036d786396544bc480e93342b2249c29c620bad2))
- **parser:** keep non-interrupting HTML in definition PLAIN ([`c1beb1b`](https://github.com/jolars/panache/commit/c1beb1b8749dcdfd0509892a1b57d78833e5fcae))
- **parser:** break lazy quote text at html blocks ([`97c47df`](https://github.com/jolars/panache/commit/97c47df34d367cd8558deac172a0ec69686cde79))
- **parser:** align the backward caption scan with the seam ([`2842258`](https://github.com/jolars/panache/commit/284225890f8dbe497e6a9dd9347da68820adddc4))
- **parser:** accept table closers abutting a run terminator ([`690831e`](https://github.com/jolars/panache/commit/690831eddc1aef0aad955b0d4ef2a6fe7e71e284))
- **parser:** bound forward caption scans on the seam ([`09ce313`](https://github.com/jolars/panache/commit/09ce31341acb90364a86db4cd8cc3a148c79cc9b))
- **parser:** bound the multiline-table scan on the seam ([`9d706f5`](https://github.com/jolars/panache/commit/9d706f555fc16ed2c572af93d40f3cf86087ca69))
- **parser:** fence table scans at innermost div closers ([`7a93e49`](https://github.com/jolars/panache/commit/7a93e490feb6a268381df8bb92134bf9a7aed7f2))
- **parser:** bound pipe-table rows at container ends ([`d476f37`](https://github.com/jolars/panache/commit/d476f377721cd2539644e13f847faadeeaa3466f))
- **parser:** end container line runs at html closers ([`515dc91`](https://github.com/jolars/panache/commit/515dc91a673628fc70a34122cac57892dc76610e))
- **linter:** accept `references`-keyed CSL YAML files ([`881ea21`](https://github.com/jolars/panache/commit/881ea210f80354c18a5a5af7f7c82196ec29a198)), closes [#490](https://github.com/jolars/panache/issues/490)
- **parser:** end container line runs at new list starts ([`8e892b3`](https://github.com/jolars/panache/commit/8e892b3ba9511f95bc4c58b5f532e433c6478d9b))
- **parser:** end container line runs at note markers ([`a698fab`](https://github.com/jolars/panache/commit/a698fabbbfb48f1e7f94fd269fb73d4ee03fcb5e))
- **parser:** end table scans at div closers ([`f376148`](https://github.com/jolars/panache/commit/f3761480206901f8e2adfe7925a740c73d579668))
- **parser:** caption tables in footnote bodies ([`6244912`](https://github.com/jolars/panache/commit/6244912535b4c7721f004adc684a469c1298daab))
- **parser:** detect self-indented simple tables in list items ([`9987777`](https://github.com/jolars/panache/commit/99877772d65bc007deda29a269cb81b774c3fcbb))
- **formatter:** indent nested container tables ([`71d2df9`](https://github.com/jolars/panache/commit/71d2df955b18f5964d22a46b1e76b7d0034c10e2))
- **parser:** read definition markers behind a straddling tab ([`2035a69`](https://github.com/jolars/panache/commit/2035a6973da452c6f9148cc0af0e45b2a20f60e5))
- **parser:** bound caption probe to its container ([`b31f2d6`](https://github.com/jolars/panache/commit/b31f2d6e3d264e1c9a66d84b7da78c7a237fdfc0))
- **formatter:** guard definition markers in container bodies ([`8c1535d`](https://github.com/jolars/panache/commit/8c1535d2aa566ebda7d796a012d5fbd1adddd4df))
- **parser:** promote a term across a blank line ([`cf392b2`](https://github.com/jolars/panache/commit/cf392b2c5f0ee6dd5b7b6d13d3484a21af4592dd))
- **parser:** promote a one-line body to a term ([`952007e`](https://github.com/jolars/panache/commit/952007ecfff515f1ee111d68dc22900ca3c15f8e))
- **cli:** don't wait on stdin at an interactive terminal ([`c7170eb`](https://github.com/jolars/panache/commit/c7170ebca0ff1053a21816a2e110c23a2ea40e3a))
- **parser:** end a definition body block at a `:` marker ([`928af1a`](https://github.com/jolars/panache/commit/928af1a0c1f774995812c15069bcd09a166d0bc1))
- **parser:** end a list item block at a `:` marker ([`d2ed198`](https://github.com/jolars/panache/commit/d2ed1984203d5b8be1ba3fa033ef0b2607a3e4fb))
- **formatter:** drop over-broad citation reflow guard ([`531fb80`](https://github.com/jolars/panache/commit/531fb803841e8b9de334a0fe25e93814fc8b223e))
- **math:** keep `:=` glued as one relation ([`a65bb40`](https://github.com/jolars/panache/commit/a65bb4035a29a31d648f6d041763c60c53a5da47)), closes [#487](https://github.com/jolars/panache/issues/487)
- **parser:** open indented code below a closing fence ([`f7f5e34`](https://github.com/jolars/panache/commit/f7f5e34d07fbeec9d2d254672cce380ae4ced0c7)), closes [#471](https://github.com/jolars/panache/issues/471)
- **parser:** keep a fence's closer scan inside its own container ([`ed96588`](https://github.com/jolars/panache/commit/ed9658813dddbc0d8b8683e02ae2b497912097c1))
- **formatter:** join a lazy fence run into its code span ([`7081c0c`](https://github.com/jolars/panache/commit/7081c0cd75904b390738be5f5b87a8ce1fa33ce9)), closes [#485](https://github.com/jolars/panache/issues/485)
- **parser:** support `-` as `.unnumbered` shorthand ([`f8f6e67`](https://github.com/jolars/panache/commit/f8f6e67515c4b10a3a4de16c8a8d54d7b8325a47)), closes [#467](https://github.com/jolars/panache/issues/467)
- **parser:** keep the item separator out of a nested definition list ([`709c74f`](https://github.com/jolars/panache/commit/709c74fc58261aac1a8c542be4eedc520a94447c))
- **parser:** nest a definition list inside its list item ([`c143a96`](https://github.com/jolars/panache/commit/c143a96c9d2fd20292a6c663deca9c061e6aad14))
- **parser:** require a definition term to be a one-line block ([`9ff8596`](https://github.com/jolars/panache/commit/9ff85960fbdd8919e5c8f60acb4b76272ec88c91))
- **parser:** let a closed bare fence interrupt a para ([`6504857`](https://github.com/jolars/panache/commit/6504857ca528e3a3afdcaf8cec9539c1886bca97))
- **formatter:** keep blank after leading list-item block ([`3226741`](https://github.com/jolars/panache/commit/322674199284c19f3a7108b8afc9e2908a1baeab))
- **parser:** end fence closer scan at list item end ([`edf05b4`](https://github.com/jolars/panache/commit/edf05b4d1f34b05a41f4bdd2509a5cff40ecb4a0))
- **formatter:** expand code-span tabs from source column ([`ff7dafa`](https://github.com/jolars/panache/commit/ff7dafa924e80cc04e8b2c271151c0bbb7173e7d))
- **parser:** gobble list indent per container level ([`94a7eaf`](https://github.com/jolars/panache/commit/94a7eaf8567af8c73ff9a7ee4d2eb654f2503f0e))
- **parser:** fold lazy `>` into list-item text ([`0041501`](https://github.com/jolars/panache/commit/00415013a1d1dcb6e4e49a25ce2ad3580af10e30))
- **parser:** implement pandoc's `compactify` for lists ([`f015f78`](https://github.com/jolars/panache/commit/f015f782b1aee9d1a2ffb0554e40cb81fdaf5769))
- **parser:** require content after a task checkbox ([`4153014`](https://github.com/jolars/panache/commit/4153014477850f8810a52cd57c99d6dde4f2ac9a))
- **parser:** open a footnote def at a list item's column ([`1d0270d`](https://github.com/jolars/panache/commit/1d0270da87d9fcfd685da65ce361fa07861f5920))

### Performance Improvements
- **cli:** build snippets from a per-file index, not per finding ([`cc57864`](https://github.com/jolars/panache/commit/cc578646085927914860ca0841e3ae4ccf32a9a2))
- improve and harden incremental parser (#486) ([`70e5750`](https://github.com/jolars/panache/commit/70e5750dbab1034a08e3b08bc6114c1f1797f7ae))

### Dependencies
- updated crates/panache-formatter to v0.21.0
- updated crates/panache-parser to v0.26.0

## [3.3.0](https://github.com/jolars/panache/compare/v3.2.0...v3.3.0) (2026-08-07)

### Features
- **linter:** add `reversed-footnote-marker` rule ([`1487eca`](https://github.com/jolars/panache/commit/1487ecaea8ed15fd1d094f709505c059027f0e98)), closes [#460](https://github.com/jolars/panache/issues/460)
- **linter:** add `badness` external linter for LaTeX ([`86f9059`](https://github.com/jolars/panache/commit/86f9059561b32819c58278baca50e61fd4295a17))
- **cli:** suppress `format --check` diff under `--quiet` ([`688cd5f`](https://github.com/jolars/panache/commit/688cd5ff3a35b6d01fccbd30cc2bb2397c46a8cc))
- **parser:** decode entities in HTML attributes ([`88103d6`](https://github.com/jolars/panache/commit/88103d64871ad4767916546c529f5f38c8f72eda))

### Bug Fixes
- **parser:** gobble a footnote body's indent ([`6ec04f5`](https://github.com/jolars/panache/commit/6ec04f57851382e2c0c356a6dbac3c3598e8529d))
- **parser:** gobble a definition body's indent ([`f7cdf8a`](https://github.com/jolars/panache/commit/f7cdf8a21c45328c7801c2a247c9623760b47133))
- **parser:** expand a code span's tabs by source column ([`33a5e4a`](https://github.com/jolars/panache/commit/33a5e4a8d02d722e150c055f2454c81382a3fcd0))
- **parser:** gobble a list item's continuation indent ([`42429b0`](https://github.com/jolars/panache/commit/42429b0bb70df7b721b52496fd8bde50790f881b))
- **linter:** make `missing-bibliography-key` more precise ([`362d183`](https://github.com/jolars/panache/commit/362d18317e6a10129b35df7733595519106a0401))
- **parser:** keep an over-indented fence lazy ([`00f5f44`](https://github.com/jolars/panache/commit/00f5f441fb7a104e77b64602863e652c8c2e2e73))
- strip a fenced block's own indent from its payload ([`290e3ab`](https://github.com/jolars/panache/commit/290e3abb1f04dbad29451c3abe70aa6a6f8738e0))
- **formatter:** drop a quoted fence's container indent ([`a7d4d4c`](https://github.com/jolars/panache/commit/a7d4d4c490d1d79a7772134a0ea3273855daaef6))
- **parser:** open a lazy fence in a quoted list item ([`ee3167c`](https://github.com/jolars/panache/commit/ee3167ceb37acc3631acc9d723ef45f3482ed740))
- **parser:** strip container prefix from code payloads ([`e31f0b9`](https://github.com/jolars/panache/commit/e31f0b9489619d24783ddb4642d7c6f79bafe084))
- **parser:** loosen a list on a para-breaking block ([`fc14e4f`](https://github.com/jolars/panache/commit/fc14e4f826da2d5d22a582f7f66c484e7042eeaf))
- **parser:** gobble every lazy line in a blockquote ([`354eafe`](https://github.com/jolars/panache/commit/354eafe33086cc0a101e89b085b5760cb999767c))
- **parser:** open a line block on a list-marker line ([`5f55d89`](https://github.com/jolars/panache/commit/5f55d89ab91d29ebfa41a9facf6fb469ed05e1ed))
- **parser:** fold an indented line-block marker ([`e564273`](https://github.com/jolars/panache/commit/e56427397b26ff6d67def2fca15d7b6629b278c6))
- **parser:** gate the setext-after-setext escape ([`729098f`](https://github.com/jolars/panache/commit/729098f4c0a2055560e4a0df39ac2a4f6dbcd098))
- **parser:** fold a lazy line into its blockquote ([`03d1339`](https://github.com/jolars/panache/commit/03d13398d0ead663bad983b7e02ef6e8e6d38575))
- **parser:** fold a lazy line into its line block ([`7d732b9`](https://github.com/jolars/panache/commit/7d732b91ab4cecb48d6868edb73d78c0b7b6bf5c))
- **formatter:** keep a line block inside its blockquote ([`8bdf53c`](https://github.com/jolars/panache/commit/8bdf53cbed1f296c3e978cbfeb87903facb5b560))
- **formatter:** indent a line block inside a list item ([`35db18a`](https://github.com/jolars/panache/commit/35db18a5e8e2d135355355524057b2cd0e2ed1cc))
- **parser:** keep a quoted definition list intact ([`b361fe0`](https://github.com/jolars/panache/commit/b361fe04a4377ea0c1f5861e687d735e8b3aa82e))
- **parser:** accept a pipe table with no body rows ([`070f20a`](https://github.com/jolars/panache/commit/070f20a5981bcea6689ac7d02a3f37533d70f717))
- **parser:** cap blockquote depth by registry rank ([`fcc0f9f`](https://github.com/jolars/panache/commit/fcc0f9f4ca87d8b277654eb0f3c30f2109aee9e4))
- **parser:** apply the setext same-container rule to pandoc ([`489510e`](https://github.com/jolars/panache/commit/489510e4059922aa234e04df20a3beee1af5ad30))
- **parser:** count underline markers on the raw line ([`7f9e9c3`](https://github.com/jolars/panache/commit/7f9e9c3a91b25af5b3e04d342aeb1e0e4bfafca1))
- **parser:** let the registry's verdict outrank `>` count ([`5d97a32`](https://github.com/jolars/panache/commit/5d97a32b2fc4f1d2e172fded2e0ee1dfa3d9a8a0))
- **parser:** keep div opener whitespace before label ([`864cc90`](https://github.com/jolars/panache/commit/864cc903e6625b48e93f5e8e693596b3540dfa3f))
- **parser:** stop dropping surplus display-math dollars ([`33b6404`](https://github.com/jolars/panache/commit/33b64047b5e39f53f46602942234c61e36d95ec3))
- **parser:** keep `:::` openers from interrupting list items ([`37d95e1`](https://github.com/jolars/panache/commit/37d95e1106bcde0f6e20588f167bec6268f7128f))
- **parser:** match line-block peek to emitted prefix ([`f7d50ee`](https://github.com/jolars/panache/commit/f7d50eeb7b2889072e2b0fa2a5e793457353c768))
- **parser:** emit blockquote setext from stripped lines ([`985aba2`](https://github.com/jolars/panache/commit/985aba26f812dbb2a75a4d1129a1a5ca13b2d79b))
- **parser:** let setext claim a quoted line at top level ([`c60043c`](https://github.com/jolars/panache/commit/c60043cb290958c9d7c7a2bd0dd6a2826f4cb024))
- **parser:** keep refdefs from interrupting list items ([`6f36287`](https://github.com/jolars/panache/commit/6f3628743614dfdbbb078e2161284c21c18ca469))

### Dependencies
- updated crates/panache-formatter to v0.20.5
- updated crates/panache-parser to v0.25.0

## [3.2.0](https://github.com/jolars/panache/compare/v3.1.0...v3.2.0) (2026-08-05)

### Features
- **linter:** add `footnote-swallowed-by-bracket` rule ([`9b3014a`](https://github.com/jolars/panache/commit/9b3014afbb0032d5f78f35121c4bf4879f73251d)), closes [#455](https://github.com/jolars/panache/issues/455)
- **linter:** add `unsupported-metadata-key` rule ([`8056ffe`](https://github.com/jolars/panache/commit/8056ffe28cc165df52a9f29d62e75586f8a5f9c0))
- **linter:** add `footnote-after-image` rule ([`a30e9ac`](https://github.com/jolars/panache/commit/a30e9ac94a65620877173037883ba7f30faec8b1)), closes [#456](https://github.com/jolars/panache/issues/456)
- **linter:** add `swallowed-list-marker` rule ([`2d9b260`](https://github.com/jolars/panache/commit/2d9b26090c64f69e28af35e75f75f0c152d78196)), closes [#457](https://github.com/jolars/panache/issues/457)
- **linter:** add `arity` and `fatou` external linters ([`8295ac3`](https://github.com/jolars/panache/commit/8295ac3cc30aaecb53affb0860c655bd8730f9ad))

### Bug Fixes
- **cli:** don't panic on overlapping lint fixes ([`e5da643`](https://github.com/jolars/panache/commit/e5da64356e37859c9ad47e507b00c5923d2d54f8))
- **installer:** detect libc/glib in installation script ([`934db6a`](https://github.com/jolars/panache/commit/934db6af2b561058d84e247bcec20f514552800b))
- **parser:** reword the empty YAML key diagnostic ([`73cc983`](https://github.com/jolars/panache/commit/73cc983be4d105b4e270e8d8e8db2bb595049bb8))
- **parser:** promote figures in list items and definitions ([`05a6358`](https://github.com/jolars/panache/commit/05a63584682ae6dee6319610b589ffb2e5780b33))
- **parser:** promote figures only at paragraph close ([`70d8cbe`](https://github.com/jolars/panache/commit/70d8cbe7ded58ff66f99f8b96955aad25e3edf0b))
- **npm:** fall back to musl when glibc build fails ([`bcab702`](https://github.com/jolars/panache/commit/bcab7020f1ca2281bfd88c9660b7ad188a6ad782))
- **parser:** stop reading `^[note][`/`(` as a footnote ([`e69e8c7`](https://github.com/jolars/panache/commit/e69e8c7172f7cf5b4996a80ea75d39477ba4c4b2)), refs [#455](https://github.com/jolars/panache/issues/455)

### Dependencies
- updated crates/panache-formatter to v0.20.4
- updated crates/panache-parser to v0.24.0

## [3.1.0](https://github.com/jolars/panache/compare/v3.0.2...v3.1.0) (2026-08-03)

### Features
- **parser:** recognize bare `:` definition marker ([`cfa9eec`](https://github.com/jolars/panache/commit/cfa9eec19c010a810e906424040736067d036192))
- **lsp:** pull settings via workspace/configuration ([`a40ed7f`](https://github.com/jolars/panache/commit/a40ed7fba0604967be92ae1a1f36bcb71f96e956))
- **linter:** add `unspaced-citation` rule ([`b36baed`](https://github.com/jolars/panache/commit/b36baedc4902c55f7bbfce151a3e0dcfde422c0e)), closes [#448](https://github.com/jolars/panache/issues/448)
- **linter:** warn on duplicate and unused YAML anchors ([`d234921`](https://github.com/jolars/panache/commit/d2349212289ef8129798e59e2dc710a3d75cb245)), closes [#385](https://github.com/jolars/panache/issues/385)
- **parser:** reject undeclared YAML alias ([`4dbdfe6`](https://github.com/jolars/panache/commit/4dbdfe6e6aa2f3f298221c2f4e3f19772608cf33))
- **parser:** lift unclosed `<div>` as list-item body ([`4801192`](https://github.com/jolars/panache/commit/48011921ad9ec24041a9f647f7ecfaa086e4b8d4))
- **parser:** lift unclosed `<div>` on later content-body line ([`151515d`](https://github.com/jolars/panache/commit/151515da464940007eb32a66055b3340ad9319a4))

### Bug Fixes
- **formatter:** preserve inline code-span whitespace ([`eea7b2e`](https://github.com/jolars/panache/commit/eea7b2ecfdff0fe0c178a757ff0cf0dab2819495))
- **formatter:** keep blockquote definitions prefixed ([`1110029`](https://github.com/jolars/panache/commit/1110029153ecb21f90bc14a51350e9b9809948cf))
- **parser:** require a term before a definition marker ([`cc8a4fc`](https://github.com/jolars/panache/commit/cc8a4fc4b71eab6cd11a5760d66102ef6a6579cf))
- **formatter:** tidy bare-marker definition body ([`0ca8a0c`](https://github.com/jolars/panache/commit/0ca8a0ca12c0b17a38a05704a64e6e85eb5dcf9f))
- **parser:** keep def-list para open across `>` line ([`cbb55c4`](https://github.com/jolars/panache/commit/cbb55c41021e289438e475b47751740c79d05a6c))
- **lsp:** key project symbol aggregate on raw path ([`5e18853`](https://github.com/jolars/panache/commit/5e1885318c7502d7bf531126f9207a0829499776))
- **formatter:** keep display math inline in table cells ([`32f45b3`](https://github.com/jolars/panache/commit/32f45b34e4c9ff28d313a8b359b8805e65559713)), closes [#449](https://github.com/jolars/panache/issues/449)
- **linter:** scope cross-doc label duplicates per render target ([`20c7335`](https://github.com/jolars/panache/commit/20c733528c8ef64805ff895450a9fe8db21f8e84))
- **parser:** suppress bare `@key` after emphasis closer ([`d6a3f87`](https://github.com/jolars/panache/commit/d6a3f8702e926769452bdd340616b3ed7f78bd15))
- **parser:** lift bq-nested def later-line HTML block ([`d4549fd`](https://github.com/jolars/panache/commit/d4549fd3ae66f52723df30e3a5772b97fd2f6cbb))
- **parser:** don't retag `HTML_BLOCK_DIV` in bq content body ([`34d9a4a`](https://github.com/jolars/panache/commit/34d9a4aa75ccfdcc2a31328c6e28f69b7fe2a344))
- **parser:** don't close top-level div on indented fence ([`3a603e1`](https://github.com/jolars/panache/commit/3a603e1870c48d7305cf279faaaa49e7edc27bb3))
- **linter:** resolve cross-file refs via project aggregate ([`164e9aa`](https://github.com/jolars/panache/commit/164e9aaf3a91047cce8bf63c1f3aa2033ea879e0))
- **cli:** report include-partial diagnostics once ([`f516fac`](https://github.com/jolars/panache/commit/f516facf9e1baa5e87c143448661050bc933e502))
- **linter:** stop flagging inline references as duplicates ([`7a0f202`](https://github.com/jolars/panache/commit/7a0f2020f76261a0a0c4909258b9e1741c2c0dff))
- **parser:** don't cite bare `@key` after a word char ([`291efec`](https://github.com/jolars/panache/commit/291efec5d4d3a6f571e7e69f36181dd9ba3319aa))

### Performance Improvements
- **cli:** compute project graph once per project ([`b8784bf`](https://github.com/jolars/panache/commit/b8784bf278e401d36cbeef20e66a1cf47b0062d1))
- **linter:** reuse memoized symbol index across lint rules ([`30c7000`](https://github.com/jolars/panache/commit/30c70008fd2403be661041f26cdca97040e1dffc))
- **lsp:** memoize `heading_outline` per top-level block ([`a3f135a`](https://github.com/jolars/panache/commit/a3f135a0b389a791abb0eb51b730586fb5ad4bf9))
- **lsp:** memoize `symbol_usage_index` per top-level block ([`ba748e2`](https://github.com/jolars/panache/commit/ba748e248023797f21a5b10a1d7c7d471f7e7e57))
- **lsp:** make VFS reads near-lock-free via copy-on-write ([`a1cadb8`](https://github.com/jolars/panache/commit/a1cadb85c3667062cd1a4978a1202f1f19894848))
- **lsp:** cache a salsa `LineIndex` for position conversion ([`d1e4b27`](https://github.com/jolars/panache/commit/d1e4b27064142a559c983bd4ac6a824536b71bd1))

### Dependencies
- updated crates/panache-formatter to v0.20.3
- updated crates/panache-parser to v0.23.0

## [3.0.2](https://github.com/jolars/panache/compare/v3.0.1...v3.0.2) (2026-07-28)

### Bug Fixes
- **cli:** scope deprecation quoting to `--check` ([`16742ee`](https://github.com/jolars/panache/commit/16742eeb863cee5383c2554e608965d61bf53103)), closes [#443](https://github.com/jolars/panache/issues/443)
- **cli:** discover ancestor `panache.toml` for relative targets ([`3947284`](https://github.com/jolars/panache/commit/394728481ce30bbdfe34c937b39c4e441a1428be)), fixes [#441](https://github.com/jolars/panache/issues/441)
- stabilize divs and code blocks in list items ([`3c47658`](https://github.com/jolars/panache/commit/3c476588af1cbdcf1e9f002a5dc904373fbc800e)), closes [#439](https://github.com/jolars/panache/issues/439)
- **parser:** inline-parse single-column multiline table cells ([`f69d2bb`](https://github.com/jolars/panache/commit/f69d2bbc7847a15f67c1b5322f9d529962fe0521)), closes [#438](https://github.com/jolars/panache/issues/438)

### Dependencies
- updated crates/panache-formatter to v0.20.2
- updated crates/panache-parser to v0.22.2

## [3.0.1](https://github.com/jolars/panache/compare/v3.0.0...v3.0.1) (2026-07-25)

### Bug Fixes
- **parser:** emit simple table closer as separator ([`0db2620`](https://github.com/jolars/panache/commit/0db2620eb1e34ac86c7e2c0eae070f4d9f39be30))
- **parser:** require closer for headerless simple tables ([`83dd8c5`](https://github.com/jolars/panache/commit/83dd8c526325cab3a33caba9da6a01b3a16ad330))
- **parser:** accept 2-dash multiline table borders ([`9be4e59`](https://github.com/jolars/panache/commit/9be4e597c4d45b4ccfc62e79e7df1852d8472d37))
- **parser:** detect headerless single-column multiline tables ([`a573220`](https://github.com/jolars/panache/commit/a57322065d8ff3b26bde55c990f728a56a42aab7))
- **formatter:** guard heading markers in reflow wrap ([`ad8b1a0`](https://github.com/jolars/panache/commit/ad8b1a01278510188faeff0e14e9d8b77b030a91))
- **parser:** track display math inside list items ([`6708303`](https://github.com/jolars/panache/commit/67083031fa8f89429510ae5164b22c9ffc769152))
- **parser:** skip link destinations in citation scan ([`46d2201`](https://github.com/jolars/panache/commit/46d220132e53a52dd164b291f360f9e979a765c9))
- **parser:** track bracket display math across lines ([`cb6b70b`](https://github.com/jolars/panache/commit/cb6b70b55c25036415e29dfc4ab27c8e8c2c3f98)), closes [#437](https://github.com/jolars/panache/issues/437)
- **parser:** reject simple tables with only a closer ([`b926900`](https://github.com/jolars/panache/commit/b9269008989d63edc3b406d587252c710f43a5e8))
- **deps:** resolve npm security alerts in VS Code extension ([`2f99759`](https://github.com/jolars/panache/commit/2f9975910fae13cf64c5ff65d358d9682bf3a8d0))

### Dependencies
- updated crates/panache-formatter to v0.20.1
- updated crates/panache-parser to v0.22.1

## [3.0.0](https://github.com/jolars/panache/compare/v2.61.0...v3.0.0) (2026-07-20)

This is a major release with breaking changes. Most importantly, `snake_case`
style configurations keys, which have been deprecated since a few months back,
are now removed. Please update your configuration files to use `kebab-case`
keys instead. It also brings a breaking change to the linter, which now exits
non-zero on lint violations. The `--check` CLI flag no longer has any effect on
`panache lint` and has been removed.

Other than that, this release brings major performance improvements to the
language server, a new style configuration for horizontal rules (`horizontal-rule-style`)
and a number of bug fixes.

### Breaking changes
- remove long-deprecated config, CLI, and API surface ([`6af736d`](https://github.com/jolars/panache/commit/6af736d8ab38ecebfaa62d40fbfbe83a2a300adf))
- **cli:** exit non-zero on lint violations by default ([`f31317a`](https://github.com/jolars/panache/commit/f31317a45147c6cb2982e328f38d59d1d74440d7))

### Features
- **linter:** add `citation-nonbreaking-space` rule ([`6f8fb28`](https://github.com/jolars/panache/commit/6f8fb28fb4f49384295a10cea9ae807debcc89d9))
- **formatter:** add `horizontal-rule-style` format option ([`e2b0abe`](https://github.com/jolars/panache/commit/e2b0abe51cfe62514defa4c476ca4be175ba216b)), closes [#417](https://github.com/jolars/panache/issues/417)
- remove long-deprecated config, CLI, and API surface ([`6af736d`](https://github.com/jolars/panache/commit/6af736d8ab38ecebfaa62d40fbfbe83a2a300adf))
- **cli:** exit non-zero on lint violations by default ([`f31317a`](https://github.com/jolars/panache/commit/f31317a45147c6cb2982e328f38d59d1d74440d7))
- **parser:** lift later-line HTML block in def/footnote body ([`21d448a`](https://github.com/jolars/panache/commit/21d448a3972261d6ec8472a0ccc74cd37f75688b))
- **parser:** fuse comment trailing softbreak in def body ([`1a2c8b9`](https://github.com/jolars/panache/commit/1a2c8b9728dae63989d7eddc3b348b85f8ae1f71))
- **parser:** lift HTML block on footnote marker line ([`cab5f61`](https://github.com/jolars/panache/commit/cab5f6125e51c22a07d7cfe3768885f3d4299b45))
- **parser:** dispatch HTML block on definition marker line ([`8eb6f6a`](https://github.com/jolars/panache/commit/8eb6f6a4657e807df5da154f169b50dbe9d4beb0))
- **parser:** fuse comment softbreak in blockquote ([`8a29570`](https://github.com/jolars/panache/commit/8a295706c62421157c59ea4282e49a2c15c4660b))
- **parser:** fuse comment softbreak in fenced div ([`baccde0`](https://github.com/jolars/panache/commit/baccde0247c1344c49a97c809c26f4a067a8728c))

### Bug Fixes
- adapt to salsa 0.28 and lsp-server 0.10 APIs ([`54bd3ae`](https://github.com/jolars/panache/commit/54bd3ae83051a86850114ffc35aab179ed8a673f))
- **formatter:** keep space after crossref in footnote ([`bfa9da0`](https://github.com/jolars/panache/commit/bfa9da007ac7c43ac8480abeee0ed28af6fffed7)), closes [#430](https://github.com/jolars/panache/issues/430)
- **parser:** let blocks end reduced-marker lazy lines ([`edd18ee`](https://github.com/jolars/panache/commit/edd18eeeac33f2dcfd5d443192d387e6d3e27231)), closes [#429](https://github.com/jolars/panache/issues/429)
- **parser:** let ATX heading end a lazy blockquote line ([`71f46a4`](https://github.com/jolars/panache/commit/71f46a4bd8d971ec9d73d09d8bbcb220827d7779)), closes [#428](https://github.com/jolars/panache/issues/428)
- **parser:** detect headerless single-column simple tables ([`0de4afc`](https://github.com/jolars/panache/commit/0de4afcbe0ecb23b1d5581078b2107dafa7a9a7b))
- **parser:** gate YAML metadata on top-level mapping ([`8f135bc`](https://github.com/jolars/panache/commit/8f135bc760e0961f89d8b6d7735e1f4526005ae0))
- **parser:** restrict mid-document YAML to pandoc dialect ([`53fabd9`](https://github.com/jolars/panache/commit/53fabd92e163272212fc9387bd82fc6e54b886aa))
- **formatter:** blank line between trailing rule and div fence ([`1abf3f8`](https://github.com/jolars/panache/commit/1abf3f8f35d58e5ccfafe66e0b88b7ca003f6e71))
- **formatter:** indent headings in list items ([`7690f1d`](https://github.com/jolars/panache/commit/7690f1ddf36be642eeeffe04952379e597524504))
- **formatter:** indent horizontal rules in list items ([`2033e2b`](https://github.com/jolars/panache/commit/2033e2b98256e5d8892fa8ff4b218f069570b65b))
- **config:** add migration hints for removed 3.0 keys ([`aa35d17`](https://github.com/jolars/panache/commit/aa35d17cfad01a856c8e77af16bdeb88015c77b0))
- **parser:** lift multi-line `<div>` body on definition marker line ([`9a78ab8`](https://github.com/jolars/panache/commit/9a78ab893532143cbefd69c74042b01d01241eb6))
- **lsp:** report server name and version at initialize ([`79fe479`](https://github.com/jolars/panache/commit/79fe4798ac62cfe985bbffcf7b639129d9b9b64a))
- **lsp:** drop global state before joining IO threads ([`df57721`](https://github.com/jolars/panache/commit/df57721e038576eb3ac577e44dbc0e60808e4334))
- **formatter:** match `[formatters]` keys by language alias ([`08c39bc`](https://github.com/jolars/panache/commit/08c39bced6f90745dbfe47bd507020afe941bce6))
- **formatter:** collapse newline inside inline math ([`28266ed`](https://github.com/jolars/panache/commit/28266ed461bc4e551224aa985f40f47cbf3ebd36))
- **formatter:** anchor LHS binary math breaks flush ([`a4a86ec`](https://github.com/jolars/panache/commit/a4a86ec454a7bb564ab6bbfec9c182778b5a433e))
- **lsp:** serve pull diagnostics off the event loop ([`b60c779`](https://github.com/jolars/panache/commit/b60c779274b17d78e4443fd801b28a52fb658a48))
- **parser:** preserve order for interrupting ATX headings ([`6620829`](https://github.com/jolars/panache/commit/662082943cd049aba7427d20975a383abe929839))
- **parser:** keep setext from interrupting a paragraph ([`a1b9fa1`](https://github.com/jolars/panache/commit/a1b9fa1ff82c5f0d4f953413a08eaa3b12695e68))
- **parser:** detect rules and headings in nested list items ([`4de51b7`](https://github.com/jolars/panache/commit/4de51b78a4ae7235c6307383f870518e42862e0f))

### Performance Improvements
- **lsp:** share one `FileConfig` per config value ([`16ae29b`](https://github.com/jolars/panache/commit/16ae29b5bcb7c02c4dc14874340875670f704302))

### Dependencies
- updated crates/panache-formatter to v0.20.0
- updated crates/panache-parser to v0.22.0

## [2.61.0](https://github.com/jolars/panache/compare/v2.60.0...v2.61.0) (2026-07-04)

### Features
- **parser:** fuse comment/PI trailing softbreak lines ([`3fa513c`](https://github.com/jolars/panache/commit/3fa513ce3dc2fd72abb1a2ca739d876393467505))
- **parser:** lift `<div>` inter-tag text to sibling blocks ([`5f04265`](https://github.com/jolars/panache/commit/5f04265dfb5a77e56fe9f448f159261297b9f80d))
- **parser:** lift fenced div swallowing html `</div>` ([`7b11daf`](https://github.com/jolars/panache/commit/7b11daf64a0fabb6fd4774006971aef387a9c259))
- **parser:** split same-line matched-pair inter-tag HTML ([`119014c`](https://github.com/jolars/panache/commit/119014c7f9f90a3d38d36c37562d37f4bfd1dd29))
- **parser:** classify void strict-block HTML tags ([`fcfea15`](https://github.com/jolars/panache/commit/fcfea15ce69d9a44fe2dcc0f18b29a86e2a7b3fc))
- **parser:** split blockquote standalone HTML tags ([`b29d46c`](https://github.com/jolars/panache/commit/b29d46c032c430bbc8e5ad561df209ffea00262c))
- **parser:** lift blockquote open-only HTML body ([`e3b93a5`](https://github.com/jolars/panache/commit/e3b93a50453174cc5a6ba855d673c680b4823f57))
- **config:** add `fatou` formatter preset ([`8d70ee0`](https://github.com/jolars/panache/commit/8d70ee0aaeedf0c0edfa623ac02df2adc225f898))
- **parser:** flag unbalanced `\left`/`\right` in math ([`73750c9`](https://github.com/jolars/panache/commit/73750c9b854e8899fcd2b7180c21f9b2eb7af892))
- **parser:** lift open-only HTML block bodies ([`7a831ff`](https://github.com/jolars/panache/commit/7a831ff881c995cc9dfa57fb2aa6650699c431d8))

### Bug Fixes
- **formatter:** route non-reflowable math verbatim ([`bd577dc`](https://github.com/jolars/panache/commit/bd577dcd7884428b83ea9034a048863c97368c28))
- **linter:** match reference labels on raw source text ([`cb7ae6d`](https://github.com/jolars/panache/commit/cb7ae6d006d62d439f3df0e431186858d355c2f2))
- **parser:** map simple-table columns by display width ([`c2f1b14`](https://github.com/jolars/panache/commit/c2f1b141894cf66c323831e8100e4118529a8496)), fixes [#411](https://github.com/jolars/panache/issues/411)

### Dependencies
- updated crates/panache-formatter to v0.19.0
- updated crates/panache-parser to v0.21.0

## [2.60.0](https://github.com/jolars/panache/compare/v2.59.0...v2.60.0) (2026-07-01)

### Highlights

This release introduces experimental support for two new flavors: 

- [mdsvex](https://mdsvex.com/), a Svelte-based Markdown
  preprocessor. This means that Panache can now parse and format `.svx` files,
  which are Markdown files that can contain Svelte components. The parser and
  formatter will treat Svelte components as opaque blocks, preserving their
  content and formatting them according to the surrounding Markdown context.

- [myst](https://mystmd.org/), a flavor of Markdown designed for
  scientific and technical writing. Myst is built on top of CommonMark (which
  Panache is compliant with), but adds Quarto/R Markdown-style extensions for
  citations, cross-references, and directives.

### Features
- **parser:** add MyST AST wrappers ([`e5d7ba8`](https://github.com/jolars/panache/commit/e5d7ba838d4afda1cc6ede8b20b5274dbb50f622))
- **config:** add Ruff-style `extend` for config inheritance ([`3202d5e`](https://github.com/jolars/panache/commit/3202d5eed89d7a59ff866aee53c99129b8989474))
- **parser:** treat standalone Svelte spans as opaque blocks ([`414d441`](https://github.com/jolars/panache/commit/414d441f8990f8874a604b63fd13b50fa5ce0564))
- **lsp:** add multi-root workspaces ([`3ce0f93`](https://github.com/jolars/panache/commit/3ce0f93a5ac87163721634991f343a43e4c67603))
- **lsp:** support `textDocument/documentHighlight` ([`1436780`](https://github.com/jolars/panache/commit/14367800d3fa4c9cf5f8b155d49df632679a3c44))
- **parser:** align myst defaults with myst-parser ([`4232185`](https://github.com/jolars/panache/commit/4232185235ffb74b898c0332e9e8400bd98f88a9))
- **formatter:** route myst directive bodies to external tools ([`81c19f6`](https://github.com/jolars/panache/commit/81c19f659b95fdaaa335dec14e11a1c978f24f48))
- **parser:** parse myst verbatim-bodies ([`2d8a516`](https://github.com/jolars/panache/commit/2d8a51622766163b5963626ea4fe38d299179d47))
- **parser:** parse MyST directive option blocks ([`17990eb`](https://github.com/jolars/panache/commit/17990eb07e397762f28e2365c95c064dc590cba1))
- **parser:** add MyST flavor scaffolding ([`b4bdd84`](https://github.com/jolars/panache/commit/b4bdd84f56d8957583b1eb2ca4527d0d4952c1a5))
- **parser:** split standalone block-tag sequences in CST ([`9bf0005`](https://github.com/jolars/panache/commit/9bf00052b23f594281b9ef0f0025556ea1ae58b4))
- add `llms.txt` ([`bb1630a`](https://github.com/jolars/panache/commit/bb1630aac64fbbe3591b916419de93946dcc9abf))
- **parser:** gate YAML tab-indent diagnostics per consumer ([`dffefc8`](https://github.com/jolars/panache/commit/dffefc8d391888f08fbcbafb3200c0034e4bbe9d))
- **config:** move `line-width`/`line-ending` under `[format]` ([`382ee5d`](https://github.com/jolars/panache/commit/382ee5d09ddf253d3ca30454a2956feb3dad4261))
- **formatters:** add html to biome ([`bdd09a4`](https://github.com/jolars/panache/commit/bdd09a44a390b6c31b7cf4af3416531a9eb11341))
- **formatters:** add ojs to prettier and biome ([`1d6d2d6`](https://github.com/jolars/panache/commit/1d6d2d67d1b3ab55d7781a5279b61d27d12ce97e))
- **linter:** report bib-key duplicates against project manifest ([`074912a`](https://github.com/jolars/panache/commit/074912a5583395eb1da6bca0821da2b938e9b83d))
- add python-markdown admonitions and pymdownx details ([`b37a5cc`](https://github.com/jolars/panache/commit/b37a5cc2887029953eeb44b673a2fed39f3550be)), fixes [#396](https://github.com/jolars/panache/issues/396)
- wire mdsvex flavor through LSP, CLI, and editor ([`89e1e79`](https://github.com/jolars/panache/commit/89e1e792162217af7ad268ce743d8f01117c6080))
- add mdsvex flavor with opaque Svelte template spans ([`983632a`](https://github.com/jolars/panache/commit/983632ac09ff66c469f74d834452773f59f8a960))

### Bug Fixes
- **parser:** treat `{toctree}` body as verbatim ([`1ad3e87`](https://github.com/jolars/panache/commit/1ad3e878d63b967db18a083e8c622f00039a6132))
- **linter:** skip verbatim MyST bodies in `html-entities` ([`fa41d83`](https://github.com/jolars/panache/commit/fa41d831cc21c68fd27e9dfd0a7a7aea2f892e1e))
- **formatter:** keep block markers inline in sentence wrap ([`3d8717d`](https://github.com/jolars/panache/commit/3d8717d2d3bbfb69dac24fef7715329d54588df0))
- **linter:** tailor chunk-label prefix to language ([`fd66a98`](https://github.com/jolars/panache/commit/fd66a98995f0ab4ad44c43a51368c6b9caebf449))
- **parser:** parse headerless multiline tables with a dash-run closer ([`ab7e7d3`](https://github.com/jolars/panache/commit/ab7e7d315433e6e11d220c2735d2e7d4d884c10a)), fixes [#398](https://github.com/jolars/panache/issues/398)
- **lsp:** self-heal referenced files without watch events ([`286ae13`](https://github.com/jolars/panache/commit/286ae138dc735608b07c54054cb2c560986a7860))
- **linter:** scope `duplicate-bibliography-key` to declaring docs ([`38a0437`](https://github.com/jolars/panache/commit/38a0437e9157cd02bf87774612e460ebe898b256))
- **formatter:** hoist folded `>-` onto key line ([`0744175`](https://github.com/jolars/panache/commit/07441752bd5ea74e4d2325001112d3f4db4217e1)), fixes [#400](https://github.com/jolars/panache/issues/400)
- **parser:** open brace-info code fences in CommonMark ([`179cb1c`](https://github.com/jolars/panache/commit/179cb1c6f4b876708d48cda827594b0282ff4b90))
- **parser:** span inline math across a newline (Pandoc only) ([`9b7905e`](https://github.com/jolars/panache/commit/9b7905eba103ff61d0ecbcf624e00e8032e036d2))
- **parser:** span inline math across a single newline ([`ace2ab4`](https://github.com/jolars/panache/commit/ace2ab429ddc017e235247a9bd077d6cdf8b199d))
- **parser:** require left word boundary for bare URIs ([`f7b6334`](https://github.com/jolars/panache/commit/f7b6334c45902592955e5a8bb24b9545f2ba7223))

### Dependencies
- updated crates/panache-formatter to v0.18.0
- updated crates/panache-parser to v0.20.0

## [2.59.0](https://github.com/jolars/panache/compare/v2.58.0...v2.59.0) (2026-06-24)

### Features
- **lsp:** add hover detail to citation previews ([`3ac7d67`](https://github.com/jolars/panache/commit/3ac7d675a6046f42d21da00dc657f3d75c4c3745))
- **linter:** make quarto-schema unknown-key opt-in ([`730d300`](https://github.com/jolars/panache/commit/730d3004fcb645ea426f159805d25d4f82fffd3b))
- **formatter:** normalize simple table column spacing ([`ff3be98`](https://github.com/jolars/panache/commit/ff3be98f74687f37b80d91a3eb372dbd4d24301a))
- **formatter:** normalize multiline table column spacing ([`bb255a9`](https://github.com/jolars/panache/commit/bb255a9e2f0c85cc07f6d28539771561d74f7b28)), closes [#389](https://github.com/jolars/panache/issues/389)
- **formatter:** fold long double-quoted YAML scalars ([`ad68db1`](https://github.com/jolars/panache/commit/ad68db1d263705c24b344231c2eb68343c9e51cc)), closes [#388](https://github.com/jolars/panache/issues/388)
- surface broken config instead of silently defaulting ([`0a99a56`](https://github.com/jolars/panache/commit/0a99a5625e0eca592277289d63377f3c8712cc6d))

### Bug Fixes
- **linter:** anchor duplicate-bib key to a real declaration ([`3e73405`](https://github.com/jolars/panache/commit/3e734053b2a9a094ba60c2451b4673db4b96c1c4))
- **linter:** trim trailing newline from schema value spans ([`d1fedb9`](https://github.com/jolars/panache/commit/d1fedb9ef2dc3d88f99dc710422cc8f6076b9721))
- **linter:** honor `validate-yaml: false` opt-out ([`9ee7185`](https://github.com/jolars/panache/commit/9ee71856688413cf4b8a14d99bd3b76bd8d0be54))
- **linter:** enforce edit-distance cap in key suggestions ([`3592f13`](https://github.com/jolars/panache/commit/3592f139379858adfa2282b056b03dbdd2700aff))
- **build:** include quarto schema in `include` ([`b4a97d0`](https://github.com/jolars/panache/commit/b4a97d0658883b1049cd72e7c6698d98d0a18ba1)), closes [#390](https://github.com/jolars/panache/issues/390)
- **formatter:** align headerless simple tables from first row ([`ecdd482`](https://github.com/jolars/panache/commit/ecdd482201cefa800a0553b11ae30b056c4f2765))
- **parser:** stop truncating wide simple-table cells ([`f97694a`](https://github.com/jolars/panache/commit/f97694aeedeaf9913d31853c51025a27565ae68a))
- **parser:** consume top border of single-row multiline tables ([`0872624`](https://github.com/jolars/panache/commit/0872624d745fa56e11aa493ba41dc452b72818da))
- **lsp:** compute pull diagnostics on demand ([`9993d69`](https://github.com/jolars/panache/commit/9993d69d0495eb191cb33c4cec7addddab5eb8c9))
- **linter:** point bibliography span at the value ([`3a70be2`](https://github.com/jolars/panache/commit/3a70be2a5fff08a48cbcb2420d8df680b41acb13))
- **parser:** emit bare URIs as lossless `AUTO_LINK` ([`52226d5`](https://github.com/jolars/panache/commit/52226d59067843251c71620dec29f25ffc9bcb07))

### Dependencies
- updated crates/panache-formatter to v0.17.0
- updated crates/panache-parser to v0.19.1

## [2.58.0](https://github.com/jolars/panache/compare/v2.57.0...v2.58.0) (2026-06-23)

### Features
- **linter:** add `consumer-divergence` rule ([`39c799f`](https://github.com/jolars/panache/commit/39c799fdeac2adb4087a7a50de3c447269958986))
- **linter:** add opt-in unsafe auto-fixes ([`0267d9d`](https://github.com/jolars/panache/commit/0267d9d47fd88d41ed4a092ccb34036f21bf524f))
- **linter:** add `empty-values` rule ([`aac9a11`](https://github.com/jolars/panache/commit/aac9a112d09ebd0176f1f1ae30d1dea144833921))
- **config:** add `[compat]` section for quarto, pandoc ([`3d16467`](https://github.com/jolars/panache/commit/3d164679b7f3cfd8326a6de8e7cb10ffc6ce8279))
- **linter:** validate Quarto YAML schema options ([`7b3d363`](https://github.com/jolars/panache/commit/7b3d36353fcc1db8a9318f867c024c3dcd81fa44)), closes [#385](https://github.com/jolars/panache/issues/385)
- add `crossref-prefixes` for extension crossrefs ([`0b190cc`](https://github.com/jolars/panache/commit/0b190cc1ad00e1ca146c758226a325b0c7a16017))
- **formatter:** tighten spacing around scripts and groups ([`d0075c3`](https://github.com/jolars/panache/commit/d0075c39ebaa794c0b60e409e78277361b884773))
- **formatter:** add presets for badness and arity ([`6a57811`](https://github.com/jolars/panache/commit/6a57811886b65fc47eb2dcaca987c6d3f1edf415))
- **lsp:** stream partial pull diagnostics ([`1983a7d`](https://github.com/jolars/panache/commit/1983a7df1cf954531f86a18e204025b5cd1d364d))
- **lsp:** add `textDocument/linkedEditingRange` ([`1a9d07b`](https://github.com/jolars/panache/commit/1a9d07b1e75a5ce1f70bcbb23b099d20a1731be7))
- **lsp:** reload config on `didChangeConfiguration` ([`c1595be`](https://github.com/jolars/panache/commit/c1595be10b33cb079a6ed4f7be36cfd382998ce3))

### Bug Fixes
- **formatter:** drop leading blank line in display math ([`6700a54`](https://github.com/jolars/panache/commit/6700a54b489619040c4cea78e79e917105c9a403)), closes [#381](https://github.com/jolars/panache/issues/381), [#382](https://github.com/jolars/panache/issues/382), and [#383](https://github.com/jolars/panache/issues/383)

### Performance Improvements
- **parser:** de-duplicate definition marker parsing ([`91a1f10`](https://github.com/jolars/panache/commit/91a1f10bc53d92294082a2acfc3442487f49ad2d))

### Dependencies
- updated crates/panache-formatter to v0.16.0
- updated crates/panache-parser to v0.19.0

## [2.57.0](https://github.com/jolars/panache/compare/v2.56.0...v2.57.0) (2026-06-21)

### Features
- **lsp:** on-type continuation indent for lists ([`3c9bc3a`](https://github.com/jolars/panache/commit/3c9bc3a827ee9dd0aad8b3dc63fc3f3e0263d41b))
- **linter:** make rule metadata the source of truth ([`f0c1c74`](https://github.com/jolars/panache/commit/f0c1c74daaf3e7999919d975c2dfabac9f94bcfc))
- **lsp:** add did-create/rename/delete file operations ([`e1b1648`](https://github.com/jolars/panache/commit/e1b164885e0676913e52fb621f266acf3146ebb7))
- **lsp:** extend file rename to more shortcodes and frontmatter ([`255978e`](https://github.com/jolars/panache/commit/255978ecdba458214502f3f6c37803b0db58e82b))
- **lsp:** add `semanticTokens/full` highlighting ([`0c7d247`](https://github.com/jolars/panache/commit/0c7d2474ab7d3e0984701de5cdd2b4c213450cf8))
- **lsp:** populate diagnostic `related_documents` ([`33b743d`](https://github.com/jolars/panache/commit/33b743d9eb8db5b8e03955512e2c31461ef812c3))
- **lsp:** add pull diagnostics with push mode-switch ([`822a2ed`](https://github.com/jolars/panache/commit/822a2ed2c0aabc3e67a4f49b76e731dd2e2f8693))
- **parser:** retag comment/PI/verbatim as `HTML_BLOCK_RAW` ([`447d537`](https://github.com/jolars/panache/commit/447d537dcbd6bdff6f55d95cb04b17cd9fd17574))
- **parser:** tokenize table separator rows in the CST ([`3de91a6`](https://github.com/jolars/panache/commit/3de91a623762282b07ede9d249cf3872a5634a5f))

### Bug Fixes
- **parser:** stop caption theft across simple/multiline tables ([`89610d4`](https://github.com/jolars/panache/commit/89610d4c8230f4894bfe8552322403c54a7ed120))
- **linter:** dedup citation keys before reporting ([`8ce3a15`](https://github.com/jolars/panache/commit/8ce3a15ba1cb8fb6ee866d6878c9588bf37efaba))
- **lsp:** stop losing diagnostics to lint cancellation races ([`f72fd78`](https://github.com/jolars/panache/commit/f72fd78a6335e17c2db540435e12ebafb9c7ece1))
- **parser:** detect setext heading level via underline node ([`ff43f66`](https://github.com/jolars/panache/commit/ff43f664bdb80af8b1452c286650609a250d865e)), closes [#377](https://github.com/jolars/panache/issues/377)
- **formatter:** keep indent on YAML value below its key ([`52d578a`](https://github.com/jolars/panache/commit/52d578a34e5b53b37e94e34a5effd979e2424c03))
- **parser:** skip code spans in citation detection ([`859a3db`](https://github.com/jolars/panache/commit/859a3dbbbb6a37b190c87187d85ab790e397f539))

### Performance Improvements
- **parser:** replay table subtree instead of re-parsing ([`4a050dc`](https://github.com/jolars/panache/commit/4a050dccd45954b9b79ef0245dd82785988e976a))
- **parser:** use `memchr` for refdef newline scan ([`0e64ba7`](https://github.com/jolars/panache/commit/0e64ba700a3a2afbda06ae8755ab41e81cc0f171))
- **salsa:** raise lint-query lru to 512 ([`4f1615f`](https://github.com/jolars/panache/commit/4f1615fc6824a46063e874eb73e67ae97642ca7c))

### Dependencies
- updated crates/panache-formatter to v0.15.0
- updated crates/panache-parser to v0.18.0

## [2.56.0](https://github.com/jolars/panache/compare/v2.55.0...v2.56.0) (2026-06-17)

### Features
- **formatter:** expose config-enum JsonSchema behind schema feature ([`5062bb5`](https://github.com/jolars/panache/commit/5062bb52db346572748752210e2c6ec22b97e37d))
- **formatter:** add `table-indent` config option ([`1365b80`](https://github.com/jolars/panache/commit/1365b801c48fbb8670ff8343884b20e5b427f1c7)), resolves [#344](https://github.com/jolars/panache/issues/344) and [#352](https://github.com/jolars/panache/issues/352)
- **formatter:** hang math binary continuations flush under the RHS ([`0fae430`](https://github.com/jolars/panache/commit/0fae4303b8a758a7ac3a218170dfc9fb7a0c4409))
- **formatter:** align assignment-led math chains under the RHS ([`e20d0d6`](https://github.com/jolars/panache/commit/e20d0d6c36b4fa7bae295ea41ddc27d770fa4755))
- break out dprint plugin into its own repo ([`014ab7c`](https://github.com/jolars/panache/commit/014ab7cc7135bb5ed0555b7c5bb6fe37326d7dd1))
- **config:** add `cache = <bool>` option to toggle caching ([`aa20278`](https://github.com/jolars/panache/commit/aa2027844cb3a54fd8e95249e3d4cc9284d814a3))

### Bug Fixes
- **parser:** conform ordered marker on pipe-table line to pandoc ([`bf02d16`](https://github.com/jolars/panache/commit/bf02d1626c3f7f10de07e9ca735dfdb2de3d2759))
- **formatter:** collapse line breaks inside split citations ([`148f69f`](https://github.com/jolars/panache/commit/148f69fb2d97ba5c42eb0b92645163cdc7ee4602))

### Dependencies
- updated crates/panache-formatter to v0.14.0
- updated crates/panache-parser to v0.17.2

## [2.55.0](https://github.com/jolars/panache/compare/v2.54.0...v2.55.0) (2026-06-15)

### Features
- **formatter:** nest broken binary math continuations by `math-indent` ([`5948ca1`](https://github.com/jolars/panache/commit/5948ca15bb1fa1350e91dbf8fdfc5e11f0e40c32))
- **formatter:** default `math-indent` to 2 ([`3d0422b`](https://github.com/jolars/panache/commit/3d0422b8355e57b2d9e04b0ac86128da414b75b2))

### Bug Fixes
- **editors:** revert to use `latest_github_release` ([`dabe00d`](https://github.com/jolars/panache/commit/dabe00dcad39c8493c4990be9a8dec7fdf2369b1))
- **formatter:** fix(formatter): charge math-indent against display line-break budget ([`754faaa`](https://github.com/jolars/panache/commit/754faaa451ae418a681237f86bc5ad3d6096c92f))
- **parser:** claim trailing caption for table-first list item ([`a09f066`](https://github.com/jolars/panache/commit/a09f066a9493f3f626b44691023c59c151caafb8))
- **formatter:** re-emit list marker for table-first item ([`9633b86`](https://github.com/jolars/panache/commit/9633b8632a2f075df3d59852cf414933c9aaba44))

### Dependencies
- updated crates/panache-formatter to v0.13.0
- updated crates/panache-parser to v0.17.1

## [2.54.0](https://github.com/jolars/panache/compare/v2.53.0...v2.54.0) (2026-06-13)

### Features
- **formatter:** treat `vignette` yaml field as verbatim ([`f9d7c5a`](https://github.com/jolars/panache/commit/f9d7c5adb92df1cc8d364aba14e7a24f2651237a)), closes [#366](https://github.com/jolars/panache/issues/366)
- **lsp:** flag broken project manifests on their own URI ([`af5c288`](https://github.com/jolars/panache/commit/af5c288cf62f9631096e71ad25c4bcf618fb43d2))
- **formatter:** break math binary chains outside relations ([`dde4511`](https://github.com/jolars/panache/commit/dde4511dc9c58df82fd9fdf762c2e7b2fc35f8d4))
- **formatter:** nest binary breaks under math relation chains ([`0128da4`](https://github.com/jolars/panache/commit/0128da426a5878518efe60533916d669272e34ef))
- **formatter:** break over-width display math at relations ([`9d7c2e5`](https://github.com/jolars/panache/commit/9d7c2e5ba9f0c41ffc50add0c72ed47159e37138))
- **parser:** tokenize math delimiters and punctuation ([`7249710`](https://github.com/jolars/panache/commit/7249710c2c983f651358488b991c15d095b256ba))
- **formatter:** space math command operators ([`1e43f25`](https://github.com/jolars/panache/commit/1e43f251b3f691d1e38bb29f2a2aaa261fac07e9))
- **formatter:** precedence-aware math operator spacing ([`adbebe0`](https://github.com/jolars/panache/commit/adbebe06f1f82fa89b9275dc9a13ff45e0eb8f0b))
- **formatter:** don't escape `|` in commonmark ([`0092e6c`](https://github.com/jolars/panache/commit/0092e6c342c4900dda952fdce8f31b37d2de5d60)), ref [#367](https://github.com/jolars/panache/issues/367)

### Bug Fixes
- **parser:** claim caption-led table as list item's first line ([`ac1f18b`](https://github.com/jolars/panache/commit/ac1f18b2b0a9e89d453f2a2f02fa91170c54fcb8))
- **formatter:** keep blockquote prefix on quoted tables ([`b9f7d2a`](https://github.com/jolars/panache/commit/b9f7d2affe4d8a5bb453144d248163e2c7a0d8f3))
- **formatter:** dedent indented code in list items ([`bf14ecc`](https://github.com/jolars/panache/commit/bf14eccf416453ace37947fefec2716791ad45b7))
- **formatter:** wrap task-item text at content column ([`42ecf70`](https://github.com/jolars/panache/commit/42ecf705b185cbcdb1c02d191c08246f70c3740a))
- **formatter:** nest task-list children at content column ([`d6fb32b`](https://github.com/jolars/panache/commit/d6fb32bd58f87b4bd5de5e5657776f20796cdece))
- **formatter:** drop stray blank line after hashpipe block scalar ([`c56f60f`](https://github.com/jolars/panache/commit/c56f60f17821fa8db24045d33e06b98ed76d1ed5))
- **parser:** keep table captions lossless inside containers ([`b04f65a`](https://github.com/jolars/panache/commit/b04f65aa33a365faf01bed3eff130e0f4760ba92))
- **parser:** treat deep list marker as lazy continuation ([`3fe17e0`](https://github.com/jolars/panache/commit/3fe17e09cb9515f7734f57b1013dc16181985816))

### Performance Improvements
- **parser:** make giant-blockquote parsing O(n) not O(n²) ([`4ec2cc0`](https://github.com/jolars/panache/commit/4ec2cc0011116fdba2bab588416cd636bac8445f))
- **lsp:** fold symbol-usage index into a single CST walk ([`e5f4498`](https://github.com/jolars/panache/commit/e5f4498c31ac49f44ee874cb861c5d86fcc98f4c))

### Dependencies
- updated crates/panache-formatter to v0.12.0
- updated crates/panache-parser to v0.17.0

## [2.53.0](https://github.com/jolars/panache/compare/v2.52.0...v2.53.0) (2026-06-10)

### Features
- **formatter:** enable wrap modes for folded yaml scalars ([`327f12c`](https://github.com/jolars/panache/commit/327f12cc8cc8f3d9ce8c48a8237c035811eda8a6))
- **formatter:** wrap folded YAML scalars ([`b8dc1c0`](https://github.com/jolars/panache/commit/b8dc1c07497c0b6f010df58d1a302b775d7171c9))
- **parser:** condition YAML validation on consumer profiles ([`f77f153`](https://github.com/jolars/panache/commit/f77f153a7ad8d3339e31395f2b9b76535c01dff5))

### Bug Fixes
- **formatter:** add span-aware grid table formatting ([`75e5b2e`](https://github.com/jolars/panache/commit/75e5b2e0a49f93e617f5bbf8474de6ce22cca014)), closes [#359](https://github.com/jolars/panache/issues/359)
- **parser:** report YAML required-simple-key errors ([`f8f804c`](https://github.com/jolars/panache/commit/f8f804c89aceabced19e6063932f4621882b3f61))
- **lsp:** answer panicking request handlers with InternalError ([`c4dc85d`](https://github.com/jolars/panache/commit/c4dc85d7244b33c9af18354669e672cda8e6f2f2))
- **formatter:** don't indent multi-line YAML scalar ([`b9927fa`](https://github.com/jolars/panache/commit/b9927fa1c73e8e3696dcc7bc6e5d0d73f88afb31))
- **lsp:** adopt LogOutputChannel for vscode-languageclient 10 ([`ffd61cc`](https://github.com/jolars/panache/commit/ffd61cccaad08d418a06b4b06e30f0803b122c4c))

### Performance Improvements
- **lsp:** avoid reparse on formatting ([`95330af`](https://github.com/jolars/panache/commit/95330afd4599608d58901e604a2dc634456b04d0))
- **lsp:** address cross-file leak and `project_graph` invalidation ([`bdf45f9`](https://github.com/jolars/panache/commit/bdf45f95c1994a30965d5ea0b1aeba711e59693d))
- cache external formatter blocks ([`d6b81f9`](https://github.com/jolars/panache/commit/d6b81f98bcda6c95ee0d50a46d2dae5fd66abb64))
- **cli:** use shared thread budget for format/lint of multiple files ([`83aa8ec`](https://github.com/jolars/panache/commit/83aa8ec79ebf27aa5daf3546d3f664944379f339))
- **cli:** share one external-tool thread budget ([`91a61e0`](https://github.com/jolars/panache/commit/91a61e0b21ec76ae8c1dc1652a45a0e649101c98))
- **linter:** run external linters across languages concurrently ([`02c1e38`](https://github.com/jolars/panache/commit/02c1e38ceb8f17f1334f4fb1b188bb775a01627f))

### Dependencies
- updated crates/panache-formatter to v0.11.0
- updated crates/panache-parser to v0.16.0

## [2.52.0](https://github.com/jolars/panache/compare/v2.51.0...v2.52.0) (2026-06-07)

This release comes with two major changes:

- There is now an experimental math parser and formatter in Panache! The formatter
  can be enabled via the following setting:

  ```toml
  [experimental]
  format-math = true
  ```

  The formatter is very basic at the moment, only supporting alignment and
  whitespace normalization, but the intent is for it to eventually support
  operator-precedence-aware line breaking and other features.

- Panache now has its own YAML parser and formatter! We have previously relied
  on the external `yaml_parser` and `pretty_yaml` crates. But with this release,
  we have now shifted over to our own hand-crafted YAML parser and formatter,
  fully compatible with the YAML 1.2 spec. YAML syntax is now also a first-class
  citizen in the Panache CST, with all markers and trivia preserved, even in the
  hashpipe YAML syntax for Quarto/R Markdown documents. The changes won't be
  immediately visible to users, but will pave the way for better linting
  and LSP features in the future.

### Features
- **parser:** tokenize math operators into `MATH_OPERATOR` ([`303e05b`](https://github.com/jolars/panache/commit/303e05bdd245f08fdb7c2244df6c1df198faaea4))
- **formatter:** add experimental math content formatter ([`a0e5f51`](https://github.com/jolars/panache/commit/a0e5f51c4ca7cde204eb3fe1f277f74775272571))
- **linter:** surface math diagnostics via `math-syntax` rule ([`20c0b5b`](https://github.com/jolars/panache/commit/20c0b5b682c1fde65bd70e9f27e77738384f74ae))
- **parser:** parse math content into a structural CST ([`cfb0c45`](https://github.com/jolars/panache/commit/cfb0c45f5173b49a49853660d1f4030debedd26c))
- **lsp:** source YAML parse-error diagnostics from the parser channel ([`ad2ec30`](https://github.com/jolars/panache/commit/ad2ec306aa92dd1eeffa0145a21b8c334087e4c7))
- **parser:** prefix-aware YAML scanner and builder ([`66a8e99`](https://github.com/jolars/panache/commit/66a8e99bdcb6c2b803bfa9ce227b132031006f3d))
- **parser:** swap YAML parser to our built-in parser ([`4ed243a`](https://github.com/jolars/panache/commit/4ed243ab2c8d9d9d5a0bc404ffaccf44c9b28ea7))
- **formatter:** swap YAML formatting over to our own formatter ([`9e722e5`](https://github.com/jolars/panache/commit/9e722e5b9a9a412bb20d523ab354cee520326a96))
- **extensions:** add `space_reference_links` extension ([`309739d`](https://github.com/jolars/panache/commit/309739dbaf54dc84d588fbc45285bcb96795177e))
- **extensions:** add `wikilinks_title_after/before_pipe` ([`49500f1`](https://github.com/jolars/panache/commit/49500f12b27851789942b18b13db68d4fd691726))
- **parser:** add syntax-error channel for embedded YAML ([`523fb62`](https://github.com/jolars/panache/commit/523fb62306ab9e0749651b6e4103cf8e3510f9d2))
- **parser:** embed prefix-aware YAML under HASHPIPE_YAML_CONTENT ([`d515896`](https://github.com/jolars/panache/commit/d515896f6da9ad307015c69c5348ee1d077d7b2a))
- **parser:** drop host envelope from standalone YAML parse ([`5fecc99`](https://github.com/jolars/panache/commit/5fecc99a61e8429c97764f0a34590ef5d28c223f))
- inline YAML parser CST into Panache's CST ([`d240130`](https://github.com/jolars/panache/commit/d240130a59cc8018227d7d4fe71fae9b39ea0947))

### Bug Fixes
- **formatter:** preserve full code fence info string ([`e9638be`](https://github.com/jolars/panache/commit/e9638bef4529d43349a51d92293f4d4182a9181b)), closes [#356](https://github.com/jolars/panache/issues/356)
- **linter:** raise `math-syntax` diagnostics to error ([`238a3de`](https://github.com/jolars/panache/commit/238a3de0f6e58aa8dfc1af41f1d2135b9630f46c))
- **linter:** catch stray `:::` inside tight list items ([`d88856d`](https://github.com/jolars/panache/commit/d88856de74824812c73086a4b65c9a21f20ad9a8)), closes [#333](https://github.com/jolars/panache/issues/333)
- **parser:** don't strip blockquote markers in `<details>` ([`4579dd8`](https://github.com/jolars/panache/commit/4579dd8204db754ca44451d3accd361b702f1675)), closes [#350](https://github.com/jolars/panache/issues/350)
- **formatter:** align nested pipe tables to container indent (#346) ([`1095aee`](https://github.com/jolars/panache/commit/1095aee302e3b97c9c19958bfc777abb2deb0c96))
- **parser:** reject bare multi-word fence info in Pandoc ([`395b000`](https://github.com/jolars/panache/commit/395b0008c0a46f7a490d982f793f2dbe0f3a7737))
- **parser:** peel line prefix after a hashpipe block scalar ([`e246d30`](https://github.com/jolars/panache/commit/e246d30ca7aedf6cc96707dd30a14247f4736760))
- **parser:** don't start list at continuation for footnote def ([`9494b14`](https://github.com/jolars/panache/commit/9494b143e69cdb8d02ab99ad88b087ff9970a8ee)), closes [#348](https://github.com/jolars/panache/issues/348)
- **parser:** detect grid borders on dispatch line inside list items ([`e7fa051`](https://github.com/jolars/panache/commit/e7fa05124e3b4c2d14aceb13ce154bda022270e4))
- **parser:** lift tables and fenced divs from list-item content ([`6f3821c`](https://github.com/jolars/panache/commit/6f3821c4d7bedbcd47d56ad0851eac015f05adcd))

### Performance Improvements
- **lsp:** run heavy lint reads on cloned salsa handle ([`111f6cc`](https://github.com/jolars/panache/commit/111f6cc6e3f10ea7c9343776e022a80464da7056))
- **linter:** share one CST walk across built-in rules ([`8569bbf`](https://github.com/jolars/panache/commit/8569bbf01b25329c4377a7baad22ada08ae7e207))
- **lsp:** debounce diagnostics, lint externally on save ([`99310a5`](https://github.com/jolars/panache/commit/99310a52918869abb1ddbd8bcd538fe26f289f64))
- **parser:** gate table detection before whole-buffer strip ([`f27fc80`](https://github.com/jolars/panache/commit/f27fc80f0e2b4fa7a351d35d0a7195e048ca666c))

### Dependencies
- updated crates/panache-formatter to v0.10.0
- updated crates/panache-parser to v0.15.0

## [2.51.0](https://github.com/jolars/panache/compare/v2.50.0...v2.51.0) (2026-06-02)

### Features
- **config:** abort on unknown extensions, add exts to schema ([`397e1e5`](https://github.com/jolars/panache/commit/397e1e58a83e42a1decfb7692114099702fe681d))
- **config:** abort on unknown config fields ([`d8ec90c`](https://github.com/jolars/panache/commit/d8ec90c796a0abd21c2d9cf876f8b046e9f43a95))
- **lsp:** allow folding of HTML blocks ([`eb97109`](https://github.com/jolars/panache/commit/eb97109ef55626e9579e8814dc81fa395e66970a)), closes [#342](https://github.com/jolars/panache/issues/342)
- **linter:** add `empty_list_item` rule ([`d033968`](https://github.com/jolars/panache/commit/d03396811f25ae8c9688425e501747dd3ceb44d7)), closes [#341](https://github.com/jolars/panache/issues/341)
- **cli:** allow `-o extensions.<name>=<bool>` overrides ([`2df73ab`](https://github.com/jolars/panache/commit/2df73ab3153b1f4e009a930536f3f590d1a0ef37))
- **formatter:** add `east_asian_line_breaks` extension ([`4f28716`](https://github.com/jolars/panache/commit/4f2871673d2ba4d00142032d066386db151179e9)), in [#339](https://github.com/jolars/panache/issues/339), closes [#339](https://github.com/jolars/panache/issues/339)

### Bug Fixes
- **formatter:** preserve layout when paragraph swallows a fence shape ([`6458e96`](https://github.com/jolars/panache/commit/6458e96a5e276232866d12225300a61e6e46a8af)), closes [#340](https://github.com/jolars/panache/issues/340)
- **parser:** restrict bare-URI autolinks to known schemes (#337) ([`930db45`](https://github.com/jolars/panache/commit/930db45b8f7bf71f08e3bdb4f036e5a6928936d9)), closes [#336](https://github.com/jolars/panache/issues/336)
- **formatter:** fix panic when formatting `<!--->` ([`b580bb9`](https://github.com/jolars/panache/commit/b580bb9cfa9345787c106a6d3522be2a515fb451))
- **parser:** keep `.class`/`#id` on executable fence info ([`4c8f396`](https://github.com/jolars/panache/commit/4c8f39682b6de5c887f0727a39b0f18b264ec762)), fixes [#334](https://github.com/jolars/panache/issues/334)
- **formatter:** keep list marker off reflowed line start ([`68bc1fc`](https://github.com/jolars/panache/commit/68bc1fc8cb43e2e3eea72d7363d8b35c5dad055d))
- **formatter:** keep escaped pipe in table-cell code span ([`0b94ca2`](https://github.com/jolars/panache/commit/0b94ca2537f8b51ddd285468c144c09620b0ecfd))
- **parser:** reject deeply-indented empty bullets as nested lists ([`15691ff`](https://github.com/jolars/panache/commit/15691ffdc2c2ad6c1180dbee12f540607f01f602)), ref [#341](https://github.com/jolars/panache/issues/341)

### Dependencies
- updated crates/panache-formatter to v0.9.0
- updated crates/panache-parser to v0.14.0

## [2.50.0](https://github.com/jolars/panache/compare/v2.49.0...v2.50.0) (2026-05-29)

### Features
- **lsp:** honor config excludes in full doc format ([`bbc1407`](https://github.com/jolars/panache/commit/bbc140729109d47d1c718037083abd07894851fb))
- **linter:** increase the reach of `stray-fenced-div-markers` ([`a334951`](https://github.com/jolars/panache/commit/a334951c2a115d508e47b67c88cd564ac4fd082f)), closes [#333](https://github.com/jolars/panache/issues/333)
- **lsp:** code actions to convert links inline to reference ([`e958a37`](https://github.com/jolars/panache/commit/e958a375dabf216e4c2f050490db7f74a35efbb9)), closes [#331](https://github.com/jolars/panache/issues/331)
- **linter:** add `link-text-is-url` rule with autolink autofix ([`1249e16`](https://github.com/jolars/panache/commit/1249e16b5142faa71d66fc970b324a4a0b884b6e)), closes [#331](https://github.com/jolars/panache/issues/331)
- **formatter:** reflow grid table cells ([`721b110`](https://github.com/jolars/panache/commit/721b1104b609ac9401e0bc8c9faa6dbfb925eaf7)), closes [#323](https://github.com/jolars/panache/issues/323)
- **formatter:** reflow multiline table cells ([`5682db7`](https://github.com/jolars/panache/commit/5682db7e2389f862c90655c55bd2ab1c0cc08248)), ref [#323](https://github.com/jolars/panache/issues/323)
- **parser:** reject yaml node property under parent key indent ([`db371fd`](https://github.com/jolars/panache/commit/db371fd97830263f0410cfb59a0e9a9f4898319e))
- **parser:** reject yaml %YAML directive with malformed version ([`557b116`](https://github.com/jolars/panache/commit/557b1162f41d450280af35aa89cd488aedbd6b00))
- **parser:** reject invalid yaml block-scalar indent + tab-in-quoted ([`e577390`](https://github.com/jolars/panache/commit/e577390270b8c784e64ad67d0a3f8a4456034ebe))
- **parser:** detect tab-in-indent-slot in yaml `check_tab_as_indent` ([`8b2ece9`](https://github.com/jolars/panache/commit/8b2ece90325a4a860b5c9bd7c20b784c5bc6d690))
- **parser:** reject yaml anchor in invalid positions ([`c8b8d6d`](https://github.com/jolars/panache/commit/c8b8d6d311c3c7a5f5d9fa3f1d04089aaa1226ed))
- **parser:** reject yaml tag with c-flow-indicator char ([`d83dca9`](https://github.com/jolars/panache/commit/d83dca99f7379a08462a5cfe2cacf54551687183))
- **parser:** reject yaml anchor decorating alias node ([`53289ca`](https://github.com/jolars/panache/commit/53289cac2dcb7efb8bbe2260463e5a39dd8c9cdb))
- **parser:** dispatch yaml `!tag` tokens in scanner ([`378a380`](https://github.com/jolars/panache/commit/378a3803889ccf11920416b68a40e17ddc62707f))
- **parser:** wrap indentless yaml seq when anchor decorates value ([`a7ca3c1`](https://github.com/jolars/panache/commit/a7ca3c1902eb58db57fc7fb7905d8586f51cc515))
- **parser:** propagate yaml anchors and aliases through flow projection ([`5874f78`](https://github.com/jolars/panache/commit/5874f785cc7c40534c25c3add630ec45dbc9d03e))
- **parser:** dispatch yaml `&anchor` / `*alias` in scanner ([`3959305`](https://github.com/jolars/panache/commit/39593053eecff1fa9bc293f0e2e3aaa27cb1aa53))
- **parser:** support flow collections as complex yaml keys ([`f1799d2`](https://github.com/jolars/panache/commit/f1799d23a15f850931b756b265ba7a574cf83e92))
- **parser:** reject yaml doc markers in flow and seq-item quoted dedent ([`8eddfdc`](https://github.com/jolars/panache/commit/8eddfdc40446c1902ab59e2b0ef3d8f8e5f20471))
- **parser:** reject doc-level comment-split plain scalar (BS4K) ([`641313a`](https://github.com/jolars/panache/commit/641313a60ec92844163567b87b2a7c4f3f7b8857))

### Bug Fixes
- **lsp:** expose table reference to find-references ([`a194b21`](https://github.com/jolars/panache/commit/a194b21dc16b57c01daa5fec3c6eced9d80c46f3))
- **linter:** fix false positive on bookdown table reference ([`773fcc1`](https://github.com/jolars/panache/commit/773fcc1f0b4c2db7b13d91003316b77fe9c4f51f))
- **parser:** don't swallow space after inline code in emph ([`adf92fa`](https://github.com/jolars/panache/commit/adf92fae91d50c4a9cc82cc10128c8f1232e858b)), closes [#332](https://github.com/jolars/panache/issues/332)
- **linter:** count reference images as definition uses ([`56964e6`](https://github.com/jolars/panache/commit/56964e61dc9f55b6dec4bfe11311e9c7ff718212)), closes [#325](https://github.com/jolars/panache/issues/325)
- **formatter:** preserve grid table column widths ([`c4d011b`](https://github.com/jolars/panache/commit/c4d011b4a2b1ca1ab7c2ddc9728f8d3f04724f77))
- keep grid tables at column 0 to match pandoc ([`73016e3`](https://github.com/jolars/panache/commit/73016e3acabdfff0b0c800e8c557ea51a63456b4))
- add `inline-images` to gfm flavor ([`8ade630`](https://github.com/jolars/panache/commit/8ade63092ef9dc58bab04d37a2f9fa44a7256d0f))
- **parser:** preserve `\<ws>` escape arg and tab-as-content in yaml fold ([`c99c6a5`](https://github.com/jolars/panache/commit/c99c6a509ded4420b1bdb01030aaf7f87ca3f25c))
- **parser:** emit yaml anchor before tag in event projection ([`26c0b5f`](https://github.com/jolars/panache/commit/26c0b5fc98feccef606f28ee49aade9f3a90375a))
- **parser:** allow column-0 block scalar body at doc root ([`a0f358c`](https://github.com/jolars/panache/commit/a0f358c47a3635d050adbdc96810e8fccab1c37d))
- **parser:** reject YAML comment not preceded by space ([`a6125c3`](https://github.com/jolars/panache/commit/a6125c361b0b86ebac4a4bc76237f59aee9cc1ca))
- **parser:** reject unterminated and over-indented YAML scalars ([`23f855e`](https://github.com/jolars/panache/commit/23f855ebfa2b14c1a908d031aef464cdc0bb155a))

### Dependencies
- updated crates/panache-formatter to v0.8.0
- updated crates/panache-parser to v0.13.0

## [2.49.0](https://github.com/jolars/panache/compare/v2.48.0...v2.49.0) (2026-05-26)

The largest change in this release is likely a new wrap mode, `semantic`, which
is a hybrid between `sentence` and `preserve` modes based on [Semantic Line
Breaks](https://sembr.org/). You configure it by setting

```toml
[format]
wrap = "semantic"
```

in the config. It will break lines at sentence boundaries, like the `sentence`
mode, but also preserve existing break points. In the future, I expect to tailor
some lint rules to the mode according to the sembr spec, but for now it is just
a new wrap mode. Thanks to @BoltonBailey for the suggestion
([#313](https://github.com/jolars/panache/issues/313)).

This release also comes with support for a new extension, `four-space-rule`,
which is a standard Pandoc extension (off by default) that enforces a four-space
indent for continuation lines. This helps Panache play nicely with systems based
on [Python-Markdown](https://python-markdown.github.io/), where this rule is
enforced. Thanks to @DamonBayer for the suggestion in
[#308](https://github.com/jolars/panache/issues/308).

Finally, there are a number of smaller bug fixes and improvements to the parser
and formatter, as well as new presets for external formatters (`ormolu`,
`biome`, `csharpier`, `mix`, `rustfmt`, `isort`, `runic`, and `stylua`).

### Features

- **formatter:** add `semantic` wrap mode
  ([`41f7025`](https://github.com/jolars/panache/commit/41f70254abd7ccbbcfb36cff833c14ed7b81e6f8)),
  closes [#313](https://github.com/jolars/panache/issues/313)
- **extensions:** support `four-space-rule` extension
  ([`77768ba`](https://github.com/jolars/panache/commit/77768bab3daec6dbae3a8d1d629add0d4b0700c8)),
  closes [#308](https://github.com/jolars/panache/issues/308)
- **formatter:** add presets for csharpier, mix, ormulu, runic
  ([`d6da0e0`](https://github.com/jolars/panache/commit/d6da0e03ecc9bed396f463148a08db34608dc0dd))
- **formatter:** add presets for biome, isort, rustfmt, stylua
  ([`f477d46`](https://github.com/jolars/panache/commit/f477d466193803dbd424e527996eca88dcba560a))
- **formatter:** add language-aware and configurable abbrevations
  ([`ca9b514`](https://github.com/jolars/panache/commit/ca9b5146914cd21141bc6036d48f3e1732085154)),
  closes [#307](https://github.com/jolars/panache/issues/307)

### Bug Fixes

- **parser:** parse blockquotes flush against div fences
  ([`faf7ad1`](https://github.com/jolars/panache/commit/faf7ad12544f1d3e175edbd73d1fae1d017a0395)),
  closes [#310](https://github.com/jolars/panache/issues/310) and
  [#309](https://github.com/jolars/panache/issues/309)
- **formatter:** normalize smart dashes in headings, guard rule
  ([`82c9a31`](https://github.com/jolars/panache/commit/82c9a310fc3f88be88b68101e45bcbaa2f7b425c))
- **parser:** parse multiline tables in list+blockquote
  ([`74896c6`](https://github.com/jolars/panache/commit/74896c623cb23edfb5ce5b5d5b5170665141d922))
- **parser:** recognize nested grid/simple tables
  ([`feb5693`](https://github.com/jolars/panache/commit/feb5693501dde57596663dd90da28bc872cac1be))
- **parser:** detect pipe tables in list+blockquote
  ([`75a3157`](https://github.com/jolars/panache/commit/75a3157cda831b70a99c74588455abc0d902d3fa))
- **formatter:** keep code spans and autolinks literal under smart
  ([`7114c5d`](https://github.com/jolars/panache/commit/7114c5d69b600fc39b746b27b606ed838f5110dd))
- **parser:** walk chars in `advance_columns`
  ([`c0f983b`](https://github.com/jolars/panache/commit/c0f983ba30bfb899605b5b0ca1b2acff9d2df915)),
  closes [#314](https://github.com/jolars/panache/issues/314),
  [#315](https://github.com/jolars/panache/issues/315),
  [#316](https://github.com/jolars/panache/issues/316),
  [#317](https://github.com/jolars/panache/issues/317),
  [#318](https://github.com/jolars/panache/issues/318),
  [#319](https://github.com/jolars/panache/issues/319),
  [#320](https://github.com/jolars/panache/issues/320),
  [#321](https://github.com/jolars/panache/issues/321), and
  [#322](https://github.com/jolars/panache/issues/322)
- **parser:** enable reference links in GFM defaults
  ([`581ebfb`](https://github.com/jolars/panache/commit/581ebfb5c493ec62db00d61a8661f602c9d3b300))

### Dependencies

- updated crates/panache-formatter to v0.7.0
- updated crates/panache-parser to v0.12.0

## [2.48.0](https://github.com/jolars/panache/compare/v2.47.0...v2.48.0) (2026-05-20)

### Features

- **config:** add `anchor_dir` and `GlobMatcher`
  ([`4410951`](https://github.com/jolars/panache/commit/44109510e12c1e603d7340cdeb907756e977c2fc))
- **config:** discover `.config/panache.toml`
  ([`0d9a44f`](https://github.com/jolars/panache/commit/0d9a44ffe8bcbeba8e6bf4985948d255dea483c0)),
  closes [#294](https://github.com/jolars/panache/issues/294)
- add JSON schema for configuration
  ([`5ae80bf`](https://github.com/jolars/panache/commit/5ae80bf1ebb75c2e41b2cf8115f301406af10816)),
  closes [#295](https://github.com/jolars/panache/issues/295)
- **editors:** toggle symbol publication via settings
  ([`fdf5a94`](https://github.com/jolars/panache/commit/fdf5a941dec8d51e6e1e9eafa4f9d34d3af1bff6)),
  closes [#297](https://github.com/jolars/panache/issues/297)

### Bug Fixes

- **ci:** pin linux-gnu binaries to a glibc 2.17 floor
  ([`a1dfa9e`](https://github.com/jolars/panache/commit/a1dfa9e8bb933d9286be32381c6869604fd70921)),
  fixes [#300](https://github.com/jolars/panache/issues/300)
- **cli:** anchor exclude/include at the config's directory
  ([`24b948d`](https://github.com/jolars/panache/commit/24b948dda03ddcbe3a951d02a999694deabb78e2))
- **config:** anchor flavor-overrides at the unified project dir
  ([`38f1a21`](https://github.com/jolars/panache/commit/38f1a21d194ddec0daff5925b98c576d810e14e9))
- **lsp:** floor citation completion window to char boundary
  ([`8b79812`](https://github.com/jolars/panache/commit/8b798128ec654354f14ed136a74517424db728f5)),
  fixes [#298](https://github.com/jolars/panache/issues/298)
- **parser:** strip list+bq prefix on line-block lookahead
  ([`280c6c1`](https://github.com/jolars/panache/commit/280c6c1774ab2b226c0018fcdc96bb03b4449643))
- **parser:** use stripped content in def-list emit
  ([`a8ba276`](https://github.com/jolars/panache/commit/a8ba276990a2f73951017869c9846f6ed74299be))
- **parser:** strip list+bq prefix on fenced-code lookahead
  ([`bc0efc3`](https://github.com/jolars/panache/commit/bc0efc35168cd2b70bf54a50841e598fc37b6b1c))
- **linter:** resolve `#ref-<citekey>` anchors for cited keys
  ([`a0c0afd`](https://github.com/jolars/panache/commit/a0c0afd637fcb64d7c79ed430d7d42044e01af76)),
  closes [#296](https://github.com/jolars/panache/issues/296)
- **parser:** dispatch bq-in-listitem first-line HTML blocks
  ([`bc32e49`](https://github.com/jolars/panache/commit/bc32e492b9ea09f6ffe37b3aa23ba330ed632a5c))
- **parser:** dispatch bq-in-listitem first-line content
  ([`c1c0db5`](https://github.com/jolars/panache/commit/c1c0db50358dc02ae1ec6efe6f000e99eea89e35))
- **parser:** emit `BLOCK_QUOTE_MARKER` for bq continuations in footnotes
  ([`f24b787`](https://github.com/jolars/panache/commit/f24b787f28e4cff6307f739daf400cadfe8cf0af))
- interpret a-j alphabetical list as one list
  ([`bed78dd`](https://github.com/jolars/panache/commit/bed78dd0b42bd9dde99c60a2cc08be31b0f99507))

### Dependencies

- updated crates/panache-formatter to v0.6.1
- updated crates/panache-parser to v0.11.0

## [2.47.0](https://github.com/jolars/panache/compare/v2.46.0...v2.47.0) (2026-05-17)

### Features

- **linter:** add `footnote-ref-in-footnote-def` rule
  ([`5976e68`](https://github.com/jolars/panache/commit/5976e68fff3f18c85d70e0f88b9ced51ad0fbda2)),
  closes [#290](https://github.com/jolars/panache/issues/290)
- **linter:** add `heading-eaten-attrs` + `heading-strip-comments-residue`
  ([`966135d`](https://github.com/jolars/panache/commit/966135da659ecf8be64127c34dd26649941d958f)),
  closes [#288](https://github.com/jolars/panache/issues/288)
- **formatter:** trim trailing blanklines in fenced divs
  ([`6d2fe6c`](https://github.com/jolars/panache/commit/6d2fe6c55643fcffac29cfa3cda7b96198b71a7b))
- **formatter:** add `{lang}` and `{ext}` placeholders
  ([`b00c479`](https://github.com/jolars/panache/commit/b00c47954770af2e9b55fa2d65ef6fceee0d0904))
- **formatter:** add `""` as configurable external formatter
  ([`31c0bcb`](https://github.com/jolars/panache/commit/31c0bcb7c1b8d3434bcef78444a6a6ec356c79ad)),
  closes [#287](https://github.com/jolars/panache/issues/287)
- **linter:** add `crossref-as-link-target` rule
  ([`c2e649c`](https://github.com/jolars/panache/commit/c2e649c6f76e171a86c72e9e0b9053836b17ed7a)),
  closes [#285](https://github.com/jolars/panache/issues/285)
- **cli:** revert `--line-width` etc, add `--option`/`-o`
  ([`cd49506`](https://github.com/jolars/panache/commit/cd49506f4ab0f3408f3dcd9b1115b6bc1951736d))
- remove unused `blank-lines` option
  ([`c23da16`](https://github.com/jolars/panache/commit/c23da165baca58a69df2d124be3bd3eecf2a87cc))
- **cli:** add line width, wrap, and blankline to format
  ([`2f3e593`](https://github.com/jolars/panache/commit/2f3e593990a8ff98d7fed4ab45f97e04005a15b3))
- **cli:** add and honor `PANACHE_CACHE_HOME` env variable
  ([`96d3cd6`](https://github.com/jolars/panache/commit/96d3cd6ec7362bae29693f06f46aadd67bdbd432))

### Bug Fixes

- **parser:** treat footnote refs inside footnote-def bodies as text
  ([`1f37425`](https://github.com/jolars/panache/commit/1f37425d4d4007594ad43b54b05837e72702499e)),
  ref [#290](https://github.com/jolars/panache/issues/290)
- **formatter:** reflow `BRACKETED_SPAN` content
  ([`0aac341`](https://github.com/jolars/panache/commit/0aac3414f34136b92b834c55a01effca9a0f0784)),
  closes [#291](https://github.com/jolars/panache/issues/291)
- **parser:** lift bq + multi-line `<div>` open + same-line close
  ([`259241a`](https://github.com/jolars/panache/commit/259241a95794ec18165a53c4290a98d629a4b415))
- **parser:** lift multi-line `<div>` open + same-line close
  ([`61e1df1`](https://github.com/jolars/panache/commit/61e1df126ff0e1c6462ed420d874c8fad688acff))
- **parser:** widen `<div>` lift for depth-aware and unclosed shapes
  ([`c7e4830`](https://github.com/jolars/panache/commit/c7e483040224f355235d325e57147e13f468cddc))
- **parser:** lift same-line HTML block with trailing text
  ([`add805e`](https://github.com/jolars/panache/commit/add805e75b3845291cfe3a53df342ee68cd2a20c))
- **formatter:** collapse blank lines inside fenced divs
  ([`eb52b1e`](https://github.com/jolars/panache/commit/eb52b1ead93b6bf24a4b44f12a055f09a4d0ba56)),
  fixes [#286](https://github.com/jolars/panache/issues/286)
- **parser:** lift list-item Comment/PI trailing-text split
  ([`50b4b45`](https://github.com/jolars/panache/commit/50b4b45db76bbab613322fb8fb71e8ae3ceefa66))
- **parser:** demote indented isInlineTag to RawInline
  ([`c0cf92b`](https://github.com/jolars/panache/commit/c0cf92bb36876c433bd72968457453f15d77b5be))
- **projector:** strip RawBlock first-line indent
  ([`926096e`](https://github.com/jolars/panache/commit/926096e9e7e1ce23b0c4de5b2de07ab125d1d1b3))
- **parser:** bq-wrapped HTML comment/PI trailing split
  ([`af26bdd`](https://github.com/jolars/panache/commit/af26bdd9fa741d403da1596aa68b5651c4f8ddad))
- **parser:** split Pandoc HTML comment / PI trailing-text
  ([`3171eae`](https://github.com/jolars/panache/commit/3171eae255db17ce1cc0ae5e106b9d6f6689393a))
- **parser:** strip list-item indent for HTML-block lift
  ([`f19ec57`](https://github.com/jolars/panache/commit/f19ec57d3c074308d4160164c32fda0550e45116))
- **parser:** lift multi-line HTML blocks as list-item
  ([`faf5c85`](https://github.com/jolars/panache/commit/faf5c851d82f56022e9b8ce19683fffb17c0cb79))
- **parser:** lift same-line HTML block as sole list-item content
  ([`cb0a2c1`](https://github.com/jolars/panache/commit/cb0a2c1bc707b49a837ce20202eb6b4b59b6b76f))
- **parser:** route indented HTML close-tag bytes
  ([`82bc43d`](https://github.com/jolars/panache/commit/82bc43d54d10ac743c42a797c5f988229ff1af56))
- **parser:** keep HTML_BLOCK on standalone `</div>` close form
  ([`fe1cd9c`](https://github.com/jolars/panache/commit/fe1cd9c7bc4728bf1549da3037b15abe087d0fe6))
- **parser:** lift mutliline html tags with trailing bytes
  ([`ea463f3`](https://github.com/jolars/panache/commit/ea463f34fc935746a825ec8119433c37e96496cf))
- **parser:** structurally lift multi-line HTML opens
  ([`5d65a02`](https://github.com/jolars/panache/commit/5d65a02d996b350dd4b36b8eeb744228e828a5e0))
- **parser:** avoid HTML_BLOCK_DIV panic on multi-line div
  ([`5613174`](https://github.com/jolars/panache/commit/561317490a03a2ef439e51481273397515d6c179))
- **parser:** let blockquotes close lists properly
  ([`88ca2c2`](https://github.com/jolars/panache/commit/88ca2c22bb7eecee8383282a4488b764009c00cd)),
  closes [#292](https://github.com/jolars/panache/issues/292)
- **parser:** handle `:`-captions directly before `:::`
  ([`2f6a3ca`](https://github.com/jolars/panache/commit/2f6a3ca8c1c239101eddf409342e8dc6659d1fd6))

### Dependencies

- updated crates/panache-formatter to v0.6.0
- updated crates/panache-parser to v0.10.0

## [2.46.0](https://github.com/jolars/panache/compare/v2.45.0...v2.46.0) (2026-05-12)

### Features

- stop project root discovery walk on `.git`
  ([`b370865`](https://github.com/jolars/panache/commit/b370865bcae7c59be0c177d6b89404e7baec21d0))
- **lsp:** initiate root-dir walk from current file
  ([`52f52b7`](https://github.com/jolars/panache/commit/52f52b7857553afd2bfe57f4b4525b2412cf77d3))
- **lsp:** add completion for shortcodes
  ([`42280e5`](https://github.com/jolars/panache/commit/42280e5b791d362506c8da3353a238a5798d7d5f))
- **lsp:** add file path completion in `![]()` and `[]()`
  ([`1081475`](https://github.com/jolars/panache/commit/1081475a8fa3b67d0afb1ae2d850abd82039d7fb))
- **parser:** handle multi-line div tag blocks
  ([`5f350b4`](https://github.com/jolars/panache/commit/5f350b42111bcea7636c8a7283bc1c4fbe32c40e))

### Bug Fixes

- **cli+windows:** cleanly handle tmp file removal
  ([`d3aed21`](https://github.com/jolars/panache/commit/d3aed2123faa296b54b37eeaf1e32c5b2b31d6ff))
- **formatter:** don't strip `!expr` in hashpipe yaml
  ([`f03ca70`](https://github.com/jolars/panache/commit/f03ca702815cbafb54c0066b685ec6497ca968e4)),
  closes [#280](https://github.com/jolars/panache/issues/280)
- **parser:** lift bq messy-shape HTML bodies into CST
  ([`e923d7c`](https://github.com/jolars/panache/commit/e923d7c4ee8ca936a5a9d34a8b9190c35a28d7c9))
- **parser:** lift bq same-line HTML body into CST
  ([`1ba1b1e`](https://github.com/jolars/panache/commit/1ba1b1ea37dcdf7ecea15ecdf3ad7bb31af9ff33))
- **parser:** expose HTML_ATTRS for non-div strict-block tags in bq
  ([`2bd4542`](https://github.com/jolars/panache/commit/2bd4542bb8c7144523c6ec9894584b3038670315))
- **parser:** extend bq HTML lift to non-div and inline-block
  ([`8b88578`](https://github.com/jolars/panache/commit/8b8857897dd972b34aaacec47caa29477b155ed6))
- **parser:** lift bq-wrapped clean `<div>` body into CST
  ([`4bc4612`](https://github.com/jolars/panache/commit/4bc4612c08347607c605971e852fd3199dc850e6))
- **parser:** lift matched-pair inline-block HTML bodies into CST
  ([`f335b42`](https://github.com/jolars/panache/commit/f335b4218f39a99ba185ec27e0296ab67dc1bcad)),
  fix [#4](https://github.com/jolars/panache/issues/4)
- **parser:** lift multi-line non-div strict-block HTML opens into CST
  ([`59a5f91`](https://github.com/jolars/panache/commit/59a5f91aa763ec29cd1ccfca03b753d8ff106fb0))
- **parser:** lift non-div strict-block butted-close shapes into CST
  ([`98767ab`](https://github.com/jolars/panache/commit/98767ab92f3376e2eae79634c80bdaa4d868fecf)),
  fix [#4](https://github.com/jolars/panache/issues/4)
- **parser:** lift inner strict-block HTML elements into CST
  ([`3f6f644`](https://github.com/jolars/panache/commit/3f6f6448cb87154f2b8cb363a747fb50cc496a95))
- **projector:** lift empty `<div>` into structural CST walk
  ([`179a681`](https://github.com/jolars/panache/commit/179a681b12eedc54704d5e42826e36a0d8812ebf)),
  fix [#4](https://github.com/jolars/panache/issues/4)
- **projector:** strip blockquote markers from HTML block bodies
  ([`47e6c38`](https://github.com/jolars/panache/commit/47e6c386527daff8dff4ca30fed708ff2c762418))
- **parser:** lift same-line `<div>` shapes into CST
  ([`33b6297`](https://github.com/jolars/panache/commit/33b6297ffae9711a8459d1f0e0e60b2a2a2926c5))
- **parser:** lift messy `<div>` shapes into CST
  ([`4c03405`](https://github.com/jolars/panache/commit/4c034054f52275e33903e9b3f066e7fdf175743a))
- **parser:** lift inner `<div>` elements into CST
  ([`1b37801`](https://github.com/jolars/panache/commit/1b37801fc12e12dd57a239bc6a643527df640c27))
- **parser:** mirror Pandoc's `isInlineTag` for `<script>`
  ([`ba9c96f`](https://github.com/jolars/panache/commit/ba9c96f39e338300dac97347ea0bb8583e813a66))
- **parser,formatter:** don't escape `[`, `]`
  ([`26bbb1c`](https://github.com/jolars/panache/commit/26bbb1c5bd539c85108f63e79dbe7c29d24b5222))
- **parser:** capture citation inside reference
  ([`c6685f4`](https://github.com/jolars/panache/commit/c6685f48d886d014831e83a30c71593a5692687e)),
  closes [#278](https://github.com/jolars/panache/issues/278)
- **parser:** correctly merge unevenly indented lists
  ([`b661b61`](https://github.com/jolars/panache/commit/b661b61a50a72d302713e0fd5a50d3a1ab66e87f)),
  fixes [#277](https://github.com/jolars/panache/issues/277)
- **parser:** closer cannot interrupt under pandoc
  ([`74d333a`](https://github.com/jolars/panache/commit/74d333a0e473cfda655a92104584afb6a1df9f17))
- **parser:** don't let `<style>` tags interrupt under pandoc
  ([`b77db95`](https://github.com/jolars/panache/commit/b77db958480be7e049232860d6df10a961c980ce))
- **parser:** fix plain/paragraph handling for html in parser
  ([`d7745dd`](https://github.com/jolars/panache/commit/d7745ddcb720f8464225c16397c1c3ba4c51889f))
- **parser:** accept correct tags for Pandoc's closing-forms
  ([`7ab94d1`](https://github.com/jolars/panache/commit/7ab94d183cb794362acbe84f63eb6278063d8454))
- **parser:** match Pandoc on closing forms of inline blocks
  ([`525cdf4`](https://github.com/jolars/panache/commit/525cdf40b22e56d2cbcfd6c6bce146a1874c453d))
- **parser:** handle multi-line void open tag
  ([`05b369d`](https://github.com/jolars/panache/commit/05b369d072d2d243f59261b955c67672079561d5))
- **parser:** handle infinite recursion in incomplete tags
  ([`95c95bf`](https://github.com/jolars/panache/commit/95c95bfe918d786142bc18f2290c301518fe15c9))
- **parser:** handle Pandoc's void block tags
  ([`a327162`](https://github.com/jolars/panache/commit/a32716225851593bb1caa9308f24112ab18c660a))
- **parser:** handle context-aware block/inline dispatcher
  ([`1b8330d`](https://github.com/jolars/panache/commit/1b8330da6017c53a83ab460af4e9ecefeedcba96))
- **parser:** don't hardcode `<div` into CST
  ([`7c6515e`](https://github.com/jolars/panache/commit/7c6515e058b5df4eec014b2d1c604674d025d846))
- **parser:** fix dialect-divergence in pandoc/commonmark
  ([`3a81ac2`](https://github.com/jolars/panache/commit/3a81ac245dc758d41ce0682c8bab01e52b04f54d))
- **formatter:** don't skip `PLAIN` in second pass
  ([`a693f40`](https://github.com/jolars/panache/commit/a693f40488b6fa53726e70260cb66dce2853b5f9)),
  closes [#279](https://github.com/jolars/panache/issues/279)

### Dependencies

- updated crates/panache-formatter to v0.5.1
- updated crates/panache-parser to v0.9.0

## [2.45.0](https://github.com/jolars/panache/compare/v2.44.0...v2.45.0) (2026-05-09)

### Features

- **cli:** add `--verbose` flag and use it in `clean`
  ([`a92d441`](https://github.com/jolars/panache/commit/a92d4411ab609e11f2ce5e877b945d552e4a88ee)),
  closes [#272](https://github.com/jolars/panache/issues/272)
- **cli:** add a `--to pandoc-json` argument
  ([`b3f3785`](https://github.com/jolars/panache/commit/b3f378558ef9dab11beb15c6e2ff85cfdbffec28)),
  closes [#269](https://github.com/jolars/panache/issues/269)
- **parser:** gate html declarations on dialect
  ([`9e0b645`](https://github.com/jolars/panache/commit/9e0b64561f39ebf7856263058947a27c7022dde8))
- **parser:** parser inline spans granularly
  ([`03333d2`](https://github.com/jolars/panache/commit/03333d241000a0cbea6648967bf08fd940b4e0ab))
- **parser:** add depth-aware html block parsing
  ([`2a5dcac`](https://github.com/jolars/panache/commit/2a5dcace3361acb49c222b5bdcf3ef28d3dd8e8b))

### Bug Fixes

- **parser:** add commonmark-ascii fix
  ([`4cfcd1c`](https://github.com/jolars/panache/commit/4cfcd1cdcc4575906faffc21b86fa1f7f52a5cb9))
- **parser,linter:** introduce `HTML_DIV_BLOCK` parsing
  ([`3962e03`](https://github.com/jolars/panache/commit/3962e0329a83feb5bfbdef84fd3bf52527e7af58)),
  closes [#263](https://github.com/jolars/panache/issues/263)
- **linter:** fix undefined-anchor false positive on brackspans
  ([`0b1a15a`](https://github.com/jolars/panache/commit/0b1a15a5806a483b577cb6ad95aebf02898a5495)),
  ref [#263](https://github.com/jolars/panache/issues/263)
- correctly parser trailing attributes in equations
  ([`492306f`](https://github.com/jolars/panache/commit/492306f2cdaa35ef64b6e43b914797555f5681d9))
- **parser:** parse references in captions
  ([`eb29a9d`](https://github.com/jolars/panache/commit/eb29a9d1dfb44c6d9626570e2015eb7898ca166e))

### Dependencies

- updated crates/panache-formatter to v0.5.0
- updated crates/panache-parser to v0.8.0

## [2.44.0](https://github.com/jolars/panache/compare/v2.43.1...v2.44.0) (2026-05-07)

### Features

- **linter:** add `undefined-achor` rule
  ([`729d6be`](https://github.com/jolars/panache/commit/729d6be461ab981285fb07406a46091735cec894)),
  closes [#263](https://github.com/jolars/panache/issues/263)
- **cli:** report if no autofix is available with `--fix`
  ([`fb8e20b`](https://github.com/jolars/panache/commit/fb8e20bab922f831976e20e87bab834185bcf196))
- add dprint plugin crate
  ([`d4b5fc5`](https://github.com/jolars/panache/commit/d4b5fc5df454e89a54c0b9fb5bd9e7518fe35f2d))
- **cli:** add `--flavor` argument to set flavor
  ([`7d84561`](https://github.com/jolars/panache/commit/7d84561ac869c1321fc97a11ecd1fdaf630623e8)),
  closes [#262](https://github.com/jolars/panache/issues/262)
- **cli:** allow `-` as argument for stdin
  ([`c720c2e`](https://github.com/jolars/panache/commit/c720c2e920d078fa16fd8b987b54dc1c23881447))

### Bug Fixes

- **cli,linter:** only report and write if there are fixes
  ([`b8255b7`](https://github.com/jolars/panache/commit/b8255b7f8d9f92df511f2a448848e667152cbb32))
- don't overwrite flavor
  ([`84364a4`](https://github.com/jolars/panache/commit/84364a4abfcf10193f57e416d32a8b7685790da0))

## [2.43.1](https://github.com/jolars/panache/compare/v2.43.0...v2.43.1) (2026-05-06)

### Bug Fixes

- **editors:** vsix publishing step
  ([`a0d602c`](https://github.com/jolars/panache/commit/a0d602c4203cf7cf202d013ceef60ae38c3aa835))

## [2.43.0](https://github.com/jolars/panache/compare/v2.42.0...v2.43.0) (2026-05-06)

### Features

- **linter:** add rule for stray fenced div markers
  ([`3b6ebe9`](https://github.com/jolars/panache/commit/3b6ebe9a12f99adefeba1452eec681a54fc20e88)),
  closes [#255](https://github.com/jolars/panache/issues/255)
- **linter:** flag near-misses too in html entity rule
  ([`ce47752`](https://github.com/jolars/panache/commit/ce477525b03f52927cd7c0ef5b89747df6069984)),
  closes [#251](https://github.com/jolars/panache/issues/251)
- **editors:** bundle binaries in VSIX extension
  ([`8a98d01`](https://github.com/jolars/panache/commit/8a98d014aaa6d50779bf944656b0350cd445a2d5))

### Bug Fixes

- enable `autolinks` for GFM
  ([`aeda13c`](https://github.com/jolars/panache/commit/aeda13cdc71a002bf0326cab9c1354abec321b2a)),
  closes [#258](https://github.com/jolars/panache/issues/258)

### Dependencies

- updated crates/panache-parser to v0.7.1

## [2.42.1](https://github.com/jolars/panache/compare/v2.42.0...v2.42.1) (2026-05-05)

### Bug Fixes

- **editors:** remove links in docs to pass vs code check
  ([`f9240fb`](https://github.com/jolars/panache/commit/f9240fb2b478ad136359625ed898c587bc82eaa0))

## [2.42.0](https://github.com/jolars/panache/compare/v2.41.1...v2.42.0) (2026-05-05)

### Features

- **linter:** add linting rule for bad HTML entities
  ([`93aa280`](https://github.com/jolars/panache/commit/93aa2804dcd6d874d2c02b149ecead83233d9bc0)),
  closes [#251](https://github.com/jolars/panache/issues/251)
- wire new reference impl into salsa and CST
  ([`3ba22c1`](https://github.com/jolars/panache/commit/3ba22c1700591cd6d1c173d74416c97987a33fa0))
- add `parse_with_refdefs` and `UNRESOLVED_REFERENCE`
  ([`e6c17fb`](https://github.com/jolars/panache/commit/e6c17fb6f2903c74bbe547b19200abcb381dcc4d))
- **cli:** add `panache parse --to pandoc-ast` output mode
  ([`f0f9ace`](https://github.com/jolars/panache/commit/f0f9acea550e60356a1a35a0f3fa82d4700642c9))
- **parser:** expose pandoc-native projector as public API
  ([`5b79b92`](https://github.com/jolars/panache/commit/5b79b92647fe889fcd1179e1145902bb4588f22e))
- **editors:** add `executableStrategy`, deprecate old options
  ([`884a3c4`](https://github.com/jolars/panache/commit/884a3c4d851904b01f5644ad1ca350f013636247))
- **editors:** add log-level setting
  ([`a6cf4c7`](https://github.com/jolars/panache/commit/a6cf4c711074073ce7e71046806edebdbad058fd))
- **editors:** add restart server command
  ([`ab5cfb0`](https://github.com/jolars/panache/commit/ab5cfb043bf56586952f726b4344b71eb8d7604a))
- **editors:** register as default formatter for rmd & qmd
  ([`889d640`](https://github.com/jolars/panache/commit/889d640d165a5b7eb98caf5424b2573a486e1720))

### Bug Fixes

- **parser:** degrade unresolved bracket if inner emph leaks
  ([`e1c291b`](https://github.com/jolars/panache/commit/e1c291b0b2f478324e91e90e4895333d099c89e9)),
  closes [#250](https://github.com/jolars/panache/issues/250)
- handle ambiguous markers and indented code block
  ([`8d3db6d`](https://github.com/jolars/panache/commit/8d3db6d5937137ae825523f0f8141edcdd200fa4))
- **parser:** allow drift tolerance for list parsing
  ([`1836a7b`](https://github.com/jolars/panache/commit/1836a7b748c127ffe794a137df91940f30567382)),
  closes [#246](https://github.com/jolars/panache/issues/246)
- **formatter:** handle nexted list with same line marker
  ([`8d0653a`](https://github.com/jolars/panache/commit/8d0653a69c1dda3b3a0f07a813c7a44e4efe3766)),
  closes [#247](https://github.com/jolars/panache/issues/247)
- **parser:** handle tilde-fences dispatch correctly
  ([`519abd1`](https://github.com/jolars/panache/commit/519abd1c12dff37331e9aad3d2baefe4b7701fb9)),
  closes [#248](https://github.com/jolars/panache/issues/248)
- **cli:** link to correct reference page for rules
  ([`c807d70`](https://github.com/jolars/panache/commit/c807d70f8a2acc08cd04ca5a9eb921f071458b4b)),
  closes [#245](https://github.com/jolars/panache/issues/245)
- recursive into linst/blockquote/list
  ([`175d78e`](https://github.com/jolars/panache/commit/175d78e6ce5287578fe7c7ee5c3c079e674f2663))
- handle lazy-continuation for blockquote + list
  ([`4a490ff`](https://github.com/jolars/panache/commit/4a490ff25df2d09b8405aef3756a51f85b925e39))
- allow continuation list without blank line in definition
  ([`daed645`](https://github.com/jolars/panache/commit/daed645a295715108ad25a4c36f1d18bad00a57f))
- peek-ahead in blankline in blockquote
  ([`74adea6`](https://github.com/jolars/panache/commit/74adea62a08920d021c514ef4c58e92fca0a93f8))
- handle pandoc-commonmark divergence on html comments
  ([`ca301f9`](https://github.com/jolars/panache/commit/ca301f99a4dc74d7d40ad087d59f97928cff5fc4))
- handle same-line block quote marker
  ([`3c6c3dd`](https://github.com/jolars/panache/commit/3c6c3dd7739ed592d3f6e6c7305a9d616a953fb2))
- **parser:** handle direct list-in-lis correctly
  ([`5c6a4ae`](https://github.com/jolars/panache/commit/5c6a4ae6ac476232ef6040df586610cfc13f44ef))
- correctly handle definition inside footnote
  ([`3a30b05`](https://github.com/jolars/panache/commit/3a30b0588acb6a023389fc04604b0ff01d3d6ce4))
- correctly parse and format definition with bare list
  ([`72c9a2b`](https://github.com/jolars/panache/commit/72c9a2ba960eaf2431e2b81f9fc2f3ace5f1920b))
- parse and format headings inside lists
  ([`d7e714e`](https://github.com/jolars/panache/commit/d7e714ebab500156d6e5a3b5887173f9ea1e6402))
- **parser:** fix early-bail to not fire incor for strikeout
  ([`f486309`](https://github.com/jolars/panache/commit/f486309b4c32699be3beef9f181936f809ac3b10))
- **parser:** require two spaces after roman marker
  ([`8d7255f`](https://github.com/jolars/panache/commit/8d7255f1bd5476e7e8c0af50a932f1f7593afde4))
- **parser:** allow unindented block to follow atx heading
  ([`bf84aa1`](https://github.com/jolars/panache/commit/bf84aa1667655456ab45716fe0a9aa3110854d9e))
- **parser:** fix byte-order breakage in tilde-fenced code
  ([`18ca6c2`](https://github.com/jolars/panache/commit/18ca6c2bec5e46ee241df774e772f2e37105ed5a)),
  closes [#249](https://github.com/jolars/panache/issues/249)
- **editors:** update package lock file and get rid off uuid
  ([`b02ef2c`](https://github.com/jolars/panache/commit/b02ef2cf9f946500a07fdb421a0262062a47dcc5))

### Performance Improvements

- **lsp:** share salsa-cached refdef set across LSP keystroke parses
  ([`e1e2927`](https://github.com/jolars/panache/commit/e1e29278f41082d8d382fc2ba7470a8f7a45db47))

### Dependencies

- updated crates/panache-formatter to v0.4.2
- updated crates/panache-parser to v0.7.0

## [2.41.1](https://github.com/jolars/panache/compare/v2.41.0...v2.41.1) (2026-05-01)

### Bug Fixes

- **formatter:** extend block-token list
  ([`d087729`](https://github.com/jolars/panache/commit/d08772922a3b983612fb29e3f0a1ed90510a66ff)),
  closes [#238](https://github.com/jolars/panache/issues/238)
- **parser:** suppress nested links in Pandoc link text
  ([`b8e1c9a`](https://github.com/jolars/panache/commit/b8e1c9ad31bed5c6180c08c4de57faf81450e05e)),
  bugs [#1](https://github.com/jolars/panache/issues/1) and
  [#2](https://github.com/jolars/panache/issues/2)
- **parser:** handle Pandoc emphasis on the IR path
  ([`afa0ef5`](https://github.com/jolars/panache/commit/afa0ef5e3a202dae86ff1b4a282618b35a34f413))
- **parser:** finish milestone - full commonmark compliance
  ([`33a88e8`](https://github.com/jolars/panache/commit/33a88e89ac573872a0a7ec26ea9e9e5b0ace5d64))
- **parser:** implement IR algorithm
  ([`bb91c85`](https://github.com/jolars/panache/commit/bb91c850dbf790895ab01e233aacde1debd544a5))
- **formatter,parser:** handle setext in list
  ([`86494b5`](https://github.com/jolars/panache/commit/86494b57765e2c2a8eae7b1183018774bd99fecc))
- **parser:** fix emphasis parsing for cmark
  ([`de1b406`](https://github.com/jolars/panache/commit/de1b406bca16c390452cc9c3605a31edcbab28de))
- **parser:** handle empty maker followed by indented content
  ([`6a9b188`](https://github.com/jolars/panache/commit/6a9b188fc8ac53bb2130dc9cd3394919aaeeb839))
- **parser:** open inline blockquote for commonmark
  ([`a2ad903`](https://github.com/jolars/panache/commit/a2ad903f478552dbef53c374b441ebe802ab2eec))
- **parser:** handle rule of 5 cols for commonmark
  ([`dcb36e6`](https://github.com/jolars/panache/commit/dcb36e63801223549e038a39c009a0d2ecc9fcfb))
- **parser:** honor source-column tab stops
  ([`15ebe05`](https://github.com/jolars/panache/commit/15ebe058943fdb053d5a3eb1c7cd918d34fcb329))
- **parser:** make fenced code openers interrupt paragraphs
  ([`f9a3b50`](https://github.com/jolars/panache/commit/f9a3b5021900151d6d56998b2f68a9ef8d15c60a))
- **parser:** handle two tab cases in commonmark tests
  ([`3bf2140`](https://github.com/jolars/panache/commit/3bf2140dd4015e67abe7c6c0f7ba72484dd9d8e4))
- **parser:** don't allow links to contain links in cmark
  ([`52eb5f2`](https://github.com/jolars/panache/commit/52eb5f248ab8e817a3364eba62b2c06a7c9184b2))
- **parser:** handle last HTML block edge case
  ([`3a13337`](https://github.com/jolars/panache/commit/3a13337455a7c950d5692bd81297f2014ca4862a))
- **parser:** handle dialect-specific list item closing
  ([`c61f93b`](https://github.com/jolars/panache/commit/c61f93bddd5faa256edf412b9350a739d6b9fd6c))
- **parser:** handle last refdef dialect mismatch
  ([`245543b`](https://github.com/jolars/panache/commit/245543bbbb8ca87496e8aca7d881486731526b64))
- **parser:** handle last block quote discrepancy in cmark
  ([`0fce82a`](https://github.com/jolars/panache/commit/0fce82a7d7c8273d8d401ca4ef3920da31a70760))
- **parser:** correctly handle non-uniform list indents
  ([`f7750dd`](https://github.com/jolars/panache/commit/f7750dde57c23d8b9e531e370870a2a6b33b4540))
- **parser:** handle continuation in block quote better
  ([`2f209e5`](https://github.com/jolars/panache/commit/2f209e51b1d73e7abbad2b09b5bd435120f9f653))
- **parser:** implement better link scanning
  ([`eaca3a1`](https://github.com/jolars/panache/commit/eaca3a1323ac81b888a25b8572e77e0dbb2f4d69))
- **parser:** don't skip code spans in closer scan
  ([`687e908`](https://github.com/jolars/panache/commit/687e9087fd481679ac0161200a2cfacc91fdad94))
- **parser:** allow partial emphasis matching for commonmark
  ([`e172b52`](https://github.com/jolars/panache/commit/e172b52b6772df3a43d296f9c0e3ff8884f54e98))
- **parser:** recurse inte same-line nested lists markers
  ([`ac05e88`](https://github.com/jolars/panache/commit/ac05e88d7addd1e8eef3caa6bf2bf36568e67b66))
- **parser:** handle emphasis edge case
  ([`1b13a73`](https://github.com/jolars/panache/commit/1b13a73a970af4c2e8ac8d0a365bf5ec40b017ac))
- **parser:** improve cmark emphasis parsing
  ([`95b2811`](https://github.com/jolars/panache/commit/95b281120d7beafb3cfda494d4b7ec617784c717))
- **parser:** handle edge-cases for cmark emphasis
  ([`be57d7d`](https://github.com/jolars/panache/commit/be57d7d95343dec133c3b3955a752f407b35ad8c))
- maintain list markers for commonmark
  ([`084fc87`](https://github.com/jolars/panache/commit/084fc870805fa1fe8b4b36fcfe0c4b06f2a23a43))
- **parser:** relax indented-code opener
  ([`c0dcfb7`](https://github.com/jolars/panache/commit/c0dcfb7472c301afe2044dd461ca54966f78af06))
- **parser:** support multiline setext headings
  ([`4b4e1a3`](https://github.com/jolars/panache/commit/4b4e1a3b90e78c8ca0b981051d68dbf33805faad))
- **parser:** handle parser losslessnes from emphasis
  ([`0104a7c`](https://github.com/jolars/panache/commit/0104a7c390b60639de6ac823b03811004a2d3dce))
- **parser:** don't let `]` terminate a link inside code span
  ([`18e028d`](https://github.com/jolars/panache/commit/18e028dd2d28af7561f3b3bff67a265a2811323f))
- **parser:** fix parenthesis tracking
  ([`d37ba7d`](https://github.com/jolars/panache/commit/d37ba7d9c2e24918c049ed3014cb854d255c269f))
- **parser:** properly handle multilevel ref def
  ([`50f28f4`](https://github.com/jolars/panache/commit/50f28f47475a739732d2133667fc7e1b01990d9e))

### Performance Improvements

- **parser:** add IR-driven dispatch for Pandoc links/images
  ([`1e4227e`](https://github.com/jolars/panache/commit/1e4227e94e1c110f99a4e5185f3b13cdc58825d5))
- **parser:** add IR-driven dispatch for [text]{attrs}
  ([`cf50ec5`](https://github.com/jolars/panache/commit/cf50ec5c7d5572bad8a6b5989c34e7b0c593a12a))
- **parser:** add IR-driven dispatch for citations
  ([`9e826db`](https://github.com/jolars/panache/commit/9e826db3c488fecb821f42a22410a34297690b18))
- **parser:** add IR-driven dispatch for `[^id]` footnote refs
  ([`614221e`](https://github.com/jolars/panache/commit/614221e5b9d0d2819b50abdd6d499fd87509c8c2))
- **parser:** add IR-driven dispatch for`^[note]` and `<span>`
  ([`1b9e618`](https://github.com/jolars/panache/commit/1b9e61876896c36964dba36ffdc60bcf489c7309))
- **parser:** early-exit + scratch reuse
  ([`c2c0387`](https://github.com/jolars/panache/commit/c2c038771c2ff70cc3663185b8e64d862553cbdd))
- **parser:** add leading-byte gate
  ([`c851afe`](https://github.com/jolars/panache/commit/c851afe1866a9ee50214b10445ca2b03c11b5b91))
- **parser:** add byte-level blank-line check
  ([`7530c25`](https://github.com/jolars/panache/commit/7530c25d2843493ca1553ba8656ecba24a4032c8))
- **parser:** add byte-level link-suffix whitespace skips
  ([`89b31e4`](https://github.com/jolars/panache/commit/89b31e461d209f790435c13837aba3b30957aeda))
- **parser:** skip exclusion-mask pass when no brackets
  ([`92ec5db`](https://github.com/jolars/panache/commit/92ec5dbba1f579a1b128c4c2d7517e1f2841bd22))
- **parser:** byte-level is_blank_line on blank-check paths
  ([`fab385e`](https://github.com/jolars/panache/commit/fab385e81f0b9fa00c829ecd04a1fc338526c37b))
- **parser:** leading-byte gate in collect_refdef_labels
  ([`7058785`](https://github.com/jolars/panache/commit/7058785352d5a186320dee834c46e088318188f6))
- **parser:** zero-alloc Roman numeral check
  ([`ff4d3eb`](https://github.com/jolars/panache/commit/ff4d3ebd7362644e379c27e7569f4abd44538879))
- **parser:** leading-byte gates on hot block parsers
  ([`57f9f69`](https://github.com/jolars/panache/commit/57f9f6923e07d22b90b869389aa5bc466c53116f))
- **parser:** memchr-based code-span scan + zero-alloc
  ([`490d593`](https://github.com/jolars/panache/commit/490d59375234454c426078df2c352f6c583a0f57))
- **parser:** byte-level trim helpers on hot per-line paths
  ([`a63a02a`](https://github.com/jolars/panache/commit/a63a02a6b4257ef9b37abcd1af68209d6fd9842b))
- improve performance on the IR path
  ([`44d6d5b`](https://github.com/jolars/panache/commit/44d6d5b3cde148c76cb51210d1b329ec4977d013))

### Dependencies

- updated crates/panache-formatter to v0.4.1
- updated crates/panache-parser to v0.6.1

## [2.41.0](https://github.com/jolars/panache/compare/v2.40.0...v2.41.0) (2026-04-29)

### Features

- **parser:** handle inline HTML
  ([`5fb7272`](https://github.com/jolars/panache/commit/5fb727257c0b2d6385b22e29a64f2bde1d0196f4))
- add `Dialect` to untangle CommonMark from Pandoc
  ([`a1cb7df`](https://github.com/jolars/panache/commit/a1cb7df9ca8461f45db2b7f4efb50e57e8febce3))
- add npm package
  ([`a8e86b2`](https://github.com/jolars/panache/commit/a8e86b207af62119065a0de0274a653a8800381c))

### Bug Fixes

- **parser:** respect escapes inside reference definitions
  ([`2ec4025`](https://github.com/jolars/panache/commit/2ec402586d143d076041bcb5ebd44fd4fea0c95e))
- **parser:** allow fancy lists in core cmark, improve logic
  ([`191f636`](https://github.com/jolars/panache/commit/191f63671c2f3502be516f1f5f8ee506d8265d61))
- **parser:** don't allow ref defs to break paragraphs
  ([`b05e3f3`](https://github.com/jolars/panache/commit/b05e3f3afd58527992c9b4c6df4c91d60b6c821c))
- **parser:** allow breaks in reference links
  ([`7da4875`](https://github.com/jolars/panache/commit/7da487518a0ee90736e68247c887ce25a9d4484f))
- **parser:** for cmark, cap digits for lists at 1-9
  ([`39ba64b`](https://github.com/jolars/panache/commit/39ba64b9f6c7aab566150f58fe49641b79f7f740))
- **parser:** correctly handle empty list items
  ([`1143607`](https://github.com/jolars/panache/commit/11436073c2aa73badc411c3366195f65ad52c7a0))
- **parser:** properly handle fenced code inside list items
  ([`6b6ccdd`](https://github.com/jolars/panache/commit/6b6ccddcdc07940bdec2ee2ce4f3bda3e514a165))
- **parser:** make blanklines inside list item a loose list
  ([`23d7a90`](https://github.com/jolars/panache/commit/23d7a9042518bdbf51f0a368309fd91eb500d596))
- **parser:** handle ruler as only list item
  ([`a1004e6`](https://github.com/jolars/panache/commit/a1004e66c6a4e6404ded859a997405e24d85eb3e))
- **parser:** handle thematic breaks and setext headings
  ([`a02c3d5`](https://github.com/jolars/panache/commit/a02c3d50eaa038fc6c4ab0f5f20f28db3e28b8ef))
- **parser:** handle autolinks and blockquotes for cmark
  ([`b1cedd4`](https://github.com/jolars/panache/commit/b1cedd4f586ea53b7174a039d37f2160c1dcdfab))
- **parser:** handle HTML blocks for pandoc/commonmark
  ([`227648e`](https://github.com/jolars/panache/commit/227648e07760c65282372dab159ca50bb5e32f09))
- **parser:** handle pandoc/cmark difference in fenced code
  ([`b370edd`](https://github.com/jolars/panache/commit/b370eddfd66d67b4e4865b177729a78af5b27af2))
- **parser:** handle backslash escapes, autolinks, empty code
  ([`317b150`](https://github.com/jolars/panache/commit/317b150a07783e6b58c8f5de770c2da354af165b))
- **parser:** allow space after atx and any length setext
  ([`647d274`](https://github.com/jolars/panache/commit/647d2741bc95fcc901b831f26b2de3135b70d4f0))
- **parser:** enable `all_symbols_escapable` for commonmark
  ([`04c52d7`](https://github.com/jolars/panache/commit/04c52d7a20e0047c618a69f5b38e46f0f379df45))
- **formatter:** ensure blankline before header in commonmark
  ([`fd96f2a`](https://github.com/jolars/panache/commit/fd96f2a016d8b3177122d8734bdb96b3db9188dd))
- handle thematic breaks in commonmark correctly
  ([`f98fca0`](https://github.com/jolars/panache/commit/f98fca002c517d06a67c443d4c1e841ebe087842))
- **parser:** fix image link handling in commonmark
  ([`cac6004`](https://github.com/jolars/panache/commit/cac600484142950a97f77a3f3cf0cb8a67e2f21d))
- **parser:** preserve entity references in cmark
  ([`0ae7579`](https://github.com/jolars/panache/commit/0ae75793f54e59402a4d69f601b449ef681b7e25))
- **parser:** handle ATX headings in commonmark correctly
  ([`8c09c19`](https://github.com/jolars/panache/commit/8c09c19565292b363fafb1a08fd85a42c721d10d))
- **parser:** add extensions to commonmark flavor
  ([`59166ab`](https://github.com/jolars/panache/commit/59166ab00fc960b19a259ad31397eb50d541f69c))
- **parser:** don't emit synthethic token
  ([`a137fc4`](https://github.com/jolars/panache/commit/a137fc4d6352890a44ff47c247072be90077e8a0)),
  closes [#235](https://github.com/jolars/panache/issues/235)

### Dependencies

- updated crates/panache-formatter to v0.4.0
- updated crates/panache-parser to v0.6.0

## [2.40.0](https://github.com/jolars/panache/compare/v2.39.0...v2.40.0) (2026-04-27)

### Features

- **linter:** add adjacents footnote lint
  ([`9729418`](https://github.com/jolars/panache/commit/972941810bc18fe251b606e9d82c46e790952f7d)),
  closes [#229](https://github.com/jolars/panache/issues/229)

### Bug Fixes

- **parser:** include `~` in set of escapables
  ([`cfc0bfc`](https://github.com/jolars/panache/commit/cfc0bfcd5cf1e02fd7ef16b712d666df61e260b6)),
  closes [#231](https://github.com/jolars/panache/issues/231)
- **parser:** handle consecutive footnote definitions
  ([`e694627`](https://github.com/jolars/panache/commit/e694627654c497b66328d6062aa392af7337ce34))
- **linter:** gate lints by extensions
  ([`1a03e9b`](https://github.com/jolars/panache/commit/1a03e9b6b838602bc0fcce5b68d22b04ceca773c))
- **linter:** de-duplicate linter diagnostics
  ([`9c63e7e`](https://github.com/jolars/panache/commit/9c63e7ec8759759b9677c844528f82f12875c17d))
- **linter:** de-duplicate parsing calls, avoid extra parses
  ([`45407fe`](https://github.com/jolars/panache/commit/45407fedf049c2b127d40c6c4df7263af4a8cad1))

### Dependencies

- updated crates/panache-parser to v0.5.1

## [2.39.0](https://github.com/jolars/panache/compare/v2.38.0...v2.39.0) (2026-04-27)

### Features

- **cli:** make `--debug` actually useful in release builds
  ([`92a54ec`](https://github.com/jolars/panache/commit/92a54ecc087a10347a94fccfb7210dfdc345220f))
- **cli:** add `--quiet` command to suppress output
  ([`78818a1`](https://github.com/jolars/panache/commit/78818a18caace649d8eb064c1d5530c78b69a4e4)),
  closes [#221](https://github.com/jolars/panache/issues/221)
- **cli:** lint and format in parallel
  ([`c7560a0`](https://github.com/jolars/panache/commit/c7560a0fc3b68b694c7193dcb1a871537be1f1d4))

### Bug Fixes

- **formatter:** avoid quote character collisions
  ([`3c04c34`](https://github.com/jolars/panache/commit/3c04c3406eb4c84d1e1ef9a4dfe4051b33a6d111)),
  closes [#225](https://github.com/jolars/panache/issues/225)
- **cli:** disable color mode when `TERM=dumb`
  ([`eb8f12a`](https://github.com/jolars/panache/commit/eb8f12ab66e77d894cfe7c6b4488dfadcfb6f643)),
  fixes [#222](https://github.com/jolars/panache/issues/222)
- **parser:** emit empty cells for degenerate cells
  ([`095ada7`](https://github.com/jolars/panache/commit/095ada7da13f020de9856ae0ac06d2d441d451cd)),
  fixes [#224](https://github.com/jolars/panache/issues/224)

### Dependencies

- updated crates/panache-formatter to v0.3.0
- updated crates/panache-parser to v0.5.0

## [2.38.0](https://github.com/jolars/panache/compare/v2.37.0...v2.38.0) (2026-04-24)

### Features

- **cli:** default to global cache dir
  ([`52ed047`](https://github.com/jolars/panache/commit/52ed0470c8e7b8041a907bda5500a99a3acfeb47)),
  closes [#207](https://github.com/jolars/panache/issues/207)

### Bug Fixes

- **formatter:** don't break display math inside emphasis
  ([`d2eee34`](https://github.com/jolars/panache/commit/d2eee343d1e5099ca28a7a7dec50fb4aa9ca5f0b)),
  closes [#214](https://github.com/jolars/panache/issues/214)
- **formatter:** handle nested lists with continuation
  ([`185fa02`](https://github.com/jolars/panache/commit/185fa022db7e4c231bfddbe6efd01062033e948a)),
  closes [#212](https://github.com/jolars/panache/issues/212)
- **parser:** don't let definition list adopt trailing list
  ([`b2fba48`](https://github.com/jolars/panache/commit/b2fba48ab289b077a8d98c55152c61be7c978aa1))
- properly parse and format blockquote markers in deflist
  ([`b27eeb7`](https://github.com/jolars/panache/commit/b27eeb77aaf833aba1ab1370504b90b8a6e2d252)),
  closes [#209](https://github.com/jolars/panache/issues/209)
- **lsp:** only complete real `@`-type references
  ([`0419b45`](https://github.com/jolars/panache/commit/0419b45d2d42e2ad9cfe2a2019336d4937df1849))
- **formatter:** strip whitespace from code in list
  ([`b1b60c0`](https://github.com/jolars/panache/commit/b1b60c0e6e39b12d3143fee605a68b9057310f23))
- **parser:** allow Rcpp as known language in hahspipe parse
  ([`0fd5979`](https://github.com/jolars/panache/commit/0fd5979634810bbe2c42c238657b37b161d237a2))
- **lsp:** don't lowercase bib entries
  ([`2ee14d9`](https://github.com/jolars/panache/commit/2ee14d911931ec54cc33c7ac8d0c9efe5533fcbe))
- **formatter:** allow `Rcpp` as language for clang-format
  ([`521e087`](https://github.com/jolars/panache/commit/521e087f6dece4d09210249dc96c2db915b4975e))
- **linter:** correctly normalize bookdown equation label
  ([`dd7b736`](https://github.com/jolars/panache/commit/dd7b736bece825a27f122d586b9db3af85f74825))
- **lsp:** harden go-to-definition/reference triggers
  ([`16a9364`](https://github.com/jolars/panache/commit/16a936414b5425b5e44a6d5654a5cb6d3604ef12))
- **linter:** don't mix references with chunk labels
  ([`077db86`](https://github.com/jolars/panache/commit/077db86eac08e8766c200ff9e8b16479632a2743))
- handle UTF-8 boundary bug in table parsing
  ([`2c4e20f`](https://github.com/jolars/panache/commit/2c4e20f1039f97468879d083d87a878a09f79d96)),
  closes [#211](https://github.com/jolars/panache/issues/211)
- **parser:** correctly emit blanklines in tables/captions
  ([`0465f45`](https://github.com/jolars/panache/commit/0465f45dc437a7b8e0c751e672bc85e3806320d8)),
  closes [#210](https://github.com/jolars/panache/issues/210)

## [2.37.0](https://github.com/jolars/panache/compare/v2.36.0...v2.37.0) (2026-04-22)

### Features

- **formatter:** place table captions after the table
  ([`7d38d60`](https://github.com/jolars/panache/commit/7d38d604b314d2fb5645aea77fc34b1c2d23bdc7))
- **formatter:** use hanging indent for table captions
  ([`1234626`](https://github.com/jolars/panache/commit/1234626bce03c7e725426934ef5c289867e53137))
- **formatter:** use `:` as table caption prefix
  ([`618326a`](https://github.com/jolars/panache/commit/618326a97a5f1c2c178a2e2f508516f15b3d58d0))
- **formatter:** force one blankline after hashpipe options
  ([`68bba1b`](https://github.com/jolars/panache/commit/68bba1bec56cb0473a1de4b86c0f26f698a5f3fb)),
  closes [#115](https://github.com/jolars/panache/issues/115)

### Bug Fixes

- **parser:** don't parse caption as definition
  ([`e542c1f`](https://github.com/jolars/panache/commit/e542c1f59c3917feb885153590574eb22677818d))
- greedily consume table captions
  ([`58afc1c`](https://github.com/jolars/panache/commit/58afc1c2c27182a7e9768a1ff3f3b2b6e82531d5))
- **parser:** handle empty lines in hashpipe normalizer
  ([`51e6146`](https://github.com/jolars/panache/commit/51e614637bcd003f9970a546c540eaa92e0c3ea1)),
  closes [#201](https://github.com/jolars/panache/issues/201)
- **parser:** don't drop adjacent table caption
  ([`9144d63`](https://github.com/jolars/panache/commit/9144d636480e422378b929d0e03dd60cd31a719a)),
  closes [#200](https://github.com/jolars/panache/issues/200)
- **lsp:** handle nagivation URI correctly on windows
  ([`63f317e`](https://github.com/jolars/panache/commit/63f317e754e7362266a45cb9479d2e7c9536fdb1))
- **formatter:** correctly handle blanklines in blockquote
  ([`834757c`](https://github.com/jolars/panache/commit/834757c21a2844c27b46312a5a0ee0a7a003cc0d)),
  fixes [#199](https://github.com/jolars/panache/issues/199)
- **formatter:** handle blank line before fenced code
  ([`e7337fd`](https://github.com/jolars/panache/commit/e7337fdb4cece3a1cab45047b910cb43ac51efbc)),
  closes [#198](https://github.com/jolars/panache/issues/198)
- **formatter:** strip trailing whitespace in hashpipe flow
  ([`9757c2f`](https://github.com/jolars/panache/commit/9757c2fd16542f777e28c1cce3ce2b07e4f98d4d)),
  fixes [#194](https://github.com/jolars/panache/issues/194)
- **parser:** correctly parse deep list in blockquote
  ([`51484ac`](https://github.com/jolars/panache/commit/51484ac9b640278ea9eff860db6857cdcf07a931)),
  closes [#195](https://github.com/jolars/panache/issues/195)
- **formatter:** quote ambiguous labels in hashpipe conversion
  ([`e473944`](https://github.com/jolars/panache/commit/e4739441e3443dc8f6f50174bea14897a6b16f9a)),
  closes [#192](https://github.com/jolars/panache/issues/192)
- avoid wrapping on fancy markers in unsafe contexts
  ([`4de13dd`](https://github.com/jolars/panache/commit/4de13dd0fe44b9bb728d7aa22b772a2267cf060b)),
  closes [#193](https://github.com/jolars/panache/issues/193)
- **formatter:** handle citation spacing correctly
  ([`543aa46`](https://github.com/jolars/panache/commit/543aa46cc0ebbe3073e1eeda01b04bb058cd9d66)),
  ref [#193](https://github.com/jolars/panache/issues/193)
- **formatter:** don't collapse whitespace in hashpipe yaml
  ([`5d4b5d2`](https://github.com/jolars/panache/commit/5d4b5d2f60ef85a0ba557c62804795bd22f6f378)),
  closes [#185](https://github.com/jolars/panache/issues/185)
- **parser:** handle varying indentation for blockquotes
  ([`cdd3eec`](https://github.com/jolars/panache/commit/cdd3eec2c4b555476ed96d5c02dfd3a056876e86)),
  closes [#186](https://github.com/jolars/panache/issues/186)
- **formatter:** add list markers to unsafe wrappers
  ([`a7f1ed5`](https://github.com/jolars/panache/commit/a7f1ed514e33d956ca6892f9e6bf005f7c08ce6a)),
  closes [#187](https://github.com/jolars/panache/issues/187)
- **formatter:** normalize scalars to avoid idempotency issue
  ([`da9e3a0`](https://github.com/jolars/panache/commit/da9e3a0117bd152a1bb5407212168f0ed0640b17)),
  closes [#189](https://github.com/jolars/panache/issues/189)
- **parser:** accept empty headings
  ([`d081dd7`](https://github.com/jolars/panache/commit/d081dd72b5537b55ccb047879732ebf51df6ee4c))
- **parser:** properly handle adjacent tables
  ([`6206623`](https://github.com/jolars/panache/commit/6206623319b1a545fceedc67f5f6fa2596d9c1d8))
- **parser:** don't treat `:` table caption as def list
  ([`a287631`](https://github.com/jolars/panache/commit/a287631f90a0707b337f1d4438bb4bb9f8a28475))
- **parser:** handle bare URI in gfm flavor properly
  ([`2559a99`](https://github.com/jolars/panache/commit/2559a9958f70b4ba17abedc20a4c20bc85779053)),
  closes [#197](https://github.com/jolars/panache/issues/197)
- **parser:** fix logic around `blank_before_header`
  ([`c8f48c9`](https://github.com/jolars/panache/commit/c8f48c9ad69d3a3780a1a6ef2b300af203960eed))
- **parser:** handle bare `#|` comments
  ([`1a7d009`](https://github.com/jolars/panache/commit/1a7d009e08a964b059aae40241f70e28b30c5639)),
  fixes [#188](https://github.com/jolars/panache/issues/188) and
  [#190](https://github.com/jolars/panache/issues/190)

## [2.36.0](https://github.com/jolars/panache/compare/v2.35.0...v2.36.0) (2026-04-19)

### Features

- support smart punctuation
  ([`926a4c8`](https://github.com/jolars/panache/commit/926a4c80ed854f5a0afdfdae4d512adf91840525)),
  closes [#182](https://github.com/jolars/panache/issues/182)
- fallback to latest available release
  ([`008fe36`](https://github.com/jolars/panache/commit/008fe36721b32b92650fc79f441d5b867d7ea24d))

### Bug Fixes

- avoid special normalization of yaml and hashpipe items
  ([`d8bfb76`](https://github.com/jolars/panache/commit/d8bfb760e457d31bbec3ccebb4fb2089940a9377))
- **formatter:** handle list-in-blockquote idempotency issue
  ([`3d20ce4`](https://github.com/jolars/panache/commit/3d20ce4b198e7eadeccf071f76751f4898501f01)),
  closes [#177](https://github.com/jolars/panache/issues/177)
- handle idempotency in hashpipe yaml reconstruction
  ([`b28d675`](https://github.com/jolars/panache/commit/b28d675595ea314d18ce20bc0f50c2da45fc497f)),
  closes [#172](https://github.com/jolars/panache/issues/172)
- **parser:** parse display math over paragraph boundary
  ([`b5c9be2`](https://github.com/jolars/panache/commit/b5c9be2fc8d685df46bcf7cc81625337df53b029)),
  closes [#176](https://github.com/jolars/panache/issues/176)
- **parser:** handle utf-8 slicing in inline spans
  ([`8ccfe5c`](https://github.com/jolars/panache/commit/8ccfe5cee410162c84f85053528b5f829dc85c81)),
  closes [#175](https://github.com/jolars/panache/issues/175)
- **parser:** flush list-item inline buffer
  ([`a49179b`](https://github.com/jolars/panache/commit/a49179b14dbb6e753c2a2505a19df8c4e1d80afa)),
  closes [#174](https://github.com/jolars/panache/issues/174)
- **parser:** enable `inline_link` for GFM flavor
  ([`8059792`](https://github.com/jolars/panache/commit/805979269e898a4f28faddd15dcd07f2593f37ab)),
  closes [#171](https://github.com/jolars/panache/issues/171)
- update cargo lock file
  ([`3fc4d9b`](https://github.com/jolars/panache/commit/3fc4d9bf9c6a33af44de24fbcfc92e0843345a84))

## [2.35.0](https://github.com/jolars/panache/compare/v2.34.0...v2.35.0) (2026-04-16)

### Features

- add info-level debugging logs for external formatters
  ([`6228b55`](https://github.com/jolars/panache/commit/6228b5528121b2c2c27f51f1778b7a3e7bf024e4))

### Bug Fixes

- switch back to `v*` tagging for main program
  ([`9adc923`](https://github.com/jolars/panache/commit/9adc923ba70f396464cacf90dcaf50678a8c03b7))
- **parser:** handle utf-8 properly
  ([`92da1cd`](https://github.com/jolars/panache/commit/92da1cd74108f1576a846287ee3c098c04614b1d)),
  closes [#164](https://github.com/jolars/panache/issues/164)
- **lsp:** remove extra space in tasklist-bullet list action
  ([`6cc80b3`](https://github.com/jolars/panache/commit/6cc80b3eb8dd52a3b6e97a09133a8f54e905fb72))
- **lsp:** convert to actual task list
  ([`233f47c`](https://github.com/jolars/panache/commit/233f47c9bd73f4b6db6bcbe0ea52cd10da75ddb3))
- **parser:** handle utf-8 properly
  ([`92da1cd`](https://github.com/jolars/panache/commit/92da1cd74108f1576a846287ee3c098c04614b1d)),
  closes [#164](https://github.com/jolars/panache/issues/164)
- switch back to `v*` tagging for main program
  ([`9adc923`](https://github.com/jolars/panache/commit/9adc923ba70f396464cacf90dcaf50678a8c03b7))
- switch back to `v*` tagging for main program
  ([`9adc923`](https://github.com/jolars/panache/commit/9adc923ba70f396464cacf90dcaf50678a8c03b7))

## [2.34.0](https://github.com/jolars/panache/compare/panache-v2.33.1...panache-v2.34.0) (2026-04-14)

### Features

- allow auto-flavor for `.{R,r}markdown`
  ([27f3877](https://github.com/jolars/panache/commit/27f38777974426077937d91755be6c5cd9802f82))
- **linter:** add rule for unused labels
  ([a9d88d1](https://github.com/jolars/panache/commit/a9d88d150ddee9c3c9ef93516f88fb205e0d4430))
- **linter:** consider references across project
  ([2b687dc](https://github.com/jolars/panache/commit/2b687dc137db986710214eb6735ad9dcc4ae7e70))
- **lsp:** support go-to-references for footnote definition
  ([3d6e9f8](https://github.com/jolars/panache/commit/3d6e9f8a133dd4577effb11ba6a408bec3c1b599))

### Dependencies

- The following workspace dependencies were updated
  - dependencies
    - panache-parser bumped from 0.2.1 to 0.3.0

## [2.33.1](https://github.com/jolars/panache/compare/panache-v2.33.0...panache-v2.33.1) (2026-04-14)

### Bug Fixes

- **formatter:** avoid reflow-induced reparsing
  ([388b288](https://github.com/jolars/panache/commit/388b28841643b0af9f2e215e482942fe7b40b2b0)),
  closes [#134](https://github.com/jolars/panache/issues/134)
- **formatter:** prevent reinterpreting parse avoiding wrap
  ([fbf7733](https://github.com/jolars/panache/commit/fbf7733cba9d49a47b116e20e3297697bd36f501))
- **parser:** handle deep indentation and roman nos in list
  ([04b80f5](https://github.com/jolars/panache/commit/04b80f56f09801a9cfa1449c0f5e39670c9b6cfe)),
  closes [#143](https://github.com/jolars/panache/issues/143)
- **parser:** handle deep roman list and quotation
  ([b7aac81](https://github.com/jolars/panache/commit/b7aac81dc67bd38a04238d047d2b4c23d1214992)),
  closes [#137](https://github.com/jolars/panache/issues/137)
- **scripts:** correctly resolve tag in installation scripts
  ([5b474fc](https://github.com/jolars/panache/commit/5b474fc6abf0de21b3a2a192796297eab3eb88fa))

### Reverts

- "chore: don't include component in tag for root release"
  ([eb9e15f](https://github.com/jolars/panache/commit/eb9e15fd76ec601c1d01100218f804a36fdcdceb))

### Dependencies

- The following workspace dependencies were updated
  - dependencies
    - panache-parser bumped from 0.2.0 to 0.2.1

## [2.33.0](https://github.com/jolars/panache/compare/panache-v2.32.0...panache-v2.33.0) (2026-04-13)

### Features

- **cli:** add `--report` argument for `debug` command
  ([55f3489](https://github.com/jolars/panache/commit/55f3489272956e0dd593afdc72f03e62fd7d9db6))
- **formatter:** normalize non-breaking spaces to `\`
  ([8c1756b](https://github.com/jolars/panache/commit/8c1756bd4f3b2865f1e8e70a1091428b9652a75f))

### Bug Fixes

- **cli:** change `RUFF_CACHE_DIR` to `PANACHE_CACHE_DIR`
  ([644480b](https://github.com/jolars/panache/commit/644480b4ba7e2866bd662677329717d579055d12))
- **formatter:** don't allow `([@sec](https://github.com/sec))` to wrap to new
  line
  ([215a9c1](https://github.com/jolars/panache/commit/215a9c19ba5ce2fefb65470680891142250e1ba8)),
  closes [#138](https://github.com/jolars/panache/issues/138)
- **formatter:** fix block quote marker leakage into emphasis
  ([b5deeb3](https://github.com/jolars/panache/commit/b5deeb3e2feedb141f41db70b0ced2a18a3c6b22))
- **formatter:** improve citation and hashpipe handling
  ([768c741](https://github.com/jolars/panache/commit/768c741fcd30134ed19f6e27f5bdf2ffe32bacdc))
- **formatters:** use proper extensions for external format
  ([9fd9ab9](https://github.com/jolars/panache/commit/9fd9ab9cbcb9fe860341ba210f900847089d9376))
- **parser:** fix continuation detection in indented context
  ([4f1e51d](https://github.com/jolars/panache/commit/4f1e51d7fd0b8cc795747b95f3c223826832c9d7)),
  closes [#139](https://github.com/jolars/panache/issues/139)
- **parser:** fix losslessness bug in grid table parsing
  ([28f47dd](https://github.com/jolars/panache/commit/28f47dd0f66873fc092551520f9a356f038a431f)),
  closes [#132](https://github.com/jolars/panache/issues/132)
- **parser:** fix missing whitespace in nested fenced code
  ([426aa87](https://github.com/jolars/panache/commit/426aa87d70bf6b4ca7cf79853cdf2cf557e498de))
- **parser:** mitigate infinite recursion in line block
  ([612dc80](https://github.com/jolars/panache/commit/612dc80fc8adeeadcfe72ebf82ac332e00236347))
- **parser:** mitigate UTF-8 panic in hashpipe path
  ([26c702d](https://github.com/jolars/panache/commit/26c702dd0f66f8e3e36a7476e813eea3bc5ab2ee)),
  closes [#135](https://github.com/jolars/panache/issues/135)
- **parser:** preserve nonbreaking spaces in parser
  ([8c1756b](https://github.com/jolars/panache/commit/8c1756bd4f3b2865f1e8e70a1091428b9652a75f))
- **parser:** properly handle blandlines inside display math
  ([1e37724](https://github.com/jolars/panache/commit/1e377246d634c75abfcb9c77f7a142dd6d8e82ac)),
  closes [#130](https://github.com/jolars/panache/issues/130)

### Performance Improvements

- **parser:** move inline math tracking into container stack
  ([5df8308](https://github.com/jolars/panache/commit/5df8308a7f840ad22f86c254668b7725c9a4d03a))

### Reverts

- "chore(release): release 2.33.0 `[skip ci]`"
  ([01ac037](https://github.com/jolars/panache/commit/01ac037dc55b39ddcda83f5243e5e3a0192314fd))
- "ci: update smoke test"
  ([93c2ae9](https://github.com/jolars/panache/commit/93c2ae99fd39efd253c1644f7037689f72e54847))

### Dependencies

- The following workspace dependencies were updated
  - dependencies
    - panache-parser bumped from 0.1.0 to 0.2.0

## [2.32.0](https://github.com/jolars/panache/compare/v2.31.0...v2.32.0) (2026-04-09)

### Features

- **config:** more presets and add metadata
  ([8623393](https://github.com/jolars/panache/commit/86233937384c9e0e90db1517381d22f7963b8c80))
- **editors:** add Zed extension
  ([c87e45d](https://github.com/jolars/panache/commit/c87e45da91dc856f60c5fd558511e732363218c4)),
  closes [#102](https://github.com/jolars/panache/issues/102)
- **formatter:** contextual abbreviaton rules for wrapping
  ([1cf1a57](https://github.com/jolars/panache/commit/1cf1a57b7caf4b4f95d470b589397a58ec3af7f2))
- **formatter:** indent tables by two spaces
  ([864cc25](https://github.com/jolars/panache/commit/864cc251cb83086b107c7ed72d148b01d5134840)),
  closes [#89](https://github.com/jolars/panache/issues/89)
- **formatter:** presets for sqlfmt, alejandra, etc
  ([75f3df3](https://github.com/jolars/panache/commit/75f3df3e7440bbbe7c7f2ba00f3c12a08c1dbe74))
- **formatter:** reinstate wrapping in footnotes
  ([6bc8be1](https://github.com/jolars/panache/commit/6bc8be13e2b3b0f4b075862661154a238eb064bf))
- **formatter:** wrap table captions
  ([84a7fd1](https://github.com/jolars/panache/commit/84a7fd1d1b60f3c389b6a4e4962867ed6f02d191))
- implement caching for linting and formatting
  ([db37713](https://github.com/jolars/panache/commit/db3771361f59e6c4ce2761a483a7798944e29251))

### Bug Fixes

- **cli:** unify missing linters/formatters
  ([20c06c7](https://github.com/jolars/panache/commit/20c06c727b79d01b61c86f2770dd344953b84b66))
- **formatter:** fix idempotency issue with lists and images
  ([9a4c5ae](https://github.com/jolars/panache/commit/9a4c5aeeec143728e507619478eca7ba537bf862))
- **formatter:** handle idempotency issues in YAML, divs
  ([100f94c](https://github.com/jolars/panache/commit/100f94c46cc4b6c9c6499b9ddd4e253a181f3770))
- **formatter:** handle inline footnote newline wrapping
  ([b65a1f2](https://github.com/jolars/panache/commit/b65a1f29ceba4de39eb570f796c646fb97188954))
- **formatter:** setup proper rules for sentence wrapping
  ([4227f3a](https://github.com/jolars/panache/commit/4227f3a5079c311498f366f845787bdda34a9f4d)),
  closes [#113](https://github.com/jolars/panache/issues/113)
- **formatter:** treat code as non-breakable in sentence wrap
  ([482fe61](https://github.com/jolars/panache/commit/482fe6109ad677444b07615f1c6f246d0d2973a7))
- **formatter:** use pandoc blankline normalization in divs
  ([8491e97](https://github.com/jolars/panache/commit/8491e97936858294e6e9c21483fe9dd18f763efb))
- **formatting:** slacken non-breaking code logic
  ([131bc56](https://github.com/jolars/panache/commit/131bc56d239f1efee77bbef0e1d2c8812efd8a7b))
- **linter:** pass explicit shell dialect for shellsheck
  ([2d8c065](https://github.com/jolars/panache/commit/2d8c0658607aa221d0b61d27b9d521cb74f774ce))
- **parser:** handle complex fenced div case
  ([34e6e8c](https://github.com/jolars/panache/commit/34e6e8cae92836b66c998cc03a19ca3f92f5cd9a))
- workaround ambiguous fenced div idempotency
  ([19409ce](https://github.com/jolars/panache/commit/19409cea9be2bbb47ca2457364d8d4ce1a2a0a6a))

## [2.31.0](https://github.com/jolars/panache/compare/v2.30.0...v2.31.0) (2026-04-02)

### Features

- **linter:** add ruff as external linter
  ([a0506b6](https://github.com/jolars/panache/commit/a0506b655b62d792e444e13767427749b2929819))
- **linter:** add support for eslint external linter
  ([4d51e97](https://github.com/jolars/panache/commit/4d51e9770f34bbd7d03934f6a7d2a5d55519860b))
- **linter:** attach notes to external lints
  ([954dbd9](https://github.com/jolars/panache/commit/954dbd97da2c62cd428d55320394a59513a14cd9))
- **linter:** restrict external linters by language
  ([92a812c](https://github.com/jolars/panache/commit/92a812c97c9d43b4488112a92d603c08e1254582))
- **linters:** support shellsheck as external linter
  ([6875102](https://github.com/jolars/panache/commit/6875102689d40c8e939806513dc683a035400353))
- **linter:** support clippy as external linter
  ([db3340f](https://github.com/jolars/panache/commit/db3340f6b8bd916b89c8e19ceb9ff1e276dc7ca5))
- **linter:** support shellsheck as external linter
  ([e84c323](https://github.com/jolars/panache/commit/e84c3238881d6b008c7252c3fc618bf7d44ef9f8))
- **linter:** support staticcheck as external linter
  ([d665b04](https://github.com/jolars/panache/commit/d665b046bc4cfc0612e1af295fceb84c4636432c))
- **lsp:** add source action for linting
  ([01722b3](https://github.com/jolars/panache/commit/01722b3dfae018a49b70f75203fb0573684f30a0))
- **lsp:** use exact mappings for code action on ext linter
  ([5b905ef](https://github.com/jolars/panache/commit/5b905ef2db5381a1940c96442c15152a193adc9e))

### Bug Fixes

- **formatter:** honor wrapping mode in lists
  ([7fbba26](https://github.com/jolars/panache/commit/7fbba26b096829e7f5f50e7facb68deaea437a01)),
  closes [#103](https://github.com/jolars/panache/issues/103)
- **linter:** gate notes on linter path (external/internal)
  ([498ec8a](https://github.com/jolars/panache/commit/498ec8ab43329948613d300c365322552dccd164))

## [2.30.0](https://github.com/jolars/panache/compare/v2.29.0...v2.30.0) (2026-04-01)

### Features

- **lsp:** add hover preview for equations
  ([ea5f8b0](https://github.com/jolars/panache/commit/ea5f8b02533f1d0678bade3be395bb3ce90fe251))
- **parser,lsp:** support bookdown equation references
  ([bb1946b](https://github.com/jolars/panache/commit/bb1946b24d5568357ce9497aba87e956235aea07))

### Bug Fixes

- **formatter:** preserve non-breaking spaces
  ([e0861db](https://github.com/jolars/panache/commit/e0861db6983b4a0a60ac1362cb3c459e263adba7))
- **linter:** canonicalize absolute path to project root
  ([8362c9e](https://github.com/jolars/panache/commit/8362c9e038051dabea4502bed3cc67240541bbff))
- **parser,formatter:** handle inline executable code
  ([a2ba2f9](https://github.com/jolars/panache/commit/a2ba2f9ae38fea310985d5c525ceb7291a7f53d2))
- **parser:** catch headings after yaml with no blankline
  ([ba61c32](https://github.com/jolars/panache/commit/ba61c321f7353afb82e9a16627c446644e2ced51))
- unify cross-reference resolution
  ([c324753](https://github.com/jolars/panache/commit/c32475325258f846562decc9751529648b29d615))

## [2.29.0](https://github.com/jolars/panache/compare/v2.28.0...v2.29.0) (2026-03-28)

### Features

- **formatter:** separate top-level lists with blankline
  ([777e090](https://github.com/jolars/panache/commit/777e09054fca428a2c4c29da205ebbc0a0a1b795))
- **lsp,config:** add suppor for `gfm-auto-identifiers`
  ([31736da](https://github.com/jolars/panache/commit/31736dae549e4d5f45f6821c6e51e24c6c6e0805))
- **lsp:** add file renaming for linked documents
  ([8a7d08a](https://github.com/jolars/panache/commit/8a7d08a443f426b5cf900cac42177bb7a1391a5e))
- **lsp:** add hover support for for heading references
  ([3ca2b24](https://github.com/jolars/panache/commit/3ca2b248449e6b7cb4bd77620c308b035ac273c3))
- **lsp:** add hover support for linked markdown files
  ([4d88705](https://github.com/jolars/panache/commit/4d8870557fb86f474adc135aa6676b84395a824b))
- **lsp:** add hover support for reference definitions
  ([16bdd6f](https://github.com/jolars/panache/commit/16bdd6f90d9f48fdb564bd7a0cf182d4166ad6e7))
- **lsp:** add rename handler for footnote ids
  ([42be81d](https://github.com/jolars/panache/commit/42be81d211d4db110d020e3123743bd07b85bb3f))
- **lsp:** code action for converting bullet/ordered lists
  ([d620006](https://github.com/jolars/panache/commit/d620006aae3fd595ef79f66854c80920235cadcb))
- **lsp:** code action for converting list to task list
  ([f04e91e](https://github.com/jolars/panache/commit/f04e91edc5150ee6f2f9f85a07199bd275b2b7ee))
- **lsp:** extend file rename to shortcodes and nav elements
  ([492877f](https://github.com/jolars/panache/commit/492877f5eb5c443b798919d7204695cf11a2ba3c))
- **lsp:** support go-to-definition for example lists
  ([b7fbc19](https://github.com/jolars/panache/commit/b7fbc1996b5865221816b6aad9d128acf5ed5381))
- **lsp:** support renaming for example references
  ([15f6267](https://github.com/jolars/panache/commit/15f6267ef18e6903a577b1f879dea4a9bb54bb93))
- **parser:** parse yaml comments
  ([8b8e731](https://github.com/jolars/panache/commit/8b8e7316a4e0ef08af965e3369448baeb398f777))
- support `mmd-header-identifiers` extension
  ([ffe7834](https://github.com/jolars/panache/commit/ffe7834c67b1f85af911d7f4a897cdb759f40f77))
- support `mmd-link-attributes` extension
  ([5b44f9e](https://github.com/jolars/panache/commit/5b44f9ee804492b62f854b9856a153ef2a8ad589))
- support `mmd-title-block` extension
  ([276e31c](https://github.com/jolars/panache/commit/276e31c7f802497edfed768118fe4781f43c88f0))

### Bug Fixes

- **formatter:** handle idempotency failure with AUTO_LINK
  ([94c6c95](https://github.com/jolars/panache/commit/94c6c95634c3ad5735251baeebc6d49e2b26f897))
- **formatter:** mitigate idempotency growth in hashpipe yaml
  ([82a3da1](https://github.com/jolars/panache/commit/82a3da18c24b27e58f93207a87c4e2e069111891))
- **lsp,linter:** correctly resolve cross-reference to header
  ([c3a42cd](https://github.com/jolars/panache/commit/c3a42cd5ba349be1ef4b688bcbd8ff6f583b45ea))
- **parser:** actually enable `hard-line-breaks` extension
  ([70c9201](https://github.com/jolars/panache/commit/70c920186dab36b0ddd9dd665061a5b97d1b8253))
- **parser:** add missing code block extensions for gfm flavor
  ([1058df6](https://github.com/jolars/panache/commit/1058df6dc9d612420edf8de8eb9baff65b72b163))

## [2.28.0](https://github.com/jolars/panache/compare/v2.27.0...v2.28.0) (2026-03-25)

### Features

- **config:** gate executable code behind extension
  ([27a7e7e](https://github.com/jolars/panache/commit/27a7e7ee87aae5e2456fdc0aa630066f84bc53d3))
- **lsp:** add code action for converting to explicit link
  ([0b4a86c](https://github.com/jolars/panache/commit/0b4a86c7d918520da3939e88809da07bc762a1f5))
- **parser:** emit `CROSSREF_*` markers for crossrefs
  ([99d1174](https://github.com/jolars/panache/commit/99d1174b2cafa0b8131fbb39d0b61ac5f227a65c))
- **parser:** introduce bookdown-specific syntax tokens
  ([8a63e79](https://github.com/jolars/panache/commit/8a63e79dd115b878fedd7583e035173dd1b2589f))
- **wasm:** update the WASM library
  ([d004f73](https://github.com/jolars/panache/commit/d004f737a0ec653ec0f1f6adb37667331e15ddd5))

### Bug Fixes

- **formatter:** wrap and space blockquote in deflist
  ([22409e9](https://github.com/jolars/panache/commit/22409e9fa3cba43dc1ca2b86423d06f659b45b79))
- **lsp:** don't allow slugs in implicit links
  ([e7926fa](https://github.com/jolars/panache/commit/e7926fa4b66f9b551a8da4b05aab3b821e19a957))
- **lsp:** resolve go-to-headin for implicit links
  ([13fb0c4](https://github.com/jolars/panache/commit/13fb0c4770d67a730aa66953c6480597fa03ae4d))
- **parser:** emit list item buffer in nested def list
  ([9342463](https://github.com/jolars/panache/commit/9342463083ed9a102424763a2a072dbf6e6bc232))
- **parser:** handle nested lazy lists in definition lists
  ([7b32604](https://github.com/jolars/panache/commit/7b326044304e4689c66a875f6572cb6a00f0fe17))
- **wasm:** clean up and fix some warnings
  ([1261e92](https://github.com/jolars/panache/commit/1261e92db34af522f2afaaac15efa59366590a5c))

## [2.27.0](https://github.com/jolars/panache/compare/v2.26.0...v2.27.0) (2026-03-24)

### Features

- **cli:** don't error when running on glob or dir
  ([99e0440](https://github.com/jolars/panache/commit/99e0440dc78bdc34638259033bf44d074af8dc5e))
- **formatter:** format definition lists like pandoc
  ([8d96a40](https://github.com/jolars/panache/commit/8d96a40fa5515436897edb993f4c8d1f3f06800f))
- **formatter:** format nested headings
  ([75a74b3](https://github.com/jolars/panache/commit/75a74b3c28197f43a47a46b75a6747a9a4486192))
- **formatter:** normalize loose and compact definitions
  ([21b3c87](https://github.com/jolars/panache/commit/21b3c87e839bb7d88398bb177a7fb0a803b734c6))
- **lsp:** filter headings in document symbols
  ([c6af6bb](https://github.com/jolars/panache/commit/c6af6bb9bd9499b1a53af22b458cf5d3d1370bd3))
- **lsp:** introduce incremental parsing as experimental opt
  ([5be6df6](https://github.com/jolars/panache/commit/5be6df69c1e318c112a9e68765c7631010211726))

### Bug Fixes

- check LINK_REF first
  ([91ee195](https://github.com/jolars/panache/commit/91ee1954b4e63de498e29c537468b4360649be53))
- **config:** match includes/excludes relative to config root
  ([db2f95d](https://github.com/jolars/panache/commit/db2f95dae2049aa1f75d3977c08cc79a2ad00230))
- **parser:** encapsulate multiple definition list items
  ([e28fda6](https://github.com/jolars/panache/commit/e28fda648851be92af3dab67e25c9d2ce53e8826))
- **parser:** handle list as first lement in definition
  ([5871252](https://github.com/jolars/panache/commit/587125210dcce770bfdef70c2d227465b3b7176d))
- **parser:** parse headings in definition list items
  ([3aa9686](https://github.com/jolars/panache/commit/3aa96862a3aa2b3b94685bc2f2f084ccb870abcd))
- **parser:** parse headings in list items
  ([55e5632](https://github.com/jolars/panache/commit/55e5632186f32dd49757c127db85dd1de22f4088))
- **pre-commit:** remove pandoc submodule
  ([5baed02](https://github.com/jolars/panache/commit/5baed02690ecbd90db473dc454903f63de791f48)),
  closes [#92](https://github.com/jolars/panache/issues/92)

### Performance Improvements

- **lsp:** add section-based window incremental parsing
  ([99f7a0f](https://github.com/jolars/panache/commit/99f7a0f7203d53c3524e284bb31d98f69a647fb9))
- **lsp:** improve and document salsa durability policies
  ([7400e6e](https://github.com/jolars/panache/commit/7400e6e55b31273cb201a6fa58dd929688f7ee1f))
- **lsp:** improve fallbacks in incremental parsing
  ([c13fcb4](https://github.com/jolars/panache/commit/c13fcb43204b2f5290c3905e00f3e19f38e78be6))
- **lsp:** rollback non-working incremental parsing
  ([4dd29d4](https://github.com/jolars/panache/commit/4dd29d40adcbd18722a69ed6b4e80f82022c583d))

## [2.26.0](https://github.com/jolars/panache/compare/v2.25.0...v2.26.0) (2026-03-21)

### Features

- **formatter:** escape `]`
  ([f846ffc](https://github.com/jolars/panache/commit/f846ffc8bb30e3bb5c366dce92fd8b77a69570e1))
- **formatter:** standardize checkboxes to `[x]`
  ([59312ba](https://github.com/jolars/panache/commit/59312bad922669e8c7ded41e586505cc109d4f4d))
- introduce `pandoc-compat` field
  ([58d9e54](https://github.com/jolars/panache/commit/58d9e543481f17353225da674c413a6f49d23498))
- **lsp:** implement document links
  ([eb590e0](https://github.com/jolars/panache/commit/eb590e0489a59fdfbfb8ad0300d2b7a6407b1ce7))

### Bug Fixes

- **parser:** don't accept `[]` as tasklist check box
  ([8700911](https://github.com/jolars/panache/commit/8700911d6efaaf8c7373a609776506bf7a59ba13))
- **parser:** emit LINK_REF nodes for reference images
  ([127946d](https://github.com/jolars/panache/commit/127946de79f8c77754cd359011380a3e53efce46))

## [2.25.0](https://github.com/jolars/panache/compare/v2.24.1...v2.25.0) (2026-03-20)

### Features

- **cli:** add `--dump-passes` to `panache debug format`
  ([f54549e](https://github.com/jolars/panache/commit/f54549e4d182b5c9a2d58a2c2c4739a0e96662c0))
- **editors:** provide qmd and rmd languages in vscode
  ([da9bc5a](https://github.com/jolars/panache/commit/da9bc5ad6bc57ac554f67db6fc37e46e8a07a539))
- **formatter:** compress simple table columns to content
  ([98c4e8a](https://github.com/jolars/panache/commit/98c4e8aa7218eaf2d30a7fe106ee8e8a93c865c7))

### Bug Fixes

- **formatter:** don't interpret \`\`\`\`markdown as fenced code
  ([9e17ebc](https://github.com/jolars/panache/commit/9e17ebccd166d6a987d23a2d7b6fdd3b37fdc250))
- **formatter:** preserve markers in headerless table
  ([62ec59a](https://github.com/jolars/panache/commit/62ec59a6b5644ac15ce00ae6b5a4ef9dd0bf016b))
- **formatter:** recover lost indentation in code block
  ([2f94707](https://github.com/jolars/panache/commit/2f94707092c327468a76abcf3e544da6f97a1047))
- **formatter:** restrict yaml frontmatter replacement
  ([7e9bf72](https://github.com/jolars/panache/commit/7e9bf72523a416752e69fb9c411a514ccdcf71f1))
- **lsp:** correctly handle renaiming
  ([b5c0b5b](https://github.com/jolars/panache/commit/b5c0b5bb5f69f8abc402e4a9ae392d2c9be30a51))
- **lsp:** limit highlight of definition to actual label
  ([e377024](https://github.com/jolars/panache/commit/e37702404341f659a90591a1430180da61ebf759))
- **parser,formatter:** fix regression in definition list
  ([10a2cd7](https://github.com/jolars/panache/commit/10a2cd7cc0c5db59871fc9e338c2b166288b30eb))
- **parser:** don't treat continuation as code block
  ([927efeb](https://github.com/jolars/panache/commit/927efebfae35106cecfae67adfbc5b570a1f68ca))
- **parser:** fix losslessness bug in empty definition
  ([4ede2f8](https://github.com/jolars/panache/commit/4ede2f81ec29c2ebcb9ea7c81e05dc69fa695c24))
- **parser:** match pandoc's rules for list item identation
  ([c15688d](https://github.com/jolars/panache/commit/c15688d4fd6ec690c74e97d18311cf5cbccce814))

## [2.24.1](https://github.com/jolars/panache/compare/v2.24.0...v2.24.1) (2026-03-19)

### Bug Fixes

- **formatter:** account for prefix when formatting hashpipe
  ([b3471c2](https://github.com/jolars/panache/commit/b3471c2581ca82edd0c073f8c0decb618258898a))
- **formatters:** don't hide warnings behind log flag
  ([59b5dc0](https://github.com/jolars/panache/commit/59b5dc01a656767826c20e318bc7bd631e91123b))
- **lsp:** handle hyphenated references when renaming
  ([2d507b8](https://github.com/jolars/panache/commit/2d507b854988c4ed778c1fe3098f00f71ba1dd5c))

## [2.24.0](https://github.com/jolars/panache/compare/v2.23.0...v2.24.0) (2026-03-19)

### Features

- **formatter:** report missing external formatters jointly
  ([1e5cd25](https://github.com/jolars/panache/commit/1e5cd254d3156509cb5b583e5ef68578b8476372))
- **lsp:** add workspace heading symbols
  ([ac6a8d9](https://github.com/jolars/panache/commit/ac6a8d9f59c0a3d3079825a03860e80ae39ac277))

## [2.23.0](https://github.com/jolars/panache/compare/v2.22.0...v2.23.0) (2026-03-18)

### Features

- **config:** exclude `LICENSE.md` files by default
  ([8cdad49](https://github.com/jolars/panache/commit/8cdad49c136d89b34ba6b2287a110ca637fb9bc5)),
  closes [#80](https://github.com/jolars/panache/issues/80)
- **linter,lsp:** unify bookdown chunk label resolution
  ([a71301f](https://github.com/jolars/panache/commit/a71301f105364c421a193388209f7901545aec51))
- **linter:** warn on uncaptioned bookdown figure crossrefs
  ([2de688a](https://github.com/jolars/panache/commit/2de688a49cb2cafd2f1e9cf84f8f649fac280eac))
- **lsp,linter:** support bookdown-style divs
  ([d6f08af](https://github.com/jolars/panache/commit/d6f08af6464cb5cd6c7a513e2f8aaa4a6f73ba0a))
- **lsp:** add support for Pandoc heading links
  ([9690922](https://github.com/jolars/panache/commit/969092248c8b3a14da1ec3e2d89d550c4e382f5e))

### Bug Fixes

- **cli:** fix exit code with `--force-exclude`
  ([f140a7b](https://github.com/jolars/panache/commit/f140a7bd0248ba37c03eb5c52bef97531aa3d589)),
  closes [#82](https://github.com/jolars/panache/issues/82)
- **formatter:** enforce wrapping in list item
  ([c9266cb](https://github.com/jolars/panache/commit/c9266cb4501710785ad7c490f7b1c2574203bace)),
  closes [#81](https://github.com/jolars/panache/issues/81)
- **lsp:** correctly report heading symbols
  ([97d8bdb](https://github.com/jolars/panache/commit/97d8bdb15cbbc084e238d32c33db56d182234e6a)),
  closes [#84](https://github.com/jolars/panache/issues/84)
- **lsp:** handle bookdown crossrefs with dashes
  ([101e546](https://github.com/jolars/panache/commit/101e546e6f7c624739513db55794b38b6c14a71f))

## [2.22.0](https://github.com/jolars/panache/compare/v2.21.0...v2.22.0) (2026-03-17)

### Features

- add automatic installer scripts
  ([1f20e76](https://github.com/jolars/panache/commit/1f20e763874093a16e45ce369768b3cde7c4ec8c))
- add suppor for `tex_math_gfm` extension
  ([70e74cb](https://github.com/jolars/panache/commit/70e74cbaa7f4effc95353f8b3a1d5186a27f468e))
- **config:** add `extensions.<flavor>`
  ([2accb02](https://github.com/jolars/panache/commit/2accb02da95065d78a830c4e26791e166c985d25))
- **config:** add `flavor-overrides` config option
  ([6f54ff4](https://github.com/jolars/panache/commit/6f54ff42a70bc5440e2de9c3aed6971e01e19f9c))
- **formatter:** format horizontal rules to line-width
  ([4910606](https://github.com/jolars/panache/commit/49106063a936608b2367eb2ad56d2b4ed1f93c6f))

### Bug Fixes

- **formatter:** handle hashpipe YAML correct
  ([27b3df6](https://github.com/jolars/panache/commit/27b3df6c505a6007654b2ccd1fdbdcbf7b21c135))
- **formatter:** mitigate indentation infinite growth
  ([264e49c](https://github.com/jolars/panache/commit/264e49cb76af764550a82c135cb4952a85c81128)),
  closes [#78](https://github.com/jolars/panache/issues/78)
- **parser,formatter:** handle multiline exec options
  ([e19c8ed](https://github.com/jolars/panache/commit/e19c8ed48d6640fd928b5c66a74d56c675b04cf1))
- **parser:** don't parse horizontal rules as metadata/table
  ([b695b3d](https://github.com/jolars/panache/commit/b695b3d36103aad91aa9fcb634bb50fc773035e2))

## [2.21.0](https://github.com/jolars/panache/compare/v2.20.0...v2.21.0) (2026-03-16)

### Features

- build binaries for linux musl too
  ([d6ada87](https://github.com/jolars/panache/commit/d6ada875d04cd2152142300b29570a7439420851))
- build binaries for windows arm too
  ([05f8c46](https://github.com/jolars/panache/commit/05f8c460137e4536e8d0638add505a22c4b787a6))
- **cli:** add `--message-format <fmt>` for linter
  ([2eafc8c](https://github.com/jolars/panache/commit/2eafc8c7091bf80d234d970ca07323ad273688c9))
- **config:** add `[format]` as replacement for `[style]`
  ([c86ef90](https://github.com/jolars/panache/commit/c86ef90eef1cb55028d80e6029385b328782dd84))
- **config:** add include, exclude, extend-include/exclude
  ([0d3a05e](https://github.com/jolars/panache/commit/0d3a05ed48755d0b4a760b8ac9624add508cea55)),
  closes [#71](https://github.com/jolars/panache/issues/71)
- **config:** expose `auto-identifiers` extension
  ([bdf0081](https://github.com/jolars/panache/commit/bdf0081912a53a37bf7da45fe15e8671f148c01e))
- **config:** move rules to `[lint.rules]` category
  ([6fc9ade](https://github.com/jolars/panache/commit/6fc9ade2a56565172269afbd6db9b336f3517470))
- **formatter:** drop blanklines at start of document
  ([e784c3d](https://github.com/jolars/panache/commit/e784c3de6eb5fcd15ba9edb5d6978ee3d9dd99e8))
- **formatter:** remove code block config options
  ([3dd5846](https://github.com/jolars/panache/commit/3dd5846a47ed94f92771a78728d97045a4292515))
- **linter:** add contextual hint for heading hierarchy lint
  ([1ce7a18](https://github.com/jolars/panache/commit/1ce7a1870f8297ba931486a292c2e803fce18195))
- **linter:** improve lint display
  ([bd74591](https://github.com/jolars/panache/commit/bd74591473d60dff422d54f56ba7f59f7191c912))
- **lsp:** adapt project graphs to `project.render` settings
  ([be63ee9](https://github.com/jolars/panache/commit/be63ee9aefefd73b6f59ae45a2be23f7914430dc))
- **parser,linter:** add support for github emojis `:smile:`
  ([116fad2](https://github.com/jolars/panache/commit/116fad2effc0829d6af1a7575c5861ee321760a9))

### Bug Fixes

- **config:** correctly align GFM flavor with Pandoc
  ([7f151f8](https://github.com/jolars/panache/commit/7f151f87f012de7edbcd73a275c0f05e16fd358a))
- exclude release-assets from crate package to prevent crates.io 413 error
  ([#77](https://github.com/jolars/panache/issues/77))
  ([34d8196](https://github.com/jolars/panache/commit/34d8196f1ecb4e57a1760e092051894ad57c02a9))
- fix problem with `--force-exclude`
  ([f77b670](https://github.com/jolars/panache/commit/f77b670f1fc8829c84de96823f3562513b1fecb8))
- fix relative path from root issue on macos
  ([22470ab](https://github.com/jolars/panache/commit/22470aba892160d6141999a120d7dcf783c77aab))
- **parser:** add multiple missing extensions guards
  ([b8e2e37](https://github.com/jolars/panache/commit/b8e2e37157058359412be47d8bfa006e8c6f7bd8))

### Performance Improvements

- **editors:** bundle vsix extension and use esbuild
  ([815635c](https://github.com/jolars/panache/commit/815635cf393581a72bba07ff9f486f0263e70c57))

## [2.20.0](https://github.com/jolars/panache/compare/v2.19.0...v2.20.0) (2026-03-13)

### Features

- **linter:** add linting rule for missing code chunk labels
  ([a8f4709](https://github.com/jolars/panache/commit/a8f4709ab943297a9912761cb9a6acff6a9fb07d)),
  closes [#68](https://github.com/jolars/panache/issues/68)
- **linter:** add rule for duplicate chunk labels
  ([50806ba](https://github.com/jolars/panache/commit/50806bad26cfd9a5d5262590f752380b2c973f6e))
- **lsp:** add find-references support for crossrefs
  ([475bd94](https://github.com/jolars/panache/commit/475bd94cca5e5fba61c7e17c7cadad5e89e21478))
- **lsp:** add go-to-def, rename for exec chunk labels
  ([5f4367d](https://github.com/jolars/panache/commit/5f4367db2c71557c49f5c040507f068094f72807))
- **lsp:** extend find-references to citations
  ([ec2d328](https://github.com/jolars/panache/commit/ec2d328170d04406d91570e411a4660424adc8eb))
- **parser:** parse in-comment execution options
  ([35c772d](https://github.com/jolars/panache/commit/35c772d0b469c88e12b3d272820fb53dcaa2bc9b))

### Bug Fixes

- **parser:** handle unicode properly
  ([5886d05](https://github.com/jolars/panache/commit/5886d05d5558271fa8daeb92c5b125cb4c68c265))

## [2.19.0](https://github.com/jolars/panache/compare/v2.18.0...v2.19.0) (2026-03-12)

### Features

- add support for github alerts
  ([31d8055](https://github.com/jolars/panache/commit/31d8055f092ca6daa55a9d12736075415d9217f9))
- **linter:** add linting rule for spaces in labels
  ([d8e522e](https://github.com/jolars/panache/commit/d8e522e4d70dc6a21de836652d26c17bf889af02))
- **linter:** add missing link references rule
  ([2232449](https://github.com/jolars/panache/commit/223244989f5b9c759b468b811af8bab3e6f6db66))

### Bug Fixes

- **formatter:** handle labels with spaces in them
  ([be100ae](https://github.com/jolars/panache/commit/be100ae46219a57e86fe73dcbd5eaabf9de6765e)),
  closes [#66](https://github.com/jolars/panache/issues/66)
- **lsp:** handle umlauts properly
  ([a8227fb](https://github.com/jolars/panache/commit/a8227fb3f8eb51b32427c4a9516b3cadc669c753)),
  closes [#65](https://github.com/jolars/panache/issues/65)
- **parser:** handle `---` without blankline before
  ([746d827](https://github.com/jolars/panache/commit/746d827c92f7f1234bab2b6aff063e6ba8d44681))

## [2.18.0](https://github.com/jolars/panache/compare/v2.17.0...v2.18.0) (2026-03-12)

### Features

- **cli:** add `--no-color` and `--isolated`
  ([f19b7f5](https://github.com/jolars/panache/commit/f19b7f5bdaf40eeb3e5e7d77a68a96a17fd9834b))
- **cli:** add `--stdin-filename`
  ([a574782](https://github.com/jolars/panache/commit/a5747827ec50c7fb47edbc158bf344fe1cb0e03e))

### Bug Fixes

- **formatter:** maintain idempotency with ``  `` and `\\n`
  ([b22e91e](https://github.com/jolars/panache/commit/b22e91e47a3dfb116fcf0706ef10cd74c0339052))
- **formatter:** remove space in code block fences
  ([0a81b0f](https://github.com/jolars/panache/commit/0a81b0fd8e0d4675dcf447bc1b4dd60680294931))
- **parser:** parse `\cmd{\n<content>\n}` as `TEX_BLOCK`
  ([8373ffb](https://github.com/jolars/panache/commit/8373ffb48792f702531425eaafec52aec58c91f5))

## [2.17.0](https://github.com/jolars/panache/compare/v2.16.0...v2.17.0) (2026-03-11)

### Features

- **editors:** add VS code and Open VSX extensions
  ([#57](https://github.com/jolars/panache/issues/57))
  ([0570c84](https://github.com/jolars/panache/commit/0570c8496feda8531ae9f64f8cc663f1ee2d88f7)),
  closes [#55](https://github.com/jolars/panache/issues/55)

### Performance Improvements

- **formatter:** use built-in greedy wrapper
  ([ac73a3a](https://github.com/jolars/panache/commit/ac73a3acb769f9babff6ea5cdffbba0fbf03426d))

## [2.16.0](https://github.com/jolars/panache/compare/v2.15.0...v2.16.0) (2026-03-11)

### Features

- **cli:** add `panache debug format` for debugging
  ([1319489](https://github.com/jolars/panache/commit/13194899f7c338e99924e272055510c9dd975080))
- **formatter:** use first-fit word wrapping
  ([66957be](https://github.com/jolars/panache/commit/66957be8fc08052b18f05edc079f1352180b32bf))

### Bug Fixes

- **build:** gate warnings behind `debug_assertions`
  ([71c1b24](https://github.com/jolars/panache/commit/71c1b24f1196a9f619ac7e51b73a8265f897a91d))
- **build:** use `InitializeResult` defaults, update lockfile
  ([e1b045e](https://github.com/jolars/panache/commit/e1b045ee12f30c56b1cf8358be68b34547b07ca2)),
  closes [#53](https://github.com/jolars/panache/issues/53)
- **formatter:** fix idempotency in emphasis formatting
  ([5e492a5](https://github.com/jolars/panache/commit/5e492a5535a908999f4cff64634afe60fa7ca189))
- **formatter:** fix idempotency issue in definition list
  ([04b2b7f](https://github.com/jolars/panache/commit/04b2b7fe73dab8c83d2e5ca4bca64f509ddad63c))

## [2.15.0](https://github.com/jolars/panache/compare/v2.14.1...v2.15.0) (2026-03-10)

### Features

- **formatter:** normalize indented tables
  ([c4b394f](https://github.com/jolars/panache/commit/c4b394f27cfb4a4b86db08db40c6374f8dfe72f0))

### Bug Fixes

- **formatter:** fix idempotency around table caption
  ([aad08f6](https://github.com/jolars/panache/commit/aad08f6d9d654fc47de5aab6e6610fd571724467))
- **formatter:** fix idempotency failure with display math
  ([d7e2b47](https://github.com/jolars/panache/commit/d7e2b47f5c21c9d6faed76f0fefbd34386fee2a1))
- **formatter:** fix idempotency issue in hard break in list
  ([1b46852](https://github.com/jolars/panache/commit/1b4685250a5345d42347d492b1939742f9240f86))
- **formatter:** fix idempotency issue with display math
  ([f47edc9](https://github.com/jolars/panache/commit/f47edc9a8336a49a2867cbaca7a38a5d99e0394e))
- **formatter:** handle footer and multirow grid tables
  ([821e54f](https://github.com/jolars/panache/commit/821e54f4e230439fc5fe521e414f03df2b2ad533))
- **formatter:** handle idempotency in code span formatting
  ([188d10f](https://github.com/jolars/panache/commit/188d10f7e14167493600be3aa68277a8249e28f1))
- **formatter:** handle idempotency with blockquote marker
  ([854b5fe](https://github.com/jolars/panache/commit/854b5feda5ceff37c2bbe1842137940cab36c744))
- **formatter:** handle tex blocks properly in formatter
  ([04ad902](https://github.com/jolars/panache/commit/04ad90267d914239c00fedb66b924d85b1dd07f7))
- **formatter:** preserve malformed display math with dollars
  ([78e2907](https://github.com/jolars/panache/commit/78e290790664053a7874ae0d4f5408f73fc03762))
- **formatter:** protect inline math spaces
  ([d6470b6](https://github.com/jolars/panache/commit/d6470b60ee64a52b815eb4b1acce34208c32e279))
- **parser,formatter:** handle consecutive tables
  ([f1a4c08](https://github.com/jolars/panache/commit/f1a4c08b056f5c28d0dafc36c967e85b86f17a8b))
- **parser,formatter:** harden grid table parsing
  ([05bdab9](https://github.com/jolars/panache/commit/05bdab946578e3d6061ec2dfa7ae55d0bf9f7c9a))
- **parser:** don't hardcode emphasis markers
  ([ce7125e](https://github.com/jolars/panache/commit/ce7125edafe3b56f7cce6cbbd700fcb3e01f8bf2))
- **parser:** parse whitespace after code block starter
  ([3d28e74](https://github.com/jolars/panache/commit/3d28e7430f45982d58b2dbb7da276d82bd8a7608))

## [2.14.1](https://github.com/jolars/panache/compare/v2.14.0...v2.14.1) (2026-03-10)

### Bug Fixes

- **formatter:** correct list idempotency
  ([3b0db0e](https://github.com/jolars/panache/commit/3b0db0e8936cef252bd2fb72563f6e1e1699fc9d))
- **formatter:** fix idempotency failure in atx headings
  ([6a61caf](https://github.com/jolars/panache/commit/6a61caf614803060d268aaaf48bc9076aa3f87e8))
- **formatter:** handle div in loose list
  ([6514e58](https://github.com/jolars/panache/commit/6514e58404417659baa654619f661cd517c5baad))
- **formatter:** handle escaped char inside table
  ([130df6f](https://github.com/jolars/panache/commit/130df6fc594fa2347b1c719e067018c74e23b1a5))
- **formatter:** handle horizontal before setext heading
  ([225d7b2](https://github.com/jolars/panache/commit/225d7b28b51a6e78d6fe0add77bcba5b96c35b10))
- **formatter:** handle non-ASCI able content
  ([4ea70f4](https://github.com/jolars/panache/commit/4ea70f4fdacb39e444d6dc10ce0803c992deca49))
- **formatter:** handle underscore emphasis with nested asterisks
  ([71f41b0](https://github.com/jolars/panache/commit/71f41b0b86c6d4c295ac563247d7bf0dfa63c245))
- **formatter:** subdue blockquote marker after hard break
  ([e3b53c9](https://github.com/jolars/panache/commit/e3b53c90060e25411c302ee8e37ecaff75908ce7))
- **parser,formatter:** tighten code fence logic
  ([9c1ffcc](https://github.com/jolars/panache/commit/9c1ffccca3c7ad3fffd8fa17f72598e9b1ee3824))
- **parser:** allow fenced blocks to interrupt paragraphs
  ([0e521b5](https://github.com/jolars/panache/commit/0e521b5b500e861f4664cd4e359400271cb49fcd))
- **parser:** allow references with leading spaces
  ([9051331](https://github.com/jolars/panache/commit/9051331e6338b4f8be248149468b49de1f9336d6))
- **parser:** avoid stealing captions as definition items
  ([22855d0](https://github.com/jolars/panache/commit/22855d0399fa4c7d80700c65d75aeacf18c2c391))
- **parser:** cater to spanning-style rows
  ([57e3ab3](https://github.com/jolars/panache/commit/57e3ab33f00c6cbeaec696946903b00500fcee89))
- **parser:** don't interpret continuation line as list
  ([af73bd4](https://github.com/jolars/panache/commit/af73bd446464106f39ebc917e56540af07f54cb6))
- **parser:** emit leading spaces before rule
  ([8d58381](https://github.com/jolars/panache/commit/8d58381ae7f07d24d59673b56601052461f379ac))
- **parser:** emit original line block marker
  ([0866449](https://github.com/jolars/panache/commit/0866449f0c47702f3c68f95f067554452611dbf6))
- **parser:** fix backtick-parsing in attributes
  ([5f82e22](https://github.com/jolars/panache/commit/5f82e22f08353a5e7cdad40606cb451c0633dc28))
- **parser:** handle table with complex layout
  ([47fd1a3](https://github.com/jolars/panache/commit/47fd1a3b67f75ad8790621e2255cbf67b4800526))
- **parser:** honor `blank-before-header` extension
  ([c1f3571](https://github.com/jolars/panache/commit/c1f3571f026ddb44a2562b8b0e2d06261a67f226))
- **parser:** preserve leading whitespace before fences
  ([7f12c62](https://github.com/jolars/panache/commit/7f12c628e3719a69082c88617d750660483c7af3))
- **parser:** relax fence block detection
  ([6cc356d](https://github.com/jolars/panache/commit/6cc356d4bfb7ba98bfbc658bd746a3415c872393))

## [2.14.0](https://github.com/jolars/panache/compare/v2.13.0...v2.14.0) (2026-03-09)

### Features

- **cli:** add `--quiet` flag
  ([47ee630](https://github.com/jolars/panache/commit/47ee630362745f742c8cbe9566257905d90fcad6))
- **cli:** add `--verify` for format and parser
  ([f8fd6e6](https://github.com/jolars/panache/commit/f8fd6e6819e348393f92ce03a25a15d779be34e3))
- **cli:** make `--verify` a pure smoke-test screen
  ([3619207](https://github.com/jolars/panache/commit/3619207469d5e2b579f370f2514c4118cd246e7e))
- **formatter:** don't treat semicolons as sentence break
  ([ade76a9](https://github.com/jolars/panache/commit/ade76a93212ec7bfd93509a07581ba1cfac8996f)),
  closes [#48](https://github.com/jolars/panache/issues/48)

### Bug Fixes

- **formatter:** apply block code formatting inline
  ([5d76bea](https://github.com/jolars/panache/commit/5d76bea933011846baf8d4cd483e28927ddbb8dd))
- **formatter:** don't line break after initials
  ([3030451](https://github.com/jolars/panache/commit/30304517cf3bf6525e74c40083b35ec6f26527f7))
- **formatter:** fix idempotency in fancy list formatting
  ([f5c6509](https://github.com/jolars/panache/commit/f5c6509e0ba36c3fddc4b5f4940f0aaf5278c76d))
- **formatter:** handle crossref in blockquote
  ([2b4e729](https://github.com/jolars/panache/commit/2b4e729b9519fa79e694751d3eda642acb521342))
- **formatter:** handle empty cells in grid tables
  ([ecc7515](https://github.com/jolars/panache/commit/ecc7515154f9b68c7749039c28d3ecce8ddda52d))
- **formatter:** harden external formatting
  ([2946761](https://github.com/jolars/panache/commit/2946761627fefb9b68e71947af4720a8f42a35d4))
- **formatter:** require blankline before line block
  ([0589776](https://github.com/jolars/panache/commit/0589776a73192000839fd1dce687b9917ab74159))
- **parser:** correctly parse trailing `#`
  ([942c1fa](https://github.com/jolars/panache/commit/942c1fad07fd907996f57b3e5fa99624b2ea9e8c))
- **parser:** don't drop trailing whitespace in fenced div
  ([7bd2d31](https://github.com/jolars/panache/commit/7bd2d31c469d1e3c8dfea1deb9846a679de950cf))
- **parser:** don't require blankline before fenced div
  ([f17c3aa](https://github.com/jolars/panache/commit/f17c3aa6fc7ae7e8e61a869f813236fea1fb1877))
- **parser:** don't trim trailing space in definition
  ([edeae6f](https://github.com/jolars/panache/commit/edeae6f42a1d9e886c0f378e43f7985b518f1e3d))
- **parser:** handle line block inside grid table
  ([100ebed](https://github.com/jolars/panache/commit/100ebed0b3e30506c6f36a8f92d4654c6e1d4aee))
- **parser:** handle list inside blockquote
  ([e20e756](https://github.com/jolars/panache/commit/e20e75661aff09f738d703dac8fb446f2c26d8dd))
- **parser:** handle rows exceeding separator width
  ([4a42c63](https://github.com/jolars/panache/commit/4a42c6383e47746c1606d83bf01e9256ca15c780))
- **parser:** handle shortcode in heading
  ([200bfd8](https://github.com/jolars/panache/commit/200bfd829fe4af175286e53878bc86c4bfc283a2))
- **parser:** handle spaces in indented code block
  ([cdbf952](https://github.com/jolars/panache/commit/cdbf952b105e0b8f485f40855a317f1b443ec59e))
- **parser:** handle table after div close
  ([a4c2940](https://github.com/jolars/panache/commit/a4c2940f294b56aedc59f1cd3143bc4bf57be40c))
- **parser:** handle trailing whitespace in grid table
  ([0677abb](https://github.com/jolars/panache/commit/0677abb8f2d7605760dcb5c3ae95e708eef456c4))
- **parser:** handle unicode in shortcode
  ([7f603dc](https://github.com/jolars/panache/commit/7f603dc7b0cc7d24a3bcbaf204f18b73aa32d171))
- **parser:** parse indented block in block quote losslessly
  ([bbd2f86](https://github.com/jolars/panache/commit/bbd2f869c2265813b539bc336b7f5c7d48e297a7))
- **paser:** don't trim trailing whitespace after marker
  ([32e9734](https://github.com/jolars/panache/commit/32e97342a2de92bc2f375df60c8db95cbaa91775))

### Performance Improvements

- **lsp:** add lazy definition and hover handling
  ([69f7cce](https://github.com/jolars/panache/commit/69f7cceadc8ac27de6593462aafe760ddc5a5f03))
- **lsp:** add LRU tuning
  ([7a5d439](https://github.com/jolars/panache/commit/7a5d43945cb885513f9117fc65481d77cac1e572))
- **lsp:** derive lint and metadata diagnostics through salsa
  ([4ede8cb](https://github.com/jolars/panache/commit/4ede8cb872697d7de3b95b85cf9bca6a6b139b0b))
- **lsp:** introduce durability macros into graph
  ([b74248e](https://github.com/jolars/panache/commit/b74248ea6c02dcd96d748e2c1b5773266932f112))
- **lsp:** unify lint pipeline to avoid duplicate parse
  ([070e7f5](https://github.com/jolars/panache/commit/070e7f54fc1f86111cd6ef40b46d633549ac41b4))
- **lsp:** use `salsa::interned` for project graph intternally
  ([996be36](https://github.com/jolars/panache/commit/996be360c5e6df449c31cb9c20d59260beb2a73e))

## [2.13.0](https://github.com/jolars/panache/compare/v2.12.0...v2.13.0) (2026-03-07)

### Features

- **formatter:** add `tab-width` setting
  ([3e02336](https://github.com/jolars/panache/commit/3e023369ad5853de80c47325d8a94f7324e4fc95))
- **formatter:** normalize spacing inside fenced div
  ([6aa73d0](https://github.com/jolars/panache/commit/6aa73d046bd96c1b37e9506832c0bc1edfd89c04))
- **formatter:** wrap multiline footnote refs as Pandoc
  ([722c76a](https://github.com/jolars/panache/commit/722c76acc974b66542be8fb1a34974c77ec5b097))
- **lsp:** add `--debug` flag
  ([ad5d81a](https://github.com/jolars/panache/commit/ad5d81a090cca6f12802c5f6d3bae639621401c5))
- **parser:** add support for raw tex blocks
  ([841a663](https://github.com/jolars/panache/commit/841a6637dcd2f2357e89274445d7216f7811e824))

### Bug Fixes

- **formatter:** fix wrapping for definition lists
  ([4dd084b](https://github.com/jolars/panache/commit/4dd084b36cf00acf0296862b6ddb45703313a844))
- **formatter:** omit quarto/knitr comments from formatting
  ([36ceccb](https://github.com/jolars/panache/commit/36ceccba17531817db4f7014730c3114232e68ef))
- **formatter:** use correct ruff args
  ([408d330](https://github.com/jolars/panache/commit/408d3307362d537d31392ab67bd0a0e6c976ee5d)),
  closes [#46](https://github.com/jolars/panache/issues/46)
- **linter:** mitigate spurious warning for quarto crossrefs
  ([a0e0769](https://github.com/jolars/panache/commit/a0e076929780c631ffbcd25a17e0c82cad79b267))
- **lsp,linter:** correct bib file found range, deduplicate
  ([9d5dfbb](https://github.com/jolars/panache/commit/9d5dfbba272ff1e105b23b854ccbf84a3fef7ee2))
- **parser,formatter:** align with pandoc's fenced div parse
  ([1982972](https://github.com/jolars/panache/commit/1982972ee509f591922383c6780dacc81f573557))
- **parser:** fix infinite recursiong bug in tex cmd parse
  ([1f71833](https://github.com/jolars/panache/commit/1f718334ca981486200fbe61942db380c5652973))
- **parser:** handle tab stops gracefully
  ([9f8aa96](https://github.com/jolars/panache/commit/9f8aa96aacabd5e94039bf2e53deeea0ccd518f6))
- **parser:** only accept four spaces-indented def lists
  ([11fb109](https://github.com/jolars/panache/commit/11fb109cf93c28cfa668c3f5b8e9020fea153a89))

### Performance Improvements

- **lsp:** build graph lazily
  ([0efcc0d](https://github.com/jolars/panache/commit/0efcc0d7898de35780e9d73ae77e4df248a258d3))
- **lsp:** cache bibliography data
  ([edecc10](https://github.com/jolars/panache/commit/edecc106b3eb17684d1a3fcf15c8994477ed30d5))

## [2.12.0](https://github.com/jolars/panache/compare/v2.11.0...v2.12.0) (2026-03-05)

### Features

- add RIS bibliography support
  ([128eaf0](https://github.com/jolars/panache/commit/128eaf0b9baee65a7a4d2e58af912ae704a4f13c))
- **formatter,linter:** support ignore directives
  ([17a3df2](https://github.com/jolars/panache/commit/17a3df2a8306b8330acf4b5ab952589cc08a849c))
- **formatter:** add blanklines between definitions if loose
  ([c6a3d14](https://github.com/jolars/panache/commit/c6a3d144d6ef071ce92a3fb01c302e9689410969))
- improve hover preview for citations
  ([45e0f11](https://github.com/jolars/panache/commit/45e0f11bbed0d6d9cd14047d1106a9a596d0a355))
- support JSON bibliographies
  ([3a9ee26](https://github.com/jolars/panache/commit/3a9ee26f4186d3ef0531cbbc6dccc9eb17ac5f3e))

### Bug Fixes

- fix compilation error
  ([194858a](https://github.com/jolars/panache/commit/194858acf577426944974de5f81de4330ca9d6d8))
- **formatter:** handle indentation in indented code blocks
  ([9112856](https://github.com/jolars/panache/commit/911285687aa0bc45ade15b767ae5fdbd32f67f74))
- handle code block on first line of definition item
  ([4bb42f5](https://github.com/jolars/panache/commit/4bb42f5b75ecd5691cb211bc08e6e68b704eea05))
- **lsp:** expand selection for edit range to top-level block
  ([0a39399](https://github.com/jolars/panache/commit/0a393990dac59bf44e4f46316f831dd13464bd06))
- **lsp:** improve expansion handling for range formatting
  ([11c4d51](https://github.com/jolars/panache/commit/11c4d51eb49d37f01aa90e999e5ab628453c917e))
- **lsp:** replace correct segment when using range format
  ([5968b6a](https://github.com/jolars/panache/commit/5968b6a1ae0f8bc737dfe2d218f4857e1f255931))
- **parser, formatter:** correctly handle blocks in deflist
  ([4ffc8bc](https://github.com/jolars/panache/commit/4ffc8bc42facad1cf8b5b02f82152b769ccc7c56))
- **parser,formatter:** handle loose/compact definitions
  ([063f9f3](https://github.com/jolars/panache/commit/063f9f36b90c9a5b101d9cd2951ddb456cf37868)),
  closes [#45](https://github.com/jolars/panache/issues/45)
- **parser:** don't treat indented lists and code blocks
  ([7b14077](https://github.com/jolars/panache/commit/7b140778e3bf278aee14ce0f465210f7ab45b3c7))
- **parser:** require blankline before list in definition
  ([ac971c0](https://github.com/jolars/panache/commit/ac971c0d90727750ea70e0df7bb06b7274b97bdf))
- resolve bibliography paths relative to metadata files
  ([3a878bc](https://github.com/jolars/panache/commit/3a878bc385977f3af9a6cc2a53ebb14714a2a978)),
  closes [#44](https://github.com/jolars/panache/issues/44)

## [2.11.0](https://github.com/jolars/panache/compare/v2.10.0...v2.11.0) (2026-03-04)

### Features

- add support for implicit header references
  ([d9fe4a3](https://github.com/jolars/panache/commit/d9fe4a368cd3e81d9a703a50279b3ea0cf974c8a))
- **formatter:** add preset for clang-format
  ([d3f2a60](https://github.com/jolars/panache/commit/d3f2a600282200bfa9e1cc3ad4b63d3d1bb62bce))
- **formatter:** add preset for shfmt
  ([83143a2](https://github.com/jolars/panache/commit/83143a207ef295535785a97e6c5654e16b04e28f))
- **formatter:** add preset for taplo TOML formatter
  ([d5b83e5](https://github.com/jolars/panache/commit/d5b83e50f4daf3dfafc4ab7a3709273e23f1ba1f))
- **lsp,linter:** add support for inline YAML references
  ([08c141d](https://github.com/jolars/panache/commit/08c141d2d22a641dc12c4dbda9ed2eaae417f476))
- **lsp,linter:** enable bookdown project integration
  ([315bc50](https://github.com/jolars/panache/commit/315bc500ab12d1b86b04dafcd5bb58a7e8a47cc6))
- **lsp,linter:** support diagnostics and more for includes
  ([15b61fc](https://github.com/jolars/panache/commit/15b61fcfd9f89a88e07d327b09613dda2bab08f6))
- **lsp,linter:** use project and metadata files
  ([3ed27fb](https://github.com/jolars/panache/commit/3ed27fbbbc5309a85a476065c466a62e103d9c6b))
- **lsp:** add go-to-def handler for crossrefs
  ([35c2a06](https://github.com/jolars/panache/commit/35c2a06e676f84234f4085707a26614aff7e94ee))
- **lsp:** add renaming support for bibliography entries
  ([7bb30d0](https://github.com/jolars/panache/commit/7bb30d0ea0c28ae75ccd3886e010e73c7f6f8d3f))
- **lsp:** handle quarto cross-references separately
  ([086e6ed](https://github.com/jolars/panache/commit/086e6edb69d907c94cf9683e510b1bc7c218593b))
- **lsp:** maintain project-wide state
  ([6ea5356](https://github.com/jolars/panache/commit/6ea53567e8959e0759b3db97efb7b4d8ec51bceb))
- **parser:** support bookdown crossref syntax
  ([45ef2eb](https://github.com/jolars/panache/commit/45ef2ebeed2538970fb4389419f0fdd6b61bd3fc))

### Bug Fixes

- **formatter:** handle equation attributes with line after
  ([eecf1a5](https://github.com/jolars/panache/commit/eecf1a54d2895d0fbce56eefca9d6e9fa0255ce8))
- **lsp,linter:** deduplicate bibliography entries
  ([6602569](https://github.com/jolars/panache/commit/6602569a4d924c9a50551de92b2e9b87cdc9c962))
- **lsp:** fix duplicate bibliography issue
  ([7f85ff7](https://github.com/jolars/panache/commit/7f85ff7bcb44bf7e5ef07a5318c3f00bbb39bcad))
- **lsp:** show correct lines for bib diagnostics
  ([30177ae](https://github.com/jolars/panache/commit/30177ae85ee53048b45b761509a2545d8c3caaa8))
- **lsp:** use platform-independent file Uris
  ([658c3a4](https://github.com/jolars/panache/commit/658c3a44d1197e6f4ca153a8bf956aebbf6b7cfc))
- **lsp:** use platform-independent URIs
  ([2aecf8e](https://github.com/jolars/panache/commit/2aecf8ebfe7cf3f41d20999ee47537cad520c82e))
- **parser, formatter:** don't wrap latex commands
  ([619dea5](https://github.com/jolars/panache/commit/619dea50b6c26d8396d898fa1a4e255eaa0f9230))

## [2.10.0](https://github.com/jolars/panache/compare/v2.9.0...v2.10.0) (2026-03-03)

### Features

- **formatter:** add sentence-wrapping mode
  ([4048f55](https://github.com/jolars/panache/commit/4048f555cf28178027170f9aef4d4d86948a832c))
- **linter,lsp:** add auto-fixing for external linters
  ([f73e3be](https://github.com/jolars/panache/commit/f73e3be6beb9ddc444a06a2aa7bc6cb587674164))

### Bug Fixes

- **lsp,linter:** return correct range for bibliography lint
  ([313ca32](https://github.com/jolars/panache/commit/313ca323a450fc04f5d105c3cbf296e5d2bab3e5))
- **lsp:** add external lint fixing code action
  ([1e5a847](https://github.com/jolars/panache/commit/1e5a8474dca8f96e6254adb3fd321d537917ba90))
- **lsp:** fix go-to-definition and hover handlers for citations
  ([ef7d5e7](https://github.com/jolars/panache/commit/ef7d5e7e06a398e4dbc2e3f18f3af3b34af3efc3))
- **lsp:** handle go-to-definition for references
  ([7a0bc17](https://github.com/jolars/panache/commit/7a0bc175fe46a4ed126864244738d25cc785fc42))

## [2.9.0](https://github.com/jolars/panache/compare/v2.8.0...v2.9.0) (2026-03-02)

### Features

- **formatter:** normalize links to match pandoc
  ([3b5fdce](https://github.com/jolars/panache/commit/3b5fdce1a97670bd58f18f2257d04cc9d6bdd4e1))

### Bug Fixes

- handle list inside fenced div
  ([6f1014c](https://github.com/jolars/panache/commit/6f1014c7df892ca60e1b55885f95ca628670c16d))
- **lsp:** correctly extract text in AST wrappers
  ([9bacf4d](https://github.com/jolars/panache/commit/9bacf4d943801f49cf1adfabe5c83d8c4570dfd5))
- **lsp:** correctly map external lints to buffer
  ([4bef1b3](https://github.com/jolars/panache/commit/4bef1b31d4d90ec94a1251498cf9c7f5dbcc84ca))

## [2.8.0](https://github.com/jolars/panache/compare/v2.7.0...v2.8.0) (2026-03-02)

### Features

- **cli:** add `--json` option to parse
  ([c84ce49](https://github.com/jolars/panache/commit/c84ce495e1af98f34af0ccaea70aa0872fb6a933))
- **config:** consistently use kebab-case
  ([b01b5b1](https://github.com/jolars/panache/commit/b01b5b1768eefb5379fb10b25e44a78c0921af8f))
- **lsp:** add support for external bibliographies
  ([47d5177](https://github.com/jolars/panache/commit/47d51776caa7d8aba6372a04236d65e9d9295fcb))
- **parser:** handle CLRF line endings in bibtex parser
  ([0d8a2c8](https://github.com/jolars/panache/commit/0d8a2c8c5975dfaab2d82787acc014a6b3e9ac02))

### Bug Fixes

- correctly parse and format inline code spans with \`s
  ([7a6336b](https://github.com/jolars/panache/commit/7a6336be417512fe1e1de92b6fcabcfaca3f0233))
- **parser:** correctly parse CRLF newline at end
  ([af31e51](https://github.com/jolars/panache/commit/af31e516c1c1013647cf24418dfb2b8d2c2484f7))
- **parser:** handle UTF-8 correctly in citation parsing
  ([4678265](https://github.com/jolars/panache/commit/46782655609d884919eed8916c39017f2c3a868b))
- **parser:** handle whitespace after heading and before attr
  ([ee230ef](https://github.com/jolars/panache/commit/ee230ef1a5d989f317fe413161cd367c83168037))

## [2.8.0](https://github.com/jolars/panache/compare/v2.7.0...v2.8.0) (2026-03-02)

### Features

- **cli:** add `--json` option to parse
  ([c84ce49](https://github.com/jolars/panache/commit/c84ce495e1af98f34af0ccaea70aa0872fb6a933))
- **config:** consistently use kebab-case
  ([b01b5b1](https://github.com/jolars/panache/commit/b01b5b1768eefb5379fb10b25e44a78c0921af8f))
- **lsp:** add support for external bibliographies
  ([47d5177](https://github.com/jolars/panache/commit/47d51776caa7d8aba6372a04236d65e9d9295fcb))
- **parser:** handle CLRF line endings in bibtex parser
  ([0d8a2c8](https://github.com/jolars/panache/commit/0d8a2c8c5975dfaab2d82787acc014a6b3e9ac02))

### Bug Fixes

- correctly parse and format inline code spans with \`s
  ([7a6336b](https://github.com/jolars/panache/commit/7a6336be417512fe1e1de92b6fcabcfaca3f0233))
- **parser:** correctly parse CRLF newline at end
  ([af31e51](https://github.com/jolars/panache/commit/af31e516c1c1013647cf24418dfb2b8d2c2484f7))
- **parser:** handle UTF-8 correctly in citation parsing
  ([4678265](https://github.com/jolars/panache/commit/46782655609d884919eed8916c39017f2c3a868b))
- **parser:** handle whitespace after heading and before attr
  ([ee230ef](https://github.com/jolars/panache/commit/ee230ef1a5d989f317fe413161cd367c83168037))

## [2.7.0](https://github.com/jolars/panache/compare/v2.6.3...v2.7.0) (2026-03-01)

### Features

- add pre-commit hook configuration
  ([b31ecdb](https://github.com/jolars/panache/commit/b31ecdb503fdc880552d9a0f76a41a99d31eb838)),
  closes [#37](https://github.com/jolars/panache/issues/37)

### Bug Fixes

- handle complex blocks in blockquotes
  ([ec69e51](https://github.com/jolars/panache/commit/ec69e518ee91fb1f94b594ff8593b86a4ee92d6f))
- **parser:** fix bug in losing blockquote marker
  ([403165b](https://github.com/jolars/panache/commit/403165bddc9029401cd43291e242ecd398bfb3f3))

### Performance Improvements

- **lsp:** add incremental parsing
  ([b804ee9](https://github.com/jolars/panache/commit/b804ee947c2d5f6a2c753b256cd234670607923d))

## [2.6.3](https://github.com/jolars/panache/compare/v2.6.2...v2.6.3) (2026-02-27)

### Performance Improvements

- refactor parser into block dispatcher approach
  ([#36](https://github.com/jolars/panache/issues/36))
  ([4804f80](https://github.com/jolars/panache/commit/4804f806d64eea4ebaf852aeead6703422e238fc))

## [2.6.2](https://github.com/jolars/panache/compare/v2.6.1...v2.6.2) (2026-02-27)

### Bug Fixes

- **parser:** handle multilines in blockquotes
  ([02d7c20](https://github.com/jolars/panache/commit/02d7c204515f276420da5aa229cb581b0616d199))
- reimplement support for setext headings
  ([12c9182](https://github.com/jolars/panache/commit/12c91829ac0eb4f66e47c57071c208b45e504670))

## [2.6.1](https://github.com/jolars/panache/compare/v2.6.0...v2.6.1) (2026-02-25)

### Bug Fixes

- **parser:** handle complex emphasis cases
  ([f7fe514](https://github.com/jolars/panache/commit/f7fe51439e81da6ae3a838c7ab7c8a91eb3dfc9c))

## [2.6.0](https://github.com/jolars/panache/compare/v2.5.1...v2.6.0) (2026-02-20)

### Features

- **config:** add `[style]` section, deprecate old version
  ([2b83231](https://github.com/jolars/panache/commit/2b83231fb98db153f442268a4613a6a63aa6f6d6))
- **config:** add `append_args` and `prepend_args`
  ([56cb4c1](https://github.com/jolars/panache/commit/56cb4c10debdcbf784e284d5cea953e7ab3307b5))
- **config:** allow partial overrides
  ([d53e1d0](https://github.com/jolars/panache/commit/d53e1d0c7c59f2a580a0806de34d985aa1c98e16))
- **config:** flavor-independent code block styling
  ([5c14f2f](https://github.com/jolars/panache/commit/5c14f2f4173c9beee5f89724bcd5c38c38dce486))
- **config:** remove pointless `min_fence_length`
  ([4204ed5](https://github.com/jolars/panache/commit/4204ed5d21aebdb8644c9e37f5e35aa60eedca26))
- **config:** remove unused `normalize_indented`
  ([da087e4](https://github.com/jolars/panache/commit/da087e4d7245aa753c9b87fe6270759100c4ffa3))
- **config:** use `[formatters.<formatter]` style
  ([7d91023](https://github.com/jolars/panache/commit/7d91023527f2704213b26b496e42f5484a11efbf))
- **formatter:** don't assume `#|` for unknown language
  ([b50f3ab](https://github.com/jolars/panache/commit/b50f3aba386431c3c4757482867213e70ee83075))
- **formatter:** format simple tables
  ([5d048c6](https://github.com/jolars/panache/commit/5d048c6de1daa8c20864a4af967bd4b5f9fbdc02))
- **formatter:** support ojs, mermaid, dot in hashpipe conversion
  ([8695ae2](https://github.com/jolars/panache/commit/8695ae2ea99f1e54ad838c7e342b9b0cd82518b4))
- **formatter:** trim trailing blanklines
  ([6e7cd61](https://github.com/jolars/panache/commit/6e7cd614e8f3a9373ff8e0017a05227beba65916))
- **linter:** add rule for duplicate references
  ([97fbc8a](https://github.com/jolars/panache/commit/97fbc8ab7dfbda1f4ac567e4586dbcb4c6286101))
- **lsp:** add convert to loose/compact list code action
  ([a63c104](https://github.com/jolars/panache/commit/a63c104d3199bef7aa2c35f0a575d38daaf6fabe))
- **lsp:** convert between footnote styles
  ([2fe5030](https://github.com/jolars/panache/commit/2fe50308a1dfa27a2268b8b0af44f814801fbdc2))
- **lsp:** enable footnote preview on hover
  ([d25c74a](https://github.com/jolars/panache/commit/d25c74a09f39efbb25360b60fcb8d829166f1c1b))
- **parser:** drop `ROOT` node from AST tree
  ([6c9bd8f](https://github.com/jolars/panache/commit/6c9bd8f1ffc8c480d8adf435b23b981072acae7a))
- **parser:** parse `](` in links and images
  ([73a8da0](https://github.com/jolars/panache/commit/73a8da0a02cee020470edf052b2805bb76197c41))
- update wasm build
  ([ff6acd9](https://github.com/jolars/panache/commit/ff6acd9cf40d2c16bba6b88de17f8db32ac02ff1))

### Bug Fixes

- **config:** override code block flavor defaults
  ([4023e29](https://github.com/jolars/panache/commit/4023e29ca64ae19cd070cb062a16996c33e28ab7))
- **formatter:** concatenate successive blanklines
  ([5e1c06a](https://github.com/jolars/panache/commit/5e1c06a5b568e8b00ef48746707d3615b15b31fb))
- **formatter:** correct alignment in multline tables
  ([04c9ad6](https://github.com/jolars/panache/commit/04c9ad6d5625af89b5624617fdf545ffca59e817))
- **formatter:** fix idempotency issue in table formatting
  ([fe4af95](https://github.com/jolars/panache/commit/fe4af958915a4c1c17fcadc0d2b157eaf68d9194))
- **formatter:** handle attributes correctly in code blocks
  ([6228182](https://github.com/jolars/panache/commit/6228182e192cf58293de5d22d6cdc495a3a2591a))
- **parser:** avoid parsing expressions
  ([69bea2b](https://github.com/jolars/panache/commit/69bea2b68a67b00846f6c14fc37bffbe8715979a))
- **parser:** correctly parse multiline captions before table
  ([c8389d4](https://github.com/jolars/panache/commit/c8389d47945d886472d641692bf40e9e46c71b4d))
- **parser:** don't parse links in `CODE_INFO`
  ([2f10b8b](https://github.com/jolars/panache/commit/2f10b8b8ec909ff585a19fc89a75c8c11cf7aa39))
- **wasm:** guard yaml formatter behind wasm flag
  ([063143c](https://github.com/jolars/panache/commit/063143cde61edaa877f2d1ba5e201667c08770f5))

## [2.5.1](https://github.com/jolars/panache/compare/v2.5.0...v2.5.1) (2026-02-18)

### Bug Fixes

- **formatter:** properly handle grid table alignments
  ([56c5bba](https://github.com/jolars/panache/commit/56c5bbae206fc1eb7bfc343724e2cb244258c67a))
- **parser:** fix issues with CRLF parsing
  ([6ec62f0](https://github.com/jolars/panache/commit/6ec62f07d7385549911ad90f0788dfd16393a413))

## [2.5.0](https://github.com/jolars/panache/compare/v2.4.0...v2.5.0) (2026-02-17)

### Features

- **parser:** parse compact and loose lists and use `Plain`
  ([3258724](https://github.com/jolars/panache/commit/3258724c72268f45499b89bcf4290199c11a4380))
- **parser:** parse quarto equation references
  ([0ce1f7d](https://github.com/jolars/panache/commit/0ce1f7d9242cc6d85af045b9d3815ca53c24e17a))
- **parser:** parse shortcodes
  ([c6abc24](https://github.com/jolars/panache/commit/c6abc2479aca0267d5d8c9dedb40702d6e6f58e3))
- **parser:** rename BlockMathMarker to DisplayMathMarker
  ([68c9c32](https://github.com/jolars/panache/commit/68c9c32532e4c78016d6f870500c8ffb24053cb5))
- **parser:** standalone figures as `Figure` node
  ([59d74e7](https://github.com/jolars/panache/commit/59d74e7cdbe4434b52b127144dd1cc316aaeda40))

### Bug Fixes

- **config:** override flavor defaults
  ([8fe291b](https://github.com/jolars/panache/commit/8fe291b1c001b83ba7d74c7a0ec6ad2c4f0e151e))
- **formatter:** strip newline for external yaml format
  ([3d54b3e](https://github.com/jolars/panache/commit/3d54b3eaea79ae41f2fc76abfa3ab93a09e11a66))
- **parser:** correctly parse lists with different markers
  ([273ba39](https://github.com/jolars/panache/commit/273ba39c1c247073c83c6d2e66dbb058b26f7e2e))
- **parser:** handle lazy lists with blanklines
  ([9d82a92](https://github.com/jolars/panache/commit/9d82a92dd8ba2eeeb7cf84875164156c05042291))
- **parser:** parse blanklines away from plain nodes
  ([e7972ee](https://github.com/jolars/panache/commit/e7972ee46473ec37363ba2634488ccb339f96a4f))
- **parser:** parse display math if begin/ends on delim line
  ([ef16594](https://github.com/jolars/panache/commit/ef165947530a99ba32fe3eaf14c14461133e04bf))

## [2.4.0](https://github.com/jolars/panache/compare/v2.3.0...v2.4.0) (2026-02-15)

### Features

- **formatter:** format YAML metadata with ext formatters
  ([eb89f06](https://github.com/jolars/panache/commit/eb89f063f9135d0a9e18122ff63ca9742b421af4))
- **lsp:** emit warnings for missing bibliographies
  ([14fa9c9](https://github.com/jolars/panache/commit/14fa9c9eff1d1dd908b8ff3e34a6a080ddb68311))

### Bug Fixes

- **formatter:** wrap first lines in definition lists
  ([3ad7576](https://github.com/jolars/panache/commit/3ad75764c290c26ec445362f29f7ec5db3602aae))

## [2.3.0](https://github.com/jolars/panache/compare/v2.2.0...v2.3.0) (2026-02-14)

### Features

- **cli:** add support for external linters
  ([c1937de](https://github.com/jolars/panache/commit/c1937deeb58c3f816709dd01c9976f5e0c7d3bac)),
  closes [#23](https://github.com/jolars/panache/issues/23)
- **formatter:** add support for formatting grid tables
  ([ef47bac](https://github.com/jolars/panache/commit/ef47bac2c45e5e0d1e52341e20f440ca39ba5002))
- **lsp:** add go to definition for links, images, footnotes
  ([d749424](https://github.com/jolars/panache/commit/d74942480682e0cb82d86b30eeb9d7f4c931dea9))
- **lsp:** add support for external linters (just jarl for r now)
  ([5162096](https://github.com/jolars/panache/commit/516209697f9fe49e11bf6ec0e621f4a67f3dd466))
- **lsp:** implement `textDocment/foldingRange`
  ([7ce6ce2](https://github.com/jolars/panache/commit/7ce6ce27a4abe2df6c6e087a1bab0222a1ea3f38))
- **parser:** parse code block language as token
  ([c29016e](https://github.com/jolars/panache/commit/c29016e8ff56271d4b0f9e79abf582f6b29f8836))
- **parser:** preseve LF and CRLF line endings
  ([a470713](https://github.com/jolars/panache/commit/a47071378bc46ca49a3cf1c15f3aee5512749664))

### Bug Fixes

- **formatter:** handle unicode in table formatting
  ([44f4bcf](https://github.com/jolars/panache/commit/44f4bcff60c85d6b4f672bca0a6aedf8d22236fd))
- **formatter:** honor "line-ending" configuration option
  ([248e2f2](https://github.com/jolars/panache/commit/248e2f21fc3b89f3d02879a40a9ce860d144c235))
- **lsp:** correctly detect flavor in document symbols
  ([60af5b4](https://github.com/jolars/panache/commit/60af5b4b7b943857a25ed35afc63bf351316cf2e))
- **parser:** consistently handly CRLF line endings
  ([6b43c9c](https://github.com/jolars/panache/commit/6b43c9c54e70539ff3b3d51d4a26495e0a5219b9))
- **parser:** correctly parse captions before tables
  ([2cb9e2d](https://github.com/jolars/panache/commit/2cb9e2d6a8daf9ee08c70eb57702cfef7fc84622))
- **wasm:** fix wasm build by fixing command invocation
  ([a9a29a7](https://github.com/jolars/panache/commit/a9a29a7039b51efd41a5964496e609d1ed5b244a))

## [2.2.0](https://github.com/jolars/panache/compare/v2.1.0...v2.2.0) (2026-02-13)

### Features

- **cli:** format and lint multiple files, or by globbing
  ([f53a8fd](https://github.com/jolars/panache/commit/f53a8fdde164ec4348027e2969cec2e9b84eeedd))
- **formatter:** initial formatting of execution options
  ([879b291](https://github.com/jolars/panache/commit/879b291ae4255f0a2a1cf68d8bb19b2a96ea2cf4))
- **formatter:** normalize hard line breaks to escaped
  ([ada9f0f](https://github.com/jolars/panache/commit/ada9f0ffc9b1c46b88881b801cc906a33509290b))

### Bug Fixes

- correctly parse and handle escaped line breaks
  ([49154ff](https://github.com/jolars/panache/commit/49154ffde8d36ce549803012ae3f4caa6eecc769))
- **formatter:** handle content after opening math delim
  ([ef8c220](https://github.com/jolars/panache/commit/ef8c2202e1192da7acd246b804a6d5bbbe09ec88))
- **lsp:** auto-detect flavor from file extension
  ([84dc96f](https://github.com/jolars/panache/commit/84dc96f26bcfa06d76588d8ec2a7c7f368be2258))
- make parser lossless
  ([4add809](https://github.com/jolars/panache/commit/4add809613bbe5db15549e8cd061a4d09fd19ee9))
- **parser:** check for blank line in math after delim
  ([f65858e](https://github.com/jolars/panache/commit/f65858e3fa60f3d3d08551008314b605ca51fb76))

## [2.1.0](https://github.com/jolars/panache/compare/v2.0.0...v2.1.0) (2026-02-12)

### Features

- **lsp:** add initial support for document symbols
  ([81a7ef9](https://github.com/jolars/panache/commit/81a7ef9b1bab9adf336924856b5451a89b05ccaa))

### Bug Fixes

- don't wrap quarto/rmd code chunk args in quotes
  ([48ebd68](https://github.com/jolars/panache/commit/48ebd68669f474b9ce334eaedcb2936d078449c9)),
  closes [#22](https://github.com/jolars/panache/issues/22)

## [2.0.0](https://github.com/jolars/panache/compare/v1.0.0...v2.0.0) (2026-02-12)

### ⚠ BREAKING CHANGES

- change external formatting to be opt-in

### Features

- add presets for external formatters
  ([70b297a](https://github.com/jolars/panache/commit/70b297a70afa8a503984c130384df4a2e2b6ac1c))
- add range formatting
  ([902cb95](https://github.com/jolars/panache/commit/902cb95924bd2be53da403726ca5418e67da34dd))
- change external formatting to be opt-in
  ([8d91753](https://github.com/jolars/panache/commit/8d917536de3d8454ab68e4b53bdbdea643a6650c))
- **formatter:** standardize unordered lists to `-` marker
  ([33ae608](https://github.com/jolars/panache/commit/33ae60838e4fbe26b4877aba492981ec17e7b578))
- implement a linter
  ([4af0d5e](https://github.com/jolars/panache/commit/4af0d5ecb104da94841073967653e1e36740f6c3))
- implement wrapping for links and images
  ([929f993](https://github.com/jolars/panache/commit/929f9931e468891b08e9d05c3d387bd807bc501a))
- **lsp:** integrate linter with LSP server
  ([f0ae3e9](https://github.com/jolars/panache/commit/f0ae3e90778dfe9b8b6e495655ef0ab721089887))

### Bug Fixes

- correctly deal with nested lists in definitions
  ([5f00893](https://github.com/jolars/panache/commit/5f008930aa4459c0db20cb813509c5daf021c251))
- correctly delegate non-stdin formatters
  ([869d473](https://github.com/jolars/panache/commit/869d47316ffe49e98f891e462f82a83fe59cfc3d))
- correctly praser backslash-escaped math
  ([c28cdc5](https://github.com/jolars/panache/commit/c28cdc5cfa05fcacd6c851f3686d96e1c7166ab3))
- don't use defunct `--write` flag
  ([bbe3291](https://github.com/jolars/panache/commit/bbe32915c8325e13e9d812b88137ee4a9c3dbb25))
- fix bug in flavor deserialization
  ([3e40177](https://github.com/jolars/panache/commit/3e401771ab01825ff088f666b3ce64828a540510))
- fix clippy problems
  ([5996d90](https://github.com/jolars/panache/commit/5996d90533ab8cad1d4db7f40e7cb32f5c6d5a8f))
- fix erroneous handling of blanklines in indented code
  ([d058b61](https://github.com/jolars/panache/commit/d058b61572a359774fdda3f4604e1939378d2f49))
- fix some linting issues
  ([11fc9a7](https://github.com/jolars/panache/commit/11fc9a758c78c0f719c6ebd08334fe616150e9e9))
- handle code blocks nested in lists
  ([761737d](https://github.com/jolars/panache/commit/761737dbc119b98aaf4f2fae74c9599e1fea3f78))
- **lsp:** correctly compute range to replace
  ([056f5cc](https://github.com/jolars/panache/commit/056f5cca2475a1a37d5d733c5f25b6e6fcdb7a49))
- properly emit table blanklines into AST
  ([c48fc9e](https://github.com/jolars/panache/commit/c48fc9e9b99a3971cf390472bfa3beb7ff2d2fe3))
- properly handle code blocks in lists
  ([42930e0](https://github.com/jolars/panache/commit/42930e0f2947e7c90590da9bb9d38d33faa81b51))
- refactor parser to capture lossless tree
  ([9bbfd9f](https://github.com/jolars/panache/commit/9bbfd9f35c1ed8e5dd892cd9bce3a5541993fb96))
- use async formatter in LSP formatting
  ([8efbb1a](https://github.com/jolars/panache/commit/8efbb1ac465fddb3bdbd731e23a4e3febc8d4c07))

## 1.0.0 (2026-02-11)

### ⚠ BREAKING CHANGES

- force subcommand use, add config to parse
- use block parser in formatter
- rename WrapMode options
- change second argument in `format()` to `Config`

### Features

- add `blank_lines` option
  ([c1080a4](https://github.com/jolars/panache/commit/c1080a42da9bbb6bc4c44c2a5dbad03d719c52ca))
- add `CodeSpan` to syntax
  ([4e63609](https://github.com/jolars/panache/commit/4e63609709c55e3e63cf8bb110f106f5c2422282))
- add `parse()` function
  ([18b85ac](https://github.com/jolars/panache/commit/18b85acbe9742f4eba22b2173b654ad6394768f3))
- add a block parser
  ([200965d](https://github.com/jolars/panache/commit/200965d5b328755afbc6d25ba43b0f228b9c49a2))
- add a LSP
  ([5befe3d](https://github.com/jolars/panache/commit/5befe3d221fa8fc15e89e82d28ddc613a380ac8b))
- add automatic flavor detection and configuration settings
  ([bf96aee](https://github.com/jolars/panache/commit/bf96aee2e7450f96d540695145c2502ff7524dd9))
- add basic formatter
  ([de69b6c](https://github.com/jolars/panache/commit/de69b6ca1b2221de514168d1b61b3e851624e967))
- add blank line after headings
  ([ee6f3e9](https://github.com/jolars/panache/commit/ee6f3e93c25bb889562706722184d5f57e517298))
- add completion
  ([7b74ed3](https://github.com/jolars/panache/commit/7b74ed3fc5effb62b4f8bb5f0a2422b9d8fcf95e))
- add emphasis
  ([c348dd2](https://github.com/jolars/panache/commit/c348dd2b10bf0a4b9164e0cac47afefa09975cad))
- add formatter playground
  ([2cd7148](https://github.com/jolars/panache/commit/2cd71484180db8c2634357242a52dcfde2f20f46))
- add line ending normalization and detection
  ([2e06143](https://github.com/jolars/panache/commit/2e0614363a7c307967bc97cfa094afebe2aa9e25))
- add parse subcommand
  ([f220fb3](https://github.com/jolars/panache/commit/f220fb37a4623b5af46c95a78c83200988454254))
- add placeholder for inline parser
  ([891883d](https://github.com/jolars/panache/commit/891883d9a150f34557da7c7737ef70d33a030cec))
- add support for footnote references
  ([cdbd4f8](https://github.com/jolars/panache/commit/cdbd4f82410b3721c6e6e54ca654b39d4e185fd5))
- add support for link attributes
  ([8ee3d98](https://github.com/jolars/panache/commit/8ee3d98f8dfc0ed72beb77f41297105f1a3b7629))
- add support for using remporary files with extformat
  ([b7f68a1](https://github.com/jolars/panache/commit/b7f68a14a04f1459416be33a5dafc6547085fc1f))
- break math blocks onto separate lines
  ([7727bba](https://github.com/jolars/panache/commit/7727bba09762a3d43660b6ba41e39569ef3eb72f))
- change second argument in `format()` to `Config`
  ([3f993e8](https://github.com/jolars/panache/commit/3f993e86afe41007d79f4d348628d0de8ace0a9a))
- corectly parse inline math
  ([085081c](https://github.com/jolars/panache/commit/085081cd9d799b7a9427b1f462f6b3398ec1626b))
- create custom paragraph wrapper
  ([15a1203](https://github.com/jolars/panache/commit/15a1203dcebc2d1f3fcb310d7e005f2ff3e6224c))
- enable bracketed spans and native spans by default
  ([788009c](https://github.com/jolars/panache/commit/788009ce20f892f4e46b3442f8a8849ae966addd))
- enable configurable backlash math support
  ([a207b1f](https://github.com/jolars/panache/commit/a207b1ffc1005d43f9af75e2def9447116f5faff))
- force subcommand use, add config to parse
  ([0fe779f](https://github.com/jolars/panache/commit/0fe779fb17681ebc2f3f2b794ba5c8d65faced00))
- handle headerless simple tables
  ([e346cf1](https://github.com/jolars/panache/commit/e346cf14b35a29239eb1481b70b8ebcfc4de4d9c))
- handle labels after equations
  ([826b61b](https://github.com/jolars/panache/commit/826b61b8e9657387b5570bbbd17506135bc67d04))
- implement backslash escape sequences
  ([8140e7f](https://github.com/jolars/panache/commit/8140e7f815ef3a1a301f0cd477f1636a0da0e055))
- implement code fences in block parser
  ([0c04bce](https://github.com/jolars/panache/commit/0c04bce9b1b76bca1cf30ca1a60713caf39088fc))
- implement config system for extensions
  ([8b3c02b](https://github.com/jolars/panache/commit/8b3c02b743ae7a80a00b74168d11f4c663d5c196))
- implement inline code span parsing
  ([00ed086](https://github.com/jolars/panache/commit/00ed086069717761d21f660d0be4e34f95a4e1a4))
- implement inline math parsing
  ([3fa4ca0](https://github.com/jolars/panache/commit/3fa4ca037864528549a47583fe0d2bbae5764838))
- implement line blocks
  ([56e285d](https://github.com/jolars/panache/commit/56e285d2a2502ead1e818442947fa4f88aed9415))
- improve handling of frontmatter in lexer and parser
  ([a4f0821](https://github.com/jolars/panache/commit/a4f0821c88b6618cd35648474cb9bc8ca6cfacf0))
- make block parser recursive
  ([60b0438](https://github.com/jolars/panache/commit/60b0438b009b01fc83df4a61eecb1328ef3235a2))
- normalize emphasis
  ([6ba2061](https://github.com/jolars/panache/commit/6ba2061736d4f623cb865f1bd583936b47dec764))
- package as flake
  ([b24730b](https://github.com/jolars/panache/commit/b24730bbbed5c11945b23f90a36a75185c761c5e))
- parse `BlankLine` in lexer
  ([d727494](https://github.com/jolars/panache/commit/d7274942a4878cdeb7d6510e2612fbec9d70f316))
- parse and format headings
  ([cc4f95c](https://github.com/jolars/panache/commit/cc4f95cde3c3cdf5985aee7d3a494747c506dbb9))
- parse div blocks
  ([df2e717](https://github.com/jolars/panache/commit/df2e71772c1ba813a04ae351d7c31c1a5ca8e290))
- parse horizontal rules
  ([9b48280](https://github.com/jolars/panache/commit/9b482807d23047b2227c1e701493b02afb492cbd))
- parse inline math as part of syntax
  ([d8ce545](https://github.com/jolars/panache/commit/d8ce54502b8cb745fbaa14ae5b393915fab2d6ca))
- partially implement reference links
  ([93fa82d](https://github.com/jolars/panache/commit/93fa82dbdde3efe95c98d0b70b73456022b8171d))
- properly format code blocks
  ([9e8e256](https://github.com/jolars/panache/commit/9e8e256f6679c0efb9b6d6be9b2d100fefc9f906))
- rename package to panache
  ([e64efb4](https://github.com/jolars/panache/commit/e64efb422a408ca2b4b2b448ae9ca5f0e25e3061))
- rename WrapMode options
  ([f6a6b55](https://github.com/jolars/panache/commit/f6a6b555a5be19b90e943f2c551391f80c647e38))
- show nice diffs with `--check` argument
  ([807428c](https://github.com/jolars/panache/commit/807428ccf71f0e434b8bf3d6671aa0a266e78eb6))
- suppor bracketed spans
  ([55668d3](https://github.com/jolars/panache/commit/55668d34ac31dce1871795b82e6bad8d32d15ed0))
- support citations
  ([4d30e28](https://github.com/jolars/panache/commit/4d30e285994c4151b3c94f217e8ff3145ac1e4e5))
- support definition lists
  ([3c64756](https://github.com/jolars/panache/commit/3c647566f78127ac9e104c9eb6d177798aea9016))
- support display math
  ([88a2d4a](https://github.com/jolars/panache/commit/88a2d4ace234b3cd05523201214a96c44616fe17))
- support example lists
  ([84a5ed6](https://github.com/jolars/panache/commit/84a5ed606f0ae0172e688aed9dd3f10340bdead3))
- support external formatting
  ([10aed07](https://github.com/jolars/panache/commit/10aed0706875ff541412957f5a8afa18d4c47b6a))
- support fancy lists
  ([4b41828](https://github.com/jolars/panache/commit/4b418280b7daf5b313b5dd82452e6280a7837e3c))
- support fenced divs
  ([cf2bafa](https://github.com/jolars/panache/commit/cf2bafadb6918c4bc9775b83a1a399f8823e9962))
- support formatting for pipe tables
  ([ce4378f](https://github.com/jolars/panache/commit/ce4378f07561ac5a7374e523cbf762e7f2864809))
- support grid tables
  ([642a8a3](https://github.com/jolars/panache/commit/642a8a338b513f12291efa00cb05123782e87e7a))
- support header attributes
  ([daa3fca](https://github.com/jolars/panache/commit/daa3fca3964c079bd00cfc36d42cc96199bc0e4b))
- support horizontal rules
  ([362357a](https://github.com/jolars/panache/commit/362357a8c0156703271b834a74ab98fce6556ec9))
- support image attributes
  ([f67f682](https://github.com/jolars/panache/commit/f67f682bc4b99a61f1a55a4ec7f88b911e6b4182))
- support images
  ([3b76a50](https://github.com/jolars/panache/commit/3b76a50c679929f06523d890aded759a6bcc8b27))
- support indented code blocks
  ([097239b](https://github.com/jolars/panache/commit/097239b1d0a109519cb4c666c0450bf0eede1876))
- support inline code attributes
  ([0feac47](https://github.com/jolars/panache/commit/0feac472a2be2d7c06fc89bfa7fce95da1e9c356))
- support inline footnotes
  ([c54bd3b](https://github.com/jolars/panache/commit/c54bd3b22d8ccf8f6f84817593dec7ea5479f4e8))
- support inline footnotes
  ([e379f65](https://github.com/jolars/panache/commit/e379f65a070e4fead28f958a0116908e947f6ec9))
- support inline latex
  ([81d7ee0](https://github.com/jolars/panache/commit/81d7ee0051f9a2066620a0ced9d05d5244aeb8a5))
- support inline links
  ([9d052dd](https://github.com/jolars/panache/commit/9d052ddfb1a697d57ae1f649a9ce3bce0902f869))
- support inline raw attributes
  ([189ded7](https://github.com/jolars/panache/commit/189ded7a0663073de473624771ff4f9e1ac97257))
- support latex blocks
  ([e211119](https://github.com/jolars/panache/commit/e2111196c53d3e92c10d841746aa59d0f6651905))
- support lazy block quotes
  ([6fa9e53](https://github.com/jolars/panache/commit/6fa9e53dfe8ac46f7fe372bfe0a7421c1ad91fd7))
- support lists
  ([e650b12](https://github.com/jolars/panache/commit/e650b125c9868c8ff60c602c4dfc0973ec1ecf2e))
- support metadata blocks
  ([7e4d320](https://github.com/jolars/panache/commit/7e4d3207f889e958b6b784507da57175359b51e6))
- support multiline tables
  ([0ecdf67](https://github.com/jolars/panache/commit/0ecdf67e190de323a4880f38d4ed630caf98e1e3))
- support native spans
  ([f57bdf2](https://github.com/jolars/panache/commit/f57bdf22f621f090bdf8b307f6676ff3176eb9a1))
- support pipe tables
  ([a9730cc](https://github.com/jolars/panache/commit/a9730ccf031aee64770529857a46c204426f1bf7))
- support raw blocks
  ([c17761e](https://github.com/jolars/panache/commit/c17761e30bf29a0851c347ae5335da31f26aa4d8))
- support raw html
  ([1839481](https://github.com/jolars/panache/commit/1839481640cddfbba6afc749da71b5a50cac2f94))
- support reference images and links
  ([0a5389d](https://github.com/jolars/panache/commit/0a5389d5aed9ea10d9f74de0fc9242154c9c7b01))
- support simple tables
  ([7f808ca](https://github.com/jolars/panache/commit/7f808ca723fca78bcb68ec3ae10100ceeb7720ba))
- support simple tables
  ([dba5cbf](https://github.com/jolars/panache/commit/dba5cbf17953e45aa5b3865031c28b5562c76999))
- support single and double backslash math
  ([9a72c6a](https://github.com/jolars/panache/commit/9a72c6a996b624b99d7008c31855f5f3b515bb14))
- support strikethrough
  ([5e4cb3b](https://github.com/jolars/panache/commit/5e4cb3bd0f3b21bab38a18e68b394ba141ea56e9))
- support sub- and superscript
  ([e313a81](https://github.com/jolars/panache/commit/e313a811750a9fbf93f5b59c02ab286b1ed03002))
- support table captions
  ([22240c5](https://github.com/jolars/panache/commit/22240c53280357e552b87e28b4474989de3d2055))
- use `rmarkdown` not `r-markdown`
  ([235363f](https://github.com/jolars/panache/commit/235363fe08a6736c1bd7be39c5b35554e22ac26d))
- use block parser in formatter
  ([60cb5b4](https://github.com/jolars/panache/commit/60cb5b4a856faf1626277a81ae2bedb6d29af263))

### Bug Fixes

- add basic handling of comments
  ([578f72f](https://github.com/jolars/panache/commit/578f72f41a28b4c24d0454eb55e50c525e710527))
- add missing stdin field
  ([4e27a82](https://github.com/jolars/panache/commit/4e27a8261487dc3b24f5e5cb8c68e01ac8cfaed8))
- add support for tex commands
  ([21c2f9b](https://github.com/jolars/panache/commit/21c2f9b96c640db8e81ea553f02775a116425453))
- allow multiple frontmatter blocks
  ([6e81a0d](https://github.com/jolars/panache/commit/6e81a0d6f9a92163c2a6b5ab64c5329390f248b2))
- **config:** avoid panic when unwrapping non-existent config
  ([752a72f](https://github.com/jolars/panache/commit/752a72fc7f8670da66a9c4fd6cae7a1267949ad4))
- correctly align and format right-aligned lists
  ([d15e8d8](https://github.com/jolars/panache/commit/d15e8d851c431a8e7e183bcdb07ad73b58802a4b))
- correctly catch horizontal rule with `*`
  ([7ae1e37](https://github.com/jolars/panache/commit/7ae1e379db8ffa70e0176d3f2a093c463d355f59))
- correctly extract language from blocks
  ([548d7c3](https://github.com/jolars/panache/commit/548d7c3f04c845a0a097ab6691017345f25af92d))
- correctly handle lazy continuation in definition lists
  ([47cbcc6](https://github.com/jolars/panache/commit/47cbcc6d3e65f1319ff14b6e50bd39e98170bf70))
- correctly parse bracketed spans in headings
  ([772656e](https://github.com/jolars/panache/commit/772656e2918a55e46087a4e979937554cbe27700))
- correctly parse commend end
  ([88a612c](https://github.com/jolars/panache/commit/88a612c00802a7659afa7f154759d3b61e0d0728))
- correctly parse headerless simple tables
  ([325b2c4](https://github.com/jolars/panache/commit/325b2c4ead54e398983a0b29a5a346c5a3430028))
- correctly parse html comments without preceding space
  ([e7180fd](https://github.com/jolars/panache/commit/e7180fd814408749edeca1ac2ba5fa0ae86ddcc3))
- correctly parse hyphens in text as non-list markers
  ([3eaa872](https://github.com/jolars/panache/commit/3eaa872fc370114212b89331c7b9d63d43891642))
- correctly sparse task list checkboxes
  ([037db65](https://github.com/jolars/panache/commit/037db6547ae2cfdc5466f14480d375625f36e245))
- correctly wrap flat lists
  ([afed9e3](https://github.com/jolars/panache/commit/afed9e3c73fcd2699ec1be173efc332b0a7f0aa7))
- correctly wrap in lists
  ([c06a73c](https://github.com/jolars/panache/commit/c06a73cf2d3d8f6d31b7df22dbe8e1f6b0c40e83))
- correctly wrap list items
  ([038b57a](https://github.com/jolars/panache/commit/038b57a80b827a772e20c2da62b1cd6e09434968))
- don't wrap math
  ([4e876c1](https://github.com/jolars/panache/commit/4e876c1ebb8ca2d8e2374c10904905f89a0f16ca))
- enforce Pandoc spec rules for inline math parsing
  ([2612ae5](https://github.com/jolars/panache/commit/2612ae5749aaa0412891845099d36fd7e1532818))
- fix clippy lints
  ([a5c646f](https://github.com/jolars/panache/commit/a5c646f6bf090a10371fccffddc2084277a3d8bd))
- fix continuation bug
  ([9e24a23](https://github.com/jolars/panache/commit/9e24a23249bacebe1fef78482baf3e1cc5a36898))
- fix failing test due to formatting
  ([96b4ec4](https://github.com/jolars/panache/commit/96b4ec409f7680fe66024a51845a7e05c0b1147b))
- fix handling of block quotes
  ([7a421af](https://github.com/jolars/panache/commit/7a421afcafeee6b9b686ba4e5c13c9b691387bcb))
- fix handling of fenced code blocks
  ([7a45752](https://github.com/jolars/panache/commit/7a45752d7044a49fa6ea7034056ebd6ca6ba983f))
- fix infinite loops
  ([62365e9](https://github.com/jolars/panache/commit/62365e95eff5bbf1c280e5ee8408c994789a5cf4))
- fix lint errors
  ([1326251](https://github.com/jolars/panache/commit/1326251524bdde3c42fa11f0ce1b65d57f2af3c8))
- fix linter warning
  ([9ad69a9](https://github.com/jolars/panache/commit/9ad69a9fb5f5b4d5f17f77b0c54047501ed58265))
- fix list indentation issue
  ([674c0b0](https://github.com/jolars/panache/commit/674c0b07374e2f338296c97a78ba0b32987f4c18))
- fix missing quote markers
  ([0685219](https://github.com/jolars/panache/commit/0685219ce8319a318387d7e6dc0f6a0276a2c34d))
- fix pandoc defaults
  ([62f6eb7](https://github.com/jolars/panache/commit/62f6eb740dc30ad13e71fc0a876b361796cc6f98))
- fix some clippy issues
  ([c36caa7](https://github.com/jolars/panache/commit/c36caa712baa5073e65a3330ad065000b6c098e2))
- fix word wrapping
  ([5cf939d](https://github.com/jolars/panache/commit/5cf939d415380bcced9209c35e652e1318164a6b))
- format syntax
  ([f00cc8a](https://github.com/jolars/panache/commit/f00cc8af73c7a390d48a811570437b0ca43b614c))
- handle headerless simple tables
  ([202858d](https://github.com/jolars/panache/commit/202858dfb3ea0106a83943d60cbb283136282765))
- handle lazy block quotes
  ([d92a732](https://github.com/jolars/panache/commit/d92a73275677a025be3826262c8bb77dce842f2b))
- handle links and images as children of a paragraph
  ([5f13634](https://github.com/jolars/panache/commit/5f13634e4f42d920d894ab293e0289ba10b449a0))
- handle links properly
  ([50b8475](https://github.com/jolars/panache/commit/50b847590fbbc9a73ce53a903ad7c0a8e29e91c6))
- handle nested block quotes
  ([7b92701](https://github.com/jolars/panache/commit/7b927019141cf7e8d1f2d6f69820616adde3102d))
- handle nested lists
  ([198a811](https://github.com/jolars/panache/commit/198a81144a2719a8fc8a3be4c007bbf8e4f898d3))
- handle tex environments
  ([f952861](https://github.com/jolars/panache/commit/f95286112c62f38fa66a83f4bb0d510e1144429e))
- handle wrapping around punctuation correctly
  ([ed79abc](https://github.com/jolars/panache/commit/ed79abcd5453929335e84331f8810afe67eb7bd4))
- improve list continuation parsing
  ([2f5bc99](https://github.com/jolars/panache/commit/2f5bc9927eb72c8e9daeea061a7ffb06c49228f2))
- initalize logger conditionally inside `format()`
  ([15b9be3](https://github.com/jolars/panache/commit/15b9be3fea2d577e6c7919ba90373df0e4007470))
- **lexer:** correctly parse `$$$` as block math
  ([59446d7](https://github.com/jolars/panache/commit/59446d7d7b8aa3dcbe095d5b51baa98061ac2f4a))
- make block quote parsing more robust
  ([c361bcf](https://github.com/jolars/panache/commit/c361bcfeb882bac5524dd7d6ad2f95e0b66cf282))
- normalize line endings to unix style
  ([88c000f](https://github.com/jolars/panache/commit/88c000f8b239327fb9158363ffcd6ff9d9b0da2e))
- omit block quote markers from wrapped paragraph
  ([d067268](https://github.com/jolars/panache/commit/d06726818e180109d799bfaf98c46af0238f8ae8))
- pandoc has raw_tex by default
  ([3e83ccb](https://github.com/jolars/panache/commit/3e83ccb6a61ef74de3f6ab4d745f8e64d01dec04))
- parse dollar signs as text
  ([2503bed](https://github.com/jolars/panache/commit/2503bed1b7780e7b2e9c12334772965563793553))
- parse inline math as part of paragraph
  ([2e42843](https://github.com/jolars/panache/commit/2e42843c17c4cc8ce2d5c6f4dfb7e6dffce5b3fb))
- properly handle attributes
  ([75f5d43](https://github.com/jolars/panache/commit/75f5d43631666fce1a074f30174fd8ada6f9222e))
- properly handle fenced divs
  ([eed54f8](https://github.com/jolars/panache/commit/eed54f826fba97e1f0231085beb7baa6675050f3))
- properly handle lazy continuation
  ([5bd232b](https://github.com/jolars/panache/commit/5bd232bb7eb903be3f59ce20a17ac9470e843204))
- remove clippy warnings
  ([d8819c3](https://github.com/jolars/panache/commit/d8819c37832b2cf7f0d2b393a109ff0f5bf0fa1c))
- remove unchanged variable
  ([199b77a](https://github.com/jolars/panache/commit/199b77af6608a5842083613dac2f52191b9bd763))
- support numbered lists
  ([5435b5f](https://github.com/jolars/panache/commit/5435b5f8a97760bb94bf9b74cf90a4def6951d42))
- use a for loop instead of while
  ([8c99913](https://github.com/jolars/panache/commit/8c99913eea450f240a50936310a8c6258f102e9c))

### Performance Improvements

- add `byte_offset` to avoid recomputing each time
  ([bc97d3b](https://github.com/jolars/panache/commit/bc97d3bea6749aa3fc677652c4115bc9b9663bea))
- disable `debug!` and `trace!` in release builds
  ([b40d27c](https://github.com/jolars/panache/commit/b40d27cc7729540d7acb22473bef22f5ad5aef77))
- move assertion into debug profile
  ([fa73acd](https://github.com/jolars/panache/commit/fa73acd830116a07f42e78c0f9edddf4d136c33b))
- preallocate string size
  ([d989e26](https://github.com/jolars/panache/commit/d989e26ac640b5eb27d588d524d0e04671c7e202))
- reduce allocations in wrap_text
  ([3ccda66](https://github.com/jolars/panache/commit/3ccda66a6b4b66c003f4e1a36bb8330f273ddee7))
- simplify paragraph wrapper
  ([8235242](https://github.com/jolars/panache/commit/8235242d6ae741c09513d5f90a0fd8b3b92f1720))
- switch to trace logging
  ([e4a0beb](https://github.com/jolars/panache/commit/e4a0bebf17a19de96f994a0ab7eefc2c367ba4a1))
