//! The per-document sync session. Its quarantine bounds come from
//! `ambre-spec-delta-order.md`.

use super::*;

ambre_core::define_flag! {
    /// Whether a lazy-creation POST of the document is in flight.
    pub(super) enum LazyCreate {
        /// No POST is in flight.
        Idle,
        /// A POST is in flight: another update fires none.
        InFlight,
    }

    /// Whether the missing history was asked for the current gap
    /// (`SYNC-031`).
    pub(super) enum GapRequest {
        /// No request was sent for this gap.
        Unasked,
        /// The request was sent: a later arrival sends none.
        Asked,
    }

    /// Whether the open waits for the catch-up replay of the relay.
    pub(super) enum InitialReplay {
        /// No replay is awaited: the document is hydrated, or opened offline.
        Settled,
        /// The open asked for the missing updates and waits for the reply.
        Awaiting,
    }
}

/// Soft threshold: once this many updates are quarantined for a document, we ask
/// the server to resend the missing history (`RequestMissing`). The parent
/// snapshot can then arrive and release them.
pub(super) const QUARANTINE_ALERT: Count<Quarantined> = Count::new(900);

/// Hard cap: beyond this, the oldest update (by `clock`) is dropped to bound the
/// shared heap, and a `SyncWarning` is raised.
pub(super) const QUARANTINE_LIMIT: Count<Quarantined> = Count::new(1000);

/// Hard cap in bytes: past this many ciphertext bytes quarantined for one
/// document, the oldest update is dropped as past [`QUARANTINE_LIMIT`]. A
/// thousand slots of the relay's largest delta would otherwise hold
/// gigabytes (`SYNC-276`, audit `W206`, `ambre-spec-budgets.md` section 1).
const QUARANTINE_BYTES: Count<ambre_core::Octets> = Count::new(32 * 1024 * 1024);

/// The updates a document holds in quarantine, waiting for their parent.
pub(crate) enum Quarantined {}

impl ambre_core::NarrowCount for Quarantined {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Quarantined");
}

/// How many of a document's latest sequence numbers the duplicate guard
/// remembers ([`SyncDocumentState::ingested`]).
pub(super) const APPLIED_WINDOW: Count<Ingested> = Count::new(4096);

/// The sequence numbers the duplicate guard of a document remembers.
pub(super) enum Ingested {}

impl ambre_core::NarrowCount for Ingested {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Ingested");
}

/// The open a presence sample comes from: its author's signing key and the
/// session nonce its sealed body carries (`SYNC-287`). One author holds one
/// key for every open, so the key alone cannot tell two opens apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct SampleSource {
    author: FixedBytes<PublicKey>,
    session: FixedBytes<SessionNonce>,
}

/// Hard cap on the per-document ephemeral anti-replay map
/// ([`SyncDocumentState::ephemeral_remote_counters`]). In practice the author set
/// is bounded by document membership, but a malicious peer can mint arbitrary
/// signing keys. The map is therefore capped to bound heap. At the cap a new
/// author evicts the least-active (lowest-counter) entry.
pub(super) const MAX_EPHEMERAL_REMOTE_AUTHORS: Count<RemoteAuthors> = Count::new(512);

/// The remote authors whose ephemeral counter a document keeps.
pub(super) enum RemoteAuthors {}

impl ambre_core::NarrowCount for RemoteAuthors {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("RemoteAuthors");
}

/// An upload the storage cap refused, as the worker sends it again
/// (`SYNC-341`).
#[derive(Debug)]
pub(crate) enum CappedUpload {
    /// A snapshot that folds in every delta up to `covered_seq`.
    Snapshot {
        payload: ambre_core::Payload<ambre_core::SnapshotBytes>,
        covered_seq: Seq<Relay>,
    },
    /// A file the request `id` asked for, unsealed.
    Media {
        id: Seq<Request>,
        data: ambre_core::Payload<ambre_core::MediaBytes>,
    },
}

pub(super) struct SyncDocumentState {
    document_id: Id<Document>,
    /// The deltas the storage cap held, unsealed and in order: the one the
    /// relay refused and every later one. `None` while the cap holds nothing
    /// (`SYNC-338`).
    pub(super) capped: Option<Vec<pipeline::UpdateFrame>>,
    /// The snapshot and the files the storage cap refused, kept to send
    /// again once it has room (`SYNC-341`). The newest snapshot alone.
    pub(super) capped_uploads: Vec<CappedUpload>,
    pub(super) doc_key: crate::vouched::Vouched,
    /// Document kind, used for lazy server creation on the first outbound update.
    pub(super) doc_type: DocType,
    /// Whether the document row exists server-side. Starts local only for a
    /// local-only doc, and moves to the relay once lazily created, so the POST
    /// and the WebSocket subscription happen exactly once.
    pub(super) existence: Existence,
    /// A lazy-creation POST is in flight. Guards against firing several POSTs
    /// when updates arrive back-to-back before the first one completes.
    pub(super) creating: LazyCreate,
    /// Outbound update bodies, each carrying its session nonce, buffered while
    /// the document is being lazily created server-side. Flushed in order once
    /// it is materialized.
    pub(super) pending_updates: Vec<pipeline::UpdateFrame>,
    /// Uploads asked for while the document is local-only. The relay signs no
    /// link for a document it does not hold, so each one waits for the lazy
    /// creation (`SYNC-145`).
    pub(super) pending_uploads: Vec<(Seq<Request>, ambre_core::Payload<ambre_core::MediaBytes>)>,
    /// Invites asked for while the document is local-only. The relay holds
    /// no member log for it yet, so each one waits for the lazy creation
    /// (`SYNC-246`).
    pub(super) pending_invites: Vec<members::PendingInvite>,
    /// Snapshot this document's updates are currently based on. Placeholder
    /// until the snapshot flow lands; carried in every `UpdatePublicData`.
    pub(super) current_snapshot_id: Id<Snapshot>,
    pub(super) local_clock: Seq<DeltaAuthor>,
    /// Monotonic counter for outbound ephemerals (anti-replay at the receiver).
    pub(super) ephemeral_counter: Seq<Ephemerals>,
    /// Highest server-assigned `seq` seen for this document. Used as
    /// `after_seq` when requesting the missing history.
    pub(super) last_seq: Seq<Relay>,
    /// The latest sequence numbers this client ingested, applied or held in
    /// quarantine. A reconnect replay can overlap a broadcast received during
    /// the same round trip, and the second copy is dropped here (`SYNC-087`).
    /// Bounded by [`APPLIED_WINDOW`].
    pub(super) ingested: BTreeSet<Seq<Relay>>,
    /// Snapshots whose contents the Logic thread already holds. An inbound
    /// `Update` whose parent `snapshot_id` is here can be applied immediately;
    /// otherwise it is quarantined under that id.
    pub(super) known_snapshots: HashSet<Id<Snapshot>>,
    /// The fetch of an announced snapshot in flight, and the latest announce
    /// that came meanwhile. One fetch runs per document, so the relay cannot
    /// start one per frame (`SYNC-362`, audit `W630`).
    pub(super) snapshot_fetch: SnapshotFetch,
    /// Updates held back because their parent snapshot is not yet known, keyed by
    /// that parent `snapshot_id`. Stored sealed; decrypted only on release.
    /// Bounded by [`QUARANTINE_LIMIT`] (oldest-by-`clock` dropped past the cap).
    /// Each keeps the number the relay gave it, which the Logic thread's
    /// snapshot check reads.
    pub(super) quarantine: HashMap<Id<Snapshot>, Vec<(Seq<Relay>, Update)>>,
    /// The missing history was asked for this gap: the quarantine crossed the
    /// soft threshold and has not dropped back under it since. One request per
    /// gap, never one per arrival (`SYNC-031`).
    pub(super) gap_requested: GapRequest,
    /// LRU cache of previous DocumentKeys (max 10). A frame that names one of
    /// them opens under it: it was sealed before its author learned of the
    /// rotation.
    pub(super) old_keys: Vec<DocumentKey>,
    /// The links the rotations left: a key older than the cache opens through
    /// them, walked back from the active key (`SYNC-119`).
    pub(super) chain: chain::Chain,
    /// Per-open ephemeral anti-replay counter. Keyed by the author's Ed25519
    /// verifying key and by the session nonce of the open the sample names.
    /// A sender counts from 1 at each open (`SYNC-287`, audit `P22`). An inbound
    /// ephemeral whose counter is <= the stored value is silently dropped.
    pub(super) ephemeral_remote_counters: HashMap<SampleSource, Seq<Ephemerals>>,
    /// Directory of this document's members' Ed25519 signing keys, mapping an
    /// ephemeral author's verifying key to their canonical `Id<User>`
    /// (`ambre-spec-membership.md`). Built from the members response already fetched at open and
    /// rebuilt when membership changes. A key absent here is not resolved, so the
    /// sample is dropped rather than attributed to a guessed identity.
    ///
    /// This is a *membership* directory, not a *trust* store: it trusts the
    /// server's key mapping. Detecting a server that substitutes a member's keys
    /// is the TOFU trusted-keys store's job (architecture) and is orthogonal.
    pub(super) signing_keys: HashMap<FixedBytes<PublicKey>, Id<User>>,
    /// The keys whose deltas and snapshots this document takes, from the
    /// latest walk of its log (`SYNC-211`).
    pub(super) writers: membership_log::Writers,
    /// What this document applied of each author: the highest clock of
    /// their deltas and of what each snapshot it opened folds. It also holds
    /// the heads their deltas signed (`SYNC-300`, `SYNC-301`). A cell: the opens
    /// that read it borrow the document shared.
    pub(super) applied: std::cell::RefCell<Applied>,
    /// The latest departure the current key was checked against, or found
    /// owed for. A walk that holds a later one leaves the current key in
    /// the leaver's hands, so a writer owes a rotation (`SYNC-223`).
    pub(super) departed: Option<Seq<ambre_protocol::LogPlaces>>,
    /// Deltas whose signer no writer of the walk held names, kept sealed
    /// until a listing asked after each arrived answers (`SYNC-211`).
    /// Bounded by [`QUARANTINE_LIMIT`] and [`QUARANTINE_BYTES`], as the
    /// quarantine is (`SYNC-310`).
    pub(super) unvouched: Vec<Unvouched>,
    /// Deltas of a channel document that a listing refused as no writer's,
    /// kept sealed. A space that lists the channel can open later, or change
    /// its word. The next walk of the log decides them again (`SYNC-230`).
    /// The refusal stands until that walk. Bounded by
    /// [`QUARANTINE_LIMIT`] and [`QUARANTINE_BYTES`], as the quarantine is
    /// (`SYNC-310`).
    pub(super) refused: Vec<Unvouched>,
    /// Whether the document may land a delta and seal a frame while its log
    /// walks again under the rule of a space (`SYNC-232`).
    pub(super) gate: channels::LogGate,
    /// How many member listings of this document were asked, and which one
    /// the directory holds. Two listings can cross on the way, and the answer
    /// to the older one changes nothing. It cannot bring back the key of a
    /// member the newer one dropped (`SYNC-037`, `SYNC-094`).
    pub(super) directory_asked: ambre_core::Issuer<generation::Listing>,
    pub(super) directory_held: ambre_core::Seq<generation::Listing>,
    /// When the document is a space: what a channel it lists must heed, from
    /// the latest walk of its log (the Murmure spaces spec).
    pub(super) word: membership_log::SpaceWord,
    /// The heads of the log the relay last served, and the check of a log
    /// head a peer signed past them (`SYNC-207`).
    pub(super) head_watch: withheld::HeadWatch,
    /// Where the log the open accepted stands for this client. Each path
    /// that writes members or keys walks from it, and refuses a log that
    /// does not pass through its head (audits `P26`, `P27`). `None` until an
    /// open or a creation accepts the log.
    pub(super) footing: Option<key_vouch::Footing>,
    /// This client's own role on this document, resolved from the members
    /// response at open. Carried here rather than emitted straight through
    /// because `DocumentReady` fires from two places: immediately for a
    /// local-only / offline open, or after the initial replay. Both must
    /// report the same role.
    ///
    /// Defaults to `Role::Owner`: a document with no members response is
    /// local-only, and its creator owns it. The server stays authoritative
    /// either way (architecture) -- this drives UX only.
    pub(super) role: Role,
    /// `Awaiting` between sending the post-open `RequestMissing` and receiving its
    /// `MissingUpdates` reply. The initial catch-up replay is the point at which
    /// the document is fully hydrated: snapshot plus every delta the server
    /// already holds. `DocumentReady` is emitted when this clears, not at open.
    /// Opening would dismiss the UI loading overlay before delta-only documents
    /// have any content. Stays `Settled` for local-only / offline opens, which
    /// emit `DocumentReady` immediately (no replay to wait for).
    pub(super) awaiting_initial_hydration: InitialReplay,
    /// Updates sent and not yet echoed, and the rotation this document owes
    /// (`SYNC-128`, `SYNC-129`).
    pub(super) rekey: rekey::Rekey,
    /// The snapshots handed to the Logic thread to check, awaiting its
    /// verdict (`AUTHOR-016`, `AUTHOR-022`).
    pub(super) checks: HashMap<Id<Snapshot>, PendingCheck>,
    /// A snapshot only its author confirmed, held until the open has replayed
    /// every delta the relay kept. It is checked then (`AUTHOR-022`).
    pub(super) held_snapshot: Option<HeldSnapshot>,
    /// The Logic thread evicted the document at this horizon. The session
    /// becomes a light subscription once every delta sent is acknowledged
    /// (`RESID-009`).
    pub(super) released: Option<Seq<Relay>>,
}

/// A delta held until the members are listed again (`SYNC-211`).
pub(super) struct Unvouched {
    /// The latest listing asked when the delta arrived. Only the answer to a
    /// later one was read after the delta existed, so only it decides.
    pub(super) seen: ambre_core::Seq<generation::Listing>,
    pub(super) seq: Seq<Relay>,
    pub(super) update: Update,
}

impl Unvouched {
    /// The ciphertext bytes this delta holds while it waits.
    fn bytes(&self) -> Count<ambre_core::Octets> {
        Count::of(self.update.ciphertext.as_bytes().len())
    }
}

/// Drops the oldest deltas of `held` until it fits both caps of the
/// quarantine: [`QUARANTINE_LIMIT`] and [`QUARANTINE_BYTES`]. A thousand
/// slots of the relay's largest frame would otherwise hold gigabytes
/// (`SYNC-310`, audit `W206`). Returns how many it dropped.
pub(super) fn trim_held(held: &mut Vec<Unvouched>) -> Count<Quarantined> {
    let excess = Count::<Quarantined>::of(held.len()).minus(QUARANTINE_LIMIT);
    let mut bytes: Count<ambre_core::Octets> = held.iter().map(Unvouched::bytes).sum();
    let mut cut = 0;
    for entry in held.iter() {
        if Count::<Quarantined>::of(cut) >= excess && bytes <= QUARANTINE_BYTES {
            break;
        }
        bytes = bytes.minus(entry.bytes());
        cut = cut.saturating_add(1);
    }
    held.drain(..cut);
    Count::of(cut)
}

/// A snapshot the Logic thread is checking.
pub(super) struct PendingCheck {
    /// The signing key its sealed blob verified under: who built it.
    pub(super) author: FixedBytes<PublicKey>,
    pub(super) covered_seq: Seq<Relay>,
    /// The digest of the sealed blob under check, which a confirmation
    /// names (`AUTHOR-031`, audit `W101`).
    pub(super) blob: FixedBytes<ambre_core::SnapshotDigest>,
    /// The opened snapshot, kept on open only: a match adopts it.
    pub(super) payload: Option<ambre_core::Payload<ambre_core::SnapshotBytes>>,
    /// The clock the author names for themselves, noted once a match adopts
    /// the snapshot (`SYNC-300`).
    pub(super) own_clock: Option<Seq<DeltaAuthor>>,
}

/// A snapshot opened to be checked against the deltas this client holds.
#[derive(Debug)]
pub(super) struct OpenedCheck {
    pub(super) payload: ambre_core::Payload<ambre_core::SnapshotBytes>,
    /// The signing key it verified under: the member who built it, which the
    /// check needs (`AUTHOR-021`).
    pub(super) author: FixedBytes<PublicKey>,
    /// The clock the author names for themselves.
    pub(super) own_clock: Option<Seq<DeltaAuthor>>,
}

/// A snapshot only its author confirmed, still sealed (`SRV-128`).
/// Whether the relay holds the row of a document yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Existence {
    /// Local only: the relay answered 404 for its members, and the first
    /// update creates it.
    LocalOnly,
    /// The relay holds its row.
    OnRelay,
}

#[derive(Debug, Clone)]
pub(crate) struct HeldSnapshot {
    pub snapshot_id: Id<Snapshot>,
    pub covered_seq: Seq<Relay>,
    pub blob: Payload<pipeline::FetchedBlob>,
}

/// The snapshot an open adopts whole, still sealed, and the key it must
/// verify under: the author its confirmation names, or this user
/// (`AUTHOR-030`).
pub(crate) struct StartBlob {
    pub blob: Payload<pipeline::FetchedBlob>,
    pub author: FixedBytes<PublicKey>,
    /// The log head its confirmation signed, which proves a fold past a
    /// lifted cap (`SYNC-317`).
    pub proof: Option<ambre_protocol::LogHead>,
}

/// An older trusted snapshot an open starts from when its start folds a
/// delta past a cap, and what the relay served it as (`SYNC-307`).
pub(crate) struct FallbackStart {
    pub start: StartBlob,
    pub served: pipeline::ServedSnapshot,
}

impl SyncDocumentState {
    /// The state of a document open under a vouched `doc_key` (`SYNC-357`).
    pub(super) fn opened(
        document_id: Id<Document>,
        doc_key: crate::vouched::Vouched,
        doc_type: DocType,
        existence: Existence,
    ) -> Self {
        // Anchor the base to the document's genesis snapshot, which every client
        // derives identically. Until a real snapshot is uploaded, the earliest
        // deltas reference this id. A fresh open (or a peer) then recognises their
        // parent instead of quarantining them forever. A later `OpenDocumentReady`
        // or `SnapshotAvailable` carrying a real snapshot id supersedes it.
        let current_snapshot_id = Id::<Snapshot>::genesis(document_id);
        Self {
            document_id,
            doc_key,
            doc_type,
            existence,
            creating: LazyCreate::Idle,
            pending_updates: Vec::new(),
            capped: None,
            capped_uploads: Vec::new(),
            pending_uploads: Vec::new(),
            pending_invites: Vec::new(),
            current_snapshot_id,
            local_clock: Seq::<DeltaAuthor>::new(0),
            ephemeral_counter: Seq::<Ephemerals>::new(0),
            last_seq: Seq::<Relay>::new(0),
            ingested: BTreeSet::new(),
            known_snapshots: HashSet::from([current_snapshot_id]),
            snapshot_fetch: SnapshotFetch::Idle,
            quarantine: HashMap::new(),
            gap_requested: GapRequest::Unasked,
            old_keys: Vec::new(),
            chain: chain::Chain::new(document_id, Vec::new()),
            ephemeral_remote_counters: HashMap::new(),
            signing_keys: HashMap::new(),
            writers: membership_log::Writers::Unchecked,
            applied: std::cell::RefCell::new(Applied::default()),
            departed: None,
            unvouched: Vec::new(),
            refused: Vec::new(),
            gate: channels::LogGate::default(),
            directory_asked: ambre_core::Issuer::default(),
            directory_held: ambre_core::Seq::ZERO,
            word: membership_log::SpaceWord::default(),
            head_watch: withheld::HeadWatch::default(),
            footing: None,
            role: Role::Owner,
            awaiting_initial_hydration: InitialReplay::Settled,
            rekey: rekey::Rekey::default(),
            checks: HashMap::new(),
            held_snapshot: None,
            released: None,
        }
    }

    /// Records `seq` as ingested, and says whether this is its first arrival.
    /// The window keeps the latest [`APPLIED_WINDOW`] numbers; a reconnect
    /// overlap is far shorter than that.
    pub(super) fn first_arrival(&mut self, seq: Seq<Relay>) -> bool {
        if !self.ingested.insert(seq) {
            return false;
        }
        if Count::of(self.ingested.len()) > APPLIED_WINDOW {
            self.ingested.pop_first();
        }
        true
    }

    /// The ciphertext bytes quarantined across all parent snapshots.
    fn quarantine_bytes(&self) -> Count<ambre_core::Octets> {
        Count::of(
            self.quarantine
                .values()
                .flatten()
                .map(|(_, update)| update.ciphertext.as_bytes().len())
                .sum(),
        )
    }

    /// Whether the quarantine passes one of its two caps: the count or the
    /// bytes.
    pub(super) fn quarantine_overflows(&self) -> bool {
        self.quarantine_len() >= QUARANTINE_LIMIT || self.quarantine_bytes() > QUARANTINE_BYTES
    }

    /// Total number of quarantined updates across all parent snapshots.
    pub(super) fn quarantine_len(&self) -> Count<Quarantined> {
        Count::of(self.quarantine.values().map(Vec::len).sum())
    }

    /// The key a frame names: the active key, one in the [`old_keys`] cache,
    /// or one the chain reaches from the active key. `None` when this client
    /// reaches no such key (`SYNC-045`, `SYNC-119`).
    pub(super) fn key_named(&self, id: FixedBytes<KeyId>) -> Option<DocumentKey> {
        chain::find_key(&self.doc_key, &self.old_keys, &self.chain, id)
    }

    /// The vouched key each frame is sealed under (`SYNC-357`): every seal
    /// reads it here. It is refused while the log walks again, and after a
    /// walk found the log rooted outside its space. A
    /// writer of the earlier walk may have handed the relay that key
    /// (`SYNC-232`, `SYNC-234`).
    pub(crate) fn sealing_key(&self) -> Result<&crate::vouched::Vouched, error::SyncError> {
        if matches!(self.gate, channels::LogGate::Open) {
            Ok(&self.doc_key)
        } else {
            Err(error::SyncError::LogUnsettled)
        }
    }

    /// The keys of this document, for a task that opens a blob later.
    pub(super) fn keyring(&self) -> chain::Keyring {
        chain::Keyring {
            document_id: self.document_id,
            current: (*self.doc_key).clone(),
            previous: self.old_keys.clone(),
            chain: self.chain.clone(),
        }
    }

    /// Opens an ephemeral with the one key it names, and with no other
    /// (`SYNC-045`).
    pub(super) fn open_ephemeral_named(
        &self,
        eph: &ambre_protocol::Ephemeral,
    ) -> Result<ambre_core::Payload<ambre_core::EphemeralBytes>, pipeline::PipelineError> {
        let key = self
            .key_named(eph.public_data.key_id)
            .ok_or(pipeline::PipelineError::WrongKey)?;
        pipeline::open_ephemeral(eph, &key)
    }

    /// Anti-replay gate for an inbound ephemeral. Returns `true` when `counter`
    /// passes the last value seen for `author_pk` in the open `session` names,
    /// and records it. Returns `false` for a replay, which the caller drops.
    /// A reopened author names a new session, so a peer that stayed open
    /// takes its samples from counter 1 again (`SYNC-287`, audit `P22`).
    ///
    /// The counter map is bounded by [`MAX_EPHEMERAL_REMOTE_AUTHORS`]: when a new
    /// author would exceed the cap, the least-active entry (lowest counter) is
    /// evicted first. Eviction resets that author's baseline, so a later *stale*
    /// ephemeral from an evicted author could replay once. That is harmless for
    /// presence, and it cannot affect an active author whose counter keeps rising.
    pub(super) fn accept_ephemeral_counter(
        &mut self,
        author_pk: &FixedBytes<PublicKey>,
        session: &FixedBytes<SessionNonce>,
        counter: Seq<Ephemerals>,
    ) -> bool {
        let source = SampleSource {
            author: *author_pk,
            session: *session,
        };
        // A sender counts from 1 at each open, so the floor of an open not
        // seen yet is the counter before its first send.
        let last = self
            .ephemeral_remote_counters
            .get(&source)
            .copied()
            .unwrap_or(Seq::<Ephemerals>::new(0));
        if counter <= last {
            return false;
        }
        let is_new = !self.ephemeral_remote_counters.contains_key(&source);
        if is_new && Count::of(self.ephemeral_remote_counters.len()) >= MAX_EPHEMERAL_REMOTE_AUTHORS
        {
            // Evict the least-active (lowest-counter) author to make room.
            let evict = self
                .ephemeral_remote_counters
                .iter()
                .min_by_key(|&(_, &c)| c)
                .map(|(k, _)| *k);
            if let Some(evict) = evict {
                self.ephemeral_remote_counters.remove(&evict);
            }
        }
        self.ephemeral_remote_counters.insert(source, counter);
        true
    }

    /// Replace the members' signing-key directory (`ambre-spec-membership.md`).
    /// Called with the members response fetched at open, and again whenever
    /// membership changes, so a revoked member stops resolving.
    ///
    /// A key that is not valid hex or not 32 bytes refused the members answer
    /// when it was read. So every entry here keys a member.
    pub(super) fn set_signing_keys(
        &mut self,
        entries: impl IntoIterator<Item = (FixedBytes<PublicKey>, Id<User>)>,
    ) {
        self.signing_keys = entries.into_iter().collect();
    }

    /// Takes the writers a walk of the log granted (`SYNC-211`). A document
    /// of a channel walks the log of the `meta` its open names, so the
    /// writers it takes are the channel's (`SYNC-229`).
    pub(super) fn set_writers(&mut self, writers: membership_log::Writers) {
        self.writers = writers;
    }

    /// Resolve the canonical `Id<User>` behind an ephemeral's authoring Ed25519
    /// key (`ambre-spec-membership.md`). Presence must be keyed by a per-user
    /// identity, not by the per-device signing key. The sender-supplied payload
    /// can never be trusted for identity, so the key is matched against the
    /// members directory, on this trusted side.
    ///
    /// `None` means the author is not a known member of this document (or the
    /// directory has not been filled yet). The caller drops the sample: presence
    /// is best-effort, so showing nothing is preferable to attributing a cursor
    /// to a guessed identity.
    pub(super) fn resolve_ephemeral_author(
        &self,
        author_pk: &FixedBytes<PublicKey>,
    ) -> Option<Id<User>> {
        self.signing_keys.get(author_pk).copied()
    }

    /// The member who signed a delta or a registry entry under `signer`. The
    /// relay lists the present members alone. A past member keeps the name the
    /// signed log bound to their key (`AUTHOR-048`). Without it, their words
    /// would be refused at the next open.
    ///
    /// The name grants nothing: the caps of the log decide first which deltas
    /// of a past member count (`SYNC-300`, `SYNC-306`).
    pub(super) fn resolve_author(&self, signer: &FixedBytes<PublicKey>) -> Option<Id<User>> {
        self.signing_keys
            .get(signer)
            .copied()
            .or_else(|| self.writers.member_of(signer))
    }

    /// Opens the snapshot an open adopts whole, under the one key it names. A
    /// snapshot sealed before a rotation opens with a key the chain recovers
    /// (`SYNC-119`). A blob another key signed than the author its trust
    /// names is refused, so a confirmation stands for one blob alone
    /// (`AUTHOR-030`).
    pub(super) fn open_start_blob(
        &self,
        start: &StartBlob,
        served: pipeline::ServedSnapshot,
    ) -> Result<ambre_core::Payload<ambre_core::SnapshotBytes>, pipeline::PipelineError> {
        let snapshot = self.decode_admitted(&start.blob, served)?;
        if snapshot.public_data.pub_key != start.author {
            return Err(pipeline::PipelineError::WrongAuthor);
        }
        // A snapshot that folds a delta past the cap of its writer holds a
        // write the log refuses, whoever signed it. It is refused whole, and
        // the deltas replay one by one under the cap (`SYNC-300`). A cap a
        // later grant lifted counts too, unless a confirmation by another
        // member signs a head past that grant (`SYNC-316`, `SYNC-317`).
        let folded = &snapshot.public_data.parent_snapshot_update_clocks;
        if self.writers.folds_past_cap_under(folded, start.proof) {
            return Err(pipeline::PipelineError::PastCap);
        }
        let payload = self.unseal(&snapshot)?;
        // What the snapshot folds counts as applied, so a revoke caps a
        // writer at the deltas the snapshot holds too (`SYNC-300`).
        for (author, clock) in folded {
            match start.proof {
                Some(head) => self.applied.borrow_mut().note_signed(author, head, *clock),
                None => self.note_applied(author, *clock),
            }
        }
        Ok(payload)
    }

    /// Opens a snapshot this client checks against the deltas it holds,
    /// rather than adopt on a signature.
    ///
    /// The clocks it names for other authors refuse nothing and count for
    /// nothing here (`SYNC-399`). The check compares their operations with
    /// deltas that each passed the cap of their writer.
    pub(super) fn open_signed_snapshot(
        &self,
        blob: &Payload<pipeline::FetchedBlob>,
        served: pipeline::ServedSnapshot,
    ) -> Result<OpenedCheck, pipeline::PipelineError> {
        let snapshot = self.decode_admitted(blob, served)?;
        let payload = self.unseal(&snapshot)?;
        let author = snapshot.public_data.pub_key;
        let own_clock = snapshot
            .public_data
            .parent_snapshot_update_clocks
            .iter()
            .find(|(key, _)| *key == author)
            .map(|(_, clock)| *clock);
        // Only its author vouches for the words the relay trimmed under it.
        // A standing snapshot whose own clock passes the cap of its author
        // holds words the log refuses (`SYNC-300`, `SYNC-401`).
        if own_clock.is_some_and(|clock| self.writers.folds_past_cap_of(&author, clock)) {
            return Err(pipeline::PipelineError::PastCap);
        }
        Ok(OpenedCheck {
            payload,
            author,
            own_clock,
        })
    }

    /// Decodes a snapshot blob whose signer the log lets write one. A blob
    /// that seals another identifier or another horizon than `served` names
    /// is refused before any decryption. So a relay cannot serve one snapshot
    /// for another (`SYNC-257`), nor skip or replay the deltas past it
    /// (`SYNC-259`).
    fn decode_admitted(
        &self,
        blob: &Payload<pipeline::FetchedBlob>,
        served: pipeline::ServedSnapshot,
    ) -> Result<ambre_protocol::Snapshot, pipeline::PipelineError> {
        // No snapshot is adopted while the log walks again: its author may be
        // a writer the relay forged (`SYNC-234`).
        if !matches!(self.gate, channels::LogGate::Open) {
            return Err(pipeline::PipelineError::LogUnsettled);
        }
        let snapshot = pipeline::decode_snapshot_blob(blob, self.document_id, served)?;
        // A snapshot its author could not have written as a delta is refused
        // whole (`SYNC-211`).
        // A capped writer's snapshot names no clock, so its deltas replay
        // under the cap instead (`SYNC-300`).
        //
        // The snapshot a removal of its author names as standing is the
        // exception (`SYNC-401`). One that names no clock at all hides what
        // it folds, so it stays refused.
        let signer = &snapshot.public_data.pub_key;
        if !self.writers.admits_snapshot(signer)
            && (snapshot
                .public_data
                .parent_snapshot_update_clocks
                .is_empty()
                || !self
                    .writers
                    .names_standing(signer, &pipeline::blob_digest(blob)))
        {
            return Err(pipeline::PipelineError::NotAWriter);
        }
        Ok(snapshot)
    }

    /// Opens `snapshot` under the key it names.
    fn unseal(
        &self,
        snapshot: &ambre_protocol::Snapshot,
    ) -> Result<ambre_core::Payload<ambre_core::SnapshotBytes>, pipeline::PipelineError> {
        let key = self
            .key_named(snapshot.public_data.key_id)
            .ok_or(pipeline::PipelineError::WrongKey)?;
        pipeline::open_snapshot(snapshot, &key)
    }

    /// Notes that a delta `author` signed at `clock` reached the document
    /// folded in a snapshot (`SYNC-300`, `SYNC-316`).
    pub(super) fn note_applied(&self, author: &FixedBytes<PublicKey>, clock: Seq<DeltaAuthor>) {
        self.applied.borrow_mut().note_folded(author, clock);
    }

    /// The highest clock of `author`'s deltas this document applied, the
    /// cap a revoke of that author names (`SYNC-300`). Zero for an author
    /// none of whose deltas reached it. The revoke reads the whole map, so
    /// only a test reads one author.
    #[cfg(test)]
    pub(crate) fn applied_clock(&self, author: &FixedBytes<PublicKey>) -> Seq<DeltaAuthor> {
        self.applied
            .borrow()
            .clocks
            .get(author)
            .copied()
            .unwrap_or(Seq::<DeltaAuthor>::new(0))
    }

    /// The last clock this client's key `own` wrote in this document. It is
    /// the clock it sealed last, or a higher one an echo or a snapshot held.
    /// A departure names it as its cap (`SYNC-306`).
    pub(crate) fn own_last_clock(&self, own: &FixedBytes<PublicKey>) -> Seq<DeltaAuthor> {
        let applied = self.applied.borrow().clocks.get(own).copied();
        applied.map_or(self.local_clock, |clock| clock.max(self.local_clock))
    }

    /// What this document applied, which an eviction keeps for the reopen
    /// (`SYNC-300`).
    pub(crate) fn take_applied(&self) -> Applied {
        self.applied.take()
    }

    /// The highest clock of each author's deltas this document applied, the
    /// caps a revoke names (`SYNC-300`).
    pub(crate) fn applied_clocks(&self) -> HashMap<FixedBytes<PublicKey>, Seq<DeltaAuthor>> {
        self.applied.borrow().clocks.clone()
    }

    /// The highest clock of each author a snapshot sealed now folds, sorted
    /// by key (`SYNC-398`). This client's own counts the deltas it sealed and
    /// the relay has not echoed yet.
    ///
    /// A delta that landed after the Logic thread exported may count too. A
    /// claim too high makes an open replay. One too low would hide a write
    /// past a cap.
    pub(super) fn folded_clocks(
        &self,
        own: &FixedBytes<PublicKey>,
    ) -> Vec<(FixedBytes<PublicKey>, Seq<DeltaAuthor>)> {
        let mut clocks = self.applied_clocks();
        let last = self.own_last_clock(own);
        if last > Seq::<DeltaAuthor>::new(0) {
            clocks.insert(*own, last);
        }
        let mut folded: Vec<_> = clocks.into_iter().collect();
        folded.sort_unstable();
        folded
    }

    /// Notes what `applied` holds as applied: a reopen resumes from a local
    /// copy that folds it (`SYNC-300`, `RESID-010`).
    pub(crate) fn resume_applied(&self, applied: Applied) {
        self.applied.borrow_mut().merge(applied);
    }

    /// Whether a delta this document applied lies past a cap `writers`
    /// sets. A cap a later grant lifted still holds a delta signed under a
    /// head before that grant. The state then holds a write the log refuses, and is read
    /// again from the relay (`SYNC-300`, `SYNC-301`).
    pub(crate) fn applied_past_cap(&self, writers: &membership_log::Writers) -> bool {
        self.applied.borrow().past_cap(writers)
    }

    /// Opens an update with the one key it names, and with no other
    /// (`SYNC-045`).
    pub(super) fn open_update_named(
        &self,
        update: &ambre_protocol::Update,
    ) -> Result<pipeline::UpdateFrame, pipeline::PipelineError> {
        let key = self
            .key_named(update.public_data.key_id)
            .ok_or(pipeline::PipelineError::WrongKey)?;
        pipeline::open_update(update, &key)
    }

    /// Opens an update and names what its signature proves: the PeerID its
    /// signer and nonce derive, and the member the signer resolves to
    /// (`SYNC-114`, `AUTHOR-013`). The relay's number `seq` travels beside.
    /// A body too short for its parts is refused.
    pub(super) fn open_signed_update(
        &self,
        update: &ambre_protocol::Update,
        seq: Seq<Relay>,
    ) -> Result<SignedDelta, pipeline::PipelineError> {
        let signer = &update.public_data.pub_key;
        // A signer the log never granted a writing role writes nothing, though
        // it holds a key the cache or the chain reaches (`SYNC-211`). A revoked
        // writer writes nothing past the cap of its revoke (`SYNC-300`), and a
        // readmitted one nothing it signed while it stood excluded
        // (`SYNC-301`).
        let (clock, head) = (update.public_data.clock, update.public_data.log_head);
        if !self.writers.admits_delta(signer, clock, head) {
            return Err(pipeline::PipelineError::NotAWriter);
        }
        let body = pipeline::split_update_body(self.open_update_named(update)?)?;
        self.applied.borrow_mut().note_signed(signer, head, clock);
        Ok(SignedDelta {
            seq,
            peer: ambre_crypto::peer::derive_peer_id(signer, &body.nonce),
            nonce: body.nonce,
            user: self.resolve_author(signer),
            summary: body.summary.map(Into::into),
            payload: body.delta,
        })
    }

    /// Makes `new_key` the active key. The previous one goes first in the
    /// [`old_keys`] cache of 10 keys, which zeroizes the keys it drops.
    pub(super) fn rotate_key(&mut self, new_key: crate::vouched::Vouched) {
        let old_key = std::mem::replace(&mut self.doc_key, new_key);
        self.old_keys.insert(0, old_key.into_key());
        if self.old_keys.len() > 10 {
            self.old_keys.truncate(10);
        }
    }
}

/// Whether a document fetches an announced snapshot (`SYNC-362`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SnapshotFetch {
    /// No fetch runs.
    Idle,
    /// A fetch runs. The announce that came last meanwhile, when one did,
    /// runs next.
    Running(Option<(Id<Snapshot>, Seq<Relay>)>),
}

impl SnapshotFetch {
    /// An announce of `snapshot` at `covered`: the fetch to start now, or
    /// `None` when one runs, which this announce then follows.
    pub(crate) fn announce(
        &mut self,
        snapshot: Id<Snapshot>,
        covered: Seq<Relay>,
    ) -> Option<(Id<Snapshot>, Seq<Relay>)> {
        match self {
            Self::Running(next) => {
                *next = Some((snapshot, covered));
                None
            }
            Self::Idle => {
                *self = Self::Running(None);
                Some((snapshot, covered))
            }
        }
    }

    /// The running fetch ended: the announce that waited, to fetch next.
    pub(crate) fn ended(&mut self) -> Option<(Id<Snapshot>, Seq<Relay>)> {
        match std::mem::replace(self, Self::Idle) {
            Self::Running(next) => next,
            Self::Idle => None,
        }
    }
}
