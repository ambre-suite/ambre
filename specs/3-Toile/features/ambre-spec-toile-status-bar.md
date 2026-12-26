# AMBRE -- FEATURE: THE TOILE STATUS BAR

**Type:** Vertical (feature)

> A user selects a handful of elements and reads how many there are and what box they occupy,
> without drawing a rectangle to find out. With nothing selected, the user reads how many elements the
> board holds. A thin band under the board shows the count, the combined bounds and the current zoom.

The band holds no state of its own: it displays an answer the Logic thread computes and forgets.
That is why it appears in no history and reaches no collaborator.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-053` | `OBS` | With a selection, the band MUST show how many elements are selected, as `1 selected` or `3 selected`. | this spec section 3 | `ambre_toile::ui::status::tests::multi_element_shows_count_and_bounds` -- the `3 selected` caption; `::single_element_shows_count_and_bounds` -- the `1 selected` one; `ambre_toile::tests::chrome_ui::multi_selection_shows_count_bounds_and_chips` -- wasm tier: the mounted band shows the `3 selected` caption; `ambre_app::shell::toile_entries::the_band_follows_the_selection` -- after a press on the board; `ambre_app::shell::toile_files::the_status_bar_names_the_application_then_counts` -- wasm tier, by a press on two shapes | none | verified |
| `TOILE-UI-106` | `OBS` | The bounds MUST appear from one element up, as the corner, then the width by the height, with a middle dot between the three parts. | this spec section 3 | `ambre_toile::ui::status::tests::single_element_shows_count_and_bounds` -- a one-element reply shows its own box; `::multi_element_shows_count_and_bounds` -- the union of three; `ambre_toile::tests::chrome_ui::single_selection_shows_count_and_bounds` -- wasm tier: the mounted band shows `1 item` and the box, and nothing else; `ambre_app::shell::toile_entries::the_band_follows_the_selection` -- after a press on the board | none | verified |
| `TOILE-UI-107` | `OBS` | With no selection, the band MUST show how many elements the board holds, as `0 items`, `1 item` or `12 items`, and no box. | this spec section 3 | `ambre_toile::ui::status::tests::no_selection_counts_the_items_of_the_board` -- the three captions, and no box even when the reply carries one; `ambre_toile::tests::chrome_ui::no_selection_counts_the_items_of_the_board` -- wasm tier: the mounted band shows `12 items` alone beside the zoom and frame-rate chips; `ambre_toile::logic::convergence_tests::the_board_count_counts_every_element_of_the_board` -- the count covers the board, off-screen included; `ambre_app::shell::toile_entries::the_band_follows_the_selection` -- after a press on the board; `ambre_app::shell::toile_files::the_status_bar_names_the_application_then_counts` -- wasm tier, by a press on two shapes | none | verified |
| `TOILE-UI-585` | `OBS` | The band MUST start with the name of the application. | this spec section 3 | `ambre_app::shell::toile_files::the_status_bar_names_the_application_then_counts` -- wasm tier, before and after a selection | none | verified |
| `TOILE-UI-054` | `OBS` | A world value MUST read as the nearest whole number, and a value that rounds to zero MUST read `0`. | this spec section 3, how a number reads | `ambre_toile::ui::status::tests::world_values_read_as_whole_numbers` -- a fraction of each part rounds, and a value just below zero reads `0`; `::multi_element_shows_count_and_bounds` -- a whole value | none | verified |

### 1.2 Ask for the aggregates

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-020` | `POST` | The aggregates MUST cover every selected element, including those outside the viewport. | this spec section 2 | `ambre_toile::logic::convergence_tests::selection_stats_spans_offscreen_elements` -- a union spanning two elements a thousand units apart; structural -- the viewport half is an absence: the Logic thread holds no viewport, so the walk has nothing to cull against. The two other tests this row cited answer a different request | none | verified |
| `TOILE-116` | `POST` | An empty id list MUST ask for the whole board's extent, which is what a fit reads. | this spec section 2 | `ambre_toile::logic::convergence_tests::selection_stats_empty_ids_span_whole_board` -- an empty list is the one input that does not mean nothing, and the rule lived in the command table alone | none | verified |
| `TOILE-117` | `POST` | A count of zero MUST come back with no rectangle. | this spec section 2 | `ambre_toile::logic::convergence_tests::a_selection_the_board_dropped_counts_zero_with_no_rect` -- every id stale, on a board that is not empty; `ambre_toile::logic::convergence_tests::selection_stats_empty_ids_on_empty_board_is_none` -- an empty list on an empty board counts zero with no rectangle | none | verified |
| `TOILE-UI-108` | `POST` | An answer MUST reach the request that asked for it. | this spec section 2 | `ambre_toile::logic::convergence_tests::selection_stats_echoes_the_request_kind` -- the Logic thread echoes the kind token back, so the band and a pending fit each spend only their own answer | none | verified |
| `TOILE-118` | `FRAME` | An id the board no longer holds MUST NOT stop the walk: the count answers for the elements that remain. | this spec section 2 | `ambre_toile::logic::convergence_tests::a_stale_id_does_not_stop_the_count` -- a stale id first, between and last | none | verified |
| `TOILE-UI-056` | `FRAME` | A request for the aggregates MUST emit no delta. | this spec section 2 | type-level -- the handler returns a display-only outcome, whose sync half is empty by construction, so no path exists for a delta to leave | none | verified |

### 1.3 Follow the selection

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-055` | `POST` | A change of selection MUST ask for fresh aggregates. | this spec section 2 | `ambre_toile::ui::view::driver::view_tests::the_band_asks_once_per_selection_change` -- one request for each new selection, naming it | none | verified |
| `TOILE-UI-109` | `POST` | A selection that becomes empty MUST clear the band and ask once for the count of the board. | this spec section 2 | `ambre_toile::ui::view::driver::view_tests::the_band_asks_once_per_selection_change` -- an emptied selection sends no request for a selection, one request for the board, and clears the band's selection data | none | verified |
| `TOILE-UI-435` | `POST` | A board change while nothing is selected MUST ask once for the count of the board. | this spec section 2 | `ambre_toile::ui::view::driver::view_tests::a_board_change_with_nothing_selected_asks_for_the_board_count_once` -- two changes in one frame ask once, the next frame asks nothing, and a change under a selection asks for no count of the board | none | verified |
| `TOILE-UI-110` | `FRAME` | A frame in which the selection did not change MUST ask for nothing. | this spec section 2 | `ambre_toile::ui::view::driver::view_tests::the_band_asks_once_per_selection_change` -- a second frame on the same selection sends nothing | none | verified |

* **Budget.** none: the counts are one walk over the selection against a cache the engine already
  maintains, and `ambre-spec-budgets.md` budgets no aggregate. The band paints inside
  the frame phases of section 5.B of that document.
* **Boundary.** none: the band reads and shows. It writes nothing to the document, opens no path, and
  `UI-THREAD-004` bans a network, crypto or persistence path on the thread it paints on.
* **Verification.** 15 `verified`. The count is driven on the Logic state, with stale ids mixed in.
  The refresh is driven through the view's frame hook. A new selection asks once, and the same one
  asks nothing; an empty one asks for the count of the board. The band's signal is wasm-only, so the
  host reads the requests and the cleared selection data rather than the band itself.

---

## 2. MODEL

**Containers.** None. The aggregates are derived on each request and stored nowhere.

**Commands and events** (`ambre-bus`):

| Shape | Direction | Carries |
|---|---|---|
| `ToileCommand::RequestSelectionStats { ids, kind }` | UI to Logic | the selected ids and the kind of surface that asked. An empty list asks for the whole board, which is what a fit reads (`TOILE-116`, `features/ambre-spec-toile-viewport.md`) and what the band counts with nothing selected (`TOILE-UI-107`) |
| `ToileEvent::SelectionStats { count, bounds, kind }` | Logic to UI | the count and the union rectangle, in world units; the rectangle is absent at a count of zero (`TOILE-117`). The kind is echoed back, so the answer names the request it answers (`TOILE-UI-108`) |

**Display shape** (`ambre-toile`, the chrome side):

```rust
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct SelStats {
    pub count:  Count<Elements>,
    pub bounds: Option<Rect>,     // world units; None for the board count
    pub tally:  Tally,            // Board with nothing selected, else Selection
}
```

**Steps, when the Logic thread answers a request:**

1. read each id's bounds out of the geometry cache the engine maintains, skipping an id the board no
   longer holds (`TOILE-118`);
2. count the ones found, and union their rectangles;
3. answer the count and the union, with no rectangle when the count is zero (`TOILE-117`);
4. return a display-only outcome, so nothing reaches the Sync thread (`TOILE-UI-056`).

**Steps, on the UI side:**

1. once per frame, compare the live selection with the one last asked about (`TOILE-UI-110`);
2. on a change to an empty selection, clear the band and ask for the count of the board
   (`TOILE-UI-109`);
3. on any other change, ask for fresh aggregates (`TOILE-UI-055`);
4. with no change, ask for the count of the board once when the board changed while nothing is
   selected (`TOILE-UI-435`), and stop there otherwise;
5. the reply is mirrored into one signal the band reads, and into the pending fit when one is
   waiting. The kind the reply echoes decides which surface spends it (`TOILE-UI-108`): the band
   kind is a selection, the board-count kind is the board.

**Code:**

* `crates/ambre-toile/src/logic/state/dispatch.rs` -- the walk and the union;
* `ui/status.rs` -- the display shape and the two captions;
* `ui/view.rs` -- the per-frame comparison and the request;
* `chrome/status.rs` -- the band itself, over the shared toolkit.

---

## 3. SURFACE

A thin band along the bottom edge. It is Toile's parameterization of the shared band specified in
`ambre-spec-chrome.md`, which owns the slots below.

| Slot | Holds |
|---|---|
| the label | the application name (`TOILE-UI-585`) |
| the count | the number of elements of the board with nothing selected, as `12 items` (`TOILE-UI-107`); the number of selected elements with a selection, as `3 selected` (`TOILE-UI-053`) |
| the bounds | the combined corner, then the width by the height, shown from one selected element up (`TOILE-UI-106`) |
| the view toggles | the grid of this user, labelled `Grid` (`TOILE-UI-428`, `CHROME-272`), then the snap of this user, labelled `Snap` (`TOILE-UI-434`, `CHROME-277`) |
| the zoom chip | the shared zoom model (`ambre-spec-zoom.md`), rendered by the chrome chip (`ambre-spec-chrome.md`, `CHROME-014`); its menu offers Fit to window and, while something is selected, the zoom to the selection (`CHROME-271`) |
| the frame chip | in a development build alone, the frame rate, expanding on click into the frame timings (`CHROME-238`, `CHROME-014`) |

**How a number reads.** Each value shows as the nearest whole number, such as `220 x 120`
(`TOILE-UI-054`). A board unit is coarse, so a fraction is the noise of a drag or a zoom. A whole
number also keeps the width of the band still. The owner kept whole numbers on 2026-12-10.

**What the user sees with nothing selected.** The band counts the board, as the owner ruled on
2026-12-03: `12 items`, and no box (`TOILE-UI-107`). A selection reads `3 selected` instead, so the
two counts never read alike. A lone element shows its own box, as the chrome mockup draws it
(`TOILE-UI-106`). The start of the presentation is no slot of the band: its home is the Ambre menu
(`TOILE-UI-438`).

---

## 4. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The Logic thread computes the aggregates | unioning the visible bounds on the UI thread | it answers for the visible part alone, and a selection can be far larger than the viewport. Sending the elements up instead would move the whole selection across a queue to compute two numbers |
| An empty id list means the whole board | a second command for the board extent | it is a second walk to keep in step with the first, over the same cache. A fit needs the extent of a board the UI has never seen, and one command answers both questions |
| The band shows the box of a lone element | showing the bounds from two elements up | the chrome mockup, authoritative since the owner's ruling of 2026-12-01, draws the box of one item, and the position and the size of one element are what a user reads to place it exactly. The band keeps its width: the box replaces nothing |
| A world value reads as a whole number | the full value | the digit count changes with the value, so the band jitters in width under a moving selection |
| A world value reads as a whole number | a fixed two decimals | the width is stable but the second digit is noise: board coordinates are coarse, and it moves without telling the user anything |
| A world value reads as a whole number | at most one decimal | the band widens each time a decimal shows, and a tenth of a board unit is finer than a drag places by hand |
| The request carries the ids | letting the Logic thread track the selection | it would give two sources for one list. The selection is the UI thread's and it is the only place that knows it, unlike a grid where the Logic thread already tracks a rectangle for its own commands |
| The UI thread asks the Logic thread for the count of the board | counting the elements the UI thread holds | it holds the culled viewport alone, so the count would move with a pan. The empty id list already asks the Logic thread for the whole board |
| With nothing selected the band counts the board | an empty band, the rule before 2026-12-03 | the owner ruled the count of the board in: an empty band says nothing, and the mockup draws both captions |
| The zoom chip is shared with the spreadsheet | a board-specific zoom read-out | it is the same control over the same kind of value, and two implementations would drift in their preset ladder |

---

## 5. NOT BUILT, AND NOT YET RULED

* **The count of the board walks the whole board.** With nothing selected, a frame in which the
  board changed asks once (`TOILE-UI-435`). The answer walks every element to union a box the
  band drops. A stroke drawn on a large board asks once per frame it writes in. No budget covers it.
* **A request per selection change is unbounded.** A marquee that grows element by element asks once
  per frame it changes in, each answer a walk over the whole selection. Nothing debounces it and no
  budget covers it.
* **A dangling id is dropped in silence** (`TOILE-118`). An id the board no longer holds is skipped,
  so the count answers for what still exists. A stale selection reads as a smaller one, and the user
  is not told that part of it is gone.
* **The band shows no geometry of a single element.** A user selecting one element sees a count of
  one and nothing else. Its own origin and size are what a single selection usually asks for.
* **No aggregate is selectable or copyable.** A user cannot lift a number out of the band.
