# AMBRE -- FEATURE: CELL EDITING (INLINE EDITOR AND FORMULA BAR)

**Type:** Vertical (feature)

> A user types into a cell. What reaches the document is the raw text; what the grid shows is the
> computed value. Reopening the cell shows the formula again, never its result.

One edit session, two surfaces: the editor over the cell and the bar above the grid. They are one
feature because they share one buffer: typing in either is typing in the same edit. They are also
one because a commit is the tail of a session, not a second thing.

The same document holds the gate the commit passes through: a protection says who may write, a
validation says what may be written. Neither is built.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-011` | `INV` | The viewport MUST carry each cell's raw text alongside its displayed value, so reopening the editor shows the formula. | this spec section 3 | `ambre_trame::ui::grid::tests::group2::viewport_data_preserves_formula_raw_for_editing`; `::optimistic_commit_does_not_echo_formula_as_result` | none | verified |
| `TRAME-UI-050` | `INV` | The editor MUST hold no buffer of its own: every buffer operation resolves to the shared text core. | this spec section 3 | type-level -- `CellEditor` owns a `TextEditor` and nothing else, and reaches it through `Deref` and `DerefMut`, so no second buffer can exist; `ambre_trame::ui::grid::tests::editor_parity::parity_caret_motion_and_insert`; `::parity_shift_selection`; `::parity_select_replace_and_delete`; `::parity_backspace_and_delete_forward`; `::parity_selection_collapse_on_arrows` -- the behaviour equal to the core's | none | verified |
| `TRAME-UI-055` | `INV` | The formula bar and the in-cell editor MUST show one buffer, never two. | this spec section 4 | `ambre_trame::ui::view::view_tests::the_bar_and_the_cell_show_one_buffer` -- without the focus the bar reads the buffer, and with it the buffer reads the bar | none | verified |
| `TRAME-UI-155` | `INV` | An edit session MUST open on a user gesture alone. | this spec section 4 | `ambre_trame::ui::view::tests::only_a_typed_text_opens_an_edit_from_the_formula_bar` -- the decision; `ambre_trame::ui::view::view_tests::only_a_text_typed_in_the_bar_opens_a_session` -- the frame sync feeding it: the focus alone opens nothing; `ambre_app::shell::trame_entries::the_formula_bar_edits_from_its_own_keys` | none | verified |
| `TRAME-FEAT-024` | `INV` | Protection MUST identify its author by `Id<User>`, never by `pub_key`. | this spec section 3 | type-level -- `ProtectionRecord` holds an `Id<User>` for its author and for each user allowed, and no key | none | verified |
| `TRAME-FEAT-103` | `INV` | A protected range MUST follow its lines through an insert, a delete and a move of a line, and keep its rectangle through a sort. One with no line left goes. | this spec section 3; `TRAME-227` | `ambre_trame::logic::protections::tests::a_range_follows_its_lines` -- each edit, to a peer, then undone; `::a_range_over_whole_columns_stays_whole` | none | verified |
| `TRAME-FEAT-107` | `CONC` | Two protections made at once MUST both stay, and a line inserted meanwhile MUST move their ranges on every peer. | this spec section 3 | `ambre_trame::logic::protections::tests::a_protection_and_a_peer_edit_at_once_converge` | none | verified |
| `TRAME-FEAT-085` | `INV` | A `ListRange` validation MUST name its range by the lines and the sheet id it covers, so an insert, a delete and a rename keep it on the same cells. | this spec section 3 | `ambre_trame::logic::tests::group19::a_list_range_follows_its_lines_and_its_sheet` -- a row inserted inside the range, then the source sheet renamed; `ambre_trame::logic::following::tests::a_list_source_shrinks_with_its_rows` -- the first row, then the last one deleted | none | verified |
| `TRAME-UI-010` | `OBS` | An optimistic commit MUST NOT display the formula source as its own result. | this spec section 3 | `ambre_trame::ui::grid::tests::group2::optimistic_commit_does_not_echo_formula_as_result` | none | verified |
| `TRAME-UI-091` | `OBS` | The name box MUST name the selected range, and the formula bar MUST show the content of its anchor, the cell the edit will reach. | this spec section 4; `audits/mockup-comparison-2026-12-02.md section 9` | `ambre_trame::ui::view::view_tests::the_name_box_names_the_range_and_the_bar_shows_the_anchor` -- one cell, then a range swept with `Shift` and the arrows; `ambre_belt::trame_grid::tests::the_arrows_and_tab_move_the_active_cell` -- in the browser, the name box follows each move | none | verified |
| `TRAME-UI-200` | `OBS` | The formula bar MUST take 32 CSS pixels, its border included. | this spec section 4, the look of the bar | `ambre_trame::tests::chrome_ui::the_formula_bar_takes_the_row_of_the_mockup` -- wasm tier under the shell and token sheets, the box of the row | none | verified |
| `TRAME-UI-201` | `OBS` | The name box of the formula bar MUST take 78 CSS pixels. | this spec section 4, the look of the bar | `ambre_trame::tests::chrome_ui::the_formula_bar_takes_the_row_of_the_mockup` -- wasm tier, the box of the name box | none | verified |
| `TRAME-UI-202` | `OBS` | Between the name box and the content, the formula bar MUST show the mark `fx` in italics, in the face of the bar. The shared chrome mockup sets it in its page serif, which the chrome never names (`CHROME-201`). | this spec section 4, the look of the bar | `ambre_trame::tests::chrome_ui::the_formula_bar_takes_the_row_of_the_mockup` -- wasm tier, the text, the slant and the order of the three | none | verified |
| `TRAME-UI-203` | `OBS` | The name box and the content of the formula bar MUST take the platform's monospace face at 13 pixels. The mockup sets 12.5 pixels of JetBrains Mono, but the chrome loads no web face and its type scale holds no half step. | this spec section 4, the look of the bar | `ambre_trame::tests::chrome_ui::the_formula_bar_takes_the_row_of_the_mockup` -- wasm tier, the computed face and size of both | none | verified |
| `TRAME-UI-208` | `OBS` | On a phone, the formula bar MUST show while a cell is edited. | this spec section 4; `ambre-spec-adaptive-layout.md`; `research/ambre-trame-open-choices-study.md` section 3, ruled by the owner on 2026-12-10 | `ambre_trame::tests::chrome_ui::a_phone_shows_the_formula_bar_while_a_cell_is_edited` -- wasm tier, the row is gone with no session and shows with one | none | verified |
| `TRAME-UI-366` | `OBS` | While a formula is edited, each reference MUST show in one colour in the cell, in the formula bar and on the frame of its cells. Two that name the same cells MUST share it. | this spec section 4, the references of a formula, ruled by the owner on 2026-12-28 | `ambre_trame::ui::view::view_tests::picking::the_grid_frames_the_cells_a_formula_reads`; `ambre_trame::ui::formula_refs::tests::a_reference_keeps_one_colour`; `ambre_trame::tests::chrome_ui::the_bar_colours_the_references_of_a_formula` -- wasm tier, the letters under the field; `ambre_trame::ui::formula_refs::tests::the_ink_of_the_bar_holds_the_whole_text` | none | verified |
| `TRAME-UI-365` | `OBS` | The field of a formula edited in a cell MUST show the whole formula inside the grid. It grows to the right, then to the left, then wraps. | this spec section 4, the references of a formula, ruled by the owner on 2026-12-28 | `ambre_trame::ui::view::view_tests::picking::the_field_of_a_formula_is_shown_whole` -- the last column in view, which the window cuts; `ambre_canvas::editor::tests::a_word_past_the_width_breaks_when_the_host_asks` | none | verified |
| `TRAME-UI-284` | `INV` | The orders of the lines kept for a view that lags MUST stay within their row of the budget register. A position on an order let go MUST be refused. | this spec section 3, the lines a command names; `ambre-spec-budgets.md section 6` | `ambre_trame::logic::shown_lines::tests::a_sleeping_view_keeps_three_orders` -- fifty inserts of a peer with no answer of the view; `::a_layout_let_go_is_refused_until_the_view_catches_up` -- and a view up to date keeps none | none | verified |

### 1.2 Open an edit session and type

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-156` | `POST` | Opening a session on a cell that holds a formula MUST seed the buffer with the formula, never with its result. | this spec section 4 | `ambre_trame::ui::view::view_tests::a_session_on_a_formula_starts_from_the_formula` -- a cell shown as `3` opens on `=1+2`; `ambre_trame::ui::view::view_tests::entries::a_double_click_opens_the_editor_on_the_formula` | none | verified |
| `TRAME-UI-157` | `POST` | `Alt+Enter` MUST be the only way to put a newline inside a cell. | this spec section 4; `research/ambre-trame-choices-study.md` section 3 | `ambre_trame::ui::view::view_tests::alt_enter_is_the_newline` -- `Alt+Enter` leaves the session open, and the bare `Enter` commits the two lines | none | verified |
| `TRAME-UI-158` | `FRAME` | An open session MUST NOT write to the document before it is committed. | this spec section 3 | `ambre_trame::ui::view::view_tests::an_open_session_writes_nothing_and_holds_the_grid` -- typing, a composition and the buffer keys send no write | none | verified |
| `TRAME-UI-159` | `FRAME` | While a session is open in Edit mode, a key that edits the buffer MUST NOT move the grid selection. | this spec section 4; `research/ambre-trame-choices-study.md` section 4 | `ambre_trame::ui::view::view_tests::an_open_session_writes_nothing_and_holds_the_grid` -- after `F2`, the arrows, `Home`, `End`, the deletes, `Shift` and `Ctrl+A` leave the active cell and the selection put, and send no move; `ambre_trame::ui::view::view_tests::entries::each_editing_key_acts_on_the_text_alone` | none | verified |
| `TRAME-UI-297` | `POST` | In an open session, `Ctrl+A` MUST select the whole buffer, never the grid. | this spec section 4 | `ambre_trame::ui::view::view_tests::entries::select_all_in_a_session_takes_the_text_alone` | none | verified |
| `TRAME-UI-214` | `POST` | A session opened by a typed character that is no `=` MUST commit and move on a bare arrow. A session opened another way MUST move the caret on it, and `F2` MUST toggle the two. | this spec section 4; `research/ambre-trame-choices-study.md` section 4 | `ambre_trame::ui::view::view_tests::an_arrow_commits_after_a_typed_entry_and_moves_the_caret_after_f2` -- a typed entry, `F2` both ways, a session opened on `F2`, a typed formula | none | verified |
| `TRAME-UI-255` | `POST` | While a formula is open in a cell, `F4` MUST turn the reference the caret touches to the next of `$A$1`, `A$1`, `$A1` and `A1`. | this spec section 4; `features/ambre-spec-trame-formula-engine.md section 4` | `ambre_trame::ui::view::view_tests::f4_turns_the_reference_at_the_caret_of_the_editor`; `ambre_xlsx::formula::tests::f4_turns_the_reference_under_the_caret_through_the_four_forms`; `::f4_turns_each_reference_of_a_sweep_alike_and_keeps_it_swept`; `::f4_leaves_what_is_no_reference`; `ambre_canvas::editor::tests::a_rewrite_sets_the_text_and_the_selection`; `ambre_belt::trame_grid::tests::f4_anchors_a_reference_and_a_copy_holds_it` | none | verified |
| `TRAME-UI-256` | `POST` | `F4` in the formula bar MUST turn the reference its caret touches as it does in the cell, with the caret left after the reference. | this spec section 4; `TRAME-UI-255` | `ambre_belt::trame_grid::tests::f4_anchors_a_reference_and_a_copy_holds_it` -- two presses in the bar, the caret read after each, then the commit | none | verified |
| `TRAME-UI-367` | `POST` | While a formula is edited, a press or a drag on the grid MUST write its cells where a reference can stand. The next press MUST replace that reference until a key follows it. | this spec section 4, the references of a formula, ruled by the owner on 2026-12-28 | `ambre_trame::ui::view::view_tests::picking::a_press_writes_the_cell_where_a_reference_may_stand`; `ambre_trame::ui::view::view_tests::picking::a_drag_writes_the_range_and_shift_stretches_it`; `ambre_trame::ui::view::view_tests::picking::a_press_on_a_header_writes_the_whole_line`; `ambre_trame::ui::view::view_tests::picking::a_press_before_the_paint_waits_for_the_typed_key`; `ambre_xlsx::formula::tests::a_reference_stands_after_a_sign_a_parenthesis_or_a_separator` | none | verified |
| `TRAME-UI-360` | `POST` | Where no reference can stand, a press on the grid MUST commit the formula and select the cell under it. | this spec section 4, the references of a formula, ruled by the owner on 2026-12-28 | `ambre_trame::ui::view::view_tests::picking::a_press_elsewhere_ends_the_formula`; `::a_press_finishes_a_formula_that_does_not_read_as_enter_does` -- an extra bracket, a missing one, two numbers side by side | none | verified |
| `TRAME-UI-361` | `POST` | A formula MUST stay open when the user shows another sheet, and a reference picked there MUST name that sheet. Its commit and its cancel MUST show the sheet of the formula again. | this spec section 4, the references of a formula, ruled by the owner on 2026-12-28 | `ambre_trame::ui::view::view_tests::picking::a_formula_stays_open_on_another_sheet_and_names_it`; `ambre_trame::ui::view::view_tests::picking::a_plain_text_is_written_when_the_sheet_changes` -- a text that is no formula is written on its own sheet; `ambre_trame::ui::formula_refs::tests::a_reference_names_its_sheet` | none | verified |
| `TRAME-UI-362` | `POST` | A drag on the corner of a frame MUST resize its reference, and a drag on its side MUST move it. Both MUST keep the `$` marks. | this spec section 4, the references of a formula, ruled by the owner on 2026-12-28 | `ambre_trame::ui::view::view_tests::picking::a_drag_on_a_frame_resizes_or_moves_its_reference`; `ambre_trame::ui::formula_refs::tests::a_reference_is_spelled_with_its_marks` | none | verified |
| `TRAME-UI-363` | `POST` | In a typed formula, an arrow MUST pick the cell beside the edited one where a reference can stand, and move the caret elsewhere. `Shift` MUST stretch the reference. | this spec section 4, the references of a formula, ruled by the owner on 2026-12-28 | `ambre_trame::ui::view::view_tests::picking::an_arrow_picks_a_cell_where_a_reference_may_stand` | none | verified |
| `TRAME-UI-364` | `POST` | While a formula is edited, a `$` button beside it MUST turn the reference at the caret as `F4` does, and leave the focus where it is. | this spec section 4, the references of a formula; `TRAME-UI-255`, ruled by the owner on 2026-12-28 | `ambre_trame::ui::view::view_tests::picking::the_anchor_button_turns_the_reference_at_the_caret`; `ambre_trame::tests::chrome_ui::the_anchor_button_turns_the_reference_in_the_bar` -- wasm tier, with the caret and the focus of the bar | none | verified |
| `TRAME-UI-056` | `FRAME` | A composition in progress MUST NOT reach the document before it ends. | this spec section 4 | `ambre_trame::ui::view::view_tests::an_open_session_writes_nothing_and_holds_the_grid` -- a composition update and its end send no write | none | verified |
| `TRAME-UI-383` | `POST` | In a cell under edit, the chords of the keyboard MUST move and erase by word, by line and by text. | this spec section 4; `UI-THREAD-096`; `CANVAS-118`; `CANVAS-121` | `ambre_app::shell::text_chord::a_cell_under_edit_answers_the_chords_of_the_keyboard` -- wasm tier | none | verified |

### 1.3 Commit the edit

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-051` | `PRE` | A commit started from the grid MUST read the buffer only after the paint flush applied the queued edits. | this spec section 3 | `ambre_trame::ui::view::view_tests::a_grid_commit_reads_the_buffer_after_the_flush` -- at key time nothing is committed, and the commit after the paint carries both queued insertions | none | verified |
| `TRAME-UI-160` | `POST` | A commit MUST send the buffer's raw text to the cell the session opened on. | this spec section 2; section 3 | `ambre_trame::logic::tests::group9::a_commit_lands_on_its_cell_after_a_peer_inserts_a_row_above`; `::a_commit_past_the_used_range_follows_an_insert_above`; `ambre_trame::ui::grid::tests::session::a_commit_names_the_session_and_no_position`; `ambre_trame::ui::view::view_tests::moved_lines::the_screen_follows_its_lines_before_an_answer` -- the editor shows the cell it writes; `ambre_belt::trame_grid::tests::a_typed_value_commits_with_enter_and_with_tab` -- in the browser, the value typed reads back in its cell; `ambre_belt::trame_grid::tests::a_text_follows_its_row_when_a_peer_moves_or_deletes_it` -- in two browsers, a peer inserts a row above the open editor | none | verified |
| `TRAME-UI-054` | `POST` | A commit of empty text MUST clear the cell. | this spec section 3 | `ambre_trame::logic::tests::group1::edited_text_overrides_generated_label` -- it writes a value, then commits an empty text, and reads the cell back blank | none | verified |
| `TRAME-UI-052` | `POST` | A commit MUST close the undo group, so one edit is one undo item. | this spec section 3 | `ambre_trame::logic::tests::group1::undo_then_redo_round_trips_a_cell_edit`; `group2::filtered_column_edit_is_one_undo_item`; `ambre_belt::trame_grid::tests::undo_takes_back_one_edit_and_redo_brings_it_back` -- in the browser, `Ctrl+Z` takes back the second commit alone | none | verified |
| `TRAME-UI-161` | `POST` | A commit by `Enter` MUST move the selection down. | this spec section 4 | `ambre_trame::ui::view::view_tests::enter_moves_down_and_tab_moves_right`; `ambre_belt::trame_grid::tests::a_typed_value_commits_with_enter_and_with_tab` -- in the browser, the live region names the cell below; `ambre_app::shell::trame_entries::the_formula_bar_edits_from_its_own_keys` | none | verified |
| `TRAME-UI-171` | `POST` | A commit by `Tab` MUST move the selection right. | this spec section 4 | `ambre_trame::ui::view::view_tests::enter_moves_down_and_tab_moves_right`; `ambre_belt::trame_grid::tests::a_typed_value_commits_with_enter_and_with_tab` -- in the browser, the live region names the cell to the right; `ambre_app::shell::trame_entries::the_formula_bar_edits_from_its_own_keys` | none | verified |
| `TRAME-UI-384` | `POST` | After a run of `Tab`, `Enter` MUST move to the next row, under the column where the run began. Any other move MUST end the run. | this spec section 4 | `ambre_trame::ui::view::view_tests::enter_after_a_run_of_tab_goes_to_the_next_row`; `ambre_trame::ui::view::view_tests::another_move_ends_a_run_of_tab` | none | verified |
| `TRAME-UI-183` | `FRAME` | A text or a key typed after a committing chord MUST NOT reach the buffer that chord commits. | this spec section 4 | `ambre_trame::ui::view::view_tests::a_text_typed_before_the_commit_frame_reaches_the_next_cell`; `::a_grid_chord_pressed_before_the_commit_frame_follows_the_commit` -- `Ctrl+Home` and the other chords of the grid, after `Tab` and after `Enter`; `ambre_belt::trame_grid::tests::a_copied_range_pastes_with_its_formula_shifted` -- its setup types `21`, `Tab` and a formula in one burst | none | verified |
| `TRAME-UI-276` | `POST` | While a cell is edited, the text input MUST follow its cell when a line above it changes size. | this spec section 4; `TRAME-UI-272` | `ambre_trame::ui::view::view_tests::the_input_pipe_follows_its_cell_when_a_row_above_grows` | none | verified |
| `TRAME-UI-278` | `FRAME` | A text, a commit or a cancel of the formula bar MUST reach the cell the bar was on, whatever input of the grid comes before the frame that reads it. | this spec section 4, the formula bar; `TRAME-UI-169` | `ambre_trame::ui::view::view_tests::an_input_before_the_frame_follows_the_commit_of_the_bar` -- keys, a text and a press, after `Enter` and after `Tab`; `::an_input_before_the_frame_follows_the_cancel_of_the_bar`; `::a_press_before_the_frame_commits_the_text_of_the_bar`; `::a_text_of_the_bar_outlives_its_focus`; `::a_commit_of_the_bar_stays_in_its_document`; `ambre_trame::tests::chrome_ui::an_input_right_after_a_commit_of_the_bar_follows_it` -- wasm tier, the signals of the page, each action served once; `ambre_belt::trame_grid::tests::a_commit_of_the_bar_lands_with_no_frame_before_the_next_key` | none | verified |
| `TRAME-UI-279` | `FRAME` | A commit of the formula bar MUST leave before a command of the chrome sent after it, a tab switch included. | this spec section 4, the formula bar; `TRAME-UI-278` | `ambre_belt::trame_grid::tests::a_commit_of_the_bar_lands_before_a_tab_switch` -- in the browser, the frames held from the typing to the switch, then both sheets read back | none | verified |
| `TRAME-UI-280` | `FRAME` | A key an input method takes in the formula bar MUST ask for no commit and no cancel. | this spec section 4, the formula bar; `TRAME-UI-056` | `ambre_trame::tests::chrome_ui::a_composition_in_the_bar_keeps_its_keys` -- wasm tier, `Enter`, `Tab` and `Escape` during a composition, then after it | none | verified |
| `TRAME-UI-253` | `FRAME` | A text typed right after a view command of the chrome MUST follow it, and the command MUST follow a waiting commit. | this spec section 4, a command of the chrome; `CHROME-255`; `TOILE-UI-395` | `ambre_trame::tests::chrome_ui::a_text_typed_right_after_insert_function_follows_the_sign` -- wasm tier, the function and the text with no frame between them; `ambre_trame::tests::chrome_ui::insert_function_lets_a_waiting_commit_land_first` -- wasm tier, the committed text lands, then the formula | none | verified |
| `TRAME-UI-162` | `FRAME` | A commit MUST NOT write to any cell other than the one the session opened on. | this spec section 2; section 3 | `ambre_trame::logic::tests::group9::a_commit_lands_on_its_cell_after_a_peer_inserts_a_row_above`; `::a_commit_past_the_used_range_stays_below_a_sort` -- the last row lands in the middle, and the text takes no filled row; `::a_peer_delete_of_the_row_or_column_closes_the_session_with_no_write` | none | verified |
| `TRAME-UI-281` | `FRAME` | A fill of the selection MUST write on the sheet its session opened on alone, whichever tab shows when it arrives. | this spec section 3, the pin; `TRAME-UI-162` | `ambre_trame::ui::view::view_tests::stale_seed::a_fill_lands_on_its_sheet_after_a_tab_switch` -- a tab press leaves before the fill, then both sheets are read, and one undo takes the fill back | none | verified |
| `TRAME-UI-176` | `FAIL` | Given a sheet, row or column a peer deletes while a session is open on it, the commit MUST write nothing. The typed text MUST stay in the editor, and the user MUST read that the cell is gone. | this spec section 2; `features/ambre-spec-trame-sheets.md` (`TRAME-075`) | `ambre_trame::logic::tests::group9::a_peer_delete_of_the_row_or_column_closes_the_session_with_no_write`; `::a_peer_delete_of_the_sheet_being_read_leaves_the_reader_on_another`; `::an_ended_session_writes_nothing`; `::a_commit_after_a_tab_switch_lands_on_the_session_sheet`; `ambre_trame::tests::chrome_ui::a_lost_edit_reaches_the_user`; `ambre_trame::ui::view::view_tests::moved_lines::a_text_whose_row_is_gone_stays_in_the_editor` -- before and after the commit leaves, `Enter` pressed again, then `Escape`; `::enter_then_escape_close_an_editor_whose_cell_is_gone`; `::a_text_whose_sheet_is_gone_stays_in_the_editor`; `ambre_belt::trame_grid::tests::a_text_follows_its_row_when_a_peer_moves_or_deletes_it` | none | verified |
| `TRAME-UI-252` | `FAIL` | A session that opened on a text its cell no longer held MUST write nothing. A refused commit of a typed text MUST say so. | this spec section 3, the text an editor opens on | `ambre_trame::ui::view::view_tests::stale_seed::a_commit_from_an_editor_opened_on_an_old_text_writes_nothing` -- an undo, a row deletion, a sort, a sheet switch and a peer's write, each with `F2`, a double-click and the bar; `::a_fill_from_an_old_text_writes_nothing`; `::a_refused_edit_says_so_when_it_loses_a_text`; `::an_editor_opened_on_an_old_text_takes_the_text_the_cell_holds`; `::a_waiting_commit_never_joins_a_text_the_user_did_not_see`; `::a_typed_text_replaces_a_cell_the_view_shows_late` | none | verified |
| `TRAME-UI-163` | `FAIL` | A commit the queue cannot carry MUST NOT leave the cell reading as written. | this spec section 3 | `ambre_bus::outbox::tests::a_full_channel_holds_the_command_instead_of_dropping_it`; `::the_hold_bound_refuses_rather_than_grows` -- the outbox; `ambre_trame::ui::view::view_tests::a_refused_commit_leaves_the_stored_value` -- a commit the Logic thread never receives leaves the cell on its stored value | none | verified |
| `TRAME-UI-164` | `FAIL` | A write the document cannot store MUST say so. | this spec section 3; section 5 | `ambre_trame::logic::tests::group3::write_beyond_the_cap_is_refused_and_said` | none | verified |

### 1.4 Cancel the edit

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-165` | `POST` | Escape MUST close the session and leave the cell reading as it was stored. | this spec section 4 | `ambre_trame::ui::view::view_tests::escape_closes_the_session_with_no_write` -- the cell and the bar read the stored value; `ambre_belt::trame_grid::tests::escape_leaves_the_cell_as_it_was_stored` -- in the browser, the live region and the formula bar; `ambre_app::shell::trame_entries::the_formula_bar_edits_from_its_own_keys` | none | verified |
| `TRAME-UI-015` | `FRAME` | Escape MUST send no write: the release of the session MUST be the only command it emits. | this spec section 4 | `ambre_trame::ui::view::view_tests::escape_closes_the_session_with_no_write` -- the release is the one command sent | none | verified |

### 1.5 Fill the selection with one value

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-053` | `POST` | One value typed into a multi-cell selection MUST be one undo item, not one per cell. | this spec section 4 | `ambre_trame::logic::tests::group2::batch_write_is_one_undo_item`; `ambre_app::shell::trame_entries::undo_and_redo_walk_the_edits_from_each_way_in` | none | verified |
| `TRAME-UI-166` | `POST` | A filled formula MUST reach each selected cell with each relative reference shifted by the offset of that cell from the active cell. | this spec section 4; `research/ambre-trame-open-choices-study.md` section 2 | not built | unbuilt -- lands with the `Trame takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TRAME-UI-167` | `POST` | A fill MUST keep the selection and the active cell where they were. | this spec section 4 | `ambre_trame::ui::view::view_tests::a_filled_formula_reaches_each_selected_cell_as_typed` | none | verified |
| `TRAME-UI-168` | `FRAME` | A fill MUST NOT reach a cell outside the selection. | this spec section 4 | `ambre_trame::ui::view::view_tests::a_filled_formula_reaches_each_selected_cell_as_typed` -- the batch names the four selected cells and no other | none | verified |

### 1.6 Edit from the formula bar

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-169` | `POST` | A commit from the formula bar MUST write the bar's text, not the buffer the grid last held. | this spec section 4 | `ambre_trame::ui::view::view_tests::a_commit_from_the_bar_writes_the_bar` -- the grid buffer reads `ab`, the bar `xyz`, and the commit carries `xyz`; `::a_commit_whose_bar_lost_the_focus_writes_the_text_of_the_bar` -- the focus leaves before the frame that reads the commit; `ambre_app::shell::trame_entries::the_formula_bar_edits_from_its_own_keys` | none | verified |
| `TRAME-UI-092` | `FRAME` | Typing in the formula bar MUST NOT move the focus out of it. | this spec section 4 | `ambre_trame::ui::view::view_tests::only_a_text_typed_in_the_bar_opens_a_session` -- opening the session from the bar asks the pipe for no focus; `ambre_app::shell::trame_entries::the_formula_bar_edits_from_its_own_keys` | none | verified |
| `TRAME-UI-254` | `POST` | On a cell being edited, the function MUST put `=` in front of a text that lacks it, and change no other text. The caret MUST stay on its letter, and the focus where it is. | this spec section 4, a command of the chrome; `CHROME-255` | `ambre_trame::ui::view::view_tests::the_function_goes_in_front_of_the_open_text`; `ambre_trame::ui::view::view_tests::the_function_leaves_an_open_formula_alone`; `ambre_trame::ui::view::view_tests::the_function_turns_a_typed_text_to_edit_mode`; `ambre_trame::ui::view::view_tests::the_function_keeps_a_composition_under_way`; `ambre_trame::ui::view::view_tests::the_function_follows_the_same_rule_in_the_bar`; `ambre_trame::ui::view::view_tests::stale_seed::a_function_on_an_old_text_leads_the_text_the_cell_holds`; `ambre_trame::tests::chrome_ui::insert_function_in_the_bar_keeps_its_caret` -- wasm tier, the caret and the focus of the bar | none | verified |

### 1.7 Write into a protected or validated range

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-023` | `PRE` | The write MUST be judged against the user the session carries, never an identity read out of the payload. | this spec section 3 | `ambre_trame::logic::protections::tests::the_author_the_allowed_and_an_owner_write` -- one workbook, four sessions | none | verified |
| `TRAME-FEAT-104` | `POST` | The author of a protection, each user it allows and each owner of the document MUST write in its range. | this spec section 3 | `ambre_trame::logic::protections::tests::the_author_the_allowed_and_an_owner_write`; `ambre_logic::dispatch::tests::a_protection_reads_the_role_and_the_members` -- the role Sync resolves | none | verified |
| `TRAME-FEAT-021` | `POST` | A `Warn` validation MUST allow the mutation and surface a warning alongside it. | this spec section 3 | `ambre_trame::logic::tests::group18::a_warn_rule_writes_and_warns` -- the value lands with a warning | none | verified |
| `TRAME-FEAT-101` | `POST` | An `Info` validation MUST write the value and show the message of the rule as a plain notice. | this spec section 3 | `ambre_trame::logic::tests::group18::an_info_rule_writes_and_shows_its_message` -- the value lands, with the rule itself as the default words | none | verified |
| `TRAME-FEAT-047` | `FRAME` | A blocked write MUST emit no CRDT delta. | this spec section 3 | `ambre_trame::logic::tests::group18::a_reject_rule_blocks_the_write_and_names_the_rule` -- no delta, through the cell write and the edit commit | none | verified |
| `TRAME-FEAT-020` | `FAIL` | A `Reject` validation MUST block the local mutation and name the rule it broke. | this spec section 3; section 5 | `ambre_trame::logic::tests::group18::a_reject_rule_blocks_the_write_and_names_the_rule` -- the cell keeps its value and the error names the rule, the author's message or the rule itself; `ambre_trame::logic::tests::group18::each_validation_kind_admits_what_it_names` -- a list, a decimal and a whole range, a text length; `ambre_trame::logic::tests::group18::a_rule_is_stored_whole_and_replaced_by_an_overlap` -- a whole-column rule after a reload, and one rule replacing another | none | verified |
| `TRAME-FEAT-048` | `FAIL` | A write by a user a protection does not allow MUST be refused, and MUST name the range, its author and the reason they gave. | this spec section 3 | `ambre_trame::logic::protections::tests::a_typed_value_is_refused_in_a_closed_cell`; `::a_command_over_a_closed_range_is_refused_whole` -- thirteen commands that move or join cells; `::a_command_beside_a_closed_range_lands`; `::a_cut_leaves_and_reaches_no_closed_cell`; `ambre_trame::ui::protections::tests::a_refusal_names_the_range_the_reason_and_the_cells_left`; `::a_refusal_names_who_protected_the_range` | none | verified |
| `TRAME-FEAT-102` | `FAIL` | A batch over a protected range MUST leave each cell of it as it was, write every other cell, and count the cells it left. | this spec section 3; `TRAME-FEAT-081` | `ambre_trame::ui::protections::tests::a_refusal_names_the_range_the_reason_and_the_cells_left`; `ambre_trame::logic::protections::tests::a_batch_writes_the_open_cells_and_counts_the_others` -- a typed selection, a paste, a fill, a replace-all and a style | none | verified |
| `TRAME-FEAT-105` | `FAIL` | A change or a removal of a protection by a user who is neither its author nor an owner of the document MUST be refused. | this spec section 3 | `ambre_trame::logic::protections::tests::the_author_and_an_owner_alone_change_a_protection` -- a user allowed to write is refused, and the author stays through a change | none | verified |
| `TRAME-FEAT-106` | `FRAME` | An undo MUST NOT take a protection back. | `features/ambre-spec-trame-undo.md section 3` | `ambre_trame::logic::protections::tests::an_undo_leaves_a_protection` | none | verified |

### 1.8 Take in a write from a collaborator

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-081` | `FAIL` | A paste, a fill and a replace-all MUST leave as it was each cell whose value a `Reject` validation refuses, write every other cell, and name the first rule broken. | this spec section 3 | `ambre_trame::logic::tests::group19::a_paste_a_fill_and_a_replace_pass_the_gate` -- the refused cells keep their value, the others land, and one error names the rule | none | verified |
| `TRAME-FEAT-082` | `POST` | A paste, a fill and a replace-all MUST write each value a `Warn` or an `Info` validation refuses, and show the loudest notice alone. | this spec section 3 | `ambre_trame::logic::tests::group19::a_paste_a_fill_and_a_replace_pass_the_gate` -- the paste over a `Warn` rule lands whole, with one warning; `ambre_trame::logic::tests::group18::a_warning_comes_before_a_message_of_the_same_paste` | none | verified |
| `TRAME-FEAT-083` | `POST` | A `DateRange` validation MUST admit a value whose date serial lies between its bounds, each end admitted, and refuse every other value. | this spec section 3 | `ambre_trame::logic::tests::group19::a_date_rule_admits_the_dates_between_its_bounds` -- a typed date in range, one past each end, an open end, and a text | none | verified |
| `TRAME-FEAT-084` | `POST` | A `ListRange` validation MUST admit a value equal, the case folded, to the value a cell of its range shows, and refuse every other value. | this spec section 3 | `ambre_trame::logic::tests::group19::a_list_from_a_range_admits_what_the_range_shows` -- a text, a number, a formula result, and a value the range lacks | none | verified |
| `TRAME-FEAT-086` | `FAIL` | A `ListRange` validation over more than `LIST_RANGE_MAX_CELLS` cells, or over a sheet no tab carries, MUST be refused as not supported. | this spec section 3 | `ambre_trame::logic::tests::group19::a_list_range_too_large_or_off_the_workbook_is_refused` -- a whole column, and an unknown sheet id | none | verified |
| `TRAME-411` | `POST` | A delete of the validation shown MUST remove every validation that meets its range, those two users wrote at once among them. | this spec section 3; `TRAME-407` | `ambre_trame::logic::following::tests::a_delete_takes_every_validation_of_its_cells` | none | verified |
| `TRAME-FEAT-022` | `POST` | A remote delta violating a local validation or protection MUST be applied. | this spec section 3; section 5 | `ambre_trame::logic::tests::group18::a_peer_write_against_a_rule_lands_and_warns` -- the peer's value stays applied; `ambre_trame::logic::protections::tests::a_peer_write_under_a_protection_lands_and_warns` | none | verified |
| `TRAME-FEAT-050` | `POST` | A remote delta applied against a local validation or protection MUST surface a warning. | this spec section 5 | `ambre_trame::logic::tests::group18::a_peer_write_against_a_rule_lands_and_warns` -- the receiving peer is warned; `ambre_trame::logic::protections::tests::a_peer_write_under_a_protection_lands_and_warns` -- a write of an owner warns nobody; `ambre_trame::ui::protections::tests::a_breach_names_the_range_and_the_reason` | none | verified |
| `TRAME-FEAT-049` | `FRAME` | Taking in a remote delta MUST NOT refuse it, whatever local rule it breaks. | this spec section 3; section 5 | `ambre_trame::logic::tests::group18::a_peer_write_against_a_rule_lands_and_warns` -- the delta merges whole, whatever rule it breaks | none | verified |

### 1.9 Complete a name being typed

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-057` | `POST` | A function name being typed in a formula MUST offer the functions it starts, each with one line on what it answers. | this spec section 4, the help with a formula; section 5 | `ambre_trame::ui::completion::tests::a_typed_name_offers_the_functions_it_starts`; `ambre_trame::ui::completion::tests::nothing_is_offered_where_no_function_starts`; `ambre_trame::logic::formula::functions::tests::the_offered_functions_are_the_dispatched_ones` -- the list offers what the engine answers, and nothing else | none | verified |
| `TRAME-UI-058` | `POST` | A cell reference being typed in a formula MUST offer its completions. | this spec section 5 | not built | unbuilt -- lands with the `Post-V1 surface` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `TRAME-UI-170` | `FRAME` | Offering a completion MUST NOT ask the Logic thread. | this spec section 5 | `ambre_trame::ui::view::view_tests::offering::a_list_asks_the_logic_thread_nothing` | none | verified |
| `TRAME-UI-371` | `POST` | A list of functions MUST hold six at most, the most used first. A name typed whole comes before them. | this spec section 4, the help with a formula, ruled by the owner on 2026-12-28 | `ambre_trame::ui::completion::tests::a_list_offers_six_functions_at_most`; `ambre_trame::ui::completion::tests::a_typed_name_offers_the_functions_it_starts` | none | verified |
| `TRAME-UI-372` | `POST` | With a list open, `Tab` or a press MUST take a function with its parenthesis, and `Enter` MUST end the formula. The first `Escape` MUST close the list alone. | this spec section 4, the help with a formula, ruled by the owner on 2026-12-28 | `ambre_trame::ui::view::view_tests::offering::tab_takes_the_function_the_arrows_chose`; `ambre_trame::ui::view::view_tests::offering::tab_before_the_paint_reads_the_last_key`; `ambre_trame::ui::view::view_tests::offering::enter_ends_the_formula_whatever_the_list_offers`; `ambre_trame::ui::view::view_tests::offering::escape_closes_the_list_before_the_formula`; `ambre_trame::ui::view::view_tests::offering::a_press_on_a_function_takes_it`; `ambre_trame::ui::completion::tests::a_function_taken_opens_its_parenthesis_once`; `ambre_trame::tests::chrome_ui::the_bar_takes_a_function_by_tab_alone` -- wasm tier, with the focus in the bar | none | verified |
| `TRAME-UI-373` | `POST` | With the caret in a call, the arguments of the function MUST show, with a mark on the one at the caret. | this spec section 4, the help with a formula, ruled by the owner on 2026-12-28 | `ambre_trame::ui::completion::tests::the_call_around_the_caret_names_its_argument`; `ambre_trame::tests::chrome_ui::the_arguments_of_the_open_call_show` -- wasm tier | none | verified |

### 1.10 List the data rules of the selection

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-094` | `POST` | The data rules of the selection MUST name the validation whose range meets it, and the conditional formats of the scope asked: those meeting it, or every one of the sheet. | this spec section 3; `ambre-spec-trame-cell-styles.md` | `ambre_trame::logic::tests::group22::the_rules_of_the_selection_and_of_the_sheet` | none | verified |
| `TRAME-FEAT-093` | `POST` | A validation or a conditional format written here or by a collaborator MUST send the data rules again, in the scope last asked. | this spec section 3 | `ambre_trame::logic::tests::group22::a_rule_change_sends_the_rules_again` | none | verified |
| `TRAME-FEAT-095` | `POST` | A cell a list rule covers MUST offer the values of the list, those of a source range in its order with its blanks left out. | this spec section 3 | `ambre_trame::logic::tests::group22::a_list_cell_offers_its_values` | none | verified |
| `TRAME-FEAT-100` | `POST` | The validation form of the panel MUST read its numbers and its dates as cell entry reads them for this reader, a date also in the ISO form, and a source range as a formula reads one. A field that reads as nothing of its kind MUST write nothing and say why. | this spec section 3; `ambre-spec-locale.md` | `ambre_trame::logic::tests::group24::the_form_sets_the_rule_of_the_selection`; `ambre_trame::logic::tests::group24::the_form_reads_the_forms_of_the_reader`; `ambre_trame::logic::tests::group24::the_form_reads_a_source_range`; `ambre_trame::logic::tests::group24::an_unreadable_field_writes_nothing` | none | verified |
| `TRAME-FEAT-096` | `FRAME` | Listing the data rules or the values of a list MUST reach no collaborator. | this spec section 3 | type-level -- both handlers return `TrameOutcome::display_only`, which builds `update: None` | none | verified |

### 1.11 Show the data rules in the panel

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-233` | `OBS` | The context panel MUST show the validation, the conditional formatting, the protection and the names sections each only over a selection that holds such a rule or meets a name, or once the "+" row opened it, between Sort and filter and Sheet. | this spec section 3; `CHROME-436` | `ambre_trame::ui::data_tools::tests::a_data_section_shows_over_a_rule_or_once_opened`; `ambre_trame::ui::data_tools::tests::the_protections_show_over_a_protected_cell`; `ambre_trame::ui::names::tests::a_selection_meets_a_name_by_one_cell`; `ambre_trame::tests::chrome_ui::an_opened_section_outlives_the_size_of_a_row` -- wasm tier, a row that grows keeps it, a move closes it; `ambre_trame::tests::chrome_ui::the_data_sections_show_a_rule_and_the_plus_row_opens_the_rest` -- wasm tier, a rule, its form, then the "+" row | none | verified |
| `TRAME-UI-234` | `OBS` | The "+" row MUST offer each data section and the comments the panel hides. The context menu of a cell MUST reach each data section after the merge, and Comment last. | this spec section 3; `CHROME-209`; `CHROME-436` | `ambre_trame::ui::data_tools::tests::the_plus_row_offers_the_hidden_data_sections`; `ambre_trame::ui::data_tools::tests::the_comments_show_over_a_thread_or_once_opened`; `ambre_trame::tests::chrome_ui::the_data_sections_show_a_rule_and_the_plus_row_opens_the_rest` -- wasm tier, a rule, its form, then the "+" row | none | verified |
| `TRAME-UI-235` | `OBS` | The list of kinds of validation MUST offer each kind the store keeps, and show the kind of the stored rule. | this spec section 3 | `ambre_trame::ui::data_tools::tests::the_list_of_kinds_covers_every_stored_rule` | none | verified |
| `TRAME-UI-239` | `OBS` | Each control of a data section MUST send one command over the selection the Logic thread last answered, and none before its first answer. A stored rule MUST fill the form with texts that read back as the same rule. | this spec section 3 | `ambre_trame::ui::data_forms::tests::each_control_becomes_one_command_over_the_selection`; `ambre_trame::ui::data_forms::tests::a_stored_rule_fills_the_form`; `ambre_trame::ui::validation_form_state::tests::a_save_asks_for_each_value_the_user_gave`; `ambre_trame::ui::validation_form_state::tests::a_repeated_answer_keeps_the_typed_values_and_a_new_selection_drops_them`; `ambre_trame::tests::chrome_ui::the_data_sections_show_a_rule_and_the_plus_row_opens_the_rest` -- wasm tier, a rule, its form, then the "+" row | none | verified |
| `TRAME-UI-305` | `OBS` | The list of an invalid entry MUST offer to refuse it, to show a warning and to show a message. | this spec section 3; `TRAME-FEAT-020`; `TRAME-FEAT-021` | `ambre_trame::ui::validation_form_state::tests::the_list_offers_each_behaviour_of_an_invalid_entry` | none | verified |
| `TRAME-UI-306` | `OBS` | The list of an invalid entry MUST show the behaviour the stored rule holds. | this spec section 3; `TRAME-UI-239` | `ambre_trame::ui::validation_form_state::tests::a_rule_that_shows_a_message_fills_the_form_and_saves_the_same` | none | verified |
| `TRAME-UI-307` | `OBS` | The notice of an `Info` validation MUST show as an information, and the one of a `Warn` validation as a warning. | this spec section 3; `TRAME-FEAT-101` | `ambre_trame::tests::chrome_ui::a_rule_speaks_in_its_own_tone` -- wasm tier, the two toasts | none | verified |
| `TRAME-UI-308` | `OBS` | The protection section MUST list each protection of the sheet with its cells, its reason and who writes. A user `TRAME-FEAT-105` names MUST find a control that changes it and one that removes it. | this spec section 3; `TRAME-FEAT-105` | `ambre_trame::ui::protection_form_state::tests::a_line_names_the_cells_the_reason_and_who_writes`; `ambre_trame::ui::protection_form_state::tests::the_bin_removes_the_protection`; `ambre_trame::tests::chrome_forms::a_protection_is_made_from_the_selection` -- wasm tier, the button, the fields, then the command | none | verified |
| `TRAME-UI-309` | `OBS` | The form of a protection MUST start from the selection or from the stored protection. It MUST offer each member who writes in the document, less the author and the owners, who write already. | this spec section 3; `TRAME-FEAT-104` | `ambre_trame::ui::protection_form_state::tests::a_new_protection_sends_the_cells_the_reason_and_the_members`; `ambre_trame::ui::protection_form_state::tests::a_change_starts_from_the_stored_protection`; `ambre_trame::ui::protection_form_state::tests::another_sheet_closes_the_form`; `ambre_trame::tests::chrome_forms::a_protection_is_made_from_the_selection` -- wasm tier, the button, the fields, then the command | none | verified |
| `TRAME-UI-310` | `OBS` | The cells of a protection MUST read as `C2`, `C2:C8`, `C:D` or `2:4`, in any case. A text that names no cell of the sheet MUST write nothing, keep the form open and say so. | this spec section 3 | `ambre_trame::ui::protection_form_state::tests::a_text_that_names_no_cells_keeps_the_form_open`; `ambre_trame::ui::typed_range::tests::a_field_reads_cells_columns_and_rows`; `ambre_trame::ui::typed_range::tests::a_field_refuses_what_names_no_cell` | none | verified |

### 1.12 Show the values of a list cell

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-246` | `OBS` | While a list rule covers the active cell, the grid MUST draw an arrow at the right edge of that cell, and no arrow on a cell no list rule covers. | this spec section 4 | `ambre_trame::ui::renderer::tests::a_list_cell_draws_its_arrow`; `ambre_trame::ui::view::view_tests::the_arrow_of_a_list_cell_opens_its_values` -- the arrow follows the answer of the Logic thread | none | verified |
| `TRAME-UI-249` | `OBS` | On a phone, the values MUST show as a sheet along the foot of the window, with a grab bar, the name of the cell, and rows of at least 44 px. | this spec section 4; `CHROME-476` | `ambre_app::shell::phone_sheets::the_list_of_a_cell_is_a_sheet_on_a_phone` -- wasm tier, a phone and a desktop width | none | verified |

### 1.13 Pick a value from a list

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-247` | `POST` | A press of the arrow, or `Alt+Down` on a list cell, MUST open its values under the cell and keep the selection. On any other cell, `Alt+Down` MUST move down as `Down` does. | this spec section 4 | `ambre_trame::ui::view::view_tests::the_arrow_of_a_list_cell_opens_its_values` | none | verified |
| `TRAME-UI-248` | `POST` | The values MUST open with the focus on the value the cell holds. The arrows move it, and `Enter` or a press writes the value to the cell as one write and closes the list. `Escape` and a press outside MUST close it with no write, and an empty answer MUST open nothing. The list is a menu of radio items, as the other menus of the chrome are. | this spec section 4; `CHROME-026` | `ambre_trame::ui::cell_list::tests::a_pick_writes_the_value_to_its_cell`; `ambre_trame::ui::cell_list::tests::an_empty_or_unasked_answer_opens_nothing`; `ambre_trame::tests::chrome_ui::the_dropdown_of_a_list_cell_picks_with_the_keyboard` -- wasm tier, the keys, the pick and a press outside | none | verified |
| `TRAME-UI-250` | `FRAME` | Opening the values, moving in them, and closing them with no pick MUST write no cell and move no selection. | this spec section 4 | `ambre_trame::ui::view::view_tests::the_arrow_of_a_list_cell_opens_its_values` -- the view sends no write as it opens; `ambre_trame::ui::cell_list::tests::an_empty_or_unasked_answer_opens_nothing`; `ambre_trame::tests::chrome_ui::the_dropdown_of_a_list_cell_picks_with_the_keyboard` -- wasm tier, `Escape` and a press outside send nothing | none | verified |

### 1.14 Send a command while a collaborator moves the lines

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-282` | `POST` | A command that names cells, rows or columns MUST act on the lines its author saw when it left, wherever a peer moved them since. | this spec section 3, the lines a command names | `ambre_trame::ui::view::view_tests::moved_lines::a_write_lands_on_the_line_its_author_saw` -- a property: own and remote inserts, deletes, moves and sorts, own undo and redo, texts, pastes and clears, with each message held back at will; `::each_write_lands_on_its_row_after_an_insert_above`; `::a_write_follows_its_row_through_a_sort_and_a_scattered_block_is_refused`; `ambre_trame::logic::shown_lines::tests::a_long_sort_tells_the_lines_of_the_selection`; `::a_fill_of_the_sheet_left_behind_lands_on_its_rows`; `ambre_trame::ui::view::view_tests::moved_lines::the_screen_follows_its_lines_before_an_answer` | none | verified |
| `TRAME-UI-285` | `FRAME` | A command MUST NOT write on, move or delete a line its author did not name. | this spec section 3, the lines a command names; `TRAME-UI-282` | `ambre_trame::ui::view::view_tests::moved_lines::a_write_lands_on_the_line_its_author_saw`; `::a_row_named_below_the_data_stays_below_a_sort`; `::a_delete_of_a_gone_row_takes_no_other` | none | verified |
| `TRAME-UI-283` | `FAIL` | Given a line a peer deleted, or a block whose lines are no longer one run, the command MUST write nothing and say so. After a refused insert, delete, move, sort or paste, the positions its author sent since MUST be refused too. | this spec section 3, the lines a command names | `ambre_trame::ui::view::view_tests::moved_lines::a_delete_of_a_gone_row_takes_no_other`; `::a_write_follows_its_row_through_a_sort_and_a_scattered_block_is_refused`; `::a_text_typed_on_a_refused_new_row_comes_back`; `::a_refused_paste_of_a_cut_keeps_its_source` | none | verified |


* **Budget.** four rows of `ambre-spec-budgets.md section 1` -- the keystroke to a draft, the
  keystroke to CRDT confirmation, a cell write to the viewport, the autocompletion. Every one of
  them reads **none exists**.
* **Boundary.** none: the draft lives on the UI thread, where `UI-THREAD-004` bans a network,
  crypto or persistence path. The committed text reaches the relay sealed (`ZK-001`).
* **Verification.** 108 `verified`, 2 `unimplemented`. What holds is the commit path into the
  document, and where it lands once a peer moves or deletes the lines under it. A native test drives
  `TrameView` key by key, through the commit, the cancel, the fill and the formula bar. The
  validation gate and the protections hold through a write, a commit and a merged delta.

---

## 2. WHAT EACH USER SEES

| A does | B does | Converged document | What each user sees | Test |
|---|---|---|---|---|
| types `5` into `B2` | types `7` into `B2` | one value, elected by LWW | the same number on both screens; the later writer wins | `ambre_trame::logic::convergence_tests::two_peers_converge_under_interleaved_ops` |
| types `=A1+1` into `B2` | deletes row 1 | the formula, its reference broken | both read `#REF!` in `B2` (`TRAME-007`) | the same property, whose op set carries `SetText` and `DeleteRow` |
| types into `B2` | sorts the range | the text on its own row, wherever the sort moved it | both see the value follow its row (`TRAME-004`) | the same property, whose op set carries `SetText` and `Sort` |
| is editing `B2`, uncommitted | writes `9` into `B2` | `9`, until A commits | A keeps typing over a value that already changed underneath, and nothing says so | none, and no rule covers it -- section 6 |
| is editing `B4`, uncommitted | inserts a row above it | A's text on `B5`, where the insert moved the cell | A's editor follows the cell down, and `B4` keeps what was `B3` (`TRAME-UI-162`) | `ambre_trame::logic::tests::group9::a_commit_lands_on_its_cell_after_a_peer_inserts_a_row_above` |
| is editing a cell of `Sheet2`, uncommitted | deletes `Sheet2` | the workbook without it | A lands on another tab, with a notice, no write, and the text still in the editor (`TRAME-UI-176`) | `ambre_trame::logic::tests::group9::a_peer_delete_of_the_sheet_being_read_leaves_the_reader_on_another` |
| presses `F2` on `A2` | writes into `A2`, not yet on A's screen | the workbook of B | A's editor takes the text `A2` holds, or its commit is refused (`TRAME-UI-252`) | `ambre_trame::ui::view::view_tests::stale_seed::an_editor_opened_on_an_old_text_takes_the_text_the_cell_holds` |
| types into `B4` | inserts a row above it, not yet on A's screen | A's text on `B5`, the row A chose | A's screen moves the row down, and the text is on it (`TRAME-UI-282`) | `ambre_trame::ui::view::view_tests::moved_lines::each_write_lands_on_its_row_after_an_insert_above` |
| names a row in `A6`, below five rows | sorts the five rows, not yet on A's screen | the five rows sorted, A's name in `A6` | A's name stays below the data, and takes the place of no other (`TRAME-UI-285`) | `ambre_trame::ui::view::view_tests::moved_lines::a_row_named_below_the_data_stays_below_a_sort` |
| deletes row 4 | deleted it first, not yet on A's screen | one row less, never two | A reads that nothing was written (`TRAME-UI-283`) | `ambre_trame::ui::view::view_tests::moved_lines::a_delete_of_a_gone_row_takes_no_other` |

---

## 3. MODEL

**Containers.** `cells_{sheet}`, declared in `ambre-spec-trame-schema.md section 3`. The key is the
row and column uid pair, the value is the raw text, and the cell is the LWW unit. Computed values
never enter it (`TRAME-010`).

**Commands and events** (`ambre-bus`):

| Shape | Direction | Carries |
|---|---|---|
| `TrameCommand::BeginCellEdit { session, row, col, seen }` | UI to Logic | the cell a session opens on, and the text its editor starts from. Logic pins its sheet and lines, and writes nothing |
| `TrameCommand::CommitCellEdit { session, text }` | UI to Logic | the raw text, for the pinned cell. An empty `text` clears it; there is no `ClearCell` |
| `TrameCommand::FillCellEdit { session, cells, text }` | UI to Logic | the raw text, for each selected cell of the sheet the session opened on. One undo item. It closes the session |
| `TrameCommand::EndCellEdit { session }` | UI to Logic | nothing. It releases the pin after an Escape |
| `TrameEvent::EditTargetGone { session, text }` | Logic to UI | that no cell takes the session's text any more. `text` gives back the one its commit had sent |
| `TrameEvent::LinesMoved { from, to, rows, cols }` | Logic to UI | where the lines of the sheet went, as runs, and the two layouts the change stands between. It comes before every other event of the change |
| `TrameCommand::Shows { layout }` | UI to Logic | the layout the view shows from here on. `None` at its first frame |
| `TrameEvent::EditSeedStale { session, text }` | Logic to UI | the text the cell holds, when the editor opened on another one |
| `TrameCommand::SetCellsBatch { cells }` | UI to Logic | one text per cell, written as a single undo item |
| `TrameCommand::CommitEdit` | UI to Logic | nothing. It closes the undo group the edit opened |

**View state.** Fields of `TrameView`:

```rust
editor: Option<CellEditor>,             // the open session, or navigation mode
seed: Option<EditSeed>,                 // the text the session started from (`TRAME-UI-252`)
pending_commit: Option<PendingCommit>,  // a commit deferred to the paint flush (`TRAME-UI-051`)
editor_text_drag: bool,                 // a pointer drag selecting text inside the cell
pick: Option<Pick>,                     // the reference the last press or arrow wrote (`TRAME-UI-367`)
offering: Option<Offering>,             // the choice in the list of functions (`TRAME-UI-372`)
editor_field: Option<Rect>,             // where the last paint drew the edit field (`TRAME-UI-365`)
```

```rust
pub struct CellEditor {
    pub at: CellPos,
    pub(crate) sheet: Id<Sheet>,  // the sheet of the cell, on screen or not (`TRAME-UI-361`)
    pub session: Token<EditSession>, // the token the edit events echo
    pub(crate) core: TextEditor,  // the shared buffer, caret and selection (`TRAME-UI-050`)
}
```

**The commit, in steps:**

1. The key handler records the intent in `pending_commit` and marks the frame dirty.
2. The paint flush applies every queued insertion, so the buffer is final.
3. The drain reads the buffer, sends `CommitCellEdit` for the session, then `CommitEdit`. A fill
   sends `FillCellEdit` alone.
4. Logic locates the pinned cell where it stands now, and writes there.
5. The local cache takes the raw text at once, so the cell reads back before the answer arrives.
6. The selection moves in the committed direction: down for Enter, right for Tab, nowhere for a
   click outside.

**The pin.** Each axis is pinned to its line id. A cell past the used range is pinned to its distance
from the end of the lines the axis had. The pin keeps those lines, and the end is right after the
lowest of them, wherever a peer moved it. So a sort leaves the cell below the data
(`TRAME-UI-285`), and a peer's append moves nothing. Every merge locates the pin again, and a lost
line drops it.

The text then stays in the editor, whose session holds no cell.
So `Enter` writes nowhere and closes nothing, until `Escape` (`TRAME-UI-176`). A commit that
arrives after a tab switch is written on the session's own sheet, and so is a fill
(`TRAME-UI-281`).

The session tokens count up on the view, so an event about a closed session matches no editor.

**The lines a command names.** A command names positions, and a peer's change can move the lines
while the command is on its way. The two threads therefore agree on a layout of the lines:

1. A merge that moves a line of the active sheet makes a new layout. Logic keeps the order the
   view still shows, and sends `LinesMoved` ahead of every other event.
2. The view moves its cells, its sizes, its selection and its editor by the runs. Then it sends
   `Shows`, and its selection. A new line shows no cell until the usual answer.
3. Until `Shows` arrives, Logic reads each position on the order the view showed. It then writes
   on the same line, by its id, wherever it is now (`TRAME-UI-282`).
4. A gone line, or a block whose lines are no longer one run, refuses the whole command
   (`TRAME-UI-283`). A selection over a whole axis is one run whatever a peer does.

Each channel keeps its order, so `Shows` needs no stamp on the commands. A view that is up to date
costs nothing: no order is kept and no position is read again.

An own insert that crosses a peer's change reads two ways: its author counts the new row in, and
the kept order does not. Logic then tells a layout with no run. It refuses each position until
the view confirms that layout. A refused insert, delete, move, sort or paste does the same.

A sort by a peer can cut the axis into one run per row. Past a bound, the event tells the lines
of the selection alone, and the view drops the other cells until the answer. The orders kept are
bounded too (`TRAME-UI-284`): the one on screen and the newest ones. A sleeping tab that confirms
a layout let go has its positions refused until it confirms the last one.

**The text an editor opens on.** `F2`, a double-click and the bar open on the text the grid holds,
which is old while a change is on its way. `BeginCellEdit` carries that text as `seen`, and Logic
compares it with the cell:

1. When they are equal, nothing more happens.
2. When they differ, Logic answers `EditSeedStale` and refuses the commit and the fill of that
   session (`TRAME-UI-252`).
3. The view then opens a new session on the text the cell holds, after the paint flush. What was
   typed after the old text follows the new one. Any other change to the old text is dropped,
   and the user sees the new text in its place.
4. A changed text whose commit already waits is refused with a notice, for the user never saw the
   text of the cell.

A text typed on the grid replaces the cell, so its session carries no `seen`.

**Code.**

* `ui/view/lifecycle.rs` -- `begin_edit`, `begin_edit_external`, `open_session`, `commit_edit`,
  `commit_edit_filled`, `cancel_edit`, `follow_moved_edit`, `drop_lost_edit`;
* `logic/edit_anchor.rs` -- the pin, `begin_cell_edit`, `commit_cell_edit`, `follow_edit_anchor`;
* `chrome/commands.rs` -- the toast for a lost edit;
* `ui/view/editing.rs` -- the whole edit-mode input routing;
* `ui/functions.rs` -- every function, with its arguments and its line in two languages;
* `ui/completion.rs` -- the functions a name starts, and the call at the caret;
* `ui/view/offering.rs` -- the list of an open session, and its keys;
* `chrome/formula_help.rs` -- the box under the bar;
* `ui/view/picking.rs` -- the presses, the drags and the arrows that write a reference;
* `ui/formula_refs.rs` -- the references of a formula, their cells, their colours and their text;
* `ui/renderer/edit.rs` -- `lay_edit`, the field and the flush, before anything is drawn over the grid;
* `ui/grid/cell.rs` -- `CellEditor` and its delegation to the shared core;
* `ui/view/frame.rs` -- the formula-bar mirror and the deferred commit drain.

**The gate.** Two containers declared in `ambre-spec-trame-schema.md section 3`:

| Container | Keyed by | Holds |
|---|---|---|
| `protections_{sheet}` | a minted id | the range, its author, the users it also allows, and the reason |
| `validations_{sheet}` | a minted id | the range, the predicate, what a failure does, and the message to show |

A rule follows its cells, as a protection does (`TRAME-407`). A rule over a whole column
materializes its top-left cell alone, never the column. A new rule deletes every rule it overlaps,
in one commit, so two rules never cover a cell from one author. Of two that peers wrote at once, the
first in key order rules the cell, on every peer.

```rust
pub enum ValidationKind {
    List(Vec<String>),                                   // a fixed value set
    ListRange { sheet: Id<Sheet>, range: CellRect },      // the values of a range, resolved at input
    NumberRange { limits: NumberBounds, bounds: RangeBounds }, // two `Bounded<CellFloat>`, `min` at most `max`
    NumberInteger { limits: NumberBounds, bounds: RangeBounds }, // the same range, whole numbers only
    DateRange { min: Option<Instant<SheetDateTime>>, max: Option<Instant<SheetDateTime>> },
    TextLength { min: Option<Len<Char>>, max: Option<Len<Char>> },
    Regex(String),
    Formula(CellText<SourceForm>),                       // must return TRUE
}

pub enum RangeBounds { Exclusive, Inclusive }            // `Exclusive` by default

pub enum ValidationOnInvalid {
    Reject,   // block the write (`TRAME-FEAT-020`)
    Warn,     // write, and warn (`TRAME-FEAT-021`)
    Info,     // write, and show the message as a plain notice (`TRAME-FEAT-101`)
}
```

The store keeps `List`, `ListRange`, `NumberRange`, `NumberInteger`, `DateRange` and `TextLength`.
`Regex` and `Formula` wait for the second pass of the data tools, and a command that names one is
refused as not supported.

A `DateRange` reads the value as a date serial, which is how a typed date is stored. A missing
bound leaves that end open (`TRAME-FEAT-083`). A `ListRange` stores its range as a reference that
names the sheet id and the lines of both corners, as a formula does (`TRAME-FEAT-085`).

A `ListRange` admits a value that a cell of the range shows, as the engine computes it
(`TRAME-FEAT-084`). The range holds at most `LIST_RANGE_MAX_CELLS` cells, so a test costs a bounded
read. Once every line of the range is deleted, the rule reads as no rule.

**Steps, when a local write reaches the Logic thread:**

1. find the protection covering the cell; a cell no protection covers passes;
2. refuse the write when this user is not one `TRAME-FEAT-104` names, and reply with the range and
   the reason (`TRAME-FEAT-048`). A batch leaves the cell and goes on (`TRAME-FEAT-102`);
3. find the validation covering the cell, and test the value against it;
4. refuse the write on a failing `Reject` rule, and emit no delta (`TRAME-FEAT-020`);
5. write, and add a warning to the reply, on a failing `Warn` rule (`TRAME-FEAT-021`). A failing
   `Info` rule adds a plain notice instead (`TRAME-FEAT-101`). An empty text and a formula pass:
   the rule reads what the user types;
6. on a paste, a fill or a replace-all, take each cell through steps 3 to 5 against the rules read
   once for the batch. A refused cell keeps its value and the rest land, in one undo item. One error
   names the first rule broken, and one notice shows the first warning, or the
   first message when no rule warned (`TRAME-FEAT-081`, `TRAME-FEAT-082`);
7. continue into the ordinary path: mutate, recompute, broadcast.

**Protections.** A protection guards against a mistake and is no access right. To keep a person
from writing, an owner makes them a viewer. Its range is a reference in the stored form of a formula,
so each corner names its lines (`TRAME-FEAT-103`). A cell under two protections is open to a user
both allow.

A command that moves or joins cells changes all of them or none, so it is refused whole:

| Command | Refused when |
|---|---|
| a delete of rows or columns, a sort | one of its lines crosses a closed range |
| an insert, a move of a line | the line lands between two lines of a closed range, or leaves it |
| a merge, an unmerge, a link, a cut | one of its cells is closed |
| a delete of a sheet | the sheet holds a closed range |

A line inserted beside a range, a size, a filter, a name, a comment and a rule pass. An undo and a
redo pass too: a user takes back their own writes alone.

The Sync thread resolves the role of this user, and the members the relay lists name the other
owners. Until they are listed, a peer's write raises no warning, for the peer may be an owner.

**Steps, when a remote delta arrives:** the delta is applied first and tested afterwards. The
test uses the author the Sync thread resolved and handed down, never an identity read out of the
payload. A
violation raises a warning and changes nothing else (`TRAME-FEAT-022`, `TRAME-FEAT-023`). Identity
is the `Id<User>` the session carries, never a public key, which rotates (`TRAME-FEAT-024`).

**Code.** `logic/validations.rs` holds the store and the warning a merged delta raises.
`logic/protections.rs` holds the same for the protections, and `logic/protection_gate.rs` the refusal
of a whole command.
`ui/protection_form_state.rs` decides what the protection section
shows and writes. `ui/typed_range.rs` reads the cells a user types, without the formula parser.

`logic/data_rules.rs` answers what the panel lists. `RequestDataRules { scope }` answers with
`DataRules`. It holds the first validation, in the order of the gate, whose range meets the
selection. It holds the conditional formats of the scope, and whether a list rule covers the active
cell. The scope is the selection or the sheet, as Excel's rule manager offers, and the state keeps
the last one asked. A local or a peer's write of a rule sends the answer again in that scope
(`TRAME-FEAT-093`).

`RequestCellList` answers with the values of the list over the active cell (`TRAME-FEAT-095`), and
with what the cell shows now. `StyleApplied` and `DataRules` both say whether a list rule covers the
active cell, so the grid knows when to draw its arrow (`TRAME-UI-246`).

`ui/cell_list.rs` holds the dropdown of a list cell: closed, asked, or shown with the values. The
view raises the intent with the bottom-left corner of the cell, and the launcher asks the values.
A pick sends one `SetCellsBatch` of one cell, so one undo takes it back (`TRAME-UI-248`).

`logic/validation_gate.rs` holds the gate every local write path takes, and the values of a list
from a range. `chrome/commands.rs` turns each event into a toast.

---

## 4. SURFACE

**Opening a session.**

| Gesture | Seeds the buffer with |
|---|---|
| a printable key | that character alone (`TRAME-UI-214`) |
| `F2` | the cell's raw text, caret at the end (`TRAME-UI-156`) |
| a double-click on the cell | the same as `F2` (`TRAME-UI-156`) |
| typing in the formula bar | the bar's text; the in-cell editor opens without stealing focus (`TRAME-UI-155`, `TRAME-UI-092`) |

**Three modes, as Excel's.** A session opened by a typed character starts in Enter mode, unless the
character is `=`. A typed formula starts in Formula mode, where an arrow picks a cell. Every other
session starts in Edit mode: `F2`, a double-click and the formula bar. Excel and LibreOffice Calc
work so (`research/ambre-trame-choices-study.md` section 4). No arrow commits a formula half typed.

**Keys, while a session is open.** An open editor claims the keyboard. Every key below acts on the
buffer, and the grid map of `features/ambre-spec-trame-selection.md section 4` applies only when no
session is open. The two undo chords are read before that split and reach the document either way
(`features/ambre-spec-trame-undo.md section 4`).

| Key | Effect |
|---|---|
| `Enter` | commits and moves down (`TRAME-UI-161`), under the column where a run of `Tab` began (`TRAME-UI-384`) |
| `Tab` | commits and moves right (`TRAME-UI-171`) |
| `Alt+Enter` | inserts a newline inside the cell, and is the only way to add one. It is Excel's chord, `Option+Return` on a Mac (`research/ambre-trame-choices-study.md` section 3) (`TRAME-UI-157`) |
| `Ctrl` with Left, Right, Backspace or Delete, or Option with one on a Mac | moves or erases by word. Command goes by line on a Mac (`TRAME-UI-383`, `UI-THREAD-096`) |
| `Ctrl+Enter` | writes the value into every selected cell and keeps the selection (`TRAME-UI-053`) |
| `Escape` | cancels: nothing leaves the UI thread (`TRAME-UI-015`) |
| `Tab`, `Up`, `Down`, `Escape`, with a list of functions open | take a function, choose another, close the list (`TRAME-UI-372`) |
| a bare arrow, in Enter mode | commits and moves one cell that way (`TRAME-UI-214`) |
| `Up`, `Down`, in Edit mode | move the caret between the cell's lines, and never move to another cell (`TRAME-UI-159`) |
| `Left`, `Right`, in Edit mode, `Home`, `End` | move the caret; `Shift` extends the text selection on either axis (`TRAME-UI-159`) |
| an arrow, in Formula mode | picks a cell where a reference may stand, and moves the caret elsewhere (`TRAME-UI-363`) |
| `F2` | turns Enter mode or Formula mode into Edit mode and back (`TRAME-UI-214`) |
| `F4` | turns the reference at the caret through its four `$` forms (`TRAME-UI-255`) |
| `Backspace`, `Delete`, a printable character | edit the buffer (`TRAME-UI-159`) |
| `Ctrl+A` | selects the whole buffer, never the grid (`TRAME-UI-297`) |

The four committing chords take effect just after the paint flush, because the buffer is only final
there (`TRAME-UI-051`). A text or an editing key typed before that flush waits behind the commit, and
reaches the next cell (`TRAME-UI-183`). So does a chord the grid owns, as `Ctrl+Home`. A chord of the
chrome keymap does not wait. A row above the cell may grow meanwhile, and the text input follows the
cell (`TRAME-UI-276`). The candidate window of an input method then stays beside it.

**`F4` in a formula.** The caret touches a reference from its sheet qualifier to its last digit. In
`A1:B2` it touches one corner, so each corner takes its own `$`. A swept selection turns every
reference it touches to one form, the one after the form of the first, and stays over them. A line
alone, as in `A:C`, has two forms.

A text that is no formula, and a caret on no reference, keep
the text. Neither Chrome nor Firefox binds `F4` alone, and the bar claims the key before the page.

**The references of a formula.** While a formula is edited, each reference takes one of six colours,
in the order of the formula. The seventh takes the first one again. The cells it reads stand in a
frame of that colour, on the sheet it names (`TRAME-UI-366`). The frame shows them to a user who
does not tell the colours apart. The owner ruled these gestures on 2026-12-28, as
the mockup of the daily gestures of Trame in `research/mockups` draws them.

A reference may stand after `=`, `(`, a separator, `:` or a sign, and over a reference or a text the
user selected. There, a press on a cell writes it, a drag writes the range, and a press on a header
writes the line (`TRAME-UI-367`). `Shift` and a press stretch the last one. The selection of the grid
does not move. Elsewhere, as after `=A1`, the press commits and selects, as in Excel (`TRAME-UI-360`).

A press reads the formula with each typed key in it. When a key waits for the paint flush, the press
waits behind it, and so does what follows.

The frame of a reference is held by its side, to move it, and by its corner, to resize it
(`TRAME-UI-362`). A finger takes the corner alone, for a drag elsewhere scrolls the sheet. A frame
over whole lines has no corner on the screen, so it is not held.

A formula stays open while the user reads another sheet (`TRAME-UI-361`). The bar shows it, and a
reference picked there takes the name of the sheet, in quotes when it needs them. A text that is no
formula is written on its own sheet as the user leaves it.

A press on the grid while the formula bar has the focus writes at the caret of the bar. The focus
then moves to the cell, with the caret after the reference.

The field over the cell shows the formula whole (`TRAME-UI-365`). It is as wide as the formula, from
the cell to the right edge of the grid, then to its left edge. Past that width it wraps, inside a
word too, for a formula holds no space. Any
other text wraps to the width of its cell, as the cell will show it.

A `$` button stands beside the formula while one is edited (`TRAME-UI-364`). It does what `F4` does,
which a phone has not.

**The help with a formula.** A box stands under the formula bar, over the grid, whether the cell or
the bar has the focus. It has two contents.

While a function name is typed, the box lists at most six functions that start with it. Each has its
name and one line (`TRAME-UI-371`). The names stay English in every language, for they are what the
file stores. The lines follow the language of the user.

`Up` and `Down` choose a function, around the ends. `Tab` or a press takes it, and the caret stands
after its parenthesis (`TRAME-UI-372`). `Enter` always ends the formula, so a name typed whole needs
no list. The first `Escape` closes the list, and the next one cancels the edit. Another letter opens
the list again.

With the caret in a call, the box shows the arguments of the function, and marks the one at the
caret (`TRAME-UI-373`). An argument in brackets can be left out. Three dots repeat the ones before
them. In a call inside another, the inner one shows.

**A command of the chrome.** The palette and the creation bar hand a view command to the grid, such
as the function that opens the editor on `=`. The grid runs it at its next frame or before its next
input, whichever comes first, so what is typed at once follows it. A commit that waits for its
flush lands before the command (`TRAME-UI-253`).

The function opens a cell that is not being edited on `=`. On an open text it puts `=` in front, and
leaves a text that already starts with `=` as it is (`TRAME-UI-254`). The session is then in Formula
mode. With the focus in the formula bar, the same rule applies to the text of the bar.

**A list cell.** A cell a list rule covers draws an arrow at its right edge while it is active
(`TRAME-UI-246`). A press of the arrow, or `Alt+Down`, opens the values under the cell
(`TRAME-UI-247`). The values are a menu of the shared keyboard: the arrows move, `Enter` picks, and
`Escape` closes. The menu holds the focus, so the grid under it stays put until it closes
(`TRAME-UI-248`). On a phone the values are a sheet at the foot of the window (`TRAME-UI-249`).

**Pointer.** A press inside the edit field starts a text selection. A press anywhere else commits
and selects the cell under it, unless a formula takes it (`TRAME-UI-367`). A right-click commits
too, so the menu opens on the cell it points at. A double-click inside selects the word.

**The formula bar**, above the grid, is DOM chrome: a name box and a text input. A phone shows
the bar while a cell is edited, and gives its row to the grid otherwise (`TRAME-UI-208`).

| Part | Behaviour |
|---|---|
| the name box | names the selected range, such as `B2:D5`, whole lines, such as `B:B`, or the active cell alone, or their name. A user types a cell or a name in it to go there (`TRAME-UI-091`, `TRAME-UI-312`) |
| the input | always editable. Focus or a keystroke opens a session on the active cell (`TRAME-UI-092`) |
| `Enter` in the bar | commits and moves down, as in the cell; `Ctrl+Enter` fills the selection instead (`TRAME-UI-161`, `TRAME-UI-053`, `TRAME-UI-169`) |
| `Tab` in the bar | commits and moves right (`TRAME-UI-171`, `TRAME-UI-169`) |
| `Escape` in the bar | cancels, and the bar reverts to the cell's stored value (`TRAME-UI-165`) |
| while a session is open | the bar and the in-cell editor show one buffer (`TRAME-UI-055`) |

An input method that composes in the bar keeps its keys. The `Enter` that accepts a candidate commits
nothing (`TRAME-UI-280`).

The grid reads the bar at its next frame, or before its next input, whichever comes first. The text,
the commit and the cancel of the bar then act on the cell it was on, and the input follows
(`TRAME-UI-278`). A command of the chrome, such as a tab switch, has the bar served before it leaves
(`TRAME-UI-279`). A text typed just before the focus left opens its session too. When the page shows
another document, a commit the bar asked for goes to the document that leaves.

**The look of the bar.** The bar takes 32 px, so one 13 px line keeps the padding of a chrome
control (`TRAME-UI-200`). The name box takes 78 px. A 13 px monospace character advances about
8 px, so the box holds a range such as `AB12:AC99` and its padding (`TRAME-UI-201`).

Excel and
Google Sheets both mark the input of a formula with `fx`, so the italic mark names the field
(`TRAME-UI-202`). A monospace face sets each character on one advance, so the references of a long
formula line up from one edit to the next. 13 px is the size of the chrome's type scale nearest the
mockup (`TRAME-UI-203`). The owner ruled the four on 2026-12-10.

**Rendering.**

| What | Drawn as |
|---|---|
| the edited cell | its own background and a focus border, painted under the shared core (`TRAME-UI-050`) |
| the buffer | the shared core's glyphs, selection band and blinking caret, including the live preedit (`TRAME-UI-050`) |
| a committed cell whose value has not arrived | unconfirmed, per `features/ambre-spec-trame-grid-viewport.md section 1` (`TRAME-UI-027`) |
| the formula bar | the range reference, and the anchor's content, or the buffer while editing (`TRAME-UI-055`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The buffer is the shared text core, not a field of its own | Trame's own `content: String` plus a byte cursor | it is what the earlier design carried, and it is a second copy of an engine that would drift. A spreadsheet cell needs IME, bidi, word selection and a caret that survives shaping -- the same engine Toile's text elements need; the wrapper only binds it to a cell |
| The inline editor is a transparent DOM textarea over the cell | a canvas-only editor | it would have to reimplement composition. Over the DOM, IME, the OS text menu and the native clipboard events come for free, and the canvas paints only the cell behind it |
| A grid commit is deferred to the paint flush | applying each edit synchronously | it needs a font context on the input path. The shared core applies queued edits when a font context is live, which is paint time; reading the buffer at key time would miss the last keystroke |
| The raw text is the document, the value is derived | storing the computed value beside the text | two peers on different locales, and any future function set, must read one source. A computed value in the CRDT would be a second one |
| A session pins its cell in the Logic thread | the UI sending the line ids with the commit | the UI holds positions, not ids, and a pin taken on the UI side would trail the merges by one frame. A paste or a fill names the selection the user sees, read on the lines the view shows |
| The view moves its lines from the event and confirms | a layout stamp on every command | the channels keep their order, so one confirmation says as much as a stamp on each |
| The view moves the cells it holds | a fetch of the whole window after each peer insert | it doubles the bytes of the answer to an insert in the middle of the window |
| A refusal answers, and never stays silent | dropping the write with no reply | a write that vanishes teaches the user that the application is unreliable; a message naming the rule teaches the rule |
| A remote delta is applied even when it violates a local rule | refusing the remote delta | it breaks convergence, leaving two peers on two documents, which costs more than a value out of range. So a rule is an input aid, never an integrity barrier, and the configuration surface must say so |
| Protection is enforced by the client, not by the server | a server-side check | it would need the plaintext. The relay is blind and holds ciphertext, so it cannot read a range, let alone judge a write against one. A modified client can therefore bypass a protection, and the invitation surface must say so |
| Two protections of one range both stay | one register per range, the last writer taking it | the terms of the first author would vanish without a word, and with them the users they let write |
| A protection names its author by user, not by device key | storing the public key, which is what the earlier design carried | a device key rotates when a member is revoked, and every protection naming one would then refuse its own owner |
| A filled selection is one batch command | one command per cell, in a loop | a stream of one command per cell would be one undo item per cell, and an undo of "type this everywhere" must be one step |
| Both completions are answered on the UI thread | asking the Logic thread for the candidate list on each keystroke | a completion appears between two keystrokes, and a round trip cannot promise that. The function catalogue is fixed at compile time and the neighbouring values are already in the current window |

| A press on the grid writes a reference only where one may stand | writing one at the caret whatever stands before it, as Google Sheets does for some texts | after `=A1` the press would read `=A1B2`, which names no cell. A user who finished a formula expects the press to end it, as in Excel |
| An edit field wider than its cell for a formula alone | the same growth for each text | a text wraps in its cell once committed, so a wide field would show another layout than the result |
| The frames are drawn over the grid and in the letters | a colour on the letters alone | a user who does not tell two colours apart still sees which cells are read |

---

## 6. NOT BUILT, AND NOT YET RULED

* **An edit over a value that changed underneath.** The open buffer is local, so a remote write to
  the same cell lands in the cache while the user types. The commit overwrites it. Nothing warns
  the user and no rule says what should happen: the two-peer table's last row is the case.
* **A reference typed in a formula keeps its letters.** A text typed as `=A5` while a peer inserts a
  row above lands on its own row, and still reads `A5`. Rewriting it needs the parse of a text its
  author is still looking at. No rule says which one Trame wants.
* **Two views of one workbook share one layout.** The last confirmation speaks for both. For the
  length of one message, a position of the other view is read on the wrong order.
* **A command that names another sheet is not moved.** The start cell of a CSV import and a range
  of the rules panel on another tab stay positions.
* **`Ctrl+Enter` shifts no formula.** Each selected cell takes the text as typed, so `=A1` over three
  rows reads `A1` three times. Excel shifts each relative axis by the offset from the active cell, as
  a fill does (`TRAME-367`). No rule says which one Trame wants.
* **The completion of a reference** (`TRAME-UI-058`). It waits for the surface after V1. A press on
  the grid writes the reference already (`TRAME-UI-367`).
* **The names of a workbook are not offered.** The list holds functions alone, and no rule says
  where a named range would stand in it.
* **A structural delete passes no validation.** A cell write, an edit commit, a paste, a fill and a
  replace-all take the gate. A delete of a row moves values under a rule, and no rule states whether
  it must.
