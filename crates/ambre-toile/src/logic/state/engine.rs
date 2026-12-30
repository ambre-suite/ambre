//! The owner type `ToileState`: its fields, the scaffolding every peer
//! writes, the constructors, the session identity and the id minting.

use std::cell::Cell;

use ambre_core::crdt::CrdtName as _;
use ambre_core::hash::HashMap;
use ambre_core::id::{Connector, Element, Frame, Id, Thread, User};
use ambre_core::{Count, Instant, PageLoad, Rgba};
use kurbo::Rect;
use loro::{ExportMode, LoroDoc, VersionVector};

use super::{BoardKey, caches, connectors, file_jobs, import, names, presentation, sharp};
use crate::logic::command::{Broadcast, PresencePayload, PresentMode, ToileError};
use crate::logic::document::schema;
use crate::logic::document::values::{NodeId, PlaybackState};
use crate::logic::index::{SpatialIndex, Viewport};
use crate::logic::text_merge::Edit;
use crate::message::IdCounter;

/// How many times the whole element map has been resolved: a cost probe
/// (`TOILE-056`).
pub enum BoardWalks {}

impl ambre_core::NarrowCount for BoardWalks {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("BoardWalkCount");
}

/// Per-document Toile engine.
pub struct ToileState {
    pub(super) doc: LoroDoc,
    pub(super) index: SpatialIndex,
    /// Rotation-expanded world AABB per element; feeds culling + connector
    /// routing. Derived, never authoritative.
    pub(super) bounds: HashMap<Id<Element>, Rect>,
    /// The outline of each element whose sides are not the sides of its box,
    /// and of no other. Derived, never authoritative: an arrow ends on it
    /// (`TOILE-370`).
    pub(super) outlines: HashMap<Id<Element>, crate::message::Outline>,
    /// The layout rule of each frame that carries one. Derived.
    pub(super) rules: HashMap<Id<Element>, crate::message::AutoLayout>,
    /// Where the rules place what their frames hold, and the size of a frame
    /// that fits its content. Derived, never stored (`TOILE-FEAT-030`). Read
    /// through [`drawn_box`](Self::drawn_box) alone.
    pub(super) solved: HashMap<Id<Element>, Rect>,
    /// The stored file each image element draws. Derived, never
    /// authoritative: an export lists its pictures off it and reads no
    /// other element (`TOILE-IO-099`).
    pub(super) pictures: HashMap<Id<Element>, ambre_core::Validated<ambre_core::ContentHash>>,
    /// The one drawing of each chart, shared by the frames that show it.
    /// Derived on read, and marked stale by a write (`TOILE-UI-604`).
    pub(super) charts: std::cell::RefCell<HashMap<Id<Element>, super::charts::DrawnChart>>,
    /// Materialized paint order, mirrored from the `layers` list.
    pub(super) layers: Vec<NodeId>,
    /// The groups and frames whose `children` list names each element, one
    /// entry per occurrence, in discovery order. Derived, never authoritative:
    /// a read skips an entry whose parent the board no longer holds, so
    /// finding an element's parent never walks the board (`TOILE-056`).
    pub(super) parents: HashMap<Id<Element>, Vec<Id<Element>>>,
    /// The reverse of `parents`: what each parent's `children` list names.
    /// A remote change to a list relinks its parent from it (`TOILE-092`).
    pub(super) members: HashMap<Id<Element>, Vec<Id<Element>>>,
    /// What the document was written since the caches last read it, noted by
    /// the subscription below.
    pub(super) touched: caches::TouchedSink,
    /// Held so the subscription lives as long as the state.
    pub(super) _watch: loro::Subscription,
    /// Every arrow's ends and reach, for the cull (`TOILE-045`). Brought in
    /// step on read from what the subscription noted, hence the `RefCell`:
    /// the derivation that reads it takes `&self`.
    pub(super) wires: std::cell::RefCell<HashMap<Id<Connector>, connectors::Wire>>,
    /// The arrows the cache dropped since the last answer named them.
    pub(super) wires_gone: std::cell::RefCell<Vec<Id<Connector>>>,
    /// How many times the whole element map has been resolved. A cost probe a
    /// test reads to show a read walks no board (`TOILE-056`); a `Cell`, since
    /// the reads that would walk take `&self`.
    pub(super) board_walks: Cell<Count<BoardWalks>>,
    /// Per-session monotonic id-minting counter.
    pub(super) counter: IdCounter,
    pub(super) peer: ambre_core::PeerId,
    /// Last viewport the UI reported; drives culling.
    pub(super) viewport: Viewport,
    /// How many viewport requests this state applied. Stamped on every frame
    /// it derives, so the view can drop a stale one (`BUS-017`).
    pub(super) viewport_version: ambre_core::Seq<ambre_bus::ViewportVersion>,
    /// Version vector already exported to Sync; deltas are `export(Updates{from})`.
    pub(super) exported_vv: VersionVector,
    /// Local-only undo/redo: undoes only this peer's operations, one
    /// item per atomic user action (one `doc.commit()` per mutating command).
    /// Each commit records its own inverse (`ambre-spec-undo.md section 3`).
    pub(super) history: ambre_crdt::history::UndoHistory,
    /// Canonical per-user identifier, seeded from `LogicEvent::SessionReady`
    /// by the dispatcher. `None` until the session carries an authenticated
    /// user. A stable `Id<User>`, NOT `peer`, which is per-session / per-device
    /// and only mints element ids. It keys this peer's own persisted reactions
    /// (`toile-reactions`) and tags outbound presence with a stable identity.
    /// Same field as `trame-engine`.
    pub(super) my_user_id: Option<Id<User>>,
    /// The signer of each PeerID whose delta the Logic thread accepted. A
    /// comment and a reaction bind to the user these resolve
    /// (`TOILE-FEAT-115`).
    pub(super) signers: ambre_crdt::authored::Signers,
    /// The PeerIDs that wrote inside each container, deletions included
    /// (audit `W703`).
    pub(super) container_writers: ambre_crdt::authored::ContainerWriters,
    /// This session's display name, seeded from `SessionReady` beside the
    /// `Id<User>` and stamped on every outbound presence sample
    /// (`TOILE-UI-076`). Cosmetic: it decides neither identity nor colour
    /// (`PRESENCE-004`).
    pub(super) my_name: Option<ambre_core::Validated<ambre_core::DisplayName>>,
    /// Remote peers' latest presence (cursors, live strokes, lasers, selections)
    /// and the local clock each was last seen at, keyed by canonical `Id<User>`.
    /// Ephemeral: never in Loro, never persisted, rebuilt from inbound samples.
    /// The local peer's own presence is not stored here (the UI draws its own
    /// cursor). The map drops a peer whose last sample is older than the TTL,
    /// which is how a departure travels with no departure signal
    /// (`TOILE-185`).
    pub(super) presence: HashMap<Id<User>, (PresencePayload, Instant<PageLoad>)>,
    /// The latest wall clock a local `Presence` command carried, and the only
    /// clock this thread has (`toile-presence`). Monotonic: it never moves
    /// backwards, whatever the machine's own clock does.
    pub(super) now: Instant<PageLoad>,
    /// Presentation (focus) mode toggle (`toile-presentation`). Local/per-viewer,
    /// never in Loro and never synced -- only the slide sequence travels.
    pub(super) present: PresentMode,
    /// Local playback cursor + focus flag. Momentary-gesture state, like
    /// [`present`](Self::present); reset on `EnterPresent`, clamped by
    /// `SetSlideOrder`.
    pub(super) playback: PlaybackState,
    /// The frame whose speaker notes the context panel shows, outside the show
    /// (`TOILE-UI-491`). Local view state, never in Loro.
    pub(super) watched_notes: Option<Id<Frame>>,
    /// "Follow presenter" broadcast toggle: when set, the playback commands
    /// additionally emit a presence sample carrying the active slide index so
    /// followers glide along. Local role, never in Loro and never synced.
    pub(super) broadcasting: Broadcast,
    /// Whether the next show starts live (`TOILE-UI-494`): the choice of the
    /// Present menu, live until the user turns it off. Local, never synced.
    pub(super) live_start: Broadcast,
    /// The presenter this viewer is following, or `None`. When `Some(u)`,
    /// an inbound presence sample from `u` that carries a `present_slide` moves this
    /// viewer's active slide; a manual navigation clears it ("take control").
    /// Local role, never in Loro and never synced.
    pub(super) following: Option<Id<User>>,
    /// Imports awaiting media-upload confirmations (`toile-media`). An
    /// import that carries raster media waits here until every blob's real
    /// blake2b returns from Sync. The whole import therefore stays one atomic
    /// undo group. Rare and short-lived; dies with the `DocState`. See
    /// `state::import`.
    pub(super) pending_imports: Vec<import::PendingImport>,
    /// The copy whose files are still to fetch, until the dispatcher takes it.
    pub(super) copied: Option<super::clip_pictures::BoardCopy>,
    /// Pastes awaiting the address of their pictures on this board
    /// (`TOILE-336`).
    pub(super) pending_pastes: Vec<super::clip_pictures::PendingPaste>,
    /// The import being applied in slices (`TOILE-IO-028`). The Logic thread
    /// resumes it one slice per pass; a command that writes the board lands it
    /// whole first. `None` while no import runs.
    pub(super) import_job: Option<Box<import::ImportJob>>,
    /// A read met a register this build cannot decode (`SCHEMA-003`). The decode
    /// helpers set it, and every import drains it. A `Cell`, because a caller
    /// reads a board through `&self` and the read is where the failure surfaces.
    ///
    /// * A flag rather than a count. Every later read meets the same unreadable
    ///   register, so a count would measure how often the board redrew.
    /// * An import drains it, a repaint never does. A register a display-only
    ///   read met first therefore reaches the user at the next import, not at
    ///   once. Late, and never wrong: the register is still unreadable.
    pub(super) undecodable: std::cell::Cell<bool>,
    /// This PeerID's counter just past its registry entry, while the entry is
    /// all the session wrote. No delta goes out for it alone; the first edit
    /// carries it (`AUTHOR-009`). Set by [`adopt_session`](Self::adopt_session).
    pub(super) entry_end: Option<ambre_core::OpCounter>,
    /// The file a converter module read for the import in flight, set by
    /// `handle_file_converted` for the length of one dispatch.
    pub(super) converted: Option<import::ConvertedFile>,
    /// The pictures whose thumbnail the converter thread decodes, by the
    /// ticket of each decode (`TOILE-IO-131`). Nothing is applied until the
    /// answer lands.
    pub(super) decoding:
        HashMap<ambre_core::Seq<crate::logic::command::Request>, import::PendingPicture>,
    /// The file reads and writes on the converter thread, by their ticket
    /// (`ARCH-129`).
    pub(super) file_jobs: file_jobs::FileJobs,
    /// The pictures shown at full resolution: their cache, and the fetches
    /// and decodes in flight (`TOILE-IO-208`).
    pub(super) sharp: sharp::SharpPictures,
}

/// Write a merge's edits into the text it was computed against, in order. The
/// merge already knows which characters change, so the text is spared the
/// whole-body diff `LoroText::update` would run (`TOILE-UI-383`).
///
/// # Errors
///
/// The first edit the text refuses. Every position was computed against the
/// text as read, so a refusal means it changed between the read and the write.
pub(super) fn write_edits(text: &loro::LoroText, edits: &[Edit]) -> loro::LoroResult<()> {
    for e in edits {
        if !e.delete.is_zero() {
            text.delete(e.at.to_usize(), e.delete.to_usize())?;
        }
        if !e.insert.is_empty() {
            text.insert(e.at.to_usize(), &e.insert)?;
        }
    }
    Ok(())
}

/// The board background the scaffolding stores: a dark grey, opaque.
pub(super) const BOARD_BG: Rgba = Rgba::from_bits(0x1E1E_1EFF);
// No build drew that grey, so it reads as the ground of the theme
// (`TOILE-UI-430`). The scaffold keeps it: its bytes are its identity
// (`TOILE-265`).

/// The grid unit a new board takes, as the mockup draws it (`TOILE-UI-440`).
/// The scaffold keeps its own unit, frozen with its bytes (`TOILE-265`).
pub(super) const NEW_GRID_UNIT: ambre_core::Px<ambre_core::Board> =
    ambre_core::Px::<ambre_core::Board>::new(20.0);

/// The board scaffolding, which every peer writes on open, before any edit.
pub(super) fn write_scaffold(doc: &LoroDoc) {
    let board = names::board(doc);
    let _ = board.insert(BoardKey::BgColor, i64::from(BOARD_BG.bits()));
    let _ = board.insert(BoardKey::GridSize, 32.0);
    let _ = board.insert(BoardKey::GridSnap, false);
    // The presentation defaults sit in a root map, so they are registers on
    // a container every peer already addresses (`TOILE-029`).
    presentation::seed_presentation_config(doc);
    // The schema version is board scaffolding too, and it rides the same
    // commit so no board ever persists without it (`SCHEMA-004`).
    schema::stamp(doc);
}

/// The identity the scaffolding is written under: a hash of the scaffolding
/// this build writes (`TOILE-265`). Two builds that scaffold alike share it,
/// and two that differ never write two changes under one identifier.
#[expect(
    clippy::expect_used,
    reason = "a fresh document with no op takes a peer id and exports"
)]
pub(super) fn scaffold_identity() -> ambre_core::PeerId {
    static PEER: std::sync::OnceLock<ambre_core::PeerId> = std::sync::OnceLock::new();
    *PEER.get_or_init(|| {
        let scratch = LoroDoc::new();
        scratch
            .set_peer_id(0)
            .expect("a fresh document takes a peer id");
        write_scaffold(&scratch);
        scratch.commit();
        let bytes = scratch
            .export(ExportMode::all_updates())
            .expect("a fresh document exports");
        ambre_core::schema::scaffold_peer(&bytes)
    })
}

impl Default for ToileState {
    fn default() -> Self {
        Self::new()
    }
}

impl ToileState {
    pub fn new() -> Self {
        Self::from_doc(LoroDoc::new())
    }

    /// The whole document as one value, for a test that compares the board
    /// before a command and after its undo (`CHROME-173`). Only the host
    /// view tests call it, so wasm leaves it out.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn deep_value(&self) -> loro::LoroValue {
        self.doc.get_deep_value()
    }

    /// A board with a **pinned** CRDT identity and commit clock, so the same
    /// command sequence produces the same bytes twice (`FIXTURE-001`).
    ///
    /// This constructor closes two of the three entropy sources of a Toile
    /// document. The third, `document_id`, belongs to the caller, who hands it
    /// to [`export_ambre_plaintext`](Self::export_ambre_plaintext).
    ///
    /// * **`PeerID`** -- `LoroDoc::new()` draws one at random. Construction
    ///   caches `peer` and mints it into every [`Id<Element>`] /
    ///   [`Id<Connector>`], so an unpinned peer changes the board's *content*, not
    ///   merely its encoding.
    /// * **Commit timestamps** -- Loro records one per commit unless told not to.
    ///
    /// Both land before the board-scaffolding commit of [`new`](Self::new).
    /// That commit alone runs under the shared scaffolding identity, and
    /// `peer` owns every op after it (`TOILE-265`).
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
        // `set_peer_id` before any op: every minted element id captures it.
        doc.set_peer_id(peer.get())
            .expect("a fresh LoroDoc accepts a peer id");
        // No wall clock in the ops: a recorded timestamp would differ between two
        // runs of the same generator and defeat the byte diff of `fixtures`.
        doc.set_record_timestamp(false);
        Self::from_doc(doc)
    }

    /// Shared body of [`new`](Self::new) and [`with_peer`](Self::with_peer): the
    /// board scaffolding and every derived cache, over a `LoroDoc` the caller has
    /// already configured.
    #[expect(
        clippy::expect_used,
        reason = "a document outside a transaction takes a peer id"
    )]
    fn from_doc(doc: LoroDoc) -> Self {
        let peer = doc.peer_id();
        // Every peer writes the scaffolding as one shared identity, so every
        // copy is one change. Under the board's own identity, a reader that has
        // sent nothing would import each change against the whole history
        // (`TOILE-265`).
        doc.set_peer_id(scaffold_identity().get())
            .expect("a document outside a transaction takes a peer id");
        write_scaffold(&doc);
        doc.commit();
        doc.set_peer_id(peer)
            .expect("a document outside a transaction takes a peer id");
        Self::assemble(doc)
    }

    /// The board over `doc` as it stands, with every cache empty: the part of
    /// [`from_doc`](Self::from_doc) that writes nothing.
    pub(super) fn assemble(doc: LoroDoc) -> Self {
        // A mark needs its rule before the first write, and the rules are no
        // part of the document (`TOILE-327`).
        crate::logic::document::body_marks::configure(&doc);
        let peer = doc.peer_id();
        // Open the history AFTER the initial commit. The board scaffolding is
        // document setup, not a user edit, so it must not sit on the stack.
        // The defaults of a new board stay off it too (`TOILE-UI-440`).
        // Every comment write stays off the stack (`TOILE-FEAT-017`): undo
        // reverts what the user drew, never a message a teammate has read. The
        // registry entry stays off it too (`AUTHOR-009`), as for every
        // application.
        let history = ambre_crdt::history::UndoHistory::watch(
            &doc,
            &[
                ambre_core::crdt::CommitOrigin::Comment,
                ambre_core::crdt::CommitOrigin::Load,
            ],
            None,
        );
        let (touched, watch) = caches::watch(&doc);
        Self {
            doc,
            index: SpatialIndex::default(),
            bounds: HashMap::default(),
            outlines: HashMap::default(),
            rules: HashMap::default(),
            solved: HashMap::default(),
            pictures: HashMap::default(),
            charts: std::cell::RefCell::default(),
            layers: Vec::new(),
            parents: HashMap::default(),
            members: HashMap::default(),
            touched,
            _watch: watch,
            wires: std::cell::RefCell::default(),
            wires_gone: std::cell::RefCell::default(),
            board_walks: Cell::new(Count::<BoardWalks>::ZERO),
            counter: IdCounter::ZERO,
            peer: ambre_core::PeerId::new(peer),
            viewport: Viewport::default(),
            viewport_version: ambre_core::Seq::ZERO,
            exported_vv: VersionVector::default(),
            history,
            my_user_id: None,
            signers: ambre_crdt::authored::Signers::default(),
            container_writers: ambre_crdt::authored::ContainerWriters::default(),
            my_name: None,
            presence: HashMap::default(),
            now: Instant::<PageLoad>::new(0.0),
            present: PresentMode::Editing,
            playback: PlaybackState::default(),
            watched_notes: None,
            broadcasting: Broadcast::Private,
            live_start: Broadcast::Broadcasting,
            following: None,
            pending_imports: Vec::new(),
            copied: None,
            pending_pastes: Vec::new(),
            import_job: None,
            undecodable: std::cell::Cell::new(false),
            entry_end: None,
            converted: None,
            decoding: HashMap::default(),
            file_jobs: file_jobs::FileJobs::default(),
            sharp: sharp::SharpPictures::default(),
        }
    }

    // -- session identity -------------------------------------------------

    /// Look at the part of the board the view of `shown` looks at, and count
    /// its pictures on. This state replaces that one under the same view,
    /// which drops a picture older than the last it took (`AUTHOR-055`).
    pub fn follow_view(&mut self, shown: &Self) {
        self.viewport = shown.viewport;
        self.viewport_version = shown.viewport_version;
    }

    /// Write under the session identity Sync issued for this board
    /// (`AUTHOR-002`), and write its registry entry first (`AUTHOR-009`).
    ///
    /// The export cursor moves past everything the board held before. Those
    /// operations are not this session's to send (`AUTHOR-008`). The entry is
    /// written now, before any edit opens an undo group it would split. Every
    /// id minted from here on carries the new PeerID. `false` when the CRDT
    /// engine refused the identity, and then nothing changed.
    pub fn adopt_session(
        &mut self,
        peer: ambre_core::PeerId,
        entry: ambre_core::PeerEntry,
    ) -> bool {
        self.doc.commit();
        if let Err(e) = self.doc.set_peer_id(peer.get()) {
            tracing::error!("Toile: the session identity was refused: {e:?}");
            return false;
        }
        self.peer = peer;
        self.exported_vv = self.doc.oplog_vv();
        self.entry_end = match self
            .doc
            .get_map(ambre_core::crdt::FoundationRoot::Peers.as_str())
            .insert(ambre_core::PeerKey::of(peer).as_str(), entry.to_bytes())
        {
            Ok(()) => {
                self.doc.commit_with(
                    loro::CommitOptions::new()
                        .origin(ambre_core::crdt::CommitOrigin::Peers.as_str()),
                );
                self.doc
                    .oplog_vv()
                    .get(&peer.get())
                    .copied()
                    .map(ambre_core::OpCounter::new)
            }
            Err(e) => {
                tracing::error!("Toile: the registry entry was refused: {e:?}");
                None
            }
        };
        true
    }

    /// Seed the canonical `Id<User>` from `LogicEvent::SessionReady`. Called
    /// by the dispatcher once the session carries an authenticated user;
    /// idempotent (a re-login with the same account is a no-op). Keys this
    /// peer's reactions (`toile-reactions`) and tags outbound presence.
    pub fn set_user_id(&mut self, user_id: Id<User>) {
        self.my_user_id = Some(user_id);
    }

    /// The canonical `Id<User>` for this session, when a user has signed in.
    pub fn user_id(&self) -> Option<Id<User>> {
        self.my_user_id
    }

    /// Seed this session's display name, from the same `SessionReady` that
    /// carries the `Id<User>`. It rides every outbound presence sample so a
    /// collaborator reads a name rather than a hex prefix (`TOILE-UI-076`), and
    /// it decides nothing (`PRESENCE-004`).
    pub fn set_display_name(&mut self, name: ambre_core::Validated<ambre_core::DisplayName>) {
        self.my_name = Some(name);
    }

    /// Whether this viewer shares its playback position. Test / integration
    /// accessor.
    pub fn broadcast(&self) -> Broadcast {
        self.broadcasting
    }

    /// The presenter this viewer is currently following, if any. Test /
    /// integration accessor.
    pub fn following(&self) -> Option<Id<User>> {
        self.following
    }

    // -- id minting -----------------------------------------------------

    /// The next id part of this session. A session past `u32::MAX` mints
    /// nothing: a repeated id would overwrite the element that holds it.
    fn next_counter(&mut self) -> Result<IdCounter, ToileError> {
        let next = self.counter.next().ok_or(ToileError::IdsExhausted)?;
        self.counter = next;
        Ok(next)
    }

    pub(super) fn mint_element_id(&mut self) -> Result<Id<Element>, ToileError> {
        Ok(Id::<Element>::mint_from(self.peer, self.next_counter()?))
    }

    pub(super) fn mint_connector_id(&mut self) -> Result<Id<Connector>, ToileError> {
        Ok(Id::<Connector>::mint_from(self.peer, self.next_counter()?))
    }

    pub(super) fn mint_chart_line(&mut self) -> Result<Id<ambre_core::id::ChartLine>, ToileError> {
        Ok(Id::mint_from(self.peer, self.next_counter()?))
    }

    pub(super) fn mint_thread_id(&mut self) -> Result<Id<Thread>, ToileError> {
        Ok(Id::<Thread>::mint_from(self.peer, self.next_counter()?))
    }
}
