# AMBRE -- FEATURE: CONFIGURING A PROSE TABLE

**Type:** Vertical (feature)

> How a writer sets up a table: its size, its cells and borders, its rows and columns, its header
> and its place. The cell controls are the ones of Trame, drawn by one shared
> component; the table stays a Prose table.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The shared controls are
`1-Foundations/ambre-spec-cell-controls.md`; the table model is `features/ambre-spec-prose-tables.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-433` | `INV` | A selection of cells MUST NOT be written to the document. | this spec section 3, the selection | `ambre_prose::ui::cell_selection::tests::a_selection_of_cells_writes_nothing` | none | verified |
| `PROSE-FEAT-434` | `INV` | A selection of cells MUST be a rectangle of the grid, grown to hold each merged region it touches. | this spec section 3, the selection | `ambre_prose::ui::cell_selection::tests::a_selection_of_cells_grows_to_hold_each_region_it_touches` | none | verified |
| `PROSE-FEAT-435` | `CONC` | Two peers that draw one edge of one cell at the same moment MUST end on the width, the line and the colour of one write, never a blend. | this spec section 3, the stored edge; `2-Trame/features/ambre-spec-trame-cell-styles.md section 5` | `ambre_prose::logic::convergence_tests::two_pens_on_one_edge_at_once_end_on_one_whole_pen` | none | verified |
| `PROSE-FEAT-436` | `INV` | An edge that stores no line of its own MUST read as a solid line of its stored width and the stored colour of the cell. | this spec section 3, the stored edge; `ambre-spec-prose-schema.md section 3` | `ambre_prose::logic::table_borders::tests::an_older_peer_reads_the_width_and_the_colour_of_each_edge` | none | verified |
| `PROSE-UI-472` | `OBS` | With the caret in a cell, the panel MUST show the sections of a caret, then Cell, then Rows and columns and Table, folded, then Page, folded. | this spec section 4, the panel; `PROSE-UI-309`; `PROSE-UI-310` | `ambre_prose::tests::chrome_table::a_caret_in_a_cell_adds_cell_then_the_folded_table_sections`; `ambre_prose::ui::panel::tests::a_caret_in_a_cell_adds_the_cell_then_the_folded_table_sections` | none | verified |
| `PROSE-UI-473` | `OBS` | Over a selection of cells, the panel MUST show Cell and Rows and columns, open, then Table, Text and Paragraph, folded. | this spec section 4, the panel | `ambre_prose::tests::chrome_table::a_selection_of_cells_opens_cell_and_rows_and_columns`; `ambre_prose::ui::panel::tests::a_selection_of_cells_opens_cell_and_rows_and_columns` | none | verified |
| `PROSE-UI-474` | `OBS` | Over a selected table, the panel MUST show Table and Cell, open, then Rows and columns, Text and Paragraph, folded. | this spec section 4, the panel | `ambre_prose::tests::chrome_table::a_selected_table_opens_table_and_cell`; `ambre_prose::ui::panel::tests::a_selected_table_opens_table_and_cell` | none | verified |
| `PROSE-UI-475` | `OBS` | The head of the panel MUST read `Cells` over the words and the cells of a selection of cells, and `Table` over the rows and columns of a selected table. | this spec section 4, the panel; `CHROME-241` | `ambre_prose::tests::chrome_table::a_selection_of_cells_opens_cell_and_rows_and_columns`; `ambre_prose::tests::chrome_table::a_selected_table_opens_table_and_cell`; `ambre_prose::ui::panel::tests::the_head_names_the_cells_or_the_table_and_counts_them` | none | verified |
| `PROSE-UI-477` | `OBS` | Each cell of a selection of cells MUST be drawn tinted over its whole box, with no text selection inside it. | this spec section 4, the selection | `ambre_prose::ui::paint::tests::a_selection_of_cells_tints_each_cell_whole_and_draws_no_text_selection` | none | verified |
| `PROSE-UI-478` | `OBS` | The context bar over a selection of cells MUST read Fill, Borders, Merge, a separator, Insert a row below, Insert a column to the right and Delete row. | this spec section 4, the context bar; `CHROME-208` | `ambre_prose::tests::chrome_table::the_bar_over_cells_reads_fill_borders_merge_then_the_lines`; `ambre_prose::ui::cell_selection::tests::the_bar_of_the_cells_has_a_place_while_cells_are_held` | none | verified |
| `PROSE-UI-479` | `OBS` | Whatever is selected in a cell, the context menu over it MUST list, after the clipboard, the row and column inserts and deletes, merge, unmerge, the three selects and Delete table. | this spec section 4, the context menu; `CHROME-179`; `CHROME-182` | `ambre_prose::tests::chrome_table::the_menu_of_a_cell_lists_the_table_after_the_clipboard`; `ambre_app::shell::prose_entries::the_menu_of_a_cell_lists_the_table_whatever_is_selected_in_it` -- wasm tier, over text and right after a merge; `ambre_app::shell::prose_entries::the_insert_entries_of_the_table_menu_act_at_the_caret` | none | verified |
| `PROSE-UI-480` | `OBS` | On a phone, a selection of cells MUST raise the quick sheet of `CHROME-474`, with the entries of the context bar. | this spec section 4, the phone; `CHROME-474` | `ambre_prose::tests::chrome_table::a_selection_of_cells_raises_the_quick_sheet` | none | verified |
| `PROSE-UI-481` | `OBS` | On a phone, a long press on a cell MUST open the context menu as a sheet. | this spec section 4, the phone; `CHROME-359` | `ambre_prose::ui::fling::tests::a_long_press_on_a_cell_asks_for_the_page_menu`; `ambre_prose::ui::fling::tests::a_short_tap_or_a_press_outside_a_table_asks_for_no_menu` | none | verified |
| `PROSE-UI-482` | `OBS` | The header rows of a table MUST be drawn again at the top of each page the table runs onto. | this spec section 3, the header rows; `features/ambre-spec-prose-pagination.md section 5` | `ambre_prose::ui::paint::tests::the_header_rows_are_drawn_again_on_each_page_the_table_runs_onto` | none | verified |
| `PROSE-UI-483` | `OBS` | A table MUST be drawn at the left, the centre or the right of the text column, as it stores. | this spec section 3, the place | `ambre_prose::logic::table_frame::tests::a_table_is_drawn_at_its_place` | none | verified |
| `PROSE-UI-484` | `OBS` | Each edge of a cell MUST be drawn in its own line, width and colour, on screen and in the PDF. | this spec section 3, the stored edge; `PROSE-UI-179` | `ambre_prose::ui::paint::tests::each_edge_draws_in_its_own_line_and_colour` | none | verified |
| `PROSE-UI-476` | `OBS` | The text bar, the page menu and the slash menu MUST stand beside text in a cell as beside a paragraph. | this spec section 4, the context bar; `PROSE-UI-419` | `ambre_prose::ui::caret_table::tests::the_format_bar_stands_over_a_selection_in_a_cell`; `ambre_prose::ui::caret_table::tests::the_page_menu_stands_beside_a_selection_in_a_cell`; `ambre_prose::ui::caret_table::tests::the_slash_menu_opens_under_a_line_in_a_cell` | none | verified |
| `PROSE-IO-180` | `IO` | A Word export then import MUST return each edge of a cell with its width, its line and its colour. | this spec section 3, Word and ODF; `PROSE-IO-171` | `ambre_prose::logic::interop::word::tests::a_word_round_trip_returns_each_edge_of_a_cell` | none | verified |
| `PROSE-IO-181` | `IO` | An OpenDocument export then import MUST return each edge of a cell with its width, its line and its colour. | this spec section 3, Word and ODF; `PROSE-IO-156` | `ambre_prose::logic::interop::word::tests::an_opendocument_round_trip_returns_each_edge_of_a_cell` | none | verified |
| `PROSE-IO-182` | `IO` | A Word or OpenDocument export then import MUST return the header rows of a table. | this spec section 3, Word and ODF | `ambre_prose::logic::interop::word::tests::a_round_trip_returns_the_header_rows` | none | verified |
| `PROSE-IO-183` | `IO` | A Word or OpenDocument export then import MUST return the place of a table on the page. | this spec section 3, Word and ODF | `ambre_prose::logic::interop::word::tests::a_round_trip_returns_the_place_of_a_table` | none | verified |
| `PROSE-IO-184` | `IO` | A Word or OpenDocument export MUST write the height a row keeps at least, as an import reads it. | this spec section 3, Word and ODF; `PROSE-IO-171` | `ambre_prose::logic::interop::word::tests::a_round_trip_returns_the_height_a_row_keeps` | none | verified |
| `PROSE-IO-185` | `IO` | A Word table style MUST land as the direct format of each cell it reaches. | this spec section 3, Word and ODF; `PROSE-IO-004` | `ambre_docx::fixtures::a_word_table_style_lands_as_the_format_of_each_cell` | none | verified |
| `PROSE-IO-179` | `IO` | A border line that Prose cannot draw MUST land as a solid line of its width. | this spec section 3, Word and ODF; `PROSE-IO-004` | `ambre_docx::fixtures::a_line_prose_cannot_draw_lands_as_a_solid_line_of_its_width` | none | verified |
| `PROSE-IO-186` | `IO` | A Word or OpenDocument export then import MUST return the fill of each cell. An HTML export MUST write it, and a Markdown export MUST report it. | this spec section 3, Word and ODF; `PROSE-IO-004` | `ambre_prose::logic::interop::word::tests::a_round_trip_returns_the_fill_of_a_cell`; `ambre_convert::engine::prose::html_write::tests::a_filled_cell_leaves_html_with_its_fill`; `ambre_convert::engine::prose::md_write::tests::a_filled_cell_is_reported_in_markdown` | none | verified |
| `PROSE-UI-485` | `OBS` | The table entry of the creation bar MUST open a grid of 10 columns by 8 rows that shades the size under the pointer and names it. | this spec section 4, the size picker | `ambre_prose::tests::chrome_table_picker::the_entry_opens_a_grid_that_shades_and_names_the_size` | none | verified |
| `PROSE-UI-486` | `OBS` | The slash item and the palette entry of a table MUST open the same picker, under the caret. | this spec section 4, the size picker; `CHROME-573` | `ambre_prose::tests::chrome_table_picker::the_picker_of_the_caret_hangs_where_the_view_puts_it`; `ambre_prose::ui::table_picker::tests::the_picker_opens_under_the_caret_and_a_pick_closes_it`; `ambre_prose::ui::input_tests::enter_erases_the_query_then_sends_one_command` | none | verified |
| `PROSE-UI-487` | `OBS` | Under the grid, the picker MUST offer a row count and a column count as two steppers, then Insert. | this spec section 4, the size picker | `ambre_prose::tests::chrome_table_picker::two_steppers_and_insert_follow_the_grid` | none | verified |
| `PROSE-UI-488` | `OBS` | On a phone, the picker MUST show the two steppers and Insert, with no grid. | this spec section 4, the phone; `CHROME-165` | `ambre_prose::tests::chrome_table_picker::on_a_phone_the_picker_shows_the_steppers_and_no_grid` | none | verified |
| `PROSE-UI-756` | `OBS` | Under the caret, the picker MUST stay whole in the window, at any width and in any locale. | this spec section 4, the size picker; `PROSE-UI-486` | `ambre_app::shell::prose_fit::the_size_picker_stays_in_the_window` -- wasm tier, a phone and a desk, each locale | none | verified |
| `PROSE-UI-489` | `OBS` | With the caret in a cell, the table entry MUST show disabled, its tooltip saying that a cell holds no table. | this spec section 4, the size picker; `PROSE-040` | `ambre_prose::tests::chrome_table_picker::in_a_cell_the_entry_shows_disabled`; `ambre_prose::ui::table_picker::tests::a_caret_in_a_cell_takes_no_table` | none | verified |
| `PROSE-UI-691` | `OBS` | Unmerge MUST be off over any cell that is not merged, and outside a table each command of a table MUST be off in the palette. | this spec section 4, the context menu; `CHROME-727` | `ambre_prose::ui::why_off::tests::a_command_of_a_table_asks_for_its_table`; `ambre_app::shell::prose_off::unmerge_asks_for_a_merged_cell` -- wasm tier, the palette, the panel and the menu | none | verified |
| `PROSE-UI-710` | `OBS` | A merge MUST be off over cells it joins none of: Merge under two cells, Merge horizontally under two columns, and Merge vertically under two rows. | this spec section 4, the context menu; `CHROME-727` | `ambre_prose::ui::why_off::tests::a_merge_asks_for_two_cells`; `ambre_app::shell::prose_off::unmerge_asks_for_a_merged_cell` -- wasm tier, the merge options of a caret in a cell | none | verified |
| `PROSE-UI-746` | `OBS` | The width and the height fields of a table MUST read in the measure system of the document locale, and follow it while their section stays open. | this spec section 4; `PROSE-UI-293` | `ambre_prose::tests::chrome_table::the_lengths_of_a_table_follow_the_measure_of_the_document` -- wasm tier, over cells and over a table: the units read `cm`, then `in`, then `cm` | none | verified |

### 1.2 Insert a table of a chosen size

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-437` | `POST` | A pick MUST insert a table of that many rows and columns after the block of the caret. | this spec section 3; `CHROME-254` | `ambre_prose::logic::table_pick::tests::a_pick_inserts_a_table_of_that_size_after_the_block_of_the_caret` | none | verified |
| `PROSE-FEAT-438` | `POST` | A new table MUST fill the width of the text column, every column one share of it. | this spec section 3, the width | `ambre_prose::logic::table_pick::tests::a_new_table_fills_the_text_column_in_equal_shares`; `ambre_prose::logic::table_frame::tests::a_table_fills_the_text_column_of_its_section` | none | verified |
| `PROSE-FEAT-439` | `POST` | The caret MUST land in the first cell of the new table. | this spec section 4, the size picker | `ambre_prose::logic::table_pick::tests::the_caret_lands_in_the_first_cell` | none | verified |
| `PROSE-UI-500` | `POST` | Text typed right after a pick MUST land in the first cell of the new table. | this spec section 4, the size picker; `PROSE-FEAT-439`; `PROSE-UI-183` | `ambre_prose::ui::input_tests::letters_typed_after_a_table_pick_land_in_its_first_cell`; `ambre_app::host::prose::view::tests::a_letter_after_a_table_pick_waits_for_the_table` -- wasm tier, a letter before the next frame; `ambre_belt::prose::tests::commands_typed_without_a_pause_all_land` -- browser tier | none | verified |
| `PROSE-UI-501` | `POST` | Enter with the picker open MUST insert a table of the size the picker shows, and close it. | this spec section 4, the size picker | `ambre_prose::ui::input_tests::enter_inserts_the_table_of_the_open_picker`; `ambre_prose::tests::chrome_table_picker::the_picker_hands_enter_the_size_it_shows` -- wasm tier; `ambre_app::host::prose::view::tests::enter_in_the_page_takes_the_size_the_picker_shows` -- wasm tier; `ambre_belt::prose::tests::commands_typed_without_a_pause_all_land` -- browser tier | none | verified |
| `PROSE-FEAT-440` | `FAIL` | Given more than 64 columns or more than 1 000 rows, the picker MUST refuse the size, name the bound and write nothing. | this spec section 3, the bounds; `PROSE-UI-240` | `ambre_prose::logic::table_pick::tests::a_size_past_the_bounds_writes_nothing`; `ambre_prose::ui::table_picker::tests::a_size_past_the_bounds_is_named_and_writes_nothing` | none | verified |
| `PROSE-FEAT-441` | `FRAME` | An insert MUST NOT change a block outside the new table. | this spec section 3 | `ambre_prose::logic::table_pick::tests::a_pick_inserts_a_table_of_that_size_after_the_block_of_the_caret` | none | verified |

### 1.3 Select cells, a row, a column or the table

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-442` | `POST` | A drag that leaves the cell it started in MUST select the rectangle of cells between the two cells. | this spec section 3, the selection | `ambre_prose::ui::cell_selection::tests::a_drag_out_of_its_cell_selects_the_rectangle_between_the_two_cells` | none | verified |
| `PROSE-FEAT-443` | `POST` | Shift with an arrow at the edge of the text of a cell MUST grow the selection into the next cell, as a selection of cells. | this spec section 3, the selection | `ambre_prose::ui::cell_selection::tests::shift_with_an_arrow_past_a_cell_grows_a_selection_of_cells` | none | verified |
| `PROSE-FEAT-444` | `POST` | Select row MUST select every cell of the rows the selection spans. | this spec section 3, the selection | `ambre_prose::ui::cell_selection::tests::select_row_column_and_table_take_in_every_cell_they_name` | none | verified |
| `PROSE-FEAT-445` | `POST` | Select column MUST select every cell of the columns the selection spans. | this spec section 3, the selection | `ambre_prose::ui::cell_selection::tests::select_row_column_and_table_take_in_every_cell_they_name` | none | verified |
| `PROSE-FEAT-446` | `POST` | Select table, or a press on the handle a table shows at its top left corner while it holds the caret, MUST select the whole table. | this spec section 3, the selection | `ambre_prose::ui::cell_selection::tests::select_row_column_and_table_take_in_every_cell_they_name`; `ambre_prose::ui::table_handle::tests::the_handle_shows_while_the_table_holds_the_caret`; `ambre_prose::ui::table_handle::tests::a_press_on_the_handle_selects_the_whole_table` | none | verified |
| `PROSE-FEAT-394` | `FRAME` | A selection of cells MUST NOT change the document. | this spec section 3, the selection | `ambre_prose::ui::cell_selection::tests::a_selection_of_cells_writes_nothing` | none | verified |

### 1.4 Format the selected cells

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-395` | `POST` | A fill, a vertical alignment or a padding MUST be written on each selected cell that no region covers. | this spec section 3; `CHROME-211` | `ambre_prose::logic::table_format::tests::a_cell_format_is_written_on_each_selected_cell_no_region_covers` | none | verified |
| `PROSE-FEAT-396` | `POST` | A horizontal alignment MUST be written on each paragraph of each selected cell. | this spec section 3, the alignment | `ambre_prose::logic::table_format::tests::a_horizontal_alignment_is_written_on_each_paragraph_of_each_cell` | none | verified |
| `PROSE-FEAT-397` | `POST` | A gesture of the cell section over a selection of cells MUST be one undo item. | this spec section 3; `features/ambre-spec-prose-undo.md section 2` | `ambre_prose::logic::table_format::tests::a_format_over_many_cells_is_one_undo_item` | none | verified |
| `PROSE-FEAT-398` | `FRAME` | A format MUST NOT write a cell outside the selection. | this spec section 3; `CHROME-649` | `ambre_prose::logic::table_format::tests::a_format_writes_no_cell_outside_the_selection` | none | verified |

**Frame:** `PROSE-FEAT-249`

### 1.5 Draw the borders of the selected cells

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-399` | `POST` | A preset MUST write the width, the line and the colour of the pen on each edge it names. | this spec section 3, the stored edge; `CHROME-644` | `ambre_prose::logic::table_borders::tests::all_borders_write_the_whole_pen_on_each_edge` | none | verified |
| `PROSE-FEAT-400` | `POST` | An edge between two selected cells MUST be written on both cells. | this spec section 3, the stored edge | `ambre_prose::logic::table_borders::tests::an_inner_edge_is_written_on_both_cells`; `ambre_app::shell::prose_paragraph::the_inner_borders_are_drawn_from_the_panel` -- wasm tier, from the list of borders | none | verified |
| `PROSE-FEAT-401` | `POST` | Clear borders MUST remove the four edges of each selected cell. | this spec section 3, the stored edge; `CHROME-644` | `ambre_prose::logic::table_borders::tests::clear_borders_removes_the_four_edges` | none | verified |

**Frame:** `CHROME-647`; `PROSE-FEAT-398`

### 1.6 Size a column or a row

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-402` | `POST` | A width typed in the column field MUST be written on each column the selection spans. | this spec section 3, the width | `ambre_prose::logic::table_format::tests::a_typed_width_is_written_on_each_column_the_selection_spans` | none | verified |
| `PROSE-FEAT-403` | `POST` | A drag on the bottom edge of a row MUST write the height the row keeps at least. | this spec section 3, the height | `ambre_prose::logic::table_format::tests::a_row_height_is_written_on_each_row_the_selection_spans` | none | verified |
| `PROSE-FEAT-404` | `POST` | A height typed in the row field MUST be written on each row the selection spans. | this spec section 3, the height | `ambre_prose::logic::table_format::tests::a_row_height_is_written_on_each_row_the_selection_spans` | none | verified |
| `PROSE-FEAT-405` | `POST` | Distribute columns MUST give each column the selection spans the mean of their widths. | this spec section 3, the width | `ambre_prose::logic::table_format::tests::distribute_gives_each_column_the_mean_of_their_widths` | none | verified |
| `PROSE-FEAT-406` | `FAIL` | Given a width under 0.5 cm, the field MUST refuse it, keep the stored width and say why. | this spec section 3, the bounds | `ambre_prose::logic::table_format::tests::a_width_under_half_a_centimetre_is_refused` | none | verified |
| `PROSE-FEAT-407` | `FRAME` | A size MUST NOT change the text of a cell, the merge map or a column or row the selection does not span. | this spec section 3, the width | `ambre_prose::logic::table_format::tests::a_size_moves_no_text_no_merge_and_no_other_line` | none | verified |

### 1.7 Merge across or down

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-408` | `POST` | Merge across MUST merge the selected cells of each row into one region per row. | this spec section 3, the merges; `CHROME-419` | `ambre_prose::logic::tables::tests::merge_across_writes_one_region_per_row_and_gathers_each_row` | none | verified |
| `PROSE-FEAT-409` | `POST` | Merge down MUST merge the selected cells of each column into one region per column. | this spec section 3, the merges; `CHROME-419` | `ambre_prose::logic::tables::tests::merge_down_writes_one_region_per_column` | none | verified |
| `PROSE-FEAT-410` | `POST` | Merge across or down MUST gather the text of the cells each region covers into its anchor cell, as a merge does. | this spec section 3, the merges; `PROSE-FEAT-046` | `ambre_prose::logic::tables::tests::merge_across_writes_one_region_per_row_and_gathers_each_row` -- each row gathers into its own anchor | none | verified |
| `PROSE-FEAT-411` | `FRAME` | A merge across or down MUST NOT change a region outside the selection, or the text of a cell. | this spec section 3, the merges | `ambre_prose::logic::tables::tests::merge_across_leaves_a_region_outside_the_selection` | none | verified |

### 1.8 Insert or delete the rows or columns of the selection

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-412` | `POST` | An insert above or below MUST insert one row for each row the selection spans. | this spec section 3, the structure | `ambre_prose::logic::table_lines::tests::an_insert_puts_one_row_for_each_row_the_selection_spans`; `ambre_app::shell::prose_entries::the_insert_entries_of_the_table_menu_act_at_the_caret` | none | verified |
| `PROSE-FEAT-413` | `POST` | An insert left or right MUST insert one column for each column the selection spans. | this spec section 3, the structure | `ambre_prose::logic::table_lines::tests::an_insert_puts_one_column_for_each_column_the_selection_spans`; `ambre_app::shell::prose_entries::the_insert_entries_of_the_table_menu_act_at_the_caret` | none | verified |
| `PROSE-FEAT-414` | `POST` | Delete row MUST delete every row the selection spans, in one undo item. | this spec section 3, the structure | `ambre_prose::logic::table_lines::tests::delete_row_removes_every_row_the_selection_spans_in_one_undo_item`; `ambre_app::shell::prose_entries::a_letter_typed_after_a_row_or_a_column_is_deleted_stays_in_the_table` | none | verified |
| `PROSE-FEAT-415` | `POST` | Delete column MUST delete every column the selection spans, in one undo item. | this spec section 3, the structure | `ambre_prose::logic::table_lines::tests::delete_column_removes_every_column_the_selection_spans_in_one_undo_item`; `ambre_app::shell::prose_entries::a_letter_typed_after_a_row_or_a_column_is_deleted_stays_in_the_table` | none | verified |
| `PROSE-FEAT-431` | `POST` | A delete of a header row MUST lower the count of header rows by one. | this spec section 3, the header rows | `ambre_prose::logic::table_frame::tests::a_header_row_inserted_or_deleted_moves_the_count` | none | verified |
| `PROSE-FEAT-432` | `POST` | A row inserted above the last header row MUST raise the count of header rows by one. | this spec section 3, the header rows | `ambre_prose::logic::table_frame::tests::a_header_row_inserted_or_deleted_moves_the_count` | none | verified |

**Frame:** `PROSE-FEAT-234`; `PROSE-FEAT-238`

### 1.9 Repeat the header rows

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-489` | `POST` | After Delete row or Delete column, the caret MUST land in the cell that took the place of the first one deleted, else in the last row or column. | this spec section 3, the structure | `ambre_prose::logic::table_lines::tests::a_deleted_line_puts_the_caret_in_the_cell_that_took_its_place`; `ambre_app::shell::prose_entries::a_letter_typed_after_a_row_or_a_column_is_deleted_stays_in_the_table` -- wasm tier, from the menu entries; `ambre_prose::ui::input_tests::a_caret_in_a_cell_deletes_and_never_goes_missing` | none | verified |
| `PROSE-FEAT-416` | `POST` | Repeat header rows MUST mark as header rows every row from the first of the table to the last the selection spans. | this spec section 3, the header rows | `ambre_prose::logic::table_frame::tests::repeat_header_rows_marks_the_top_rows_through_the_selection` | none | verified |
| `PROSE-FEAT-417` | `POST` | The same command over a header row MUST mark no header row. | this spec section 3, the header rows | `ambre_prose::logic::table_frame::tests::repeat_header_rows_marks_the_top_rows_through_the_selection` | none | verified |
| `PROSE-FEAT-418` | `FRAME` | Marking the header rows MUST NOT change the text, the format or the grid of a cell. | this spec section 3, the header rows | `ambre_prose::logic::table_frame::tests::repeat_header_rows_marks_the_top_rows_through_the_selection` | none | verified |

### 1.10 Set the width and the place of the table

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-419` | `POST` | A table width MUST scale every column to it, each keeping its share. | this spec section 3, the width | `ambre_prose::logic::table_frame::tests::a_table_width_scales_every_column_and_keeps_its_share` | none | verified |
| `PROSE-FEAT-420` | `POST` | Full width MUST scale every column so that the table fills the text column. | this spec section 3, the width | `ambre_prose::logic::table_frame::tests::full_width_fills_the_text_column`; `ambre_prose::logic::table_frame::tests::a_table_fills_the_text_column_of_its_section` | none | verified |
| `PROSE-FEAT-421` | `POST` | A place MUST store the table at the left, the centre or the right of the text column. | this spec section 3, the place | `ambre_prose::logic::table_frame::tests::a_place_is_stored_and_moves_no_width` | none | verified |
| `PROSE-FEAT-422` | `FAIL` | Given a width past the text column, the field MUST refuse it, keep the stored widths and name the widest width. | this spec section 3, the bounds; `PROSE-IO-151` | `ambre_prose::logic::table_frame::tests::a_width_past_the_text_column_is_refused` | none | verified |
| `PROSE-FEAT-423` | `FRAME` | A width or a place MUST NOT change the text, the format of a cell or the merge map. | this spec section 3, the width | `ambre_prose::logic::table_frame::tests::a_width_or_a_place_moves_no_text_and_no_merge`; `ambre_prose::logic::table_frame::tests::a_place_is_stored_and_moves_no_width` | none | verified |

### 1.11 Delete the table

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-424` | `POST` | Delete table, or Backspace or Delete over a selected table, MUST remove the table and every block under it. | this spec section 3, the structure | `ambre_prose::logic::table_lines::tests::delete_table_removes_it_and_no_other_block`; `ambre_prose::ui::cell_selection::tests::backspace_and_delete_over_a_selected_table_delete_it` | none | verified |
| `PROSE-FEAT-425` | `POST` | After a delete, the caret MUST land at the start of the block after the table, else at the end of the block before it. | this spec section 3, the structure | `ambre_prose::logic::table_lines::tests::after_a_delete_the_caret_lands_beside_the_table`; `::after_a_delete_the_caret_never_lands_in_a_note` | none | verified |
| `PROSE-FEAT-426` | `FRAME` | A delete of the table MUST NOT change a block outside the table. | this spec section 3, the structure | `ambre_prose::logic::table_lines::tests::delete_table_removes_it_and_no_other_block` | none | verified |

### 1.12 Clear the selected cells

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-427` | `POST` | Backspace or Delete over a selection of cells MUST leave each selected cell holding one empty paragraph. | this spec section 3, the structure | `ambre_prose::logic::table_lines::tests::clearing_cells_leaves_one_empty_paragraph_and_keeps_the_rest`; `ambre_prose::ui::cell_selection::tests::backspace_and_delete_over_cells_empty_them` | none | verified |
| `PROSE-FEAT-428` | `FRAME` | Clearing cells MUST NOT change the grid, the widths, the merge map or the format of a cell. | this spec section 3, the structure | `ambre_prose::logic::table_lines::tests::clearing_cells_leaves_one_empty_paragraph_and_keeps_the_rest` | none | verified |
| `PROSE-FEAT-490` | `FRAME` | Every cell MUST hold a paragraph, whatever a deletion crosses, whatever two people delete at once, and in a document opened without one. | this spec section 3, the structure; `PROSE-101` | `ambre_prose::ui::input_tests::race::a_deletion_across_the_edge_of_a_cell_empties_no_cell_of_its_paragraph` -- from the keys, both ways, and typed over; `::a_cell_that_lost_its_paragraph_takes_letters_again_at_the_opening`; `::a_cell_two_people_empty_between_them_keeps_one_paragraph` | none | verified |

### 1.13 Move between the cells with the keyboard

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-429` | `POST` | An arrow that leaves the text of a cell MUST put the caret in the next cell in its direction. | this spec section 4, the keys | `ambre_prose::ui::caret_table_tests::an_arrow_past_the_text_of_a_cell_lands_in_the_next_cell_that_way`; `::left_and_right_walk_the_cells_in_reading_order`; `::down_in_a_cell_walks_its_blocks_then_the_cell_below` | none | verified |
| `PROSE-FEAT-430` | `POST` | Ctrl with Tab in a cell MUST insert a tab character at the caret. | this spec section 4, the keys; `features/ambre-spec-prose-tabs.md` | `ambre_prose::ui::caret_table_tests::ctrl_tab_in_a_cell_types_a_tab_and_stays_the_browsers_elsewhere`; `ambre_prose::ui::input_tests::the_page_reads_tab_and_leaves_ctrl_tab` | none | verified |

**Frame:** `PROSE-FEAT-051`

* **Budget.** none of its own: a table is laid out with its page, under the pagination row of
  `ambre-spec-budgets.md section 1`. The bounds of section 3 keep a picked table inside it.
* **Boundary.** none of its own: each change is a block attribute, sealed by `ZK-001` before it
  leaves the client.
* **Verification.** 87 `verified`. Every gesture of section 3 is built as a command, and the view
  tints the selection of cells. The panel, the bar, the menu and the size picker show the table, and
  Word and OpenDocument carry it. The keys of section 4 walk and type in a cell. The table model
  under it is held by `features/ambre-spec-prose-tables.md`.

---

## 2. WHAT EACH USER SEES

Two peers in one table. No test plays a row yet.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| draws a red bottom edge on a cell | draws a dashed top edge on the cell under it | the two edges, one on each cell | both lines on the one boundary, one drawn over the other | not built |
| draws a red edge on a cell | draws a blue dotted edge on the same edge at the same moment | one of the two edges, whole | the same edge on both screens, never red and dotted | not built |
| draws Outline over rows 1 to 3 | inserts a row between rows 2 and 3 | the outline, and a new row with no side edge | a gap in the outline at the new row, on both screens | not built |
| marks rows 1 and 2 as header rows | deletes row 1 at the same moment | a count of two, and row 1 gone | the former rows 2 and 3 repeated on each page, on both screens | not built |
| sets the table to the centre | sets the table to full width | both: the place and the new widths | a full-width table on both screens; the place shows once the table is narrower | not built |

---

## 3. MODEL

**Containers.** None of its own. This feature writes the attributes of the Table, TableRow and
TableCell blocks, declared in `ambre-spec-prose-schema.md section 3`. It adds four keys to that table:

| Block | Key | Holds |
|---|---|---|
| Table | `ta` | the place on the page, `u8`: 0 left, 1 centre, 2 right; absent reads left |
| Table | `hr` | the count of header rows, `u8`; absent reads none |
| TableCell | `et`, `eb`, `el`, `er` | one edge each: its width, its line and its colour, in one string value |

**The stored edge.** One value holds the width, the line and the colour of one edge. A
concurrent write then wins whole, never in parts (`PROSE-FEAT-435`). This is the reason Trame keeps
one register per cell (`2-Trame/features/ambre-spec-trame-cell-styles.md section 5`). The older keys
`bt`, `bb`, `bl`, `br` and `bc` stay written beside it. An older peer then draws a solid edge of the
right width and colour, and a newer peer reads the edge key first (`PROSE-FEAT-436`).

**The selection.** A selection of cells is view state, as a text selection is (`PROSE-FEAT-433`).
It holds two corner cells, the anchor and the focus. It reads as the rectangle between them, grown
to hold each region it touches (`PROSE-FEAT-434`). A selected row, a selected column and a selected
table are the same shape with one corner at an edge of the grid.

**The commands** (`ambre_prose::message`). Each one is one commit, so one undo item
(`PROSE-FEAT-397`).

| Shape | Behaviour |
|---|---|
| `FormatTableCells { table_id, start, end, format }` | a fill, a vertical alignment, a padding or a horizontal alignment, on each cell of the rectangle |
| `DrawTableBorders(TableBorders { table_id, start, end, preset, pen })` | each edge the shared resolver names (`CHROME-637`), on both cells of an inner edge |
| `MergeTableCells { table_id, start, end, mode }` | `mode` reads All, Across or Down; All is the merge of `features/ambre-spec-prose-tables.md` |
| `SizeTableCols { table_id, first, last, size }` | one width on each column, or the mean of their widths |
| `ResizeTableRows { table_id, first, last, height }` | the height each row keeps at least |
| `SetTableWidth { table_id, width }` | scales every column; `None` fills the text column |
| `SetTablePlace { table_id, place }` | left, centre or right |
| `RepeatHeaderRows { table_id, through }` | the rows from the first to `through`, or none when `through` is a header row |
| `PickTable { after_id, rows, cols }` | a table of that size after the block, filling the text column, the caret in its first cell |
| `DeleteTable { table_id }` | the table and every block under it |
| `InsertTableLines { table_id, start, end, side }` | one row for each row the rectangle spans, above or below, or one column for each column, left or right |
| `DeleteTableLines { table_id, start, end, axis }` | every row or every column the rectangle spans |
| `ClearTableCells { table_id, start, end }` | one empty paragraph in each cell |

`format`, `preset` and `pen` take the values of `ambre-core` that the shared controls write
(`1-Foundations/ambre-spec-cell-controls.md section 2`). A gesture over several rows or columns
is one command and one commit (`PROSE-FEAT-412` to `PROSE-FEAT-415`). It reuses the write half of
each command of `features/ambre-spec-prose-tables.md section 3`.

**The alignment.** Word and OpenDocument align the paragraph, never the cell. So the horizontal
alignment of a cell is the alignment of each paragraph in it (`PROSE-FEAT-396`). The panel reads it
as one value when every paragraph of the selection agrees, and mixed otherwise (`CHROME-210`).

**The width.** A table stores its column widths and no width of its own. Its width is their sum. A
new table fills the text column, as a Word and a Docs table do (`PROSE-FEAT-438`). A table width
scales each column and keeps its share (`PROSE-FEAT-419`).

**The height.** A row stores the height it keeps at least (`rh`), which only an import writes
today. A drag on the bottom edge of a row and the row field write it too (`PROSE-FEAT-403`). A row
still grows to hold its content. An exact height, which clips its content, is not offered.

**The merges.** Across and Down write one region per row or per column. Each region is a merge of
`features/ambre-spec-prose-tables.md section 3`. The blocks of each covered cell move into the
anchor cell, one cell after the other, as Word and Docs do (`PROSE-FEAT-046`,
`PROSE-FEAT-410`). A covered cell keeps one empty paragraph. Trame keeps its refusal: a sheet cell
holds one value.

**The header rows.** The header rows are the first rows of the table, so the table stores a count
alone. Word holds the same rule: `w:tblHeader` repeats only the rows at the top. The page breaker
draws them again at the top of each page the table runs onto (`PROSE-UI-482`). Header rows
taller than half the body are not drawn again: that page would hold little else. A page that cuts
inside the header rows draws none either.

A delete or an insert inside the header rows moves the count with it (`PROSE-FEAT-431`, `PROSE-FEAT-432`).

**The place.** The place moves the table inside the text column. It never moves it past a margin.

**The bounds.**

| Bound | Value | Why |
|---|---|---|
| columns of a picked table | 64 | a pasted table wider than 64 columns lands as cells (`PROSE-UI-240`); a pick stays inside what a paste admits |
| rows of a picked table | 1 000 | a table of 1 000 rows lays out within the pagination row of `ambre-spec-budgets.md section 1`; a longer one is an import, not a pick |
| narrowest column | 0.5 cm | the width of one character at 11 pt plus the default padding on both sides |
| widest table | the text column | an import scales a wider grid down to it (`PROSE-IO-151`) |

**The structure.** A delete of the table removes its node, so its rows and cells go with it
(`PROSE-FEAT-424`). A clear keeps each cell and replaces its blocks by one empty paragraph
(`PROSE-FEAT-427`).

A caret stands in a paragraph, so a cell is never without one (`PROSE-FEAT-490`). A deletion that
crosses the edge of a cell joins nothing across it. What the selection left on each side stays
there, and a cell taken whole keeps its first paragraph, empty. Two people can still empty a cell
between them. Each peer then grows a paragraph in it, and one of the two stays on both sides.

**Word and ODF.** What each property becomes on the way out, and what an import reads.

| Property | Word | OpenDocument |
|---|---|---|
| fill | `w:shd` on `w:tcPr` | `fo:background-color` |
| an edge | `w:tcBorders`: `w:sz`, `w:val`, `w:color` per edge | `fo:border-top` and its three twins |
| vertical alignment | `w:vAlign` | `style:vertical-align` |
| padding | `w:tcMar` | `fo:padding` |
| horizontal alignment | `w:jc` of each paragraph | `fo:text-align` of each paragraph |
| column widths | `w:gridCol` | `style:column-width` |
| row height | `w:trHeight`, `w:hRule="atLeast"` | `style:min-row-height` |
| merges | `w:gridSpan`, `w:vMerge` | `table:number-columns-spanned`, `table:number-rows-spanned` |
| header rows | `w:tblHeader` on each header row | `table:table-header-rows` |
| place | `w:jc` on `w:tblPr` | `table:align` |
| a table style | read: flattened to each cell (`PROSE-IO-185`); never written | read: the automatic style; never written |

A line Word draws and Prose does not, a wave or a triple line, lands as a solid line of its width
(`PROSE-IO-179`). The import report names it (`PROSE-IO-004`). A fill leaves HTML as the
`background-color` of its cell. Markdown has no fill, so its export reports one (`PROSE-IO-186`).

**Code:** the commands extend `crates/ambre-prose/src/logic/tables.rs`. The panel sections extend
`crates/ambre-prose/src/chrome/panel.rs` and mount the shared component of `ambre-chrome`.

---

## 4. SURFACE

Each gesture has one home, the context panel, by `ambre-spec-shell.md section 2`. The creation bar
inserts the table. The context bar, the context menu and the palette reach the controls of the
panel.

**The size picker.** The table entry of the creation bar opens a grid of 10 columns by 8 rows. The
pointer shades the size under it and the picker names it, as `3 x 4`. Word and Google Docs open the
same grid, of 10 by 8 (`PROSE-UI-485`). Two steppers under the grid take a larger size, and a
keyboard user takes them in place of the grid (`PROSE-UI-487`).

The slash item `/table` and the palette open the same picker under the caret (`PROSE-UI-486`). Near
an edge the picker steps back into the window, and on a phone it is a sheet at the bottom
(`PROSE-UI-756`).

The caret lands in the first cell, so typing starts there (`PROSE-FEAT-439`). Text typed before the
table exists waits for that cell (`PROSE-UI-500`).

Enter inserts the table and closes the picker, whether the focus is in the page or in the field of a
stepper (`PROSE-UI-501`). It takes the size the grid names under the pointer, or the steppers' size.
A size past the bounds writes nothing (`PROSE-FEAT-440`).

**The panel.** Three states add sections to the states of
`features/ambre-spec-prose-toolbar.md section 3`:

| State | Sections, in order | Rows |
|---|---|---|
| the caret in a cell | the sections of a caret, Cell, then Rows and columns and Table folded, then Page folded | `PROSE-UI-472` |
| a selection of cells | Cell and Rows and columns, then Table, Text and Paragraph folded | `PROSE-UI-473` |
| a selected table | Table and Cell, then Rows and columns, Text and Paragraph folded | `PROSE-UI-474` |

The sections:

| Element | Rows | Drawn by |
|---|---|---|
| Cell | Fill, Borders, Alignment (left, centre, right, justify), Vertical, Merge, then Padding | the shared component (`CHROME-651`); Padding is Prose's own row (`CHROME-640`) |
| Rows and columns | the Row group and the Column group (`CHROME-643`), then Size: the column width, the row height (`CHROME-650`), and Distribute columns | the shared component; Distribute columns is Prose's own |
| Table | Width (full width, or a length), Place (three icons), Repeat header rows (a toggle), Select row, Select column, Select table, then Delete table | Prose (`PROSE-FEAT-419`, `PROSE-FEAT-420`, `PROSE-FEAT-446`, `PROSE-FEAT-424`) |

A caret in a cell leads with its text, so its cell sections close the panel, folded but for Cell.
A selection of cells leads with the cell. A selected table leads with the table. A length reads in
the measure of the document locale, as an indent does (`PROSE-UI-746`).

**The context bar.** A selection of cells shows Fill, Borders and Merge, then Insert a row below,
Insert a column to the right and Delete row (`PROSE-UI-478`). Docs and Word put the same formats and
the same three structure gestures first on a selected cell. The text bar keeps a text selection
inside one cell. It stands over that text, as the page menu and the slash menu stand beside it
(`PROSE-UI-476`).

**The context menu.** The clipboard comes first. The four inserts follow, then Delete row and
Delete column, Merge cells and Unmerge, the three selects and Delete table (`PROSE-UI-479`). Each
entry is a control of the panel (`CHROME-208`). Text selected inside the cell keeps the entries of
its marks, its link and its comment, before those of the table.

**The selection.** A drag across two cells selects cells (`PROSE-FEAT-442`). Shift with an arrow
past the text of a cell does the same (`PROSE-FEAT-443`). A press on the top edge of a column or
the left edge of a row selects it. The handle at the top left corner selects the table, and shows
while the table holds the caret, never on a hover alone (`CHROME-183`).

**The keys.**

| Key | Behaviour |
|---|---|
| Tab, Shift with Tab | the next or the previous cell; a new row past the last (`features/ambre-spec-prose-tables.md section 4`) (`PROSE-UI-567`, `PROSE-UI-568`, `PROSE-UI-572`) |
| Ctrl with Tab | a tab character in the cell (`PROSE-FEAT-430`), as Word binds it. A browser tab that keeps the chord for itself never hands it to the page |
| an arrow past the text of a cell | the next cell in that direction (`PROSE-FEAT-429`) |
| Shift with an arrow past the text of a cell | a selection of cells (`PROSE-FEAT-443`) |
| Backspace or Delete over cells | the cells emptied (`PROSE-FEAT-427`) |
| Backspace or Delete over a selected table | the table deleted (`PROSE-FEAT-424`) |

**The phone.** A selection of cells raises the quick sheet of Trame (`PROSE-UI-480`). A long press
on a cell opens the context menu as a sheet (`PROSE-UI-481`). The picker shows its two steppers
alone, since a finger has no hover (`PROSE-UI-488`). A drag on an edge is too fine for a finger, so
the phone sizes through the fields of the Size group.

**Collaboration and undo.** Each gesture is one commit and one undo item (`PROSE-FEAT-397`). A peer
sees the result as any block change. A peer does not see the cells another peer selected: the
presence of a peer carries a text range alone (section 6).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The cell controls of Trame, shared | a table toolbar of its own in Prose | two looks of one gesture drift. The owner asked for one set, and `1-Foundations/ambre-spec-cell-controls.md` holds it |
| The panel is the home | a ribbon tab of table tools, as Word shows | the shell lays out no docked toolbar (`ambre-spec-shell.md section 2`) |
| One value per edge | a key for the line and a key for the colour of each edge | two keys race apart: one peer's colour lands with the other's line, an edge neither drew |
| One value per edge | one colour per cell for its four edges | a Word or ODF cell holds a colour per edge, so the round trip loses it, and a coloured top over a black bottom has no shape |
| A count of header rows | a flag on each row | Word repeats only the rows at the top. A flag on a middle row has no reading, and a count cannot hold one |
| The width is the sum of the columns | a stored table width beside the columns | two numbers for one fact drift on the first column resize |
| The minimum height of a row | an exact height that clips | a clipped cell hides text a peer typed, with no gesture that shows it |
| A merge across or down is many merges | a merge mode stored on the region | the region stays two corners (`PROSE-009`); a mode would be a second fact to converge |
| A table style flattened on import | a table style gallery | a style needs a model of its own, conditional parts and a picker; no MVP or V1 story asks for one |
| Split a cell into a grid of cells | a split that adds cells inside one cell | a Prose row holds one cell per column (`PROSE-FEAT-227`). Unmerge is the split the model admits |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A peer's cell selection is not drawn.** The presence of a peer carries a text range
  (`1-Foundations/ambre-spec-presence.md`). Drawing a rectangle of cells needs a second shape there.
* **The header count does not follow a concurrent insert.** A row inserted above the last header
  row by another peer pushes the last header row out. No row rules it.
* **Two facing edges of different colours are drawn one over the other.** No row says which wins.
  Word draws the heavier.
* **Text wrapped around a table is left out.** A table is a block, as a picture is
  (`features/ambre-spec-prose-images.md`).
* **Banded rows and table styles are left out.** An import flattens them (`PROSE-IO-185`).
* **An auto width that fits the content is left out.** A table is full width, or the width a user
  types.
* **Sort and formulas in a table are left out.** Trame holds them; a Prose cell holds text.
