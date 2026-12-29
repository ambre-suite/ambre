# AMBRE -- FEATURE: TEXT EDITING ON AN ELEMENT

**Type:** Vertical (feature)

> A user double-clicks a note and types into it, where it sits, at the size it will keep. Placing a
> new note opens its editor straight away, so the next thing typed goes in rather than placing
> another note.

The editor is the shared one every application uses. What is Toile's is which element is being
edited, and how the body looks while it is.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The editing core -- the buffer, the caret,
the selection, the composition queue -- is `ambre-spec-text-editor.md`, shared with Trame's cell
editor and not restated here.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-183` | `INV` | At most one editor MUST be open on the board at a time. | this spec section 3 | type-level -- the view holds one `Option<InlineEditor>`, so a second open editor has nowhere to live | none | verified |
| `TOILE-UI-361` | `INV` | An open editor MUST name exactly one element. | this spec section 3 | type-level -- the wrapper holds one `Id<Element>`, so an editor over two elements is unrepresentable | none | verified |
| `TOILE-UI-184` | `INV` | An editor MUST NOT open on an element that carries no body: only a note, a text element, a rectangle, an ellipse and a triangle are editable. | this spec section 4; `features/ambre-spec-toile-elements.md` (`TOILE-309`) | `ambre_toile::ui::view::driver::view_tests::an_element_without_a_body_opens_no_editor` -- a second click, a double-click and a key over a picture; `ambre_toile::ui::view::driver::view_tests::a_shape_opens_its_label_like_a_note` -- a double-click, `Enter` and a key over a rectangle each open its label | none | verified |
| `TOILE-UI-063` | `OBS` | The body under edit MUST be drawn in the ink the committed body uses. | this spec section 3 | `ambre_toile::ui::render::tests::text_ink_precedence` -- the precedence; `ambre_toile::ui::render::tests::text_element_paints_no_card` -- the text element; structural -- the editor seeds its colour from `ambre_toile::ui::render::resolved_text_ink`, the function those two drive | none | verified |
| `TOILE-UI-185` | `OBS` | The body under edit MUST be drawn at the size the committed body uses: the element's own, or for a note one that tracks the card. | this spec section 3 | `ambre_toile::ui::render::tests::sticky_font_size_auto_unless_overridden` -- the element's own size; `ambre_toile::ui::render::tests::sticky_font_size_tracks_the_card_and_is_clamped` -- the note tracking its card; structural -- the editor seeds its size from `ambre_toile::ui::render::sticky_or_style_font_size`, the function those two drive | none | verified |
| `TOILE-UI-186` | `OBS` | The body under edit MUST carry the element's opacity, like the committed one. | this spec section 3 | `ambre_toile::ui::edit::tests::the_pinned_style_carries_opacity_and_decorations` -- the pinned ink's alpha carries the element opacity, as the committed pass bakes it | none | verified |
| `TOILE-UI-187` | `OBS` | The body under edit MUST carry the underline and the strikethrough the committed body paints. | this spec section 3 | `ambre_toile::ui::edit::tests::the_pinned_style_carries_opacity_and_decorations` -- the pinned style seeds both decorations, and the editor paints them in the body ink | none | verified |
| `TOILE-UI-188` | `OBS` | An element whose style size is automatic MUST look the same under edit as outside it. | this spec section 3 | `ambre_toile::ui::edit::tests::an_automatic_size_text_keeps_its_drawn_size_under_edit` -- the pinned size is the one the board draws, the free text default included | none | verified |
| `TOILE-UI-449` | `OBS` | The body under edit of a note with an automatic size MUST shrink as it is typed, to the size the committed body takes for the same text. | this spec section 3; `features/ambre-spec-toile-board-rendering.md` (`TOILE-UI-448`) | `ambre_toile::ui::view::driver::view_tests::a_note_under_edit_shrinks_its_body_as_it_is_typed` -- a long text typed into a note shrinks the pinned size to the one the board draws for that text | none | verified |
| `TOILE-UI-443` | `OBS` | The label of a shape under edit MUST be drawn centred in the shape, where the committed label is. | this spec section 3; `features/ambre-spec-toile-elements.md` (`TOILE-310`) | `ambre_toile::ui::view::driver::view_tests::a_label_under_edit_stays_centred_in_its_shape` -- each run under edit lands within half a pixel of the committed run | none | verified |
| `TOILE-UI-189` | `OBS` | The body under edit MUST start at the committed body's origin and wrap at its width, so entering edit does not reflow it. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::the_body_under_edit_replaces_the_committed_one_in_place` -- each glyph run lands where the committed run did | none | verified |
| `TOILE-UI-190` | `OBS` | A rotated note MUST keep its rotation while it is edited. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_rotated_note_keeps_its_rotation_while_edited` -- each run lands where the rotated committed run did, the pushed rotation folded in | none | verified |
| `TOILE-UI-191` | `OBS` | The committed body MUST NOT be painted under the editor: one body is on screen, not two. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::the_body_under_edit_replaces_the_committed_one_in_place` -- the open editor paints as many runs as the committed body, not twice as many | none | verified |
| `TOILE-UI-192` | `OBS` | An open editor MUST show a caret blinking on a one-second cycle, so the element reads as editable. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::the_caret_blinks` -- the caret is painted at the start of the cycle, hidden at its middle, and painted again at its end | none | verified |
| `TOILE-UI-381` | `CONC` | A close MUST keep a peer's edit to the same body that arrived while the editor was open. | this spec section 3; `TOILE-030` | `ambre_toile::logic::text_merge::tests::every_letter_typed_over_a_selection_is_kept`; `ambre_toile::logic::convergence_tests::an_open_editor_keeps_a_peers_edit` -- a peer's edit lands between the open and the close, and both writers' words survive on both replicas; structural -- the close sends the body the editor opened on as the base (`ambre_toile::ui::edit::InlineEditor::opened`); `ambre_toile::logic::text_merge::tests::two_runs_apart_both_apply`; `ambre_toile::logic::text_merge::tests::edits_inside_a_long_text_both_apply`; `ambre_toile::logic::text_merge::tests::a_deletion_and_an_edit_elsewhere_both_apply`; `ambre_toile::logic::text_merge::tests::a_clash_keeps_both_words_peer_first`; `ambre_toile::logic::text_merge::tests::an_insert_at_the_edge_of_a_deletion_survives`; `ambre_toile::logic::text_merge::tests::an_untouched_side_yields_the_other`; `ambre_toile::logic::text_merge::tests::multibyte_text_merges_by_character`; `ambre_toile::logic::text_merge::tests::a_change_past_the_cap_still_keeps_both_changes` -- the three-way merge keeps the peer's change and the typed one, across runs, clashes, deletions, multibyte text and the edit cap | none | verified |
| `TOILE-UI-382` | `OBS` | Leaving the editor, on a note body or on an arrow's caption, MUST NOT take off the screen, even for a frame, a peer's words the document keeps. | this spec section 3; `TOILE-UI-381`; `TOILE-263` | `ambre_toile::logic::convergence_tests::a_close_echo_paints_what_the_document_keeps` -- on a note and on a caption, the echo merged from the opened, shown and typed texts keeps the peer's words and is the text Logic writes; `ambre_toile::logic::text_merge::tests::a_diff_rebuilds_its_target` -- the merge's diff is exact; `ambre_toile::logic::text_merge::tests::the_edits_of_a_merge_rebuild_it_from_the_stored_text` -- the merge's edits, replayed on the stored text, yield the merged text the view echoes; structural -- both echoes call `ambre_toile::logic::text_merge::merge_text`, the function Logic writes through | none | verified |
| `TOILE-UI-065` | `OBS` | Formatting MUST be applicable to a range inside one body, not to the element alone. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::text::the_strike_chord_strikes_the_selected_letters`; `::a_chord_makes_the_selected_letters_bold` -- three letters selected, the bold chord, and the close writes a body whose run holds those three; `ambre_toile::logic::state::bodies::tests::a_word_set_bold_shows_with_the_write_and_one_undo_takes_it_back` -- the display carries the run with the write, and one undo takes it back | none | verified |
| `TOILE-UI-501` | `OBS` | Each run and each paragraph of a body MUST be drawn with the look it states, and otherwise with the look of its element, under edit as on the board. | this spec section 3; `TOILE-327` | `ambre_toile::ui::walk::body::tests::a_run_is_drawn_in_its_own_ink_and_rules`; `::a_run_turns_off_the_rule_of_its_element`; `::a_run_states_its_weight_and_its_size` -- the board; `ambre_toile::ui::view::driver::view_tests::text::a_dressed_body_does_not_move_when_its_editor_opens` -- each run and each marker under edit lands within half a pixel of the committed one; `ambre_toile::ui::edit_body::tests::a_typed_letter_takes_the_look_of_the_one_before_it` -- a typed letter joins the run it follows | none | verified |
| `TOILE-UI-503` | `OBS` | A paragraph MUST be aligned as it states, else as its element states, else as its host sets one: centred in a shape, at the left elsewhere. | this spec section 3; `CANVAS-113` | `ambre_toile::ui::walk::body::tests::a_paragraph_is_aligned_as_it_says_and_else_as_its_element` -- the three sources in order; `ambre_toile::logic::state::bodies::tests::a_whole_text_takes_an_alignment_and_a_place` -- the write on the element clears the paragraphs | none | verified |
| `TOILE-UI-504` | `OBS` | A body MUST stand at the top, in the middle or at the bottom of its box, as its element states. A body taller than its box MUST start at the top. | this spec section 3 | `ambre_toile::ui::walk::body::tests::a_body_stands_where_its_style_says` -- the three places, the place of the host with none stated, and an overflow; `ambre_toile::logic::state::bodies::tests::a_whole_text_takes_an_alignment_and_a_place` -- the write | none | verified |
| `TOILE-UI-506` | `OBS` | Each item of a list MUST be drawn with its marker left of its first line. A number MUST be counted when it is drawn and never stored. | this spec section 3; `TOILE-327` | `ambre_toile::ui::walk::body::tests::an_item_is_drawn_with_its_marker_beside_it`; `::an_empty_item_has_its_marker`; `ambre_toile::message::markers::tests::a_count_goes_on_past_the_items_inside_it`; `::a_plain_paragraph_or_another_marker_starts_the_count_again`; `::a_bullet_changes_with_its_level_and_an_item_may_start_deep` -- the count and the bullet of each level; `ambre_toile::logic::state::bodies::tests::a_whole_text_becomes_a_list_and_goes_in_and_out` -- the write, and the level at both ends | none | verified |
| `TOILE-UI-513` | `OBS` | The controls of a text MUST read the letters and the paragraphs they act on: those selected under edit, else the whole text of each element selected. A field that differs among them MUST read as mixed. Under edit the panel MUST show its text section alone, with the count of the letters selected. | this spec section 3; `TOILE-UI-066` | `ambre_toile::ui::text_shown::tests::a_look_of_some_letters_reads_mixed_and_of_all_reads_on`; `::paragraphs_read_as_they_are_drawn`; `ambre_toile::ui::edit_body::tests::the_controls_read_the_letters_selected`; `ambre_toile::ui::view::driver::view_tests::text::the_controls_follow_the_letters_under_edit`; `ambre_toile::tests::chrome_text::under_edit_the_panel_shows_the_text_section_alone` -- wasm tier | none | verified |
| `TOILE-UI-515` | `OBS` | The text section of the panel MUST set the alignment, the place in height, the kind of list and the level. The two buttons of the level MUST be out of reach where no paragraph is in a list, and the lists where the text holds no paragraph. | this spec section 4 | `ambre_toile::tests::chrome_text::the_text_section_sets_the_alignment_the_place_and_the_lists`; `::the_levels_wait_for_a_list`; `::an_element_with_no_text_shows_no_paragraph_row` -- wasm tier, each press against the edit it sends, and the rows after the next model; `ambre_toile::ui::text_press::tests::a_seat_reads_its_alignment_and_a_level_waits_for_a_list`; `::a_list_waits_for_a_paragraph` | none | verified |
| `TOILE-UI-580` | `OBS` | The arrow beside Numbers MUST open the five ways to count a list: numbers, small and capital letters, small and capital roman numerals. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_toile::ui::text_press::tests::each_style_of_number_has_its_seat` -- each seat holds its own style, and Numbers takes any of them off; `ambre_toile::tests::chrome_text::the_arrow_beside_the_numbers_opens_the_ways_to_count` -- a press, then Escape | none | verified |
| `TOILE-UI-516` | `OBS` | Over a text under edit, the context bar MUST hold the four marks, the colour and the two lists, in place of the entries of the element. | this spec section 4; `CHROME-338` | `ambre_toile::ui::view::driver::view_tests::text::the_bar_stands_over_a_text_under_edit` -- the same anchor; `ambre_toile::tests::chrome_text::the_bar_over_a_text_under_edit_formats_the_letters`; `ambre_app::shell::toile_text_bar::a_wider_window_keeps_the_bar_over_the_text` -- wasm tier | none | verified |
| `TOILE-UI-517` | `OBS` | On a phone, the bar of a text under edit MUST rest on the on-screen keyboard and take the place of the quick sheet. It MUST hold the key of the sheet of the panel and the key that hides the keyboard. | this spec section 4; `CHROME-474`; `CHROME-489` | `ambre_app::shell::toile_text_bar::on_a_phone_the_text_bar_rests_on_the_keyboard`; `::the_two_keys_of_the_phone_bar_reach_the_sheet_and_the_keyboard` -- wasm tier, a frame of 370 px under the shell stylesheet | none | verified |
| `TOILE-UI-401` | `CONC` | A change both sides made the same way MUST land once in the merged body. | this spec section 3; `TOILE-UI-381` | `ambre_toile::logic::text_merge::tests::the_same_change_on_both_sides_lands_once` -- an insertion both sides typed appears once beside the one only the editor typed | none | verified |
| `TOILE-UI-402` | `INV` | Under the edit cap, the merge's diff MUST find the shortest edit script between its two texts. | this spec section 3 | proptest -- `ambre_toile::logic::text_merge::tests::the_search_finds_the_shortest_script` draws two texts on a small alphabet and compares the script length with the longest common subsequence | none | verified |

### 1.2 Place a note or a text element

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-059` | `POST` | Placing a note or a text element MUST open its editor on the element just placed. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_placed_note_opens_its_editor_and_the_tool_returns_to_select` -- the click, the create reply, then the frame that carries the note | none | verified |
| `TOILE-UI-193` | `POST` | Placing a note or a text element MUST return the tool to select, so the next click does not place a second one. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_placed_note_opens_its_editor_and_the_tool_returns_to_select` -- it reads the tool after the placement | none | verified |
| `TOILE-UI-194` | `POST` | The deferred open MUST be claimed by the element the tool placed, and by no other. | this spec section 4 | `ambre_toile::logic::state::elements::inner_tests::a_create_echoes_its_correlate_token` -- a create echoes its token, and the view claims the reply carrying the token it armed, so a paste or a group cannot | none | verified |
| `TOILE-UI-195` | `FAIL` | Given an element the visible set does not yet carry, the deferred open MUST be kept until it does, not dropped. | this spec section 4 | structural -- the view resolves the deferred element against the selection data Logic sends, off-screen included, and retries each frame until it resolves, so a culled-but-created element is never dropped | none | verified |
| `TOILE-UI-196` | `FRAME` | Opening an editor MUST NOT write to the document, move the camera, or change the board: it is view state, and the placement's own write is the only one. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::a_second_click_on_the_sole_selection_opens_its_editor` -- no write and the same camera after the open, a frame and a paint | none | verified |

### 1.3 Double-click a note, or click one already selected

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-061` | `POST` | A double-click on an element that carries a body MUST open its editor with the body kept. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_double_click_keeps_the_body_and_a_close_writes_it_once` -- a double-click through the view opens the editor seeded with the sticky's body; `ambre_toile::ui::view::driver::view_tests::a_shape_opens_its_label_like_a_note` -- the same over a rectangle's label | none | verified |
| `TOILE-UI-444` | `POST` | A double-click on a body inside a group the scope has not entered MUST enter the group, not open the body. | this spec section 4; `features/ambre-spec-toile-selection.md` (`TOILE-UI-032`) | `ambre_toile::ui::view::driver::view_tests::a_double_click_enters_one_nesting_level` -- two double-clicks enter two groups and open no label, and a third opens the shape's label | none | verified |
| `TOILE-UI-197` | `POST` | A double-click MUST leave the caret at the clicked point of the kept body, not select it. | this spec section 4; `research/ambre-toile-open-choices-study.md` section 3, ruled by the owner on 2026-12-10 | not built | unbuilt -- lands with the `Toile takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TOILE-UI-198` | `POST` | A click on an element that is already the whole selection MUST open its editor, so a second click edits what the first selected. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_second_click_on_the_sole_selection_opens_its_editor` -- the first click selects only, the second opens | none | verified |
| `TOILE-UI-199` | `FAIL` | Given a press that moved before its release, the click MUST NOT open an editor: a drag is a move, not an entry. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_drag_over_the_selected_note_opens_no_editor` | none | verified |
| `TOILE-UI-200` | `POST` | Opening an editor MUST make its element the whole selection, so the chrome tracks what is being typed into. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::an_open_editor_is_the_whole_selection` -- a double-click inside a selection of two | none | verified |
| `TOILE-UI-201` | `FRAME` | Entering an editor MUST NOT change the body, the style or the geometry of the element: entering is not editing. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::a_second_click_on_the_sole_selection_opens_its_editor` -- no write, the body opened on, and the same bounds | none | verified |

### 1.4 Type over a selected note

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-060` | `POST` | Typing a printable character with one text-bearing element selected and no editor open MUST enter its editor. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_typed_character_opens_the_editor_and_replaces_the_body`; `ambre_toile::ui::view::driver::view_tests::a_tool_letter_is_text_over_one_selected_note` -- the pipe says a letter is text before the keymap reads it; `ambre_toile::ui::view::driver::view_tests::a_letter_behind_the_escape_of_an_editor_replaces_the_body`; `ambre_belt::toile::tests::the_letters_behind_a_new_text_of_a_board_all_land` -- `north road` typed over a selected text, `n`, `r`, `o` and `a` included | none | verified |
| `TOILE-UI-202` | `POST` | The character that opened the editor MUST replace the body, not extend it: one gesture means one thing across the suite. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_typed_character_opens_the_editor_and_replaces_the_body` -- the close writes the one character, not the body extended | none | verified |
| `TOILE-UI-203` | `FRAME` | The character that opened the editor MUST NOT be swallowed: it is the first one typed into it. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_typed_character_opens_the_editor_and_replaces_the_body` -- the key is returned unconsumed, and the character reaches the body | none | verified |
| `TOILE-UI-204` | `FAIL` | Given the space bar, entry MUST be refused: space pans the board (`features/ambre-spec-toile-viewport.md`). | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::the_space_bar_opens_no_editor` | none | verified |
| `TOILE-UI-205` | `FAIL` | Given a selection that is not exactly one text-bearing element, typing MUST NOT open an editor: the key stays a shortcut. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_key_over_anything_but_one_note_opens_no_editor` -- no selection, two notes, and a shape | none | verified |
| `TOILE-UI-542` | `FAIL` | Given a locked element selected, a character, `Enter` or the Text entry MUST NOT open its editor: the board would refuse what the user types. | this spec section 3; `TOILE-033` | `ambre_toile::ui::view::driver::view_tests::locked::a_locked_element_opens_no_editor` | none | verified |

### 1.5 Leave the editor

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-062` | `POST` | Leaving the editor MUST commit the body as one whole-body write. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_double_click_keeps_the_body_and_a_close_writes_it_once` -- two keystrokes, then `Escape` and a frame, leave as one `SetText` carrying the opened body as its base; `ambre_toile::ui::view::driver::view_tests::gestures::a_click_beside_the_editor_writes_and_closes` -- the way out by a click | none | verified |
| `TOILE-UI-383` | `POST` | Leaving the editor MUST commit within the body commit budget, merge included. | this spec section 3; `ambre-spec-budgets.md section 1` | `callgrind` -- the `body_commit` operation of `crates/ambre-toile/benches/instructions.rs`, under its ceiling in the CI `instructions` job | none | verified |
| `TOILE-UI-206` | `POST` | Leaving the editor MUST keep its element selected, so the next gesture acts on what was just typed into. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_close_writes_the_body_once_and_keeps_the_element_selected` | none | verified |
| `TOILE-UI-064` | `POST` | A body edit MUST be one undo item, however many keystrokes it took. | this spec section 3; `TOILE-014` | `ambre_toile::ui::view::driver::view_tests::a_close_writes_the_body_once_and_keeps_the_element_selected` -- three keystrokes leave as one write; `ambre_toile::logic::convergence_tests::a_body_write_is_one_undo_item` -- one undo restores the body | none | verified |
| `TOILE-UI-207` | `FAIL` | Given a body unchanged since the open, leaving MUST write nothing: leaving an editor is not an edit. | this spec section 5 | `ambre_toile::ui::view::driver::view_tests::an_untouched_editor_closes_without_a_write` -- an editor opened and closed through the view sends no command | none | verified |
| `TOILE-UI-208` | `FRAME` | A commit MUST NOT touch anything but the body: not the bounds, not the style, not the camera, not the tool. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::a_close_writes_the_body_once_and_keeps_the_element_selected` -- one body write, and the camera, the tool, the selection and the bounds as they were | none | verified |
| `TOILE-UI-209` | `FAIL` | Given a locked element, the screen MUST NOT show a body the write will be refused (`TOILE-033`). | this spec section 3 | `ambre_toile::logic::state::elements::inner_tests::a_locked_element_refuses_a_text_write` -- it reads a locked sticky's body back unchanged after the write | none | verified |
| `TOILE-UI-210` | `FAIL` | Given a pan that carries the edited element off screen, the editor MUST NOT close: scrolling is not leaving. | this spec section 4 | structural -- the editor resolves its target's geometry from the selection data Logic sends, off-screen included, so a culled element no longer reads as gone | none | verified |
| `TOILE-UI-387` | `FAIL` | Given an element a peer deletes while the editor is open on it, the editor MUST close and tell the user the element is gone. | this spec section 4; `features/ambre-spec-toile-selection.md` (`TOILE-UI-385`) | `ambre_toile::ui::view::driver::view_tests::an_editor_on_an_element_a_peer_deleted_closes_without_a_write_and_says_so` -- the frame drops the element, the refetch answers it missing, and the editor closes with no write and one notice | none | verified |
| `TOILE-UI-388` | `FAIL` | Given an arrow a peer deletes while its caption is open in the editor, the editor MUST close with no write and tell the user the arrow is gone. | this spec section 4; `features/ambre-spec-toile-connectors.md` (`TOILE-045`) | `ambre_toile::ui::view::driver::view_tests::a_caption_editor_on_an_arrow_a_peer_deleted_closes_without_a_write_and_says_so` -- the board names the arrow it lost, and the editor closes with no write and one notice | none | verified |
| `TOILE-UI-389` | `FAIL` | Given a closing write the board refuses because its target is gone, the user MUST be told once that the edit was not saved. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_write_refused_for_its_lost_target_is_told_and_another_refusal_is_not` -- a body closed blind before the first selection answer: the refusal naming it raises one notice, a second raises none, and a refusal naming another id raises none | none | verified |

### 1.6 Format a text

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-502` | `POST` | A change of the look of a whole text MUST reach every letter of it, and be one undo item. | this spec section 3; `TOILE-014` | `ambre_toile::logic::state::bodies::tests::a_change_of_a_whole_text_reaches_every_letter` -- a run that set the field otherwise gives it up, keeps its other fields, and one undo brings both back; `ambre_toile::logic::state::bodies::tests::a_run_formatted_while_the_whole_text_is_keeps_its_own_look` -- two peers: the run a peer formats at once keeps its look, and every other letter takes that of the whole; `ambre_app::shell::toile_entries::bold_of_the_panel_reaches_each_selected_text` -- wasm tier, a press on Bold with two texts selected, and one undo | none | verified |
| `TOILE-UI-514` | `POST` | A control of a text MUST write the letters and the paragraphs selected under edit, and with no editor the whole text of each element selected. A press on a mixed switch MUST turn it on for all of them. | this spec section 3; `TOILE-UI-502` | `ambre_toile::ui::view::driver::view_tests::text::a_control_dresses_the_letters_selected_under_edit` -- three controls, no command before the close, and the model that follows; `::a_control_dresses_each_whole_text_selected` -- one command for two elements; `::the_place_of_a_text_under_edit_is_one_command`; `ambre_toile::ui::text_press::tests::a_switch_turns_on_and_off`; `::a_mixed_switch_turns_on` | none | verified |
| `TOILE-UI-608` | `POST` | A press on a switch of a text MUST turn it on or off by what the text holds when the press lands. | this spec section 3; `TOILE-UI-514`; `TOILE-UI-179` | `ambre_toile::ui::view::driver::view_tests::group_text::two_presses_before_an_answer_undo_each_other` -- two and three presses, no answer between; `ambre_toile::ui::view::driver::view_tests::text::two_presses_under_edit_undo_each_other` -- the button and the chord, no paint between; `ambre_toile::logic::state::bodies::tests::a_switch_reads_the_texts_it_can_write` -- a locked text holds no press back | none | verified |
| `TOILE-UI-589` | `POST` | A control of a text MUST write each unlocked text that a selected group holds, at any depth, as one undo item, and show the look they share. | this spec section 3; `TOILE-UI-514`; `TOILE-UI-502` | `ambre_toile::ui::view::driver::view_tests::group_text::bold_over_a_group_reaches_each_text_inside` -- the button pressed, pressed again, then undone; `ambre_toile::ui::view::driver::view_tests::group_text::a_group_of_two_looks_reads_mixed`; `ambre_toile::logic::state::bodies::tests::a_change_of_a_group_reaches_each_text_inside` -- a group in a group, and a locked note; `ambre_toile::logic::state::groups::tests::a_group_cycle_a_peer_writes_ends_a_move_and_an_alignment` -- the walk ends | none | verified |
| `TOILE-UI-590` | `POST` | Over a selection that holds no text, such as a lone frame, the controls of a text MUST be left out. The entry that opens a text MUST show for one element that has its own. | this spec section 4; `TOILE-UI-589` | `ambre_toile::ui::view::driver::view_tests::group_text::a_frame_offers_no_control_of_a_text` -- a frame, a group and a note; `ambre_toile::ui::panel::tests::a_lone_frame_shows_its_notes_first` | none | verified |
| `TOILE-UI-505` | `POST` | A duplicate and a paste of an element MUST keep every look of its text. | this spec section 3; `features/ambre-spec-toile-clipboard.md` | `ambre_toile::logic::state::bodies::tests::a_copy_keeps_the_looks_of_its_text` -- a duplicate, and a paste into another board; `ambre_toile::logic::state::clipboard::tests::a_copied_frame_keeps_the_looks_of_its_texts` | none | verified |
| `TOILE-UI-509` | `POST` | A copy inside a text under edit MUST carry the looks of its letters, for a board and as HTML. A paste of it into a text MUST land them with the letters, except a plain paste. | this spec section 4; `UI-THREAD-006` | `ambre_toile::ui::view::driver::view_tests::text::a_copy_inside_a_text_pastes_with_its_looks`; `::a_word_pasted_into_a_paragraph_keeps_that_paragraph`; `ambre_app::host::pipe::tests::a_formatted_copy_writes_its_halves_on_the_event` -- a real `copy` event, and the paste of what it wrote | none | verified |
| `TOILE-UI-510` | `POST` | HTML pasted into a text under edit MUST land its letters at once, then the looks a body holds once they are read. | this spec section 4; `ARCH-130` | `ambre_toile::ui::view::driver::view_tests::text::the_looks_of_a_page_land_on_the_letters_already_pasted`; `::a_spelled_out_bullet_leaves_when_its_item_is_read`; `ambre_convert::engine::prose::body_read::tests::a_formatted_page_reads_into_runs_and_items` -- through the markup engine that reads a Prose paste | none | verified |
| `TOILE-UI-507` | `POST` | In a text under edit, a typed `- `, `* ` or `1. ` at the start of a plain paragraph MUST start a list. `Tab` MUST move the level of an item. `Enter` on an empty item, and `Backspace` at the start of one, MUST take it one level out. | this spec section 4; `PROSE-FEAT-454` | `ambre_toile::ui::view::driver::view_tests::text::a_list_is_typed_from_the_keyboard`; `::text::tab_outside_a_list_is_not_taken` -- through the view; `ambre_toile::ui::edit_body::tests::a_typed_marker_starts_a_list`; `::a_marker_elsewhere_stays_text`; `::a_new_line_of_an_item_is_an_item`; `::an_item_is_left_one_level_at_a_time` -- each marker and each key | none | verified |
| `TOILE-UI-595` | `POST` | In a text under edit, the chords of the keyboard MUST move and erase by word, by line and by text. | this spec section 4; `UI-THREAD-096`; `CANVAS-118`; `CANVAS-121` | `ambre_toile::ui::view::driver::view_tests::text::ctrl_with_backspace_or_delete_erases_a_word_of_the_text`; `ambre_app::shell::toile_entries::ctrl_takes_a_word_in_the_text_of_a_shape`; `ambre_app::shell::text_chord::the_text_of_a_shape_answers_the_chords_of_the_keyboard` -- wasm tier | none | verified |
| `TOILE-362` | `POST` | A row of a pasted table MUST land as one line, a tab between its cells, when its cells hold one block each. | this spec section 4; `TOILE-UI-510` | `ambre_convert::engine::prose::body_read::tests::a_row_of_a_sheet_reads_as_one_line` -- an empty cell, a merged one and a cell of two lines; `ambre_convert::engine::prose::body_read::tests::a_table_that_lays_a_page_out_keeps_its_paragraphs` -- a table of one column, and a row that holds a list | none | verified |
| `TOILE-UI-511` | `FAIL` | Looks read after the user changed the pasted letters MUST change nothing. | this spec section 4; `TOILE-UI-510` | `ambre_toile::ui::view::driver::view_tests::text::looks_that_come_too_late_change_nothing` | none | verified |
| `TOILE-UI-508` | `FRAME` | A change of a look MUST NOT change a letter of the text, nor any other element. | this spec section 3 | `ambre_toile::logic::state::bodies::tests::a_change_of_a_look_touches_no_letter_and_no_other_text` -- one note of two is formatted, and the other reads back whole | none | verified |
| `TOILE-UI-512` | `FRAME` | Leaving a text whose last item holds no letter MUST NOT move its other lines, nor change its height. That item loses its marker, for a look is kept on letters. | this spec section 3; `TOILE-327` | `ambre_toile::ui::walk::body::tests::an_empty_last_item_leaves_the_lines_where_they_were` -- a text at the bottom of its box | none | verified |

* **Budget.** a keystroke to a draft under 2 ms and text layout of a dirty paragraph under 2 ms
  (`ambre-spec-budgets.md section 1` and section 5.B). The editor echoes locally and shapes at paint
  time, so no keystroke waits for a round trip. A close holds the body commit row (`TOILE-UI-383`).
  No figure has a bench.
* **Boundary.** none: the editor is view state on the UI thread, where `UI-THREAD-004` bans a
  network, crypto or persistence path. The committed body leaves sealed (`ZK-001`).
* **Verification.** 70 `verified`, 1 `unimplemented`. View tests drive every entry and every
  refusal. A close is read back as one body write, and one undo restores the body. Paint tests show
  the body under edit replaces the committed one in place. A text with looks is drawn under edit
  where the board draws it (`TOILE-UI-501`).

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| types into a note | watches | nothing until Alice leaves the editor | Alice's letters locally, and Bob's screen unchanged until the commit | none -- section 6 |
| types "hello" into a note | types "world" into the same note | both words, merged character by character | the same body holding both words, once both edits arrive (`TOILE-030`) | `logic::convergence_tests::two_authors_typing_in_one_note_both_keep_their_words` |
| types "please" into a note | has the same note open, and adds "and eggs" | both changes, merged from the body Bob opened on | both changes, from the moment Bob leaves the editor (`TOILE-UI-381`, `TOILE-UI-382`) | `logic::convergence_tests::an_open_editor_keeps_a_peers_edit` |
| leaves the editor without changing anything | watches | nothing: an unchanged body is no write | no change, and no undo item | none -- section 6 |
| deletes the note being edited elsewhere | is editing it | the deletion | Bob's editor closing on its own, his half-typed body dropped, and a notice saying why (`TOILE-UI-387`) | `ui::view::driver::view_tests::an_editor_on_an_element_a_peer_deleted_closes_without_a_write_and_says_so` |
| deletes the arrow whose caption is being edited | is editing it | the deletion | Bob's editor closing on its own, with the same notice (`TOILE-UI-388`) | `ui::view::driver::view_tests::a_caption_editor_on_an_arrow_a_peer_deleted_closes_without_a_write_and_says_so` |
| deletes the note before Bob's view has its data | has just opened it | the deletion | Bob's editor closing, its write refused, and the same notice (`TOILE-UI-389`) | `ui::view::driver::view_tests::a_write_refused_for_its_lost_target_is_told_and_another_refusal_is_not` |
| pans the board while editing | watches | nothing | Alice's editor staying open while the note is off screen (`TOILE-UI-210`) | structural |

The second row is the only one with two writers: the body is a text they merge, not one value they
race for. Every other row of this table is about one user's own editor.

---

## 3. MODEL

**Containers.** None of its own. The body is one text on the element, seeded at its birth and
declared in `ambre-spec-toile-schema.md section 3` (`TOILE-030`).

**Command** (`ambre-bus`): `SetText { id, base, text }` -- the whole body, written once when the
editor closes, and the body it opened on. The handler merges the change from `base` to `text` into
the stored body, then writes the edits the merge found into its text. So an edit that landed while
the editor was open keeps its characters (`TOILE-UI-381`). The text is spared a diff of its own,
which over a 4 KB body cost forty times the budget (`TOILE-UI-383`). It
refuses any element that carries no body field, and a locked one
(`TOILE-197`, `TOILE-033`).

**View state, while an editor is open.** The element under edit, and the shared editing core seeded
with the body and with a pinned style:

```rust
pub struct InlineEditor {
    /// What is being edited -- an element's body, a connector's label or a
    /// frame's title: authoritative here until close.
    target: EditTarget,
    /// The shared buffer, caret, selection and intent queue.
    core: ambre_canvas::TextEditor,
    /// The letters with their looks, which follow the buffer.
    text: BodyEdit,
}
```

**The looks of a body.** A body is its letters, a look per run and a look per paragraph
(`ambre_toile::message::Body`). A run states a weight, a slant, an underline, a strikethrough, an ink,
a size and a family. A paragraph states an alignment and a list item. Each field a look leaves out is
the one of the element, so a body with no look draws as one text in one style. The document keeps the
looks as marks on the letters (`TOILE-327`).

The shared core holds letters alone. After each change of the buffer, `BodyEdit` moves the looks with
their letters. A typed letter takes the look of the letter before it. At the start of a paragraph it
takes the look of the next one. A control used with nothing selected waits for the next letter typed.

**Command** (`ambre-bus`): `FormatText { ids, edit }` -- one field of the look of whole texts. The
style of each element takes the field, and the runs and the paragraphs that set it otherwise give it
up (`TOILE-UI-502`). A list sits on each paragraph, because the style holds none. `SwitchText { ids,
edit }` is a press on a switch: the texts it reaches decide whether `edit` goes on or off
(`TOILE-UI-608`).

**How the pinned style is derived** (`TOILE-UI-063`). Both the editor and the renderer call the
same two helpers, so the text does not change style at the seam:

* the ink is the explicit text colour when the element carries one. Otherwise it is a fixed readable
  ink for a note, whose fill is the card and not the text. A shape takes the ink of its fill
  (`TOILE-311`). For a text element it is the theme colour;
* the size is the element's own when the style names one. For a note, an automatic size tracks the
  card, clamped at both ends. A text element has no card, so its automatic size is the default 12
  points. A shape's is 14 pixels (`TOILE-312`);
* a shape's label is centred across its box and down it, unless its style or a paragraph says
  otherwise (`TOILE-UI-503`, `TOILE-UI-504`). Both passes drop a body by the height of its lines, so
  it stays where it was under edit (`TOILE-UI-443`).

The pinned style carries the whole committed look. It bakes the opacity into the ink, keeps the
decorations, and uses the committed size, an automatic one included (`TOILE-UI-186` to `TOILE-UI-188`).
The origin and the wrap width are shared for real: both passes inset the element box by the same
padding. A note takes its wider inset in both passes (`TOILE-UI-457`). The body does not re-wrap at
the seam (`TOILE-UI-189`).

**Steps, when an editor opens:** find the element in the visible set, read its body, and seed the
core with the pinned style. The element becomes the whole selection (`TOILE-UI-200`), and the whole
body is selected when the entry was a keystroke rather than a double-click (`TOILE-UI-060`,
`TOILE-UI-061`). An element the
visible set does not carry opens nothing, silently (`TOILE-UI-195`).

**Steps, when it closes:** ask the core for the committed body, which answers nothing when it is
unchanged (`TOILE-UI-207`). One whole-body write is sent for a real change (`TOILE-UI-064`). It
names the body the core opened on, so the handler merges it into the stored body (`TOILE-UI-381`). The
local painted body is updated at the same moment, so the committed look does not flash the old value
for a frame.

The echo is the same merge, over the body the viewport shows. A peer's words that landed while the
editor was open therefore stay painted (`TOILE-UI-382`). A locked element is not echoed: the
typed body is not shown, because the write will refuse it (`TOILE-UI-209`).

**The merge** (`logic/text_merge.rs`) is pure and holds no document, so the UI thread may run it
(`UI-THREAD-051`). It diffs the base against each side by character (Myers), past a common prefix and
suffix. Runs the two sides change apart both apply. A run both replace differently keeps the stored
text, then the typed one. Past 256 edit steps a side becomes one run between its prefix and suffix.

**Code:**

* `crates/ambre-toile/src/ui/edit.rs` -- the wrapper: which element, and the pinned style;
* `ui/render.rs` -- the two helpers both sides share, and the painted body;
* `ui/view.rs` -- the open, the close, the caret blink and the local echo;
* `ui/edit_body.rs` -- the looks of the body under edit;
* `ui/text_shown.rs`, `chrome/text_controls.rs` -- what the controls read, and the controls;
* `ui/walk/body.rs` -- the body as both passes draw it: the spans, the drop and the markers;
* `logic/state/bodies.rs` -- the whole-body write, merged from its base into the text, and its
  two refusals.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the note or text tool, released | creates the element and opens its editor, tool back to select (`TOILE-UI-059`) |
| a double-click on a note, a text element or a shape with an area | opens the editor, body kept, caret at the end (`TOILE-UI-061`, `TOILE-UI-197`) |
| a click on an element that is already the whole selection | opens the editor: a second click edits what the first selected (`TOILE-UI-198`) |
| the same press, released after a move | moves the element, and opens nothing (`TOILE-UI-199`) |
| a printable character, one text-bearing element selected, no editor | opens the editor and replaces the body (`TOILE-UI-060`, `TOILE-UI-202`) |
| the same character, with nothing or several things selected | stays a shortcut (`TOILE-UI-205`) |
| a character, `Enter` or the Text entry, over a locked element | opens nothing (`TOILE-UI-542`) |
| the space bar, in the same situation | pans instead: space is excluded from entry (`TOILE-UI-204`, `features/ambre-spec-toile-viewport.md`) |
| `Ctrl+B`, `Ctrl+I`, `Ctrl+U` with an editor open | switch the look of the letters selected, or of the next one typed (`TOILE-UI-065`) |
| `Ctrl+Shift+X` with an editor open | switches the strikethrough (`TOILE-UI-065`) |
| `Ctrl` with Left, Right, Backspace or Delete, or Option with one on a Mac, with an editor open | moves or deletes by word (`TOILE-UI-595`). Command goes by line on a Mac (`UI-THREAD-096`) |
| a control of the text section or of the bar, with an editor open | sets the look of the letters or the paragraphs selected (`TOILE-UI-514`) |
| the same control, with elements selected and no editor | sets the look of each whole text, as one undo item (`TOILE-UI-502`) |
| `- `, `* ` or `1. ` typed at the start of a plain paragraph | makes it an item of a list (`TOILE-UI-507`) |
| `Tab` and `Shift+Tab` in an item | move it one level in or out. Outside a list the key is the page's (`TOILE-UI-507`) |
| `Enter` in an empty item, `Backspace` at the start of an item | takes the item one level out (`TOILE-UI-507`) |
| `Escape` | commits and closes; the element stays selected (`TOILE-UI-062`, `TOILE-UI-206`) |
| a click outside the element | commits and closes the same way (`TOILE-UI-062`) |
| a peer deletes the element under edit | closes with no write, and a warning notice says the edit was not saved (`TOILE-UI-387`) |
| a peer deletes the arrow whose caption is under edit | closes with no write and the same notice (`TOILE-UI-388`) |
| the board refuses the closing write because its target is gone | the same notice, once (`TOILE-UI-389`) |
| a pan that carries the element off screen | keeps the editor open (`TOILE-UI-210`), a frame's title included (`TOILE-UI-390`) |
| the arrow beside Numbers, in the text section | opens the five ways to count; a pick sets one for the list (`TOILE-UI-580`) |
| copy, cut and paste with an editor open | act on the letters and their looks, not the elements (`TOILE-UI-509`, `TOILE-UI-510`) |
| a double-click on a connector | opens the same editor on its caption (`TOILE-UI-344`) |

**What the user sees.** A caret blinks on a one-second cycle, so the field reads as editable
(`TOILE-UI-192`). The selection band and the glyphs are painted over the element in the overlay
pass. The committed body is dropped from the content pass, so one body is on screen and not two
(`TOILE-UI-191`, `features/ambre-spec-toile-board-rendering.md`). A note's glyphs rotate with the
card, under edit as committed. A pointer is unrotated the same way, so a click lands on the glyph it
hit (`TOILE-UI-190`).

**Where the controls sit.** The text section of the panel holds every control of a text
(`TOILE-UI-515`, `TOILE-UI-580`). Under edit the bar holds the ones used most, over the element
(`TOILE-UI-516`). On a phone that bar rests on the keyboard. Its `Aa` key opens the sheet of the
panel, which takes the place of the keyboard (`TOILE-UI-517`). The editor stays open meanwhile, so
the letters stay selected.

**A switch is decided where the text is.** The page sends the press, and never the value it would
write: the look it shows can be older than the last press. The Logic thread reads the texts it can
write, and the editor reads its letters (`TOILE-UI-608`).

The place in height belongs to the element. A control writes it at once, under edit as well
(`TOILE-UI-514`).

**Replace-on-type is the spreadsheet behaviour**, deliberately: it matches Trame's cell, so one gesture
means one thing across the suite (`features/ambre-spec-trame-cell-editing.md`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The editor is the shared core, wrapped | a Toile-specific editor | the buffer, the caret, the selection model and the composition queue are the same problem in every application, so a second implementation is a second set of input bugs |
| The editor holds the body until it closes | writing each keystroke through the document | a keystroke that waits for a round trip is visible as lag, and one write per keystroke makes one sentence a hundred undo items |
| The editor and the renderer share the style helpers | seeding the editor from the stored style directly | any divergence is visible as a jump at the moment the user stops typing, which is the least forgiving moment |
| A note's body tracks the card unless overridden | a fixed size, with the user resizing the text | a note is read at whatever zoom it sits at, so a fixed size makes a large note mostly empty. An explicit size still wins, so the control is there when it is wanted |
| A note's ink is fixed, not its fill | using the fill for the text | the fill is the card, so drawing the body in it makes every note blank |
| Placing an element opens its editor | leaving the tool armed | a user who placed a note is about to type in it, and with the tool still armed their first keystroke places a second note |
| An unchanged body is not a write | committing unconditionally | leaving an editor is not an edit, and the write broadcasts a change and consumes an undo item for nothing |
| A look is a mark on the letters | a list of runs in the style | two peers who format one text at once would race for the whole list, and a letter typed beside a run would move it |
| A click on an element that is already selected edits it | the double-click as the only entry | the second click on a note is always meant for its body, so requiring a double-click there costs a gesture for nothing, and a drag still moves it |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A peer's edit still in flight at the close.** The echo merges the body the viewport shows. An edit
  Logic has applied but whose viewport has not reached the view yet is missing from the echo. It was
  never on screen, so nothing leaves it (`TOILE-UI-382` holds), and it appears with that viewport.
* **A long clash duplicates text.** Past 256 edit steps, each side is one run. Two such runs that
  overlap keep both, with the base text they share written twice. A person must then delete one copy.
* **A body has no wrap width of its own.** The editor wraps to the element's width, so narrowing a note
  reflows its body and nothing bounds the result: text can overflow the card.
