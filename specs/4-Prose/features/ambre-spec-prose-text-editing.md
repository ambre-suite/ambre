# AMBRE -- FEATURE: TEXT EDITING

**Type:** Vertical (feature)

> Typing, deleting, splitting and joining paragraphs. A keystroke shows on the glass at once and
> reaches the document a moment later. Two authors typing in the same paragraph never wait for
> each other and never lose a character.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-004` | `INV` | The view MUST NOT mutate shared state: what was typed and not yet confirmed MUST live in a draft held apart from the document, and every mutation MUST leave as a command. | this spec section 3 | `ambre_prose::ui::input_tests::typing_fills_the_draft_and_sends_one_insertion_per_run`; `::a_dropped_insertion_leaves_no_echo` | none | verified |
| `PROSE-UI-134` | `OBS` | The text a draft holds MUST be drawn at its anchor before the document has answered. | this spec section 3 | `ambre_prose::ui::paint::tests::a_draft_is_drawn_before_the_document_answers`; `::a_draft_in_a_header_is_drawn_before_the_document_answers` | none | verified |
| `PROSE-UI-135` | `INV` | A draft MUST hold text typed and text deleted inside one block, and no structure: it MUST NOT be able to express a split or a mark. | this spec section 3 | `ambre_prose::ui::input_tests::a_split_never_enters_the_draft` | none | verified |
| `PROSE-UI-137` | `INV` | One primitive MUST delete the active selection, and a second one MUST NOT exist per editing path. | this spec section 3 | `ambre_prose::ui::input_tests::typing_over_a_selection_deletes_it_first` | none | verified |
| `PROSE-039` | `INV` | Joining two paragraphs MUST be expressed as the deletion below with an empty range; a second join operation MUST NOT exist. | this spec section 3 | exhaustive-match -- `JoinBlock` and `DeleteRange` run one primitive, which takes the range; `ambre_prose::logic::text::tests::a_join_takes_the_block_that_touches_the_one_named`; `::a_deletion_across_a_boundary_joins_the_two_paragraphs` | none | verified |
| `PROSE-124` | `INV` | A deletion MUST NOT split a grapheme cluster: a range that starts or ends inside one MUST take the whole cluster. | this spec section 3 | `ambre_prose::logic::text::tests::a_deletion_never_splits_a_grapheme`; `ambre_prose::ui::input_tests::two_deletes_before_the_layout_never_split_a_grapheme` | none | verified |
| `PROSE-UI-199` | `OBS` | The text after the caret MUST be drawn after the draft, and never under it, while the layout carrying the draft is on its way. | this spec section 3 | `ambre_prose::ui::paint::tests::the_text_after_a_draft_moves_right_by_its_width` | none | verified |
| `PROSE-UI-200` | `OBS` | The draft MUST be drawn in the style the document lays out the block it joins in. | this spec section 3 | `ambre_prose::ui::paint::tests::a_draft_in_a_heading_is_drawn_as_the_heading` | none | verified |
| `PROSE-UI-208` | `OBS` | A draft typed where a bold, italic, underline or strike-through mark applies MUST be drawn with that mark. | this spec section 3 | `ambre_prose::ui::paint::tests::a_draft_after_a_bold_word_is_drawn_bold`; `ambre_prose::ui::paint::tests::a_draft_after_an_underlined_word_is_drawn_underlined` | none | verified |
| `PROSE-UI-201` | `OBS` | A draft longer than its line MUST wrap as the paragraph will, before the document answers. | this spec section 3 | `ambre_prose::ui::paint::tests::a_long_draft_wraps_as_the_paragraph_will` | none | verified |
| `PROSE-UI-202` | `OBS` | Deleted text MUST leave the screen before the document answers. | this spec section 3 | `ambre_prose::ui::paint::tests::deleted_text_leaves_the_screen_before_the_answer` | none | verified |
| `PROSE-UI-206` | `OBS` | A deletion MUST NOT take off the screen the text typed before it that no layout carries yet. | this spec section 3 | `ambre_prose::ui::input_tests::a_deletion_leaves_the_text_typed_before_it_drawn` | none | verified |
| `PROSE-UI-203` | `OBS` | The paragraph a split opens MUST be drawn, with the text typed into it, before the document answers. | this spec section 3 | `ambre_prose::ui::paint::tests::the_paragraph_a_split_opens_is_drawn_before_the_answer` | none | verified |
| `PROSE-UI-213` | `OBS` | Text typed into a table cell MUST be drawn in the cell before the document answers. | this spec section 3 | `ambre_prose::ui::paint::tests::a_draft_in_a_cell_is_drawn_before_the_document_answers` | none | verified |
| `PROSE-UI-215` | `INV` | Shaping a paragraph of up to 500 characters that an edit in flight changes MUST hold the text layout budget, whatever lines the edit moves. A longer one is shaped all the same, at its own cost. | this spec section 3; `ambre-spec-budgets.md section 2` | callgrind -- the `paragraph_shape` operation of `crates/ambre-prose/benches/instructions.rs`, under its ceiling in the CI `instructions` job | none | verified |

### 1.2 Type a run of text

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-136` | `POST` | The text MUST be appended to the draft at its anchor. | this spec section 3 | `ambre_prose::ui::input_tests::typing_fills_the_draft_and_sends_one_insertion_per_run` | none | verified |
| `PROSE-UI-176` | `POST` | One insertion command MUST leave carrying the same text at the same position. | this spec section 3 | `ambre_prose::ui::input_tests::typing_fills_the_draft_and_sends_one_insertion_per_run` | none | verified |
| `PROSE-UI-138` | `POST` | Each keystroke sent MUST be its own entry of the draft, kept when the caret moves to another block. | this spec section 3 | `ambre_prose::ui::input_tests::each_keystroke_is_its_own_entry_of_the_draft` | none | verified |
| `PROSE-UI-139` | `FRAME` | Typing MUST NOT change the structure of the document, the paragraph's settings, or the marks the run lands beside. | this spec section 3 | `ambre_prose::ui::input_tests::typing_leaves_the_structure_the_settings_and_the_marks_alone` | none | verified |
| `PROSE-UI-204` | `POST` | Text dropped into the page MUST be inserted at the drop point as one insertion, drawn from the draft first. | this spec section 4 | `ambre_prose::ui::input_tests::dropped_text_is_one_insertion_at_the_drop_point` | none | verified |

### 1.3 Take the active selection, or the text beside the caret

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-030` | `POST` | An edit that inserts or splits MUST delete the active selection first. | this spec section 3 | `ambre_prose::ui::input_tests::typing_over_a_selection_deletes_it_first` | none | verified |
| `PROSE-UI-579` | `POST` | A key the page has no use for MUST stay the browser's. | this spec section 4 | `ambre_app::shell::prose_entries::a_key_the_page_has_no_use_for_stays_the_browsers` -- wasm tier | none | verified |
| `PROSE-UI-177` | `POST` | After that deletion, the caret MUST collapse to the start of the range it deleted. | this spec section 3 | `ambre_prose::ui::input_tests::typing_over_a_selection_deletes_it_first` | none | verified |
| `PROSE-UI-491` | `POST` | With no selection and no key held, Backspace and Delete MUST take the grapheme beside the caret, in a table cell as in a paragraph of the page. | this spec section 3 | `ambre_prose::ui::input_tests::a_caret_in_a_cell_deletes_and_never_goes_missing`; `::two_deletes_before_the_layout_never_split_a_grapheme`; `ambre_belt::prose::tests::backspace_and_delete_take_a_letter_in_a_table_cell` -- browser tier | none | verified |
| `PROSE-UI-740` | `POST` | With no selection, Backspace and Delete with `Ctrl`, or with Option on a Mac, MUST take the text up to the place `Ctrl` with an arrow reaches in the paragraph. | this spec section 3, ruled by the owner on 2026-12-29; `UI-THREAD-096`; `PROSE-UI-576`; `PROSE-190` | `ambre_prose::ui::input_tests::words::a_word_goes_up_to_the_stop_of_the_arrow` -- from each place of a text; `::the_key_held_down_takes_word_after_word`; `::a_selection_goes_and_no_word_beside_it`; `::at_the_edge_of_a_paragraph_the_two_join`; `::a_word_goes_in_a_cell_and_in_a_note`; `::a_field_of_a_header_goes_as_a_word`; `::a_word_of_the_slash_menu_goes_and_the_menu_closes`; `ambre_app::shell::prose_entries::ctrl_with_backspace_or_delete_takes_a_word` -- wasm tier; `ambre_app::shell::text_chord::a_paragraph_answers_the_chords_of_the_keyboard` -- Option on a Mac | none | verified |
| `PROSE-UI-741` | `POST` | One undo MUST bring back, whole, a word one key erased. | this spec section 3; `PROSE-UI-740` | `ambre_prose::ui::input_tests::words::one_undo_brings_the_word_back`; `ambre_app::shell::prose_entries::ctrl_with_backspace_or_delete_takes_a_word` -- wasm tier | none | verified |
| `PROSE-UI-749` | `POST` | With no selection, Command with Backspace on a Mac MUST take the text back to the start of the line drawn. At that start it MUST do what Backspace does. | this spec section 3; `UI-THREAD-096` | `ambre_prose::ui::input_tests::words::command_with_backspace_takes_the_line_drawn` -- a paragraph that wraps; `::command_with_backspace_joins_at_the_start_of_a_paragraph`; `ambre_app::shell::text_chord::a_paragraph_answers_the_chords_of_the_keyboard` -- wasm tier | none | verified |
| `PROSE-UI-696` | `POST` | With the page of the caret not loaded, a key that moves the caret or deletes beside it MUST bring that page, then act as with the page in view, in the order the input came. | this spec section 3; `PROSE-UI-212` | `ambre_prose::ui::input_tests::far::a_key_far_from_its_caret_acts_as_one_in_view` -- 400 paragraphs, the caret above the canvas and below it; `::a_key_far_from_its_cell_acts_as_one_in_view`; `::a_key_far_from_its_note_or_its_header_acts_as_one_in_view`; `::a_key_right_after_the_jump_to_the_end_acts_there`; `::a_press_ends_the_wait_for_the_page` | none | verified |
| `PROSE-UI-140` | `FRAME` | Taking the selection MUST emit the deletion alone: the insertion or the split that follows MUST be the caller's, and MUST reach the document after it. | this spec section 3 | `ambre_prose::ui::input_tests::typing_over_a_selection_deletes_it_first` | none | verified |

### 1.4 Delete across a paragraph boundary

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-037` | `POST` | What survives of the last paragraph MUST be appended to the first, unless the edge of a cell parts the two (`PROSE-FEAT-490`). | this spec section 3 | `ambre_prose::logic::text::tests::a_deletion_across_a_boundary_joins_the_two_paragraphs`; `::the_endpoints_arrive_in_either_order`; `ambre_belt::prose::tests::enter_splits_a_paragraph_and_backspace_joins_it_back` -- browser tier: `Backspace` at the start of the second paragraph, then the count reads one paragraph and the export the joined text | none | verified |
| `PROSE-101` | `POST` | Every paragraph the deletion emptied MUST be removed, except the first of the range, which `PROSE-041` keeps. A block that carries no body was emptied by nothing and MUST stay, a picture aside (`PROSE-UI-530`). | this spec section 3 | `ambre_prose::logic::text::tests::a_deletion_removes_every_paragraph_it_emptied`; `::a_deletion_that_empties_the_first_paragraph_keeps_it`; `::a_deletion_crossing_a_table_leaves_the_table_standing` | none | verified |
| `PROSE-041` | `FRAME` | The deletion MUST NOT change the identity of the first paragraph or its paragraph style, whichever of the two the caret started in. | this spec section 3 | `ambre_prose::logic::text::tests::the_join_keeps_the_first_paragraphs_identity_and_style`; `::a_deletion_that_empties_the_first_paragraph_keeps_it` | none | verified |
| `PROSE-190` | `FRAME` | With no selection, Backspace and Delete at the edge of a paragraph MUST NOT delete any text, table, picture, rule or break. The Logic thread joins the paragraph with the text that touches it, whatever the view asks. | this spec section 3; `PROSE-039` | `ambre_prose::logic::text::tests::a_join_takes_the_block_that_touches_the_one_named`; `::a_join_away_from_an_edge_writes_nothing`; `ambre_prose::ui::input_tests::object::a_first_key_selects_the_object_and_a_second_removes_it`; `::a_key_beside_a_table_enters_the_nearest_cell`; `ambre_prose::ui::input_tests::words::at_the_edge_of_a_paragraph_the_two_join` | none | verified |
| `PROSE-UI-704` | `POST` | At the edge of a paragraph, Backspace after a picture, a rule or a page break MUST select it, and Delete before one too. The same key again removes it alone. | this spec section 3; `PROSE-190`; `PROSE-UI-510` | `ambre_prose::ui::input_tests::object::a_first_key_selects_the_object_and_a_second_removes_it`; `::another_key_or_a_letter_leaves_the_object`; `::a_press_leaves_the_object`; `::a_suggested_removal_leaves_the_object_selected`; `::a_rule_is_drawn_and_a_selected_object_shows` | none | verified |
| `PROSE-UI-687` | `POST` | At the edge of a paragraph, Backspace after a table and Delete before it MUST put the caret in the nearest cell. | this spec section 3; `PROSE-190` | `ambre_prose::ui::input_tests::object::a_key_beside_a_table_enters_the_nearest_cell`; `::an_empty_paragraph_beside_a_table_goes_unless_it_ends_the_document` | none | verified |
| `PROSE-196` | `POST` | That key MUST also remove an empty paragraph that stands between the table and a text. Any other one stays, so a place to write stays beside the table. | this spec section 3; `PROSE-UI-687` | `ambre_prose::ui::input_tests::object::an_empty_paragraph_beside_a_table_goes_unless_it_ends_the_document` | none | verified |

### 1.5 Split a paragraph

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-038` | `POST` | Except at the end of a heading, the new paragraph MUST carry the source's type and paragraph style. | this spec section 3, the paragraph after a heading | `ambre_prose::logic::text::tests::the_new_paragraph_carries_the_sources_type_and_style`; `ambre_prose::ui::input_tests::entries::enter_on_an_item_opens_a_sibling_of_its_marker` | none | verified |
| `PROSE-148` | `POST` | A split at the end of a heading MUST open a body paragraph with the body style of a new document. | this spec section 3, the paragraph after a heading; `PROSE-UI-285`; `PROSE-UI-352` | `ambre_prose::logic::text::tests::enter_at_the_end_of_a_heading_opens_a_body_paragraph` -- a paragraph with no level, no centring, no indent and 9 points after, in a document whose Body gives none | none | verified |
| `PROSE-UI-141` | `POST` | The caret MUST be left at the start of the new paragraph. | this spec section 3 | `ambre_prose::ui::state::tests::a_split_leaves_the_caret_at_the_start_of_the_new_paragraph` | none | verified |
| `PROSE-116` | `POST` | A mark covering the point the paragraph parts MUST cover, on each half, exactly the characters it covered before. | this spec section 3 | `ambre_prose::logic::text::tests::a_mark_across_the_cut_reaches_both_halves` | none | verified |
| `PROSE-042` | `FRAME` | The split MUST NOT change the text the two paragraphs carry between them, marks included, or the identity of the source paragraph. | this spec section 3 | `ambre_prose::logic::text::tests::a_split_leaves_the_text_the_two_paragraphs_carry_between_them`; `::a_split_carries_the_marks_of_the_text_it_moves`; `ambre_prose::logic::convergence_tests::a_split_and_a_concurrent_insertion_both_survive` | none | verified |
| `PROSE-UI-214` | `POST` | A press in the paragraph a split opens MUST land in it once the document has named it, before a layout carries it. | this spec section 3 | `ambre_prose::ui::paint::tests::a_press_in_the_paragraph_a_split_opens_lands_in_it` | none | verified |
| `PROSE-UI-565` | `POST` | A press before the first layout MUST leave the keyboard focus in the text field, though it hits nothing. | this spec section 3; `CHROME-102` | `ambre_app::host::prose::view::tests::a_press_in_the_page_focuses_the_pipe` -- wasm tier, the press is consumed, so the browser never moves the focus to the canvas | none | verified |
| `PROSE-UI-773` | `POST` | A caret the document places for a command of the user MUST come into the window, unless the user scrolled since. | this spec section 3; `PROSE-UI-141`; `PROSE-UI-770` | `ambre_prose::ui::section::tests::the_view_follows_a_caret_a_break_moves` | none | verified |
| `PROSE-UI-566` | `POST` | A document that opens MUST show with the caret at the start of its text, unless the opening placed one elsewhere. The caret MUST stay there under text that arrives, until the user moves it or types. | this spec section 3; `CHROME-676` | `ambre_prose::ui::input_tests::a_new_document_takes_its_first_letter_with_no_press`; `::an_opened_document_takes_its_first_letter_at_its_start`; `ambre_prose::ui::input_tests::caret_told::text_that_arrives_after_the_opening_leaves_the_caret_at_the_start`; `ambre_belt::opening::tests::a_new_document_keeps_the_letters_typed_while_it_opens`; `ambre_belt::opening::tests::an_opened_page_takes_its_first_letters_at_its_start` -- browser tier, no press comes before the letters, and a reload reads them | none | verified |
| `PROSE-UI-585` | `FRAME` | A document the user can only read MUST open with no caret. | this spec section 3; `BUS-050` | `ambre_bus::outbox::tests::a_reader_writes_nothing_and_still_reads` -- the page asks for the right, and no notice follows; `ambre_belt::reader::tests::a_reader_writes_only_while_the_owner_lets_them` -- browser tier | none | verified |
| `PROSE-UI-586` | `FRAME` | A peer MUST NOT see the caret an opening placed before its user moves it, presses or types. | this spec section 3; `PROSE-174` | `ambre_prose::ui::input_tests::caret_told::the_caret_of_an_opening_reaches_no_peer_before_the_user_takes_it_up`; `::a_picture_file_lands_after_the_paragraph_of_the_opening` -- the Logic thread knows it | none | verified |
| `PROSE-UI-590` | `FRAME` | The caret an opening places MUST NOT scroll the page. | this spec section 3; `PROSE-UI-566` | `ambre_prose::ui::input_tests::an_opened_document_takes_its_first_letter_at_its_start` -- the scroll reads the same before and after | none | verified |
| `PROSE-UI-216` | `POST` | A press in a table cell MUST land in that cell's text, at the offset under the pointer, whether the run drawn there is laid or provisional. | this spec section 3 | `ambre_prose::ui::paint::tests::a_press_in_a_cell_lands_in_its_text`; `::a_press_in_a_stale_cell_draft_lands_where_it_was_drawn` -- a draft replayed since the frame | none | verified |

### 1.6 Compose with an input method

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-029` | `POST` | The composed text MUST reach the document once, when the composition ends, at the caret. | this spec section 3 | `ambre_prose::ui::input_tests::a_composition_ends_in_one_insertion`; `::a_remote_insertion_during_a_composition_moves_its_landing` | none | verified |
| `PROSE-UI-197` | `POST` | A composition opened over a selection MUST delete it before the preview shows, as `PROSE-UI-030` has typing do. | this spec section 3 | `ambre_prose::ui::input_tests::a_composition_over_a_selection_deletes_it_first` | none | verified |
| `PROSE-UI-142` | `FRAME` | While a composition is open the view MUST send no text to the document: a preview MUST reach the canvas and nothing else. | this spec section 3 | `ambre_prose::ui::input_tests::a_composition_in_progress_sends_nothing`; `ambre_prose::ui::paint::tests::a_composition_away_from_the_draft_is_drawn_at_once` | none | verified |

### 1.7 Take in a document event

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-005` | `POST` | A confirmed run MUST leave the draft once the layout carrying it is in force: its text is then in the confirmed runs. | this spec section 3 | `ambre_prose::ui::input_tests::a_confirmed_run_leaves_the_draft_once_it_is_laid_out` | none | verified |
| `PROSE-UI-028` | `POST` | A remote change MUST shift the pending draft by what it applied at or before the draft position. | this spec section 3 | `ambre_prose::ui::input_tests::a_remote_insertion_before_the_draft_shifts_it`; `ambre_prose::logic::convergence_tests::a_change_tells_the_view_what_it_did_to_the_text` -- the runs the view shifts by; `ambre_prose::ui::input_tests::suggest::text_a_peer_types_at_the_caret_goes_before_it` | none | verified |
| `PROSE-UI-143` | `POST` | The draft MUST be dropped only when the block it is anchored in, or a block holding it, is deleted. | this spec section 3 | `ambre_prose::ui::input_tests::the_draft_is_dropped_only_with_its_block`; `::deleting_a_table_drops_the_draft_in_its_cell` | none | verified |
| `PROSE-UI-178` | `POST` | When that block is deleted, the caret MUST go to the cell that took its place when a table keeps one, else to the nearest confirmed position. | this spec section 3; `PROSE-FEAT-489` | `ambre_prose::ui::input_tests::the_caret_of_a_deleted_block_collapses_beside_it`; `::deleting_a_table_drops_the_draft_in_its_cell`; `::a_caret_in_a_cell_deletes_and_never_goes_missing` -- cells emptied put it in the first one, and a row a peer deletes puts it in the next row; `ambre_prose::ui::input_tests::race::a_line_a_peer_deletes_sends_the_caret_to_the_cell_that_took_its_place` -- each row and column, with a letter on its way | none | verified |
| `PROSE-UI-182` | `POST` | An edit sent before the view took a concurrent change MUST land where it was typed, and the view and the document MUST end on one text. | this spec section 3 | `ambre_prose::ui::input_tests::typing_in_flight_and_a_remote_deletion_land_on_one_text`; `::a_remote_insertion_before_the_draft_shifts_it`; `::a_word_typed_after_an_undone_deletion_stays_whole` -- an undo tells the view what it put back; `ambre_prose::ui::input_tests::race::the_view_the_document_and_the_peer_end_on_one_text`; `::every_letter_typed_over_a_selection_is_kept` -- a peer types, deletes and adds a note meanwhile; `::letters_typed_over_a_selection_a_peer_types_in_are_all_kept`; `::letters_typed_over_a_selection_a_peer_deletes_are_all_kept`; `::a_paste_crosses_a_deletion_of_a_peer_and_lands_whole`; `ambre_prose::logic::document::rebase::tests::both_orders_land_on_one_text` | none | verified |
| `PROSE-UI-584` | `POST` | When a peer parts a paragraph, joins two or deletes one, a caret, a selection and an edit on its way MUST follow the text they stand in. With that text gone, they MUST go where `PROSE-UI-178` puts the caret, and a letter typed there MUST be kept. | this spec section 3 | `ambre_prose::ui::input_tests::race::a_letter_typed_after_a_peer_parts_the_paragraph_stays_with_its_text`; `::a_letter_typed_after_a_peer_joins_two_paragraphs_stays_with_its_text`; `::a_selection_follows_its_text_through_a_part_and_a_join`; `::a_selection_left_with_no_text_takes_none`; `::a_letter_typed_in_a_paragraph_a_peer_deletes_is_kept`; `::the_caret_follows_its_text_through_the_undo_of_a_peer`; `::the_caret_finds_its_text_after_many_changes_at_once`; `::the_view_the_document_and_the_peer_end_on_one_text`; `ambre_prose::logic::document::rebase::tests::an_edit_and_a_moved_text_land_on_one_document`; `::a_caret_and_the_end_of_a_range_part_at_the_cut` | none | verified |
| `PROSE-UI-598` | `POST` | A letter written in a paragraph a peer joined or deleted without seeing it MUST be moved to where the caret of that paragraph goes, by the session that wrote it alone. | this spec section 3; `PROSE-UI-584` | `ambre_prose::ui::input_tests::race::a_letter_a_travelling_join_hides_comes_back_in_the_joined_text`; `::a_letter_a_peer_did_not_see_is_kept_once` -- one copy, and one undo takes it away; `::every_letter_typed_over_a_selection_is_kept` -- a proptest, a peer that joins, parts and types meanwhile; `ambre_logic::dispatch::tests::a_letter_put_back_by_an_import_leaves_for_the_relay` | none | verified |
| `PROSE-UI-183` | `FRAME` | Input that follows a split or a deletion across blocks MUST wait until the document has taken it, and MUST then land in the text it left. | this spec section 3 | `ambre_prose::ui::input_tests::typing_right_after_enter_lands_in_the_new_paragraph`; `ambre_belt::prose::tests::enter_splits_a_paragraph_and_backspace_joins_it_back` -- browser tier: `Enter` and three keys sent in one action, then the Markdown export reads the keys at the start of the new paragraph | none | verified |
| `PROSE-UI-502` | `FRAME` | Input that follows a command which adds or removes a block, an undo or a redo MUST wait for its answer, whichever control sent it. | this spec section 3; `PROSE-UI-183` | `ambre_prose::ui::input_tests::a_letter_typed_right_after_an_undo_lands_where_it_puts_the_caret`; `::a_letter_typed_right_after_a_table_is_deleted_is_kept`; `::a_letter_typed_right_after_a_cell_is_emptied_is_kept`; `::a_control_pressed_during_a_wait_keeps_its_turn`; `::a_command_that_moves_no_block_leaves_during_a_wait`; `ambre_prose::ui::input_tests::refresh::every_command_that_changes_the_blocks_holds_the_inputs_after_it`; `ambre_app::host::prose::view::tests::a_letter_after_a_command_of_a_control_waits_for_it` -- wasm tier: each command, then a letter before the next frame | none | verified |
| `PROSE-UI-198` | `FAIL` | Input held past its bound MAY lose a key or a pointer input, and MUST NOT lose text: a run typed or committed MUST join the text held before it. | this spec section 3 | `ambre_prose::ui::input_tests::held_text_is_never_dropped` | none | verified |
| `PROSE-UI-184` | `FAIL` | An edit the document refuses or turns into something else MUST leave the view on the text the document holds, with no draft left for it. | this spec section 3 | `ambre_prose::ui::input_tests::a_refused_insertion_leaves_the_view_on_the_documents_text`; `ambre_prose::logic::catchup::tests::a_drawing_the_document_did_not_follow_is_taken_back` | none | verified |
| `PROSE-UI-185` | `POST` | A command that carries a range or a place the view does not draw, a mark applied from the toolbar among them, MUST be moved through the changes the view had not seen when it sent it. | this spec section 3 | `ambre_prose::ui::input_tests::a_mark_sent_before_a_remote_insertion_lands_on_its_text`; `::a_comment_sent_before_a_remote_insertion_lands_on_its_text`; `::a_clearing_and_a_copy_sent_before_a_remote_insertion_take_their_text`; `::a_call_and_a_field_sent_before_a_remote_insertion_land_at_the_caret`; `ambre_prose::logic::catchup::tests::every_place_a_command_names_moves_through_an_unseen_change` -- each command that names a place, against the one sent with nothing unseen; `ambre_prose::logic::spelling::check::tests::suggestions_asked_before_an_unseen_insertion_are_those_of_the_word` | none | verified |
| `PROSE-UI-027` | `FRAME` | An event carrying no change MUST leave the draft untouched: a download or a presence update MUST NOT erase what is being typed. | this spec section 3 | `ambre_prose::ui::input_tests::the_draft_is_dropped_only_with_its_block` | none | verified |

* **Budget.** the keystroke to a local echo and the keystroke to a confirmed one, two rows of
  `ambre-spec-budgets.md section 1`.
* **Boundary.** none: the draft is view state on the UI thread, where `UI-THREAD-004` bans a
  network, crypto or persistence path. Every mutation leaves as a command (`PROSE-UI-002`,
  `features/ambre-spec-prose-engine.md section 1`).
* **Verification.** 65 `verified`. `PROSE-101` reads two tests, because the paragraph the caret
  started in is the one a deletion does not remove.

---

## 2. WHAT EACH USER SEES

Two peers in one paragraph. No test resolves yet: the last column names the row each row rests on.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| types `hello` fast | -- | the five characters, one command each | the text under the caret at once, before the round trip | none -- `PROSE-UI-134` |
| is mid-word when Bob's change arrives | inserts a word earlier in the same paragraph | both edits, in arrival order | Alice's pending letters, shifted past Bob's word, still under her caret | none -- `PROSE-UI-028` |
| is mid-word | deletes the paragraph she is typing in | Bob's deletion, and the letters not yet sent | her caret and those letters at the nearest surviving position | none -- `PROSE-UI-584` |
| is composing with an input method | inserts a word earlier | Bob's word alone, until the composition ends | Alice's preview unbroken; the committed text lands where her caret now is | none -- `PROSE-UI-029`, `PROSE-UI-142` |
| selects a sentence and types over it | -- | the deletion, then the insertion, in that order | the sentence replaced | none -- `PROSE-UI-030` |
| types a word while Bob's deletion is on its way | deletes the words before Alice's caret | both edits | Alice's word where she typed it, on both screens | none -- `PROSE-UI-182` |
| presses Backspace at the start of a paragraph | -- | one deletion spanning the boundary | the two paragraphs joined, keeping the first one's style | none -- `PROSE-190`, `PROSE-041` |
| presses Enter mid-paragraph | -- | a new sibling paragraph after the source | the tail on a new line, the caret at its start | none -- `PROSE-038`, `PROSE-UI-141` |

---

## 3. MODEL

**Containers.** None of its own. The text of a paragraph is the `body` text of its block, declared
in `ambre-spec-prose-schema.md section 3`.

**The draft** (`ambre-prose`, UI thread). What was sent and no layout carries yet, held apart
from the document. It logs each text command sent inside one block, with its acknowledgement
number. It holds no structure (`PROSE-UI-135`):

```rust
pub struct DraftBuffer { /* private: the entries in the order sent, and a sequence number */ }

impl DraftBuffer {
    pub fn is_empty(&self) -> bool;
    /// One entry per keystroke sent (`PROSE-UI-138`).
    pub fn push_str(&mut self, seq: Seq<TextAck>, text: &str, block_id: &BlockId, pos: Pos<DocChar>);
    pub fn push_delete(&mut self, seq: Seq<TextAck>, block_id: &BlockId, start: Pos<DocChar>,
                       end: Pos<DocChar>);
    /// The command numbered `seq` was taken as drawn (`PROSE-UI-005`).
    pub fn confirm(&mut self, seq: Seq<TextAck>);
    /// A layout was taken: the confirmed entries leave.
    pub fn laid(&mut self);
    /// Take each entry from its command in flight, which a collaborator's change
    /// moved (`PROSE-UI-028`).
    pub fn follow(&mut self, inflight: impl Iterator<Item = (Seq<TextAck>, TextEdit)>);
    /// The document did not do what the command `seq` drew.
    pub fn refuse(&mut self, seq: Seq<TextAck>);
    /// The text a block shows: the entries laid over the text of the layout in force.
    pub fn text_of(&self, block: BlockId, laid: &str) -> String;
    pub fn clear(&mut self);
}
```

**The provisional paragraph.** The UI thread shapes each block the draft changes again, with the
Logic thread's function and faces. Its lines break where the answer's will (`PROSE-UI-201`).
A deleted range is gone from it (`PROSE-UI-202`), and text typed before the deletion stays
(`PROSE-UI-206`). The blocks below move by what it grew.

The view shapes a window from the line before the edit, and keeps the laid lines on both sides.
The window stops where a line starts again where a laid one started. A key most often moves a word
that the next lines take back, so the window is a few lines long. When it meets no laid line, the
rest of the paragraph is shaped once, which `PROSE-UI-215` budgets.

A split draws its block parted and the paragraph it opens below, with the text held behind it
(`PROSE-UI-203`). A press there lands in the new block (`PROSE-UI-214`). A cell's paragraph is
shaped at its column's width, inside the padding (`PROSE-UI-213`). Its row grows to hold it until
the answer, and never shrinks before it. A press in a cell lands in the text drawn there
(`PROSE-UI-216`).

The draft holds what was typed during one round trip, so it needs no cap. A Logic thread that
never answers has failed, and the fatal path takes the view down with it (`ARCH-009`).

**Where a document starts.** A letter with no caret goes nowhere. So a page opens with the caret at
the start, as in Google Docs (`PROSE-UI-566`). The owner ruled it on 2026-12-26. A reader gets none,
since they cannot type (`PROSE-UI-585`). Peers see it once its user takes it up (`PROSE-UI-586`).

**The composition.** The input method's text in progress is not the draft: it was never sent.
The view keeps it apart, as one string, and shapes it apart. It draws it underlined at the
caret, wherever the draft is, so it never waits on the document. No offset counts it, so the
caret and the selection read the document alone (`PROSE-UI-142`).

When the composition ends, the committed text takes the typing path at the caret. A
collaborator's change has moved that caret by then, so the text lands where the author now is
(`PROSE-UI-029`). A composition opened over a selection deletes it first, as typing does
(`PROSE-UI-197`).

**What clears the draft, and what does not.** One branch, on the delta the confirming event
carries. Anything else erases keystrokes the user is still typing.

| The change that arrived | The draft |
|---|---|
| carries no delta -- a media download, presence, any content-free event | untouched (`PROSE-UI-027`) |
| confirms the local edit | each entry taken as drawn is kept until a layout carries it (`PROSE-UI-005`); one not taken as drawn leaves the draft, and the Logic thread redraws it |
| touches other blocks, or this one from another peer | reanchored over the applied shift (`PROSE-UI-028`) |
| parted, joined or deleted the anchored block | moved with the text; else dropped, the caret at the confirmed position (`PROSE-UI-143`, `PROSE-UI-584`) |

**Catching up.** The view draws an edit before the Logic thread takes it, so the two can cross.
The Logic thread numbers each change the view did not draw and keeps it until the view says it
applied it. An insertion or a deletion is transformed through the changes its sender had not seen,
and each of those through it. The view transforms what it receives through its own edits still in
flight, so both sides end on one text (`PROSE-UI-182`). At one position, the Logic thread's
insertion goes first.

A part and a join reach the document as text deleted here and inserted there. The Logic thread
tells the view a move instead, so a place in that text goes to the other block (`PROSE-UI-584`). A
letter the document took before it heard of the part stays in the first paragraph.

**A letter a peer did not see.** A join hides a letter written while it travels. The session that
wrote it, and no other, moves it into the joined text and sends it at once (`PROSE-UI-598`). A
session that ended before the join arrived loses it, and so does a deleted table, row or column.

A deletion grows by what a peer typed inside it. One a peer emptied is still answered, since the
view counts the answers. The answers of a pass leave with its layout (`ARCH-151`).

A split or a deletion across blocks moves its positions through the same changes and is not
transformed. The view then holds its input until the Logic thread answers a sync, and replays it
in order (`PROSE-UI-183`). A preview held replaces the one before it, and text joins the text
before it. A long wait may lose a key, never text (`PROSE-UI-198`). When the document does not do
what the view drew, the Logic thread takes the drawing back and reports what it did.

A command that adds or removes a block holds the input the same way. So do an undo and a redo,
which place the caret (`PROSE-UI-502`), and a typed marker that starts a list (`PROSE-UI-504`). A
control, a menu row and the palette leave their command in the input path, so each keeps its turn.
A command that moves no block holds nothing. A picture from a file and an import hold nothing
either: they land once their bytes are stored, long after the gesture.

**A deletion reads a layout that may lag.** The view reads the cluster beside the caret on the run
in force, which misses the deletions still in flight. The Logic thread widens every range it
deletes to whole clusters of the text it holds, and the catch-up above redraws the difference
(`PROSE-124`).

**The input path.** Printable text is never matched key by key. The shared transparent text field
owns editing focus and normalizes the DOM events (`ambre-spec-text-input.md`). The view
receives them as input events and answers whether the host must swallow the key.

1. The host normalizes a key or a text input and dispatches it to the view.
2. A text input pushes to the draft and emits the insertion command (`PROSE-UI-136`).
3. A composition is drawn at the caret, apart from the draft, and sends nothing until it ends
   (`PROSE-UI-142`).
4. Any of the four mutating paths -- typing, Backspace, Delete, Enter -- takes the selection
   first (`PROSE-UI-030`).
5. The caret advances locally, and is revealed (`features/ambre-spec-prose-selection.md`).

```rust
/// One input as the host hands it over: a key, committed text, a press, a drag, a release, a
/// drop, a pick in the slash menu, a composition's preview (`Compose`) or its committed text
/// (`ComposeEnd`), a copy and a paste. No `web_sys` here: the shared text field captures the
/// DOM events.
pub enum ProseInput { Key { .. }, Text(String), Press { .. }, Drag { .. }, Release,
                      Drop { .. }, SlashPick(Pos<SlashChoice>), Compose(String),
                      ComposeEnd(String), Copy(ClipboardWrite), Paste { .. } }

impl ProseUiState {
    /// Act on one input. True when the host must swallow it. Held while a structural
    /// command is unanswered (`PROSE-UI-183`).
    pub fn handle_input(&mut self, input: &ProseInput,
                        send: &mut dyn FnMut(ProseCommand) -> SendResult) -> bool;
    /// Act on the input held, once the Logic thread has answered.
    pub fn replay(&mut self, send: &mut dyn FnMut(ProseCommand) -> SendResult) -> bool;
    /// Delete the active selection and collapse the caret to its start. True when the
    /// caller may go on. The one primitive of the editing paths (`PROSE-UI-137`), and it
    /// emits the deletion alone (`PROSE-UI-140`).
    fn take_selection(&mut self, send: &mut dyn FnMut(ProseCommand) -> SendResult) -> bool;
}
```

**The text commands** (`ambre_prose::message`, declared in `features/ambre-spec-prose-engine.md section 3`):

| Shape | Carries | Rule it serves |
|---|---|---|
| `InsertText { block_id, pos, text }` | one committed run of text | `PROSE-UI-004`, `PROSE-UI-029` |
| `InsertHeld { block_id, pos, text, held }` | the same run, with the marks pressed at the caret | `PROSE-FEAT-522` |
| `Typeset(Typeset)` | the typographic form of characters just typed, drawn as two edits and answered as one change | `PROSE-FEAT-479`, `PROSE-UI-546` |
| `DeleteText { block_id, range }` | a range inside one block | -- |
| `DeleteRange { anchor, focus }` | the two ends of a selection, in either order | `PROSE-037`, `PROSE-039` |
| `JoinBlock { block_id, pos, side }` | the paragraph the caret leaves, and the side it leaves by | `PROSE-190` |
| `SplitBlock { block_id, pos }` | where the paragraph parts | `PROSE-038` |

The queue keeps the order it was sent in, so the deletion of a selection always applies before
the insertion that replaced it. Whether the two are one undo item is undecided
(`features/ambre-spec-prose-undo.md section 5`).

**The join, in one primitive.** A deletion across paragraphs keeps the head block
(`PROSE-041`), appends the tail's surviving suffix to it and removes what it emptied
(`PROSE-037`). A merge and a cross-paragraph delete are one code path and one convergence case
(`PROSE-039`). Splitting is its inverse (`PROSE-038`, `PROSE-042`), and it leaves the caret on the
new paragraph (`PROSE-UI-141`).

**A key at the edge of a paragraph.** The view names the paragraph the caret leaves. The Logic
thread joins it with the block that touches it, or with none (`PROSE-190`). An object is selected
first, as in Word (`PROSE-UI-704`).

**The page of the caret.** A letter, a paste and Enter leave at once. Any other key waits for the page
(`PROSE-UI-696`). A press ends the wait, and held text goes where it was typed.

**The paragraph after a heading.** A writer ends a heading to write under it. So a split at the
end of a heading opens a body paragraph, with the body style of a new document (`PROSE-148`).
Word and Writer do the same; `research/ambre-prose-choices-study.md` section 6 cites them. A split
inside a heading keeps two headings, and a quote or a list item carries its type (`PROSE-038`).
The owner ruled the style of that paragraph on 2026-12-10.

**Code:** `crates/ambre-prose/src/logic/text.rs` holds the four commands,
`crates/ambre-prose/src/ui/draft.rs` the draft, and `crates/ambre-prose/src/ui/state.rs` the one send
path. `crates/ambre-prose/src/ui/input/dispatch.rs` turns a key or typed text into a command, and
`crates/ambre-prose/src/ui/object.rs` holds the object a key selects.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| a printable key, a dictation, a drag of text into the page | inserts at the caret, drawn from the draft first (`PROSE-UI-136`, `PROSE-UI-176`, `PROSE-UI-204`) |
| Backspace | deletes the selection, else the grapheme before the caret, else joins with the previous paragraph, selects an object, or enters a table (`PROSE-UI-137`, `PROSE-UI-491`, `PROSE-190`, `PROSE-UI-704`, `PROSE-UI-687`) |
| Delete | deletes the selection, else the grapheme after the caret, else pulls the next paragraph up, selects an object, or enters a table (`PROSE-UI-137`, `PROSE-UI-491`, `PROSE-037`, `PROSE-UI-704`, `PROSE-UI-687`) |
| `Ctrl` with Backspace or Delete, or Option with either on a Mac | deletes the selection, else the text up to the stop of `Ctrl` with an arrow (`PROSE-UI-740`). At the edge of a paragraph it does what the key does alone |
| Command with Backspace, on a Mac | deletes the selection, else the text back to the start of the line drawn (`PROSE-UI-749`) |
| Enter | deletes the selection, then splits the paragraph at the caret (`PROSE-UI-030`, `PROSE-UI-141`) |
| an input method: start, update, end | a preview at the caret, apart from the draft; one insertion at the end (`PROSE-UI-029`, `PROSE-UI-142`) |
| a key the view does not consume | left to the host, which does not swallow it (`PROSE-UI-579`) |

The chords that apply a mark or open a menu are chrome, not text input, and live with the
toolbar and the slash command.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A local draft absorbs the round trip | waiting for the confirmation before drawing | it puts the round trip inside every keystroke. The confirmation is a pass through the Logic thread and a layout, never measured (`ambre-spec-budgets.md section 1`), and several frames on a slow device. The draft holds text rather than structure, so it buys the echo budget without a second model of the document |
| Only a confirming change clears the draft | clearing on any document event | it is the version that loses text: what arrives next is often unrelated -- an image finishing its download, a peer's cursor -- and each would wipe in-progress keystrokes with no way for the user to tell it happened |
| A remote change shifts the draft rather than dropping it | dropping the draft on any remote change | it makes typing feel broken whenever somebody else is present. Two authors in different paragraphs, and two in the same one, are the two common cases and both survive a shift of the anchor; dropping is right only when the paragraph itself is gone |
| No command leaves during a composition | emitting on each composition update | it turns one word into a dozen convergence cases. An input method emits a preview per keystroke and only the last one is the word, so each preview would sit in the document and in every peer's history |
| One primitive deletes the selection | a delete inside each of the four editing paths | typing over a selection and pressing Delete on it are the same operation with a different follow-up. Written four times they drift, and the copies are what forget a corner case |
| A join is a deletion with an empty range | a dedicated merge command | it needs its own convergence proof for a case the deletion already covers. A join is what a cross-paragraph deletion does at its boundary, so the command is a second implementation of the same merge, tested apart and converging apart |
| The page is not an editable DOM element | a content-editable page | its layout and composition behaviour cannot be controlled and cannot be paginated. Letting the browser edit the text gives away what a paragraph is, where it breaks and which page it is on, and the behaviour differs per browser and per input method, so the same document edits differently in two of them |
| The transparent text field owns focus and the input method | reading key events off the canvas | it loses every input method and every mobile keyboard. The browser gives composition, dictation and mobile keyboards to a focused editable element and to nothing else, so the field is not an extra layer but the only way in |
| Input after a split or a deletion across blocks waits for the answer | transforming it through the split, as text in flight is | a split moves text into a block the view cannot name until the Logic thread mints it, so a position past it points nowhere. The wait costs nothing the layout does not: what is typed there is held, and drawn in the paragraph the split opens before the answer (`PROSE-UI-203`) |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The position unit is decided, and the view converts.** The command plane counts Unicode code
  points, which is what the CRDT indexes (`PROSE-FEAT-006`,
  `features/ambre-spec-prose-engine.md section 3`). The shaped run joins glyphs to UTF-8 byte ranges
  (`features/ambre-spec-prose-page-rendering.md section 2`), and a caret advances by grapheme
  cluster. `crates/ambre-prose/src/ui/caret.rs` holds both conversions.
* **A protected range is designed and unbuilt, and its limit is the design.** The deferred design
  marks a range with the peers allowed to write it and has the dispatcher refuse a mutation from
  anyone else. The mark key is in no registry (`ambre-spec-prose-schema.md section 3`), and the
  rule it would carry is application-level only. A peer writing to the document directly is not
  refused by anything, because a CRDT has no writer to check. That is a limitation to state to the
  author, not a security boundary, and `ZK-001` is untouched by it. The Story is
  "The later writing set" (`ambre-roadmap.md` POST-V1).
