//! The command from the UI thread or the Logic thread to `ToileState`.

use super::{
    AlignOp, Anchor, BoardEdit, Body, BoolOp, Broadcast, ClipboardPayload, CommentAnchor,
    ElementKind, ElementStyle, End, EndCaps, FindOptions, ForeignPaste, InitContent, LinkTarget,
    LookEdit, NodeId, PathType, PlaceField, PresencePayload, ReactionKind, Slide, SlideFormat,
    StatsRequestKind, StrokePoint, TextDelta, TextEdit, ThreadMessage, ToileExport, ToileImport,
    ToileImportFormat, ToileInterop, Viewport, WireEdit, ZTarget,
};
use ambre_core::Rgba;
use ambre_core::id::{Connector, Element, Frame, Id, Thread, User};
use ambre_core::index::Pos;
use ambre_core::{Authored, Instant, PageLoad};
use kurbo::{Point, Rect, Size, Vec2};

/// The family of the token a `CreateElement` carries and its
/// `ElementCreated` echoes. The view that asked claims the element it
/// created and no other (`TOILE-UI-194`).
///
/// No token is zero, so "no deferred open" is an `Option` and never a
/// reserved value. The view mints the tokens, one after another.
pub enum ElementCreation {}

impl ambre_bus::token::TokenKind for ElementCreation {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("CorrelationToken");
}

/// The family of the token a [`ToileCommand::ReadPastedText`] carries and its
/// answer echoes, so the formatting lands on the letters of its own paste.
pub enum TextPaste {}

impl ambre_bus::token::TokenKind for TextPaste {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("TextPaste");
}

/// Whether an element refuses every write (`TOILE-033`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LockState {
    #[default]
    Unlocked,
    Locked,
}

impl LockState {
    /// [`LockState::Locked`] when `locked` holds.
    #[must_use]
    pub fn locked_if(locked: bool) -> Self {
        if locked { Self::Locked } else { Self::Unlocked }
    }

    /// The flag as the board stores it.
    #[must_use]
    pub fn is_locked(self) -> bool {
        self == Self::Locked
    }
}

/// Command from the UI / Logic thread to `ToileState` (in `ambre-toile`).
/// `Debug` prints a text a user typed by its length alone.
#[derive(Clone)]
pub enum ToileCommand {
    // -- Element lifecycle --
    CreateElement {
        kind: ElementKind,
        at: Point,
        size: Size,
        content: InitContent,
        /// Optional creation-time override of the seeded `style.fill` (RGBA). The
        /// engine seeds a per-kind default style at birth (sticky = yellow,
        /// others = white). `Some(rgba)` overwrites just that fill and leaves
        /// the rest of the default alone. The Sticky tool uses it to place a
        /// note in the picked palette colour atomically (one element, one undo
        /// item). `None` keeps the per-kind default. See `toile-styles`.
        fill: Option<Rgba>,
        /// A request token the engine echoes in `ElementCreated`. The view
        /// then claims the element this command created and no other. A
        /// deferred open reads it (`TOILE-UI-194`), and so does the wait on
        /// its frame (`TOILE-UI-464`). `None` when the sender awaits no reply.
        correlate: Option<ambre_bus::token::Token<ElementCreation>>,
    },
    MoveElements {
        ids: Vec<Id<Element>>,
        delta: Vec2,
    },
    /// Align or distribute a selection (`toile-elements section 1.7`). One
    /// batch, one undo item. The handler computes every translation from the
    /// boxes of the named nodes, then writes them under a single commit. No
    /// peer therefore ever sees half an alignment.
    ///
    /// `ids` are the selected nodes, not their leaves: a group aligns by its own
    /// box and carries its subtree along. The handler skips an id nobody minted,
    /// and a locked element takes no part -- it neither moves nor counts in the
    /// union (`TOILE-234`).
    AlignElements {
        ids: Vec<Id<Element>>,
        op: AlignOp,
    },
    ResizeElement {
        id: Id<Element>,
        new: Rect,
    },
    RotateElement {
        id: Id<Element>,
        radians: ambre_core::Radians,
    },
    /// Ask for the pixels behind one or more media addresses
    /// (`toile-media`). The UI thread sends it when the walk meets a picture
    /// whose pixels it does not hold. Only what is on screen therefore crosses
    /// the bus: a board of two hundred photographs pays for the ones in view.
    ///
    /// The command only reads, and the board answers it per address with
    /// `MediaDecoded`. It answers an address the document does not carry with
    /// nothing, and the element keeps the placeholder it already paints. A
    /// thumbnail answers at once; a full picture answers once its stored file
    /// is fetched and decoded (`TOILE-IO-208`).
    RequestMedia {
        hashes: Vec<ambre_core::Validated<ambre_core::ContentHash>>,
        resolution: super::MediaResolution,
    },
    /// Write one field of the place of an element, over the box the board
    /// holds (`CHROME-688`). The other fields stay as they are, a peer's
    /// write to one of them included. One undo item.
    PlaceElement {
        id: Id<Element>,
        field: PlaceField,
    },
    /// Lay each edit over the style each element holds (`CHROME-688`). One
    /// undo item for the whole list.
    RestyleElements {
        ids: Vec<Id<Element>>,
        edits: Vec<LookEdit>,
    },
    DeleteElements {
        ids: Vec<Id<Element>>,
    },
    /// The delete half of a cut: the elements and what their copy took, the
    /// members of a frame included (`TOILE-330`).
    CutElements {
        ids: Vec<Id<Element>>,
    },
    /// Write the plaintext body of a sticky / text element
    /// (`toile-text-editing`). The inline editor commits its whole buffer as
    /// `text`, and `base` is the body it opened on. The handler merges the
    /// change from `base` to `text` into the stored body, so a peer's edit
    /// that arrived meanwhile survives (`TOILE-UI-381`). The handler rejects a
    /// non-text element id.
    SetText {
        id: Id<Element>,
        base: Body,
        text: Body,
    },
    /// Change one field of the look of whole texts (`TOILE-UI-502`). The style
    /// of each element takes it, and the runs and the paragraphs that set it
    /// otherwise give it up.
    FormatText {
        ids: Vec<Id<Element>>,
        edit: TextEdit,
    },
    /// A press on the switch of a look over whole texts. The look goes off
    /// where each of them holds it, else on for all. The board that takes the
    /// command decides, so two quick presses undo each other (`TOILE-UI-608`).
    SwitchText {
        ids: Vec<Id<Element>>,
        edit: TextEdit,
    },
    LockElements {
        ids: Vec<Id<Element>>,
        lock: LockState,
    },

    // -- Z-order (over the unified NodeId layer list,
    // `toile-elements`) --
    /// Move each node in turn, in the order given, as one undo item
    /// (`CHROME-173`). A z-order entry on a selection of many sends this.
    ReorderAll {
        nodes: Vec<NodeId>,
        to: ZTarget,
    },

    // -- Groups (`toile-groups`) --
    /// Bind a set of elements into a fresh group element (selects/transforms as
    /// one). One undo item.
    GroupElements {
        ids: Vec<Id<Element>>,
    },
    /// Drop each group's binding, re-parenting its children to the group's own
    /// parent. The children survive, and only the group nodes go away. A
    /// multi-selection is one gesture, so the whole list is one undo item
    /// (`TOILE-094`).
    UngroupElements {
        groups: Vec<Id<Element>>,
    },

    // -- Frames (`toile-frames`) --
    /// Set a frame's membership: add / remove children on the frame's `children`
    /// list. The frame itself is an ordinary element (created via
    /// `CreateElement { kind: Frame, .. }`); only its content is frame-specific.
    /// The engine keeps the `toile-frames` invariant (a child paints
    /// after its frame). One undo item.
    SetFrameChildren {
        frame: Id<Element>,
        add: Vec<Id<Element>>,
        remove: Vec<Id<Element>>,
    },
    /// Take each listed element out of the frame that holds it, whichever that
    /// is. The engine resolves the membership, because the display carries no
    /// parent-frame edge and the frame that contains a box need not be its
    /// parent (`toile-menus`). An id no frame holds is skipped. One undo item.
    RemoveFromFrames {
        ids: Vec<Id<Element>>,
    },
    /// Name a frame (`toile-frames`). The title is one LWW register, not a
    /// shared text. A title is short and written by one person at a time. Two
    /// writers converge on one whole name, never interleaving into a third
    /// (`TOILE-252`). Trimmed and cut to
    /// [`FRAME_NAME_MAX`](crate::message::FRAME_NAME_MAX) by the engine.
    /// One undo item.
    RenameFrame {
        frame: Id<Element>,
        name: String,
    },

    /// Set the board's locale, one register of `meta` (`LOCALE-001`). No
    /// element moves with it (`LOCALE-009`). An edit, so a viewer's is
    /// dropped (`LOCALE-007`).
    SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale,
    },
    /// Write the locale a new document takes from its creator (`LOCALE-019`).
    /// It opens the document, so no undo takes it back (`UNDO-032`).
    SeedDocumentLocale {
        locale: ambre_client_core::DocumentLocale,
    },
    /// Write the defaults of a new board: the grid unit of the mockup
    /// (`TOILE-UI-440`). The launcher's create path alone sends it, and an
    /// undo never retracts it.
    SeedNewDocument,
    /// Write one setting of the board, a register of `board` (`TOILE-UI-025`).
    /// An edit, so one undo item, and a viewer's is dropped.
    EditBoard(BoardEdit),

    // -- Presentation (`toile-presentation`) --
    /// Set the shared slide sequence: the frames, in playback order
    /// (`toile-presentation`). CRDT (a `LoroMovableList<Id<Frame>>`),
    /// convergent and undoable (`toile-undo`). Repeated ids are
    /// de-duplicated; a dangling `Id<Frame>` is skipped at derivation like a dangling
    /// connector (`toile-z-order`), so no frame-existence check happens
    /// here.
    SetSlideOrder {
        order: Vec<Id<Frame>>,
    },
    /// Add an empty slide after the current one: the frame that holds `near`,
    /// or the last slide of the show. `at` is where the first slide of a board
    /// is centred. One undo item, the order of the show included.
    AddSlide {
        near: Option<Id<Element>>,
        at: Point,
        format: SlideFormat,
    },
    /// Create the shape the user drew with the shape tool. One undo item, its
    /// corner and its turn included. `correlate` is echoed on `ElementCreated`.
    DrawShape {
        shape: super::DrawnShape,
        area: super::DrawnArea,
        correlate: Option<ambre_bus::Token<ElementCreation>>,
    },
    /// Create a frame where the user drew it, or where they clicked. It takes
    /// what lies wholly inside, and joins the end of a written order. One undo
    /// item. `correlate` is echoed on `ElementCreated`.
    DrawFrame {
        area: super::FrameArea,
        correlate: Option<ambre_bus::Token<ElementCreation>>,
    },
    /// Step the local playback cursor to the next / previous slide, saturating at
    /// the deck bounds (`toile-presentation`). Local only -- no CRDT
    /// delta, not an undo item.
    NextSlide,
    PrevSlide,
    /// Jump the local playback cursor to `0`-based slide index, clamped to the
    /// deck length (`toile-presentation`). Local only.
    GotoSlide(Pos<Slide>),
    /// Enter presentation (focus) mode, resetting the cursor to the first slide;
    /// `focus` drives whether the UI hides its chrome
    /// (`toile-presentation`). Local only.
    EnterPresent,
    /// Enter presentation on the slide of the frame `frame` names, or on the
    /// first slide when it names no frame of the show (`TOILE-UI-468`).
    /// Local only.
    EnterPresentAt(Id<Element>),
    /// Leave presentation mode (`toile-presentation`). Local only.
    ExitPresent,
    /// Toggle whether this viewer broadcasts its active slide index to peers
    /// (`toile-presentation`, "Follow presenter"). Local role only -- no
    /// CRDT delta. When on, the playback commands additionally emit a presence
    /// sample carrying `present_slide`.
    SetPresentBroadcast(Broadcast),
    /// Whether the next show this viewer starts is live, the Live switch of
    /// the Present menu (`TOILE-UI-494`). Local role: no delta, no sample.
    SetLiveStart(Broadcast),
    /// Follow the given presenter's broadcast playback position, or stop following
    /// with `None` (`toile-presentation`, "Follow presenter"). Local role
    /// only -- no CRDT delta. While following, an inbound presence sample from that
    /// `Id<User>` moves this viewer's active slide; a manual navigation clears the
    /// follow ("take control").
    FollowPresenter(Option<Id<User>>),
    /// Apply a char-CRDT edit to a frame's collaborative speaker notes
    /// (`toile-presentation`). Notes live in the frame element's payload as
    /// a LoroText, seeded on first edit. CRDT, convergent, one commit = one undo
    /// item. A missing / non-frame id is a rejected no-op. `delta` is measured
    /// against `base`, the note the panel held. When a peer moved the note
    /// since, the handler merges the change into the stored note instead
    /// (`TOILE-FEAT-088`).
    EditNotes {
        frame: Id<Frame>,
        base: String,
        delta: TextDelta,
    },
    /// Change one field of the layout rule of a frame (`toile-auto-layout`).
    /// A direction gives a rule to a frame that has none, and no direction
    /// clears it. Convergent and undoable; a missing / non-frame id is a
    /// rejected no-op.
    EditLayout {
        frame: Id<Element>,
        edit: super::LayoutEdit,
    },
    /// Move one element one place in the order of the frame whose rule places
    /// it (`TOILE-UI-577`). An element no rule places stays.
    StepInLayout {
        id: Id<Element>,
        step: super::RankStep,
    },

    // -- Reactions / votes (`toile-reactions`) --
    /// One press on an emoji or on the vote (`TOILE-FEAT-133`): place `kind`
    /// for the local user on each of `targets` that lacks it. When every
    /// target holds it already, take it back from all of them. The emoji and
    /// the vote each have their own entry. No undo retracts either
    /// (`TOILE-FEAT-023`).
    ToggleReaction {
        targets: Vec<Id<Element>>,
        kind: ReactionKind,
    },

    // -- Comment threads (`toile-comments`) --
    /// Open a thread at `anchor`, seeded with its first message
    /// (`TOILE-024`). The thread id is minted by the engine, so two peers
    /// commenting on one spot mint distinct threads (`TOILE-FEAT-011`). `ts` is
    /// the author's wall clock, shown to the reader and used for nothing else:
    /// the Logic thread has no clock, and a clock orders nothing
    /// (`TOILE-FEAT-012`). Outside the undo stack (`TOILE-FEAT-017`); a
    /// no-op before the session carries a `Id<User>`.
    CreateComment {
        anchor: CommentAnchor,
        body: String,
        ts: Instant<Authored>,
    },
    /// Append a message to `thread`. Same clock rule and same history exemption
    /// as [`CreateComment`](Self::CreateComment). A missing thread is a rejected
    /// no-op.
    ReplyComment {
        thread: Id<Thread>,
        body: String,
        ts: Instant<Authored>,
    },
    /// Splice the body of the author's own message `message` (its index in the
    /// thread's message list). The body is a `LoroText`, so a self-edit
    /// converges character by character (`TOILE-FEAT-013`); the delta is the
    /// `EditNotes` one. Another author's message, or a missing index, is a
    /// rejected no-op. `ts` marks the message as edited (`TOILE-FEAT-126`).
    EditComment {
        thread: Id<Thread>,
        message: Pos<ThreadMessage>,
        delta: TextDelta,
        ts: Instant<Authored>,
    },
    /// Resolve `thread`, or reopen it. Idempotent and convergent, and it
    /// destroys neither the thread nor its messages (`TOILE-FEAT-015`).
    ResolveThread {
        thread: Id<Thread>,
        state: ambre_core::ThreadState,
    },
    /// Read comments back for the panel, which holds no state of its own
    /// (`TOILE-UI-023`). `Some(thread)` reads that one thread whole and answers
    /// [`CommentThreadData`](super::ToileEvent::CommentThreadData); `None` reads the
    /// board-wide list and answers [`CommentList`](super::ToileEvent::CommentList).
    /// A pure read: no commit, no delta, no undo item.
    ReadComments {
        thread: Option<Id<Thread>>,
    },
    /// Read the board's frames back for the deck panel, which holds no state of
    /// its own (`toile-presentation`). Answers
    /// [`DeckData`](super::ToileEvent::DeckData). A pure read: no commit, no delta, no
    /// undo item.
    ReadDeck,
    /// Watch the speaker notes of a frame the panel shows, or stop with `None`
    /// (`TOILE-UI-491`): answers [`NotesChanged`](super::ToileEvent::NotesChanged)
    /// now and on each remote write. Local view state: no commit, no delta.
    WatchNotes(Option<Id<Element>>),
    /// Draw each of `frames` as a PNG at `size`, as the show paints it, each
    /// answered as one [`SlidePicture`](super::ToileEvent::SlidePicture); the
    /// converter thread rasterizes (`TOILE-UI-495`). A pure read.
    PictureSlides {
        frames: Vec<Id<ambre_core::id::Frame>>,
        size: super::SlidePictureSize,
        /// The theme of the page: the picture paints with its palette.
        theme: super::PageTheme,
    },

    // -- Charts (`ambre-spec-charts.md`) --
    /// Change a chart: one gesture, and one undo item.
    EditChart {
        id: Id<Element>,
        write: super::ChartWrite,
    },

    // -- Vector boolean ops (`toile-vector-paths`) --
    /// Combine the selected shape / path elements with a boolean rule
    /// (`toile-vector-paths`), producing one new `shape:path` element whose
    /// geometry is the result. The inputs are flattened to polygon contours and
    /// combined client-side (kurbo has no path booleans). Needs at least two
    /// unlocked elements with a closed outline; the others are ignored. A
    /// subtraction cuts the bottom one in paint order. `correlate` is echoed
    /// on `ElementCreated`. The inputs are deleted in the same commit, so the
    /// whole operation is one undo item. An empty result (fully cancelled
    /// geometry) is a no-op.
    BooleanOp {
        op: BoolOp,
        ids: Vec<Id<Element>>,
        correlate: Option<ambre_bus::Token<ElementCreation>>,
    },

    // -- Undo / redo (local-only, `toile-undo`) --
    Undo,
    Redo,

    // -- Connectors --
    CreateConnector {
        from: Id<Element>,
        from_anch: Anchor,
        to: Id<Element>,
        to_anch: Anchor,
        path_type: PathType,
        arrows: EndCaps,
    },
    RetargetConnector {
        id: Id<Connector>,
        endpoint: End,
        to: Id<Element>,
        anch: Anchor,
    },
    /// Delete elements and arrows together, as one undo item. An element goes
    /// by the rules of `DeleteElements`; a selection that holds an arrow sends
    /// this (`toile-selection`).
    DeleteNodes {
        nodes: Vec<NodeId>,
    },
    /// Set or clear the link register of one element (`toile-links`). `None`
    /// clears it. One register write and one undo item; nothing else on the
    /// element moves (`TOILE-066`, `TOILE-111`).
    SetLink {
        id: Id<Element>,
        link: Option<LinkTarget>,
    },
    /// Lay each edit over the style each arrow holds, as `RestyleElements`
    /// does for an element (`toile-connectors`). One undo item.
    RestyleConnectors {
        ids: Vec<Id<Connector>>,
        edits: Vec<LookEdit>,
    },
    /// Change how each arrow runs, or what one of its ends draws. One undo
    /// item, and one register per arrow.
    EditWires {
        ids: Vec<Id<Connector>>,
        edit: WireEdit,
    },
    /// Write an arrow's caption. The whole caption travels as `text`, with
    /// `base`, the caption the editor opened on. The handler merges the change
    /// into the `label` char-CRDT, so two peers captioning one arrow converge
    /// character by character, instead of one body winning
    /// (`toile-connectors`).
    SetConnectorLabel {
        id: Id<Connector>,
        base: String,
        text: String,
    },

    // -- Freehand --
    CommitStroke {
        points: Vec<StrokePoint>,
        style: ElementStyle,
    },

    // -- Clipboard (`toile-clipboard`) --
    /// Read the selection into a self-contained, id-free [`ClipboardPayload`]
    /// (does not mutate the doc). `ToileEvent::Clipboard` answers and echoes the
    /// ticket. Cut is the UI issuing this then `CutElements`.
    CopyElements {
        ids: Vec<Id<Element>>,
        ticket: Option<ambre_bus::CopyTicket>,
    },
    /// Read the formatted half of a text pasted into a text under edit. The
    /// markup module reads it, and [`ToileEvent::PastedText`] answers. The
    /// board does not change.
    ///
    /// [`ToileEvent::PastedText`]: crate::message::ToileEvent::PastedText
    ReadPastedText {
        token: ambre_bus::Token<TextPaste>,
        html: String,
    },
    /// Land what another application copied as one note centred on `at`, or as
    /// a picture (`TOILE-366`, `TOILE-356`). One undo item.
    PasteForeign {
        content: ForeignPaste,
        at: Point,
        /// Echoed in `ElementCreated`, so the view selects the note.
        correlate: Option<ambre_bus::Token<ElementCreation>>,
    },
    /// Make one note of each line of a note (`TOILE-360`).
    /// `ToileEvent::NoteSplit` answers. One undo item.
    SplitNote {
        id: Id<Element>,
    },
    /// Re-mint every node in `payload`, offset so `payload.origin` lands at `at`,
    /// and insert above the current top of the z-order. One undo item.
    PasteElements {
        payload: ClipboardPayload,
        at: Point,
    },
    /// Copy + paste fused into a single undo item, offset by `delta` (the
    /// alt-drag / Ctrl+D nudge).
    DuplicateElements {
        ids: Vec<Id<Element>>,
        delta: Vec2,
    },

    // -- Find (search on board, `toile-find`) --
    /// Non-mutating text search over the text-bearing elements (sticky / text
    /// bodies, frame titles); answered by `ToileEvent::FindResults`. `from` is the
    /// current match to resume from; a `Backward` direction picks the previous hit rather than
    /// the next (both wrapping). A `None` `from` starts a fresh search focusing
    /// the first hit. A `None` `query` is the emptied field, answered with no hit
    /// (`FIND-005`). No CRDT effect.
    Find {
        query: Option<ambre_bus::app::find::FindQuery<FindOptions>>,
        from: Option<Id<Element>>,
        direction: ambre_core::StepDirection,
    },

    // -- Selection aggregates for the status bar (`toile-status-bar`) --
    RequestSelectionStats {
        ids: Vec<Id<Element>>,
        kind: StatsRequestKind,
    },
    /// Ask Logic for the full display data of these ids, off-screen included
    /// (`toile-menus`, `toile-styles`, `toile-text-editing`). The UI thread's
    /// culled set omits the selection past the edge. The menu scope, the style
    /// surfaces and the inline editor read this instead of the viewport
    /// (`TOILE-UI-070`, `TOILE-UI-134`).
    RequestSelectionData {
        ids: Vec<Id<Element>>,
    },
    /// Ask Logic for every element id on the board, off-screen included, which
    /// select-all needs because the UI thread holds the culled set alone
    /// (`toile-selection`, `TOILE-UI-033`).
    RequestBoardIds,

    // -- Interop import (`toile-import-export`) --
    /// The shared import and export shape (`INTEROP-001`), answered by one
    /// [`ToileEvent::Interop`](super::ToileEvent::Interop). An import converts the bytes to an
    /// `ImportBatch` and applies it as one undo group; embedded raster media
    /// is encrypted and uploaded through the Sync media plane before the batch
    /// lands (`toile-import-export`). An export only reads: no commit, no
    /// delta, no undo item (`TOILE-IO-024`).
    Interop(ToileInterop),

    // -- Viewport (drives culling; no CRDT effect) --
    SetViewport(Viewport),

    // -- Ephemeral presence (never persisted, never in history;
    // `toile-engine`) --
    /// A local presence sample (cursor move, live-stroke sample, laser point,
    /// selection) to broadcast to peers. Produces a `SendEphemeral` payload and
    /// no CRDT delta: the local cursor is drawn by the UI itself.
    ///
    /// `now` is the UI thread's wall clock, which the Logic thread does not
    /// hold (`features/ambre-spec-toile-comments.md section 5`, the same
    /// argument). It never travels: it ages the peers this client knows about,
    /// so one that stopped sending leaves the live set (`TOILE-185`). The UI
    /// sends a sample on every gesture and a heartbeat while idle, so the clock
    /// always advances.
    Presence {
        payload: PresencePayload,
        now: Instant<PageLoad>,
    },
}

impl ambre_bus::Mutation for ToileCommand {
    fn is_mutating(&self) -> bool {
        ToileCommand::is_mutating(self)
    }

    /// The viewport fetch, the media fetch and the presence beat are lossy:
    /// the board offers each again on a later frame (`BUS-024`). Every other
    /// command carries intent. The match is exhaustive, so a new command does
    /// not build until it is classed.
    fn traffic(&self) -> ambre_bus::Traffic {
        match self {
            Self::SetViewport(_) | Self::RequestMedia { .. } | Self::Presence { .. } => {
                ambre_bus::Traffic::Lossy
            }
            Self::CreateElement { .. }
            | Self::MoveElements { .. }
            | Self::AlignElements { .. }
            | Self::ResizeElement { .. }
            | Self::PlaceElement { .. }
            | Self::RotateElement { .. }
            | Self::RestyleElements { .. }
            | Self::DeleteElements { .. }
            | Self::CutElements { .. }
            | Self::SetText { .. }
            | Self::FormatText { .. }
            | Self::SwitchText { .. }
            | Self::LockElements { .. }
            | Self::ReorderAll { .. }
            | Self::GroupElements { .. }
            | Self::UngroupElements { .. }
            | Self::SetFrameChildren { .. }
            | Self::RemoveFromFrames { .. }
            | Self::RenameFrame { .. }
            | Self::SetDocumentLocale { .. }
            | Self::SeedDocumentLocale { .. }
            | Self::SeedNewDocument
            | Self::EditBoard(..)
            | Self::SetSlideOrder { .. }
            | Self::AddSlide { .. }
            | Self::DrawFrame { .. }
            | Self::DrawShape { .. }
            | Self::NextSlide
            | Self::PrevSlide
            | Self::GotoSlide(..)
            | Self::EnterPresent
            | Self::EnterPresentAt(..)
            | Self::ExitPresent
            | Self::SetPresentBroadcast(..)
            | Self::SetLiveStart(..)
            | Self::FollowPresenter(..)
            | Self::EditNotes { .. }
            | Self::EditLayout { .. }
            | Self::EditChart { .. }
            | Self::StepInLayout { .. }
            | Self::ToggleReaction { .. }
            | Self::CreateComment { .. }
            | Self::ReplyComment { .. }
            | Self::EditComment { .. }
            | Self::ResolveThread { .. }
            | Self::ReadComments { .. }
            | Self::ReadDeck
            | Self::WatchNotes(_)
            | Self::PictureSlides { .. }
            | Self::BooleanOp { .. }
            | Self::Undo
            | Self::Redo
            | Self::CreateConnector { .. }
            | Self::RetargetConnector { .. }
            | Self::EditWires { .. }
            | Self::DeleteNodes { .. }
            | Self::SetLink { .. }
            | Self::RestyleConnectors { .. }
            | Self::SetConnectorLabel { .. }
            | Self::CommitStroke { .. }
            | Self::CopyElements { .. }
            | Self::ReadPastedText { .. }
            | Self::PasteForeign { .. }
            | Self::SplitNote { .. }
            | Self::PasteElements { .. }
            | Self::DuplicateElements { .. }
            | Self::Find { .. }
            | Self::RequestSelectionStats { .. }
            | Self::RequestSelectionData { .. }
            | Self::RequestBoardIds
            | Self::Interop(_) => ambre_bus::Traffic::Lossless,
        }
    }
}

impl ToileCommand {
    /// Bring `data`, read as `format`, onto the board at `at`.
    #[must_use]
    pub const fn import(
        format: ToileImportFormat,
        data: ambre_core::Payload<ambre_client_core::FileBytes>,
        at: Point,
    ) -> Self {
        Self::Interop(ambre_bus::interop::InteropRequest::Import(ToileImport {
            format,
            data,
            at,
        }))
    }

    /// Write the board out as `format`.
    #[must_use]
    pub const fn export(format: ToileExport) -> Self {
        Self::Interop(ambre_bus::interop::InteropRequest::Export(format))
    }

    /// Whether this command can change the board's shared CRDT state
    /// (`architecture`).
    ///
    /// This list holds only the commands documented above as local-only or
    /// read-only. Everything else counts as mutating. That is the safe
    /// direction for a UX gate. An unclassified new variant stays out of a
    /// viewer's reach rather than reaching it wrongly, and the server rejects
    /// the write regardless.
    pub fn is_mutating(&self) -> bool {
        !matches!(
            self,
            // Local playback / presentation state
            // (`toile-presentation`): no CRDT delta.
            Self::NextSlide
                | Self::PrevSlide
                | Self::GotoSlide(_)
                | Self::EnterPresent
                | Self::EnterPresentAt(_)
                | Self::ExitPresent
                | Self::SetPresentBroadcast(_)
                | Self::SetLiveStart(_)
                | Self::FollowPresenter(_)
                // Local view state and read-only queries.
                | Self::SetViewport(_)
                | Self::Find { .. }
                | Self::RequestSelectionStats { .. }
                | Self::RequestSelectionData { .. }
                | Self::RequestBoardIds
                | Self::CopyElements { .. }
                | Self::ReadPastedText { .. }
                | Self::ReadComments { .. }
                | Self::ReadDeck
                | Self::WatchNotes(_)
                | Self::PictureSlides { .. }
                | Self::RequestMedia { .. }
                // Ephemeral only: a viewer still shows a cursor
                // (`toile-presence`).
                | Self::Presence { .. }
        ) && match self {
            // An import writes and an export reads (`INTEROP-005`,
            // `INTEROP-006`).
            Self::Interop(command) => command.is_mutating(),
            _ => true,
        }
    }
}
