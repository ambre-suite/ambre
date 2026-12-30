//! The per-document Prose engine on the Logic thread
//! (`features/ambre-spec-prose-engine.md`).
//!
//! It owns the single-document `LoroDoc`, the local undo history, the decrypted
//! picture cache and the export cursor. It turns a typed [`ProseCommand`] into a
//! [`ProseOutcome`], that is display events plus CRDT and ephemeral bytes. The
//! `LoroDoc` never leaves this thread; it exits only as bytes (`PROSE-001`).
//!
//! **The state names no channel.** It holds no sender, no `SyncCommand` and no
//! incoming event type. A handler answers with a value and the `ambre-logic`
//! dispatcher fans it out (`PROSE-024`). A connection change, a sharing change
//! and a revoked member are not document content and never reach this state at
//! all (`PROSE-063`).
//!
//! **Engine-core scope** (`ARCH P2`). The document model: text, blocks, marks
//! and nesting, the tables, plus the remote, snapshot, presence and picture
//! paths. The comments, the interop filters and the find machinery each land
//! with their own Story (`ambre-roadmap.md` E5).

use super::roots::Roots;
use super::{catchup, conversion, find, ids, pictures, sliced, spelling, suggestions, touched};
use crate::logic::layout::reflow::Paginator;
use crate::logic::layout::run::LayoutVersion;
use crate::logic::outcome::{ProseOutcome, block_id};
use crate::message::{Page, ProseError, ProseEvent, ProseRefusal, RefusedAction};
use crate::{logic::document, logic::document::mark, logic::document::schema};
use ambre_core::Count;
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Id, User};
use ambre_core::index::{Len, Span};
use loro::{ExportMode, LoroDoc, TreeID, VersionVector};
use std::collections::HashMap;

/// How many font faces a document measures on (`PROSE-115`).
pub enum Faces {}

impl ambre_core::NarrowCount for Faces {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("FaceCount");
}

/// The pages a layout carries before the view asks for any (`PROSE-125`).
pub const WINDOW_PAGES: Len<Page> = Len::<Page>::new(8);

/// The pages carried on each side of a block the view reveals
/// (`PROSE-UI-212`).
pub const WINDOW_MARGIN: Len<Page> = Len::<Page>::new(4);

ambre_core::define_flag! {
    /// Whether this session owes a newcomer its presence.
    pub(super) enum Greeting {
        /// Every session met has heard from this one.
        Given,
        /// A session joined that has not heard from this one yet.
        Owed,
    }
}

/// What a layout handed to the view was computed from. Two layouts of one
/// basis are the same picture.
#[derive(Debug, PartialEq)]
pub(super) struct LayoutBasis {
    /// The document's state.
    pub(super) frontiers: loro::Frontiers,
    /// How many faces the layout was shaped on.
    pub(super) faces: Count<Faces>,
    /// The pages it carries.
    pub(super) window: Span<Page>,
    /// The width of the flow it shows, `None` for the pages.
    pub(super) flow: Option<ambre_core::Px<ambre_core::Doc>>,
    /// What the punctuation the reader types becomes.
    pub(super) punctuation: ambre_client_core::TypedPunctuation,
    /// The name the title field shows.
    pub(super) name: Option<ambre_core::Validated<ambre_core::Name>>,
}

/// What a layout re-measures after an edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Remeasure {
    /// A block, a setting or a sheet moved: every rule is read again.
    Structure,
    /// Text alone was typed or erased.
    Text,
}

/// Whether a paged layout stamps its page count into the word count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stamp {
    /// A layout taken: the count becomes its own (`PROSE-FEAT-126`).
    Pages,
    /// A catch-up at a recount, which keeps the count (`PROSE-FEAT-125`).
    Nothing,
}

/// The per-document Prose engine.
pub struct ProseState {
    /// The CRDT, private and named by no public signature (`PROSE-001`).
    pub(super) doc: LoroDoc,
    /// Local-only undo and redo: it retracts this peer's operations alone, one
    /// item per atomic user action. Each commit records its own inverse
    /// (`ambre-spec-undo.md section 3`).
    pub(super) history: ambre_crdt::history::UndoHistory,
    /// The decoded pictures, by address, under a cap in decoded bytes.
    /// Session state: it never enters the document (`PROSE-044`) and it dies
    /// with the tab.
    pub(super) pictures: crate::logic::document::picture::PictureCache,
    /// The requests the media flow owes the Sync worker, until the Logic
    /// dispatcher drains them.
    pub(super) media_outbox: Vec<crate::message::MediaRequest>,
    /// The block this session's caret last sat in, as its caret samples
    /// said. Session state, never in the document.
    pub(super) caret: Option<TreeID>,
    /// What each request in flight waits for, by its id.
    pub(super) in_flight: HashMap<ambre_core::Seq<ambre_bus::rest::Request>, pictures::InFlight>,
    /// The picture decodes the converter thread owes this document, by ticket,
    /// each with the address it decodes (`PROSE-FEAT-330`).
    pub(super) decoding: HashMap<
        ambre_core::Seq<ambre_bus::rest::Request>,
        ambre_core::Validated<ambre_core::ContentHash>,
    >,
    /// The picture decodes the Logic dispatcher hands the converter thread,
    /// until it drains them.
    pub(super) decode_outbox: Vec<(
        ambre_core::Seq<ambre_bus::rest::Request>,
        ambre_convert::Conversion,
    )>,
    /// The reader's spelling session: never in the document
    /// (`PROSE-FEAT-106`).
    pub(super) spelling: spelling::Spelling,
    /// The version vector already exported to Sync. A delta is every operation
    /// past it (`PROSE-050`, `PROSE-098`).
    pub(super) last_exported_vv: VersionVector,
    /// This document's own peer id, cached at construction.
    pub(super) peer: ambre_core::PeerId,
    /// The canonical per-user identifier, seeded from `SessionReady` by the
    /// dispatcher. A stable `Id<User>`, never the per-session peer id.
    pub(super) my_user_id: Option<Id<User>>,
    /// The document this state holds, which a copied picture names.
    pub(super) document: Option<Id<ambre_core::id::Document>>,
    /// The copy whose files the Logic dispatcher owes a fetch.
    pub(super) copied: Option<super::clipboard::PictureCopy>,
    /// The pastes whose pictures are being stored.
    pub(super) pasting: Vec<super::clipboard::PendingPaste>,
    /// The drops of pictures whose uploads have not all answered.
    pub(super) dropping: Vec<super::dropped::PendingDrop>,
    /// The signer of each PeerID whose delta the Logic thread accepted
    /// (`AUTHOR-040`). A reply
    /// and a suggestion bind to the user these resolve (`PROSE-FEAT-358`).
    pub(super) signers: ambre_crdt::authored::Signers,
    /// The PeerIDs that wrote inside each container, deletions included
    /// (audit `W703`).
    pub(super) container_writers: ambre_crdt::authored::ContainerWriters,
    /// This session's display name, stamped on every outbound presence sample.
    /// Cosmetic: it decides neither identity nor colour (`PRESENCE-004`).
    pub(super) my_name: Option<ambre_core::Validated<ambre_core::DisplayName>>,
    /// The name the user gave the document, as the page last told it. State
    /// of the session: the document holds no copy (`PROSE-FEAT-487`).
    pub(super) document_name: Option<ambre_core::Validated<ambre_core::Name>>,
    /// The threads the last whole-text walk found with no mark. A keystroke
    /// does not walk the text again for them (`comments::refresh_anchors`).
    pub(super) orphans: std::collections::HashSet<Id<ambre_core::id::Comment>>,
    /// Whether this session turns typing and deleting into suggestions.
    /// Per session, never shared (`features/ambre-spec-prose-engine.md`).
    pub(super) edit_mode: crate::message::EditMode,
    /// The suggestion the next adjacent edit joins (`PROSE-FEAT-085`).
    pub(super) burst: Option<suggestions::Burst>,
    /// Every remote peer's latest caret and self-asserted name, keyed by the
    /// Sync-resolved `Id<User>`. Ephemeral: never in the CRDT, never persisted
    /// (`PROSE-058`). The name is cosmetic and decides nothing
    /// (`PRESENCE-004`).
    pub(super) presence: HashMap<Id<User>, super::presence::PeerCaret>,
    /// Every user with a session open on this document, as far as this peer
    /// knows. A user joins on any frame that decodes and leaves on the relay's
    /// word alone (`PRESENCE-014`). Apart from `presence`, which holds the
    /// users with a caret alone.
    pub(super) live: std::collections::HashSet<Id<User>>,
    /// This session's last presence sample, re-sent to a newcomer.
    pub(super) last_frame: Option<ambre_core::Payload<ambre_core::EphemeralBytes>>,
    /// Whether a newcomer has not heard from this session yet.
    pub(super) owe_greeting: Greeting,
    /// The paginator, built on the first layout asked for. It is the one place
    /// the document is measured, for the screen and for export alike
    /// (`PROSE-064`). It lives here so measuring runs where the document does
    /// (`PROSE-010`).
    pub(super) paginator: Option<Paginator>,
    /// The flow a narrow canvas reads, beside the paged layout
    /// (`PROSE-UI-354`). Built when the view asks for one, dropped when it
    /// asks for the pages again. It measures for the screen alone: every page
    /// number comes from [`Self::paginator`] (`PROSE-UI-357`).
    pub(super) flow: Option<Paginator>,
    /// The width of the flow the view asked for, `None` for the pages.
    pub(super) flow_width: Option<ambre_core::Px<ambre_core::Doc>>,
    /// What the punctuation the reader types becomes, a setting of their
    /// account (`PROSE-FEAT-473`).
    pub(super) punctuation: ambre_client_core::TypedPunctuation,
    /// The blocks written since the paged layout was last laid out, while
    /// the view read a flow (`PROSE-UI-363`).
    pub(super) paged_dirty: std::collections::HashSet<TreeID>,
    /// What the edits pending for the paged layout ask it to re-measure.
    pub(super) paged_edit: Remeasure,
    /// The font faces every peer holds (`PROSE-114`). A measurer discovers
    /// none on its own, so these are the whole of what pagination shapes on.
    /// They arrive from the Main thread, which is the only one that can fetch
    /// (`LogicCommand::LoadFonts`). Each is a handle on the one copy the
    /// thread holds, so a document costs no face of its own (`CANVAS-097`).
    pub(super) faces: Vec<ambre_draw::FontFace>,
    /// What the last layout handed to the view was computed from: the
    /// document's state and how many faces it was shaped on. A layout from the
    /// same basis is the same picture, so it is not handed over twice.
    pub(super) handed: Option<LayoutBasis>,
    /// The pages the view last asked for (`PROSE-125`).
    pub(super) window: Span<Page>,
    /// The version stamped on the last layout handed over. It only grows, even
    /// across a snapshot import that rebuilds the paginator: the view drops a
    /// layout older than the one it holds (`PROSE-UI-016`).
    pub(super) handed_version: ambre_core::Seq<LayoutVersion>,
    /// The layouts handed over that the view may still hold. This thread
    /// frees each one once the view has let go of it, so the view never
    /// pays for freeing a whole layout (`PROSE-UI-205`).
    pub(super) in_view: Vec<std::sync::Arc<crate::logic::layout::run::ShapedLayout>>,
    /// Where the ids of notes, threads, replies and suggestions come from:
    /// fresh on a live document, a sequence on a pinned one (`FIXTURE-002`).
    pub(super) ids: ids::IdSource,
    /// The five figures as last answered (`PROSE-FEAT-018`). Session state:
    /// the counts move on a recount and the page count on a layout, and
    /// neither ever reaches the document.
    pub(super) word_count: crate::message::WordCount,
    /// The open search, if any. Session state: it never enters the document
    /// and no other peer sees it (`FIND-001`, `PROSE-FEAT-148`).
    pub(super) find: Option<find::FindSession>,
    /// This peer's own operation counter when the last-modified stamp was
    /// last written. A stamp is owed only past it (`PROSE-FEAT-066`).
    pub(super) stamped_counter: ambre_core::OpCounter,
    /// The blocks written to since the last layout, whoever wrote them.
    pub(super) touched: touched::Touched,
    /// The cells last reported as hiding a text under a merge
    /// (`PROSE-FEAT-493`).
    pub(super) masked: Vec<TreeID>,
    /// The paragraphs that took back a letter a peer hid, in a write the
    /// relay has not received yet (`PROSE-UI-598`).
    pub(super) kept: Vec<TreeID>,
    /// The roots the document holds, so a read opens none it lacks
    /// (`PROSE-142`).
    pub(super) roots: Roots,
    /// The changes the view has not drawn yet, and what it drew for the
    /// command in dispatch (`catchup`).
    pub(super) catchup: catchup::CatchUp,
    /// The values the open edit view shows, which a remote change reads
    /// again. Session state: `None` while no edit view is open.
    pub(super) shown_style: Option<crate::message::StyleShown>,
    /// The format a lay writes, as the last take read it (`PROSE-FEAT-466`).
    /// Session state: it never enters the document.
    pub(super) copied_format: Option<super::format_copy::CopiedFormat>,
    /// What a converter module read for the command in flight, set by
    /// `handle_conversion` for the length of one dispatch.
    pub(super) converted: Option<conversion::ConvertedInput>,
    /// The file reads and writes the converter thread runs for this document
    /// (`ARCH-122`). Session state: it never enters the document.
    pub(super) file_jobs: conversion::FileJobs,
    /// The import or the export being applied one slice per pass, if one
    /// runs (`PROSE-IO-048`). Session state: it never enters the document.
    pub(super) conversion: Option<sliced::Job>,
    /// An import waiting for the addresses of its pictures
    /// (`PROSE-FEAT-319`).
    pub(super) uploading: Option<pictures::Uploading>,
    /// An export waiting for the bytes of its pictures (`PROSE-IO-007`).
    pub(super) fetching: Option<pictures::Fetching>,
    /// The conversions whose media answered while another conversion ran.
    /// Each starts once the one before it ends.
    pub(super) queued: std::collections::VecDeque<pictures::Queued>,
    /// This PeerID's counter just past its registry entry, while the entry is
    /// all the session wrote. No delta goes out for it alone; the first edit
    /// carries it (`AUTHOR-009`). Set by [`adopt_session`](Self::adopt_session).
    pub(super) entry_end: Option<ambre_core::OpCounter>,
}

/// The document scaffolding, which every peer writes on open, before any edit.
/// `None` when the CRDT engine refused a write.
fn write_scaffold(doc: &LoroDoc) -> Option<()> {
    document::seed(doc)?;
    // The version is scaffolding too, and rides the same commit, so no
    // document ever persists without it (`SCHEMA-004`, `PROSE-028`).
    schema::stamp(doc);
    Some(())
}

/// The identity the scaffolding is written under: a hash of the scaffolding
/// this build writes (`PROSE-129`). Two builds that scaffold alike share it,
/// and two that differ never write two changes under one identifier.
pub(super) fn scaffold_identity() -> Option<ambre_core::PeerId> {
    static PEER: std::sync::OnceLock<Option<ambre_core::PeerId>> = std::sync::OnceLock::new();
    *PEER.get_or_init(|| {
        let scratch = LoroDoc::new();
        scratch.set_peer_id(0).ok()?;
        ProseState::prepare(&scratch);
        write_scaffold(&scratch)?;
        scratch.commit();
        let bytes = scratch.export(ExportMode::all_updates()).ok()?;
        Some(ambre_core::schema::scaffold_peer(&bytes))
    })
}

impl ProseState {
    /// A fresh document: the registers, the mark registry, and the one root
    /// paragraph the tree is never without (`PROSE-027`).
    ///
    /// `None` when the CRDT engine refused the scaffolding. A caller that meets
    /// it holds no document, which is the honest answer: opening a half-seeded
    /// one would break `PROSE-027` on the first read.
    #[must_use]
    pub fn new() -> Option<Self> {
        Self::from_doc(LoroDoc::new(), ids::IdSource::Random)
    }

    /// A document with a **pinned** CRDT identity and commit clock, so the same
    /// command sequence produces the same bytes twice (`FIXTURE-001`).
    ///
    /// **Never for a live document.** Two concurrent writers sharing a peer id
    /// mint conflicting operation ids and corrupt the history. This exists for
    /// single-owner, offline, host-side reproduction. The client path is
    /// [`new`](Self::new).
    #[must_use]
    pub fn with_peer(peer: ambre_core::PeerId) -> Option<Self> {
        let doc = LoroDoc::new();
        // Before any operation: every block the tree mints captures it. The
        // scaffolding is written under the identity every peer shares
        // (`PROSE-129`), so it is the same bytes whatever `peer` is.
        doc.set_peer_id(peer.get()).ok()?;
        // No wall clock in the operations: a recorded timestamp would differ
        // between two runs of the same generator.
        doc.set_record_timestamp(false);
        // The ids the engine mints are pinned by the same peer.
        Self::from_doc(doc, ids::IdSource::seeded(peer))
    }

    /// The shared body of the two constructors, over a `LoroDoc` the caller has
    /// already configured.
    fn from_doc(doc: LoroDoc, ids: ids::IdSource) -> Option<Self> {
        Self::filled(doc, ids, |doc| {
            let peer = doc.peer_id();
            // Every peer writes the scaffolding as one shared identity, so
            // every copy is one change, the root paragraph included. Under the
            // document's own identity, a reader that has sent nothing would
            // import each change against the whole history (`PROSE-129`).
            doc.set_peer_id(scaffold_identity()?.get()).ok()?;
            write_scaffold(doc)?;
            doc.commit();
            doc.set_peer_id(peer).ok()
        })
    }

    /// The state over `doc`, once `fill` gave it its first content.
    pub(super) fn filled(
        doc: LoroDoc,
        ids: ids::IdSource,
        fill: impl FnOnce(&LoroDoc) -> Option<()>,
    ) -> Option<Self> {
        Self::prepare(&doc);
        // Before the scaffolding: the set notes every root from the first
        // commit on (`PROSE-142`).
        let roots = Roots::watch(&doc);
        let peer = doc.peer_id();
        fill(&doc)?;
        // The history opens after the scaffolding commit: seeding a document
        // is not a user edit and must not sit on the stack. Neither is loading
        // one. A full-state read drops the paragraph this peer grew on
        // opening, and that write lands after this history exists. Excluded by
        // origin, an undo on a restored document retracts the author's own
        // edits and never the load (`UNDO-001`). A removal for good is no
        // gesture either (`PROSE-121`), and the registry entry stays off the
        // stack as for every application (`AUTHOR-009`). An undo of a block's
        // creation hides the block, so its redo shows the same one
        // (`PROSE-134`).
        let history = ambre_crdt::history::UndoHistory::watch(
            &doc,
            &[
                ambre_core::crdt::CommitOrigin::Load,
                ambre_core::crdt::CommitOrigin::Stamp,
                ambre_core::crdt::CommitOrigin::Comment,
                ambre_core::crdt::CommitOrigin::Sweep,
            ],
            Some(document::hiding()),
        );
        let stamped_counter =
            ambre_core::OpCounter::new(doc.oplog_vv().get(&peer).copied().unwrap_or(0));
        // After the scaffolding: a document never laid out measures whole.
        let touched = touched::Touched::watch(&doc);
        Some(Self {
            doc,
            history,
            pictures: crate::logic::document::picture::PictureCache::default(),
            media_outbox: Vec::new(),
            caret: None,
            in_flight: HashMap::new(),
            decoding: HashMap::new(),
            decode_outbox: Vec::new(),
            spelling: spelling::Spelling::default(),
            last_exported_vv: VersionVector::default(),
            peer: ambre_core::PeerId::new(peer),
            my_user_id: None,
            document: None,
            copied: None,
            pasting: Vec::new(),
            dropping: Vec::new(),
            signers: ambre_crdt::authored::Signers::default(),
            container_writers: ambre_crdt::authored::ContainerWriters::default(),
            my_name: None,
            document_name: None,
            orphans: std::collections::HashSet::new(),
            edit_mode: crate::message::EditMode::Editing,
            burst: None,
            presence: HashMap::new(),
            live: std::collections::HashSet::new(),
            last_frame: None,
            owe_greeting: Greeting::Given,
            paginator: None,
            flow: None,
            flow_width: None,
            punctuation: ambre_client_core::TypedPunctuation::default(),
            paged_dirty: std::collections::HashSet::new(),
            paged_edit: Remeasure::Text,
            faces: Vec::new(),
            handed: None,
            window: WINDOW_PAGES.span(),
            handed_version: ambre_core::Seq::ZERO,
            in_view: Vec::new(),
            ids,
            word_count: crate::message::WordCount::default(),
            find: None,
            stamped_counter,
            touched,
            masked: Vec::new(),
            kept: Vec::new(),
            roots,
            catchup: catchup::CatchUp::default(),
            shown_style: None,
            copied_format: None,
            converted: None,
            file_jobs: conversion::FileJobs::default(),
            conversion: None,
            uploading: None,
            fetching: None,
            queued: std::collections::VecDeque::new(),
            entry_end: None,
        })
    }

    /// The two settings a document needs before its first operation, and after
    /// every import: the mark registry and the tree's ordering.
    ///
    /// Both are configuration rather than content, so a document that arrives
    /// as bytes carries neither and this re-applies them.
    pub(super) fn prepare(doc: &LoroDoc) {
        mark::configure(doc);
        // A move addresses a sibling position, which Loro answers only with the
        // fractional index enabled. Without it `MoveBlock` could not place a
        // block after another one.
        document::blocks(doc).enable_fractional_index(0);
    }

    // -- session identity --------------------------------------------------

    /// Write under the session identity Sync issued for this document
    /// (`AUTHOR-002`), and write its registry entry first (`AUTHOR-009`).
    ///
    /// The export cursor moves past everything the document held before. Those
    /// operations are not this session's to send (`AUTHOR-008`). The entry is
    /// written now, before any edit opens an undo group it would split. It is
    /// no edit, so it owes no last-modified stamp. `false` when the CRDT engine
    /// refused the identity, and then nothing changed.
    pub fn adopt_session(
        &mut self,
        peer: ambre_core::PeerId,
        entry: ambre_core::PeerEntry,
    ) -> bool {
        self.doc.commit();
        if let Err(e) = self.doc.set_peer_id(peer.get()) {
            tracing::error!("Prose: the session identity was refused: {e:?}");
            return false;
        }
        self.peer = peer;
        self.last_exported_vv = self.doc.oplog_vv();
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
                tracing::error!("Prose: the registry entry was refused: {e:?}");
                None
            }
        };
        self.stamped_counter = self.entry_end.unwrap_or_default();
        true
    }

    /// Seed the canonical `Id<User>`, from `LogicEvent::SessionReady`.
    pub fn set_user_id(&mut self, user_id: Id<User>) {
        self.my_user_id = Some(user_id);
    }

    /// Name the document this state holds.
    pub fn set_document_id(&mut self, document: Id<ambre_core::id::Document>) {
        self.document = Some(document);
    }

    /// The canonical `Id<User>` for this session, when a user has signed in.
    #[must_use]
    pub fn user_id(&self) -> Option<Id<User>> {
        self.my_user_id
    }

    /// Seed this session's display name, from the same `SessionReady`.
    pub fn set_display_name(&mut self, name: ambre_core::Validated<ambre_core::DisplayName>) {
        self.my_name = Some(name);
    }

    /// The title a file or a print carries: the name of the document, `None`
    /// while it has none.
    pub(super) fn title(&self) -> Option<String> {
        self.document_name
            .as_ref()
            .filter(|name| !ambre_core::name_is_empty(name))
            .map(|name| name.as_str().to_owned())
    }

    // -- refusals ----------------------------------------------------------

    /// The roots the document holds, for a test that calls a reader beside
    /// [`Self::document`] (`PROSE-142`).
    #[cfg(test)]
    pub(crate) fn roots(&self) -> &Roots {
        &self.roots
    }

    /// The document itself, for a test that reads a container no command
    /// exposes, or that plays an import by writing one directly.
    #[cfg(test)]
    pub(crate) fn document(&self) -> &loro::LoroDoc {
        &self.doc
    }

    /// Whether one of the named blocks holds a band or a note. No
    /// structural command may delete, move, or place a block beside one
    /// (`PROSE-006`, `PROSE-FEAT-305`).
    pub(super) fn names_a_band(tree: &loro::LoroTree, ids: &[Option<TreeID>]) -> bool {
        ids.iter().flatten().any(|id| document::is_aside(tree, id))
    }

    /// The refusal a command that names no live block answers with.
    pub(super) fn err_no_block(id: &TreeID) -> ProseOutcome {
        ProseOutcome::refused(ProseRefusal::NoSuchBlock(block_id(*id)))
    }

    /// The refusal a command whose offsets leave the body it addresses answers
    /// with (`PROSE-045`).
    pub(super) fn err_bad_range() -> ProseOutcome {
        ProseOutcome::refused(ProseRefusal::BadRange)
    }

    /// The refusal the nesting table answers a move or an insert with
    /// (`PROSE-040`, `PROSE-095`).
    pub(super) fn err_nesting() -> ProseOutcome {
        ProseOutcome::refused(ProseRefusal::NestingRefused)
    }

    /// The refusal a collaborator's change this peer could not apply answers
    /// with. It names the update rather than a command: nothing local was
    /// asked for (`PROSE-105`).
    pub(super) fn err_remote() -> ProseEvent {
        ProseEvent::Error(ProseError::new(
            RefusedAction::RemoteUpdate,
            ProseRefusal::RemoteImportFailed,
        ))
    }

    /// The refusal a write that did not land answers with.
    pub(super) fn err_write(error: impl Into<document::WriteError>) -> ProseOutcome {
        ProseOutcome::refused(ProseRefusal::from(error.into()))
    }
}
