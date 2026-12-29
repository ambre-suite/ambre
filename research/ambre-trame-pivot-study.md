# Pivot tables of Trame: the design

**Date:** 2026-12-28, completed on 2026-12-29. **Status:** approved by the owner on 2026-12-28, with the seven
recommendations of the mockup and an eighth: a source taken from the filled cells counts the rows filled just
under it. **Mockup:** `mockups/trame-pivot-tables.html`.

## 1. The choice: store the settings, work out the figures

The document holds the settings of a pivot table and no figure of it. Each device works out the figures from
its own cells. A chart already works this way (`CHART-002`).

| Way | What goes wrong |
|---|---|
| Write the figures into cells | every device would write them after each edit of the source. Two devices would write at once, and the history would grow with each keystroke |
| One device writes them for all | nobody writes when that device is offline, and the others read old figures |
| **Store the settings alone** | each device pays the pass over the source, measured in section 4 |

Two devices with the same document then show the same figures, on three conditions:

1. **The labels sort by a fixed order** (section 2.2), never by the language of the reader. A formula can read a figure by its
   place, so an order that changes with the reader would change the result.
2. **The sums are exact.** A plain sum of floating numbers depends on its order. The table takes the sum that
   `SUM` takes, rounded once from the exact total (`TRAME-199`). So it answers as a `SUMIF` over the same rows.
3. **The months are numbers in the engine.** Their names are words of the screen, in the language of the reader.

## 2. What the document holds: schema step 21

One family per sheet, `pivots_{sheet}`: a map from a minted id to one map per pivot table. Each setting has its
own key, so two users who change two settings at once both keep their change.

| Key | Holds | When it is absent |
|---|---|---|
| `source` | the range, a `FollowingRange` that names its sheet | the pivot table asks for a range |
| `grows` | that the rows filled just under the range count too (section 2.1) | the range is fixed |
| `corner` | its first cell, named by its lines, as the corner of a chart | the first cell of the sheet |
| `fields/{column uid}/{part}` | the area, rows or columns, the rank in it and the order | the column is in neither area |
| `values/{minted id}` | the column uid, the figure, the share and the rank | no value |
| `filters/{column uid}/{label}` | a label left out, by its kind and its folded text (section 2.2) | the label is kept |
| `totals` | whether the totals show | they show |

* **A column stands once among the rows and the columns**, by the key itself. If two users put `Region` in two
  areas at once, one of the two writes wins on every device.
* **`part` is the whole value, the year, the quarter, the month or the day.** One column of dates can so give
  two levels, the year then the month.
* **A value has an id of its own**, since one column can give a sum and an average.
* **A filter names what is left out.** A new category of the source then shows, as in Excel.
* **A column is named by its uid.** A renamed header or a moved column keeps its settings. A deleted column
  leaves its field out, and an undo brings both back.

An absent family holds no pivot table, so the migration from 20 stamps the version and rewrites nothing. A
build of version 20 would show an empty sheet and export it so. The version therefore rises, and that build
refuses the workbook. The relay learns nothing new: the settings travel in the sealed deltas.

### 2.1 A source that grows

A range taken from the filled cells carries `grows`. A range typed by hand does not, and stays what was typed.

**The rows added under the range are worked out, not stored.** From the last row of the range, each next row
counts while it holds a filled cell in a column of the source. The first empty row ends the walk. Every device
walks the same cells, so every device counts the same rows. A keystroke writes nothing more than its cell.

**A total ends the walk too.** A `SUM` typed right under a list is the most common habit there is, and it would
double every figure in silence. A row is a total when a formula in one of its cells reads two rows or more of
the source above it, and nothing of its own row. The walk looks at the columns of the source and at what the
formula reads, never at its value.

| The formula in the row 14, under `B2:B13` | The row |
|---|---|
| `=SUM(B2:B13)`, `=SUBTOTAL(9,B2:B13)`, `=B2+B3` | a total: the walk ends |
| `=SUM(B:B)` in another column, a whole column that spans the row 14 with no bound | a total |
| `=B14*C14` | data: it reads its own row alone |
| `=D13+B14`, a running balance | data: it reads its own row |
| `=B14/SUM(B:B)`, a share | data: it reads its own row |

The range is also taken without its total, when the filled cells around the user end with one.

* **A filled cell is a stored one.** A figure of a pivot table does not count, else a table placed right under
  its source would count itself.
* **A gap keeps the rows past it.** A user can insert an empty row, or empty one, among the added rows. The
  walk would then stop there and lose the rest without a word. So a local edit that shortens the walk writes
  the range down to the last row still filled, in the same step of the history. Such an edit is rare.
* **Two users at once.** One makes that gap while the other fills a row at the end. The range then reaches the
  old end, and the walk goes on from there.
* **A total typed as a plain figure counts as a row**, since nothing tells it from data. The panel shows the
  range with its added rows, so the user can see it. A fixed range answers it.
* **A wholly empty row inside the range** is no row of the source. It makes no "(empty)" group.

### 2.2 Which labels are one, and their order

**Two labels are one when a formula says so.** The engine answers `="north"="North"` with `TRUE`, and
`=1="1"` with `FALSE`. The pivot table follows it, so a `SUMIF` over the same column finds the same groups.

| In the source | Groups |
|---|---|
| `North`, `north` | one, spelled as its first row in the source |
| the number 1, the text `1` | two, numbers before texts |
| `North`, `North` with a space at the end | two. A space counts, as in the duplicate rows |
| `E`, `É` | two, side by side |
| 0.3, and 0.1 + 0.2 | one: numbers compare on 15 digits, as Excel shows them |
| an empty cell, a formula that gives an empty text | one, "(empty)" |

A filter names a label by its kind and its folded text. A label spelled anew in capitals stays left out.

**The order is numbers, texts, false, true, then "(empty)".** Two texts compare in three passes, each one only
when the pass before finds them equal:

1. the letters, with their accents and their capitals taken off, and `œ` read as `oe`, `æ` as `ae`, `ß` as `ss`;
2. the accents: `E` before `É`, `cote` before `côté`;
3. the folded text itself.

The table of accents is the one of Unicode, which the first download already holds for the addresses of links.
The order of the sheet's own sort is left as it is: it puts `É` after `Z` today. A story of its own can give it
these passes.

### 2.3 What a formula reads in a title

A title shows in the language of the reader, and a formula must read one value on every device. So a formula
reads the English words, "Total" or "Sum of Amount". It reads a month as its number, and "(empty)" as an empty
cell. The labels of the source are read as they are.

## 3. Where the figures live

**A layer of worked out cells.** The engine gains a second source of values, beside the stored cells: a map
from a position to a value, which each pivot table fills. A read of a cell asks the stored cell, then that
layer. Formulas, charts, the search, the copy, the CSV, the PDF and the status bar all read through it.

The story `Dynamic arrays and spill` needs the same layer (`TRAME-060`, `TRAME-206`, `TRAME-207`). It is built
once, and the spill comes later as its second writer.

| Case | What happens |
|---|---|
| a filled cell or a merged block stands where the table must go | the table shows an error in its corner and names the cell. It writes over nothing, and returns when the cell is free |
| two pivot tables meet | the one with the smaller id stays, and the other one is blocked |
| a user types on a figure | the write is refused, and the message names the source |
| a peer on another device typed there first | the write lands, and the table is blocked by it, on every device |
| a column the table uses reads the table, directly or through a formula | an error of circular reference in the corner (section 3.1) |
| a row is inserted above the table | the corner follows its line |
| a row is inserted inside the table | the cells beside it move, and the table fills its place again |
| a cell of the table holds a style | the style stays on that position. The header, the subtotals and the total have a look of their own under it |
| the source holds a text among its numbers | it is left out, and the panel names the first such cell |
| the source holds an error | the figures that read it show that error, and so does the total, as in Excel |
| the source holds an empty label | its rows go under "(empty)" |
| rows of the source are hidden or filtered | they count, as in Excel |

### 3.1 A pivot table in the graph of the formulas

A pivot table is a node of the graph, beside the formulas.

* **What it reads.** The columns it uses, from the first row of the source to the end of the sheet. A row typed
  under a growing source reaches it so. It never reads a column of the source it does not use. A column can
  then show each amount as a share of a figure of the table, with no loop.
* **What reads it.** A formula with a cell or a range over the place of the table, on any sheet. When a pass
  ends, the cells whose figure changed run their readers again. So do the cells it left or took.
* **The order.** The place of a table is known only once it is worked out. For the order, a table can stand on
  any cell right of its corner and below it. A formula that reads such a cell runs after the table. Of two
  tables on one sheet, the smaller id goes first, since it stays where the two meet.
* **A loop that is only possible.** A table left of its own source, on one sheet, reads cells it could reach.
  The tables of such a group are settled together. They start with no figure and run in the order of their
  ids, until a run changes nothing. One run more than there are tables is the most.
* **A true loop.** After that, each table is checked over the place it really takes. A table on a loop shows
  the circular error in its corner and takes that cell alone. So does one that still changes after the last
  run. The others then settle again without it.

The result depends on the document alone, never on the order of the edits. A property test holds it: the
figures after a list of edits are those of a workbook opened on the last one.

### 3.2 A pass in progress never leaves the application

The export, the PDF, the copy, the print and the picture of a chart first run every pending pass to its end, in
one go. They also run the formulas that read it. The pass is a state with one step, so its end is a loop of
that step and no second way to compute. The worst case of section 4 costs a tenth of a second, once. The screen
alone shows the old figures for the few frames of a pass.

### 3.3 The place of a figure

**A formula that reads a figure reads a position.** The figure can move when a category appears. Excel answers
with `GETPIVOTDATA`, which names the figure. That function is proposed for V1.

## 4. The cost

A scratch program in wasm ran the whole pass: three label columns and one number, read from a hash map of cells.
It ran in Node, on a cloud machine busy with a build, so the figures are an order of size.

| Rows of the source | Groups in the first label | Whole pass |
|---|---|---|
| 1 000 | 10 | 0.3 ms |
| 10 000 | 20 | 2 ms |
| 10 000 | 1 000 | 6 ms |
| 50 000 | 50 | 15 ms |
| 100 000 | 100 | 46 ms |
| 100 000 | 5 000 | 91 ms |

A keystroke has 5 ms on the Logic thread (`ambre-spec-budgets.md`). So the pass runs whole on a small source,
and in slices of 4 ms past it. The keystroke shows at once, and the table follows within a few frames. The old
figures stay on the screen meanwhile. A formula that reads them runs again when the pass ends.

* **Rejected for now: the update of one group alone.** It keeps the group of every row in memory. It is worth
  that memory only if the slices prove too slow on a phone, which nobody has measured.
* **A ceiling on the result.** A user can put a column of 50 000 names under Columns. The table then stops at a
  ceiling, and the panel says how many columns it would need. The spec sets the figure after a measure.

## 5. The files

| File | Import | Export |
|---|---|---|
| Excel | the settings of each pivot table Ambre can hold. The range comes from the cache definition | the definition, a cache marked to refresh at the opening, and the figures as cells |
| OpenDocument | the same, from the data pilot tables | the same |
| CSV, PDF | -- | the figures |

A pivot table that uses a computed field, a group of numbers or an outside source lands as plain figures, the
ones the file shows. The report names it as approximated. Today every pivot table lands so.

## 6. What to build, in order

1. The pass alone, with no document: a table in, a table out. Property tests hold it against a naive sum.
2. The layer of worked out cells, with the blocked and circular cases, then the reads of section 3.
3. Schema step 21, the commands, the undo, and a convergence test of two peers.
4. The panel, one form with its `State`, its `Msg` and its `update`.
5. The files.

The pass lives in `ambre-trame`, under `logic/pivot/`. A crate of its own, as the charts have, would serve one
application alone. Main has room for it: the ceiling went up with the pivot tables in mind (`ambre-roadmap.md`).

**Not in the MVP:** lines that fold, slicers, computed fields, `GETPIVOTDATA`, and the list of the rows behind a
figure. A fold must live in the document when it comes. Two users with two folds would else read two results
from one formula.
