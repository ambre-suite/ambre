# AMBRE -- FEATURE: PIVOT TABLES

**Type:** Vertical (feature)

> A user holds a list of orders and wants the sales of each region by quarter. A pivot table groups
> the list by its labels and adds up its figures. It follows the list, with nothing to refresh.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PIVOT-001` | `INV` | The document MUST hold the settings of a pivot table and no figure of it. | this spec section 3; `CHART-002` | not built | unbuilt -- lands with the `Pivot tables` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `PIVOT-002` | `INV` | A figure MUST be the one a formula over the same rows gives: the exact sum of `SUM`, its count, its average, its ends. | this spec section 3; `TRAME-199` | `ambre_trame::logic::pivot::pass::tests::properties::a_group_sums_the_rows_a_filter_finds`; `ambre_trame::logic::pivot::pass::tests::rows_group_and_sum`; `ambre_trame::logic::formula::functions::exact_sum::tests::a_sum_fed_one_by_one_is_the_sum_of_all` | none | verified |
| `PIVOT-003` | `INV` | The groups, their order and their figures MUST depend on the source and the settings alone, never on the order of the edits or the language of the reader. | this spec section 3 | `ambre_trame::logic::pivot::pass::tests::properties::neither_the_steps_nor_the_order_of_the_rows_show`; `ambre_trame::logic::pivot::settle::tests::properties::the_figures_depend_on_the_document_alone` | none | verified |
| `PIVOT-004` | `INV` | Two cells of a field MUST fall in one group when `=` answers `TRUE` for them, a case ignored and a number never equal to a text. | this spec section 3 | `ambre_trame::logic::pivot::label::tests::a_case_makes_no_group_and_a_kind_does`; `ambre_trame::logic::pivot::label::tests::numbers_compare_on_the_digits_a_cell_shows` | none | verified |
| `PIVOT-005` | `INV` | The labels MUST stand as numbers, texts, truth values, errors, then the empty one, an accent beside its letter. | this spec section 3 | `ambre_trame::logic::pivot::label::tests::the_kinds_have_one_order_and_nothing_is_last`; `ambre_trame::logic::pivot::label::tests::an_accent_stands_beside_its_letter` | none | verified |
| `PIVOT-006` | `INV` | A field of dates MUST group by whole value, year, quarter, month or day. | this spec section 3, ruled by the owner on 2026-12-28 | `ambre_trame::logic::pivot::label::tests::a_date_gives_its_parts_and_a_text_its_whole` | none | verified |
| `PIVOT-007` | `INV` | A cell that a figure asks a number of and that holds none MUST stay out of the figure, an error among the numbers excepted: it shows. | this spec section 3 | `ambre_trame::logic::pivot::pass::tests::a_text_among_the_numbers_is_named_and_an_error_shows` | none | verified |
| `PIVOT-008` | `INV` | A row of the source with no filled cell MUST make no group, and an empty label among filled cells one of its own. | this spec section 3 | `ambre_trame::logic::pivot::pass::tests::an_empty_row_is_no_row_and_an_empty_label_is_one`; `ambre_trame::logic::pivot::label::tests::a_cell_that_shows_nothing_is_empty` | none | verified |
| `PIVOT-009` | `OBS` | The table MUST lay the groups of the rows down, those of the columns across, each group over the ones inside it, a subtotal on its own line and the totals last. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::logic::pivot::pass::tests::rows_group_and_sum`; `ambre_trame::logic::pivot::pass::tests::columns_group_and_a_missing_pair_is_blank`; `ambre_trame::logic::pivot::pass::tests::hidden_totals_leave_the_groups_alone`; `ambre_trame::logic::pivot::pass::tests::no_setting_covers_nothing_and_a_figure_alone_covers_one_total` | none | verified |
| `PIVOT-010` | `OBS` | A figure shown as a share MUST divide by the one of the whole source. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::logic::pivot::pass::tests::hidden_totals_leave_the_groups_alone` | none | verified |
| `PIVOT-011` | `INV` | A label the filter of a column names MUST keep its rows out, however the source spells it. | this spec section 3 | `ambre_trame::logic::pivot::pass::tests::a_filter_leaves_a_label_out_in_any_case` | none | verified |
| `PIVOT-012` | `INV` | A formula, a chart, a find, a copy, a print and a file MUST read a cell of the table as they read a stored one. | this spec section 3 | not built | unbuilt -- lands with the `Pivot tables` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `PIVOT-013` | `OBS` | A filled cell or a merged block in the place of the table MUST stop it, with an error in its corner and nothing written over. | this spec section 3, ruled by the owner on 2026-12-28 | `ambre_trame::logic::pivot::settle::tests::a_filled_cell_stops_the_table_and_nothing_is_lost`; `ambre_trame::logic::pivot::settle::tests::a_merged_block_stops_the_table`; `ambre_trame::logic::pivot::settle::tests::of_two_tables_that_meet_the_smaller_id_stays` | none | verified |
| `PIVOT-014` | `INV` | A table on a loop of reads MUST show the circular error in its corner, the same on every device. | this spec section 3 | `ambre_trame::logic::pivot::settle::tests::a_table_that_reads_itself_shows_the_circular_error`; `ambre_trame::logic::pivot::settle::tests::a_column_no_setting_reads_makes_no_loop`; `ambre_trame::logic::pivot::settle::tests::a_table_left_of_its_source_stands`; `ambre_trame::logic::pivot::settle::tests::properties::the_figures_depend_on_the_document_alone` | none | verified |
| `PIVOT-015` | `INV` | A source that grows MUST count each row filled just under it, up to the first empty row or the first total. | this spec section 3, ruled by the owner on 2026-12-28 | `ambre_trame::logic::pivot::settle::tests::a_row_typed_under_the_source_counts` | none | verified |
| `PIVOT-016` | `INV` | A row under the source MUST be a total when a formula in it reads two rows of the source and nothing of its own row. | this spec section 3 | `ambre_trame::logic::pivot::settle::tests::a_total_typed_under_the_source_is_no_row`; `ambre_trame::logic::pivot::settle::tests::a_row_that_reads_its_own_cells_counts` | none | verified |
| `PIVOT-017` | `CONC` | Two peers who change two settings of one table at once MUST both keep their change. | this spec section 3 | not built | unbuilt -- lands with the `Pivot tables` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `PIVOT-018` | `IO` | An export, a copy or a print MUST run a pass in progress to its end before it reads a figure. | this spec section 3 | not built | unbuilt -- lands with the `Pivot tables` Story (`ambre-roadmap.md` MVP) | unimplemented |

### 1.2 Insert a pivot table

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PIVOT-019` | `POST` | Insert a pivot table MUST make one over the filled cells around the user, less a total at their foot, on a new sheet or at the cell they name. | this spec section 4, ruled by the owner on 2026-12-28 | not built | unbuilt -- lands with the `Pivot tables` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `PIVOT-020` | `FAIL` | Given a source with no title over one of its columns or no row under them, the insert MUST be refused, with the reason said, and the document left as it was. | this spec section 4 | not built | unbuilt -- lands with the `Pivot tables` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `PIVOT-021` | `FRAME` | The insert MUST NOT write a cell of the source. | this spec section 3 | not built | unbuilt -- lands with the `Pivot tables` Story (`ambre-roadmap.md` MVP) | unimplemented |

### 1.3 Set a pivot table

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PIVOT-022` | `POST` | A change in the panel MUST show in the table at once, as one undo step. | this spec section 4, ruled by the owner on 2026-12-28 | not built | unbuilt -- lands with the `Pivot tables` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `PIVOT-023` | `FRAME` | A change of a setting MUST NOT touch a stored cell, nor another setting of the table. | this spec section 3 | not built | unbuilt -- lands with the `Pivot tables` Story (`ambre-roadmap.md` MVP) | unimplemented |

### 1.4 Edit under and inside a pivot table

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PIVOT-024` | `POST` | An edit of the source MUST change the figures with no gesture, for every user. | this spec section 3, ruled by the owner on 2026-12-28 | not built | unbuilt -- lands with the `Pivot tables` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `PIVOT-025` | `FAIL` | Given a cell of the table, a keystroke, a paste, a fill or a clear MUST be refused with a word that names the source, and the document left as it was. | this spec section 4, ruled by the owner on 2026-12-28 | not built | unbuilt -- lands with the `Pivot tables` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `PIVOT-026` | `FRAME` | A pass over a long source MUST NOT hold a keystroke past the budget of the Logic thread. | this spec section 3; `1-Foundations/ambre-spec-budgets.md section 3` | not built | unbuilt -- lands with the `Pivot tables` Story (`ambre-roadmap.md` MVP) | unimplemented |

### 1.5 The files

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PIVOT-027` | `IO` | An Excel or an OpenDocument file MUST give back the pivot tables Ambre wrote to it. | this spec section 3 | not built | unbuilt -- lands with the `Pivot tables` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `PIVOT-028` | `IO` | A pivot table of a file that uses what Ambre lacks MUST land as the figures the file shows, reported as approximated. | this spec section 3, ruled by the owner on 2026-12-28; `TRAME-IO-012` | not built | unbuilt -- lands with the `Pivot tables` Story (`ambre-roadmap.md` MVP) | unimplemented |

* **Budget.** The pass runs in slices inside the budget of a command
  (`1-Foundations/ambre-spec-budgets.md section 3`).
* **Boundary.** none of its own: the settings and the figures are document content (`ZK-001`).
* **Verification.** 14 `verified`, 14 `unimplemented`.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees |
|---|---|---|---|
| changes an amount of the source | looks at the table | the amount alone | the new total |
| puts Region under Rows | puts Product under Columns | both settings | one table with both |
| types a row just under the source | types another | both rows | a table that counts both |
| types a note where the table grows | adds a label to the source | the note and the label | the table stopped, with the cell in the way named |

---

## 3. MODEL

**The document holds the settings alone.** Each device works out the figures from its own cells, as
a chart does. Figures written as cells would grow the history with each keystroke of the source, and
two devices would write them at once.

**One group.** A label is folded as `=` folds it, and a number compares on fifteen digits. The group
shows the spelling of its first row in the source. A cell that holds an empty text is an empty label.

**The order of two texts** reads the letters with no accent and no capital first, `œ` as `oe`, `æ` as
`ae` and `ß` as `ss`. Then it reads the accents, then the folded text. The order follows no language,
since a formula can read a figure by its place. The empty label is last in both directions.

**A figure** is blank when its group holds no number, and a count when it holds no filled cell. A text
or a truth value among the numbers stays out, and the panel names the first one. An error among them
is the figure, and so is it in each total around it.

**A pass** reads each row of the source once, a few at a time. A row falls in one inner group of rows
and one of columns, and feeds the figures of each group around it. The table holds the groups. It
works out a cell when a reader asks for it.

**The cells of a table are worked out, never stored.** The engine keeps the block of each table beside
the stored cells, by position. A read of a cell with nothing stored comes to it. A range of whole
columns goes on over a table that stands past the last line.

**A row under the source.** Only a stored cell fills a row. A table right under its source would else
count itself. A formula in a row makes it a total by what it reads, never by its value.

| The formula in row 14, under `B2:B13` | The row |
|---|---|
| `=SUM(B2:B13)`, `=B2+B3`, `=SUM(B:B)` in another column | a total, and the source ends |
| `=B14*C14`, `=D13+B14`, `=B14/SUM(B:B)` | a row of the source, since it reads its own cells |

**The order of the tables, and a loop.** The result depends on the document, never on the order of the
edits.

| Two tables, or one and its own source | What happens |
|---|---|
| one reads a cell the other could cover | it goes after it. The place of a table is known late, so it could cover any cell right of its corner and below it |
| both stand on one sheet | the smaller id goes first |
| each one could reach the other | they start with no figure and run in the order of their ids, until a run changes nothing |
| a table reads its own cells, or never comes to rest | it shows the circular error, and the others settle again without it |

**What a formula reads in a title.** A title shows in the language of the reader, and a formula reads
its English words. It reads a month as its number, and the empty label as an empty cell.

**Code:** `ambre_trame::logic::pivot` holds the labels, the pass, the table and the order of the tables.
`ambre_trame::logic::formula::placed` holds the cells they work out.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| Insert a pivot table | a form of the source and the place, a new sheet proposed (`PIVOT-019`) |
| Rows, Columns, Values, Filters, in the panel | four lists with an Add button, no drag needed (`PIVOT-022`) |
| the order of a field | A to Z or Z to A, for dates the oldest or the newest first (`PIVOT-022`) |
| the figure of a value | sum, count, average, smallest, largest, each one as a share of the total or not (`PIVOT-022`) |
| Totals | the subtotals and the totals, shown or not (`PIVOT-022`) |
| a key on a figure | a refusal that names the source (`PIVOT-025`) |

**The line of a group stands over its inner groups**, with its subtotal. The label of the inner group
stands in the next column.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The table follows its source on its own | a Refresh button | old figures with no mark on them are the best known trap of the Excel pivot tables |
| The settings are stored, never the figures | the figures as cells | each device would write them after each edit, two at once |
| A pass over the whole source | an update of the one group an edit touches | it keeps the group of every row in memory, and the slices keep a keystroke fast without it |
| An order of the labels that follows no language | the order of the language of the reader | a formula that reads a figure by its place would give two results |

---

## 6. NOT BUILT, AND NOT YET RULED

* **Lines that fold, computed fields, slicers, a figure named by a formula, and the rows behind a
  figure.** Each one is a story of `ambre-roadmap.md` V1.
