# AMBRE -- SECURITY AUDIT: THE WORKSPACE PRE-AUDIT OF THE INPUT SURFACES

> An addendum to [`security-preaudit-workspace-2026-11-30-consolidated.md`](security-preaudit-workspace-2026-11-30-consolidated.md),
> whose identifiers it continues from `W461`.

This addendum holds a third pass of the MVP Story "A security pre-audit of the workspace outside
the call path". Its scope is the section "Coverage left" of the consolidated report: the surfaces
that read foreign bytes or bytes a peer writes. It is an audit alone: it fixes nothing and ticks no
box.

Tree: `ccr-cd7c4606-wmq4hy` at `f95c5cb`, read on 2026-12-01. Nothing was built, run or modified.
Every finding comes from a read of the code, and none was executed. Where a step rests on code
this pass did not read, the entry says so. The author of this addendum read again the code of each
high and each medium finding.

The pass runs in seven steps, in the order of the brief. A finding that an earlier pass lists is
cited by its identifier in one line, and is not reported again.

## Summary

Counted on 2026-12-01, from the sections below.

| Step | High | Medium | Low | Info |
| :-- | :-- | :-- | :-- | :-- |
| 1. Prose | 0 | 2 | 0 | 1 |

## Step 1: Prose

**Read:** `ambre-prose/src/logic/clipboard/html_paste.rs` (whole, a test module),
`table_paste.rs` (43 to 220); `ambre-convert/src/engine/prose/html_read.rs` (by search, then 780 to
1040 and 1120 to 1170), `html_write.rs` (261 to 510), `md_write.rs` (60 to 520), `md_read.rs` and
`html_doc.rs` (by search); `ambre-convert/src/engine/html.rs` (by search);
`ambre-prose/src/logic/interop.rs` (720 to 870, by search elsewhere), `docfile.rs` (whole),
`conversion.rs` (170 to 230), `tables.rs` (317 to 352); `ambre-app/src/host/pipe.rs` (255 to 290).

### W461 -- medium -- A pasted HTML table of empty rows mints 64 cells for each four bytes

- **Where:** `crates/ambre-app/src/host/pipe.rs:272-275` (the HTML half, with no size bound);
  `crates/ambre-prose/src/logic/conversion.rs:182-204` (a foreign paste goes to the converter);
  `crates/ambre-convert/src/engine/prose/html_read.rs:337-341` (`COLUMNS_MAX`, `ROWSPAN_MAX`),
  `:793-796` (each `tr` opens a row, cells or not), `:969-1036` (`layout`);
  `crates/ambre-prose/src/logic/clipboard/table_paste.rs:175-217` (`place_table`);
  `crates/ambre-prose/src/logic/tables.rs:317-352` (`mint_table`, one row per row, no cap).
- **Rule:** no row found that bounds the rows of a pasted table.
- **Path:**
  1. A page of another origin handles `copy` and sets `text/html` to
     `<table><tr><td colspan=64 rowspan=0>x` followed by N copies of `<tr>`.
  2. The user pastes into a Prose document. The listener reads the HTML whole.
  3. `layout` covers every row below the first cell, 64 slots wide, so each empty row becomes 64
     slots. The width cap holds, and the row count has no cap.
  4. `place_table` calls `mint_table` with N rows and 64 columns. Each row mints one tree node per
     column on the Logic thread, then the commit reaches every member.
- **Premise:** a browser hands the `text/html` of another page to the paste event. That is the
  normal behaviour of a copy and a paste, and it is not verified here.
- **Not read:** the cost of `mint_row` and of `write_region` per cell; the size of the delta that
  the sync layer sends for one commit.
- **Impact:** 1 MB of HTML asks for about 16 million cells. The Logic thread stalls or runs out of
  memory. If the commit lands, the document grows for every member, and each open pays the cost.
- **Fix:** cap the rows of a pasted table, and the cells of one paste, before `mint_table`. Cap the
  bytes of the HTML half at the host.

### W462 -- medium -- The export walk of Prose recurses once per nested list item or cell

- **Where:** `crates/ambre-prose/src/logic/interop.rs:788-801` (`walk_children`), `:803`
  (`walk_block`), `:830-834` (a list item walks its children), `:839-856` (a cell walks its
  blocks); `crates/ambre-convert/src/engine/prose/md_write.rs:72-77` (`Indent::under`),
  `:167-230` (`item`, recursive).
- **Rule:** `PROSE-140` (`INV`, `verified`): "A walk of the block tree MUST hold a bounded depth of
  the call stack, whatever depth a peer gave the tree." Its tests hold the layout, the word count
  and the cell lookup. No test holds the export walk.
- **Path:**
  1. Mallory, a writer, sends signed deltas that nest D list items, each the child of the one
     before. A table nested in a cell D times takes the same path.
  2. An honest member exports the document to Markdown, HTML, Word or ODT.
  3. `walk_roots` takes one top-level block. `walk_block` and `walk_children` call each other once
     per level, on the Logic thread.
  4. For Markdown, `item` recurses again per level, and each level copies an indent one marker
     longer. The indents cost D squared bytes.
- **Not read:** the stack size of the Logic worker in the browser; the writers of Word and ODT,
  which take the same form.
- **Impact:** at a depth of some tens of thousands, the stack of the Logic worker overflows and
  the worker traps. The export of that document fails for every member, and the trap ends the work
  that the worker held.
- **Fix:** walk the tree with an explicit stack, as the layout does, or refuse past a nesting
  depth and report the loss. Add the export walk to the tests of `PROSE-140`.

### W463 -- info -- A plaintext `.ambre` file carries the whole history of the document

- **Where:** `crates/ambre-prose/src/logic/docfile.rs:14-27` (`ExportMode::Snapshot`);
  `specs/1-Foundations/ambre-spec-docfile.md:102`.
- **Fact:** the plaintext file holds the Loro snapshot, with its history. A user who mails the
  file also sends every text that a member deleted, and the PeerID of each change. The threat table
  of the spec says "every value of the document". A reader takes that for the current values.
- **Fix:** state in the spec and in the save dialog that the file holds the history. Offer a
  shallow snapshot for a file that leaves the device.

### Checked and found sound

- **HTML export:** each text and attribute value is escaped and each control character dropped
  (`html_write.rs:488-502`). A link is written only when its scheme opens (`:333-337`). A picture is a
  `data:` address of a type the writer names (`:271-277`).
- **Markdown export:** each syntax character of a text is escaped (`md_write.rs:454-466`), a line
  that opens a block is escaped (`:470-479`), and a link target cannot end its destination
  (`:437-450`). A link that could run code is written as its text (`:358-364`).
- **HTML paste:** the tree has a nesting cap of 128 (`engine/html.rs:42`). A `script`, a `style`, a
  handler and a hidden element leave only their text. A pasted link passes the scheme list
  (`html_read.rs:1126-1131`).
- **Imported links:** a Markdown or HTML import stores any target, and the click and the print
  check the scheme before they open it (`ambre-prose/src/input.rs:487`, `logic/print.rs:231`).
- **Markdown import:** list nesting is capped at 16 (`md_read.rs:34`); raw HTML and pictures are
  dropped and reported.
- **Native file:** `docfile.rs` reads the header through `read_ambre_plaintext_as` and imports
  through the snapshot path of the schema.
