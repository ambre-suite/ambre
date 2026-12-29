# AMBRE -- FEATURE: IMAGES

**Type:** Vertical (feature)

> A picture in the document. The document holds the picture's address and its display size. The
> pixels travel apart, through the shared media flow, and the server that stores them never sees
> them.

The transfer and the encryption are Foundation's (`ambre-spec-message-bus.md`), and
this document restates neither. It owns the block, the resolution of an address into pixels, the
cache that holds them and what an export does when they are missing.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-205` | `INV` | The document MUST hold a picture as an address, never as its pixels. | this spec section 3 | `ambre_prose::logic::pictures::tests::inserting_writes_one_picture_block_with_its_address_and_size` -- the block holds the address, and the document grows by under 2 000 bytes for a picture of 80 000 bytes of samples | none | verified |
| `PROSE-FEAT-206` | `INV` | The address of a picture MUST be the address the media flow gives its plaintext, so two copies of one picture in one document resolve to one address. | this spec section 3; `SYNC-050` | `ambre_prose::logic::picture_interop_tests::an_import_lands_once_every_picture_is_stored` -- two copies of one picture take one upload and land under one address | none | verified |
| `PROSE-FEAT-052` | `INV` | A picture MUST be a child of the document root: neither a table cell nor a list item MAY hold one. | this spec section 3; `ambre-spec-prose-schema.md section 4` | `ambre_prose::logic::pictures::tests::an_insertion_under_a_cell_or_a_list_item_is_refused_and_named` -- an insert under a cell and under a list item each write nothing | none | verified |
| `PROSE-FEAT-054` | `INV` | The decoded pictures MUST be held under a cap measured in decoded bytes, not in entries. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_prose::logic::document::picture::tests::the_cap_counts_decoded_bytes_not_entries` | none | verified |
| `PROSE-FEAT-207` | `INV` | A picture's resolution state MUST NOT be written into the document: it is a fact of the session alone. | this spec section 3 | `ambre_prose::logic::tests::the_picture_cache_and_the_history_never_enter_the_document`; `ambre_prose::logic::pictures::tests::a_failed_download_writes_nothing_and_is_not_asked_again` -- a picture decoded and a picture failed leave the snapshot as it was | none | verified |
| `PROSE-FEAT-057` | `INV` | A picture that is absent, undecryptable or undecodable MUST NOT be fetched again without a reader's gesture. | this spec section 3 | `ambre_prose::logic::document::picture::tests::a_failed_picture_is_not_asked_again_by_a_paint`; `ambre_prose::logic::pictures::tests::a_failed_download_writes_nothing_and_is_not_asked_again` -- a later layout asks nothing for the failed address | none | verified |
| `PROSE-FEAT-208` | `CONC` | Two peers resizing one picture at the same moment MUST converge on one display size, and both MUST hold that one. | this spec section 3 | `ambre_prose::logic::pictures::tests::two_peers_resizing_one_picture_converge` -- the two clocks differ, and both peers hold one of the two sizes whole | none | verified |
| `PROSE-FEAT-209` | `IO` | An alignment MUST come back from a round trip as it was written. | this spec section 3 | `ambre_prose::logic::pictures::tests::every_alignment_survives_a_round_trip` -- each of the four through the document's bytes | none | verified |
| `PROSE-FEAT-317` | `OBS` | A picture wider than the text MUST be drawn at the text's width, its ratio kept. | this spec section 3 | `ambre_prose::logic::document::picture::tests::a_picture_wider_than_the_column_is_scaled_to_it`; `ambre_prose::ui::paint::tests::a_picture_wider_than_the_text_is_drawn_at_its_width` | none | verified |
| `PROSE-UI-599` | `OBS` | A picture dragged over the page MUST show a line at the gap between two blocks nearest to the pointer. | this spec section 4; `PROSE-FEAT-211` | `ambre_prose::ui::file_drag::tests::a_dragged_picture_takes_the_nearest_gap_between_two_blocks`; `::a_picture_over_a_nested_item_lands_after_the_whole_item`; `::the_line_crosses_the_text_at_the_gap`; `ambre_app::shell::prose_file_drop::tests::pictures_dropped_on_the_page_land_under_the_pointer` -- wasm tier, from the drag events of the page | none | verified |
| `PROSE-IO-108` | `IO` | A picture MUST come back from a Word and an OpenDocument export with its bytes, its alternative text, its size and its alignment. | this spec section 3; `features/ambre-spec-prose-import-export.md section 3` | `ambre_prose::logic::picture_interop_tests::a_picture_comes_back_from_a_word_and_an_opendocument_export`; `::an_alignment_comes_back_from_each_office_export_and_is_drawn` -- each of the four, drawn in place once it is back | none | verified |
| `PROSE-IO-203` | `IO` | A picture with text beside it MUST come back from a Word and an OpenDocument export before that text, on its side and at its distance. | this spec section 3; `PROSE-FEAT-537` | `ambre_prose_form::word_write::tests::a_picture_comes_back_before_the_text_beside_it`; `ambre_prose::logic::picture_interop_tests::the_text_beside_a_picture_comes_back_from_each_office_export`; `ambre_docx::roundtrip::a_written_document_reads_back_whole` -- property | none | verified |
| `PROSE-UI-046` | `OBS` | A picture that failed for good MUST paint a mark distinct from the loading placeholder. | this spec section 4 | `ambre_prose::ui::paint::tests::a_failed_picture_paints_a_mark_the_placeholder_does_not` | none | verified |
| `PROSE-UI-145` | `OBS` | A picture that failed for good MUST offer the gesture that asks for it again. | this spec section 4 | `ambre_prose::ui::input_tests::a_press_on_a_failed_picture_asks_for_it_again` -- a press on it sends the retry and moves no caret | none | verified |
| `PROSE-UI-146` | `OBS` | A picture not yet resolved MUST paint a neutral placeholder carrying its alternative text. | this spec section 4 | `ambre_prose::ui::paint::tests::a_waiting_picture_paints_a_placeholder_with_its_alternative_text` | none | verified |
| `PROSE-UI-241` | `OBS` | A press on a picture MUST select it, and a selected picture MUST wear an outline and eight handles: one on each corner and one in the middle of each side. | this spec section 4 | `ambre_prose::ui::input_tests::a_press_on_a_picture_selects_it_and_draws_its_handles` -- the eight centres, and the handles go on a key; `ambre_prose::ui::picture_handles::tests::a_press_grabs_the_corner_first_then_the_side_then_nothing`; `ambre_prose::ui::input_tests::a_picture_is_drawn_and_pressed_where_its_alignment_puts_it` -- at a zoom too | none | verified |
| `PROSE-UI-245` | `OBS` | While a handle is dragged, the page MUST draw the outline and the handles on the box the release would send. | this spec section 4 | `ambre_prose::ui::input_tests::a_corner_drag_sends_one_locked_resize_on_release_and_one_undo_takes_it_back` -- the outline of the preview before the release | none | verified |
| `PROSE-UI-492` | `OBS` | A picture MUST stand at the left edge, in the middle or at the right edge of the text, as its alignment names. | this spec section 3 | `ambre_prose::logic::document::picture::tests::a_box_stands_where_its_alignment_puts_it_in_its_column` -- narrower than the column, as wide, and wider; `ambre_prose::ui::input_tests::a_picture_is_drawn_and_pressed_where_its_alignment_puts_it` -- the box drawn, the press and the handles; `ambre_prose::ui::paint::tests::a_picture_moved_to_the_next_page_keeps_its_place_across`; `ambre_prose::ui::input_tests::a_peer_alignment_moves_the_picture_with_nothing_in_focus` | none | verified |
| `PROSE-UI-644` | `OBS` | With a picture selected, the panel MUST show its section in place of those of the text. | this spec section 4; `CHROME-208` | `ambre_app::shell::prose_picture::the_fields_of_a_picture_write_its_two_texts` -- wasm tier; `ambre_app::shell::prose_picture::a_reader_is_offered_no_field_of_a_picture` -- wasm tier, a reader reads no field | none | verified |
| `PROSE-UI-493` | `OBS` | The placeholder, the broken mark and the caption of a picture MUST follow its alignment. | this spec section 3 | `ambre_prose::ui::paint::tests::a_placeholder_a_broken_mark_and_a_caption_follow_the_alignment` | none | verified |
| `PROSE-UI-682` | `OBS` | The caption of a picture MUST be drawn at nine elevenths of the size of the text. | this spec section 3 | `ambre_prose::ui::paint::tests::a_placeholder_a_broken_mark_and_a_caption_follow_the_alignment` | none | verified |
| `PROSE-UI-496` | `OBS` | A press on the left half of a picture MUST set the caret before it, and a press on the right half after it. | this spec section 4 | `ambre_prose::ui::input_tests::a_press_on_a_picture_sets_the_caret_on_the_side_pressed` -- a picture at the left edge and one at the right | none | verified |
| `PROSE-UI-495` | `OBS` | With a picture selected, the alignment control MUST show where the picture stands. | this spec section 4 | `ambre_prose::ui::input_tests::an_alignment_command_acts_on_the_selected_picture`; `ambre_prose::tests::chrome_panel::the_alignment_control_reads_and_writes_the_selected_picture` -- wasm tier; `ambre_prose::ui::input_tests::a_peer_alignment_moves_the_picture_with_nothing_in_focus` -- the state behind the control follows a peer and an undo | none | verified |
| `PROSE-UI-498` | `OBS` | With a picture selected, the alignment control MUST NOT offer Justify. | this spec section 4 | `ambre_prose::tests::chrome_panel::the_alignment_control_reads_and_writes_the_selected_picture` -- wasm tier | none | verified |
| `PROSE-UI-497` | `OBS` | The box a drag draws MUST stand, across the page, where the release leaves the picture. | this spec section 4; `PROSE-UI-492` | `ambre_prose::ui::picture_handles::tests::a_dragged_box_stays_where_its_alignment_puts_it`; `ambre_prose::ui::input_tests::the_box_a_drag_draws_is_the_box_the_release_leaves` | none | verified |
| `PROSE-155` | `INV` | A stored display side MUST be read inside the display bound, whatever number a peer stored. | this spec section 3; `PROSE-FEAT-059`; `ambre-spec-budgets.md section 6` | `ambre_prose::logic::document::picture::tests::a_stored_picture_side_reads_inside_the_display_bound` -- a width of 1e300 reads at the bound, and a height below zero reads as zero | none | verified |
| `PROSE-FEAT-539` | `INV` | A line shortened by a picture MUST stand on the page of that picture. | this spec section 3; `PROSE-014` | `ambre_prose::logic::layout::beside::tests::a_shortened_line_stays_on_the_page_of_its_picture` -- property | none | verified |
| `PROSE-FEAT-540` | `OBS` | The caption of a picture with text beside it MUST keep to the width of that picture. | this spec section 3 | `ambre_prose::logic::layout::beside::tests::the_caption_keeps_to_the_width_of_the_picture` | none | verified |
| `PROSE-UI-745` | `OBS` | A text typed beside a picture MUST be drawn, before the document answers, where the document lays it. | this spec section 4; `PROSE-UI-134` | `ambre_prose::ui::beside_tests::the_block_under_a_picture_moves_only_when_the_text_passes_it`; `ambre_prose::ui::beside_tests::a_text_that_grows_above_moves_the_picture_and_its_text`; `ambre_prose::ui::beside_tests::the_paragraph_enter_opens_beside_a_picture_keeps_its_place` | none | verified |

### 1.2 Insert a picture

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-210` | `POST` | Inserting MUST write one picture block at the named place in the tree, holding the address and the display size the command carried. | this spec section 3 | `ambre_prose::logic::pictures::tests::inserting_writes_one_picture_block_with_its_address_and_size` | none | verified |
| `PROSE-FEAT-211` | `FAIL` | An insertion naming a parent that is not the document root MUST be refused, and MUST be reported to the author. | this spec section 3 | `ambre_prose::logic::pictures::tests::an_insertion_under_a_cell_or_a_list_item_is_refused_and_named` -- each insert answers the nesting refusal | none | verified |
| `PROSE-FEAT-212` | `FRAME` | Inserting a picture MUST NOT change the text of any block, the order of the blocks around it, or the decoded cache. | this spec section 3 | `ambre_prose::logic::pictures::tests::inserting_a_picture_changes_no_text_and_no_order` | none | verified |
| `PROSE-FEAT-316` | `POST` | Inserting from a file MUST store the bytes through the media flow before it writes anything. | this spec section 3 | `ambre_prose::logic::pictures::tests::a_picture_from_a_file_is_written_once_its_address_comes_back` -- the upload carries the file, and the document holds one block until the answer | none | verified |
| `PROSE-FEAT-324` | `POST` | The block of a picture from a file MUST be written once its address comes back, holding that address. | this spec section 3 | `ambre_prose::logic::pictures::tests::a_picture_from_a_file_is_written_once_its_address_comes_back` -- the answer writes the block, with the address, the native size and the text | none | verified |
| `PROSE-FEAT-485` | `POST` | A picture from a file with no named place MUST land after the root block that holds the caret, or after the last root block when the document has no caret. | this spec section 3; `PROSE-174` | `ambre_belt::prose::tests::a_picture_lands_after_the_paragraph_of_the_caret` -- browser tier: the caret set by a key in the second of three paragraphs, the picture by the command; `ambre_prose::ui::input_tests::caret_told::a_picture_file_lands_after_the_paragraph_pressed`; `::a_picture_file_lands_after_the_paragraph_of_the_opening`; `ambre_prose::logic::pictures::tests::a_picture_with_no_caret_lands_last` | none | verified |
| `PROSE-FEAT-318` | `FAIL` | A file the media flow did not store MUST be reported to the author, and MUST write nothing. | this spec section 3; `SYNC-076` | `ambre_prose::logic::pictures::tests::a_file_the_media_flow_did_not_store_writes_nothing_and_is_named` | none | verified |
| `PROSE-FEAT-494` | `POST` | The pictures of one drop MUST land together, in the order of the files, once every upload answered. | this spec section 3; `PROSE-FEAT-318` | `ambre_prose::logic::dropped::tests::the_pictures_of_a_drop_land_in_their_order_in_one_step` -- uploads that answer in the other order, and one undo; `::a_drop_leaves_out_the_pictures_it_cannot_take`; `::a_dropped_picture_outlives_the_block_it_was_dropped_beside` | none | verified |
| `PROSE-UI-601` | `POST` | A picture dropped on the page MUST land at the gap the line showed. | this spec section 4; `PROSE-UI-599`; `PROSE-FEAT-211` | `ambre_prose::ui::file_drag::tests::a_drop_lands_its_pictures_where_the_line_stood`; `ambre_app::shell::prose_file_drop::tests::pictures_dropped_on_the_page_land_under_the_pointer` -- wasm tier, from the drag events of the page; `ambre_belt::prose::tests::a_picture_dropped_between_two_paragraphs_lands_there` -- browser tier | none | verified |
| `PROSE-UI-600` | `FAIL` | A drop MUST change nothing and say why once, for a reader, for a file of another kind, and for two documents at once. | this spec section 4; `CHROME-700`; `PROSE-IO-193` | `ambre_app::shell::prose_file_drop::tests::a_drop_the_page_cannot_take_says_why` -- wasm tier, with a picture beside a film that still lands | none | verified |

### 1.3 Resize a picture

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-058` | `FAIL` | A resize to a width or a height of zero MUST be refused. | this spec section 3 | `ambre_prose::logic::document::picture::tests::a_zero_side_is_refused_and_a_huge_one_clamped`; `ambre_prose::logic::pictures::tests::a_resize_to_zero_is_refused_and_a_huge_one_stored_clamped` | none | verified |
| `PROSE-FEAT-059` | `POST` | A display dimension past the maximum MUST be clamped to the maximum. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_prose::logic::document::picture::tests::a_zero_side_is_refused_and_a_huge_one_clamped`; `ambre_prose::logic::pictures::tests::a_resize_to_zero_is_refused_and_a_huge_one_stored_clamped` | none | verified |
| `PROSE-FEAT-213` | `POST` | The document MUST hold the clamped value, never the value the gesture asked for. | this spec section 3 | `ambre_prose::logic::pictures::tests::a_resize_to_zero_is_refused_and_a_huge_one_stored_clamped` | none | verified |
| `PROSE-FEAT-214` | `POST` | With the aspect locked, the dimension that moved most against the stored size MUST be the one the other is derived from. | this spec section 3 | `ambre_prose::logic::document::picture::tests::a_locked_resize_follows_the_side_that_moved_most`; `ambre_prose::logic::pictures::tests::a_locked_resize_takes_the_decoded_ratio_and_touches_nothing_else` | none | verified |
| `PROSE-FEAT-215` | `POST` | The derived dimension MUST be taken from the decoded picture's own ratio, or from the stored size when nothing is decoded yet. | this spec section 3 | `ambre_prose::logic::document::picture::tests::a_locked_resize_follows_the_side_that_moved_most`; `ambre_prose::logic::pictures::tests::a_locked_resize_takes_the_decoded_ratio_and_touches_nothing_else` | none | verified |
| `PROSE-FEAT-216` | `FRAME` | A resize MUST NOT change the picture's address, its alignment, its alternative text or its caption. | this spec section 3 | `ambre_prose::logic::pictures::tests::a_locked_resize_takes_the_decoded_ratio_and_touches_nothing_else` | none | verified |

### 1.4 Align a picture

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-217` | `POST` | Aligning MUST store the alignment the command named. | this spec section 3 | `ambre_prose::logic::pictures::tests::aligning_stores_the_alignment_and_nothing_else` | none | verified |
| `PROSE-FEAT-218` | `FRAME` | Aligning MUST NOT change the picture's display size, its address, or the text around it. | this spec section 3 | `ambre_prose::logic::pictures::tests::aligning_stores_the_alignment_and_nothing_else` | none | verified |
| `PROSE-UI-494` | `POST` | With a picture selected, an alignment control MUST align that picture and no paragraph. | this spec section 4; `CHROME-455` | `ambre_prose::ui::input_tests::an_alignment_command_acts_on_the_selected_picture` -- each command, one undo for one gesture, and nothing sent for Justify or for the place it stands at; `ambre_prose::ui::input_tests::a_panel_pick_aligns_the_picture_it_was_made_on`; `ambre_prose::tests::chrome_panel::the_alignment_control_reads_and_writes_the_selected_picture` -- wasm tier | none | verified |
| `PROSE-FEAT-449` | `FAIL` | An alignment a viewer asks for MUST be dropped before it reaches the document. | this spec section 3; `ambre-spec-message-bus.md section 2`, the role gate | `ambre_logic::dispatch::tests::a_viewer_neither_aligns_nor_removes_a_picture` -- a viewer's sends no update, and an editor's sends one | none | verified |

### 1.5 Put text on a picture

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-219` | `POST` | The text such a command carries MUST be stored on the field it names, on that block alone. | this spec section 3 | `ambre_prose::logic::pictures::tests::a_text_lands_on_its_field_alone` | none | verified |
| `PROSE-UI-581` | `POST` | The Alternative text field of the panel MUST write the alternative text of the selected picture. | this spec section 4 | `ambre_app::shell::prose_picture::the_fields_of_a_picture_write_its_two_texts` -- wasm tier | none | verified |
| `PROSE-UI-642` | `POST` | The Caption field of the panel MUST write the caption of the selected picture. | this spec section 4 | `ambre_app::shell::prose_picture::the_fields_of_a_picture_write_its_two_texts` -- wasm tier | none | verified |
| `PROSE-UI-643` | `POST` | Enter in a field of a picture, or leaving it, MUST write its text once. | this spec section 4 | `ambre_app::shell::prose_picture::enter_writes_a_text_of_a_picture_and_escape_brings_it_back` -- wasm tier; `ambre_app::shell::prose_picture::the_fields_of_a_picture_write_its_two_texts` -- wasm tier, one undo per field | none | verified |
| `PROSE-UI-646` | `POST` | Escape in a field of a picture MUST bring back the text the picture has. | this spec section 4 | `ambre_app::shell::prose_picture::enter_writes_a_text_of_a_picture_and_escape_brings_it_back` -- wasm tier, nothing written | none | verified |
| `PROSE-UI-645` | `POST` | The context menu of a picture MUST reach each of its two fields and its removal. | this spec section 4; `CHROME-208` | `ambre_app::shell::prose_picture::the_menu_of_a_picture_reaches_its_texts_and_deletes_it` -- wasm tier | none | verified |
| `PROSE-UI-647` | `POST` | A secondary press on a picture or on a table of contents MUST open the menu of that block. | this spec section 4 | `ambre_app::shell::prose_picture::the_menu_of_a_picture_reaches_its_texts_and_deletes_it` -- wasm tier; `ambre_app::shell::prose_contents::a_right_press_on_a_table_of_contents_opens_its_menu` -- wasm tier | none | verified |
| `PROSE-UI-648` | `POST` | A long press on a picture or on a table of contents MUST ask for the menu of that block. | this spec section 4; `CHROME-359` | `ambre_prose::ui::input_tests::picture_keys::a_long_press_on_a_picture_asks_for_its_menu`; `ambre_prose::ui::input_tests::picture_keys::a_long_press_on_a_table_of_contents_asks_for_its_menu` | none | verified |
| `PROSE-FEAT-220` | `FRAME` | Setting the alternative text or the caption MUST NOT change the picture's address, its display size or its alignment. | this spec section 3 | `ambre_prose::logic::pictures::tests::a_text_lands_on_its_field_alone` | none | verified |

### 1.6 Ask for a failed picture again

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-221` | `POST` | Asking again MUST put the entry back to the unasked state and issue the download once more. | this spec section 3 | `ambre_prose::logic::pictures::tests::asking_again_puts_the_picture_back_and_downloads_it_once_more` | none | verified |
| `PROSE-FEAT-222` | `FRAME` | Asking again MUST NOT write to the document, and MUST NOT touch the resolution state of another address. | this spec section 3 | `ambre_prose::logic::pictures::tests::asking_again_puts_the_picture_back_and_downloads_it_once_more` | none | verified |

### 1.7 Evict a decoded picture

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-223` | `POST` | Eviction MUST take the least recently painted entries first. | this spec section 3 | `ambre_prose::logic::document::picture::tests::eviction_takes_the_least_recently_painted_and_stops_when_it_fits` | none | verified |
| `PROSE-FEAT-286` | `POST` | Eviction MUST stop as soon as the total fits the cap. | this spec section 3 | `ambre_prose::logic::document::picture::tests::eviction_takes_the_least_recently_painted_and_stops_when_it_fits` | none | verified |
| `PROSE-FEAT-224` | `POST` | Eviction MUST leave one entry standing, even when that entry alone is over the cap. | this spec section 3 | `ambre_prose::logic::document::picture::tests::one_entry_stands_even_over_the_cap` | none | verified |
| `PROSE-FEAT-055` | `FRAME` | A picture whose transfer is in flight MUST NOT be evicted. | this spec section 3 | `ambre_prose::logic::document::picture::tests::a_transfer_in_flight_is_never_evicted` | none | verified |
| `PROSE-FEAT-056` | `FRAME` | Eviction MUST NOT touch the document: the address MUST stay on the block. | this spec section 3 | `ambre_prose::logic::pictures::tests::an_eviction_writes_nothing_to_the_document` | none | verified |

### 1.8 Export a document holding pictures

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-IO-110` | `POST` | An export MUST ask the media flow once for each address the document holds. | this spec section 3 | `ambre_prose::logic::picture_interop_tests::an_export_waits_for_its_pictures_and_serves_other_commands` -- two blocks of one address ask one download | none | verified |
| `PROSE-IO-007` | `POST` | An export MUST embed the bytes the media flow answered for each picture. | this spec section 3 | `ambre_prose::logic::picture_interop_tests::a_picture_comes_back_from_a_word_and_an_opendocument_export` -- the bytes answered are the bytes embedded | none | verified |
| `PROSE-IO-008` | `POST` | A picture whose bytes did not come back MUST become a placeholder in the file and a line in the report. | this spec section 3 | `ambre_prose::logic::picture_interop_tests::a_picture_that_did_not_come_back_is_a_placeholder_and_a_report_line`; `ambre_prose::logic::print::tests::a_picture_without_its_bytes_is_a_placeholder_in_the_pdf` | none | verified |
| `PROSE-IO-040` | `POST` | An export MUST serve other commands while its pictures are fetched: the fetch MUST NOT block the Logic thread. | this spec section 3; `ARCH-030` | `ambre_prose::logic::picture_interop_tests::an_export_waits_for_its_pictures_and_serves_other_commands` -- a command typed during the wait writes | none | verified |
| `PROSE-IO-041` | `FRAME` | An export MUST NOT write to the document it reads. | this spec section 3 | `ambre_prose::logic::picture_interop_tests::an_export_waits_for_its_pictures_and_serves_other_commands` -- the snapshot is unchanged by the start and the wait | none | verified |
| `PROSE-IO-105` | `POST` | An export MUST walk the document as it stands once its pictures answered, and a picture added during the wait MUST become a placeholder. | this spec section 3 | `ambre_prose::logic::picture_interop_tests::a_picture_added_during_the_wait_is_a_placeholder` | none | verified |
| `PROSE-IO-106` | `POST` | An export MUST hold its picture bytes under the export cap, and a picture past it MUST become a placeholder and a line in the report. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_prose::logic::pictures::tests::a_picture_past_the_export_cap_is_let_go` | none | verified |
| `PROSE-IO-107` | `POST` | A PDF export MUST draw each picture whose bytes came back in the box the page gives it. | this spec section 3; `features/ambre-spec-prose-pdf-export.md section 3` | `ambre_prose::logic::print::tests::a_printed_page_draws_a_fetched_picture` -- one encoded picture drawn, its bytes the ones answered, and the written file holds an image; `ambre_prose::logic::print::tests::a_printed_picture_stands_as_it_was_taken` | none | verified |
| `PROSE-IO-188` | `POST` | A PDF export MUST draw each picture where the page draws it, as its alignment names. | this spec section 3; `PROSE-UI-492` | `ambre_prose::logic::print::tests::a_printed_picture_stands_where_its_alignment_puts_it` | none | verified |
| `PROSE-IO-189` | `POST` | An HTML export MUST write a centred or a right alignment on the figure of the picture. | this spec section 3 | `ambre_prose::logic::picture_interop_tests::an_alignment_comes_back_from_each_office_export_and_is_drawn` -- the style of each figure | none | verified |
| `PROSE-IO-204` | `POST` | An HTML export MUST float the figure of a picture with text beside it. | this spec section 3 | `ambre_prose::logic::picture_interop_tests::the_text_beside_a_picture_comes_back_from_each_office_export` -- the style of the figure at each side | none | verified |
| `PROSE-IO-205` | `POST` | A picture whose frame cannot hold its place MUST leave alone on its lines, named in the report. | this spec section 3 | `ambre_prose_form::word_write::tests::a_picture_a_frame_cannot_hold_stands_alone` -- no text after it, a caption, and a word this build does not know | none | verified |
| `PROSE-IO-109` | `POST` | An HTML export MUST hold each picture inline as a `data:` address, so the file names nothing outside itself. | this spec section 3; `PROSE-IO-064` | `ambre_prose::logic::picture_interop_tests::an_html_export_holds_each_picture_as_a_data_address` -- the policy of the file lets a browser draw it | none | verified |

### 1.9 Import a file carrying a picture

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-053` | `POST` | An import carrying a picture in an illegal place MUST put it at the nearest legal ancestor, never drop it. | this spec section 3 | `ambre_prose::logic::picture_interop_tests::a_picture_in_a_cell_lands_beside_the_table_and_is_named` -- the picture of a cell lands at the root | none | verified |
| `PROSE-FEAT-225` | `POST` | The conversion report MUST carry every picture the import lifted. | this spec section 3 | `ambre_prose::logic::picture_interop_tests::a_picture_in_a_cell_lands_beside_the_table_and_is_named` -- one picture moved in the report | none | verified |
| `PROSE-FEAT-226` | `FRAME` | Lifting a picture MUST NOT change its address, its display size, its alternative text or its caption. | this spec section 3 | `ambre_prose::logic::picture_interop_tests::a_picture_in_a_cell_lands_beside_the_table_and_is_named` -- the lifted block holds the address, the size and the text the file gave | none | verified |
| `PROSE-FEAT-319` | `POST` | An import MUST store each distinct picture once. | this spec section 3 | `ambre_prose::logic::picture_interop_tests::an_import_lands_once_every_picture_is_stored` -- three pictures, two of them one file, ask two uploads | none | verified |
| `PROSE-FEAT-325` | `FRAME` | An import MUST NOT write to the document until every upload of its pictures answered. | this spec section 3; `PROSE-IO-011` | `ambre_prose::logic::picture_interop_tests::an_import_lands_once_every_picture_is_stored` -- the snapshot is unchanged after one answer of two | none | verified |
| `PROSE-IO-187` | `POST` | An import from Word or OpenDocument MUST give a picture the alignment of its paragraph, or of the style that paragraph names. | this spec section 3 | `ambre_prose_form::word_read::tests::a_picture_takes_the_alignment_of_the_style_of_its_paragraph` -- the paragraph's own alignment wins; `ambre_prose::logic::picture_interop_tests::an_alignment_comes_back_from_each_office_export_and_is_drawn` | none | verified |
| `PROSE-IO-190` | `POST` | A floating picture whose frame names a side MUST land on that side. | this spec section 3 | `ambre_docx::fixtures::a_floating_picture_reads_with_the_side_its_frame_names`; `ambre_odt::fixtures::a_floating_picture_lands_on_the_side_its_frame_names` -- the side wins over the paragraph's | none | verified |
| `PROSE-IO-201` | `POST` | A floating picture that lets the text run around it MUST land with its text beside it, on the side nearest to its frame and at the distance the frame keeps. | this spec section 3; `PROSE-FEAT-537` | `ambre_docx::floating::tests::a_frame_reads_on_the_side_it_is_nearest_to` -- by a side and by a distance; `ambre_docx::fixtures::a_floating_picture_reads_with_the_side_its_frame_names`; `ambre_odt::fixtures::a_floating_picture_lands_on_the_side_its_frame_names` | none | verified |
| `PROSE-IO-202` | `POST` | The report MUST name a floating picture that lands otherwise than its frame states. | this spec section 3 | `ambre_docx::floating::tests::a_wrap_with_no_twin_reads_as_the_nearest`; `ambre_docx::fixtures::a_floating_picture_reads_with_the_side_its_frame_names`; `ambre_odt::fixtures::a_floating_picture_lands_on_the_side_its_frame_names` -- one on its side is not named | none | verified |
| `PROSE-IO-206` | `POST` | An import from Word MUST read a picture that stands in an alternate content, as LibreOffice writes one. | this spec section 3 | `ambre_docx::fixtures::a_picture_in_an_alternate_content_is_read` | none | verified |
| `PROSE-FEAT-321` | `POST` | A picture whose upload failed MUST be left out and named in the report, and the rest of the file MUST land. | this spec section 3 | `ambre_prose::logic::picture_interop_tests::a_picture_whose_upload_failed_is_left_out_and_named` | none | verified |

### 1.10 Decode a picture that arrived

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-314` | `FAIL` | A source file whose header declares an edge past the source bound MUST be refused before it is decoded. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_prose::logic::document::picture::tests::a_source_past_the_bound_is_refused_and_a_large_one_scaled_down`; `ambre_prose::logic::pictures::tests::a_file_the_media_flow_did_not_store_writes_nothing_and_is_named` -- a file that is no picture is refused, and nothing is uploaded | none | verified |
| `PROSE-FEAT-315` | `POST` | A decoded picture MUST be held at most the cache edge on each side, its ratio kept. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_prose::logic::document::picture::tests::a_source_past_the_bound_is_refused_and_a_large_one_scaled_down` | none | verified |
| `PROSE-FEAT-330` | `POST` | A JPEG that arrives, or is chosen from a file, MUST be decoded on the converter thread, at the cache edge and upright. Its picture MUST show the placeholder until the answer. | this spec section 3; `ambre-spec-architecture.md section 2`, the converter thread | `ambre_prose::logic::pictures::tests::a_jpeg_that_arrives_waits_for_the_converter_thread_then_shows`; `::a_jpeg_from_a_file_is_written_then_decoded_off_the_logic_thread`; `ambre_convert::engine::picture::jpeg::tests::an_upright_decode_turns_the_picture_as_its_exif_states` | none | verified |
| `PROSE-FEAT-331` | `FAIL` | A JPEG whose images module did not load, offline on a first use included, MUST fail as unavailable. Asking again MUST download it and decode it once more. | this spec section 3; `ARCH-081` | `ambre_prose::logic::pictures::tests::a_jpeg_whose_module_did_not_load_fails_and_asking_again_decodes_it` | none | verified |
| `PROSE-FEAT-332` | `POST` | A PNG or a GIF that arrives, or is chosen from a file, MUST be decoded on the converter thread, at the cache edge: a PNG upright, a GIF its first frame. Its picture MUST show the placeholder until the answer. | this spec section 3; `ambre-spec-architecture.md section 2`, the converter thread; this spec section 3, the values the owner ruled | `ambre_prose::logic::pictures::tests::a_png_or_a_gif_that_arrives_waits_for_the_converter_thread_then_shows`; `::a_picture_from_a_file_is_written_once_its_address_comes_back`; `ambre_convert::engine::picture::raster::tests::an_upright_png_decode_turns_the_picture_as_its_exif_chunk_states`; `ambre_convert::engine::picture::raster::tests::the_frames_after_the_first_stop_at_the_budget` | none | verified |
| `PROSE-FEAT-322` | `FRAME` | A decode MUST NOT write to the document. | this spec section 3; `PROSE-061` | `ambre_prose::logic::tests::a_picture_arriving_writes_nothing_to_the_document` | none | verified |

### 1.11 Hand the view a page that shows a picture

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-320` | `POST` | A picture on a page the view is handed, and not asked for yet, MUST be asked for once. | this spec section 3 | `ambre_prose::logic::pictures::tests::a_layout_asks_once_for_each_picture_it_carries` | none | verified |
| `PROSE-FEAT-323` | `FRAME` | Asking for a picture MUST NOT write to the document. | this spec section 3 | `ambre_prose::logic::pictures::tests::a_layout_asks_once_for_each_picture_it_carries` -- the snapshot is unchanged by the layout that asks | none | verified |

### 1.12 Store a picture

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-326` | `POST` | A stored picture MUST carry none of the metadata its file held, its orientation aside: no location, no device and no date. | this spec section 3; `ZK-001` | `ambre_prose::logic::document::picture::tests::a_stored_picture_carries_no_exif_location`; `ambre_prose::logic::pictures::tests::a_picture_from_a_file_is_stored_without_its_metadata` -- the upload holds no camera, no XMP and no comment | none | verified |
| `PROSE-FEAT-327` | `FRAME` | Stripping the metadata MUST NOT change the pixels of the picture. | this spec section 3 | `ambre_prose::logic::document::picture::tests::stripping_leaves_the_pixels_byte_for_byte` -- the JPEG scan is the same bytes, and the PNG decodes to the same samples | none | verified |
| `PROSE-FEAT-328` | `POST` | A stored picture MUST show as it was taken: the orientation its file stated MUST survive the stripping. | this spec section 3 | `ambre_prose::logic::document::picture::tests::a_stored_picture_keeps_its_orientation`; `ambre_prose::logic::print::tests::a_printed_picture_stands_as_it_was_taken` -- the PDF draws the file turned | none | verified |
| `PROSE-FEAT-329` | `POST` | A picture an import carries MUST be stored without its metadata, as one chosen from a file is. | this spec section 3 | `ambre_prose::logic::picture_interop_tests::an_imported_picture_is_stored_without_its_metadata` | none | verified |

### 1.13 Resize a picture from its handles

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-242` | `POST` | The release of a drag from a corner handle MUST send one resize carrying the box drawn, with the aspect locked. | this spec section 4; `PROSE-FEAT-214` | `ambre_prose::ui::input_tests::a_corner_drag_sends_one_locked_resize_on_release_and_one_undo_takes_it_back`; `ambre_prose::ui::picture_handles::tests::a_corner_keeps_the_ratio_and_the_opposite_corner` | none | verified |
| `PROSE-UI-243` | `POST` | The release of a drag from a side handle MUST send one resize that changes that side alone. | this spec section 4 | `ambre_prose::ui::input_tests::a_side_drag_sends_one_free_resize_of_that_side`; `ambre_prose::ui::picture_handles::tests::a_side_moves_alone_and_stops_at_the_smallest_side` | none | verified |
| `PROSE-UI-244` | `FRAME` | A drag of a handle MUST NOT send anything before its release, nor move the caret. | this spec section 4 | `ambre_prose::ui::input_tests::a_corner_drag_sends_one_locked_resize_on_release_and_one_undo_takes_it_back` -- two moves send nothing, and a press and a release in place send nothing | none | verified |
| `PROSE-UI-246` | `POST` | A resize from the handles MUST be one step of the history: one undo MUST give the picture its size back. | this spec section 4; `PROSE-FEAT-213` | `ambre_prose::ui::input_tests::a_corner_drag_sends_one_locked_resize_on_release_and_one_undo_takes_it_back` -- one undo, then the stored size of the insert | none | verified |

### 1.14 Answer the keys of a selected picture

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-510` | `POST` | Delete or Backspace MUST remove the selected picture, and leave no text selected. | this spec section 4; `PROSE-118` | `ambre_prose::ui::input_tests::picture_keys::delete_and_backspace_remove_the_picture_and_one_undo_gives_it_back` -- each key, after one press and after two; `ambre_prose::ui::input_tests::picture_keys::delete_during_a_handle_drag_removes_the_picture`; `ambre_belt::prose::tests::a_selected_picture_answers_escape_and_delete` -- belt, in a browser | none | verified |
| `PROSE-UI-520` | `FRAME` | The removal of a selected picture MUST NOT change any text, nor move the caret from the text beside it. | derived | `ambre_prose::ui::input_tests::picture_keys::delete_and_backspace_remove_the_picture_and_one_undo_gives_it_back` | none | verified |
| `PROSE-UI-505` | `POST` | One undo MUST bring a removed picture back with its size, its alignment, its alternative text and its caption. | this spec section 4; `PROSE-UI-510` | `ambre_prose::ui::input_tests::picture_keys::delete_and_backspace_remove_the_picture_and_one_undo_gives_it_back`; `ambre_belt::prose::tests::a_selected_picture_answers_escape_and_delete` -- belt, in a browser | none | verified |
| `PROSE-UI-506` | `POST` | Escape during a drag of a handle MUST end the drag: nothing is sent, and the picture keeps its size and its selection. | this spec section 4; `PROSE-UI-244` | `ambre_prose::ui::input_tests::picture_keys::escape_cancels_a_handle_drag_and_nothing_is_sent` -- the moves and the release after it send nothing; `ambre_belt::prose::tests::a_selected_picture_answers_escape_and_delete` -- belt, in a browser | none | verified |
| `PROSE-UI-507` | `FAIL` | A picture that leaves the document MUST lose its selection and the drag of its handle, and the release MUST send nothing. | this spec section 4 | `ambre_prose::ui::input_tests::picture_keys::a_picture_a_peer_removes_ends_its_selection_and_its_drag` | none | verified |
| `PROSE-UI-508` | `FAIL` | While suggesting, Delete or Backspace on a selected picture MUST leave the picture in the document and selected. | this spec section 4; `PROSE-FEAT-300` | `ambre_prose::ui::input_tests::picture_keys::delete_leaves_the_picture_while_suggesting` | none | verified |
| `PROSE-UI-509` | `POST` | Text that enters the document, or a range of text a press or a drag selects, MUST leave the selected picture. | this spec section 4; `PROSE-UI-241` | `ambre_prose::ui::input_tests::picture_keys::text_that_enters_any_way_leaves_the_picture` -- typing, an input method, a paste and a drop; `ambre_prose::ui::input_tests::picture_keys::a_range_of_text_leaves_the_picture` | none | verified |
| `PROSE-UI-517` | `POST` | A press on a picture that failed for good MUST also select it. | this spec section 4; `PROSE-UI-145` | `ambre_prose::ui::input_tests::picture_keys::a_failed_picture_is_selected_and_delete_removes_it` -- the press sends the retry, then Delete removes the picture | none | verified |
| `PROSE-FEAT-459` | `FAIL` | The removal of a picture a viewer asks for MUST be dropped before it reaches the document. | this spec section 4; `ambre-spec-message-bus.md section 2`, the role gate | `ambre_logic::dispatch::tests::a_viewer_neither_aligns_nor_removes_a_picture` | none | verified |

### 1.15 Put the text beside a picture

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-537` | `POST` | The lines of a text MUST stand beside a picture that asks for it, down to its foot plus its distance, then under it. | this spec section 3; `PROSE-186`; `PROSE-187` | `ambre_prose::logic::layout::beside::tests::the_text_runs_beside_the_picture_then_under_it` -- at each side; `ambre_prose::logic::layout::beside::tests::no_line_stands_over_the_picture` -- property, on pages and in one flow; `ambre_prose::logic::layout::beside::tests::an_edit_lays_out_as_a_full_recomputation` -- property; `ambre_prose::logic::print::tests::a_printed_text_runs_beside_its_picture` | none | verified |
| `PROSE-FEAT-538` | `POST` | A picture that leaves less than 4 cm beside it MUST stand alone, and its text under it. | this spec section 3 | `ambre_prose::logic::layout::beside::tests::a_picture_that_leaves_too_little_room_stands_alone` | none | verified |
| `PROSE-FEAT-541` | `POST` | A block that is no text, and a paragraph with a drop cap, MUST start under the picture. | this spec section 3 | `ambre_prose::logic::layout::beside::tests::a_block_that_is_no_text_starts_under_the_picture` | none | verified |
| `PROSE-FEAT-542` | `POST` | Text put beside a centred picture MUST move that picture to the left, in the same step of the history. | this spec section 3 | `ambre_prose::logic::pictures::tests::the_text_beside_a_centred_picture_moves_it_to_the_left` | none | verified |
| `PROSE-FEAT-543` | `FRAME` | Putting the text beside a picture MUST NOT change its address, its size, its texts or its distance. | this spec section 3 | `ambre_prose::logic::pictures::tests::the_text_beside_a_centred_picture_moves_it_to_the_left` | none | verified |
| `PROSE-UI-743` | `POST` | The panel and the context menu of a picture MUST each put the text beside it and back under it. | this spec section 4 | `ambre_app::shell::prose_picture::the_panel_and_the_menu_put_the_text_beside_a_picture` -- wasm tier; `ambre_app::shell::prose_picture::the_panel_says_why_the_text_stays_under_a_wide_picture` -- wasm tier | none | verified |
| `PROSE-UI-744` | `POST` | A press beside a picture MUST put the caret in the text there, and a press on its box MUST select it. | this spec section 4; `PROSE-UI-241` | `ambre_prose::ui::beside_tests::a_press_beside_a_picture_goes_to_the_text_there` | none | verified |

* **Budget.** the PDF export with pictures and one decode are rows of
  `ambre-spec-budgets.md section 1`. The cache, the export bytes and the edges are of section 6.
* **Boundary.** the picture blobs are Prose's only outbound flow of user content that is not the
  document. The Logic thread makes no network call and holds no key (`PROSE-025`). The Sync worker
  seals every blob, and the document holds an address, not pixels. Before a blob leaves, the Logic
  thread strips its location, device and dates (`PROSE-FEAT-326`). The seal hides them from the
  relay, and the stripping keeps them from every member and every exported file.
* **Verification.** 121 `verified`: on the host, pure functions, `ProseState` with the Sync worker's
  answers driven by hand, and the recording surface. The alignment control is on the wasm tier.

---

## 2. WHAT EACH USER SEES

The address is shared and the pixels are not: each peer fetches for itself. The last column names
the test each row rests on.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| inserts a picture from a file | watches | one address, one display size | Alice sees her picture at once; Bob sees a placeholder until his own fetch lands | `ambre_prose::logic::pictures::tests::a_picture_from_a_file_is_written_once_its_address_comes_back` |
| resizes a picture | resizes the same picture at the same moment | one size, one of the two | the same size on both screens | `ambre_prose::logic::pictures::tests::two_peers_resizing_one_picture_converge` |
| aligns a picture to the right | reads the same page | the alignment | the picture at the right edge of the text on both screens, with nothing in focus on Bob's | `ambre_prose::ui::input_tests::a_peer_alignment_moves_the_picture_with_nothing_in_focus` |
| scrolls past many pictures and back | -- | every address, unchanged | the pictures again, refetched where the cache dropped them | `ambre_prose::logic::pictures::tests::an_eviction_writes_nothing_to_the_document` |
| opens a document whose picture the server no longer has | watches | the address | a broken picture and an offer to try again, on both screens | `ambre_prose::ui::paint::tests::a_failed_picture_paints_a_mark_the_placeholder_does_not` |
| exports to PDF while offline | -- | the address | a placeholder in the file, and a line in the report | `ambre_prose::logic::picture_interop_tests::a_picture_that_did_not_come_back_is_a_placeholder_and_a_report_line` |
| imports a Word file with a picture inside a table cell | -- | the picture, beside the table | the picture out of the cell, and a line in the report | `ambre_prose::logic::picture_interop_tests::a_picture_in_a_cell_lands_beside_the_table_and_is_named` |

---

## 3. MODEL

**Containers.** None of its own. A picture is one block type of the movable tree. Its address,
its alternative text, its display size, its alignment and its caption are that node's attributes,
declared in `ambre-spec-prose-schema.md section 3`. There is no media register.

**The freeze.** The image keys joined the version 1 sections of `schema/shapes.txt` and
`schema/readings.txt` in place, and `SCHEMA_VERSION` stayed at 1. Version 1 already declared each
key with its type, so no layout moved (`SCHEMA-009`). No build had written a picture, so no stored
value changed its meaning (`SCHEMA-017`). No release tag exists, so no section was binding yet
(`SCHEMA-019`). The shape belt writes its picture last, so every earlier line keeps its block names.

The address is the key into the media flow: a hash of the plaintext keyed by the document key,
which the Sync worker computes (`SYNC-050`). Two copies of one picture in one document share it, so
no second table joins the two (`ambre-spec-prose-schema.md section 6`).

**The alignments:**

```rust
#[repr(u8)]
pub enum ImageAlign {
    /// At the left edge of the text. The default.
    Block  = 0,
    /// At the left edge, as `Block`. Read, and written by no control.
    Left   = 1,
    /// At the right edge of the text.
    Right  = 2,
    /// In the middle of the text.
    Center = 3,
}
```

An alignment is a position and nothing else: it never says that a text runs beside. One function,
`laid_left`, places the box in its column, so the page, the PDF and the handles agree. A picture as
wide as the text, or scaled down to it, fills the text under every alignment. The caption takes the
alignment of its picture, and nine elevenths of the size of the text (`PROSE-UI-682`).

`Left` draws as `Block` and stays its own value, so a document that holds it comes back as it was
written. Word and OpenDocument write no difference between the two, so an import reads `Block`. An
import reads the alignment of the paragraph a picture stands in. A floating picture that names its
own side stands on that side instead (`PROSE-IO-190`).

**The text beside a picture.** It is an attribute of its own (`PROSE-186`), so a document that only
aligns its pictures never starts to wrap. A picture stands alone or has text beside it, on the side
its alignment leaves. There is no picture behind or over the text.

* The picture keeps its place between two paragraphs, and goes with them. The paragraphs, headings
  and list items after it run beside it, down to its foot (`PROSE-FEAT-537`). The foot counts the
  caption and the distance.
* A line stands under the picture as soon as its top is past the foot. No line is cut in two halves
  around a picture.
* A table, a code block, a rule, a table of contents or another picture starts under it. So does a
  paragraph with a drop cap (`PROSE-FEAT-541`).
* Under 4 cm of room, the picture stands alone (`PROSE-FEAT-538`). The document keeps the choice, so
  a wider page or a smaller picture brings the text back. A phone laid out as one flow follows the
  same rule.
* The picture and every line it shortens stay on one page (`PROSE-FEAT-539`). A text that goes on
  past the foot breaks between pages as any other.
* The middle leaves no side to the text. A command that puts the text beside moves a centred picture
  to the left (`PROSE-FEAT-542`). An alignment to the middle, set later, stands the picture alone.

**The text beside a picture, in a file.** Word and OpenDocument hold the picture as a frame at the
top of a paragraph, and the text of that paragraph runs around it. An export puts the picture in the
paragraph or the heading that follows it. An import takes it back out, before that text
(`PROSE-IO-203`). HTML floats the figure (`PROSE-IO-204`).

| What the frame of the file states | What lands |
|---|---|
| the text around its box, at the left or the right of the column | the same, not named in the report (`PROSE-IO-201`) |
| the text around the outline of the picture | the text beside its box, named in the report (`PROSE-IO-202`) |
| a place given by a distance | the side it is nearest to, named unless it stands on that side |
| a place away from the top of its paragraph | the top of that paragraph, named |
| the middle, or no text around it: over, behind, above and below | the picture alone, named |

A frame of Word holds no caption, and it needs a text to stand in. So a picture with a caption leaves
alone on its lines, and the report names it (`PROSE-IO-205`). So does one with a list, a drop cap or
no text after it.

**How an address becomes pixels.** The Logic thread asks, the Sync worker fetches and opens, and
the answer comes back as the plaintext (`ambre-spec-media.md`). The Logic thread makes no network
call and names no key, and it decodes no picture. The view receives the decoded samples on the
shared heap and never decodes.

A picture decodes on the converter thread, in the images module: a JPEG, a PNG or a GIF. The Logic
thread reads its header, refuses one past the source edge, and sends the decode at the cache edge.
A JPEG and a PNG decode upright, and a GIF shows its first frame. The Logic thread never waits: the
picture shows the placeholder until the answer (`PROSE-FEAT-330`, `PROSE-FEAT-332`). A module that
does not load, offline on a first use, fails the picture as unavailable, and the reader's retry asks
again (`PROSE-FEAT-331`).

What each address shows is a fact of the session, never of the document:

```rust
pub enum PictureShown {
    /// Asked for or not yet asked for: the neutral placeholder.
    Waiting,
    /// Decoded, ready to paint.
    Ready(Arc<DecodedPicture>),
    /// Failed for good. Not asked for again on its own (`PROSE-FEAT-057`).
    Failed(MediaFailure),
}

pub enum MediaFailure {
    /// The Sync worker answered no plaintext: the relay does not hold the
    /// blob, the blob did not open, or the network failed past its retries.
    Unavailable,
    /// The plaintext is no picture this build decodes, or its header
    /// declares an edge past the source bound (`PROSE-FEAT-314`).
    Undecodable,
}
```

Both failures are terminal: asking again on a timer cannot change them. A reader who asks again
puts the address back to unasked, and the download is issued once more. The state is the
address's, so two blocks holding one address show one state, and one retry asks for both.

**When a picture is asked for.** A layout the Logic thread hands the view carries the pictures of
its pages. Each one counts as painted, and one nothing holds yet is asked for once
(`PROSE-FEAT-320`). A failed one is not asked again (`PROSE-FEAT-057`).

**The bounds.** Two edges hold a picture, each a row of `ambre-spec-budgets.md section 6`:

| Edge | Bound | What it stops |
| :--- | :--- | :--- |
| the source edge | 8192 px, each side of the header | a file that expands past the decoder's memory before it is scaled (`PROSE-FEAT-314`) |
| the cache edge | 2048 px, the longer side of the decode | a decoded picture larger than any page shows (`PROSE-FEAT-315`) |
| the display edge | 4096 px, each side of the stored size | a layout cost no page can show (`PROSE-FEAT-059`) |

**The cache.** Decoded pictures are held in the Logic thread under a cap measured in decoded bytes,
not in entries. It is the bytes that spend the client-memory pillar. On each insert, the
least recently *painted* entries leave until the total fits (`PROSE-FEAT-054`). An entry whose
transfer is in flight is never chosen (`PROSE-FEAT-055`). A single picture larger than the whole
cap is kept, because it is the only way to show it at all.

An evicted address tells the view, which lets go of its samples too.

Eviction frees a decoding, never a fact: the address stays on the block (`PROSE-FEAT-056`), so a
picture scrolled back into view is asked for again. The cap is a row of
`ambre-spec-budgets.md section 6`.

**The commands** (`ambre_prose::message`, declared in `features/ambre-spec-prose-engine.md section 3`):

| Shape | Behaviour |
|---|---|
| `InsertImageFile { parent_id, after_id, data, alt }` | checks and decodes the file, stores it through the media flow, and writes the block once the address comes back. A command that names no place takes the block of the caret (`PROSE-FEAT-485`) |
| `ResizeImage { block_id, size, lock_aspect }` | validates, then writes the display size |
| `SetImageAlign { block_id, align }` | one of the four alignments |
| `SetImageWrap { block_id, wrap }` | the text beside the picture, or the picture alone on its lines |
| `SetImageDistance { block_id, distance }` | the distance to the text beside it, from 0 to 72 points (`PROSE-187`) |
| `SetImageAlt { block_id, alt }` | the alternative text the screen reader announces |
| `SetImageCaption { block_id, caption }` | the caption drawn under the picture |
| `InsertPictures { place, files }` | the pictures of a drop, on one side of the block `place` names. With no place, or its block gone since, after the block of the caret (`PROSE-FEAT-494`) |
| `RetryImageLoad { block_id }` | puts the address back to unasked and asks again |

**What an insert from a file does, in order:**

1. refuse a file whose header this build cannot read, or one past the source edge: nothing leaves
   (`PROSE-FEAT-314`);
2. strip its metadata (`PROSE-FEAT-326`), the rule below;
3. read its header alone. The picture decodes on the converter thread once its address came back,
   and shows the placeholder until then (`PROSE-FEAT-330`, `PROSE-FEAT-332`);
4. hand the stripped plaintext to the Sync worker and wait for the address (`SYNC-075`);
5. write the block, one image pixel to one page pixel, clamped (`PROSE-FEAT-316`). An upload that
   failed is told to the author, and nothing is written (`PROSE-FEAT-318`).

**What a stored picture keeps.** A photograph carries its location, its camera and its dates beside
its pixels. The Logic thread removes them before the bytes leave, from a file the reader chose and
from a picture an import carries alike (`PROSE-FEAT-326`, `PROSE-FEAT-329`). The pixels are not
touched (`PROSE-FEAT-327`):

| File | Removed | Kept |
| :--- | :--- | :--- |
| JPEG | the EXIF and XMP segments, IPTC, the comment, every other application segment | the scan, the JFIF header, the ICC profile, the colour transform, and a minimal EXIF segment holding the orientation alone |
| PNG | the text chunks, the time chunk and the EXIF chunk | every other chunk, each with its own checksum |
| any other format | -- | nothing: no client decodes it, so it is not stored |

The orientation stays in the file rather than in the block, so the schema keeps its attributes and
no pixel is encoded again. The decode turns the picture by it on the screen, and the PDF draws the
file through the same turn (`PROSE-FEAT-328`).

**What a resize does, in order:**

1. refuse a width or a height of zero: a picture of no area is not a state (`PROSE-FEAT-058`).
2. clamp each dimension to the maximum, and store what the clamp produced (`PROSE-FEAT-059`). Past
   it the layout cost is unbounded and no page can show the picture at that size.
3. when the aspect is locked, take the dimension that moved most against the stored size as the
   driver. Derive the other from the decoded picture's own ratio. When the blob has not been
   decoded yet, derive it from the stored size instead.

**Where a picture may sit.** The root, and only the root: not in a table cell, not in a list item
(`PROSE-FEAT-052`). The rule is the nesting table of `ambre-spec-prose-schema.md section 4`, and
the guard is the one `features/ambre-spec-prose-tables.md section 3` states, shared by both paths.
The import path uses the same predicate and lifts an illegal picture to the nearest legal ancestor
rather than refusing the file. The conversion report carries the lift (`PROSE-FEAT-053`).

**What an import does.** A file that carries pictures stores each distinct one once through the
media flow, and writes nothing until every upload answered (`PROSE-FEAT-319`). The file then lands
whole, as any import does (`PROSE-IO-011`). A picture whose upload failed is left out and named in
the report, and the rest lands (`PROSE-FEAT-321`). The pictures are not decoded on the way in: a
page that shows one asks for it like any other.

**What a PDF draws.** The page draws each picture as its stored file, never decoded on the Logic
thread. The recorder carries the file, and the PDF module embeds a JPEG whole and decodes a PNG
itself (`PROSE-IO-107`). A file shows at full resolution, and the print slice pays nothing for it.
The shared surface gained one method for it, `draw_encoded_image`, which a screen draws nothing
for (`ambre-spec-drawing-surface.md section 2`). The deck export of Toile draws its pictures the
same way (`TOILE-IO-100`).

**What an export does.** An export asks the media flow for every picture the document addresses,
one download per address, before its walk (`PROSE-IO-110`). The requests are messages: the Logic
thread serves other commands and other documents while they run (`PROSE-IO-040`).

Once the last download answered, the walk starts on the document as it stands then. An edit made
during the wait is in the file. A picture added during the wait has no bytes, and goes out as a
placeholder (`PROSE-IO-105`).

The bytes the export holds count against the export cap (`PROSE-IO-106`). A picture whose bytes
did not come back, or past the cap, becomes a placeholder
and a line in the report. The export finishes (`PROSE-IO-008`). The mapping into each
format is `features/ambre-spec-prose-import-export.md section 3`.

**Where a picture is measured.** A picture is never split across pages
(`features/ambre-spec-prose-pagination.md`, `PROSE-014`), and it is measured as its box plus its
caption. A box wider than the text is drawn at the text's width, its ratio kept, and the document
keeps the stored size (`PROSE-FEAT-317`).

**Code:**

* `crates/ambre-prose/src/logic/document/picture.rs` -- the bounds, the sizes, the decode and the cache;
* `crates/ambre-prose/src/logic/pictures.rs` -- the commands, the media answers, the import and
  export stages;
* `crates/ambre-prose/src/logic/layout/beside.rs` -- the room a picture leaves, and the lines it
  shortens;
* `crates/ambre-prose/src/ui/walk.rs` -- the picture, the placeholder and the broken mark;
* `crates/ambre-prose/src/ui/picture_handles.rs` -- the handles, the hit on them and the box a
  drag of one draws;
* `crates/ambre-logic/src/data/media.rs` -- the lowering of each request and the routing of its answer.

**The values the owner ruled.** The owner ruled each value of this table on 2026-12-10. Each row
it names cites the reason the table gives.

| Row | Value | Reason |
| :--- | :--- | :--- |
| `PROSE-FEAT-332` | a GIF shows its first frame | a page prints still, and an animation spends frames on every page that shows it |

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the "Insert a picture" command, from the palette or the file menu | a file chooser, then a picture after the caret's block, once its blob has been stored (`PROSE-FEAT-485`, `PROSE-FEAT-324`) |
| a drag of pictures over the page | a line crosses the text at the nearest gap between two blocks. A gap inside a list item goes after the whole item (`PROSE-UI-599`) |
| a drop of pictures | each lands at the line, in the order of the files, and one undo takes them all back (`PROSE-UI-601`, `PROSE-FEAT-494`). The caret stays |
| a drop of a file the page does not take, of two documents, or by a reader | nothing lands, and one message says why. Pictures in the same drop still land, except for a reader (`PROSE-UI-600`) |
| a press on a picture that failed for good | asks for the blob again, selects the picture (`PROSE-UI-517`), and moves no caret |
| a press on a picture | selects it: the picture wears an outline and eight handles, and the caret goes beside it as before. Any other key leaves it, and so does text that enters (`PROSE-UI-241`, `PROSE-UI-496`) |
| Delete or Backspace with a picture selected | removes the picture. The caret stays in the text beside it, and one undo brings the picture back (`PROSE-UI-510`, `PROSE-UI-505`) |
| Escape during a drag of a handle | the drag ends, the picture keeps its size and stays selected. Another Escape leaves it (`PROSE-UI-506`) |
| a drag of a corner handle of the selected picture | previews the box with the ratio kept, and the release sends one `ResizeImage`, aspect locked (`PROSE-UI-242`) |
| a drag of a side handle of the selected picture | previews the box with that side moved, and the release sends one `ResizeImage`, aspect free (`PROSE-UI-243`) |
| an alignment command with a picture selected: a chord, the palette, or the Alignment control of the panel | sends one `SetImageAlign` for that picture. Justify names no place for a box: the panel does not offer it, and its chord does nothing (`PROSE-UI-494`, `PROSE-UI-498`) |
| the Alternative text and the Caption fields, in the Picture section of the panel | Enter writes the text on that picture, and so does leaving the field. A letter writes nothing, and Escape brings back the text the picture has (`PROSE-UI-581`, `PROSE-UI-642`, `PROSE-UI-643`, `PROSE-UI-646`) |
| On its own lines, or Text beside it, in the Picture section of the panel | puts the text beside the picture or back under it. The Distance field shows with the text beside it. With under 4 cm of room, a line says why the text stays under (`PROSE-UI-743`) |
| a press beside a picture | the caret goes in the text there, under its last line too (`PROSE-UI-744`) |
| the context menu of a picture: a secondary press, a long press or the menu key | the clipboard, the text beside or under, the two fields, then the removal (`PROSE-UI-645`, `PROSE-UI-647`, `PROSE-UI-648`) |

**The handles.** A handle grabs a press within 8 screen pixels at every zoom, and the whole of a
side grabs its handle. A corner wins where it meets two sides.

The box a drag draws stands where the alignment will put it (`PROSE-UI-497`). At the left it keeps
its left edge, at the right its right edge, and in the middle it grows on both sides at once. The
width of a centred picture takes twice the move, so the edge follows the pointer. A corner keeps
the ratio of the box drawn, and the side that moved most drives, as the engine's rule does
(`PROSE-FEAT-214`). No side goes under 8 document pixels, so the box stays grabbable.

The drag writes nothing, and its release sends one command, so the resize is
one step of the history (`PROSE-UI-246`). The command carries the box drawn, which is the stored
size unless the column scaled the picture down (`PROSE-FEAT-317`).

**The keys.** A selected picture answers Delete, Backspace and Escape before the text does. A press
puts the caret in the text beside the picture, and a removal leaves it there. A second press selects
a word beside the picture. The removal drops that selection, so the next key takes one letter.

A picture is a child of the root (`PROSE-FEAT-052`), so no key meets one in a table cell. Its caption
is a field of the picture: no caret enters it, and it goes and comes back with the picture. While
suggesting, the engine refuses the removal and says so. The picture stays selected, so a second key
takes no letter (`PROSE-UI-508`). A viewer's removal is dropped (`PROSE-FEAT-459`).

Shift with a press extends the text selection over the picture and selects no picture. A drag that
starts on a picture and ends off it selects text and leaves the picture (`PROSE-UI-509`).

The copy and the cut chords take the selected picture too
(`features/ambre-spec-prose-clipboard.md section 3`).

A picture not yet resolved paints a neutral placeholder carrying its alternative text. A picture
that failed for good paints a distinct broken mark, a cross over its box, and a press on it asks
again. No picture stays on the loading placeholder for ever (`PROSE-UI-046`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| Backspace removes the selected picture, as Delete does | Backspace takes the letter before the caret | the outline shows the picture as the thing chosen, and the caret stands elsewhere. A letter would go where nobody looks |
| The document holds an address, never pixels | embedding the bytes in the block | it makes the document grow with the pictures and the history grow with the edits to them. A document is synchronized on every keystroke and a picture is megabytes: embedding it would put those megabytes on the delta path, in the history, and in every peer's copy whether they look at the picture or not. An address is 32 bytes and deduplicates two copies of one picture for free |
| The address is the content hash of the plaintext | a minted identifier | it stores the same picture twice and lets an address point at bytes that are not the ones it named. Two identical pictures then resolve to one blob without anything having to notice they are the same, and the address is verifiable against what came back |
| The Logic thread never fetches | fetching from the Logic thread | it puts network and crypto into the crate the whole application's rules say holds neither. The fetch needs the presigned URL and the document key, and the boundary that keeps those in the Sync worker is the one `PROSE-025` states; asking through a command keeps the Logic thread a pure function of what it is given |
| The cache is capped by decoded bytes | a cap on the number of entries | it is a memory figure only when every picture is the same size. A decoded picture is its pixels, and an entry count says nothing about them: ten thumbnails and ten photographs are the same count and two orders of magnitude apart, so the cap has to be the memory figure the pillar names |
| Eviction frees the decoding and never the document | clearing the address | it turns a local eviction into a remote deletion of the picture. The address is the fact and the pixels are a view of it, so dropping the pixels costs a refetch and nothing else; writing to the document to free memory would put a local memory decision on the synchronization path |
| An entry in flight is never evicted | evicting by recency alone | it drops the picture that is loading in favour of one already on screen. The in-flight entry's bytes have not arrived, so evicting it frees nothing and cancels work already paid for; it is also the entry the reader is most likely waiting on (`PROSE-FEAT-055`) |
| A terminal failure is not retried on its own | retrying on a timer | it never ends for a blob that was garbage-collected, and never tells the reader why. A picture the server does not have, or that does not decrypt, answers the same on every attempt: retrying spends requests to learn nothing and hides the failure behind a spinner, while asking the reader turns it into one visible state with one gesture out of it |
| A failure shows a distinct mark, not the loading placeholder | keeping the neutral placeholder | it is what a reader stares at with no way to know it will never resolve. The two mean opposite things -- one is waiting, the other is over -- and one glyph for both makes every failure look like a slow network for ever (`PROSE-UI-046`) |
| A zero dimension is refused and a large one is clamped | clamping the zero too | it invents a size the author never asked for. Zero has no correct interpretation, so refusing is the honest answer |
| A zero dimension is refused and a large one is clamped | refusing the large one | it fails a drag rather than stopping it. A number too large has one interpretation, the largest the layout can carry, so clamping keeps the gesture working |
| The clamped value is what is stored | storing the requested size and clamping when painting | it leaves the document holding a size nothing renders, and makes two builds with different maxima disagree about one document. Storing the clamped value makes the document say what the reader sees, so every later reader agrees with it |
| Text runs beside a picture, on one side | a picture behind or over the text, and text on both sides | a picture over the text hides words. Two halves of one line are hard to read, and a phone has no room for either |
| The picture stays between two paragraphs | a picture at a fixed point of the page | an edit above it would part the picture from the text that speaks of it, and one flow has no page to fix it on |
| The picture and the lines it shortens share one page | lines beside a picture that go on past the break | the next page would hold short lines beside nothing |
| The paragraph alignment controls act on the selected picture | a bar of its own over the picture | it teaches a second control for one gesture. The chords, the palette entries and the panel control already name the three places |
| A picture sits at the root alone | allowing it everywhere | it makes the pagination cases and the merge cases grow together. A picture inside a cell or a list item multiplies the layout cases -- a cell that must grow, an ordinal beside a box -- for a document shape the MVP does not need, and refusing it once keeps every measurement rule about text |
| An illegal import is lifted, never dropped | dropping the node with a warning | it loses content the author still has in the source file and cannot see is gone. A file the reader opens is not a command they typed, so refusing part of it in silence loses their content; lifting keeps the picture and the report says where it went (`PROSE-FEAT-053`) |
| A missing picture never blocks the export | waiting for every blob before answering anything, the export held until the network returns | it makes an offline export hang instead of finishing. An export is a gesture with an end: a download that fails is a placeholder and a line in the report, and the export finishes (`PROSE-IO-008`) |
| An export fetches every picture before its walk | exporting from the decoded cache alone | it writes holes. The cache holds about three pictures at the cache edge, and nothing of a page never shown, so a document with more pictures than the cap, or with pages no reader scrolled to, would export with placeholders where the pictures are. The fetch is messages to the Sync worker, so it costs the Logic thread nothing while it waits (`PROSE-IO-040`) |
| The document holds the address and no thumbnail | Toile's inline thumbnail in the document | it puts pixels in the document, which `PROSE-FEAT-205` forbids, and grows every snapshot and every peer's copy with them. A Prose page paints the blob or a placeholder, so a thumbnail has no surface |
| A JPEG decodes on the converter thread, at the cache edge | decoding it on the Logic thread | a photograph decodes in hundreds of milliseconds, and a key typed in another document would wait behind it (`ambre-spec-budgets.md section 1`). The decoder also costs Main its download |
| A PNG and a GIF decode on the converter thread, as a JPEG does | decoding them on the Logic thread with the decoders of the `image` crate | a PNG photograph decodes in hundreds of milliseconds as a JPEG does, and a key typed in another document would wait behind it (`ambre-spec-budgets.md section 1`). An author who inserts a PNG from a file then waits for the answer, as for a JPEG |
| An import stores its pictures, then lands whole | writing the blocks first and their addresses when the uploads answer | it writes the document in two moves, and a reader sees blocks with no picture behind them. The address comes from the Sync worker, so the file waits for it and then lands in one step of the history (`PROSE-IO-011`) |

---

## 6. NOT BUILT, AND NOT YET RULED

* **No arrow resizes a selected picture.** An arrow leaves the picture and moves the caret beside it.
* **No cell holds a picture.** One pasted in a cell, or held by a cell of a pasted table, lands
  after the table (`PROSE-UI-514`, `PROSE-UI-531`, `PROSE-UI-226`).
* **The retry has no answer for the reader while it runs.** `RetryImageLoad` puts the picture back
  to the placeholder, and a second failure shows the mark again. Nothing says how many times a
  reader may ask.
* **Coming back online re-drives nothing.** A picture that failed while the network was down stays
  failed until a reader asks again.
* **An export waits on the Sync worker's answer.** A download the worker never answers holds the
  export, and a later export replaces it.
* **An HTML file read back stands every picture alone.** The import reads no style of a figure, the
  alignment included.
* **An alignment over a selection of text aligns its paragraphs alone.** A picture inside the
  selection keeps its place: only the picture a press selected takes the command.
* **A Markdown export drops each picture.** The file could name no address, and the report says so.
  The `Pictures in a Markdown export` Story (`ambre-roadmap.md` E5) rules on a way out.
* **A caption leaves a Word or an OpenDocument file as the paragraph under the picture.** The
  model of the codec holds no caption, so a round trip turns it into text, and the report names it.
* **An equation is the second block whose content is not text, and it has no home.** The deferred
  design stores a formula as a mark on a range and as a block type, both holding a source string.
  It is rendered on the Logic thread into a drawing the page paints the way it paints a picture.
  Neither the mark nor the block type is in `ambre-spec-prose-schema.md section 3`, no event
  carries the rendering, and the renderer is a choice nobody has made. It is placed
  here because the path from a Logic-thread product to a painted block is this feature's. The
  Story is "The later writing set" (`ambre-roadmap.md` POST-V1).
* **A Word table holding a picture loses the cell it was in.** The pipeline lifts it beside the
  table and reports the lift (`PROSE-IO-026`, `PROSE-FEAT-053`), which is settled. What is not
  settled is the way back. An export writes the lifted picture where the document now holds it. A
  round trip through Prose then moves the picture out of the cell permanently.
