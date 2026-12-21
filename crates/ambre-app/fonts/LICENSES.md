# Bundled font licenses

Fonts shipped under this directory are served from `/fonts/` and copied to
`dist/fonts/` by Trunk. The Noto faces are under the **SIL Open Font License,
Version 1.1** (OFL) -- full text in [`OFL.txt`](./OFL.txt); the DejaVu faces
are under the permissive, OFL-compatible Bitstream Vera / DejaVu license.

| File | Family | Source | License |
| :--- | :--- | :--- | :--- |
| `NotoSans-Regular.ttf` | Noto Sans | Google Noto Fonts | OFL 1.1 |
| `NotoSans-Bold.ttf` | Noto Sans | Google Noto Fonts | OFL 1.1 |
| `NotoSans-Italic.ttf` | Noto Sans | Google Noto Fonts | OFL 1.1 |
| `NotoSans-BoldItalic.ttf` | Noto Sans | Google Noto Fonts | OFL 1.1 |
| `NotoSans-Medium.ttf` | Noto Sans Medium, cut to the codepoints of `NotoSans-Regular.ttf` | Google Noto Fonts 2.015, `notofonts/notofonts.github.io` at `e454dbec6cefaa8ecabfbab59881a68a1af43cb9`, unhinted, cut by `pyftsubset` | OFL 1.1 |
| `NotoSerif-Regular.ttf` | Noto Serif, Latin subset | Google Noto Fonts 2.004, cut by `pyftsubset` | OFL 1.1 |
| `NotoSerif-Bold.ttf` | Noto Serif, Latin subset | Google Noto Fonts 2.004, cut by `pyftsubset` | OFL 1.1 |
| `NotoSerif-Italic.ttf` | Noto Serif, Latin subset | Google Noto Fonts 2.004, cut by `pyftsubset` | OFL 1.1 |
| `NotoSansSC-Regular.otf` | Noto Sans SC | Google Noto Fonts | OFL 1.1 |
| `NotoSansArabic-Regular.ttf` | Noto Sans Arabic | Google Noto Fonts | OFL 1.1 |
| `NotoSansDevanagari-Regular.ttf` | Noto Sans Devanagari | Google Noto Fonts | OFL 1.1 |
| `NotoColorEmoji.ttf` | Noto Color Emoji (CBDT bitmap build) | Google Noto Emoji | OFL 1.1 |
| `DejaVuSerif.ttf` | DejaVu Serif | DejaVu Fonts | Bitstream Vera / DejaVu (OFL-compatible, permissive) |
| `DejaVuSansMono.ttf` | DejaVu Sans Mono | DejaVu Fonts | Bitstream Vera / DejaVu (OFL-compatible, permissive) |

The OFL permits embedding, redistribution, and self-hosting (which Ambre relies
on: fonts are served same-origin, never from a CDN) with no runtime-attribution
burden in the UI. `NotoColorEmoji.ttf` is the CBDT embedded-bitmap build:
swash 0.2.7 rasterizes its color glyphs (`Content::Color`, RGBA), whereas the
COLRv1 vector build is not yet supported by swash.

## Metric faces

Each face stands in for a family Ambre cannot ship, with the same advance widths
(`specs/1-Foundations/ambre-spec-render-assets.md`, `CANVAS-101`). EB Garamond alone keeps
its own widths, since no free face holds those of Garamond. Each file is the upstream
file unmodified, fetched from the URL below at a pinned commit. Its git blob id was checked
against the upstream tree at that commit, and its SHA-256 is recorded here. Every face is
under the SIL Open Font License 1.1, which permits embedding in a document, and its `fsType`
reads 0, installable embedding, so the PDF export may embed it. Each family carries its own
licence text, `OFL-<Face>.txt`, with its copyright line.

| File | Stands in for | Bytes | SHA-256 | Source | Licence |
| :--- | :--- | ---: | :--- | :--- | :--- |
| `Gelasio-Regular.ttf` | Georgia | 147572 | `48c797fbe0e07c48a18cb962e7bdfa23f19618327dddf54093265328dc9eb39d` | <https://raw.githubusercontent.com/SorkinType/Gelasio/7ab20e7e5c42791e603b9ee3201a0b49849cfdb2/fonts/ttf/Gelasio-Regular.ttf> | OFL 1.1, `OFL-Gelasio.txt` |
| `Gelasio-Bold.ttf` | Georgia | 148380 | `e0ef3addf1acf35f5c6aef2be00d0a2c01363bf70a5950e16650976051a0c462` | <https://raw.githubusercontent.com/SorkinType/Gelasio/7ab20e7e5c42791e603b9ee3201a0b49849cfdb2/fonts/ttf/Gelasio-Bold.ttf> | OFL 1.1, `OFL-Gelasio.txt` |
| `Gelasio-Italic.ttf` | Georgia | 160268 | `1d8bda4ff258bb8251eae4f7d7500c8d97d084136192bb264bc2305168765d1b` | <https://raw.githubusercontent.com/SorkinType/Gelasio/7ab20e7e5c42791e603b9ee3201a0b49849cfdb2/fonts/ttf/Gelasio-Italic.ttf> | OFL 1.1, `OFL-Gelasio.txt` |
| `Gelasio-BoldItalic.ttf` | Georgia | 160812 | `aa87e21b46aef3dcb50a68dc6e1946f0c0a9819d067e4be6a98a6daa8f5b3c16` | <https://raw.githubusercontent.com/SorkinType/Gelasio/7ab20e7e5c42791e603b9ee3201a0b49849cfdb2/fonts/ttf/Gelasio-BoldItalic.ttf> | OFL 1.1, `OFL-Gelasio.txt` |
| `Carlito-Regular.ttf` | Calibri | 628032 | `f6418f708baede9789daef5d458c0f53d2a888af9820e8062934e504fedc6595` | <https://raw.githubusercontent.com/google/fonts/ea38d571f5afd617cab890d5e86377c75ced3e99/ofl/carlito/Carlito-Regular.ttf> | OFL 1.1, `OFL-Carlito.txt` |
| `Carlito-Bold.ttf` | Calibri | 682468 | `bb5d20f79b82599ec72983597437373a80f2d2085fa91fc144fd74e876a594db` | <https://raw.githubusercontent.com/google/fonts/ea38d571f5afd617cab890d5e86377c75ced3e99/ofl/carlito/Carlito-Bold.ttf> | OFL 1.1, `OFL-Carlito.txt` |
| `Carlito-Italic.ttf` | Calibri | 615236 | `0b019225e58d702bfedcbd35c21696769f8ee115cb6343f84c2f240312450d1c` | <https://raw.githubusercontent.com/google/fonts/ea38d571f5afd617cab890d5e86377c75ced3e99/ofl/carlito/Carlito-Italic.ttf> | OFL 1.1, `OFL-Carlito.txt` |
| `Carlito-BoldItalic.ttf` | Calibri | 808508 | `b32928186c119599e03ca6a1ffc680fdcb7fac95772f4b95d989cf6cd3861517` | <https://raw.githubusercontent.com/google/fonts/ea38d571f5afd617cab890d5e86377c75ced3e99/ofl/carlito/Carlito-BoldItalic.ttf> | OFL 1.1, `OFL-Carlito.txt` |
| `Caladea-Regular.ttf` | Cambria | 81600 | `f1e899278b7b4491aba5b6a8253c4b04c050cc59b21865be5c37559a775153cd` | <https://raw.githubusercontent.com/google/fonts/ea38d571f5afd617cab890d5e86377c75ced3e99/ofl/caladea/Caladea-Regular.ttf> | OFL 1.1, `OFL-Caladea.txt` |
| `Caladea-Bold.ttf` | Cambria | 84492 | `ae3cb2dcbc925809dd29d2a44e9802211cab66be541bacbfc9c08c74b27c3742` | <https://raw.githubusercontent.com/google/fonts/ea38d571f5afd617cab890d5e86377c75ced3e99/ofl/caladea/Caladea-Bold.ttf> | OFL 1.1, `OFL-Caladea.txt` |
| `Caladea-Italic.ttf` | Cambria | 83780 | `4359a8e24f748b6447b1ff6d7a174febe70961d29f8bb8634b56dacd740a3deb` | <https://raw.githubusercontent.com/google/fonts/ea38d571f5afd617cab890d5e86377c75ced3e99/ofl/caladea/Caladea-Italic.ttf> | OFL 1.1, `OFL-Caladea.txt` |
| `Caladea-BoldItalic.ttf` | Cambria | 83356 | `ccabaa7b7e2fdf253d2b1a5fa699dd8a3df8d835a9eb285ad82631a677eb76c0` | <https://raw.githubusercontent.com/google/fonts/ea38d571f5afd617cab890d5e86377c75ced3e99/ofl/caladea/Caladea-BoldItalic.ttf> | OFL 1.1, `OFL-Caladea.txt` |
| `Arimo-Regular.ttf` | Arial | 478712 | `41b22bc8f0b51f932825d37bc55b5eb6ba67dfe599a626e4aff2b43b624f9f8c` | <https://raw.githubusercontent.com/googlefonts/arimo/22e482e2ce0ebb2e6f88ba49d029d60f558d5d67/fonts/ttf/Arimo-Regular.ttf> | OFL 1.1, `OFL-Arimo.txt` |
| `Arimo-Bold.ttf` | Arial | 485872 | `d7a8b187cf8444d4cfee102e8eae9e3043682fd5106d5d33ed677fe268a0e2ba` | <https://raw.githubusercontent.com/googlefonts/arimo/22e482e2ce0ebb2e6f88ba49d029d60f558d5d67/fonts/ttf/Arimo-Bold.ttf> | OFL 1.1, `OFL-Arimo.txt` |
| `Arimo-Italic.ttf` | Arial | 502332 | `ffdf690e4357a392e4edcc3df0b3adb0302920f75e54f2e6eec355afbe7edcba` | <https://raw.githubusercontent.com/googlefonts/arimo/22e482e2ce0ebb2e6f88ba49d029d60f558d5d67/fonts/ttf/Arimo-Italic.ttf> | OFL 1.1, `OFL-Arimo.txt` |
| `Arimo-BoldItalic.ttf` | Arial | 508508 | `77c967d49d4ef4a63c39fbcd1e27892102e503e35a20983cb058430c4f268b34` | <https://raw.githubusercontent.com/googlefonts/arimo/22e482e2ce0ebb2e6f88ba49d029d60f558d5d67/fonts/ttf/Arimo-BoldItalic.ttf> | OFL 1.1, `OFL-Arimo.txt` |
| `Tinos-Regular.ttf` | Times New Roman | 521588 | `60a0e8ef0c04dd5dd69ffe91025fa2ae5836cbd35600a82ba031977557e2cb61` | <https://raw.githubusercontent.com/googlefonts/tinos/4106aab86ddefe26d58a69745e04ae9479d22993/fonts/ttf/Tinos-Regular.ttf> | OFL 1.1, `OFL-Tinos.txt` |
| `Tinos-Bold.ttf` | Times New Roman | 597880 | `393269dbab8899f938db19783eca5eac92eb431f7ae0ab45b8349ca895f1a06b` | <https://raw.githubusercontent.com/googlefonts/tinos/4106aab86ddefe26d58a69745e04ae9479d22993/fonts/ttf/Tinos-Bold.ttf> | OFL 1.1, `OFL-Tinos.txt` |
| `Tinos-Italic.ttf` | Times New Roman | 565016 | `5942266ed398b155d7dc23e36833e7ec6be988f2439bdbeb8ef1bede808eaa91` | <https://raw.githubusercontent.com/googlefonts/tinos/4106aab86ddefe26d58a69745e04ae9479d22993/fonts/ttf/Tinos-Italic.ttf> | OFL 1.1, `OFL-Tinos.txt` |
| `Tinos-BoldItalic.ttf` | Times New Roman | 578976 | `a5de79f0fe863ea0954757acb3d47b3ccd0a930ce3dd5b97230cd3866790a06e` | <https://raw.githubusercontent.com/googlefonts/tinos/4106aab86ddefe26d58a69745e04ae9479d22993/fonts/ttf/Tinos-BoldItalic.ttf> | OFL 1.1, `OFL-Tinos.txt` |
| `Cousine-Regular.ttf` | Courier New | 296856 | `5a57f0184000371cb22fe3fcea4c500354cab1a69efaf7beaf3e6eca6ecfefea` | <https://raw.githubusercontent.com/googlefonts/cousine/c0fbdb438443968c884a5c13f5f9bee916a7f89b/fonts/ttf/Cousine-Regular.ttf> | OFL 1.1, `OFL-Cousine.txt` |
| `Cousine-Bold.ttf` | Courier New | 298048 | `331215ec6445f41e98d8971251bb6237e722907f4101faae990583accfe79545` | <https://raw.githubusercontent.com/googlefonts/cousine/c0fbdb438443968c884a5c13f5f9bee916a7f89b/fonts/ttf/Cousine-Bold.ttf> | OFL 1.1, `OFL-Cousine.txt` |
| `Cousine-Italic.ttf` | Courier New | 306880 | `afb869eee8643d09915c3286edb61dad66278ceb1511c79b474ce21548421bcd` | <https://raw.githubusercontent.com/googlefonts/cousine/c0fbdb438443968c884a5c13f5f9bee916a7f89b/fonts/ttf/Cousine-Italic.ttf> | OFL 1.1, `OFL-Cousine.txt` |
| `Cousine-BoldItalic.ttf` | Courier New | 308292 | `7f804549c941ceaac0a9635389ed09c4bbc86e4bfe37589191dacd1b5b0e26a5` | <https://raw.githubusercontent.com/googlefonts/cousine/c0fbdb438443968c884a5c13f5f9bee916a7f89b/fonts/ttf/Cousine-BoldItalic.ttf> | OFL 1.1, `OFL-Cousine.txt` |
| `EBGaramond-Regular.ttf` | Garamond | 627304 | `2028dc06d3c130b4761693481436a32a8e35ed500bf58c25c53de004106125b8` | <https://raw.githubusercontent.com/octaviopardo/EBGaramond12/106a4a6d377987459ae5e68673a4570f13b957fb/fonts/ttf/EBGaramond-Regular.ttf> | OFL 1.1, `OFL-EBGaramond.txt` |
| `EBGaramond-Bold.ttf` | Garamond | 687396 | `0cfed122e51e3fd44ccedaef7637efed6d5bdc4ad89a6117d70241510309a186` | <https://raw.githubusercontent.com/octaviopardo/EBGaramond12/106a4a6d377987459ae5e68673a4570f13b957fb/fonts/ttf/EBGaramond-Bold.ttf> | OFL 1.1, `OFL-EBGaramond.txt` |
| `EBGaramond-Italic.ttf` | Garamond | 602136 | `d4ad1d0a9390d26d6d3f176117a1d121441edb8c8632bfca52cfad084b9059cb` | <https://raw.githubusercontent.com/octaviopardo/EBGaramond12/106a4a6d377987459ae5e68673a4570f13b957fb/fonts/ttf/EBGaramond-Italic.ttf> | OFL 1.1, `OFL-EBGaramond.txt` |
| `EBGaramond-BoldItalic.ttf` | Garamond | 631696 | `3437cf76a720b01580218614e7f0ce9d66035a075c34a98394cec9a888cf38d6` | <https://raw.githubusercontent.com/octaviopardo/EBGaramond12/106a4a6d377987459ae5e68673a4570f13b957fb/fonts/ttf/EBGaramond-BoldItalic.ttf> | OFL 1.1, `OFL-EBGaramond.txt` |
