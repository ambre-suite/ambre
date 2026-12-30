//! The per-document state of a Trame document on the Logic thread: the CRDT,
//! the formula engine, the derived caches and the tracked selection. Each
//! command handler of the sibling modules is one slice of its `impl`.

use super::document::schema::*;
use super::*;
use crate::DefinedName;
use crate::logic::document::{SheetIndex, Uid};
use crate::logic::formula::{EngineSheet, FormulaEngine, NameTarget};
use crate::logic::hash::{HashMap, HashSet};
use crate::message::{CellStyle, Selected, SelectionKind, SheetName, SheetNameKey};
use ambre_bus::{CellPos, CellRect, Col, Row};
use ambre_core::Validated;
use ambre_core::id::{Id, Sheet, User};
use ambre_core::index::{Pos, Span};
use ambre_core::{Doc, Px};
#[cfg(all(test, not(target_arch = "wasm32")))]
use loro::UndoManager;
use loro::{LoroDoc, VersionVector};

/// The Logic thread's copy of the whole selection (`trame-selection`). `corner`
/// is the live rectangle's far corner; `extra` holds the rectangles a modifier
/// committed, each normalized; `kind` is the band shape. The
/// active cell, the anchor of the live rectangle, lives beside it in
/// [`TrameState::active`]. The two corners normalize into the live rectangle
/// on read.
pub(super) struct TrackedSelection {
    pub(super) corner: CellPos,
    pub(super) extra: Vec<CellRect>,
    pub(super) kind: SelectionKind,
}

/// Why a cell write was refused. Nothing of it reached the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum WriteRefusal {
    /// The cell lies past the materialization cap ([`MATERIALIZE_ROWS`]).
    BeyondCap,
    /// The formula qualifies a sheet no tab carries (`TRAME-211`).
    UnknownSheet(SheetName),
    /// The cell needs a new line, and the session has no fresh uid.
    IdsExhausted,
    /// The document refused the cell's new line.
    Unwritten,
    /// A fill series runs past the largest number at the cell, so the fill
    /// stops there (`TRAME-UI-180`).
    PastLargestNumber,
    /// A `Reject` validation refused the value at the cell
    /// (`TRAME-FEAT-081`).
    Invalid { at: CellPos, message: String },
    /// The cell lies in a range closed to this user (`TRAME-FEAT-048`).
    Protected {
        at: CellPos,
        by: super::protections::Protected,
    },
}

/// Per-document state for a Trame (spreadsheet) document.
///
/// One instance per open document, owned by the Logic thread's `DocState`
/// registry keyed by `document_id`.
pub struct TrameState {
    /// Active cell (selection), kept in sync by the UI via
    /// [`TrameCommand::SetActiveCell`]. Formatting toggles target this cell.
    pub(super) active: CellPos,
    /// The whole selection reported by the UI via [`TrameCommand::SetActiveCell`]:
    /// the live rectangle's anchor corner, every committed disjoint rectangle,
    /// and the band kind. Kept in sync by the UI alongside [`active`](Self::active);
    /// the parameterless structural intents (`MergeSelection`, `DeleteSelectedRows`,
    /// ...) resolve their geometry against it. Like [`active`](Self::active) it
    /// is ephemeral, in-memory only, never in Loro, never synced (a local view
    /// state, `trame-selection`). Defaults to the single active cell.
    pub(super) selection: TrackedSelection,
    /// Id of the sheet the UI is currently looking at. Step 1 always holds the
    /// implicit [`default_sheet`]; multi-sheet switching arrives with the tabs.
    pub(super) active_sheet: Id<Sheet>,
    /// Cells carrying a bold run on the active sheet. Keyed by grid position;
    /// absence means regular weight. Mirrors the persisted `format_{sheet}` map
    /// (the CRDT source of truth) for fast lookup; reseeded on import.
    pub(super) bold: HashSet<CellPos>,
    /// Cells carrying an italic run on the active sheet.
    pub(super) italic: HashSet<CellPos>,
    /// Rich manual formatting (underline, alignment, colours, font, number
    /// format, borders, wrap) per cell on the active sheet (`trame-cell-styles`).
    /// Keyed by grid position; absence means the default style. Mirrors the
    /// persisted per-sheet style containers (the CRDT source of truth); reseeded
    /// on import. Bold/italic stay in their own sets above.
    pub(super) styles: HashMap<CellPos, CellStyle>,
    /// The style of a cell that stores none: the default of this build, with
    /// the vertical alignment the workbook keeps (`TRAME-328`). Reseeded with
    /// [`Self::styles`].
    pub(super) style_base: CellStyle,
    /// The whole workbook CRDT: multi-sheet schema (`trame-schema`). Cells are
    /// keyed by
    /// stable `(row_lid, col_lid)` pairs -- see [`crate::logic::document`].
    pub(super) doc: LoroDoc,
    /// Position <-> stable-id cache for the **active sheet**'s rows/columns.
    /// Rebuilt by [`Self::rebuild_index`] after any import; mutated in place by
    /// the write path as it materializes rows/columns.
    pub(super) index: SheetIndex,
    /// Last CRDT version vector exported to Sync. Used to produce incremental
    /// deltas via [`ExportMode::Updates`].
    pub(super) last_exported_vv: VersionVector,
    /// The signer of each PeerID whose delta the Logic thread accepted
    /// (`AUTHOR-040`).
    pub(super) signers: ambre_crdt::authored::Signers,
    /// Formula engine: dependency graph, bytecode cache, dirty recomputation.
    /// Addresses cells positionally; [`Self::index`] bridges to the CRDT ids.
    pub(super) engine: FormulaEngine,
    /// Active-sheet merges, master grid position -> bottom-right grid position.
    /// Derived cache of `merges_{sheet}`, rebuilt by [`Self::rebuild_merges`]
    /// after any import or structural op (`trame-cell-merges`).
    pub(super) merges: HashMap<CellPos, CellPos>,
    /// Grid positions covered by a merge but not the master (rendered blank,
    /// swallowed by the master cell). Derived alongside [`Self::merges`].
    pub(super) covered: HashSet<CellPos>,
    /// Active-sheet grid row positions hidden by the shared filter
    /// (`trame-shared-filter`).
    /// Derived cache of `filter_hidden_{sheet}` (a `{row_uid -> true}` map),
    /// rebuilt by [`Self::rebuild_filter`] after any import or structural op.
    /// Cells in these rows are flagged [`DisplayCell::is_filtered`] but still
    /// participate in calculations.
    pub(super) hidden_rows: HashSet<Pos<Row>>,
    /// The personal filter views of the session and the one active per
    /// sheet (`trame-shared-filter`). Never in the document.
    pub(super) filter_views: filter_views::FilterViews,
    /// The conditional formats the panel lists: of the selection, or of the
    /// sheet. Kept from the last query, for the answers a rule change sends.
    pub(super) rule_scope: crate::message::RuleScope,
    /// Active-sheet column widths (logical px) per grid column position,
    /// derived cache of `col_widths_{sheet}` (a `{col_uid -> width}` map),
    /// rebuilt by [`Self::reseed_metrics`] after any import or structural op.
    /// Absence means the uniform [`COL_WIDTH`]; the viewport response
    /// fills the gap so the UI gets a complete slice (`trame-resize`).
    pub(super) col_widths: HashMap<Pos<Col>, Px<Doc>>,
    /// Active-sheet row heights (logical px) per grid row position. Row analogue
    /// of [`col_widths`](Self::col_widths); derived from `row_heights_{sheet}`.
    pub(super) row_heights: HashMap<Pos<Row>, Px<Doc>>,
    /// The heights the text of the served rows asks for, derived and never
    /// written (`TRAME-UI-273`).
    pub(super) auto: auto_height::AutoHeights,
    /// Grid positions of covered cells that still hold a non-empty value -- a
    /// concurrent-edit conflict (`trame-cell-merges`). Masked: excluded from the
    /// formula engine
    /// and not displayed, but never destroyed; reappear on unmerge.
    pub(super) masked_cells: HashSet<CellPos>,
    /// Whether the last engine reseed left out a stored cell: a masked one on
    /// any sheet, or one shown under a second key (`TRAME-279`). A structural
    /// edit then reseeds, since no dependency names such a cell (`TRAME-280`).
    pub(super) engine_skipped: bool,
    /// The stored formulas that place on no cell, per sheet. Each one sits
    /// under an element no line carries any more, as an undo of an insert
    /// leaves one. No reseed feeds them, so the engine names none of them, and the
    /// narrowed walk of a structural edit reads them here (`TRAME-280`).
    pub(super) unplaced: HashMap<Id<Sheet>, HashSet<crate::logic::document::CellKey>>,
    /// The path a structural edit takes. Only the test of `TRAME-280` sets the
    /// reference model, which walks every formula and reseeds.
    #[cfg(test)]
    pub(super) structural_path: structural::StructuralPath,
    /// The path an undo takes. Only the test of `TRAME-286` sets the
    /// reference model, which leaves every edit to the undo manager.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(super) history_path: history::HistoryPath,
    /// How many full engine reseeds ran, for the tests that hold a remote
    /// batch to its carried path (`TRAME-282`).
    #[cfg(test)]
    pub(super) reseeds: usize,
    /// The path a remote batch takes. Only the test of `TRAME-282` sets the
    /// reference model, which reseeds after every batch.
    #[cfg(test)]
    pub(super) remote_path: remote::RemotePath,
    /// CRDT sheet id per local engine index (`sheets_by_idx[i]` has index `i`).
    /// The **active sheet is always index 0**, so single-sheet code paths keep
    /// using [`CellRef::new`] (sheet 0); other sheets take 1.. in sorted-id
    /// order. Rebuilt by [`Self::rebuild_sheet_maps`].
    pub(super) sheets_by_idx: Vec<Id<Sheet>>,
    /// Sheet *display name* -> local engine index, for resolving `Sheet2!A1`
    /// references in formulas. Keyed by the case-folded name, so `sheet2!A1`
    /// resolves too (`TRAME-236`). Derived alongside [`Self::sheets_by_idx`].
    pub(super) engine_sheet_by_name: HashMap<SheetNameKey, Pos<EngineSheet>>,
    /// Stable `sheet_id` -> local engine index, for resolving the canonical
    /// `#s0!A1` form persisted in the CRDT `v` text (rename-stable,
    /// `trame-sheets`).
    /// Derived alongside [`Self::sheets_by_idx`].
    pub(super) engine_sheet_by_id: HashMap<Id<Sheet>, Pos<EngineSheet>>,
    /// Stable `sheet_id` -> current display name, for reconstructing formula-bar
    /// text from the canonical id form. Derived alongside [`Self::sheets_by_idx`].
    pub(super) sheet_id_to_name: HashMap<Id<Sheet>, SheetName>,
    /// Resolved named ranges: defined name -> target cell/range. Rebuilt from the
    /// `named_ranges` CRDT map by [`Self::rebuild_named`] on every reseed.
    pub(super) named: HashMap<Validated<DefinedName>, NameTarget>,
    /// Whether the view holds the names as they stand.
    pub(super) names_told: super::name_list::NamesTold,
    /// The cell writes refused since the last [`finish_cell_writes`], which
    /// reports them to the user (`TRAME-211`, `TRAME-UI-164`). Every write path
    /// ends there, so none of them can refuse in silence.
    ///
    /// [`finish_cell_writes`]: Self::finish_cell_writes
    pub(super) write_refusals: Vec<WriteRefusal>,
    /// The loudest notice a validation raised since the last
    /// [`finish_cell_writes`], which adds it to the reply (`TRAME-FEAT-082`).
    ///
    /// [`finish_cell_writes`]: Self::finish_cell_writes
    pub(super) write_warning: Option<(CellPos, super::validations::Notice)>,
    /// The Excel import being applied one slice at a time, if one runs
    /// (`TRAME-IO-013`).
    pub(super) xlsx_job: Option<Box<xlsx::XlsxJob>>,
    /// The file reads and writes on the converter thread, by their ticket
    /// (`ARCH-123`).
    pub(super) file_jobs: interop::FileJobs,
    /// The PDF export between two slices, or `None` when none runs
    /// (`features/ambre-spec-trame-pdf-export.md section 3`).
    pub(super) print_job: Option<Box<print::PrintJob>>,
    /// The PDF exports whose picture files came, in the order they came.
    pub(super) prints: std::collections::VecDeque<(print::PrintAsk, floating::PrintedFiles)>,
    /// Whether a sweep of the hidden lines runs, one slice per pass
    /// (`TRAME-305`).
    pub(super) sweep: sweep::Sweeping,
    /// The lines a running sweep removed, by sheet, whose generations its
    /// last slice drops (`TRAME-305`).
    pub(super) sweep_record: HashMap<Id<Sheet>, Vec<Uid>>,
    /// The users with a session open on this workbook, as far as this peer
    /// knows: each announces itself, and leaves on the relay's word
    /// (`PRESENCE-014`). A sweep keeps what their sessions hid (`TRAME-305`).
    pub(super) live: HashSet<ambre_core::id::Id<ambre_core::id::User>>,
    /// The cells of the other sessions, and the one they know of this one.
    pub(super) presence: presence::Presence,
    /// Whether a session joined that has not heard from this one yet.
    pub(super) owe_greeting: sweep::Greeting,
    /// What the view last heard of the objects of the active sheet.
    pub(super) floating: floating::ToldFloating,
    /// The files and the samples of the pictures over the cells.
    pub(super) pictures: floating::PictureFlow,
    /// The pivot tables, worked out on the document of now.
    pub(super) pivots: pivot::LivePivots,
    /// The tool of `trame-tidy` whose section shows.
    pub(super) tool: Option<tidy::OpenTool>,
    /// The block of the last cut, until its paste moves it (`TRAME-391`).
    pub(super) cut: Option<cut::HeldCut>,
    /// The open edit session's cell, held by identity so a peer's structural
    /// change cannot move its commit (`TRAME-UI-160`). `None` with no session.
    pub(super) edit_anchor: Option<edit_anchor::EditAnchor>,
    /// The lines the view shows, once a view said it shows this workbook
    /// (`TRAME-UI-282`).
    pub(super) shown_lines: Option<shown_lines::ShownLines>,
    /// The reference model of the history test: the undo manager, holding
    /// every edit as one item per command (`TRAME-286`). No build but a test
    /// runs one.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(super) oracle: UndoManager,
    /// The one undo history: each local commit records its own inverse
    /// (`TRAME-288`).
    pub(super) history: ambre_crdt::history::UndoHistory,
    /// Per-session monotonic counter for minting explicit `sheet_id`s. Combined
    /// with the document `PeerID` so two peers that concurrently add a sheet mint
    /// distinct ids that both survive (`trame-sheets`). Not persisted: ids, once
    /// minted,
    /// live in the CRDT; the counter only needs to be unique within this session.
    /// `None` once the session has minted its last counter: a repeated id
    /// would make two sheets one.
    pub(super) sheet_counter: Option<ambre_core::IdCounter>,
    /// Per-session counter for minting comment thread ids, with the same
    /// peer-scoped argument as `sheet_counter`: two peers commenting on one
    /// cell mint two threads (`TRAME-FEAT-055`).
    pub(super) thread_counter: Option<ambre_core::IdCounter>,
    /// The user the session belongs to, from `SessionReady`. A comment reply
    /// carries it (`TRAME-FEAT-053`); `None` writes no comment.
    pub(super) my_user_id: Option<Id<User>>,
    /// The role of this user on the document, which the Sync worker resolved.
    /// Viewer until then (`TRAME-FEAT-104`).
    pub(super) own_role: ambre_core::Role,
    /// The members of the document, none until the relay listed them.
    pub(super) members: std::sync::Arc<[crate::message::DocumentMember]>,
    /// The display name of the session, from the same `SessionReady`. A reply
    /// shows it, and nothing decides on it.
    pub(super) my_name: Option<ambre_core::Validated<ambre_core::DisplayName>>,
    /// The PeerIDs that wrote inside each container, which the author binding
    /// of a reply reads (`TRAME-FEAT-054`, `AUTHOR-039`).
    pub(super) container_writers: ambre_crdt::authored::ContainerWriters,
    /// The document state and the sheet the last `SheetComments` described.
    /// A window answer sends the threads again only when either moved, so a
    /// scroll costs no read of them (`TRAME-UI-223`).
    pub(super) comments_sent: Option<(loro::Frontiers, Id<Sheet>)>,
    /// The notes the running Excel import could not open a thread for: a
    /// session with no user writes none (`TRAME-IO-111`).
    pub(super) notes_dropped: usize,
    /// The links the running Excel import could not store: the grid refused
    /// their cell (`TRAME-IO-114`).
    pub(super) links_dropped: usize,
    /// Per-session monotonic counter for minting row/column [`Uid`]s. Same
    /// peer-scoped convergence argument as `sheet_counter`
    /// (`trame-rows-and-columns`): two peers that
    /// concurrently materialize/insert a line mint distinct uids that both
    /// survive. Not persisted -- once minted, a uid lives in the CRDT as the list
    /// element's value. `None` once the session has minted `u32::MAX`: a
    /// repeated uid would make two lines one.
    pub(super) uid_counter: Option<ambre_core::IdCounter>,
    /// Set once the first [`TrameCommand::ScrollViewport`] has been served. The
    /// UI thread has no dedicated "fetch sheet list" command. The first viewport
    /// request (sent on load) therefore rides a [`TrameEvent::SheetList`] back,
    /// to hydrate the tab strip. Subsequent scrolls do not repeat it.
    pub(super) sheet_list_sent: bool,
    /// A register was met that this build cannot decode (`SCHEMA-003`). Set by
    /// the style reseed, drained at every import; a `Cell` because the reseed
    /// reads through a shared borrow of the document.
    ///
    /// A flag rather than a count. The same unreadable register is met again on
    /// every later reseed, so a count would measure how often the grid was
    /// rebuilt.
    ///
    /// Drained at an import, never at a repaint. A register first met by a
    /// display-only read is therefore reported at the next import rather than
    /// at once. Late, and never wrong: the register is still unreadable.
    pub(super) undecodable: std::cell::Cell<bool>,
    /// This PeerID's counter just past its registry entry, while the entry is
    /// all the session wrote. No delta goes out for it alone; the first edit
    /// carries it (`AUTHOR-009`). Set by [`adopt_session`](Self::adopt_session).
    pub(super) entry_end: Option<ambre_core::OpCounter>,
    /// The last viewport request this state answered (`TRAME-UI-005`). A
    /// ranged repaint names it, so the view knows which answers already show
    /// the change (`TRAME-284`).
    pub(super) served_version: ambre_core::Seq<ambre_bus::ViewportVersion>,
    /// What the passes of the scales, the bars and the rankings of the sheet
    /// on screen found (`TRAME-434`).
    pub(super) spreads: std::cell::RefCell<cond_spread::Spreads>,
    /// The reader's own locale and convention, which the device holds and no
    /// document carries (`LOCALE-017`).
    pub(super) reader: ambre_client_core::ReaderLocale,
    /// The language of the interface, which the words of a pivot table show
    /// in.
    pub(super) language: ambre_commands::Locale,
    /// What the imports since the last remote batch wrote, noted by a
    /// subscription to [`Self::doc`] (`TRAME-282`).
    pub(super) imported: remote::ImportSink,
    /// The keys of the cell and style maps by line, kept by the same
    /// subscription for the purge of a deleted line (`TRAME-081`).
    pub(super) lines: line_cells::LineSink,
    /// Held so the subscription that writes both notes lives as long as the
    /// state.
    _notes: loro::Subscription,
}

impl TrameState {
    pub fn new() -> Self {
        Self::from_doc(LoroDoc::new())
    }

    /// The whole document as one value, for a test that compares the
    /// workbook before a command and after its undo (`CHROME-173`). Only the
    /// host view tests call it, so wasm leaves it out.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn deep_value(&self) -> loro::LoroValue {
        self.doc.get_deep_value()
    }

    /// A workbook whose CRDT identity and commit clock are **pinned**, so the
    /// same command sequence produces the same bytes twice (`FIXTURE-001`).
    ///
    /// Two of the three entropy sources of a Trame document are closed here; the
    /// third, `document_id`, belongs to the caller and is supplied to
    /// [`export_ambre_plaintext`](Self::export_ambre_plaintext).
    ///
    /// * **`PeerID`** -- `LoroDoc::new()` draws one at random, and Trame builds
    ///   sheet ids from it (`format!("{:016x}_{:08x}", doc.peer_id(), counter)`
    ///   in `sheets.rs` / `interop.rs`). An unpinned peer therefore changes the
    ///   document's *content*, not merely its encoding. That is also why a
    ///   semantic digest is no escape hatch for it.
    /// * **Commit timestamps** -- Loro records one per commit unless told not to.
    ///
    /// The scaffolding itself is written under the identity every peer shares
    /// (`TRAME-231`), so it is the same bytes whatever `peer` is.
    ///
    /// **Never for a live document.** Two concurrent writers sharing a `PeerID`
    /// mint conflicting `OpID`s and corrupt the history. This exists for
    /// single-owner, offline, host-side reproduction (a fixture generator, a
    /// deterministic test). The client path is [`new`](Self::new).
    ///
    /// # Panics
    ///
    /// When a fresh `LoroDoc` refuses `peer`, which it does only after an op is
    /// recorded. No op precedes this call.
    #[expect(
        clippy::expect_used,
        reason = "a fresh document with no op takes a peer id"
    )]
    pub fn with_peer(peer: ambre_core::PeerId) -> Self {
        let doc = LoroDoc::new();
        // `set_peer_id` before any op: Trame's sheet ids capture it.
        doc.set_peer_id(peer.get())
            .expect("a fresh LoroDoc accepts a peer id");
        // No wall clock in the ops: a recorded timestamp would differ between two
        // runs of the same generator and defeat the byte diff of `fixtures`.
        doc.set_record_timestamp(false);
        Self::from_doc(doc)
    }

    /// Shared body of [`new`](Self::new) and [`with_peer`](Self::with_peer): the
    /// document scaffolding and every derived cache, over a `LoroDoc` the caller
    /// has already configured.
    #[expect(
        clippy::expect_used,
        reason = "a document outside a transaction takes a peer id"
    )]
    fn from_doc(doc: LoroDoc) -> Self {
        let peer = doc.peer_id();
        // Every peer writes the scaffolding as one shared identity, so every
        // copy is one change. Under the workbook's own identity, a reader that
        // has sent nothing would import each change against the whole history
        // (`TRAME-231`).
        doc.set_peer_id(scaffold_identity().get())
            .expect("a document outside a transaction takes a peer id");
        write_scaffold(&doc);
        doc.commit();
        doc.set_peer_id(peer)
            .expect("a document outside a transaction takes a peer id");
        Self::assemble(doc)
    }

    /// The workbook over `doc` as it stands, with every cache empty: the part
    /// of [`from_doc`](Self::from_doc) that writes nothing.
    pub(super) fn assemble(doc: LoroDoc) -> Self {
        // The history starts after the initial commit. The implicit-sheet
        // registration is document scaffolding, not a user edit, so no undo
        // takes it back.
        // The materialized lines are no edit of the user, nor is what a new
        // document takes from its creator (`UNDO-032`), nor a comment. An object over the cells is a map of its own, so the
        // history reaches nested maps.
        let history = ambre_crdt::history::UndoHistory::watch(
            &doc,
            &[
                ambre_core::crdt::CommitOrigin::Materialize,
                ambre_core::crdt::CommitOrigin::Load,
                ambre_core::crdt::CommitOrigin::Sweep,
                // A comment is no edit of the cell (`TRAME-FEAT-057`).
                ambre_core::crdt::CommitOrigin::Comment,
            ],
            None,
        );
        #[cfg(all(test, not(target_arch = "wasm32")))]
        let oracle = {
            let mut oracle = UndoManager::new(&doc);
            for origin in [
                ambre_core::crdt::CommitOrigin::Materialize,
                ambre_core::crdt::CommitOrigin::Load,
                ambre_core::crdt::CommitOrigin::Sweep,
                ambre_core::crdt::CommitOrigin::Peers,
                ambre_core::crdt::CommitOrigin::Recorded,
                ambre_core::crdt::CommitOrigin::Comment,
            ] {
                oracle.add_exclude_origin_prefix(origin.as_str());
            }
            oracle
        };
        let (imported, lines, notes) = remote::watch(&doc);
        let mut state = Self {
            active: CellPos::ORIGIN,
            selection: TrackedSelection {
                corner: CellPos::ORIGIN,
                extra: Vec::new(),
                kind: SelectionKind::Cells,
            },
            active_sheet: default_sheet(),
            bold: HashSet::default(),
            italic: HashSet::default(),
            styles: HashMap::default(),
            style_base: CellStyle::default(),
            doc,
            index: SheetIndex::default(),
            last_exported_vv: VersionVector::default(),
            signers: ambre_crdt::authored::Signers::default(),
            engine: FormulaEngine::new(),
            merges: HashMap::default(),
            covered: HashSet::default(),
            col_widths: HashMap::default(),
            row_heights: HashMap::default(),
            auto: auto_height::AutoHeights::default(),
            hidden_rows: HashSet::default(),
            filter_views: filter_views::FilterViews::default(),
            rule_scope: crate::message::RuleScope::default(),
            masked_cells: HashSet::default(),
            engine_skipped: false,
            unplaced: HashMap::default(),
            #[cfg(test)]
            structural_path: structural::StructuralPath::Carry,
            #[cfg(all(test, not(target_arch = "wasm32")))]
            history_path: history::HistoryPath::Recorded,
            #[cfg(test)]
            reseeds: 0,
            #[cfg(test)]
            remote_path: remote::RemotePath::Carry,
            sheets_by_idx: Vec::new(),
            engine_sheet_by_name: HashMap::default(),
            engine_sheet_by_id: HashMap::default(),
            sheet_id_to_name: HashMap::default(),
            named: HashMap::default(),
            names_told: super::name_list::NamesTold::Current,
            write_refusals: Vec::new(),
            write_warning: None,
            xlsx_job: None,
            file_jobs: interop::FileJobs::default(),
            pictures: floating::PictureFlow::default(),
            print_job: None,
            prints: std::collections::VecDeque::new(),
            sweep: sweep::Sweeping::Idle,
            sweep_record: HashMap::default(),
            live: HashSet::default(),
            presence: presence::Presence::default(),
            owe_greeting: sweep::Greeting::Given,
            floating: floating::ToldFloating::default(),
            pivots: pivot::LivePivots::default(),
            tool: None,
            cut: None,
            edit_anchor: None,
            shown_lines: None,
            #[cfg(all(test, not(target_arch = "wasm32")))]
            oracle,
            history,
            sheet_counter: Some(ambre_core::IdCounter::ZERO),
            thread_counter: Some(ambre_core::IdCounter::ZERO),
            my_user_id: None,
            own_role: ambre_core::Role::Viewer,
            members: std::sync::Arc::default(),
            my_name: None,
            container_writers: ambre_crdt::authored::ContainerWriters::default(),
            comments_sent: None,
            notes_dropped: 0,
            links_dropped: 0,
            uid_counter: Some(ambre_core::IdCounter::ZERO),
            sheet_list_sent: false,
            undecodable: std::cell::Cell::new(false),
            entry_end: None,
            served_version: ambre_core::Seq::ZERO,
            spreads: std::cell::RefCell::default(),
            reader: ambre_client_core::ReaderLocale::default(),
            language: ambre_commands::Locale::default(),
            imported,
            lines,
            _notes: notes,
        };
        // Index the implicit sheet so `=Sheet1!A1` resolves before any reseed.
        state.rebuild_sheet_maps();
        state
    }
}

impl Default for TrameState {
    fn default() -> Self {
        Self::new()
    }
}

impl TrameState {
    /// What the live selection takes: cells, or whole lines (`TRAME-UI-336`).
    pub(super) fn selected(&self) -> Selected {
        let live = CellRect::spanning(self.active, self.selection.corner);
        Selected::new(live, self.selection.kind)
    }

    /// The cells the live selection takes, a band up to the used range.
    pub(super) fn selected_in_use(&self) -> CellRect {
        let (mut rows, mut cols) = (self.index.row_len(), self.index.col_len());
        // A pivot table may stand past the last line.
        if let Some(used) = self.used_range() {
            rows = rows.max(used.bottom_right.row.next().len_from(Pos::ZERO));
            cols = cols.max(used.bottom_right.col.next().len_from(Pos::ZERO));
        }
        self.selected().within(rows, cols)
    }

    /// The lines an insert beside the live selection counts (`TRAME-374`).
    pub(super) fn lines_beside<L: SheetLine>(&self) -> Span<L> {
        let (first, last) = L::bounds(self.selected().every_cell());
        crate::message::inserted_lines(first.through(last), L::GRID)
    }

    /// Every rectangle a range intent acts on, resolved from the tracked
    /// selection (`TRAME-UI-129`): the committed disjoint ones, then the live
    /// one. Whole lines reach as far as the used range (`TRAME-UI-033`).
    pub(super) fn selection_rects(&self) -> Vec<CellRect> {
        let (rows, cols) = (self.index.row_len(), self.index.col_len());
        self.selection
            .extra
            .iter()
            .map(|rect| Selected::new(*rect, SelectionKind::Cells).within(rows, cols))
            .chain(std::iter::once(self.selected_in_use()))
            .collect()
    }

    /// The bounding box of [`selection_rects`](Self::selection_rects): the single
    /// rectangle that covers every selected rectangle. A band resolves to its
    /// used-range rectangle first.
    pub(super) fn selection_bounds(&self) -> CellRect {
        let mut rects = self.selection_rects().into_iter();
        let first = rects.next().unwrap_or_else(|| self.selected_in_use());
        rects.fold(first, |a, b| {
            CellRect::spanning(
                CellPos::new(
                    a.top_left.row.min(b.top_left.row),
                    a.top_left.col.min(b.top_left.col),
                ),
                CellPos::new(
                    a.bottom_right.row.max(b.bottom_right.row),
                    a.bottom_right.col.max(b.bottom_right.col),
                ),
            )
        })
    }

    /// Every distinct cell covered by the tracked selection, deduplicated across
    /// rectangles (`TRAME-UI-031`). A whole-axis band resolves to the used range
    /// first. Backs the style, the aggregate and the copy paths.
    pub(super) fn selected_cells(&self) -> Vec<CellPos> {
        let mut cells: Vec<CellPos> = self
            .selection_rects()
            .into_iter()
            .flat_map(CellRect::cells)
            .collect();
        cells.sort_unstable();
        cells.dedup();
        cells
    }
}
