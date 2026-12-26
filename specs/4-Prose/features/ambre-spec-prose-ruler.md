# AMBRE -- FEATURE: THE RULER

**Type:** Vertical (feature)

> A graduated scale above the page, in centimetres or in inches, and a second one beside it. Its
> keys set where the lines of a paragraph start and end. Its stops set where a tab sends the text.
> The edges of its margins set the margins of the page.

The indents it writes are the paragraph's, and they belong to
`features/ambre-spec-prose-inline-styles.md`. The stops belong to `features/ambre-spec-prose-tabs.md`.
The page width it is drawn against belongs to `features/ambre-spec-prose-pagination.md`. The page
format its margin edges write belongs to `ambre-spec-prose-schema.md section 3`.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-064` | `OBS` | The handles MUST show the indents of the block the caret is in, whichever block that is. | this spec section 3 | `ambre_prose::ui::ruler::tests::the_handles_show_the_caret_blocks_laid_out_indents`; `ambre_app::shell::prose_entries::the_ruler_follows_the_caret_a_zoom_key_and_the_wheel` | none | verified |
| `PROSE-UI-075` | `OBS` | The values the handles show MUST be the ones the page is laid out with, not the block's own stored keys. | this spec section 3; this spec section 5 | `ambre_prose::ui::ruler::tests::the_handles_show_the_caret_blocks_laid_out_indents` | none | verified |
| `PROSE-UI-065` | `OBS` | The scale MUST stay aligned with the page's content width, at any zoom and at any horizontal offset of the page column. | this spec section 3 | `ambre_prose::ui::ruler::tests::the_scale_follows_the_column_at_any_zoom` -- the canvas coordinates; `ambre_prose::chrome_panel::the_ruler_element_sits_on_the_column_it_was_given` -- the element and its handles moved onto the page by the canvas origin, in a headless document; `ambre_app::shell::prose_entries::the_ruler_follows_the_caret_a_zoom_key_and_the_wheel` | none | verified |
| `PROSE-UI-257` | `OBS` | Each key MUST be drawn from the theme tokens, its edge in a pale accent at rest and in the accent under the pointer and while it is dragged. | this spec section 4; this spec section 3, the values of the ruler | `ambre_canvas::theme::stylesheet_tests::the_ruler_markers_read_the_tokens_with_a_hover_and_a_drag_state` -- the rules of the shell sheet: the face and the edge at rest, under the pointer and in a drag; `ambre_prose::tests::chrome_ui::a_ruler_drag_hands_back_one_release` -- wasm tier: the key carries no glyph of a font, and shows its drag state from the press to the release | none | verified |
| `PROSE-UI-375` | `OBS` | The scale MUST read in the measure system of the document locale: centimetres, or inches in a region that measures in US units. | this spec section 3; `PROSE-UI-293` | `ambre_prose::ui::ruler::tests::the_scale_reads_in_the_unit_of_the_document_locale` | none | verified |
| `PROSE-UI-376` | `OBS` | The scale MUST carry a figure each unit and a tick each half unit, zero on the left margin, the figures counting outward into both margins. | this spec section 3, the values of the ruler | `ambre_prose::ui::ruler::tests::the_scale_carries_a_figure_each_unit_and_a_tick_each_half` | none | verified |
| `PROSE-UI-377` | `OBS` | The margins of the sheet MUST show shaded on the scale, and a press over a margin away from its edge MUST place nothing. | this spec section 3 | `ambre_prose::ui::ruler::tests::the_margins_lie_beside_the_column_and_take_no_stop`; `ambre_canvas::theme::stylesheet_tests::the_ruler_markers_read_the_tokens_with_a_hover_and_a_drag_state` | none | verified |
| `PROSE-UI-378` | `OBS` | The ruler MUST show each stop of the caret's paragraph at its position. | this spec section 3; `features/ambre-spec-prose-tabs.md` section 3 | `ambre_prose::ui::ruler::tests::the_ruler_shows_the_stops_of_the_caret_paragraph` | none | verified |
| `PROSE-UI-380` | `OBS` | A stop MUST be drawn as a bare glyph of its alignment in the accent, its upright stroke on its position. | this spec section 4; this spec section 3, the values of the ruler | `ambre_canvas::theme::stylesheet_tests::the_ruler_markers_read_the_tokens_with_a_hover_and_a_drag_state` -- the stroke in the accent and no fill; `ambre_prose::tests::chrome_ui::a_stop_pulled_off_the_ruler_hands_back_a_removal` -- wasm tier, the stop pressed at its position | none | verified |
| `PROSE-UI-379` | `OBS` | On a desktop, the page MUST start below the ruler band: no line of the page lies under it. | this spec section 3 | `ambre_canvas::theme::stylesheet_tests::the_page_starts_below_the_ruler_band`; `ambre_prose::chrome_panel::the_ruler_element_sits_on_the_column_it_was_given` -- wasm tier, the band ends where the canvas starts | none | verified |
| `PROSE-UI-382` | `OBS` | While a key or a stop is dragged, a dashed guide MUST drop from it into the page, with its value on a badge. | this spec section 4 | `ambre_prose::tests::chrome_ui::a_press_on_the_scale_places_a_stop_of_the_picked_alignment` -- wasm tier, the guide and the badge while the pointer is down, and none after | none | verified |
| `PROSE-UI-383` | `OBS` | A value the ruler names MUST read to 0.05 of its unit, followed by the unit. | this spec section 3, the values of the ruler | `ambre_prose::ui::ruler::tests::a_value_reads_to_five_hundredths_of_its_unit` | none | verified |
| `PROSE-UI-413` | `OBS` | A first line set left of the left indent MUST show its key that far left of the left block. | this spec section 3; `PROSE-FEAT-310` | `ambre_prose::ui::ruler::tests::a_hanging_first_line_shows_its_key_left_of_the_block` | none | verified |
| `PROSE-UI-346` | `OBS` | On a phone, the page MUST show no ruler, whatever the choice of its user. | this spec section 3; `PROSE-UI-307`; `PROSE-UI-299` | `ambre_app::shell::prose_phone::a_phone_page_shows_no_ruler` -- wasm tier, a ruler shown by its user in frames of 370 and 800 px under the shell stylesheet, the vertical one with it | none | verified |
| `PROSE-UI-453` | `OBS` | Over a key or a stop, the pointer MUST stay the arrow, and the key MUST take the hover colour of the theme. | this spec section 4; this spec section 3, the values of the ruler | `ambre_canvas::theme::stylesheet_tests::the_ruler_keeps_the_arrow_and_lights_what_it_moves` -- the rules of the shell sheet, at rest, under the pointer and in a drag; `ambre_app::shell::prose_phone::each_part_of_the_ruler_shows_its_pointer` -- wasm tier, the computed cursor of each part under the shell stylesheet | none | verified |
| `PROSE-UI-454` | `OBS` | A press at the visible point of a key or a stop MUST grab it, and no key beside it. | this spec section 4 | `ambre_app::shell::prose_phone::a_press_on_each_key_grabs_that_key` -- wasm tier, the element under the tip and the body of each key, the keys of a flush paragraph stacked on one point | none | verified |
| `PROSE-UI-455` | `OBS` | Over the edge of a margin, the pointer MUST read as a two-headed arrow along its band, and the edge MUST light. | this spec section 4 | `ambre_canvas::theme::stylesheet_tests::the_ruler_keeps_the_arrow_and_lights_what_it_moves`; `ambre_app::shell::prose_phone::each_part_of_the_ruler_shows_its_pointer` -- wasm tier, `ew-resize` and `ns-resize` | none | verified |
| `PROSE-UI-456` | `OBS` | A key that sits on the edge of a margin MUST take a press over its own shape; the edge takes the press above and below the keys. | this spec section 3, the margins | `ambre_app::shell::prose_phone::a_press_on_each_key_grabs_that_key` -- wasm tier, the keys of a flush paragraph on the left edge | none | verified |
| `PROSE-UI-457` | `OBS` | On a desktop, a vertical ruler MUST show at the left of the canvas with the horizontal one, zero on the top margin, and the page MUST start right of it. | this spec section 3, the vertical ruler | `ambre_prose::ui::ruler::tests::the_vertical_scale_counts_from_the_top_margin`; `ambre_canvas::theme::stylesheet_tests::the_page_starts_below_the_ruler_band` -- and right of the vertical one; `ambre_app::shell::prose_phone::a_phone_page_shows_no_ruler` -- wasm tier | none | verified |
| `PROSE-UI-458` | `OBS` | The vertical ruler MUST measure the page that fills most of the canvas, and follow it as the column scrolls. | this spec section 3, the vertical ruler | `ambre_prose::ui::ruler::tests::the_vertical_ruler_follows_the_page_in_view`; `ambre_app::shell::prose_entries::the_ruler_follows_the_caret_a_zoom_key_and_the_wheel` | none | verified |
| `PROSE-UI-459` | `OBS` | A page laid out as a flow MUST show no vertical ruler, and the edges of its margins MUST take no press. | this spec section 3, the vertical ruler; `PROSE-UI-354` | `ambre_prose::ui::ruler::tests::a_flow_shows_no_vertical_ruler` | none | verified |

### 1.2 Drag a handle

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-230` | `POST` | Releasing the first-line handle MUST write the first-line indent alone, counted from the left indent. | this spec section 3 | `ambre_prose::ui::ruler::tests::the_first_line_handle_writes_the_first_line_indent_alone` | none | verified |
| `PROSE-UI-063` | `POST` | Releasing a handle MUST write the paragraph once, whatever the length of the drag. | this spec section 3 | `ambre_prose::ui::ruler::tests::a_drag_of_any_length_writes_the_paragraph_once`; `ambre_prose::tests::chrome_ui::a_ruler_drag_hands_back_one_release` -- wasm tier: the pointer's release hands back one value, at the point it let go | none | verified |
| `PROSE-UI-076` | `FRAME` | A handle in motion MUST NOT touch the document: the paint follows the pointer and nothing is written until the release. | this spec section 3 | `ambre_prose::ui::ruler::tests::a_drag_of_any_length_writes_the_paragraph_once`; `ambre_prose::tests::chrome_ui::a_ruler_drag_hands_back_one_release` -- wasm tier: the handle element follows each move, and no move hands a release back | none | verified |
| `PROSE-UI-228` | `POST` | A released handle MUST stay inside the content column. | this spec section 3 | `ambre_prose::ui::ruler::tests::a_handle_stays_inside_the_column_and_short_of_the_other` | none | verified |
| `PROSE-UI-229` | `POST` | A released handle MUST leave at least 36 points between the two indents. | this spec section 3, the values the owner ruled | `ambre_prose::ui::ruler::tests::a_handle_stays_inside_the_column_and_short_of_the_other` | none | verified |
| `PROSE-UI-381` | `POST` | A released key or stop MUST sit on the nearest quarter unit of the scale. | this spec section 3, the values of the ruler | `ambre_prose::ui::ruler::tests::a_release_snaps_to_a_quarter_unit`; `::a_drag_of_any_length_writes_the_paragraph_once` | none | verified |
| `PROSE-UI-384` | `POST` | Releasing the hanging key MUST move the left indent and leave the first line where it is, on either side of it. | this spec section 3; `PROSE-FEAT-310` | `ambre_prose::ui::ruler::tests::the_hanging_key_moves_the_rest_and_keeps_the_first_line` -- past the first line too, which then hangs | none | verified |
| `PROSE-UI-414` | `POST` | Releasing the first-line key left of the left indent MUST write a negative first-line indent, and no further left than the left margin. | this spec section 3; `PROSE-FEAT-310`; `PROSE-UI-228` | `ambre_prose::ui::ruler::tests::the_first_line_key_hangs_left_of_the_block_down_to_the_margin` | none | verified |
| `PROSE-UI-415` | `POST` | Releasing the left block MUST keep a hanging first line inside the content column. | this spec section 3; `PROSE-UI-228` | `ambre_prose::ui::ruler::tests::the_left_block_keeps_a_hanging_first_line_on_the_column` | none | verified |
| `PROSE-UI-385` | `POST` | Releasing the left block MUST move the whole paragraph, its first line with it. | this spec section 3 | `ambre_prose::ui::ruler::tests::the_left_block_moves_the_first_line_with_the_paragraph` | none | verified |

### 1.3 Place, move or remove a tab stop

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-386` | `POST` | A press on the scale over the column MUST place a stop of the picked alignment where it is released. | this spec section 3; `features/ambre-spec-prose-tabs.md` section 3 | `ambre_prose::ui::ruler::tests::a_stop_is_placed_moved_and_removed_from_the_ruler`; `ambre_prose::tests::chrome_ui::a_press_on_the_scale_places_a_stop_of_the_picked_alignment` -- wasm tier | none | verified |
| `PROSE-UI-387` | `POST` | Releasing a dragged stop MUST move it, in one write. | this spec section 3; `PROSE-UI-373` | `ambre_prose::ui::ruler::tests::a_stop_is_placed_moved_and_removed_from_the_ruler` -- the move is one command | none | verified |
| `PROSE-UI-388` | `POST` | Releasing a stop dragged off the ruler MUST remove it. | this spec section 3 | `ambre_prose::ui::ruler::tests::a_stop_is_placed_moved_and_removed_from_the_ruler`; `ambre_prose::tests::chrome_ui::a_stop_pulled_off_the_ruler_hands_back_a_removal` -- wasm tier | none | verified |

**Frame:** `PROSE-UI-076`, `PROSE-UI-374`

### 1.4 Pick the alignment of a new stop

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-389` | `POST` | A press on the selector at the left end of the band MUST step the alignment of the next stop: left, centred, right, decimal, then left. | this spec section 4 | `ambre_prose::ui::ruler::tests::the_selector_steps_through_the_four_alignments`; `ambre_prose::tests::chrome_ui::a_press_on_the_scale_places_a_stop_of_the_picked_alignment` -- wasm tier, one press picks centred | none | verified |
| `PROSE-UI-390` | `FRAME` | A press on the selector MUST NOT write into the document. | this spec section 4 | structural -- the selector sets a signal of the element alone, and the element holds no command queue | none | verified |

### 1.5 Toggle the ruler

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-284` | `FRAME` | The ruler toggle of the status bar MUST write nothing into the document; a hidden ruler MUST leave the page bare for that user alone. | this spec section 3; `CHROME-149`, `CHROME-272` | `ambre_prose::tests::chrome_ui::a_hidden_ruler_leaves_the_page_bare` -- wasm tier, the handles leave and come back and no release is handed back; `ambre_app::host::prose::view::tests::the_zoom_chip_closes_the_band_and_zooms_the_page` -- the toggle of the band flips the view state alone | none | verified |
| `PROSE-UI-307` | `POST` | The ruler MUST stay hidden until its user shows it, and the choice MUST follow the account on every device. | this spec section 3; `SETTINGS-056`; `SETTINGS-012` | `ambre_app::shell::prose_status::tests::the_ruler_follows_the_account` -- wasm tier, the account moves the ruler, a press reaches the account, and no value of the account is written back; `ambre_prose::tests::chrome_ui::a_hidden_ruler_leaves_the_page_bare` -- wasm tier, the ruler is hidden by default | none | verified |
| `PROSE-UI-308` | `FRAME` | Until the settings of the account answer, a page MUST show the ruler its device showed last, so the ruler never shows and then leaves. | this spec section 3; `SETTINGS-010` | `ambre_app::shell::prose_status::tests::a_page_boots_with_the_ruler_the_device_kept` -- wasm tier, a fresh device shows no ruler and a kept word holds at boot | none | verified |

### 1.6 Drag the edge of a margin

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-460` | `POST` | Releasing the edge of a margin MUST write the page format once, that margin alone changed. | this spec section 3, the margins; `PROSE-UI-252` | `ambre_prose::ui::ruler::tests::a_margin_edge_writes_its_margin_once`; `ambre_prose::tests::chrome_ui::a_margin_edge_drag_hands_back_one_release` -- wasm tier | none | verified |
| `PROSE-UI-461` | `FRAME` | An edge in motion MUST NOT touch the document: a dashed guide crosses the page, and a badge names the margin. | this spec section 3, the margins | `ambre_prose::tests::chrome_ui::a_margin_edge_drag_hands_back_one_release` -- wasm tier, the guide and the badge while the pointer is down, and no release before it lets go | none | verified |
| `PROSE-UI-462` | `POST` | A released margin MUST stay on the sheet and leave a text column of 72 pt at least, across and down. | this spec section 3, the values of the ruler | `ambre_prose::ui::ruler::tests::a_margin_stays_on_the_sheet_and_leaves_a_column` | none | verified |
| `PROSE-UI-463` | `POST` | A released margin MUST sit on the nearest quarter unit from the edge of the sheet; one that lands where it started MUST write nothing. | this spec section 3, the values of the ruler; `PROSE-UI-381` | `ambre_prose::ui::ruler::tests::a_margin_snaps_from_the_edge_of_the_sheet` | none | verified |

**Frame:** `PROSE-UI-461`

* **Budget.** none of its own. A drag paints the handle and nothing else until release, the point
  of `PROSE-UI-063`. The frame it sits inside is the row of `ambre-spec-budgets.md section 2`, and
  no document write happens during the gesture.
* **Boundary.** none: the ruler reads view state and emits one command on release. It holds no key
  and opens no socket (`PROSE-UI-002`).
* **Verification.** 43 `verified`. Host tests hold every row on the view's state: a drag of any
  length yields one command on release, and the motion writes nothing. The element has no command
  queue, so it cannot write during the gesture. The browser tier holds the placement in CSS pixels
  at three zooms (`ambre-spec-testing.md section 6`).

---

## 2. WHAT EACH USER SEES

The ruler is local; the indents it writes are the document's. No test resolves yet: the last column
names the row each scenario rests on.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| drags the left indent across the page | watches | nothing, until she releases | Alice's handle moving; Bob's paragraph unchanged | none -- `PROSE-UI-063` |
| releases it | watches | one left indent | the paragraph indented on both screens | none -- `PROSE-UI-063` |
| sets the left indent | sets the spacing of the same paragraph | both properties, neither lost | Alice's indent and Bob's spacing | none -- `PROSE-FEAT-025` |
| sets the left indent | sets the left indent of the same paragraph | one of the two values | the same paragraph on both screens | none -- `PROSE-FEAT-025` |
| moves the caret into a quote | watches | nothing: a caret is local | Alice's handles at the quote's indents | none -- `PROSE-UI-064` |
| drags a stop of the paragraph off the ruler | places a stop in the same paragraph | Bob's stop alone | the same stops on both screens | none -- `PROSE-151` |
| drags the left margin of the ruler | watches | nothing, until she releases, then one page format | Alice's guide while she drags; the column narrower on both screens after | none -- `PROSE-UI-460`, `PROSE-UI-461` |
| shows the ruler on her laptop | works with no ruler | nothing: the choice is Alice's setting | the ruler for Alice on her laptop, none on her phone, and none for Bob | none -- `PROSE-UI-307`, `PROSE-UI-346` |

---

## 3. MODEL

**Containers.** This feature owns none. It writes three of the nine paragraph properties, through
the command of `features/ambre-spec-prose-inline-styles.md`, and the stops of the paragraph,
through the command of `features/ambre-spec-prose-tabs.md`. Its margin edges write `meta/page`,
through the command of the page section of the context panel (`PROSE-UI-252`).

**The state the view publishes.** The ruler is a DOM band fixed on the canvas's top edge, as wide
as the canvas, so it does not scroll with the page. On a desktop the content cell keeps the band's
height above the canvas, so the page starts below it (`PROSE-UI-379`). The canvas view knows where
the page column sits, and publishes it (`ambre-spec-ui.md section 2`).

```rust
// ambre-prose/src/ui/ruler.rs -- published to the chrome component, never drawn on the canvas

pub struct RulerState {
    pub visible:       RulerHandles,  // Hidden | Visible
    pub canvas_width:  Px<View>,
    /// Where the content column starts and how wide it is, from the canvas's corner.
    pub page_left:     Px<View>,
    pub content_width: Px<View>,
    /// Where the sheet starts and how wide it is: the margins lie between.
    pub sheet_left:    Px<View>,
    pub sheet_width:   Px<View>,
    /// How wide one point is on the canvas, at the zoom the column is drawn at.
    pub point_width:   Px<View>,
    /// Centimetres or inches, by the locale of the document.
    pub measure:       MeasureSystem,
    /// The indents and the stops of the block the caret is in, as laid out.
    pub indent_first:  PrintLength<Pt>,
    pub indent_left:   PrintLength<Pt>,
    pub indent_right:  PrintLength<Pt>,
    pub tab_stops:     Vec<TabStop>,
    /// Pages, or a flow: a flow shows no vertical ruler and no margin edge
    /// (`PROSE-UI-459`).
    pub sheets:        RulerSheets,   // Pages | Flow
    pub canvas_height: Px<View>,
    /// The sheet in view, and its text body, from the canvas's corner.
    pub sheet_top:     Px<View>,
    pub sheet_height:  Px<View>,
    pub body_top:      Px<View>,
    pub body_height:   Px<View>,
}

pub enum RulerHandle {
    IndentFirst, IndentLeft, Hanging, IndentRight, Stop(TabStop), NewStop,
    MarginLeft, MarginRight, MarginTop, MarginBottom,
}
```

The view publishes pixels of the view, from the canvas's corner, and the host publishes where that
corner sits on the page. The element moves the ruler onto the page by that origin, and moves each
pointer back by it. It holds the drag, a `RulerDrag`, and hands back a `RulerRelease`. The release
names the handle, the value in points, a stop pulled off, and the alignment the selector picked. No
pixel crosses back.

**The keys.** The first-line key hangs from the top of the band, and the hanging key sits on the
left block. The block moves the whole paragraph (`PROSE-UI-385`), and stops where a hanging first
line meets the left margin (`PROSE-UI-415`). The hanging key moves the rest and leaves the first
line where it is (`PROSE-UI-384`).

**A hanging first line.** A first line left of the rest hangs, as a bibliography sets it, and the
layout draws it so (`PROSE-FEAT-310`). Its key sits left of the block (`PROSE-UI-413`). The
first-line key drags there, down to the left margin (`PROSE-UI-414`).

**The scale.** Zero is on the left margin (`PROSE-UI-376`). The unit is the one the panel reads an
indent in (`PROSE-UI-375`). A release sits on the nearest quarter unit of the scale, whichever side
its key counts from (`PROSE-UI-381`).

**The stops.** A drag more than 24 pixels off the band removes a stop on release. Each gesture sends
one `SetTabStop` (`PROSE-UI-386` to `PROSE-UI-388`).

**The margins.** Each edge of the column on a scale is the edge of a margin, where the shade meets
the paper. A drag of it shows a guide across the page and a badge (`PROSE-UI-461`). The release
writes the page format once, through the command of the margin field of the panel
(`PROSE-UI-460`):

1. the margin snaps to the nearest quarter unit from the edge of the sheet (`PROSE-UI-463`);
2. it stays on the sheet, short of a column of 72 pt (`PROSE-UI-462`);
3. a release on the snapped value it started from writes nothing, so a click moves no margin.

**A key wins over an edge.** A flush paragraph puts its keys on the left edge. Each key takes the
press over its own shape, and the edge takes it above and below the keys (`PROSE-UI-456`). Word
reads the same edge in the gap between its keys. No hit area of a key runs past its shape onto a
neighbour (`PROSE-UI-454`).

**The pointer.** Over a key the pointer stays the arrow, whose tip marks the value a drag takes.
The key lights as the sign it moves (`PROSE-UI-453`). An edge shows the two-headed arrow of its
band (`PROSE-UI-455`).

**The vertical ruler.** A second band runs down the left of the canvas, as Word and Google Docs draw
it (`PROSE-UI-457`). It shows under the same toggle, counts from the top margin, and drags the top
and bottom margins from its edges. It measures the sheet that fills most of the canvas
(`PROSE-UI-458`). A flow has no page to measure, so it shows none, and its edges do not drag
(`PROSE-UI-459`).

**A phone shows no ruler.** The phone of `research/mockups/shared-chrome.html` fits the page to
the width and draws no ruler. The stylesheet hides the element under the phone width, and the
choice of the user stays as the account holds it (`PROSE-UI-346`). The same user sees the ruler
again on a wider window.

**Steps, for one drag:**

1. a press on a handle records which one, and the element paints it at the pointer. The element
   holds no queue, so the document is untouched (`PROSE-UI-076`);
2. while it moves, a dashed guide drops from it into the page, and a badge names its value
   (`PROSE-UI-382`);
3. the release takes the nearest quarter unit, in points, inside the column and short of the other
   side (`PROSE-UI-065`, `PROSE-UI-228`, `PROSE-UI-229`);
4. the view sends one `SetParagraphStyle` carrying the property that moved, or nothing when it
   did not. An absent property is left alone. A concurrent change to another one survives,
   and an inherited value stays inherited (`PROSE-FEAT-025`).

**One command per gesture.** Writing on release makes a drag one operation on the wire and one
undo step (`features/ambre-spec-prose-undo.md`).

**The handles follow the caret** (`PROSE-UI-064`), and read the block's effective settings through
the cascade rather than its stored keys. A paragraph inheriting its indents from a style shows
the values it is laid out with (`PROSE-FEAT-020`, `PROSE-UI-075`).

**The scale is the page's.** Zero is the page's left margin and the length is the content width,
both from the layout. A zoom moves the ruler with the page (`PROSE-UI-065`,
`features/ambre-spec-prose-viewport.md`).

**Shown or hidden is a choice of the user.** The ruler is hidden by default. The Ruler toggle of
the status bar shows it, and the choice is a setting of the account (`SETTINGS-056`). So the
choice follows the user to each device, and no peer sees it (`PROSE-UI-307`). The toggle writes
nothing into the document (`PROSE-UI-284`).

**The boot shows no ruler that then leaves.** The settings answer after the first frame. So each
device also keeps the last choice it showed, and the page boots from that word (`PROSE-UI-308`):

1. A device that kept no word shows no ruler, the default.
2. A device that kept a word shows that choice at once.
3. Once the account answers, its choice wins. A device that kept no word then shows the ruler
   of an account that holds it shown, with no ruler hidden after it showed.

**Code:** `crates/ambre-prose/src/ui/ruler.rs`, the element `ProseRuler` in
`crates/ambre-prose/src/chrome/ruler.rs`, and the host's `take_ruler` and `publish_ruler`. The
binding to the account is `bind_ruler` in `crates/ambre-app/src/shell/prose_status.rs`.

**The values the owner ruled.** The owner ruled each value of this table on 2026-12-10. Each row
it names cites the reason the table gives. The section below holds the values of the ruler.

| Row | Value | Reason |
| :--- | :--- | :--- |
| `PROSE-UI-229` | 36 pt at least between the two indents | the value matches the 36 pt indent step of `PROSE-UI-267` and leaves room for a word |

**The values of the ruler.**

| Row | Value | Reason |
| :--- | :--- | :--- |
| `PROSE-UI-257` | a key has the face of the surface and an edge of the accent at 40 % over it, the accent under the pointer | a pale edge keeps the band quiet and still tells a key from the scale |
| `PROSE-UI-453` | a key under the pointer takes the accent at 35 % over the surface, and the accent itself while it is dragged | the soft accent of the panel read as the face at rest on a key 16 px wide; a third of the accent reads at once in both themes |
| `PROSE-UI-455` | an edge takes a press over 8 px, and shows a line of the accent 2 px wide under the pointer | 4 px on each side of the edge is the target of a splitter of the chrome |
| `PROSE-UI-457` | a vertical band of 24 px | room for a figure of two digits, with no key to hold |
| `PROSE-UI-462` | 72 pt of text column at least, across and down | one inch, room for a word at the default size and for several lines |
| `PROSE-UI-376` | a figure each unit, a tick each half | the marks Word and Docs draw, dense enough to read a value and sparse enough to read the figures |
| `PROSE-UI-380` | a stop is a bare accent glyph, its upright stroke on its value | the scale under it stays readable, and the stroke is the value |
| `PROSE-UI-381` | a quarter unit | a quarter centimetre and a quarter inch are the steps Word snaps to |
| `PROSE-UI-383` | 0.05 of the unit | a quarter of a centimetre reads in two digits, and no finer figure means anything on a screen |
| `PROSE-UI-379` | a band of 42 px | room for the two rows of keys over the scale |

---

## 4. SURFACE

| Trigger | What happens |
|---|---|
| a press on a handle | the handle follows the pointer, a guide drops into the page, and nothing is written (`PROSE-UI-076`, `PROSE-UI-382`) |
| the release | the paragraph's indent is set, in one operation (`PROSE-UI-063`) |
| a press on the scale over the column | a new stop of the picked alignment, placed on release (`PROSE-UI-386`) |
| a drag of a stop | the stop moves on release, or goes when dragged off the band (`PROSE-UI-387`, `PROSE-UI-388`) |
| a press on the selector | the next stop takes the next alignment: left, centred, right, decimal (`PROSE-UI-389`) |
| the ruler toggle of the status bar | the ruler hides or shows for this user on each of their devices, and nothing is written into the document (`PROSE-UI-284`, `PROSE-UI-307`) |
| a caret move to another block | the keys and the stops jump to that block's values (`PROSE-UI-064`, `PROSE-UI-378`) |
| a zoom, or a horizontal scroll | the scale and the handles move with the page column (`PROSE-UI-065`) |
| a drag of the edge of a margin | a guide crosses the page and a badge names the margin; the release writes the page format once (`PROSE-UI-460`, `PROSE-UI-461`) |
| a scroll down the column | the vertical ruler follows the sheet that fills most of the canvas (`PROSE-UI-458`) |

| Element | Under the pointer |
|---|---|
| a handle | the pointer stays the arrow, and the handle takes the hover colour (`PROSE-UI-453`) |
| the edge of a margin | a two-headed arrow along the band, and the edge lights (`PROSE-UI-455`) |

**The look.** The band lies on the ground beside the page, and its paper is the sheet: the two
margins shaded, the column in the surface. A key is a pointed shape whose tip is its value, with the
pale accent edge of the panel's keys. A stop is a bare accent glyph with a transparent target, and a
soft halo under the pointer (`PROSE-UI-257`, `PROSE-UI-380`).

The element, its keyboard reachability and its pointer capture are the shared chrome toolkit's, and
are not respecified here (`ambre-spec-chrome.md`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The write happens on release | writing on every pointer move | it floods the document and the network for a gesture that lasted a second: hundreds of deltas on the wire, and an undo stack no author can walk back through. A drag is one intent and deserves one operation |
| The ruler is DOM chrome, fixed above the page | drawing the ruler as a `DrawSurface` band inside the scrolled column | the canvas owns content and the DOM owns everything else (`UI-THREAD-001`), and a band on the canvas scrolls with the page it is measuring. Fixed in the chrome, it stays visible while the author reads page four |
| It shows the effective values, not the stored ones | reading the block's own keys | it shows nothing for every paragraph that uses a style. A paragraph inheriting its indents has no stored indent, so zero tells the author the opposite of what the page shows, and the cascade already answers the question |
| It shows one paragraph | showing the selection's common values | it is blank for most real selections and needs a fourth, mixed rendering. The handles are a few numbers and a selection can span two hundred paragraphs with two hundred different triples, so following the caret is the one rule that always has an answer |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A block outside the page column shows no handles.** A table cell, a header, a footer and a
  note are measured against another width than the content column. The ruler hides its handles
  there.
* **The drag over a multi-block selection is unruled.** The handles show the caret's block, and a
  drag writes one `SetParagraphStyle` addressed to one block. Whether a selection spanning ten
  paragraphs indents ten paragraphs or one is undecided, and it is what an author expects to
  differ.
* **No pageless view is built.** `meta/pageless` is declared and unbuilt
  (`features/ambre-spec-prose-viewport.md section 5`). A pageless view would show no vertical
  ruler, as a flow shows none (`PROSE-UI-459`).
* **The keyboard reaches no edge.** The margin fields of the context panel set the same values.
* **A leader is set off the ruler.** A stop placed on the ruler has none, and a file brings the
  others. No control of the panel sets one yet.
* **The keyboard reaches no key.** A key is a slider with a name and a value, and no arrow moves it.
