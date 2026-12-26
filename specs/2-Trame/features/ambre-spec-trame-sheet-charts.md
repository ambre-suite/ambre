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
| `TRAME-UI-321` | `OBS` | While a chart is selected, a key, a cut or a menu entry MUST act on the chart and never on a cell. | this spec section 4 | `ambre_trame::ui::view::view_tests::floating::a_press_selects_the_chart_and_a_press_on_a_cell_leaves_it`; `ambre_trame::ui::view::view_tests::floating::a_key_over_a_chart_reaches_no_cell`; `ambre_trame::ui::view::view_tests::floating::the_menu_of_a_chart_acts_on_it` | none | verified |
| `TRAME-UI-327` | `OBS` | The grid MUST tint the cells the selected chart reads, and hide the selection of the cells meanwhile. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_trame::ui::view::view_tests::floating::a_chart_draws_in_its_box_and_tints_its_cells` | none | verified |

### 1.2 Make a chart

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-320` | `OBS` | Insert a chart MUST make one of the selection at once, beside its cells, inside the view and selected. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_trame::ui::view::view_tests::floating::insert_a_chart_makes_one_of_the_selection`; `ambre_trame::ui::view::view_tests::floating::a_lone_cell_charts_its_block` -- a lone cell charts the block around it | none | verified |

### 1.3 Move, resize and delete a chart

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-322` | `OBS` | A finger MUST move the chart a tap selected, and scroll the sheet anywhere else. | this spec section 4 | `ambre_trame::ui::view::view_tests::floating::a_finger_moves_the_selected_chart` | none | verified |
| `TRAME-UI-323` | `OBS` | A drag of a chart MUST move it as one undo step, and Escape MUST leave it where it stood. | this spec section 4 | `ambre_trame::ui::view::view_tests::floating::a_drag_moves_a_chart_and_a_drag_back_returns_it`; `ambre_trame::ui::view::view_tests::floating::escape_drops_a_drag`; `ambre_trame::ui::floating::tests::a_move_keeps_the_size` | none | verified |
| `TRAME-UI-324` | `OBS` | A handle of the selected chart MUST move its own edges alone, and keep the shape under Shift at a corner. | this spec section 4 | `ambre_trame::ui::view::view_tests::floating::a_handle_resizes_a_chart_and_back`; `ambre_trame::ui::floating::tests::a_handle_moves_its_own_edges`; `ambre_trame::ui::floating::tests::a_corner_with_shift_keeps_the_shape` | none | verified |
| `TRAME-UI-325` | `OBS` | The keys MUST nudge the selected chart, go to the next one and delete it. | this spec section 4 | `ambre_trame::ui::view::view_tests::floating::the_keys_of_a_chart`; `ambre_trame::ui::view::view_tests::floating::the_palette_selects_the_next_chart` | none | verified |
| `TRAME-UI-326` | `OBS` | A move the Logic thread refuses MUST put the chart back where it stood. | this spec section 3; `BUS-018` | `ambre_trame::ui::view::view_tests::floating::a_refused_move_puts_the_chart_back` | none | verified |

* **Budget.** none of its own: a chart draws and reduces inside `1-Foundations/ambre-spec-budgets.md`.
* **Boundary.** none of its own: a chart is document content, sealed with it (`ZK-001`).
* **Verification.** 8 `verified`.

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

**Code:** `ambre_trame::ui::floating` holds the objects, the gestures and where they stand.
`ambre_trame::ui::view::floating` reads the events, and `ambre_trame::ui::renderer` draws.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| Insert a chart, in the creation bar, the Insert sheet of a phone and the palette | a chart of the selection, or of the block around a lone cell (`TRAME-UI-320`) |
| a press on a chart | selects it, and says it to a screen reader (`TRAME-UI-321`, `CHART-027`) |
| a drag of the chart, or of a handle | moves or resizes it; Shift keeps the line or the shape (`TRAME-UI-323`, `TRAME-UI-324`) |
| an arrow, with Shift | moves it one pixel of the sheet, or ten (`TRAME-UI-325`) |
| Tab, Shift+Tab | the next chart, the one before (`TRAME-UI-325`) |
| Delete, Backspace | deletes it (`TRAME-UI-325`) |
| Escape, or a press on a cell | leaves the chart, and the cells show their selection again (`TRAME-UI-321`) |
| the secondary button, or a long press | Duplicate, Bring to front, Send to back, Delete (`TRAME-UI-321`) |

**A new chart** stands on the right of its range. With no room there, it stands at the edge of the
view, over the last columns.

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
