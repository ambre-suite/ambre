# AMBRE -- FEATURE: TOILE POWERPOINT IMPORT

**Type:** Vertical (feature)

> A user receives a PowerPoint deck, or an OpenDocument presentation, and opens it on the board.
> Each slide becomes a frame of the deck, with its notes, and looks as PowerPoint shows it. The
> report names what the board could not hold.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `TOILE-IO`, shared with
`features/ambre-spec-toile-import-export.md`.

### 1.1 The file

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-IO-146` | `IO` | The reader MUST read one slide per slide the presentation lists, in its order, at the slide size it declares. | this spec section 3 | `ambre_pptx::fixtures::every_slide_reads_in_deck_order_with_its_size` -- a file python-pptx wrote and LibreOffice's save of it | none | verified |
| `TOILE-IO-151` | `IO` | A placeholder of a slide MUST take the box and the text style its layout and its master give it. | this spec section 3 | `ambre_pptx::fixtures::a_placeholder_takes_the_box_and_the_style_its_layout_and_master_give_it` | none | verified |
| `TOILE-IO-152` | `IO` | A shape the master or the layout draws MUST land on every slide that shows it. | this spec section 3 | `ambre_pptx::fixtures::a_shape_of_the_master_lands_on_every_slide` | none | verified |
| `TOILE-IO-153` | `IO` | A slide MUST keep the background its chain gives it. | this spec section 3 | `ambre_pptx::fixtures::a_slide_background_reaches_the_slide`; `ambre_toile::logic::interop::deck_import::tests::each_slide_is_a_frame_side_by_side_with_its_background_as_its_fill` | none | verified |
| `TOILE-IO-154` | `IO` | A text MUST land as text a user edits, with its size, its ink and its emphasis. | this spec section 3 | `ambre_pptx::fixtures::a_text_box_keeps_its_own_size_ink_and_emphasis`; `ambre_toile::logic::interop::deck_import::tests::a_painted_shape_takes_its_text_as_its_label`; `::a_text_is_drawn_at_its_slide_size_in_world_units` | none | verified |
| `TOILE-IO-166` | `IO` | A deck the writer of `ambre-pptx` writes MUST read back item by item as it left. | this spec section 3 | `ambre_pptx::read::tests::a_written_deck_reads_back_as_it_left` | none | verified |
| `TOILE-IO-172` | `IO` | Each PowerPoint input fixture, imported, exported and imported again, MUST land as the same deck: frames, titles, notes, sizes, items and bound connectors. | this spec section 3; `TOILE-IO-166`, `TOILE-IO-173` | `ambre_toile::logic::state::import::pptx_tests::every_deck_fixture_lands_the_same_deck_after_an_export_and_an_import` -- the 2 fixtures of the codec, each frame read from the board in paint order, never from the export map | none | verified |
| `TOILE-IO-176` | `IO` | An OpenDocument presentation MUST read as the deck its PowerPoint twin reads, item by item, with the same report. | this spec section 3 | `ambre_pptx::read::odp::tests::an_odp_reads_as_the_deck_its_powerpoint_twin_reads`; `::every_outline_and_turn_reads_as_its_twin`; `::what_the_deck_cannot_hold_is_named_as_the_powerpoint_reader_names_it` -- the twin is the file the writer of `ambre-pptx` writes from the same deck | none | verified |
| `TOILE-IO-178` | `IO` | The master page of an OpenDocument presentation MUST give each page its shapes, its background, and the box and the text style of its title. | this spec section 3 | `ambre_pptx::read::odp::tests::the_master_page_gives_its_shapes_its_background_and_its_title_style` | none | verified |

### 1.2 Open the deck on the board

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-IO-147` | `POST` | Each slide MUST land as a frame at the end of the deck, in file order, named by its title. | this spec section 3 | `ambre_toile::logic::state::import::pptx_tests::each_slide_lands_as_a_frame_of_the_deck_in_order` | none | verified |
| `TOILE-IO-148` | `POST` | The speaker notes of a slide MUST reach the notes of its frame, line by line. | this spec section 3 | `ambre_pptx::fixtures::speaker_notes_reach_their_slide_line_by_line`; `ambre_toile::logic::state::import::pptx_tests::the_notes_of_each_slide_reach_its_frame` | none | verified |
| `TOILE-IO-149` | `POST` | A frame MUST hold every item its slide shows. | this spec section 3 | `ambre_toile::logic::state::import::pptx_tests::each_frame_holds_what_its_slide_shows` | none | verified |
| `TOILE-IO-150` | `POST` | An item MUST keep its place on the slide and its turn, a member of a group included. | this spec section 3 | `ambre_pptx::fixtures::a_group_lands_ungrouped_with_its_members_in_place`; `ambre_toile::logic::interop::deck_import::tests::a_turned_item_keeps_its_turn` | none | verified |
| `TOILE-IO-155` | `POST` | A connector bound to two shapes MUST land bound to the same two shapes. | this spec section 3 | `ambre_pptx::fixtures::a_connector_holds_on_to_the_shapes_it_joins`; `ambre_toile::logic::interop::deck_import::tests::a_painted_shape_takes_its_text_as_its_label` | none | verified |
| `TOILE-IO-156` | `POST` | A PNG or a JPEG picture MUST land as a picture, and a video as its poster frame. | this spec section 3 | `ambre_pptx::fixtures::png_and_jpeg_pictures_land_and_a_video_lands_as_its_poster` | none | verified |
| `TOILE-IO-157` | `POST` | A picture that several slides show MUST land as one blob. | this spec section 3; `features/ambre-spec-toile-media.md section 1` | `ambre_toile::logic::interop::deck_import::tests::a_picture_on_every_slide_is_one_blob` | none | verified |
| `TOILE-IO-158` | `POST` | A SmartArt diagram, a chart, a table, an animation or a video MUST land as a picture or be named in the report. | this spec section 3; `INTEROP-003` | `ambre_pptx::fixtures::what_the_deck_cannot_hold_is_named_in_the_report`; `ambre_toile::logic::state::import::pptx_tests::the_report_names_what_the_board_could_not_hold` | none | verified |
| `TOILE-IO-174` | `POST` | A table MUST land as one shape per cell, at its place in the grid, with its text a user edits. | this spec section 3; `TOILE-IO-154` | `ambre_pptx::fixtures::a_table_lands_as_its_cells_and_a_chart_as_a_chart`; `ambre_pptx::read::tests::a_table_lands_as_one_shape_per_cell_in_its_grid`; `ambre_toile::logic::state::import::pptx_tests::each_frame_holds_what_its_slide_shows` | none | verified |
| `TOILE-IO-175` | `POST` | A chart of a kind the board does not draw MUST land as a text a user edits of its title and the values its file caches, and be named in the report. | this spec section 3; `INTEROP-003`; `CHART-034` | `ambre_pptx::read::tests::a_chart_of_a_foreign_kind_lands_as_the_text_of_its_cached_values`; `::a_chart_without_its_part_is_named_as_dropped` | none | verified |
| `TOILE-IO-230` | `POST` | A chart of a kind the board draws MUST land as a chart, its values in the table the user edits. A line past the bound of that table MUST be named as dropped. | this spec section 3; `CHART-030`; `INTEROP-003` | `ambre_toile::logic::interop::chart_file::tests::the_series_of_a_file_share_the_labels_of_the_first_one`; `::the_series_of_a_scatter_keep_their_own_x`; `::a_table_stops_at_its_bound`; `ambre_toile::logic::state::import::pptx_tests::a_chart_of_each_kind_comes_back_from_a_deck`; `::a_chart_of_another_program_lands_with_its_values` | none | verified |
| `TOILE-IO-159` | `POST` | A slide transition MUST fall back to the transition of the deck, and the report MUST name it as approximated. | this spec section 3; `features/ambre-spec-toile-presentation.md section 3` (`TOILE-FEAT-028`) | `ambre_pptx::fixtures::what_the_deck_cannot_hold_is_named_in_the_report`; structural -- the deck model holds no transition per slide and the frame plays the one the deck configures | none | verified |
| `TOILE-IO-160` | `POST` | Each construct the reader names MUST reach the report the user reads. | this spec section 3; `TOILE-IO-022` | `ambre_toile::logic::interop::deck_import::tests::the_report_of_the_reader_joins_the_report_of_the_map` | none | verified |
| `TOILE-IO-168` | `FAIL` | Given a picture the board cannot decode, the import MUST land nothing in its place and name it in the report. | this spec section 3; `INTEROP-003` | `ambre_pptx::read::tests::a_picture_of_another_encoding_is_named_as_dropped`; `ambre_toile::logic::interop::deck_import::tests::a_jpeg_without_its_thumbnail_is_named_as_dropped` | none | verified |
| `TOILE-IO-169` | `POST` | A connector with a free end MUST land as a line between its two ends, named as approximated. | this spec section 3 | `ambre_toile::logic::interop::deck_import::tests::a_connector_with_a_free_end_lands_as_a_line` | none | verified |
| `TOILE-IO-170` | `POST` | A text that lands as a text element MUST keep its alignment and its place in height. | this spec section 3; `TOILE-IO-215` | `ambre_toile::logic::interop::deck_import::tests::a_text_keeps_its_side_and_its_place_wherever_it_lands` -- a centred text box and the text of a line at the bottom | none | verified |
| `TOILE-IO-203` | `POST` | The text of a closed shape that a fill or a line paints MUST land as its label, with its size, its ink, its emphasis, its alignment and its place in height. | this spec section 3; `features/ambre-spec-toile-elements.md`, `TOILE-309`, `TOILE-310` | `ambre_toile::logic::interop::deck_import::tests::a_painted_shape_takes_its_text_as_its_label` -- the label, its size, its ink and its weight, no text element, and no report entry; `::a_text_keeps_its_side_and_its_place_wherever_it_lands` -- a label at the top left; `ambre_toile::logic::state::import::pptx_tests::a_shape_label_leaves_in_its_shape_and_comes_back_as_its_label` -- through the reader, from a file the writer wrote | none | verified |
| `TOILE-IO-204` | `POST` | The text of a shape with no area to hold a label, and of a box no paint draws, MUST land as a text element, in the box its file gives it. | this spec section 3; `TOILE-IO-203` | `ambre_toile::logic::interop::deck_import::tests::a_text_keeps_its_side_and_its_place_wherever_it_lands` -- the text of a line and a centred text box | none | verified |
| `TOILE-IO-220` | `POST` | Each run and each paragraph of a file MUST land in the look its chain gives it: its own, then the list style of its level, up to the master. | this spec section 3 | `ambre_pptx::read::text::tests::a_paragraph_takes_its_marker_and_its_look_from_the_chain`; `ambre_pptx::fixtures::a_body_placeholder_keeps_its_bold_line_and_its_bullets` -- two real writers; `ambre_pptx::read::odp::tests::the_looks_of_a_text_read_run_by_run_and_paragraph_by_paragraph` -- the OpenDocument reader | none | verified |
| `TOILE-IO-224` | `POST` | The text colour a shape style names MUST come before the default of the document and of the master. | this spec section 3; `TOILE-IO-220` | `ambre_pptx::read::text::tests::the_colour_of_the_shape_style_comes_before_the_default_of_the_document` -- a list style of the shape and a run come before both, and a style of no colour leaves the default | none | verified |
| `TOILE-IO-221` | `POST` | A link, a highlight, a superscript and a list that starts past one MUST be named as approximated, once a text. | this spec section 3; `INTEROP-003` | `ambre_pptx::read::text::tests::a_link_and_a_list_that_starts_past_one_are_named`; `ambre_pptx::read::odp::tests::what_the_deck_cannot_hold_is_named_as_the_powerpoint_reader_names_it` | none | verified |
| `TOILE-IO-164` | `POST` | The whole deck MUST be one undo step. | this spec section 3; `TOILE-IO-001` | `ambre_toile::logic::state::import::pptx_tests::one_undo_takes_the_whole_deck_back` | none | verified |
| `TOILE-IO-165` | `POST` | The deck MUST land where the user dropped the file. | this spec section 4; `TOILE-IO-023` | `ambre_toile::logic::state::import::pptx_tests::the_deck_lands_on_the_drop_point`; `ambre_app::shell::toile_files::a_presentation_dropped_is_sent_with_the_point_of_the_drop` -- wasm tier, on a whole page, two drops leave with the format and the point of each | none | verified |
| `TOILE-IO-167` | `POST` | The import picker and a drop MUST accept a PowerPoint file. | this spec section 4; `TOILE-IO-098` | `ambre_toile::ui::interop::tests::every_format_a_converter_reads_is_accepted`; `::the_picker_offers_only_what_the_gate_accepts` | none | verified |
| `TOILE-IO-177` | `POST` | An OpenDocument presentation MUST land on the board as its PowerPoint twin lands, and the report MUST name the format the user opened. | this spec section 3; `TOILE-IO-176` | `ambre_toile::logic::state::import::pptx_tests::an_odp_lands_on_the_board_as_its_powerpoint_twin`; `ambre_convert::engine::office_tests::an_odp_reads_through_the_module_as_a_deck`; `ambre_app::shell::toile_files::a_presentation_dropped_is_sent_with_the_point_of_the_drop` -- wasm tier, a file the browser names no type for leaves as an OpenDocument presentation | none | verified |
| `TOILE-IO-180` | `POST` | The import picker and a drop MUST accept an OpenDocument presentation. | this spec section 4; `TOILE-IO-098` | `ambre_toile::ui::interop::tests::every_format_a_converter_reads_is_accepted`; `::the_picker_offers_only_what_the_gate_accepts` | none | verified |
| `TOILE-IO-161` | `FAIL` | Given a file the reader cannot read, the import MUST create nothing and leave the board as it was. | this spec section 3; `TOILE-IO-073` | `ambre_toile::logic::state::import::pptx_tests::a_broken_file_imports_nothing`; `ambre_pptx::read::tests::bytes_that_are_no_package_are_refused`; `::a_package_of_another_document_is_refused`; `::a_presentation_of_no_slide_is_refused` | none | verified |
| `TOILE-IO-163` | `FAIL` | Given a part that declares a document type or nests past the bound, the reader MUST refuse the file whole. | this spec section 3; `INTEROP-002` | `ambre_pptx::read::tests::a_part_that_declares_a_document_type_is_refused`; `::a_part_nested_past_the_bound_is_refused`; `::malformed_parts_read_to_an_error` | none | verified |
| `TOILE-IO-162` | `FAIL` | Given a deck whose masters, flattened onto every slide, pass the bound of the reader or of the board, the import MUST refuse the file whole. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_pptx::read::tests::a_master_that_flattens_past_the_item_bound_is_refused`; `ambre_toile::logic::interop::deck_import::tests::a_deck_past_the_element_bound_is_refused_whole` | none | verified |
| `TOILE-IO-193` | `FAIL` | Given a part that builds a tree past its node or attribute bound, the reader MUST refuse the file whole. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_pptx::read::tests::a_part_past_the_node_bound_is_refused` | none | verified |
| `TOILE-IO-194` | `FAIL` | Given a deck whose text, flattened onto every slide, passes the text bound, the reader MUST refuse the file whole. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_pptx::read::tests::a_master_text_that_flattens_past_the_text_bound_is_refused`; `ambre_pptx::read::odp::tests::space_marks_past_the_text_bound_are_refused_in_notes_and_shapes` -- the spaces of an ODP paragraph count as they are written, and the notes of a slide count | none | verified |
| `TOILE-IO-195` | `POST` | The reader MUST match each placeholder, relationship and chart category by a lookup, never by a scan per item. | this spec section 3 | `ambre_pptx::read::tests::many_placeholders_match_their_layout_by_lookup` | none | verified |
| `TOILE-IO-179` | `FAIL` | Given an OpenDocument package of another document, of no page, with a part that declares a document type or nests past the bound, or whose master pages flatten past the bound, the reader MUST refuse the file whole. | this spec section 3; `INTEROP-002` | `ambre_pptx::read::odp::tests::bytes_that_are_no_package_are_refused`; `::a_package_of_another_document_is_refused`; `::a_presentation_of_no_page_is_refused`; `::a_part_that_declares_a_document_type_is_refused`; `::a_part_nested_past_the_bound_is_refused`; `::a_master_that_flattens_past_the_item_bound_is_refused` | none | verified |
| `TOILE-IO-171` | `FRAME` | An import of a deck MUST NOT change an element, or a slide of the deck, the board already held. | this spec section 3; `TOILE-IO-071` | `ambre_toile::logic::state::import::pptx_tests::a_deck_leaves_the_board_it_lands_on_alone` | none | verified |

* **Budget.** none of its own yet: the import of a deck rides the sliced apply of
  `TOILE-IO-028`, and no row of `ambre-spec-budgets.md section 1` names a deck import. The reader
  joins the Office module, held to its row of `ambre-spec-budgets.md section 5`.
* **Boundary.** none of its own. The reader runs in the Office module, which imports no
  capability (`ARCH-079`), and each picture leaves as ciphertext (`TOILE-IO-068`).
* **Verification.** 43 `verified`. Two real writers hold the PowerPoint reader, and the board holds
  the deck through the Office engine the host links in place. The OpenDocument reader is held to its
  PowerPoint twin by packages a test writes in the markup of LibreOffice Impress. No file Impress
  saved holds it yet.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| opens a deck of three slides | watches | three frames, at the end of the deck (`TOILE-IO-147`) | the three frames, and the deck panel lists them | `logic::state::import::pptx_tests::each_slide_lands_as_a_frame_of_the_deck_in_order` |
| opens a deck, then undoes | watches | the board as before (`TOILE-IO-164`) | the frames leave in one step, on both boards | `logic::state::import::pptx_tests::one_undo_takes_the_whole_deck_back` |
| opens a broken file | watches | nothing (`TOILE-IO-161`) | an error on Alice's screen and no change on Bob's | `logic::state::import::pptx_tests::a_broken_file_imports_nothing` |

---

## 3. MODEL

**Containers.** This feature owns none. It writes the element, connector, layer, media and
presentation containers through the shared import path (`features/ambre-spec-toile-import-export.md
section 3`).

**Two halves, two crates.** The reader lives in `ambre-pptx`, behind its `codec` feature, and runs in
the Office converter module. It answers the deck model the writer reads, plus a report of its own.
The map onto the board lives in `ambre-toile`, beside the PowerPoint export. The OpenDocument reader
sits beside the PowerPoint reader in `ambre-pptx`. It answers the same deck and the same report, so
it shares the map whole.

```rust
// ambre_pptx, behind the `codec` feature
pub fn read(bytes: &[u8]) -> Result<ImportedDeck, PptxError>;
pub fn read_odp(bytes: &[u8]) -> Result<ImportedDeck, PptxError>;
pub struct ImportedDeck { pub deck: Deck, pub report: DeckReport }

// ambre_toile::logic::interop
pub fn import_deck(read: &ImportedDeck, thumbs: &[Option<Pixels>], format: FileFormat,
                   limits: &Limits) -> Result<ImportBatch, ImportError>;
```

**What each construct becomes:**

| In the file | On the board | Outcome in the report |
|---|---|---|
| a slide | a frame of the slide size, at the end of the deck, its background as its fill | carried |
| the notes page | the notes of its frame | carried |
| a placeholder | its text, in the box and the style of its layout and master | carried |
| a shape of the master or the layout | the same shape on each slide that shows it | carried |
| a rectangle, an ellipse, a triangle, a line, a rounded rectangle | the shape of the same name | carried |
| a diamond, a parallelogram, a hexagon, a can, and the decision, the data, the preparation and the magnetic disk of a flow chart | a diamond, a parallelogram, a hexagon or a cylinder (`TOILE-IO-223`) | carried; approximated when its slant or its lid is over half a point from the one the board draws |
| a custom geometry | a vector path | carried |
| the text of a painted closed shape | the label of the shape | carried |
| the text of any other shape | a text element above the shape | carried |
| a picture, PNG or JPEG | a picture, one blob per distinct picture | carried |
| a connector bound to two shapes | a connector between them | carried |
| a group | its members, ungrouped | approximated |
| the runs of a text, the alignment of each paragraph, its bullet or its number, the place in height | the same | carried |
| a line break inside a paragraph | a break that opens no paragraph | carried |
| a link, a highlight, a superscript, a list that starts past one | the text without it | approximated |
| a gradient, a pattern or a picture fill | its first colour | approximated |
| a preset outline the model lacks | its box | approximated |
| a video, an embedded object | its poster frame, its preview | approximated |
| a transition | the transition of the deck | approximated |
| a connector with a free end | a line | approximated |
| a table | a rectangle per cell, its text above it, a thin grid where the cell names no border | approximated |
| a chart of a kind the board draws | a chart with its values and its settings, over the background of the slide (`TOILE-IO-230`) | carried; a 3D one draws flat, approximated |
| a chart of another kind | a box of its title and the values its file caches, one line per series (`TOILE-IO-175`) | approximated; dropped when the file caches none |
| a series past the lines a chart holds | its first lines | dropped, and named |
| SmartArt | the picture of its fallback, or nothing | approximated or dropped |
| an animation, an audio clip, an ink drawing | nothing | dropped |
| a picture of another encoding | nothing | dropped |

**Steps, on an import:**

1. the Office module opens the package under the bounds of `ambre-opc`, and reads the slide list
   of the presentation part. Each part builds its tree under the tree row of
   `ambre-spec-budgets.md section 6` (`TOILE-IO-193`);
2. per slide, it follows the layout, then the master, then the theme. It resolves each colour
   through the colour map of the master and the scheme of the theme;
3. it lays the shapes of the master, then of the layout, then of the slide, unless one of them hides
   the master's. A placeholder takes each property from the first level of its chain that sets it.
   The flattened deck holds its items, its pictures and its text under three bounds
   (`TOILE-IO-162`, `TOILE-IO-194`);
4. it reads the notes page, and records each construct the deck cannot hold. It decodes the
   thumbnail of each picture, since the Main instance links no picture decoder (`ARCH-078`);
5. an OpenDocument presentation takes the same steps over its own index: the master page of each
   page, then the parent chain of each style. Each length lands on the grid of English Metric Units.
   Each turn lands on the grid of a 60 000th of a degree. A file thus reads as its PowerPoint twin;
6. the map lays the frames side by side, one point to one world unit, and turns each item into a
   create. The frames, their members, their titles and their notes are units of the sliced apply.

**Code:**

* `crates/ambre-pptx/src/read/mod.rs` -- the reader and its flattening;
* `crates/ambre-pptx/src/read/graphic.rs` -- a table as its cells;
* `crates/ambre-pptx/src/read/chart.rs` -- a chart as a chart, or as the text of its values;
* `crates/ambre-pptx/src/read/style.rs` -- the theme, the colour map and the text style chain;
* `crates/ambre-opc/src/dom.rs` -- the XML tree of one part;
* `crates/ambre-pptx/src/read/odp/` -- the OpenDocument reader, its style chains and its paths;
* `crates/ambre-pptx/src/report.rs` -- the report every presentation reader writes;
* `crates/ambre-convert/src/engine/mod.rs` -- the `ReadPptx` and `ReadOdp` conversions of the Office
  module;
* `crates/ambre-toile/src/logic/interop/deck_import.rs` -- the map onto the board;
* `crates/ambre-toile/src/logic/state/import_apply.rs` -- the frame units of the apply.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| a PowerPoint file dropped on the board | the Office module reads it, and the deck lands at the drop point (`TOILE-IO-165`) |
| the Ambre menu's import entry | the picker offers `.pptx` and `.odp`, and the deck lands in the middle of the viewport (`TOILE-IO-225`, `TOILE-IO-167`, `TOILE-IO-180`) |
| an OpenDocument presentation dropped on the board | the Office module reads it as the deck its PowerPoint twin reads (`TOILE-IO-177`) |

| Event | Behaviour |
|---|---|
| the first import of a session | waits for the Office module, which the Sync worker fetches once (`ARCH-081`) |
| an import that landed | the shared notice says how many elements arrived, and what was dropped (`TOILE-IO-022`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The reader flattens the master onto each slide | a master of the board, shared by its frames | the board has no master. A frame holds its own elements, so an inherited shape must exist on each frame to be seen there |
| The reader answers the deck model the writer reads | a reader model of its own | the OpenDocument reader would need a third model, and the map onto the board could not be shared |
| A background becomes the fill of the frame | a rectangle under every item | a rectangle that fills the frame takes every click on the slide, and the frame already paints a fill |
| The Office module decodes the thumbnails | a decode on the converter thread per picture | each picture would cost a round trip of its own, and the import would hold until every answer came back |
| The OpenDocument reader lands each length and each turn on the grid of a PowerPoint part | the exact value of the file | the same presentation saved twice would land as two decks a few millionths of a point apart, and no rule could hold one to the other |
| One point is one world unit | the slide fitted to a fixed frame width | the export writes a frame at one point per world unit (`TOILE-IO-173`), so the round trip keeps its geometry |
| Each input fixture is imported, exported and imported again, and the two decks are compared as stored data (`TOILE-IO-172`) | comparing the bytes of the file read with the bytes of the file written | the zip order, the part names, the ids and the namespace prefixes differ with no defect. A byte comparison fails on each of them and holds nothing a user reads |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A group lands ungrouped.** The board rebuilds groups for SVG, and the reader flattens them.
* **A text carries one style.** A body of several runs takes the first run's style, and the
  alignment of a text is lost, as the board's text has none.
* **A SmartArt diagram lands as nothing** unless the file carries a fallback picture. It is named.
* **A table loses its style.** A cell keeps its own fill and border, but the reader resolves no table
  style.
* **A picture crop is not read.** The whole picture fills the box of the cropped one.
* **The deck import has no budget row.** No bench reads it.
* **The reader owns a third XML tree.** The Word and OpenDocument codecs each own one.
* **An OpenDocument custom shape whose path holds a formula or an arc lands as its box.** A path of
  plain points reads, as does each preset the model holds. Each such box is named.
* **An OpenDocument shape of a flow chart lands as a vector path**, its text above it. The reader maps
  the presets of PowerPoint alone (`TOILE-IO-223`).
* **An OpenDocument picture held inline as base64 is not read.** It is named as a picture in an
  unread format.
* **An OpenDocument opacity, a size in percent and a text that shrinks to fit are not read.** The
  colour lands opaque, the size falls back to the chain, and the text keeps its size.
