# AMBRE -- FEATURE: PAGE RENDERING

**Type:** Vertical (feature)

> What a page looks like on the canvas. The text of every visible block, the caret, the selections,
> the remote carets and the inline highlights, painted from runs the engine shaped once. The same
> drawing code produces the exported PDF.

Nothing painted here is shared state. The runs come from the document, and the colours come from
the theme, the paper and the marks. A repaint writes nothing back. There is no two-peer table below.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-006` | `INV` | A full text layout or a table-of-contents recompute MUST NOT run in the UI thread: both arrive already computed. | this spec section 2; `features/ambre-spec-prose-pagination.md` | `ambre_logic::dispatch::tests::the_view_draws_a_layout_the_logic_thread_computed` | none | verified |
| `PROSE-UI-113` | `INV` | A shaped run handed from the side that shapes to the side that draws MUST NOT carry a GPU handle or any other handle bound to one thread. | this spec section 4 | `ambre_prose::logic::layout::run::tests::a_shaped_layout_moves_to_another_thread_and_draws_there` | none | verified |
| `PROSE-UI-114` | `INV` | Resolving the position under a pointer MUST read the runs already shaped, never shaping a block. | this spec section 4 | `ambre_prose::ui::hit::tests::a_block_never_painted_resolves_a_point_off_its_shaped_runs` | none | verified |
| `PROSE-UI-172` | `INV` | A block that was culled and never painted MUST resolve a position like any other. | this spec section 4 | `ambre_prose::ui::hit::tests::a_block_never_painted_resolves_a_point_off_its_shaped_runs` | none | verified |
| `PROSE-UI-236` | `INV` | A point on a block whose run the Logic thread dropped and shaped again MUST resolve to the position it resolved to before the drop. | this spec section 2; `features/ambre-spec-prose-pagination.md section 2` | `ambre_prose::ui::hit::tests::a_block_whose_run_was_dropped_resolves_a_point_as_before` -- the view goes to the end of a long document and back, and the points of the first block land on the same offsets | none | verified |
| `PROSE-UI-019` | `INV` | The run cache MUST be bounded: it MUST evict rather than grow with the document. | this spec section 2 | `ambre_prose::ui::cache::tests::the_run_painted_least_recently_is_the_one_dropped`; `ambre_prose::ui::paint::tests::the_run_cache_stays_bounded_over_a_long_scroll` | none | verified |
| `PROSE-UI-018` | `INV` | Block drawing MUST be written once against the drawing surface: the screen and the PDF MUST NOT be two implementations. | this spec section 2; `ambre-spec-drawing-surface.md section 2` | `ambre_prose::ui::paint::tests::a_long_document_builds_only_the_pages_around_the_canvas` | none | verified |
| `PROSE-UI-017` | `INV` | Partial repaint MUST use the shared content-repaint contract; a second repaint mechanism MUST NOT exist beside it. | this spec section 2; `ambre-spec-frame.md section 2` | not built | unbuilt -- lands with the `One repaint contract` Story (`ambre-roadmap.md` E8) | unimplemented |
| `PROSE-UI-014` | `INV` | Every colour drawn MUST come from the generated theme tokens, from the paper or from a colour the document stores; a literal colour MUST NOT appear in render code. | this spec section 3; `ambre-spec-design-tokens.md` | `ambre_prose::ui::paint::tests::every_colour_comes_from_the_palette_or_a_peer` | none | verified |
| `PROSE-UI-255` | `INV` | A page MUST be drawn with the same ink and rules in either theme and in a print, and a theme switch MUST NOT change what a page prints or exports; the ink MUST read on each sheet at the AA ratio for body text. | this spec section 3; `PROSE-UI-302` | `ambre_prose::ui::walk::tests::the_paper_is_the_same_on_screen_in_either_theme_and_in_print` -- a page built from any theme colours and the print palette share the paper, and the ink reads at 4.5 to 1 or more; `ambre_prose::ui::walk::tests::the_dark_ground_shows_the_cream_of_the_mockup_and_no_print_reads_it` -- the dark-ground sheet keeps the ink and the rules, and the ink reads at 14 to 1 on it; type-level -- the constructors of a page palette take the theme colours and a ground alone, so no theme colour reaches the sheet, its ink or its rules, and the print palette names no ground | none | verified |
| `PROSE-UI-115` | `OBS` | A visible page MUST be drawn with its sheet, the blocks the layout places on it, and the header, the footer and the footnote band the layout carries for it. | this spec section 2 | `ambre_prose::ui::paint::tests::a_page_carries_its_bands_and_its_footnotes_below_a_separator` | none | verified |
| `PROSE-UI-703` | `OBS` | A horizontal rule MUST be drawn as one line across its column. | this spec section 2; `PROSE-UI-115` | `ambre_prose::ui::input_tests::object::a_rule_is_drawn_and_a_selected_object_shows` | none | verified |
| `PROSE-UI-116` | `OBS` | A block the layout breaks across two pages MUST be drawn on both: the continuation MUST NOT be left out. | this spec section 2 | `ambre_prose::ui::paint::tests::a_block_split_across_two_pages_is_drawn_on_both` | none | verified |
| `PROSE-UI-117` | `OBS` | A selection MUST be drawn under the glyphs it covers, and an inline highlight over them. | this spec section 2 | `ambre_prose::ui::paint::tests::selections_go_under_the_glyphs_and_highlights_over_them` | none | verified |
| `PROSE-UI-118` | `OBS` | A remote caret and its label MUST NOT hide local text: they MUST be drawn after the glyphs of the page. | this spec section 2 | `ambre_prose::ui::paint::tests::a_remote_caret_is_painted_after_every_glyph_of_its_page` | none | verified |
| `PROSE-UI-207` | `OBS` | A bold or italic mark MUST reach the glyphs of the text it covers. | this spec section 2 | `ambre_prose::logic::marks::tests::a_bold_or_italic_mark_reaches_the_glyphs` | none | verified |
| `PROSE-UI-209` | `OBS` | An underline or strike-through mark MUST be drawn across the text it covers. | this spec section 2 | `ambre_prose::ui::paint::tests::an_underline_and_a_strike_through_are_drawn_across_their_text` | none | verified |
| `PROSE-UI-210` | `OBS` | A size, font or colour mark MUST reach the glyphs of the text it covers. | this spec section 2 | `ambre_prose::logic::marks::tests::a_size_or_font_mark_reaches_the_glyphs`; `ambre_prose::ui::paint::tests::a_colour_mark_draws_its_glyphs_and_their_line_in_its_colour` | none | verified |
| `PROSE-UI-280` | `OBS` | A highlight mark MUST be drawn under the glyphs of the text it covers, and on screen under the local selection too. | this spec section 2 | `ambre_prose::ui::paint::tests::a_highlight_mark_goes_under_the_selection_and_the_glyphs`; `ambre_belt::prose::tests::a_highlight_picked_in_the_panel_reaches_the_screen` -- a green picked in the panel shows left of the caret | none | verified |
| `PROSE-UI-283` | `OBS` | A table cell fill MUST be drawn under the glyphs the cell holds, and on screen under the local selection too. | this spec section 2 | `ambre_prose::ui::paint::tests::a_cell_fill_goes_under_the_selection_and_a_print_still_fills_it` | none | verified |
| `PROSE-UI-285` | `OBS` | A new document MUST set its body in Noto Serif at 11 points and its headings in Noto Sans, and its style Body MUST give the 9 points after each paragraph. | this spec section 3, the defaults of a new document; `chrome-audit-2026-12-01.md section 10`; `PROSE-UI-261`; `PROSE-UI-266`; `PROSE-038` | `ambre_prose::logic::selection::tests::a_new_document_takes_the_serif_body_the_spacing_and_the_margins` -- the two fonts, 9 points in Body, none stored by the first paragraph nor by the one a split makes, and no undo retracts them; `ambre_prose::logic::spacing::tests::a_change_of_body_moves_each_paragraph_of_a_new_document` -- 12 points in Body show under each paragraph; `ambre_prose::logic::clipboard::tests::a_pasted_paragraph_takes_the_space_of_its_new_document` -- a paste brings no space of its own; `ambre_logic::dispatch::tests::a_created_prose_document_holds_the_defaults_in_its_first_stored_state` -- the first state the local store takes holds the serif body | none | verified |
| `PROSE-UI-394` | `OBS` | In a new document, a heading made from a body paragraph MUST hold 10.5 points after it, and a paragraph made from such a heading MUST hold the 9 points of the body. | this spec section 3, the defaults of a new document; `PROSE-UI-285` | `ambre_prose::logic::blocks::tests::a_heading_of_a_new_document_takes_its_own_space_after` -- a seeded paragraph made a heading reads 10.5 points after it, made a paragraph again reads 9, and a block with no default space gets none; `ambre_prose::logic::spacing::tests::a_block_keeps_its_space_through_each_kind_and_back` -- the style list does the same, and a quote keeps 9 points; `ambre_prose::logic::spacing::tests::a_paragraph_that_stores_its_space_keeps_storing_it` -- a paragraph of an earlier release | none | verified |
| `PROSE-UI-748` | `INV` | In a new document, a heading and a quote MUST take the space after them from their style, and store none. | this spec section 3, the defaults of a new document; `PROSE-UI-394`; `PROSE-UI-722` | `ambre_prose::logic::spacing::tests::a_block_keeps_its_space_through_each_kind_and_back` -- a heading and a quote store nothing; `ambre_app::shell::prose_look::the_panel_reads_the_look_a_heading_gives` -- wasm tier, the panel names nothing as set here | none | verified |
| `PROSE-UI-754` | `OBS` | In a new document, two items of one list MUST stand with no space between them, and the last one MUST keep the 9 points of the body before a paragraph. | this spec section 3, the defaults of a new document; `PROSE-UI-752` | `ambre_prose::ui::input_tests::entries::the_items_of_a_new_document_stand_close` -- the lines on the page, as items and as paragraphs | none | verified |
| `PROSE-UI-738` | `OBS` | In a new document, a paragraph a command makes in a table cell, a note, a header or a footer MUST show no space after it. | this spec section 3, the defaults of a new document; `PROSE-UI-285` | `ambre_prose::logic::spacing::tests::a_cell_a_note_and_a_band_store_no_space_below` -- each stores zero, and stores nothing where Body gives no space; `ambre_prose::logic::clipboard::tests::a_table_pasted_in_a_new_document_stands_tight` -- the two paragraphs and the list item of one cell | none | verified |
| `PROSE-UI-286` | `OBS` | The page serif MUST be fetched from `/fonts/` apart from the boot faces, and a run set in it MUST shape on DejaVu Serif until it arrives, then be laid out again on it. | `chrome-audit-2026-12-01.md section 10`; `ambre-spec-budgets.md section 6`, the page serif; `PROSE-111`; `CANVAS-051` | `ambre_canvas::fonts::tests::the_page_serif_is_required_once_and_fetched_outside_the_boot` -- the three files, one fetch, no boot face; `ambre_draw::text::fallback_tests::the_serif_shapes_on_dejavu_serif_until_noto_serif_arrives` -- DejaVu Serif stands in, then Noto Serif draws Latin and Greek reaches DejaVu Serif; `ambre_prose::logic::layout::reflow::convergence::the_page_serif_is_missing_until_it_arrives_then_lays_the_page_out_again` -- the layout names the face missing, and its arrival re-shapes the page | none | verified |
| `PROSE-UI-287` | `OBS` | A heading MUST be measured at the size of its level, the size the cascade draws it at. | `chrome-audit-2026-12-01.md section 4`; `PROSE-FEAT-311` | `ambre_prose::logic::derived::tests::a_heading_is_measured_at_the_size_of_its_level` -- a level-two heading lays out one and a half times as tall as the same words in a paragraph | none | verified |
| `PROSE-UI-288` | `OBS` | While the ruler shows, each sheet on screen MUST show the content box its margins leave as a dashed outline in the accent. A hidden ruler and a print MUST NOT show it. | `chrome-audit-2026-12-01.md section 4`; this spec section 3, the values the owner ruled | `ambre_prose::view::paint::tests::each_sheet_shows_its_margins_as_a_dashed_box_while_the_ruler_shows` -- no dash with the ruler hidden, then dashes of 4 pixels on the content box; `ambre_prose::ui::paint::tests::every_colour_comes_from_the_palette_or_a_peer` -- the outline reads the accent | none | verified |
| `PROSE-UI-425` | `OBS` | Each sheet on screen MUST be set off the ground by a line one canvas pixel wide at every zoom, in the `sheet_border` of the theme, never by a shadow. | this spec section 3, the values the owner ruled; `PROSE-UI-014` | `ambre_prose::ui::paint::tests::a_sheet_is_outlined_by_one_pixel_of_the_theme_and_casts_no_shadow` -- four sides around the sheet, one pixel at 100 % and half a document pixel at 200 %, and no fill past the line | none | verified |
| `PROSE-UI-426` | `OBS` | While the page breaks are hidden, and on a flow, the sheets MUST read as one sheet: no line and no shadow MUST be drawn between two of them, and the line MUST run down their two sides, over the first and under the last. | this spec section 3; `PROSE-UI-297`; `PROSE-UI-354`; `PROSE-UI-425` | `ambre_prose::ui::paint::tests::hidden_page_breaks_draw_no_line_and_no_shadow_between_the_sheets` -- three sheets touching: no line across where two meet, the sides on each, the top on the first and the bottom on the last | none | verified |
| `PROSE-UI-289` | `OBS` | A page MUST be drawn on the cream paper `#fffdf9` in the black ink `#000000`. | `chrome-audit-2026-12-01.md section 4`; `PROSE-UI-255`; this spec section 3, the values the owner ruled | `ambre_prose::view::walk::tests::the_page_takes_the_cream_paper_and_the_black_ink` -- the two colours and a contrast of 19 to 1 | none | verified |
| `PROSE-UI-296` | `OBS` | At a zoom of 100 %, a page MUST be drawn at its printed size at 96 DPI. | `PROSE-UI-024`; `chrome-audit-2026-12-01.md section 4` | `ambre_prose::logic::layout::geometry::tests::an_a4_page_is_its_printed_width_at_96_dpi` -- an A4 page is 794 pixels wide where the mockup draws 500, so 100 % keeps its meaning | none | verified |
| `PROSE-UI-302` | `OBS` | On the dark theme, the screen MUST draw each sheet in the cream `#fbf8f2` of the chrome mockup, with the ink and the rules of the paper, and a print MUST NOT read that cream. | `mockup-comparison-2026-12-02.md section 1`; `PROSE-UI-255`; `PROSE-UI-289`; this spec section 3, the values the owner ruled | `ambre_prose::ui::walk::tests::the_dark_ground_shows_the_cream_of_the_mockup_and_no_print_reads_it` -- the dark-ground sheet, the light one and the print palette | none | verified |
| `PROSE-UI-304` | `OBS` | A new document MUST set its four margins at 2.5 centimetres. | this spec section 3, the defaults of a new document; `PROSE-UI-285` | `ambre_prose::logic::selection::tests::a_new_document_takes_the_serif_body_the_spacing_and_the_margins` -- the four margins read 25 mm | none | verified |
| `PROSE-UI-352` | `OBS` | A document created blank MUST NOT indent the first line of a body paragraph. | this spec section 3, the defaults of a new document; `PROSE-UI-285`; `PROSE-038` | `ambre_prose::logic::selection::tests::a_new_document_indents_no_first_line_of_its_body` -- the empty paragraph and the one a split makes hold no indent; `ambre_prose::logic::selection::tests::an_earlier_document_keeps_the_first_line_indent_it_stores` -- a stored 0.5 cm stays, and a split carries it | none | verified |
| `PROSE-UI-353` | `IO` | A file that replaces the empty paragraph of a new document MUST land each paragraph with the first-line indent the file names, and with none when it names none. | this spec section 3; `PROSE-UI-303`; `PROSE-UI-352` | `ambre_prose::logic::interop::apply::tests::a_file_in_a_new_document_takes_no_first_line_indent_of_the_empty_paragraph` -- the indent of the empty paragraph stays off each imported paragraph, and Body still gives the space | none | verified |
| `PROSE-UI-306` | `INV` | A client that opens a document it did not create MUST NOT write the defaults of a new document into it. | this spec section 3; this spec section 4; `PROSE-UI-285`; `PROSE-UI-304` | `ambre_logic::dispatch::tests::a_prose_document_this_client_did_not_create_takes_no_seed` -- a document that looks empty and is ready for a writer keeps the scaffold's body; `ambre_logic::dispatch::tests::a_created_prose_document_holds_the_defaults_in_its_first_stored_state` -- the launcher's create path alone seeds, in the first state | none | verified |
| `PROSE-UI-354` | `OBS` | A canvas narrower than the page at its printed size, less 16 pixels of ground on each side, MUST show the document as one flow: a sheet as wide as the canvas less 20 pixels of ground on each side, its text 30 pixels inside it, with no page break, no header, no footer, no footnote band and no outlined margin. A canvas whose caret is in a band is the exception of `PROSE-UI-607`. | this spec section 3; `CHROME-034`; `PROSE-UI-607`; this spec section 3, the values the owner ruled | `ambre_prose::ui::flow::tests::a_narrow_canvas_reads_the_text_reflowed_at_its_printed_size` -- a canvas of 370 pixels reads a flow 330 wide, its text 270, centred on 20 pixels of ground, its slices touching, one fill a slice, no band and no dashed outline; `ambre_prose::ui::paint::tests::the_screen_draws_the_walk_at_any_camera` -- a canvas from 320 pixels wide gets the flow it asks for, and the screen draws its walk | none | verified |
| `PROSE-UI-355` | `INV` | A flow MUST lay each block directly under the one before it and the notes that one calls, at the collapse of their two margins, whatever slice it crosses: no block moves to a later slice, and a manual page break takes no room. | this spec section 2 | `ambre_prose::logic::layout::place::properties::a_flow_lays_each_block_under_the_one_before_it` -- any blocks, any notes and any slice height: the top of each block and of each note, its fragments, the cuts at the slice edges and the slice count | none | verified |
| `PROSE-UI-358` | `OBS` | A flow MUST keep the fonts, the sizes, the marks, the indents and the spacing of the document, and at a zoom of 100 % MUST draw them at their printed size. | this spec section 3; `PROSE-UI-296` | `ambre_prose::ui::flow::tests::a_narrow_canvas_reads_the_text_reflowed_at_its_printed_size` -- at 100 %, the first line of the flow is as tall as on the page, and the paragraph takes more than twice its lines | none | verified |
| `PROSE-UI-361` | `INV` | A point on a line that the edge of a slice cuts MUST resolve to the same character from either side of that edge. | this spec section 2; `PROSE-UI-114` | `ambre_prose::ui::flow::tests::a_line_cut_by_a_slice_edge_resolves_from_either_side` -- one and a half pixels above and below the edge | none | verified |
| `PROSE-UI-362` | `OBS` | A flow MUST show each footnote after the block that calls it. | this spec section 3; `features/ambre-spec-prose-footnotes.md` | `ambre_prose::ui::flow::tests::a_flow_shows_each_footnote_after_the_block_that_calls_it` -- on a canvas of 370 pixels, the note sits a separator below the text of its block and above the next block, draws its number, its text and one rule, and a press on it lands in its text; `ambre_prose::logic::layout::place::properties::a_flow_lays_each_block_under_the_one_before_it` -- any notes: each note a separator below its block, then under the one before it | none | verified |

### 1.2 Paint a page

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-119` | `POST` | Painting a page MUST build the GPU state of a run the first time that run is drawn. | this spec section 4 | `ambre_prose::ui::paint::tests::a_run_is_built_on_its_first_paint_and_reused_after` | none | verified |
| `PROSE-UI-173` | `POST` | Painting a page MUST reuse a run's GPU state after the first time that run is drawn. | this spec section 4 | `ambre_prose::ui::paint::tests::a_run_is_built_on_its_first_paint_and_reused_after` | none | verified |
| `PROSE-UI-020` | `FRAME` | Painting a page MUST NOT walk an annotation anchored outside the pages it draws. | this spec section 2 | `ambre_prose::ui::paint::tests::highlights_are_walked_on_the_blocks_drawn_and_no_other` | none | verified |
| `PROSE-UI-120` | `FRAME` | Painting a page MUST NOT write to the document, and MUST NOT build the GPU state of a run it does not draw. | derived | `ambre_prose::ui::paint::tests::a_long_document_builds_only_the_pages_around_the_canvas`; `ambre_prose::ui::paint::tests::a_run_is_built_on_its_first_paint_and_reused_after` | none | verified |

### 1.3 Apply a layout

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-121` | `POST` | A layout newer than the one in force MUST replace it, and the version it carries MUST become the version the view holds. | this spec section 2 | `ambre_prose::ui::tests::a_newer_layout_replaces_the_one_in_force_and_rebuilds_the_column` | none | verified |
| `PROSE-UI-016` | `FAIL` | A layout older than the one already applied MUST be dropped, so a late arrival MUST NOT replace a newer one. | this spec section 2 | `ambre_prose::ui::tests::a_late_layout_is_dropped_and_the_newer_one_stays` | none | verified |
| `PROSE-UI-122` | `FRAME` | Applying a layout MUST NOT write to the document and MUST NOT shape a block. | derived | `ambre_prose::ui::tests::applying_a_layout_keeps_the_zoom_shapes_nothing_and_writes_nothing` | none | verified |
| `PROSE-UI-205` | `FRAME` | Applying the layout that answers an edit MUST NOT copy or rebuild the blocks and the pages the edit left alone: its cost on this thread MUST follow the edit, not the document. | this spec section 2 | `ambre_prose::ui::tests::a_layout_is_taken_by_its_pointer`; `ambre_prose::ui::tests::a_layout_the_view_drops_is_freed_by_the_logic_thread` | none | verified |

### 1.4 Land a file in a new document

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-303` | `POST` | A file that replaces the empty paragraph of a document MUST land each top-level paragraph with the paragraph style of that empty paragraph. | `PROSE-UI-285`; `features/ambre-spec-prose-import-export.md` | `ambre_prose::logic::interop::apply::tests::a_file_in_a_new_document_takes_the_space_after_each_paragraph` -- each paragraph of a Markdown file reads 9 points off Body in a new document, a heading keeps its own, and a plain document lands none | none | verified |
| `PROSE-UI-305` | `FRAME` | A file that replaces the empty paragraph MUST NOT give a heading the paragraph style of that empty paragraph. | derived; `PROSE-UI-303` | `ambre_prose::logic::interop::apply::tests::a_file_in_a_new_document_takes_the_space_after_each_paragraph` -- the heading of the file lands with no space of its own | none | verified |

### 1.5 Fit the view to the canvas

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-356` | `FRAME` | A canvas that holds the page at its printed size, less that ground, MUST show the pages, at every zoom. | this spec section 3; `PROSE-UI-296` | `ambre_prose::ui::flow::tests::a_wide_canvas_reads_the_pages_at_any_zoom` -- a canvas of 1 200 pixels at 300 % asks for no flow; `ambre_app::shell::prose_entries::a_narrow_canvas_reads_a_flow_through_each_gesture` | none | verified |
| `PROSE-UI-357` | `FRAME` | A flow MUST NOT write to the document, and MUST NOT change the paged layout: the page count, every page number and a print MUST read the pages, whatever the canvas shows. | this spec section 2; `PROSE-064`; `PROSE-112` | `ambre_prose::ui::flow::tests::a_flow_writes_nothing_and_leaves_the_pages_as_they_were` -- the blocks and the page count of the view of the pages, the pages of the word count, a command that is not mutating, the snapshot unchanged; structural -- the print reads the paginator of the pages alone (`crates/ambre-prose/src/logic/print.rs`); `ambre_app::shell::prose_entries::a_narrow_canvas_reads_a_flow_through_each_gesture` | none | verified |
| `PROSE-UI-359` | `POST` | A canvas whose width changes MUST read a flow laid out again at its new width, and the line at the top of the canvas MUST stay there. | this spec section 3; `PROSE-UI-130` | `ambre_prose::ui::flow::tests::a_new_width_lays_the_flow_out_again_and_keeps_the_top_line` -- a phone turned from 370 to 780 pixels asks for a flow 740 wide, and the block at the top of the canvas stays there, at the same share of its height; `ambre_app::shell::prose_entries::a_narrow_canvas_reads_a_flow_through_each_gesture` | none | verified |
| `PROSE-UI-360` | `POST` | A zoom on a flow MUST scale its text and break its lines again at the width the canvas shows at that zoom. | this spec section 3; `PROSE-UI-250` | `ambre_prose::ui::flow::tests::a_zoom_in_a_flow_breaks_the_lines_at_the_width_shown` -- 150 % on a canvas of 370 pixels reads a flow 220 wide, still centred on its ground; `ambre_app::shell::prose_entries::a_narrow_canvas_reads_a_flow_through_each_gesture` | none | verified |
| `PROSE-UI-363` | `POST` | While a canvas shows a flow, an edit MUST lay out the flow alone, and the paged layout MUST take that edit before a page number is read from it. | this spec section 2; `PROSE-UI-357`; `PROSE-FEAT-125` | `ambre_prose::ui::flow::tests::an_edit_in_a_flow_lays_out_the_pages_only_when_they_are_read` -- a key in a flow shapes nothing on the pages, the recount pause lays them out and keeps the page count, and a reader then gets the pages of the edit | none | verified |

* **Budget.** the display-list build and the whole page paint (`ambre-spec-budgets.md section 2`);
  the run cache and the vertex buffers (`ambre-spec-budgets.md section 6`). The second of those
  exceeds the shared UI-thread total, and the register says so. A flow at a new width costs a full
  layout, as an open does (`ambre-spec-budgets.md section 1`).
* **Boundary.** none: this thread paints view state, where `UI-THREAD-004` bans a network, crypto
  or persistence path. What it draws arrives as an event and leaves as nothing.
* **Verification.** 56 `verified`, 1 `unimplemented`. Every verified row is a host test in
  `crates/ambre-prose`, painting through the recording surface of `ambre-draw`. `PROSE-UI-113` is
  also compiler-held: the run type must be `Send`, `Sync` and `'static`. `PROSE-UI-006` is held in
  `crates/ambre-logic`: the Logic thread shapes, and the view draws what the bus hands it.
  `PROSE-UI-017` waits on the shared repaint contract.

---

## 2. MODEL

**Containers.** None. Every run is derived, and a colour is the theme's, the paper's or a mark's.

**The shaped run, and what makes it crossable.** The engine shapes a block once, on the Logic
thread, to measure it. It keeps the result and hands it over by move with the layout. Both threads
share one heap, so nothing is serialized.

```rust
/// One shaped block: the shaper's layout broken into lines, the byte start of each code
/// point of its text, and its left indent. Free of any GPU or thread-bound handle
/// (`PROSE-UI-113`).
pub struct ParleyRunData { /* private */ }

impl ParleyRunData {
    /// The code-point offset under a point of the run, from the run's top-left corner.
    pub fn offset_at(&self, at: Point<Px<Doc>>) -> Pos<RunChar>;
    /// Where the caret sits for a code-point offset.
    pub fn caret_box(&self, offset: Pos<RunChar>) -> BoundingBox;
    /// One box per line a code-point range covers.
    pub fn range_boxes(&self, span: Span<RunChar>) -> Vec<BoundingBox>;
}

/// A shared handle on one shaped block. Two handles are equal when they are one run.
#[derive(Clone, Debug)]
pub struct ShapedRun(Arc<ParleyRunData>);

/// What the Logic thread hands the view: the page geometry of the document, and the
/// blocks, runs, notes and tables of the pages the view asked for (`PROSE-125`). A block
/// whose run was dropped comes with a run shaped again (`PROSE-137`).
#[derive(Clone, Debug, Default)]
pub struct ShapedLayout {
    pub version: Seq<LayoutVersion>,
    pub layout:  Arc<PageLayout>,
    pub blocks:  HashMap<TreeID, ShapedRun>,
    pub notes:   HashMap<Id<Footnote>, ShapedRun>,
    pub tables:  HashMap<TreeID, Arc<TableShape>>,
    /* private: the cells, the flow order of every block, the pages carried, the two ends of
       the text, the blocks each page shows */
}
```

**The cache** (`ambre-prose`). The shaped data stays in the layout the view holds, so hit-testing
and the caret read it on a block never painted (`PROSE-UI-172`). What the view caches is the drawing
half: where each glyph run of a block sits. It is built on the first paint of a run
(`PROSE-UI-119`) and reused after (`PROSE-UI-173`). It holds five hundred runs, about fifty pages,
and drops the one painted least recently beyond that (`PROSE-UI-019`). The glyph atlas belongs to
the drawing surface.

```rust
/// The drawing state of the runs painted lately, bounded.
pub struct RunCache { /* private */ }

/// The colours a page is painted with: the paper, and what the theme lends it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PagePalette {
    pub sheet: Color, pub sheet_border: Color, pub rule: Color, pub text: Color,
    pub accent: Color, pub warning: Color, pub success: Color, pub error: Color,
}

/// The paper, the ink and the rules of every page, on screen and in print.
pub const PAPER: Paper = /* cream sheet, black ink, grey rules */;

impl PagePalette {
    /// A page on the paper. The theme lends the line around the sheet, the accent
    /// and the statuses.
    pub const fn on_paper(inks: ThemeInks) -> Self;
}

impl ProseUiState {
    /// Paint the pages the canvas shows, and one more on each side.
    pub fn paint<S: DrawSurface>(&mut self, surface: &mut S, palette: &PagePalette);
}

impl HitTest for ProseUiState {
    type Target = (BlockId, Pos<DocChar>);
    /// The block and the offset under a canvas point.
    fn hit_test(&self, at: Point<Px<View>>) -> Option<(BlockId, Pos<DocChar>)>;
}
```

The steps, per page built:

1. paint the sheet and the line around it, at the page origin the viewport resolves;
2. walk the blocks the layout places on that page, continuations of split blocks included;
3. for each block, clip to its fragment and take its drawing state from the cache;
4. paint the cell fills and the highlight marks, then the selection rectangles, then the glyphs in
   the ink of their marks, then the inline highlights;
5. paint the header, the footer and the footnote band from the runs the layout carries;
6. paint the remote carets last, so a collaborator never hides local text.

Step 4 reads the highlights indexed by block when they arrive, so a paint touches only the
annotations of the blocks it draws (`PROSE-UI-020`).

The screen paints its selections before the walk. So the screen fills the highlight marks and the
table cells itself, under its selections, and its walk leaves them out. A print has no selection,
and its walk fills them (`PROSE-UI-280`, `PROSE-UI-283`).

**What is repainted.** `RepaintStrip` is Prose's use of the shared content-repaint contract, not a
mechanism beside it (`PROSE-UI-017`). The dirty pages map onto the shared full and reuse modes.
Prose does not use the scroll-band mode, because a page column reflows rather than blits.

**Dropping a stale layout.** Each layout carries the version the engine stamped it with, and the
view keeps the version it last applied. A layout arriving with an older version is dropped
(`PROSE-UI-016`), which is what stops a slow recomputation from repainting over a newer one.

**The flow.** A canvas too narrow for the page at its printed size reads a flow (`PROSE-UI-354`).
The Logic thread keeps a second paginator for it, beside the paginator of the pages. The flow
paginator measures the same blocks on a box as wide as the canvas shows. It places them down one
continuous column (`PROSE-UI-355`). A flow has no foot, so the notes a block calls follow it, and
the next block follows them (`PROSE-UI-362`).

An edit lays out the flow alone. The paged layout keeps the edit pending until a reader of a page
number, or the pause of a recount, lays it out (`PROSE-UI-363`). A keystroke on a phone thus pays
one layout.

The paginator of the pages stays the one source of a page number. The table of contents, a cross
reference, the word count and the print read it alone (`PROSE-UI-357`).

A flow has no page, but the view still asks for its layout by pages (`PROSE-125`). So the flow is
cut into slices of 560 document pixels, half an A4 page. A block sits on the slice its top falls
on. A block that crosses the edge of a slice is cut at that edge, inside a line or not. Each
fragment after the first carries the distance into the run where it starts.

The view draws the slices edge to edge, so the two halves of a cut line meet (`PROSE-UI-361`). No
keep rule, no widow rule and no manual break applies. Each block sits under the one before it, at
the collapse of their margins.

```rust
/// Which layout a paginator keeps.
pub enum Sheet {
    /// The pages a print draws, on the box `meta/page` describes.
    Paged,
    /// One continuous sheet this wide (`PROSE-UI-354`).
    Flow(Px<Doc>),
}

/// `Some` on a flow layout: the width of the printed page it stands in for.
pub struct Flowed { pub sheet_width: Px<Doc> }
```

**Code:** `crates/ambre-prose/src/logic/layout/run.rs` holds the shaped run; `ui/paint.rs` the painter;
`ui/cache.rs` the run cache; `ui/hit.rs` the hit-test; `ui/mod.rs` applies a layout.
`logic/layout/place.rs` places a flow, `logic/layout/reflow.rs` keeps its paginator, and `ui/flow.rs` asks
for it.

---

## 3. SURFACE

The user touches nothing here: this is what a page looks like once something else has decided what
is on it. What is drawn, and where each colour comes from:

| Drawn | Token | Opacity |
|---|---|---|
| the ground around the pages | the canvas `ground`, the chrome's sunken surface | full (`PROSE-UI-014`) |
| the page sheet | the paper | full (`PROSE-UI-289`) |
| the line around a sheet, one canvas pixel wide, none between two sheets that touch | the canvas `sheet_border` | full (`PROSE-UI-425`, `PROSE-UI-426`) |
| body text, headers, footers, footnotes | the paper's ink, or the block's own colour mark | full (`PROSE-UI-255`, `PROSE-UI-210`) |
| a highlight mark, under its glyphs | the colour the mark stores | full (`PROSE-UI-280`) |
| a table border or a footnote separator with no colour of its own | the paper's rule | full (`PROSE-UI-255`) |
| the text caret | `accent` | full (`PROSE-UI-014`) |
| the local selection | `accent` | a fifth (`PROSE-UI-117`) |
| a comment highlight | the `warning` status | two fifths (`PROSE-UI-049`) |
| a suggested insertion | the `success` status | three tenths (`PROSE-UI-051`) |
| a suggested deletion | the `error` status, struck through | three tenths (`PROSE-UI-051`) |
| a highlight mark | the block's own highlight mark | full (`PROSE-UI-280`) |
| a remote caret and its selection | the peer colour (`ambre-spec-presence.md section 3`) | four fifths for the bar, a sixth for the selection (`PROSE-UI-118`) |
| a spelling error | the `error` status, as a wavy underline | full (`PROSE-UI-247`) |

Each of those names a generated token, read at paint time from the constants
`ambre-spec-design-tokens.md` declares and `ambre-spec-frame.md section 2` consumes. The paper and
the colours a mark stores are the two exceptions.
That is what `PROSE-UI-014` asks for, and what a table of literal colours cannot give.

**The paper is the document's, not the theme's.** The ground around the pages is chrome, and it
follows the theme. A page is cream in either theme, and its rules grey. Its ink is black, for
the print reason of section 4. The print reads the same three colours (`PROSE-UI-255`, `PROSE-UI-289`). A
dark theme therefore shows cream paper on a dark ground, never a dark page.

On the dark ground the screen shows the sheet a shade darker, `#fbf8f2`, as the mockup does. The
ink and the rules stay, and no print reads that shade (`PROSE-UI-302`).

**A line sets the sheet off the ground.** Each sheet on screen is outlined by one canvas pixel, at
every zoom, as Word and Google Docs draw a page. The line takes the `sheet_border` of the theme,
and the sheet casts no shadow (`PROSE-UI-425`). The line lies outside the sheet, so the paper
keeps its printed size. Sheets that touch read as one sheet: hidden page breaks and a flow draw no
line where two meet (`PROSE-UI-426`). A print draws no line, since its page is the sheet.

**The page follows the chrome mockup, at its printed size.** While the ruler shows, the screen
outlines the content box of each sheet in dashes of the accent, as the mockup draws its margins
(`PROSE-UI-288`). A hidden ruler leaves the page bare. A heading
is measured at the size of its level (`PROSE-UI-287`). The mockup draws its A4 page 500 pixels wide
at 100 %; the page keeps its printed size, so a zoom keeps its meaning (`PROSE-UI-296`).

**The page serif is a lazy face.** Noto Serif, in a Latin subset of three faces, waits at `/fonts/`
and Main embeds none of its bytes (`ambre-spec-budgets.md section 6`). The frame host asks for it on
the first frame of a Prose page, and the fetch latches. A run in that family shapes on DejaVu Serif
until the face arrives, as a run in the serif does (`CANVAS-107`). The layout names the face
missing, as it names a script, so the arrival lays the page out again (`PROSE-UI-286`, `PROSE-111`).

**A new document opens on the face of the mockup.** The client that creates the document writes
its defaults into its first state. The launcher asks the Logic thread for a document, and that
thread mints the id. The defaults then form the first state, which the local store holds before
the launcher opens the document (`BUS-047`). No other client seeds the document, however empty it
looks (`PROSE-UI-306`).

The scaffold holds none of the defaults, so no schema version moves. The body takes Noto Serif and
the headings Noto Sans (`PROSE-UI-285`). The style Body gives 9 points after a paragraph and no
first-line indent (`PROSE-UI-352`). Each margin takes 2.5 cm (`PROSE-UI-304`).

**The defaults of a new document.** A document stores its defaults, so a release fixes them for
good. The owner ruled each value on 2026-12-10:

| Setting | Value | Reason |
| :--- | :--- | :--- |
| body size | 11 points | the body size of Word and Google Docs, so a file keeps its size both ways (`PROSE-UI-285`) |
| heading face | Noto Sans | the house look: sans headings over a serif body (`PROSE-UI-285`) |
| space after a body paragraph | 9 points | a print length, as the office formats store it; 9 points draw as 12 CSS pixels at 96 DPI (`PROSE-UI-352`) |
| space after a heading | 10.5 points | the 14 CSS pixels the shared chrome mockup sets under its heading; it replaces the 9 points of the body when a paragraph becomes a heading (`PROSE-UI-394`) |
| space between two items of a list | none | the look of Word and Google Docs; the style List closes its space to its own style, and the last item keeps the 9 points of Body (`PROSE-UI-754`) |
| four margins | 2.5 cm | a metric value 0.4 mm short of the inch of Word and Google Docs (`PROSE-UI-304`) |
| first-line indent | none | the space after marks each paragraph, as in Word and Google Docs; an indent on top marks it twice (`PROSE-UI-352`) |

A document keeps the values it stores. A later release that changes a default changes no document
that a client already created (`PROSE-UI-306`). So a document an earlier release seeded keeps the
0.5 cm first-line indent of its paragraphs, and a split carries it (`PROSE-UI-352`). It keeps the
9 points each of its paragraphs stores as well.

**The space lives in Body.** A paragraph of a new document stores none, so one change of Body moves
the whole text. Body reaches three places that stand tight: a cell, a note and a band. Each stores a
space of zero when it is made (`PROSE-UI-738`).

A heading, a quote and a code read a style of their own, which gives its own space (`PROSE-UI-748`).
In a document an earlier release seeded, those styles give none. Such a block then stores the space
it had when the kind of its paragraph changed (`PROSE-UI-394`).

The write is the opening of the document, so no undo retracts it. A file that
replaces the empty paragraph keeps the first-line indent it names, and takes none from the empty
paragraph (`PROSE-UI-353`). A file that replaces the empty paragraph takes its paragraph style, and an
imported letter reads the space off Body (`PROSE-UI-303`).

**A narrow canvas reads a flow.** The view compares the printed width of the page with its canvas,
less the 16 pixels of ground of Fit to window on each side. A canvas that holds the page shows the
pages, at every zoom (`PROSE-UI-356`). A narrower one asks the Logic thread for a flow, and draws
nothing until it arrives.

The rule reads the size the view is given and no device class
(`CHROME-034`). So a Letter page and an A5 page each switch at their own width. With an A4 page, a
canvas narrower than 826 pixels reads the flow: a phone, a tablet held upright, a narrow window.

The flow follows the phone of the chrome mockup. Its sheet is the paper, 20 pixels of ground from
each edge of the canvas. The line runs down its sides, over its top and under its end. Its text
starts 30 pixels inside the sheet
and 34 pixels below its top. It shows no page break, no header, no footer and no outlined margin
(`PROSE-UI-354`). The paper continues past the last line to the end of its slice.

The text keeps every style the document sets, and its size in points. At 100 %, an 11-point body is
the 14.7 CSS pixels it prints at (`PROSE-UI-358`). The document is never touched: the flow is a view
(`PROSE-UI-357`).

| Trigger | Behaviour |
|---|---|
| a press or a drag | resolves on the flow, a line cut by a slice edge included (`PROSE-UI-361`) |
| the zoom chip, a zoom key, `Ctrl` with the wheel | scales the text and breaks the lines again at the width the canvas shows (`PROSE-UI-360`) |
| Fit to window | changes nothing the reader sees: the flow already fills the canvas (`PROSE-UI-298`) |
| a rotation, a resized window | lays the flow out again at the new width; the line at the top of the canvas stays (`PROSE-UI-359`) |
| a canvas widened past the page | shows the pages again, the same line at the top (`PROSE-UI-356`) |

| Drawn | Behaviour |
|---|---|
| the caret, a selection, a highlight | drawn on the lines of the flow, by the painter of the pages (`PROSE-UI-117`) |
| a peer's caret | drawn on the lines of the flow, after the glyphs (`PROSE-UI-118`) |
| an export to PDF, a print | the pages, as a desktop prints them (`PROSE-UI-357`) |
| a footnote call | shows its number; the note follows the block that calls it, below a separator (`PROSE-UI-362`) |

The paper lives beside the painter rather than in the token source,
because the print runs on the Logic thread, which reaches no drawing crate. The print lays no ink
for the paper itself: its page is the sheet. The chrome surfaces
that sit over the canvas are DOM and are not painted here (`UI-THREAD-001`,
`features/ambre-spec-prose-toolbar.md`, `features/ambre-spec-prose-slash-command.md`).

**The values the owner ruled.** The owner ruled each value of this table on 2026-12-10. Each row
it names cites the reason the table gives.

| What | Value | Reason |
| :--- | :--- | :--- |
| `PROSE-UI-289` | black ink on the cream paper | a press lays black on one plate, as section 4 states |
| `PROSE-UI-302` | the dark ground shows the sheet in `#fbf8f2` | a full cream glares on a dark ground, and the print reads the paper alone |
| `PROSE-UI-288` | the margins show while the ruler shows, and only then | a bare page reads clean, and the ruler is the tool that sets the margins |
| `PROSE-UI-354` | the flow sheet sits on 20 px of ground, its text 30 px inside it | the values of the phone mockup, which the owner keeps |
| `PROSE-UI-425` | a line of one canvas pixel around the sheet, and no shadow, ruled on 2026-12-22 | the owner reads a soft shadow as dated; Word and Google Docs draw a thin light line |

---

## 4. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| Shaping happens on the Logic thread and the UI thread only draws | the shared UI-thread shaping path the single-line cell editor uses | it is right for one short line and wrong for a page. Pagination already shapes every block to measure where it breaks, so shaping again on the render thread duplicates that work and puts an unbounded cost inside the frame, and the shared heap makes handing the result over free |
| The shaped run carries no GPU handle | one run type carrying its atlas entries | it pins the shaped output to the thread that rasterized it, and a device handle cannot cross a thread boundary. Split in two, the immovable half stays where the device is and the movable half stays movable |
| The GPU state is built on first paint, not on receipt | building the draw state when the run arrives | it makes a remote edit far off screen cost a raster. A document sends runs for blocks the reader may never scroll to, and rasterizing them all spends the atlas on text nobody sees |
| Hit-testing reads the shaped data, never a live layout pass | shaping the block under the pointer on demand | it is the shaping-on-the-render-thread rule broken through the back door, and a click must resolve on a block that was culled and never painted |
| The run cache is bounded and evicts | caching every block, or caching only what is visible | a cache proportional to the document is a memory leak with a slow fuse -- a hundred-page document holds every block's glyphs for the session -- while a visible-only cache re-rasters on every scroll reversal. Fifty pages of runs is more than any reader has scrolled through recently |
| Partial repaint is the shared contract, not a Prose one | a Prose-specific dirty-page mechanism | it is two places a repaint bug can live, and the shared contract already models what Prose needs. Prose simply never uses the scroll-band mode. It is also what the design started as |
| One drawing implementation for screen and PDF | a separate PDF painter reading the same layout | two implementations disagree on the first thing that is hard -- a wavy underline, a struck-through run, a footnote separator. A page is the same picture on both, and parameterizing the drawing on the surface makes divergence a compile error rather than a rendering bug |
| The paper is one set for both themes, shared with the print | a page that follows the theme, dark in the dark theme | the page is the document. A dark page shows a reader a document that prints otherwise, and the text colour of a dark page is a colour no print uses. The dark theme darkens the ground, which is chrome, and keeps the paper |
| A sheet is outlined by a line | the soft shadow of six one-pixel rings | the owner reads it as dated, where Word and Google Docs draw a thin line. A shadow also falls on the next sheet when the page breaks are hidden, and draws a seam the reader did not ask for |
| The ink is black | the warm ink of the mockup, `#29241e` | a print lays black on one plate; a near black lays four, and fringes on a misregistered press. On the cream paper black still reads warm enough, at more than nineteen to one |
| Only the client that created a document writes its defaults | seeding a document that is ready for a writer and that no one wrote yet | no client can know that no one wrote a synced document. A client that opens offline, while the relay holds edits it has not fetched, sees an empty document and seeds it. Its defaults then merge with the choices of the author and can override them |
| The creating client marks nothing: the first state carries the defaults | a mark in the session storage of the tab, which the open of a minted id reads to ask for the seed | a script of the origin can forge the mark, and the mark needs one more persistence path that `UI-THREAD-004` bans on the UI thread |
| A narrow canvas reads a flow | the whole page scaled to the width of the canvas | the body of an A4 page drawn 358 pixels wide is about 6 pixels tall, and no reader reads it without a zoom and a scroll sideways on every line |
| The flow has a paginator of its own | one paginator whose box follows the canvas | the table of contents, a cross reference, the word count and the print read that paginator. A phone would then number its slices as pages and print them |
| The flow is laid out on the Logic thread | the UI thread breaking the lines of the runs it holds | it shapes on the render thread, which `PROSE-UI-006` forbids, and the UI thread holds the runs of a window alone |
| A flow is cut at the edge of a slice, inside a line | slices cut at a line, as pages are | a line that does not fit leaves a gap at the foot of each slice, and an image or a heading that moves leaves a larger one: the reader sees page breaks again |
| Slices of one height | slices as tall as what they hold | the column would need a table of slice offsets and a search per frame, which `features/ambre-spec-prose-viewport.md section 4` refuses |
| A flow in slices | the flow as one tall page | every block would sit on the one page, so every run would be held and every block built for a frame (`PROSE-UI-007`, `PROSE-136`) |
| The canvas weighs the page width | a flow below the phone threshold of the stylesheet | a threshold is written once, in the stylesheet (`CHROME-056`), and a content view reads no device class (`CHROME-034`). A window between 600 and 826 pixels would also show an A4 page it cannot hold |
| The zoom scales a flow | a flow fixed at 100 % | the zoom stays the reader's tool for small type, as on the pages |
| A stale layout is dropped, not merged | applying whatever arrives last | it moves the page a reader is looking at backwards. Layouts are whole values, so a late one is not a delta to reconcile, and dropping it costs a frame at worst |

---

## 5. NOT BUILT, AND NOT YET RULED

* **The Prose frame budget exceeds the shared one, and neither document reconciles them.** A page
  paint is budgeted at fourteen milliseconds against a shared frame target of five typical
  (`ambre-spec-budgets.md section 2`). The two are not contradictory: a full page repaint
  is a busy case, as a full board paint is for the whiteboard. Nothing says which one a
  reviewer holds a regression against.
* **The UI-thread memory figures do not fit the shared total.** The vertex buffers and atlases
  for three pages are budgeted at fifty megabytes of video memory. The shared UI-thread total is
  forty-one (`ambre-spec-budgets.md section 6`). The
  rows now sit beside each other, which is the first time the arithmetic is visible. Settling it
  lands with the `The memory budgets add up` Story (`ambre-roadmap.md` E7).
* **The table above names tokens the catalogue does not spell out.**
  `ambre-spec-design-tokens.md` lists its catalogue by group rather than by name. A test holds that
  every colour painted comes from the palette (`PROSE-UI-014`). No gate joins a name in the table to
  a token of the catalogue.
* **Nothing paints an orphaned comment or a broken cross reference.** Both are specified as
  surfaced to the reader, and neither has a drawn form here.
* **Nothing rules the order of two overlapping annotations.** Section 3 gives a comment
  highlight, a suggested insertion and a suggested deletion an opacity each, and a sentence can
  carry all three. `PROSE-UI-117` puts highlights over the glyphs and says nothing about which of
  them sits over which. Three overlapping marks have three orders and no rule between them.
* **A remote caret's label is a coloured tab, not a name.** Drawing the name would shape text on
  the UI thread, which this spec rules out, and no row says who shapes it instead.
* **A remote selection spanning blocks is indexed on the block of its focus.** The painter draws
  its other blocks only when that block is also built.
* **A page taller than the viewport at minimum zoom is not ruled.** The sheet is drawn whole and
  clipped by the viewport, and no rule says what a block overflowing its own page frame looks like.
