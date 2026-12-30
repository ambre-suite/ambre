//! The event vocabulary of Trame and its display types.

use super::super::{
    CellPos, CellRect, CellThread, Col, DefinedName, EditSession, Formulas, MergeSpan, NameEntry,
    Row, SheetName,
};
use super::construct::TrameConstruct;
use super::refusal::TrameRefusal;
use super::stats::NumericStats;
use ambre_bus::token::Token;
use ambre_core::Cells;
use ambre_core::id::{FilterView, Id, Sheet, User};
use ambre_core::index::{Axis, Len, Pos};
use ambre_core::{Count, Doc, Px, RankKind, Rgb, Validated};

// -----------------------------------------------------------------------------
// Trame (spreadsheet) -- events (Logic -> UI)
// -----------------------------------------------------------------------------

/// The frozen pane of a sheet as a viewport answer carries it: the pane, and
/// the size of each frozen line before the window (`TRAME-UI-192`). A frozen
/// line inside the window takes its size from the window's own slices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrozenView {
    /// The frozen rows and columns.
    pub pane: super::super::FrozenPane,
    /// The height of each frozen row above the window's first row, from the
    /// first row on.
    pub row_heights: Vec<Px<Doc>>,
    /// The width of each frozen column left of the window's first column,
    /// from the first column on.
    pub col_widths: Vec<Px<Doc>>,
}

/// Display events emitted by the Trame logic to the UI Thread.
#[derive(Clone)]
pub enum TrameEvent {
    /// Cell content for a requested viewport region.
    ///
    /// `row_start` / `col_start` are the top-left corner of the batch; `cells`
    /// holds all non-empty cells within the requested range. The UI Thread
    /// merges this batch into its local cache. `version` echoes the originating
    /// [`TrameCommand::ScrollViewport`](super::super::TrameCommand::ScrollViewport)
    /// so stale responses can be dropped.
    ViewportData {
        version: ambre_core::Seq<ambre_bus::ViewportVersion>,
        row_start: Pos<Row>,
        col_start: Pos<Col>,
        cells: Vec<DisplayCell>,
        /// Per-column widths (document px, before the zoom) for the requested column window,
        /// `col_widths[i]` being the width of column `col_start + i`
        /// (`trame-resize`, `trame-engine`). A column never resized carries
        /// the uniform default, so the UI can feed the slice straight into the
        /// variable-metric `GridLayout`. Empty only on an out-of-range request.
        col_widths: Vec<Px<Doc>>,
        /// Per-row heights (document px, before the zoom) for the requested row window, aligned to
        /// `row_start` the same way [`col_widths`](Self::ViewportData::col_widths)
        /// is to `col_start`.
        row_heights: Vec<Px<Doc>>,
        /// The frozen pane of the active sheet and the sizes of its frozen
        /// lines (`TRAME-UI-029`). Every answer carries it, so a pane a peer
        /// changed reaches the view with the next window. `cells` also holds
        /// the frozen bands of the window, which a scroll never leaves.
        frozen: FrozenView,
        /// The column whose header draws the filter funnel: the one the open
        /// view tests, or else the one the shared filter tests. It travels
        /// with the rows that filter hides, so an undo, a peer, a sheet switch
        /// and a load move the two together (`TRAME-UI-251`).
        filtered: Option<Pos<Col>>,
    },

    /// The resolved formatting of the **active cell** after a
    /// [`SetCellStyle`](super::super::TrameCommand::SetCellStyle) or a
    /// [`SetActiveCell`](super::super::TrameCommand::SetActiveCell). It drives the whole
    /// formatting toolbar: bold/italic/underline toggles, font/size selects, colour
    /// swatches, align buttons, cell-format / border menus, wrap. Bold and italic ride
    /// alongside the [`CellStyle`]. They are part of the single style event, not a
    /// separate per-flag event (`trame-cell-styles`).
    ///
    /// [`CellStyle`]: super::super::CellStyle
    StyleApplied {
        style: super::super::CellStyle,
        bold: super::super::Weight,
        italic: super::super::Slant,
        /// Whether the active cell is part of a merge (a master or a covered
        /// cell), driving the toolbar's merge/unmerge toggle pressed state.
        merged: Merge,
        /// Whether the active cell's display value parses as a number. Lets the toolbar
        /// resolve [`CellHAlign::Auto`](super::super::CellHAlign::Auto) the same way the renderer does,
        /// numbers right and text left. The alignment control then reflects the de-facto
        /// alignment of an `Auto` cell.
        numeric: CellValueKind,
        /// The link the active cell stores, which the link field of the
        /// panel shows (`trame-cell-links`). Boxed: the event crosses the
        /// bus by move, and most cells store none.
        link: Option<Box<ambre_core::LinkUrl>>,
        /// Whether a list rule covers the active cell, so the grid draws its
        /// arrow (`TRAME-UI-246`).
        list: ListArrow,
    },

    /// The document's content was replaced wholesale (local snapshot restore at
    /// startup). The UI Thread re-requests the visible region: the initial
    /// viewport response predated the restore, so the cache must be refreshed.
    DataReset,

    /// The cells whose shown value a cell write or a remote batch changed, as
    /// one rectangle (`TRAME-284`). The UI Thread re-fetches the part of its
    /// window the rectangle covers, and nothing else (`TRAME-UI-184`).
    /// `version` is the last viewport request the Logic thread answered before
    /// the change (`TRAME-UI-005`). The answer to any later request already
    /// shows the change.
    CellsChanged {
        version: ambre_core::Seq<ambre_bus::ViewportVersion>,
        range: CellRect,
    },

    /// Ask the UI Thread to replace the rendered grid selection with the
    /// rectangle `rect`. Emitted when a
    /// command changes the area the user should see selected and the canvas
    /// cannot derive it locally. An unmerge is the case: the freed cells must
    /// stay selected, though the merge that defined the span is gone. A
    /// [`GoTo`](super::super::TrameCommand::GoTo) is the other. The view
    /// scrolls to the rectangle.
    /// The active cell collapses onto the top-left corner.
    SelectRange { rect: CellRect },

    /// The picture of a chart the user copies (`CHART-048`), as a PNG, or
    /// `None` beside the event that says why. The clipboard waits for it.
    Picture(
        ambre_bus::CopyTicket,
        Option<ambre_core::Payload<ambre_client_core::FileBytes>>,
    ),

    /// Every defined name of the workbook, in alphabetical order
    /// (`trame-named-ranges`). Sent whole when a name or its cells may have
    /// moved.
    Names(std::sync::Arc<[NameEntry]>),

    /// How many formulas use a name, the answer to
    /// [`CountNameUses`](super::super::TrameCommand::CountNameUses).
    NameUses {
        name: Validated<DefinedName>,
        formulas: Count<Formulas>,
    },

    /// What the active cell would show under a pattern, the answer to
    /// [`TryPattern`](super::super::TrameCommand::TryPattern).
    PatternTried(super::super::PatternTry),

    /// A local [`MergeSelection`](super::super::TrameCommand::MergeSelection) was refused
    /// because the covered cell `at` is non-empty (`trame-cell-merges`). The
    /// chrome words the refusal; no CRDT mutation was produced.
    MergeRejected { at: CellPos },

    /// Every comment thread of the active sheet, each with its cell or none
    /// (`trame-cell-comments`). It replaces whatever the view held: the
    /// marks and the panel show this answer and keep nothing of their own
    /// (`TRAME-UI-223`).
    SheetComments(Vec<CellThread>),

    /// The active cell of every live collaborator on the sheet the view shows.
    /// It replaces whatever the view held, so a peer who left is an absent
    /// entry (`PRESENCE-009`).
    RemoteCursors {
        cursors: Vec<super::super::RemoteCursor>,
    },

    /// A merge ended up covering a non-empty cell after a concurrent edit
    /// converged (`trame-cell-merges`). The covered value is masked (not
    /// destroyed) while the merge is active; it reappears on unmerge. Purely
    /// informational for the UI.
    MergeConflictDetected {
        master_row: Pos<Row>,
        master_col: Pos<Col>,
        covered_row: Pos<Row>,
        covered_col: Pos<Col>,
    },

    /// Availability of undo/redo after a local
    /// [`Undo`](super::super::TrameCommand::Undo) /
    /// [`Redo`](super::super::TrameCommand::Redo). Drives the enabled state of the
    /// chrome's Undo/Redo affordances. Reflects Loro's `UndoManager` stacks, whose
    /// scope is the current document session.
    UndoState {
        undo: ambre_core::Availability,
        redo: ambre_core::Availability,
    },

    /// The workbook's sheets, in tab-strip order.
    /// Emitted after any sheet-lifecycle command
    /// ([`CreateSheet`](super::super::TrameCommand::CreateSheet) /
    /// [`RenameSheet`](super::super::TrameCommand::RenameSheet) /
    /// [`MoveSheet`](super::super::TrameCommand::MoveSheet) /
    /// [`DeleteSheet`](super::super::TrameCommand::DeleteSheet) /
    /// [`SetSheetVisibility`](super::super::TrameCommand::SetSheetVisibility)) and on load, so
    /// the tab strip stays in sync (`trame-sheets`). `active`
    /// is the id of the sheet currently shown.
    SheetList {
        sheets: Vec<SheetTab>,
        /// The hidden sheets, in tab order, which the tab menu offers to
        /// show by their name (`TRAME-UI-215`).
        hidden: Vec<SheetTab>,
        active: Id<Sheet>,
        /// The page setup of the active sheet, which the print group of the
        /// context panel shows.
        page: super::super::PageSetup,
        /// The frozen pane of the active sheet, which the freeze control of
        /// the context panel shows.
        frozen: super::super::FrozenPane,
        /// The edit session that holds a cell, on whatever sheet. A view
        /// whose session is not this one sent its opening after the switch,
        /// so the session is of the sheet shown now (`TRAME-UI-361`).
        editing: Option<ambre_bus::Token<crate::EditSession>>,
    },

    /// The workbook's locale and the reader's half it is read under. Sent on
    /// load, on a set, on a peer's set and on a change of the reader's half.
    /// A view says so when the locale it shows is not the workbook's
    /// (`LOCALE-021`).
    LocaleState {
        document: ambre_client_core::DocumentLocale,
        reader: ambre_client_core::ReaderLocale,
    },

    /// A command was rejected for a reason the user should see (for example deleting the
    /// last remaining sheet). Purely informational; no CRDT mutation occurred. The
    /// chrome makes the words from the refusal (`BUS-046`).
    Error { refusal: TrameRefusal },

    /// A peer moved the lines of the sheet on screen. The event goes ahead of
    /// every other one about the change. The view carries what it holds along,
    /// then answers [`Shows`](super::super::TrameCommand::Shows) with `to`
    /// (`TRAME-UI-282`). `from` is the layout the runs start from: a view on
    /// another one missed an event, and drops its cells.
    LinesMoved {
        from: ambre_core::Seq<super::LineLayout>,
        to: ambre_core::Seq<super::LineLayout>,
        rows: super::LineMoves<Row>,
        cols: super::LineMoves<Col>,
    },

    /// A peer deleted the sheet, row or column edit `session` writes to. The
    /// Logic thread dropped the session, so its commit writes nothing, and the
    /// user is told. `text` is the text of a commit that met no cell: the view
    /// opens the editor on it again (`TRAME-UI-176`).
    EditTargetGone {
        session: Token<EditSession>,
        text: Option<String>,
    },

    /// Edit `session` opened on a text its cell no longer holds: the grid had
    /// not heard of a change. The cell holds `text`. The Logic thread refuses
    /// the commit of this session, so the view opens a new one on `text`
    /// (`TRAME-UI-252`).
    EditSeedStale {
        session: Token<EditSession>,
        text: String,
    },

    /// At least one record in the workbook could not be decoded and lost its formatting
    /// (`SCHEMA-003`). A fact rather than a count. The same unreadable register is met
    /// again on every later reseed. Any number reported here would be an artefact of how
    /// often the grid was rebuilt.
    UndecodableRecords,

    /// A local sort finished
    /// reordering the rows (`trame-sort`). The accompanying
    /// [`DataReset`](Self::DataReset) prompts the UI to re-fetch the viewport with
    /// the new ordering. This event is the explicit completion signal, which
    /// clears a "sorting..." affordance. A no-op sort emits nothing.
    SortComplete,

    /// The range a parameterless sort would order, replying to
    /// [`RequestSortRange`](super::super::TrameCommand::RequestSortRange): `(r1,c1)`-`(r2,c2)`,
    /// inclusive, corners ordered. The sort dialog opens over it (`TRAME-UI-101`).
    SortRange {
        r1: Pos<Row>,
        c1: Pos<Col>,
        r2: Pos<Row>,
        c2: Pos<Col>,
    },

    /// The used range of the active sheet, replying to
    /// [`RequestUsedRange`](super::super::TrameCommand::RequestUsedRange). `None`
    /// while the sheet holds no line. Fit to window frames it (`CHROME-278`).
    UsedRange { range: Option<CellRect> },

    /// The last cell with content of the row or of the sheet, or the edge of
    /// the block, replying to
    /// [`RequestContentEnd`](super::super::TrameCommand::RequestContentEnd).
    /// The grid goes there while its cursor is still on `from`.
    ContentEnd {
        from: CellPos,
        mode: ambre_commands::SelectionMode,
        at: CellPos,
    },

    /// Every non-empty cell of grid column `col`, all rows, replying to
    /// [`RequestColumnContent`](super::super::TrameCommand::RequestColumnContent). The
    /// canvas measures them for an auto-fit (`TRAME-UI-128`).
    ColumnContent {
        col: Pos<Col>,
        cells: Vec<DisplayCell>,
    },

    /// A local
    /// [`ApplyFilterToActiveColumn`](super::super::TrameCommand::ApplyFilterToActiveColumn) finished
    /// recomputing the hidden rows (`trame-shared-filter`).
    /// `hidden_row_count` is how many rows the filter hides. The accompanying
    /// [`DataReset`](Self::DataReset) prompts the UI to re-fetch the viewport,
    /// where the hidden rows now carry [`DisplayCell::is_filtered`]. A no-op
    /// filter (non-active sheet / virtual column) emits nothing. `col` is the
    /// grid column the filter targets, so the UI can draw the funnel badge on its
    /// header (`trame-shared-filter`).
    FilterApplied {
        hidden_row_count: Len<Row>,
        col: Pos<Col>,
    },

    /// The distinct visible values of a column, replying to
    /// [`RequestActiveColumnValues`](super::super::TrameCommand::RequestActiveColumnValues).
    /// Feeds the shared filter popover's "by values" checkbox list
    /// (`trame-shared-filter`). `col` is the grid column the values belong to;
    /// `values` is the deduplicated, sorted display text of every non-hidden row.
    ColumnValues { col: Pos<Col>, values: Vec<String> },

    /// Selection aggregates for the status bar (`trame-status-bar`), replying to
    /// [`RequestSelectionStats`](super::super::TrameCommand::RequestSelectionStats). `count` is
    /// the number of non-empty cells in the selection. `numbers` totals its numeric
    /// cells, and is `None` when it holds none: the UI then shows no numeric
    /// aggregate.
    SelectionStats {
        count: Count<Cells>,
        numbers: Option<NumericStats>,
    },

    /// A local [`ClearActiveFilter`](super::super::TrameCommand::ClearActiveFilter) removed the
    /// active shared filter (`trame-shared-filter`). The accompanying
    /// [`DataReset`](Self::DataReset) prompts a viewport re-fetch with every row
    /// visible again. A no-op clear (no active filter) emits nothing.
    FilterCleared,

    /// The matches of a [`FindNext`](super::super::TrameCommand::FindNext) on the active sheet
    /// (`trame-find-replace`). `matches` lists every matching cell as a `(row, col)` grid
    /// pair in scan order. `active` is the index within `matches` of the cell to focus
    /// (`None` when there is no match). Local view state: the UI highlights the set and
    /// scrolls the focused cell into view; it is never synced. An empty `matches` means
    /// "not found".
    FindResult {
        matches: Vec<CellPos>,
        active: Option<Pos<ambre_bus::app::find::Match>>,
    },

    /// A [`ReplaceAll`](super::super::TrameCommand::ReplaceAll) finished, having
    /// rewritten `replaced` cells (`trame-find-replace`). Paired with a
    /// [`DataReset`](Self::DataReset) that prompts the viewport re-fetch; the
    /// chrome surfaces the count as a toast.
    ReplaceDone {
        replaced: Len<ambre_bus::app::find::Match>,
    },

    /// A local [`PasteRange`](super::super::TrameCommand::PasteRange) was refused
    /// because the destination overlaps a protected range the current user may
    /// not edit (`trame-clipboard`, range protection is Post-MVP). No CRDT
    /// mutation occurred; the chrome words it as a toast.
    PasteRejected,

    /// The authoritative clipboard payload for a
    /// [`CopyRange`](super::super::TrameCommand::CopyRange) (`trame-clipboard`). Built
    /// Logic-side from the full document (no viewport limit); the UI stashes it in
    /// memory and mirrors it to the OS clipboard. Non-mutating, never synced.
    Clipboard(ambre_bus::CopyTicket, super::super::ClipboardPayload),

    // -------------------------------------------------------------------------
    // Deferred feature surface (Phase 2+)
    //
    // Completes the `TrameEvent` surface mandated by
    // `trame-engine` ("all feature variants are in the
    // enums"). Emitted once the matching command handlers land.
    // -------------------------------------------------------------------------
    /// A filter view was saved into the workbook
    /// ([`SaveFilterView`](super::super::TrameCommand::SaveFilterView),
    /// `trame-shared-filter`). `view_id` is its minted id.
    FilterViewSaved { view_id: Id<FilterView> },

    /// The data rules over the tracked selection, replying to
    /// [`RequestDataRules`](super::super::TrameCommand::RequestDataRules),
    /// and sent again after a rule changes (`TRAME-FEAT-093`).
    DataRules {
        /// The sheet the rules are of: the active one.
        sheet_id: Id<Sheet>,
        /// The live rectangle of the selection, which a new rule covers.
        selection: CellRect,
        /// The validation that rules the selection, if any.
        validation: Option<super::super::ValidationEntry>,
        /// The conditional formats of the scope asked, in the order they apply.
        cond_formats: Vec<super::super::CondFormatEntry>,
        protections: Box<super::super::SheetProtections>,
        /// Whether a list rule covers the active cell, whose arrow the grid
        /// then shows.
        list_arrow: ListArrow,
    },

    /// The objects that float over the active sheet (`trame-schema`), sent
    /// when one of them or a value one reads changed.
    Floating(Box<super::super::FloatingSheet>),

    /// What the view shows for the file at `address` now.
    MediaShown {
        address: ambre_core::Validated<ambre_core::ContentHash>,
        shown: super::super::PictureShown,
    },

    /// The pivot tables of the active sheet (`trame-pivot-tables`), sent when
    /// what the panel shows of one changed.
    Pivots(Box<super::super::PivotSheet>),

    /// The labels a filter of a pivot table offers, replying to
    /// [`RequestPivotLabels`](super::super::TrameCommand::RequestPivotLabels).
    PivotLabels(Box<super::super::PivotLabels>),

    /// The source a new pivot table starts from, replying to
    /// [`RequestPivotSource`](super::super::TrameCommand::RequestPivotSource).
    /// `None` when no cell around the user is filled.
    PivotProposed(Option<super::super::PivotSource>),

    /// What a tool of `trame-tidy` would do to the sheet, sent again when a
    /// cell it reads changed. `None` once the tool shows nothing.
    Tidy(Option<Box<super::super::TidyView>>),

    /// What a press on a tool of `trame-tidy` did.
    Tidied(super::super::Tidied),

    /// The values the list rule over the active cell offers, in its order,
    /// replying to [`RequestCellList`](super::super::TrameCommand::RequestCellList).
    CellList {
        row: Pos<Row>,
        col: Pos<Col>,
        values: Vec<String>,
        /// What the cell shows now, so the dropdown marks the value it holds.
        current: String,
    },

    /// The saved filter views of `sheet_id`, in the order of their ids, and
    /// the one this user has open, if any (`TRAME-FEAT-090`). Sent again when
    /// a member saves, renames or deletes one.
    FilterViews {
        sheet_id: Id<Sheet>,
        views: Vec<super::super::FilterViewEntry>,
        active: Option<Id<FilterView>>,
        /// The filter view open and never saved, if any.
        temporary: Option<super::super::ViewCriterion>,
    },

    /// The sheet's conditional-formatting rules changed
    /// ([`AddCondFormat`](super::super::TrameCommand::AddCondFormat) /
    /// [`UpdateCondFormat`](super::super::TrameCommand::UpdateCondFormat) /
    /// [`RemoveCondFormat`](super::super::TrameCommand::RemoveCondFormat),
    /// `trame-cell-styles`).
    /// The accompanying [`DataReset`](Self::DataReset) prompts a viewport
    /// re-fetch with the new style overrides applied.
    CondFormatsUpdated {
        version: ambre_core::Seq<ambre_bus::ViewportVersion>,
    },

    /// A local edit was rejected by a [`ValidationOnInvalid::Reject`] rule
    /// (`trame-cell-editing`). No CRDT delta was produced; the
    /// chrome surfaces `message`. `version` echoes the originating edit.
    ///
    /// [`ValidationOnInvalid::Reject`]: super::super::ValidationOnInvalid::Reject
    ValidationError {
        version: ambre_core::Seq<ambre_bus::ViewportVersion>,
        row: Pos<Row>,
        col: Pos<Col>,
        message: String,
    },

    /// A local edit passed through despite failing a
    /// [`ValidationOnInvalid::Warn`] or a [`ValidationOnInvalid::Info`] rule
    /// (`trame-cell-editing`). The mutation was
    /// applied; the chrome surfaces `message` as a non-blocking warning.
    ///
    /// [`ValidationOnInvalid::Warn`]: super::super::ValidationOnInvalid::Warn
    /// [`ValidationOnInvalid::Info`]: super::super::ValidationOnInvalid::Info
    ValidationWarning {
        /// Whether the rule warns, or only informs (`TRAME-FEAT-101`).
        tone: crate::message::ValidationTone,
        version: ambre_core::Seq<ambre_bus::ViewportVersion>,
        row: Pos<Row>,
        col: Pos<Col>,
        message: String,
    },

    /// A local edit was blocked by a range protection the current user may not
    /// edit (`trame-cell-editing`). No CRDT delta was
    /// produced for it; the chrome surfaces `description`.
    ProtectionDenied {
        version: ambre_core::Seq<ambre_bus::ViewportVersion>,
        row: Pos<Row>,
        col: Pos<Col>,
        /// The protected range that refused.
        range: CellRect,
        /// The cells of a batch the protections left as they were, where the
        /// batch wrote its others. Zero for a write refused whole.
        left: ambre_core::Count<Cells>,
        /// Who protected the range, `None` while the relay lists no such member.
        author: Option<ambre_core::Validated<ambre_core::DisplayName>>,
        description: String,
    },

    /// The shared answer of an import or an export (`INTEROP-001`). A
    /// finished import rides with a [`DataReset`](Self::DataReset) and a
    /// [`SheetList`](Self::SheetList) that names the target sheet active. Its
    /// report counts the rows and the columns written, and what was left out.
    /// A finished export carries the file for the UI thread to download.
    Interop(ambre_bus::interop::InteropAnswer<TrameConstruct>),

    /// A remote delta edited a protected range its author was not allowed to
    /// (`trame-cell-editing`). The delta IS applied (CRDT convergence is
    /// mandatory) but the UI is warned. `from_user_id` is the offending author's
    /// stable
    /// [`Id<User>`](Id).
    ProtectionViolationWarning {
        row: Pos<Row>,
        col: Pos<Col>,
        /// The protected range the write reached.
        range: CellRect,
        from_user_id: Id<User>,
        description: String,
    },
}

/// The evaluation order of conditional-formatting rules: the smaller rank
/// is evaluated first, negative ranks first, and the first rule that matches
/// wins (`trame-cell-styles`). It orders rules and counts nothing.
pub enum CondFormatPriority {}

impl RankKind for CondFormatPriority {
    type Repr = i64;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("CondFormatPriority");
}

/// A place in the sheet tab strip, 0-based from the left. It orders the
/// tabs and names no sheet.
#[derive(PartialEq, Eq)]
pub enum TabStrip {}

impl Axis for TabStrip {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SheetTab");
}

/// One tab of the sheet strip: the sheet's id and its display name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SheetTab {
    pub id: Id<Sheet>,
    pub name: SheetName,
}

/// Whether the tab strip shows a sheet (`trame-sheets`). A hidden sheet
/// keeps its cells, and its formulas keep reading (`TRAME-344`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SheetVisibility {
    /// The strip shows the sheet's tab.
    Shown,
    /// The strip leaves the sheet's tab out.
    Hidden,
}

/// A single cell ready for display.
///
/// Flat, data-oriented. The UI Thread stores these in a
/// `HashMap<CellPos, DisplayCell>`; missing entries
/// are blank (white background, no text), so only non-empty cells are sent.
/// `Debug` prints the length of `text` and `raw` alone, so a log carries
/// none of the cell's content.
#[derive(Clone)]
pub struct DisplayCell {
    pub row: Pos<Row>,
    pub col: Pos<Col>,
    /// Display text (formula result or raw string).
    pub text: String,
    /// Raw cell text as stored in the CRDT (for example `=SUM(A1:B1)` for a formula).
    /// Used to seed the in-cell editor so editing a formula shows the formula,
    /// not its computed result. Equals `text` for plain cells.
    pub raw: String,
    /// Bold run applied to this cell (pinned to the cell, not the selection).
    pub bold: super::super::Weight,
    /// Italic run applied to this cell.
    pub italic: super::super::Slant,
    /// Underline run applied to this cell (`trame-cell-styles`).
    pub underline: super::super::Underline,
    /// Strikethrough run applied to this cell.
    pub strikethrough: super::super::Strikethrough,
    /// Horizontal text alignment.
    pub h_align: super::super::CellHAlign,
    /// The cell's computed value is a number, before any format renders it.
    /// `CellHAlign::Auto` aligns such a cell right. The Logic thread decides it
    /// once, and the toolbar reads the same test (`TRAME-UI-093`, `TRAME-186`).
    /// The formatted `text` of a currency or a fraction no longer parses as one.
    pub numeric: CellValueKind,
    /// What the cell shows when its room cannot hold its text.
    pub overwide: Overwide,
    /// Vertical text alignment.
    pub v_align: super::super::CellVAlign,
    /// Whether a line wider than the cell overflows, wraps or is clipped.
    pub wrap: super::super::Wrapping,
    /// Text colour, packed `0xRRGGBB` (`None` = theme default).
    pub fg: Option<Rgb>,
    /// Fill colour, packed `0xRRGGBB` (`None` = transparent).
    pub bg: Option<Rgb>,
    /// What the cell stands on when it holds no fill of its own.
    pub ground: super::super::CellGround,
    /// The bar a conditional format draws behind the text (`TRAME-432`).
    pub bar: Option<CellBar>,
    /// Font family (`None` = grid default).
    pub font: Option<ambre_core::FontFamily>,
    /// Font size (`None` = grid default).
    pub size: Option<ambre_core::FontSize>,
    /// Per-edge border (style + colour each); `None` edges are undrawn.
    pub borders: super::super::Borders,
    /// Part of a merged range (`trame-cell-merges`). `true` for both
    /// the master cell and the cells it covers; the UI distinguishes them via
    /// [`merge_span`](DisplayCell::merge_span).
    pub is_merged: Merge,
    /// `Some(span)` on the master (top-left) cell of a merge, giving how many
    /// rows and columns it spans. `None` on a covered cell (rendered
    /// blank, swallowed by the master) and on any non-merged cell.
    pub merge_span: Option<MergeSpan>,
    /// The cell's row is hidden by the active shared filter
    /// (`trame-shared-filter`). The UI Thread collapses such
    /// rows; the value is still present, and the aggregates such as `=SUM` still
    /// count it.
    pub is_filtered: RowFilter,
    /// The link the cell stores, apart from its text (`trame-cell-links`).
    /// `None` on a covered cell and on a cell with no stored link. A peer
    /// wrote it, so the view checks it before the host opens it.
    pub link: Option<ambre_core::LinkUrl>,
}

/// A blank cell, aligned as a sheet cell with no stored style
/// (`TRAME-326`).
impl Default for DisplayCell {
    fn default() -> Self {
        Self {
            row: Default::default(),
            col: Default::default(),
            text: Default::default(),
            ground: Default::default(),
            raw: Default::default(),
            bold: Default::default(),
            italic: Default::default(),
            underline: Default::default(),
            strikethrough: Default::default(),
            h_align: super::super::CellHAlign::Auto,
            numeric: Default::default(),
            overwide: Default::default(),
            v_align: super::super::CellVAlign::Bottom,
            wrap: Default::default(),
            fg: Default::default(),
            bg: Default::default(),
            bar: Default::default(),
            font: Default::default(),
            size: Default::default(),
            borders: Default::default(),
            is_merged: Default::default(),
            merge_span: Default::default(),
            is_filtered: Default::default(),
            link: Default::default(),
        }
    }
}

/// A bar behind the text of a cell, between two fractions of its width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellBar {
    pub from: ambre_core::Bounded<ambre_core::UnitFraction>,
    pub to: ambre_core::Bounded<ambre_core::UnitFraction>,
    pub color: Rgb,
}

/// What a cell shows when its room cannot hold its text on one line. The Logic
/// thread decides it, since the formatted text alone no longer says whether
/// the cell holds a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Overwide {
    /// A text, a boolean, an error, or a number in the `Text` format. It
    /// spills, wraps or is cut, as its wrapping asks.
    #[default]
    Cut,
    /// The number loses decimals until it fits, then shows marks: a number in
    /// `General` (`TRAME-UI-267`).
    Round,
    /// The room fills with marks: a number in any other format
    /// (`TRAME-UI-266`).
    Marks,
}

impl std::fmt::Debug for DisplayCell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisplayCell")
            .field("row", &self.row)
            .field("col", &self.col)
            .field("text", &ambre_core::RedactedChars::of(&self.text))
            .field("raw", &ambre_core::RedactedChars::of(&self.raw))
            .field("bold", &self.bold)
            .field("italic", &self.italic)
            .field("underline", &self.underline)
            .field("strikethrough", &self.strikethrough)
            .field("h_align", &self.h_align)
            .field("numeric", &self.numeric)
            .field("overwide", &self.overwide)
            .field("v_align", &self.v_align)
            .field("wrap", &self.wrap)
            .field("fg", &self.fg)
            .field("bg", &self.bg)
            .field("bar", &self.bar)
            .field("font", &self.font)
            .field("size", &self.size)
            .field("borders", &self.borders)
            .field("is_merged", &self.is_merged)
            .field("merge_span", &self.merge_span)
            .field("is_filtered", &self.is_filtered)
            // A `LinkUrl` prints its length alone.
            .field("link", &self.link)
            .finish()
    }
}

ambre_core::define_flag! {
    /// Whether a cell is part of a merged range (`trame-cell-merges`): the
    /// master cell or a cell it covers.
    pub enum Merge {
        /// A cell of its own.
        Single,
        /// The master of a merge, or a cell it covers.
        Merged,
    }

    /// Whether the active shared filter hides a cell's row
    /// (`trame-shared-filter`).
    pub enum RowFilter {
        /// The row is drawn.
        Shown,
        /// The row is collapsed; its values still count in an aggregate.
        Filtered,
    }

    /// Whether the active cell shows the arrow of a list rule
    /// (`trame-cell-editing`).
    pub enum ListArrow {
        /// No list rule covers the cell.
        Hidden,
        /// A list rule covers the cell: its arrow opens the values.
        Shown,
    }

    /// What a cell's computed value is, before any format renders it.
    /// `CellHAlign::Auto` aligns a number right and text left (`TRAME-UI-093`).
    pub enum CellValueKind {
        /// Text, an error, an empty value or a number that is not finite.
        Text,
        /// A number.
        Number,
    }
}

/// The unit tests of the event module.
#[cfg(test)]
#[path = "vocabulary_tests.rs"]
mod tests;
