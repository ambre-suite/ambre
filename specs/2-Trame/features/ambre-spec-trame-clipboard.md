# AMBRE -- FEATURE: THE TRAME CLIPBOARD

**Type:** Vertical (feature)

> A user selects a thousand rows, scrolls past them and copies. What lands on the clipboard is the
> whole selection, not the part that was on screen. Pasted formulas point at their new neighbours.
> A cut and its paste move the cells, and each formula goes on reading the values it read.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-124` | `CONC` | Two peers MUST converge when one pastes a block over cells the other is editing. | this spec section 2 | `ambre_trame::logic::convergence_tests::two_peers_converge_under_interleaved_ops` -- its operation set holds a paste, a batch clear and a cut with its paste, over the cells the other peer edits | none | verified |
| `TRAME-390` | `CONC` | Peers that move blocks MUST converge on the same values and the same formulas, on every screen and after a reopen. | this spec section 2 | `ambre_trame::logic::cut_convergence_tests::three_peers_that_move_blocks_converge` -- a proptest, 256 cases, against a peer that opens the document at each meeting; `ambre_trame::logic::cut::tests::a_formula_typed_during_a_move_reads_the_cell_it_named`; `ambre_trame::logic::cut::tests::two_peers_that_cut_one_block_leave_it_at_both_places`; `ambre_trame::logic::cut::tests::a_row_deleted_during_a_move_takes_its_own_cells_alone` | none | verified |

### 1.2 Copy the selection

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-059` | `POST` | A copy MUST cover the whole selection, never only the cells the viewport holds. | this spec section 3 | `ambre_trame::logic::tests::group7::copy_range_covers_the_full_selection_not_a_viewport` -- it spans five hundred rows and asserts the far cell is in the payload | none | verified |
| `TRAME-UI-186` | `POST` | A copy MUST carry the range as a table that another spreadsheet or a word processor reads as cells. | this spec section 3; `UI-THREAD-061` | `ambre_trame::ui::view::view_tests::a_copy_hands_the_host_an_html_table` -- the copy reply hands the host the mirror and the table; `ambre_trame::tests::message::to_html_lays_out_the_tsv_grid_escaped` -- the table lays out the mirror's grid, each cell escaped | none | verified |

**Frame:** `UI-THREAD-044`

### 1.3 Cut the selection

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-064` | `POST` | A cut MUST write nothing before its paste, and the paste MUST reach the document as one write. | this spec section 4 | `ambre_trame::ui::view::view_tests::a_cut_and_its_paste_send_one_write` -- the cut sends no write, and each paste sends one command with no clear beside it | none | verified |
| `TRAME-UI-125` | `FRAME` | A cut MUST NOT clear its source when the paste did not reach the document. | this spec section 5; derived | `ambre_trame::ui::view::view_tests::a_refused_paste_leaves_the_cut_source` -- the queue is closed, the source stays and the cut waits for a paste; `ambre_trame::ui::view::view_tests::moved_lines::a_refused_paste_of_a_cut_keeps_its_source` -- a paste a peer's insert refuses | none | verified |
| `TRAME-UI-301` | `POST` | With no session open, Escape MUST drop the outline of the copied range and cancel a pending cut. | this spec section 4 | `ambre_trame::ui::view::view_tests::entries::escape_drops_the_outline_and_the_pending_cut` | none | verified |
| `TRAME-UI-277` | `FRAME` | A cut pasted on another sheet MUST NOT clear a cell of that sheet outside the pasted block. | this spec section 5; derived | `ambre_trame::ui::view::view_tests::a_cut_pasted_on_another_sheet_clears_nothing_there`; `ambre_trame::logic::cut::tests::a_move_to_another_sheet_carries_the_references` | none | verified |
| `TRAME-UI-288` | `FRAME` | A cut MUST NOT move a line it did not take, when a peer moves the lines before its paste. | this spec section 5; `features/ambre-spec-trame-selection.md` (`TRAME-UI-286`) | `ambre_trame::ui::view::view_tests::moved_lines::a_cut_moves_the_block_it_took` -- the block follows a row inserted above it, and a row inserted inside ends the cut | none | verified |
| `TRAME-391` | `POST` | A reference to a cell of a cut block MUST read that cell where the paste put it, from every formula of the workbook. A moved formula MUST go on reading the cells outside the block that it read. | this spec section 3 | `ambre_trame::logic::cut::tests::a_move_carries_the_references_in_one_step`; `ambre_trame::logic::cut::tests::a_move_to_another_sheet_carries_the_references`; `ambre_trame::logic::cut::tests::whole_columns_move_with_their_references`; `ambre_trame::logic::cut::tests::a_formula_of_a_hidden_row_follows_the_block`; `ambre_trame::logic::cut::tests::a_formula_under_a_merge_follows_the_block`; `ambre_trame::logic::formula::relocate::tests::a_reference_into_the_block_follows_it` -- each anchor; `ambre_trame::logic::formula::relocate::tests::a_reference_crosses_to_the_sheet_the_block_lands_on`; `ambre_belt::trame_grid::tests::a_cut_value_moves_with_the_formula_that_reads_it` -- in the browser | none | verified |
| `TRAME-384` | `POST` | A reference MUST read `#REF!` when the paste covers every cell it read. A range MUST lose an end that the paste covers whole. A range MUST go on reading an end that moves along it. | this spec section 3; this spec section 5 | `ambre_trame::logic::formula::relocate::tests::a_reference_the_paste_covers_breaks`; `::a_range_the_paste_covers_an_end_of_shrinks`; `::a_range_follows_the_end_that_moves_along_it`; `ambre_trame::logic::cut::tests::a_move_carries_the_references_in_one_step` | none | verified |
| `TRAME-385` | `POST` | A cut and its paste MUST be one undo item. Its undo MUST put back every cell, reference, merge and name no peer changed since. | this spec section 3; `ambre-spec-undo.md` (`UNDO-007`) | `ambre_trame::logic::cut::tests::a_move_carries_the_references_in_one_step`; `ambre_trame::logic::cut_convergence_tests::one_undo_takes_a_whole_move_back` -- a proptest, 256 cases: the undo restores the document and each value, and the redo makes the move again; `ambre_trame::logic::cut::tests::a_move_past_the_used_range_is_one_step`; `ambre_trame::logic::cut::tests::the_undo_of_a_move_keeps_a_later_write_of_a_peer`; `ambre_belt::trame_grid::tests::a_cut_value_moves_with_the_formula_that_reads_it` -- in the browser | none | verified |
| `TRAME-386` | `POST` | A paste of a cut MUST paste a copy, and leave the source as it is, once the block left or changed, or once the clipboard holds another thing. | this spec section 3 | `ambre_trame::logic::cut::tests::a_cut_that_can_no_longer_move_pastes_a_copy` -- a second paste, a source edited since, and another cut; `ambre_trame::logic::cut::tests::a_cut_of_a_deleted_sheet_pastes_a_copy`; `ambre_trame::logic::cut::tests::a_cut_follows_its_lines_until_the_paste` -- an insert above the block is no change of it; `ambre_trame::ui::view::view_tests::a_paste_moves_the_cut_of_this_grid_alone` -- another copy, `Escape`, a plain paste and a foreign clipboard each paste a copy | none | verified |
| `TRAME-387` | `FAIL` | A move that would split a merged block, pass the edge of the grid, or put a value where a data rule rejects it, MUST write nothing and name the cause. | this spec section 3; `features/ambre-spec-trame-cell-editing.md section 3` | `ambre_trame::logic::cut::tests::a_merge_moves_whole_or_refuses_the_move`; `ambre_trame::logic::cut::tests::a_data_rule_judges_the_move_and_moves_with_its_block`; `ambre_trame::logic::cut::tests::the_rule_of_a_block_does_not_judge_its_own_move`; `ambre_trame::logic::cut::tests::a_move_past_the_grid_writes_nothing` | none | verified |
| `TRAME-388` | `POST` | A defined name, the operand of a conditional format and the range of a list rule MUST follow a moved block as a formula does. A merge, a data rule or a conditional format that lies whole in the block MUST move with it. | this spec section 3 | `ambre_trame::logic::cut::tests::a_defined_name_follows_its_cells`; `ambre_trame::logic::cut::tests::a_conditional_format_follows_its_cells`; `ambre_trame::logic::cut::tests::a_list_rule_follows_the_range_it_reads`; `ambre_trame::logic::cut::tests::a_data_rule_judges_the_move_and_moves_with_its_block`; `ambre_trame::logic::cut::tests::a_landing_rule_replaces_the_rules_it_covers`; `ambre_trame::logic::cut::tests::a_merge_moves_whole_or_refuses_the_move` | none | verified |
| `TRAME-389` | `POST` | A comment thread MUST follow its cell when a cut moves the cell on its own sheet, and the undo MUST bring it back. | this spec section 3; `features/ambre-spec-trame-undo.md` (`TRAME-290`) | `ambre_trame::logic::cut::tests::a_comment_thread_follows_its_cell` | none | verified |

### 1.4 Paste

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-061` | `POST` | A pasted formula MUST have its relative references shifted by the paste offset. | this spec section 3 | `ambre_trame::logic::tests::group5::paste_reindexes_relative_formula`; `ambre_belt::trame_grid::tests::a_copied_range_pastes_with_its_formula_shifted` -- in the browser, `Ctrl+C` then `Ctrl+V` | none | verified |
| `TRAME-UI-063` | `POST` | A paste MUST be one undo item, whatever the size of the range. | this spec section 3 | `ambre_trame::logic::tests::group10::a_paste_is_one_undo_item` | none | verified |
| `TRAME-442` | `POST` | A paste of ten thousand rows MUST cost no more than the ceiling the paste row of `ambre-spec-budgets.md section 1` records. | `ambre-spec-budgets.md section 1`; this spec section 3 | `callgrind` -- the `long_paste` operation of `crates/ambre-trame/benches/instructions.rs`, on an empty sheet, under its ceiling in the CI `instructions` job | none | verified |
| `TRAME-443` | `POST` | A paste longer than one growth of the sheet MUST land whole, and a cell too far past the others MUST add no line. | this spec section 3; `TRAME-243` | `ambre_trame::logic::tests::group10::a_paste_longer_than_one_growth_lands_whole` | none | verified |
| `TRAME-UI-065` | `POST` | A paste MUST prefer this tab's own copy while the clipboard still carries its ownership token. | this spec section 3 | `ambre_trame::ui::view::view_tests::a_paste_takes_the_highest_rung_it_can_serve` -- the kept copy answers on the token; `ambre_app::host::pipe::tests::a_paste_event_and_the_paste_button_end_in_one_call` -- the token read back decides it, in the browser tier | none | verified |
| `TRAME-UI-174` | `POST` | A plain paste MUST land the plain-text mirror as literal cells, whatever typed payload the clipboard or this tab's own copy holds. | this spec section 4; `PROSE-UI-227` | `ambre_trame::ui::view::view_tests::a_plain_paste_lands_the_text_alone` -- the kept copy and the typed payload stay unread on this tab's token; `ambre_trame::ui::commands::tests::the_cell_menu_lists_the_rows_of_the_mockup` -- the cell menu offers the entry; `::the_keymap_binds_no_clipboard_chord` -- the chord reaches the browser `paste` event; `ambre_app::shell::trame_entries::the_plain_paste_chord_lands_the_text` | none | verified |
| `TRAME-UI-390` | `POST` | A paste of the values MUST write what each copied formula shows, a number with every digit. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::logic::clipboard::tests::the_values_are_what_the_formulas_show`; `ambre_trame::ui::view::view_tests::a_special_paste_sends_the_part_it_brings` -- the view sends the part, and a pending cut stays pending; `ambre_app::shell::trame_entries::each_special_paste_brings_its_own_part` -- in the browser, from the menu | none | verified |
| `TRAME-UI-391` | `POST` | A paste of the formulas MUST write each copied text, and each formula shifted as in a plain copy. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::logic::clipboard::tests::the_values_and_the_formulas_keep_the_format_of_the_place`; `ambre_app::shell::trame_entries::each_special_paste_brings_its_own_part` -- in the browser, from the menu | none | verified |
| `TRAME-UI-392` | `POST` | A paste of the formats MUST give each cell of the place the format of its copied cell, blank or not. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::logic::clipboard::tests::the_formats_come_alone` -- one undo gives back the formats; `ambre_app::shell::trame_entries::each_special_paste_brings_its_own_part` -- in the browser, from the menu | none | verified |
| `TRAME-UI-393` | `POST` | A paste of the rows as columns MUST bring the texts, the formulas and the formats, each formula reading the cells that turned with it. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::logic::clipboard::tests::the_rows_become_columns`; `::a_border_turns_with_its_cell`; `ambre_trame::logic::formula::turn::tests::a_relative_reference_turns_with_its_block`; `::an_anchored_reference_stays`; `::whole_columns_become_whole_rows`; `ambre_app::shell::trame_entries::each_special_paste_brings_its_own_part` -- in the browser, from the palette | none | verified |
| `TRAME-UI-394` | `FRAME` | A paste of the values or of the formulas MUST NOT change the format of the place. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::logic::clipboard::tests::the_values_and_the_formulas_keep_the_format_of_the_place` | none | verified |
| `TRAME-UI-395` | `FRAME` | A paste of the formats MUST NOT change a text. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::logic::clipboard::tests::the_formats_come_alone` | none | verified |
| `TRAME-UI-396` | `FAIL` | Given a clipboard with no cell of a sheet, a paste of the formats MUST be refused, and the refusal MUST ask to copy cells first. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::logic::clipboard::tests::the_formats_of_no_cell_are_refused`; `ambre_trame::ui::view::view_tests::a_foreign_text_turns_and_brings_no_format` -- a text of another application | none | verified |
| `TRAME-UI-303` | `POST` | A clipboard chord MUST stay with the browser, and the copy, cut and paste events it raises MUST act on the selected cells. A paste MUST leave its block selected. | this spec section 4; `ambre-spec-commands.md`, `UI-THREAD-011` | `ambre_app::shell::trame_entries::the_clipboard_chords_ride_the_events_of_the_browser` -- the six chords, then a copy, a cut and a paste | none | verified |
| `TRAME-UI-062` | `FRAME` | A paste that skips blanks MUST NOT touch the destination of a blank source cell. | this spec section 3; `research/ambre-trame-open-choices-study.md` section 2 | not built | unbuilt -- lands with the `Trame takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced. A plain paste clears that destination | unimplemented |

* **Budget.** the paste of ten thousand rows, in `ambre-spec-budgets.md section 1` (`TRAME-442`). A
  copy serialises the selection once, and no row budgets it.
* **Boundary.** the OS clipboard carries the selection out of the application, in plaintext, by the
  user's own gesture. `ambre-spec-clipboard.md` fixes what it may hold and the window it may be
  written in. Nothing here reaches the relay or holds a key.
* **Verification.** 30 `verified`, 1 `unimplemented`. What holds is the rules that live in the Logic
  thread, and peers that paste and cut over each other's edits converge. Above the seam, a native
  test drives the view. The kept copy answers on the token, and a cut sends one command with its
  paste. The token itself is browser state, held in the browser tier.

---

## 2. WHAT EACH USER SEES

| A does | B does | Converged document | What each user sees | Test |
|---|---|---|---|---|
| pastes a block over `B2:C3` | types into `B2` | one value per cell, elected by LWW | the same grid; the later write wins per cell | `ambre_trame::logic::convergence_tests::two_peers_converge_under_interleaved_ops` -- its operation set holds a paste (`TRAME-UI-124`) |
| cuts `A2` and pastes at `E5` | types `=A2+1` into `B3` | the block at `E5`, and B's formula as typed | B's formula reads `A2`, now empty. A formula that stood before the move reads `E5` | `ambre_trame::logic::cut::tests::a_formula_typed_during_a_move_reads_the_cell_it_named` (`TRAME-390`) |
| cuts `A2` and pastes at `E5` | cuts `A2` and pastes at `G5` | the block at both places, the source empty | each reader follows one of the two, the later write | `ambre_trame::logic::cut::tests::two_peers_that_cut_one_block_leave_it_at_both_places` (`TRAME-390`) |
| cuts `A2` and pastes at `E6` | deletes row 2 | the block at `E6` | the value left the row before the row went | `ambre_trame::logic::cut::tests::a_row_deleted_during_a_move_takes_its_own_cells_alone` (`TRAME-390`) |
| cuts `A2` and pastes at `E6` | deletes row 6 | the block goes with the row | its readers show `#REF!` | the same test |
| undoes its move | typed over a moved cell since | B's value at the target, the block back at its source | the undo reverts A's own writes alone | `ambre_trame::logic::cut::tests::the_undo_of_a_move_keeps_a_later_write_of_a_peer` (`TRAME-385`) |
| cuts `A1:A9` and pastes at `C1` | types into `A5` | A's clear and B's text race on `A5` | the text stands in `A5` or goes, by LWW. The value A moved stands at `C5` | `ambre_trame::logic::cut_convergence_tests::three_peers_that_move_blocks_converge` (`TRAME-390`) |
| copies `A1:A9` | deletes row 3 | unchanged by the copy | A's clipboard still holds the row B deleted; pasting it back recreates the values | none |

---

## 3. MODEL

**Containers.** None of its own. A paste writes `cells_{sheet}` and `cellstyle_{sheet}`. A move also
writes the links, merges, rules, names and thread anchors that follow. `ambre-spec-trame-schema.md
section 3` declares each.

**Commands and events** (`ambre-bus`):

| Shape | Direction | Carries |
|---|---|---|
| `TrameCommand::CopyRange`, `CutRange` | UI to Logic | the ticket of the copy. The Logic thread resolves the selection it already tracks, and a cut also holds its block |
| `TrameEvent::Clipboard(ClipboardPayload)` | Logic to UI | the source origin, the extent, and one entry per non-blank cell: raw text, what a formula shows, bold, italic, style. The blank cells with a format stand apart |
| `TrameCommand::PasteRange { target_row, target_col, payload }` | UI to Logic | the landing cell and the typed payload |
| `TrameCommand::PastePart { part, target, payload }` | UI to Logic | the part to bring, the landing cell and the typed payload |
| `TrameCommand::PasteCut { ticket, target, payload }` | UI to Logic | the cut to move, the landing cell, and the payload to paste when the block can no longer move |

**The transport** is the app-agnostic `ClipboardBlob { text, html, ambre }` of `ambre-bus`. It is
specified in `ambre-spec-clipboard.md`. `text` is the plain-text mirror, `html` the same grid as one
escaped table, and `ambre` the postcard of the payload above. The table also carries the ownership
token where the browser refuses the `web ` types (`UI-THREAD-061`). This document states what Trame
puts in the transport, never how the seam works.

**The paste fidelity ladder**, first match wins:

1. an open edit session takes the plain text to the caret;
2. this tab's in-memory copy, while the clipboard still carries its ownership token;
3. the decoded `ambre` payload of the blob;
4. the plain-text mirror, split on tabs and newlines. Each cell reads as a typed text
   (`TRAME-445`) and keeps the format it has.

**The move of a block.** The Logic thread holds the block of the last cut by its lines, with the
text of each cell. It moves the block when the lines still stand side by side and the texts are the
same (`TRAME-386`). A line inserted elsewhere is no change of the block. The move reads each
reference before it writes, and rules it by the cells the reference reads:

| The reference reads | After the move |
|---|---|
| cells of the block alone | the same cells, at the target |
| cells the paste covers alone | `#REF!` |
| a range, and the block takes one whole end of it along the range, on one sheet | the smallest range that holds the rest and the moved end |
| a range, and the paste covers one whole end of it | the rest |
| anything else | the cells it read |

The first line that matches wins, so a cell that moves and is covered follows. The `$` of each axis
stays. A reference that crosses to another sheet takes that sheet's qualifier, and drops one it no
longer needs. A reference to whole columns follows a cut of whole columns pasted on the first row,
and whole rows do the same.

**What a move carries.**

| What | Rule |
|---|---|
| a value, a formula, a link | moves. A blank of the block empties the cell it lands on |
| the format of a cell | the target takes that of each cell with a text. The source keeps its own |
| a merge | moves when it lies whole in the block, and goes when the paste covers it whole. An edge that cuts one refuses the move (`TRAME-387`) |
| a data rule, a conditional format | moves when it lies whole in the block, and otherwise stays (`TRAME-388`). A conditional format at the target stays too, and a data rule the paste covers whole goes when a rule lands. A wider one stays, and of the two the first in key order rules the cells of both |
| a defined name, a list range, an operand | follows as a formula does (`TRAME-388`) |
| a comment thread | follows on its own sheet (`TRAME-389`) |
| a filter, a saved view, a size, a hidden line, a frozen pane | stays: each belongs to its lines, not to the cells |

The engine names the formulas that read either place, so a move reads those and not the workbook. A
formula of a removed line the document still holds is read too. Its reader then follows when an undo
brings the line back.

| Move on the Logic thread, 2026-12-26 | Time |
| :--- | ---: |
| 500 rows of 2 columns, on a sheet of 10 000 formulas | 19 to 22 ms |
| 500 rows of 10 columns, on a sheet of 100 000 cells | 88 to 107 ms |
| the same 5 000 cells pasted as a copy | 566 to 656 ms |
| one cell, on a sheet of 10 000 formulas that each read a range | 46 to 51 ms |
| 500 rows, on that sheet of ranges | 223 to 240 ms |
| the undo of that last move | 1.7 s |

The delete of one row of that sheet of ranges takes 1.4 s, so the undo pays for the ranges and not
for the move.

A test loop timed each command three times, in a native release build in a cloud container.

**Code.**

* `logic/cut/` -- the held block, the move, and what follows it;
* `logic/formula/relocate.rs` -- the rewrite of one formula for a move;
* `logic/clipboard.rs` -- the authoritative copy, the paste, the reference shift, the style carry;
* `ui/view/clipboard.rs` -- `clipboard_write`, `poll_clipboard`, `paste_clipboard`;
* `crates/ambre-app/src/host/mod.rs` -- the OS clipboard, the MIME types and the ownership token.

---

## 4. SURFACE

| Gesture | Effect |
|---|---|
| `Ctrl+C`, `Ctrl+X`, `Ctrl+V` | ride the native clipboard events; they are not decoded as key chords (`TRAME-UI-303`) |
| `Ctrl+Insert`, `Shift+Insert`, `Shift+Delete` | the legacy set, mapped to the same three intents (`ambre-spec-commands.md`, `UI-THREAD-011`) (`TRAME-UI-303`) |
| the context menu | `Cut`, `Copy`, `Paste` and `Paste as plain text`, cell scope only (`features/ambre-spec-trame-context-menu.md section 3`) (`TRAME-UI-085`) |
| `Ctrl+Shift+V`, or its menu entry | the plain-text mirror alone, each cell as a typed text (`TRAME-UI-174`, `TRAME-445`) |
| `Paste values`, `Paste formulas`, `Paste formats`, `Paste rows as columns` | one part of the copied cells (`TRAME-UI-390` to `TRAME-UI-396`) |
| `Escape` | drops the marching ants and cancels a pending cut (`TRAME-UI-301`) |

**The special paste** has four entries, under the paste in the menu of a cell, and in the palette.
Each is always a copy: a pending cut keeps its cells and waits for its plain paste.

* A truth value and an error have no plain text, so the values write each as a
  formula of its own, as `=TRUE`. A text that reads as a number keeps the quote that makes it a text.
* A turned reference keeps its distance with the two axes exchanged: a total under a column becomes a
  total at the end of a row. A reference fixed on both axes stays, and `$A1` becomes `A$1`.
* A text of another application has values alone. It turns, and it has no format to paste.

**Inside an edit session** the selection of the text wins: a copy returns the selected substring and
a cut deletes it. The grid range is only consulted in navigation mode.

**Rendering.**

| What | Drawn as |
|---|---|
| the copied range | an animated dashed outline, until Escape or the next copy (`TRAME-UI-301`) |
| the pasted range | selected as a whole, anchor at the landing cell (`TRAME-UI-303`) |
| a refused move | a toast that names the merge or the data rule (`TRAME-387`) |
| a refused paste | a toast, raised from `PasteRejected`, which nothing constructs (section 6) (`TRAME-UI-125`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| Copy is built in the Logic thread | building the payload from the UI cache | it is what a viewport-limited copy does: the UI holds one viewport, so a copy built there would silently truncate at the edge of what was scrolled. The Logic thread holds the document, and `Ctrl+A` then copy has to mean the whole selection. |
| The OS write happens one frame later | preparing a payload ahead of every copy | the payload does not exist yet when the key fires, so preparing one ahead means preparing it for every selection change on the chance a copy follows. Rejected in `ambre-spec-clipboard.md`. |
| The OS write happens one frame later | holding a promise in the clipboard item | the async clipboard API needs the user activation the key opened, and a promise outlives it. One frame is inside that window. Rejected in `ambre-spec-clipboard.md`. |
| A cut clears its source on the paste | clearing at cut time | it is what a delete already does: a cut that clears at once and is never pasted destroys data with no gesture to blame. |
| A cut and its paste are one command | a paste, then a clear of the source | the two are two undo items, and a reference has no moment to follow the block. The clear also names positions, which are other cells once the sheet on screen changed. |
| A range follows the end that moves along it, inward too | the narrower range of Excel | Excel is reported to narrow a range whose end is cut and pasted inside it: `SUM(C3:D3)` reads `SUM(D3:D3)` once another cell is pasted on `C3`. Ambre does the same for a covered end, whose value is gone. For a moved end the value still stands, and a range that dropped it would change a sum with no warning. The Excel case rests on one user report on Microsoft Q&A, thread 5449325, read on 2026-12-25. No Excel was run. |
| A formula typed during a move reads the cell it named | a record of each move, applied to what arrives later | the document holds no such record, so it asks a schema step. A record also never ends: a peer that comes back after a month still sends a formula over the old cells. |
| A second paste of a cut is a copy | nothing, as Excel empties its clipboard | the user asked for the values and the clipboard still holds them. A copy writes them and takes nothing away. |
| A rule or a format the block holds a part of stays | a split into the parts, as Excel does | one register holds one rectangle, so a split writes up to four new rules for one. Two peers that each split one rule leave both sets. |
| A thread stays when its cell goes to another sheet | a copy of the thread in the map of that sheet | the copy would be this user's write, so each reply would name an author who did not write it. |
| The typed payload is opaque bytes under a private MIME type | one interchange format shared by every app | it is the cross-app follow-up, not this. Each app owns its own shape, and the plain-text mirror is what crosses to other applications. |
| The special paste has four entries | a dialog that also adds, subtracts and multiplies, as Excel has | ruled by the owner on 2026-12-28: four lines name what they do, and a dialog asks for a choice at each paste. |
| A pasted formula shifts, a pasted literal does not | keeping the source references as they are | a reference is relative unless a `$` anchors it (`TRAME-367`), as in Excel and Sheets. A paste that shifted nothing would break every formula it moved, and leave the `$` with nothing to say. |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A formula typed during a move.** It reads the emptied cell (section 2). Nothing tells its author
  that the cell moved.
* **A thread on a cell that goes to another sheet.** It stays on the source cell (section 5).
* **A rule or a conditional format cut by the edge of a block.** It stays whole at the source.
* **A copy that lands past the grid.** The destination is clamped for the selection but nothing
  refuses a payload whose extent runs past the last row or column. A move past the grid is refused.
* **A copy is never refused.** `TrameEvent::PasteRejected` is declared in `ambre-bus` and matched
  twice in the chrome, and no site in the workspace constructs it. The toast section 4 draws has no
  producer, so a paste that cannot land says nothing.
* **A cut leaves the formatting of its source behind.** The source keeps its style register, while
  the target takes the format of each cell with a text. Excel moves the format and leaves the source
  bare.
