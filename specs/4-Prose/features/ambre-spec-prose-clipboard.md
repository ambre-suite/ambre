# AMBRE -- FEATURE: CLIPBOARD

**Type:** Vertical (feature)

> Copy, cut and paste. Copying inside Ambre keeps the formatting and the structure of what was
> copied. Copying out of it leaves plain text and HTML. A paste from a web page, Google Docs or
> Word keeps its headings, lists, links and marks.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-013` | `INV` | A paste MUST be routed through the Logic thread as a command: the view MUST NOT insert clipboard content into a model of its own. | this spec section 3 | `ambre_prose::ui::input_tests::a_paste_leaves_as_a_command` | none | verified |
| `PROSE-157` | `INV` | A pasted table past the paste cell bound MUST mint no block. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_prose::logic::clipboard::table_paste::tests::a_pasted_table_past_the_cell_bound_mints_nothing` -- two hundred rows of sixty-four cells mint nothing, and a table of three rows lands | none | verified |
| `PROSE-163` | `INV` | The paste reader MUST lay out no table grid past the paste cell bound: such a table MUST land as its blocks. | this spec section 3; `PROSE-157`, `PROSE-UI-240`; `ambre-spec-budgets.md section 6` | `ambre_convert::engine::prose::html_read::table::tests::a_grid_past_the_paste_cell_bound_is_never_laid_out` -- one cell sixty-four columns wide over two hundred rows of no cell reads as its blocks, and over three rows as a table | none | verified |
| `PROSE-UI-105` | `INV` | The view MUST NOT serialize document content: the payload MUST be built where the document lives. | this spec section 5 | structural -- the payload type is private to `crates/ambre-prose/src/logic/clipboard/`, and the view sends the selection's two ends; `ambre_prose::logic::clipboard::tests::a_copy_covers_the_whole_selection_and_writes_nothing` | none | verified |
| `PROSE-UI-041` | `INV` | The view MUST NOT touch the system clipboard: reading and writing it MUST be the host's, inside the window the user's gesture opens. | this spec section 3; `ambre-spec-clipboard.md` | structural -- `web-sys` is a wasm-only dependency of `crates/ambre-prose` given to the reply field, and no Prose source names the clipboard API, which the host in `crates/ambre-app/src/host/mod.rs` alone reads and writes | none | verified |
| `PROSE-UI-106` | `INV` | No format other than the plain-text mirror, the HTML half and this application's own bytes MUST be written to the system clipboard, and no other MUST reach the view from it. | this spec section 5 | structural -- `ambre_bus::ClipboardBlob` holds the plain text, the HTML and this application's bytes and nothing else, and the host adds only the token that names its copy. The pictures it reads cross inside the HTML (`UI-THREAD-090`, `UI-THREAD-091`) | none | verified |
| `PROSE-UI-107` | `IO` | Content copied in Ambre and pasted back into Ambre MUST return with the marks and the block structure it was copied with. | this spec section 3 | `ambre_prose::logic::clipboard::tests::a_rich_paste_keeps_types_and_marks`; `::a_typed_kind_keeps_its_payload_bytes` -- the ordinal style and the code language encode as the bare code and text they replaced | none | verified |
| `PROSE-UI-219` | `IO` | A paste of HTML MUST keep its headings, paragraphs, lists, to-do items, code blocks, links and character formatting, Google Docs and Word fragments included. | this spec section 3 | `ambre_prose::logic::clipboard::tests::each_html_fixture_pastes_as_its_golden_says` -- a Word, a Google Docs, a web page and a PDF viewer fixture, each against a golden text; `::the_html_half_alone_pastes_what_the_rich_half_does` -- Ambre's own HTML; `ambre_prose::logic::clipboard::html_paste::a_google_docs_fragment_keeps_its_blocks_and_marks`; `::a_word_fragment_keeps_its_list_and_drops_its_bullet_glyph`; `::white_space_collapses_outside_a_pre_and_stays_inside_one`; `::colours_and_sizes_land_canonical`; `::a_word_clipboard_document_reads_as_its_fragment`; `::a_google_docs_clipboard_fragment_keeps_list_highlight_and_link`; `::a_pdf_text_layer_reads_one_paragraph_per_line` -- the reader, one source at a time; `ambre_prose::ui::input_tests::an_html_half_keeps_a_short_paste_off_the_typing_path` -- the view hands the half on | none | verified |
| `PROSE-UI-220` | `INV` | A paste of HTML MUST insert only text and the formatting this document knows: no script, style, hidden content, embedded object or link outside http, https and mailto MUST reach the document. | this spec section 5 | `ambre_prose::logic::clipboard::html_paste::hostile_markup_leaves_only_its_text` | none | verified |
| `PROSE-UI-234` | `INV` | A paste of this application's own bytes MUST write only marks whose key is exactly a formatting root. Each value MUST pass the validation of a typed mark under its key. A link MUST also pass the scheme and length check of an HTML paste. A family name MUST pass the length cap of an HTML paste. A flag MUST land as present, or not at all. Any other mark MUST be dropped. | this spec section 3 | `ambre_prose::logic::clipboard::tests::a_crafted_payload_writes_only_the_marks_a_typed_mark_may` -- a payload built by hand carries an anchor, an unknown key, a number, and a colour, a size and a flag the grammar refuses, and only the two valid marks land; `::a_crafted_link_lands_only_when_a_reader_may_follow_it` -- a `javascript:`, a `data:` and an overlong link are dropped; `::a_crafted_family_name_lands_only_within_the_cap` -- a name of 100 000 characters is dropped; `::a_crafted_key_lands_only_when_it_names_a_root_exactly` -- `b:zz` and `fg:x` are dropped; `::a_crafted_flag_lands_as_present_or_not_at_all` -- `true` lands as the empty string and `false` does not land | none | verified |
| `PROSE-UI-224` | `INV` | A paste of HTML MUST NOT turn a page's theme into marks: the style of an element holding blocks, and a body ink black or near it, MUST set no mark. | this spec section 3 | `ambre_prose::logic::clipboard::html_paste::a_web_page_keeps_its_formatting_and_drops_its_theme`; `ambre_prose::logic::clipboard::tests::each_html_fixture_pastes_as_its_golden_says` -- the web page fixture's themed container | none | verified |
| `PROSE-UI-225` | `IO` | A paste of an HTML table MUST land as a table, its rows, columns and merged cells kept. | this spec section 3 | `ambre_prose::logic::clipboard::tests::an_html_table_pastes_as_a_table_with_its_merged_cells` -- a column span and a row span land as two regions, a cell keeps its marks and its list, and one undo takes the paste back; `::a_table_pasted_inside_a_paragraph_splits_it`; `::a_table_pasted_at_the_start_of_a_paragraph_lands_before_it`; `::each_html_fixture_pastes_as_its_golden_says` -- the web page fixture's table; `ambre_prose::logic::clipboard::html_paste::a_web_table_reads_on_its_grid_with_its_merged_cells`; `::a_word_table_keeps_the_blocks_of_each_cell`; `::a_sheet_range_reads_as_its_grid` -- Google Sheets and Excel; `::overlapping_spans_stop_at_the_cell_they_meet` -- the reader, one source at a time | none | verified |
| `PROSE-UI-240` | `IO` | A table that cannot land as a table MUST land as one block or more per cell, in reading order: a table inside a pasted cell, one wider than 64 columns, and one pasted where no table can sit. | this spec section 3 | `ambre_prose::logic::clipboard::html_paste::a_nested_or_too_wide_table_reads_as_its_cells` -- a span of 65, of 1 000 and one past `u32` read as cells, and 64 columns read as a table; `ambre_prose::logic::clipboard::tests::a_table_pasted_inside_a_cell_lands_as_its_cells` | none | verified |
| `PROSE-UI-512` | `IO` | A picture copied and pasted in one document MUST return with its address, its size, its alignment, its alternative text and its caption. | this spec section 3; `PROSE-FEAT-206` | `ambre_prose::logic::clipboard::picture::tests::a_picture_comes_back_whole_and_one_undo_takes_it_away`; `ambre_belt::prose::tests::a_selected_picture_answers_escape_and_delete` -- belt, in a browser | none | verified |
| `PROSE-UI-527` | `IO` | A copied text that holds pictures, pasted in its document or in another, MUST return each one at its place, as one undo item, with its size, its alignment and its two texts. | this spec section 3; `PROSE-UI-107`; `PROSE-FEAT-206` | `ambre_prose::logic::clipboard::picture::tests::a_passage_keeps_its_pictures_in_its_document`; `::a_passage_keeps_its_pictures_in_another_document` -- a file two pictures share is stored once; `ambre_belt::prose::tests::a_cut_passage_pastes_its_picture_into_another_document` -- belt, in a browser | none | verified |
| `PROSE-UI-226` | `IO` | A paste of HTML holding a picture the clipboard also carries MUST land the picture at its place in the text. | this spec section 3 | `ambre_prose::logic::clipboard::picture::tests::a_page_lands_its_pictures_at_their_place` -- a picture in a cell of a pasted table lands after it; `ambre_convert::engine::prose::html_read::picture::tests::a_picture_lands_beside_the_paragraph_that_holds_it`; `::a_picture_takes_the_size_its_page_states`; `ambre_belt::prose::tests::a_pasted_page_and_a_screenshot_land_their_pictures` -- belt, in a browser | none | verified |
| `PROSE-UI-542` | `IO` | A paste from Word MUST take the pictures its HTML names on the disk from its RTF, by their order, only when both hold as many. | this spec section 3; `UI-THREAD-091` | `ambre_convert::engine::prose::html_read::picture::tests::the_rtf_half_gives_word_its_pictures`; `ambre_convert::engine::prose::html_read::rtf::tests::each_picture_of_an_rtf_text_is_read_once_in_order`; `::a_cut_rtf_text_reads_to_its_end` | none | verified |

### 1.2 Copy

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-040` | `POST` | The copied payload MUST be built from the whole selection, never trimmed to what is on screen. | this spec section 3 | `ambre_prose::logic::clipboard::tests::a_copy_covers_the_whole_selection_and_writes_nothing`; `ambre_prose::ui::input_tests::entries::the_copy_of_a_selection_answers_its_whole_text` | none | verified |
| `PROSE-UI-108` | `POST` | The payload MUST carry a plain-text mirror of the selection, readable by an application that knows nothing of Ambre. | this spec section 3 | `ambre_prose::logic::clipboard::tests::a_copy_covers_the_whole_selection_and_writes_nothing` | none | verified |
| `PROSE-UI-222` | `POST` | A copy MUST also write an HTML half that keeps the block types, the lists, the links and the marks, with every character of the text escaped. | this spec section 3 | `ambre_prose::logic::clipboard::tests::the_html_half_alone_pastes_what_the_rich_half_does` | none | verified |
| `PROSE-UI-235` | `FRAME` | The HTML half of a copy MUST NOT write a link target or a family name that fails the check an HTML paste makes of it, nor a colour or a size outside the canonical spelling of its typed mark: the run keeps its text, unmarked by that value. | this spec section 3; `PROSE-UI-234` | `ambre_prose::logic::clipboard::tests::a_peer_mark_value_reaches_the_html_half_only_when_safe` -- a peer writes a `javascript:` link, an overlong `https` link, an overlong family name, colours carrying a declaration and markup, and a size carrying a declaration straight into the document, and the half holds the text with no `href`, `url(` or `style`; `::a_peer_mark_value_is_written_canonical` -- a valid peer colour and size are written canonical | none | verified |
| `PROSE-UI-511` | `POST` | A copy with a picture selected MUST take that picture and no text, and leave it selected. | this spec section 3; `PROSE-UI-241` | `ambre_prose::ui::input_tests::picture_keys::a_copy_takes_the_selected_picture_and_keeps_it_selected` | none | verified |
| `PROSE-UI-516` | `FAIL` | The copy of a picture that left the document MUST be refused by name, and still answered. | this spec section 3; `UI-THREAD-087` | `ambre_prose::logic::clipboard::picture::tests::the_copy_of_a_picture_that_left_is_refused_and_answered` | none | verified |
| `PROSE-UI-522` | `POST` | The copy of a picture MUST be answered at once, and again with its file once fetched, even after its document closed. | this spec section 3 | `ambre_logic::dispatch::tests::a_copied_picture_takes_its_file_after_its_document_closed` -- a fetch that fails leaves the first answer; `::a_copied_passage_fetches_its_files_one_by_one`; `ambre_belt::prose::tests::a_copied_picture_pastes_into_another_document` -- belt, in a browser | none | verified |
| `PROSE-FEAT-460` | `POST` | A viewer's copy of a range or of a picture MUST be answered. | this spec section 3; `ambre-spec-message-bus.md section 2`, the role gate | `ambre_logic::dispatch::tests::a_viewer_copies_text_and_a_picture` | none | verified |
| `PROSE-UI-109` | `FRAME` | A copy MUST NOT write to the document, and MUST NOT move or shrink the selection it read. | derived | `ambre_prose::logic::clipboard::tests::a_copy_covers_the_whole_selection_and_writes_nothing` | none | verified |

### 1.3 Cut

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-044` | `POST` | A cut MUST delete the source range only after the copy has been asked for. | this spec section 3 | `ambre_prose::ui::input_tests::a_cut_copies_before_it_deletes_the_selection` | none | verified |
| `PROSE-UI-110` | `FAIL` | A cut that produced no payload MUST delete nothing, and MUST leave the document as it was. | this spec section 3 | `ambre_prose::ui::input_tests::a_refused_copy_deletes_nothing` | none | verified |
| `PROSE-UI-518` | `POST` | A cut with a picture selected MUST remove that picture, once its copy has been asked for. | this spec section 3; `PROSE-UI-510` | `ambre_prose::ui::input_tests::picture_keys::a_cut_picture_comes_back_by_a_paste_or_by_one_undo`; `ambre_belt::prose::tests::a_selected_picture_answers_escape_and_delete` -- belt, in a browser | none | verified |
| `PROSE-UI-519` | `FAIL` | A cut whose copy of a picture was refused MUST leave the picture in the document and selected. | this spec section 3; `PROSE-UI-110` | `ambre_prose::ui::input_tests::picture_keys::a_cut_whose_copy_was_refused_removes_no_picture` | none | verified |
| `PROSE-UI-530` | `POST` | A deletion of a range of text, a cut included, MUST remove each picture between its two ends. | this spec section 3; `PROSE-101` | `ambre_prose::logic::clipboard::picture::tests::a_deletion_across_pictures_takes_them` -- one undo gives them back; `ambre_belt::prose::tests::a_cut_passage_pastes_its_picture_into_another_document` -- belt, in a browser | none | verified |
| `PROSE-UI-544` | `POST` | A copy, a cut, a deletion or a paste over a Select all MUST take each picture before the first text and after the last. | this spec section 3; `PROSE-UI-167` | `ambre_prose::ui::input_tests::select_all_takes_the_pictures_at_the_edges` -- one undo gives them back; `ambre_prose::logic::clipboard::picture::tests::a_range_from_picture_to_picture_takes_both`; `::a_suggested_deletion_from_picture_to_picture_marks_the_text`; `ambre_belt::prose::tests::a_select_all_takes_the_picture_that_ends_the_document` -- belt, in a browser | none | verified |
| `PROSE-UI-545` | `FRAME` | A selection of the whole text made in any other way MUST NOT take a picture beside it. | this spec section 3; `PROSE-UI-544` | `ambre_prose::ui::input_tests::a_selection_of_the_whole_text_leaves_the_pictures_beside_it` -- a press ends the Select all | none | verified |
| `PROSE-UI-111` | `FRAME` | A cut MUST NOT delete outside the source range, and MUST NOT change the formatting of the text that remains around it. | derived | `ambre_prose::ui::input_tests::a_cut_copies_before_it_deletes_the_selection` | none | verified |

### 1.4 Paste

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-042` | `POST` | A paste MUST take the richest half the clipboard holds: this application's own payload, then the HTML half, then the plain-text mirror. | this spec section 3 | `ambre_prose::logic::clipboard::tests::the_richest_half_the_clipboard_holds_wins`; `::foreign_bytes_paste_as_plain_text` -- the plain-text leg | none | verified |
| `PROSE-UI-043` | `POST` | The kept payload MUST be used only while the system clipboard carries this tab's token; otherwise the pasted content MUST come from the system clipboard (`UI-THREAD-007`). | this spec section 3 | `ambre_prose::ui::input_tests::the_kept_payload_serves_only_its_own_copy` | none | verified |
| `PROSE-UI-221` | `FAIL` | HTML nested deeper than the reader's depth cap MUST paste as its plain-text mirror, and MUST NOT be built into a tree. | this spec section 3 | `ambre_prose::logic::clipboard::html_paste::a_tree_nested_past_the_cap_reads_as_nothing` | none | verified |
| `PROSE-UI-249` | `FAIL` | The depth count MUST count each level the tree builder keeps open, a misnested formatting element and a stray ruby element included. | this spec section 3; `PROSE-UI-221` | `ambre_convert::engine::html::tests::a_misnested_formatting_run_is_too_deep`; `::a_run_of_ruby_elements_counts_outside_a_ruby_alone`; `::the_cap_holds_on_plain_nesting` | none | verified |
| `PROSE-UI-223` | `POST` | A paste of several blocks, or of one typed block, into an empty paragraph MUST give that paragraph the type of the first pasted block. | this spec section 3 | `ambre_prose::logic::clipboard::tests::the_html_half_alone_pastes_what_the_rich_half_does` | none | verified |
| `PROSE-UI-227` | `POST` | The paste-as-plain-text chord and its palette entry MUST insert the plain-text mirror alone, whatever richer half the clipboard holds. | this spec section 4 | `ambre_prose::ui::input_tests::a_plain_paste_carries_the_text_alone`; `ambre_prose::ui::commands::tests::the_context_menu_entries_are_declared_and_left_unbound` | none | verified |
| `PROSE-UI-514` | `POST` | A pasted picture MUST land after the root block that holds the caret, or before a root text the caret starts. | this spec section 3; `PROSE-FEAT-052` | `ambre_prose::logic::clipboard::picture::tests::a_picture_lands_at_the_root_beside_the_caret` -- from a table cell, after the table | none | verified |
| `PROSE-UI-521` | `POST` | A picture pasted into another document MUST be stored there first, then land with its size, its alignment and its two texts. | this spec section 3; `PROSE-FEAT-206` | `ambre_prose::logic::clipboard::picture::tests::another_document_stores_the_picture_then_writes_it` -- one undo takes it back; `ambre_prose::ui::input_tests::picture_keys::typing_goes_on_while_a_pasted_picture_is_stored`; `ambre_belt::prose::tests::a_copied_picture_pastes_into_another_document` -- belt, in a browser | none | verified |
| `PROSE-UI-523` | `POST` | A picture stored for a paste over a selection MUST replace that text where it stands by then, as one undo item. | this spec section 3; `CHROME-184` | `ambre_prose::logic::clipboard::picture::tests::a_stored_picture_replaces_the_selected_text_where_it_moved` | none | verified |
| `PROSE-UI-524` | `FAIL` | A pasted picture that is not stored, or whose place a peer removed, MUST write nothing, and the refusal MUST be named. | this spec section 3; `PROSE-FEAT-318` | `ambre_prose::logic::clipboard::picture::tests::a_picture_not_stored_writes_nothing_and_is_named` | none | verified |
| `PROSE-UI-525` | `FAIL` | The file of a pasted picture MUST be held to the checks of a file the author chose, before any byte leaves. | this spec section 3; `PROSE-FEAT-314`; `PROSE-FEAT-326` | `ambre_prose::logic::clipboard::picture::tests::a_crafted_file_leaves_stripped_or_not_at_all` | none | verified |
| `PROSE-UI-526` | `FAIL` | A copy MUST leave out the files past the copied files bound, and another document MUST refuse a picture alone without its file, by name. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_prose::logic::clipboard::picture::tests::a_file_past_the_bound_stays_out_of_the_copy` -- its own document pastes it still; `::the_files_of_one_copy_share_the_bound` | none | verified |
| `PROSE-UI-513` | `FAIL` | A picture whose copy holds no file MUST be refused by name in another document, and the text the paste would replace MUST stay. | this spec section 3; `ambre-spec-zero-knowledge.md` | `ambre_prose::logic::clipboard::picture::tests::another_document_refuses_a_copied_picture` | none | verified |
| `PROSE-UI-515` | `FAIL` | A pasted picture with no area, or aimed at a band or a note, MUST be refused, and a side past the display bound MUST be held to it. | this spec section 3 | `ambre_prose::logic::clipboard::picture::tests::a_crafted_picture_lands_within_the_bounds_or_not_at_all` | none | verified |
| `PROSE-UI-528` | `FAIL` | A paste MUST leave out a picture it cannot store, land the rest, and tell how many it left out. | this spec section 3; `PROSE-UI-524` | `ambre_prose::logic::clipboard::picture::tests::a_picture_a_paste_cannot_store_is_left_out_and_counted` | none | verified |
| `PROSE-UI-529` | `FRAME` | A paste that lands once its pictures are stored MUST NOT move the caret of an author who typed or left the paragraph meanwhile. | derived | `ambre_prose::logic::clipboard::picture::tests::a_late_paste_leaves_the_caret_of_an_author_who_moved_on` | none | verified |
| `PROSE-UI-531` | `POST` | A text pasted in a block of no root place MUST keep its text there, and its pictures MUST land in their order after the root block that holds it. | this spec section 3; `PROSE-FEAT-052` | `ambre_prose::logic::clipboard::picture::tests::a_passage_in_a_cell_puts_its_pictures_after_the_table` -- a header refuses it before any file leaves; `::a_page_lands_its_pictures_at_their_place` -- the pictures of a pasted table | none | verified |
| `PROSE-UI-532` | `FAIL` | A paste refused for a picture, or that left one out, MUST be told to the author on the screen. | this spec section 3; `PROSE-UI-528` | `ambre_prose::tests::chrome_panel::a_paste_that_lost_a_picture_reaches_the_user` | none | verified |
| `PROSE-UI-541` | `FAIL` | A pasted picture the clipboard names by an address alone MUST NOT be fetched. It MUST be left out and counted, and alone, refused by name. | this spec section 3; `ZK-001`; `PROSE-IO-054` | `ambre_prose::logic::clipboard::picture::tests::a_remote_picture_of_a_page_is_counted_and_never_fetched`; `ambre_convert::engine::prose::html_read::picture::tests::a_remote_picture_is_named_and_never_read` | none | verified |
| `PROSE-UI-543` | `FAIL` | A pasted page MUST leave out each picture file past the pasted files bound. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_convert::engine::prose::html_read::picture::tests::the_files_of_a_page_share_a_bound` | none | verified |
| `PROSE-UI-112` | `FRAME` | A paste MUST NOT change a block outside the range it replaces, and MUST NOT reformat the text that surrounds it. | derived | `ambre_prose::logic::clipboard::tests::a_paste_mid_paragraph_leaves_the_neighbours_alone` | none | verified |

### 1.5 Open the page menu from the keyboard

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-237` | `POST` | The context-menu key and `Shift+F10` MUST open the page menu, so a user without a pointer reaches its entries. | this spec section 3; `CHROME-027` | `ambre_prose::ui::input_tests::the_menu_keys_open_the_page_menu_under_the_caret` -- each key asks for the menu, while a plain `F10` and a `Ctrl` chord stay the browser's; `ambre_belt::prose::tests::the_menu_key_opens_the_page_menu_and_runs_an_entry` -- browser tier: `Shift+F10` opens the menu under the caret with the focus on Cut (`CHROME-179`), and Escape closes it, then Enter on Cut over the last letter selected takes the letter out, Bold runs from the menu over the whole text, and the focus returns to the input pipe each time | none | verified |
| `PROSE-UI-239` | `FRAME` | A menu key MUST NOT send a command, and MUST NOT move the caret or the page. | derived | `ambre_prose::ui::input_tests::the_menu_keys_open_the_page_menu_under_the_caret` -- the sent commands, the caret and the scroll read the same after each key | none | verified |
| `PROSE-UI-238` | `POST` | A page menu opened from the keyboard MUST appear beside a selection, as `CHROME-357` places it, or else under the caret, inside the canvas, or at the centre of the canvas when no caret is on the screen. | this spec section 3; `CHROME-357` | `ambre_prose::ui::input_tests::over_a_selection_the_menu_key_opens_beside_it` -- past the right end of the selected word, at the top of its line; `ambre_prose::ui::input_tests::the_menu_keys_open_the_page_menu_under_the_caret` -- the lower-left corner of the caret the paint drew; `ambre_prose::ui::input_tests::with_no_caret_on_the_screen_the_menu_key_opens_at_the_centre`; `ambre_prose::ui::input_tests::a_caret_past_the_canvas_holds_the_menu_inside_it` | none | verified |

* **Budget.** the HTML read holds the "Prose HTML clipboard import" row of `ambre-spec-budgets.md`.
  A copy walks the selection once and a paste of the other halves is an ordinary insertion; the
  registry budgets neither. What a very large paste costs is in section 6.
* **Boundary.** the system clipboard leaves the application, and it is the one path here that does.
  It carries the user's own selection, already plaintext on their machine; nothing is encrypted,
  nothing is sent, and the host performs the write (`PROSE-UI-041`). The browser's own handling is
  outside Ambre's control, and gates the mirror (`ambre-spec-clipboard.md`).
* **Verification.** 58 `verified`. The Logic rows are host tests over a real
  document, a round trip included; the view rows drive the input queue with a recording sender.
  `PROSE-UI-041`, `PROSE-UI-105` and `PROSE-UI-106` are held by where the types live.

---

## 2. WHAT EACH USER SEES

Two peers, one selection. The last column names the row each line rests on.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| copies three formatted paragraphs, then pastes them lower down | -- | the three paragraphs again, with their formatting | the same text twice, styles kept | none -- `PROSE-UI-107` |
| copies a selection larger than the window | -- | nothing yet | the whole selection on the clipboard, not the visible part | none -- `PROSE-UI-040` |
| cuts a sentence | edits the same sentence at that moment | the deletion and Bob's edit, merged | the sentence gone on both screens, Bob's edit kept where it survived | none -- `PROSE-UI-044` |
| pastes into a text editor outside Ambre | -- | nothing | the plain text of what she copied | none -- `PROSE-UI-108` |
| copies in Ambre, copies again in another application, pastes back | -- | the second copy's text | the other application's text, not the earlier rich payload | none -- `PROSE-UI-043` |
| cuts two paragraphs and the picture between them, then pastes them in another document | -- | here, the deletion; there, the text and the picture, stored again | the passage gone here, and whole there | none -- `PROSE-UI-527`, `PROSE-UI-530` |
| pastes a titled list from a web page | -- | a heading and list items, bold and links kept | the page's structure, in the document's own styles | none -- `PROSE-UI-219` |
| copies in Ambre, pastes into Google Docs | -- | nothing | the headings, lists and formatting she copied | none -- `PROSE-UI-222` |
| pastes a range copied from a sheet, a title cell merged across two columns | -- | a table of the same grid, the title cell one region | the table she copied, its title across both columns | none -- `PROSE-UI-225` |

---

## 3. MODEL

**Containers.** None. A paste writes through the ordinary editing commands, and a copy reads.

**The shared model.** Prose uses the clipboard model of `ambre-spec-clipboard.md`, which is
host-driven and authoritative in the Logic thread. The transport is the application-agnostic
payload of `ambre-bus`:

```rust
/// What crosses to the host, and back. `text` is the plain-text mirror every other
/// application can read, `html` the formatted half other editors read, and `ambre` this
/// application's own bytes, under its private type. `form` says the user asked for the
/// plain text alone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipboardBlob {
    pub text:  String,
    pub html:  Option<String>,
    pub ambre: Option<ClipboardBytes>,
    pub form:  PasteForm,
}
```

**The three steps of a copy.**

1. The view asks the Logic thread for the payload (`PROSE-UI-040`); it serializes nothing
   (`PROSE-UI-105`).
2. The Logic thread walks the selection in the document and answers with the three halves:
   the text, the HTML and the bytes.
3. The host writes all three to the system clipboard on the next frame (`PROSE-UI-041`). The view
   keeps the payload in memory for a paste back into the same tab.

```rust
/// Ask the active view for the payload. `ClipboardWrite::Cut` deletes the source range after
/// the copy (`PROSE-UI-044`).
fn clipboard_write(&mut self, write: ClipboardWrite) -> CopyOutcome;
/// The host calls this after each update: the payload to mirror, when one arrived.
pub fn poll_clipboard(&mut self) -> Option<ClipboardBlob>;
/// A paste, with what the host read. `source` says whether the host's token names this
/// tab's copy (`PasteSource::Own`) or not.
fn paste_clipboard(&mut self, blob: ClipboardBlob, source: PasteSource);
```

**The three outcomes of a paste** (`PROSE-UI-042`). The view sends every half it holds in one
`Paste` command, and the Logic thread takes the first that reads:

| What the host read | What is inserted |
|---|---|
| a payload this application wrote, and its token is still there | the rich content (`PROSE-UI-043`) |
| HTML that yields at least one block | the blocks and marks the reader keeps (`PROSE-UI-219`) |
| anything else | the plain text: one paragraph per line, control characters dropped |

**Reading HTML.** The parse runs in the markup converter module, on the converter thread
(`ARCH-086`, `ARCH-130`). The paste lands once its blocks come back, so a key typed in another
document never waits behind the parse.

A tokenizer pass first measures the nesting depth. A fragment deeper than 128
elements is not built (`PROSE-UI-221`), since the tree builder costs the square of the depth. The
WHATWG tree builder of `html5ever` then fills an arena, which the module walks once, keeping an
allow-list. It answers the blocks of Prose's copy, and the paste checks each mark again.

Blocks are headings, paragraphs, list items (bullet, ordered with its numeral style, to-do), and
code with its language. Marks are the usual character formats, inline code, and http, https and
mailto links. The colour, highlight, size and family of an inline style come too. Each value
passes the same validation a typed mark does. Scripts, styles, hidden elements, SVG and MathML,
embedded objects and Word's list glyphs leave nothing (`PROSE-UI-220`).

The style of a container and a near-black ink
are the page's theme, and set no mark (`PROSE-UI-224`). A PDF viewer's text layer reads as one
paragraph per visual line, as its plain text does.

**Reading a table.** The module lays an outermost table out on its grid, as a browser places its
cells. A covered slot points left or up at its merged cell, so the grid carries no count. The paste
mints that table, and writes each merged cell as one region (`PROSE-UI-225`). The other tables
read as their cells' blocks (`PROSE-UI-240`). Word caps a table at 63 columns, and the cap of 64
bounds what a crafted span can ask for.

**Writing HTML.** The copy writes one element per block, groups consecutive list items into one
list, and escapes every text and attribute value (`PROSE-UI-222`). An empty paragraph at the
paste point takes the first block's type, as Word and Google Docs do (`PROSE-UI-223`).

A peer writes a mark value straight into the document, unchecked, so the copy checks it again.
A link and a family name pass the check a paste makes of them. A colour or a size is written in
its canonical spelling. A value that fails leaves its text unmarked (`PROSE-UI-235`).

All three leave as commands, so the document is written by the Logic thread and the view keeps no
model of what was pasted (`PROSE-UI-013`). Opening a Word or Markdown *file* is a document
import, not a paste (`features/ambre-spec-prose-import-export.md`).

**Why the mirror is checked.** The kept payload is the only full-fidelity source, and it stays
valid only while nothing else has taken the clipboard. Comparing it against the plain text the
host read is what tells the two apart. A copy in another application replaces the text, and the
kept payload is then stale (`PROSE-UI-043`).

**Cut.** A cut is a copy and then a deletion of the source range, in that order and never the
other one (`PROSE-UI-044`). A copy that produced nothing deletes nothing (`PROSE-UI-110`). The
deletion is the ordinary cross-paragraph one
(`features/ambre-spec-prose-text-editing.md section 3`).

**A picture.** A copy with a picture selected takes the picture, and a cut then removes it
(`PROSE-UI-511`, `PROSE-UI-518`). The bytes hold its address, its size, its alignment and its two
texts. The plain text and the HTML hold the caption, or the alternative text without one, so another
application receives that text alone.

The address and the seal of a picture rest on the key of its document. Another document cannot read
the blob, so the copy carries the stored file too. The first answer holds the address alone, and a
paste in the same document waits for nothing. The Logic thread then fetches the file and answers
again (`PROSE-UI-522`). It holds that fetch itself, so the document may close meanwhile. The later
answer never replaces a newer copy (`UI-THREAD-088`).

Another document stores the file as it stores one the author chose. It writes the picture once the
address comes back (`PROSE-UI-521`). Its place and the text it replaces are held as
cursors, which follow the edits made until then (`PROSE-UI-523`). A copy with no file is refused
there (`PROSE-UI-513`).

The files of one copy hold 16 MiB together (`PROSE-UI-526`). Another document then answers that the
picture cannot be pasted, and to insert it from its file.

**A text that holds pictures.** The copy of a range carries each picture between its two ends, as a
block among the text blocks (`PROSE-UI-527`). The Logic thread fetches one file at a time, so a copy
never holds more than its bound. The paste stores each distinct file, and writes nothing until the
last one answers. The whole paste is then one commit.

| The case | What happens |
|---|---|
| a cut, Delete, or typing over the range | removes the pictures between its two ends (`PROSE-UI-530`) |
| Select all, with a picture at an edge of the document | takes that picture too (`PROSE-UI-544`); a selection made by hand leaves it (`PROSE-UI-545`) |
| two pictures of one file | the copy carries it once, and the paste stores it once |
| a picture with no file yet, or not stored | left out and counted; alone, refused (`PROSE-UI-528`) |
| the author types or moves on meanwhile | the paste lands where it was asked, the caret stays (`PROSE-UI-529`) |
| a peer edits around the place, or removes it | the paste follows the place; without one, it is refused (`PROSE-UI-524`) |
| the caret in a table cell or a nested item | the text lands there, the pictures after the root block (`PROSE-UI-531`) |
| the caret in a band or a note | refused before any file leaves |
| suggestion mode | a cut marks the text and leaves the pictures; a paste is refused |
| a viewer | copies the pictures with the text, and pastes nothing |

**The pictures of a pasted page.** A picture splits no paragraph: it lands before one whose text has
not begun, and after any other. The paste then treats it as a copied one (`PROSE-UI-226`).

| The page holds | What lands |
|---|---|
| a file in a `data:` address | the picture, at the size the page states |
| a screenshot, with no text beside it | the picture (`UI-THREAD-090`) |
| an address on the disk, as Word writes | the picture of the RTF, when the browser gives it (`PROSE-UI-542`) |
| any other address | the text; the picture is counted, and no address is fetched (`PROSE-UI-541`) |
| a picture in a cell of a table | the picture, after the table (`PROSE-UI-531`) |
| a picture of one pixel, or with no address | nothing, and nothing is counted |
| a GIF, a WebP or an SVG file | counted: the document stores a PNG or a JPEG alone |
| files past the bound of a page | counted (`PROSE-UI-543`) |

**What the clipboard shows.** The file is in clear there, as copied text is, and another program of
the device may read it. The relay learns nothing of a copy, so each `ZK` rule holds. The paste seals
the file again under the key of the target document (`ambre-spec-zero-knowledge.md`).

A picture sits at the root alone, so the paste splits no text and lands beside the block of the
caret (`PROSE-UI-514`). One undo takes it back.

A payload opens with four bytes of its own, so bytes another Ambre application wrote under the
same clipboard type paste as their plain text. Only the inline formatting travels: a comment or a
suggestion anchor stays in the document it was copied from.

Any page can write those bytes, so a paste reads them as untrusted. It keeps a mark only when its
key is exactly a formatting root, as a copy writes it. The value passes the validation of a typed
mark, and the check an HTML paste makes of a link and a family name. A flag set by a boolean lands
as present, and one cleared by a boolean does not land. Any other mark is dropped
(`PROSE-UI-234`).

A paste of several blocks into a band or a note is refused, as a split there is. A paste of one
line with neither a payload nor HTML is typing, and joins the draft.

**The page menu from the keyboard.** The context-menu key and `Shift+F10` open the page menu
(`PROSE-UI-237`). The view names the point, held inside the canvas. Over a selection, it is beside
the selection, past the right end of its first line (`CHROME-357`). Otherwise it is the lower-left
corner of the drawn caret, or the centre of the canvas (`PROSE-UI-238`).

The key waits for no held input, because the browser's own menu event follows it at once. A plain
`F10` stays the browser's (`TOILE-UI-422`). Closing the menu gives the focus back to the input pipe
(`CHROME-027`).

**Code:** `crates/ambre-prose/src/logic/clipboard/` (the payload, the HTML halves, the copy and
the paste),
`crates/ambre-prose/src/ui/input/clipboard.rs` (the copy, cut and paste inputs), and
`crates/ambre-app/src/host/prose/view.rs` (the host entries).

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the copy chord, or the menu entry | asks for the payload and mirrors it (`PROSE-UI-040`, `PROSE-UI-041`) |
| the cut chord | the same, then deletes the selection (`PROSE-UI-044`) |
| the copy or the cut chord, a picture selected | takes the picture (`PROSE-UI-511`, `PROSE-UI-518`) |
| the paste chord | inserts the rich payload, the HTML, or the plain text (`PROSE-UI-013`, `PROSE-UI-042`) |
| a paste with no selection | inserts at the caret (`PROSE-UI-013`) |
| a paste over a selection | deletes it first, and one undo takes back both (`PROSE-UI-030`, `CHROME-184`) |
| the paste-as-plain-text chord, or its menu entry | inserts the plain text alone, the kept copy ignored too (`PROSE-UI-227`) |
| dropping text into the page | inserts at the drop point (`PROSE-UI-204`) |
| the context-menu key, or `Shift+F10` | opens the page menu beside the selection, or under the caret (`PROSE-UI-237`, `PROSE-UI-238`) |

The legacy chords and the fold of `Ctrl` and `Cmd` are decided for every application in
`1-Foundations/ambre-spec-commands.md section 2`. Prose takes the shared clipboard identities and
their chord lists, and decodes none of them itself.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The Logic thread builds the payload | serializing the selection in the view | it requires the view to hold the document, which is the one thing `PROSE-UI-001` forbids. The document lives on the Logic thread, and that is the only place the whole selection can be read |
| The payload covers the selection, never the window | building the payload from the display list | the display list is culled by construction, so a user selecting forty pages gets what was built for the frame. The loss is invisible until the paste, and then it is silent |
| The host owns the system clipboard | calling the clipboard from the view | browsers grant clipboard access only inside the window a user gesture opens, and that window is the host's event handler. A worker or a view that asks later is refused, and the refusal cannot be retried or reported usefully |
| The clipboard carries plain text, HTML and this application's own bytes | plain text and the private bytes only | a paste from Google Docs, Word or a web page loses every heading, list and link, and a copy into them does too. HTML is the one rich format every browser exposes. The RTF is read for the pictures of a Word copy alone, since Chrome gives it to a paste event and to no other read |
| A remote picture is named and never fetched | fetching the address, by the page or through the relay | the fetch tells its host who pastes, and when. Through the relay, it tells the relay which page the author reads (`ambre-spec-zero-knowledge.md`) |
| HTML is read off the UI thread through an allow-list | sanitizing markup on the UI thread and inserting what survives | the UI thread would parse untrusted content inside the frame budget. An allow-list that emits the document's own blocks and marks keeps nothing it does not know, so no markup survives to be escaped later |
| An arena sink for `html5ever` | `markup5ever_rcdom` | its authors publish it as unofficial and meant for tests, and its reference-counted nodes free a deep tree recursively |
| The kept payload is gated on the mirror | pasting the kept payload whenever there is one | it pastes what the user copied ten minutes ago. The payload in memory is not what the clipboard holds, since another application may have replaced it, and the plain-text mirror is the one field both sides wrote and can compare |
| A menu key opens the page menu at the caret | opening it at the last pointer position | a keyboard user leaves the pointer anywhere, often off the page. The menu then opens far from the text it acts on |
| A merged cell of a pasted table lands as a region | landing each spanned slot as a plain cell | every slot after the span shifts left, so the columns no longer line up. Prose stores a merge as its two corner cells, which a pasted span maps onto exactly |
| The markup module lays out a pasted table's grid | laying the grid out in the Logic thread of the Main instance | the walk that reads the cells already runs in the module, and the Main instance is held to its size ceiling. The paste receives a grid it only writes |
| The copy of a picture carries its file | the paste fetches it from the first document | the Sync worker serves a blob of an open document alone. The paste would open the first one again, from an identifier any page can write on the clipboard. The file also pastes once that document is closed |
| The copy answers twice | one answer, once the file came | a cut and a paste in one document would wait for the network, and fail without it |
| A paste lands once its files are stored | landing the text at once, and each picture as it comes | each picture is then a commit of its own, so one undo takes back one picture. A mark would hold their places in the text, and a peer would see it |
| A paste leaves out what it cannot store | refusing the whole paste | the author loses the text for a picture that the notice names, and pastes again for nothing |
| A cut copies first | deleting and then copying | it loses the content if the copy is refused, with nothing on the clipboard to show for it. The other order makes the failure harmless |
| Importing a file is not a paste | routing a file drop through the paste path | it puts an untrusted document parse on a gesture that has no report. A dropped or opened document needs a parser, a report of what was lost, and a progress path for a large file; a paste has none of those and must not grow them |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A paste from another Ambre application is not ruled on.** The rich half carries this
  application's own shape, so a paste from the whiteboard or the spreadsheet falls back to plain
  text. Making that structure survive is the
  `Cross-app rich paste` Story (`ambre-roadmap.md` POST-V1).
* **Nothing rules on the size of a payload.** A copy of a whole document builds it in memory
  twice, once as text and once as bytes. No rule caps it or says what happens when the system
  clipboard refuses it.
* **The HTML half of a copy holds no picture.** Another application reads the caption of each one,
  or its alternative text. Writing the files there as `data:` addresses is not scheduled.
* **Most pages name their pictures by an address.** A browser and Google Docs put no file beside
  the HTML of a text, so the paste counts those pictures. "Copy image" gives the file.
* **No run pasted from a real Word.** The tests hold a text shaped as its RTF. The Paste button
  reads no RTF, so the pictures of a Word copy are counted there.
* **Firefox carries no picture to another tab.** It refuses the private types (`UI-THREAD-055`), so
  another tab reads the text and the HTML alone. Each picture lands there as its caption, or its
  alternative text without one. In one tab the kept copy serves.
* **A dropped file has no design.** Dropped text is `PROSE-UI-204`; a dropped document is an
  import (`features/ambre-spec-prose-import-export.md`).
