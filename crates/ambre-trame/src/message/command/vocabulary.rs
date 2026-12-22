//! The command vocabulary of Trame and its parameter types.

use super::super::*;
use super::interop::{FreezeIntent, MergeLines, PageSetupPatch, TrameInterop};
use super::names::{DefinedName, SheetName};
use ambre_core::id::{CondFormat, FilterView, Sheet, Thread};
use ambre_core::id::{Id, User};
use ambre_core::index::{Len, Pos};
use ambre_core::{Authored, Instant, Rank, ThreadState, Validated};

// -----------------------------------------------------------------------------
// Trame (spreadsheet) -- commands (UI -> Logic)
// -----------------------------------------------------------------------------

/// The family of the tokens the UI knows an open cell-edit session by,
/// echoed in every event about it (`trame-cell-editing`). The view mints the
/// tokens, one per session, so an event about a closed session matches no
/// open editor.
pub enum EditSession {}

impl ambre_bus::token::TokenKind for EditSession {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("EditSessionId");
}

/// Shape of a Trame selection band (`trame-selection`), the bus-side mirror of
/// `ambre_trame`'s `SelKind`. `Cells` is the ordinary rectangle; `Cols`/`Rows`
/// are whole-axis bands the Logic thread resolves to the used range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectionKind {
    #[default]
    Cells,
    Cols,
    Rows,
}

/// Commands sent from the UI Thread to the Trame logic for an open document.
#[derive(Clone)]
pub enum TrameCommand {
    /// Request cell data for a viewport region.
    ///
    /// The UI Thread computes the visible range (plus padding) from its scroll
    /// position and grid dimensions; the Logic thread replies with a
    /// [`TrameEvent::ViewportData`](super::super::TrameEvent::ViewportData) covering
    /// `[row_start..=row_end] x [col_start..=col_end]`.
    ///
    /// `version` is a monotonic counter: the UI Thread drops any response
    /// whose version is older than the last accepted one.
    ScrollViewport {
        version: ambre_core::Seq<ambre_bus::ViewportVersion>,
        row_start: Pos<Row>,
        row_end: Pos<Row>,
        col_start: Pos<Col>,
        col_end: Pos<Col>,
    },

    /// Move the active cell to `(row, col)` and report the whole selection
    /// (`trame-selection`). The report holds the live rectangle's corners,
    /// every committed disjoint rectangle in `extra`, and the band shape in
    /// `kind`.
    ///
    /// Formatting ([`SetCellStyle`](TrameCommand::SetCellStyle)) targets whatever
    /// selection the Logic thread tracks, so the UI Thread must keep it informed
    /// when the cursor moves. The Logic thread replies with the active cell's
    /// resolved style ([`TrameEvent::StyleApplied`](super::super::TrameEvent::StyleApplied))
    /// so the formatting toolbar tracks the selection.
    ///
    /// The Logic thread normalizes the two corners into the live rectangle, and
    /// resolves a `Cols`/`Rows` band to the materialized used range across its
    /// axis. The parameterless structural intents (`MergeSelection`,
    /// `DeleteSelectedRows`, ...) then act on every reported rectangle. The
    /// selection is local view state -- never persisted, never synced
    /// (`trame-selection`).
    SetActiveCell {
        /// The active cell's row. The active cell is the anchor of the live
        /// rectangle, and it stays put while the user extends the range.
        row: Pos<Row>,
        /// The active cell's column.
        col: Pos<Col>,
        /// The row of the live rectangle's far corner, the one an extension
        /// moves.
        corner_row: Pos<Row>,
        /// The column of the live rectangle's far corner.
        corner_col: Pos<Col>,
        /// Committed disjoint rectangles (Ctrl+click), each normalized. The live
        /// rectangle (`active..=corner`) is not here; the full selection is these
        /// plus that rectangle.
        extra: Vec<CellRect>,
        /// Band shape: `Cells`, `Cols` or `Rows`. A `Cols`/`Rows` band carries no
        /// extent across its axis; the Logic thread resolves it to the used range.
        kind: SelectionKind,
    },

    /// Set the plaintext content of cell `(row, col)`.
    ///
    /// Emitted when the UI commits an edit session on the transparent textarea
    /// pipe. The Logic thread stores the text in the document CRDT (the source
    /// of truth); an empty `text` clears the cell. The UI updates its own cache
    /// optimistically, so no echo event is required.
    SetCellText {
        row: Pos<Row>,
        col: Pos<Col>,
        text: String,
    },

    /// Open edit session `session` on cell `(row, col)`. The Logic thread
    /// resolves the position once, to the sheet and the two lines under it, and
    /// writes nothing. A later commit reaches that cell wherever a peer moved it.
    /// A new session replaces the previous one.
    BeginCellEdit {
        session: ambre_bus::token::Token<EditSession>,
        row: Pos<Row>,
        col: Pos<Col>,
    },

    /// Commit session `session` with `text`, written to the cell it opened on.
    /// A session the Logic thread no longer holds writes nothing: its cell is
    /// gone, and [`EditTargetGone`](super::super::TrameEvent::EditTargetGone) said so.
    /// Opens the undo group [`CommitEdit`](TrameCommand::CommitEdit) seals.
    CommitCellEdit {
        session: ambre_bus::token::Token<EditSession>,
        text: String,
    },

    /// Close session `session` with no write: an Escape, or a fill that writes
    /// the selection instead. A no-op for a session the Logic thread no longer
    /// holds.
    EndCellEdit {
        session: ambre_bus::token::Token<EditSession>,
    },

    /// Set the plaintext content of many cells in one shot, as `(row, col, text)`
    /// triples. Emitted for a multi-cell fill (Ctrl+Enter) or a clear over a
    /// range (Delete on a selection). The Logic thread applies every write inside
    /// a single `UndoManager` group, so the whole batch is one undo item. A
    /// stream of `SetCellText` differs: each write is its own item. An empty
    /// `text` clears that cell.
    SetCellsBatch { cells: Vec<(CellPos, String)> },

    /// Close the undo group opened by the cell edit, on cell exit (`trame-cell-editing`,
    /// `trame-undo`). An interactive edit can mutate the `LoroDoc` more than once: the cell
    /// write, plus derived side-effects such as a filtered-column recompute. Loro records one
    /// `UndoManager` item per commit. The Logic thread groups every mutation of the edit into a
    /// single undo item, and seals that group when this command arrives. The whole cell edit is
    /// then exactly one undo step (1 cell edit = 1 undo item).
    ///
    /// Emitted by the UI right after the committing [`SetCellText`](TrameCommand::SetCellText)
    /// when leaving the inline editor; produces no CRDT delta of its own. A no-op if no edit
    /// group is open.
    CommitEdit,

    /// Apply a sparse formatting [`StylePatch`] to every cell of the tracked
    /// selection (`trame-cell-styles`). The Logic thread resolves the geometry from
    /// the selection it keeps via [`SetActiveCell`](TrameCommand::SetActiveCell),
    /// the same parameterless-geometry contract as the structural intents. It
    /// merges the patch into each cell's stored style. The result is persisted in
    /// the per-sheet style containers, a synchronised CRDT mutation, hence
    /// undoable. It reformats display text for any number-format change. It replies
    /// with a [`TrameEvent::StyleApplied`](super::super::TrameEvent::StyleApplied)
    /// carrying the active cell's resulting style, plus a [`DataReset`] so the UI
    /// re-fetches the restyled viewport.
    ///
    /// [`DataReset`]: super::super::TrameEvent::DataReset
    SetCellStyle { patch: StylePatch },

    /// Set the link of the active cell to `link`, or take it off with `None`
    /// (`trame-cell-links`). A merged block's master carries it. The cell
    /// keeps its text: the link lives in its own map. A cell with no text
    /// shows the address. One undo item. It replies with a
    /// [`TrameEvent::StyleApplied`](super::super::TrameEvent::StyleApplied)
    /// that carries the new link.
    SetCellLink { link: Option<ambre_core::LinkUrl> },

    /// Insert a blank row at grid position `at`, shifting existing rows at
    /// `>= at` down by one. One `LoroMovableList` op; cells keyed by stable id
    /// pairs follow their row automatically (`trame-rows-and-columns`).
    /// A row inserted within a range formula is naturally included; references
    /// are never rewritten (`trame-formula-engine`). A no-op past the
    /// materialized used range (virtual rows are already blank).
    InsertRow { at: Pos<Row> },

    /// Delete the row at grid position `at`, shifting rows at `> at` up by one.
    /// Its cells/formatting are dropped and any formula referencing the now
    /// removed row id resolves to `#REF!` (`trame-formula-engine`). A no-op in
    /// virtual space.
    DeleteRow { at: Pos<Row> },

    /// Insert a blank column at grid position `at`, shifting existing columns at
    /// `>= at` right by one. Column analogue of [`InsertRow`](TrameCommand::InsertRow).
    InsertColumn { at: Pos<Col> },

    /// Delete the column at grid position `at`, shifting columns at `> at` left
    /// by one. Column analogue of [`DeleteRow`](TrameCommand::DeleteRow).
    DeleteColumn { at: Pos<Col> },

    /// Move the row at grid position `from` to grid position `to` (Excel-style
    /// drag reorder), shifting the rows in between to fill the gap. Realized as a
    /// single `LoroMovableList::mov` on `rows_{sheet}`. Cells keyed by the
    /// move-invariant `(row_uid, col_uid)` pair travel with their row, and no
    /// reference is rewritten. Every `A1` resolves to its row's new position
    /// (`trame-formula-engine`, the same guarantee as sort). Concurrent moves
    /// converge by LWW on the list order. A no-op if `from == to` or either index
    /// is outside the materialized used range.
    MoveRow { from: Pos<Row>, to: Pos<Row> },

    /// Move the column at grid position `from` to grid position `to`. Column
    /// analogue of [`MoveRow`](TrameCommand::MoveRow): a single `mov` on
    /// `cols_{sheet}`.
    MoveColumn { from: Pos<Col>, to: Pos<Col> },

    /// Merge the rectangle `rect` into a single cell, its top-left corner
    /// becoming the master (`trame-cell-merges`).
    /// Rejected locally with [`TrameEvent::MergeRejected`] if any covered cell
    /// (other than the master) is non-empty -- Excel/Sheets behavior. Stored in
    /// the per-sheet `merges_{sheet}` LWW map keyed by stable id pairs, so the
    /// merge follows its cells across structural ops.
    MergeCells { rect: CellRect },

    /// Split the merge whose rectangle contains grid cell `(row, col)`, restoring
    /// the covered cells. Any value masked by the merge (a concurrent-edit
    /// conflict, `trame-cell-merges`) reappears. A no-op if `(row, col)` is not
    /// inside a merge.
    UnmergeCells { row: Pos<Row>, col: Pos<Col> },

    /// Set the width (document px) of column `col` on `sheet_id` (`trame-resize`,
    /// `trame-engine`). The Logic thread writes the value into the per-sheet
    /// `col_widths_{sheet}` LWW map keyed by the column's stable `Uid`, clamped to
    /// a minimum. It then replies with a [`DataReset`], so the UI re-fetches the
    /// viewport (whose [`ViewportData`] now carries the new per-column widths). A
    /// synchronised CRDT mutation, hence undoable; two peers resizing the same
    /// column converge by LWW, like any cell write.
    ///
    /// [`DataReset`]: super::super::TrameEvent::DataReset
    /// [`ViewportData`]: super::super::TrameEvent::ViewportData
    ResizeCol {
        version: ambre_core::Seq<ambre_bus::ViewportVersion>,
        sheet_id: Id<Sheet>,
        col: Pos<Col>,
        width: ambre_core::Px<ambre_core::Doc>,
    },
    /// Set the height (document px, before the zoom) of row `row` on `sheet_id`. Row analogue of
    /// [`ResizeCol`](TrameCommand::ResizeCol): writes `row_heights_{sheet}`.
    ResizeRow {
        version: ambre_core::Seq<ambre_bus::ViewportVersion>,
        sheet_id: Id<Sheet>,
        row: Pos<Row>,
        height: ambre_core::Px<ambre_core::Doc>,
    },

    // -- Parameterless structural intents (grid context menu,
    // `trame-context-menu`).
    // These carry no geometry: the Logic thread resolves them against the active
    // cell / selection rectangle it tracks (kept current by `SetActiveCell`).
    // They map one-to-one to a registry `StaticKey<Commands>`, so the DOM context menu, the
    // toolbar and the keyboard can all trigger them through the same dispatch.
    /// Insert a blank row just above the active cell's row.
    InsertRowAbove,
    /// Insert a blank row just below the active cell's row.
    InsertRowBelow,
    /// Insert a blank column just left of the active cell's column.
    InsertColLeft,
    /// Insert a blank column just right of the active cell's column.
    InsertColRight,
    /// Delete every row spanned by the current selection (descending order, so
    /// earlier positions stay valid). The rows share one commit: one undo step
    /// and one delta.
    DeleteSelectedRows,
    /// Delete every column spanned by the current selection (descending order).
    DeleteSelectedCols,
    /// Merge the current selection rectangle (equivalent to
    /// [`MergeCells`](TrameCommand::MergeCells) over
    /// `selection.bounds()`). Rejected with [`TrameEvent::MergeRejected`] on a
    /// single-cell selection or a non-empty covered cell.
    MergeSelection,
    /// Merge each row, or each column, of the current selection rectangle
    /// into a block of its own, in one commit (`TRAME-318`). Rejected with
    /// [`TrameEvent::MergeRejected`] on a non-empty covered cell; a line of
    /// one cell is no merge.
    MergeSelectionLines { lines: MergeLines },
    /// Unmerge the merge containing the active cell (equivalent to
    /// [`UnmergeCells`](TrameCommand::UnmergeCells) at the active cell). A no-op outside a merge.
    UnmergeActive,
    /// Sort the current selection rectangle ascending on its first column
    /// (equivalent to [`SortRange`] over `selection.bounds()` with `sort_col = 0`,
    /// `header = HeaderRow::Absent`). The Logic thread resolves the geometry and the
    /// active sheet itself. Replies with [`TrameEvent::SortComplete`].
    ///
    /// [`SortRange`]: TrameCommand::SortRange
    /// [`TrameEvent::SortComplete`]: super::super::TrameEvent::SortComplete
    SortSelectionAsc,
    /// Sort the current selection rectangle descending on its first column
    /// (see [`SortSelectionAsc`](TrameCommand::SortSelectionAsc)).
    SortSelectionDesc,
    /// Sort the whole sheet (its materialized used range) ascending on the active
    /// cell's column -- the "sort by column" affordance for a whole-column
    /// selection (`trame-sort`). Equivalent to [`SortRange`] over the full
    /// used range with `sort_col` resolved to the active column. The Logic thread
    /// resolves the geometry and the active sheet itself. Replies with
    /// [`TrameEvent::SortComplete`].
    ///
    /// [`SortRange`]: TrameCommand::SortRange
    /// [`TrameEvent::SortComplete`]: super::super::TrameEvent::SortComplete
    SortSheetAsc,
    /// Sort the whole sheet descending on the active cell's column
    /// (see [`SortSheetAsc`](TrameCommand::SortSheetAsc)).
    SortSheetDesc,
    /// Multi-column sort of the current selection rectangle (`trame-sort`, the "Sort
    /// range..." dialog). Parameterless sibling of
    /// [`SortRangeMulti`](TrameCommand::SortRangeMulti). The Logic thread resolves the
    /// range and the active sheet from the tracked selection, then sorts the rows
    /// lexicographically by `sort_keys`. Priority decreases along that list, and each `col`
    /// is an index within the selection (`0` = the selection's left column). Replies with
    /// [`TrameEvent::SortComplete`](super::super::TrameEvent::SortComplete).
    SortSelectionMulti {
        sort_keys: Vec<SortKey>,
        header: HeaderRow,
    },

    /// Request the distinct visible values of the active cell's column, for the
    /// shared filter popover's "by values" checkbox list (`trame-shared-filter`).
    /// The Logic thread resolves the column and active sheet itself, evaluates every
    /// non-hidden materialized row through the formula cache, and replies with
    /// [`TrameEvent::ColumnValues`](super::super::TrameEvent::ColumnValues)
    /// (deduplicated, sorted). A read-only query: no CRDT delta.
    RequestActiveColumnValues,
    /// Request the aggregates (Sum / Average / Count / Min / Max) of the tracked selection,
    /// for the status bar (`trame-status-bar`). The selection can exceed the viewport, so
    /// only the Logic thread (which holds every cell) can compute them. Parameterless: the
    /// Logic thread resolves the active sheet and the tracked selection rectangle, the same
    /// convention as the sort / filter / [`RequestActiveColumnValues`] siblings. The spec
    /// sketch passed `sheet_id`/`range`, but this codebase resolves geometry Logic-side.
    ///
    /// Replies with [`TrameEvent::SelectionStats`](super::super::TrameEvent::SelectionStats). A
    /// read-only query: no CRDT delta. The UI sends it only on a multi-cell selection; a
    /// lone cell shows no aggregates.
    ///
    /// [`RequestActiveColumnValues`]: TrameCommand::RequestActiveColumnValues
    RequestSelectionStats,
    /// Resolve the range a parameterless sort would order (`trame-sort`), so the
    /// sort dialog offers exactly its columns (`TRAME-UI-101`). A band selection
    /// carries no extent across its other axis, and only the Logic thread knows
    /// the used range. Replies with
    /// [`TrameEvent::SortRange`](super::super::TrameEvent::SortRange). A read-only query:
    /// no CRDT delta.
    RequestSortRange,
    /// Resolve the used range of the active sheet, for Fit to window of the
    /// grid (`CHROME-278`). Only the Logic thread knows the used range. Replies
    /// with [`TrameEvent::UsedRange`](super::super::TrameEvent::UsedRange). A
    /// read-only query: no CRDT delta.
    RequestUsedRange,
    /// Every non-empty cell of grid column `col`, all rows, for a column
    /// auto-fit (`TRAME-UI-128`). The canvas caches the loaded window only. A
    /// column is measured whole or not resized. Replies with
    /// [`TrameEvent::ColumnContent`](super::super::TrameEvent::ColumnContent). A
    /// read-only query: no CRDT delta.
    RequestColumnContent { col: Pos<Col> },
    /// Build the clipboard payload for the tracked selection (`trame-clipboard`). The
    /// parameterless-geometry sibling of copy. The Logic thread is the only holder of
    /// document data, so it serializes the selected cells (never culled to a viewport) into
    /// a [`ClipboardPayload`]. It replies with
    /// [`TrameEvent::Clipboard`](super::super::TrameEvent::Clipboard). Non-mutating.
    CopyRange,
    /// Apply a shared filter to the active cell's column (`trame-shared-filter`).
    /// The parameterless-geometry sibling of [`ApplyFilter`]: the Logic thread
    /// resolves `sheet_id`/`col` from the tracked active cell, so the UI only
    /// supplies the user's chosen [`FilterKind`]. Replies with
    /// [`TrameEvent::FilterApplied`](super::super::TrameEvent::FilterApplied).
    ///
    /// [`ApplyFilter`]: TrameCommand::ApplyFilter
    ApplyFilterToActiveColumn { kind: FilterKind },
    /// Clear the shared filter on the active sheet (`trame-shared-filter`). The
    /// parameterless sibling of [`ClearFilter`]: the Logic thread resolves the
    /// active sheet itself. Replies with
    /// [`TrameEvent::FilterCleared`](super::super::TrameEvent::FilterCleared).
    ///
    /// [`ClearFilter`]: TrameCommand::ClearFilter
    ClearActiveFilter,

    /// Paste a clipboard [`ClipboardPayload`] with its top-left landing on `(target_row,
    /// target_col)` (`trame-clipboard`). The Logic thread is the only holder of document
    /// data, so the paste happens here, relative-formula reindexing and style application
    /// included. Every pasted cell lands at `(target_row + dr, target_col + dc)`, a
    /// formula's relative references shift by `(target_row - src_row, target_col -
    /// src_col)`, and the carried [`CellStyle`] (plus bold/italic) is written verbatim. The
    /// whole paste is a single undo group. Replies with a [`DataReset`] so the UI
    /// re-fetches the pasted region; a paste blocked by a protected range (Post-MVP)
    /// replies [`TrameEvent::PasteRejected`](super::super::TrameEvent::PasteRejected).
    ///
    /// [`DataReset`]: super::super::TrameEvent::DataReset
    PasteRange {
        target_row: Pos<Row>,
        target_col: Pos<Col>,
        payload: ClipboardPayload,
    },

    /// Paste plain tab-separated `text` at the tracked active cell (`trame-clipboard`). The
    /// parameterless-geometry sibling of [`PasteRange`](TrameCommand::PasteRange). The
    /// Logic thread resolves the target from the active cell it keeps via
    /// [`SetActiveCell`](TrameCommand::SetActiveCell). A toolbar/menu Paste button reads
    /// the OS clipboard asynchronously and has no view state, so it pastes without knowing
    /// the cursor. Each field becomes a literal cell (no relative-formula reindexing, the
    /// source is external). Replies with a [`DataReset`](super::super::TrameEvent::DataReset).
    PasteText { text: String },

    /// Paste a typed [`ClipboardPayload`] at the tracked active cell (`trame-clipboard`).
    /// The parameterless-geometry sibling of [`PasteRange`](TrameCommand::PasteRange). The
    /// Logic thread resolves the target from the active cell it keeps. The toolbar/menu
    /// Paste button reads the OS clipboard asynchronously via the Clipboard API and has no
    /// view state. It gets the same styled, formula-reindexed paste as a native Ctrl+V. The
    /// reindex offset is `active - payload.src`.
    PasteClipboardAtActive { payload: ClipboardPayload },

    /// Autofill the `src` rectangle into `dest` (`trame-autofill`). `dest` contains `src`
    /// and extends it along a single axis (the fill handle locks to one direction); the
    /// cells of `dest \ src` are the fill region.
    ///
    /// The Logic thread reads the source cells from its document model. Per fill line, it
    /// either extrapolates a numeric arithmetic [`Series`](FillMode::Series) or
    /// tiles/[`Copy`](FillMode::Copy)s the source values. A copied formula's relative
    /// references are reindexed by its tile offset (`formula::shift`, as in
    /// [`PasteRange`](TrameCommand::PasteRange)), and each source cell's style is carried.
    ///
    /// The whole fill is a single undo group. With [`FillMode::Auto`] the thread picks
    /// Series when a line's source values form an arithmetic numeric progression, Copy
    /// otherwise. Replies with a [`DataReset`](super::super::TrameEvent::DataReset). A no-op when
    /// `dest == src`.
    FillRange {
        sheet_id: Id<Sheet>,
        src: CellRect,
        dest: CellRect,
        mode: FillMode,
    },

    /// Find the next cell whose displayed value matches `query`, starting from the tracked
    /// active cell and wrapping around the active sheet (`trame-find-replace`). Read-only:
    /// the Logic thread scans the materialized extent, comparing each cell's *displayed*
    /// value (formula results included). The scan reads only the case and the extent of
    /// `options`: it is case-folded unless [`CaseMatch::Sensitive`](super::super::CaseMatch), by
    /// exact equality for [`MatchExtent::WholeCell`](super::super::MatchExtent), else by substring.
    /// Produces a [`FindResult`](crate::message::TrameEvent::FindResult) with every match on the
    /// sheet plus the index of the one to focus; no CRDT delta is emitted. The UI moves the
    /// active cell onto the focused match, so a repeated `FindNext` advances. `None` is the
    /// emptied field: the reply carries no match, which clears the highlight (`FIND-005`).
    FindNext {
        query: Option<ambre_bus::app::find::FindQuery<super::super::FindOptions>>,
    },

    /// Replace every match of `query` with `replacement` across the active sheet (or all
    /// sheets for [`SheetScope::All`](super::super::SheetScope)) in a single undo group
    /// (`trame-find-replace`). Matching tests the *displayed* value, by the case and the
    /// extent of `options`, but the rewrite edits the *raw* cell text. Cells whose raw text
    /// is a formula (`=...`) are skipped unless the scope is
    /// [`SearchScope::Formulas`](super::super::SearchScope). Replies with
    /// [`ReplaceDone`](crate::message::TrameEvent::ReplaceDone) and a
    /// [`DataReset`](crate::message::TrameEvent::DataReset) so the UI re-fetches. `None` replaces
    /// nothing.
    ReplaceAll {
        query: Option<ambre_bus::app::find::FindQuery<super::super::FindOptions>>,
        replacement: String,
    },

    /// Replace the single match at the tracked active cell, then advance to the next match
    /// (`trame-find-replace`). If the active cell matches `query` it is rewritten in one
    /// undo group, under the same raw-text rules as
    /// [`ReplaceAll`](TrameCommand::ReplaceAll), the scope gating included. The sheet
    /// scope is not read. Whether or not it matched, the reply carries a fresh
    /// [`FindResult`](crate::message::TrameEvent::FindResult), so the UI moves to and highlights the
    /// following match. Replies with [`ReplaceDone`](crate::message::TrameEvent::ReplaceDone) (`0`
    /// or `1`). `None` replaces nothing.
    ReplaceOne {
        query: Option<ambre_bus::app::find::FindQuery<super::super::FindOptions>>,
        replacement: String,
    },

    /// Undo the last local edit (`trame-undo`). Backed by Loro's `UndoManager`. It replays
    /// the inverse of this session's most recent commit as fresh CRDT ops (1 `TrameCommand`
    /// == 1 commit == 1 undo item). The inverse ops broadcast to peers like any other edit,
    /// so undo converges. A no-op when the undo stack is empty.
    Undo,

    /// Redo the edit most recently undone by [`Undo`](TrameCommand::Undo). A no-op
    /// when the redo stack is empty (it is cleared by any new local edit).
    Redo,

    /// Define (or redefine) a workbook named range.
    ///
    /// `name` is the case-sensitive name used in formulas (`=SUM(TOTAL)`);
    /// `reference` is its target written in A1 syntax, optionally sheet-qualified
    /// (`A1`, `A1:B10`, `Sheet2!A1:B10`). Stored in the shared `named_ranges`
    /// CRDT map (LWW) and resolved positionally against the current grid each
    /// recomputation (`trame-named-ranges`). A reference that
    /// fails to parse leaves any formula using the name as `#PARSE!`.
    DefineName {
        name: Validated<DefinedName>,
        reference: String,
    },

    /// Remove a named range. Formulas referencing the now-undefined name
    /// re-evaluate to a parse error on the next recomputation. A no-op if the
    /// name does not exist.
    DeleteName { name: Validated<DefinedName> },

    /// Switch the sheet the UI is looking at to `sheet_id`. The Logic thread rebuilds its
    /// active-sheet derived caches (index, merges, formatting, formula engine). It then
    /// replies with a [`DataReset`], so the UI re-fetches the new sheet's viewport
    /// (`trame-sheets`). A no-op if the id is unknown.
    ///
    /// [`DataReset`]: super::super::TrameEvent::DataReset
    ActivateSheet { sheet_id: Id<Sheet> },

    /// Add a new sheet named `name`. Mints a peer-scoped stable `sheet_id`
    /// (`{peer:016x}_{counter:08x}`), so concurrent creates on two peers never collide. The
    /// new sheet is registered in `sheets` and appended to `sheet_order`, and the reply is
    /// a refreshed [`SheetList`](super::super::TrameEvent::SheetList) (`trame-sheets`). Cells are
    /// created lazily on first write.
    CreateSheet { name: SheetName },

    /// Rename `sheet_id`'s display label (LWW on the name field). The stable id
    /// is untouched, so same-name references keep resolving; cross-sheet formula
    /// text bound to the old display name is the known MVP gap (`trame-sheets`).
    RenameSheet {
        sheet_id: Id<Sheet>,
        name: SheetName,
    },

    /// Set the workbook's locale, one register of `meta` (`LOCALE-001`). No
    /// stored value moves with it (`LOCALE-009`), and every peer's view
    /// reformats (`LOCALE-008`). An edit, so a viewer's is dropped
    /// (`LOCALE-007`).
    SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale,
    },

    /// Change the page setup of a sheet, the active one when `sheet_id` is
    /// `None` (`TRAME-IO-022`). One undo item. A patch that leaves no
    /// printable area on the paper is refused and writes nothing
    /// (`TRAME-IO-085`).
    SetPageSetup {
        sheet_id: Option<Id<Sheet>>,
        patch: PageSetupPatch,
    },

    /// Freeze or unfreeze the leading rows or columns of the active sheet,
    /// resolved against the active cell the Logic thread tracks
    /// (`TRAME-UI-029`). The frozen pane is stored in the document, so every
    /// collaborator sees it. One undo item.
    Freeze(FreezeIntent),

    /// The reader's own locale and convention, which the device holds
    /// (`LOCALE-015`). Local view state: nothing is written (`LOCALE-017`).
    SetReaderLocale {
        reader: ambre_client_core::ReaderLocale,
    },

    /// Move `sheet_id` to position `to_index` in the tab strip (one
    /// `LoroMovableList` move op). Pure presentation: never touches a reference
    /// (`trame-sheets`). A no-op if the id is unknown or already at that position.
    MoveSheet {
        sheet_id: Id<Sheet>,
        to_index: Pos<TabStrip>,
    },

    /// Sort the rows of the rectangle `rect` by the values in its column
    /// `sort_col`, counted from its left edge
    /// (`trame-sort`, single-column sort). Whole rows are reordered, so cells outside
    /// `rect`'s columns move with their row -- matching Google Sheets "sort range".
    /// A header row (`HeaderRow::Present`) stays pinned in place.
    ///
    /// Realized as `LoroMovableList` move ops on `rows_{sheet_id}`. Cells keyed by stable
    /// id pairs follow their row, so no cell key is rewritten and references are preserved
    /// (`trame-formula-engine`). LWW on the row list resolves concurrent sorts
    /// deterministically. A no-op when the range is empty/virtual. Replies with
    /// [`TrameEvent::SortComplete`].
    ///
    /// [`TrameEvent::SortComplete`]: super::super::TrameEvent::SortComplete
    SortRange {
        sheet_id: Id<Sheet>,
        rect: CellRect,
        /// Column to sort on, as an index within the range (`0` = its left column).
        sort_col: Len<Col>,
        order: SortOrder,
        /// A first range row that is a header is not sorted.
        header: HeaderRow,
    },

    /// Delete `sheet_id` and its per-sheet containers (`trame-sheets`). Rejected
    /// locally with [`TrameEvent::Error`](super::super::TrameEvent::Error) if it is the last
    /// remaining sheet (a workbook always keeps >= 1). If the active sheet is
    /// deleted, the active sheet falls back to a neighbour. Cross-sheet formulas
    /// targeting the gone id resolve to `#REF!`.
    DeleteSheet { sheet_id: Id<Sheet> },

    /// Hide or show `sheet_id`'s tab (`trame-sheets`). A hide writes its key
    /// in `hidden_sheets` and a show deletes it. A hide of the last shown
    /// sheet is refused with [`TrameEvent::Error`](super::super::TrameEvent::Error)
    /// (`TRAME-345`). A hide of the active sheet leaves the reader on a shown
    /// one (`TRAME-346`), and a show opens the sheet (`TRAME-347`). A no-op if
    /// the id is unknown or already in that state.
    SetSheetVisibility {
        sheet_id: Id<Sheet>,
        visibility: crate::message::SheetVisibility,
    },

    /// Apply a shared filter to column `col` of `sheet_id` (`trame-shared-filter`). The
    /// filter is stored in the document CRDT (`filters_{sheet}` + `filter_hidden_{sheet}`),
    /// so every collaborator sees the same hidden rows.
    ///
    /// The Logic thread evaluates the column through the formula cache. It writes the
    /// failing rows' stable ids into `filter_hidden_{sheet}`, keyed by `row_uid`, so the
    /// hidden set follows the data across a sort or insert. The resulting delta is
    /// broadcast.
    ///
    /// Rows hidden by a filter are excluded from the viewport (flagged
    /// [`DisplayCell::is_filtered`](super::super::DisplayCell::is_filtered)) but stay in
    /// calculations (`=SUM` still totals them). A filter is a plain CRDT mutation, hence
    /// undoable. Replies with
    /// [`TrameEvent::FilterApplied`](super::super::TrameEvent::FilterApplied). A no-op for a
    /// non-active sheet or a virtual (never-materialized) column.
    ApplyFilter {
        sheet_id: Id<Sheet>,
        /// Grid column the filter is applied to (0-based).
        col: Pos<Col>,
        kind: FilterKind,
    },

    /// Clear the shared filter on `sheet_id`: removes every `filter_hidden_{sheet}`
    /// entry and the stored `filters_{sheet}` definition, then broadcasts the
    /// delta (`trame-shared-filter`). Replies with
    /// [`TrameEvent::FilterCleared`](super::super::TrameEvent::FilterCleared). A no-op
    /// when no filter is active.
    ClearFilter { sheet_id: Id<Sheet> },

    /// The shared import and export shape (`INTEROP-001`), answered by one
    /// [`TrameEvent::Interop`](super::super::TrameEvent::Interop). All conversion
    /// happens in the Logic thread (Zero-Knowledge): the bytes never leave the
    /// client. An import is one undo group and rides with a
    /// [`DataReset`](super::super::TrameEvent::DataReset). An export is read-only: no
    /// CRDT delta.
    Interop(TrameInterop),

    // -------------------------------------------------------------------------
    // Deferred feature surface (Phase 2+)
    //
    // The variants below complete the `TrameCommand` surface mandated by `trame-engine`
    // ("all feature variants are in the enums"). They are part of the typed data plane
    // now, so the UI Thread and the Logic dispatcher compile against a stable command
    // vocabulary. Their Logic-thread handlers are no-op stubs until the corresponding
    // phase lands. Personal filter views and multi-column sort land in Phase 2,
    // conditional formatting and validation in Phase 2/3, range protection Post-MVP.
    // -------------------------------------------------------------------------
    //
    /// Save a filter view of `sheet_id` into the workbook
    /// (`trame-shared-filter`): a document write, one undo item, which every
    /// member sees. `criterion` is the column and the condition; `None`
    /// saves what the sheet shows now: the open view, else the shared
    /// filter. Replies with
    /// [`TrameEvent::FilterViewSaved`](super::super::TrameEvent::FilterViewSaved).
    SaveFilterView {
        name: String,
        sheet_id: Id<Sheet>,
        criterion: Option<ViewCriterion>,
    },

    /// Open a saved filter view for this user alone (`trame-shared-filter`).
    /// Its hidden rows are tested against the document now. Local, no
    /// delta, no undo item. A no-op if `view_id` is unknown.
    ActivateFilterView { view_id: Id<FilterView> },

    /// Open a filter view of `sheet_id` that is never saved, for this user
    /// alone (`trame-shared-filter`). A member who cannot write filters
    /// this way. Local, no delta; leaving it forgets it.
    OpenTemporaryView {
        sheet_id: Id<Sheet>,
        criterion: ViewCriterion,
    },

    /// Leave the filter view open on `sheet_id`, saved or temporary: the
    /// shared filter shows again (`trame-shared-filter`). Local, no delta.
    LeaveFilterView { sheet_id: Id<Sheet> },

    /// Rename a saved filter view (`trame-shared-filter`): a document
    /// write, one undo item. A no-op if unknown.
    RenameFilterView {
        view_id: Id<FilterView>,
        name: String,
    },

    /// Delete a saved filter view from the workbook (`trame-shared-filter`):
    /// a document write, one undo item. A member who has it open leaves
    /// it. A no-op if unknown.
    DeleteFilterView { view_id: Id<FilterView> },

    /// Ask for the data rules over the tracked selection: the validation
    /// and the conditional formats of `scope`. Answered with
    /// [`TrameEvent::DataRules`](super::super::TrameEvent::DataRules). A
    /// read-only query.
    RequestDataRules { scope: RuleScope },

    /// Ask for the values the list rule over the active cell offers.
    /// Answered with [`TrameEvent::CellList`](super::super::TrameEvent::CellList),
    /// empty when no list rule covers the cell. A read-only query.
    RequestCellList,

    /// Ask for the personal filter views of `sheet_id`, answered with
    /// [`TrameEvent::FilterViews`](super::super::TrameEvent::FilterViews).
    /// A read-only query.
    RequestFilterViews { sheet_id: Id<Sheet> },

    /// Sort the rows of a range by several keys in decreasing priority
    /// (`trame-sort`, multi-column sort). Like
    /// [`SortRange`](TrameCommand::SortRange) but with a lexicographic
    /// comparison over `sort_keys`. Realized as `LoroMovableList` move ops on
    /// `rows_{sheet}`; references follow the data (`trame-formula-engine`).
    SortRangeMulti {
        sheet_id: Id<Sheet>,
        rect: CellRect,
        /// Decreasing priority: `[primary, secondary, ...]`. Each `col` is an
        /// index within the range (`0` = its left column).
        sort_keys: Vec<SortKey>,
        header: HeaderRow,
    },

    /// Add a conditional-formatting rule to `sheet_id` over `range`
    /// (`trame-cell-styles`). Stored in `cond_formats_{sheet}`
    /// (LoroList), evaluated per-cell after each recompute into a
    /// `DisplayCell.style` override (never mutates `styles_{sheet}`). `priority`
    /// orders evaluation (smaller = higher); the first matching rule wins.
    /// Replies with
    /// [`TrameEvent::CondFormatsUpdated`](super::super::TrameEvent::CondFormatsUpdated).
    AddCondFormat {
        sheet_id: Id<Sheet>,
        range: CellRect,
        rule: CondFormatKind,
        style: CondStyle,
        priority: Rank<CondFormatPriority>,
    },

    /// Replace the rule identified by `id` on `sheet_id` (`trame-cell-styles`).
    /// A no-op if no
    /// rule with that id exists.
    UpdateCondFormat {
        sheet_id: Id<Sheet>,
        id: Id<CondFormat>,
        range: CellRect,
        rule: CondFormatKind,
        style: CondStyle,
        priority: Rank<CondFormatPriority>,
    },

    /// Remove the conditional-formatting rule `id` from `sheet_id`
    /// (`trame-cell-styles`). A no-op if it does not exist.
    RemoveCondFormat {
        sheet_id: Id<Sheet>,
        id: Id<CondFormat>,
    },

    /// Attach a data-validation rule to `range` of `sheet_id` (`trame-cell-editing`).
    /// Stored in `validations_{sheet}`, and checked before a local edit commits. `Reject`
    /// blocks the mutation, `Warn` lets it through with a warning, `Info` is a visual
    /// indicator only. Validations are an input aid, not a CRDT integrity barrier (a remote
    /// delta can still violate them).
    AddValidation {
        sheet_id: Id<Sheet>,
        range: CellRect,
        kind: ValidationKind,
        on_invalid: ValidationOnInvalid,
        message: String,
    },

    /// Set the validation of the tracked selection from the panel's form
    /// (`TRAME-FEAT-124`). The Logic thread reads its texts in the reader's
    /// locale, and refuses a field it cannot read. Otherwise it acts as
    /// [`AddValidation`](TrameCommand::AddValidation) over the selection.
    WriteValidation { form: ValidationForm },

    /// Remove the validation rule covering `range` on `sheet_id`
    /// (`trame-cell-editing`). A no-op
    /// if none is attached there.
    RemoveValidation {
        sheet_id: Id<Sheet>,
        range: CellRect,
    },

    /// Protect `range` of `sheet_id` so only `allowed_user_ids` (plus the owner)
    /// may edit it (`trame-cell-editing`, Post-MVP). Soft
    /// client-side enforcement: an official client respects it, the Blind Relay
    /// cannot. Empty `allowed_user_ids` means owner-only. Identified by stable
    /// [`Id<User>`](Id), not `pub_key` (survives key rotation).
    SetProtection {
        sheet_id: Id<Sheet>,
        range: CellRect,
        allowed_user_ids: Vec<Id<User>>,
        description: String,
    },

    /// Remove the protection covering `range` on `sheet_id`
    /// (`trame-cell-editing`). A no-op if
    /// none is set there.
    RemoveProtection {
        sheet_id: Id<Sheet>,
        range: CellRect,
    },

    /// Open a thread on the active cell, seeded with a first reply holding
    /// `text` (`TRAME-FEAT-058`). The engine stamps the author from the
    /// session; `now` is the writer's clock, shown and never ordered by.
    AddComment {
        text: String,
        now: Instant<Authored>,
    },

    /// Append a reply holding `text` to `thread` of the active sheet, which
    /// reopens it (`TRAME-FEAT-061`).
    ReplyComment {
        thread: Id<Thread>,
        text: String,
        now: Instant<Authored>,
    },

    /// Resolve or reopen `thread` of the active sheet (`TRAME-FEAT-063`).
    SetCommentState {
        thread: Id<Thread>,
        state: ThreadState,
    },

    /// Remove `thread` of the active sheet with its replies
    /// (`TRAME-FEAT-064`).
    DeleteComment { thread: Id<Thread> },
}

/// The unit tests of the command module.
#[cfg(test)]
#[path = "vocabulary_tests.rs"]
mod tests;
