# AMBRE -- FEATURE: INLINE AND PARAGRAPH STYLES

**Type:** Vertical (feature)

> Bold, italic, colour, size, links: formatting applied to a range of text, and the paragraph
> settings underneath it. What a character finally looks like is decided at read time. It reads
> the mark on it, the paragraph it sits in, and the defaults of the document.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-007` | `INV` | An inline mark MUST expand or not expand at its boundaries according to the registry alone (`ambre-spec-prose-schema.md section 3`), never according to the applying feature. | this spec section 3; `PROSE-007` | `ambre_prose::logic::marks::tests::typing_at_a_span_edge_follows_the_registry`; `ambre_prose::logic::document::mark::tests::a_formatting_mark_swallows_an_insertion_at_its_edge`; `ambre_prose::logic::document::mark::tests::an_anchor_mark_never_swallows_an_insertion`; structural -- `ambre_prose::logic::document::mark::expand_type_for` is the one reader of the key, and no handler of `ambre_prose::logic::marks` states a policy; `ambre_app::shell::prose_entries::a_letter_typed_at_the_end_of_a_mark_follows_the_registry` | none | verified |
| `PROSE-FEAT-311` | `INV` | The value of a property MUST be taken from the first level that carries it, in the order inline mark, block type, document default. | this spec section 3 | `ambre_prose::logic::document::style::tests::a_mark_wins_over_the_block_which_wins_over_the_defaults` | none | verified |
| `PROSE-FEAT-020` | `INV` | A named paragraph style MUST sit between the inline mark and the block type: a property it carries MUST win over the block type and lose to the inline mark. | this spec section 3 | `ambre_prose::logic::document::sheet::tests::a_named_paragraph_style_sits_between_the_inline_mark_and_the_block_type` -- a body and a heading take the size of their style, and an inline size wins over it; `ambre_prose::logic::shown::tests::a_paragraph_reads_the_colour_and_the_line_of_its_style` -- a colour and an underline are drawn on the text, and a colour of the text wins | none | verified |
| `PROSE-FEAT-362` | `INV` | A character style MUST sit between the inline mark and the paragraph style: a property it carries MUST win over the paragraph style and lose to the inline mark. | this spec section 3; `PROSE-FEAT-020` | `ambre_prose::logic::document::sheet::tests::a_character_style_sits_between_the_inline_mark_and_the_paragraph_style` | none | verified |
| `PROSE-FEAT-363` | `INV` | A character MUST hold one character style at most. | this spec section 3; `ambre-spec-prose-schema.md section 3` | `ambre_prose::logic::document::sheet::tests::a_character_holds_one_character_style_and_typing_at_its_edge_continues_it` -- a second style over part of a run replaces the first there alone | none | verified |
| `PROSE-FEAT-544` | `INV` | Bold, italic, underline and strike-through MUST each come from the nearest level that turns it on or off: the text, its character style, its paragraph style, then its block. | this spec section 3, on and off; `PROSE-FEAT-020`; `ambre-spec-prose-schema.md section 3` | `ambre_prose::logic::shown::tests::bold_off_in_a_heading_sets_the_regular_weight`; `::bold_off_in_a_paragraph_leaves_no_mark`; `::the_nearest_weight_wins`; `::a_style_holds_one_weight`; `::a_text_turns_off_what_its_style_gives` -- italic and the two lines, in a quote; `::a_style_turns_off_what_it_would_take`; `::two_members_take_a_look_off_and_give_it_back_at_once`; `ambre_prose::ui::style_list::tests::a_control_of_the_edit_view_writes_into_its_style`; `ambre_app::shell::prose_look::bold_pressed_in_a_heading_takes_its_bold_off` -- wasm tier, from Ctrl+B and from the button; `::italic_pressed_in_a_quote_takes_its_italic_off` -- wasm tier, the other three, from their keys and their buttons | none | verified |
| `PROSE-FEAT-364` | `INV` | A character typed at the edge of a character style MUST take that style. | this spec section 3; `PROSE-FEAT-007` | `ambre_prose::logic::document::sheet::tests::a_character_holds_one_character_style_and_typing_at_its_edge_continues_it` -- the registry expands the key, and a character typed at the end takes it | none | verified |
| `PROSE-FEAT-365` | `INV` | The resolution of a named style MUST stop at a style it already read, or once it read 16 styles up its parents. | this spec section 3 | `ambre_prose::logic::document::sheet::tests::the_walk_up_the_parents_stops_at_a_cycle_and_at_the_bound`; `::a_field_comes_from_the_nearest_style_that_sets_it` -- each field from the nearest style that sets it | none | verified |
| `PROSE-FEAT-366` | `INV` | A block whose style the store does not hold MUST resolve as its block type. | this spec section 3 | `ambre_prose::logic::document::sheet::tests::a_style_the_store_does_not_hold_resolves_as_the_block_type` | none | verified |
| `PROSE-FEAT-361` | `INV` | A stored style that names a built-in MUST take its place: a property it carries MUST win over the built-in settings of that name. | this spec section 3; `ambre-spec-prose-schema.md`, `PROSE-093` | `ambre_prose::logic::document::sheet::tests::a_style_takes_the_place_of_the_built_in_it_names` -- the heading-1 name resolves to the style that names it, a built-in name is refused as a key and a stored one reads absent | none | verified |
| `PROSE-FEAT-360` | `CONC` | Two peers setting two fields of one named style MUST both keep their field. | this spec section 3; `PROSE-FEAT-176` | `ambre_prose::logic::document::sheet::tests::two_peers_setting_two_fields_of_one_style_keep_both` -- a paragraph field and a mark each side, after both merges | none | verified |
| `PROSE-FEAT-367` | `INV` | A change of a stored style MUST lay out again each paragraph that names it, whichever peer wrote the change. | this spec section 3; `ambre-spec-budgets.md section 1` | `ambre_prose::logic::selection::tests::a_change_of_a_stored_style_lays_its_paragraphs_out_again` -- space added after the style moves the next paragraph down by as much; ci-gate -- `just instructions`, the `style_pick` ceiling holds the layout after a pick | none | verified |
| `PROSE-FEAT-177` | `INV` | The cascade MUST terminate: a property no level carries MUST resolve to a decided absence, and a reader of the resolved style MUST NOT look further up. | this spec section 3 | `ambre_prose::logic::document::style::tests::a_property_no_level_carries_resolves_to_a_decided_absence`; type-level -- every field of `ambre_prose::logic::document::style::ResolvedStyle` is a decided value, and none of them is a "look further up" | none | verified |
| `PROSE-FEAT-173` | `INV` | Superscript and subscript MUST both be storable on one range: writing either one MUST NOT clear the other. | this spec section 3 | `ambre_prose::logic::convergence_tests::two_peers_raising_and_lowering_one_word_resolve_one_style` | none | verified |
| `PROSE-FEAT-174` | `INV` | Where both are stored on one range, the resolved style MUST be the raised one, by a priority fixed in the reader and not by which mark was written last. | this spec section 3 | `ambre_prose::logic::document::style::tests::raised_beats_lowered_by_a_fixed_priority` | none | verified |
| `PROSE-FEAT-021` | `CONC` | Two peers holding both marks MUST resolve one style, whichever order the two marks arrived in. | this spec section 3 | `ambre_prose::logic::convergence_tests::two_peers_raising_and_lowering_one_word_resolve_one_style` | none | verified |
| `PROSE-FEAT-008` | `CONC` | Two concurrent applications of the same mark to overlapping ranges MUST converge without producing a torn or duplicated span. | this spec section 2 | `ambre_prose::logic::convergence_tests::two_peers_bolding_overlapping_ranges_keep_one_run` | none | verified |
| `PROSE-FEAT-184` | `CONC` | Two peers writing two values of one mark key over one range MUST converge on one of the two, and both MUST resolve that same one. | this spec section 5 | `ambre_prose::logic::convergence_tests::two_peers_setting_two_sizes_resolve_the_same_one` | none | verified |
| `PROSE-FEAT-337` | `CONC` | Two peers writing value marks over overlapping selections, or one writing while the other types inside the selection, MUST converge on the same text and the same runs. | this spec section 2; `PROSE-FEAT-184` | `ambre_prose::logic::convergence_tests::two_peers_setting_two_fonts_over_overlapping_selections_converge`; `ambre_prose::logic::convergence_tests::a_font_over_a_selection_and_typing_inside_it_converge` | none | verified |
| `PROSE-FEAT-338` | `CONC` | Two peers changing the paragraph style, the paragraph properties or the default fonts over one selection MUST converge, and a property one peer alone set MUST survive. | this spec section 2; `PROSE-FEAT-176` | `ambre_prose::logic::convergence_tests::two_peers_making_one_selection_a_heading_and_a_list_converge` -- one kind per block, a declared tree; `ambre_prose::logic::convergence_tests::two_peers_setting_two_paragraph_properties_of_one_selection_keep_both`; `ambre_prose::logic::convergence_tests::two_peers_setting_the_body_font_converge` | none | verified |
| `PROSE-FEAT-176` | `CONC` | Two authors setting two different properties of one paragraph MUST both keep their property: neither MUST overwrite the other's. | this spec section 3 | `ambre_prose::logic::convergence_tests::two_peers_setting_two_paragraph_properties_both_keep_theirs` | none | verified |
| `PROSE-FEAT-175` | `INV` | Two spellings of one colour MUST be stored as one: the bytes a peer writes for a colour MUST depend on the colour alone. | this spec section 3; `PROSE-008` | `ambre_prose::logic::marks::tests::a_colour_reaches_the_document_in_one_spelling`; `ambre_prose::logic::document::style::tests::two_spellings_of_one_colour_resolve_to_one_value` | none | verified |
| `PROSE-FEAT-023` | `IO` | Reading a stored colour and writing it back MUST leave the bytes unchanged. | this spec section 3; `PROSE-008` | `ambre_prose::logic::marks::tests::a_stored_colour_written_back_leaves_the_bytes_unchanged` | none | verified |
| `PROSE-FEAT-313` | `INV` | A font size MUST read as at most 1638 points, the word-processing cap: a stored, received or pasted size past it reads as 1638. | this spec section 3; `CANVAS-088`; `PROSE-FEAT-022` | `ambre_prose::logic::document::style::tests::a_stored_size_past_the_prose_cap_reads_as_the_cap` -- a mark of a million points, and a typed 1639 refused; `ambre_prose::logic::document::tests::a_default_size_past_the_cap_reads_as_the_cap` -- the document default; `ambre_prose::logic::clipboard::tests::a_crafted_payload_writes_only_the_marks_a_typed_mark_may` -- an own-bytes paste; `ambre_prose::logic::clipboard::html_paste::colours_and_sizes_land_canonical` -- an HTML paste | none | verified |
| `PROSE-FEAT-309` | `OBS` | A paragraph's first line MUST start at its first-line indent, counted from its left indent, and every later line at the left indent. | this spec section 3 | `ambre_prose::logic::layout::run::tests::the_first_line_starts_at_its_indent` | none | verified |
| `PROSE-FEAT-310` | `OBS` | A negative first-line indent MUST start the first line that far left of the left indent. | this spec section 3 | `ambre_prose::logic::layout::run::tests::a_hanging_first_line_starts_left_of_the_others` -- the first line starts left and breaks over the room it gains | none | verified |
| `PROSE-FEAT-368` | `OBS` | A run in a face that stands in for a narrower-drawn family MUST be set out after each character by that face's tracking, in proportion to the run's size, so a line is as long as the family drew it. | this spec section 3 | `ambre_prose::logic::layout::run::tests::garamond_is_set_to_the_width_of_the_source_face` -- the oracle is the face's advance table, and the tracking itself is read off Word's lines, not off Garamond's own table | none | verified |
| `PROSE-FEAT-370` | `OBS` | An empty paragraph with a first-line indent MUST stand as high as it does without the indent. | this spec section 3 | `ambre_prose::logic::layout::run::tests::an_empty_paragraph_with_a_first_line_indent_keeps_its_line` | none | verified |
| `PROSE-FEAT-371` | `OBS` | A justified line MUST keep a word that stands past its end when a quarter of the width of its spaces takes the overflow back and the overflow is at most a third of the word plus a twelfth of the size of its text; a piece of a word that follows a hyphen MUST stand past by a third of itself at most. Each span of the line MUST count once, whatever its colour. The last line of the paragraph, and a line that ends in a line break, MUST show its spaces whole. A line aligned otherwise MUST set its spaces as they are. | this spec section 3 | `ambre_prose::logic::layout::measure::tests::a_justified_line_tightens_its_spaces_to_hold_a_word_as_word_does`; `::the_last_line_of_a_justified_paragraph_keeps_its_spaces_whole`; `::a_coloured_span_leaves_a_justified_line_where_it_breaks`; `::a_piece_after_a_hyphen_stands_past_the_end_by_a_third_of_itself_at_most` | none | verified |
| `PROSE-FEAT-372` | `OBS` | A run MUST be set with no pair of its letters kerned, as Word sets a run that asks for no kerning, its default. | this spec section 3 | `ambre_prose::logic::layout::measure::tests::a_kerned_pair_is_set_at_the_sum_of_its_advances` | none | verified |
| `PROSE-FEAT-466` | `CONC` | A source that a peer deletes after the take MUST still give its format, and a style deleted since MUST be named by no target. | this spec section 3, the copy of a format | `ambre_prose::logic::format_copy::tests::a_source_a_peer_deletes_still_gives_its_format` -- two peers, the same marks on both; `ambre_prose::logic::format_copy::tests::a_style_deleted_after_the_take_is_not_named` | none | verified |
| `PROSE-FEAT-524` | `OBS` | Text entered with marks held MUST be drawn with them before the document answers. | this spec section 3, the marks held; `PROSE-UI-002` | `ambre_prose::ui::input_tests::held::the_letter_is_drawn_bold_at_once` -- the text of an input method, then the letters | none | verified |
| `PROSE-FEAT-525` | `INV` | The text and the marks held for it MUST be one undo item. | this spec section 3, the marks held | `ambre_prose::ui::input_tests::held::an_undo_takes_the_letters_with_their_mark` | none | verified |

### 1.2 Apply a mark to a range

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-178` | `POST` | The mark MUST cover the given range and no character outside it. | this spec section 3 | `ambre_prose::logic::marks::tests::a_mark_covers_the_range_and_no_character_outside_it` | none | verified |
| `PROSE-FEAT-290` | `POST` | The value stored MUST be the canonical form of the value supplied. | this spec section 3 | `ambre_prose::logic::marks::tests::a_colour_reaches_the_document_in_one_spelling`; `ambre_prose::logic::marks::tests::a_size_reaches_the_document_in_its_canonical_spelling` | none | verified |
| `PROSE-FEAT-022` | `FAIL` | A mark value that fails the grammar of its key MUST be refused before the document is written, and MUST be reported to the author. | this spec section 3 | `ambre_prose::logic::marks::tests::a_value_the_grammar_refuses_never_reaches_the_document` | none | verified |
| `PROSE-FEAT-298` | `FAIL` | Applying a mark MUST be refused under an anchor key: a comment, a suggestion, a footnote, a cross reference or a header field. | this spec section 3; `ambre-spec-prose-schema.md section 3` | `ambre_prose::logic::marks::tests::a_style_command_never_writes_an_anchor_it_does_not_own` | none | verified |
| `PROSE-FEAT-179` | `FRAME` | Applying a mark MUST NOT change the text of the block, any other key of the registry over that range but the other mark of its pair (`PROSE-FEAT-544`), or the block's paragraph settings. | this spec section 3 | `ambre_prose::logic::marks::tests::applying_a_mark_leaves_the_text_and_the_other_keys_alone` | none | verified |

### 1.3 Remove a mark from a range

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-180` | `POST` | After removal the named key MUST cover no character of the range. | this spec section 3 | `ambre_prose::logic::marks::tests::removing_one_key_clears_the_range_and_keeps_the_rest` | none | verified |
| `PROSE-FEAT-287` | `POST` | After removal the named key MUST still cover every character outside the range that it covered before. | this spec section 3 | `ambre_prose::logic::marks::tests::removing_one_key_clears_the_range_and_keeps_the_rest` | none | verified |
| `PROSE-FEAT-181` | `FRAME` | Removing one key MUST NOT change the text of the block, or any other key of the registry over that range but the other mark of its pair (`PROSE-FEAT-544`). | this spec section 3 | `ambre_prose::logic::marks::tests::removing_one_key_clears_the_range_and_keeps_the_rest` | none | verified |
| `PROSE-FEAT-299` | `FAIL` | Removing a mark MUST be refused under an anchor key: only the command that owns the anchor takes it off. | this spec section 3; `ambre-spec-prose-schema.md section 3` | `ambre_prose::logic::marks::tests::a_style_command_never_removes_an_anchor_it_does_not_own` | none | verified |

### 1.4 Clear the formatting of a range

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-024` | `POST` | Clearing MUST remove every presentation mark and the link over the range. | this spec section 3 | `ambre_prose::logic::marks::tests::clearing_strips_the_formatting_and_spares_the_anchors` | none | verified |
| `PROSE-FEAT-288` | `POST` | Clearing MUST leave the range's text as it was. | this spec section 3 | `ambre_prose::logic::marks::tests::clearing_strips_the_formatting_and_spares_the_anchors` | none | verified |
| `PROSE-FEAT-182` | `FRAME` | Clearing MUST NOT touch a comment, a suggestion, a footnote, a cross reference or a dynamic field over the range: each carries an identity a formatting reset MUST NOT destroy. | this spec section 3 | `ambre_prose::logic::marks::tests::clearing_strips_the_formatting_and_spares_the_anchors` -- the comment survives the reset; `ambre_prose::logic::marks::tests::clearing_the_formatting_leaves_an_anchor_in_place` | none | verified |

### 1.5 Set a paragraph's settings

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-025` | `POST` | Setting a paragraph's settings MUST write only the properties whose value differs from what is stored. | this spec section 3 | `ambre_prose::logic::marks::tests::setting_a_paragraph_writes_only_what_differs` | none | verified |
| `PROSE-FEAT-183` | `FRAME` | Setting a paragraph's settings MUST NOT change the block's text, the inline marks on it, or the settings of any other block. | this spec section 3 | `ambre_prose::logic::marks::tests::setting_a_paragraph_writes_only_what_differs` | none | verified |

### 1.6 Copy a format onto another text

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-461` | `POST` | Laying a format MUST write the marks, the size, the font, the colour and the highlight the source shows over the selection, take off each one it lacks, and be one undo item. | this spec section 3, the copy of a format; `PROSE-UI-192` | `ambre_prose::logic::format_copy::tests::a_lay_writes_the_look_of_the_source_and_is_one_undo_item`; `ambre_prose::logic::format_copy::tests::a_format_is_laid_as_often_as_asked`; `ambre_prose::logic::format_copy::tests::the_panel_reads_the_format_a_lay_wrote`; `ambre_app::shell::prose_entries::a_format_copied_with_its_chord_lands_on_a_second_text` | none | verified |
| `PROSE-FEAT-462` | `POST` | Taking a format MUST read the first character of the selection, or the text a caret would extend, and write nothing. | this spec section 3, the copy of a format | `ambre_prose::logic::format_copy::tests::a_mixed_source_gives_its_first_character_and_a_caret_the_text_before_it`; `ambre_prose::logic::format_copy::tests::a_lay_writes_the_look_of_the_source_and_is_one_undo_item` -- the take exports no delta | none | verified |
| `PROSE-FEAT-463` | `POST` | A source that covers a whole paragraph MUST also give its kind, its named style, its settings and its tab stops to each paragraph the target touches; a source that covers part of one MUST give none of them. | this spec section 3, the copy of a format; `PROSE-UI-189`; `PROSE-UI-398` | `ambre_prose::logic::format_copy::tests::a_whole_paragraph_gives_its_kind_its_style_and_its_settings`; `ambre_prose::logic::format_copy::tests::part_of_a_heading_gives_its_look_and_no_paragraph_kind` | none | verified |
| `PROSE-FEAT-464` | `FRAME` | Laying a format MUST NOT change the text, a link or a comment of the source or of the target. | this spec section 3, the copy of a format; `PROSE-FEAT-182` | `ambre_prose::logic::format_copy::tests::no_link_no_comment_and_no_text_travels` | none | verified |
| `PROSE-FEAT-465` | `FRAME` | Laying a format MUST NOT change a code block, and MUST write over the text of a table cell as over any text. | this spec section 3, the copy of a format | `ambre_prose::logic::format_copy::tests::a_code_block_takes_no_format_and_gives_the_code_mark`; `ambre_prose::logic::format_copy::tests::the_text_of_a_cell_takes_the_format` | none | verified |
| `PROSE-FEAT-467` | `PRE` | A lay whose paragraph kind the tree cannot hold at one target MUST be refused whole. | `PROSE-095`; `PROSE-UI-264` | `ambre_prose::logic::format_copy::tests::a_kind_one_target_cannot_hold_refuses_the_whole_lay` | none | verified |
| `PROSE-FEAT-468` | `PRE` | A lay MUST be refused while suggesting, and to a viewer; a take MUST pass. | `PROSE-FEAT-301`; `ambre-spec-architecture.md section 2` | `ambre_prose::logic::format_copy::tests::a_lay_is_refused_while_suggesting` -- the refusal, and the class the role gate reads for each step | none | verified |

### 1.7 Press a mark with no letter selected

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-522` | `POST` | Bold, italic, underline, strikethrough, inline code, superscript or subscript, pressed at a caret or over empty cells, MUST be written on the text entered next: typed, composed or pasted as plain text. | this spec section 3, the marks held; `PROSE-FEAT-007` | `ambre_prose::ui::input_tests::held::each_mark_pressed_at_a_caret_marks_the_next_letters`; `ambre_prose::ui::input_tests::held::a_mark_let_go_leaves_the_letters_plain`; `ambre_prose::ui::input_tests::held::every_way_to_enter_text_takes_the_mark`; `ambre_prose::ui::input_tests::held::a_mark_holds_in_a_cell_a_header_and_a_footnote`; `ambre_prose::ui::input_tests::held::a_letter_is_never_above_and_under_the_line`; `ambre_prose::ui::input_tests::held::a_suggested_letter_takes_the_mark`; `ambre_app::shell::prose_held::a_mark_pressed_at_a_caret_marks_what_is_typed` -- wasm tier, from the chord, the button and the palette; `ambre_app::shell::prose_held::a_mark_pressed_over_empty_cells_marks_what_is_typed` -- wasm tier | none | verified |
| `PROSE-FEAT-523` | `POST` | An undo, or a move of the caret that no change of the text makes, MUST drop the marks held. | this spec section 3, the marks held | `ambre_prose::ui::input_tests::held::a_move_of_the_caret_drops_the_marks_held`; `ambre_prose::ui::input_tests::held::a_jump_drops_the_marks_held` | none | verified |
| `PROSE-FEAT-526` | `FRAME` | A mark held MUST NOT write anything before the text. | this spec section 3, the marks held | `ambre_prose::ui::input_tests::held::each_mark_pressed_at_a_caret_marks_the_next_letters` | none | verified |

* **Budget.** the resolution of the effective style for a block, a row of
  `ambre-spec-budgets.md section 1`. It runs once per block per layout, so it is on the
  pagination path rather than beside it.
* **Boundary.** none of its own: a mark is a document write, and `ZK-001` seals every payload
  before it leaves the client.
* **Verification.** 57 `verified`. `PROSE-FEAT-311` holds the three levels of the cascade it was
  written for, and `PROSE-FEAT-020` and `PROSE-FEAT-362` the two named levels. `PROSE-FEAT-310` is
  the hanging indent. A positive first-line indent is a box ahead of the text. A negative one is a
  text indent, which sets the first line out and breaks it over the room it gains.

  `PROSE-FEAT-021`, `PROSE-FEAT-008`, `PROSE-FEAT-184` and `PROSE-FEAT-176` are the four the
  two-peer table below is written for. The first four `FRAME` rows are each held by the same test as
  their own command: it asserts on what did not move.

---

## 2. WHAT EACH USER SEES

Two peers over one sentence. The last column names the test each row rests on.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| bolds words two to five | bolds words four to seven at the same moment | one bold span over words two to seven | one continuous bold run, no seam `ambre_prose::logic::convergence_tests::two_peers_bolding_overlapping_ranges_keep_one_run` |
| makes a word superscript | makes the same word subscript | both marks, neither cleared | the word raised, on both screens `ambre_prose::logic::convergence_tests::two_peers_raising_and_lowering_one_word_resolve_one_style` |
| sets the paragraph's space before | sets the same paragraph's alignment | both settings | a centred paragraph with the new space above it `ambre_prose::logic::convergence_tests::two_peers_setting_two_paragraph_properties_both_keep_theirs` |
| sets the font size to 12 | sets the same size to 14 | one of the two | one size, the same for both `ambre_prose::logic::convergence_tests::two_peers_setting_two_sizes_resolve_the_same_one` |
| sets a font over two paragraphs | sets another font over the second half of the same range | one font per character | the same fonts on both screens | `ambre_prose::logic::convergence_tests::two_peers_setting_two_fonts_over_overlapping_selections_converge` |
| makes two paragraphs a heading | makes the same two a list at the same moment | one kind per block | the same kind on both screens | `ambre_prose::logic::convergence_tests::two_peers_making_one_selection_a_heading_and_a_list_converge` |
| clears formatting over a commented range | -- | the comment, without the bold | plain text, the comment still anchored `ambre_prose::logic::marks::tests::clearing_strips_the_formatting_and_spares_the_anchors` |
| takes the format of a paragraph, then lays it on the next | deletes the first paragraph in between | the second paragraph with the format | the same format on both screens | `ambre_prose::logic::format_copy::tests::a_source_a_peer_deletes_still_gives_its_format` |
| types at the end of a bold word | -- | the new text inside the bold span | the typing continues bold | `ambre_prose::logic::marks::tests::typing_at_a_span_edge_follows_the_registry` |
| types just after a link | -- | the new text outside the link | plain text after the link | `ambre_prose::logic::marks::tests::typing_at_a_span_edge_follows_the_registry` |

---

## 3. MODEL

**Containers.** None of its own. The mark registry, its keys, its value grammars and its expansion
column are `ambre-spec-prose-schema.md section 3`; the paragraph settings are the per-property map
declared there. This document states the rules whose cause is that format, and restates none of it.

**The cascade.** A property is looked for at four levels and taken from the first that carries it
(`PROSE-FEAT-020`):

1. the inline mark on the character;
2. the character style the `cs` mark names (`PROSE-FEAT-362`);
3. the named paragraph style, through the style identifier of the block (`PROSE-FEAT-020`);
4. the built-in settings of the block type -- a heading level, a code block;
5. the document defaults.

A paragraph field the block sets itself wins over its named style. A block with no identifier
reads the built-in of its type, so a stored style that names that built-in reaches it
(`PROSE-FEAT-361`). A style reads each field from the nearest style up its `based_on` parents
that sets it. The walk reads 16 styles at most and stops at a style it met already
(`PROSE-FEAT-365`). An identifier no style holds resolves as the block type (`PROSE-FEAT-366`).

**The style store.** Each entry of `styles` keeps one key per field
(`ambre-spec-prose-schema.md section 3`), so two peers that set two fields of one style keep both
(`PROSE-FEAT-360`). The cascade reads the store once per layout, with the document defaults, so a
change of a style lays the document out again. A character style is the value of the `cs` mark.
The key holds one value, so a character holds one character style (`PROSE-FEAT-363`). The
registry expands the key to a character typed at its edge (`PROSE-FEAT-364`).

```rust
/// The result of the cascade for one run of text. Every field is a decided value: a caller
/// draws from it and never looks further up (`PROSE-FEAT-020`, `PROSE-FEAT-177`).
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedStyle {
    pub bold:          Weight,         // Regular | Bold
    pub italic:        Slant,          // Upright | Italic
    pub underline:     Underline,      // Plain | Underlined
    pub strikethrough: Strikethrough,  // Plain | Struck
    /// Raised, lowered or neither, never both (`PROSE-FEAT-174`).
    pub script:        Script,         // Baseline | Raised | Lowered
    pub code_inline:   InlineCode,     // Prose | Code
    pub color:         Option<Rgba>,
    pub background:    Option<Rgba>,
    pub font_size:     FontSize,
    pub font_family:   Option<FontFamily>,
    pub link:          Option<LinkUrl>,
}
```

**Raised and lowered text.** Superscript and subscript are two independent marks, and neither
write clears the other, so no write ordering is needed (`PROSE-FEAT-173`). Resolution applies a
fixed priority -- raised wins -- at read time (`PROSE-FEAT-174`). Because the priority is fixed
rather than a tie-break on arrival order, both peers resolve the same style from the same document
(`PROSE-FEAT-021`).

**On and off.** A heading is bold with no mark, so bold off there needs a mark of its own: `rg`, the
regular weight. Italic, underline and strike-through each have one too: `ni`, `nu` and `ns`. The two
marks of a pair name one property, and the nearest level that names one wins (`PROSE-FEAT-544`).

A press on one of the four buttons writes the mark its text needs against its styles, or none. A style
entry holds one mark of each pair at most. Where a merge leaves both on one text, on wins.

**The paragraph's settings:**

```rust
/// `None` leaves the property alone, never clears it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParagraphStyle {
    pub align:          Option<Align>,
    pub indent_first:   Option<PrintLength<Pt>>,
    pub indent_left:    Option<PrintLength<Pt>>,
    pub indent_right:   Option<PrintLength<Pt>>,
    pub space_before:   Option<PrintLength<Pt>>,
    pub space_after:    Option<PrintLength<Pt>>,
    pub line_height:    Option<LineHeight>,
    /// Read by pagination: a block that must not be split, and one that must not be
    /// parted from the next (`features/ambre-spec-prose-pagination.md`).
    /// Each one a flag of `define_flag!`, which the store writes as a `bool`.
    pub keep_together:  Option<KeepTogether>,   // Splittable, Together
    pub keep_with_next: Option<KeepWithNext>,   // Free, WithNext
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align { Left = 0, Center = 1, Right = 2, Justify = 3 }

/// The mode decides the unit of its number, so each mode carries its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineHeight { Multiple(LineSpacingMultiple), Exact(PrintLength<Pt>), AtLeast(PrintLength<Pt>) }
```

A justified line breaks as Word 2013 and later break it (`PROSE-FEAT-371`). A word that stands
past the end stays on the line when two bounds hold. A quarter of the width of the spaces takes it
back. It stands past by no more than a third of itself and a twelfth of the size. Past a
hyphen, the piece may stand past by a third of itself.

The figures come from 3,100 paragraphs of a
Word file in Times New Roman, set against the PDF Word printed of it. No pair of letters is
kerned, as Word sets a run by default (`PROSE-FEAT-372`).

The space is the one of the paragraph's
face, at the size of each span. The justification then widens the spaces again to fill the line.
The last line, and a line that ends in a line break, are not stretched. They are shaped again with
their spaces whole, unless that would break the paragraph elsewhere. A Word file in Times New
Roman paginates as in Word only under this rule. Without it, its justified lines carry a word over
every few paragraphs.

The command carries every property, each optional; the handler compares what it names against
what is stored and writes only the keys that differ (`PROSE-FEAT-025`). The command stays coarse
and the storage stays granular, which is what lets two authors change two properties of one
paragraph at once (`PROSE-FEAT-176`).

**The four commands** (`ambre_prose::message`, declared in `features/ambre-spec-prose-engine.md section 3`):

| Shape | Carries |
|---|---|
| `FormatSelection { anchor, focus, key, action }` | one key of the format bar, applied or removed over the selection. It takes no value (`PROSE-FEAT-178`, `PROSE-FEAT-180`) |
| `MarkSelection { anchor, focus, key, value }` | one key that takes a value, and its value checked by the grammar (`PROSE-FEAT-178`). `None` removes it (`PROSE-FEAT-180`) |
| `SetParagraphStyle { block_id, style }` | the whole set, diffed by the handler (`PROSE-FEAT-025`) |
| `CopyFormat { anchor, focus, step }` | the selection a format is taken from, or laid on (`PROSE-FEAT-461`) |

**Validating a value.** The value travels as a string, and each key has its own grammar. The
grammar is checked before the document is touched. A malformed value is refused whole and reported,
so no unparseable value ever reaches the format (`PROSE-FEAT-022`).

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkValueError {
    /// A colour that is neither six nor eight hexadecimal digits behind a hash.
    BadColor(String),
    /// A size that is not finite, or outside one to 1 638 points.
    BadFontSize(String),
    /// A value supplied for a key that takes none, or missing for a key that requires one.
    ArityMismatch { key: MarkKey },
    /// A key the registry does not declare.
    UnknownKey(MarkKey),
}

/// Parse a colour into red, green, blue and alpha packed in that order. The six-digit form
/// is opaque, so the two spellings of one opaque colour parse to one value (`PROSE-FEAT-175`)
/// and a round trip of the stored bytes is stable (`PROSE-FEAT-023`).
pub fn parse_color(raw: &str) -> Result<Rgba, MarkValueError>;
/// Parse a size in points. The ceiling is the one the office formats round-trip.
pub fn parse_font_size(raw: &str) -> Result<FontSize, MarkValueError>;
```

The refusal has to reach the author, and the event that carries it is not declared: see section 6.

**What clearing removes.** Clearing formatting removes the eleven presentation marks and the link.
It removes no comment, suggestion, footnote or cross reference, and no dynamic field. Each of those
carries an identity or a binding that a formatting reset must not destroy (`PROSE-FEAT-182`).
Removing one of them is its own command.

**The copy of a format.** One command carries two steps: a take, then a lay. The take reads values
on the Logic thread, never a place in the document (`PROSE-FEAT-466`). They stay in the session,
and no peer sees them.

The take reads the look: what the character shows, not only the marks it carries. Part of a
heading therefore gives its size, its font and its weight to body text (`PROSE-FEAT-463`). The lay
writes only what the target does not already show. So the text of a heading copied whole follows a
later edit of its style. A mark turns a value on, and none turns off an italic, an underline or a
bold that the style of the target gives.

A selection of a whole paragraph gives its paragraph half too, as the paragraph mark does in Word.
A to-do item arrives not ticked. The drop cap and the level of a list item stay with the source.
The first belongs to one paragraph, and the second to a place in a list. A suggestion never
travels, since it is no formatting key of the registry.

**The marks held.** A mark pressed at a caret has no letter to cover, so the view holds it. The
command that carries the next text carries the marks too, and the engine writes both in one commit.
The letters after that one follow the registry (`PROSE-FEAT-007`).

A second press before any letter lets the mark go. Backspace, Delete and Enter keep it, as Word
does. The hold stays in the view: no peer sees it, and the document stores nothing new.

**The marks held, in code:** `crates/ambre-prose/src/ui/held.rs`.

**The copy, in code:** `crates/ambre-prose/src/logic/format_copy.rs`.

**Code:** `crates/ambre-prose/src/logic/document/style.rs` for the cascade,
`crates/ambre-prose/src/logic/document/mark.rs` for the registry,
`crates/ambre-prose/src/message/mark.rs` for the value grammars, and
`crates/ambre-prose/src/logic/marks.rs` for the write path.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the format bar, over a selection | applies or removes one mark on the selected range (`PROSE-UI-056`, `PROSE-UI-102`) |
| a mark pressed with no letter selected | holds for the text entered next (`PROSE-FEAT-522`) |
| a formatting chord | the same, from the keyboard (`PROSE-UI-056`) |
| the colour and size controls | applies the mark whose value the control produced, refused if malformed (`PROSE-UI-190`) |
| the paragraph controls: alignment, spacing, line height | writes the properties that changed (`PROSE-UI-259`) |
| the ruler handles | writes the three indents, on release (`features/ambre-spec-prose-ruler.md`) (`PROSE-UI-063`) |
| copying a format, then a second selection | writes the format of the first text over the second (`PROSE-FEAT-461`) |
| clearing formatting | strips presentation, keeps annotations (`PROSE-UI-191`, `PROSE-UI-254`) |
| typing at a span boundary | continues the span, or does not, per the registry (`PROSE-FEAT-007`) |

Which control sits where, and what the format bar shows for the current selection, is chrome
(`features/ambre-spec-prose-toolbar.md`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The effective style is resolved at read time | storing the resolved values on the text | it turns editing a style into rewriting every character it covers: a second copy of every level above, wrong the moment a paragraph style or a document default changes. Resolved on read, a change to a style is visible everywhere it applies with no walk over the document |
| Expansion is a property of the mark key, not of the caller | letting each feature decide | it is how a link grows by a word when text is pasted after it. Whether typing at the edge of a span continues it is the same question for the keyboard, a paste and an import, and one answer per caller means the user meets all of them |
| Raised beats lowered by a fixed priority | clearing one mark when the other is written | it makes the outcome depend on the order two concurrent writes happened to arrive in, so two peers seeing the same document pick different winners. Both marks can legally coexist, and a fixed priority is decided by the reader rather than by the network |
| A value is validated before the document is written | validating at read time | it puts the error in the reader and keeps the bad value forever. The format has no type per key -- every value is a string -- so the command handler is the only place a bad value can be stopped; past it, the value is in the history of every peer |
| A colour has one canonical spelling | accepting any spelling as written | it makes `#3366cc` and `#3366ccff` two racing values, and last-writer-wins then arbitrates between two spellings of one colour while the document flickers between them. Canonical, the eight-digit form carries alpha and the shorter one wins whenever alpha is full |
| Paragraph settings are stored per property | one opaque settings value per paragraph | it loses the half that did not conflict. Two authors changing the alignment and the spacing of one paragraph is an ordinary collision, and per-key storage merges it automatically, leaving only same-property collisions to arbitrate |
| A take reads values into the session | keeping the place of the source, and reading it at the lay | a peer that edits or deletes the source between the two gestures would change what the lay writes, or leave it with nothing |
| The view holds a mark pressed at a caret | writing it on an empty range | the document stores no mark over no character, so the press would be lost, or a new kind of stored data would travel to every peer for a letter nobody typed yet |
| Clearing formatting spares annotations | clearing every mark on the range | it deletes comments nobody asked to delete. A comment, a suggestion and a footnote are content and carry an identity a second store points at, so a formatting reset -- a gesture users reach for often -- would break that link silently |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A refusal travels, and nothing shows it.** `PROSE-FEAT-022` requires the author to be told.
  The engine names the command and the reason (`PROSE-105`, `PROSE-106`), and a malformed mark
  value is one of the reasons it states. What is missing is the view: nothing rules where a
  refusal appears or how long it stays.
* **Nothing says which side of the registry a new key falls on.** Clearing removes the
  presentation marks and the link, and spares the annotations. The split is a sentence of
  section 3 rather than a column of the registry. A key added to
  `ambre-spec-prose-schema.md section 3` falls on neither side until someone edits this document.
* **The font family is resolved against what the device loaded**, and pagination depends on the
  result (`features/ambre-spec-prose-pagination.md`). No rule says what an unknown family name
  resolves to for the reader who does not have it, only that measurement may then differ.
* **No user writes the style store yet.** The import of a Word file fills it
  (`ambre-spec-prose-import-export.md`, `PROSE-IO-136`). No command creates, edits or deletes a
  style: `features/ambre-spec-prose-style-management.md` rules each of
  them. An OpenDocument text brings none of its styles: its reader keeps them on the model of
  Word, and maps none.
* **Nothing rules on a link's target.** The link mark carries a string, and no rule constrains the
  scheme, the length or what happens on an empty one. Opening it is a click rule
  (`PROSE-UI-070`, `PROSE-UI-071`, `features/ambre-spec-prose-selection.md`), and the shared
  open-URL affordance is Foundations'.
