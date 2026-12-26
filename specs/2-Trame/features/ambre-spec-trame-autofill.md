# AMBRE -- FEATURE: AUTOFILL

**Type:** Vertical (feature)

> A user types 1 and 2, grabs the small square at the corner of the selection and drags down. The
> column continues the series. Dragging a block of text instead repeats it, and its formulas move
> with it.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 Drag the fill handle

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-067` | `POST` | A numeric pattern in the source MUST continue across the filled range. | this spec section 3 | `ambre_trame::logic::tests::group5::fill_auto_extrapolates_numeric_series`; `::fill_series_single_cell_increments_by_one`; `group6::fill_merged_series_increments_per_block`; `ambre_trame::logic::tests::group12::a_series_from_one_large_number_keeps_its_step` -- a step of one past the spacing of the floats | none | verified |
| `TRAME-UI-180` | `FAIL` | A series that runs past the largest number MUST NOT write the cells past it, and MUST answer with a notice saying so. | this spec section 3; `ambre-spec-trame-function-library.md` (`TRAME-244`) | `ambre_trame::logic::tests::group12::a_series_past_the_largest_number_stops_there` -- the cells past it keep what they held; `::a_step_past_the_largest_number_stops_at_once` -- a step past it stops at the first filled cell | none | verified |
| `TRAME-UI-068` | `POST` | A source with no numeric pattern MUST be repeated verbatim. | this spec section 3 | `ambre_trame::logic::tests::group10::a_text_source_repeats_verbatim`; `ambre_trame::logic::tests::group6::fill_merged_source_tiles_and_remerges_blocks` -- the merged path | none | verified |
| `TRAME-UI-069` | `POST` | A filled formula MUST have its relative references shifted by its own offset from the source. | this spec section 3 | `ambre_trame::logic::tests::group5::fill_auto_copies_text_and_reindexes_formula` | none | verified |
| `TRAME-UI-070` | `POST` | A source tiled by equal merged blocks MUST fill block by block, not cell by cell. | this spec section 3 | `ambre_trame::logic::tests::group6::fill_merged_source_tiles_and_remerges_blocks`; `::fill_merged_series_increments_per_block`; `::fill_multi_merged_source_continues_pattern` | none | verified |
| `TRAME-UI-134` | `POST` | A fill MUST write every cell between the source and the edge of the drag. | this spec section 3 | `ambre_trame::logic::tests::group10::a_merged_fill_writes_up_to_the_drag_edge`; `::the_merged_tiles_cover_the_destination_outside_the_source` -- a tail shorter than the block is written, cut at the edge; `ambre_trame::ui::view::view_tests::entries::a_drag_of_the_handle_fills_to_its_edge` | none | verified |
| `TRAME-UI-257` | `POST` | A fill from one date MUST write one day more in each cell it goes on to, and one day less upwards or leftwards. | this spec section 3 | `ambre_trame::logic::tests::group26::one_date_fills_by_the_day` -- down and to the right, over the end of a year; `ambre_trame::logic::tests::group26::a_date_fills_backwards`; `ambre_trame::logic::tests::group26::a_date_past_any_calendar_overflows_nothing` | none | verified |
| `TRAME-UI-258` | `POST` | Several dates a constant number of days, of months or of years apart MUST go on by that step. | this spec section 3 | `ambre_trame::logic::tests::group26::dates_fill_by_their_step` -- eleven sources, two of them on no step; `ambre_trame::logic::tests::group26::a_date_fills_backwards` | none | verified |
| `TRAME-UI-259` | `POST` | Each date of a monthly series MUST fall on the latest day of the sources, or on the last day of a month too short for it. | this spec section 5 | `ambre_trame::logic::tests::group26::a_monthly_series_keeps_its_day_past_a_short_month` -- 31 January, 28 February, then 31 March | none | verified |
| `TRAME-UI-260` | `POST` | A line that a fill would extend MUST be copied when the modifier is held at the release. | this spec section 4 | `ambre_trame::logic::tests::group26::the_modifier_copies_a_series` -- one date, and two; `ambre_trame::logic::tests::group5::fill_copy_multi_cell_tiles_verbatim` -- two numbers; `ambre_trame::ui::view::view_tests::the_modifier_at_the_release_inverts_the_fill` -- the gesture | none | verified |
| `TRAME-UI-261` | `FRAME` | One number the sheet shows as no date MUST NOT be extended by a fill without the modifier. | this spec section 3 | `ambre_trame::logic::tests::group26::a_number_that_is_no_date_is_copied` -- a serial under `General`, two times, and a text that reads like a date | none | verified |
| `TRAME-UI-262` | `POST` | A filled date MUST show in the format of its source. | this spec section 3 | `ambre_trame::logic::tests::group26::a_filled_date_keeps_its_format_and_its_time` -- a pattern with a time of day, which each term keeps | none | verified |
| `TRAME-UI-073` | `POST` | A fill MUST be one undo item. | this spec section 3 | `ambre_trame::logic::tests::group10::a_fill_is_one_undo_item` -- one undo empties every filled cell | none | verified |
| `TRAME-UI-071` | `FRAME` | A fill MUST NOT write outside the rectangle the drag covered. | this spec section 3 | `ambre_trame::logic::tests::group10::a_fill_writes_only_inside_the_drag` -- a malformed range writes nothing, and a fill leaves its neighbours blank | none | verified |
| `TRAME-UI-072` | `FRAME` | A drag that ends where it started MUST write nothing. | this spec section 4 | `ambre_trame::logic::tests::group10::a_drag_back_to_its_start_writes_nothing` | none | verified |
| `TRAME-UI-074` | `FRAME` | A fill MUST NOT touch a sheet other than the active one. | this spec section 3 | `ambre_trame::logic::tests::group10::a_fill_on_another_sheet_touches_nothing` | none | verified |
| `TRAME-UI-133` | `FRAME` | A fill whose command did not reach the Logic thread MUST NOT grow the selection over cells it did not write. | `1-Foundations/ambre-spec-message-bus.md` (`BUS-018`) | `ambre_trame::ui::view::view_tests::a_refused_fill_leaves_the_selection` | none | verified |

* **Budget.** the 50-cell batch of `ambre-spec-budgets.md section 1`, in < 1 ms: a fill is
  the operation that row was written for. No bench measures it.
* **Boundary.** none of its own: the fill writes cells to the document, and `ZK-001` seals every
  payload before it leaves the client.
* **Verification.** 17 `verified`. What is proven is what the fill produces on the numeric, the date,
  the text and the merged paths. It refuses a malformed range, a drag back to its start and another sheet. A
  fill is one undo item, and a fill the queue refused leaves the selection where it was. A merged
  fill writes up to the edge of the drag, and a tail shorter than a block is cut at that edge.

---

## 2. WHAT EACH USER SEES

| A does | B does | Converged document | What each user sees | Test |
|---|---|---|---|---|
| fills `A2:A9` from `A1` | types into `A5` | one value in `A5`, elected by LWW | both grids agree; the later writer wins that cell | `ambre_trame::logic::convergence_tests::two_peers_converge_under_interleaved_ops`, whose op set carries `Fill` and `SetText` |
| fills a column | inserts a row inside the filled range | the filled values on their own rows, split by the new one | both see the series interrupted, not renumbered | the same property, whose op set carries `Fill` and `InsertRow` |
| fills from a merged source | unmerges the source | the fill already written, in blocks | A's filled blocks stay merged; only the source splits | none, and no rule covers it -- section 6 |

---

## 3. MODEL

**Containers.** None of its own. A fill writes `cells_{sheet}`, `cellstyle_{sheet}` and, from a
merged source, `merges_{sheet}` -- all declared in `ambre-spec-trame-schema.md section 3`.

**Commands** (`ambre-bus`):

| Shape | Direction | Carries |
|---|---|---|
| `TrameCommand::FillRange { sheet_id, src, dest, mode }` | UI to Logic | the source rectangle, the destination that contains it, and the mode |
| `FillMode` | -- | `Auto` lets the engine choose; `Inverted` asks for the other choice |

**View state.** One field of `TrameView`:

```rust
fill_drag: Option<(CellRect, (u32, u32))>,  // the source rectangle, and its block granularity
```

**The fill, in steps:**

1. The release resolves the drag axis: the destination extends the source on one side.
2. It reads the modifier, and sends the mode: `Auto` without it, `Inverted` with it.
3. The Logic thread counts the source values of each fill line, and extends the line or tiles it as
   the table below says. A merged source counts blocks, not cells.
4. A series stops at its last finite value, so a step past the largest number stops it at once.
5. Each written formula shifts by its own offset; each written cell carries the source style.
6. The selection grows to the whole filled rectangle.

| The line holds | `Auto` | `Inverted` |
|---|---|---|
| one number | copies it | extends it by one |
| one date | extends it by one day | copies it |
| several numbers or dates on a constant step | extends them by that step | tiles them |
| anything else | tiles it | tiles it |

A date is a number whose cell shows it as one. The cell holds the `Date` format, or a pattern that
names a year, a day, or a month with no time beside it. The text of a cell is never read as a date
(`TRAME-UI-261`). Dates on one day of the month count in months, and a year is twelve of them. All
others count in days.

**Code.** `logic/fill.rs` for the fill itself; `ui/view/interact.rs::end_fill_drag` for the gesture
and the mode; `ui/grid/geometry.rs` for the handle hit-test.

---

## 4. SURFACE

| Gesture | Effect |
|---|---|
| hover the handle | the cursor becomes a crosshair (`TRAME-UI-296`) |
| drag the handle | a preview rectangle grows along one axis (`TRAME-UI-116`) |
| release | the fill is sent, and the selection covers the result (`TRAME-UI-134`, `TRAME-UI-133`) |
| hold the modifier at release | inverts the mode the engine would have chosen (`TRAME-UI-260`) |

The handle is a small square at the bottom-right corner of the selection. On a merged block it
sits at the corner of the whole block (`features/ambre-spec-trame-cell-merges.md section 4`). The
modifier is read at release, not at press, so changing your mind mid-drag counts.

**Rendering.**

| What | Drawn as |
|---|---|
| the handle | a filled square at the selection corner (`TRAME-UI-112`) |
| the preview | an outline over the destination, source included (`TRAME-UI-116`) |
| the result | the ordinary selection outline over the filled rectangle (`TRAME-UI-133`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The engine picks between a series and a copy | a mode chosen in the UI | it is what the modifier already does explicitly, and generalising it would mean shipping the pattern detector twice, or shipping the viewport's opinion of the source. The engine is the only side that holds the values, and the choice depends on them. |
| The engine counts the values along the drag axis | counting the source cells | it reads the wrong axis on any rectangle: a vertical drag fills column lines, so a source two rows tall carries two values whatever its width, and counting raw cells would call a wide single-row source "several values" and refuse to extrapolate it. |
| A merged source counts blocks | tiling by raw cells | it tears the merge geometry: a block is one value to the user, so a single block dragged down means "continue this one value", and counting its cells would make one block look like several values. |
| A monthly series aims at the latest day of its sources (`TRAME-UI-259`) | adding a month to the date before | 28 February then gives 28 March, and the end of the month is lost for good after one short month. |
| 31 January and 28 February are one month apart | 28 days apart, the difference of the two numbers | the user who types two ends of month means the third one, and Excel reads them so. Two dates exactly four weeks apart across February read as a month: a third date settles it. |
| The fill is one command | a batch of cell writes assembled in the UI | one drag is one gesture and must be one undo item; a batch also hides the whole destination from the engine, which needs it before deciding. |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A fill that races an unmerge.** The two-peer table's last row: the blocks are already written
  when the source splits, and nothing says whether they should follow.
* **A list of names.** A fill from `Monday` or `January` repeats the text. No row extends one, and the
  names of a list would follow the locale of the workbook.
* **The destination geometry has no test of its own.** It is a free function that takes the source, the drag
  corner and the block granularity and returns a rectangle, and no test holds it.
