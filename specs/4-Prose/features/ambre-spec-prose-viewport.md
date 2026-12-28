# AMBRE -- FEATURE: THE PAGE VIEWPORT

**Type:** Vertical (feature)

> A document is a centred column of pages the reader scrolls through and zooms. Only the pages on
> screen and their two neighbours are ever built, so a three-hundred-page document costs the same
> frame as a one-page one.

The scroll offset and the zoom are local view state: they write nothing to the document and reach
no collaborator. There is no two-peer table below.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-007` | `INV` | Only the visible pages plus one on each side MUST be built for a frame; the whole document MUST NOT be walked per frame. | this spec section 2 | `ambre_prose::ui::column::tests::a_frame_builds_the_visible_pages_and_one_more_on_each_side`; `ambre_prose::ui::paint::tests::a_long_document_builds_only_the_pages_around_the_canvas` | none | verified |
| `PROSE-UI-021` | `INV` | The visible page range MUST NOT be inverted, for every scroll offset and every layout, an empty one included. | this spec section 2 | `ambre_prose::ui::column::tests::the_visible_range_is_never_inverted_and_names_only_pages_the_layout_has` | none | verified |
| `PROSE-UI-123` | `INV` | The visible page range MUST NOT name a page the layout does not have. | this spec section 2 | `ambre_prose::ui::column::tests::the_visible_range_is_never_inverted_and_names_only_pages_the_layout_has` | none | verified |
| `PROSE-UI-022` | `INV` | Every document position inside the column MUST resolve to a page; only a layout with no page at all MUST resolve to none. | this spec section 2 | `ambre_prose::ui::column::tests::every_position_resolves_to_a_page_unless_there_is_none`; `ambre_prose::ui::column::tests::a_layout_with_no_page_resolves_nothing` | none | verified |
| `PROSE-UI-124` | `INV` | A position falling in a gutter MUST resolve to the nearer of the two page edges it lies between. | this spec section 2 | `ambre_prose::ui::column::tests::a_position_in_a_gutter_goes_to_the_nearer_page_edge` | none | verified |
| `PROSE-UI-023` | `INV` | A point of a page and its screen point MUST map to each other: converting one to the other and back MUST return the point it started from, up to floating-point rounding. | this spec section 2 | `ambre_prose::ui::column::tests::a_page_point_and_its_screen_point_map_to_each_other` -- both ways, at every zoom, offset and width, a page wider than the canvas included. A point in a gutter resolves to a page edge first (`PROSE-UI-124`) | none | verified |
| `PROSE-UI-024` | `INV` | Zoom MUST stay inside a quarter to four times, whatever the input. | this spec section 2 | `ambre_prose::ui::zoom::tests::a_zoom_stays_in_range_and_keeps_the_offset_in_the_column` -- any factor asked, a NaN, an infinity and zero included | none | verified |
| `PROSE-UI-025` | `INV` | The scroll offset MUST stay between the top of the column and its last scrollable position, after a scroll, a zoom, a relayout or an autoscroll tick. | this spec section 2 | `ambre_prose::ui::input_tests::the_offset_stays_in_the_column_after_every_path` -- a scroll, a zoom, a zoom about a point, a relayout and four hundred autoscroll ticks held past the end; `ambre_prose::ui::zoom::tests::a_zoom_stays_in_range_and_keeps_the_offset_in_the_column`; `ambre_prose::ui::tests::a_shorter_layout_brings_the_offset_back_inside_the_column` | none | verified |
| `PROSE-UI-026` | `INV` | The page column MUST stay centred at every zoom and every viewport width. | this spec section 2 | `ambre_prose::ui::zoom::tests::the_column_stays_centred_or_pinned_at_every_zoom` | none | verified |
| `PROSE-UI-256` | `INV` | The first page MUST start below a band of ground, at every zoom, and the column MUST end one such band below the last page; a position on that band MUST resolve to the nearer page edge. | this spec section 2 | `ambre_prose::ui::column::tests::the_first_page_sits_below_an_inset_of_ground` -- the first page's top, the column's end, the screen top at three zooms, and a point on the band; `ambre_prose::ui::column::tests::a_page_point_and_its_screen_point_map_to_each_other` -- the round trip holds with the band | none | verified |
| `PROSE-UI-125` | `INV` | A page wider than the viewport MUST leave no gap on either side: its left edge MUST lie between zero and the viewport's width less the page's. | this spec section 2 | `ambre_prose::ui::zoom::tests::a_wide_page_is_reachable_edge_to_edge`; `ambre_prose::ui::zoom::tests::the_column_stays_centred_or_pinned_at_every_zoom` | none | verified |
| `PROSE-UI-251` | `INV` | The horizontal offset MUST range over the whole width of a page wider than the viewport, from its left edge to the offset showing its right edge, never past either. | this spec section 2 | `ambre_prose::ui::zoom::tests::a_wide_page_is_reachable_edge_to_edge` -- a scroll past either edge stops at it, at every zoom and width; `ambre_app::shell::prose_entries::a_sideways_wheel_reaches_the_edge_of_a_page_wider_than_the_canvas` | none | verified |

### 1.2 Scroll the column

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-126` | `POST` | A scroll MUST move the column by the distance the gesture asks for, up to the clamp. | this spec section 3 | `ambre_prose::ui::tests::a_scroll_moves_by_the_gesture_up_to_the_ends_and_nothing_else` | none | verified |
| `PROSE-UI-127` | `FRAME` | A scroll MUST NOT change the zoom, MUST NOT rebuild the column and MUST NOT write to the document. | derived | `ambre_prose::ui::tests::a_scroll_moves_by_the_gesture_up_to_the_ends_and_nothing_else` | none | verified |
| `PROSE-UI-211` | `POST` | A frame whose built pages the layout in force does not carry MUST ask the Logic thread once for those pages and a margin around them. | this spec section 2 | `ambre_prose::ui::tests::a_scroll_asks_for_the_pages_around_the_canvas` | none | verified |
| `PROSE-UI-217` | `POST` | A flick released with speed MUST keep the column moving, each frame slower than the last, until it stops or meets an end of the column, where it MUST stop. | this spec section 3 | `ambre_prose::ui::input_tests::a_flick_slows_down_and_stops_at_the_end_of_the_column` | none | verified |
| `PROSE-UI-218` | `FRAME` | A press, a key, a new scroll or a new finger MUST stop the motion a flick left, and the motion MUST NOT write to the document. A layout that arrives MUST NOT stop it: the pages a scroll asks for would. | derived | `ambre_prose::ui::input_tests::a_press_stops_a_flick_and_the_motion_writes_nothing` | none | verified |
| `PROSE-UI-212` | `POST` | Revealing a block the layout in force does not carry MUST ask for its pages, then scroll to it once a layout carries it. | this spec section 2 | `ambre_prose::ui::tests::revealing_a_block_not_carried_asks_for_it_then_shows_it` | none | verified |
| `PROSE-UI-697` | `POST` | After a move of the caret in a table cell or a header, a scroll MUST load the pages it reaches. | this spec section 2; `PROSE-UI-211` | `ambre_prose::ui::input_tests::far::a_move_in_a_cell_or_a_header_leaves_the_pages_loading` | none | verified |

### 1.3 Zoom the page

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-128` | `POST` | A zoom about a point MUST leave the document point that was under it there, as far as the clamp of `PROSE-UI-025` and the centring of `PROSE-UI-026` let it. | this spec section 2 | `ambre_prose::ui::zoom::tests::a_zoom_about_a_point_keeps_the_point_under_it` -- on each axis the clamp leaves free, whatever factor is asked; `ambre_app::host::prose::view::tests::a_ctrl_wheel_zooms_the_page_about_the_pointer` -- wasm tier, a wheel held with `Ctrl` keeps the point within half a pixel | none | verified |
| `PROSE-UI-129` | `FRAME` | A zoom MUST NOT move the caret, MUST NOT change the selection and MUST NOT write to the document: the factor, the column's left edge and the scroll offset are all it moves. | this spec section 2 | `ambre_prose::ui::input_tests::a_zoom_key_steps_the_zoom_and_moves_nothing_else` -- the caret, the selection and the commands sent, across four zoom keys | none | verified |
| `PROSE-UI-250` | `POST` | A preset picked on the zoom chip MUST zoom the page to it. A zoom key MUST move the zoom to the next preset above or below it, or back to a hundred per cent. | this spec section 3; `1-Foundations/ambre-spec-chrome.md` | `ambre_prose::ui::zoom::tests::a_step_moves_one_preset_and_stops_at_the_ends` -- each step and both ends of the ladder; `ambre_prose::ui::input_tests::a_zoom_key_steps_the_zoom_and_moves_nothing_else` -- a key steps the zoom and moves nothing else; `ambre_app::host::prose::view::tests::the_zoom_chip_closes_the_band_and_zooms_the_page` -- wasm tier, a preset picked zooms the page, and a key moves the chip | none | verified |
| `PROSE-UI-298` | `POST` | Fit to window, a row of the zoom menu, MUST zoom the page so its width fills the canvas less 16 pixels of ground on each side, inside the zoom range. | this spec section 3; `CHROME-271`; `mockup-comparison-2026-12-02.md section 1`; this spec section 2, the values the owner ruled | `ambre_prose::ui::zoom::tests::fit_to_window_fills_the_width_less_the_ground` -- the factor, the floor on a narrow canvas, and nothing before a layout; `ambre_app::host::prose::view::tests::the_zoom_chip_closes_the_band_and_zooms_the_page` -- wasm tier, the row under the ladder with its chord `Ctrl+Alt+0` (`CHROME-387`), its press, and the view draining it as view state | none | verified |
| `PROSE-UI-299` | `FRAME` | The first layout on a canvas narrower than the page less that ground MUST NOT zoom the page: the canvas reads a flow at the zoom in force (`PROSE-UI-354`). A later layout MUST NOT zoom it either. | this spec section 3; `features/ambre-spec-prose-page-rendering.md section 3` | `ambre_prose::ui::flow::tests::a_narrow_canvas_reads_the_text_reflowed_at_its_printed_size` -- a phone canvas keeps 100 % and reads a flow; `ambre_app::shell::prose_entries::a_narrow_canvas_reads_a_flow_through_each_gesture` | none | verified |

### 1.4 Resize the canvas

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-130` | `FRAME` | A canvas resize MUST NOT change the scroll offset and MUST NOT change the zoom. | this spec section 3 | `ambre_prose::ui::tests::a_resize_keeps_the_offset_and_the_zoom` | none | verified |

### 1.5 Rebuild the column from a new layout

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-131` | `POST` | A layout that arrives MUST rebuild the column: the page count, the page box and the total height MUST come from that layout. | this spec section 2 | `ambre_prose::ui::tests::a_newer_layout_replaces_the_one_in_force_and_rebuilds_the_column` | none | verified |
| `PROSE-UI-132` | `FRAME` | Rebuilding the column MUST NOT change the zoom, and MUST NOT write to the document. | derived; `PROSE-UI-299` | `ambre_prose::ui::tests::applying_a_layout_keeps_the_zoom_shapes_nothing_and_writes_nothing` | none | verified |

### 1.6 Show the page breaks

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-297` | `FRAME` | The page breaks toggle of the status bar MUST write nothing; hidden page breaks MUST close the gap between two sheets for that user alone. | this spec section 3; `CHROME-275`; `CHROME-149` | `ambre_prose::ui::zoom::tests::hidden_page_breaks_close_the_gutter_between_the_sheets` -- the gutter, the column height, the top of the second sheet and the toggle back; `ambre_app::host::prose::view::tests::the_zoom_chip_closes_the_band_and_zooms_the_page` -- wasm tier, the toggle after the ruler, pressed, a press hiding the breaks, and the view taking them with nothing sent; `ambre_app::shell::prose_entries::the_page_label_follows_the_caret_and_leaves_with_the_page_breaks` | none | verified |

### 1.7 The scroll bar

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-399` | `INV` | The scroll bar MUST show at the right edge of the canvas while the column is taller than the canvas. It MUST NOT show before a layout, nor while the column fits. | this spec section 2, the scroll bar | `ambre_prose::ui::scroll_bar::tests::the_bar_shows_only_while_the_column_is_taller_than_the_canvas` -- no layout, no page, a column that fits, and the same column zoomed | none | verified |
| `PROSE-UI-400` | `INV` | The thumb MUST stand for the part of the column the canvas shows. Its length MUST be the canvas share of the track, never under 32 px. Its top MUST sit at the fraction of its travel the offset sits at in the scroll range. | this spec section 2, the scroll bar | `ambre_prose::ui::scroll_bar::tests::the_thumb_stands_for_the_part_of_the_column_shown` -- the length, the floor and the top, at every page count, height, zoom and offset | none | verified |
| `PROSE-UI-405` | `OBS` | The page MUST draw the scroll bar over the right edge of the canvas, its thumb where the view places it, and a drag of the thumb MUST move the column. | this spec section 3; `PROSE-UI-399`; `PROSE-UI-401` | `ambre_prose::chrome_ui::the_scroll_bar_sits_on_the_canvas_edge_and_hands_back_each_move` -- wasm tier, the bar on the right edge, the thumb at its top, one element through a drag, the jump of a drag and of a press on the track | none | verified |

### 1.8 Jump with the scroll bar

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-401` | `POST` | A drag of the thumb MUST move the column so the thumb follows the pointer, up to either end of the column. | this spec section 3 | `ambre_prose::ui::scroll_bar::tests::a_dragged_thumb_moves_the_column_and_the_thumb_follows` -- any top asked, past either end included; `ambre_prose::ui::scroll_bar::tests::a_thumb_dragged_past_an_end_stops_at_it` | none | verified |
| `PROSE-UI-402` | `POST` | A press on the track outside the thumb MUST bring the top of the next page toward the press to the top of the canvas, up to the clamp of `PROSE-UI-025`. Above the thumb, a page whose top lies above the canvas MUST be that next page. | this spec section 3 | `ambre_prose::ui::scroll_bar::tests::a_press_on_the_track_turns_to_the_next_page_toward_it` -- both sides, a page cut by the canvas, and both ends; `ambre_prose::chrome_ui::the_scroll_bar_sits_on_the_canvas_edge_and_hands_back_each_move` -- wasm tier, a press below the thumb | none | verified |
| `PROSE-UI-403` | `POST` | While the thumb is dragged, a label beside it MUST name the page at the top of the canvas and the page count. | this spec section 3 | `ambre_prose::ui::scroll_bar::tests::the_bar_names_the_page_at_the_top_of_the_canvas` -- the page the status bar counts; `ambre_prose::chrome_ui::the_scroll_bar_sits_on_the_canvas_edge_and_hands_back_each_move` -- wasm tier, the label shows under a drag alone | none | verified |
| `PROSE-UI-404` | `FRAME` | The scroll bar MUST NOT change the zoom or the horizontal offset, and MUST NOT write to the document. A page it reveals MUST be asked for as a scroll asks for it (`PROSE-UI-211`). | derived; `PROSE-UI-127` | `ambre_prose::ui::scroll_bar::tests::a_dragged_thumb_moves_the_column_and_the_thumb_follows` -- the zoom, the horizontal offset and the column; `ambre_prose::ui::scroll_bar::tests::a_jump_writes_nothing_and_asks_for_the_pages_it_reveals` | none | verified |

### 1.9 Name the page in view

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-427` | `INV` | The page in view MUST be the page that holds the caret while the caret is on the canvas, and else the page that takes the most of the canvas, the earlier of two that take as much. | this spec section 2, the page in view | `ambre_prose::ui::page_label::tests::the_page_in_view_holds_the_caret_or_takes_the_most_of_the_canvas` -- a caret on the canvas, a caret scrolled off, two pages that share the canvas, and no layout | none | verified |
| `PROSE-UI-428` | `OBS` | While the sheets stand apart, a discreet label at the bottom right of the canvas, outside the document, MUST show the bare number of the page in view. Hidden page breaks and a flow MUST NOT show it. | this spec section 3; `PROSE-UI-297`; `PROSE-UI-354`; `PROSE-UI-427` | `ambre_prose::ui::page_label::tests::the_label_names_the_page_in_view_while_the_sheets_stand_apart` -- the bare number after a scroll and a caret move, none with the breaks hidden, on a flow or before a layout; `ambre_prose::chrome_ui::the_page_label_sits_at_the_bottom_right_of_the_canvas` -- wasm tier, the label left of the scroll bar at the foot of the canvas, and gone when the view takes it away; `ambre_app::shell::prose_entries::the_page_label_follows_the_caret_and_leaves_with_the_page_breaks` | none | verified |
| `PROSE-UI-429` | `OBS` | The label MUST reach a screen reader as a polite status that names the page in view out of the page count, announced when the page changes alone. | this spec section 3; `ambre-spec-accessibility.md` | `ambre_prose::chrome_ui::the_page_label_sits_at_the_bottom_right_of_the_canvas` -- wasm tier, the bare number hidden from a screen reader, and a polite atomic status that reads the page out of the count and is rewritten only when the page changes | none | verified |

### 1.10 Name the heading in view

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-548` | `INV` | The heading in view MUST be the last heading of the headings list at or before the first block the canvas shows, and none before the first heading. While the pages at the top of the canvas are on their way, the last answer MUST stand. | this spec section 2, the heading in view; `PROSE-FEAT-482` | `ambre_prose::ui::headings::tests::the_heading_in_view_is_the_last_one_at_or_above_the_top` -- each heading at the top of the canvas, then its text; `ambre_prose::ui::headings::tests::the_heading_in_view_stands_while_its_pages_are_on_their_way` | none | verified |
| `PROSE-UI-549` | `OBS` | After a jump to a heading too near the end to reach the top of the canvas, that heading MUST be the heading in view until the column moves. | this spec section 2, the heading in view | `ambre_prose::ui::headings::tests::a_heading_near_the_end_stays_in_view_until_the_column_moves` | none | verified |

### 1.11 Jump to a heading

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-550` | `POST` | A jump to a heading MUST bring its block to the top of the canvas, up to the clamp of `PROSE-UI-025`, and stop the motion a flick left. A jump to a heading the document no longer holds MUST move nothing. | this spec section 2, the heading in view; `PROSE-UI-212` | `ambre_prose::ui::headings::tests::a_jump_shows_the_heading_at_the_top_and_writes_nothing` -- a page the layout did not carry; `ambre_prose::ui::headings::tests::a_jump_to_a_deleted_heading_moves_nothing_and_blocks_no_page`; `ambre_prose::ui::input_tests::a_jump_to_a_heading_stops_a_flick` | none | verified |
| `PROSE-UI-551` | `FRAME` | A jump to a heading MUST NOT change the zoom and MUST NOT write to the document. | derived | `ambre_prose::ui::headings::tests::a_jump_shows_the_heading_at_the_top_and_writes_nothing` -- the zoom and the whole document before and after | none | verified |

### 1.12 Show the headings list

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-552` | `OBS` | The headings list on screen MUST show one row per heading of the headings list, in its order, with the text alone, one step in per level from the highest level used. | this spec section 2, the headings list on screen; `PROSE-FEAT-482`; this spec section 2, the values the owner ruled | `ambre_app::shell::prose_headings::the_list_shows_the_headings_by_level_and_marks_the_one_in_view` -- wasm tier, a renamed heading, a removed one and an empty list too; `ambre_app::host::prose::view_headings::tests::the_view_shows_the_headings_and_takes_the_focus_for_the_caret_alone` -- wasm tier; `ambre_belt::prose::tests::a_heading_pressed_in_the_list_takes_the_next_key` -- browser tier, from the toggle of the status bar | none | verified |
| `PROSE-UI-553` | `OBS` | The row of the heading in view MUST read as the current location of the list, and no other row. | this spec section 2, the headings list on screen; `PROSE-UI-548` | `ambre_app::shell::prose_headings::the_list_shows_the_headings_by_level_and_marks_the_one_in_view` -- wasm tier, each row in turn, and none above the first heading | none | verified |
| `PROSE-UI-554` | `INV` | While the headings list is open, the row of the heading in view MUST stay in sight. | this spec section 2, the headings list on screen | `ambre_app::shell::prose_headings::a_long_list_keeps_the_heading_in_view_in_sight` -- wasm tier | none | verified |
| `PROSE-UI-555` | `INV` | The headings list MUST stand on the side opposite the context panel. | this spec section 2, the headings list on screen; this spec section 2, the values the owner ruled | `ambre_app::shell::prose_headings::the_list_stands_opposite_the_panel_and_docks_beside_the_canvas` -- wasm tier, on both sides, docked and floating | none | verified |
| `PROSE-UI-556` | `INV` | The headings list MUST take a column from the canvas only where the page keeps its printed size beside it. Elsewhere it floats over the canvas. | this spec section 2, the headings list on screen; `PROSE-UI-354`; this spec section 2, the values the owner ruled | `ambre_prose::ui::headings::tests::the_list_docks_only_where_the_page_keeps_its_printed_size` -- a portrait page and a wider one; `ambre_app::shell::prose_headings::the_list_stands_opposite_the_panel_and_docks_beside_the_canvas` -- wasm tier | none | verified |
| `PROSE-UI-564` | `OBS` | A status bar of Prose 1040 pixels wide or less MUST show its view toggles by their icon alone. | this spec section 2, the headings list on screen; `CHROME-272`; `CHROME-273` | `ambre_app::shell::prose_headings::a_narrow_band_keeps_its_controls_and_shows_the_toggles_as_icons` -- wasm tier, under the shell stylesheet, at 716 px, the band beside the panel of a 1000 px window, and on each side of the width | none | verified |

### 1.13 Press a heading of the list

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-557` | `POST` | On a desktop, a press on a heading of the list MUST jump to it and put the caret at its start, after the input made before the press. | this spec section 2, the headings list on screen; `PROSE-UI-550`; `PROSE-UI-502`; this spec section 2, the values the owner ruled | `ambre_prose::ui::input_tests::a_pressed_heading_takes_the_caret_in_its_turn`; `ambre_app::shell::prose_headings::a_press_goes_to_the_heading_and_a_floating_list_closes` -- wasm tier; `ambre_app::host::prose::view_headings::tests::the_view_shows_the_headings_and_takes_the_focus_for_the_caret_alone` -- wasm tier, the page takes the keyboard focus; `ambre_belt::prose::tests::a_heading_pressed_in_the_list_takes_the_next_key` -- browser tier | none | verified |
| `PROSE-UI-558` | `POST` | A press on a heading MUST close a floating list and keep a docked one open. | this spec section 2, the headings list on screen | `ambre_app::shell::prose_headings::a_press_goes_to_the_heading_and_a_floating_list_closes` -- wasm tier | none | verified |
| `PROSE-UI-559` | `POST` | On a phone, the button of the headings list MUST open it as a sheet on the bottom edge. | this spec section 2, the headings list on screen; this spec section 2, the values the owner ruled | `ambre_app::shell::prose_headings::a_phone_opens_a_sheet_and_a_press_moves_the_view_alone` -- wasm tier, the rows and the button 44 px tall | none | verified |
| `PROSE-UI-560` | `POST` | On a phone, a press on a heading MUST close the sheet and move the view alone. The caret stays, so no keyboard rises. | this spec section 2, the headings list on screen; this spec section 2, the values the owner ruled | `ambre_app::shell::prose_headings::a_phone_opens_a_sheet_and_a_press_moves_the_view_alone` -- wasm tier; `ambre_app::host::prose::view_headings::tests::the_view_shows_the_headings_and_takes_the_focus_for_the_caret_alone` -- wasm tier | none | verified |
| `PROSE-UI-561` | `POST` | The Headings command of the palette MUST open the list with the keyboard focus on the heading in view, or on the first one above it. | this spec section 2, the headings list on screen; `ambre-spec-accessibility.md` | `ambre_app::shell::prose_headings::the_palette_enters_the_list` -- wasm tier, a second opening too; `ambre_prose::ui::commands::tests::the_headings_list_homes_in_the_status_bar_with_no_chord` | none | verified |
| `PROSE-UI-562` | `POST` | In the list, the arrows, Home and End MUST move the focus along the rows. Escape closes the list and gives the focus back to the page. | this spec section 2, the headings list on screen; `ambre-spec-accessibility.md` | `ambre_app::shell::prose_headings::the_palette_enters_the_list` -- wasm tier; `ambre_app::host::prose::view_headings::tests::the_view_shows_the_headings_and_takes_the_focus_for_the_caret_alone` -- wasm tier | none | verified |
| `PROSE-UI-563` | `FRAME` | Neither the headings list nor a press on it MUST write to the document. | derived; `CHROME-149` | `ambre_prose::ui::input_tests::a_pressed_heading_takes_the_caret_in_its_turn` -- the press sends no command; `ambre_app::shell::prose_headings::the_palette_enters_the_list` -- wasm tier, the command sends nothing | none | verified |

* **Budget.** the scroll of one page, a row of `ambre-spec-budgets.md section 1`. The culling costs
  nothing worth a row: the visible range is arithmetic over a uniform page height, not a search.
* **Boundary.** none: the scroll offset and the zoom are view state on the UI thread, where
  `UI-THREAD-004` bans a network, crypto or persistence path. `PROSE-UI-010`
  (`features/ambre-spec-prose-engine.md section 1`) keeps both out of the document.
* **Verification.** 55 `verified`. The state rows are property tests over the column in
  `crates/ambre-prose`, being arithmetic over a few numbers; the others are host tests of the view.
  The zoom about the pointer, the scroll bar on the page and the headings list on screen are also
  held at the wasm tier. The flick rows drive the ticks by hand, as the host does once a frame.

---

## 2. MODEL

**Containers.** None. Nothing here is persisted and nothing is shared.

**The column.** Pages of one size, stacked with a fixed gutter between them, centred horizontally.
A band of ground, the inset, lies above the first page and below the last. The first page then
never touches the header, and the ruler sits on ground rather than on paper (`PROSE-UI-256`). The column
is rebuilt from the layout on every layout that is applied.

```rust
/// The geometry of the page column, derived from the page layout. Owns which pages are
/// visible, where each page starts, and the inverse of that mapping.
pub struct PageColumn {
    /// The page trim width, which is what the column is centred on.
    pub page_width:      Px<Doc>,
    pub page_height:     Px<Doc>,
    pub gutter:          Px<Doc>,
    /// The ground above the first page and below the last.
    pub inset:           Px<Doc>,
    /// Zero for a layout that has not arrived yet.
    pub page_count:      Len<Page>,
    pub total_height:    Px<Doc>,
}

impl PageColumn {
    /// The pages intersecting the viewport. `None` for an empty layout, and never
    /// inverted for any scroll offset (`PROSE-UI-021`).
    pub fn visible_pages(&self, viewport: &Viewport) -> Option<Span<Page>>;
    /// Where a page starts, measured from the top of the column.
    pub fn page_top_y(&self, page: Pos<Page>) -> Px<Doc>;
    /// The inverse: the page a document Y belongs to, and the Y within that page. A Y in
    /// a gutter is assigned to the nearer page edge (`PROSE-UI-022`). `None` only for an
    /// empty layout.
    pub fn doc_y_to_page(&self, doc_y: Px<Doc>) -> Option<(Pos<Page>, Px<Doc>)>;
    /// The left edge of the column on the canvas: centred when the page fits
    /// (`PROSE-UI-026`), at the horizontal offset when it does not (`PROSE-UI-125`).
    pub fn left(&self, viewport: &Viewport) -> Px<View>;
}
```

**The camera** (`ambre-prose`):

```rust
pub struct Viewport {
    /// From the top of the column, in document pixels.
    pub scroll_y:     Px<Doc>,
    /// How far the canvas's left edge sits past a page wider than it, in document pixels.
    /// Zero while the page fits, which centres it (`PROSE-UI-251`).
    pub scroll_x:     Px<Doc>,
    /// The canvas, in screen pixels.
    pub width:        Px<View>,
    pub height:       Px<View>,
    /// The user's zoom, one at a hundred per cent (`PROSE-UI-024`).
    pub zoom:         Scale<Doc, View>,
}
```

**Screen to document, and back.** The conversion inverts exactly what the renderer applies
(`PROSE-UI-023`): subtract the column's left margin, divide by the zoom, add the scroll offset.
The result is resolved to a page before it is handed on, so a caller indexes the layout without
re-deriving which page it is on.

```rust
impl PageColumn {
    /// A canvas point as a position in the document.
    pub fn screen_to_doc(&self, viewport: &Viewport, at: Point<Px<View>>) -> DocPos;
    /// A point of a page as a canvas point, the inverse (`PROSE-UI-023`).
pub fn doc_to_screen(&self, viewport: &Viewport, page: Pos<Page>, x_in_page: Px<Doc>, y_in_page:
Px<Doc>) -> Point<Px<View>>;
}

pub enum DocPos {
    OnPage { page: Pos<Page>, x_in_page: Px<Doc>, y_in_page: Px<Doc> },
    /// The layout has no page at all.
    Empty,
}
```

`DocPos::Empty` is what a caller answers a click on an empty document with. It is a distinct
answer from a click that lands in a page margin. The first has no page, the second has a page and
no block (`features/ambre-spec-prose-page-rendering.md`).

**Culling.** A block is built for a frame when the page it starts on is in the visible range, plus
one page on each side (`PROSE-UI-007`). A block outside that range is neither shaped nor
rasterized; its runs stay cached and unbuilt.

**Window.** The view holds the pages the Logic thread last handed, not the document
(`PROSE-125`). The page count and the page box stay the document's, so the column and the scroll
range are whole. A frame whose built pages fall outside the window asks for them, four pages of
margin on each side (`PROSE-UI-211`). A page not carried yet draws as a blank sheet until the
answer comes.

A block revealed off the window is asked for by its id, and the view scrolls to it
once a layout carries it (`PROSE-UI-212`). The flow order and the two ends of the text stay
global, so a selection of the whole document holds without its blocks.

**Zoom.** The chip and the keys pick a factor on a ladder of nine presets, from a quarter to four
times (`PROSE-UI-250`). A key and the chip keep the line at the top of the canvas in place.

A wheel held with `Ctrl`, a trackpad pinch included, zooms about the pointer
(`PROSE-UI-128`). The factor comes from the one engine, clamped (`PROSE-UI-024`). The engine's
transform solves both offsets that keep the point under the pointer, then both are clamped
(`PROSE-UI-025`). A page that fits recentres (`PROSE-UI-026`), so only a page wider than the canvas
keeps the point sideways. It writes nothing to the document.

A page wider than the canvas scrolls sideways under the horizontal half of the wheel, from edge to
edge (`PROSE-UI-251`). A page that fits has no horizontal offset.

```rust
impl ProseUiState {
    /// Zoom about a screen point, through `ambre_core::Zoom::about`.
    pub fn zoom_about(&mut self, asked: Scale<Doc, View>, at: Point<Px<View>>) -> ZoomChange;
    /// Move a page wider than the canvas sideways, up to its edges.
    pub fn scroll_across(&mut self, dx: Px<View>);
    /// Show the pages at a factor, clamped to the ladder, the top of the canvas kept.
    pub fn zoom_to(&mut self, zoom: Scale<Doc, View>) -> ZoomChange;
    /// One preset up or down, or back to a hundred per cent (`PROSE-UI-250`).
    pub fn step_zoom(&mut self, step: ZoomStep) -> ZoomChange;
}
```

**The scroll bar.** A DOM bar lies over the right edge of the canvas. It shows where the canvas
sits in the column, and one drag takes the reader to any page. The view publishes its geometry in
pixels of the view, as it publishes the ruler. The bar shows only while the column is taller than
the canvas (`PROSE-UI-399`).

The track is the height of the canvas. The thumb is as long as the
canvas share of the column, and never under 32 px. A long document then keeps a thumb a finger
can hold (`PROSE-UI-400`).

The thumb travels the track less its own length, and the offset travels the scroll range. The
thumb top and the offset sit at the same fraction of their two ranges, so the mapping inverts
exactly. A drag hands the view the thumb top the pointer asks for, and the view sets the offset
from it, clamped (`PROSE-UI-401`). While the thumb moves, a label names the page at the top of
the canvas and the page count (`PROSE-UI-403`).

A press on the track turns to the next page toward it, its top at the top of the canvas
(`PROSE-UI-402`). A page cut by the top of the canvas is the next page above: the reader sees its
start first.

A drag and a press set the offset as a reveal does. Each is a position, not a pan, so no kinetic
step carries it (`KINETIC-001`). The pages it reveals are asked for on the next frame
(`PROSE-UI-211`).

```rust
impl ProseUiState {
    /// The scroll bar of the canvas, or `None` while the column fits it (`PROSE-UI-399`).
    pub fn scroll_bar(&self) -> Option<ScrollBar>;
    /// Move the column to where a drag of the thumb or a press on the track asks.
    pub fn scroll_bar_jump(&mut self, jump: BarJump);
}
```

**The page in view.** The page the reader is on is the page that holds the caret, while the caret
is on the canvas. A reader who types reads the page they type on. Once the caret leaves the
canvas, the page that takes the most of it wins, the earlier of two that take as much
(`PROSE-UI-427`). The label at the foot of the canvas and the status bar read this one page, so
they never disagree (`PROSE-FEAT-339`). The label of a drag names the page at the top of the
canvas instead, since the thumb stands for that top (`PROSE-UI-403`).

```rust
/// What the label at the bottom right of the canvas names (`PROSE-UI-428`).
pub struct PageLabel { pub page: Pos<Page>, pub count: Len<Page>, pub canvas: Size<Px<View>> }

impl ProseUiState {
    /// The page in view, or `None` for a layout with no page (`PROSE-UI-427`).
    pub fn page_in_view(&self) -> Option<Pos<Page>>;
    /// The label, or `None` while the sheets touch or the canvas reads a flow.
    pub fn page_label(&self) -> Option<PageLabel>;
}
```

**The heading in view.** The reader is in the section whose heading last passed the top of the
canvas (`PROSE-UI-548`). The view finds the first block that shows, then the last heading of the
headings list at or before it in the flow. The flow order holds every block of the document, so a
heading off the window is found too. The search reads the headings alone, never the document.

A block counts as shown from one pixel on. The offset of a block is a sum of rounded lengths.
The block above a heading at the top can then keep a fraction of a pixel on the canvas.

A jump to a heading is a reveal of its block (`PROSE-UI-550`). A heading of the last page cannot
reach the top, so an earlier one stands there after the jump. The heading the reader asked for
stays the heading in view until the column moves (`PROSE-UI-549`).

```rust
impl ProseUiState {
    /// Bring a heading to the top of the canvas.
    pub fn go_to_heading(&mut self, heading: BlockId);
    /// The heading the reader is in, or `None` before the first one.
    pub fn heading_in_view(&mut self) -> Option<BlockId>;
}
```

**The headings list on screen.** Each reader opens it for themselves, a viewer too. It is view
state, so it starts closed on each visit and reaches no collaborator (`PROSE-UI-563`). A row shows
the text of its heading, on two lines at most, and its tooltip gives the whole of it. A screen
reader hears the text and the level. The heading in view is the current location of the list.

The list docks where the canvas keeps the width of the page and the ground of Fit to window beside
it (`PROSE-UI-556`). A narrower canvas would read a flow, and each opening would lay the text out
again. There the list floats, and closes after a press, since it covers the page (`PROSE-UI-558`).

The Headings toggle is the fourth of the band. Beside an open context panel, the words of four
toggles pushed the zoom out of a window of 1100 pixels. So a narrow band shows their icons alone,
and each keeps its name and its tooltip (`PROSE-UI-564`). The width holds the French words and the
figures of a long document.

A press that moves the caret takes the input path. It then waits behind the text typed before it
(`PROSE-UI-557`). A press on a phone moves the view alone, so no keyboard rises over the page.

```rust
impl ProseUiState {
    /// Where the list goes, from the width of the canvas and where the list
    /// stands now.
    pub fn headings_dock(&self, beside: HeadingsDock) -> HeadingsDock;
}
```

**Scroll.** Every path that moves the scroll offset clamps it to the column's own range afterwards
(`PROSE-UI-025`). Those paths are the wheel, a drag past the viewport edge, a caret the keyboard
has to reveal, and a relayout that shortened the document. A relayout is the case that matters.
Deleting the last twenty pages leaves an offset past the end of a column that no longer has one.

**Code:** `crates/ambre-prose/src/ui/column.rs` holds the column and the viewport. The scroll
bar and its jumps live in `ui/scroll_bar.rs`, and its element in `chrome/scroll_bar.rs`.
`ui/mod.rs` holds the scroll, the resize and the layout that rebuilds the column. `ui/zoom.rs` holds
the ladder, the clamp and the step. `ui/headings.rs` holds the heading in view, the jump and
the place of the list, and `chrome/headings.rs` its elements.

**The values the owner ruled.** The owner ruled the first value of this table on 2026-12-10, and
the others on 2026-12-25, on a mockup. Each row it names cites the reason the table gives.

| Row | Value | Reason |
| :--- | :--- | :--- |
| `PROSE-UI-298` | Fit to window leaves 16 px of ground on each side | a page edge needs ground to read as paper, and the same value drives the switch to a flow |
| `PROSE-UI-555`, `PROSE-UI-556`, `PROSE-UI-559` | a column opposite the context panel, opened from the status bar; a sheet on a phone; it floats where a column would lay the text out again | an open column also tells the reader where they are |
| `PROSE-UI-552` | no heading number in the list | the page draws none |
| `PROSE-UI-557`, `PROSE-UI-560` | a press moves the caret too on a desktop, and the view alone on a phone | the next key types at the heading; on a phone the keyboard would cover it |

---

## 3. SURFACE

| Trigger | Behaviour |
|---|---|
| the wheel, a two-finger glide | scrolls the column vertically, and a page wider than the canvas sideways (`PROSE-UI-251`) |
| a finger dragged on the page | scrolls the column, and a flick keeps it moving (`PROSE-UI-217`), on the shared model of `1-Foundations/ambre-spec-kinetic-scroll.md`; a finger that barely moves is a tap |
| a drag past the top or bottom edge | scrolls while the drag continues (`features/ambre-spec-prose-selection.md`) (`PROSE-UI-038`) |
| a caret move that leaves the viewport | scrolls the minimum needed to bring the caret back, with a margin (`PROSE-UI-158`) |
| `Ctrl` with `=`, `-` or `0` | zooms in, zooms out, returns to a hundred per cent (`PROSE-UI-250`) |
| a preset of the zoom chip, at the end of the status bar | zooms to that preset (`PROSE-UI-250`, `CHROME-206`) |
| `Ctrl` with the wheel, a trackpad pinch | zooms about the pointer (`PROSE-UI-128`) |
| a canvas resize | keeps the offset and the zoom, recentres the column, re-culls; a flow is laid out again after it (`PROSE-UI-359`) |
| a layout that changed the page count | rebuilds the column, then clamps the offset (`PROSE-UI-025`) |
| Fit to window, under the ladder of the zoom chip | fills the width of the canvas, 16 pixels of ground on each side (`PROSE-UI-298`) |
| the first layout on a canvas narrower than the page | keeps the zoom; the canvas reads a flow (`PROSE-UI-299`, `PROSE-UI-354`) |
| a canvas whose width changes, under a flow | lays the flow out again at the new width, the line at the top kept (`PROSE-UI-359`) |
| the Page breaks toggle of the status bar | closes or opens the gutter between two sheets, for this user alone (`PROSE-UI-297`) |
| a drag of the thumb of the scroll bar | moves the column with the thumb, and names the page at the top of the canvas (`PROSE-UI-401`, `PROSE-UI-403`) |
| a press on the track of the scroll bar | brings the top of the next page toward the press to the top of the canvas (`PROSE-UI-402`) |
| a scroll, a caret move, a new layout | the label at the bottom right of the canvas shows the bare number of the page in view, as `3` (`PROSE-UI-428`); a screen reader hears `Page 3 of 12` when the page changes (`PROSE-UI-429`) |
| the Page breaks toggle, hiding the breaks; a flow | the label leaves: the sheets read as one, and no page is in view (`PROSE-UI-428`) |
| the Headings toggle of the status bar; its button in the zoom chip of a phone | opens and closes the headings list (`PROSE-UI-552`, `PROSE-UI-559`) |
| Headings, in the command palette | opens the list with the keyboard focus on the heading in view (`PROSE-UI-561`) |
| a press on a heading of the list, `Enter` too | shows the heading, and moves the caret to it on a desktop (`PROSE-UI-557`) |
| `Escape` in the list | closes it, and the page takes the focus back (`PROSE-UI-562`) |

The label is not a region of `1-Foundations/ambre-spec-shell.md`: it homes no command and takes
no press. It sits over the canvas, as the scroll bar does, left of the bar and above the foot of
the canvas. It publishes no cover, since the pointer passes through it to the page. Its words come
from the strings of the interface language, as the status bar's do.

The zoom control itself is chrome, not canvas, and lives with the rest of the application chrome.

Fit to window answers `Ctrl+Alt+0` and `Ctrl+Shift+0` (`CHROME-387`). Windows reads AltGr as `Ctrl`
with `Alt`, so a French keyboard types `@` under the first chord. On a page, `Shift+1` types an
exclamation mark, so the board alone takes that chord.

---

## 4. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| Pages are a uniform column with a fixed gutter | a per-page offset table | it costs a binary search per frame for a document that has no section break, which is the only thing that would eventually need it. Uniform, the column's geometry is three numbers and the visible range is a division, and a scroll offset stays meaningful across a relayout because only the count changes |
| A gutter position snaps to the nearer page edge | returning no page for a gutter | it is what made a click between pages resolve to nothing. A pointer between two pages is a real event with no correct answer in the gutter itself, so returning nothing pushes the decision into every caller and each invents a different fallback |
| An empty layout is a first-class case | assuming at least one page | the engine guarantees it for a live document and cannot guarantee it before the first layout, and a document opens before its first layout arrives. Answering the empty column explicitly is cheaper than an underflow at every call site |
| The scroll offset is clamped after the fact, never assumed valid | validating the offset where it is set | four independent paths move it and a fifth changes what valid means. Clamping at each of the four leaves the fifth uncovered, and a relayout is exactly the fifth |
| Zoom is anchored on a point, not on the column centre | zooming about the viewport centre | it moves what the reader was looking at off screen, and they scroll to find it again. It is what a page-fit control does, and that is a different gesture |
| The zoom range is a quarter to four | an open-ended zoom | it produces two unusable states with no affordance to leave them: below a quarter a page of body text is unreadable and the reader is looking at a thumbnail we do not draw, and above four a line no longer fits the width, which is where zoom stops helping and reflow would be needed instead |
| The camera is applied locally and the culling follows | routing the scroll through the engine | it puts a round trip inside every scroll. Scrolling is direct manipulation and the content already on screen only needs a different offset to be correct; a virtually scrolled grid routes it because its content is fetched by index |
| Only what is on screen is built | painting the whole document each frame | it makes a long document unusable rather than slow: a hundred pages rebuilt per frame is the frame budget spent many times over, and the reader is looking at one of them. Culling by page also makes the cost of a document independent of its length |
| The scroll bar is a DOM element over the canvas | the native scroll bar of a tall element under the canvas | it moves a DOM box the size of the whole column, and the browser then owns an offset the view also holds. Two owners of one offset drift apart on every clamp, zoom and relayout. The bar renders what the view publishes, as the ruler does |
| The headings list takes no chord | `Ctrl+Alt+H` | Windows reads AltGr as `Ctrl` with `Alt`. Under `H`, AltGr types a capital sharp s on the newer German keyboards, and starts a dead key on the newer French one. On a Mac, `Option+Command+H` hides the other applications. The palette opens the list in a few keys |
| The headings list is a column | a menu of the status bar that names the heading in view | it closes after each press, so a reader who compares two sections opens it each time |
| The thumb has a floor of 32 px | a thumb in exact proportion | a three-hundred-page document leaves a thumb of a few pixels, which no finger and few pointers can hold |
| One page of overscan on each side | building only the visible pages | it flashes on a fast scroll. A scroll reveals at most a page before the next frame, so one page of overscan covers the reveal, and two doubles the build cost for a case that does not occur |

---

## 5. NOT BUILT, AND NOT YET RULED

* **The anchor on the caret is not built.** A key and the chip keep the top of the canvas in place.
  A touch pinch is not built either (`1-Foundations/ambre-spec-ui.md`, `UI-THREAD-013`).
* **The page frames no selection.** No command asks for the selection to fill the canvas, so
  `ZOOM-007` holds on the board and the grid alone (`1-Foundations/ambre-spec-zoom.md`).
* **The zoom does not survive a reload.** It is view state and nothing writes it anywhere. A
  reader who zooms to a hundred and fifty per cent does it again on the next visit.
* **The headings list does not stay open on the next visit.** The mockup lets each user keep their
  choice. It needs a setting of the account, as the formatting marks have (`PROSE-UI-443`).
* **No scroll bar shows the horizontal offset.** The wheel reaches a wide page edge to edge, and
  nothing on screen says how much of it lies out of view. The bar of section 2 is vertical alone.
* **A pageless mode would replace this column.** `meta/pageless` is a container the schema carries
  as deferred. With it set, the layout is linear, the gutters go and the width follows the
  viewport. The flow of a narrow canvas is that geometry for one reader, with no gutter and its
  slices touching (`features/ambre-spec-prose-page-rendering.md section 2`).
