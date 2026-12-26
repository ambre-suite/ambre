# AMBRE -- FEATURE: TABLES

**Type:** Vertical (feature)

> A grid of cells inside the document. Cells hold ordinary text and ordinary paragraphs, and a
> merged region is described by its two corners. A row inserted at the same moment widens the
> region instead of tearing it.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-009` | `INV` | A merged region MUST be held as its two corner cells alone: a row count, a column count and a grid position MUST NOT be stored, and the span MUST be worked out from the grid the table has now. | this spec section 3; `ambre-spec-prose-schema.md section 3` | `ambre_prose::logic::tables::tests::a_region_is_stored_as_two_corners_and_a_stamp_alone`; `::a_region_a_delete_crosses_keeps_its_corners_and_narrows` | none | verified |
| `PROSE-FEAT-227` | `INV` | Every table command MUST leave each row of its table holding one cell per column. | this spec section 3 | `ambre_prose::logic::tables::tests::a_new_table_holds_one_cell_per_column_in_every_row`; `::every_table_command_leaves_every_row_one_cell_per_column` | none | verified |
| `PROSE-FEAT-044` | `INV` | The stored column widths MUST hold exactly one entry per column. | this spec section 3 | `ambre_prose::logic::tables::tests::every_table_command_leaves_every_row_one_cell_per_column`; `::a_column_insert_splices_one_width_beside_the_cells`; `::a_column_delete_removes_one_width_beside_the_cells` | none | verified |
| `PROSE-FEAT-228` | `INV` | A table of no columns MUST NOT exist. | this spec section 3 | `ambre_prose::logic::tables::tests::a_table_of_no_row_or_no_column_is_refused`; `::deleting_the_last_column_deletes_the_table`; `::deleting_the_last_row_deletes_the_table` | none | verified |
| `PROSE-FEAT-229` | `INV` | Which regions stand MUST be decided by the merge map and the liveness of the cells alone. | this spec section 3 | `ambre_prose::logic::tables::tests::the_regions_that_stand_are_decided_by_the_records_and_the_grid` | none | verified |
| `PROSE-FEAT-017` | `CONC` | A row or column insert MUST converge with a concurrent edit inside the table. | this spec section 3 | `ambre_prose::logic::convergence_tests::a_row_insert_and_a_concurrent_edit_in_the_table_converge`; `::a_column_insert_and_a_concurrent_edit_in_the_table_converge` | none | verified |
| `PROSE-FEAT-230` | `CONC` | A row or column inserted between a region's two corners MUST leave one region on those same two corners, widened by what fell between them. | this spec section 3 | `ambre_prose::logic::convergence_tests::a_row_inserted_between_the_corners_widens_the_region_on_both_peers`; `::a_column_inserted_between_the_corners_widens_the_region_on_both_peers` | none | verified |
| `PROSE-FEAT-050` | `CONC` | Two merges covering one cell at the same moment MUST resolve to a single region, identically on every peer. | this spec section 3 | `ambre_prose::logic::convergence_tests::two_merges_over_one_cell_at_once_resolve_to_one_region_on_both_peers` | none | verified |
| `PROSE-UI-147` | `OBS` | A covered cell MUST NOT be painted: a region MUST be drawn as one cell. | this spec section 3 | `ambre_prose::ui::paint::tests::a_merged_region_is_drawn_as_one_cell_and_a_covered_cell_not_at_all` | none | verified |
| `PROSE-UI-179` | `OBS` | A cell MUST be painted with its stored fill, its four border widths and its border colour. | this spec section 3; `ambre-spec-prose-schema.md section 3` | `ambre_prose::ui::paint::tests::a_cell_draws_its_fill_and_its_border_and_a_plain_one_the_hairline` | none | verified |
| `PROSE-UI-180` | `OBS` | A cell's text MUST sit inside its stored padding and at its stored vertical alignment, and the row height MUST count the padding. | this spec section 3; `ambre-spec-prose-schema.md section 3` | `ambre_prose::ui::paint::tests::the_padding_insets_the_text_and_the_alignment_places_it` | none | verified |
| `PROSE-UI-181` | `OBS` | A cell that stores no border MUST be drawn with the theme's hairline, so the grid never vanishes. | this spec section 3 | `ambre_prose::ui::paint::tests::a_cell_draws_its_fill_and_its_border_and_a_plain_one_the_hairline` | none | verified |
| `PROSE-UI-411` | `OBS` | A cell's border MUST be drawn whole on its four sides: the clip of a table MUST reach past its top and its left edge as it does past its right and its bottom. | this spec section 3; `PROSE-UI-181` | `ambre_prose::ui::paint::tests::a_plain_cell_draws_its_top_and_left_hairline_inside_the_table_clip` | none | verified |
| `PROSE-FEAT-369` | `OBS` | A row taller than the room left on its page MUST be cut between two lines, at a height that cuts no line of any of its cells, and run on to the next page. A note called from a row MUST land on the page the row starts on. A row a merged cell spans is cut at its top alone. | this spec section 3 | `ambre_prose::ui::paint::tests::a_row_taller_than_a_page_runs_on_to_the_next`; `::a_note_in_a_row_after_a_cut_one_lands_on_its_rows_page` | none | verified |
| `PROSE-156` | `INV` | A region MUST resolve to no rectangle when a row of it holds no cell at its right edge. | this spec section 3; `PROSE-FEAT-253` | `ambre_prose::logic::tables::tests::a_region_over_a_ragged_table_resolves_to_nothing` -- a ragged table of five thousand rows, and a region every row backs | none | verified |
| `PROSE-UI-670` | `OBS` | A drag of the edge of a column MUST show the width the release sets, in the unit of the ruler. | this spec section 3; `PROSE-UI-375` | `ambre_app::shell::prose_space::a_drag_of_an_edge_shows_the_width_and_sets_it` -- wasm tier | none | verified |
| `PROSE-UI-675` | `OBS` | The pointer MUST read as a resize where a press takes the edge of a column. | this spec section 3 | `ambre_prose::ui::column_edge::tests::the_pointer_shows_where_a_press_takes_an_edge`; `ambre_app::shell::prose_space::a_drag_of_an_edge_shows_the_width_and_sets_it` -- wasm tier | none | verified |
| `PROSE-159` | `INV` | The resolution of the regions of a table MUST cost each region the rows it covers, not the regions resolved before it. | this spec section 3; `PROSE-FEAT-254`; `PROSE-156` | `ambre_prose::logic::tables::tests::many_regions_resolve_as_the_pairwise_rule` -- twenty thousand regions over two hundred rows: the diagonal stands, and each region over it drops | none | verified |

### 1.2 Insert a row or a column

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-231` | `POST` | A column insert MUST splice the matching width entry in the same operation that writes the cells. | this spec section 3 | `ambre_prose::logic::tables::tests::a_column_insert_splices_one_width_beside_the_cells` | none | verified |
| `PROSE-FEAT-232` | `POST` | A column insert carrying no width MUST take the document's default width. | this spec section 3 | `ambre_prose::logic::tables::tests::a_column_insert_carrying_no_width_takes_the_default` | none | verified |
| `PROSE-FEAT-233` | `FAIL` | An insert naming a column index past the grid MUST be refused, and the refusal MUST be reported. | this spec section 3 | `ambre_prose::logic::tables::tests::a_column_insert_past_the_grid_is_refused_and_reported` | none | verified |
| `PROSE-FEAT-234` | `FRAME` | An insert MUST NOT change the width of an existing column, the text of an existing cell, or either corner of a region. | this spec section 3 | `ambre_prose::logic::tables::tests::an_insert_leaves_widths_texts_and_corners_alone` | none | verified |

### 1.3 Delete a row or a column

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-235` | `POST` | A column delete MUST remove the matching width entry in the same operation that removes the cells. | this spec section 3 | `ambre_prose::logic::tables::tests::a_column_delete_removes_one_width_beside_the_cells` | none | verified |
| `PROSE-FEAT-049` | `POST` | A merged region MUST be dropped when either of its corners is deleted. | this spec section 3 | `ambre_prose::logic::tables::tests::deleting_a_corner_drops_the_region_and_frees_its_cells`; `::a_column_delete_drops_a_region_cornered_in_it` | none | verified |
| `PROSE-FEAT-236` | `POST` | The cells a dropped region covered MUST become ordinary cells again. | this spec section 3 | `ambre_prose::logic::tables::tests::deleting_a_corner_drops_the_region_and_frees_its_cells` | none | verified |
| `PROSE-FEAT-237` | `POST` | A region the deleted row or column merely crosses MUST keep both corners and narrow by one. | this spec section 3 | `ambre_prose::logic::tables::tests::a_region_a_delete_crosses_keeps_its_corners_and_narrows` | none | verified |
| `PROSE-FEAT-045` | `POST` | Deleting the last column MUST delete the whole table. | this spec section 3 | `ambre_prose::logic::tables::tests::deleting_the_last_column_deletes_the_table` | none | verified |
| `PROSE-FEAT-293` | `POST` | Deleting the last row MUST delete the whole table. | this spec section 3 | `ambre_prose::logic::tables::tests::deleting_the_last_row_deletes_the_table` | none | verified |
| `PROSE-FEAT-238` | `FRAME` | A delete MUST NOT change the width of a surviving column, or the text of a surviving cell. | this spec section 3 | `ambre_prose::logic::tables::tests::a_delete_leaves_surviving_widths_and_texts_alone` | none | verified |

### 1.4 Resize a column

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-580` | `POST` | The release of a drag on the edge of a column MUST set the width of that column. | this spec section 4 | `ambre_prose::ui::column_edge::tests::the_release_of_a_drag_sets_the_width_of_the_column`; `::the_edge_at_the_end_of_a_table_changes_its_width`; `ambre_app::shell::prose_space::a_drag_of_an_edge_shows_the_width_and_sets_it` -- wasm tier, from the pointer | none | verified |
| `PROSE-FEAT-239` | `POST` | A resize MUST rewrite the width entry of the column it names. | this spec section 3 | `ambre_prose::logic::tables::tests::a_resize_takes_its_width_from_the_next_column` | none | verified |
| `PROSE-FEAT-505` | `POST` | A resize MUST give the change of width to the next column, so the table keeps its width; the last column MUST change alone. | this spec section 3 | `ambre_prose::logic::tables::tests::a_resize_takes_its_width_from_the_next_column` | none | verified |
| `PROSE-UI-671` | `POST` | A drag MUST stop when a column it changes is one centimetre wide, and when the table fills the text column. | this spec section 3; `PROSE-FEAT-406`; `PROSE-FEAT-422` | `ambre_prose::ui::column_edge::tests::a_drag_stops_at_the_narrowest_column_and_at_the_margin` | none | verified |
| `PROSE-UI-673` | `POST` | Escape MUST end a drag of an edge, and the column MUST keep its width. | this spec section 3 | `ambre_prose::ui::column_edge::tests::escape_leaves_the_width_as_it_was` | none | verified |
| `PROSE-UI-669` | `FRAME` | A drag of an edge MUST write nothing before its release. | this spec section 3 | `ambre_prose::ui::column_edge::tests::the_release_of_a_drag_sets_the_width_of_the_column` | none | verified |
| `PROSE-FEAT-240` | `FRAME` | A resize MUST NOT change the number of width entries, the width of a column other than the named one and the next, or the text of any cell. | this spec section 3 | `ambre_prose::logic::tables::tests::a_resize_takes_its_width_from_the_next_column` | none | verified |
| `PROSE-UI-672` | `FRAME` | A press of a user who only reads MUST NOT take the edge of a column. | this spec section 3; `PROSE-UI-580` | `ambre_prose::ui::column_edge::tests::a_reader_takes_no_edge` | none | verified |
| `PROSE-UI-674` | `FRAME` | A tap of a finger MUST NOT take the edge of a column. | this spec section 3 | `ambre_prose::ui::column_edge::tests::a_finger_takes_no_edge` | none | verified |

### 1.5 Merge cells

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-047` | `FAIL` | A merge whose covered cells are not a solid rectangle MUST be refused. | this spec section 3 | `ambre_prose::logic::tables::tests::a_merge_over_a_ragged_grid_is_refused` | none | verified |
| `PROSE-FEAT-046` | `POST` | A merge MUST move the blocks of each covered cell that holds text into the anchor cell, after its own blocks, in reading order. | this spec section 3; `features/ambre-spec-prose-table-configuration.md section 3`, the merges | `ambre_prose::logic::tables::tests::a_merge_gathers_the_text_of_each_covered_cell_into_the_anchor` -- three cells of text land in the anchor in reading order, each covered cell keeps one empty paragraph, and one undo restores the grid; `ambre_app::shell::prose_entries::the_merge_entry_joins_the_selected_cells_and_the_split_entry_parts_them` | none | verified |
| `PROSE-FEAT-241` | `POST` | The grid positions the command carries MUST be resolved to two corner block ids before anything is written. | this spec section 3 | `ambre_prose::logic::tables::tests::a_merge_resolves_its_positions_to_two_corner_ids` | none | verified |
| `PROSE-FEAT-242` | `POST` | Every existing region the covered set intersects MUST be removed: a merge supersedes the merges it overlaps. | this spec section 3 | `ambre_prose::logic::tables::tests::a_merge_supersedes_the_regions_it_overlaps` | none | verified |
| `PROSE-FEAT-243` | `POST` | A merge MUST write one entry, keyed on the anchor's block id. | this spec section 3 | `ambre_prose::logic::tables::tests::a_merge_writes_one_entry_keyed_on_the_anchor` | none | verified |
| `PROSE-FEAT-048` | `POST` | A covered cell's text MUST survive the merge. | this spec section 3 | `ambre_prose::logic::convergence_tests::a_merge_over_text_typed_at_once_masks_it_and_reports_it`; `::unmerging_brings_a_masked_text_back_verbatim` | none | verified |
| `PROSE-FEAT-244` | `FRAME` | A merge over a selection of one cell MUST NOT write to the document. | this spec section 3 | `ambre_prose::logic::tables::tests::a_merge_of_one_cell_writes_nothing` | none | verified |

### 1.6 Unmerge a region

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-245` | `POST` | An unmerge MUST remove the region the named cell anchors, or the one covering it. | this spec section 3 | `ambre_prose::logic::tables::tests::an_unmerge_from_any_cell_of_a_region_removes_it`; `ambre_app::shell::prose_entries::the_merge_entry_joins_the_selected_cells_and_the_split_entry_parts_them` | none | verified |
| `PROSE-FEAT-246` | `POST` | A covered cell's text MUST reappear verbatim when the region is unmerged. | this spec section 3 | `ambre_prose::logic::convergence_tests::unmerging_brings_a_masked_text_back_verbatim` | none | verified |
| `PROSE-FEAT-247` | `FRAME` | An unmerge of a cell that neither anchors a region nor is covered by one MUST NOT write to the document. | this spec section 3 | `ambre_prose::logic::tables::tests::an_unmerge_of_a_cell_in_no_region_writes_nothing` | none | verified |

### 1.7 Style a cell

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-248` | `POST` | A cell style MUST be written on the cell the command names, and on no other. | this spec section 3 | `ambre_prose::logic::tables::tests::a_cell_style_lands_on_the_named_cell_alone` | none | verified |
| `PROSE-FEAT-294` | `FAIL` | A width or a padding that is not a finite number above zero MUST be refused, and nothing MUST be written. | this spec section 3 | `ambre_prose::logic::tables::tests::a_bad_width_or_padding_is_refused` | none | verified |
| `PROSE-FEAT-249` | `FRAME` | Styling a cell MUST NOT change its text, the column widths, or the merge map. | this spec section 3 | `ambre_prose::logic::tables::tests::a_cell_style_lands_on_the_named_cell_alone` | none | verified |

### 1.8 Move the caret to another cell

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-250` | `POST` | Traversal MUST land on a region's anchor and skip the cells it covers. | this spec section 4 | `ambre_prose::logic::tables::tests::traversal_lands_on_an_anchor_and_skips_what_it_covers` | none | verified |
| `PROSE-FEAT-051` | `FRAME` | Moving the caret between cells MUST NOT change the document. | this spec section 3 | `ambre_prose::logic::tables::tests::stepping_between_cells_writes_nothing` | none | verified |
| `PROSE-UI-567` | `POST` | Tab in a cell, outside a list item, MUST go to the next cell in reading order. | this spec section 4 | `ambre_prose::ui::caret_table_tests::tab_steps_through_the_cells_and_selects_their_text`; `ambre_belt::prose::tests::tab_walks_the_cells_of_a_table_and_adds_a_row` | none | verified |
| `PROSE-UI-568` | `POST` | Shift with Tab in a cell, outside a list item, MUST go to the previous cell in reading order. | this spec section 4 | `ambre_prose::ui::caret_table_tests::tab_steps_through_the_cells_and_selects_their_text` -- across a row, and the first cell keeps the caret; `ambre_belt::prose::tests::tab_walks_the_cells_of_a_table_and_adds_a_row` | none | verified |
| `PROSE-UI-569` | `POST` | A cell entered by a step MUST have its whole text selected. | this spec section 4 | `ambre_prose::ui::caret_table_tests::tab_steps_through_the_cells_and_selects_their_text` -- a cell of two paragraphs, and an empty one that takes a plain caret | none | verified |

### 1.9 Move the caret past the last cell

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-251` | `POST` | Moving past the last cell MUST append a row and put the caret in its first cell. | this spec section 3 | `ambre_prose::logic::tables::tests::stepping_past_the_last_cell_appends_a_row_and_enters_it` | none | verified |
| `PROSE-FEAT-252` | `FRAME` | Appending that row MUST NOT change the text of an existing cell, the column widths, or the merge map. | this spec section 3 | `ambre_prose::logic::tables::tests::stepping_past_the_last_cell_appends_a_row_and_enters_it` | none | verified |
| `PROSE-UI-572` | `POST` | Tab in the last cell, outside a list item, MUST append a row that takes the keys typed right after it. | this spec section 4; `PROSE-FEAT-251`; `PROSE-UI-502` | `ambre_prose::ui::caret_table_tests::tab_past_the_last_cell_adds_a_row_and_the_next_keys_land_in_it` -- before any layout of the row; `ambre_belt::prose::tests::tab_walks_the_cells_of_a_table_and_adds_a_row` | none | verified |

### 1.10 Validate the table after a remote change

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-253` | `POST` | Each region whose anchor or extent no longer resolves to a live cell MUST be dropped. | this spec section 3 | `ambre_prose::logic::tables::tests::a_region_whose_corner_is_gone_is_dropped_by_validation` | none | verified |
| `PROSE-FEAT-254` | `POST` | Two regions covering one cell MUST resolve to the later of the two, and the other MUST be dropped. | this spec section 3 | `ambre_prose::logic::tables::tests::of_two_regions_over_one_cell_the_later_stands`; `::region_resolution_orders_by_the_lamport_stamp` -- the later is the greater Lamport stamp, in either order | none | verified |
| `PROSE-FEAT-255` | `POST` | A cell found covered while it still holds text MUST be reported to the view. | this spec section 3 | `ambre_prose::logic::convergence_tests::a_merge_over_text_typed_at_once_masks_it_and_reports_it` | none | verified |
| `PROSE-FEAT-256` | `FRAME` | The pass MUST NOT change the text of a cell, and MUST NOT hold a change back on what it reports. | this spec section 3 | `ambre_prose::logic::convergence_tests::a_merge_over_text_typed_at_once_masks_it_and_reports_it` | none | verified |
| `PROSE-FEAT-493` | `FRAME` | A covered cell MUST NOT be reported again while its text stays hidden. | this spec section 3; `PROSE-FEAT-255` | `ambre_prose::logic::convergence_tests::a_masked_cell_is_reported_once_until_it_shows_again` -- one report over three letters of a peer, and a new one once an unmerge showed the text | none | verified |
| `PROSE-UI-597` | `POST` | A text reported hidden under a merged cell MUST be told to the user, with the entry that shows it. | this spec section 3; `PROSE-FEAT-245` | `ambre_app::shell::prose_entries::a_text_hidden_under_a_merge_is_told_and_the_split_entry_shows_it` -- wasm tier, from the merge entry to the unmerge entry; `ambre_prose::tests::chrome_panel::a_refused_document_and_a_hidden_text_reach_the_user` -- one notice for two cells | none | verified |

### 1.11 Insert or move a block

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-040` | `FAIL` | An insert or a move whose result breaks the nesting rules of the document MUST be refused, and the refusal MUST be reported. | this spec section 3; `ambre-spec-prose-schema.md section 4` | `ambre_prose::logic::blocks::tests::a_table_row_is_refused_at_the_root`; `::a_block_moved_under_its_own_descendant_is_refused`; `::an_insert_after_a_table_row_does_not_land_a_paragraph_under_the_table`; `::a_move_after_a_table_row_does_not_land_a_paragraph_under_the_table` | none | verified |

* **Budget.** none of its own: a table is measured with the rest of the page, the pagination row of
  `ambre-spec-budgets.md section 1`. Resolving a merged region to a rectangle is part of that
  measurement, and `features/ambre-spec-prose-pagination.md section 2` owns it.
* **Boundary.** none of its own: a cell is a block like any other, and `ZK-001` seals every payload
  before it leaves the client.
* **Verification.** 66 `verified`. every row is `verified`: every command and the painter are built
  and tested in `crates/ambre-prose`. `PROSE-FEAT-017`, `-050` and `-230` run on two peers that
  merge their deltas; the rest a single writer reaches. `PROSE-009` also holds by the schema: a
  stored span would be a key in its table, and it has none.

---

## 2. WHAT EACH USER SEES

Two peers in one table. The last column names the test that plays the row, under
`ambre_prose::logic`.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| merges four cells | inserts a row between the two corners at the same moment | the same two corners, one row further apart | one region, one row taller, on both screens | `convergence_tests::a_row_inserted_between_the_corners_widens_the_region_on_both_peers` |
| merges four cells | types in a cell of that region at the same moment | the region, and Bob's text under it | the merged cell; Bob's text returns if the region is unmerged | `convergence_tests::unmerging_brings_a_masked_text_back_verbatim` |
| merges cells one to four | merges cells three to six at the same moment | one of the two regions | the same region on both screens, never a half of each | `convergence_tests::two_merges_over_one_cell_at_once_resolve_to_one_region_on_both_peers` |
| deletes the row holding a region's top-left cell | -- | no region, and the surviving cells | the merge gone, the cells back, on both screens | `tables::tests::deleting_a_corner_drops_the_region_and_frees_its_cells` |
| inserts a column | types in a cell at the same moment | one more column, and Bob's text | the same grid on both screens | `convergence_tests::a_column_insert_and_a_concurrent_edit_in_the_table_converge` |
| deletes the only column left | -- | no table | the table gone, the surrounding text kept | `tables::tests::deleting_the_last_column_deletes_the_table` |
| presses Tab in the last cell | -- | one more row | the caret at the start of a new row, on Alice's screen and in Bob's document | `tables::tests::stepping_past_the_last_cell_appends_a_row_and_enters_it` |

---

## 3. MODEL

**Containers.** None of its own. A table, a row and a cell are three block types of the movable
tree, and their attributes are the node's own. The column widths and the merge map are the table
node's attributes. All four are declared in `ambre-spec-prose-schema.md section 3`, and what may
nest under what is `section 4` of that document.

**A merged region is two corners.** The merge map holds one entry per region, keyed on the
top-left cell's block id. The entry holds the bottom-right cell's block id and a stamp: the Lamport
time of the write. It holds no row count, no column count and no grid position.

The number of rows and columns a region spans is worked out at layout time. The two corners are
found in the grid the table has now (`PROSE-009`). A cell inside the rectangle the two corners
describe is **covered**: it is not painted, it is not measured, and it keeps its text
(`PROSE-FEAT-048`).

**The commands** (`ambre_prose::message`, declared in `features/ambre-spec-prose-engine.md section 3`):

| Shape | Behaviour |
|---|---|
| `InsertTable { parent_id, after_id, rows, cols }` | a table of that size, one empty paragraph per cell, every column at the default width |
| `InsertTableLines { table_id, start, end, side }` | above or below, one row of one cell per column for each row the selection spans. Left or right, one cell in every row and one width entry beside them for each column it spans |
| `DeleteTableLines { table_id, start, end, axis }` | removes each row the selection spans, after the merge pass below. Or the cells of each column it spans in every row, and the width entries |
| `ResizeTableCol { table_id, col_index, width }` | rewrites one width entry, and never the count |
| `MergeTableCells { table_id, start, end }` | the two selection corners, resolved to two block ids |
| `UnmergeTableCell { cell_id }` | removes the region that cell anchors, or the one covering it |
| `FormatTableCells { table_id, start, end, format }` | one format on each cell of the selection: the background, the vertical alignment, the padding or the alignment of its paragraphs |
| `DrawTableBorders { table_id, start, end, preset, pen }` | the edges the preset names, each with the whole pen |
| `StepTableCell { cell_id, backwards }` | Tab and Shift-Tab: the next or previous stop, and a new row past the last one |

`MergeTableCells` carries grid positions, because that is what a selection is. The dispatcher
resolves them to the two corner block ids before it writes, so the *stored* region is never
positional.

**What a column insert and a column delete do, in order:**

1. resolve the target column, and refuse a column index past the grid.
2. insert or remove one cell in **every** row, so the rows keep one length.
3. splice or remove the matching width entry, in the same operation (`PROSE-FEAT-044`). A new
   column takes the document's default width when the command carries none, and the table grows
   wider rather than taking width from its neighbours.
4. on a delete, drop every region whose top-left or bottom-right cell sat in that column
   (`PROSE-FEAT-049`). A region merely crossed by the column keeps both corners and narrows by one.
5. on a delete of the last column or the last row, delete the table node itself (`PROSE-FEAT-045`,
   `PROSE-FEAT-293`).

A row insert and a row delete follow the same five steps, without the width list.

**What a resize does.** The column takes the width, and the next column gives it
(`PROSE-FEAT-505`). So the edge moves alone, and the table keeps its width. The edge at the end of
the table has no next column. There the table grows or shrinks, up to the text column
(`PROSE-UI-671`).

A centred table grows on both sides, so its last column takes twice the distance
of the pointer. A table at the right margin has no edge to drag at its end.

The drag draws the edge and its width, and the release writes once (`PROSE-UI-669`). A drag ends
when a peer changes the width of one of its columns. A finger scrolls and writes in a cell, so it
takes no edge (`PROSE-UI-674`): the width field of the panel serves a phone.

**What a merge does, in order:**

1. resolve the two corners, then the covered set: every cell of the rectangle except the anchor.
2. refuse a covered set that is not a solid rectangle (`PROSE-FEAT-047`).
3. move the blocks of each covered cell that holds text into the anchor cell, after its own
   blocks, in reading order (`PROSE-FEAT-046`). Word and Google Docs gather the text the same way.
   Trame keeps its refusal (`specs/2-Trame/features/ambre-spec-trame-cell-merges.md`, `TRAME-019`):
   a sheet cell holds one value, and two values have no join.
4. remove every existing region the covered set intersects: a merge supersedes the merges it
   overlaps.
5. write one entry, keyed on the anchor's block id.

A selection of one cell is a no-op. An unmerge of a cell that neither anchors nor is covered is a
no-op too, so unmerging twice costs nothing.

**What validation does after every remote change:**

1. drop each region whose anchor or extent no longer resolves to a live cell (`PROSE-FEAT-049`).
2. resolve two regions covering one cell to the later of the two, and drop the other
   (`PROSE-FEAT-050`). The later is the higher stamp, and the anchor's block id breaks a tie.
3. rebuild the covered set from what survives.

The pass walks every table at the root of the document. It reads the merge map and the liveness of
the cells, and nothing else. That is what makes
every peer land on the same table (`PROSE-FEAT-017`). A cell found covered while it still holds
text is reported to the view, and it blocks nothing.

**The notice of a hidden text.** The user reads one notice, which names Unmerge
(`PROSE-UI-597`). Without it a sentence of a peer leaves the page and nobody knows. The notice comes
once, and again at the next opening, since the text is still hidden (`PROSE-FEAT-493`).

**What refuses a shape.** The nesting rules of `ambre-spec-prose-schema.md section 4` are the shape;
this feature is the guard. A command whose result would put a table inside a cell is refused
before the document is touched, and the refusal is reported (`PROSE-040`). So is a block under a
parent that does not accept it. The import path reuses the same predicate rather than a second one, and
lifts an illegal node instead of refusing the whole file
(`features/ambre-spec-prose-images.md section 3`).

**Where a table is measured.** Row height, the split at a row boundary and the rectangle a merged
cell resolves to are `features/ambre-spec-prose-pagination.md section 2`. This document owns the
structure; that one owns the page.

**Code:** `crates/ambre-prose/src/logic/tables.rs` holds the commands and the validation pass;
`crates/ambre-prose/src/logic/document/table.rs` holds the readers of the two table attributes.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the slash command, or the insert menu | a table of the chosen size, at the caret (`PROSE-UI-486`, `PROSE-FEAT-437`) |
| Tab in a cell, outside a list item | the next cell in reading order, its content selected (`PROSE-UI-567`, `PROSE-UI-569`) |
| Shift with Tab in a cell, outside a list item | the previous cell, wrapping to the end of the row above (`PROSE-UI-568`) |
| Tab in the last cell | a new row, and the caret in its first cell (`PROSE-UI-572`) |
| a drag on a column edge, with the mouse | resizes that column, on release (`PROSE-UI-580`) |
| Escape during that drag | leaves the width as it was (`PROSE-UI-673`) |
| the merge entry of the table menu | merges the selected cells, or reports why it refused (`PROSE-FEAT-046`, `PROSE-FEAT-047`) |
| the unmerge entry | splits the region the caret sits in (`PROSE-FEAT-245`) |
| a row or column entry of the table menu | inserts or deletes at the caret's row or column (`PROSE-FEAT-412`, `PROSE-FEAT-413`, `PROSE-FEAT-414`, `PROSE-FEAT-415`, `PROSE-FEAT-489`) |

The arrow keys walk the cells as they walk the text, as
`features/ambre-spec-prose-selection.md section 2` rules. Tab keeps its document-level meaning
outside a table, and in a list item of a cell, where it sets the level. A merged region is one stop
for the caret: traversal lands on the anchor and skips the cells it covers. A viewer walks
the cells with the arrows alone, since the command that steps may add a row.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A merged region is stored as two corner block ids | four numbers -- row, column, row span, column span | they are positions, so a concurrent row insert above the region shifts every one of them, and nothing in the document says it happened. A block id survives every insert, delete and move, so the region keeps meaning the same cells whatever happens to the grid around it; the span the reader sees is then a question about today's grid, which cannot be stale because nothing stored it (`PROSE-009`) |
| A row inserted between the corners widens the region | keeping the stored span and pushing the extra row out of the region | it needs a stored count and a rule for what to do with the cell that fell out. The two corners still name the cells the author merged, so the rectangle between them grew; recomputing the span from the corners gives that answer for free, and it is what a spreadsheet does |
| A covered cell is masked, never destroyed | deleting the covered cells | it turns a merge into a data loss no undo of the remote peer can repair. A merge is a display decision, and destroying text to take one would lose a collaborator's sentence written at the same moment; masking makes the merge reversible, and the unmerge is then a removal of one map entry (`PROSE-FEAT-048`) |
| A local merge gathers the text of the covered cells | merging anyway and relying on masking | it is the concurrent path's answer to a race, not an answer to a deliberate gesture. The covered content would disappear from the screen with no gesture that says so (`PROSE-FEAT-046`) |
| A local merge gathers the text of the covered cells | refusing a merge while a covered cell holds text | a writer who merges a header over two filled cells then empties one by hand first. Word and Docs gather the text, and the owner ruled the same on 2026-12-22. The text stays visible, and an undo puts it back |
| A new merge absorbs the merges it overlaps | refusing a merge that overlaps another | it forces an unmerge-then-merge sequence for the commonest correction. Two regions sharing a cell have no meaning, and the author's last gesture is the one they can see; removing the intersecting entries first makes the write a single entry, so validation never meets an overlap it did not create |
| Overlapping concurrent merges resolve to the later entry | asking the author to resolve the conflict | it needs a UI, a pending state in the document, and an answer for the peer who is offline. Both peers apply the same rule to the same map, so both land on the same region without exchanging anything more; the loser's cells reappear rather than vanishing, so nothing is lost by losing |
| Deleting a corner drops the region | keeping the entry and resolving it to the nearest surviving cell | it silently moves a merge the author never moved. The region is its two corners, and one of them is gone, so there is no rectangle left to describe; dropping it and restoring ordinary cells is the outcome the reader can understand from what they did |
| The column widths are one list, kept in step by the same operation | a width per cell | it stores the same number once per row and lets two rows of one column disagree. A width list of a different length than the grid has no correct reading, and the two would drift on the first insert that forgot it; binding them to one operation makes the invariant hold by construction (`PROSE-FEAT-044`) |
| A drag of an edge takes the width from the next column | widening the table, as the insert of a column does | the author pulls the line between two columns, so that line alone moves. Word and Google Docs do the same, and the table never leaves the page |
| A new column widens the table | redistributing the existing width | it moves every column on every insert. Taking width from the neighbours changes columns the author did not touch, and the arithmetic is different for every neighbour; growing is the behaviour of the popular editors, and it is one number to explain |
| Deleting the last column deletes the table | keeping an empty table node | it leaves an invisible block the caret can enter and nothing can fill. A table of zero columns paints nothing and accepts no text, so it is a state the reader can neither see nor leave; removing it makes the last delete the gesture that removes the table |
| Cell traversal is caret-only, except at the last cell | binding growth to a menu entry alone | it makes the commonest table edit the slowest one. A table is entered from the keyboard, and every stop of the walk that wrote to the document would put a mutation on a key the author presses to look around; the one exception is the growth gesture every word processor binds there (`PROSE-FEAT-051`) |
| Nesting is refused at the command, not documented | stating the nesting rules in the schema alone | it is the shape and not the guard. A rule enforced by prose is enforced by nobody, and the import path is a second writer that never read the prose; one predicate refuses on both paths (`PROSE-040`) |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The table style is not built.** Banding has no key, and an import flattens a table style.
  The header rows are `features/ambre-spec-prose-table-configuration.md section 3`.
* **A row insert and a column insert at the same moment leave one row short.** Each peer adds its
  cells to the rows it saw, so the new row lacks the new column's cell. `PROSE-FEAT-227` binds a
  command, not a merge, and nothing repairs the row after the merge.
* **Two column inserts at one place keep no promised order of widths.** The width list and the rows
  are two sequences, and the merge orders each on its own. The counts agree; which width sits on
  which column is not ruled.
* **Nothing rules on a caret inside a cell a merge covers.** Traversal skips a covered cell
  (section 4), and no row says where a caret already sitting in one goes when the merge lands.
* **The selection of cells is not built.** Every gesture above needs a rectangle of cells, and
  `features/ambre-spec-prose-table-configuration.md section 3` rules it.
* **A table taller than a page is clipped.** It is a gap of
  `features/ambre-spec-prose-pagination.md section 5`. The header rows a table repeats are
  `features/ambre-spec-prose-table-configuration.md` (`PROSE-UI-482`).
* **Nothing bounds a table.** No rule caps the column count, the row count or the smallest column
  width, so a paste can produce a table no page can show.
