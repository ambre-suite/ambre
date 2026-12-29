# AMBRE -- FEATURE: THE CHARTS OF A SHEET

**Type:** Vertical (feature)

> A user selects a table of sales and presses the chart of the creation bar. A chart stands beside
> the table at once, and the user drags it under the totals.

A chart is one model for a sheet and a board (`1-Foundations/ambre-spec-charts.md`). This document
says what a user does to a chart over the cells.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-335` | `OBS` | While a chart is selected, a key, a cut or a menu entry MUST act on the chart and never on a cell. | this spec section 4 | `ambre_trame::ui::view::view_tests::floating::a_press_selects_the_chart_and_a_press_on_a_cell_leaves_it`; `ambre_trame::ui::view::view_tests::floating::a_key_over_a_chart_reaches_no_cell`; `ambre_trame::ui::view::view_tests::floating::the_menu_of_a_chart_acts_on_it`; `ambre_trame::tests::chrome_chart::the_panel_deletes_the_chart` | none | verified |
| `TRAME-UI-327` | `OBS` | The grid MUST tint the cells the selected chart reads, and hide the selection of the cells meanwhile. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_trame::ui::view::view_tests::floating::a_chart_draws_in_its_box_and_tints_its_cells` | none | verified |

### 1.2 Make a chart

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-334` | `OBS` | Insert a chart MUST make one of the selection at once, selected, in view and clear of the cells it draws. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_trame::ui::view::view_tests::floating::insert_a_chart_makes_one_of_the_selection`; `ambre_trame::ui::view::view_tests::floating::a_lone_cell_charts_its_block` -- a lone cell charts the block around it; `ambre_belt::trame_grid::tests::charts::a_chart_is_made_changed_and_deleted`; `ambre_trame::ui::view::view_tests::covering::a_new_chart_never_covers_its_cells` -- room on the right, none, cells taller than the view, and the last column; `ambre_trame::ui::view::view_tests::covering::a_new_chart_on_a_phone_comes_into_view` | none | verified |

### 1.3 Move, resize and delete a chart

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-322` | `OBS` | A finger MUST move the chart a tap selected, and scroll the sheet anywhere else. | this spec section 4 | `ambre_trame::ui::view::view_tests::floating::a_finger_moves_the_selected_chart` | none | verified |
| `TRAME-UI-323` | `OBS` | A drag of a chart MUST move it as one undo step, and Escape MUST leave it where it stood. | this spec section 4 | `ambre_trame::ui::view::view_tests::floating::a_drag_moves_a_chart_and_a_drag_back_returns_it`; `ambre_trame::ui::view::view_tests::floating::escape_drops_a_drag`; `ambre_trame::ui::floating::tests::a_move_keeps_the_size` | none | verified |
| `TRAME-UI-324` | `OBS` | A handle of the selected chart MUST move its own edges alone, and keep the shape under Shift at a corner. | this spec section 4 | `ambre_trame::ui::view::view_tests::floating::a_handle_resizes_a_chart_and_back`; `ambre_trame::ui::floating::tests::a_handle_moves_its_own_edges`; `ambre_trame::ui::floating::tests::a_corner_with_shift_keeps_the_shape` | none | verified |
| `TRAME-UI-325` | `OBS` | The keys MUST nudge the selected chart, go to the next one and delete it. | this spec section 4 | `ambre_trame::ui::view::view_tests::floating::the_keys_of_a_chart`; `ambre_trame::ui::view::view_tests::floating::the_palette_selects_the_next_chart` | none | verified |
| `TRAME-UI-326` | `OBS` | A move the Logic thread refuses MUST put the chart back where it stood. | this spec section 3; `BUS-018` | `ambre_trame::ui::view::view_tests::floating::a_refused_move_puts_the_chart_back` | none | verified |

### 1.4 Set a chart

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-332` | `OBS` | The panel MUST show the settings of the selected chart in place of those of the cells. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_trame::ui::view::view_tests::chart_panel::the_panel_follows_the_selected_chart`; `ambre_trame::ui::view::view_tests::chart_panel::a_frame_with_no_change_publishes_no_chart`; `ambre_trame::ui::view::view_tests::chart_panel::each_setting_of_a_chart_goes_and_comes_back`; `ambre_trame::ui::view::view_tests::chart_panel::markers_and_curves_go_to_each_series_at_once`; `ambre_trame::ui::view::view_tests::chart_panel::the_gap_goes_from_none_to_its_most`; `ambre_trame::tests::chrome_chart::a_selected_chart_takes_the_panel_and_gives_it_back`; `ambre_trame::tests::chrome_chart::a_press_on_a_choice_writes_it`; `ambre_trame::tests::chrome_chart::a_switch_turns_a_setting_on_and_off`; `ambre_trame::tests::chrome_chart::a_text_is_written_when_the_user_leaves_its_field`; `ambre_trame::tests::chrome_chart::a_new_value_keeps_the_controls_in_place`; `ambre_trame::tests::chrome_chart::the_slider_of_the_gap_writes_its_place`; `ambre_belt::trame_grid::tests::charts::a_chart_is_made_changed_and_deleted`; `ambre_trame::tests::chrome_chart::the_bar_of_the_kinds_has_a_line_between_two_kinds_alone` | none | verified |
| `TRAME-UI-333` | `OBS` | A chart MUST read the cells the user types, and refuse a text that names none. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_trame::ui::view::view_tests::chart_panel::a_chart_reads_other_cells_and_keeps_the_look_of_its_series`; `ambre_trame::ui::view::view_tests::chart_panel::rows_and_columns_change_hands_and_back`; `ambre_trame::ui::view::view_tests::chart_panel::a_chart_of_another_sheet_keeps_reading_it`; `ambre_trame::ui::chart_range_form_state::tests::cells_the_user_types_are_read_once_the_field_is_left`; `ambre_trame::ui::chart_range_form_state::tests::a_text_that_names_no_cells_is_refused_and_kept`; `ambre_trame::ui::chart_range_form_state::tests::a_repeat_of_the_document_keeps_the_field`; `ambre_trame::tests::chrome_chart::the_cells_of_a_chart_are_typed_and_swapped`; `ambre_belt::trame_grid::tests::charts::a_chart_is_made_changed_and_deleted` | none | verified |
| `TRAME-UI-320` | `OBS` | The panel MUST write no axis whose minimum reaches its maximum, and say why. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_trame::ui::view::view_tests::chart_panel::a_format_of_the_panel_reads_back`; `ambre_trame::ui::chart_axis_form_state::tests::an_end_the_user_leaves_is_written_and_an_empty_one_is_automatic`; `ambre_trame::ui::chart_axis_form_state::tests::a_field_that_reads_wrong_says_why_and_writes_nothing`; `ambre_trame::ui::chart_axis_form_state::tests::a_value_of_another_user_leaves_the_field_being_filled`; `ambre_trame::ui::chart_axis_form_state::tests::an_end_reads_and_shows_in_the_number_form_of_the_document`; `ambre_trame::ui::chart_axis_form_state::tests::the_form_never_writes_an_axis_nobody_can_draw`; `ambre_trame::tests::chrome_chart::the_ends_of_an_axis_are_typed_and_emptied` | none | verified |
| `TRAME-UI-321` | `OBS` | The panel MUST raise, take out and add the series of a chart, and keep the last one. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_trame::ui::view::view_tests::chart_panel::a_series_goes_up_leaves_and_comes_back`; `ambre_trame::ui::view::view_tests::chart_panel::the_last_series_of_a_chart_stays`; `ambre_trame::tests::chrome_chart::the_buttons_of_a_series_raise_it_take_it_out_and_add_one`; `ambre_trame::tests::chrome_chart::a_combined_chart_picks_the_shape_of_a_series` | none | verified |
| `TRAME-UI-357` | `OBS` | The panel of a pie or a doughnut over several series MUST name the ones it draws. | this spec section 4; `CHART-016`, `CHART-059` | `ambre_trame::ui::view::view_tests::chart_panel::the_panel_names_the_series_of_a_round_chart`; `ambre_trame::tests::chrome_chart::the_panel_of_a_pie_says_what_it_draws` | none | verified |
| `TRAME-UI-358` | `OBS` | The panel MUST say that a chart pools slices, or leaves out bars it has no room for. | this spec section 4; `CHART-038`, `CHART-040` | `ambre_trame::ui::view::view_tests::chart_panel::the_panel_says_what_the_drawing_leaves_out` | none | verified |
| `TRAME-UI-359` | `OBS` | A chart that a key, the palette or its own making selects MUST scroll into view. | this spec section 4 | `ambre_trame::ui::view::view_tests::floating::a_chart_selected_out_of_view_comes_into_it` | none | verified |
| `TRAME-UI-374` | `OBS` | Switch rows and columns, from the menu of the chart, MUST exchange the series and the places. | this spec section 4; `TRAME-UI-335` | `ambre_trame::ui::view::view_tests::floating::the_menu_switches_rows_and_columns_and_back`; `ambre_trame::ui::why_off::tests::a_chart_command_asks_for_a_chart` -- off for a chart whose cells are gone | none | verified |
| `TRAME-UI-375` | `OBS` | `Shift+F10` and the menu key MUST open the menu of the selected chart beside it. | this spec section 4; `TRAME-UI-188`; `TRAME-UI-335` | `ambre_trame::ui::view::view_tests::floating::the_menu_keys_open_the_menu_of_the_chart`; `ambre_belt::trame_grid::tests::charts::a_chart_leaves_as_a_picture` -- browser tier | none | verified |
| `TRAME-UI-376` | `OBS` | The selected chart MUST carry a bar above it, or below it where the grid leaves no room above: its kinds, Copy as a picture and Delete. | this spec section 4, ruled by the owner on 2026-12-27; `CHROME-208` | `ambre_trame::ui::view::view_tests::floating::the_bar_of_a_chart_follows_it`; `ambre_trame::tests::chrome_chart::the_bar_of_a_chart_changes_its_kind_and_copies_it` -- wasm tier; `ambre_trame::ui::panel::tests::the_clipboard_homes_in_the_menu_and_the_panel_holds_every_formatting_command` -- each entry is a control of the panel | none | verified |
| `TRAME-UI-377` | `OBS` | On a phone, the quick sheet over a selected chart MUST show the entries of its bar in place of those of the cells. | this spec section 4; `CHROME-474`; `TRAME-UI-335` | `ambre_trame::tests::chrome_chart::the_quick_sheet_of_a_chart_names_no_cell` -- wasm tier | none | verified |
| `TRAME-UI-378` | `OBS` | The context panel over the cells and the menu of a cell MUST each offer Insert a chart. | this spec section 4, ruled by the owner on 2026-12-26; `CHROME-209`; `CHROME-436` | `ambre_trame::ui::data_tools::tests::the_plus_row_offers_the_hidden_data_sections` -- the "+" row of the panel; `ambre_trame::ui::commands::tests::the_cell_menu_lists_the_rows_of_the_mockup`; `ambre_trame::tests::chrome_ui::the_data_sections_show_a_rule_and_the_plus_row_opens_the_rest` -- wasm tier, the press; `ambre_belt::trame_grid::tests::charts::the_panel_and_the_menu_of_a_cell_insert_a_chart` -- browser tier | none | verified |
| `TRAME-UI-379` | `OBS` | The pointer over a mark of a chart MUST open a bubble with its words, which closes when the pointer leaves the mark or the user presses, scrolls or types. | this spec section 4; `CHART-060`; `CANVAS-120` | `ambre_trame::ui::view::view_tests::floating::the_pointer_over_a_mark_says_its_value` | none | verified |
| `TRAME-UI-380` | `OBS` | Cut and Copy over a selected chart MUST take the chart, and Paste in the same document MUST bring it back: beside the chart selected then, or with its corner on the active cell. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_trame::ui::view::view_tests::floating::a_chart_is_cut_copied_and_pasted`; `ambre_trame::logic::floating::convergence_tests::two_peers_draw_the_same_objects` -- a cut and a paste among the other edits; `ambre_belt::trame_grid::tests::charts::a_chart_is_cut_and_pasted` -- browser tier | none | verified |
| `TRAME-UI-381` | `OBS` | The clipboard MUST hold the cells a chart reads, and a paste in another document or as plain text MUST write them. | this spec section 4; `TRAME-UI-335` | `ambre_trame::ui::view::view_tests::floating::a_chart_is_cut_copied_and_pasted`; `ambre_trame::ui::view::view_tests::floating::a_paste_that_is_no_chart_goes_to_the_cells` | none | verified |
| `TRAME-UI-387` | `OBS` | The panel over horizontal bars, and over no other kind, MUST offer the end the bars start from: the top or the bottom. | this spec section 4; `CHART-052` | `ambre_trame::tests::chrome_chart::the_order_of_the_bars_is_picked_over_horizontal_bars_alone` -- wasm tier, the press; `ambre_trame::ui::view::view_tests::chart_panel::the_bars_start_from_the_bottom_and_from_the_top_again` | none | verified |
| `TRAME-UI-402` | `OBS` | A chart MUST hide the text, the borders and the marks of the cells under it, and what it covers of another chart. | this spec section 3; `CANVAS-122` | `ambre_trame::ui::view::view_tests::covering::a_chart_hides_the_text_under_it`; `ambre_trame::ui::view::view_tests::covering::a_chart_hides_the_marks_of_the_cells`; `ambre_trame::ui::view::view_tests::covering::an_open_editor_stands_over_a_chart`; `ambre_trame::ui::view::view_tests::covering::a_chart_passes_under_a_frozen_band`; `ambre_trame::ui::renderer::covered::tests::a_mark_shows_where_no_object_stands`; `ambre_trame::logic::print::tests::a_printed_chart_covers_the_text_under_it`; `ambre_belt::trame_grid::tests::charts::a_chart_hides_a_filled_cell` -- the pixels | none | verified |

* **Budget.** none of its own: a chart draws and reduces inside `1-Foundations/ambre-spec-budgets.md`.
* **Boundary.** none of its own: a chart is document content, sealed with it (`ZK-001`).
* **Verification.** 25 `verified`.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| drags a chart | inserts a row above it | the corner on its cell, one line lower | the chart where Alice left it, one row lower | `logic::floating::convergence_tests` |
| deletes a chart | drags it at the same moment | no chart | the chart gone on both screens | `logic::floating::tests::a_chart_deleted_while_edited_is_gone_on_both` |
| selects a chart | looks at the sheet | nothing new | the handles on the screen of Alice alone | `ui::view::view_tests::floating` |

---

## 3. MODEL

**Container.** `floating_{sheet}`, one record per object over the cells
(`ambre-spec-trame-schema.md section 5`).

**A gesture draws from a place of its own** in the view. The release sends one command, and the
chart stays where it was dropped until the answer. A refusal drops that place (`TRAME-UI-326`).

**The corner keeps its cell in a resize.** A resize from the right or the bottom writes the size
alone, so a peer who moves the chart meanwhile keeps the move.

**An object covers the cells.** `draw_floating` is the one place that draws the objects, from the
back to the front, and it raises the surface before each one (`CANVAS-122`). The selection and the
buttons of the cells lie in the overlay, over that layer. `ambre_trame::ui::renderer::covered` cuts
each of them by the boxes of the objects (`TRAME-UI-402`). An open editor stands over a chart, and
a chart passes under a frozen band.

**Code:** `ambre_trame::ui::floating` holds the objects, the gestures and where they stand.
`ambre_trame::ui::chart_panel` holds what the panel shows and the command of each control.
`ambre_trame::ui::view::floating` reads the events, and `ambre_trame::ui::renderer` draws.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| Insert a chart, in the creation bar, the "+" row of the panel, the menu of a cell, the Insert sheet of a phone and the palette (`TRAME-UI-378`) | a chart of the selection, or of the block around a lone cell (`TRAME-UI-334`) |
| a press on a chart | selects it, and says it to a screen reader (`TRAME-UI-335`, `CHART-027`) |
| the pointer over a mark | a bubble with the series, the label and the value (`TRAME-UI-379`, `CHART-060`) |
| a drag of the chart, or of a handle | moves or resizes it; Shift keeps the line or the shape (`TRAME-UI-323`, `TRAME-UI-324`) |
| an arrow, with Shift | moves it one pixel of the sheet, or ten (`TRAME-UI-325`) |
| Tab, Shift+Tab | the next chart or picture, the one before, brought into view (`TRAME-UI-325`, `TRAME-UI-359`) |
| Delete, Backspace | deletes it (`TRAME-UI-325`) |
| Ctrl+X, Ctrl+C, Ctrl+V | cuts it, copies it, brings it back (`TRAME-UI-380`); elsewhere the paste writes its cells (`TRAME-UI-381`) |
| Escape, or a press on a cell | leaves the chart, and the cells show their selection again (`TRAME-UI-335`) |
| the bar beside a selected chart | its kinds, Copy as a picture, Delete (`TRAME-UI-376`); the quick sheet of a phone shows them (`TRAME-UI-377`) |
| the secondary button, a long press, `Shift+F10` or the menu key (`TRAME-UI-375`) | Cut, Copy and Paste (`TRAME-UI-380`), Duplicate, Copy as a picture, Save as a picture, Switch rows and columns, Bring to front, Send to back, Delete (`TRAME-UI-335`, `TRAME-UI-374`) |
| Kind, in the panel | the kind, and Apart, Stacked or 100% where the kind stacks (`TRAME-UI-332`) |
| Cells, Switch rows and columns, Empty cells | what the chart reads, and how a line crosses a hole (`TRAME-UI-333`) |
| the lines of the series, Add a series | the colour, the order, in or out; in a combined chart the shape and the axis too (`TRAME-UI-321`) |
| Title, Legend, Labels, Bar gap, Markers, Smoothed line | the look of the whole chart (`TRAME-UI-332`) |
| Axes | the titles, the minimum, the maximum, the step, the format and the grid lines (`TRAME-UI-320`) |
| Bars from | horizontal bars from the top, or from the bottom as Excel draws them (`TRAME-UI-387`) |
| True intervals | days at their distance, over an axis of dates (`TRAME-UI-332`) |
| Description | the words of a screen reader, in place of the ones Ambre writes (`CHART-028`) |

**A control that would change nothing does not show.** A pie has no axis, and its slices take the
colours of the theme.

**Add a series** brings back the first series taken out. With none out, the range takes the next
line of the sheet, and the control waits at the last line.

**A chart on the clipboard** stays in the memory of its document. The system clipboard takes the cells
alone, and none when they stand on another sheet than the chart. A chart cited by its cells means
nothing in another document, so the values are what a paste there can use.

**A new chart** stands on the right of its range when the view has the room, else under the last row
of the range. The view scrolls to it, and the first rows of the range stay in view when both fit. A
range that reaches the last row of the sheet keeps the chart on its right, and the view goes there.
In a view narrower than a chart, the chart takes the width of the view.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The chart is made at once | a dialog that asks for the kind and the range | the kind proposed is right most of the time, and the panel changes it in one press |
| A chart is drawn with the cells | a page element over the canvas | the chart would lag behind a scroll, and a print would need a second painter |
| A finger moves the selected chart alone | any chart under the finger | a sheet that holds a wide chart could not scroll |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A chart of another sheet goes with no cell.** The tint shows the cells of the active sheet alone.
* **A selection of two charts.** One is selected at a time.
