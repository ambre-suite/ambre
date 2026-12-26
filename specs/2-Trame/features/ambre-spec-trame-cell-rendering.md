# AMBRE -- FEATURE: CELL RENDERING (ALIGNMENT, WRAP AND OVERFLOW)

**Type:** Vertical (feature)

> A label wider than its column runs over the empty cells beside it. Put a value in the next cell
> and the label stops at its own edge, because something is now there to hide.

Where a cell's text lands inside its box. Which way it is aligned, whether it breaks into lines,
how far it may run past its column, and where it is cut. All of it is UI-thread work on the
`DisplayViewport` alone -- no document, no round trip (`TRAME-UI-001`).

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-093` | `OBS` | A cell the user did not align MUST put a number right, a boolean and an error in its centre, and anything else left. | this spec section 3; `research/ambre-trame-open-choices-study.md` section 2 | not built | unbuilt -- lands with the `Trame takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TRAME-UI-094` | `OBS` | The alignment control MUST resolve an automatic alignment the way the renderer does. | this spec section 3 | `ambre_trame::logic::tests::group1::a_formatted_number_aligns_as_a_number_everywhere` -- the toolbar event against the pack | none | verified |
| `TRAME-UI-095` | `OBS` | A cell that does not wrap MUST spill only over neighbours that are empty. | this spec section 3 | `ambre_trame::render::tests::spill_width_stops_at_first_non_empty_neighbour` -- over an occupied neighbour, an immediate one and the grid edge | none | verified |
| `TRAME-UI-096` | `OBS` | A spill MUST run in the direction the text is aligned in. | this spec section 3 | `ambre_trame::render::tests::a_spill_runs_in_the_direction_of_the_alignment` | none | verified |
| `TRAME-UI-204` | `OBS` | A line of text that does not wrap and that its room cannot hold MUST be cut at the edge of that room, with no ellipsis. | this spec section 3; `TRAME-UI-095`; `research/ambre-trame-open-choices-study.md` section 3, ruled by the owner on 2026-12-10 | not built | unbuilt -- lands with the `Trame takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TRAME-UI-097` | `OBS` | A cell that wraps MUST stay inside its own box. | this spec section 3 | `ambre_trame::render::tests::a_wrapped_cell_is_cut_at_its_own_box` | none | verified |
| `TRAME-UI-211` | `OBS` | A text that clips MUST draw its line whole, cut at its own box, with no spill and no ellipsis, whether its neighbours are empty or not. | this spec section 3; `TRAME-UI-095`, `TRAME-UI-204` | `ambre_trame::render::tests::a_clipped_cell_is_cut_at_its_own_box_with_no_ellipsis` -- beside empty and full neighbours, the clip is the cell's rect and the glyphs are those of the whole line | none | verified |
| `TRAME-UI-266` | `OBS` | A number whose format is not General MUST show a row of `#` that fills its room when its text does not fit there, whatever its wrapping and its neighbours. Its room is its column, or the span of its merged block. | this spec section 3, a number too wide; `features/ambre-spec-trame-number-formats.md` | `ambre_trame::render::narrow::tests::a_formatted_number_shows_the_marks_its_room_holds`; `ambre_trame::render::tests::a_number_too_wide_for_its_column_draws_marks_at_each_zoom` -- beside empty neighbours, under the three wrappings; `::a_number_too_wide_for_its_merged_block_draws_marks`; `ambre_trame::logic::tests::group27::a_number_is_marked_and_a_general_one_rounds` -- a percentage, an amount and a date leave the pack to be marked | none | verified |
| `TRAME-UI-267` | `OBS` | A number in General too wide for its room MUST show as many decimals as fit, rounded, and a row of `#` when its whole part does not fit. | this spec section 3, a number too wide | `ambre_trame::render::narrow::tests::a_general_number_rounds_before_it_shows_marks`; `ambre_trame::logic::tests::group27::a_number_is_marked_and_a_general_one_rounds` | none | verified |
| `TRAME-UI-268` | `OBS` | A text, a boolean, an error and a number under the Text format MUST NOT show a mark for want of room. | this spec section 3, a number too wide; `TRAME-UI-095` | `ambre_trame::logic::tests::group27::a_word_a_boolean_and_an_error_show_no_mark` | none | verified |
| `TRAME-UI-269` | `OBS` | A copy of a cell that shows marks MUST give the value of the cell. | this spec section 3, a number too wide; `features/ambre-spec-trame-clipboard.md` | `ambre_trame::logic::tests::group27::a_copy_of_a_marked_cell_gives_its_value` | none | verified |
| `TRAME-UI-270` | `OBS` | A number that fits its column at one zoom MUST show whole at every zoom. | this spec section 3, zoom; `TRAME-UI-100` | `ambre_trame::render::tests::a_number_that_fits_its_column_draws_whole_at_each_zoom` | none | verified |
| `TRAME-UI-098` | `OBS` | Text taller than its row MUST be cut, never painted over the row below. | this spec section 3 | `ambre_trame::render::tests::text_taller_than_its_row_is_cut_at_the_row` | none | verified |
| `TRAME-UI-099` | `OBS` | A vertical alignment MUST NOT lift text above the top of its cell. | this spec section 3; `research/ambre-trame-open-choices-study.md` section 3, ruled by the owner on 2026-12-10 | `ambre_trame::render::tests::a_vertical_alignment_never_lifts_text_above_the_top` | none | verified |
| `TRAME-UI-100` | `OBS` | Glyphs MUST scale with the zoom, like the row heights and column widths. | this spec section 3 | `ambre_trame::render::tests::glyphs_scale_with_the_zoom`; `ambre_app::shell::trame_entries::the_zoom_entries_scale_the_grid` | none | verified |
| `TRAME-UI-177` | `OBS` | A cell's size MUST be read in points, so one size draws at one height in Trame and in Prose. | this spec section 3 | `ambre_trame::render::tests::a_cell_size_in_points_lays_out_as_prose_lays_it_out` -- a sized cell and the body default, against `FontSize::to_px` | none | verified |
| `TRAME-UI-216` | `OBS` | A cell whose shown text is a web address, or that stores one as its link, MUST draw its text underlined, whatever its style. | this spec section 3, a link; `UI-THREAD-017` | `ambre_trame::render::tests::a_cell_that_shows_or_stores_a_web_address_draws_underlined` -- a web address shown or stored draws an underline, and a bare host or another scheme draws none | none | verified |
| `TRAME-UI-139` | `OBS` | A fill and a border MUST be cut at the cell's own edge, whatever its text does. | this spec section 3 | `ambre_trame::render::tests::a_fill_and_a_border_stop_at_the_cell_edge` | none | verified |
| `TRAME-UI-020` | `INV` | A sparkline MUST be derived on the UI thread from the viewport data alone, with no round trip to the Logic thread. | this spec section 5 | not built | unbuilt -- lands with the `Post-V1 surface` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `TRAME-UI-021` | `OBS` | A chart MUST be clipped to its own box. | this spec section 5, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `TRAME-UI-140` | `OBS` | A chart MUST NOT paint outside the grid. | this spec section 5 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |

* **Budget.** the frame phases of `ambre-spec-budgets.md section 2` -- the text layout, the
  vertex batch build and the GPU pass. `CANVAS-005` is the rule that holds them, and nothing
  measures it.
* **Boundary.** none: the renderer paints view state on the UI thread, where `UI-THREAD-004` bans a
  network, crypto or persistence path.
* **Verification.** 16 `verified`, 5 `unimplemented`. The render tests draw one cell into a
  recording surface and read its decisions back. They read the clip a spill or a wrap pushes, the
  fill rect, the border segments and the glyph origin under a zoom. The two alignment rows hold: the
  pack decides once, on the **computed** value, and the renderer and the toolbar read that answer.

---

## 2. MODEL

**Containers.** None. Every field arrives in the `DisplayViewport` the Logic thread packs.

**Shapes** (`ambre-trame/src/render`):

```rust
#[derive(Clone, Copy)]
pub struct CellContent<'a> {      // one cell, as the renderer sees it
    pub text: &'a str,            // already number-formatted by the Logic thread
    pub bold: Weight,
    pub italic: Slant,
    pub underline: Underline,
    pub strikethrough: Strikethrough,
    pub h_align: HAlign,          // Auto resolves against `numeric`
    pub numeric: CellValueKind,   // Number aligns right under Auto
    pub v_align: VAlign,
    pub fg: Option<Rgb>,          // None = the palette's cell text colour
    pub bg: Option<Rgb>,          // None = the palette's content background
    pub font: Option<&'a FontFamily>,
    pub size: Option<FontSize>,   // points, before zoom
    pub wrap: Wrapping,           // Overflow, Wrap or Clip
    pub overwide: Overwide,       // Cut, Round or Marks, decided by the pack
    pub borders: Borders,
}
```

Both the screen cache and a paginated surface map onto this type, so the drawing primitives depend
on neither. The same code path therefore serves the canvas and, in time, a printed page.

**The drawing module** is `crates/ambre-trame/src/render/`, inside the application crate rather than
a UI crate of its own. The Logic thread therefore reaches the same walk for a PDF page. Every entry
point is generic over the `DrawSurface` of `ambre-spec-drawing-surface.md section 2`, and the caller
chooses the implementation. The UI thread hands it a `WgpuSurface` in its frame, the PDF path a
`KrillaSurface` (`ambre-spec-pdf-export.md`, `PDF-001`).

| Entry point | Draws |
|---|---|
| `draw_cells_on` | the fills, the glyphs and the spill of a viewport's cells |
| `draw_merges_on` | the same layout over a merge master's whole span |
| `draw_grid_lines_on` | the column and row rules of the layout |
| `draw_col_headers_on`, `draw_row_headers_on` | the two header strips |

`draw_cells_on` skips a cell a merge covers, resolves each rectangle through the layout, and emits
the same calls whichever surface it holds.

**Code.** Everything under `render/`: `cells.rs` holds `draw_cells_on` and `spill_width`, and
`narrow.rs` what a number too wide shows. `content.rs` holds `cell_alignment`, `cell_v_offset` and
`draw_cell_borders_on`. `merges.rs`, `grid.rs` and `headers.rs` hold the other entry points above,
and `text.rs` the shared glyph runs.

---

## 3. SURFACE

**Laying out one cell**, in steps:

1. The cell is filled: its own colour if it carries one, the palette's content background otherwise.
2. The wrapping decides the layout width: the cell's content box when it wraps, unbounded when it
   overflows or clips.
3. The glyph size is the cell's point size laid out at 96/72 px per point, or the grid default,
   multiplied by the zoom (`TRAME-UI-100`, `TRAME-UI-177`).
4. The text is always shaped left-aligned; the renderer then positions the run itself.
5. The vertical offset follows the vertical alignment, clamped so it never goes negative
   (`TRAME-UI-099`).
6. A line wider than its box either spills or is cut, per the table below.

**Alignment.**

| Setting | Where the text sits |
|---|---|
| automatic | right for a value that parses as a number, left for anything else (`TRAME-UI-093`) |
| left, centre, right | there, inside the cell's content box (`TRAME-UI-094`) |
| top, middle, bottom | there, inside the cell's height, never above its top (`TRAME-UI-099`) |

**Overflow.** Only a single line that overflows may spill: a line that clips never does. The walk
stops at the first neighbour that holds text, at the grid edge, or once the overflow is covered.

| The cell | What happens |
|---|---|
| fits its column | drawn in place, no clip (`TRAME-UI-095`) |
| does not wrap, one line, too wide | spills over the empty neighbours in its alignment's direction (`TRAME-UI-095`, `TRAME-UI-096`) |
| does not wrap, and the room past the spill is still too narrow | its longest head that fits, then an ellipsis at the edge of the room (`TRAME-UI-204`) |
| wraps | broken into lines inside its own box, and cut there (`TRAME-UI-097`) |
| clips, and is too wide | one line, placed by its alignment, cut at its own box edge, with no ellipsis (`TRAME-UI-211`) |
| holds a number, and is too wide | rounded or marked in its own box, never spilled, never broken into lines (`TRAME-UI-266`, `TRAME-UI-267`) |
| holds newlines, or wraps taller than its row | cut at the row's bottom edge (`TRAME-UI-098`) |

**A number too wide.** A cut number reads as a smaller number, so a number is never cut. What it
shows depends on its format.

| The cell | What shows when it is too wide |
|---|---|
| a number, a percentage, an amount, a date or a custom pattern | a row of `#` that fills the room, one at least (`TRAME-UI-266`) |
| a number in General | the number rounded to the decimals that fit, then the row of `#` (`TRAME-UI-267`) |
| a text, a boolean, an error, or a number under the Text format | the spill and the cut of a text (`TRAME-UI-268`) |

A number in General carries no promise about its decimals, so losing some of them misleads nobody. A
number that has a format does carry that promise, so its text shows whole or not at all.

The Logic thread decides which of the three a cell is, from the computed value and the format. The
walk that draws the cell measures the text and picks what shows, on the screen and on a printed page
alike (`TRAME-IO-130`). The marks are in no document and in no message. The copy, the formula bar
and the cell editor read the document, so they give the value (`TRAME-UI-269`).

A fill and a border are always cut to the owning cell: only glyphs ever cross a column edge
(`TRAME-UI-139`).

**A link.** A cell whose shown text is a web address is a link, and its text draws underlined
(`TRAME-UI-216`). So is a cell that stores a web address as its link, whatever its text shows
(`features/ambre-spec-trame-cell-links.md`).

A web address is `http` or `https`, with a host, and no blank inside. That is the rule of the
host's one opener, so what reads as a link is what the host opens (`UI-THREAD-017`). The screen and
the printed page read the same decoration. Following a link is
`features/ambre-spec-trame-selection.md section 4`.

**Zoom** scales the glyph size the same way the per-axis metrics scale the column widths and row
heights. A zoomed grid is the same layout, not a different one. The
padding of a cell scales too, so a number shows whole at every zoom or at none (`TRAME-UI-270`).

---

## 4. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| Text spills over empty neighbours | cutting at the column edge and marking the cut | an ellipsis would hide text that has room to be read. A spreadsheet's labels are routinely wider than their column, and every spreadsheet a user has met spills them. |
| The renderer shapes left-aligned and positions the run itself | letting the text engine align inside a bounded layout | the text engine's own alignment needs a finite advance, and the unbounded layout an overflowing cell needs has none -- centred text would be pushed off the surface. |
| A row's height is measured on the Logic thread | remeasuring wrapped text on the UI thread each frame | the height belongs to the axis, which is document state shared with the header strip and the resize drag; a height measured on the UI thread would be a second answer. |
| Only a single line may spill | spilling every line of a wrapped cell | multi-line text already claims vertical room its neighbours do not expect; letting it claim horizontal room too makes the overlap unbounded in both axes. |
| A number too wide for its column shows marks, beside empty cells too | spilling it as a text spills | a figure that runs over the next column reads as a figure of that column. Excel, Google Sheets and Calc all mark it. |
| A number in General rounds, then shows marks | the scientific form Excel turns to when the whole part does not fit | `1E+09` in a sheet of plain figures reads as another figure to most readers. The marks say to widen the column, which is the one repair. |
| Colour is resolved late, from the palette | resolving the theme colour into the cell when it is stored | a cell carries a colour or it carries nothing, and nothing must mean the current theme's colour. Stored, it freezes one theme into the document, so a theme switch would need a document write over every cell. |

---

## 5. NOT BUILT, AND NOT YET RULED

* **Sparklines** (`TRAME-UI-020`). A chart inside a cell, derived from the viewport's own numbers.
  Neither the cell syntax nor the style field that would mark one exists, and nothing draws one.
* **Charts** (`TRAME-UI-021`, `1-Foundations/ambre-spec-charts.md`). As the owner ruled on
  2026-12-26, a chart moves with the cell under its top left corner and keeps its size when a column
  widens. A float object over the grid, its definition stored in the document
  and its geometry bounded before it is written. Trame has no float-object plane in the code, so the
  bound and the drawing are both open.
* **A merged block never spills.** `draw_merges_on` clips every master to its span rect. A label
  wider than its merge is cut where a label wider than its column would run on. Nothing here or in
  `features/ambre-spec-trame-cell-merges.md` says whether that is the intent.
