# AMBRE -- FEATURE: COLUMN AND ROW RESIZE
**Type:** Vertical (feature)

> A user drags the boundary of a column header and the column takes the new width, for everyone.
> A double-click on that boundary sizes it to its content. A row nobody sized takes the height of
> its text. The width belongs to the column, so it
> follows the data when the columns move.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-036` | `IO` | A size a user set MUST still be there after a reload. | this spec section 3 | `ambre_trame::logic::tests::group7::resize_survives_snapshot_roundtrip` -- a width exported and reimported, the height sharing the same write path | none | verified |
| `TRAME-UI-037` | `INV` | A size MUST stay with its own column: inserting, deleting or moving a column MUST NOT transfer it to another. | this spec section 3 | `ambre_trame::logic::tests::group11::a_line_keeps_its_size_and_its_hidden_mark_when_it_moves` -- a width through an insert, a move and a delete | none | verified |
| `TRAME-UI-181` | `INV` | A size a peer wrote MUST read inside the size range of its axis. A size that is no finite number MUST read as the default size. A drag guide MUST stay inside the same range. | this spec section 2, row 7; section 3, the size range | `ambre_trame::logic::tests::group11::a_peer_size_out_of_range_reads_clamped_or_default` -- a width and a height below the range, above it, infinite and not a number, through a remote delta; `ambre_trame::ui::view::view_tests::a_drag_past_the_largest_size_holds_the_guide_there` -- a column and a row dragged far past the largest size, at zoom 1 and 2 | none | verified |
| `TRAME-UI-038` | `CONC` | When two users size one column at the same moment, every peer MUST end on one size. | this spec section 2, row 1 | `ambre_trame::logic::tests::group7::concurrent_resize_of_same_col_converges_lww` | none | verified |
| `TRAME-UI-196` | `OBS` | At zoom 1, a column no user resized MUST take 92 CSS pixels. | this spec section 3, the default width | `ambre_trame::ui::grid::tests::viewport::the_grid_lays_the_cells_and_strips_of_the_mockup` -- the default width and the box of B2 | none | verified |
| `TRAME-UI-197` | `OBS` | At zoom 1, a row no user resized MUST take the line of the default font plus 3 CSS pixels above and below, rounded to a whole pixel: 26 at 11 points. | this spec section 3, the default height | `ambre_trame::render::tests::the_default_row_is_the_line_of_the_default_font_and_its_padding` -- the line read from the shipped font file; `ambre_trame::ui::grid::tests::viewport::the_grid_lays_the_cells_and_strips_of_the_mockup` -- the default height and the box of B2 | none | verified |

### 1.2 Drag a boundary

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-039` | `POST` | A row MUST NOT be sized below its minimum height, wherever the pointer goes. | this spec section 2, row 4; section 3, the size range | `ambre_trame::logic::tests::group7::resize_row_round_trips_and_clamps_to_minimum` -- it reads back the clamped height, and the drag guide is clamped on the same minimum before the release | none | verified |
| `TRAME-UI-126` | `POST` | A column MUST NOT be sized below its minimum width, wherever the pointer goes. | this spec section 2, row 4; section 3, the size range | `ambre_trame::logic::tests::group11::a_column_is_never_narrower_than_its_minimum` | none | verified |
| `TRAME-UI-040` | `POST` | A stored size MUST NOT depend on the zoom the user was viewing at. | this spec section 3 | `ambre_trame::ui::view::view_tests::a_resize_stores_an_unzoomed_width_and_reflows_at_once` -- one gesture at zoom 1 and at zoom 2 | none | verified |
| `TRAME-UI-041` | `POST` | A resize MUST reflow the grid before its confirmation arrives. | this spec section 3 | `ambre_trame::ui::view::view_tests::a_resize_stores_an_unzoomed_width_and_reflows_at_once` -- the grid reflows with no answer from the Logic thread | none | verified |
| `TRAME-UI-300` | `POST` | A drag of a boundary inside a whole-axis selection MUST size every line of the band. | this spec section 4 | `ambre_trame::ui::view::view_tests::entries::a_boundary_inside_a_band_sizes_each_line_of_it` | none | verified |
| `TRAME-UI-127` | `FRAME` | A resize whose command did not reach the document MUST NOT stay in the grid. | `1-Foundations/ambre-spec-message-bus.md` (`BUS-018`) | `ambre_trame::ui::view::view_tests::a_refused_resize_leaves_the_width` | none | verified |

### 1.3 Fit a boundary to its content

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-042` | `POST` | A double-click on a boundary MUST size the column to its content. | this spec section 4 | `ambre_trame::ui::view::view_tests::a_double_click_fits_the_column_to_its_whole_content`; `ambre_trame::ui::view::view_tests::entries::a_double_click_gives_an_empty_column_its_default_width` | none | verified |
| `TRAME-UI-128` | `FRAME` | An auto-fit MUST NOT shrink a column whose content it could not measure. | this spec section 4; derived | `ambre_trame::logic::tests::group7::column_content_reaches_every_row`; `ambre_trame::ui::view::interact::tests::a_column_fit_sizes_from_content_or_defaults_when_empty`; `ambre_trame::ui::view::view_tests::a_double_click_fits_the_column_to_its_whole_content` -- the view sends no size before the whole column answers | none | verified |

### 1.4 The height of a row nobody sized

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-272` | `POST` | A row no user sized MUST take the height its tallest cell asks for, never less than the default and at most 409 points. It MUST follow an edit, a format, a column width, a merge and an undo, a peer's too. | this spec section 3, the automatic height; `TRAME-UI-197` | `ambre_trame::logic::auto_height::tests::a_row_takes_the_height_of_its_tallest_cell` -- a wrap, a width, a merge, a font size, a line break and the undo; `::a_tall_block_and_a_number_ask_for_no_height`; `::an_edit_that_moves_a_height_repaints_the_window` -- from a column out of the window, here and at a peer; `ambre_belt::trame_grid::tests::a_wrapped_row_grows_and_a_press_under_it_hits_the_next_row` -- in the browser, before and after a reload | none | verified |
| `TRAME-UI-273` | `FRAME` | An automatic height MUST NOT be written to the document. | this spec section 3; section 5 | `ambre_trame::logic::auto_height::tests::an_automatic_height_is_never_written` -- a peer opens and measures the sheet, and its document stays at the same version | none | verified |
| `TRAME-UI-263` | `POST` | A height set by hand MUST stay whatever the text of the row. A double-click on the row boundary MUST give the row back to the automatic height, in one undo step. | this spec section 3 | `ambre_trame::logic::auto_height::tests::a_height_set_by_hand_stays_until_the_row_is_fitted`; `ambre_trame::ui::view::view_tests::a_double_click_gives_the_row_back_to_its_text` | none | verified |
| `TRAME-UI-264` | `FRAME` | A window MUST NOT measure a row it does not serve, and a pass of the Logic thread MUST NOT shape more texts than its bound and one row. | this spec section 3; `ambre-spec-budgets.md section 2`, the Logic pass that answers a keystroke | `ambre_trame::logic::auto_height::tests::a_window_measures_its_own_rows_alone`; `ambre_trame::logic::auto_height::tests::a_window_of_long_texts_is_measured_in_slices` -- the rows on screen first, then one re-fetch; `ambre_trame::ui::grid::tests::viewport::the_kept_heights_stay_bounded_over_a_long_scroll` | none | verified |
| `TRAME-UI-265` | `POST` | A font face that lands late MUST measure the shown rows again, and repaint them only when one moved. | this spec section 3; `CANVAS-068` | `ambre_trame::logic::auto_height::tests::a_face_that_lands_measures_the_shown_rows_again` | none | verified |
| `TRAME-UI-274` | `POST` | A step, a jump and a page MUST leave the active cell whole on screen under rows of any height and columns of any width, and a page MUST NOT skip a row unseen. | this spec section 3; `ambre-spec-trame-selection.md` | `ambre_trame::ui::grid::tests::viewport::a_move_keeps_the_active_cell_on_screen_under_tall_rows` -- twelve steps and a page each way; `ambre_trame::ui::grid::tests::viewport::a_late_height_follows_a_jump_and_nothing_else`; `ambre_trame::ui::view::view_tests::entries::a_key_brings_its_cell_whole_on_screen` -- rows of the default height and columns four times the default width, from the arrows and the page keys | none | verified |
| `TRAME-UI-275` | `FRAME` | A height that settles late MUST NOT move the first row shown. | this spec section 3 | `ambre_trame::ui::grid::tests::viewport::a_late_height_follows_a_jump_and_nothing_else` -- the answer after a peer's edit above and on the screen | none | verified |

### 1.5 Type a size in the panel

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-229` | `POST` | A width typed in the column field of the sheet panel MUST be written on each column the selection spans. | this spec section 3; `CHROME-650` | `ambre_trame::logic::tests::group18::a_typed_width_lands_on_each_column_the_selection_spans`; `ambre_trame::chrome_ui::the_size_group_ends_the_rows_and_columns_and_refuses_a_size_out_of_range` | none | verified |
| `TRAME-UI-230` | `POST` | A height typed in the row field of the sheet panel MUST be written on each row the selection spans. | this spec section 3; `CHROME-650` | `ambre_trame::logic::tests::group18::a_typed_height_lands_on_each_row_the_selection_spans` | none | verified |
| `TRAME-UI-231` | `FAIL` | Given a size outside the size range of its axis, the field MUST refuse it, keep the stored sizes and say why. | this spec section 3, the size range; `TRAME-UI-181` | `ambre_trame::logic::tests::group18::a_size_out_of_range_is_refused_and_keeps_the_sizes`; `ambre_trame::chrome_ui::the_size_group_ends_the_rows_and_columns_and_refuses_a_size_out_of_range` | none | verified |
| `TRAME-UI-232` | `FRAME` | A typed size MUST NOT change a line the selection does not span, or the content of a cell. | this spec section 3 | `ambre_trame::logic::tests::group18::a_typed_size_leaves_the_content_of_the_cells`; `ambre_trame::logic::tests::group18::a_typed_width_lands_on_each_column_the_selection_spans`; `ambre_trame::logic::tests::group18::a_typed_height_lands_on_each_row_the_selection_spans` | none | verified |

* **Budget.** none: a resize writes one entry in the size register and repaints, and
  `ambre-spec-budgets.md` budgets no resize. The repaint sits in the frame phases of
  `ambre-spec-budgets.md section 2`.
* **Boundary.** none of its own: a size is a document write, and `ZK-001` seals every payload
  before it leaves the client.
* **Verification.** 25 `verified`. The document plane holds: the write, the reload and the
  concurrent race each have a test. A resize goes out lossless, and a native view reads that a
  refused send leaves the local size map untouched (`TRAME-UI-127`). A column auto-fit asks the
  Logic thread for the whole column and measures that answer, never the viewport cache
  (`TRAME-UI-128`).

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| drags column B wider | drags the same boundary narrower, at the same moment | one width, the later write's | the same column width on both screens | `ambre_trame::logic::tests::group7::concurrent_resize_of_same_col_converges_lww` |
| widens column B | -- | the width against B's column id | the width again after a reload | `::resize_survives_snapshot_roundtrip` |
| widens column B | inserts a column before it | the same width, still against B's column id | the widened column, now one place to the right | none -- see section 6 |
| drags a row boundary past the minimum | -- | the minimum | the row at its minimum, not shorter (`TRAME-UI-039`) | `::resize_row_round_trips_and_clamps_to_minimum` |
| drags a column boundary past the minimum | -- | the minimum | the column at its minimum, not thinner (`TRAME-UI-126`) | `ambre_trame::logic::tests::group11::a_column_is_never_narrower_than_its_minimum` |
| selects columns B to D, then drags one boundary | -- | three widths, all equal | the three columns at the dragged width | none -- see section 6 |
| -- | writes a width of minus 1e30 or not a number into the document | the width Bob wrote | column B at its minimum or at the default width, and the grid stays responsive (`TRAME-UI-181`) | `ambre_trame::logic::tests::group11::a_peer_size_out_of_range_reads_clamped_or_default` |

---

## 3. MODEL

**Containers**, declared in `ambre-spec-trame-schema.md section 3`:

| Container | Key | Value | LWW unit |
|---|---|---|---|
| `col_widths_{sheet}` | the column's stable id | width in px (`f64`) | the column (`TRAME-UI-038`) |
| `row_heights_{sheet}` | the row's stable id | height in px (`f64`) | the row |

**The default width.** A column no user resized takes 92 px at zoom 1. That width holds ten digits
of the 11 point default font, 84 px in Noto Sans, plus the 4 px padding of each side
(`TRAME-327`). Excel takes 64 px, and Google Sheets 100 px. The owner ruled 92 px on 2026-12-10.

**The default height.** A row no user resized takes the line of the default font, plus 3 px above
and below. Noto Sans sets 11 points on a 20 px line, so the row reads 26 px. A change of the default
font then moves the row with it. The owner ruled the derivation on 2026-12-10, and the 3 px padding
keeps the row the mockup draws.

**The automatic height.** A row with no entry takes the height its tallest cell asks for: the lines
of its text and the 3 px padding. The default height is its floor. Its ceiling is 409 points, as in
Excel: the grid scrolls by whole rows, so a taller row would hide its end.

| What the cell holds | What it asks for |
|---|---|
| a wrapped text | its lines at the width of its column, or of its block when it spans one row |
| a line break, a larger font | the height of its lines |
| a number | one line (`TRAME-UI-266`) |
| nothing, a block over several rows, a row the filter hides | nothing |

The Logic thread derives the height and stores it nowhere (`TRAME-UI-273`). It measures at zoom 1 on
the faces the application ships, so every member reads one height. Two inputs stay the reader's: the
language a date shows in, and a script face not fetched yet.

| When | What is measured |
|---|---|
| a window is served | the rows on screen, then the others of the window. One line of the default font shapes nothing, and the shaped texts are kept |
| a pass has shaped 128 texts | nothing more: the next pass takes the rows left. One repaint follows the last (`TRAME-UI-264`) |
| a face lands | the rows of the window, again |
| a cell is being edited | nothing: the row takes its height when the edit commits |
| a write lands | the changed rows the window shows. One that moved repaints the whole window |
| a PDF export starts | its range, by slices of 512 rows, before the pages are cut (`TRAME-IO-129`) |

An Excel import keeps the heights a user set there, and an export writes the heights set by hand.

A column with no entry takes the default width. A column reset to the default drops its entry
rather than storing the default (`ambre-spec-trame-schema.md section 4`, "absence is a value").
**The size range.** A width spans 24 px to 4096 px, and a height spans 12 px to 2048 px. A local
resize and its drag guide clamp into that range. The owner kept the range on 2026-12-10.

Hiding a line is a command of its own. So a size never reaches zero, and a drag never loses a line
by accident (`TRAME-UI-039`, `TRAME-UI-126`). The top bound keeps the sum of every size finite
(`TRAME-UI-181`).

A peer can write any `f64`. The Logic thread therefore clamps each stored size on read, and a size
that is no finite number reads as the default (`TRAME-UI-181`). The layout walks lines until their
sizes cover the screen, so a negative size would make the walk cover every line.

**Commands and events** (`ambre-bus`):

| Shape | Direction | Carries |
|---|---|---|
| `TrameCommand::ResizeCol { version, sheet_id, col, width }` | UI to Logic | the column's position and its new width, a `Px<Doc>` before the zoom (`TRAME-UI-040`) |
| `TrameCommand::ResizeRow { version, sheet_id, row, height }` | UI to Logic | the row analogue |
| `TrameCommand::FitRow { sheet_id, row }` | UI to Logic | the row to give back to its text; its entry is removed (`TRAME-UI-263`) |
| `TrameCommand::SizeSelection { size }` | UI to Logic | a `LineSize` typed in the panel: a width or a height, before the zoom |
| `TrameEvent::DataReset` | Logic to UI | the confirmation: repaint, then adopt the sizes the next answer carries |

**View state.** Two fields of `TrameUiState`, holding only the sizes that differ from the default,
plus the live guide:

```rust
col_widths: HashMap<Pos<Col>, Px<Doc>>,          // keyed by grid position, mirrors the container
row_heights: HashMap<Pos<Row>, Px<Doc>>,
resize_preview: Option<ResizePreview>,    // Col(x) or Row(y), in physical px
```

**Steps, on a drag:**

1. a press inside the boundary band arms the drag, instead of starting a selection;
2. each move draws a guide at the prospective edge, clamped at the minimum (`TRAME-UI-039`,
   `TRAME-UI-126`);
3. the release divides the on-screen extent by the zoom, then clamps again (`TRAME-UI-040`);
4. the command goes out lossless, then the map takes the value, so the grid reflows at once
   (`TRAME-UI-041`); a refusal keeps the old width (`TRAME-UI-127`);
5. one command per column goes out -- every column of the band when a whole-axis selection covers
   the dragged one;
6. the Logic thread mints or resolves the column's stable id, writes the size against it, and
   answers with a repaint. The next viewport answer carries the sizes back
   (`features/ambre-spec-trame-grid-viewport.md section 2`).

**Steps, on a typed size.** The Size group of the panel reads the size the lines of the selection
share, or `Mixed` (`CHROME-650`). A typed size outside the range is refused in the field, which says
why and sends nothing. In range, one command goes out. The Logic thread checks the range again and
refuses with a notice, never a clamp. It then writes the size on each line the tracked selection
spans, in one commit (`TRAME-UI-229` to `TRAME-UI-232`).

**What the Logic thread refuses.** A command naming a sheet other than the active one is dropped.
So is a column more than the materialization cap past the used range
(`features/ambre-spec-trame-rows-and-columns.md`): sizing a column no data has reached writes nothing.

**Code:**

* `crates/ambre-trame/src/logic/metrics.rs` -- the two containers, the clamp, the id resolution;
* `crates/ambre-trame/src/logic/auto_height.rs` -- the measure of a row and the served heights;
* `ui/view/nav.rs` -- the arming, the guide, the release;
* `ui/view/interact.rs` -- the outgoing commands, the band expansion, the auto-fit measurement;
* `ui/renderer/overlay.rs` -- the guide line;
* `ui/grid/viewport.rs` -- the sizes adopted from an answer.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| press inside the boundary band of a column header, then drag | a vertical guide follows the pointer; the release sets the width (`TRAME-UI-044`, `TRAME-UI-181`) |
| the same on a row header boundary | a horizontal guide; the release sets the height (`TRAME-UI-044`, `TRAME-UI-181`) |
| release anywhere else in the header strip | nothing is emitted (`TRAME-UI-044`) |
| drag a boundary of a column inside a whole-axis selection | every column of the band takes the dragged width (`TRAME-UI-300`) |
| double-click on a column boundary | sizes that column to its widest content, floored at the minimum (`TRAME-UI-042`) |
| double-click on a row boundary | gives the row back to the height its text asks for (`TRAME-UI-263`) |
| double-click on a boundary of an empty column | the column returns to the default width (`TRAME-UI-042`) |

The boundary band is four pixels each side of the edge, and its upper half hosts the inline insert
affordance instead (`features/ambre-spec-trame-headers.md section 3`). While a resize is armed the
pointer shows the axis it will move, and a hit anywhere else in the strip keeps its own cursor.
That pointer is the *grid cursor* (`GridCursor`), the one the view sets on the canvas. It shows
over a boundary, a header or the fill handle, and the view sets none of its own elsewhere.

**Auto-fit measurement.** The widths of a column are measured with the text layout the renderer
uses, over the whole column the Logic thread answers (`TRAME-UI-128`). The widest one plus the cell
padding becomes the width. The measurement needs the font context, which only the paint owns, so a
double-click is recorded and resolved on the next frame.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The size is keyed by the column's stable id | keying by the column index, as the wire command does | a position moves under an insert, a delete and a reorder, and a size keyed by one would jump to a neighbour. The id is what the cells, the merges and the filters are already keyed by |
| One size per column is one LWW unit | a width per user | a column has one width on screen, so per-user widths would have to be collapsed on read anyway, and the collapse is the arbitration this decision already makes |
| One size per column is one LWW unit | refusing the second write | two users sizing one column is a race with one sensible answer, and there is nothing inside a width to merge |
| The stored size is unzoomed | storing what was on screen | the zoom is a local reading preference, so a resize made at 150 % must not send everyone else a size half again too wide |
| The grid reflows before the confirmation | reflowing only on the answer | the drag is a direct manipulation and the answer costs a round trip through the Logic thread; waiting would make every resize feel detached |
| The auto-fit of a column is measured on the UI thread | measuring it on the Logic thread, as a row is | the fit runs once per gesture on an answer the view holds, and the view has the fonts at hand. A row is measured each time it is served |
| The automatic height is derived and never stored | writing the height of each row to the document | each member who opens the sheet would write, a reader too, and two members would fight over one row |
| The automatic height is derived and never stored | a stored mark that says a row is automatic | a row with no entry already says it |
| Only the served rows are measured | measuring the whole sheet at open | a hundred thousand wrapped rows cost seconds, and the grid needs the rows it shows |
| A block over several rows asks for nothing | growing its last row | the reader could not tell which text the height comes from |
| A block merged over columns of one row counts | leaving each merged cell out, as Excel does | the block has the row alone to show its text in, which would be cut |
| A pass shapes a bounded number of texts | measuring the whole window before it is served | a window of a thousand wrapped cells took 21 ms natively on 2026-12-25, past the 15 ms of a viewport response. Its first pass now takes 4 ms, and each other at most 3 ms |
| A resize for another sheet is dropped | applying it to whichever sheet is active | the command carries the sheet it was made on, and the sizes of a sheet the user has left are not what a stale command should change |
| The boundary band splits into an insert half and a resize half | a modifier | the two gestures start on the same pixels, and a modifier for a pointer gesture is worse than a target |
| The boundary band splits into an insert half and a resize half | a separate affordance elsewhere in the strip | the insert lands at the boundary, so an affordance sitting anywhere else has to say which boundary it means, which the boundary itself says for free |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A band resize is not one write.** One drag emits one command per column, each on its own, so a
  full queue can land some of the band and drop the rest. The screen shows one width and the
  document holds two. Nothing rules whether a band is one gesture or several.
* **A resize made on a sheet the user has just left is dropped silently.** No event tells the user,
  and no rule says whether the command should have been retargeted or refused.
* **A band resize has no test** (section 2, row 5). One drag emits one command per column, and
  nothing asserts the count or that a mixed selection is left alone.
