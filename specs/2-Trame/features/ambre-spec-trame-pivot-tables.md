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
| `PIVOT-001` | `INV` | The document MUST hold the settings of a pivot table and no figure of it. | this spec section 3; `CHART-002` | `ambre_trame::logic::pivot::live::tests::a_table_sums_its_source_and_the_document_holds_no_figure`; `ambre_trame::logic::pivot::convergence_tests::two_peers_work_out_the_same_tables`; `ambre_trame::logic::document::schema_shape::shape::the_shape_a_build_writes_is_the_shape_frozen_for_its_version` | none | verified |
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
| `PIVOT-012` | `INV` | A formula, a chart, a find, a copy, a print and a file MUST read a cell of the table as they read a stored one. | this spec section 3 | `ambre_trame::logic::pivot::live::tests::an_edit_of_the_source_reaches_the_table_and_its_readers`; `ambre_trame::logic::pivot::live::tests::a_copy_takes_the_figures_as_values`; `ambre_trame::logic::pivot::live::tests::a_find_meets_a_figure_and_a_replace_leaves_it`; `ambre_trame::logic::pivot::files::tests::a_workbook_file_holds_the_figures_of_a_table`; `ambre_trame::logic::pivot::files::tests::a_stopped_table_leaves_its_error_in_a_file`; `ambre_trame::logic::floating::tests::a_chart_reads_the_figures_of_a_pivot_table`; `ambre_trame::logic::floating::tests::a_series_past_the_stored_cells_keeps_its_settings`; `ambre_trame::logic::print::tests::a_print_draws_a_pivot_table_past_the_stored_cells` | none | verified |
| `PIVOT-013` | `OBS` | A filled cell or a merged block in the place of the table MUST stop it, with an error in its corner and nothing written over. | this spec section 3, ruled by the owner on 2026-12-28 | `ambre_trame::logic::pivot::settle::tests::a_filled_cell_stops_the_table_and_nothing_is_lost`; `ambre_trame::logic::pivot::settle::tests::a_merged_block_stops_the_table`; `ambre_trame::logic::pivot::settle::tests::of_two_tables_that_meet_the_smaller_id_stays`; `ambre_trame::logic::pivot::live::tests::the_button_empties_the_cell_in_the_way_as_one_step`; `ambre_trame::tests::chrome_pivot::a_stopped_table_names_what_is_in_the_way` | none | verified |
| `PIVOT-014` | `INV` | A table on a loop of reads MUST show the circular error in its corner, the same on every device. | this spec section 3 | `ambre_trame::logic::pivot::settle::tests::a_table_that_reads_itself_shows_the_circular_error`; `ambre_trame::logic::pivot::settle::tests::a_column_no_setting_reads_makes_no_loop`; `ambre_trame::logic::pivot::settle::tests::a_table_left_of_its_source_stands`; `ambre_trame::logic::pivot::settle::tests::properties::the_figures_depend_on_the_document_alone` | none | verified |
| `PIVOT-015` | `INV` | A source that grows MUST count each row filled just under it, up to the first empty row or the first total. | this spec section 3, ruled by the owner on 2026-12-28 | `ambre_trame::logic::pivot::settle::tests::a_row_typed_under_the_source_counts`; `ambre_trame::logic::pivot::live::tests::an_empty_row_among_the_added_ones_keeps_those_under_it`; `ambre_trame::logic::pivot::live::tests::a_total_typed_among_the_added_rows_ends_the_source` | none | verified |
| `PIVOT-016` | `INV` | A row under the source MUST be a total when a formula in it reads two rows of the source and nothing of its own row. | this spec section 3 | `ambre_trame::logic::pivot::settle::tests::a_total_typed_under_the_source_is_no_row`; `ambre_trame::logic::pivot::settle::tests::a_row_that_reads_its_own_cells_counts` | none | verified |
| `PIVOT-017` | `CONC` | Two peers who change two settings of one table at once MUST both keep their change. | this spec section 3 | `ambre_trame::logic::pivot::live::tests::two_peers_who_set_two_things_keep_both`; `ambre_trame::logic::pivot::convergence_tests::two_peers_work_out_the_same_tables` -- a proptest, 192 programs of two peers over the settings, the lines and the cells | none | verified |
| `PIVOT-018` | `IO` | An export, a copy or a print MUST run a pass in progress to its end before it reads a figure. | this spec section 3 | `ambre_trame::logic::pivot::live::tests::a_long_source_goes_on_at_rest_and_a_copy_waits_for_its_end` | none | verified |
| `PIVOT-029` | `INV` | The corner, the source and each setting of a table MUST follow their cells through an insert, a delete, a sort and a cut. | this spec section 3; `TRAME-391` | `ambre_trame::logic::pivot::live::tests::the_table_and_its_source_follow_the_lines`; `ambre_trame::logic::pivot::live::tests::a_source_cut_and_pasted_takes_the_settings_along`; `ambre_trame::logic::pivot::convergence_tests::two_peers_work_out_the_same_tables` | none | verified |
| `PIVOT-030` | `OBS` | A title, a month and a total MUST show in the language of the reader, and a figure in the number format of its column unless its own cell has one. | this spec section 3 | `ambre_trame::logic::pivot::words::tests::a_table_reads_in_the_language_of_its_reader`; `ambre_trame::logic::pivot::words::tests::a_group_of_dates_shows_the_name_of_its_month_and_its_quarter`; `ambre_trame::logic::pivot::words::tests::a_figure_takes_the_format_of_its_column_unless_its_cell_has_one`; `ambre_trame::logic::pivot::words::tests::a_share_reads_as_a_part_of_the_whole` | none | verified |
| `PIVOT-031` | `OBS` | The titles and the totals MUST stand out, and a title longer than its column MUST take more lines. | this spec section 4 | `ambre_trame::logic::pivot::words::tests::the_titles_and_the_totals_stand_out`; `ambre_trame::logic::pivot::words::tests::a_title_longer_than_its_column_takes_two_lines` | none | verified |
| `PIVOT-035` | `OBS` | A table of one figure under a field of Columns MUST name the figure once, in its corner. A table of several figures MUST name each one over its columns. | this spec section 4, ruled by the owner on 2026-12-29 | `ambre_trame::logic::pivot::pass::tests::a_table_of_one_figure_names_it_once` -- one field across, two, and none | none | verified |
| `PIVOT-036` | `INV` | A formula, a range and a chart that point into a table MUST read the same figures once it had two figures and has one again, its months grouped or not. | this spec section 4, ruled by the owner on 2026-12-29; `PIVOT-012` | `ambre_trame::logic::pivot::live::tests::what_points_into_a_table_holds_from_one_figure_to_two_and_back` -- a chart over the whole table names its series by month | none | verified |

### 1.2 Insert a pivot table

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PIVOT-019` | `POST` | Insert a pivot table MUST make one over the filled cells around the user, less a total at their foot, on a new sheet or at the cell they name. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::logic::pivot::live::tests::the_form_starts_from_the_filled_cells_less_their_total`; `ambre_trame::logic::pivot::live::tests::a_new_sheet_takes_the_table_in_one_step`; `ambre_trame::ui::pivot_form_state::tests::insert_proposes_the_filled_cells_and_a_new_sheet`; `ambre_trame::ui::pivot_form_state::tests::a_written_source_is_the_range_alone_and_a_wrong_one_says_so`; `ambre_trame::tests::chrome_pivot::the_form_makes_a_table_of_the_source_it_proposes` | none | verified |
| `PIVOT-020` | `FAIL` | Given a source with no title over one of its columns or no row under them, the insert MUST be refused, with the reason said, and the document left as it was. | this spec section 4 | `ambre_trame::logic::pivot::live::tests::a_source_with_no_title_or_no_row_is_refused_whole` | none | verified |
| `PIVOT-021` | `FRAME` | The insert MUST NOT write a cell of the source. | this spec section 3 | `ambre_trame::logic::pivot::live::tests::a_table_sums_its_source_and_the_document_holds_no_figure` | none | verified |

### 1.3 Set a pivot table

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PIVOT-022` | `POST` | A change in the panel MUST show in the table at once, as one undo step. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::logic::pivot::live::tests::each_change_of_the_panel_is_one_step_and_leaves_the_other_settings`; `ambre_trame::ui::pivot_form_state::tests::a_field_moves_one_place_and_stops_at_the_ends`; `ambre_trame::ui::pivot_form_state::tests::a_filter_asks_its_labels_and_goes_with_them`; `ambre_trame::tests::chrome_pivot::the_section_stands_first_over_a_table_alone`; `ambre_trame::tests::chrome_pivot::each_control_writes_its_setting`; `ambre_trame::tests::chrome_pivot::a_filter_shows_its_labels` | none | verified |
| `PIVOT-023` | `FRAME` | A change of a setting MUST NOT touch a stored cell, nor another setting of the table. | this spec section 3 | `ambre_trame::logic::pivot::live::tests::each_change_of_the_panel_is_one_step_and_leaves_the_other_settings`; `ambre_trame::logic::pivot::convergence_tests::an_undo_puts_the_settings_back` | none | verified |

### 1.4 Edit under and inside a pivot table

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PIVOT-024` | `POST` | An edit of the source MUST change the figures with no gesture, for every user. | this spec section 3, ruled by the owner on 2026-12-28 | `ambre_trame::logic::pivot::live::tests::an_edit_of_the_source_reaches_the_table_and_its_readers`; `ambre_trame::logic::pivot::convergence_tests::two_peers_work_out_the_same_tables` | none | verified |
| `PIVOT-025` | `FAIL` | Given a cell of the table, a keystroke, a paste, a fill or a clear MUST be refused with a word that names the source, and the document left as it was. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::logic::pivot::live::tests::a_write_over_a_figure_names_the_source_and_changes_nothing` | none | verified |
| `PIVOT-026` | `FRAME` | A pass over a long source MUST NOT hold a keystroke past the budget of the Logic thread, but for tables that could reach each other. | this spec section 3; `1-Foundations/ambre-spec-budgets.md section 3` | `ambre_trame::logic::pivot::live::tests::a_long_source_goes_on_at_rest_and_a_copy_waits_for_its_end` -- one slice reads 2 000 rows, measured under 5 ms | none | verified |

### 1.5 The files

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PIVOT-027` | `IO` | An Excel or an OpenDocument file MUST give back each pivot table Ambre wrote to it, with all its settings and the style the user gave its cells. | this spec section 3 | `ambre_trame::logic::pivot::landing::tests::a_table_of_ambre_comes_back_from_both_files`; `ambre_trame::logic::pivot::landing::tests::a_table_shows_after_an_import_of_many_slices`; `ambre_trame::logic::pivot::landing::tests::a_table_keeps_the_style_of_the_user_alone`; `ambre_xlsx::pivot::tests::the_part_of_ambre_keeps_every_setting`; `ambre_xlsx::pivot::tests::a_table_over_its_own_style_gives_it_back` | none | verified |
| `PIVOT-028` | `IO` | A pivot table of a file MUST land as the figures the file shows when it uses what Ambre lacks, or when Ambre works out other ones, reported as approximated. | this spec section 3, ruled by the owner on 2026-12-28; `TRAME-IO-012` | `ambre_trame::logic::pivot::landing::tests::a_table_of_another_program_never_changes_a_figure_of_the_file` -- a file LibreOffice wrote | none | verified |
| `PIVOT-032` | `IO` | A file MUST hold the titles of a table in the language of the workbook, whoever exports it. | this spec section 3; `LOCALE-020` | `ambre_trame::logic::pivot::files::tests::a_file_speaks_the_language_of_the_workbook` | none | verified |
| `PIVOT-033` | `IO` | A pivot table of another program that uses what Ambre has too MUST live on, and follow its source. | this spec section 3 | `ambre_trame::logic::pivot::landing::tests::the_tables_of_an_excel_file_live_on` -- a file Excel wrote; `ambre_xlsx::pivot::tests::the_excel_form_reads_back_as_the_same_table`; `ambre_xlsx::pivots::the_tables_libreoffice_writes_read_as_the_ones_it_opened` | none | verified |
| `PIVOT-034` | `IO` | An Excel or an OpenDocument file MUST hold a table that program works out itself when it lays the table out as Ambre does, and the figures alone otherwise, reported as approximated. | this spec section 3 | `ambre_xlsx::pivot::tests::an_excel_file_holds_a_table_excel_works_out_again`; `ambre_xlsx::pivot::tests::a_table_excel_would_lay_out_another_way_leaves_as_its_figures`; `ambre_xlsx::pivot::tests::a_filter_that_groups_nothing_needs_free_lines_over_the_table`; `ambre_xlsx::ods::pivot::tests::a_calc_file_holds_a_table_calc_works_out_again`; `ambre_xlsx::pivots::libreoffice_works_out_the_tables_ambre_writes`; `ambre_trame::logic::xlsx_tests::an_export_of_a_sheet_fixture_names_no_loss_but_a_circular_reference` | none | verified |
| `PIVOT-037` | `IO` | A crossed table of one figure MUST hold each title, label and figure in the cell another program puts it in. | this spec section 4; `PIVOT-033` | `ambre_trame::logic::pivot::landing::tests::a_crossed_table_stands_as_another_program_lays_it_out` -- a table LibreOffice worked out | none | verified |
| `PIVOT-038` | `IO` | An Excel and an OpenDocument file MUST hold the name of one figure in the corner of its table, with the months of a date across. | this spec section 4, ruled by the owner on 2026-12-29 | `ambre_trame::logic::pivot::files::tests::a_file_names_one_figure_in_its_corner` | none | verified |

* **Budget.** The pass runs in slices inside the budget of a command
  (`1-Foundations/ambre-spec-budgets.md section 3`).
* **Boundary.** none of its own: the settings and the figures are document content (`ZK-001`).
* **Verification.** 38 `verified`.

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
a chart does. Figures written as cells would grow the history with each keystroke of the source.

**One group.** A label is folded as `=` folds it, and a number compares on fifteen digits. The group
shows the spelling of its first row in the source. A cell that holds an empty text is an empty label.

**The order of two texts** reads the letters with no accent and no capital first, `œ` as `oe`, `æ` as
`ae` and `ß` as `ss`. Then it reads the accents, then the folded text. It follows no language: a
formula can read a figure by its place. The empty label is last in both directions.

**A figure** is blank when its group holds no number, a count when it holds no filled cell. A text
or a truth value among the numbers stays out, and the panel names the first one. An error among them
is the figure, and so is it in each total around it.

**A pass** reads each row of the source once, in slices. A row feeds the figures of each group
around it. The table holds the groups, and works out a cell when a reader asks for it.

**The cells of a table are worked out, never stored.** The engine keeps the block of each table beside
the stored cells. A cell with nothing stored reads it. A range of whole
columns goes on over a table that stands past the last line.

**A row under the source.** Only a stored cell fills a row, or a table right under its source would
count itself. A formula in a row makes it a total by what it reads, never by its value.

| The formula in row 14, under `B2:B13` | The row |
|---|---|
| `=SUM(B2:B13)`, `=B2+B3`, `=SUM(B:B)` in another column | a total, and the source ends |
| `=B14*C14`, `=D13+B14`, `=B14/SUM(B:B)` | a row of the source, since it reads its own cells |

**A row under the source that is emptied.** The rows under it would leave the figures. So the
edit that empties one writes the range as far as the rows it had, in its own undo step.

**The lines.** The source and the corner name their lines, as a reference of a formula does. A cut that
takes the whole source takes the columns of the settings along. A corner whose line a peer deleted
stands on the cell it was written at.

**The order of the tables, and a loop.** The order comes from the document alone.

| Two tables, or one and its own source | What happens |
|---|---|
| one reads a cell the other could cover | it goes after it. The place of a table is known late, so it could cover any cell right of its corner and below it |
| both stand on one sheet | the smaller id goes first |
| each one could reach the other | they start with no figure and run in the order of their ids, until a run changes nothing. They settle in one go, since a slice would show figures that are not final: over long sources, no edit passes before the end. It takes a table left of its own source or above it |
| a table reads its own cells, or never comes to rest | it shows the circular error, and the others settle again without it |

**What a formula reads in a title.** A title shows in the language of the reader, and a formula reads
its English words. It reads a month as its number, and the empty label as an empty cell.

**What a file holds of a table.** An import reads the first of the three it finds whole.

| Part | Who reads it | When it is there |
|---|---|---|
| the settings, in a part of Ambre | Ambre. Another program drops it when it saves the file | always |
| the table of the format | Excel and LibreOffice, which work it out again | see the table below |
| the figures, as values in the cells | every reader | always |

| A table leaves as its figures alone, for another program | Why |
|---|---|
| a field groups by year, quarter, month or day | Excel groups dates in a hidden copy of the source, which no file of Ambre holds |
| no field under Rows, no value, or several values under a field of Columns | Excel gives it other lines |
| several values, in an OpenDocument file | Calc adds a line over them |
| a column of the source with no title, or two with one title | Excel refuses such a source |
| a filter on a column that groups nothing, and no free line over the table | the program shows the filter there |
| a filter that leaves a date out | the file spells a date apart from its number |

**A table of another program** lands once every cell of the file stands. Ambre works it out and
compares each figure and each label with the cells of the file. A single difference leaves the cells
of the file, with no table over them.

**Code:** `ambre_trame::logic::pivot` holds the labels, the pass, the table and the order of the tables.
`ambre_trame::logic::formula::placed` holds the cells they work out. `ambre_xlsx::pivot` holds the two
file formats.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| Insert a pivot table | a form of the source and the place, a new sheet proposed (`PIVOT-019`) |
| Rows, Columns, Values, Filters, in the panel | four lists with an Add button, no drag needed (`PIVOT-022`) |
| the order of a field | A to Z or Z to A, for dates the oldest or the newest first (`PIVOT-022`) |
| the figure of a value | sum, count, average, smallest, largest, each one as a share of the total or not (`PIVOT-022`) |
| Totals | the subtotals and the totals, shown or not (`PIVOT-022`) |
| Empty C4, on a stopped table | the cell in the way emptied as one undo step, and the table back (`PIVOT-013`) |
| a key on a figure | a refusal that names the source (`PIVOT-025`) |

**The titles of a table with a field under Columns.** Both forms take the same lines, so no line of
figures moves when a second figure comes or goes.

| State | The first line | The lines under it |
|---|---|---|
| one figure | the name of the figure in the corner, then the title of each field of Columns | the labels, with the titles of Rows beside the inner ones (`PIVOT-035`) |
| several figures | the labels, after the title of the field they come from | the names of the figures, with the titles of Rows beside them (`PIVOT-035`) |

**A chart over a table** takes a label as a name, even a month, which is a number. It skips the lines
over the inner labels of a table of one figure.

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
