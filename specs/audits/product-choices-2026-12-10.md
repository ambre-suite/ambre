# Product choices of the specs: the reason of each one

**Date:** 2026-12-10. **Corpus:** branch `ccr-41109845-w15-choice-reasons`, from `50f38d7`. **Command:**
`just index-write`, then the rows of `target/specs/ambre-contract-index.json` whose document is a feature
document or `ambre-spec-shell.md`.

This audit lists each contract row that fixes a product choice, and files it by the reason it gives. It
reads the specs, not the code. It settles no choice: a choice with no reason goes to a study or to the
owner, through a story of `specs/ambre-roadmap.md`. The mockups of `research/mockups/` stay the reference
of the interface, and this audit changes none of them.

## 1. Method

**A product choice picks one of several behaviours a product could ship.** The user sees the pick, or the
document keeps it, and nothing forces it. The audit reads seven kinds of pick:

| Kind | What it fixes |
| :--- | :--- |
| `default` | a value a new document, element or setting starts with |
| `order` | the order of entries, sections, buttons or columns |
| `shown` | what shows, what folds, what starts open, where a control sits |
| `chord` | a keyboard chord or a gesture bound to a command |
| `label` | a text the user reads |
| `threshold` | a delay, a distance, a cap, a count, a step or a duration |
| `size` | a dimension or a spacing |

A row that holds convergence, sealing, the zero-knowledge boundary, undo, a file round trip, a failure, a
budget or the existence of a command is out of scope. So is a row that a format, an API or the platform
forces. A row that mixes both is read for its product-choice half.

**Each row takes one of four categories.**

| Category | The row |
| :--- | :--- |
| justified | cites a source that says why: a study of `research/`, a budget row, an accessibility rule, the format it round trips, a dated owner ruling or a rejected alternative. A mockup alone says where a choice comes from, never why |
| justified by the audit | cites no reason, and this audit gives one a reader would not dispute: the convention the major suites share, the default of the format, a WCAG minimum, a constraint of the model, or a justified row it follows |
| needs a study | cites no reason, and evidence can settle it: a survey of other suites, a usability test, a spike |
| needs a ruling | cites no reason, and no evidence settles it: taste, brand, positioning, or one value among equal ones |

**The milestone follows what the choice binds.** A question is `MVP` when it fixes a default that a document
stores, a chord or a persisted format. Each other question is `V1`.

**One question, one key.** Several rows often fix one choice, such as the sections of one panel. Such rows
share a question key, in plain text, in sections 3 and 4.

**One story per application, category and milestone.** Each story names its questions through this audit,
so a row that needs a study or a ruling reaches exactly one story. A story per question would fill the
roadmap with rows that one reading of the owner closes together.

Six readers each read one lot of rows, and the sections each row cites. The shell and Toile lots read
`research/ambre-context-panel-study.md` too. Section 5 names the rows whose filing a second reader should
check first.

## 2. Counts

Read on 2026-12-10, through the command of the header: 3770 rows in scope, 1052 of them product choices.

| Scope | Justified | Justified by the audit | Needs a study | Needs a ruling | Product choices |
| :--- | ---: | ---: | ---: | ---: | ---: |
| the shell | 128 | 39 | 34 | 65 | 266 |
| Trame | 46 | 49 | 26 | 23 | 144 |
| Toile | 82 | 100 | 39 | 24 | 245 |
| Prose | 53 | 31 | 18 | 26 | 128 |
| Murmure | 97 | 91 | 46 | 35 | 269 |
| all | 406 | 310 | 163 | 173 | 1052 |

The rows that need a study or a ruling form 235 questions, under 20 stories:

| Story | Questions | Rows |
| :--- | ---: | ---: |
| `The owner rules the product choices of the shell a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP) | 3 | 4 |
| `The owner rules the product choices of Trame a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP) | 4 | 7 |
| `The owner rules the product choices of Toile a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP) | 3 | 3 |
| `The owner rules the product choices of Prose a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP) | 4 | 4 |
| `The owner rules the product choices of Murmure a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP) | 1 | 1 |
| `A study settles the product choices of the shell a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP) | 4 | 5 |
| `A study settles the product choices of Trame a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP) | 3 | 3 |
| `A study settles the product choices of Toile a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP) | 5 | 6 |
| `A study settles the product choices of Prose a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP) | 5 | 6 |
| `A study settles the product choices of Murmure a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP) | 2 | 2 |
| `The owner rules the open product choices of the shell` Story (`ambre-roadmap.md` V1) | 38 | 61 |
| `The owner rules the open product choices of Trame` Story (`ambre-roadmap.md` V1) | 12 | 16 |
| `The owner rules the open product choices of Toile` Story (`ambre-roadmap.md` V1) | 20 | 21 |
| `The owner rules the open product choices of Prose` Story (`ambre-roadmap.md` V1) | 19 | 22 |
| `The owner rules the open product choices of Murmure` Story (`ambre-roadmap.md` V1) | 12 | 34 |
| `A study settles the open product choices of the shell` Story (`ambre-roadmap.md` V1) | 15 | 29 |
| `A study settles the open product choices of Trame` Story (`ambre-roadmap.md` V1) | 21 | 23 |
| `A study settles the open product choices of Toile` Story (`ambre-roadmap.md` V1) | 23 | 33 |
| `A study settles the open product choices of Prose` Story (`ambre-roadmap.md` V1) | 12 | 12 |
| `A study settles the open product choices of Murmure` Story (`ambre-roadmap.md` V1) | 29 | 44 |

## 3. THE QUESTIONS FOR AN OWNER RULING

Each row lists the options, the current one first. The recommendation is this audit's, and the owner
decides. A ruling lands as a dated row of the spec that cites it, or as a changed row.

### 3.1 The shell, MVP

Story: `The owner rules the product choices of the shell a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP).

| Question | Row | Document | Choice | Open question | Options | Recommendation |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| shell-link-chord | `CHROME-575` | `ambre-spec-shell.md` | Prose Link takes Ctrl+K then K | Should Ctrl+K open the palette, when Word, Docs and Slack bind it to Link? | Ctrl+K palette, Ctrl+K K link (current) / Ctrl+K link, palette elsewhere | Owner call: Word and Docs users press Ctrl+K for a link; consider palette on Ctrl+/ or Ctrl+Shift+P. |
| shell-panel-toggle-chord | `CHROME-175` | `ambre-spec-shell.md` | Ctrl+. collapses the context panel | Which chord shows and hides the context panel? | Ctrl+. (current) / Ctrl+Alt+. / no chord | Keep Ctrl+.: free in the browsers and the suites; no suite binds an inspector toggle alike. |
| shell-panel-toggle-chord | `CHROME-176` | `ambre-spec-shell.md` | Ctrl+. or a click on the rail opens the panel | Which chord shows and hides the context panel? | Ctrl+. (current) / Ctrl+Alt+. / no chord | Keep Ctrl+.: free in the browsers and the suites; no suite binds an inspector toggle alike. |
| shell-trame-currency-default | `CHROME-381` | `ambre-spec-shell.md` | currency format named Currency with the euro sign | Which currency does the Currency format apply by default? | euro (current) / the currency of the workbook locale | Follow the workbook locale, as Excel and Sheets do; the euro only when the locale has none. |

**Ruled on 2026-12-10.** The owner ruled each question of this table, and each row now cites the
ruling in section 4 of `ambre-spec-shell.md`. `CHROME-575`: `Ctrl+K` keeps the palette, and Link
keeps `Ctrl+K` then `K`. `CHROME-175` and `CHROME-176`: `Ctrl+.` stays. `CHROME-381`: the currency
follows the region of the workbook's locale, and the euro stays where the locale names none. The
cells and the list changed with it, under the new row `TRAME-337`.

### 3.2 Trame, MVP

Story: `The owner rules the product choices of Trame a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP).

| Question | Row | Document | Choice | Open question | Options | Recommendation |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| trame-default-font-size | `TRAME-327` | `ambre-spec-trame-cell-styles.md` | cell with no stored font size draws at 11 pt | Excel defaults to 11 pt, Sheets and Calc to 10 pt; which? | 11 pt (current) / 10 pt | **Ruled 2026-12-10:** 11 pt, as Excel. The reason is in `ambre-spec-trame-cell-styles.md` section 3, the default font size. |
| trame-default-line-size | `TRAME-UI-196` | `ambre-spec-trame-resize.md` | default column width 92 px | Excel uses 64 px, Sheets 100 px; which default width? | 92 px (current) / 64 px as Excel / 100 px as Sheets | **Ruled 2026-12-10:** 92 px. The reason is in `ambre-spec-trame-resize.md` section 3, the default width. |
| trame-default-line-size | `TRAME-UI-197` | `ambre-spec-trame-resize.md` | default row height 26 px | Excel uses 20 px, Sheets 21 px; which default height? | 26 px (current) / 20 px as Excel / 21 px as Sheets | **Ruled 2026-12-10:** the line of the default font plus 3 px on each side, 26 px at 11 pt. The reason is in `ambre-spec-trame-resize.md` section 3, the default height. |
| trame-error-codes | `TRAME-313` | `ambre-spec-trame-formula-engine.md` | text past the text bound reads #TYPE! | Use the Excel code #VALUE! instead of #TYPE!? | #TYPE! (current) / #VALUE! as Excel, Sheets and Calc | **Ruled 2026-12-10:** `#VALUE!`. The reason is in `ambre-spec-trame-formula-engine.md` section 4, the error codes. |
| trame-error-codes | `TRAME-281` | `ambre-spec-trame-formula-engine.md` | circular reference shows #CIRCULAR! | Which error code names a cycle, given Excel has none? | #CIRCULAR! (current) / #REF! as Sheets / #VALUE! | **Ruled 2026-12-10:** `#CIRCULAR!`, written `#VALUE!` on export with the loss reported. The reason is in `ambre-spec-trame-formula-engine.md` section 4, the error codes. |
| trame-error-codes | `TRAME-258` | `ambre-spec-trame-function-library.md` | MID with a non-numeric count reads #TYPE! | Use the Excel code #VALUE! instead of #TYPE!? | #TYPE! (current) / #VALUE! as Excel, Sheets and Calc | **Ruled 2026-12-10:** `#VALUE!`. The reason is in `ambre-spec-trame-formula-engine.md` section 4, the error codes. |
| trame-page-default-format | `TRAME-IO-084` | `ambre-spec-trame-pdf-export.md` | default page A4 portrait, 12.7 mm margins | A4 everywhere, or paper by locale; which default margins? | A4, 12.7 mm (current) / paper from the document locale (Letter for US and CA) / Excel normal margins | **Ruled 2026-12-10:** the paper of the document locale, Letter or A4, and 12.7 mm margins. The reason is in `ambre-spec-trame-pdf-export.md` section 3, the default page. |

### 3.3 Toile, MVP

Story: `The owner rules the product choices of Toile a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP).

| Question | Row | Document | Choice | Open question | Options | Recommendation |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| toile-board-grid | `TOILE-UI-440` | `ambre-spec-toile-viewport.md` | new board grid unit of 20 px | Which grid unit a new board stores | 20 px (current) / 22 px / 16 px | **Ruled 2026-12-10:** 20 px. The reason is in `ambre-spec-toile-viewport.md` section 2, the grid unit of a new board. |
| toile-rect-corner-default | `TOILE-UI-439` | `ambre-spec-toile-styles.md` | new rectangle born with 10 px corner radius; note and ellipse square | Which corner radius a new rectangle stores | 10 px (current) / 0 px square like PowerPoint / 4 px | **Ruled 2026-12-10:** 10 px. The reason is in `ambre-spec-toile-styles.md` section 3, corners at birth. |
| toile-shape-label-size | `TOILE-312` | `ambre-spec-toile-elements.md` | shape label automatic size 14 px at zoom 1 | What size should a new shape's label start at? | 14 px automatic (current) / 18 px, as PowerPoint 18 pt / fit to box | **Ruled 2026-12-10:** 14 px. The reason is in `ambre-spec-toile-elements.md` section 3, a shape's label. |

### 3.4 Prose, MVP

Story: `The owner rules the product choices of Prose a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP).

| Question | Row | Document | Choice | Open question | Options | Recommendation |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| prose-clear-format-chord | `PROSE-UI-350` | `ambre-spec-prose-toolbar.md` | Ctrl+Space clears the formatting of the selection | Word clears with Ctrl+Space, Docs with Ctrl+backslash; Ctrl+Space also switches input sources on many systems | Ctrl+Space (current) / Ctrl+backslash, as Docs / both | Ruled 2026-12-10: both, Ctrl+Space announced; `PROSE-UI-350` cites the ruling. |
| prose-new-doc-body-type | `PROSE-UI-285` | `ambre-spec-prose-page-rendering.md` | new body Noto Serif 11 pt, 12 px after, Noto Sans headings | The serif face was ruled on 2026-12-01; are 11 pt, 12 px after and sans headings the house look? | 11 pt, 12 px after, sans headings (current) / 12 pt body, as LibreOffice / serif headings too | Ruled 2026-12-10: 11 pt, sans headings, 9 pt after; `PROSE-UI-285` cites the ruling. |
| prose-new-doc-first-line-indent | `PROSE-UI-352` | `ambre-spec-prose-page-rendering.md` | new doc body first-line indent 0.5 cm | A first-line indent on top of space after, or one of the two? Word and Docs indent nothing | 0.5 cm indent plus space after (current) / space after alone, as Word and Docs / indent alone, book style | Ruled 2026-12-10: no indent, the space after alone; `PROSE-UI-352` cites the ruling. |
| prose-new-doc-margins | `PROSE-UI-304` | `ambre-spec-prose-page-rendering.md` | new document margins 2.5 cm on four sides | Which default margin: 2.5 cm, the one inch of Word and Docs, or LibreOffice 2 cm? | 2.5 cm (current) / 2.54 cm, one inch / 2 cm | Ruled 2026-12-10: 2.5 cm; `PROSE-UI-304` cites the ruling. |

### 3.5 Murmure, MVP

Story: `The owner rules the product choices of Murmure a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP).

| Question | Row | Document | Choice | Open question | Options | Recommendation |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| murmure-thread-also-send-chord | `MURMURE-534` | `ambre-spec-murmure-composer.md` | Alt+Enter toggles also send to channel | Which chord, if any, toggles also send to channel? | Alt+Enter (current) / no chord / Ctrl+Shift+Enter | Keep Alt+Enter: no browser takes it and it sits beside Enter; no rival product binds one. |

**Ruled on 2026-12-10.** The owner kept Alt+Enter. `MURMURE-534` cites the ruling in section 5 of
`ambre-spec-murmure-composer.md`.

### 3.6 The shell, V1

Story: `The owner rules the open product choices of the shell` Story (`ambre-roadmap.md` V1).

| Question | Row | Document | Choice | Open question | Options | Recommendation |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| shell-avatar-menu | `CHROME-309` | `ambre-spec-shell.md` | avatar menu: name, Settings, Theme, Sign out, nothing else | Which entries and order does the avatar menu hold? | four lines of the mockup (current) / add help or account page | Keep: four lines answer who I am, and the palette reaches the rest. |
| shell-brand-mark | `CHROME-262` | `ambre-spec-shell.md` | Ambre mark: gradient from glow to accent under a white ring | How is the Ambre mark drawn? | gradient under a white ring (current) / flat accent mark | Owner brand decision; keep the mockup mark until a brand guide exists. |
| shell-context-bar-flat-buttons | `CHROME-492` | `ambre-spec-shell.md` | context bar buttons flat at rest | Should context bar buttons draw a border at rest, as panel actions do? | flat at rest (current) / outlined as in the panel | Keep flat: a floating bar over content needs less ink, as Docs and Word mini toolbars. |
| shell-context-menu-key-offset | `CHROME-357` | `ambre-spec-shell.md` | key-opened context menu 10 px past the selection's right edge | Where does a context menu opened from a key appear? | 10 px right of the selection, at its top (current) / at the caret, as Word and Docs | Keep: past the edge it covers none of the selection, which the menu acts on. |
| shell-context-menu-note | `CHROME-355` | `ambre-spec-shell.md` | context menu ends on a note that it repeats the panel | Should the context menu end on an explanatory note? | note at the end (current) / no note | Drop the note once users know the panel: it costs a row on every right click. |
| shell-context-menu-width | `CHROME-356` | `ambre-spec-shell.md` | desktop context menu at least 252 px wide | Which minimum width does the context menu take? | 252 px (current) / content width with a smaller floor | Keep: it holds name and chord on one line in German; no evidence favours another. |
| shell-creation-bar-look | `CHROME-285` | `ambre-spec-shell.md` | creation bar 48 px high, 36 px buttons, largest radius | Which dimensions and marks does the creation bar take? | 48 and 36 px, accent mode, no rule, arrows (current) / 44 and 32 px | Keep: values sit on the token scale and the 36 px button clears pointer targets. |
| shell-creation-bar-look | `CHROME-286` | `ambre-spec-shell.md` | current mode drawn on the accent, no other button | Which dimensions and marks does the creation bar take? | 48 and 36 px, accent mode, no rule, arrows (current) / 44 and 32 px | Keep: values sit on the token scale and the 36 px button clears pointer targets. |
| shell-creation-bar-look | `CHROME-295` | `ambre-spec-shell.md` | Prose and Trame bars draw no rule between buttons | Which dimensions and marks does the creation bar take? | 48 and 36 px, accent mode, no rule, arrows (current) / 44 and 32 px | Keep: values sit on the token scale and the 36 px button clears pointer targets. |
| shell-creation-bar-look | `CHROME-501` | `ambre-spec-shell.md` | Toile Insert and Draw show an arrow after their icon | Which dimensions and marks does the creation bar take? | 48 and 36 px, accent mode, no rule, arrows (current) / 44 and 32 px | Keep: values sit on the token scale and the 36 px button clears pointer targets. |
| shell-export-order | `CHROME-301` | `ambre-spec-shell.md` | Export submenu starts with the three mockup formats per app | Which formats lead the Export submenu in each application? | PDF, Word, Markdown / Excel, CSV, PDF / PNG, SVG, PDF (current) / alphabetical | Keep: each list leads with the format users of that app most often send; confirm once usage exists. |
| shell-font-list-face | `CHROME-237` | `ambre-spec-shell.md` | font list shows each family in its face, on its button too | Should the button of the font list draw the name in that face? | list and button in the face (current) / list in the face, button in the UI face | Keep the list preview, draw the button in the UI face: Word and Docs do, and it aligns rows. |
| shell-font-size-field | `CHROME-493` | `ambre-spec-shell.md` | font family and size share one field with one arrow | Should family and size be one field or two controls? | one shared field (current) / two adjacent lists | Two controls, as Word, Docs and Pages: each value reads and opens on its own. |
| shell-header-menu-phone-chords | `CHROME-375` | `ambre-spec-shell.md` | header menu entry shows its chord at every width, phone included | Should a header menu show chords on a phone, where CHROME-354 hides them in the context menu? | key cap at every width (current) / no key cap on a phone | Hide on a phone: CHROME-354 states a phone has no keyboard, so one rule should hold. |
| shell-header-sizes | `CHROME-261` | `ambre-spec-shell.md` | header 48 px tall | Which heights and spacings does the header take? | 48, 34, 32, 28 px, 8 px overlap (current) / Docs-like 64 px header | Keep: the values sit on the token scale and leave room for the content. |
| shell-header-sizes | `CHROME-264` | `ambre-spec-shell.md` | collaborator initials left of Share, overlapping by 8 px | Which heights and spacings does the header take? | 48, 34, 32, 28 px, 8 px overlap (current) / Docs-like 64 px header | Keep: the values sit on the token scale and leave room for the content. |
| shell-header-sizes | `CHROME-265` | `ambre-spec-shell.md` | search field 34 px, sunken ground, chord in a key cap | Which heights and spacings does the header take? | 48, 34, 32, 28 px, 8 px overlap (current) / Docs-like 64 px header | Keep: the values sit on the token scale and leave room for the content. |
| shell-header-sizes | `CHROME-266` | `ambre-spec-shell.md` | share button 32 px tall | Which heights and spacings does the header take? | 48, 34, 32, 28 px, 8 px overlap (current) / Docs-like 64 px header | Keep: the values sit on the token scale and leave room for the content. |
| shell-header-sizes | `CHROME-267` | `ambre-spec-shell.md` | header avatar 28 px, initials at weight 700 | Which heights and spacings does the header take? | 48, 34, 32, 28 px, 8 px overlap (current) / Docs-like 64 px header | Keep: the values sit on the token scale and leave room for the content. |
| shell-help-entry | `CHROME-306` | `ambre-spec-shell.md` | Help opens the about dialog | Should Help open an about dialog or help content? | about dialog (current) / help pages / submenu with about and help | Rename to About Ambre until help content exists: the label then says what it opens. |
| shell-joined-groups | `CHROME-462` | `ambre-spec-shell.md` | Toile stacking and alignment bars draw as joined groups | How do grouped buttons, segment bars and split buttons draw? | joined box, shared borders, soft accent, hairline (current) / separate buttons with gaps | Keep: joined groups read as one choice, as Keynote and Office segmented controls do. |
| shell-joined-groups | `CHROME-463` | `ambre-spec-shell.md` | Trame number formats and decimals draw as joined groups | How do grouped buttons, segment bars and split buttons draw? | joined box, shared borders, soft accent, hairline (current) / separate buttons with gaps | Keep: joined groups read as one choice, as Keynote and Office segmented controls do. |
| shell-joined-groups | `CHROME-495` | `ambre-spec-shell.md` | segment bar one joined box, choice on the soft accent | How do grouped buttons, segment bars and split buttons draw? | joined box, shared borders, soft accent, hairline (current) / separate buttons with gaps | Keep: joined groups read as one choice, as Keynote and Office segmented controls do. |
| shell-joined-groups | `CHROME-496` | `ambre-spec-shell.md` | split button halves in one box with a hairline | How do grouped buttons, segment bars and split buttons draw? | joined box, shared borders, soft accent, hairline (current) / separate buttons with gaps | Keep: joined groups read as one choice, as Keynote and Office segmented controls do. |
| shell-panel-count-line | `CHROME-241` | `ambre-spec-shell.md` | count line under the panel title | Should the panel show a count line, and in which words? | nothing selected, 4 words, 12 cells, 3 elements (current) / no count line | Keep: it confirms the scope of a write; wording follows the status-bar counters. |
| shell-panel-grid | `CHROME-218` | `ambre-spec-shell.md` | section is a two-column grid of labels and controls | How is a panel section laid out? | label column then control column (current) / labels above controls | Keep: PowerPoint and Keynote inspectors use label columns, and it scans fastest. |
| shell-panel-grid | `CHROME-504` | `ambre-spec-shell.md` | lone list takes the section width, font list the control column | How is a panel section laid out? | label column then control column (current) / labels above controls | Keep: PowerPoint and Keynote inspectors use label columns, and it scans fastest. |
| shell-panel-header-repeat | `CHROME-217` | `ambre-spec-shell.md` | panel header never repeats a section label | May the panel header and a section share a label? | never, Board excepted (current) / allowed everywhere | Keep the rule and drop the Board exception: one rule with no exception is easier to hold. |
| shell-panel-header-repeat | `CHROME-346` | `ambre-spec-shell.md` | Toile header and first section both read Board | May the panel header and a section share a label? | never, Board excepted (current) / allowed everywhere | Keep the rule and drop the Board exception: one rule with no exception is easier to hold. |
| shell-panel-height | `CHROME-384` | `ambre-spec-shell.md` | panel runs header to foot; status and formula bars end at it | Should the panel span the full height, or sit above a full-width status bar? | full height (current) / between header and a full-width status bar, as Office | Keep: one column edge is simpler, and the zoom stays next to the content it scales. |
| shell-panel-rail | `CHROME-191` | `ambre-spec-shell.md` | collapsed rail shows show-panel, Formatting, Arrange | What does the collapsed rail show, and how wide is it? | three icons, 46 px (current) / one open button, narrower rail | Keep: three entries reopen the panel at a section, and 46 px fits a 36 px button. |
| shell-panel-rail | `CHROME-259` | `ambre-spec-shell.md` | collapsed panel 46 px wide | What does the collapsed rail show, and how wide is it? | three icons, 46 px (current) / one open button, narrower rail | Keep: three entries reopen the panel at a section, and 46 px fits a 36 px button. |
| shell-panel-section-head | `CHROME-260` | `ambre-spec-shell.md` | section head in capitals with a fold chevron | How is a section head written? | capitals and chevron (current) / sentence case and chevron | Sentence case: capitals read slower and break in some locales; chevron stays. |
| shell-panel-width | `CHROME-258` | `ambre-spec-shell.md` | panel 284 px wide at first boot | Which default width and drag bounds for the panel? | 284 px in 240 to 480 (current) / 300 px in 240 to 480 | Keep 284: the locale measures of study section 6.6 were taken at this width. |
| shell-panel-width | `CHROME-197` | `ambre-spec-shell.md` | panel drag width bounded 240 to 480 px | Which default width and drag bounds for the panel? | 284 px in 240 to 480 (current) / 300 px in 240 to 480 | Keep 284: the locale measures of study section 6.6 were taken at this width. |
| shell-phone-insert-button | `CHROME-471` | `ambre-spec-shell.md` | phone insert button 52 px square on accent, 16 px from edge | Which size, colour and inset for the floating insert button? | 52 px, accent, 16 px (current) / Material FAB 56 px, 16 px | Take Material 56 px with 16 px inset: a known platform figure replaces a mockup value. |
| shell-phone-insert-sheet | `CHROME-473` | `ambre-spec-shell.md` | Insert sheet tiles four to a row, glyph and name, bar order | How many tiles per row, and in which order, on the Insert sheet? | four per row, bar order (current) / three per row / a list | Keep four in bar order: matches the creation bar, fits 360 px with readable names. |
| shell-phone-pinch-chip | `CHROME-472` | `ambre-spec-shell.md` | phone pinch chip shows zoom then pinch to zoom | Should the phone show a zoom chip with a pinch hint, and where? | chip with hint beside insert (current) / zoom value alone / no chip | Keep the value, drop the hint after first use: the hint teaches once, then costs room. |
| shell-phone-sheet-heights | `CHROME-167` | `ambre-spec-shell.md` | phone panel sheet heights 58 % document, 62 % selection | Which share of the content should each phone sheet take? | 58 and 62 % (current) / one height for both / content-sized up to a cap | Keep 58 and 62 %: equal-looking values, no evidence favours another; revisit with the phone usability test. |
| shell-phone-sheet-scrim | `CHROME-476` | `ambre-spec-shell.md` | phone sheets over a scrim that leaves the header uncovered | Should the scrim of a phone sheet cover the header? | header uncovered (current) / full-screen scrim | Keep: the name and the mark stay readable, and Material and iOS sheets accept either. |
| shell-phone-sheet-scrim | `CHROME-377` | `ambre-spec-shell.md` | phone context menu scrim leaves the header uncovered | Should the scrim of a phone sheet cover the header? | header uncovered (current) / full-screen scrim | Keep: the name and the mark stay readable, and Material and iOS sheets accept either. |
| shell-prose-margins-layout | `CHROME-231` | `ambre-spec-shell.md` | Prose four margins side by side as four fields | How are the margins laid out and written? | four fields in a row, decimal only when present (current) / two by two grid | Keep: one row matches the page and fits 284 px; the bare whole number reads cleaner. |
| shell-prose-margins-layout | `CHROME-232` | `ambre-spec-shell.md` | margin field shows a decimal only when it has one | How are the margins laid out and written? | four fields in a row, decimal only when present (current) / two by two grid | Keep: one row matches the page and fits 284 px; the bare whole number reads cleaner. |
| shell-slash-word-chip | `CHROME-573` | `ambre-spec-shell.md` | palette shows /table and /separator where a chord sits | Should the palette teach slash words in the chord slot, or show nothing there? | slash word in the chord slot (current) / no chip / chip beside the chord | Keep: it teaches the slash menu at no cost, as the palette already teaches chords. |
| shell-slash-word-chip | `CHROME-574` | `ambre-spec-shell.md` | two-step chord or slash word shown where a chord sits | Should the palette teach slash words in the chord slot, or show nothing there? | slash word in the chord slot (current) / no chip / chip beside the chord | Keep: it teaches the slash menu at no cost, as the palette already teaches chords. |
| shell-slash-word-chip | `CHROME-576` | `ambre-spec-shell.md` | palette shows /image on Insert a picture | Should the palette teach slash words in the chord slot, or show nothing there? | slash word in the chord slot (current) / no chip / chip beside the chord | Keep: it teaches the slash menu at no cost, as the palette already teaches chords. |
| shell-theme-entry | `CHROME-311` | `ambre-spec-shell.md` | Theme entry toggles light and dark | Should the theme offer a system option besides light and dark? | light and dark toggle (current) / light, dark, follow the system | Add follow the system as default: it costs one entry and respects the OS choice. |
| shell-toile-creation-glyphs | `CHROME-364` | `ambre-spec-shell.md` | Select and Hand draw the outlined arrow and hand | Which glyphs do the board tools draw? | outlined mockup glyphs (current) / filled glyphs | Keep: the outlined stroke matches the rest of the icon set. |
| shell-toile-creation-glyphs | `CHROME-294` | `ambre-spec-shell.md` | Note draws a folded-corner card and opens the swatches | Which glyphs do the board tools draw? | outlined mockup glyphs (current) / filled glyphs | Keep: the outlined stroke matches the rest of the icon set. |
| shell-toile-edit-text-label | `CHROME-499` | `ambre-spec-shell.md` | Toile row that opens the text reads Edit the text | Which label does the row that opens the text take? | Edit the text (current) / Edit text | Edit text: shorter, and the usual wording of Office and Keynote. |
| shell-toile-link-controls | `CHROME-230` | `ambre-spec-shell.md` | Toile link controls sit in the shape section | Where do the link controls of an element sit? | shape section (current) / Arrange / their own section | Keep: a link describes the element, as fill and text do, not its arrangement. |
| shell-toile-panel-head | `CHROME-333` | `ambre-spec-shell.md` | Toile head names the kind over its quoted text or 1 element | Which wording heads the Toile panel? | kind over quoted text, count over kinds (current) / kind alone | Keep: the quoted text tells two rectangles apart, as the mockup shows. |
| shell-toile-panel-head | `CHROME-435` | `ambre-spec-shell.md` | Toile head names the count over the kinds | Which wording heads the Toile panel? | kind over quoted text, count over kinds (current) / kind alone | Keep: the quoted text tells two rectangles apart, as the mockup shows. |
| shell-toile-position-layout | `CHROME-336` | `ambre-spec-shell.md` | Toile position: X, Y, W, H in four columns, then rotation | How is the position section laid out? | four columns, label over field (current) / two by two with inline labels | Two by two with inline labels, as PowerPoint and Figma: wider fields for long numbers. |
| shell-toile-swatch-size | `CHROME-366` | `ambre-spec-shell.md` | Toile swatches are 18 px squares | Which size does a colour swatch take? | 18 px (current) / 20 or 24 px | Keep 18 px on a desktop; a phone swatch should reach the 44 px target of CHROME-410. |
| shell-trame-delete-glyphs | `CHROME-572` | `ambre-spec-shell.md` | Trame deletes draw bands in bar and menu, trash in panel | Should Delete row and Delete column draw one icon everywhere, per CHROME-449? | band in bar and menu, trash in panel (current) / trash everywhere / band everywhere | One icon everywhere: CHROME-449 and study 6.6 state one icon per command. |
| shell-trame-panel-head | `CHROME-227` | `ambre-spec-shell.md` | Trame header names the reference of a range | Which wording heads the Trame panel over a range? | Cells over B2:D5 and 12 cells (current) / reference as title | Keep: it mirrors Cell B2 of a lone cell, already ruled with the study. |
| shell-trame-panel-head | `CHROME-317` | `ambre-spec-shell.md` | Trame range title reads Cells | Which wording heads the Trame panel over a range? | Cells over B2:D5 and 12 cells (current) / reference as title | Keep: it mirrors Cell B2 of a lone cell, already ruled with the study. |
| shell-trame-panel-head | `CHROME-318` | `ambre-spec-shell.md` | Trame range subtitle: reference, middle dot, cell count | Which wording heads the Trame panel over a range? | Cells over B2:D5 and 12 cells (current) / reference as title | Keep: it mirrors Cell B2 of a lone cell, already ruled with the study. |
| shell-trame-range-bar-look | `CHROME-326` | `ambre-spec-shell.md` | Trame range bar centred on the top edge, 10 px above | Where does the Trame range bar hang, and what does its format list read? | centred, 10 px above, Format label (current) / at the pointer, current format named | Keep the placement; name the current format, as Sheets does, so the button reports state. |
| shell-trame-range-bar-look | `CHROME-327` | `ambre-spec-shell.md` | range bar number format list reads Format always | Where does the Trame range bar hang, and what does its format list read? | centred, 10 px above, Format label (current) / at the pointer, current format named | Keep the placement; name the current format, as Sheets does, so the button reports state. |

### 3.7 Trame, V1

Story: `The owner rules the open product choices of Trame` Story (`ambre-roadmap.md` V1).

| Question | Row | Document | Choice | Open question | Options | Recommendation |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| trame-active-column-head-colour | `TRAME-UI-213` | `ambre-spec-trame-selection.md` | active column head in the selection colour | Selection colour, or the header tint, for the active column head? | selection colour (current) / tinted header as for the active row | Mark the active row and column heads alike; one rule for both reads as one state. |
| trame-formula-bar-face | `TRAME-UI-203` | `ambre-spec-trame-cell-editing.md` | formula bar text in platform monospace at 13 px | Should formula text be monospace, or the chrome face? | platform monospace 13 px (current) / chrome face 13 px | Keep monospace: column alignment of references reads better; 13 px follows the type scale the row already cites. |
| trame-formula-bar-fx | `TRAME-UI-202` | `ambre-spec-trame-cell-editing.md` | italic fx mark between name box and content | Show an italic fx mark, and in which face? | italic fx in the bar face (current) / no mark / fx button opening a function list | Keep the italic fx in the chrome face; make it a function-list button when autocompletion ships. |
| trame-formula-bar-size | `TRAME-UI-200` | `ambre-spec-trame-cell-editing.md` | formula bar height 32 px | Is 32 px the right formula bar height? | 32 px (current) / 28 px / 24 px | Keep 32 px: matches the shared chrome mockup and the 26 px row; no evidence argues another value. |
| trame-formula-bar-size | `TRAME-UI-201` | `ambre-spec-trame-cell-editing.md` | name box width 78 px | Is 78 px the right name box width? | 78 px (current) / width fitted to the reference / 100 px | Keep 78 px but let it grow for long references such as named ranges, once the name box takes input. |
| trame-header-hover-tint | `TRAME-UI-046` | `ambre-spec-trame-headers.md` | header under the pointer takes a lighter tint | Should a hovered header show a tint at all? | lighter tint on hover (current) / no hover tint | Keep the tint: it previews the axis a click takes; cheap, and dropped on the active header already. |
| trame-header-strip-size | `TRAME-UI-198` | `ambre-spec-trame-headers.md` | row-number strip 40 px at zoom 1 | Is 40 px the right row strip width? | 40 px (current) / width fitted to the largest row number / 46 px | Fit the strip to the widest visible row number with 40 px floor; six digits overflow 40 px. |
| trame-header-strip-size | `TRAME-UI-199` | `ambre-spec-trame-headers.md` | column-letter strip 26 px at zoom 1 | Is 26 px the right column strip height? | 26 px (current) / 20 px as Excel / 24 px | Keep 26 px: equal to the default row height, so strip and rows share one rhythm. |
| trame-line-size-bounds | `TRAME-UI-181` | `ambre-spec-trame-resize.md` | width 24 to 4096 px, height 12 to 2048 px | Are these the right size bounds? | 24-4096 and 12-2048 px (current) / allow 0 to hide as Excel / Excel limits | Keep the bounds; hiding a line is its own command, not a zero width. |
| trame-line-size-bounds | `TRAME-UI-039` | `ambre-spec-trame-resize.md` | row minimum height 12 px | Is 12 px the right minimum row height? | 12 px (current) / 0 px as Excel / 2 px | Keep a positive floor; hiding a row is its own command. |
| trame-line-size-bounds | `TRAME-UI-126` | `ambre-spec-trame-resize.md` | column minimum width 24 px | Is 24 px the right minimum column width? | 24 px (current) / 0 px as Excel / 2 px | Keep a positive floor; hiding a column is its own command. |
| trame-materialization-cap | `TRAME-089` | `ambre-spec-trame-rows-and-columns.md` | write more than 10 000 lines past the used range refused | Is 10 000 lines the right materialization cap? | 10 000 lines (current) / 1 000 lines / 100 000 lines | Keep 10 000 and move it to ambre-spec-budgets.md, where caps belong. |
| trame-page-min-printable | `TRAME-IO-085` | `ambre-spec-trame-pdf-export.md` | page setup keeps at least 25.4 mm printable per axis | Is 25.4 mm the right minimum printable area? | 25.4 mm (current) / 10 mm / any positive area | Keep 25.4 mm: one inch fits one row and one column; no evidence argues another value. |
| trame-selection-outline | `TRAME-UI-212` | `ambre-spec-trame-selection.md` | multi-cell selection outlined in a 2 px stroke | Which outline width? Section 4 still says one pixel. | 2 px (current) / 1 px, as section 4 states | Keep 2 px, as Excel draws, and fix section 4, which still reads one-pixel outline. |
| trame-sheet-tab-look | `TRAME-UI-207` | `ambre-spec-trame-sheets.md` | tab: rounded label, active sunken, bold, accent line | Is this the tab look Ambre wants? | rounded, sunken active with accent line (current) / underlined active tab, flat | Keep the mockup look; it is brand, and the accent line marks the active tab without colour alone. |
| trame-status-grouping-fallback | `TRAME-UI-205` | `ambre-spec-trame-status-bar.md` | aggregate groups by locale, with a comma under no locale | LOCALE-013 groups with nothing under no locale; why a comma here? | comma under no locale (current) / the neutral forms, no group, as LOCALE-013 | Follow LOCALE-013: the band should read as the cells read, with no fixed-language fallback. |

### 3.8 Toile, V1

Story: `The owner rules the open product choices of Toile` Story (`ambre-roadmap.md` V1).

| Question | Row | Document | Choice | Open question | Options | Recommendation |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| toile-ambre-menu-order | `TOILE-UI-436` | `ambre-spec-toile-presentation.md` | Start presentation after Rename in the Ambre menu, chord F5 | Where Start presentation sits in the Ambre menu; F5 itself follows PowerPoint and Impress | after Rename (current) / first after the way home / with the exports | Keep after Rename: file actions first, then the show, as PowerPoint files Slide Show after File. |
| toile-board-grid-look | `TOILE-UI-424` | `ambre-spec-toile-viewport.md` | default grid: one discreet dot per crossing on the warm ground | The look of the board grid: dot size, tone and ground | 1.5 px dot a shade off a warm ground (current) / lines / larger dots | Keep the mockup dots; dots alone are justified in section 4, only size and tone are taste. |
| toile-figma-page-layout | `TOILE-IO-145` | `ambre-spec-toile-import-export.md` | each Figma page lands 200 units right of the one before | Where should later Figma pages land on the board? | right, 200 units apart (current) / below each page / one frame per page | Prefer one frame per page: keeps the page name and the gap readable. |
| toile-font-default-label | `TOILE-UI-397` | `ambre-spec-toile-styles.md` | font picker names an element with no family Default | What the font picker calls the default face | Default (current) / the face name itself / Theme font | Show the face name with a default mark: a user then knows which face is drawn. |
| toile-foreign-shape-text | `TOILE-IO-142` | `ambre-spec-toile-import-export.md` | a foreign shape with words lands as shape plus grouped text | Should imported shape text land as the shape's own label now that shapes carry one (TOILE-309)? | shape plus grouped text (current) / the shape's label | Land the words as the label: one element, resizes with the shape; import section 6 lists the defect. |
| toile-link-badge | `TOILE-UI-405` | `ambre-spec-toile-links.md` | link badge outside the top-right corner, one screen size | Where and at what size should the link badge sit? | outside top-right, fixed screen size (current) / inside a corner / hover only | Keep outside top-right at fixed size: never covers content, and comment pins use that corner too, check overlap. |
| toile-link-hit-priority | `TOILE-UI-404` | `ambre-spec-toile-links.md` | a follow reaches a linked element under an unlinked one | Should a follow prefer the topmost element, or the topmost linked one? | topmost linked element (current) / topmost element, as TOILE-UI-359 | Keep topmost linked: a follow gesture has no other meaning, so it cannot misfire. |
| toile-opening-camera | `TOILE-UI-431` | `ambre-spec-toile-viewport.md` | board opens at 75 percent, origin 60 by 50 px from top-left | Where and at which zoom a board opens | 75 percent, origin near top-left (current) / 100 percent / fit the content | Fit the content on open, or keep 75 percent for an empty board: a returning user sees their work. |
| toile-png-export-margin | `TOILE-IO-190` | `ambre-spec-toile-import-export.md` | board PNG keeps a background margin around content | How much margin should a board PNG keep around its content? | 16 board units (current) / none, tight crop / a margin in pixels | Keep a small margin: an image cropped at the ink reads cut; record the value in the spec. |
| toile-png-export-scale | `TOILE-IO-186` | `ambre-spec-toile-import-export.md` | PNG export at two pixels per board unit | What scale should a PNG export default to? | 2 px per unit (current) / 1 px per unit / a scale option | Keep 2x: matches high-density screens; offer a scale option later in the dialog. |
| toile-pptx-slide-size | `TOILE-IO-173` | `ambre-spec-toile-pptx-export.md` | exported slide size taken from the first frame | Which frame sets the one slide size of the deck: the first, the largest, or the most common ratio | first frame (current) / most common frame ratio / largest frame | Keep the first frame: the opening slide sets the shape a presenter expects, and others centre. |
| toile-presence-label-fallback | `TOILE-UI-367` | `ambre-spec-toile-presence.md` | peer label falls back to an identifier prefix without a name | What a peer with no display name is called on the board | identifier prefix (current) / Guest with colour / member handle alone | Use the member handle alone: it is already resolved and readable, a hex prefix is not. |
| toile-presentation-entry-fade | `TOILE-FEAT-111` | `ambre-spec-toile-presentation.md` | entering presentation fades the first slide in | Should the first slide fade in on entry or appear at once | fade in (current) / appear at once | Keep the fade: it marks the mode change, and the deck transition length already bounds it. |
| toile-reaction-undo | `TOILE-FEAT-023` | `ambre-spec-toile-reactions.md` | undo retracts a reaction, while a comment is not undoable | Section 6: should undo retract a reaction a teammate has seen, as comments are excluded | undoable (current) / excluded from history like a comment | Exclude it, like comments: a reaction is read by others at once, and Slack has no undo either. |
| toile-selection-chrome | `TOILE-UI-229` | `ambre-spec-toile-selection.md` | single selection: 2 px accent outline 4 px out, hollow corners | The look of the selection chrome: outline width, gap and handle style | 2 px outline 4 px out, hollow corners (current) / outline on the shape, filled handles | Keep the mockup look; check the outline meets WCAG 2.2 SC 1.4.11 contrast on every fill. |
| toile-shape-label-ink | `TOILE-311` | `ambre-spec-toile-elements.md` | shape label ink on a panel fill is the mockup's | Which ink should a label take on each panel fill, beyond the 4.5 to 1 floor? | mockup ink per fill (current) / note ink rule, dark or white / theme text ink | Keep the mockup inks but write the table and reason in styles spec; contrast floor already justified. |
| toile-shape-label-weight | `TOILE-315` | `ambre-spec-toile-elements.md` | shape label drawn at weight 500 | What weight should a shape label draw at by default? | 500 medium (current) / 400 regular, as every office suite | Prefer 400: suites default to regular and it avoids a face fetch (CANVAS-106). |
| toile-status-world-value | `TOILE-UI-054` | `ambre-spec-toile-status-bar.md` | world values in the band read as whole numbers | whole numbers or one decimal for a world value | whole number (current) / at most one decimal | keep whole numbers and rename the rejected-alternatives row, which names the other pick |
| toile-vote-chip | `TOILE-FEAT-059` | `ambre-spec-toile-reactions.md` | votes fold into one signed total and one voter count | How votes read on a target: a signed total, up and down counts, or a net count alone | signed total and voters (current) / separate up and down counts / net alone | Keep total and voters: one chip stays compact and the voter count shows the turnout. |
| toile-vote-chip | `TOILE-UI-304` | `ambre-spec-toile-reactions.md` | votes collapse into one trailing chip, total then voters | How votes read on a target: a signed total, up and down counts, or a net count alone | signed total and voters (current) / separate up and down counts / net alone | Keep total and voters: one chip stays compact and the voter count shows the turnout. |
| toile-zoom-range | `TOILE-UI-003` | `ambre-spec-toile-viewport.md` | board zoom range 10 to 1000 percent | How far the board zooms out and in | 10 to 1000 percent (current) / 1 to 400 percent like Miro / 2 to 25600 like Figma | Keep 10 to 1000: it spans the shared preset ladder (ZOOM-012) and keeps the grid legible. |

### 3.9 Prose, V1

Story: `The owner rules the open product choices of Prose` Story (`ambre-roadmap.md` V1).

| Question | Row | Document | Choice | Open question | Options | Recommendation |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| prose-band-height-cap | `PROSE-016` | `ambre-spec-prose-pagination.md` | header or footer capped at a quarter of content height | Is a quarter the right height past which a band clips? | a quarter (current) / a third / a half | Keep a quarter: the cap guards against a degenerate page, and a clipped band shows what to fix. |
| prose-fit-to-window-ground | `PROSE-UI-298` | `ambre-spec-prose-viewport.md` | Fit to window leaves 16 px of ground on each side | How much ground should Fit to window leave beside the page? | 16 px (current) / 24 px / none, edge to edge | Keep 16 px: a page edge needs ground to read as paper, and one value also drives the flow switch. |
| prose-flow-sheet-insets | `PROSE-UI-354` | `ambre-spec-prose-page-rendering.md` | phone flow sheet 20 px from canvas edge, text 30 px inside | Are 20 px of ground and 30 px of padding right for the pageless phone flow? | 20 px and 30 px (current) / 16 px ground, as Fit to window, and 24 px / no sheet, text 16 px from the edge | Align the ground on the 16 px of Fit to window so one inset rules the canvas; keep 30 px. |
| prose-format-bar-style-label | `PROSE-UI-290` | `ambre-spec-prose-toolbar.md` | bar style list reads Heading whatever the selection holds | Should the bar style list name the selection style, or always read Heading? | always Heading (current) / the selection style, Body or Heading 1 / an icon alone | Name the selection style: a picker that always reads Heading misreports Body text, as PROSE-UI-096 forbids for marks. |
| prose-gif-first-frame | `PROSE-FEAT-332` | `ambre-spec-prose-images.md` | an animated GIF shows its first frame only | Should an animated GIF animate on screen, as in Word and Google Docs, or stay still? | first frame only (current) / animate on screen, first frame in print and PDF | Keep the first frame: a page prints still, and animation spends frames; revisit if authors embed GIFs. |
| prose-keep-with-next-waste | `PROSE-074` | `ambre-spec-prose-pagination.md` | keep-with-next yields when it wastes over a quarter page | How much blank page may keep-with-next cost before it yields? | a quarter page (current) / never yields, as Word / a third | Keep a quarter: it bounds the gap a long kept block leaves, and the ranked order stays reviewable. |
| prose-page-margin-outline | `PROSE-UI-288` | `ambre-spec-prose-page-rendering.md` | each sheet outlines its content box in accent dashes | Should the margins show as a dashed accent outline always, only with the ruler, or never? | always on screen (current) / only while the ruler shows / never, as Docs | Show it only while the ruler shows: the chrome audit reads the mockup that way, and bare pages read cleaner. |
| prose-page-paper-ink | `PROSE-UI-289` | `ambre-spec-prose-page-rendering.md` | page paper cream #fffdf9, ink warm black #29241e | Cream and warm ink, or black ink? Page-rendering section 4 rejects the warm ink this row requires | cream paper, warm ink (current) / cream paper, black ink, as section 4 rules / white paper, black ink | Black ink on cream: section 4 gives the print reason, one plate; settle the contradiction with this row. |
| prose-page-paper-ink | `PROSE-UI-302` | `ambre-spec-prose-page-rendering.md` | dark theme draws the sheet in cream #fbf8f2 | Should the dark theme dim the sheet a shade, and to which cream? | #fbf8f2 on dark (current) / the light paper #fffdf9 in both themes / a darker cream | Keep a shade darker: full cream glares on a dark ground; the print is untouched either way. |
| prose-page-setup-menu-place | `PROSE-UI-322` | `ambre-spec-prose-toolbar.md` | Ambre menu lists Page setup between Export and Print | Where in the Ambre menu should Page setup sit? | between Export and Print (current) / after Print, as Word / with the document settings | Keep it before Print: page settings precede printing in Office and Docs file menus. |
| prose-panel-actions-order | `PROSE-UI-314` | `ambre-spec-prose-toolbar.md` | Actions: link, comment, clear formatting, in that order | Which order for the three text actions? | link, comment, clear (current) / comment, link, clear / clear first | Keep it: the study lists them by frequency, link and comment before clear formatting. |
| prose-panel-colour-swatches | `PROSE-UI-292` | `ambre-spec-prose-toolbar.md` | text section shows four colour swatches, page ink first | How many text colour swatches, and which, before the full picker? | four, ink first (current) / six / ink, then recent colours | Keep four with ink first: the panel is 284 px wide; recent colours can follow later. |
| prose-panel-colour-swatches | `PROSE-UI-301` | `ambre-spec-prose-toolbar.md` | highlight closes the colour row, after four swatches | How many text colour swatches, and which, before the full picker? | four swatches, then highlight (current) / six swatches, then highlight / highlight first | Keep it with PROSE-UI-292: the swatch count is the open question, not the highlight place. |
| prose-panel-head-labels | `PROSE-UI-319` | `ambre-spec-prose-toolbar.md` | caret panel head reads Caret over no selection | What should the panel head call a caret and an empty focus? | Caret, no selection (current) / Text, the paragraph style / Insertion point | Keep Caret: short, plain, and it names what the panel follows; check it in the longest locale. |
| prose-panel-head-labels | `PROSE-UI-320` | `ambre-spec-prose-toolbar.md` | empty focus panel head reads Document over nothing in focus | What should the panel head call a caret and an empty focus? | Document, nothing in focus (current) / Page setup / Document, no selection | Keep Document: the view shows document settings; nothing in focus explains why. |
| prose-panel-joined-groups | `PROSE-UI-349` | `ambre-spec-prose-toolbar.md` | lists and steps two joined groups; super and subscript joined | Should related icon buttons draw as joined segmented groups or as separate buttons? | joined groups (current) / separate buttons with a gap | Keep joined groups: they read as one family, as the study groups lists with steps. |
| prose-panel-length-unit | `PROSE-UI-293` | `ambre-spec-prose-toolbar.md` | indents shown side by side in centimetres | Centimetres everywhere, or the unit of the locale, inches in the US? | centimetres (current) / the locale unit / a setting of the account | Follow the locale: Word and Docs show inches in the US; an account setting can override. |
| prose-panel-size-unit | `PROSE-UI-348` | `ambre-spec-prose-toolbar.md` | panel font size names its unit, as 11 pt | Should the size field name its unit? Word and Docs show a bare number | 11 pt (current) / 11, as Word and Docs | Keep 11 pt: the panel mixes points, centimetres and ratios, so the unit avoids a misread. |
| prose-quote-style | `PROSE-UI-263` | `ambre-spec-prose-toolbar.md` | quote style italic, 24 pt in from the left | What look should the built-in quote style take? | italic, 24 pt from the left (current) / italic, indented both sides / a rule on the left, as Markdown renderers | Keep italic at 24 pt: a plain, printable quote; the owner taste decides. |
| prose-ruler-handle-look | `PROSE-UI-257` | `ambre-spec-prose-ruler.md` | ruler handles dimmed at rest, accent under the pointer | Which colours should the ruler handles take at rest and in use? | dimmed text, accent on hover and drag (current) / accent always / ink, accent on hover | Keep it: a dimmed ruler stays quiet, and the accent marks the live handle as elsewhere in the chrome. |
| prose-ruler-min-gap | `PROSE-UI-229` | `ambre-spec-prose-ruler.md` | released handles keep 36 pt between the two indents | What minimum text width may the indent handles leave? | 36 pt (current) / one average character / no minimum | Keep 36 pt: it matches the 36 pt indent step of PROSE-UI-267 and leaves room for a word. |
| prose-spell-suggestion-cap | `PROSE-FEAT-105` | `ambre-spec-prose-spell-check.md` | at most five spelling suggestions | How many suggestions should the popover list? | five (current) / three / seven | Keep five: enough for a near miss, short enough for a phone popover, and each suggestion costs a check. |

### 3.10 Murmure, V1

Story: `The owner rules the open product choices of Murmure` Story (`ambre-roadmap.md` V1).

| Question | Row | Document | Choice | Open question | Options | Recommendation |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| murmure-app-header | `MURMURE-839` | `ambre-spec-murmure-layout.md` | no chevron after Murmure in the header | Should the application name carry a chevron in the header? | no chevron (current) / chevron opening the application switcher | Keep none: the name opens nothing in Murmure, and a chevron promises a menu. |
| murmure-call-bubble-look | `MURMURE-796` | `ambre-spec-murmure-calls.md` | bubble look: hash, live dot, identity faces, red hang up | Do the bubble's colours, radius and resting margins stand as the mockup draws them? | mockup look and 20/46 px (current) / suite card tokens and 16 px margins | Keep: it reuses success, error and identity tokens, and the foot margin clears a 32 px status bar. |
| murmure-call-bubble-look | `MURMURE-849` | `ambre-spec-murmure-calls.md` | bubble rests 20 px from the side, 46 px from the foot | Do the bubble's colours, radius and resting margins stand as the mockup draws them? | mockup look and 20/46 px (current) / suite card tokens and 16 px margins | Keep: it reuses success, error and identity tokens, and the foot margin clears a 32 px status bar. |
| murmure-call-bubble-look | `MURMURE-850` | `ambre-spec-murmure-calls.md` | bubble corners 16 px, grip ends on three faint dots | Do the bubble's colours, radius and resting margins stand as the mockup draws them? | mockup look and 20/46 px (current) / suite card tokens and 16 px margins | Keep: it reuses success, error and identity tokens, and the foot margin clears a 32 px status bar. |
| murmure-call-fill-grid | `MURMURE-686` | `ambre-spec-murmure-calls.md` | fill grid columns: two to 4 tiles, three to 6, four past | Which columns per tile count, and how does the last row align? | 2 to 4, 3 to 6, 4 past 6, last row left (current) / square-root columns, last row centred, as Meet | Keep: one shape per count is the weighed reason, and a left row stays aligned with the columns above. |
| murmure-call-fill-grid | `MURMURE-814` | `ambre-spec-murmure-calls.md` | fill grid: equal cells, last row left, own tile strong line | Which columns per tile count, and how does the last row align? | 2 to 4, 3 to 6, 4 past 6, last row left (current) / square-root columns, last row centred, as Meet | Keep: one shape per count is the weighed reason, and a left row stays aligned with the columns above. |
| murmure-call-follow-banner | `MURMURE-797` | `ambre-spec-murmure-calls.md` | follow banner in mention ink, face, first name, Stop following | Which ink and wording for the follow banner? | mention ink, Stop following, presenting over phone width (current) / accent ink, Stop | Keep: the mention ink already means something asks for you, and the verb says what the press does. |
| murmure-call-follow-banner | `MURMURE-852` | `ambre-spec-murmure-calls.md` | follow banner adds middle dot and presenting over phone width | Which ink and wording for the follow banner? | mention ink, Stop following, presenting over phone width (current) / accent ink, Stop | Keep: the mention ink already means something asks for you, and the verb says what the press does. |
| murmure-call-phone-layout | `MURMURE-829` | `ambre-spec-murmure-calls.md` | phone page: three others in band, four in filled call | Do the page sizes and layouts of a call on a phone stand as the phone mockup draws them? | phone mockup values (current) / desktop layouts scaled down | Keep: three faces fill the phone width, as section 3 says; check readability on a 360 px phone. |
| murmure-call-phone-layout | `MURMURE-830` | `ambre-spec-murmure-calls.md` | phone band 150 px, three tiles, 8 px margins, no own tile | Do the page sizes and layouts of a call on a phone stand as the phone mockup draws them? | phone mockup values (current) / desktop layouts scaled down | Keep: three faces fill the phone width, as section 3 says; check readability on a 360 px phone. |
| murmure-call-phone-layout | `MURMURE-831` | `ambre-spec-murmure-calls.md` | phone filled call: one large participant over a strip, no own tile | Do the page sizes and layouts of a call on a phone stand as the phone mockup draws them? | phone mockup values (current) / desktop layouts scaled down | Keep: three faces fill the phone width, as section 3 says; check readability on a 360 px phone. |
| murmure-call-phone-layout | `MURMURE-832` | `ambre-spec-murmure-calls.md` | phone filled call replaces the composer with round controls | Do the page sizes and layouts of a call on a phone stand as the phone mockup draws them? | phone mockup values (current) / desktop layouts scaled down | Keep: three faces fill the phone width, as section 3 says; check readability on a 360 px phone. |
| murmure-call-phone-layout | `MURMURE-833` | `ambre-spec-murmure-calls.md` | phone screen scene at 16 by 10, own tile 96 by 128 | Do the page sizes and layouts of a call on a phone stand as the phone mockup draws them? | phone mockup values (current) / desktop layouts scaled down | Keep: three faces fill the phone width, as section 3 says; check readability on a 360 px phone. |
| murmure-call-phone-layout | `MURMURE-836` | `ambre-spec-murmure-calls.md` | phone call pill: phone icon first, dark-tint hang up | Do the page sizes and layouts of a call on a phone stand as the phone mockup draws them? | phone mockup values (current) / desktop layouts scaled down | Keep: three faces fill the phone width, as section 3 says; check readability on a 360 px phone. |
| murmure-call-tile-look | `MURMURE-808` | `ambre-spec-murmure-calls.md` | band tiles rounded, 200 px wide at most, own tile at right | Do the tile sizes, chips, rings and marks stand as the mockup draws them? | mockup look and sizes (current) / suite card tokens | Keep the mockup values, named as tokens of the stage so a later change is one place. |
| murmure-call-tile-look | `MURMURE-809` | `ambre-spec-murmure-calls.md` | tile chip names its member at left, own tile reads You | Do the tile sizes, chips, rings and marks stand as the mockup draws them? | mockup look and sizes (current) / suite card tokens | Keep the mockup values, named as tokens of the stage so a later change is one place. |
| murmure-call-tile-look | `MURMURE-811` | `ambre-spec-murmure-calls.md` | speaker outline is a success-ink ring with a faint halo | Do the tile sizes, chips, rings and marks stand as the mockup draws them? | mockup look and sizes (current) / suite card tokens | Keep the mockup values, named as tokens of the stage so a later change is one place. |
| murmure-call-tile-look | `MURMURE-812` | `ambre-spec-murmure-calls.md` | mute mark: error square top left, struck microphone in white | Do the tile sizes, chips, rings and marks stand as the mockup draws them? | mockup look and sizes (current) / suite card tokens | Keep the mockup values, named as tokens of the stage so a later change is one place. |
| murmure-call-tile-look | `MURMURE-816` | `ambre-spec-murmure-calls.md` | screen in a rounded frame, chip names the sharer's first word | Do the tile sizes, chips, rings and marks stand as the mockup draws them? | mockup look and sizes (current) / suite card tokens | Keep the mockup values, named as tokens of the stage so a later change is one place. |
| murmure-call-tile-look | `MURMURE-817` | `ambre-spec-murmure-calls.md` | desktop scene strip 176 px wide at the right | Do the tile sizes, chips, rings and marks stand as the mockup draws them? | mockup look and sizes (current) / suite card tokens | Keep the mockup values, named as tokens of the stage so a later change is one place. |
| murmure-header-search-label | `MURMURE-753` | `ambre-spec-murmure-layout.md` | header search field says it searches and goes to | What does the header search field read? | searches and goes to (current) / Search / Jump to a channel | Keep: the palette lists channels first (MURMURE-172), so the label names both uses. |
| murmure-ready-card | `MURMURE-823` | `ambre-spec-murmure-layout.md` | ready card: mark, name is ready, owner line | What does an empty space show its owner, and in what words? | ready card and sidebar offer (current) / sidebar empty state alone | Keep the card: an empty content region gives no next step; the wording stays the owner's call. |
| murmure-ready-card | `MURMURE-824` | `ambre-spec-murmure-layout.md` | command bar reads the space name and Only you, for now | What does an empty space show its owner, and in what words? | ready card and sidebar offer (current) / sidebar empty state alone | Keep the card: an empty content region gives no next step; the wording stays the owner's call. |
| murmure-ready-card | `MURMURE-773` | `ambre-spec-murmure-spaces.md` | empty space sidebar says so, offers create and invite | What does an empty space show its owner, and in what words? | ready card and sidebar offer (current) / sidebar empty state alone | Keep the card: an empty content region gives no next step; the wording stays the owner's call. |
| murmure-sidebar-look | `MURMURE-758` | `ambre-spec-murmure-layout.md` | group heads read their title in capitals | Does the sidebar take the mockup's look: capitals, raised current entry? | capitals, raised entry (current) / sentence case, accent bar | Keep: Slack and Discord both cap section heads, and the raised entry reuses the surface token. |
| murmure-sidebar-look | `MURMURE-762` | `ambre-spec-murmure-layout.md` | shown channel's entry raised on the surface colour | Does the sidebar take the mockup's look: capitals, raised current entry? | capitals, raised entry (current) / sentence case, accent bar | Keep: Slack and Discord both cap section heads, and the raised entry reuses the surface token. |
| murmure-space-screen-look | `MURMURE-841` | `ambre-spec-murmure-spaces.md` | create-or-join screen dims with the scrim, no blur | Does the create-or-join screen dim without blur, as the palette does? | scrim, no blur (current) / scrim with blur / no scrim | Keep: it matches the palette scrim of CHROME-376, so every overlay of the suite dims alike. |
| murmure-thread-box-look | `MURMURE-544` | `ambre-spec-murmure-composer.md` | thread box names Alt+Enter at desktop width only | Should the also-send box name its chord, and how does it wrap? | keycap at desktop width, two lines at most (current) / no chord shown / chord at every width | Keep desktop only: CHROME-057 hides chord chips below the desktop width across the suite. |
| murmure-thread-box-look | `MURMURE-853` | `ambre-spec-murmure-composer.md` | box words wrap to two lines before the chord drops | Should the also-send box name its chord, and how does it wrap? | keycap at desktop width, two lines at most (current) / no chord shown / chord at every width | Keep desktop only: CHROME-057 hides chord chips below the desktop width across the suite. |
| murmure-thread-box-look | `MURMURE-854` | `ambre-spec-murmure-composer.md` | box chord drawn in a keycap in muted ink | Should the also-send box name its chord, and how does it wrap? | keycap at desktop width, two lines at most (current) / no chord shown / chord at every width | Keep desktop only: CHROME-057 hides chord chips below the desktop width across the suite. |
| murmure-thread-pane-look | `MURMURE-804` | `ambre-spec-murmure-layout.md` | thread pane head: Thread, middle dot, #channel, close at right | How does the thread pane head, size and lay out its root? | mockup head, 330 px, bare root, count divider (current) / user-dragged width, root with reactions | Keep the head and divider; make the width a token and check line length at 330 px. |
| murmure-thread-pane-look | `MURMURE-855` | `ambre-spec-murmure-layout.md` | docked thread column 330 px wide | How does the thread pane head, size and lay out its root? | mockup head, 330 px, bare root, count divider (current) / user-dragged width, root with reactions | Keep the head and divider; make the width a token and check line length at 330 px. |
| murmure-thread-pane-look | `MURMURE-806` | `ambre-spec-murmure-threads.md` | thread root heads replies with no reactions or summary | How does the thread pane head, size and lay out its root? | mockup head, 330 px, bare root, count divider (current) / user-dragged width, root with reactions | Keep the head and divider; make the width a token and check line length at 330 px. |
| murmure-thread-pane-look | `MURMURE-807` | `ambre-spec-murmure-threads.md` | reply-count divider under the root replaces the day divider | How does the thread pane head, size and lay out its root? | mockup head, 330 px, bare root, count divider (current) / user-dragged width, root with reactions | Keep the head and divider; make the width a token and check line length at 330 px. |

### 3.11 The owner's rulings on the V1 questions

The owner ruled every V1 question of sections 3.6 to 3.10. Each question whose recommendation keeps the
current choice keeps it, and its row states the reason the recommendation gives. The others rule as
follows; the V1 Story of each scope lands them.

| Question | Ruling |
| :--- | :--- |
| shell-header-menu-phone-chords | hide the key caps on a phone, as `CHROME-354` does in the context menu |
| shell-help-entry | rename the entry About Ambre until help content exists |
| shell-theme-entry | add Follow the system, the default, beside light and dark |
| shell-trame-delete-glyphs | one icon per command everywhere, the one the mockup draws most |
| shell-brand-mark | keep the mockup |
| shell-context-menu-note | keep the mockup |
| shell-font-size-field | keep the mockup |
| shell-panel-section-head | keep the mockup |
| shell-phone-insert-button | keep the mockup |
| shell-toile-edit-text-label | keep the mockup |
| shell-toile-position-layout | keep the mockup |
| trame-active-column-head-colour | keep the mockup |
| trame-header-strip-size | fit the strip to the widest visible row number, 40 px at least |
| trame-status-grouping-fallback | follow `LOCALE-013`: no group under no locale |
| toile-figma-page-layout | one frame per page |
| toile-font-default-label | show the face name with a default mark |
| toile-foreign-shape-text | land the words as the label of the shape |
| toile-opening-camera | fit the content on open; an empty board opens at 75 percent |
| toile-presence-label-fallback | the member handle alone |
| toile-reaction-undo | exclude a reaction from the history, like a comment |
| toile-shape-label-weight | keep 500, as the mockup draws |
| prose-flow-sheet-insets | keep the mockup |
| prose-format-bar-style-label | name the style of the selection |
| prose-page-margin-outline | show the margins only while the ruler shows |
| prose-page-paper-ink | black ink on cream paper, as page rendering section 4 rules |
| prose-panel-length-unit | the unit of the locale |

## 4. THE QUESTIONS FOR A STUDY

Each row lists the options, the current one first, and what the study reads or measures. A study lands
in `research/`, and each row it answers cites it.

### 4.1 The shell, MVP

Story: `A study settles the product choices of the shell a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP).

| Question | Row | Document | Choice | Open question | Options | What the study reads |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| shell-menu-chords | `CHROME-372` | `ambre-spec-shell.md` | Ctrl+P, F2 and Ctrl+/ run Print, Rename, Keyboard shortcuts | Which chords do Rename, Keyboard shortcuts and Settings take? Ctrl+P is universal, the rest differ. | Ctrl+P, F2, Ctrl+/ (current) / Ctrl+P alone | Survey Docs, Office web, LibreOffice and Notion chords for rename, shortcuts list and settings. |
| shell-menu-chords | `CHROME-314` | `ambre-spec-shell.md` | Ctrl+, opens the settings dialog | Which chords do Rename, Keyboard shortcuts and Settings take? Ctrl+P is universal, the rest differ. | Ctrl+, (current) / no chord | Survey Docs, Office web, LibreOffice and Notion chords for rename, shortcuts list and settings. |
| shell-toile-arrange-chords | `CHROME-345` | `ambre-spec-shell.md` | Toile Ctrl+], Ctrl+[, Ctrl+Shift+L, Enter | Which chords do bring to front, send to back and lock take on a board? | Ctrl+] Ctrl+[ Ctrl+Shift+L (current) / Ctrl+Shift+] Ctrl+Shift+[ as Figma and PowerPoint | Tabulate the stacking and lock chords of Figma, PowerPoint, Keynote, Miro and FigJam. |
| shell-toile-tool-keys | `CHROME-292` | `ambre-spec-shell.md` | Toile tool keys V, H, R, O, A, P, T, N | Do these keys match what board users know from Miro, FigJam and Excalidraw? | V H R O A P T N (current) / Figma-aligned set | Tabulate the single-key tool bindings of Miro, FigJam, Figma, Excalidraw and tldraw. |
| shell-trame-chords | `CHROME-457` | `ambre-spec-shell.md` | Trame chords Alt+S, Alt+Shift+S, Ctrl+Shift+F, Ctrl+Shift+M, Shift+F11 | Which chords do sort, filter, merge and new sheet take in a web spreadsheet? | mockup chords (current) / Sheets chords / Excel chords | Tabulate Sheets, Excel web and Calc chords for these five commands, browser conflicts included. |

**Studied on 2026-12-10** in `research/ambre-chord-study.md`. Settled: `CHROME-372` and `CHROME-314`
(section 2), and `CHROME-292` (section 3); each row cites the study. The owner then ruled the two
it left open, on 2026-12-10. `CHROME-345`: to front and to back take `Ctrl+Shift+]` and
`Ctrl+Shift+[`, and `Ctrl+]` and `Ctrl+[` move one step (`CHROME-582`). `CHROME-457`: Merge cells
takes no chord (`CHROME-583`), and the filter takes `Ctrl+Shift+L`. The mockup changed with both.

### 4.2 Trame, MVP

Story: `A study settles the product choices of Trame a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP).

| Question | Row | Document | Choice | Open question | Options | What the study reads |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| trame-arrow-in-edit | `TRAME-UI-159` | `ambre-spec-trame-cell-editing.md` | arrow keys in an open editor move the caret, never the cell | Should an arrow commit and move after a typed entry, as Excel Enter mode does? | caret only (current) / Excel Enter and Edit modes: arrow commits after typing, moves caret after F2 | **Settled 2026-12-10** by `research/ambre-trame-choices-study.md` section 4: Excel's Enter and Edit modes (`TRAME-UI-214`). |
| trame-cell-newline-chord | `TRAME-UI-157` | `ambre-spec-trame-cell-editing.md` | Alt+Enter alone inserts a newline in a cell | Alt+Enter only, or also the Ctrl+Enter of Calc and the Mac chord? | Alt+Enter only (current) / Alt+Enter and Cmd+Option+Enter on Mac / Alt+Enter and Shift+Enter | **Settled 2026-12-10** by `research/ambre-trame-choices-study.md` section 3: `Alt+Enter` alone, Excel's chord on every system. |
| trame-power-associativity | `TRAME-037` | `ambre-spec-trame-formula-engine.md` | power operator groups to the right | Excel and Calc group ^ to the left; 2^3^2 differs across a round trip. | right grouping (current) / left grouping as Excel and Calc | **Settled 2026-12-10** by `research/ambre-trame-choices-study.md` section 2: left grouping, as Excel, Calc and OpenFormula. |

### 4.3 Toile, MVP

Story: `A study settles the product choices of Toile a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP).

| Question | Row | Document | Choice | Open question | Options | What the study reads |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| toile-arrow-nudge | `TOILE-UI-426` | `ambre-spec-toile-viewport.md` | snapping board: arrow moves to next grid line, Shift+arrow one unit | Which arrow nudge steps apply on a snapping board; Shift usually means a larger step | arrow to grid, Shift one unit (current) / arrow one unit, Shift ten (unsnapped rule) | **Ruled 2026-12-10** after `research/ambre-toile-choices-study.md` section 1: an arrow to the next grid line, `Shift` ten lines, `Ctrl` one unit. |
| toile-boolean-result-style | `TOILE-FEAT-034` | `ambre-spec-toile-vector-paths.md` | boolean result takes the first source style, sources consumed | Which source style the combined path keeps: the first, the top-most, or the bottom-most | first source (current) / top-most source / bottom-most source | **Ruled 2026-12-10** after `research/ambre-toile-choices-study.md` section 2: the top source's style, the subject's for a subtraction. |
| toile-escape-scope | `TOILE-UI-239` | `ambre-spec-toile-selection.md` | Escape leaves the group scope and clears selection in one press | Should Escape step out one level keeping a selection, as Figma does, or clear all | clear all at once (current) / select the parent group, one level per press | **Settled 2026-12-10** by `research/ambre-toile-choices-study.md` section 3: keep one press, as Figma. |
| toile-snap-scope | `TOILE-UI-427` | `ambre-spec-toile-viewport.md` | snap is a board register shared by every peer | Is snapping a property of the board for everyone, or a preference of each user | board register plus a per-user off switch (current) / per-user preference only | **Settled 2026-12-10** by `research/ambre-toile-choices-study.md` section 4: keep the board register, as PowerPoint. |
| toile-snap-scope | `TOILE-UI-434` | `ambre-spec-toile-viewport.md` | status bar snap toggle turns the board snap off per user | Is snapping a property of the board for everyone, or a preference of each user | board register plus a per-user off switch (current) / per-user preference only | **Settled 2026-12-10** by `research/ambre-toile-choices-study.md` section 4: keep the user switch, as the Miro grid view. |
| toile-touch-pan | `TOILE-UI-378` | `ambre-spec-toile-viewport.md` | one finger on the empty board pans with select or hand | Should one finger on empty board pan or draw a marquee on touch | pans (current) / marquee, two fingers pan | **Settled 2026-12-10** by `research/ambre-toile-choices-study.md` section 5: keep the pan, as FigJam and Miro. |

### 4.4 Prose, MVP

Story: `A study settles the product choices of Prose a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP).

| Question | Row | Document | Choice | Open question | Options | What the study reads |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| prose-escape-collapses | `PROSE-UI-164` | `ambre-spec-prose-selection.md` | Escape collapses the selection to the caret | Word and Docs keep a selection on Escape; should Escape collapse it here? | collapse to the caret (current) / keep the selection, dismiss chrome only | Ruled 2026-12-10 after `research/ambre-prose-choices-study.md` section 2: Escape keeps the selection; `PROSE-UI-164` cites it. |
| prose-internal-link-click | `PROSE-UI-085` | `ambre-spec-prose-cross-references.md` | plain click on a cross reference jumps to its target | Should a reference follow on a plain click while a link needs a modifier (PROSE-UI-070)? | plain click follows (current) / modifier click follows, as a link / click shows a chip with a go action | Ruled 2026-12-10 after `research/ambre-prose-choices-study.md` section 3: a modifier press follows, a tap shows a Go chip; the row cites it. |
| prose-internal-link-click | `PROSE-UI-082` | `ambre-spec-prose-table-of-contents.md` | plain click on a TOC entry jumps to its heading | Should a table-of-contents entry follow on a plain click while a link needs a modifier? | plain click follows (current) / modifier click follows, as a link / click shows a chip with a go action | Ruled 2026-12-10 after `research/ambre-prose-choices-study.md` section 3: a modifier press follows, a tap shows a Go chip; the row cites it. |
| prose-slash-close-keys | `PROSE-UI-061` | `ambre-spec-prose-slash-command.md` | slash menu closes on a space, Escape, slash deletion, press | A space closes the menu, so heading 1 cannot be typed as a query; should it? | a space closes (current) / spaces kept while an item matches / close on no match alone | Ruled 2026-12-10 after `research/ambre-prose-choices-study.md` section 7: a space stays while an item matches; `PROSE-UI-061` cites it. |
| prose-spell-popover-trigger | `PROSE-UI-248` | `ambre-spec-prose-spell-check.md` | plain press on a misspelled word opens its suggestions | A plain press, as Docs, or the context menu, as Word and LibreOffice, to reach suggestions? | plain press (current) / context menu only / both | Settled 2026-12-10 by `research/ambre-prose-choices-study.md` section 5: a plain press, as Word and Docs; `PROSE-UI-248` cites it. |
| prose-split-next-style | `PROSE-038` | `ambre-spec-prose-text-editing.md` | Enter carries the source type and style to the new paragraph | Enter after a heading yields another heading; Word and Docs open body text there. Follow them? | carry type and style (current) / a heading opens a body paragraph, others carry | Ruled 2026-12-10 after `research/ambre-prose-choices-study.md` section 6: a body paragraph after a heading; `PROSE-148` holds it. |

### 4.5 Murmure, MVP

Story: `A study settles the product choices of Murmure a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP).

| Question | Row | Document | Choice | Open question | Options | What the study reads |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| murmure-call-pin-gesture | `MURMURE-668` | `ambre-spec-murmure-calls.md` | press on a tile pins it, second press unpins | Which gesture pins a tile: a press, a double press, or a menu? | single press (current) / double press, as Zoom / tile menu, as Meet and Teams | Survey Zoom, Meet and Teams pin gestures; count accidental pins in a test with five users. |
| murmure-composer-mark-set | `MURMURE-194` | `ambre-spec-murmure-composer.md` | mark set: bold, italic, code, code block, link, list, quote, mention | Which marks may a message carry: is strikethrough or a heading needed? | eight marks (current) / plus strikethrough / plus strikethrough and spoiler | Count the marks Slack, Discord and Teams render; measure strikethrough use in imported archives. |

**Studied on 2026-12-10** in `research/ambre-chord-study.md`, then ruled by the owner the same day.
`MURMURE-668`: a pin button shows on the hovered tile, and a press elsewhere on a tile pins nothing
(section 6, `MURMURE-865`, `MURMURE-866`). `MURMURE-194`: strikethrough joins the mark set, as each
of seven products renders it (section 7). `MURMURE-867` lands with the
`Strikethrough in a message` Story (`ambre-roadmap.md` MVP).

### 4.6 The shell, V1

Story: `A study settles the open product choices of the shell` Story (`ambre-roadmap.md` V1).

| Question | Row | Document | Choice | Open question | Options | What the study reads |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| shell-context-menu-entries | `CHROME-214` | `ambre-spec-shell.md` | Prose context menu after clipboard: bold, italic, link, comment, clear | Which panel commands does each context menu list after the clipboard, in which order? | current per-app lists (current) / lists ordered by measured frequency | Survey Word, Docs, Sheets, Excel and Miro context menus; NN/g puts the most used first. |
| shell-context-menu-entries | `CHROME-215` | `ambre-spec-shell.md` | Trame cell menu: rows, columns, deletes, sorts, filter, merge | Which panel commands does each context menu list after the clipboard, in which order? | current per-app lists (current) / lists ordered by measured frequency | Survey Word, Docs, Sheets, Excel and Miro context menus; NN/g puts the most used first. |
| shell-context-menu-entries | `CHROME-216` | `ambre-spec-shell.md` | Toile menu: duplicate, delete, stacking, group, lock, align, frames | Which panel commands does each context menu list after the clipboard, in which order? | current per-app lists (current) / lists ordered by measured frequency | Survey Word, Docs, Sheets, Excel and Miro context menus; NN/g puts the most used first. |
| shell-creation-bar-contents | `CHROME-180` | `ambre-spec-shell.md` | Prose creation bar offers a comment | Which inserts does each creation bar offer? | current per-app sets / a smaller set by usage | Survey Docs, Word and Sheets insert menus; read usage once telemetry-free counts exist. |
| shell-creation-bar-contents | `CHROME-254` | `ambre-spec-shell.md` | Prose creation bar offers text, picture, table, separator | Which inserts does each creation bar offer? | current per-app sets / a smaller set by usage | Survey Docs, Word and Sheets insert menus; read usage once telemetry-free counts exist. |
| shell-creation-bar-contents | `CHROME-181` | `ambre-spec-shell.md` | Trame creation bar offers chart, picture, comment | Which inserts does each creation bar offer? | current per-app sets / a smaller set by usage | Survey Docs, Word and Sheets insert menus; read usage once telemetry-free counts exist. |
| shell-creation-bar-contents | `CHROME-255` | `ambre-spec-shell.md` | Trame creation bar offers a function | Which inserts does each creation bar offer? | current per-app sets / a smaller set by usage | Survey Docs, Word and Sheets insert menus; read usage once telemetry-free counts exist. |
| shell-export-options-default | `CHROME-454` | `ambre-spec-shell.md` | options dialog opens on the first choice each time | Should the export dialog reopen on defaults or on the last choices? | first choice each time (current) / last choices of the user | Survey Word, Docs and LibreOffice export dialogs; check whether users repeat one export. |
| shell-palette-suggestions | `CHROME-498` | `ambre-spec-shell.md` | Trame palette opens on ten fixed commands | Which commands does an empty palette query list first? | fixed per-app list (current) / recently used / alphabetical | Survey Office search, Docs menu search and VS Code empty-query lists. |
| shell-palette-suggestions | `CHROME-503` | `ambre-spec-shell.md` | Toile palette opens on thirteen fixed commands | Which commands does an empty palette query list first? | fixed per-app list (current) / recently used / alphabetical | Survey Office search, Docs menu search and VS Code empty-query lists. |
| shell-phone-header | `CHROME-269` | `ambre-spec-shell.md` | phone header drops search field, sync state and Share | What does a phone header keep for an open document? | mark, name, properties, avatar (current) / keep Share or sync state | Survey Docs, Word and Notion mobile headers; check whether Share and sync are missed. |
| shell-phone-header | `CHROME-380` | `ambre-spec-shell.md` | phone header drops the collaborator initials | What does a phone header keep for an open document? | mark, name, properties, avatar (current) / keep Share or sync state | Survey Docs, Word and Notion mobile headers; check whether Share and sync are missed. |
| shell-phone-panel-vs-keyboard | `CHROME-212` | `ambre-spec-shell.md` | phone panel takes the place of the keyboard | Should the phone panel replace the keyboard or sit above it? | replaces the keyboard (current) / sits above the keyboard | Survey Google Docs, Word and Pages mobile format panels against the keyboard. |
| shell-phone-properties-button | `CHROME-268` | `ambre-spec-shell.md` | phone header properties button while nothing is selected | How does a phone reach the document properties? | header button while nothing is selected (current) / an entry of the Ambre menu | Usability test on a phone: can users find page format and margins; survey Docs and Word mobile. |
| shell-phone-properties-button | `CHROME-385` | `ambre-spec-shell.md` | no properties button above the phone width | How does a phone reach the document properties? | header button while nothing is selected (current) / an entry of the Ambre menu | Usability test on a phone: can users find page format and margins; survey Docs and Word mobile. |
| shell-phone-properties-button | `CHROME-378` | `ambre-spec-shell.md` | phone keeps properties button whether panel open or folded | How does a phone reach the document properties? | header button while nothing is selected (current) / an entry of the Ambre menu | Usability test on a phone: can users find page format and margins; survey Docs and Word mobile. |
| shell-phone-quick-sheet | `CHROME-474` | `ambre-spec-shell.md` | phone quick sheet in Trame and Toile lists context bar entries | What should a phone show first over a selection? | quick sheet of bar entries (current) / full panel sheet / floating bar | Usability test on a phone: time to bold, fill and delete; survey Sheets and Miro mobile. |
| shell-phone-quick-sheet | `CHROME-475` | `ambre-spec-shell.md` | quick sheet property entry opens the panel sheet | What should a phone show first over a selection? | quick sheet of bar entries (current) / full panel sheet / floating bar | Usability test on a phone: time to bold, fill and delete; survey Sheets and Miro mobile. |
| shell-phone-status-bar | `CHROME-497` | `ambre-spec-shell.md` | phone status bar: none in Prose, Toile; tabs and zoom in Trame | What should a phone show in place of the status bar? | none, Trame tabs and zoom (current) / thin status bar in all three | Survey Docs, Sheets, Word and Miro mobile footers. |
| shell-sheet-tabs-place | `CHROME-162` | `ambre-spec-shell.md` | Trame sheet tabs in the status bar before the zoom | Do sheet tabs fit beside counters and zoom for a workbook of many sheets? | status bar (current) / own strip above status bar | Usability test with a workbook of 10 to 30 sheets; compare Excel and Sheets tab strips. |
| shell-toile-context-bar | `CHROME-338` | `ambre-spec-shell.md` | Toile shape bar: Fill, Stroke, Text, rule, Duplicate, Front, Lock, Delete | Which entries does the board selection bar hold, in which order? | mockup set of seven (current) / Miro or FigJam set | Survey Miro, FigJam and tldraw selection bars; rate entries with the study frequency method. |
| shell-toile-creation-bar-order | `CHROME-288` | `ambre-spec-shell.md` | Toile bar: Select, Hand, Rectangle, Ellipse, Arrow, Pencil, Text, Note, Insert | Which tools, grouping and order does the board bar offer? | mockup order with Insert and Draw menus (current) / Miro order / FigJam order | Survey Miro, FigJam, Excalidraw and tldraw toolbars: order, grouping and what sits in submenus. |
| shell-toile-creation-bar-order | `CHROME-289` | `ambre-spec-shell.md` | Toile bar: Draw and comment after one rule | Which tools, grouping and order does the board bar offer? | mockup order with Insert and Draw menus (current) / Miro order / FigJam order | Survey Miro, FigJam, Excalidraw and tldraw toolbars: order, grouping and what sits in submenus. |
| shell-toile-creation-bar-order | `CHROME-389` | `ambre-spec-shell.md` | Draw opens a menu of pen and highlighter | Which tools, grouping and order does the board bar offer? | mockup order with Insert and Draw menus (current) / Miro order / FigJam order | Survey Miro, FigJam, Excalidraw and tldraw toolbars: order, grouping and what sits in submenus. |
| shell-toile-creation-bar-order | `CHROME-390` | `ambre-spec-shell.md` | Insert opens picture then the two embeds | Which tools, grouping and order does the board bar offer? | mockup order with Insert and Draw menus (current) / Miro order / FigJam order | Survey Miro, FigJam, Excalidraw and tldraw toolbars: order, grouping and what sits in submenus. |
| shell-toile-creation-bar-order | `CHROME-291` | `ambre-spec-shell.md` | Ellipse is a mode of its own in the Toile bar | Which tools, grouping and order does the board bar offer? | mockup order with Insert and Draw menus (current) / Miro order / FigJam order | Survey Miro, FigJam, Excalidraw and tldraw toolbars: order, grouping and what sits in submenus. |
| shell-toile-multi-position | `CHROME-432` | `ambre-spec-shell.md` | Toile multi-selection shows no Position section | Should a selection of several elements show the position of its bounds? | no Position (current) / Position of the bounding box | Compare Figma, PowerPoint, Keynote and Miro on a multiple selection. |
| shell-trame-auto-alignment | `CHROME-494` | `ambre-spec-shell.md` | Trame alignment shows the automatic side as pressed | Should an automatic alignment read as pressed? | automatic side pressed (current) / no button pressed, as Excel | Compare Excel, Sheets, Numbers and Calc on a General-aligned number cell. |
| shell-trame-range-bar-contents | `CHROME-246` | `ambre-spec-shell.md` | Trame range bar: bold, fill, format, merge, ascending sort | Which entries does the Trame range bar hold? | mockup set of five (current) / set by measured frequency | Survey Sheets and Excel floating bars; rate entries with the study section 1 frequency method. |

### 4.7 Trame, V1

Story: `A study settles the open product choices of Trame` Story (`ambre-roadmap.md` V1).

| Question | Row | Document | Choice | Open question | Options | What the study reads |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| trame-auto-alignment | `TRAME-UI-093` | `ambre-spec-trame-cell-rendering.md` | automatic alignment: number right, anything else left | Excel centres booleans and errors; should Trame left-align them? | number right, else left (current) / number right, boolean and error centred, text left | Survey Excel, Sheets and Calc general alignment of booleans and error values. |
| trame-condformat-first-match | `TRAME-FEAT-017` | `ambre-spec-trame-cell-styles.md` | conditional formatting applies the first matching rule only | Excel layers every matching rule unless stop-if-true; Sheets takes the first. Which? | first match wins (current) / all matching rules layered, stop-if-true per rule as OOXML | Survey Excel, Sheets and Calc; check what an xlsx round trip of stopIfTrue needs. |
| trame-context-menu-entries | `TRAME-UI-085` | `ambre-spec-trame-context-menu.md` | entries each menu scope lists | Which entries, and in what order, should each scope list? | the scope table of section 3 (current) / Excel set / Sheets set | Survey the cell, header and corner menus of Excel, Sheets and Calc; count entry use. |
| trame-csv-delimiter-detect | `TRAME-IO-035` | `ambre-spec-trame-import-export.md` | auto-detection tries comma, semicolon and tab only | Which delimiters should auto-detection try, over how many bytes? | comma, semicolon, tab in the first KiB (current) / add pipe and colon / scan more lines | Measure detection on a corpus of real CSV files, including pipe-separated exports. |
| trame-csv-delimiter-detect | `TRAME-IO-006` | `ambre-spec-trame-import-export.md` | CSV delimiter auto-detected when none named | Detect silently, or show a preview with the detected delimiter? | silent detection (current) / import dialog with detected delimiter and preview | Survey Excel, Sheets and Calc CSV import flows; test a semicolon file. |
| trame-csv-import-over-values | `TRAME-IO-038` | `ambre-spec-trame-import-export.md` | empty CSV field leaves the target cell as it was | Should an import over a populated range replace or merge? | merge, empty field keeps old value (current) / replace the whole range | Survey Sheets import modes (replace, append, at cell) and Excel; ask users importing over data. |
| trame-ctrl-enter-fill-shift | `TRAME-UI-166` | `ambre-spec-trame-cell-editing.md` | Ctrl+Enter fill writes the formula with no reference shifted | Excel and Sheets shift relative references on Ctrl+Enter; should Trame? | no shift (current) / shift each relative reference by the cell offset | Survey Excel, Sheets and Calc results of Ctrl+Enter with =A1 over a column selection. |
| trame-filter-case-variants | `TRAME-257` | `ambre-spec-trame-shared-filter.md` | values differing in case listed once each, side by side | Excel merges case variants into one entry; list them apart? | each case variant listed (current) / one entry per case-folded value, as Excel | Survey Excel, Sheets and Calc filter lists on a column holding Paris and paris. |
| trame-filter-hidden-count | `TRAME-FEAT-046` | `ambre-spec-trame-shared-filter.md` | user told how many rows a filter hid | Show the hidden count, and where: notice or status bar? | notice on apply (current) / status bar as Excel / none as Sheets | Survey Excel, Sheets and Calc; test whether users read a transient notice. |
| trame-filter-hidden-count | `TRAME-FEAT-033` | `ambre-spec-trame-shared-filter.md` | apply reports the number of rows hidden | Show the hidden count, and where: notice or status bar? | notice on apply (current) / status bar as Excel / none as Sheets | Survey Excel, Sheets and Calc; test whether users read a transient notice. |
| trame-filter-one-column | `TRAME-FEAT-032` | `ambre-spec-trame-shared-filter.md` | applying a filter replaces the previous one | Excel and Sheets combine filters on several columns; one column only? | one filter per sheet (current) / one condition per column, combined with AND | Survey Excel, Sheets and Calc; count how often users filter two columns at once. |
| trame-formula-parens | `TRAME-033` | `ambre-spec-trame-formula-engine.md` | formula shown back with only the parentheses it needs | Excel keeps the parentheses the author typed; should Trame? | minimal parentheses (current) / the author's parentheses kept | Test whether authors notice removed parentheses; check what keeping them costs the stored form. |
| trame-locale-typing-default | `TRAME-237` | `ambre-spec-trame-number-formats.md` | default convention: shown in document locale, typed in reader locale | Is TypeMine the right default before a picker exists? | TypeMine (current) / Document / AllMine | Test mixed-locale co-editing: does a French reader typing 3,5 under an English document expect 3.5? |
| trame-merge-fill-mixed-blocks | `TRAME-143` | `ambre-spec-trame-cell-merges.md` | mixed merged block sizes fall back to cell-by-cell fill | Excel refuses a fill from mixed merge sizes; fall back or refuse? | cell-by-cell fallback (current) / refuse with a notice as Excel does | Survey Excel, Sheets and Calc on a fill from a source mixing merge sizes. |
| trame-merge-over-values | `TRAME-019` | `ambre-spec-trame-cell-merges.md` | merge over a non-empty covered cell is refused | refuse a merge over values, or warn and drop them | refuse (current) / warn and keep the first value | check what Excel, Sheets and Calc do; cell-merges section 5 may misread Excel |
| trame-new-sheet-focus | `TRAME-159` | `ambre-spec-trame-sheets.md` | adding a sheet leaves the reader on their sheet | Excel and Sheets open the new sheet; should Trame? | stay on the current sheet (current) / open the new sheet | Survey Excel, Sheets and Calc; test whether users expect to land on the sheet they added. |
| trame-overflow-ellipsis | `TRAME-UI-204` | `ambre-spec-trame-cell-rendering.md` | cut overflowing line ends on an ellipsis | Excel and Sheets cut overflowing text with no ellipsis; is an ellipsis better? | ellipsis at the room edge (current) / plain cut at the edge | Survey Excel, Sheets and Calc; test whether an ellipsis helps users notice hidden text. |
| trame-paste-blank-cells | `TRAME-UI-062` | `ambre-spec-trame-clipboard.md` | blank source cell leaves the paste destination untouched | Excel and Sheets clear the destination under a blank source unless skip-blanks; should Trame? | blank skipped (current) / blank clears its destination, skip-blanks as an option | Survey Excel, Sheets and Calc normal paste over a filled range from a source with holes. |
| trame-pdf-merge-break | `TRAME-IO-083` | `ambre-spec-trame-pdf-export.md` | merged block across a page break prints on each page | Repeat the block on each page, or push it whole to one page? | clipped on each page (current) / block kept whole on one page | Survey Excel, Sheets and Calc printing a merged label that straddles a break. |
| trame-phone-formula-bar | `TRAME-UI-208` | `ambre-spec-trame-cell-editing.md` | phone hides the formula bar, cell edits in place | Can a phone user edit long formulas with no formula bar? | no bar on a phone (current) / bar shown while editing / bar always shown | Survey Excel and Sheets mobile apps; test editing a long formula on a phone. |
| trame-status-aggregates | `TRAME-UI-195` | `ambre-spec-trame-status-bar.md` | status band shows sum and average only | Which aggregates: Excel shows average, count and sum, Sheets lets the user pick. | sum and average (current) / sum, average and count / user-chosen as Sheets | Survey Excel, Sheets and Calc status bars; ask which aggregates users read. |
| trame-tall-text-anchor | `TRAME-UI-099` | `ambre-spec-trame-cell-rendering.md` | tall text never rises above the cell top | Excel cuts the top of tall bottom-aligned text; keep the top visible instead? | top kept, bottom cut (current) / alignment honoured, top cut as Excel does | Survey Excel, Sheets and Calc on a two-line bottom-aligned cell in a one-line row. |
| trame-unconfirmed-veil | `TRAME-UI-027` | `ambre-spec-trame-grid-viewport.md` | unconfirmed edit drawn under a translucent veil | Does a veil on unconfirmed cells help, or read as a fault? | translucent veil (current) / no mark / a small corner mark | Usability test the veil on a slow link; survey Sheets and Excel web on optimistic edits. |

### 4.8 Toile, V1

Story: `A study settles the open product choices of Toile` Story (`ambre-roadmap.md` V1).

| Question | Row | Document | Choice | Open question | Options | What the study reads |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| toile-autolayout-cross-align | `TOILE-FEAT-038` | `ambre-spec-toile-auto-layout.md` | auto-layout child keeps its own cross size, no stretch | Should a child fill, centre or start on the cross axis by default? | start, keep size (current) / stretch, as CSS flex / per-rule cross alignment, as Figma | Survey Figma, Framer and CSS flex cross-axis defaults; note auto-layout spec section 6 already flags it |
| toile-autolayout-cross-align | `TOILE-FEAT-102` | `ambre-spec-toile-auto-layout.md` | auto-layout child sits at the near cross edge | Should a child fill, centre or start on the cross axis by default? | near edge (current) / centred / per-rule cross alignment | Survey Figma, Framer and CSS flex cross-axis defaults; note auto-layout spec section 6 already flags it |
| toile-autolayout-cross-align | `TOILE-FEAT-103` | `ambre-spec-toile-auto-layout.md` | fill mode also stretches a child across the direction | Should filling the main axis also stretch the cross axis? | stretch across too (current) / fill main axis only, as Figma | Compare Figma fill-container and CSS flex grow with align-items; one cross-axis question |
| toile-autolayout-overflow | `TOILE-FEAT-045` | `ambre-spec-toile-auto-layout.md` | auto-layout never shrinks children; they overflow the frame | Should children too big for the frame overflow or shrink? | overflow at own size (current) / shrink proportionally, as CSS flex-shrink / clip | Survey Figma and CSS flex overflow behaviour on a fixed frame |
| toile-comment-pin-badge | `TOILE-026` | `ambre-spec-toile-comments.md` | pin carries message count and resolved state | Which facts should a comment pin show without opening the thread? | count and resolved (current) / author avatar, as Figma / unread dot | Survey Figma, FigJam and Miro comment pins; test which badge users scan |
| toile-comment-pin-badge | `TOILE-UI-024` | `ambre-spec-toile-comments.md` | pin badge readable without opening thread or panel | Which facts should a comment pin show without opening the thread? | count and resolved (current) / author avatar, as Figma / unread dot | Survey Figma, FigJam and Miro comment pins; test which badge users scan |
| toile-context-menu-disabled-rows | `TOILE-UI-441` | `ambre-spec-toile-menus.md` | Group shown disabled for one element instead of omitted | Why Group shows disabled for one element when every other inapplicable entry is omitted (TOILE-UI-047) | disabled (current) / omitted like other entries | Read how PowerPoint, Slides, Figma and Miro treat Group on one element; test discoverability. |
| toile-edit-entry-caret | `TOILE-UI-197` | `ambre-spec-toile-text-editing.md` | double-click leaves the caret at the end of the body | Where a double-click puts the caret: at the end, at the click, or on the word | end of body (current) / at the clicked point / select the word | Read PowerPoint, Miro, FigJam double-click entry; test editing a word mid-note. |
| toile-embed-wheel | `TOILE-UI-329` | `ambre-spec-toile-embeds.md` | a wheel outside the entered embed pans the board | where a wheel goes while an embed is entered | the board pans (current) / the wheel goes to the embed, as embeds section 4 says | read how Miro and FigJam route a wheel outside an entered embed |
| toile-find-selection | `TOILE-UI-118` | `ambre-spec-toile-find.md` | a find match is outlined, never selected | Should stepping to a match also select it? | outline only (current) / select the match, as Word and Figma | Survey Miro, FigJam and Figma find; measure how often users act on a match right after finding it |
| toile-floating-bar-contents | `TOILE-UI-171` | `ambre-spec-toile-styles.md` | floating bar offers lock; group and ungroup left to the panel | Which commands the floating bar carries; section 4 lists group and ungroup on it | lock only (current) / lock, group and ungroup | Read Miro and FigJam selection bars; count which commands users reach from the bar. |
| toile-floating-bar-placement | `TOILE-UI-068` | `ambre-spec-toile-styles.md` | floating bar at the midpoint of the selection top edge | Where the floating bar sits and when it hides | top edge midpoint, hidden during drags (current) / below the selection / fixed at the canvas top | Read PowerPoint mini toolbar, Miro, FigJam placement; measure how often the bar covers content. |
| toile-floating-bar-placement | `TOILE-UI-167` | `ambre-spec-toile-styles.md` | multi-selection anchors the floating bar to the union box | Where the floating bar sits and when it hides | top edge midpoint, hidden during drags (current) / below the selection / fixed at the canvas top | Read PowerPoint mini toolbar, Miro, FigJam placement; measure how often the bar covers content. |
| toile-floating-bar-placement | `TOILE-UI-170` | `ambre-spec-toile-styles.md` | floating bar hides while a move, resize or rotate is in flight | Where the floating bar sits and when it hides | top edge midpoint, hidden during drags (current) / below the selection / fixed at the canvas top | Read PowerPoint mini toolbar, Miro, FigJam placement; measure how often the bar covers content. |
| toile-frame-copy-members | `TOILE-132` | `ambre-spec-toile-clipboard.md` | copying a frame does not copy its members | whether a copied frame carries its members | frame alone (current) / frame with its members | read Miro and FigJam; clipboard section 6 lists the frame alone as a gap |
| toile-group-min-members | `TOILE-055` | `ambre-spec-toile-groups.md` | a group needs at least two members | Should grouping a single element be allowed? | two or more (current) / one allowed, as Figma | Compare PowerPoint, Google Slides, Figma and Miro on grouping one object |
| toile-jump-zoom | `TOILE-UI-116` | `ambre-spec-toile-find.md` | find recentres the camera, never changes zoom | Should a jump to a far target keep the zoom or fit the target? | keep zoom (current) / fit the target, as links do (TOILE-113) | Survey Miro, FigJam and Figma find and link jumps; find section 6 flags it unruled |
| toile-jump-zoom | `TOILE-113` | `ambre-spec-toile-links.md` | following a link fits the camera to the frame | Should a jump to a far target keep the zoom or fit the target? | fit the frame (current) / keep zoom, as find does (TOILE-UI-116) | Survey Miro, FigJam and Figma find and link jumps; settle one answer for both |
| toile-link-dead-target | `TOILE-295` | `ambre-spec-toile-links.md` | a link to a deleted frame shows its target is gone | Should a dead frame link say so, and when: always, or on a follow? | mark on the badge (current, unbuilt) / notice on follow / silent | Usability test of following a dead link; links section 6 flags the silence |
| toile-link-dead-target | `TOILE-064` | `ambre-spec-toile-links.md` | following a dead frame link does nothing and reports nothing | Should a dead frame link say so, and when: always, or on a follow? | silent (current) / notice on follow / mark on the badge | Usability test of following a dead link; links section 6 flags the silence |
| toile-marquee-live | `TOILE-UI-235` | `ambre-spec-toile-selection.md` | marquee replaces the selection on release, not while dragged | Should the selection update live during a marquee drag | on release (current) / live while dragging | Read PowerPoint, Figma, Miro marquee feedback; test whether live feedback cuts misselections. |
| toile-png-export-dialog-order | `TOILE-IO-199` | `ambre-spec-toile-import-export.md` | PNG dialog offers whole board first, then the selected frame | With one frame selected, should the export default to the board or the frame? | whole board first (current) / selected frame first, as Figma | Survey Figma, FigJam and Miro export dialogs; Figma exports the selection by default |
| toile-presence-live-stroke | `TOILE-UI-217` | `ambre-spec-toile-presence.md` | peer stroke painted live before it commits | Should a peer see a stroke grow live, or only once committed | live (current) / on commit only | Survey Miro, FigJam, Excalidraw live ink; measure whether partial strokes distract collaborators. |
| toile-reaction-badge-layout | `TOILE-UI-080` | `ambre-spec-toile-reactions.md` | reaction badge keeps one screen size at every zoom | Should a badge scale with the board or keep its screen size | fixed screen size (current) / scales with the board | Read Miro and FigJam reaction behaviour under zoom; test legibility at 10 and 1000 percent. |
| toile-reaction-badges-in-presentation | `TOILE-UI-299` | `ambre-spec-toile-reactions.md` | reaction badges shown in presentation mode as in edit mode | Should reactions show to an audience during a presentation | shown (current) / hidden in presentation | Read how Miro and FigJam presentation modes treat reactions; ask presenters which they expect. |
| toile-reaction-chip-order | `TOILE-FEAT-058` | `ambre-spec-toile-reactions.md` | reaction chips of a target in a stable sorted order | Which order the chips take: by emoji, by count, or by first reaction | sorted by emoji (current) / by count / by first reaction | Read Slack, Teams, Discord and Miro chip orders; test which order readers scan fastest. |
| toile-rotate-handle | `TOILE-UI-442` | `ambre-spec-toile-selection.md` | single shape wears no rotate handle, panel angle field turns it | Should a shape carry a rotate handle, as PowerPoint, Figma and Miro do | no handle, angle field (current) / rotate handle with 15 degree snap | Test rotation tasks with and without a handle; survey PowerPoint, Figma, Miro, Freeform. |
| toile-snap-anchor | `TOILE-UI-025` | `ambre-spec-toile-viewport.md` | snapping drag lands the top-left corner of the moved box | Which point of a moved box snaps: the top-left corner, the nearest edge, or the centre | top-left corner (current) / nearest edge or centre / every edge | Read PowerPoint, Keynote, Miro, Figma snap rules; test aligning shapes of unequal sizes. |
| toile-snap-anchor | `TOILE-UI-425` | `ambre-spec-toile-viewport.md` | snapping resize lands each edge on the grid, one step minimum | Which point of a moved box snaps: the top-left corner, the nearest edge, or the centre | top-left corner (current) / nearest edge or centre / every edge | Read PowerPoint, Keynote, Miro, Figma snap rules; test aligning shapes of unequal sizes. |
| toile-web-embed-consent | `TOILE-300` | `ambre-spec-toile-embeds.md` | web embed prompt offers three answers: once, always, never | Which consent answers and wording should a web embed prompt offer? | load once, always, never for site (current) / allow and block with remember box, as Firefox | Survey Chrome, Firefox and Safari permission prompts and Notion or Miro embed consent |
| toile-web-embed-consent | `TOILE-304` | `ambre-spec-toile-embeds.md` | refused site placeholder offers one ask-again gesture | How should a user revisit a refused site? | Ask again on the placeholder (current) / site settings list only / both | Survey browser permission revocation paths; test whether users find the placeholder control |
| toile-web-embed-zoom | `TOILE-UI-413` | `ambre-spec-toile-embeds.md` | web page laid out at the element's world size | Should a web embed reflow at screen size or scale as a picture with the zoom? | world size, scaled (current) / reflow at screen size, as Miro live embeds | Compare Miro, FigJam and Notion embeds at zoom; test readability far out and close in |
| toile-web-embed-zoom | `TOILE-UI-414` | `ambre-spec-toile-embeds.md` | web page frame scales with the camera zoom | Should a web embed reflow at screen size or scale as a picture with the zoom? | scale with zoom (current) / reflow at screen size | Compare Miro, FigJam and Notion embeds at zoom; test readability far out and close in |

### 4.9 Prose, V1

Story: `A study settles the open product choices of Prose` Story (`ambre-roadmap.md` V1).

| Question | Row | Document | Choice | Open question | Options | What the study reads |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| prose-clear-format-link | `PROSE-FEAT-024` | `ambre-spec-prose-inline-styles.md` | clear formatting also removes the link | Word and Google Docs keep a hyperlink through Clear formatting; should Ambre remove it? | removes the link (current) / keeps the link, as Word and Docs | Confirm Word, Docs and LibreOffice behaviour; check whether users expect a link to survive a formatting reset. |
| prose-current-page-rule | `PROSE-FEAT-339` | `ambre-spec-prose-word-count.md` | current page is the first page the canvas shows | Is the current page the top one shown, the one holding the caret, or the most visible? | first page shown (current) / page holding the caret / page filling most of the canvas | Survey Word, Docs and LibreOffice status bars while scrolling and while typing. |
| prose-flow-footnote-placement | `PROSE-UI-362` | `ambre-spec-prose-page-rendering.md` | phone flow shows each footnote after its calling block | Where should a note show in a pageless flow: after its block, at the end, or on tap? | after the calling block (current) / all notes at the end / a popover on tap | Survey Word mobile, Docs pageless mode and e-readers; test reading with notes on a phone. |
| prose-format-bar-controls | `PROSE-UI-262` | `ambre-spec-prose-toolbar.md` | format bar: bold, italic, underline, link, style list, comment | Which controls earn a place on the selection bar, in which order? | B, I, U, link, style, comment (current) / B, I, U, link, comment / B, I, U, strike, link, comment | Survey the Word mini toolbar, Notion and Medium bars; count the controls users press over a selection. |
| prose-keep-block-whole | `PROSE-075` | `ambre-spec-prose-pagination.md` | a paragraph moves whole unless no page holds it | Should every paragraph keep its lines together, leaving foot gaps Word fills by splitting? | every block kept whole (current) / split under two-line widow control, as Word / whole only when asked | Paginate the Word fixtures under both rules; measure blank space per page and page count against Word. |
| prose-link-hover-cursor | `PROSE-UI-153` | `ambre-spec-prose-selection.md` | pointer over a link shows the link cursor | A plain click places the caret; should the hover cursor promise navigation? | link cursor always (current) / text cursor, link cursor with the modifier held / text cursor and a tooltip | Check Word, Docs and LibreOffice hover cursors over an edited link; test what users expect a click to do. |
| prose-margin-collapse | `PROSE-069` | `ambre-spec-prose-pagination.md` | space between paragraphs collapses to the larger of two | Word and LibreOffice add space after to space before; does collapsing break Word layout fidelity? | collapse to the larger (current) / add both, as Word and LibreOffice / add both unless contextual spacing | Paginate the Word fixtures under both rules and compare their page breaks with Word own pagination. |
| prose-palette-initial-entries | `PROSE-UI-351` | `ambre-spec-prose-toolbar.md` | palette opens on Bold, Italic, Underline, Link, Import, Page setup | Which entries should the palette show before a query, and in which order? | these six (current) / the most recent commands / ranked by measured use | Rank by command frequency, as context-panel-study section 3.1 does; compare VS Code and Docs recent lists. |
| prose-phone-text-bar | `PROSE-UI-334` | `ambre-spec-prose-toolbar.md` | phone text bar: B, I, U, Link, Bulleted list, Aa, hide keyboard | Which controls, in which order, should the bar on the phone keyboard carry? | these seven (current) / undo and redo first, as Docs mobile / B, I, U, list, Aa | Survey the Word, Docs and Pages phone keyboard bars; count presses in a phone editing session. |
| prose-slash-filter | `PROSE-UI-194` | `ambre-spec-prose-slash-command.md` | slash query keeps items whose label holds it, in table order | Substring match in a fixed order, or ranked by match quality as Notion does? | substring, table order (current) / prefix matches first / fuzzy ranked | Survey Notion, Confluence and the Docs at-menu; count keystrokes to reach each item. |
| prose-style-list-entries | `PROSE-UI-294` | `ambre-spec-prose-toolbar.md` | style list offers Body, Heading 1, Heading 2, Quote, List | Which styles should the list offer: two heading levels or more, and List at all? | Body, H1, H2, Quote, List (current) / Normal, Title, H1 to H3, Quote / Normal, H1 to H6, Quote | Survey the Word, Docs and Pages style lists; study section 6.5 already moved lists to a Lists row. |
| prose-suggestion-affordance-hover | `PROSE-UI-148` | `ambre-spec-prose-track-changes.md` | hover over a suggestion shows accept and reject | Accept and reject on hover, on a press as in Docs, or only in a review list? | on hover (current) / on a press or the caret alone / in a review list, as Word | Survey Docs, Word and Pages review flows; check that a hover popover does not cover text being read. |

### 4.10 Murmure, V1

Story: `A study settles the open product choices of Murmure` Story (`ambre-roadmap.md` V1).

| Question | Row | Document | Choice | Open question | Options | What the study reads |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| murmure-call-away-view | `MURMURE-728` | `ambre-spec-murmure-calls.md` | no call control in another channel's header during a call | Should another channel show call controls or videos, or only the floating bubble? | bubble and pill alone (current) / mute, hang up and videos in every channel | Compare Slack huddles, Teams and Discord: where in-call controls and videos sit while another conversation shows. |
| murmure-call-away-view | `MURMURE-727` | `ambre-spec-murmure-calls.md` | another channel shows no video region during the call | Should another channel show call controls or videos, or only the floating bubble? | bubble and pill alone (current) / mute, hang up and videos in every channel | Compare Slack huddles, Teams and Discord: where in-call controls and videos sit while another conversation shows. |
| murmure-call-bubble-contents | `MURMURE-696` | `ambre-spec-murmure-calls.md` | call bubble holds channel, time, faces, mute, camera, share, back, hang up | Which controls and press does the floating call bubble need away from the channel? | eight items, press opens mini video (current) / mute, back and hang up only / press returns to channel | Compare Teams mini window, Meet picture-in-picture and Slack huddle bar; log control use away from the channel. |
| murmure-call-bubble-contents | `MURMURE-697` | `ambre-spec-murmure-calls.md` | phone call pill holds channel, time, faces, mute, hang up | Which controls and press does the floating call bubble need away from the channel? | eight items, press opens mini video (current) / mute, back and hang up only / press returns to channel | Compare Teams mini window, Meet picture-in-picture and Slack huddle bar; log control use away from the channel. |
| murmure-call-bubble-contents | `MURMURE-699` | `ambre-spec-murmure-calls.md` | press on the bubble faces opens the speaker's video or screen | Which controls and press does the floating call bubble need away from the channel? | eight items, press opens mini video (current) / mute, back and hang up only / press returns to channel | Compare Teams mini window, Meet picture-in-picture and Slack huddle bar; log control use away from the channel. |
| murmure-call-bubble-position | `MURMURE-703` | `ambre-spec-murmure-calls.md` | bubble drag moves it, release snaps to the nearest corner | Should the bubble snap to the nearest corner or rest where it is dropped? | snap to nearest corner (current) / rest where dropped | Compare iOS and Android picture-in-picture and the Teams mini window; test with five users. |
| murmure-call-card | `MURMURE-745` | `ambre-spec-murmure-calls.md` | call card: icon, status, starter and time, faces, Join | Which fields and wording does the call message card show? | icon, status, starter, time, faces, Join (current) / status and Join only / plus duration once ended | Compare Slack huddle and Teams call cards; check whether an ended call's duration is wanted. |
| murmure-call-device-entry | `MURMURE-845` | `ambre-spec-murmure-calls.md` | chevrons beside mute and camera open the device panel | Where does the device choice open during a call: chevrons, one button, or settings? | chevrons beside mute and camera (current) / one devices button / settings menu alone | Survey Zoom, Teams, Meet and Discord device entry points; test discoverability with five users. |
| murmure-call-header-controls | `MURMURE-603` | `ambre-spec-murmure-calls.md` | in-call header offers mute and hang up in place of call button | Which call controls does the channel header carry before and during a call? | join pill, then time, mute, camera, share, fill, people, Leave (current) / mute and Leave only / bottom bar | Compare Slack huddle, Teams and Discord in-call headers; count control use per call. |
| murmure-call-header-controls | `MURMURE-813` | `ambre-spec-murmure-calls.md` | header pill: time, mute, camera, share, fill, people, Leave | Which call controls does the channel header carry before and during a call? | join pill, then time, mute, camera, share, fill, people, Leave (current) / mute and Leave only / bottom bar | Compare Slack huddle, Teams and Discord in-call headers; count control use per call. |
| murmure-call-header-controls | `MURMURE-779` | `ambre-spec-murmure-layout.md` | header join pill counts members in the call | Which call controls does the channel header carry before and during a call? | join pill, then time, mute, camera, share, fill, people, Leave (current) / mute and Leave only / bottom bar | Compare Slack huddle, Teams and Discord in-call headers; count control use per call. |
| murmure-call-own-tile | `MURMURE-684` | `ambre-spec-murmure-calls.md` | own tile in the band sits apart, at the end, smaller | Where and how large is the self view in the band? | apart, at the end, smaller (current) / last cell at full size, as the fill grid / hidden | Compare self-view placement in Meet, Teams and Zoom bands; check consistency with the fill grid rule. |
| murmure-call-paging | `MURMURE-688` | `ambre-spec-murmure-calls.md` | arrow toward a page where someone speaks is marked | Which paging controls, and should an off-page speaker be signalled? | arrows, dots, rank and a marked arrow (current) / arrows only / auto-turn to the speaker | Compare Zoom and Teams gallery paging; test whether users notice a speaker on another page. |
| murmure-call-paging | `MURMURE-815` | `ambre-spec-murmure-calls.md` | round page arrows at the sides, page dots and rank at foot | Which paging controls, and should an off-page speaker be signalled? | arrows, dots, rank and a marked arrow (current) / arrows only / auto-turn to the speaker | Compare Zoom and Teams gallery paging; test whether users notice a speaker on another page. |
| murmure-call-ring-busy | `MURMURE-648` | `ambre-spec-murmure-calls.md` | a page already in a call does not ring | Should a direct call ring a member already in another call? | no ring (current) / a quiet ring with a busy reply / ring as usual | Compare Teams, Slack and Discord call waiting; read complaints about missed calls. |
| murmure-call-sidebar-roster | `MURMURE-690` | `ambre-spec-murmure-calls.md` | shown channel's sidebar entry lists the call participants' initials | Should the shown channel's entry list who is in its call, against the count-only rule? | initials and elapsed time under the shown entry (current) / count only, as other entries / names | Compare Discord voice rosters and Slack huddle avatars; measure sidebar height at ten participants. |
| murmure-call-sidebar-roster | `MURMURE-763` | `ambre-spec-murmure-layout.md` | under the shown entry, a live call shows its elapsed time | Should the shown channel's entry list who is in its call, against the count-only rule? | initials and elapsed time under the shown entry (current) / count only, as other entries / names | Compare Discord voice rosters and Slack huddle avatars; measure sidebar height at ten participants. |
| murmure-channel-archive-role | `MURMURE-331` | `ambre-spec-murmure-channels.md` | only the owner archives a channel | Who may archive a channel: its owner, a space admin, or any member? | owner alone (current) / owner and space admins / any member, as Slack's default | Compare Slack, Teams and Discord archive permissions; read admin complaints about stray archives. |
| murmure-channel-header-controls | `MURMURE-781` | `ambre-spec-murmure-layout.md` | header pins control with the pin count | Which controls does the channel header carry, in which order, per width? | pins, members, search; phone keeps back, name, join, members (current) / pins in a menu / search first | Compare Slack, Teams and Discord channel headers; count control use per width. |
| murmure-channel-header-controls | `MURMURE-782` | `ambre-spec-murmure-layout.md` | header ends on members control, then search | Which controls does the channel header carry, in which order, per width? | pins, members, search; phone keeps back, name, join, members (current) / pins in a menu / search first | Compare Slack, Teams and Discord channel headers; count control use per width. |
| murmure-channel-header-controls | `MURMURE-785` | `ambre-spec-murmure-layout.md` | phone header: back, name, join count, members | Which controls does the channel header carry, in which order, per width? | pins, members, search; phone keeps back, name, join, members (current) / pins in a menu / search first | Compare Slack, Teams and Discord channel headers; count control use per width. |
| murmure-composer-controls | `MURMURE-788` | `ambre-spec-murmure-composer.md` | attach, emoji, mention under the field, send at right | Which composer controls, in which order and place, for a channel and a thread? | attach, emoji, mention, send at right (current) / controls inside the field row / send alone | Compare Slack, Teams and Discord composer rows; count control use over a week of team chat. |
| murmure-composer-controls | `MURMURE-802` | `ambre-spec-murmure-composer.md` | thread controls row: attach, emoji, mention, send at right | Which composer controls, in which order and place, for a channel and a thread? | attach, emoji, mention, send at right (current) / controls inside the field row / send alone | Compare Slack, Teams and Discord composer rows; count control use over a week of team chat. |
| murmure-copy-format | `MURMURE-426` | `ambre-spec-murmure-message-list.md` | copy puts each message under its author and time | What text does a copy of several messages carry? | author and time per message (current) / plain text only / author only | Compare Slack, Teams and Discord copy output; paste into Prose and into an email. |
| murmure-deleted-message | `MURMURE-185` | `ambre-spec-murmure-message-list.md` | a deleted message shows as deleted, no text | Should a deleted message leave a placeholder, or vanish? | placeholder (current) / vanish unless it has a thread, as Slack / vanish, as Discord | Compare Slack, Teams and Discord; weigh the thread kept under a deleted root (MURMURE-090). |
| murmure-emoji-who-adds | `MURMURE-376` | `ambre-spec-murmure-emoji.md` | only a space admin adds a custom emoji | Who may add a custom emoji to a space? | space admins (current) / every member, as Slack's default / a permission of its own, as Discord | Compare Slack and Discord defaults; read admin complaints about emoji clutter. |
| murmure-layout-phone-tabs | `MURMURE-715` | `ambre-spec-murmure-layout.md` | phone tab bar: channels, direct messages, search | Which tabs does the phone channel list carry? | channels, direct messages, search (current) / plus activity / channels and search | Compare the Slack, Discord and Teams phone bottom bars; count tab use. |
| murmure-list-short-anchor | `MURMURE-747` | `ambre-spec-murmure-message-list.md` | few messages start at the top of the viewport | Should a short conversation sit at the top or beside the composer? | top of the viewport (current) / foot, beside the composer, as Slack and Discord | Compare Slack, Discord and Teams empty-channel layouts; test eye travel to the composer. |
| murmure-member-list-order | `MURMURE-450` | `ambre-spec-murmure-members.md` | members: online first, each group by display name | How does the member list order its members? | online first, then by name (current) / by name alone, as Slack / by role, then online | Compare Slack, Discord and Teams member lists; time a scan of a large space. |
| murmure-members-watching | `MURMURE-519` | `ambre-spec-murmure-members.md` | member list marks who watches the channel now | Should the member list show who reads the channel now? | watching mark (current) / online and offline only | Reread research section 5 on presence metadata; ask whether Slack or Teams users want it. |
| murmure-mention-picker | `MURMURE-551` | `ambre-spec-murmure-mentions.md` | @ list: @channel first, members by word prefix, a space ends it | Which entries does the @ list offer, in what order, and does a space end it? | @channel first, a space ends (current) / members first, @channel last / a space keeps the query, as Slack | Compare Slack, Teams and Discord mention pickers; test names that hold a space. |
| murmure-reaction-order | `MURMURE-751` | `ambre-spec-murmure-message-list.md` | reaction pills, own in accent, most chosen first | Do reaction pills run by count or by first added? | most chosen first (current) / first added, as Slack and Discord | Compare Slack, Teams and Discord; check whether reordering under the pointer causes misclicks. |
| murmure-sidebar-fold-head | `MURMURE-722` | `ambre-spec-murmure-sidebar.md` | folded group head counts hidden channels, marks activity | What does a folded group head show? | hidden count and activity mark (current) / activity mark only / nothing | Compare Slack and Discord collapsed sections; test whether users unfold just to check. |
| murmure-sidebar-sections | `MURMURE-163` | `ambre-spec-murmure-layout.md` | sidebar: categories, private channels, then direct messages | Which sections does the sidebar hold, and in which order? | categories, private, direct messages, to join (current) / direct messages first / one list by activity | Compare Slack, Teams and Discord sidebars; reread research section 2 on Teams' merged view. |
| murmure-sidebar-sections | `MURMURE-164` | `ambre-spec-murmure-layout.md` | channels to join shown apart from joined ones | Which sections does the sidebar hold, and in which order? | categories, private, direct messages, to join (current) / direct messages first / one list by activity | Compare Slack, Teams and Discord sidebars; reread research section 2 on Teams' merged view. |
| murmure-sidebar-shortcuts | `MURMURE-818` | `ambre-spec-murmure-layout.md` | three shortcuts: Followed threads, Unread, Bookmarks | Which shortcuts head the channel list, in which order, and how do they behave? | threads, unread, bookmarks; unread narrows (current) / unread first / threads and unread only | Compare Slack's Threads, Unreads and Saved entries; count shortcut use once each view exists. |
| murmure-sidebar-shortcuts | `MURMURE-819` | `ambre-spec-murmure-layout.md` | Unread shortcut counts channels with unread, none at zero | Which shortcuts head the channel list, in which order, and how do they behave? | threads, unread, bookmarks; unread narrows (current) / unread first / threads and unread only | Compare Slack's Threads, Unreads and Saved entries; count shortcut use once each view exists. |
| murmure-sidebar-shortcuts | `MURMURE-821` | `ambre-spec-murmure-layout.md` | unbuilt shortcuts read as unavailable | Which shortcuts head the channel list, in which order, and how do they behave? | threads, unread, bookmarks; unread narrows (current) / unread first / threads and unread only | Compare Slack's Threads, Unreads and Saved entries; count shortcut use once each view exists. |
| murmure-sidebar-shortcuts | `MURMURE-820` | `ambre-spec-murmure-layout.md` | Unread press narrows the list, second press restores | Which shortcuts head the channel list, in which order, and how do they behave? | threads, unread, bookmarks; unread narrows (current) / unread first / threads and unread only | Compare Slack's Threads, Unreads and Saved entries; count shortcut use once each view exists. |
| murmure-sidebar-unread-count | `MURMURE-761` | `ambre-spec-murmure-layout.md` | mention badge plus a plain unread count | Should the sidebar count unread messages, or only mentions? | mention badge and plain count (current) / mention badge only, as Slack / bold past mentions, as Discord | Compare Slack, Discord and Teams; weigh against research theme 3, notification fatigue. |
| murmure-space-invite-role | `MURMURE-585` | `ambre-spec-murmure-spaces.md` | only the owner invites into a space | Who may invite into a space: owner, admins, or every member? | owner alone (current) / owner and editors / every member, as Slack's default | Compare Slack, Discord and Teams invite permissions; read admin complaints. |
| murmure-space-screen | `MURMURE-764` | `ambre-spec-murmure-spaces.md` | create a space shown above joining one | How does the create-or-join screen order its parts? | create above join (current) / join above create / two tabs | Compare Discord's add-a-server and Slack's sign-in screens; test with invited first-time users. |
| murmure-space-switcher | `MURMURE-755` | `ambre-spec-murmure-layout.md` | switcher rows: mark, tick, activity dot, chord | What does each row of the space switcher show, and where does create or join sit? | mark, tick, dot, chord, create row last (current) / mark and name only / create in a separate button | Compare the Slack workspace switcher and Discord server list; test recognition with three spaces. |
| murmure-space-switcher | `MURMURE-756` | `ambre-spec-murmure-layout.md` | switcher's last row opens create or join a space | What does each row of the space switcher show, and where does create or join sit? | mark, tick, dot, chord, create row last (current) / mark and name only / create in a separate button | Compare the Slack workspace switcher and Discord server list; test recognition with three spaces. |

## 5. WHAT THE READING FOUND BESIDE THE REASONS

The readers met rows that disagree with a section or a row they cite, and filings a second reader should
check. Each item names the story that holds its row, or the fix of the spec it asks.

| Row | What the reader found | Where it goes |
| :--- | :--- | :--- |
| `PROSE-UI-289` | asks the warm ink `#29241e`, which section 4 of `ambre-spec-prose-page-rendering.md` rejects for black, for a print reason | question prose-page-paper-ink, section 3 |
| `PROSE-UI-288` | draws the dashed content box always; `chrome-audit-2026-12-01.md` section 4 reads the mockup as drawing it while the ruler shows | question prose-page-margin-outline, section 3 |
| `PROSE-UI-294` | offers List in the style list, which `research/ambre-context-panel-study.md` section 6.5 moves to a Lists row | question prose-style-list-entries, section 4 |
| `PROSE-038` | carries a heading onto the next paragraph, where Word and Google Docs open body text | question prose-split-next-style, section 4 |
| `TRAME-UI-212` | asks a 2 px outline, and the table of section 4 of `ambre-spec-trame-selection.md` a one-pixel outline | question trame-selection-outline, section 3 |
| `TRAME-UI-205` | groups thousands by a comma under no locale; `LOCALE-013` says the neutral forms group with nothing | question trame-status-grouping-fallback, section 3 |
| `TRAME-019` | rests on section 5 of `ambre-spec-trame-cell-merges.md`, which says Excel refuses a merge over values. Excel warns, then keeps the first value | question trame-merge-over-values, section 4 |
| `TRAME-037` | groups `^` to the right; Excel and Calc group it to the left, so a value can change across a round trip | question trame-power-associativity, section 4 |
| `TOILE-UI-054` | reads a whole number, and the rejected alternatives of `ambre-spec-toile-status-bar.md` name the pick at most one decimal | question toile-status-world-value, section 3 |
| `TOILE-UI-329` | pans the board on a wheel outside an entered embed; section 4 of `ambre-spec-toile-embeds.md` sends that wheel to the embed | question toile-embed-wheel, section 4 |
| `TOILE-UI-171` | leaves group and ungroup to the panel; section 4 of `ambre-spec-toile-styles.md` lists them on the floating bar | question toile-floating-bar-contents, section 4 |
| `TOILE-FEAT-023` | makes a reaction undoable, and section 6 of `ambre-spec-toile-reactions.md` notes that a comment is not | question toile-reaction-undo, section 3 |
| `TOILE-UI-116`, `TOILE-113` | find keeps the zoom, while following a link fits the frame | question toile-jump-zoom, section 4 |
| `TOILE-132` | copies a frame without its members, a gap section 6 of `ambre-spec-toile-clipboard.md` lists | question toile-frame-copy-members, section 4 |
| `CHROME-375`, `CHROME-354` | the header menus show chords on a phone, and the context menu drops them there for want of a keyboard | question shell-header-menu-phone-chords, section 3 |
| `CHROME-572`, `CHROME-449` | the deletes of Trame draw two glyphs, against one icon per command | question shell-trame-delete-glyphs, section 3 |
| `CHROME-575` | binds Link to `Ctrl+K` then `K`, while `Ctrl+K` alone means Link in Word, Google Docs and Slack | question shell-link-chord, section 3 |
| `PROSE-UI-350` | binds clear formatting to `Ctrl+Space`, which several systems take for the input source | question prose-clear-format-chord, section 3 |

## 6. THE ROWS JUSTIFIED BY THE AUDIT

A row here may cite the reason below when a change next rewords it, as `ambre-spec-template.md` section 1
asks of a product choice row (`ARCH-134`).

| Row | Document | Kind | Choice | The reason this audit gives |
| :--- | :--- | :--- | :--- | :--- |
| `CHROME-157` | `ambre-spec-shell.md` | `shown` | palette shows the home region of each command | Follows from CHROME-148: a command has one home, so naming it in the palette teaches the user where to find it. |
| `CHROME-158` | `ambre-spec-shell.md` | `shown` | palette shows the chord of each command | Office search, Google Docs menu search and VS Code palette all show the shortcut beside each command. |
| `CHROME-460` | `ambre-spec-shell.md` | `shown` | phone sheet shows a close button in place of collapse | A bottom sheet has no rail to collapse to, so a close button is the only exit that fits its form. |
| `CHROME-470` | `ambre-spec-shell.md` | `shown` | phone page with nothing selected shows no panel | Docs, Word and Pages mobile all open on the content alone; a phone has no width for a side panel. |
| `CHROME-169` | `ambre-spec-shell.md` | `shown` | phone Ambre menu offers the command palette | The phone header drops the search field (CHROME-269), so the palette needs another visible way in. |
| `CHROME-298` | `ambre-spec-shell.md` | `shown` | Import opens one picker for every format | Word, LibreOffice and Docs open every readable format from one Open dialog and detect the format. |
| `CHROME-300` | `ambre-spec-shell.md` | `label` | Export rows name the format and its extension | Google Docs and Sheets name each Download row with the format and its extension, as Microsoft Word (.docx). |
| `CHROME-302` | `ambre-spec-shell.md` | `shown` | phone Export submenu opens as a bottom sheet | Consistency with CHROME-032: every floating menu becomes a bottom sheet on a phone. |
| `CHROME-303` | `ambre-spec-shell.md` | `label` | trailing ellipsis marks an Export row that asks options | Microsoft and Apple guidelines both mark a command that asks for more input with a trailing ellipsis. |
| `CHROME-304` | `ambre-spec-shell.md` | `chord` | Ctrl+O opens Import | Ctrl+O opens a file in Word, Excel, LibreOffice and Google Docs. |
| `CHROME-305` | `ambre-spec-shell.md` | `shown` | unbuilt menu entry shows unavailable, not hidden | Windows and Apple menu guidelines disable rather than hide an item that is temporarily unavailable. |
| `CHROME-368` | `ambre-spec-shell.md` | `shown` | New document submenu lists the launcher kinds | Mirrors the launcher kind picker (CHROME-038), so both places offer the same kinds. |
| `CHROME-310` | `ambre-spec-shell.md` | `shown` | avatar menu shows the address under the name | Google, Microsoft 365 and Slack account menus show the address under the display name. |
| `CHROME-313` | `ambre-spec-shell.md` | `shown` | language picker lives in the settings dialog | Every suite sets the interface language in a settings page, never in a menu. |
| `CHROME-373` | `ambre-spec-shell.md` | `shown` | menu opened by the pointer lights no entry | Windows and macOS menus light no item when a click opens them, and the first when the keys do. |
| `CHROME-179` | `ambre-spec-shell.md` | `order` | context menu lists cut, copy, paste first | Word, Docs and LibreOffice context menus all open on Cut, Copy, Paste in that order. |
| `CHROME-383` | `ambre-spec-shell.md` | `label` | Trame function button draws the sum glyph | Excel, Sheets and LibreOffice Calc draw the function and AutoSum button as a sigma. |
| `CHROME-391` | `ambre-spec-shell.md` | `shown` | Draw reads pressed while pen or highlighter is armed | The button that armed the current tool must mark it, else no button shows the mode CHROME-286 requires. |
| `CHROME-290` | `ambre-spec-shell.md` | `shown` | Toile picture picker offers the pictures Prose offers | Consistency with TOILE-IO-020: one picture import path, so both applications accept the same files. |
| `CHROME-193` | `ambre-spec-shell.md` | `default` | panel docks right by default | Word, Excel, PowerPoint, Pages, Keynote and Figma all dock the format or inspector pane on the right. |
| `CHROME-194` | `ambre-spec-shell.md` | `shown` | one panel side for the three applications | Consistency with CHROME-153 and section 4: one map for three applications, so the panel keeps one side. |
| `CHROME-198` | `ambre-spec-shell.md` | `shown` | docked panel never covers the canvas | Word, Excel, Pages and Figma dock the inspector beside the canvas, never over it. |
| `CHROME-210` | `ambre-spec-shell.md` | `shown` | property control shows the value or a mixed state | Word, Excel, Docs and Keynote show a blank or mixed value when selected elements disagree. |
| `CHROME-228` | `ambre-spec-shell.md` | `shown` | find has no control in the Trame and Toile panels | Find acts on no selection, so it has no place in a panel that answers what the selection is. |
| `CHROME-188` | `ambre-spec-shell.md` | `shown` | phone long press shows the tooltip and runs nothing | Android shows the tooltip of an icon button on a long press, as Material specifies. |
| `CHROME-256` | `ambre-spec-shell.md` | `label` | toggle tooltip names the command a press runs now | Teams, Zoom and Meet label a mute toggle by the action it runs: Unmute while muted. |
| `CHROME-240` | `ambre-spec-shell.md` | `label` | phone search field without a document shows its icon alone | A phone header has no width for the label, and the magnifier is a universal icon (study section 3.2). |
| `CHROME-243` | `ambre-spec-shell.md` | `order` | header end: collaborators, Share, avatar menu | Google Docs, Sheets and Office web place collaborators, Share and the account avatar at the right end. |
| `CHROME-244` | `ambre-spec-shell.md` | `shown` | Share is the primary header button with icon and label | Google Docs and Office web draw Share as the one filled primary button with an icon and a label. |
| `CHROME-245` | `ambre-spec-shell.md` | `order` | sync state sits right after the document name | Google Docs and Office web show the save state beside the document title. |
| `CHROME-263` | `ambre-spec-shell.md` | `shown` | document name edited in place; Enter or blur renames, Escape restores | Google Docs and Office web rename in the title field: Enter or blur commits, Escape cancels. |
| `CHROME-253` | `ambre-spec-shell.md` | `shown` | selection shape, not cell content, picks Trame sort commands | Study section 1 rule 3: a section keeps stable positions, which content-driven controls would break while the user types. |
| `CHROME-505` | `ambre-spec-shell.md` | `label` | size list in points, one decimal, none when whole | Word, Docs and LibreOffice name font sizes in points, with a decimal only for half sizes such as 10.5. |
| `CHROME-423` | `ambre-spec-shell.md` | `shown` | Trame lone cell sorts the sheet by its column | Excel and Sheets sort the data region by the active column when a lone cell is selected. |
| `CHROME-451` | `ambre-spec-shell.md` | `shown` | Toile bar of two elements drops Text | Two elements hold no single text to open, as CHROME-433 drops the row that opens it. |
| `CHROME-433` | `ambre-spec-shell.md` | `shown` | Toile multi-selection shows no row that opens the text | Several elements hold no single text, so a row that opens one text has no target. |
| `CHROME-358` | `ambre-spec-shell.md` | `shown` | empty selection: cut and copy disabled, then paste | Word, Docs and LibreOffice show Cut and Copy disabled and Paste enabled with nothing selected. |
| `CHROME-359` | `ambre-spec-shell.md` | `shown` | phone context menu rises as a sheet with grab bar and close | Consistency with CHROME-032: every floating menu becomes a bottom sheet on a phone. |
| `CHROME-455` | `ambre-spec-shell.md` | `chord` | Prose alignment chords Ctrl+Shift+L, E, R, J | A browser keeps Ctrl+L, Ctrl+R and Ctrl+J for itself; Google Docs, the web suite, shifts them the same way. |
| `TRAME-UI-067` | `ambre-spec-trame-autofill.md` | `default` | fill continues a numeric pattern of the source | Excel, Google Sheets and LibreOffice Calc all extend a detected numeric series when the fill handle is dragged. |
| `TRAME-UI-068` | `ambre-spec-trame-autofill.md` | `default` | fill repeats a source with no numeric pattern verbatim | Excel, Google Sheets and LibreOffice Calc all copy a source they cannot extrapolate. |
| `TRAME-UI-156` | `ambre-spec-trame-cell-editing.md` | `shown` | editing a formula cell seeds the buffer with the formula | Excel, Google Sheets and LibreOffice Calc all open a formula cell on its source text, never its result. |
| `TRAME-UI-161` | `ambre-spec-trame-cell-editing.md` | `chord` | Enter commits and moves down | Excel, Google Sheets and LibreOffice Calc all commit on Enter and move the selection one row down. |
| `TRAME-UI-171` | `ambre-spec-trame-cell-editing.md` | `chord` | Tab commits and moves right | Excel, Google Sheets and LibreOffice Calc all commit on Tab and move the selection one column right. |
| `TRAME-UI-165` | `ambre-spec-trame-cell-editing.md` | `chord` | Escape cancels the edit and restores the stored value | Excel, Google Sheets and LibreOffice Calc all cancel an in-cell edit on Escape. |
| `TRAME-UI-167` | `ambre-spec-trame-cell-editing.md` | `shown` | Ctrl+Enter fill keeps selection and active cell | Excel and Google Sheets both keep the selection and the active cell after a Ctrl+Enter fill. |
| `TRAME-125` | `ambre-spec-trame-cell-merges.md` | `default` | merge master is the top-left cell | OOXML and ODF anchor a merge on its top-left cell, and every major spreadsheet shows the top-left value. |
| `TRAME-UI-112` | `ambre-spec-trame-cell-merges.md` | `shown` | fill handle on the bottom-right corner of a merged block | Consistent with the fill handle at the selection corner, which Excel, Sheets and Calc all place bottom-right; the block is the selection. |
| `TRAME-UI-113` | `ambre-spec-trame-cell-merges.md` | `shown` | selection after unmerge covers every freed cell | Excel and Google Sheets keep the unmerged range selected, so the freed cells stay in the selection. |
| `TRAME-UI-009` | `ambre-spec-trame-cell-merges.md` | `shown` | selection touching a merged block grows to the block | Excel, Google Sheets and LibreOffice Calc all expand a selection that touches a merge to the whole block. |
| `TRAME-UI-111` | `ambre-spec-trame-cell-merges.md` | `chord` | arrow step lands past a merged block | Consistent with selection section 5 (a step off a master advances by the whole span); Excel does the same. |
| `TRAME-UI-114` | `ambre-spec-trame-cell-merges.md` | `shown` | active cell rehomes to the merge master | Consistent with selection section 5 (a collapsed active cell never sits on a covered cell); Excel does the same. |
| `TRAME-UI-096` | `ambre-spec-trame-cell-rendering.md` | `shown` | spill runs in the direction of the alignment | Excel, Google Sheets and LibreOffice Calc all spill right-aligned text leftwards and centred text both ways. |
| `TRAME-326` | `ambre-spec-trame-cell-styles.md` | `default` | cell with no stored vertical alignment sits at the bottom | OOXML and ODF default vertical alignment is bottom, and Excel, Google Sheets and LibreOffice Calc all start cells at the bottom. |
| `TRAME-101` | `ambre-spec-trame-cell-styles.md` | `default` | uncoloured border follows the active theme | Consistent with cell-rendering section 4: a cell carrying no colour means the current theme colour, so a theme switch needs no write. |
| `TRAME-UI-117` | `ambre-spec-trame-context-menu.md` | `shown` | menu scoped to cell, column, row or corner | Excel, Google Sheets and LibreOffice Calc all show a header menu on a header and a cell menu on a cell. |
| `TRAME-UI-118` | `ambre-spec-trame-context-menu.md` | `shown` | right-click outside the selection moves it first | Excel, Google Sheets and LibreOffice Calc all select the clicked cell or header before opening the menu. |
| `TRAME-UI-175` | `ambre-spec-trame-grid-viewport.md` | `shown` | dragging past an edge autoscrolls the grid | Excel, Google Sheets and LibreOffice Calc all autoscroll a selection or fill drag held past the grid edge. |
| `TRAME-UI-146` | `ambre-spec-trame-grid-viewport.md` | `chord` | Ctrl with the wheel zooms about the pointer | Ctrl+wheel zooms in Excel, Sheets and Calc and in browsers; ZOOM-003 keeps the point under the pointer. |
| `TRAME-UI-043` | `ambre-spec-trame-headers.md` | `label` | columns labelled A to Z, then AA | The A1 convention of OOXML, ODF and every major spreadsheet. |
| `TRAME-UI-121` | `ambre-spec-trame-headers.md` | `label` | rows labelled by one-based number | The A1 convention of OOXML, ODF and every major spreadsheet. |
| `TRAME-UI-209` | `ambre-spec-trame-headers.md` | `shown` | header labels centred in their header | Excel, Google Sheets and LibreOffice Calc all centre the row number and the column letter. |
| `TRAME-UI-045` | `ambre-spec-trame-headers.md` | `shown` | active column header marked | Excel, Google Sheets and LibreOffice Calc all highlight the header of the active column. |
| `TRAME-UI-187` | `ambre-spec-trame-headers.md` | `shown` | every header inside the selection bounds marked | Excel, Google Sheets and LibreOffice Calc all highlight the headers of every selected row and column. |
| `TRAME-UI-122` | `ambre-spec-trame-headers.md` | `shown` | active row header marked | Excel, Google Sheets and LibreOffice Calc all highlight the header of the active row. |
| `TRAME-IO-037` | `ambre-spec-trame-import-export.md` | `shown` | import makes the written sheet active | Excel, Google Sheets and LibreOffice Calc all show the imported data at once after an import. |
| `TRAME-104` | `ambre-spec-trame-number-formats.md` | `shown` | decimal buttons offered only where decimals render | A family that renders no decimal place has no count to step, and Excel greys the same buttons; consistent with TRAME-332. |
| `TRAME-333` | `ambre-spec-trame-number-formats.md` | `shown` | grouping toggle offered only where the family groups | A family with no whole part to group has nothing to toggle; same rule as the decimal buttons (TRAME-104). |
| `TRAME-336` | `ambre-spec-trame-number-formats.md` | `shown` | grouping toggle reads pressed while the active cell groups | Consistent with cell-styles section 5: every toolbar control reflects the active cell. |
| `TRAME-105` | `ambre-spec-trame-number-formats.md` | `default` | increase decimals adds one place to the cell count | Excel, Google Sheets and LibreOffice Calc all add one decimal place per click. |
| `TRAME-IO-099` | `ambre-spec-trame-pdf-export.md` | `shown` | PDF options dialog lists cells, scale, title row, paper, orientation, margins | It offers exactly the export options and the stored page-format fields of section 3, so every field a print reads is reachable. |
| `TRAME-IO-072` | `ambre-spec-trame-pdf-export.md` | `default` | pages break on whole columns and rows | Excel, Google Sheets and LibreOffice Calc all break pages on cell edges, never inside a cell. |
| `TRAME-IO-078` | `ambre-spec-trame-pdf-export.md` | `default` | fit to width never enlarges a narrow range | Excel fit-to-page and Sheets fit-to-width only shrink; neither enlarges a range smaller than the page. |
| `TRAME-IO-075` | `ambre-spec-trame-pdf-export.md` | `default` | export prints the used range of the active sheet by default | Excel, Google Sheets and LibreOffice Calc all print the used range of the current sheet by default. |
| `TRAME-IO-077` | `ambre-spec-trame-pdf-export.md` | `order` | pages run down then across | Down, then over is the default page order of Excel, Google Sheets and LibreOffice Calc. |
| `TRAME-UI-042` | `ambre-spec-trame-resize.md` | `chord` | double-click on a boundary auto-fits the column | Excel, Google Sheets and LibreOffice Calc all auto-fit a column on a double-click of its header boundary. |
| `TRAME-087` | `ambre-spec-trame-rows-and-columns.md` | `default` | insert lands relative to the active cell | Excel, Google Sheets and LibreOffice Calc all insert above, below, left or right of the active cell. |
| `TRAME-UI-034` | `ambre-spec-trame-selection.md` | `shown` | lone selected cell shows the active border | Excel, Google Sheets and LibreOffice Calc all draw the active-cell border on a lone selected cell. |
| `TRAME-UI-210` | `ambre-spec-trame-selection.md` | `shown` | press on the active cell of a range collapses the selection | A plain click selects one cell in Excel, Google Sheets and LibreOffice Calc, whatever the range before. |
| `TRAME-UI-182` | `ambre-spec-trame-selection.md` | `chord` | arrow or Tab moves the active cell one cell | Excel, Google Sheets and LibreOffice Calc all move one cell per arrow and one column per Tab. |
| `TRAME-UI-154` | `ambre-spec-trame-shared-filter.md` | `chord` | arrow navigation steps over a hidden row | Excel, Google Sheets and LibreOffice Calc all skip hidden rows on arrow navigation. |
| `TRAME-FEAT-043` | `ambre-spec-trame-shared-filter.md` | `shown` | filter button shows whether its column is filtered | Excel, Google Sheets and LibreOffice Calc all swap the dropdown glyph for a funnel on a filtered column. |
| `TRAME-256` | `ambre-spec-trame-shared-filter.md` | `default` | filter condition compares text case-insensitively | Excel, Google Sheets and Calc filter text case-insensitively; consistent with the formula fold of TRAME-252. |
| `TRAME-FEAT-041` | `ambre-spec-trame-shared-filter.md` | `order` | value list ordered as the column reads them | Excel, Google Sheets and Calc sort the filter value list in value order, numbers numerically. |
| `TRAME-FEAT-010` | `ambre-spec-trame-sort.md` | `default` | sort orders rows by evaluated value | Excel, Google Sheets and LibreOffice Calc all sort formula cells by their results. |
| `TRAME-180` | `ambre-spec-trame-sort.md` | `order` | equal keys keep their order (stable sort) | Excel, Google Sheets and LibreOffice Calc all sort stably. |
| `TRAME-255` | `ambre-spec-trame-sort.md` | `order` | sort compares text case-insensitively | Excel, Google Sheets and LibreOffice Calc all sort text case-insensitively by default; consistent with TRAME-252. |
| `TRAME-UI-105` | `ambre-spec-trame-status-bar.md` | `default` | count aggregate counts every non-empty cell | The Count of the Excel and Calc status bars counts every non-empty cell. |
| `TOILE-FEAT-042` | `ambre-spec-toile-auto-layout.md` | `default` | spread run of one child packs at the near edge | CSS flexbox space-between and Figma space-between both place a lone child at the start. |
| `TOILE-FEAT-048` | `ambre-spec-toile-auto-layout.md` | `threshold` | overflowing spread never gives negative spacing | CSS flexbox space-between falls back to start alignment on overflow, never a negative gap. |
| `TOILE-UI-263` | `ambre-spec-toile-board-rendering.md` | `default` | note body text fits the card within a legible range | Miro and FigJam sticky notes both shrink their text to fit the card unless a size is set. |
| `TOILE-260` | `ambre-spec-toile-clipboard.md` | `chord` | Ctrl+Shift+V lands plain text as one text element | Ctrl+Shift+V pastes plain text in Docs and Prose (PROSE-UI-227); a text element is the board's plain-text carrier. |
| `TOILE-UI-022` | `ambre-spec-toile-comments.md` | `size` | comment pin keeps one screen size at every zoom | Figma and Miro comment pins both keep a constant screen size, so a pin stays clickable at any zoom. |
| `TOILE-UI-306` | `ambre-spec-toile-comments.md` | `shown` | no board content hides a comment pin | Figma and Miro both paint comment pins above all content. |
| `TOILE-FEAT-096` | `ambre-spec-toile-comments.md` | `shown` | only the author may correct a message | Google Docs, Word, Slack and Teams all let only the author edit a comment or message. |
| `TOILE-UI-309` | `ambre-spec-toile-comments.md` | `shown` | clicking a thread in the list moves the camera to its anchor | Figma and Miro comment lists both navigate to the comment when a thread is clicked. |
| `TOILE-UI-308` | `ambre-spec-toile-comments.md` | `shown` | clicking a pin does not select the element under it | Consistent with TOILE-UI-359: what paints on top takes the click, and pins paint above all content. |
| `TOILE-UI-411` | `ambre-spec-toile-comments.md` | `order` | overlapping pins: the pin painted last takes the click | Consistent with TOILE-UI-359 (justified): what the user sees on top is what the click takes. |
| `TOILE-169` | `ambre-spec-toile-connectors.md` | `order` | a new connector enters the paint order on top | Every office suite and whiteboard stacks a newly created object above existing ones. |
| `TOILE-UI-344` | `ambre-spec-toile-connectors.md` | `chord` | double-click on an arrow edits its caption | PowerPoint, Visio, Miro and Figma all edit a connector's text on double-click. |
| `TOILE-UI-353` | `ambre-spec-toile-connectors.md` | `chord` | Delete deletes a selected arrow | Delete deletes the selection in every major suite. |
| `TOILE-042` | `ambre-spec-toile-connectors.md` | `shown` | deleting an element deletes its arrows in the same commit | A connector stores only its ends and paints nothing without both (TOILE-006, TOILE-166); keeping it leaves an invisible arrow. |
| `TOILE-309` | `ambre-spec-toile-elements.md` | `shown` | closed shapes carry a text label, lines and paths none | PowerPoint and OOXML let a closed shape hold text and give a line none; the PPTX round trip carries it. |
| `TOILE-310` | `ambre-spec-toile-elements.md` | `default` | shape label centred across and down, wrapped at width | PowerPoint, Google Slides and Miro all centre shape text both ways by default. |
| `TOILE-198` | `ambre-spec-toile-elements.md` | `shown` | deleting an element removes every connector touching it | A connector stores only its ends and paints nothing without both (TOILE-006, TOILE-166); keeping it leaves an invisible arrow. |
| `TOILE-280` | `ambre-spec-toile-elements.md` | `order` | distribution orders boxes by axis position | PowerPoint, Figma and Miro all distribute by position on the axis, never by selection order. |
| `TOILE-UI-093` | `ambre-spec-toile-embeds.md` | `chord` | Escape returns focus from an embed to the board | Escape leaves nested editing in every major suite (PowerPoint embedded objects, Figma, Miro). |
| `TOILE-UI-330` | `ambre-spec-toile-embeds.md` | `shown` | a click outside the entered embed returns focus | Clicking outside an embedded object ends its editing in PowerPoint, Word and Miro. |
| `TOILE-UI-113` | `ambre-spec-toile-find.md` | `label` | find panel names the current match by its rank | Every suite's find bar reads the current match as its rank among the hits, as 3 of 12. |
| `TOILE-143` | `ambre-spec-toile-find.md` | `default` | find ignores case by default | Find is case-insensitive by default in Word, Docs, LibreOffice, Excel and every browser. |
| `TOILE-145` | `ambre-spec-toile-find.md` | `default` | whole-word match bounded by non-alphanumeric characters | Word, LibreOffice and browsers bound a whole-word match by non-word characters. |
| `TOILE-UI-115` | `ambre-spec-toile-find.md` | `shown` | stepping brings the camera onto the match | Every suite's find scrolls the document to the current match. |
| `TOILE-261` | `ambre-spec-toile-frames.md` | `chord` | double-click on a frame title renames it | Figma, FigJam and Miro all rename a frame by double-clicking its title. |
| `TOILE-108` | `ambre-spec-toile-freehand.md` | `chord` | Escape or a tool change abandons a stroke | Escape cancels an in-flight gesture in every drawing tool and suite. |
| `TOILE-UI-120` | `ambre-spec-toile-groups.md` | `shown` | a group paints no fill, border or title | PowerPoint, Figma and Miro groups draw nothing of their own. |
| `TOILE-IO-016` | `ambre-spec-toile-import-export.md` | `shown` | Figma auto-layout frame lands as a plain frame | Toile's auto-layout is frozen with no solver caller (TOILE-FEAT-029), so only resolved positions draw. |
| `TOILE-IO-130` | `ambre-spec-toile-media.md` | `default` | WebP picture stored on the board as PNG | The PowerPoint export embeds PNG parts alone (TOILE-IO-111, TOILE-IO-129), so a stored PNG leaves with no further conversion. |
| `TOILE-IO-131` | `ambre-spec-toile-media.md` | `default` | dropped picture lands at drop point at native size | PowerPoint, Google Slides, Miro and FigJam all place a dropped picture where it is dropped, at its own pixel size. |
| `TOILE-UI-123` | `ambre-spec-toile-menus.md` | `shown` | five zoom actions homed in the status bar | Word, Excel and PowerPoint all place the zoom control at the end of the status bar. |
| `TOILE-UI-364` | `ambre-spec-toile-menus.md` | `shown` | cut, copy and paste homed in the context menu | Every major suite, Office, Google, LibreOffice, Miro, offers cut, copy and paste in its right-click menu. |
| `TOILE-UI-126` | `ambre-spec-toile-menus.md` | `shown` | locked selection omits entries that move or remove it | Consistency with TOILE-UI-047, justified: an entry that cannot apply to a locked element is left out like any other. |
| `TOILE-UI-417` | `ambre-spec-toile-menus.md` | `shown` | set link and remove link homed in the context panel | Consistency with TOILE-UI-125, justified by the panel study: a command acting on the selection homes in the context panel. |
| `TOILE-UI-418` | `ambre-spec-toile-menus.md` | `shown` | save to an .ambre file homed in the Ambre menu | Every suite files Save in its File menu; the Ambre menu is the file menu here (CHROME-154). |
| `TOILE-UI-127` | `ambre-spec-toile-menus.md` | `shown` | right-click outside the selection collapses it to the hit | PowerPoint, Google Slides, Figma and Miro all select the element right-clicked when it was not selected. |
| `TOILE-UI-128` | `ambre-spec-toile-menus.md` | `shown` | right-click on nothing clears the selection, even inside its box | Consistency with TOILE-UI-233: a click that hits nothing clears the selection, as every major editor does. |
| `TOILE-UI-422` | `ambre-spec-toile-menus.md` | `chord` | context-menu key and Shift+F10 open the context menu | Shift+F10 and the menu key are the platform context-menu keys on Windows and Linux, which every major suite honours. |
| `TOILE-UI-140` | `ambre-spec-toile-menus.md` | `default` | duplicate offsets the copy from its source | PowerPoint, Keynote, Google Slides and Miro all offset a duplicate so it does not hide under its source. |
| `TOILE-UI-150` | `ambre-spec-toile-menus.md` | `order` | overlapping frames: entries target the front-most containing frame | Consistency with TOILE-UI-223: the front-most element is the one a pick resolves, so the front-most frame is the one meant. |
| `TOILE-IO-040` | `ambre-spec-toile-pdf-export.md` | `order` | PDF pages follow the deck playback order | The deck order is the presentation the user built; PowerPoint and Keynote print slides in show order. |
| `TOILE-IO-047` | `ambre-spec-toile-pdf-export.md` | `shown` | PDF page drops the board grid | Consistency with TOILE-UI-083: presentation mode drops the grid, and a page is a slide as the audience sees it. |
| `TOILE-IO-202` | `ambre-spec-toile-pptx-export.md` | `default` | shape label exported centred; medium weight leaves as regular | A run holds bold or regular alone; CSS font matching also falls back from weight 500 to 400 first. |
| `TOILE-IO-118` | `ambre-spec-toile-pptx-export.md` | `order` | PowerPoint slides follow the deck play order | Consistency with TOILE-IO-040: the deck order is the presentation the user built. |
| `TOILE-IO-121` | `ambre-spec-toile-pptx-export.md` | `default` | empty deck exports as one slide framing the whole board | Consistency with TOILE-IO-043, justified in ambre-spec-toile-pdf-export.md section 5: a user with no deck still wants a file. |
| `TOILE-IO-147` | `ambre-spec-toile-pptx-import.md` | `order` | imported slides append at the end of the deck, file order | Appending is the one placement that leaves the existing slides in place, which TOILE-IO-171 requires. |
| `TOILE-IO-165` | `ambre-spec-toile-pptx-import.md` | `default` | imported deck lands at the drop point | Consistency with TOILE-IO-023, the shared import placement: a dropped file lands where it was dropped. |
| `TOILE-UI-014` | `ambre-spec-toile-presence.md` | `shown` | peer painted in the same colour across applications | Consistency with PRESENCE-005 and PRESENCE-006: one collaborator is one colour everywhere, so a person is recognised by colour. |
| `TOILE-UI-216` | `ambre-spec-toile-presence.md` | `shown` | peer pointer painted as an arrow with a name chip | Miro, FigJam and Figma all paint a collaborator pointer as an arrow with a coloured name chip. |
| `TOILE-UI-077` | `ambre-spec-toile-presence.md` | `shown` | laser trail fades out once the peer stops | PowerPoint, Miro and FigJam laser pointers all leave a trail that fades out behind the pointer. |
| `TOILE-UI-076` | `ambre-spec-toile-presence.md` | `label` | peer label is display name then member handle | Consistency with PRESENCE-017, the suite rule for naming a peer. |
| `TOILE-UI-368` | `ambre-spec-toile-presentation.md` | `label` | untitled frame named by its rank in the deck panel | PowerPoint, Keynote and Google Slides all identify an untitled slide by its number. |
| `TOILE-UI-086` | `ambre-spec-toile-presentation.md` | `shown` | presenter panel shows rank, deck length and notes | PowerPoint, Keynote and Google Slides presenter views all show slide N of M and the speaker notes. |
| `TOILE-UI-083` | `ambre-spec-toile-presentation.md` | `shown` | presentation mode hides every editing surface | PowerPoint, Keynote and Google Slides all hide the editing chrome during a slide show. |
| `TOILE-UI-085` | `ambre-spec-toile-presentation.md` | `shown` | element the next slide drops fades out over the transition | PowerPoint Morph and Keynote Magic Move both fade out an object the next slide does not hold. |
| `TOILE-UI-438` | `ambre-spec-toile-presentation.md` | `shown` | status bar offers no start of the presentation | Each command has one home region (CHROME-154 model), and TOILE-UI-436 homes the start in the Ambre menu. |
| `TOILE-FEAT-082` | `ambre-spec-toile-presentation.md` | `shown` | manual slide move clears follow | A viewer who navigates took control; staying in follow would snap them back on the next broadcast. |
| `TOILE-FEAT-084` | `ambre-spec-toile-presentation.md` | `shown` | starting to follow snaps to the presenter slide at once | Follow means seeing the presenter slide; waiting for the next broadcast shows a stale slide for no reason. |
| `TOILE-FEAT-004` | `ambre-spec-toile-presentation.md` | `shown` | transition tweens shared elements, fades the others | PowerPoint Morph and Keynote Magic Move both tween shared objects and fade those on one slide alone. |
| `TOILE-UI-087` | `ambre-spec-toile-presentation.md` | `default` | Start presentation begins on the first slide | PowerPoint, Keynote and Google Slides all start a show from the beginning on their main start command. |
| `TOILE-UI-437` | `ambre-spec-toile-presentation.md` | `chord` | F5 starts the presentation | F5 starts the slide show in PowerPoint and LibreOffice Impress. |
| `TOILE-FEAT-094` | `ambre-spec-toile-presentation.md` | `shown` | leaving presentation mode stops the broadcast | A viewer who left the presentation has no slide to share, so the broadcast would name a stale slide. |
| `TOILE-FEAT-100` | `ambre-spec-toile-reactions.md` | `shown` | a vote replaces the voter emoji on that target | Consistency with TOILE-FEAT-061: one entry per person and target keeps a count a count of people. |
| `TOILE-UI-081` | `ambre-spec-toile-reactions.md` | `shown` | one reaction gesture applies to every selected element | Consistency with CHROME-173 and every context-menu entry: an entry acts on the whole selection as one undo item. |
| `TOILE-UI-223` | `ambre-spec-toile-selection.md` | `order` | front-most element under the point is picked | Every major editor, PowerPoint, Figma, Miro, picks the topmost object under the pointer. |
| `TOILE-UI-225` | `ambre-spec-toile-selection.md` | `threshold` | hairline pickable at every zoom by a screen-space radius | Every vector editor uses a screen-space hit tolerance so a thin line stays clickable at any zoom. |
| `TOILE-UI-226` | `ambre-spec-toile-selection.md` | `shown` | whole edge of the selection box grabbable | PowerPoint, Figma and Miro all resize a box from its sides as well as its corners. |
| `TOILE-UI-227` | `ambre-spec-toile-selection.md` | `shown` | handles answer hover only for a single selection | Consistency with TOILE-UI-230: a multi-selection wears no resize handle, so no handle may answer. |
| `TOILE-UI-034` | `ambre-spec-toile-selection.md` | `shown` | selection box and handles follow a single element rotation | PowerPoint, Keynote, Figma and Miro all rotate the selection box with a single rotated object. |
| `TOILE-UI-231` | `ambre-spec-toile-selection.md` | `shown` | locked element wears no selection box | Consistency with TOILE-UI-006, justified: a locked element is not picked, so nothing about it reads as selected. |
| `TOILE-UI-233` | `ambre-spec-toile-selection.md` | `shown` | click on empty board clears the selection | Every major editor clears the selection when a click lands on empty canvas. |
| `TOILE-UI-237` | `ambre-spec-toile-selection.md` | `shown` | marquee judges a rotated element by its visible shape | A user aims at what is drawn; judging by an invisible upright box selects what the user did not cover. |
| `TOILE-UI-238` | `ambre-spec-toile-selection.md` | `shown` | marquee skips locked elements and group nodes | Consistency with TOILE-UI-006 and TOILE-UI-224, justified in section 4: a marquee picks what a click picks. |
| `TOILE-UI-033` | `ambre-spec-toile-selection.md` | `chord` | Ctrl+A selects the whole board, off-screen included | Ctrl+A selects all in every major suite, and all means the document, not the part on screen. |
| `TOILE-UI-241` | `ambre-spec-toile-selection.md` | `shown` | select-all skips locked elements and group nodes | Consistency with TOILE-UI-006 and TOILE-UI-224, justified: select-all picks what a click can pick. |
| `TOILE-UI-192` | `ambre-spec-toile-text-editing.md` | `threshold` | editor caret blinks on a one-second cycle | Matches the platform caret rate, about 530 ms on and 530 ms off on Windows and in browsers. |
| `TOILE-UI-061` | `ambre-spec-toile-text-editing.md` | `chord` | double-click on a body opens its editor | PowerPoint, Keynote, Miro and FigJam all enter a shape text on double-click. |
| `TOILE-UI-444` | `ambre-spec-toile-text-editing.md` | `chord` | double-click inside an unentered group enters the group first | Consistency with TOILE-UI-032, justified in selection section 4: a double-click peels one group level. |
| `TOILE-UI-206` | `ambre-spec-toile-text-editing.md` | `shown` | leaving the editor keeps the element selected | PowerPoint, Keynote and Miro keep the text box selected after leaving its text. |
| `TOILE-UI-210` | `ambre-spec-toile-text-editing.md` | `shown` | panning the element off screen keeps the editor open | Scrolling is not leaving: Word, PowerPoint and Miro keep the caret when the view scrolls away. |
| `TOILE-UI-039` | `ambre-spec-toile-tools.md` | `shown` | canvas cursor shows what the armed tool will do | Every major drawing tool changes the cursor per tool: crosshair to create, hand to pan, arrow to select. |
| `TOILE-UI-245` | `ambre-spec-toile-tools.md` | `shown` | cursor follows the hovered handle, tilted with the element | The resize cursor names the axis the handle drags along, as in PowerPoint and Figma. |
| `TOILE-UI-246` | `ambre-spec-toile-tools.md` | `shown` | one cursor for the whole drag | PowerPoint, Figma and Miro keep the gesture cursor until release, wherever the pointer wanders. |
| `TOILE-UI-410` | `ambre-spec-toile-tools.md` | `order` | note swatches distinct and opaque, the default colour first | Listing the default first lets the swatch row show what a plain click places; distinct opaque colours are the point of a swatch. |
| `TOILE-UI-407` | `ambre-spec-toile-tools.md` | `shown` | resizing holds the opposite corner fixed | Every major editor holds the corner opposite the dragged handle fixed during a resize. |
| `TOILE-UI-041` | `ambre-spec-toile-tools.md` | `chord` | holding Space pans in any tool | Photoshop, Illustrator, Figma and Miro all pan with Space held. |
| `TOILE-UI-009` | `ambre-spec-toile-tools.md` | `chord` | Escape cancels an in-flight gesture | Escape cancels an in-flight drag in every major editor and in the platform conventions. |
| `TOILE-UI-058` | `ambre-spec-toile-vector-paths.md` | `chord` | a node dragged out makes a curved segment | Illustrator, Inkscape, Figma and PowerPoint curve tools all curve a segment when the node is dragged out. |
| `TOILE-UI-102` | `ambre-spec-toile-vector-paths.md` | `chord` | a node clicked without drag makes a straight segment | Illustrator, Inkscape and Figma pen tools all draw a straight segment on a plain click. |
| `TOILE-UI-010` | `ambre-spec-toile-viewport.md` | `shown` | grid step adapts so its spacing stays legible at every zoom | A fixed step merges into a grey wash zoomed out; Miro and FigJam adapt their grid to the zoom. |
| `TOILE-UI-280` | `ambre-spec-toile-viewport.md` | `size` | grid dot keeps its screen size at every zoom | A dot that scaled with the board would vanish zoomed out and blot zoomed in; Miro and FigJam dots keep their size. |
| `TOILE-UI-421` | `ambre-spec-toile-viewport.md` | `threshold` | snap moves a point to the nearest grid multiple per axis | Nearest-multiple rounding per axis is what every snap-to-grid in PowerPoint, Visio and Figma does. |
| `TOILE-UI-380` | `ambre-spec-toile-viewport.md` | `shown` | gesture held past the canvas edge auto-pans toward it | Every infinite-canvas tool, Miro, Figma, PowerPoint, scrolls toward the edge a drag is held past. |
| `TOILE-UI-284` | `ambre-spec-toile-viewport.md` | `shown` | zoom about a point keeps the world point under it | Zoom about the cursor is what Miro, Figma, Maps and every canvas tool do. |
| `TOILE-UI-286` | `ambre-spec-toile-viewport.md` | `shown` | zoom without a cursor scales about the screen centre | With no cursor the centre is the only anchor that keeps what the user looks at on screen. |
| `TOILE-UI-360` | `ambre-spec-toile-viewport.md` | `shown` | returning to 100 percent keeps the view centre | Consistency with TOILE-UI-286: a zoom with no cursor scales about the screen centre. |
| `TOILE-UI-028` | `ambre-spec-toile-viewport.md` | `chord` | Ctrl with the wheel and pinch zoom in every mode | Ctrl with the wheel and a pinch zoom in every browser, Miro, Figma and the Office suite. |
| `TOILE-UI-004` | `ambre-spec-toile-viewport.md` | `shown` | fit centres the target on the tighter axis with padding | Fitting the tighter axis is the only fit that shows all the target; every Fit command pads the edge. |
| `TOILE-UI-297` | `ambre-spec-toile-viewport.md` | `shown` | canvas resize keeps the centre and the zoom | The camera is the world point under the screen centre, so keeping it is keeping the camera: a model constraint. |
| `TOILE-125` | `ambre-spec-toile-z-order.md` | `order` | bring forward and send backward move one step in the order | PowerPoint, Keynote, LibreOffice and Google Slides all move an object one layer on Bring Forward and Send Backward. |
| `PROSE-UI-237` | `ambre-spec-prose-clipboard.md` | `chord` | context-menu key and Shift+F10 open the page menu | Shift+F10 and the menu key open the context menu in Windows, Office, Docs and LibreOffice, and in WAI-ARIA practice |
| `PROSE-FEAT-317` | `ambre-spec-prose-images.md` | `shown` | picture wider than the text drawn at text width, ratio kept | Word, Google Docs and LibreOffice all scale an inline picture down to the text column and keep its ratio |
| `PROSE-UI-146` | `ambre-spec-prose-images.md` | `shown` | unresolved picture shows a neutral placeholder with its alt text | a browser shows a missing image as its alt text in its box, and WCAG 1.1.1 makes the alt text its stand-in |
| `PROSE-UI-241` | `ambre-spec-prose-images.md` | `shown` | selected picture wears an outline and eight handles | Word, Docs, LibreOffice and PowerPoint draw a selected picture with an outline, four corner and four side handles |
| `PROSE-UI-242` | `ambre-spec-prose-images.md` | `chord` | corner handle drag resizes with the aspect locked | Word, Google Docs and PowerPoint keep the ratio on a corner drag and free it on a side drag |
| `PROSE-UI-243` | `ambre-spec-prose-images.md` | `chord` | side handle drag changes that side alone | Word, Google Docs and PowerPoint move one side on a side drag, the ratio free; consistent with PROSE-UI-242 |
| `PROSE-UI-296` | `ambre-spec-prose-page-rendering.md` | `size` | 100 % zoom draws the page at printed size, 96 DPI | CSS fixes 96 px to the inch, and Word, Docs and LibreOffice draw a page at its printed size at 100 % |
| `PROSE-013` | `ambre-spec-prose-pagination.md` | `shown` | a heading never splits across pages | Word heading styles keep their lines together and with the next paragraph; a split heading strands its first line |
| `PROSE-014` | `ambre-spec-prose-pagination.md` | `shown` | a picture never splits across pages | Word, Docs and LibreOffice move an inline picture whole to the next page; none slices it at a break |
| `PROSE-015` | `ambre-spec-prose-pagination.md` | `shown` | footnote on the page of its reference line | a footnote is set at the foot of the page that cites it in Word, LibreOffice and the Chicago Manual of Style |
| `PROSE-072` | `ambre-spec-prose-pagination.md` | `threshold` | at least two lines left at the foot of a page | Word widow and orphan control and the LibreOffice default both keep two lines on each side of a page break |
| `PROSE-073` | `ambre-spec-prose-pagination.md` | `threshold` | at least two lines carried to the next page | Word widow and orphan control and the LibreOffice default both keep two lines on each side of a page break |
| `PROSE-IO-130` | `ambre-spec-prose-pdf-export.md` | `order` | PDF language list: the document language, then English, French | the document language is the likeliest pick, and English and French are the two locales Ambre ships |
| `PROSE-UI-346` | `ambre-spec-prose-ruler.md` | `shown` | a phone shows no ruler | Word, Google Docs and Pages show no ruler on a phone: the screen has no room for indent handles |
| `PROSE-UI-155` | `ambre-spec-prose-selection.md` | `chord` | double press selects the word | double click selects a word and triple click a paragraph in Word, Docs, LibreOffice and every OS text field |
| `PROSE-UI-171` | `ambre-spec-prose-selection.md` | `chord` | triple press selects the paragraph | double click selects a word and triple click a paragraph in Word, Docs, LibreOffice and every OS text field |
| `PROSE-UI-158` | `ambre-spec-prose-selection.md` | `shown` | caret leaving the window scrolls the least distance back | Word, Docs and OS text fields scroll the least distance that reveals the caret; centring would jump the page |
| `PROSE-UI-168` | `ambre-spec-prose-selection.md` | `shown` | select all keeps the scroll position | Ctrl+A in Word, Docs and LibreOffice selects the whole document without moving the view |
| `PROSE-UI-247` | `ambre-spec-prose-spell-check.md` | `shown` | misspelled word drawn with a wavy error-colour underline | Word, Docs, LibreOffice and every OS spell checker draw a red wavy underline under a misspelled word |
| `PROSE-UI-181` | `ambre-spec-prose-tables.md` | `shown` | unbordered cell drawn with the theme hairline | Word Table Grid and Docs draw a new table with thin borders, and LibreOffice shows boundaries, so the grid stays visible |
| `PROSE-UI-300` | `ambre-spec-prose-toolbar.md` | `shown` | an unnamed font, size or spacing reads as the document value | consistent with the ruler (ambre-spec-prose-ruler.md section 5): show effective values, since a blank or Default tells the author nothing |
| `PROSE-UI-053` | `ambre-spec-prose-toolbar.md` | `shown` | format bar appears only over a non-empty selection | the Word mini toolbar, Notion and Medium raise their bar over a selection alone, never at a bare caret |
| `PROSE-UI-267` | `ambre-spec-prose-toolbar.md` | `threshold` | indent step moves a block 36 pt of left indent | Word and Google Docs step a paragraph indent by half an inch, 36 pt |
| `PROSE-UI-333` | `ambre-spec-prose-toolbar.md` | `shown` | on a phone a selection raises no context panel | the phone keyboard takes the lower half of the screen; a panel beside it leaves no room for the text |
| `PROSE-UI-337` | `ambre-spec-prose-toolbar.md` | `shown` | text bar rests on the top edge of the keyboard | iOS and Android editors such as Word, Docs and Notes put their formatting bar on the keyboard top edge |
| `PROSE-UI-339` | `ambre-spec-prose-toolbar.md` | `shown` | phone format bar over a selection shows no control | the keyboard text bar of PROSE-UI-334 carries the same controls; a second bar would duplicate them over the system menu |
| `PROSE-UI-343` | `ambre-spec-prose-toolbar.md` | `shown` | Aa opens the panel as a sheet and hides the keyboard | Google Docs and Word on a phone open their format sheet from an A button in place of the keyboard |
| `PROSE-UI-329` | `ambre-spec-prose-track-changes.md` | `label` | mode chip reads Editing or Suggesting | Google Docs, whose chord PROSE-UI-332 already follows, names its two modes Editing and Suggesting |
| `PROSE-UI-045` | `ambre-spec-prose-undo.md` | `shown` | undo and redo place the caret at the edit | Word, Docs and LibreOffice put the caret where an undo or a redo acted, so the author sees what changed |
| `PROSE-UI-250` | `ambre-spec-prose-viewport.md` | `chord` | zoom keys step through presets or return to 100 % | every browser binds Ctrl with plus, minus and 0 to zoom in, out and to 100 %; the page keeps that meaning |
| `PROSE-FEAT-312` | `ambre-spec-prose-word-count.md` | `label` | each figure labelled, thousands grouped by three digits | grouping by three digits is the CLDR number format of English and French; the order follows PROSE-FEAT-040 |
| `MURMURE-130` | `ambre-spec-murmure-attachments.md` | `shown` | animated GIF stays still under reduced motion | WCAG 2.2 SC 2.2.2 and 2.3.3: motion the user asked to stop must not play. |
| `MURMURE-860` | `ambre-spec-murmure-attachments.md` | `shown` | a reply shows its files as a message does | Consistency with MURMURE-806 and MURMURE-420: a thread draws through the list of a channel, so files draw alike. |
| `MURMURE-607` | `ambre-spec-murmure-calls.md` | `order` | device panel lists the default microphone first | Meet, Teams and Zoom all list the system default device first: the device a call opens with no choice. |
| `MURMURE-599` | `ambre-spec-murmure-calls.md` | `shown` | call button in the header of a channel or direct message | Slack, Teams and Discord all put the call button in the header of a channel or a direct message. |
| `MURMURE-651` | `ambre-spec-murmure-calls.md` | `shown` | tile shows the camera else initials, name below | Meet, Teams, Zoom and Discord all draw the camera, else the initials, with the member's name on the tile. |
| `MURMURE-694` | `ambre-spec-murmure-calls.md` | `shown` | call stays a band after the member shrank it during a share | The member chose the band for this share; widening again would override that choice until a new share starts. |
| `MURMURE-707` | `ambre-spec-murmure-calls.md` | `shown` | an edit or a scroll stops following the presenter | Figma and Miro follow modes stop when the follower pans or edits; staying would undo the follower's own move. |
| `MURMURE-810` | `ambre-spec-murmure-calls.md` | `shown` | tile without video shows initials on the member's peer colour | Consistency with PROFILE-010 and PRESENCE-006: the identity colour every face of the suite uses. |
| `MURMURE-837` | `ambre-spec-murmure-calls.md` | `shown` | tile chip keeps the name on one line, clipped | A wrapped name would grow the chip over the face; Meet, Teams and Zoom all clip a long name on one line. |
| `MURMURE-333` | `ambre-spec-murmure-channels.md` | `shown` | archived channel shows as archived, with no composer | Consistency with MURMURE-330: the relay refuses every write, so a composer could only fail. |
| `MURMURE-461` | `ambre-spec-murmure-channels.md` | `shown` | last leave keeps a public channel listed, with its history | A public channel belongs to its space, whose catalogue holds its key, so the next member to join reads its history. |
| `MURMURE-325` | `ambre-spec-murmure-channels.md` | `shown` | conversion warns every member, naming space and history choice | Members wrote for a few readers; a change that widens the audience must tell them before it applies. |
| `MURMURE-329` | `ambre-spec-murmure-channels.md` | `default` | converting member becomes the owner of the channel | A direct message has no owner (MURMURE-252) and a private channel needs one; the member who acts takes it. |
| `MURMURE-570` | `ambre-spec-murmure-composer.md` | `shown` | quote and list lines hang past their margin mark | A hanging indent is how every editor, Prose included, draws a wrapped quote or list item. |
| `MURMURE-195` | `ambre-spec-murmure-composer.md` | `shown` | a draft is kept per channel | Slack, Teams and Discord all keep an unsent draft per conversation while the user moves away. |
| `MURMURE-525` | `ambre-spec-murmure-composer.md` | `shown` | a thread's draft is kept apart from its channel's | Consistency with MURMURE-195: a thread has its own composer, so its own draft, as in Slack. |
| `MURMURE-431` | `ambre-spec-murmure-composer.md` | `chord` | composer formatting chords are the Prose chords | Ctrl+B, Ctrl+I and the other mark chords are shared by every major suite, and Prose already binds them. |
| `MURMURE-432` | `ambre-spec-murmure-composer.md` | `shown` | selection shows the Prose format bar, Murmure marks alone | Consistency with CHROME-105: one selection bar across the suite, cut to the marks a message holds. |
| `MURMURE-787` | `ambre-spec-murmure-composer.md` | `label` | empty channel composer reads Message #name | Slack and Discord both read Message #channel in an empty composer. |
| `MURMURE-198` | `ambre-spec-murmure-composer.md` | `shown` | a marker typed inside code stays text | CommonMark and every Markdown renderer read text inside code literally. |
| `MURMURE-199` | `ambre-spec-murmure-composer.md` | `chord` | Enter sends the draft | Slack, Teams and Discord all send on Enter. |
| `MURMURE-200` | `ambre-spec-murmure-composer.md` | `chord` | Shift+Enter inserts a line break | Slack, Teams and Discord all insert a line break on Shift+Enter. |
| `MURMURE-523` | `ambre-spec-murmure-composer.md` | `chord` | Enter in a thread composer sends the reply | Consistency with MURMURE-199; Slack and Teams send a thread reply on Enter. |
| `MURMURE-531` | `ambre-spec-murmure-composer.md` | `default` | also-send box unchecks after each send | Slack resets the box after each reply; a sticky box would copy every later reply into the channel unasked. |
| `MURMURE-800` | `ambre-spec-murmure-composer.md` | `label` | empty thread composer reads Reply... | Slack and Teams both read Reply in an empty thread composer. |
| `MURMURE-137` | `ambre-spec-murmure-emoji.md` | `shown` | Unicode emoji drawn in colour | Slack, Teams and Discord all draw emoji in colour; a monochrome glyph reads as a different symbol. |
| `MURMURE-363` | `ambre-spec-murmure-forums.md` | `order` | forum lists posts by last activity | Discord forums and Discourse both sort posts by latest activity by default, which surfaces live discussions. |
| `MURMURE-367` | `ambre-spec-murmure-import.md` | `shown` | imported message shows original author, time and an imported mark | Readers need the original author; the mark says the importer signed it, as MURMURE-366 records. |
| `MURMURE-368` | `ambre-spec-murmure-import.md` | `default` | an import creates private channels | The archive's intended audience is unknown; a private channel keeps it to the importer until they invite. |
| `MURMURE-176` | `ambre-spec-murmure-keyboard.md` | `order` | next-unread jump walks channels in sidebar order | The sidebar is the order the user sees; Slack's Alt+Shift+Down walks unread channels the same way. |
| `MURMURE-522` | `ambre-spec-murmure-keyboard.md` | `chord` | Escape in the message list marks the channel read | Slack and Discord both mark the current channel read on Escape. |
| `MURMURE-528` | `ambre-spec-murmure-keyboard.md` | `chord` | Escape in a thread's list closes the thread | Escape closes a side panel or a dialog in every major suite and chat client. |
| `MURMURE-159` | `ambre-spec-murmure-layout.md` | `shown` | between widths, an open thread replaces the list | Consistency with MURMURE-382 and the adaptive layout: no split view under the desktop width. |
| `MURMURE-165` | `ambre-spec-murmure-layout.md` | `shown` | a channel with activity shows a mark and its count | Slack, Teams and Discord all mark a channel with unread activity in the sidebar. |
| `MURMURE-777` | `ambre-spec-murmure-layout.md` | `label` | header names the channel after a hash, in bold | Slack and Discord both name a channel after a hash in its header. |
| `MURMURE-778` | `ambre-spec-murmure-layout.md` | `shown` | header shows the topic after the name, muted | Slack and Discord both show the channel topic beside its name in the header. |
| `MURMURE-786` | `ambre-spec-murmure-layout.md` | `shown` | no back control in the header over phone width | Over the phone width the sidebar sits beside the channel, so nothing lies behind it to go back to. |
| `MURMURE-492` | `ambre-spec-murmure-layout.md` | `label` | unnamed direct message shows its other members' names | Slack, Teams and Discord all name an unnamed group conversation by its members. |
| `MURMURE-168` | `ambre-spec-murmure-layout.md` | `shown` | back from a thread lands on its root | Back returns the user to where they left: the root they opened the thread from. |
| `MURMURE-752` | `ambre-spec-murmure-layout.md` | `label` | header names Murmure after the Ambre mark | Every application of the suite names itself after the Ambre mark in the shared header (ambre-spec-shell.md section 2). |
| `MURMURE-754` | `ambre-spec-murmure-layout.md` | `shown` | space mark: initials on its colour | Slack and Discord both mark a workspace with no icon by its initials on a colour. |
| `MURMURE-840` | `ambre-spec-murmure-layout.md` | `shown` | switcher row shows focus by its ground, no outline | Consistency with the header menus of the shell (CHROME-026); a visible ground meets WCAG 2.2 SC 2.4.7. |
| `MURMURE-759` | `ambre-spec-murmure-layout.md` | `shown` | hash for public, lock for private, avatar for direct message | Slack and Discord both mark a public channel with a hash, a private one with a lock, a DM with an avatar. |
| `MURMURE-760` | `ambre-spec-murmure-layout.md` | `shown` | a channel with activity shows its name in bold | Slack, Teams and Discord all set the name of an unread channel in bold. |
| `MURMURE-441` | `ambre-spec-murmure-members.md` | `shown` | member list shows display name and avatar | Slack, Teams and Discord all show each member by name and avatar. |
| `MURMURE-452` | `ambre-spec-murmure-members.md` | `order` | palette lists members after channels | Consistency with MURMURE-172: channels come first in the palette, the frequent jump (keyboard section 5). |
| `MURMURE-455` | `ambre-spec-murmure-members.md` | `shown` | choosing a member opens the direct message with them | Slack, Teams and Discord all open a direct message from a member pick. |
| `MURMURE-233` | `ambre-spec-murmure-mentions.md` | `shown` | @channel counts as a mention for every member | Slack, Teams and Discord all notify every member on a channel-wide mention. |
| `MURMURE-552` | `ambre-spec-murmure-mentions.md` | `shown` | a pick writes the name, then a space | Slack, Teams and Discord all insert the name then a space, so typing goes on. |
| `MURMURE-553` | `ambre-spec-murmure-mentions.md` | `shown` | an edit that cuts a mention's name drops the mention | A cut name no longer names the user; a mark kept over it would notify under a false name. |
| `MURMURE-554` | `ambre-spec-murmure-mentions.md` | `chord` | Up/Down move, Enter or Tab picks, Escape closes the @ list | Every autocomplete list of Slack, Teams, Discord and the major suites binds these keys. |
| `MURMURE-557` | `ambre-spec-murmure-mentions.md` | `label` | @channel question names how many members it notifies | Slack's warning names the count too; the count is the cost the user weighs. |
| `MURMURE-182` | `ambre-spec-murmure-message-list.md` | `order` | messages oldest at the top, newest at the bottom | Every chat product orders a conversation this way. |
| `MURMURE-184` | `ambre-spec-murmure-message-list.md` | `shown` | a separator marks the first unread message | Slack and Discord both mark the first unread message with a line. |
| `MURMURE-186` | `ambre-spec-murmure-message-list.md` | `shown` | an edited message shows it was edited | Slack, Teams and Discord all mark an edited message. |
| `MURMURE-418` | `ambre-spec-murmure-message-list.md` | `shown` | message time in the reader's language and time zone | A time read in another zone misleads; every chat product shows the reader's local time. |
| `MURMURE-189` | `ambre-spec-murmure-message-list.md` | `shown` | new message scrolls in when the reader is at the bottom | Slack, Teams and Discord all follow new messages at the bottom and hold still once the reader scrolls up. |
| `MURMURE-190` | `ambre-spec-murmure-message-list.md` | `shown` | new message leaves the list still when reading higher up | Slack, Teams and Discord all follow new messages at the bottom and hold still once the reader scrolls up. |
| `MURMURE-205` | `ambre-spec-murmure-message-list.md` | `chord` | Up and Down move the focus between messages | The WAI-ARIA list pattern moves focus with the arrow keys; Slack and Discord bind the same. |
| `MURMURE-422` | `ambre-spec-murmure-message-list.md` | `chord` | right-click opens the message actions | Slack, Teams and Discord all open a message menu on right-click. |
| `MURMURE-423` | `ambre-spec-murmure-message-list.md` | `chord` | long press opens the message actions on touch | Every touch platform and chat client opens a context menu on a long press. |
| `MURMURE-511` | `ambre-spec-murmure-message-list.md` | `chord` | ContextMenu key or Shift+F10 opens the message actions | The context menu keys of Windows and Linux, and of the WAI-ARIA practices. |
| `MURMURE-425` | `ambre-spec-murmure-message-list.md` | `chord` | mouse drag selects text across messages | Drag to select text is a platform convention every client keeps. |
| `MURMURE-504` | `ambre-spec-murmure-message-list.md` | `chord` | Page Up and Page Down move one viewport | Page Up and Page Down move one viewport in every scrolling list. |
| `MURMURE-505` | `ambre-spec-murmure-message-list.md` | `chord` | End brings the list back to the latest message | End goes to the end of a list by convention; Slack and Discord offer the same jump. |
| `MURMURE-748` | `ambre-spec-murmure-message-list.md` | `shown` | group head shows author initials on the peer colour | Consistency with PROFILE-010 identity colours; Slack, Teams and Discord all put the avatar left of the header. |
| `MURMURE-749` | `ambre-spec-murmure-message-list.md` | `shown` | day divider names today, yesterday or the date | Slack, Teams and Discord all divide days with today, yesterday and a date. |
| `MURMURE-750` | `ambre-spec-murmure-message-list.md` | `label` | unread separator reads New in the mention ink | Slack and Discord both label the unread line New in red. |
| `MURMURE-743` | `ambre-spec-murmure-message-list.md` | `shown` | a mention shows as a chip in the mention ink | Slack, Teams and Discord all draw a mention as a highlighted chip. |
| `MURMURE-744` | `ambre-spec-murmure-message-list.md` | `shown` | inline code in mono on a framed chip | Every Markdown renderer, Slack and Discord included, draws inline code in mono on a tinted ground. |
| `MURMURE-090` | `ambre-spec-murmure-messages.md` | `shown` | deleting a root keeps its thread | Replies belong to their authors, and only an author deletes a message (MURMURE-085). |
| `MURMURE-309` | `ambre-spec-murmure-moderation.md` | `label` | a removed message reads removed by a moderator | Readers must tell a moderator's removal from an author's own delete, or the author reads as having retracted. |
| `MURMURE-146` | `ambre-spec-murmure-notifications.md` | `shown` | no notification for the channel being read | Slack, Teams and Discord all hold notifications for the conversation on screen. |
| `MURMURE-507` | `ambre-spec-murmure-notifications.md` | `shown` | a notification click opens the channel at its message | Slack, Teams and Discord all open the message a notification names. |
| `MURMURE-345` | `ambre-spec-murmure-pins.md` | `order` | pinned list newest first | Slack and Discord both list pins newest first, the likeliest to matter now. |
| `MURMURE-478` | `ambre-spec-murmure-search.md` | `shown` | search folds accents and combining marks | Slack, Google and every web search match a word typed without its accents. |
| `MURMURE-275` | `ambre-spec-murmure-sidebar.md` | `shown` | a muted channel shows no unread count | Slack and Discord both drop the unread count of a muted channel; that is what mute asks for. |
| `MURMURE-281` | `ambre-spec-murmure-sidebar.md` | `shown` | a mention in a hidden channel shows it again | Consistency with mute keeping the mentions (sidebar section 5): a question put to the user must reach them. |
| `MURMURE-720` | `ambre-spec-murmure-sidebar.md` | `chord` | press on a group head folds it, again unfolds | Slack and Discord both fold a sidebar section by a press on its head. |
| `MURMURE-302` | `ambre-spec-murmure-spaces.md` | `label` | retention stated as a range | A segment expires whole, so the true bound is the duration plus one segment span (constraint of the model). |
| `MURMURE-774` | `ambre-spec-murmure-spaces.md` | `shown` | phone create-or-join screen takes the whole view | Consistency with MURMURE-160: a phone shows one view at a time (layout section 5). |
| `MURMURE-765` | `ambre-spec-murmure-spaces.md` | `default` | new space initials follow its name until typed | Slack and Discord both derive a workspace's initials from its name until the user sets their own. |
| `MURMURE-532` | `ambre-spec-murmure-threads.md` | `label` | channel copy of a reply says it was sent in a thread | Slack marks such a copy as a thread reply; the reader needs the way back to its context. |
| `MURMURE-533` | `ambre-spec-murmure-threads.md` | `shown` | reply on a channel copy opens its thread at the root | The copy belongs to a thread; a second thread on it would split one discussion (research section 4 row 3). |
| `MURMURE-291` | `ambre-spec-murmure-threads.md` | `default` | writing the root, replying or a mention follows a thread | Slack, Teams and Zulip all follow a conversation for its author, each replier and each member mentioned. |
| `MURMURE-497` | `ambre-spec-murmure-threads.md` | `shown` | showing the last reply marks the thread read | Consistency with MURMURE-115: showing a channel's latest message marks it read. |
| `MURMURE-517` | `ambre-spec-murmure-typing-presence.md` | `shown` | channel region names the members typing | Slack, Teams and Discord all name who is typing under the conversation. |
| `MURMURE-537` | `ambre-spec-murmure-typing-presence.md` | `shown` | thread region names only those typing in that thread | Consistency with MURMURE-517: a typing name belongs to the conversation it is typed in. |
| `MURMURE-864` | `ambre-spec-murmure-unread.md` | `shown` | thread replies leave the channel's activity mark alone | Slack keeps thread replies out of the channel's unread; the Threads view collects them (research section 4 row 5). |
| `MURMURE-115` | `ambre-spec-murmure-unread.md` | `shown` | showing the latest message marks the channel read | Slack, Teams and Discord all mark a channel read once its latest message shows. |
| `MURMURE-119` | `ambre-spec-murmure-unread.md` | `shown` | sidebar shows an activity mark before any count | The relay reads no content, so a count waits for a decrypted summary (constraint of the model). |

## 7. THE ROWS JUSTIFIED

Each row cites, in its statement or its sources, what says why.

| Row | Document | Kind | Choice | The source that gives the reason |
| :--- | :--- | :--- | :--- | :--- |
| `CHROME-148` | `ambre-spec-shell.md` | `shown` | each command has one home region | ambre-spec-shell.md section 2 region table and section 4 one map |
| `CHROME-149` | `ambre-spec-shell.md` | `shown` | status bar never holds a command that writes | ambre-spec-shell.md section 4 margins in the status bar rejected |
| `CHROME-150` | `ambre-spec-shell.md` | `shown` | context bar holds only commands homed in the panel | ambre-context-panel-study.md section 7 verdict on CHROME-208 |
| `CHROME-151` | `ambre-spec-shell.md` | `shown` | context bar holds no clipboard command | ambre-spec-shell.md section 2 the clipboard lives in the context menu |
| `CHROME-152` | `ambre-spec-shell.md` | `shown` | creation bar holds every insert and pointer tool, nothing else | ambre-spec-shell.md section 2 region table (what I can add) |
| `CHROME-153` | `ambre-spec-shell.md` | `shown` | creation bar same place and shape in three applications | ambre-spec-shell.md section 4 one map for three applications |
| `CHROME-154` | `ambre-spec-shell.md` | `shown` | file commands home in the Ambre menu | ambre-spec-shell.md section 4 hamburger button rejected |
| `CHROME-155` | `ambre-spec-shell.md` | `order` | way home is the first Ambre menu entry | owner ruling 2026-12-01, ambre-spec-shell.md section 2 the Ambre menu |
| `CHROME-156` | `ambre-spec-shell.md` | `shown` | account commands home in the avatar menu | ambre-spec-shell.md section 4 hamburger button rejected |
| `CHROME-159` | `ambre-spec-shell.md` | `shown` | no docked toolbar | ambre-spec-shell.md section 4 |
| `CHROME-160` | `ambre-spec-shell.md` | `shown` | no bar of drop-down menus | ambre-spec-shell.md section 4 |
| `CHROME-161` | `ambre-spec-shell.md` | `shown` | no button that opens a list of every command | ambre-spec-shell.md section 4 |
| `CHROME-163` | `ambre-spec-shell.md` | `shown` | nothing in focus shows page or board in the panel | ambre-context-panel-study.md sections 6.1 and 6.3 |
| `CHROME-166` | `ambre-spec-shell.md` | `shown` | on a phone one panel carries every formatting command | ambre-context-panel-study.md section 7 verdict |
| `CHROME-477` | `ambre-spec-shell.md` | `shown` | phone shows no range bar or selection bar | ambre-spec-shell.md section 2 the phone sheets (the quick sheet carries their entries) |
| `CHROME-490` | `ambre-spec-shell.md` | `shown` | phone context bar on the bottom edge under the selection | CHROME-168 (clear of the system menu), ambre-spec-shell.md section 2 placement table |
| `CHROME-296` | `ambre-spec-shell.md` | `order` | Ambre menu nine entries in mockup order | owner ruling 2026-12-01, ambre-spec-shell.md section 2 the Ambre menu |
| `CHROME-297` | `ambre-spec-shell.md` | `order` | phone Ambre menu shows Search for a command before shortcuts | owner ruling 2026-12-01, ambre-spec-shell.md section 2 the Ambre menu |
| `CHROME-386` | `ambre-spec-shell.md` | `order` | separator after the three mockup formats in Export | owner ruling 2026-12-03, ambre-spec-shell.md section 2 the Ambre menu |
| `CHROME-307` | `ambre-spec-shell.md` | `shown` | Ambre menu holds no other entry | owner rulings 2026-12-01 and 2026-12-03, ambre-spec-shell.md section 2 |
| `CHROME-369` | `ambre-spec-shell.md` | `shown` | Print runs the first printer row of Export | ambre-spec-shell.md section 2 (a canvas page is no document the browser can print) |
| `CHROME-370` | `ambre-spec-shell.md` | `shown` | Rename edits the header name, its text selected | ambre-spec-shell.md section 2 (the menu adds no second field) |
| `CHROME-484` | `ambre-spec-shell.md` | `shown` | space line between address and Settings | ambre-spec-shell.md section 2 (the cap counts the bytes of an account) |
| `CHROME-178` | `ambre-spec-shell.md` | `shown` | cut, copy and paste home in the context menu | ambre-spec-shell.md section 2 the clipboard lives in the context menu |
| `CHROME-182` | `ambre-spec-shell.md` | `shown` | context menu holds only clipboard and panel commands | ambre-context-panel-study.md section 3.2 (NN/g contextual menus) and section 7 |
| `CHROME-287` | `ambre-spec-shell.md` | `shown` | Prose creation bar marks text as current mode | ambre-spec-shell.md section 2 (Prose writes text as its one mode) |
| `CHROME-293` | `ambre-spec-shell.md` | `shown` | Trame creation bar marks no mode | ambre-spec-shell.md section 2 (Trame has no mode) |
| `CHROME-190` | `ambre-spec-shell.md` | `shown` | one panel frame: header naming the selection, folding sections | ambre-spec-shell.md section 4 one map; ambre-context-panel-study.md section 1 rule 4 |
| `CHROME-208` | `ambre-spec-shell.md` | `shown` | each context bar entry is a panel control | ambre-context-panel-study.md section 7 verdict |
| `CHROME-209` | `ambre-spec-shell.md` | `shown` | each context menu entry is a panel control, Trame sorts excepted | ambre-context-panel-study.md section 7 verdict; ambre-spec-shell.md section 2 the property model |
| `CHROME-219` | `ambre-spec-shell.md` | `shown` | no native list or range in the panel | ambre-spec-shell.md section 4 native select rejected |
| `CHROME-220` | `ambre-spec-shell.md` | `size` | icon controls draw one glyph size in one box size | ambre-spec-shell.md section 4 (two controls in one row read as two toolkits) |
| `CHROME-236` | `ambre-spec-shell.md` | `size` | font list draws the shared list trigger | ambre-spec-shell.md section 4 shared primitives |
| `CHROME-225` | `ambre-spec-shell.md` | `shown` | Trame print section folded: papers, orientations, margins | ambre-context-panel-study.md sections 6.2 and 6.6 |
| `CHROME-226` | `ambre-spec-shell.md` | `shown` | Trame freeze as two lists, one per axis | ambre-context-panel-study.md section 6.6 (freeze rule 3) |
| `CHROME-233` | `ambre-spec-shell.md` | `label` | orientation drawn as two distinct glyphs | ambre-context-panel-study.md section 6.6 (orientation, rule 1) |
| `CHROME-234` | `ambre-spec-shell.md` | `shown` | format bar glyph controls are icon buttons with tooltips | ambre-context-panel-study.md section 6.6 rule 1 |
| `CHROME-185` | `ambre-spec-shell.md` | `shown` | icon-only control shows a tooltip with name and chord | ambre-context-panel-study.md section 3.2 (Harris, NN/g icon usability) |
| `CHROME-239` | `ambre-spec-shell.md` | `shown` | header search field opens the command palette | ambre-spec-shell.md section 2 (no second search engine) |
| `CHROME-242` | `ambre-spec-shell.md` | `shown` | panel header holds the collapse button alone | owner ruling 2026-12-01, ambre-spec-shell.md section 4 |
| `CHROME-397` | `ambre-spec-shell.md` | `shown` | Murmure shows sync state only while down or resyncing | ambre-spec-shell.md section 2 (a sent message already says so) |
| `CHROME-479` | `ambre-spec-shell.md` | `shown` | retention date chip after the sync state | ambre-spec-shell.md section 2 (a fact the relay holds, as the sync state) |
| `CHROME-480` | `ambre-spec-shell.md` | `threshold` | countdown in the accent inside the warning window | ambre-spec-budgets.md section 8 warning window |
| `CHROME-481` | `ambre-spec-shell.md` | `shown` | phone shows the deletion date in the document sheet | ambre-spec-shell.md section 2 (a phone has no room in the header) |
| `CHROME-398` | `ambre-spec-shell.md` | `shown` | Prose icon alone only for a convention in context | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 |
| `CHROME-441` | `ambre-spec-shell.md` | `shown` | Trame icon alone only for a convention in context | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 |
| `CHROME-442` | `ambre-spec-shell.md` | `shown` | Toile icon alone only for a convention in context | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 |
| `CHROME-399` | `ambre-spec-shell.md` | `shown` | Trame visual choices as a previewing list | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 |
| `CHROME-464` | `ambre-spec-shell.md` | `shown` | Toile visual choices as a previewing list | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 |
| `CHROME-400` | `ambre-spec-shell.md` | `shown` | Prose named concepts as a text list | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 |
| `CHROME-443` | `ambre-spec-shell.md` | `shown` | Trame named concepts as a text list | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 |
| `CHROME-444` | `ambre-spec-shell.md` | `shown` | Toile named concepts as a text list | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 |
| `CHROME-401` | `ambre-spec-shell.md` | `shown` | Prose direction actions as text actions with icon | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 amendment of rule 4 |
| `CHROME-445` | `ambre-spec-shell.md` | `shown` | Trame direction actions as text actions with icon | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 amendment of rule 4 |
| `CHROME-446` | `ambre-spec-shell.md` | `shown` | Toile direction actions as text actions with icon | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 amendment of rule 4 |
| `CHROME-402` | `ambre-spec-shell.md` | `shown` | Prose lone action icon alone only when universal | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 lone action clause |
| `CHROME-447` | `ambre-spec-shell.md` | `shown` | Trame lone action icon alone only when universal | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 lone action clause |
| `CHROME-448` | `ambre-spec-shell.md` | `shown` | Toile lone action icon alone only when universal | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 lone action clause |
| `CHROME-403` | `ambre-spec-shell.md` | `size` | Trame action row fits one line in the longest locale | ambre-context-panel-study.md section 6.6 rule of the longest locale |
| `CHROME-404` | `ambre-spec-shell.md` | `shown` | object named once in a caption above the row | ambre-context-panel-study.md section 6.6 rule of the longest locale |
| `CHROME-405` | `ambre-spec-shell.md` | `size` | text action takes the icon button look | ambre-context-panel-study.md section 6.6 one button system |
| `CHROME-406` | `ambre-spec-shell.md` | `size` | text action shows 16 px icon then label | ambre-context-panel-study.md section 6.6 one button system |
| `CHROME-407` | `ambre-spec-shell.md` | `size` | action button width fits its content | ambre-context-panel-study.md section 6.6 one button system |
| `CHROME-408` | `ambre-spec-shell.md` | `size` | action buttons wrap left-aligned, 6 px gap | ambre-context-panel-study.md section 6.6 one button system |
| `CHROME-409` | `ambre-spec-shell.md` | `shown` | action button shows no chord on its face | ambre-context-panel-study.md section 6.6 one button system |
| `CHROME-410` | `ambre-spec-shell.md` | `size` | phone action button at least 44 px high | ambre-context-panel-study.md section 6.6 one button system; WCAG 2.2 SC 2.5.5 |
| `CHROME-411` | `ambre-spec-shell.md` | `label` | Prose command shows one icon in panel, bar and menu | ambre-context-panel-study.md section 6.6 amendment of rule 4 |
| `CHROME-449` | `ambre-spec-shell.md` | `label` | Trame command shows one icon in panel, bar and menu | ambre-context-panel-study.md section 6.6 amendment of rule 4 |
| `CHROME-450` | `ambre-spec-shell.md` | `label` | Toile command shows one icon in panel, bar and menu | ambre-context-panel-study.md section 6.6 amendment of rule 4 |
| `CHROME-374` | `ambre-spec-shell.md` | `order` | collaborator initials in the order of their names | ambre-spec-shell.md section 2 (the stack does not move when a session reopens) |
| `CHROME-247` | `ambre-spec-shell.md` | `shown` | Toile lone shape shows place, size, rotation as fields | ambre-context-panel-study.md sections 6.3 and 6.6 (number fields) |
| `CHROME-249` | `ambre-spec-shell.md` | `shown` | Trame sort and filter as text actions with icon | ambre-context-panel-study.md section 6.6 (sort and filter, rule 4) |
| `CHROME-250` | `ambre-spec-shell.md` | `shown` | Toile arrange section starts folded | ambre-context-panel-study.md section 6.3 |
| `CHROME-251` | `ambre-spec-shell.md` | `shown` | Toile empty selection lists frames with counts | ambre-context-panel-study.md section 6.3 (Frames, open, last) |
| `CHROME-252` | `ambre-spec-shell.md` | `shown` | Toile fill swatches inline, bar opens the full picker | ambre-context-panel-study.md section 6.6 (fill, rule 2) |
| `CHROME-436` | `ambre-spec-shell.md` | `order` | Trame sections Number, Cell, Rows and columns, Sort and filter, Sheet, Print | ambre-context-panel-study.md sections 5 and 6.2 |
| `CHROME-315` | `ambre-spec-shell.md` | `label` | Trame lone cell head names the active sheet | ambre-context-panel-study.md section 6.5 (CHROME-315, CHROME-316) |
| `CHROME-437` | `ambre-spec-shell.md` | `label` | Trame lone cell title reads Cell and its reference | ambre-context-panel-study.md section 6.5 (the header names the cell and the sheet) |
| `CHROME-316` | `ambre-spec-shell.md` | `label` | Trame lone cell subtitle reads sheet and its name | ambre-context-panel-study.md section 6.5 |
| `CHROME-319` | `ambre-spec-shell.md` | `shown` | Trame Number and Cell open over a lone cell | ambre-context-panel-study.md sections 6.2 and 7 question 1 |
| `CHROME-320` | `ambre-spec-shell.md` | `shown` | either freeze none unfreezes both axes | ambre-spec-shell.md CHROME-320 statement (the sheet holds one unfreeze command) |
| `CHROME-321` | `ambre-spec-shell.md` | `order` | Trame Cell: font, style, fill, borders, alignment | ambre-context-panel-study.md section 6.2 (Cell section reason) |
| `CHROME-322` | `ambre-spec-shell.md` | `shown` | Trame vertical alignment and wrap row after alignment | ambre-context-panel-study.md section 6.2; the panel is their one home |
| `CHROME-323` | `ambre-spec-shell.md` | `shown` | Trame fill shows common colours then the picker | ambre-context-panel-study.md section 6.6 (fill, rules 2 and 1) |
| `CHROME-324` | `ambre-spec-shell.md` | `shown` | Trame merge last row of Cell as a split icon button | ambre-context-panel-study.md sections 5, 6.2 and 6.6 (Excel files merge by the alignment) |
| `CHROME-325` | `ambre-spec-shell.md` | `shown` | Trame shows no tab colour, locale or calculation mode | CHROME-325 statement: the sheet stores none of them; ambre-spec-locale.md section 6 |
| `CHROME-328` | `ambre-spec-shell.md` | `shown` | Trame decimals step with fewer and more buttons | CHROME-328 statement (a cell style carries a step, no count); study section 6.6 |
| `CHROME-329` | `ambre-spec-shell.md` | `shown` | Trame borders open the borders picker | CHROME-329 statement (three chips leave out borders); study section 6.6 |
| `CHROME-330` | `ambre-spec-shell.md` | `shown` | Trame horizontal alignment as one exclusive bar | CHROME-330 statement; ambre-context-panel-study.md section 6.6 rule 1 |
| `CHROME-331` | `ambre-spec-shell.md` | `shown` | Trame style row adds underline, strikethrough, text colour | CHROME-331 statement (the panel is their one home); study section 6.2 |
| `CHROME-412` | `ambre-spec-shell.md` | `shown` | Trame Rows and columns, Sort and filter, Sheet start folded | ambre-context-panel-study.md section 6.2 |
| `CHROME-413` | `ambre-spec-shell.md` | `shown` | Trame panel has no actions section | ambre-context-panel-study.md section 6.5 (CHROME-324: Merge joins Cell) |
| `CHROME-414` | `ambre-spec-shell.md` | `shown` | Trame format row: currency, percent, decimals, grouping icons | ambre-context-panel-study.md section 6.6 (the Sheets pattern, ruling) |
| `CHROME-415` | `ambre-spec-shell.md` | `shown` | Trame number section ends on a text list of formats | ambre-context-panel-study.md section 6.6 |
| `CHROME-416` | `ambre-spec-shell.md` | `shown` | Trame borders icon opens a grid of eight | ambre-context-panel-study.md section 6.6 (borders, ruling) |
| `CHROME-417` | `ambre-spec-shell.md` | `order` | Trame borders row ends on colour then style | ambre-context-panel-study.md section 6.6 (borders, ruling) |
| `CHROME-418` | `ambre-spec-shell.md` | `shown` | Trame wrap: overflow, wrap, clip with previews | ambre-context-panel-study.md section 6.6 (text wrapping, ruling) |
| `CHROME-419` | `ambre-spec-shell.md` | `shown` | merge menu offers merge horizontally and vertically | ambre-context-panel-study.md section 6.6 (merge, rule 4) |
| `CHROME-440` | `ambre-spec-shell.md` | `shown` | merge menu offers unmerge | ambre-context-panel-study.md section 6.6 (merge, rule 4) |
| `CHROME-420` | `ambre-spec-shell.md` | `shown` | Trame Row group then Column group with captions | ambre-context-panel-study.md section 6.6 rule of the longest locale |
| `CHROME-421` | `ambre-spec-shell.md` | `shown` | Row: Above, Below, trash; Column: Left, Right, trash | ambre-context-panel-study.md section 6.6 rule of the longest locale |
| `CHROME-422` | `ambre-spec-shell.md` | `label` | trash tooltips read Delete row and Delete column | ambre-context-panel-study.md section 6.6 rule of the longest locale table |
| `CHROME-424` | `ambre-spec-shell.md` | `shown` | Trame range: two sorts, multi-column sort, filter, clearing | CHROME-424 statement (the column menu reaches it; CHROME-209); study section 6.2 |
| `CHROME-425` | `ambre-spec-shell.md` | `order` | Trame Sheet: name then the two freeze lists | ambre-context-panel-study.md section 6.2 (Sheet section) |
| `CHROME-332` | `ambre-spec-shell.md` | `order` | Toile empty selection: Board over nothing selected, board, frames | ambre-context-panel-study.md section 6.3 (fixed height before the list) |
| `CHROME-334` | `ambre-spec-shell.md` | `shown` | Toile board: background swatches, grid dots and unit, snap On or Off | ambre-context-panel-study.md section 6.6 (board background, grid, snap) |
| `CHROME-335` | `ambre-spec-shell.md` | `order` | Toile Appearance: fill swatches, stroke row, corners | ambre-context-panel-study.md section 6.3 (fill first, corners last) |
| `CHROME-337` | `ambre-spec-shell.md` | `shown` | Toile Arrange reaches duplicate, delete, stacking, lock, group | ambre-context-panel-study.md section 6.3 |
| `CHROME-438` | `ambre-spec-shell.md` | `order` | Toile Arrange opens on four stacking icons | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 |
| `CHROME-500` | `ambre-spec-shell.md` | `shown` | Toile opacity is a number field in percent | ambre-context-panel-study.md section 6.6 (number fields) |
| `CHROME-339` | `ambre-spec-shell.md` | `shown` | Toile panel shows text colour, style toggles, opacity | ambre-spec-shell.md section 2 Toile differences table (no other control writes them) |
| `CHROME-340` | `ambre-spec-shell.md` | `order` | Toile text section ends on the row that opens the text | ambre-spec-shell.md section 2 Toile differences table |
| `CHROME-341` | `ambre-spec-shell.md` | `shown` | Toile Arrange lists what the context menu adds | ambre-spec-shell.md section 2 Toile differences table (CHROME-209) |
| `CHROME-342` | `ambre-spec-shell.md` | `shown` | Toile stroke row shows colour, not dash style | ambre-spec-shell.md section 2 Toile differences table (no dash style stored) |
| `CHROME-343` | `ambre-spec-shell.md` | `shown` | Toile text section has no vertical alignment | ambre-spec-shell.md section 2 Toile differences table (none stored) |
| `CHROME-344` | `ambre-spec-shell.md` | `shown` | Toile Group shows for two elements or more | ambre-spec-shell.md section 2 Toile differences table (one shape forms no group) |
| `CHROME-426` | `ambre-spec-shell.md` | `shown` | Toile Lock and Delete as two icons after stacking | owner ruling 2026-12-03, ambre-context-panel-study.md section 6.6 lone action clause |
| `CHROME-427` | `ambre-spec-shell.md` | `order` | Toile Arrange ends on Duplicate then Group as text | ambre-context-panel-study.md section 6.6 (duplicate, group) |
| `CHROME-428` | `ambre-spec-shell.md` | `order` | Toile shape: Appearance, Text, Arrange, Position | ambre-context-panel-study.md sections 5 and 6.3 |
| `CHROME-429` | `ambre-spec-shell.md` | `shown` | Toile Position starts folded | ambre-context-panel-study.md sections 5 and 6.3 |
| `CHROME-430` | `ambre-spec-shell.md` | `order` | Toile Align section after Text for two elements | ambre-context-panel-study.md sections 5 and 6.3 |
| `CHROME-431` | `ambre-spec-shell.md` | `shown` | Toile Align as bars of icons | ambre-context-panel-study.md section 6.6 (align, distribute, rule 1) |
| `CHROME-434` | `ambre-spec-shell.md` | `shown` | Toile grid row is a previewing list | ambre-context-panel-study.md section 6.6 (board grid, rule 2) |
| `CHROME-353` | `ambre-spec-shell.md` | `shown` | context menu row: icon, name, first chord | ambre-context-panel-study.md section 6.6 amendment of rule 4 (Sheets, Office, Fluent menus) |
| `CHROME-354` | `ambre-spec-shell.md` | `shown` | phone context menu rows show no chord | ambre-spec-shell.md section 2 (a phone has no keyboard) |
| `CHROME-195` | `ambre-spec-shell.md` | `shown` | panel collapse held per application | ambre-spec-shell.md section 2 (a writer folds it in Prose, keeps it in Trame); study section 7 question 4 |
| `CHROME-196` | `ambre-spec-shell.md` | `default` | panel opens as the user last left it | ambre-context-panel-study.md section 7 question 4 (users prefer what they adapt) |
| `CHROME-235` | `ambre-spec-shell.md` | `default` | a section folds on first showing, a user unfold holds | ambre-context-panel-study.md section 1 rules 4 and 5, section 7 question 4 |
| `TRAME-UI-070` | `ambre-spec-trame-autofill.md` | `default` | fill from equal merged blocks proceeds block by block | autofill section 5; cell-merges section 5 |
| `TRAME-UI-091` | `ambre-spec-trame-cell-editing.md` | `shown` | name box names the range, formula bar shows the anchor | audits/mockup-comparison-2026-12-02.md section 9 ruling 12 (2026-12-03) |
| `TRAME-027` | `ambre-spec-trame-cell-merges.md` | `default` | merge keeps the text of covered cells | cell-merges section 5 (data stays the user's, masked never deleted) |
| `TRAME-140` | `ambre-spec-trame-cell-merges.md` | `default` | fill from a merged block tiles blocks of the same size | cell-merges section 5 (a per-cell fill produces blocks the user did not ask for) |
| `TRAME-141` | `ambre-spec-trame-cell-merges.md` | `default` | numeric series progresses once per block | cell-merges section 4 (Excel behaviour) and autofill section 5 (a block is one value) |
| `TRAME-UI-116` | `ambre-spec-trame-cell-merges.md` | `shown` | fill drag preview snaps to whole blocks | cell-merges section 5; autofill section 5 |
| `TRAME-320` | `ambre-spec-trame-cell-merges.md` | `default` | merge across or down refused whole on a non-empty covered cell | cell-merges section 5 (refusal rather than dropping values); TRAME-019 |
| `TRAME-UI-095` | `ambre-spec-trame-cell-rendering.md` | `shown` | unwrapped text spills over empty neighbours only | cell-rendering section 4 (every spreadsheet spills labels) |
| `TRAME-UI-177` | `ambre-spec-trame-cell-rendering.md` | `size` | cell font size read in points | statement (one size draws at one height in Trame and Prose) |
| `TRAME-259` | `ambre-spec-trame-cell-styles.md` | `threshold` | cell font size capped at 409 points | statement (the spreadsheet cap, Excel maximum); CANVAS-088 |
| `TRAME-097` | `ambre-spec-trame-cell-styles.md` | `shown` | context panel reports the style of the active cell | cell-styles section 5 (toolbar reflects the active cell, as Excel and Sheets do) |
| `TRAME-260` | `ambre-spec-trame-cell-styles.md` | `threshold` | font size outside 1 to 409 pt refused | TRAME-259; Excel accepts 1 to 409 pt |
| `TRAME-UI-064` | `ambre-spec-trame-clipboard.md` | `default` | cut clears its source only once the paste lands | clipboard section 5 (a cut never pasted must not destroy data) |
| `TRAME-UI-088` | `ambre-spec-trame-context-menu.md` | `shown` | right-click inside the selection keeps it | context-menu section 4 |
| `TRAME-UI-188` | `ambre-spec-trame-context-menu.md` | `chord` | menu key and Shift+F10 open the context menu | context-menu section 4; CHROME-027; Shift+F10 is the platform convention |
| `TRAME-UI-189` | `ambre-spec-trame-context-menu.md` | `shown` | keyboard menu opens beside the selected range | context-menu section 4 (pointer may sit far from the cell); CHROME-357 |
| `TRAME-UI-078` | `ambre-spec-trame-find-replace.md` | `default` | find matches a plain cell on its displayed value | find-replace section 5 |
| `TRAME-UI-079` | `ambre-spec-trame-find-replace.md` | `default` | formula source searched only when the user asks | find-replace section 5 |
| `TRAME-UI-028` | `ambre-spec-trame-grid-viewport.md` | `shown` | band entering by a scroll painted blank, not pending | grid-viewport section 4 |
| `TRAME-UI-026` | `ambre-spec-trame-grid-viewport.md` | `threshold` | a single wheel notch starts no momentum coast | grid-viewport section 4 |
| `TRAME-UI-029` | `ambre-spec-trame-grid-viewport.md` | `shown` | frozen pane stored in the document, shared | grid-viewport section 4 (Excel and ODF store the pane with the sheet) |
| `TRAME-UI-047` | `ambre-spec-trame-headers.md` | `shown` | whole-axis selection drawn opaque in the strip | headers section 4 |
| `TRAME-IO-005` | `ambre-spec-trame-import-export.md` | `default` | CSV export writes evaluated values | import-export section 5 |
| `TRAME-IO-082` | `ambre-spec-trame-import-export.md` | `shown` | untouched default sheet left out of the export | import-export section 5 |
| `TRAME-110` | `ambre-spec-trame-number-formats.md` | `default` | currency and date follow the document locale | ambre-spec-locale.md section 5 |
| `TRAME-329` | `ambre-spec-trame-number-formats.md` | `default` | grouped number uses the group mark of the reader forms | number-formats section 4; LOCALE-015 |
| `TRAME-332` | `ambre-spec-trame-number-formats.md` | `default` | decimal step on General turns the cell to Number | number-formats section 2 and section 4 (Excel and LibreOffice do the same) |
| `TRAME-IO-023` | `ambre-spec-trame-pdf-export.md` | `shown` | PDF cuts wide text as on screen, with an ellipsis | pdf-export section 5 (the page must match the screen) |
| `TRAME-UI-040` | `ambre-spec-trame-resize.md` | `size` | stored size independent of the viewer zoom | resize section 5 (zoom is a local reading preference) |
| `TRAME-UI-131` | `ambre-spec-trame-selection.md` | `shown` | lone selected cell shows no range fill | selection section 5 (Excel does the same) |
| `TRAME-UI-030` | `ambre-spec-trame-selection.md` | `shown` | extending keeps the active cell on the anchor | audits/mockup-comparison-2026-12-02.md section 9 ruling 12 (2026-12-03) |
| `TRAME-FEAT-003` | `ambre-spec-trame-shared-filter.md` | `default` | hidden row still counts in every formula | shared-filter section 5; formula-engine section 5 |
| `TRAME-FEAT-027` | `ambre-spec-trame-shared-filter.md` | `shown` | filter buttons on the first row only while a filter exists | shared-filter section 5 |
| `TRAME-FEAT-029` | `ambre-spec-trame-shared-filter.md` | `default` | status totals match a formula, hidden rows included | status-bar section 2 and section 4 |
| `TRAME-FEAT-007` | `ambre-spec-trame-shared-filter.md` | `default` | a filter is undoable like any change | shared-filter section 5 (rejects the Google Sheets exception) |
| `TRAME-FEAT-026` | `ambre-spec-trame-shared-filter.md` | `shown` | value list holds each distinct visible value once | shared-filter section 5 (the list shows what the view holds) |
| `TRAME-235` | `ambre-spec-trame-sheets.md` | `label` | refused stored sheet name shown as Sheet and its position | sheets section 5 |
| `TRAME-111` | `ambre-spec-trame-sort.md` | `order` | mixed types order by a fixed type rank | sort section 5 |
| `TRAME-112` | `ambre-spec-trame-sort.md` | `order` | descending sort reverses the whole comparison, blanks first | sort section 5 (Excel rule weighed) |
| `TRAME-114` | `ambre-spec-trame-sort.md` | `default` | sort orders hidden rows with the visible ones | sort section 5 (Excel rule weighed) |
| `TRAME-183` | `ambre-spec-trame-sort.md` | `shown` | sort leaves active cell and selection in place | sort section 5 (Excel and Sheets do the same) |
| `TRAME-UI-107` | `ambre-spec-trame-status-bar.md` | `shown` | numeric aggregates shown only when a number is selected | status-bar section 4 (a zero sum reads as a fact) |
| `TRAME-UI-108` | `ambre-spec-trame-status-bar.md` | `shown` | one selected cell shows no aggregate | status-bar section 3 (the cell already shows its value) |
| `TRAME-UI-110` | `ambre-spec-trame-status-bar.md` | `default` | hidden rows count in the aggregates | status-bar section 4 |
| `TRAME-UI-135` | `ambre-spec-trame-status-bar.md` | `label` | aggregate shows no decimals when whole, two otherwise | status-bar section 3 (a stable width as the selection changes) |
| `TRAME-151` | `ambre-spec-trame-undo.md` | `chord` | Ctrl+Y redoes | statement (the binding users of other spreadsheets reach for) |
| `TOILE-UI-262` | `ambre-spec-toile-board-rendering.md` | `default` | note body ink chosen for contrast with the card | WCAG 2.2 SC 1.4.3; board-rendering section 3 |
| `TOILE-UI-013` | `ambre-spec-toile-board-rendering.md` | `shown` | unresolved image paints a placeholder | board-rendering section 4 rejected alternatives |
| `TOILE-UI-267` | `ambre-spec-toile-board-rendering.md` | `shown` | presentation drops the board grid | statement: the audience sees the slide, not the board |
| `TOILE-UI-268` | `ambre-spec-toile-board-rendering.md` | `shown` | only a single selection carries resize handles | TOILE-UI-230: a multi-selection has no shared angle (selection section 5) |
| `TOILE-UI-357` | `ambre-spec-toile-board-rendering.md` | `shown` | current find match stands out from the rest | TOILE-UI-112 statement: the user stepping a list sees where they are |
| `TOILE-134` | `ambre-spec-toile-clipboard.md` | `shown` | an arrow is copied only with both of its ends | clipboard section 5 rejected alternatives |
| `TOILE-UI-307` | `ambre-spec-toile-comments.md` | `shown` | dropping a comment opens its composer | statement: the user types where they clicked |
| `TOILE-FEAT-074` | `ambre-spec-toile-comments.md` | `shown` | resolving keeps the messages readable | comments section 5 and statement: a settled point stays readable |
| `TOILE-UI-346` | `ambre-spec-toile-connectors.md` | `shown` | arrow caption painted over a plate | statement: stays readable where it crosses the line |
| `TOILE-UI-351` | `ambre-spec-toile-connectors.md` | `shown` | selected arrow traced with end handles, no box | statement: a box says nothing about which end a drag moves |
| `TOILE-UI-212` | `ambre-spec-toile-connectors.md` | `default` | arrow end anchors on the side nearest the pointer | statement: the arrow leaves where the user aimed it |
| `TOILE-UI-214` | `ambre-spec-toile-connectors.md` | `shown` | no arrow from an element to itself | statement and connectors section 4: an arrow to itself is not a diagram |
| `TOILE-UI-359` | `ambre-spec-toile-connectors.md` | `order` | a click on an element never takes the arrow under it | statement: what the user sees on top is what the click takes |
| `TOILE-UI-374` | `ambre-spec-toile-connectors.md` | `shown` | only delete and z-order act on a selected arrow | connectors section 6: an arrow has no box (TOILE-UI-354) |
| `TOILE-UI-354` | `ambre-spec-toile-connectors.md` | `shown` | arrow selection excludes elements, marquee and clipboard | statement and connectors section 6: an arrow has no box |
| `TOILE-199` | `ambre-spec-toile-elements.md` | `shown` | deleting a group deletes its members | groups section 5 rejected alternatives |
| `TOILE-234` | `ambre-spec-toile-elements.md` | `shown` | locked element takes no part in an alignment | elements section 5 rejected alternatives |
| `TOILE-277` | `ambre-spec-toile-elements.md` | `default` | alignment reference is the selection union box | elements section 4: the selection as a whole never moves |
| `TOILE-279` | `ambre-spec-toile-elements.md` | `default` | distribution equalizes gaps, extremes pinned | elements section 5 rejected alternatives (even gaps vs even centres) |
| `TOILE-UI-091` | `ambre-spec-toile-embeds.md` | `chord` | a click enters an embed, a drag moves it | embeds section 5 rejected alternatives (focusing on the press) |
| `TOILE-UI-324` | `ambre-spec-toile-embeds.md` | `threshold` | press released past the click slop moves the embed | embeds section 5 rejected alternatives (only the release tells click from drag) |
| `TOILE-UI-112` | `ambre-spec-toile-find.md` | `shown` | current find match outlined differently | statement: a user stepping a long list sees where they are |
| `TOILE-079` | `ambre-spec-toile-find.md` | `order` | find hits step in paint order | find section 5 rejected alternatives |
| `TOILE-253` | `ambre-spec-toile-frames.md` | `shown` | frame title above its box; unnamed frame shows a placeholder | statement and frames section 4: nothing inside is covered; something to double-click |
| `TOILE-255` | `ambre-spec-toile-frames.md` | `shown` | presentation does not paint frame titles | statement: a slide shows content, not structure |
| `TOILE-254` | `ambre-spec-toile-frames.md` | `chord` | press on a frame title selects the frame | frames section 4: grab a frame without clicking through its content |
| `TOILE-161` | `ambre-spec-toile-groups.md` | `shown` | deleting a group deletes its members | groups section 5 rejected alternatives |
| `TOILE-UI-406` | `ambre-spec-toile-links.md` | `shown` | link badge always painted when a link exists | links section 4: nobody follows a link nobody can see |
| `TOILE-112` | `ambre-spec-toile-links.md` | `chord` | following a link needs a modified click, the glyph or presentation | links section 4: a link never blocks editing |
| `TOILE-IO-051` | `ambre-spec-toile-media.md` | `shown` | placeholder box for a picture with no pixels, never a hole | ambre-spec-toile-media.md section 5 |
| `TOILE-IO-035` | `ambre-spec-toile-media.md` | `shown` | picture shows its inline thumbnail while the full blob loads | ambre-spec-toile-media.md section 5 |
| `TOILE-UI-124` | `ambre-spec-toile-menus.md` | `shown` | undo and redo homed in the Ambre menu | ambre-spec-toile-menus.md section 4 |
| `TOILE-UI-125` | `ambre-spec-toile-menus.md` | `shown` | group, z-order and lock homed in the context panel | ambre-context-panel-study.md section 6.3 |
| `TOILE-UI-355` | `ambre-spec-toile-menus.md` | `shown` | six alignments and two distributions homed in the context panel | ambre-context-panel-study.md section 6.3 |
| `TOILE-UI-047` | `ambre-spec-toile-menus.md` | `shown` | context menu omits entries that do not apply | ambre-spec-toile-menus.md section 4 |
| `TOILE-UI-048` | `ambre-spec-toile-menus.md` | `shown` | right-click on a selected target keeps the whole selection | ambre-spec-toile-menus.md section 4 |
| `TOILE-UI-423` | `ambre-spec-toile-menus.md` | `shown` | keyboard-opened menu sits beside the selection, or board centre | ambre-spec-toile-menus.md section 4 |
| `TOILE-IO-030` | `ambre-spec-toile-pdf-export.md` | `shown` | PDF page shows its slide alone, neighbours clipped out | ambre-spec-toile-pdf-export.md section 5 |
| `TOILE-IO-039` | `ambre-spec-toile-pdf-export.md` | `shown` | PDF export writes one page per slide | ambre-spec-toile-pdf-export.md section 5 |
| `TOILE-IO-043` | `ambre-spec-toile-pdf-export.md` | `default` | empty deck exports the whole board as one page | ambre-spec-toile-pdf-export.md section 5 |
| `TOILE-IO-044` | `ambre-spec-toile-pdf-export.md` | `shown` | fallback page of an empty deck is not clipped | ambre-spec-toile-pdf-export.md section 5 |
| `TOILE-IO-198` | `ambre-spec-toile-pdf-export.md` | `label` | PDF dialog states one page per slide, asks nothing | ambre-spec-toile-pdf-export.md section 4 |
| `TOILE-IO-174` | `ambre-spec-toile-pptx-import.md` | `default` | imported table lands as one shape per cell, text editable | TOILE-IO-154 and INTEROP-003 |
| `TOILE-IO-175` | `ambre-spec-toile-pptx-import.md` | `default` | imported chart lands as editable text of its title and values | TOILE-IO-154 and INTEROP-003 |
| `TOILE-UI-219` | `ambre-spec-toile-presence.md` | `order` | presence paints above elements, below reaction badges | statement: so a chip is never hidden by a ghost |
| `TOILE-UI-377` | `ambre-spec-toile-presence.md` | `shown` | highlighter trail never becomes an element | ambre-spec-toile-presence.md section 5 |
| `TOILE-FEAT-075` | `ambre-spec-toile-presentation.md` | `shown` | playback position local to each viewer, never synced | ambre-spec-toile-presentation.md section 5 |
| `TOILE-FEAT-061` | `ambre-spec-toile-reactions.md` | `shown` | reacting again replaces the user own reaction | statement: so a count stays a count of people |
| `TOILE-UI-301` | `ambre-spec-toile-reactions.md` | `shown` | reaction picker offers four fixed emoji and a clear | ambre-spec-toile-reactions.md section 5 |
| `TOILE-UI-006` | `ambre-spec-toile-selection.md` | `shown` | locked element is not pickable | ambre-spec-toile-selection.md section 4 |
| `TOILE-UI-224` | `ambre-spec-toile-selection.md` | `shown` | group node not pickable directly, click resolves to members | ambre-spec-toile-selection.md section 4 |
| `TOILE-UI-230` | `ambre-spec-toile-selection.md` | `shown` | multi-selection wears an upright union box and no resize handle | ambre-spec-toile-selection.md section 4 |
| `TOILE-UI-391` | `ambre-spec-toile-selection.md` | `shown` | selected group wears no corner square, keeps its rotate handle | statement: box derived, cannot be stretched; panel offers no angle for a group |
| `TOILE-UI-007` | `ambre-spec-toile-selection.md` | `shown` | click resolves to the top-most enclosing group | ambre-spec-toile-selection.md section 4 |
| `TOILE-UI-232` | `ambre-spec-toile-selection.md` | `shown` | click on a selected element keeps the whole selection | statement: so a multi-selection drags as one |
| `TOILE-UI-031` | `ambre-spec-toile-selection.md` | `shown` | marquee takes covered elements, straddlers judged by centre | ambre-spec-toile-selection.md section 4 |
| `TOILE-UI-032` | `ambre-spec-toile-selection.md` | `shown` | double-click enters one group nesting level | ambre-spec-toile-selection.md section 4 |
| `TOILE-UI-053` | `ambre-spec-toile-status-bar.md` | `label` | status band reads 1 selected or 3 selected | owner ruling 2026-12-03, ambre-spec-toile-status-bar.md section 3 |
| `TOILE-UI-106` | `ambre-spec-toile-status-bar.md` | `shown` | bounds shown from one element up, corner then width by height | owner ruling 2026-12-01, ambre-spec-toile-status-bar.md section 4 |
| `TOILE-UI-107` | `ambre-spec-toile-status-bar.md` | `label` | empty selection band counts the board as 12 items | owner ruling 2026-12-03, ambre-spec-toile-status-bar.md section 4 |
| `TOILE-UI-399` | `ambre-spec-toile-styles.md` | `threshold` | text size capped at 4000 points | CANVAS-088, the PowerPoint font size cap |
| `TOILE-UI-066` | `ambre-spec-toile-styles.md` | `shown` | differing field across the selection shown as mixed | ambre-spec-toile-styles.md section 5 |
| `TOILE-UI-185` | `ambre-spec-toile-text-editing.md` | `default` | note body size tracks the card unless overridden | ambre-spec-toile-text-editing.md section 5 |
| `TOILE-UI-059` | `ambre-spec-toile-text-editing.md` | `shown` | placing a note or text opens its editor | ambre-spec-toile-text-editing.md section 5 |
| `TOILE-UI-193` | `ambre-spec-toile-text-editing.md` | `shown` | placing a note or text returns the tool to select | ambre-spec-toile-text-editing.md section 5 |
| `TOILE-UI-198` | `ambre-spec-toile-text-editing.md` | `shown` | click on the sole selected element opens its editor | ambre-spec-toile-text-editing.md section 5 |
| `TOILE-UI-060` | `ambre-spec-toile-text-editing.md` | `chord` | typing a character on one selected text element enters its editor | ambre-spec-toile-text-editing.md section 4, matches Trame cell |
| `TOILE-UI-202` | `ambre-spec-toile-text-editing.md` | `shown` | the opening character replaces the body | ambre-spec-toile-text-editing.md section 4, one gesture across the suite |
| `TOILE-UI-204` | `ambre-spec-toile-text-editing.md` | `chord` | space bar does not enter the editor | statement: space pans the board |
| `TOILE-UI-249` | `ambre-spec-toile-tools.md` | `default` | click without drag places a shape at the tool default size | ambre-spec-toile-tools.md section 4 |
| `TOILE-UI-257` | `ambre-spec-toile-tools.md` | `chord` | Escape on a creation tool re-arms Select | ambre-spec-toile-tools.md section 4 |
| `TOILE-UI-038` | `ambre-spec-toile-tools.md` | `shown` | placing a note or text returns the board to Select | ambre-spec-toile-text-editing.md section 5 |
| `TOILE-UI-259` | `ambre-spec-toile-tools.md` | `shown` | placing a note or text opens its editor | ambre-spec-toile-text-editing.md section 5 |
| `TOILE-097` | `ambre-spec-toile-undo.md` | `chord` | Ctrl+Y redoes | statement: the binding users of other applications reach for |
| `TOILE-UI-279` | `ambre-spec-toile-viewport.md` | `size` | grid step a multiple of the board unit, never finer | ambre-spec-toile-viewport.md section 4 |
| `TOILE-UI-429` | `ambre-spec-toile-viewport.md` | `shown` | board section of the panel shows snap and background | ambre-context-panel-study.md section 6.3 |
| `TOILE-UI-430` | `ambre-spec-toile-viewport.md` | `default` | board ground: theme ground by default, or one of six light tints | ambre-spec-toile-viewport.md section 4 |
| `TOILE-UI-027` | `ambre-spec-toile-viewport.md` | `shown` | automatic pointer mode classifies each wheel event | ambre-spec-toile-viewport.md section 4 |
| `TOILE-UI-288` | `ambre-spec-toile-viewport.md` | `shown` | ambiguous wheel event keeps the latched guess, trackpad first | ambre-spec-toile-viewport.md sections 3 and 4 |
| `TOILE-UI-289` | `ambre-spec-toile-viewport.md` | `shown` | trackpad wheel pans both axes as a page scrolls | statement: as a page scrolls and as Miro does |
| `TOILE-UI-428` | `ambre-spec-toile-viewport.md` | `shown` | grid toggle per user, hidden grid holds back the snap | ambre-spec-toile-viewport.md section 2 |
| `TOILE-057` | `ambre-spec-toile-z-order.md` | `order` | one paint order for elements and connectors | ambre-spec-toile-z-order.md section 5 |
| `PROSE-UI-240` | `ambre-spec-prose-clipboard.md` | `threshold` | pasted table past 64 columns lands as blocks | ambre-spec-prose-clipboard.md section 3: Word caps a table at 63 columns |
| `PROSE-UI-042` | `ambre-spec-prose-clipboard.md` | `order` | paste prefers own payload, then HTML, then plain text | ambre-spec-prose-clipboard.md section 5, rejected alternatives on plain text and the kept payload |
| `PROSE-UI-223` | `ambre-spec-prose-clipboard.md` | `default` | empty paragraph takes the first pasted block type | ambre-spec-prose-clipboard.md section 3: as Word and Google Docs do |
| `PROSE-UI-238` | `ambre-spec-prose-clipboard.md` | `shown` | keyboard page menu opens beside selection or under caret | ambre-spec-prose-clipboard.md section 5, rejected alternative: the last pointer position |
| `PROSE-FEAT-014` | `ambre-spec-prose-cross-references.md` | `shown` | reference with a gone target drawn as a broken mark | ambre-spec-prose-cross-references.md section 5, rejected alternative: resolve to a neighbour |
| `PROSE-UI-048` | `ambre-spec-prose-cross-references.md` | `shown` | labelled reference keeps its label when its target is gone | ambre-spec-prose-cross-references.md section 5, rejected alternative: broken mark for every kind |
| `PROSE-FEAT-033` | `ambre-spec-prose-find-replace.md` | `shown` | search matches body text only | ambre-spec-prose-find-replace.md section 5, rejected alternative: searching every store |
| `PROSE-FEAT-063` | `ambre-spec-prose-headers-footers.md` | `shown` | one setting for the first-page header and footer together | ambre-spec-prose-headers-footers.md section 5: the one checkbox every word processor shows |
| `PROSE-FEAT-066` | `ambre-spec-prose-headers-footers.md` | `default` | date field resolves from the last-modified stamp | ambre-spec-prose-headers-footers.md section 5, rejected alternative: the reader clock |
| `PROSE-IO-022` | `ambre-spec-prose-import-export.md` | `default` | export omits comments and suggestions unless asked | ambre-spec-prose-import-export.md section 5, rejected alternative: exporting the review always |
| `PROSE-IO-081` | `ambre-spec-prose-import-export.md` | `default` | Word export without review writes the text before the review | ambre-spec-prose-import-export.md section 5, rejected alternative: exporting the review always |
| `PROSE-FEAT-313` | `ambre-spec-prose-inline-styles.md` | `threshold` | font size capped at 1638 points | statement and CANVAS-088: 1638 pt is the word-processing cap Word sets |
| `PROSE-FEAT-136` | `ambre-spec-prose-lists.md` | `default` | list run resumed after an interruption restarts at one | ambre-spec-prose-lists.md section 5: restarting is what the popular editors do |
| `PROSE-UI-255` | `ambre-spec-prose-page-rendering.md` | `default` | page ink and paper same in both themes and in print | ambre-spec-prose-page-rendering.md section 4, rejected alternative: a dark page; WCAG AA ratio |
| `PROSE-UI-356` | `ambre-spec-prose-page-rendering.md` | `shown` | canvas that holds the page shows pages at every zoom | ambre-spec-prose-page-rendering.md section 4, rejected alternative: a flow below the phone threshold |
| `PROSE-UI-307` | `ambre-spec-prose-ruler.md` | `default` | ruler hidden by default, the choice follows the account | owner ruling 17 of 2026-12-03, mockup-comparison-2026-12-02.md section 9 (the row does not cite it) |
| `PROSE-UI-009` | `ambre-spec-prose-selection.md` | `shown` | click outside any glyph resolves to the nearest caret | ambre-spec-prose-selection.md section 5, rejected alternative: no position outside a glyph |
| `PROSE-UI-070` | `ambre-spec-prose-selection.md` | `chord` | plain press inside a link places the caret | ambre-spec-prose-selection.md section 5, rejected alternative: following on a plain click |
| `PROSE-UI-169` | `ambre-spec-prose-selection.md` | `chord` | plain press inside a link does not open it | ambre-spec-prose-selection.md section 5, rejected alternative: following on a plain click |
| `PROSE-UI-058` | `ambre-spec-prose-slash-command.md` | `shown` | slash menu opens only at the start of a block | ambre-spec-prose-slash-command.md section 5, rejected alternative: opening on any slash |
| `PROSE-FEAT-251` | `ambre-spec-prose-tables.md` | `chord` | Tab in the last cell appends a row | ambre-spec-prose-tables.md section 5: the growth gesture every word processor binds there |
| `PROSE-UI-096` | `ambre-spec-prose-toolbar.md` | `shown` | partly formatted selection reads mixed | ambre-spec-prose-toolbar.md section 5, rejected alternative: the state of the first character |
| `PROSE-UI-253` | `ambre-spec-prose-toolbar.md` | `shown` | nothing in focus: panel shows format, orientation, margins | ambre-context-panel-study.md section 6.1 |
| `PROSE-UI-291` | `ambre-spec-prose-toolbar.md` | `shown` | nothing in focus: paper list, orientation icons, margins, default styles | ambre-context-panel-study.md sections 6.1 and 6.6 |
| `PROSE-UI-330` | `ambre-spec-prose-toolbar.md` | `shown` | paragraph section: alignment, lists, steps as icons, spacing, indents | ambre-context-panel-study.md sections 6.1, 6.4 and 6.6 |
| `PROSE-UI-331` | `ambre-spec-prose-toolbar.md` | `shown` | panel opens on the paragraph style as one list in text | ambre-context-panel-study.md sections 6.1 and 6.6 rule 3 |
| `PROSE-UI-295` | `ambre-spec-prose-toolbar.md` | `shown` | panel keeps strike, code, highlight, right alignment, indent steps | CHROME-166, PROSE-UI-191, PROSE-UI-267 and PROSE-UI-259 require each control; study section 6.1 |
| `PROSE-UI-309` | `ambre-spec-prose-toolbar.md` | `shown` | a caret shows the sections of a selection of text | owner ruling of 2026-12-03, ambre-context-panel-study.md section 7, question 1 |
| `PROSE-UI-310` | `ambre-spec-prose-toolbar.md` | `shown` | caret panel ends on a folded Page section | owner ruling of 2026-12-03, ambre-context-panel-study.md section 6.1 |
| `PROSE-UI-311` | `ambre-spec-prose-toolbar.md` | `shown` | a selection of text shows no Page section | ambre-context-panel-study.md section 6.1 |
| `PROSE-UI-312` | `ambre-spec-prose-toolbar.md` | `order` | sections read Paragraph style, Text, Paragraph, Actions | ambre-context-panel-study.md sections 5 and 6.1 |
| `PROSE-UI-313` | `ambre-spec-prose-toolbar.md` | `shown` | Actions section starts folded | ambre-context-panel-study.md section 6.1: each action has a chord and a bar entry |
| `PROSE-UI-315` | `ambre-spec-prose-toolbar.md` | `shown` | size row ends on superscript and subscript as two icons | ambre-context-panel-study.md sections 6.1 and 6.6 rule 1 |
| `PROSE-UI-316` | `ambre-spec-prose-toolbar.md` | `shown` | colour row: text colour swatches, then highlight icon | ambre-context-panel-study.md section 6.6 rules 2 and 1 |
| `PROSE-UI-317` | `ambre-spec-prose-toolbar.md` | `order` | caret in a suggestion: Suggestion section first | owner ruling, ambre-context-panel-study.md section 6.1 |
| `PROSE-UI-318` | `ambre-spec-prose-toolbar.md` | `shown` | accept and reject as text actions led by their icon | ambre-context-panel-study.md section 6.6, rule 4 amendment of 2026-12-03 |
| `PROSE-UI-321` | `ambre-spec-prose-toolbar.md` | `shown` | context panel holds no suggestion-mode control | owner ruling, ambre-context-panel-study.md section 6.1: the mode leaves for the status chip |
| `PROSE-UI-103` | `ambre-spec-prose-toolbar.md` | `shown` | a mixed control applies its mark to the whole selection | ambre-spec-prose-toolbar.md section 3, three states, and section 5 rejected alternative |
| `PROSE-UI-323` | `ambre-spec-prose-toolbar.md` | `shown` | Page setup shows Page and Default styles open, opens the panel | owner ruling of 2026-12-03, ambre-context-panel-study.md section 6.1 |
| `PROSE-UI-324` | `ambre-spec-prose-toolbar.md` | `shown` | Page setup moves focus to the first page control | owner ruling of 2026-12-03, ambre-context-panel-study.md section 6.1; ambre-spec-accessibility.md |
| `PROSE-UI-325` | `ambre-spec-prose-toolbar.md` | `shown` | after Page setup, typing or Escape restores caret sections | owner ruling of 2026-12-03, ambre-context-panel-study.md section 6.1 |
| `PROSE-UI-326` | `ambre-spec-prose-toolbar.md` | `shown` | Page setup opens no dialog | ambre-context-panel-study.md section 6.1: a dialog repeats the panel, against CHROME-208 |
| `PROSE-UI-327` | `ambre-spec-prose-toolbar.md` | `shown` | click in the page margin leaves nothing in focus | owner ruling of 2026-12-03, ambre-context-panel-study.md section 7, question 1 |
| `PROSE-UI-051` | `ambre-spec-prose-track-changes.md` | `shown` | suggestions distinguishable in the text itself | ambre-spec-prose-track-changes.md section 5, rejected alternative: a gutter bar per line |
| `PROSE-UI-272` | `ambre-spec-prose-track-changes.md` | `shown` | caret in a suggestion shows its affordance with no hover | ambre-spec-prose-track-changes.md section 4: a hover is a pointer alone |
| `PROSE-UI-275` | `ambre-spec-prose-track-changes.md` | `shown` | suggestion mode shown outside the context panel | owner ruling, ambre-context-panel-study.md section 6.1 |
| `PROSE-UI-276` | `ambre-spec-prose-track-changes.md` | `chord` | suggestion mode reachable from a chord and the palette | ambre-spec-prose-track-changes.md section 4: Ctrl+Alt+Shift+Z as in Google Docs, where Ctrl+Shift+E centres |
| `PROSE-UI-332` | `ambre-spec-prose-track-changes.md` | `shown` | suggestion mode reached from the status chip, a chord, the palette | owner ruling, ambre-context-panel-study.md section 6.1; track-changes section 4 for the chord |
| `PROSE-UI-024` | `ambre-spec-prose-viewport.md` | `threshold` | zoom range a quarter to four times | ambre-spec-prose-viewport.md section 4, rejected alternative: an open-ended zoom |
| `PROSE-UI-299` | `ambre-spec-prose-viewport.md` | `shown` | a narrow canvas never zooms the page on first layout | ambre-spec-prose-page-rendering.md section 4: a narrow canvas reads a flow, the zoom stays the reader tool |
| `PROSE-FEAT-039` | `ambre-spec-prose-word-count.md` | `default` | characters counted as grapheme clusters | ambre-spec-prose-word-count.md section 4, rejected alternative: counting code points |
| `PROSE-FEAT-120` | `ambre-spec-prose-word-count.md` | `default` | character count excludes whitespace | ambre-spec-prose-word-count.md section 4, rejected alternative: one character count |
| `PROSE-FEAT-040` | `ambre-spec-prose-word-count.md` | `shown` | status bar shows words, characters, page of count, nothing else | owner ruling of 2026-12-01, ambre-spec-prose-word-count.md section 2 |
| `MURMURE-387` | `ambre-spec-murmure-bots.md` | `shown` | machine badge and declared host beside a bot's name | ambre-murmure-user-research.md section 6.D row B4; MACH-003 |
| `MURMURE-689` | `ambre-spec-murmure-calls.md` | `shown` | sidebar call mark shows a participant count, no names | ambre-spec-murmure-calls.md section 5 (the sidebar shows a count) |
| `MURMURE-629` | `ambre-spec-murmure-calls.md` | `size` | a received screen draws in a tile taller than a camera's | ambre-spec-murmure-calls.md section 5 (a received screen takes the scene) |
| `MURMURE-595` | `ambre-spec-murmure-calls.md` | `threshold` | roster asked only while the channel shows, once per interval | ambre-spec-budgets.md section 1; ambre-spec-murmure-calls.md section 5 |
| `MURMURE-612` | `ambre-spec-murmure-calls.md` | `default` | device choice kept per browser for each later call | ambre-spec-murmure-calls.md section 5 (device choice in browser storage) |
| `MURMURE-618` | `ambre-spec-murmure-calls.md` | `default` | volumes and gain kept per browser for each later call | ambre-spec-murmure-calls.md section 5 (volumes in browser storage) |
| `MURMURE-620` | `ambre-spec-murmure-calls.md` | `shown` | video region at the top of the channel region | ambre-spec-murmure-calls.md section 5 (video region at the top) |
| `MURMURE-652` | `ambre-spec-murmure-calls.md` | `order` | own tile last, same size, in fill grid and strip | ambre-spec-murmure-calls.md section 5 (own tile is the last cell) |
| `MURMURE-685` | `ambre-spec-murmure-calls.md` | `shown` | only the own tile marks a mute | ambre-spec-murmure-calls.md section 5; ZK-025 |
| `MURMURE-687` | `ambre-spec-murmure-calls.md` | `shown` | scene: screen or pinned tile across, strip beside | ambre-spec-murmure-calls.md section 5 (three layouts; a screen widens the call) |
| `MURMURE-656` | `ambre-spec-murmure-calls.md` | `shown` | own tile draws the camera mirrored | ambre-spec-murmure-calls.md section 5 (own tile mirrored) |
| `MURMURE-653` | `ambre-spec-murmure-calls.md` | `threshold` | speaker outline held for a hold after last speech | ambre-spec-budgets.md section 1; ambre-spec-murmure-calls.md section 5 |
| `MURMURE-641` | `ambre-spec-murmure-calls.md` | `shown` | a direct message call rings every open page | ambre-spec-murmure-calls.md section 5 (a call of a direct message rings) |
| `MURMURE-643` | `ambre-spec-murmure-calls.md` | `threshold` | unanswered ring stops at the ring timeout | ambre-spec-budgets.md section 1 |
| `MURMURE-644` | `ambre-spec-murmure-calls.md` | `shown` | caller hangs up on a decline or a timeout | ambre-spec-murmure-calls.md section 5 (a decline writes the end) |
| `MURMURE-649` | `ambre-spec-murmure-calls.md` | `shown` | a call of a channel rings no page | ambre-spec-murmure-calls.md section 5 (only a direct message rings) |
| `MURMURE-654` | `ambre-spec-murmure-calls.md` | `order` | other participants paged in admission order, turned by arrows | ambre-spec-murmure-calls.md section 5 (page size per layout; order of admission) |
| `MURMURE-704` | `ambre-spec-murmure-calls.md` | `threshold` | phone count of videos under the phone width, desktop over | ambre-spec-budgets.md section 1; ambre-spec-murmure-calls.md section 5 |
| `MURMURE-657` | `ambre-spec-murmure-calls.md` | `shown` | fill widens the call to the height above the composer | ambre-spec-murmure-calls.md section 5 (fill widens inside the channel region) |
| `MURMURE-692` | `ambre-spec-murmure-calls.md` | `shown` | first picture of a received screen widens the call | ambre-spec-murmure-calls.md section 5 (a screen widens the call) |
| `MURMURE-701` | `ambre-spec-murmure-calls.md` | `shown` | another channel, thread or list keeps the page in its call | ambre-spec-murmure-calls.md section 5 (a bubble away from the channel) |
| `MURMURE-726` | `ambre-spec-murmure-calls.md` | `shown` | another application of the suite keeps the page in its call | ambre-spec-murmure-calls.md section 5 (a bubble away from the channel) |
| `MURMURE-851` | `ambre-spec-murmure-calls.md` | `shown` | follower's bubble rests in the corner opposite the context panel | ambre-spec-murmure-calls.md section 3 present a document (covers neither panel nor text) |
| `MURMURE-705` | `ambre-spec-murmure-calls.md` | `shown` | Present opens the document for each member, following the presenter | ambre-spec-murmure-calls.md section 5 (present opens the document) |
| `MURMURE-843` | `ambre-spec-murmure-calls.md` | `shown` | a face covers its tile, a shared screen shows whole | ambre-spec-murmure-calls.md section 3 the look of a call (every edge of a screen may hold a word) |
| `MURMURE-834` | `ambre-spec-murmure-calls.md` | `shown` | phone page arrows lie over the ends of the row | ambre-spec-murmure-calls.md section 3 the call on a phone (the canvas takes no swipe of a row) |
| `MURMURE-835` | `ambre-spec-murmure-calls.md` | `shown` | phone header keeps only the fill, as an icon | ambre-spec-murmure-calls.md section 3 the call on a phone (no room for the pill) |
| `MURMURE-051` | `ambre-spec-murmure-channels.md` | `shown` | opening a direct message with the same members reuses it | ambre-spec-murmure-channels.md section 5 (a direct message is reused) |
| `MURMURE-056` | `ambre-spec-murmure-channels.md` | `default` | an invitee reads the history since the latest boundary | ambre-murmure-user-research.md sections 2.E and 5 (room history for new members) |
| `MURMURE-498` | `ambre-spec-murmure-channels.md` | `shown` | invite is asked from the open channel | ambre-spec-murmure-channels.md section 3 (the open active segment takes the notice) |
| `MURMURE-328` | `ambre-spec-murmure-channels.md` | `shown` | invite into a private channel offers to start fresh | ambre-spec-murmure-channels.md section 5 (keep or start fresh) |
| `MURMURE-330` | `ambre-spec-murmure-channels.md` | `shown` | archive keeps a channel readable and refuses writes | ambre-spec-murmure-channels.md section 5 (archive keeps a channel) |
| `MURMURE-564` | `ambre-spec-murmure-composer.md` | `shown` | composer draws each style as it is typed | ambre-spec-murmure-composer.md section 5 (light Markdown as typed) |
| `MURMURE-196` | `ambre-spec-murmure-composer.md` | `shown` | no permanent formatting toolbar | ambre-spec-murmure-composer.md section 5; ambre-murmure-user-research.md section 4 row 11 |
| `MURMURE-197` | `ambre-spec-murmure-composer.md` | `shown` | an inline Markdown marker becomes its mark on close | ambre-spec-murmure-composer.md section 5 (light Markdown as typed) |
| `MURMURE-563` | `ambre-spec-murmure-composer.md` | `shown` | a block marker becomes its mark on close | ambre-spec-murmure-composer.md section 5 (light Markdown as typed) |
| `MURMURE-801` | `ambre-spec-murmure-composer.md` | `label` | box reads Also send to #channel | ambre-murmure-user-research.md section 4 row 4 (also send to channel) |
| `MURMURE-374` | `ambre-spec-murmure-emoji.md` | `shown` | custom emoji belong to one space | ambre-spec-murmure-emoji.md section 5; ambre-murmure-user-research.md section 4 row 14 |
| `MURMURE-356` | `ambre-spec-murmure-forums.md` | `shown` | a forum post carries a title | ambre-murmure-user-research.md section 4 row 15 |
| `MURMURE-357` | `ambre-spec-murmure-forums.md` | `shown` | forum tags defined by the owner alone | ambre-spec-murmure-forums.md section 5 (tags defined by the owner) |
| `MURMURE-359` | `ambre-spec-murmure-forums.md` | `shown` | a post opens its thread at once | ambre-spec-murmure-forums.md section 5 (a post opens its thread at once) |
| `MURMURE-213` | `ambre-spec-murmure-keyboard.md` | `chord` | palette and find chords keep their suite meaning | ambre-spec-murmure-keyboard.md section 5; UI-THREAD-037 |
| `MURMURE-542` | `ambre-spec-murmure-keyboard.md` | `shown` | list of keys shows its keys at every width | ambre-spec-murmure-keyboard.md section 5 |
| `MURMURE-172` | `ambre-spec-murmure-keyboard.md` | `order` | palette lists channels and direct messages first | ambre-spec-murmure-keyboard.md section 5; ambre-murmure-user-research.md section 4 row 9 |
| `MURMURE-178` | `ambre-spec-murmure-keyboard.md` | `chord` | Up in an empty composer edits the last own message | ambre-murmure-user-research.md section 4 row 9 |
| `MURMURE-527` | `ambre-spec-murmure-keyboard.md` | `chord` | Up in an empty thread composer edits the last own reply | ambre-murmure-user-research.md section 4 row 9 |
| `MURMURE-180` | `ambre-spec-murmure-keyboard.md` | `chord` | Alt+Shift+A marks everything read | ambre-spec-murmure-keyboard.md section 5; ambre-murmure-user-research.md section 4 row 7 |
| `MURMURE-158` | `ambre-spec-murmure-layout.md` | `shown` | desktop shows sidebar, list and thread side by side | ambre-spec-murmure-layout.md section 5 (three columns on a desktop) |
| `MURMURE-160` | `ambre-spec-murmure-layout.md` | `shown` | phone shows one view at a time | ambre-spec-murmure-layout.md section 5 (one view at a time on a phone) |
| `MURMURE-844` | `ambre-spec-murmure-layout.md` | `default` | sidebar fold follows the account | ambre-spec-murmure-layout.md section 5 (the fold follows the account) |
| `MURMURE-711` | `ambre-spec-murmure-layout.md` | `shown` | space switcher at the top of the sidebar | ambre-spec-murmure-layout.md section 5 (one space at a time; no rail) |
| `MURMURE-716` | `ambre-spec-murmure-layout.md` | `shown` | tab bar hidden over a channel or a thread | ambre-spec-murmure-layout.md section 5 (a bar on the phone list alone) |
| `MURMURE-428` | `ambre-spec-murmure-layout.md` | `shown` | channel header sits in the command bar | ambre-spec-murmure-layout.md section 5 (header in the command bar) |
| `MURMURE-429` | `ambre-spec-murmure-layout.md` | `shown` | Murmure shows no status bar | ambre-spec-murmure-layout.md section 5 (no status bar) |
| `MURMURE-757` | `ambre-spec-murmure-layout.md` | `shown` | phone switcher heads the list, spaces on a bottom sheet | ambre-spec-murmure-layout.md section 3 the look of the sidebar (within reach of the thumb) |
| `MURMURE-826` | `ambre-spec-murmure-layout.md` | `shown` | Followed threads shortcut badges threads with unread replies | ambre-murmure-user-research.md section 4 row 5 |
| `MURMURE-442` | `ambre-spec-murmure-members.md` | `shown` | member list marks each member online or offline | ambre-spec-murmure-typing-presence.md section 5 (on by default) |
| `MURMURE-443` | `ambre-spec-murmure-members.md` | `shown` | presence states differ in shape as well as colour | WCAG 2.2 SC 1.4.1; ambre-spec-accessibility.md |
| `MURMURE-520` | `ambre-spec-murmure-members.md` | `shown` | watching mark differs in shape from online and offline | WCAG 2.2 SC 1.4.1; MURMURE-443 |
| `MURMURE-445` | `ambre-spec-murmure-members.md` | `threshold` | offline after the presence expiry | ambre-spec-budgets.md section 8 |
| `MURMURE-447` | `ambre-spec-murmure-members.md` | `threshold` | away after the idle delay | ambre-spec-budgets.md section 8 |
| `MURMURE-459` | `ambre-spec-murmure-members.md` | `shown` | offline wins over a set status | ambre-spec-murmure-members.md section 5 (offline wins over a status) |
| `MURMURE-098` | `ambre-spec-murmure-mentions.md` | `shown` | a mention shows the current display name | ambre-spec-murmure-mentions.md section 5 (a mark carrying the user identifier) |
| `MURMURE-231` | `ambre-spec-murmure-mentions.md` | `threshold` | @channel asks a confirmation past the member threshold | ambre-spec-budgets.md section 6; ambre-spec-murmure-mentions.md section 5 |
| `MURMURE-183` | `ambre-spec-murmure-message-list.md` | `shown` | consecutive messages of one author share a header | ambre-spec-budgets.md section 8 (the grouping span) |
| `MURMURE-218` | `ambre-spec-murmure-message-list.md` | `shown` | unreadable segment shows one band with cause and remedy | ambre-murmure-user-research.md section 4 row 17; ambre-spec-murmure-message-list.md section 5 |
| `MURMURE-512` | `ambre-spec-murmure-message-list.md` | `shown` | deleting an own message asks a confirmation | MURMURE-512 states it: a deletion cannot be undone |
| `MURMURE-742` | `ambre-spec-murmure-message-list.md` | `shown` | thread summary: faces, count, last replier, age | ambre-murmure-user-research.md section 4 row 4 |
| `MURMURE-087` | `ambre-spec-murmure-messages.md` | `shown` | a delete empties the content of the message | ambre-spec-murmure-messages.md section 5 (a delete empties the content) |
| `MURMURE-305` | `ambre-spec-murmure-moderation.md` | `shown` | a moderator is the channel owner or a space admin | ambre-spec-murmure-moderation.md section 5 (no new role) |
| `MURMURE-143` | `ambre-spec-murmure-notifications.md` | `shown` | notify a mention or a direct message | ambre-murmure-user-research.md section 4 row 6 |
| `MURMURE-267` | `ambre-spec-murmure-notifications.md` | `default` | large channel defaults to mentions, others to all | ambre-murmure-user-research.md section 4 row 6; ambre-spec-budgets.md section 6 |
| `MURMURE-339` | `ambre-spec-murmure-pins.md` | `threshold` | pinned list capped, newest first | ambre-spec-budgets.md section 6 |
| `MURMURE-340` | `ambre-spec-murmure-pins.md` | `shown` | a pin is shared with every member | ambre-spec-murmure-pins.md section 5; ambre-murmure-user-research.md section 5 |
| `MURMURE-091` | `ambre-spec-murmure-reactions.md` | `shown` | a reaction is no unread message | ambre-murmure-user-research.md section 4 row 14; ambre-spec-murmure-unread.md section 5 |
| `MURMURE-149` | `ambre-spec-murmure-search.md` | `shown` | result list states the segments it covered | ambre-murmure-user-research.md section 4 row 2 |
| `MURMURE-321` | `ambre-spec-murmure-search.md` | `shown` | search filters by author, date, channel, file type, replies | ambre-murmure-user-research.md section 4 row 1 |
| `MURMURE-239` | `ambre-spec-murmure-segments.md` | `shown` | dropped snapshot shown with its author and reporter | ambre-spec-murmure-segments.md section 5 (both names are shown) |
| `MURMURE-298` | `ambre-spec-murmure-sidebar.md` | `shown` | a muted channel still shows the user's mentions | ambre-spec-murmure-sidebar.md section 5 (mute keeps the mentions) |
| `MURMURE-277` | `ambre-spec-murmure-sidebar.md` | `default` | groups, order and bookmarks follow the account | ambre-spec-murmure-sidebar.md section 5 (personal state in the user settings) |
| `MURMURE-282` | `ambre-spec-murmure-sidebar.md` | `label` | hide says the user stays a member, offers to leave | ambre-spec-murmure-sidebar.md section 5 (hide says the user stays a member) |
| `MURMURE-721` | `ambre-spec-murmure-sidebar.md` | `shown` | folded group keeps shown channel, live call and mentions | ambre-spec-murmure-sidebar.md section 5 (a folded group keeps them) |
| `MURMURE-723` | `ambre-spec-murmure-sidebar.md` | `default` | group fold follows the account | ambre-spec-murmure-sidebar.md section 5 (the fold follows the account) |
| `MURMURE-278` | `ambre-spec-murmure-sidebar.md` | `default` | muting sets the level to mentions | ambre-spec-murmure-sidebar.md section 5 (mute keeps the mentions) |
| `MURMURE-284` | `ambre-spec-murmure-sidebar.md` | `default` | channel group and position stored in the user settings | ambre-spec-murmure-sidebar.md section 5 (personal state in the user settings) |
| `MURMURE-287` | `ambre-spec-murmure-sidebar.md` | `default` | bookmark stored in the user settings | ambre-spec-murmure-sidebar.md section 5 (personal state in the user settings) |
| `MURMURE-301` | `ambre-spec-murmure-spaces.md` | `default` | a space with no retention keeps every segment | ambre-murmure-user-research.md section 4 row 12 |
| `MURMURE-847` | `ambre-spec-murmure-spaces.md` | `shown` | category heads show a + that creates a channel | ambre-spec-murmure-spaces.md section 5 (the + of a category head) |
| `MURMURE-848` | `ambre-spec-murmure-spaces.md` | `shown` | switcher menu offers Invite people after the spaces | ambre-spec-murmure-spaces.md section 5 (the switcher invites) |
| `MURMURE-290` | `ambre-spec-murmure-threads.md` | `shown` | a followed thread stays until unfollowed | ambre-spec-murmure-threads.md section 5; ambre-murmure-user-research.md section 7 |
| `MURMURE-292` | `ambre-spec-murmure-threads.md` | `order` | Threads view lists followed unread threads, newest first | ambre-murmure-user-research.md section 4 row 5 |
| `MURMURE-122` | `ambre-spec-murmure-typing-presence.md` | `default` | typing and presence indicators on by default | ambre-spec-murmure-typing-presence.md section 5 (on by default) |
| `MURMURE-297` | `ambre-spec-murmure-typing-presence.md` | `shown` | turning indicators off still shows the others | ambre-spec-murmure-typing-presence.md section 5 (off stops sending) |
| `MURMURE-113` | `ambre-spec-murmure-unread.md` | `shown` | unread counts new messages alone | ambre-spec-murmure-unread.md section 5; ambre-murmure-user-research.md section 4 row 14 |
| `MURMURE-114` | `ambre-spec-murmure-unread.md` | `shown` | read cursor shared across devices | ambre-murmure-user-research.md section 4 row 8 |
| `MURMURE-117` | `ambre-spec-murmure-unread.md` | `shown` | mark unread moves the cursor before the message | ambre-murmure-user-research.md section 4 row 7 |
| `MURMURE-118` | `ambre-spec-murmure-unread.md` | `shown` | one command marks every channel read | ambre-murmure-user-research.md section 4 row 7 |
