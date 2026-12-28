//! The UI thread's own state, and the one path a mutation leaves it by
//! (`features/ambre-spec-prose-engine.md section 3.G`).
//!
//! This thread holds view state and what arrived as an event, and no document
//! data (`PROSE-UI-001`). The scroll position and the selection stay here:
//! neither enters the document, so two collaborators scroll independently and
//! read the same document (`PROSE-UI-010`).
//!
//! **It never blocks on the Logic channel** (`UI-THREAD-002`). Every send goes
//! through the view's outbox of `ambre-spec-message-bus.md`, and only tries.
//! An edit takes its lossless send, which holds it on a full channel
//! (`BUS-011`, `PROSE-UI-149`). A request the page asks again later takes its
//! lossy send, which drops it (`BUS-023`).
//!
//! The draft below holds what was typed and not yet confirmed. A remote
//! change shifts it, a deleted block drops it, and a layout that carries its
//! text empties it. The input-method composition lands with the "Toolbar,
//! slash menu and composition" Story (`ambre-roadmap.md` E5).

use ambre_core::index::{Pos, Span};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use ambre_core::id::{Document, Id};

use crate::message::DocChar;
use ambre_bus::interop::InteropAnswer;
use ambre_bus::{LogicCommand, LossyOutcome, Outbox, SendOutcome};

use crate::logic::document::rebase;
use crate::logic::layout::run::LayoutVersion;
use crate::logic::layout::run::{ShapedLayout, ShapedRun};
use crate::message::{
    BandSet, BlockId, ChangeOrigin, CommentThread, CursorPosition, FindMatch, FootnoteEntry,
    LinkSpan, Page, ProseCommand, ProseEvent, RemoteCursor, Suggestion, TableOfContents, TextEdit,
    TextStep, WordCount,
};
use crate::ui::Highlight;
use crate::ui::cache::RunCache;
use crate::ui::column::PageColumn;

pub use crate::ui::column::Viewport;
pub use crate::ui::draft::{Confirmation, DraftBuffer, DraftRevision};
pub use crate::ui::status::{StatusFigures, status_figures};
use ambre_core::{FracMs, Instant, PageLoad, TimeSpan};

/// How long the text must stay still before the four counts are recounted
/// (`PROSE-FEAT-124`).
///
/// A fast typist then pays for one recount per pause rather than one per
/// keystroke (`features/ambre-spec-prose-word-count.md section 4`).
pub const RECOUNT_DELAY: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(500.0);

/// A file the Logic thread wrote, for the host to hand to the browser
/// (`PROSE-IO-056`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportFile {
    /// The name the download carries.
    pub filename: ambre_client_core::ExportFilename,
    /// The media type the Logic thread named for the bytes.
    pub media_type: ambre_core::MediaType,
    /// The file itself.
    pub bytes: ambre_core::Payload<ambre_client_core::FileBytes>,
}

ambre_core::define_flag! {
    /// Whether a press waits for the first block it asked for.
    pub(crate) enum BlockWait {
        /// No press waits.
        Idle,
        /// A press waits, and the caret goes to the block once a layout
        /// carries it.
        Awaiting,
    }

    /// Whether a sync holds the input until it is answered.
    pub(crate) enum SyncHold {
        /// The input flows on while the sync is in flight.
        Passes,
        /// The sync follows a structural command, and the input waits.
        Holds,
    }

    /// Whether the layout in force shows the kind each block has now.
    pub(crate) enum KindsShown {
        /// It holds every command of this view that writes a kind.
        Current,
        /// Such a command left, and no layout made after it arrived yet.
        Late,
    }

    /// Whether the document changed since the view last ticked.
    pub(super) enum Changed {
        /// No change arrived.
        Unchanged,
        /// A change arrived, and a recount is owed.
        Changed,
    }
}

/// The UI thread's whole state for one open Prose document.
///
/// Every field is either handed over by the Logic thread or local to this
/// thread. None of them is the document itself (`PROSE-UI-001`).
///
/// Many fields carry copies of its text: the runs, the drafts, the comments,
/// the text in composition and its shape. So `Debug` prints a length or a
/// count for each of those, and the text of none.
#[derive(Clone, Default)]
pub struct ProseUiState {
    // Handed over by the Logic thread.
    /// The version of the last layout this view adopted. An older one is
    /// dropped (`features/ambre-spec-prose-page-rendering.md`).
    pub layout_version: ambre_core::Seq<LayoutVersion>,
    /// The whole live peer set, replaced on each event (`PRESENCE-009`).
    pub remote_cursors: Vec<RemoteCursor>,
    /// What each picture address shows now: waiting, decoded or failed. The
    /// samples sit on the shared heap; the view paints them and never
    /// decodes (`features/ambre-spec-prose-images.md section 3`).
    pub(crate) pictures: std::collections::HashMap<
        ambre_core::Validated<ambre_core::ContentHash>,
        crate::message::PictureShown,
    >,
    /// The five figures as last answered, for the shared status bar slot.
    pub word_count: WordCount,
    /// The entries of every table of contents, as last answered, by block.
    pub tocs: Vec<(BlockId, TableOfContents)>,
    /// The headings of the navigation list, and the one the reader is in.
    pub headings: super::headings::Headings,
    /// The matches of this peer's own search, to highlight, and the current
    /// one. Empty once the search closes (`PROSE-FEAT-289`).
    pub find_matches: Vec<FindMatch>,
    pub find_current: Option<Pos<ambre_bus::app::find::Match>>,
    /// The misspelled words of each block, as the last check found them, to
    /// underline (`PROSE-FEAT-333`). This reader's alone.
    pub misspelled: HashMap<BlockId, Vec<Span<DocChar>>>,
    /// The misspelled word the page menu acts on, until the menu closes or a
    /// pick ends it (`PROSE-UI-464`).
    pub spelling: Option<crate::ui::annotate::SpellingMenu>,
    /// The chip a tap on a cross reference or a contents entry showed,
    /// until its Go action, another input or a scroll (`PROSE-UI-364`,
    /// `PROSE-UI-365`).
    pub(crate) go_to: Option<crate::ui::annotate::GoTo>,
    /// The four band blocks and their settings, as last answered: the blocks
    /// the ordinary text commands aim at to edit a band.
    pub bands: BandSet,
    /// Every footnote, numbered or orphaned, as last answered.
    pub footnotes: Vec<FootnoteEntry>,
    /// Every comment thread, marked or orphaned, as last answered.
    pub comments: Vec<CommentThread>,
    /// Every pending suggestion, and whether this session is suggesting, as
    /// last answered.
    pub suggestions: Vec<Suggestion>,
    pub edit_mode: crate::message::EditMode,
    /// Every run of a link mark and its target, as last answered.
    pub links: Vec<LinkSpan>,
    /// Every cross reference, as last resolved.
    pub cross_refs: crate::ui::references::References,
    /// The page a followed reference asked to bring into view, until the
    /// view scrolls there.
    pub reveal_page: Option<Pos<Page>>,
    /// The layout in force and the runs it carries, as last taken
    /// (`features/ambre-spec-prose-page-rendering.md`).
    pub shaped: Arc<ShapedLayout>,
    /// A file the Logic thread wrote, waiting for the host to hand it to the
    /// browser (`PROSE-IO-056`).
    pub pending_export: Option<ExportFile>,

    // Local, and never sent.
    pub viewport: Viewport,
    /// The page column, rebuilt from each layout taken (`PROSE-UI-131`).
    pub column: PageColumn,
    /// Whether this user sees the gap between two sheets, which the status
    /// bar toggles (`PROSE-UI-297`).
    pub page_breaks: crate::ui::column::PageBreaks,
    /// Whether this user shows the ruler. The sheets outline their margins
    /// while it shows, and only then (`PROSE-UI-288`).
    pub ruler_shown: ambre_client_core::RulerShown,
    /// Whether this user shows the formatting marks over the text
    /// (`PROSE-UI-430` to `PROSE-UI-434`). View state alone: no command
    /// carries it (`PROSE-UI-442`).
    pub formatting_marks: ambre_client_core::FormattingMarks,
    /// Where the caret stood after a colon this user typed, which waits for a
    /// space or Enter to take its form (`PROSE-FEAT-475`).
    pub(crate) typed_colon: Option<crate::ui::caret::Spot>,
    /// Which way the last key that deletes went. While the user suggests, the
    /// document puts the text back, and the caret stays on the side the next
    /// press goes on from (`PROSE-UI-730`).
    pub(crate) erased: ambre_core::StepDirection,
    /// The label of a page break, shaped in the interface language while the
    /// marks show (`PROSE-UI-434`).
    pub(crate) break_label: Option<(String, crate::logic::layout::run::ShapedRun)>,
    /// The flow last asked of the Logic thread, `Some(None)` for the pages,
    /// so a frame does not ask twice for the same (`PROSE-UI-354`).
    pub(crate) asked_flow: Option<Option<ambre_core::Px<ambre_core::Doc>>>,
    /// The line at the top of the canvas when another flow was asked, kept
    /// there once it arrives (`PROSE-UI-359`).
    pub(crate) flow_anchor: Option<crate::ui::flow::FlowAnchor>,
    /// The drawing state of the runs painted lately (`PROSE-UI-019`).
    pub runs: RunCache,
    /// The inline highlights, by the block they sit in (`PROSE-UI-020`).
    pub(crate) highlights: HashMap<BlockId, Vec<Highlight>>,
    /// The other peers' carets, by the block each sits in (`PROSE-UI-020`).
    pub(crate) remote_at: HashMap<BlockId, Vec<RemoteCursor>>,
    /// How many highlights paints have read, for the tests to hold
    /// `PROSE-UI-020` against.
    pub(crate) highlights_walked: ambre_core::Count<crate::ui::walk::Highlights>,
    /// A link target a press asked to open, until the host takes it
    /// (`PROSE-UI-071`).
    pub followed: Option<ambre_core::LinkUrl>,
    /// Where a menu key asked the page menu to open, on the canvas, until the
    /// host takes it (`PROSE-UI-237`).
    pub menu_at: Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>,
    /// The request for the suggestions of the word a long press named, until
    /// the host sends it with the menu (`PROSE-UI-470`).
    pub spelling_ask: Option<ProseCommand>,
    /// The copies of this page. The host mirrors the last one to the system
    /// clipboard (`PROSE-UI-041`). It serves a paste back into the same tab
    /// while that clipboard still holds it (`PROSE-UI-043`).
    pub(crate) copies: ambre_bus::KeptCopy,
    /// The suggestion under the pointer, for the accept or reject popover
    /// (`PROSE-UI-148`).
    pub hovered: Option<crate::ui::annotate::HoveredSuggestion>,
    pub cursor: Option<CursorPosition>,
    /// What the Logic thread and the peers know of the caret (`PROSE-174`).
    pub(crate) caret_told: crate::ui::presence::Told,
    /// Whether the next selection made with the pointer takes the format
    /// copied (`PROSE-UI-533`).
    pub(crate) format_copy: crate::ui::format_copy::FormatCopy,
    /// Whether the user copied a format since the document opened.
    pub(crate) format_taken: crate::ui::why_off::FormatTaken,
    /// The cells Select row, column or table picked, while the caret stays.
    pub cell_pick: Option<crate::ui::cell_selection::CellPick>,
    /// The size picker of a new table, open under the caret.
    pub table_picker: Option<crate::ui::table_picker::TablePicker>,
    /// Where the pictures dragged over the page land (`PROSE-UI-599`).
    pub(crate) file_place: Option<crate::ui::file_drag::FilePlace>,
    /// The caret sits at the end of the line before a wrap point rather than
    /// at the start of the line after it (`PROSE-UI-159`).
    pub caret_affinity: crate::logic::layout::run::Affinity,
    /// Where the last paint drew the local caret, in canvas pixels. The host
    /// places the input pipe there (`CHROME-007`).
    pub caret_drawn: Option<ambre_draw::Rect>,
    /// The canvas transform of the page being painted, which takes a caret
    /// drawn on it to `caret_drawn`.
    pub(crate) page_frame: ambre_draw::Affine,
    /// The column a run of vertical moves keeps (`PROSE-UI-034`).
    pub(crate) x_goal: Option<ambre_core::Px<ambre_core::Doc>>,
    /// The header or the footer that holds the caret, and the way back.
    pub(crate) band: crate::ui::band::BandView,
    /// The text of a footnote over its call, and the note just added.
    pub(crate) note: crate::ui::note::NoteView,
    /// The picture, the rule or the page break that is selected
    /// (`PROSE-UI-241`, `PROSE-UI-704`).
    pub(crate) object_selected: Option<crate::ui::object::ObjectSelected>,
    /// What the next Tab does: edit the page, or leave it after an Escape
    /// (`PROSE-UI-370`).
    pub(crate) tab_key: crate::ui::input::TabKey,
    /// The picture side or the column edge a drag pulls. It writes nothing
    /// until the release (`PROSE-UI-244`, `PROSE-UI-669`).
    pub(crate) pulled: crate::ui::column_edge::Pulled,
    /// A drag in flight: its anchor is frozen while it lasts (`PROSE-UI-152`).
    pub(crate) dragging: Option<(BlockId, Pos<DocChar>)>,
    /// The selection an Escape dismissed the format bar over. The bar stays
    /// hidden until the selection changes (`PROSE-UI-164`).
    pub(crate) bar_dismissed: Option<(crate::ui::caret::Spot, crate::ui::caret::Spot)>,
    /// Whether the selection is one of the whole document. It then takes the
    /// pictures at its edges too (`PROSE-UI-544`).
    pub(crate) whole: crate::ui::input::clipboard::Whole,
    /// The last pointer of the drag in flight, and its autoscroll
    /// (`PROSE-UI-038`). Both go with the drag.
    pub(crate) drag_pointer: Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>,
    pub(crate) autoscroll: ambre_draw::kinetic::EdgeScroll,
    /// A finger on the canvas, and the motion a flick left
    /// (`PROSE-UI-217`).
    pub(crate) kinetic: ambre_draw::kinetic::Kinetic,
    /// When the finger that is down went down, for a long press
    /// (`PROSE-UI-481`).
    pub(crate) touched_at: Option<ambre_core::Instant<ambre_core::PageLoad>>,
    /// The last press, to count a second and a third one in place.
    pub(crate) last_press: Option<crate::ui::input::Press>,
    /// A press asked for a first block, and the caret goes to it once a
    /// layout carries it (`PROSE-UI-072`).
    pub(crate) awaiting_block: BlockWait,
    /// A block asked to show that the layout in force does not carry. The
    /// view scrolls to it once a layout does (`PROSE-UI-212`).
    pub(crate) awaited_reveal: Option<BlockId>,
    /// The pages last asked of the Logic thread, first and last, so a frame
    /// does not ask twice for the same (`PROSE-UI-211`).
    pub(crate) asked_pages: Option<(Pos<Page>, Pos<Page>)>,
    /// The block last asked for in a [`ProseCommand::ShowBlock`].
    pub(crate) asked_block: Option<BlockId>,
    pub draft: DraftBuffer,
    /// The blocks the draft or a split changes, shaped again on this thread
    /// (`PROSE-UI-201`).
    pub(crate) provisional: crate::ui::provisional::Provisional,
    /// A split sent and not yet laid out (`PROSE-UI-203`).
    pub(crate) splitting: Option<crate::ui::provisional::Splitting>,
    /// The composition as last shaped, and the text it was shaped from.
    pub(crate) compose_shape: Option<(String, ShapedRun)>,
    /// The marker of each list item the layout carries, as last shaped, and
    /// the text it was shaped from.
    pub(crate) marker_shapes:
        std::collections::HashMap<loro::TreeID, super::marker_shape::MarkerShape>,
    /// The marks read for a selection, and that selection (`PROSE-UI-057`).
    pub(crate) marks: Option<(
        (crate::ui::caret::Spot, crate::ui::caret::Spot),
        crate::message::ActiveMarks,
    )>,
    /// The values of the last read, which the context panel keeps while the
    /// read of a new caret is on its way (`PROSE-UI-409`).
    pub(crate) shown_values: Option<crate::message::SelectionValues>,
    /// The selection and the layout version the last read was asked for.
    pub(crate) marks_asked: Option<(
        (crate::ui::caret::Spot, crate::ui::caret::Spot),
        ambre_core::Seq<LayoutVersion>,
    )>,
    /// The layout the style list was asked for with no focus (`PROSE-STYLE-084`).
    pub(crate) styles_asked: Option<ambre_core::Seq<LayoutVersion>>,
    /// The slash menu, while it is open.
    pub(crate) slash: Option<crate::ui::slash::SlashMenu>,
    /// The input method's text still being composed. It is drawn at the
    /// caret and sends nothing until the composition ends (`PROSE-UI-142`).
    pub(crate) composing: String,
    /// A change arrived since the last tick.
    pub(super) changed: Changed,
    /// When the text was last seen changing, while a recount is owed.
    pub(super) quiet_since: Option<Instant<PageLoad>>,
    /// The count of the selected text, asked and answered (`CHROME-241`).
    pub(crate) selected_text: super::recount::SelectedText,
    /// The number of the last change this view did not draw and applied.
    pub(crate) seen: ambre_core::Seq<crate::message::TextChangeSeq>,
    /// The number last handed back in a [`ProseCommand::Sync`].
    pub(crate) sent_seen: ambre_core::Seq<crate::message::TextChangeSeq>,
    /// The text commands sent and not yet taken, in the text this view shows.
    pub(crate) inflight: VecDeque<TextEdit>,
    /// How many text commands the Logic thread said it took.
    pub(crate) popped: ambre_core::Seq<crate::message::TextAck>,
    /// The syncs sent and not yet answered, oldest first. One sent after a
    /// structural command holds the input until it is answered.
    pub(crate) syncs: VecDeque<SyncHold>,
    /// Whether the layout in force may show an old kind of a block.
    pub(crate) kinds: KindsShown,
    /// The kind the Logic thread told of a block, for the key that asked.
    pub(crate) kind_told: Option<(BlockId, crate::message::BlockSeat)>,
    /// The input held meanwhile, replayed in order once it is answered.
    pub(crate) queued: VecDeque<crate::ui::input::ProseInput>,
    /// Where the ends of the selection sit in their tables (`PROSE-UI-698`).
    pub(crate) cell_seats: Vec<crate::ui::caret_table::CellSeat>,
    /// The page of the caret the input waits for (`PROSE-UI-696`).
    pub(crate) page_wait: crate::ui::input::caret_page::PageWait,
}

impl std::fmt::Debug for ProseUiState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProseUiState")
            .field("layout_version", &self.layout_version)
            .field("remote_cursors", &self.remote_cursors.len())
            .field("tocs", &self.tocs.len())
            .field("find_matches", &self.find_matches.len())
            .field("find_current", &self.find_current)
            .field("footnotes", &self.footnotes.len())
            .field("comments", &self.comments.len())
            .field("suggestions", &self.suggestions.len())
            .field("edit_mode", &self.edit_mode)
            .field("links", &self.links.len())
            .field("cross_refs", &self.cross_refs.list.len())
            .field("reveal_page", &self.reveal_page)
            .field("blocks", &self.shaped.blocks.len())
            .field("pending_export", &self.pending_export.is_some())
            .field("viewport", &self.viewport)
            .field("cursor", &self.cursor)
            .field("caret_affinity", &self.caret_affinity)
            .field("draft", &self.draft)
            .field("composing", &ambre_core::Redacted::new(&self.composing))
            .field("compose_shape", &self.compose_shape.is_some())
            .field("slash", &self.slash.is_some())
            .field("seen", &self.seen)
            .field("sent_seen", &self.sent_seen)
            .field("popped", &self.popped)
            .field("inflight", &self.inflight.len())
            .field("syncs", &self.syncs)
            .field("queued", &self.queued.len())
            .finish_non_exhaustive()
    }
}

/// What a send to the Logic thread did.
///
/// The view reflects a command in its own state only when it was taken. A
/// dropped command never happened, so painting its echo would show the user a
/// change no peer will ever see.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendResult {
    /// The command reached the channel.
    Sent,
    /// The channel was full, and the outbox holds the edit for a later frame
    /// (`BUS-011`). It is on its way, and the view refuses input meanwhile.
    Held,
    /// Nothing carries the command (`BUS-018`). A full channel dropped a
    /// lossy request, the lossy class refused a lossless command, or the
    /// outbox refused an edit at its bound.
    Dropped,
    /// The Logic thread is gone. This channel carries nothing again.
    Disconnected,
}

impl SendResult {
    /// Whether the command is on its way to the Logic thread.
    #[must_use]
    pub fn accepted(self) -> bool {
        matches!(self, Self::Sent | Self::Held)
    }
}

/// Send one lossy request to the Logic thread through the outbox
/// (`BUS-023`).
///
/// A full channel drops it, and the page asks again on a later frame. A
/// command `ProseCommand::traffic` leaves lossless never leaves this way: it
/// owes [`send_edit`]. The send never blocks (`UI-THREAD-002`).
pub fn send_request(
    outbox: &Outbox<ProseCommand>,
    document_id: Id<Document>,
    command: ProseCommand,
) -> SendResult {
    let envelope = LogicCommand::App {
        document_id,
        command,
    };
    match outbox.send_lossy(envelope) {
        LossyOutcome::Sent => SendResult::Sent,
        LossyOutcome::Dropped => {
            tracing::warn!("Prose: the Logic channel is full, the request is dropped");
            SendResult::Dropped
        }
        LossyOutcome::Refused => {
            tracing::error!("Prose: a lossless command was offered to the lossy class");
            SendResult::Dropped
        }
        LossyOutcome::Disconnected => SendResult::Disconnected,
    }
}

/// Send one edit to the Logic thread through the lossless outbox
/// (`PROSE-UI-002`, `PROSE-UI-149`, `BUS-011`).
///
/// Every mutation leaves this thread this way, and no other. So does a
/// request the page records as asked before it leaves. The draft echo the
/// view painted stays here (`PROSE-UI-150`): what crosses is the typed
/// command alone.
///
/// A full channel holds the edit rather than the frame or the keystroke. The
/// host refuses input while the outbox holds anything (`BUS-016`), so the
/// order the user typed in is the order the edits land.
pub fn send_edit(
    outbox: &mut Outbox<ProseCommand>,
    document_id: Id<Document>,
    command: ProseCommand,
) -> SendResult {
    let envelope = LogicCommand::App {
        document_id,
        command,
    };
    match outbox.send(envelope) {
        SendOutcome::Sent => SendResult::Sent,
        SendOutcome::Held => {
            tracing::warn!("Prose: the Logic channel is full, the edit is held");
            SendResult::Held
        }
        SendOutcome::Refused => {
            tracing::error!("Prose: the outbox is full, the edit is refused");
            SendResult::Dropped
        }
        // The shell tells the user (`BUS-050`).
        SendOutcome::ReadOnly => SendResult::Dropped,
        SendOutcome::Disconnected => SendResult::Disconnected,
    }
}

impl ProseUiState {
    /// Hand the file the Logic thread wrote to the host, once.
    pub fn take_export(&mut self) -> Option<ExportFile> {
        self.pending_export.take()
    }

    /// Take in one display event.
    ///
    /// A change to the text confirms what the draft sent, or shifts the draft
    /// and the caret by what a collaborator did (`PROSE-UI-005`,
    /// `PROSE-UI-028`). An event that changes no text leaves the draft alone
    /// (`PROSE-UI-027`). A split leaves the caret at the start of the new
    /// paragraph (`PROSE-UI-141`), because the event names the block minted.
    pub fn apply_event(&mut self, event: &ProseEvent) {
        match event {
            ProseEvent::Clipboard {
                ticket,
                text,
                html,
                payload,
            } => {
                let blob = ambre_bus::ClipboardBlob {
                    text: text.clone(),
                    html: Some(html.clone()),
                    ambre: Some(payload.clone()),
                    form: ambre_core::PasteForm::Rich,
                };
                self.copies.answered(*ticket, blob);
            }
            // The view does not interpret the bytes; the host saves them.
            ProseEvent::Interop(InteropAnswer::ExportReady { file, .. }) => {
                self.pending_export = Some(ExportFile {
                    filename: file.filename.clone(),
                    media_type: file.media_type.clone(),
                    bytes: file.data.clone(),
                });
            }
            // Whole and already shaped: the view adopts it and lays nothing
            // out (`PROSE-UI-006`), by its pointer (`PROSE-UI-205`). A handle
            // of another type is not a layout.
            ProseEvent::LayoutShaped { layout } => {
                if let Some(shaped) = layout.shared::<ShapedLayout>() {
                    self.apply_layout(shaped);
                    self.follow_moved();
                }
            }
            ProseEvent::TextChanged {
                origin,
                seq,
                acked,
                edits,
                removed,
            } => {
                let origin = *origin;
                let answers = self.popped < *acked;
                self.take_acked(*acked, origin);
                if origin == ChangeOrigin::Remote {
                    self.seen = *seq;
                }
                let put_back = answers && self.edit_mode == crate::message::EditMode::Suggesting;
                let carry = match self.erased {
                    ambre_core::StepDirection::Backward if put_back => rebase::end_through_all,
                    _ => rebase::through_all,
                };
                self.take_text_change(origin, edits, removed, carry);
            }
            ProseEvent::Synced { acked } => {
                self.take_acked(*acked, ChangeOrigin::Local);
                // A split the document refused mints nothing to wait for.
                if self.syncs.pop_front() == Some(SyncHold::Holds)
                    && self
                        .splitting
                        .is_some_and(|split| split.new_block.is_none())
                {
                    self.splitting = None;
                }
            }
            ProseEvent::DocUpdated { .. } => self.changed = Changed::Changed,
            ProseEvent::CellEntered { block, .. } => self.enter_cell(*block),
            ProseEvent::WordCountUpdated { count } => self.word_count = *count,
            ProseEvent::SelectionMarks {
                anchor,
                focus,
                marks,
            } => self.take_marks(*anchor, *focus, marks),
            ProseEvent::SelectionCounted {
                selection, count, } => self.take_selection_count(*selection, *count),
            ProseEvent::BlockKind { block_id, seat } => self.kind_told = Some((*block_id, *seat)),
            ProseEvent::StylesListed { styles, looks } => self.take_styles(styles, looks),
            ProseEvent::TocUpdated { block_id, toc } => {
                match self.tocs.iter_mut().find(|(id, _)| id == block_id) {
                    Some(entry) => entry.1 = toc.clone(),
                    None => self.tocs.push((*block_id, toc.clone())),
                }
            }
            ProseEvent::FootnotesUpdated { notes } => self.footnotes.clone_from(notes),
            ProseEvent::CrossRefsUpdated { .. } | ProseEvent::RefTargets { .. } => self.cross_refs.take(event),
            ProseEvent::HeadingsUpdated { headings } => self.headings.entries.clone_from(headings),
            ProseEvent::LinksUpdated { links } => self.links.clone_from(links),
            ProseEvent::CommentsUpdated { threads } => {
                self.comments.clone_from(threads);
                self.index_highlights();
            }
            ProseEvent::SuggestionsUpdated { mode, suggestions } => {
                self.edit_mode = *mode;
                self.suggestions.clone_from(suggestions);
                // A suggestion accepted or rejected takes its popover along.
                if let Some(hovered) = self.hovered
                    && !suggestions
                        .iter()
                        .any(|s| s.suggestion_id == hovered.suggestion_id)
                {
                    self.hovered = None;
                }
                self.index_highlights();
            }
            ProseEvent::RevealBlock { page, .. } => self.reveal_page = Some(*page),
            ProseEvent::CaretPlaced { block, offset } => self.place_caret(*block, *offset),
            ProseEvent::BlockSplit { new_block, .. } => {
                if let Some(split) = self.splitting.as_mut() {
                    split.new_block = Some(*new_block);
                }
                self.place_caret(*new_block, Pos::<DocChar>::ZERO);
            }
            ProseEvent::FindResults {
                reveal,
                matches,
                current,
            } => {
                self.find_matches = matches.clone();
                self.find_current = *current;
                self.index_highlights();
                // The author may type far from the current match: a list read
                // again after an edit moves no page.
                if *reveal == crate::message::FindReveal::Match {
                    self.reveal_current_match();
                }
            }
            ProseEvent::FindUpdated { current } => {
                self.find_current = *current;
                self.index_highlights();
                self.reveal_current_match();
            }
            ProseEvent::Misspelled { block_id, ranges } => {
                if ranges.is_empty() {
                    self.misspelled.remove(block_id);
                } else {
                    self.misspelled.insert(*block_id, ranges.clone());
                }
                // A word no longer misspelled leaves the menu.
                if self
                    .spelling
                    .as_ref()
                    .is_some_and(|open| open.block_id == *block_id && !ranges.contains(&open.range))
                {
                    self.spelling = None;
                }
                self.index_highlights();
            }
            ProseEvent::SpellingSuggestions {
                block_id,
                range,
                suggestions,
            } => {
                if let Some(open) = self.spelling.as_mut()
                    && open.block_id == *block_id
                    && open.range == *range
                {
                    open.suggestions = crate::ui::annotate::Offered::Ready(suggestions.clone());
                }
            }
            ProseEvent::BandsUpdated { bands } => self.bands = bands.clone(),
            ProseEvent::RemoteCursors { cursors } => {
                self.remote_cursors = cursors.clone();
                self.remote_at.clear();
                for cursor in cursors {
                    self.remote_at
                        .entry(cursor.position.block_id)
                        .or_default()
                        .push(cursor.clone());
                }
            }
            // A picture back to waiting lets go of its samples, so an
            // eviction frees them here too (`PROSE-FEAT-054`). None of it
            // touches what is being typed (`PROSE-UI-027`).
            ProseEvent::PictureState {
                content_hash,
                shown,
                ..
            } => match shown {
                crate::message::PictureShown::Waiting => {
                    self.pictures.remove(content_hash);
                }
                shown => {
                    self.pictures.insert(content_hash.clone(), shown.clone());
                }
            },
            // A masked cell, a refusal and an error each repaint or warn, and
            // none of them touches what is being typed (`PROSE-UI-027`). The
            // history's availability is the chrome's.
            ProseEvent::MergeConflictDetected { .. }
            | ProseEvent::DocumentRefused { .. }
            | ProseEvent::Interop(_)
            | ProseEvent::FileTitled { .. }
            | ProseEvent::UndoState { .. }
            | ProseEvent::ReplaceDone { .. }
            | ProseEvent::Error(_)
            // The chrome mirrors the values of a style, as the edit view
            // alone reads them.
            | ProseEvent::StyleValues(_)
            | ProseEvent::StyleLost(_)
            | ProseEvent::StyleDeleted(_) => {}
        }
        self.settle_bands_on(event);
    }

    /// A caret the document placed: no selection, no column kept.
    pub(super) fn place_caret(&mut self, block_id: BlockId, offset: Pos<DocChar>) {
        let before = self.cursor;
        self.cursor = Some(CursorPosition {
            block_id,
            offset,
            anchor: None,
        });
        self.caret_affinity = crate::logic::layout::run::Affinity::Downstream;
        self.x_goal = None;
        self.follow_band(before);
    }

    /// Drop the text commands the Logic thread took. A command it took
    /// as this view drew it confirms its draft entry; one it did not
    /// drops it.
    fn take_acked(
        &mut self,
        acked: ambre_core::Seq<crate::message::TextAck>,
        origin: ChangeOrigin,
    ) {
        while self.popped < acked {
            self.popped = self.popped.next();
            self.inflight.pop_front();
            if origin == ChangeOrigin::Local {
                self.draft.confirm(self.popped);
            } else {
                // The document did not do what the view drew, and the change
                // that says so moves the entries after it.
                self.draft.refuse(self.popped);
            }
        }
    }

    /// What a change did to the text.
    ///
    /// This peer's own change moves nothing: the view drew it when it sent
    /// the command. Any other change is first rewritten past the commands
    /// still in flight (`PROSE-UI-182`). It then shifts the draft and both
    /// ends of the selection, but never the anchor of a drag in flight
    /// (`PROSE-UI-028`, `PROSE-UI-152`).
    /// A deleted block drops the draft anchored in it (`PROSE-UI-143`), and
    /// the caret collapses beside it (`PROSE-UI-178`).
    ///
    /// `carry` moves a caret with nothing selected. It says on which side of a
    /// text put in at the caret the caret stays (`PROSE-UI-730`).
    fn take_text_change(
        &mut self,
        origin: ChangeOrigin,
        edits: &[TextStep],
        removed: &[BlockId],
        carry: fn(rebase::Place, &[TextStep]) -> rebase::Place,
    ) {
        let start = self.at_start();
        if origin == ChangeOrigin::Remote {
            let (inflight, edits) = rebase::transform_all(self.inflight.make_contiguous(), edits);
            self.inflight = inflight.into();
            let first = self.popped.next();
            let numbers = std::iter::successors(Some(first), |seq| Some(seq.next()));
            self.draft
                .follow(numbers.zip(self.inflight.iter().copied()));
            self.carry_told(&edits);
            // The slash moves with the text around it.
            if let Some(menu) = &mut self.slash {
                menu.origin = rebase::through_all(menu.origin, &edits);
            }
            // What a peer puts at the end of a selection stays outside it.
            let ends = self.selection().map(|(head, tail)| {
                let (start, end) = rebase::ends_through_all(head, tail, &edits);
                [(head, start), (tail, end)]
            });
            let through = |place: rebase::Place| {
                let end = ends.iter().flatten().find(|(from, _)| *from == place);
                end.map_or_else(|| carry(place, &edits), |(_, to)| *to)
            };
            if let Some(cursor) = &mut self.cursor {
                (cursor.block_id, cursor.offset) = through((cursor.block_id, cursor.offset));
                if self.dragging.is_none() {
                    cursor.anchor = cursor.anchor.map(through);
                }
            }
        }
        for gone in removed {
            if self
                .slash
                .as_ref()
                .is_some_and(|menu| menu.origin.0 == *gone)
            {
                self.slash = None;
            }
            if self.draft.touches(*gone) {
                self.draft.forget(*gone);
            }
            let Some(cursor) = &mut self.cursor else {
                continue;
            };
            if cursor.anchor.is_some_and(|(block, _)| block == *gone) {
                cursor.anchor = None;
            }
            if cursor.block_id == *gone {
                self.cursor = self.beside_deleted(*gone, removed);
                self.caret_affinity = crate::logic::layout::run::Affinity::Downstream;
                self.x_goal = None;
                self.dragging = None;
            }
        }
        self.follow_start(start);
    }
}

/// The tests of the view state and its send path.
#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
