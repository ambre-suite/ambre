# AMBRE -- TRAME: THE OPEN CHOICES A SURVEY READS

**Type:** Working note (survey of other spreadsheets)
**Date:** 2026-12-10. **Code read:** the branch `ccr-41109845-w17-choices-trame-toile-v1` on that day.
**Sources read:** a row marked "fetched" quotes a page fetched on 2026-12-10. A row marked "excerpt"
quotes a search excerpt, because the network of the session refused the host or the page moved.

> A working note, and not a specification. It answers the questions that
> `specs/audits/product-choices-2026-12-10.md` section 4.7 files under the
> `A study settles the open product choices of Trame` Story (`ambre-roadmap.md` V1).
> A settled answer lands in the row it names. An open answer goes to the owner.

## 1. METHOD

Each question reads Excel, Google Sheets and LibreOffice Calc. Excel and the OpenDocument format are
the two formats Trame reads and writes, so a behaviour that changes a value across a round trip
weighs more than a habit. The study ran no spreadsheet by hand, and no usability test.

An answer is **settled** when the three suites agree, when a format forces it, or when one
documented behaviour exists and no source contradicts it. An answer is **open** when the suites
split, or when no source documents a behaviour.

## 2. THE SETTLED ANSWERS

| Question | Row | Answer | Evidence |
| :--- | :--- | :--- | :--- |
| trame-auto-alignment | `TRAME-UI-093` | a number right, a boolean and an error centred, text left | ECMA-376 `ST_HorizontalAlignment`: `general` centres a boolean (excerpt). Excel help: "centers logical and error values" (excerpt). Calc stores a boolean as a number |
| trame-condformat-first-match | `TRAME-FEAT-017` | every matching rule applies, a higher rule wins a conflict, and a rule may stop the rest | Excel: formats that do not conflict all apply, and Stop If True ends the walk (MS-cf, fetched). The xlsx `stopIfTrue` attribute carries it, so a round trip needs it. Sheets and Calc take the first match (GS-cf, LO-cf, fetched), which is the case where every rule stops |
| trame-csv-delimiter-detect | `TRAME-IO-006` | an import dialog shows the detected delimiter and a preview | Excel Power Query (MS-pq, fetched), Sheets "Separator: Detect automatically" (GS-import, fetched) and Calc's Text Import dialog (LO-csv, fetched) each show the separator before the import |
| trame-csv-import-over-values | `TRAME-IO-038` | an import at a cell replaces the range the file covers | Sheets: "Replace data starting at selected cell" (GS-import, fetched). No suite documents a merge that keeps the old value under an empty field |
| trame-ctrl-enter-fill-shift | `TRAME-UI-166` | each relative reference shifts by the offset of its cell | Excel: "enters the formula in each cell of the range, using A1 as a relative reference" (MS-tips, fetched). Calc fills the same way (LO-keys, fetched) |
| trame-filter-hidden-count | `TRAME-FEAT-046`, `TRAME-FEAT-033` | the status bar reads the rows shown of the total while a filter holds | Excel and Calc read "N of M records found" (excerpts). A Sheets table reads its shown rows of its total (GS-filter, fetched). No suite uses a passing notice |
| trame-filter-one-column | `TRAME-FEAT-032` | one condition per column, the columns combined with AND | Excel: "Filters are additive" (MS-filter, fetched). The xlsx `autoFilter` holds one `filterColumn` per column |
| trame-formula-parens | `TRAME-033` | a formula keeps the parentheses its author typed | the Excel binary format stores them as display tokens, whose one purpose is to keep them through a save (MS-xls, fetched) |
| trame-merge-over-values | `TRAME-019` | a merge over values warns, then keeps the top-left value | Excel keeps "only the content in the upper left" (excerpt). Sheets warns, then merges. Calc asks what to do with the hidden cells (LO-merge, fetched). No suite refuses |
| trame-paste-blank-cells | `TRAME-UI-062` | a blank source cell clears its destination, and skipping blanks is an option | Excel "Skip blanks" (MS-paste, fetched) and Calc "Skip empty cells" (LO-paste, fetched) are options, off by default |
| trame-pdf-merge-break | `TRAME-IO-083` | keep the current rule: a merged block split by a break prints its part on each page | Excel and Calc split the block at the break (excerpts). No suite moves the block whole to one page |
| trame-status-aggregates | `TRAME-UI-195` | the reader picks the aggregates the band shows | Excel toggles each item (MS-status, fetched). Sheets (GS-sum, fetched) and Calc (LO-status, fetched) switch on a click. The default is an open question below |

## 3. THE OPEN QUESTIONS

| Question | Row | What the survey found | Recommendation |
| :--- | :--- | :--- | :--- |
| trame-context-menu-entries | `TRAME-UI-085` | no suite documents its entry list | keep the scope table of the spec |
| trame-csv-delimiter-detect | `TRAME-IO-035` | no suite documents its candidates or its window; Power Query offers colon, comma, equals, semicolon, space and tab (MS-pq, fetched) | add the pipe, and score each candidate over the first lines |
| trame-filter-case-variants | `TRAME-257` | Excel lists one entry per word whatever its case (a bug report and a forum, excerpts) | one case-folded entry |
| trame-locale-typing-default | `TRAME-237` | Excel and Calc read the reader's locale, Sheets the file's (GS-locale, LO-locale, fetched); no suite types in the reader's and shows in the file's | the file's locale, the one co-editing precedent |
| trame-merge-fill-mixed-blocks | `TRAME-143` | Excel refuses, by a forum and a sort page (excerpts) | refuse with a notice |
| trame-new-sheet-focus | `TRAME-159` | no page says which sheet a new sheet leaves active | open the new sheet |
| trame-overflow-ellipsis | `TRAME-UI-204` | no suite draws an ellipsis; Calc draws a small edge mark (excerpt) | a plain cut |
| trame-phone-formula-bar | `TRAME-UI-208` | Excel on a phone edits "in the formula bar" (MS-phone, fetched); Sheets on a phone shows one (excerpt); whether it shows while no cell is edited is not documented | show the bar while a cell is edited |
| trame-status-aggregates, the default | `TRAME-UI-195` | Excel shows average, count and sum; Sheets and Calc show the sum | sum, average and count, as Excel |
| trame-tall-text-anchor | `TRAME-UI-099` | no source | keep the top in view |
| trame-unconfirmed-veil | `TRAME-UI-027` | Sheets reports the save of the whole file, and marks no cell (excerpt) | no mark on a cell |

## 4. SOURCES

| Key | Source |
| :--- | :--- |
| MS-cf | <https://support.microsoft.com/en-us/office/manage-conditional-formatting-rule-precedence-e09711a3-48df-4bcb-b82c-9d8b8b22463d> |
| MS-pq | <https://learn.microsoft.com/en-us/power-query/connectors/text-csv> |
| MS-tips | <https://support.microsoft.com/en-us/office/formula-tips-and-tricks-2b93588a-e7fc-4ca5-b496-35e4141c68bd> |
| MS-filter | <https://support.microsoft.com/en-us/office/filter-data-in-a-range-or-table-7fbe34f4-8382-431d-942e-41e9a88f6a96> |
| MS-xls | <https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-xls/e7625cc8-3da9-4154-b449-49cf1bbd9703> |
| MS-paste | <https://support.microsoft.com/en-us/excel/paste-options> |
| MS-status | <https://support.microsoft.com/en-us/excel/view-summary-data-on-the-status-bar> |
| MS-phone | <https://support.microsoft.com/en-us/excel/excel-for-iphone-touch-guide> |
| GS-cf | <https://support.google.com/docs/answer/78413> |
| GS-import | <https://support.google.com/docs/answer/40608> |
| GS-filter | <https://support.google.com/docs/answer/3540681> |
| GS-sum | <https://support.google.com/docs/answer/66032> |
| GS-locale | <https://support.google.com/docs/answer/58515> |
| LO-cf | <https://help.libreoffice.org/latest/en-US/text/scalc/01/05120000.html> |
| LO-csv | <https://help.libreoffice.org/latest/en-US/text/shared/00/00000208.html> |
| LO-keys | <https://help.libreoffice.org/latest/en-US/text/scalc/04/01020000.html> |
| LO-merge | <https://help.libreoffice.org/latest/en-US/text/scalc/01/05060000.html> |
| LO-paste | <https://help.libreoffice.org/latest/en-US/text/scalc/01/pastespecialcalc.html> |
| LO-status | <https://help.libreoffice.org/latest/en-US/text/scalc/02/08080000.html> |
| LO-locale | <https://help.libreoffice.org/latest/en-GB/text/shared/optionen/01140000.html> |
