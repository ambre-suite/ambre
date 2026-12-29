# Pivot tables of Trame: the design

**Date:** 2026-12-28. **Status:** a proposal for the owner. No code and no spec follows it yet.
**Mockup:** `mockups/trame-pivot-tables.html`, with the seven questions for the owner.

## 1. The choice: store the settings, work out the figures

The document holds the settings of a pivot table and no figure of it. Each device works out the figures from
its own cells. A chart already works this way (`CHART-002`).

| Way | What goes wrong |
|---|---|
| Write the figures into cells | every device would write them after each edit of the source. Two devices would write at once, and the history would grow with each keystroke |
| One device writes them for all | nobody writes when that device is offline, and the others read old figures |
| **Store the settings alone** | each device pays the pass over the source, measured in section 4 |

Two devices with the same document then show the same figures, on three conditions:

1. **The labels sort by a fixed order**, never by the language of the reader. A formula can read a figure by its
   place, so an order that changes with the reader would change the result.
2. **The numbers add up in the order of the rows.** A sum of floating numbers depends on its order. A change
   sums its group again from the start, and never subtracts the old value.
3. **The months are numbers in the engine.** Their names are words of the screen, in the language of the reader.

## 2. What the document holds: schema step 21

One family per sheet, `pivots_{sheet}`: a map from a minted id to one map per pivot table. Each setting has its
own key, so two users who change two settings at once both keep their change.

| Key | Holds | When it is absent |
|---|---|---|
| `source` | the range, a `FollowingRange` that names its sheet | the pivot table asks for a range |
| `corner` | its first cell, named by its lines, as the corner of a chart | the first cell of the sheet |
| `fields/{column uid}/{part}` | the area, rows or columns, the rank in it and the order | the column is in neither area |
| `values/{minted id}` | the column uid, the figure, the share and the rank | no value |
| `filters/{column uid}/{value}` | a value left out | the value is kept |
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
| the source reads the table itself, directly or through a formula | an error of circular reference in the corner |
| a row is inserted above the table | the corner follows its line |
| a row is inserted inside the table | the cells beside it move, and the table fills its place again |
| a cell of the table holds a style | the style stays on that position. The header, the subtotals and the total have a look of their own under it |
| the source holds a text among its numbers | it is left out, and the panel names the first such cell |
| the source holds an error | the figures that read it show that error, and so does the total, as in Excel |
| the source holds an empty label | its rows go under "(empty)" |
| rows of the source are hidden or filtered | they count, as in Excel |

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
