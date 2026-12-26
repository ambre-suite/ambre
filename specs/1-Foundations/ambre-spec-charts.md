# AMBRE -- FEATURE: CHARTS

**Type:** Horizontal (framework)

> A user turns figures into a drawing: columns of sales, a line of measures, a pie of shares. This
> document owns what a chart is, how it is drawn and what a file keeps of it. The sheet and the board
> each own how a user makes one and where it stands.

---

## 1. CONTRACT

The only mandatory read. Grammar and status values are normative in `ambre-spec-template.md`. The
prefix is `CHART`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHART-001` | `INV` | The definition of a chart, its scales and its painter MUST live in one crate that reaches no CRDT, no GPU and no application. | this spec section 3; section 5 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-002` | `INV` | A chart over a sheet MUST store the range it reads, and never a value of it. | this spec section 3; section 5 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-003` | `INV` | A chart on a board MUST store its own values. | this spec section 3, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts on the board` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-004` | `INV` | Each setting of a chart MUST have its own key. | this spec section 3; `TOILE-018` | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-005` | `CONC` | Two peers that change two settings of one chart at once MUST both keep their change. | this spec section 3; section 2, row 1 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-006` | `CONC` | A chart one peer deletes while another edits it MUST be gone on both. | this spec section 3; section 2, row 2 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-007` | `OBS` | A chart MUST draw as the kind it stores: columns, bars, lines, area, pie, doughnut, scatter or combined. | this spec section 3, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-008` | `OBS` | In a stacked chart, each series MUST start where the sum of the series before it ends. | this spec section 3, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-009` | `OBS` | In a chart stacked to 100 %, each value MUST take its share of the sum of the sizes at its place. | this spec section 3, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-010` | `OBS` | In a combined chart, a series MUST read against the axis it stores, the main or the second. | this spec section 3, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-011` | `OBS` | The ticks of an axis with no step set MUST be multiples of 1, 2 or 5 times a power of ten. | this spec section 3, the scales | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-012` | `OBS` | The value axis of columns, bars and area MUST hold zero when the user set no bound. | this spec section 3, the scales | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-013` | `OBS` | A mark that passes a bound the user set MUST stop at the edge of the plot. | this spec section 3, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-014` | `OBS` | A text or an error among the numbers MUST be a missing point, never a zero. | this spec section 3, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-015` | `OBS` | An empty cell MUST draw as the chart says: a gap, a zero or a joined line, and a gap when it says nothing. | this spec section 3, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-016` | `OBS` | A negative value of a pie or a doughnut MUST be left out. | this spec section 3, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-017` | `OBS` | A hidden or filtered line of the range MUST NOT draw. | this spec section 3, the values | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-018` | `OBS` | A smoothed line MUST pass through each value and stay between two neighbours. | this spec section 3, the painter | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-019` | `OBS` | A date axis at true intervals MUST place each point at the distance of its date. | this spec section 3, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-020` | `OBS` | A scatter MUST read the first line of its range as the X of every series that names no X of its own. | this spec section 3, the values | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-021` | `OBS` | The first six colours MUST be six that colour-blind readers tell apart, in light and in dark. | this spec section 3, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-022` | `OBS` | A series past the sixth colour MUST carry a dash the first six lack. | this spec section 3, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-023` | `OBS` | A series MUST keep its colour when another series goes. | this spec section 3, the painter | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-024` | `OBS` | A label that does not fit its place MUST be left out, never cut. | this spec section 3, the painter | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-025` | `OBS` | The screen and the PDF MUST draw a chart through one painter. | this spec section 3; `1-Foundations/ambre-spec-pdf-export.md section 3` | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-026` | `OBS` | A chart in a PDF, a print or a saved picture MUST take the light colours. | this spec section 3, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-027` | `OBS` | A screen reader MUST hear the kind, the title, the count of series and points, the highest and the lowest value. | this spec section 3, the text | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-028` | `OBS` | The description a user writes MUST replace the text Ambre builds. | this spec section 3, the text | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-029` | `IO` | A chart of a kind Ambre draws MUST come back from an Excel or OpenDocument file with the settings of the table in section 3. | this spec section 3, the files | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-030` | `IO` | A chart of a board MUST come back from a PowerPoint or OpenDocument file with its values and the settings of the table in section 3. | this spec section 3, the files | not built | unbuilt -- lands with the `Charts on the board` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-031` | `IO` | An imported 3D chart MUST draw as its flat kind. | this spec section 3, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-032` | `IO` | The report MUST name an imported 3D chart as approximated. | this spec section 3, ruled by the owner on 2026-12-26; `INTEROP-003` | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-033` | `IO` | The 3D settings of an imported chart MUST leave with its next export. | this spec section 3, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-034` | `IO` | The report MUST name each chart of a kind Ambre does not draw. | this spec section 3, ruled by the owner on 2026-12-26; `INTEROP-003` | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-035` | `IO` | The workbook a PowerPoint export embeds MUST hold the values of its chart and nothing else. | this spec section 3, the files | not built | unbuilt -- lands with the `Charts on the board` Story (`ambre-roadmap.md` MVP) | unimplemented |

### 1.2 Reduce a long series

A series may hold more points than the chart has pixels. The reduction runs on the Logic thread, and
the UI thread receives what it can draw.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHART-036` | `POST` | A line MUST keep the lowest and the highest value of each pixel column, each at its place. | this spec section 3, the reduction | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-037` | `POST` | A stacked series MUST be added point by point before it is reduced. | this spec section 3, the reduction | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-038` | `POST` | Bars thinner than a pixel MUST draw as the one value farthest above zero and the one farthest below, per pixel column. | this spec section 3, the reduction | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-039` | `POST` | A scatter MUST keep one point per cell of two pixels, the first in the order of the range. | this spec section 3, the reduction | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-040` | `POST` | A pie past the bound of its slices MUST pool the smallest ones into one slice. | this spec section 3, the reduction | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-041` | `FRAME` | A reduction MUST NOT join two runs a gap parts, nor place a point the range does not hold. | this spec section 3, the reduction | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |

### 1.3 Propose a kind for a range

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHART-042` | `POST` | A range whose first column holds dates MUST propose lines. | this spec section 3, the proposal | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-043` | `POST` | A range of two columns of numbers with no label MUST propose a scatter. | this spec section 3, the proposal | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-044` | `POST` | A range where the numbers of one series alone are percentages MUST propose a combined chart, that series on the second axis. | this spec section 3, the proposal | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-045` | `POST` | A range of more than twelve labels MUST propose bars. | this spec section 3, the proposal | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-046` | `POST` | Any other range MUST propose columns. | this spec section 3, the proposal | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-047` | `FRAME` | A proposal MUST NOT write a cell of the range. | this spec section 3, the proposal | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |

### 1.4 Take a picture of a chart

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHART-048` | `POST` | Copy as a picture MUST hand the clipboard the chart alone, drawn by the painter of the screen. | this spec section 4, ruled by the owner on 2026-12-26 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `CHART-049` | `FRAME` | Copy as a picture and Save as a picture MUST NOT write the document. | this spec section 4 | not built | unbuilt -- lands with the `Charts in a sheet` Story (`ambre-roadmap.md` MVP) | unimplemented |

* **Budget.** the two chart rows of `ambre-spec-budgets.md section 1`: the read and the reduction of
  10 000 points, and the paint of one chart.
* **Boundary.** none of its own. A chart is document content, so `ZK-001` seals its definition before
  it leaves the client. The relay learns neither its title nor its range.
* **Verification.** 49 `unimplemented`. No chart is built yet.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| turns the columns into lines | writes a title at the same moment | both keys (`CHART-004`) | lines, with the title (`CHART-005`) | not built |
| deletes the chart | moves the legend at the same moment | no chart | no chart (`CHART-006`). Undo on the side of Alice brings it back | not built |
| changes a cell of the range | looks at the chart | the cell, and nothing in the chart (`CHART-002`) | the new value in the drawing | not built |

---

## 3. MODEL

**Containers.** one map per chart, one key per setting (`CHART-004`). The family of a sheet is
`2-Trame/ambre-spec-trame-schema.md`, the element of a board `3-Toile/ambre-spec-toile-schema.md`.

| Key | Holds | When it is absent |
|---|---|---|
| kind | the chart kind, one of the eight | the chart does not read |
| stacking | apart, stacked, or stacked to 100 % | apart |
| source | in a sheet, the range; on a board, a table of its own values | the chart asks for a range |
| first line, first column | whether they hold names and labels | both do |
| title, title of each axis, description | a text | none, and the text Ambre builds |
| legend | none, below, or on the right | below |
| labels | none, value, or percentage | none; the percentage in a pie |
| axis, main and second | minimum, maximum, step, number format, grid lines, true dates | automatic |
| empty cells | gap, zero, or joined | gap |
| gap between bars | a share of the place of one label | 30 % |
| each series, by the identity of its line | hidden, colour, order, kind, axis, markers, smoothed, X of its own | the next colour, the order of the range, the kind of the chart, the main axis |
| 3D settings | shape of the bars, rotation, perspective, depth, as the file gave them | a flat chart |
| anchor mode | the way the file of Excel ties the chart to its cells | moves, and keeps its size |

**The range** follows its cells as a reference of a formula does (`TRAME-230`). A line inserted inside
widens it, and a lost corner moves inward. With no line left, the chart asks for a range. It is the
range type of the sheet, and this document adds no second one.

**The values.** The Logic thread reads the range when one of its cells changes. A text, an error and
an empty cell are not numbers (`CHART-014`, `CHART-015`). The panel names the first cell left out. A
line the user hid or filtered away is not read (`CHART-017`), as in Excel.

**The scales.** An axis starts from the lowest and the highest value it holds. Its step is the smallest
of 1, 2 or 5 times a power of ten that cuts the axis in five or fewer. Zero is held where a length
carries the value (`CHART-012`): a column cut at its foot lies about its size. A line may start higher.

**The reduction.** Each kind has its own, since each says another thing with a mark.

1. a line, and an area set apart: the lowest and the highest value per pixel column, in order;
2. a stack: the sums first, over every point, then each edge as a line. The other order adds the peaks
   of two series that never met;
3. columns and bars: each bar as it is, until a bar is thinner than a pixel. The panel then says that
   there are too many to tell apart, and offers lines. A stack is kept whole, that of the highest sum;
4. a scatter: one point per cell of two pixels;
5. a pie: each slice, up to the bound of the painter, then the rest pooled. The panel says so.

**The proposal** reads the range from the top of section 1.3, and the first rule that fits answers. It
never proposes a pie, an area or a stack: each supposes a meaning that no cell states.

**The painter** draws through `DrawSurface`, so the screen, the PDF and a saved picture share it
(`CHART-025`). A colour the user did not set is a slot of the theme, resolved at the paint. It is never
stored as a colour, which would freeze one theme in the document.

**The text** a screen reader hears is built from the same values as the drawing (`CHART-027`).

**The files.** One codec writes the chart parts of Excel and PowerPoint, and one those of
OpenDocument. The report is that of `ambre-spec-interop.md`.

| What the file holds | Excel, `.ods` | PowerPoint, `.odp` | Outcome |
|---|---|---|---|
| the eight kinds, apart, stacked and 100 % | both ways | both ways | kept |
| title, axes, legend, labels, colours, markers, smoothed lines, gap between bars | both ways | both ways | kept |
| the ranges of the series | both ways, as one block with hidden lines | no: the values, in an embedded workbook (`CHART-035`) | kept |
| series that share no block of the sheet | the block that holds them all | the values | approximated |
| a 3D chart | flat on screen, 3D again in the file (`CHART-031`, `CHART-033`) | the same | approximated |
| bubble, radar, stock, surface, histogram, waterfall and later kinds | nothing lands, the cells stay | nothing lands | dropped, and named (`CHART-034`) |
| trend line, error bars, drop lines, data table, logarithmic scale | the chart without it | the same | dropped, and named |

**Code:** none yet. The crate is `ambre-chart`, and the two codecs live in the converter.

---

## 4. SURFACE

| Trigger | What happens |
|---|---|
| a press on a kind, in the panel or in the bar above the chart | the chart redraws as that kind and keeps every other setting |
| Data, Look, Axes, Description, in the panel | one section opens, with the settings of section 3 |
| the pointer over a mark | its series, its label and its value, for a reader too |
| Copy as a picture, Save as a picture | the chart alone, in the light colours (`CHART-026`), for a reader too |

The mockup the owner approved is `research/mockups/charts.html`. Making, moving, resizing and deleting
a chart belong to each application (section 7).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| One crate, one painter | a painter per application | a chart copied from a sheet to a board would change its look, and each repair would be made twice |
| The range is stored | the values beside it | a copy goes stale at the first edit of a peer, and two peers would then see two charts |
| One key per setting | the definition as one value | two users who change two settings at once would lose one of them |
| A text is a missing point | a zero, as Excel draws it | a zero reads as a real figure |
| A 3D chart draws flat | a drawing in three dimensions now | a slanted pie enlarges its front slices. The drawing is work of a later release, and the file loses nothing meanwhile |
| A chart Ambre cannot draw is reported | its XML kept in the document, unread | its references go stale at the first inserted row, and the export would write a wrong chart as a right one |
| The painter stays in the main module | a module loaded at the first chart | a second module costs a fetch and a boot of its own for a painter of this size |

---

## 6. NOT BUILT, AND NOT YET RULED

* **Later kinds and settings.** The Stories `The second set of charts` and `The third set of charts`
  of `ambre-roadmap.md` name them. The table of settings takes each one as a new key.
* **A chart of the board tied to a sheet.** It would read a second document, sealed under another key,
  that the members of the board may have no right to open.
* **The bound of the slices of a pie.** The painter fixes it once measured.

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| How a chart is made over a range, where it stands and how it is clipped | `2-Trame/features/ambre-spec-trame-cell-rendering.md` |
| The containers of a sheet, and its version | `2-Trame/ambre-spec-trame-schema.md` |
| The containers of a board, and its version | `3-Toile/ambre-spec-toile-schema.md` |
| What an Excel or OpenDocument workbook keeps besides its charts | `2-Trame/features/ambre-spec-trame-import-export.md` |
| What a PowerPoint deck keeps besides its charts | `3-Toile/features/ambre-spec-toile-pptx-import.md` |
| How a page of a PDF is written | `1-Foundations/ambre-spec-pdf-export.md` |
