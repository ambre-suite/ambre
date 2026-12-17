# THIRD-PARTY INTEROP FIXTURES

Each input fixture copied from another project, one row per file. The licence text of each source
is under `fixtures/licences/`, named after its repository. A file this repository wrote, by hand or
through a committed script, has its row in `fixtures/AUTHORED.md` instead. A file a test assembles
in memory has no row. The rules are `ambre-spec-interop.md section 1.4`, and
`just fixture-provenance` holds them.

One file is a cut of its upstream file, never an edit of it: the Wycheproof vectors keep 87
vectors of the upstream group, unchanged, under the cap of a fixture. The rustdoc of
`WYCHEPROOF` in `crates/ambre-crypto/src/call/chunk_tests.rs` states which.

Three more are cuts of their upstream JSON, the values unchanged: the first X-Wing vector of its
draft, an ML-DSA-65 key generation test of the NIST ACVP server (`tcId` 26), and three ML-DSA-65
signature verification tests of the same server (`tcId` 32, 40 and 44, external interface,
pure). The tests that read them are in `crates/ambre-crypto/src/keys/post_quantum_tests.rs`.

| Path in Ambre | Upstream repository | Upstream commit | Upstream path | Licence | Copyright |
|---|---|---|---|---|---|
| `crates/ambre-xlsx/tests/fixtures/calamine/absolute_shared_formula.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/absolute_shared_formula.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/any_sheets.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/any_sheets.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/borders.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/borders.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/date.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/date.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/date_1904.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/date_1904.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/errors.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/errors.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/has_x000D_.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/has_x000D_.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/merge_cells.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/merge_cells.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/password_protected.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/password_protected.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/picture.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/picture.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/pivots.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/pivots.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/rich_text_shared_strings.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/rich_text_shared_strings.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/shared_formula_dragged.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/shared_formula_dragged.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/shared_formula_function_names.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/shared_formula_function_names.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/shared_formula_reversed.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/shared_formula_reversed.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/shared_formula_simple.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/shared_formula_simple.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/strict_iso_paths.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/strict_iso_paths.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/styles.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/styles.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-xlsx/tests/fixtures/calamine/table-multiple.xlsx` | https://github.com/tafia/calamine | `57011cf6b1430785d0c47e5ad6eb76081d7c0e22` | `tests/table-multiple.xlsx` | MIT | Copyright (c) 2016 Johann Tuffe |
| `crates/ambre-docx/tests/fixtures/pandoc/block_quotes.docx` | https://github.com/jgm/pandoc | `e07fd5c33a0f63a6241115e341c9efda72bf155d` | `test/docx/block_quotes.docx` | GPL-2.0-or-later | Copyright (C) 2006-2024 John MacFarlane |
| `crates/ambre-docx/tests/fixtures/pandoc/codeblock.docx` | https://github.com/jgm/pandoc | `e07fd5c33a0f63a6241115e341c9efda72bf155d` | `test/docx/codeblock.docx` | GPL-2.0-or-later | Copyright (C) 2006-2024 John MacFarlane |
| `crates/ambre-docx/tests/fixtures/pandoc/comments.docx` | https://github.com/jgm/pandoc | `e07fd5c33a0f63a6241115e341c9efda72bf155d` | `test/docx/comments.docx` | GPL-2.0-or-later | Copyright (C) 2006-2024 John MacFarlane |
| `crates/ambre-docx/tests/fixtures/pandoc/headers.docx` | https://github.com/jgm/pandoc | `e07fd5c33a0f63a6241115e341c9efda72bf155d` | `test/docx/headers.docx` | GPL-2.0-or-later | Copyright (C) 2006-2024 John MacFarlane |
| `crates/ambre-docx/tests/fixtures/pandoc/image.docx` | https://github.com/jgm/pandoc | `e07fd5c33a0f63a6241115e341c9efda72bf155d` | `test/docx/image.docx` | GPL-2.0-or-later | Copyright (C) 2006-2024 John MacFarlane |
| `crates/ambre-docx/tests/fixtures/pandoc/inline_formatting.docx` | https://github.com/jgm/pandoc | `e07fd5c33a0f63a6241115e341c9efda72bf155d` | `test/docx/inline_formatting.docx` | GPL-2.0-or-later | Copyright (C) 2006-2024 John MacFarlane |
| `crates/ambre-docx/tests/fixtures/pandoc/links.docx` | https://github.com/jgm/pandoc | `e07fd5c33a0f63a6241115e341c9efda72bf155d` | `test/docx/links.docx` | GPL-2.0-or-later | Copyright (C) 2006-2024 John MacFarlane |
| `crates/ambre-docx/tests/fixtures/pandoc/lists.docx` | https://github.com/jgm/pandoc | `e07fd5c33a0f63a6241115e341c9efda72bf155d` | `test/docx/lists.docx` | GPL-2.0-or-later | Copyright (C) 2006-2024 John MacFarlane |
| `crates/ambre-docx/tests/fixtures/pandoc/notes.docx` | https://github.com/jgm/pandoc | `e07fd5c33a0f63a6241115e341c9efda72bf155d` | `test/docx/notes.docx` | GPL-2.0-or-later | Copyright (C) 2006-2024 John MacFarlane |
| `crates/ambre-docx/tests/fixtures/pandoc/tables.docx` | https://github.com/jgm/pandoc | `e07fd5c33a0f63a6241115e341c9efda72bf155d` | `test/docx/tables.docx` | GPL-2.0-or-later | Copyright (C) 2006-2024 John MacFarlane |
| `crates/ambre-docx/tests/fixtures/pandoc/track_changes_deletion.docx` | https://github.com/jgm/pandoc | `e07fd5c33a0f63a6241115e341c9efda72bf155d` | `test/docx/track_changes_deletion.docx` | GPL-2.0-or-later | Copyright (C) 2006-2024 John MacFarlane |
| `crates/ambre-docx/tests/fixtures/pandoc/track_changes_insertion.docx` | https://github.com/jgm/pandoc | `e07fd5c33a0f63a6241115e341c9efda72bf155d` | `test/docx/track_changes_insertion.docx` | GPL-2.0-or-later | Copyright (C) 2006-2024 John MacFarlane |
| `crates/ambre-docx/tests/fixtures/pandoc/track_changes_move.docx` | https://github.com/jgm/pandoc | `e07fd5c33a0f63a6241115e341c9efda72bf155d` | `test/docx/track_changes_move.docx` | GPL-2.0-or-later | Copyright (C) 2006-2024 John MacFarlane |
| `crates/ambre-docx/tests/fixtures/pandoc/track_changes_scrubbed_metadata.docx` | https://github.com/jgm/pandoc | `e07fd5c33a0f63a6241115e341c9efda72bf155d` | `test/docx/track_changes_scrubbed_metadata.docx` | GPL-2.0-or-later | Copyright (C) 2006-2024 John MacFarlane |
| `crates/ambre-docx/tests/fixtures/open-xml-sdk/Comment004.docx` | https://github.com/dotnet/Open-XML-SDK | `431ab05cf160248cc3885a4a766026d4f8243792` | `test/DocumentFormat.OpenXml.Tests.Assets/assets/TestDataStorage/O15Conformance/WD/CommentExTest/Comments-Sample-15-12-01/Comment004.docx` | MIT | Copyright (c) .NET Foundation and Contributors |
| `crates/ambre-docx/tests/fixtures/open-xml-sdk/strict-numbering.docx` | https://github.com/dotnet/Open-XML-SDK | `431ab05cf160248cc3885a4a766026d4f8243792` | `test/DocumentFormat.OpenXml.Tests.Assets/assets/TestDataStorage/O14ISOStrict/Word/numFmt-Numbering Format-val-decimalEnclosedFullstop.docx` | MIT | Copyright (c) .NET Foundation and Contributors |
| `crates/ambre-crypto/tests/fixtures/wycheproof/chacha20_poly1305_test.json` | https://github.com/C2SP/wycheproof | `65ca494727a52944c204441c860b039e6786b99b` | `testvectors_v1/chacha20_poly1305_test.json` | Apache-2.0 | Copyright 2016 Google Inc. |
| `crates/ambre-crypto/tests/fixtures/post_quantum/xwing_test_vectors.json` | https://github.com/dconnolly/draft-connolly-cfrg-xwing-kem | `984c2f7a93b8f8d8f8073ebb53f9f4ce50b5babd` | `spec/test-vectors.json` | BSD-2-Clause | Copyright (c) IETF Trust and the persons identified as the document authors |
| `crates/ambre-crypto/tests/fixtures/post_quantum/ml_dsa_65_keygen.json` | https://github.com/usnistgov/ACVP-Server | `c719d09ba78c58c8a2083f0967c23fafb2e088bc` | `gen-val/json-files/ML-DSA-keyGen-FIPS204/internalProjection.json` | NIST-Software | National Institute of Standards and Technology, a work of the US government |
| `crates/ambre-crypto/tests/fixtures/post_quantum/ml_dsa_65_sigver.json` | https://github.com/usnistgov/ACVP-Server | `c719d09ba78c58c8a2083f0967c23fafb2e088bc` | `gen-val/json-files/ML-DSA-sigVer-FIPS204/internalProjection.json` | NIST-Software | National Institute of Standards and Technology, a work of the US government |
