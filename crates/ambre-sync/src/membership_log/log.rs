use super::*;

/// The rule of the owning application that accepts a member's own entry
/// (`SYNC-106`). Documents have none yet, so every self-join fails there.
pub(crate) type SelfJoinRule = fn(&MembershipEntry) -> bool;

/// The rule documents apply: no self-join is valid.
pub(crate) fn no_self_join(_: &MembershipEntry) -> bool {
    false
}

/// The rule the `meta` of a public channel applies once a catalogue this
/// client holds lists the channel. A member joins alone, at no role above
/// editor (the Murmure spaces spec, `SRV-108`). The catalogue is the
/// admission. [`Log::walk_under`] also requires the joiner present in the
/// space log, under the keys the self-join names (`SYNC-227`).
pub(crate) fn public_channel_self_join(entry: &MembershipEntry) -> bool {
    matches!(entry.role, Role::Editor | Role::Viewer)
}

/// What the log of a space says that a channel of it must heed (the Murmure
/// spaces spec). A space admin re-keys a public channel without being a
/// member of it. A space leave removes a member from each channel, with no
/// entry in the channel's own log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SpaceWord {
    /// Every key the space log granted a writing role, at any point.
    pub(crate) writers: HashSet<FixedBytes<PublicKey>>,
    /// The keys of the members the space holds present with a writing role
    /// at its latest head. Only these sign a key link of a channel at every
    /// head of it (audit `N29`).
    pub(crate) writing: HashSet<FixedBytes<PublicKey>>,
    /// The members a valid entry of the space log removed, and no later one
    /// added back, under the keys the entry that added them named.
    pub(crate) removed: HashMap<Id<User>, MemberKeys>,
    /// Each present member of the space, under the keys the entry that added
    /// them named. A self-join of a channel gives a standing only under
    /// them (`SYNC-227`).
    pub(crate) present: HashMap<Id<User>, MemberKeys>,
}

/// The signing key and the digest of the other keys one entry named for a
/// member.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MemberKeys {
    pub(crate) key: FixedBytes<PublicKey>,
    /// The digest of the member's keys the entry named (`SYNC-369`).
    pub(crate) keys: FixedBytes<MemberKeysDigest>,
}

impl SpaceWord {
    /// What the walked log of a space says. An unanchored log verifies
    /// nobody, so it grants no writer.
    pub(crate) fn of(log: &Log) -> Self {
        let keys_of = |present: bool| {
            let held = log.held.iter().filter(|(_, held)| held.present == present);
            held.map(|(member, held)| {
                let keys = MemberKeys {
                    key: held.key,
                    keys: held.keys,
                };
                (*member, keys)
            })
            .collect()
        };
        Self {
            writers: log.signers().cloned().unwrap_or_default(),
            writing: if log.anchored {
                log.held
                    .values()
                    .filter(|held| held.present && writing_rank(held.role).is_some())
                    .map(|held| held.key)
                    .collect()
            } else {
                HashSet::new()
            },
            removed: keys_of(false),
            present: keys_of(true),
        }
    }

    /// Whether the space held the member a self-join adds, now or before,
    /// under the keys the self-join names (`SYNC-227`, `SYNC-369`). These
    /// are the signing key and the digest of the other keys.
    /// The relay alone cannot sign a space entry, so it cannot add a member
    /// of its choice under a key of its own.
    pub(crate) fn admits_joiner(&self, entry: &MembershipEntry) -> bool {
        let held = self.present.get(&entry.member);
        held.or_else(|| self.removed.get(&entry.member))
            .is_some_and(|keys| keys.key == entry.member_key && keys.keys == entry.member_keys)
    }
}

/// Who may sign a key link, and at which head (`SYNC-121`, `SYNC-204`).
///
/// A link names the head of the log its rotator read. It counts only when
/// that head is one the valid walk passes through, and its signer held a
/// writing role there. So a writer the log revoked signs no link past its
/// revoke. A present writer of the space signs a link of a channel at any
/// head of it.
///
/// A removal from the space leaves no entry in the channel log, so no head
/// of the channel marks it. The stretch of such a signer therefore closes at
/// the last key a signer still in force built on (audit `N29`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum LinkSigners {
    /// No anchored log: a local document, or one older than the log. Its
    /// links stand on their seal alone.
    #[default]
    Unchecked,
    /// The stretches of the anchored log where each key could sign.
    Granted(WriterHistory),
}

/// The heads of the valid walk, and the writing stretches of each key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct WriterHistory {
    /// Every head the valid walk passes through, the empty one first.
    pub(super) heads: Vec<LogHead>,
    /// The stretches where each key held a writing role, oldest first.
    pub(super) spans: HashMap<FixedBytes<PublicKey>, Vec<WriterSpan>>,
    /// The present writers of the space whose word governs this log.
    pub(super) space: HashSet<FixedBytes<PublicKey>>,
    /// The keys whose stretch a removal from the space closed, and the
    /// heads where each one signed.
    pub(super) closed: HashMap<FixedBytes<PublicKey>, Closed>,
}

/// Where a signer whose stretch a removal from the space closed signed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Closed {
    /// A former writer of the space: at every head of the channel.
    FormerSpaceWriter,
    /// A writer of this log the space removed: inside its own stretches.
    RemovedMember,
}

impl LinkSigners {
    /// Whether `signer` may sign a link that names `head`.
    pub(crate) fn signs(&self, signer: &FixedBytes<PublicKey>, head: LogHead) -> bool {
        match self {
            Self::Unchecked => true,
            Self::Granted(history) => {
                history.heads.iter().rev().any(|h| *h == head)
                    && (history.space.contains(signer)
                        || history.closed.get(signer) == Some(&Closed::FormerSpaceWriter)
                        || history
                            .spans
                            .get(signer)
                            .is_some_and(|spans| spans.iter().any(|s| s.covers(head.position))))
            }
        }
    }

    /// Whether `signer` still signs on its own. A removal from the space
    /// closes the stretch of a signer. Its link then counts only once a link
    /// still in force starts from the key it installs (audit `N29`).
    pub(crate) fn standing(&self, signer: &FixedBytes<PublicKey>) -> LinkStanding {
        match self {
            Self::Granted(history) if history.closed.contains_key(signer) => LinkStanding::Closed,
            Self::Unchecked | Self::Granted(_) => LinkStanding::InForce,
        }
    }
}

/// Whether a link a signer of the log signed stands on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LinkStanding {
    /// Its signer is still in force, or a link in force built on its key.
    InForce,
    /// A removal from the space closed the stretch of its signer, and no
    /// link in force built on its key yet (audit `N29`).
    Closed,
}

/// A copy of a document key a valid entry commits to for its member
/// (`SYNC-348`). An invite and a self-join commit to the digest of the copy
/// they carry. The creator's own copy seals the digest of the creation, so
/// the seal after it commits to that copy (`SYNC-376`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CommittedCopy {
    pub(crate) member: Id<User>,
    pub(crate) key: FixedBytes<KeyId>,
    pub(crate) wrap: FixedBytes<ambre_core::WrapDigest>,
}

/// A document key a writer named in a valid entry, at the place of that
/// entry (`SYNC-200`, `SYNC-221`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NamedKey {
    pub(crate) place: Seq<LogPlaces>,
    pub(crate) key: FixedBytes<KeyId>,
}

/// The rule one document's log walks under (`SYNC-106`): its self-join rule,
/// and the word of the space a catalogue lists it in.
#[derive(Clone)]
pub(crate) struct LogRule {
    pub(crate) self_join: SelfJoinRule,
    pub(crate) space: Option<SpaceWord>,
}

impl LogRule {
    /// The rule of a document no catalogue lists: no self-join, no space.
    pub(crate) fn document() -> Self {
        Self {
            self_join: no_self_join,
            space: None,
        }
    }

    /// Where the walked `log` starts, against the space this rule heeds
    /// (audit `N16`). An empty word is a space this client has not walked
    /// yet, and decides nothing. A genuine space log grants its creator at
    /// the least.
    pub(crate) fn root_of(&self, log: &Log) -> Root {
        match &self.space {
            Some(word) if !word.writers.is_empty() => {
                if log.creator().is_some_and(|key| word.writers.contains(key)) {
                    Root::SpaceWriter
                } else {
                    Root::Stranger
                }
            }
            _ => Root::Free,
        }
    }
}

/// Where a log starts, against the space a catalogue lists it in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Root {
    /// No space governs the log, or this client holds no word of it yet.
    #[default]
    Free,
    /// A writer of the space signed the creation.
    SpaceWriter,
    /// No writer of the space signed the creation (audit `N16`). The log,
    /// its key and its deltas stand on no member's word.
    Stranger,
}

/// What the log says of one member once the walk applied its entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Held {
    pub(super) role: Role,
    /// The signing key the entry that added the member named. A revoke
    /// keeps it, so a later entry must name it again (`SYNC-325`).
    pub(super) key: FixedBytes<PublicKey>,
    /// The digest of the member's keys the entry that added them named: the
    /// X-Wing key a wrap goes to hashes into it (`SYNC-369`). A revoke keeps
    /// it too.
    pub(super) keys: FixedBytes<MemberKeysDigest>,
    /// Still a member: no later valid entry removed them.
    pub(super) present: bool,
    /// The key the entry that added the member wraps (`SYNC-123`).
    pub(super) wraps: Option<FixedBytes<KeyId>>,
}

impl Held {
    /// Whether the member holds `key` and the digest `keys`, the keys an
    /// entry names for them. The digest covers the exchange key (`SYNC-197`).
    pub(super) fn names(
        &self,
        key: &FixedBytes<PublicKey>,
        keys: &FixedBytes<MemberKeysDigest>,
    ) -> bool {
        self.key == *key && self.keys == *keys
    }
}

/// The rank of `role` when it is a writing role: editor or above.
pub(super) fn writing_rank(role: Role) -> Option<DocumentRank> {
    role.document_rank()
        .filter(|rank| *rank >= DocumentRank::Editor)
}

/// The digest of one entry, as the next entry names it. `None` for an entry
/// that does not encode, which no decoded entry is.
pub(crate) fn digest(entry: &MembershipEntry) -> Option<FixedBytes<EntryDigest>> {
    let encoded = entry.encode().ok()?;
    Some(ambre_crypto::hash::entry_digest(&encoded))
}

/// The heads a served log passes through, one per entry it serves, in order.
/// The walk stops at an entry that fails a check, and these heads do not.
/// A peer signs the head of the log the relay served it, valid or not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ServedHeads {
    /// The digest of each served entry, from the first.
    digests: Vec<FixedBytes<EntryDigest>>,
    /// The last entry served: the one each update names beside its head
    /// (`SYNC-218`).
    last_entry: Option<MembershipEntry>,
    /// The members the walk holds. They decide whether an entry a head
    /// names past this log was signed by a member allowed to sign it
    /// (`SYNC-219`). Empty until a walk fills them.
    vouchers: HashMap<Id<User>, Held>,
    /// The heads the valid walk passes through, from the empty head. Only
    /// these clear a head under check (audit `W202`). Empty until a walk
    /// fills them.
    walked: Vec<LogHead>,
}

impl ServedHeads {
    /// The heads of `entries`, up to the first that does not encode, which
    /// no decoded entry is. No walk ran, so no member vouches for an entry.
    pub(crate) fn of(entries: &[MembershipEntry]) -> Self {
        let digests: Vec<_> = entries.iter().map_while(digest).collect();
        let last_entry = digests
            .len()
            .checked_sub(1)
            .and_then(|last| entries.get(last))
            .cloned();
        Self {
            digests,
            last_entry,
            vouchers: HashMap::new(),
            walked: Vec::new(),
        }
    }

    /// The entry the head of the whole served log names, absent on an empty
    /// log (`SYNC-218`).
    pub(crate) fn last_entry(&self) -> Option<&MembershipEntry> {
        self.last_entry.as_ref()
    }

    /// Whether `entry` proves `head`, a head of `document` (`SYNC-219`).
    /// The entry sits at the place before the head and hashes to its
    /// digest. Its author signed it, under an act this log allows that
    /// author. A self-join proves nothing: any user may sign one and keep
    /// it from the relay.
    pub(crate) fn vouches(
        &self,
        document: Id<Document>,
        head: LogHead,
        entry: Option<&MembershipEntry>,
    ) -> bool {
        proves(&self.vouchers, document, head, entry)
    }

    /// The head of the whole served log.
    pub(crate) fn last(&self) -> LogHead {
        LogHead {
            position: place_after(self.digests.len()),
            previous: self.digests.last().copied(),
        }
    }

    /// Whether the valid walk of the served log passes through `head`: the
    /// empty head, or the head after one of its valid entries. A served entry
    /// that the walk refused clears no head under check (`SYNC-207`, audit
    /// `W202`).
    pub(crate) fn walked_through(&self, head: LogHead) -> bool {
        head == LogHead::EMPTY || self.walked.contains(&head)
    }

    /// Whether the served log passes through `head`: the empty head, or an
    /// entry at the place before it with its digest (`SYNC-207`). A head
    /// past the served log, or one that forks from it, is not held. The
    /// search starts at the end, where a current peer's head sits.
    pub(crate) fn holds(&self, head: LogHead) -> bool {
        match head.previous {
            None => head.is_empty(),
            Some(previous) => self
                .digests
                .iter()
                .enumerate()
                .rev()
                .any(|(place, d)| *d == previous && place_after(place).next() == head.position),
        }
    }
}

/// One document's log, as far as a chain of valid entries reaches.
pub(crate) struct Log {
    pub(super) held: HashMap<Id<User>, Held>,
    /// Every key the log granted a writing role, at any point.
    pub(super) signers: HashSet<FixedBytes<PublicKey>>,
    /// Where each key held a writing role, head by head (`SYNC-204`).
    pub(super) history: WriterHistory,
    /// Every document key a valid entry names while its author writes. Each
    /// key sits at the place of its entry, in log order (`SYNC-200`,
    /// `SYNC-221`).
    pub(super) named_at: Vec<NamedKey>,
    /// Every copy a valid creation, invite or self-join carries, in log
    /// order (`SYNC-348`).
    pub(super) copies: Vec<CommittedCopy>,
    /// The place of the latest valid entry by which a member left on their
    /// own (`SYNC-222`).
    pub(super) departed: Option<Seq<LogPlaces>>,
    /// The latest departure of each member who left on their own.
    pub(super) leaves: HashMap<Id<User>, Seq<LogPlaces>>,
    /// The latest departure of a leaver the space never held: a guest. It is
    /// [`Self::departed`] while no word of a space governs the log.
    pub(super) departed_outside: Option<Seq<LogPlaces>>,
    /// The latest revoke a writer signed of another member, with the key it
    /// installed (`SYNC-224`, `SYNC-225`).
    pub(super) revoked: Option<NamedKey>,
    /// Every key that signed a valid entry (`SYNC-205`).
    pub(super) authors: HashSet<FixedBytes<PublicKey>>,
    /// The member each signing key a valid entry named was bound to, the
    /// latest binding kept (`SYNC-215`).
    pub(super) bound: HashMap<FixedBytes<PublicKey>, Id<User>>,
    /// The keys that signed a binding of each key, every binding kept
    /// (`AUTHOR-034`).
    pub(super) binders: HashMap<FixedBytes<PublicKey>, HashSet<FixedBytes<PublicKey>>>,
    /// The keys that held the role of owner as they bound another key, or as
    /// they changed the role of its member (`AUTHOR-041`).
    pub(super) vouchers: HashMap<FixedBytes<PublicKey>, HashSet<FixedBytes<PublicKey>>>,
    /// The document whose log this is.
    #[cfg(test)]
    pub(super) document: Id<Document>,
    /// The lowest cap a revoke set on each key in each document, until a
    /// later entry grants that key a writing role again. A revoke another
    /// member signed names it (`SYNC-300`), and a departure names its
    /// leaver's own (`SYNC-306`). A revoke on the log of a channel's `meta`
    /// names one per document of the channel (`SYNC-311`).
    pub(super) caps: HashMap<FixedBytes<PublicKey>, CapsByDocument>,
    /// The snapshots the removals name as standing, in the order of the log
    /// (`SYNC-401`). A later grant takes none away.
    pub(super) standing_snapshots: Vec<Standing>,
    /// Every document a valid revoke names a cap for. The relay checks each
    /// one against the channel at the post (`SRV-358`), so the set proves
    /// the document stood in the channel then (`SYNC-329`).
    pub(super) capped_documents: HashSet<Id<Document>>,
    /// Each set of caps a later grant lifted, with the place of the head
    /// after that grant (`SYNC-301`).
    pub(super) readmitted: HashMap<FixedBytes<PublicKey>, Vec<Lifted>>,
    /// The members another member removed, and nobody invited since.
    pub(super) removed_by_others: HashSet<Id<User>>,
    /// The key that signed the valid first entry, the creation.
    pub(super) creator: Option<FixedBytes<PublicKey>>,
    /// Whether the wrapped key carried an anchor at all.
    pub(super) anchored: bool,
    /// The anchor the walk started from.
    pub(super) anchor: Option<FixedBytes<EntryDigest>>,
    /// The place and the previous digest the next entry takes.
    pub(super) next: LogHead,
    /// The heads of every entry served, valid or not.
    pub(super) heads: ServedHeads,
}

impl Log {
    /// What the log says of `member`, and the role its latest valid entry
    /// gives them (`SYNC-108`, `SYNC-109`, `SYNC-110`).
    pub(crate) fn standing(&self, member: Id<User>) -> (MemberStanding, Option<Role>) {
        match self.held.get(&member) {
            Some(held) if held.present => (MemberStanding::Verified, Some(held.role)),
            Some(_) => (MemberStanding::Revoked, None),
            None => (MemberStanding::Unverified, None),
        }
    }

    /// The signing keys whose erasure of a thread name a census takes
    /// (`SYNC-322`, `SYNC-327`). These are the present owners. A log with no
    /// owner, as a direct message holds, gives every present writer. The walk reads the
    /// roles from signed entries, so the relay cannot drop an owner to widen
    /// the set.
    pub(crate) fn erasure_keys(&self) -> HashSet<FixedBytes<PublicKey>> {
        let present = || self.held.values().filter(|held| held.present);
        let ownerless = !present().any(|held| held.role == Role::Owner);
        present()
            .filter(|held| {
                if ownerless {
                    writing_rank(held.role).is_some()
                } else {
                    held.role == Role::Owner
                }
            })
            .map(|held| held.key)
            .collect()
    }

    /// The signing keys whose removal of a catalogue entry a client takes
    /// (`SYNC-373`): the present owners of the space. The walk reads
    /// the roles from signed entries, so the relay cannot add a key.
    pub(crate) fn removal_keys(&self) -> HashSet<FixedBytes<PublicKey>> {
        self.held
            .values()
            .filter(|held| held.present && held.role == Role::Owner)
            .map(|held| held.key)
            .collect()
    }

    /// Whether a valid revoke of the log names a cap for `document`
    /// (`SYNC-329`). No erasure covers such a document.
    pub(crate) fn caps_document(&self, document: Id<Document>) -> bool {
        self.capped_documents.contains(&document)
    }

    /// The keys a key link may be signed by (`SYNC-121`): every key the log
    /// granted a writing role. `None` for a document whose wrap carried no
    /// anchor, which predates the log.
    pub(crate) fn signers(&self) -> Option<&HashSet<FixedBytes<PublicKey>>> {
        self.anchored.then_some(&self.signers)
    }

    /// The key that signed the creation, when the walk reached it.
    pub(crate) fn creator(&self) -> Option<&FixedBytes<PublicKey>> {
        self.creator.as_ref()
    }

    /// Who may sign a key link, head by head (`SYNC-204`). Unchecked for a
    /// document whose wrap carried no anchor, which predates the log.
    pub(crate) fn link_signers(&self) -> LinkSigners {
        if self.anchored {
            LinkSigners::Granted(self.history.clone())
        } else {
            LinkSigners::Unchecked
        }
    }

    /// The document keys a writer named in a valid entry, each at the place
    /// of that entry, in log order (`SYNC-200`, `SYNC-221`). `None` for a
    /// document whose wrap carried no anchor: no entry of it is checked, so
    /// none names a key.
    pub(crate) fn named_at(&self) -> Option<&[NamedKey]> {
        self.anchored.then_some(self.named_at.as_slice())
    }

    /// The copies valid entries commit to (`SYNC-348`). Empty for a log
    /// with no anchor, which checks no entry.
    pub(crate) fn copies(&self) -> &[CommittedCopy] {
        if self.anchored { &self.copies } else { &[] }
    }

    /// Whether the log, walked from its anchor, bound `member` and no one
    /// else, revoked members included (`SETTINGS-067`).
    pub(crate) fn binds_only(&self, member: Id<User>) -> bool {
        self.anchored && self.held.len() == 1 && self.held.contains_key(&member)
    }

    /// The member a valid entry last bound `key` to (`SYNC-215`).
    pub(crate) fn member_of(&self, key: &FixedBytes<PublicKey>) -> Option<Id<User>> {
        self.bound.get(key).copied()
    }

    /// The place of the latest departure the log holds: a valid entry by
    /// which a member left on their own (`SYNC-222`). The leaver holds every
    /// key in force before it, and the debt it leaves is the relay's word.
    #[cfg(test)]
    pub(crate) fn departed_at(&self) -> Option<Seq<LogPlaces>> {
        self.departed
    }

    /// The place of the latest departure that owes a rotation, while the
    /// catalogue says `pin` of the channel key (`SYNC-222`).
    ///
    /// A member of the space who leaves a public channel still reads its key
    /// in the catalogue, so their departure owes none. A member who left the
    /// space too owes the rotation of the space, which re-keys each channel
    /// and ends with a new pin. A guest reads no catalogue, so their
    /// departure counts. With no pinned key, each departure counts.
    pub(crate) fn owing_departure(
        &self,
        pin: Option<crate::key_vouch::CataloguePin>,
    ) -> Option<Seq<LogPlaces>> {
        match pin {
            Some(crate::key_vouch::CataloguePin::Key(_)) => self.departed_outside,
            Some(crate::key_vouch::CataloguePin::Unreadable) | None => self.departed,
        }
    }

    /// The latest revoke a writer signed of another member, and the key it
    /// installed (`SYNC-224`). The revoked member holds every key before
    /// that one. Only that key, or a key the chain leads back to it,
    /// seals for the members who stay.
    pub(crate) fn revoked_at(&self) -> Option<NamedKey> {
        self.revoked
    }

    /// Whether a valid entry of an anchored log was signed by the key `pin`
    /// names (`SYNC-205`). The relay cannot forge that signature, and the
    /// entry names the digest before it back to the first. So the anchor
    /// the walk started from is the one the pinned inviter's log starts from.
    ///
    /// The pin covers the signing key and the digest of the member keys a
    /// valid entry bound to it (`SYNC-359`). A pin of version 1 covered the
    /// signing key alone under another tag, and matches no author.
    pub(crate) fn signed_under(&self, pin: &FixedBytes<ambre_core::InviterPin>) -> bool {
        self.anchored
            && self
                .authors
                .iter()
                .filter_map(|key| self.pin_of(key))
                .any(|held| held == *pin)
    }

    /// Whether a valid entry of an anchored log was signed by `key`, this
    /// client's own (`SYNC-210`). Its own key needs no pin.
    pub(crate) fn signed_by(&self, key: &FixedBytes<PublicKey>) -> bool {
        self.anchored && self.authors.contains(key)
    }

    /// The pin of `key` with the digest of the member keys the log holds
    /// beside it, `None` for a key no member holds now.
    fn pin_of(&self, key: &FixedBytes<PublicKey>) -> Option<FixedBytes<ambre_core::InviterPin>> {
        let member = self.bound.get(key)?;
        let held = self.held.get(member).filter(|held| held.key == *key)?;
        Some(ambre_crypto::inviter_pin(key, &held.keys))
    }

    /// Whether the log lets `key` stand for `member` in the directory that
    /// names the author of a delta or a presence sample (`SYNC-215`). A
    /// valid entry must have bound that key to that member. An unanchored
    /// log checks nothing, and lets every row of the relay stand.
    pub(crate) fn binds(&self, key: &FixedBytes<PublicKey>, member: Id<User>) -> bool {
        !self.anchored || self.bound.get(key) == Some(&member)
    }

    /// The pins of the signing keys of every member the log keeps: the roots
    /// an accepted Murmure log adds to the session (`SYNC-237`). An
    /// unanchored log verifies nobody, so it adds none.
    pub(crate) fn member_pins(&self) -> Vec<FixedBytes<ambre_core::InviterPin>> {
        if !self.anchored {
            return Vec::new();
        }
        self.held
            .values()
            .filter(|held| held.present)
            .map(|held| ambre_crypto::inviter_pin(&held.key, &held.keys))
            .collect()
    }

    /// The signing key of `member` while the log keeps them a member: the key a call
    /// checks a join against (`CALL-019`).
    pub(crate) fn present_key(&self, member: Id<User>) -> Option<FixedBytes<PublicKey>> {
        self.held
            .get(&member)
            .filter(|held| held.present)
            .map(|held| held.key)
    }

    /// The snapshots of `document` the removals name as standing.
    pub(super) fn standing_in(&self, document: Id<Document>) -> Vec<Standing> {
        self.standing_snapshots
            .iter()
            .filter(|standing| standing.snapshot.document == document)
            .copied()
            .collect()
    }

    /// Whether `key` is the signing key of a member the log keeps.
    pub(crate) fn holds_key(&self, key: &FixedBytes<PublicKey>) -> bool {
        self.held
            .values()
            .any(|held| held.present && held.key == *key)
    }

    /// The digest of the keys a valid entry named for `member` beside its signing key,
    /// while the log keeps them a member (`SYNC-369`). A call join names those keys, and a
    /// participant checks them against this digest (`CALL-169`).
    pub(crate) fn present_keys_digest(
        &self,
        member: Id<User>,
    ) -> Option<FixedBytes<ambre_core::MemberKeysDigest>> {
        self.held
            .get(&member)
            .filter(|held| held.present)
            .map(|held| held.keys)
    }

    /// The key the entry that added `member` wraps, when the log reaches it.
    pub(crate) fn wraps(&self, member: Id<User>) -> Option<FixedBytes<KeyId>> {
        self.held
            .get(&member)
            .filter(|held| held.present)
            .and_then(|held| held.wraps)
    }

    /// Whether the log binds `key` to a member other than `member`. An
    /// invite of `member` under that key is refused, since no valid entry
    /// could carry it (audit `P58`).
    pub(crate) fn binds_elsewhere(&self, member: Id<User>, key: &FixedBytes<PublicKey>) -> bool {
        key_held_elsewhere(&self.held, member, key)
    }

    /// Whether the log last bound `member`, present or revoked since, under
    /// other keys than `key` and the digest `keys`. Every key derives from the Master Seed, and the
    /// relay writes them once. So no honest answer serves other keys for a
    /// member the log bound (`SYNC-217`, `SYNC-324`, `SYNC-325`, `SYNC-326`,
    /// `SYNC-369`).
    pub(crate) fn holds_other_keys(
        &self,
        member: Id<User>,
        key: &FixedBytes<PublicKey>,
        keys: &FixedBytes<MemberKeysDigest>,
    ) -> bool {
        self.held
            .get(&member)
            .is_some_and(|held| !held.names(key, keys))
    }

    /// The anchor the walk started from.
    pub(crate) fn anchor(&self) -> Option<FixedBytes<EntryDigest>> {
        self.anchor
    }

    /// The head after the last valid entry of the walk: the empty head when
    /// no entry is valid (audit `P27`).
    pub(crate) fn walked_head(&self) -> LogHead {
        self.history.heads.last().copied().unwrap_or(LogHead::EMPTY)
    }

    /// Whether the valid walk passes through `head`: the empty head, or the
    /// head after one of its valid entries (audit `P27`).
    pub(crate) fn walked_through(&self, head: LogHead) -> bool {
        self.history.heads.contains(&head)
    }

    /// The place and the previous digest the next entry takes. They follow
    /// every entry served, valid or not: the relay appends at its own end.
    pub(crate) fn next(&self) -> LogHead {
        self.next
    }

    /// Whether `head` lies past this log, and `entry` proves it: a member
    /// this log allows signed the entry the head names (`SYNC-219`,
    /// `CALL-137`). The served heads are read in place, with no copy.
    pub(crate) fn proves_past(
        &self,
        document: Id<Document>,
        head: LogHead,
        entry: Option<&MembershipEntry>,
    ) -> bool {
        !self.heads.holds(head) && proves(&self.held, document, head, entry)
    }

    /// Whether this log passes through the head of `earlier`: it holds every
    /// entry `earlier` served, and maybe more (`CALL-138`). A log the relay
    /// rolled back, or forked, does not.
    pub(crate) fn extends(&self, earlier: &Self) -> bool {
        self.heads.holds(earlier.next)
    }

    /// The heads of every entry served, which a signed head is checked
    /// against (`SYNC-207`), and the members that vouch for an entry past
    /// them (`SYNC-219`).
    pub(crate) fn heads(&self) -> ServedHeads {
        ServedHeads {
            vouchers: self.held.clone(),
            walked: self.history.heads.clone(),
            ..self.heads.clone()
        }
    }
}
