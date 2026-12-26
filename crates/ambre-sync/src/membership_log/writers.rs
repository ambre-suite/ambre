//! A walk of the log hands each document the keys whose deltas it takes. A
//! revoke caps a writer at the clock its entry names. A later grant lifts
//! that cap for the deltas signed under a head past it.

use super::*;

/// The signing keys whose deltas and snapshots this client applies
/// (`SYNC-211`).
///
/// The set is every key the verified log granted a writing role, at any
/// point. The set only grows, so peers that hold one log give one delta one
/// verdict (`AUTHOR-007`). A demotion thus never erases history that one
/// peer applied before it.
///
/// A writer another member revoked keeps its place, under the cap its revoke
/// names: a delta of it past that clock counts nowhere (`SYNC-300`). A writer
/// who left keeps its place under the cap its departure names, the same way
/// (`SYNC-306`). A later
/// grant readmits the writer from the head after its own entry alone. A delta
/// past the cap then counts only when it signs a head of the walk at or past
/// that place (`SYNC-301`). The caps and the heads are in the log, so every peer
/// that holds the log gives a delta one verdict.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Writers {
    /// No anchored log: a local document, or one older than the log. Its
    /// deltas stand on their seal alone, as its links do (`SYNC-121`).
    #[default]
    Unchecked,
    /// The keys the walk granted a writing role, and the cap a revoke set on
    /// each key it ended.
    Granted {
        keys: HashSet<FixedBytes<PublicKey>>,
        caps: HashMap<FixedBytes<PublicKey>, Seq<DeltaAuthor>>,
        readmitted: Readmitted,
        /// The member each key was bound to by a valid entry, a past member
        /// included (`AUTHOR-048`). It names who signed a delta the caps
        /// admit, and grants nothing. Shared, so a clone copies none of it.
        members: std::sync::Arc<HashMap<FixedBytes<PublicKey>, Id<User>>>,
        /// The snapshots of this document a removal names as standing
        /// (`SYNC-401`). Shared, as `members` is.
        standing: std::sync::Arc<Vec<Standing>>,
    },
}

/// The writers a later grant readmitted past a cap, and the heads of the
/// walk a delta past that cap may sign (`SYNC-301`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Readmitted {
    /// Each readmission of each key, oldest first.
    by_key: HashMap<FixedBytes<PublicKey>, Vec<Readmission>>,
    /// Every head the valid walk passes through, kept only when a key was
    /// readmitted.
    heads: Vec<LogHead>,
}

/// One readmission of a capped writer (`SYNC-301`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Readmission {
    /// The cap the revoke set: a delta at or below it counts whatever head
    /// it signs.
    pub(crate) cap: Seq<DeltaAuthor>,
    /// The place of the head right after the grant. A delta past the cap
    /// must sign a head of the walk at or past it.
    pub(crate) from: Seq<LogPlaces>,
}

/// The cap of one key in each document a revoke named (`SYNC-311`). A
/// floored revoke also caps every other document of the channel
/// (`SYNC-315`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct CapsByDocument {
    pub(super) named: HashMap<Id<Document>, Seq<DeltaAuthor>>,
    pub(super) elsewhere: Option<Seq<DeltaAuthor>>,
}

impl CapsByDocument {
    /// The cap in `document`: the one a revoke named, else the floor.
    fn get(&self, document: &Id<Document>) -> Option<&Seq<DeltaAuthor>> {
        self.named.get(document).or(self.elsewhere.as_ref())
    }
}

/// One snapshot a removal names as standing, with the key and the role of the
/// member it ended (`SYNC-401`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Standing {
    pub(super) key: FixedBytes<PublicKey>,
    pub(super) snapshot: ambre_protocol::StandingSnapshot,
    pub(super) role: Role,
}

/// One set of caps a later grant lifted, which [`Writers::of_in`] reads as
/// a [`Readmission`] in each document it names (`SYNC-301`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Lifted {
    pub(super) caps: CapsByDocument,
    pub(super) from: Seq<LogPlaces>,
}

impl Readmitted {
    /// Whether a delta `signer` signed at `clock` under `head` passes every
    /// readmission of its key. It passes at or below the cap, or under a head
    /// of the walk at or past the grant. A writer who stood excluded never read
    /// that head, since its digest seals the grant itself.
    fn admits(
        &self,
        signer: &FixedBytes<PublicKey>,
        clock: Seq<DeltaAuthor>,
        head: LogHead,
    ) -> bool {
        self.by_key.get(signer).is_none_or(|readmissions| {
            readmissions.iter().all(|readmission| {
                clock <= readmission.cap
                    || (head.position >= readmission.from && self.heads.contains(&head))
            })
        })
    }

    /// Whether `clock` lies at or below every cap a later grant lifted on
    /// `signer`. A snapshot names no head, so a clock it folds past such a
    /// cap may be a write of the exclusion (`SYNC-301`).
    fn under_every_cap(&self, signer: &FixedBytes<PublicKey>, clock: Seq<DeltaAuthor>) -> bool {
        self.by_key.get(signer).is_none_or(|readmissions| {
            readmissions
                .iter()
                .all(|readmission| clock <= readmission.cap)
        })
    }
}

impl Writers {
    /// What the walked `log` grants in the document of the log itself.
    #[cfg(test)]
    pub(crate) fn of(log: &Log) -> Self {
        Self::of_in(log, log.document)
    }

    /// What the walked `log` grants in `document`: the document of the log,
    /// or a document of the channel whose `meta` keeps the log. Each
    /// document numbers the clocks of an author on its own, so a cap binds
    /// the document its revoke names alone (`SYNC-311`).
    pub(crate) fn of_in(log: &Log, document: Id<Document>) -> Self {
        log.signers().map_or(Self::Unchecked, |keys| {
            let caps: HashMap<_, _> = log
                .caps
                .iter()
                .filter_map(|(key, caps)| caps.get(&document).map(|cap| (*key, *cap)))
                .collect();
            let by_key: HashMap<_, Vec<_>> = log
                .readmitted
                .iter()
                .filter_map(|(key, lifted)| {
                    let readmissions: Vec<_> = lifted
                        .iter()
                        .filter_map(|lift| {
                            lift.caps.get(&document).map(|cap| Readmission {
                                cap: *cap,
                                from: lift.from,
                            })
                        })
                        .collect();
                    (!readmissions.is_empty()).then_some((*key, readmissions))
                })
                .collect();
            Self::Granted {
                keys: keys.clone(),
                caps,
                readmitted: Readmitted {
                    heads: if by_key.is_empty() {
                        Vec::new()
                    } else {
                        log.history.heads.clone()
                    },
                    by_key,
                },
                members: std::sync::Arc::new(log.bound.clone()),
                standing: std::sync::Arc::new(log.standing_in(document)),
            }
        })
    }

    /// The member a valid entry of the walked log bound `signer` to, present
    /// or past (`AUTHOR-048`). `None` for a log that verifies nobody.
    pub(crate) fn member_of(&self, signer: &FixedBytes<PublicKey>) -> Option<Id<User>> {
        self.members().get(signer).copied()
    }

    /// Each key a valid entry of the walked log bound, with its member.
    pub(crate) fn members(&self) -> &HashMap<FixedBytes<PublicKey>, Id<User>> {
        static NOBODY: std::sync::LazyLock<HashMap<FixedBytes<PublicKey>, Id<User>>> =
            std::sync::LazyLock::new(HashMap::new);
        match self {
            Self::Unchecked => &NOBODY,
            Self::Granted { members, .. } => members,
        }
    }

    /// The writers `keys`, none of them capped.
    pub(crate) fn granted(keys: HashSet<FixedBytes<PublicKey>>) -> Self {
        Self::capped(keys, HashMap::new())
    }

    /// The keys the walk granted a writing role, in ascending order, as a
    /// kept log holds them (`SYNC-335`). The order of a set changes with each
    /// set, so a kept log compares equal only once sorted. A log with no
    /// anchor grants none: a later session never reads it as a log that
    /// admits every author.
    pub(crate) fn kept_keys(&self) -> Vec<FixedBytes<PublicKey>> {
        let mut kept: Vec<_> = match self {
            Self::Unchecked => Vec::new(),
            Self::Granted { keys, .. } => keys.iter().copied().collect(),
        };
        kept.sort_unstable();
        kept
    }

    /// The writers `keys`, each key of `caps` capped at its clock, none of
    /// them readmitted.
    pub(crate) fn capped(
        keys: HashSet<FixedBytes<PublicKey>>,
        caps: HashMap<FixedBytes<PublicKey>, Seq<DeltaAuthor>>,
    ) -> Self {
        Self::Granted {
            keys,
            caps,
            readmitted: Readmitted::default(),
            members: std::sync::Arc::default(),
            standing: std::sync::Arc::default(),
        }
    }

    /// What the walked `log` grants under `rule`, in the document of the log.
    #[cfg(test)]
    pub(crate) fn under(log: &Log, rule: &LogRule) -> Self {
        Self::under_in(log, rule, log.document)
    }

    /// What the walked `log` grants under `rule`, in `document` as
    /// [`Self::of_in`] reads it. A log a space lists, and whose creation no
    /// writer of that space signed, grants no writer (audit `N16`,
    /// `SYNC-230`). An empty word is a space this client has not walked yet,
    /// and decides nothing.
    pub(crate) fn under_in(log: &Log, rule: &LogRule, document: Id<Document>) -> Self {
        match Self::of_in(log, document) {
            Self::Granted { .. } if rule.root_of(log) == Root::Stranger => {
                Self::granted(HashSet::new())
            }
            writers => writers,
        }
    }

    /// Whether a delta or a snapshot `signer` signed may reach the document,
    /// whatever its clock. A capped writer passes here, and
    /// [`Self::admits_delta`] reads its clock.
    pub(crate) fn admits(&self, signer: &FixedBytes<PublicKey>) -> bool {
        match self {
            Self::Unchecked => true,
            Self::Granted { keys, .. } => keys.contains(signer),
        }
    }

    /// Whether a delta `signer` signed at `clock` under the log head `head`
    /// may reach the document. The log must grant the signer a writing role,
    /// and no revoke may cap it below `clock` (`SYNC-300`). A writer a later
    /// grant readmitted writes past the cap only under a head at or past
    /// that grant (`SYNC-301`).
    pub(crate) fn admits_delta(
        &self,
        signer: &FixedBytes<PublicKey>,
        clock: Seq<DeltaAuthor>,
        head: LogHead,
    ) -> bool {
        self.admits(signer)
            && self.cap(signer).is_none_or(|cap| clock <= cap)
            && self.readmits(signer, clock, head)
    }

    /// Whether a delta `signer` signed at `clock` under `head` passes every
    /// readmission of its key (`SYNC-301`).
    pub(crate) fn readmits(
        &self,
        signer: &FixedBytes<PublicKey>,
        clock: Seq<DeltaAuthor>,
        head: LogHead,
    ) -> bool {
        match self {
            Self::Unchecked => true,
            Self::Granted { readmitted, .. } => readmitted.admits(signer, clock, head),
        }
    }

    /// The cap a revoke set on `signer`, if any (`SYNC-300`).
    pub(crate) fn cap(&self, signer: &FixedBytes<PublicKey>) -> Option<Seq<DeltaAuthor>> {
        match self {
            Self::Unchecked => None,
            Self::Granted { caps, .. } => caps.get(signer).copied(),
        }
    }

    /// Whether a snapshot that folds `folded`, the highest clock of each
    /// author it holds, holds a delta past a cap. Such a snapshot opens
    /// nothing, whoever signed it (`SYNC-300`, `SYNC-304`).
    ///
    /// A cap a later grant lifted still counts. The snapshot names no head
    /// for the clocks it folds, so it cannot prove that a clock past that
    /// cap was signed after the grant. It thus fails closed, and the deltas
    /// replay one by one under their heads (`SYNC-301`, `SYNC-316`).
    #[cfg(test)]
    pub(crate) fn folds_past_cap(
        &self,
        folded: &[(FixedBytes<PublicKey>, Seq<DeltaAuthor>)],
    ) -> bool {
        self.folds_past_cap_under(folded, None)
    }

    /// Whether a snapshot that folds `folded` holds a delta past a cap. A
    /// member other than its author confirmed it under the log head `proof`.
    /// That member applied each folded delta under its own check at that
    /// head. A lifted cap thus reads `proof` as the head of a signed delta
    /// (`SYNC-317`). A standing cap still counts whatever the head.
    pub(crate) fn folds_past_cap_under(
        &self,
        folded: &[(FixedBytes<PublicKey>, Seq<DeltaAuthor>)],
        proof: Option<LogHead>,
    ) -> bool {
        folded.iter().any(|(author, clock)| match proof {
            None => self.folds_past_cap_of(author, *clock),
            Some(head) => {
                self.cap(author).is_some_and(|cap| *clock > cap)
                    || !self.readmits(author, *clock, head)
            }
        })
    }

    /// The head of the walk these writers come from, when it readmits a
    /// writer: the head a confirmation signs (`AUTHOR-038`). A walk that
    /// readmits nobody names none, so its confirmation proves no fold past
    /// a lifted cap.
    pub(crate) fn proof_head(&self) -> Option<LogHead> {
        match self {
            Self::Unchecked => None,
            Self::Granted { readmitted, .. } if readmitted.by_key.is_empty() => None,
            Self::Granted { readmitted, .. } => readmitted.heads.last().copied(),
        }
    }

    /// Whether `author`'s deltas up to `clock`, folded with no head, pass
    /// a cap of `author`, standing or lifted (`SYNC-316`).
    pub(crate) fn folds_past_cap_of(
        &self,
        author: &FixedBytes<PublicKey>,
        clock: Seq<DeltaAuthor>,
    ) -> bool {
        match self {
            Self::Unchecked => false,
            Self::Granted {
                caps, readmitted, ..
            } => {
                caps.get(author).is_some_and(|cap| clock > *cap)
                    || !readmitted.under_every_cap(author, clock)
            }
        }
    }

    /// Whether a snapshot `signer` signed may stand. A capped writer's
    /// snapshot names no clock, so it is refused whole, and its deltas
    /// replay under the cap instead (`SYNC-300`). A readmitted writer's
    /// snapshot names no head, so it could hold a write of the exclusion: it
    /// is refused the same way (`SYNC-301`). A snapshot a removal names as
    /// standing is the exception, [`Self::names_standing`].
    pub(crate) fn admits_snapshot(&self, signer: &FixedBytes<PublicKey>) -> bool {
        let readmitted = match self {
            Self::Unchecked => false,
            Self::Granted { readmitted, .. } => readmitted.by_key.contains_key(signer),
        };
        self.admits(signer) && self.cap(signer).is_none() && !readmitted
    }

    /// Whether the removal of `signer` names the snapshot of digest `blob`
    /// as standing in this document (`SYNC-401`). The name says that it stood
    /// while its author was a member, and nothing of its content.
    pub(crate) fn names_standing(
        &self,
        signer: &FixedBytes<PublicKey>,
        blob: &FixedBytes<SnapshotDigest>,
    ) -> bool {
        match self {
            Self::Unchecked => false,
            Self::Granted { standing, .. } => standing
                .iter()
                .any(|named| named.key == *signer && named.snapshot.blob == *blob),
        }
    }

    /// Whether the writers `later`, which a refresh of the members walked,
    /// may replace these (`SYNC-214`). The set only grows, so a later walk
    /// keeps every key this one granted. A walk the relay re-rooted, or one
    /// it left unanchored by dropping our row, keeps none of them.
    pub(crate) fn grows_into(&self, later: &Self) -> bool {
        match (self, later) {
            (Self::Unchecked, _) => true,
            (Self::Granted { .. }, Self::Unchecked) => false,
            (Self::Granted { keys: held, .. }, Self::Granted { keys: walked, .. }) => {
                held.is_subset(walked)
            }
        }
    }
}

/// The signing keys whose confirmation of a snapshot an open trusts
/// (`AUTHOR-030`).
///
/// The set is the key of each member the log holds present. A reader holds
/// the deltas as a writer does, so either may confirm. The relay cannot sign
/// an entry, so it cannot add a key of its own. A removed member, and a key
/// its member replaced, confirm nothing (`AUTHOR-035`).
///
/// Each key keeps the keys that signed a binding of it. A confirmer that an
/// editor bound does not count for that editor. Else the editor invites a
/// second account of their own to confirm their snapshot (`AUTHOR-034`,
/// audit `W203`). An owner's snapshot counts the confirmers the owner
/// bound: the owner ruled so on 2026-11-19 (`AUTHOR-036`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Confirmers {
    /// No anchored log: a local document, or one older than the log. A
    /// confirmation then stands on its signature alone.
    #[default]
    Unchecked,
    /// The keys of the present members, and the keys of the present owners.
    Granted(Box<ConfirmerKeys>),
}

/// What an anchored log grants a confirmer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ConfirmerKeys {
    /// The key of each present member.
    present: HashSet<FixedBytes<PublicKey>>,
    /// The keys that signed a binding of each key the log bound, every
    /// binding kept. A key no longer present stays, since the chains of
    /// bindings run through it (`AUTHOR-041`).
    binders: HashMap<FixedBytes<PublicKey>, HashSet<FixedBytes<PublicKey>>>,
    /// The keys of `binders` that were an owner as they signed, present or
    /// not.
    owner_binders: HashMap<FixedBytes<PublicKey>, HashSet<FixedBytes<PublicKey>>>,
    /// The key of each present member whose role is owner.
    owners: HashSet<FixedBytes<PublicKey>>,
    /// The snapshots of the document a removal names as standing
    /// (`SYNC-401`).
    standing: Vec<Standing>,
}

impl ConfirmerKeys {
    /// Whether `from` reaches `to` up the chain of bindings: `to` bound
    /// `from`, or bound a key that bound it, and so on. A key never reaches
    /// itself through its own binding.
    fn bound_by(&self, from: &FixedBytes<PublicKey>, to: &FixedBytes<PublicKey>) -> bool {
        self.climbs(from, |_, binder| binder == to, None)
    }

    /// Whether the chain of bindings above `from` meets a binding `found`
    /// names, passing through no key equal to `avoid`. `found` reads the key
    /// bound, then the key that bound it. Each key is visited once, so
    /// a cycle of bindings ends the climb.
    fn climbs(
        &self,
        from: &FixedBytes<PublicKey>,
        found: impl Fn(&FixedBytes<PublicKey>, &FixedBytes<PublicKey>) -> bool,
        avoid: Option<&FixedBytes<PublicKey>>,
    ) -> bool {
        let mut seen: HashSet<FixedBytes<PublicKey>> = HashSet::from([*from]);
        let mut frontier = vec![*from];
        while let Some(key) = frontier.pop() {
            for binder in self.binders.get(&key).into_iter().flatten() {
                if Some(binder) == avoid || !seen.insert(*binder) {
                    continue;
                }
                if found(&key, binder) {
                    return true;
                }
                frontier.push(*binder);
            }
        }
        false
    }
}

impl Confirmers {
    /// What the walked `log` grants. The log is read at the head of its
    /// walk, which holds every removal up to the snapshot's horizon. A
    /// member removed after the horizon thus counts for no snapshot: the
    /// open fails closed and checks it after the replay. The exception is a
    /// snapshot of `document` that the removal names as standing
    /// (`SYNC-401`).
    pub(crate) fn of_in(log: &Log, document: Id<Document>) -> Self {
        if !log.anchored {
            return Self::Unchecked;
        }
        let present = || log.held.values().filter(|held| held.present);
        Self::Granted(Box::new(ConfirmerKeys {
            present: present().map(|held| held.key).collect(),
            binders: log.binders.clone(),
            owner_binders: log.owner_binders.clone(),
            owners: present()
                .filter(|held| held.role == Role::Owner)
                .map(|held| held.key)
                .collect(),
            standing: log.standing_in(document),
        }))
    }

    /// [`Self::of_in`] in the document of the log itself.
    #[cfg(test)]
    pub(crate) fn of(log: &Log) -> Self {
        Self::of_in(log, log.document)
    }

    /// The grant of a log whose present members hold `members`, each with
    /// the keys that bound it, and whose present owners hold `owners`.
    #[cfg(test)]
    pub(crate) fn granted(
        members: HashMap<FixedBytes<PublicKey>, HashSet<FixedBytes<PublicKey>>>,
        owners: HashSet<FixedBytes<PublicKey>>,
    ) -> Self {
        Self::Granted(Box::new(ConfirmerKeys {
            present: members.keys().copied().collect(),
            binders: members,
            owner_binders: HashMap::new(),
            owners,
            standing: Vec::new(),
        }))
    }

    /// Whether a confirmation `confirmer` signed may stand for a member other
    /// than `author`, the author of the snapshot. The log holds `confirmer`
    /// as a present member (`AUTHOR-030`, `AUTHOR-035`). A present owner on
    /// either side counts (`AUTHOR-036`). Otherwise neither one bound the
    /// other along the whole chain of bindings (`AUTHOR-034`, `AUTHOR-041`).
    ///
    /// The chain above the confirmer also reaches an owner without passing
    /// through the author (audit `W607`). A present owner counts, and so does
    /// one that signed the binding while it held the role. So the members an
    /// owner invited still confirm for each other once that owner is gone.
    ///
    /// A past member whose removal names `blob` as standing counts for that
    /// blob as they did before it, on either side (`SYNC-401`).
    pub(crate) fn admits(
        &self,
        confirmer: &FixedBytes<PublicKey>,
        author: &FixedBytes<PublicKey>,
        blob: Option<&FixedBytes<SnapshotDigest>>,
    ) -> bool {
        match self {
            Self::Unchecked => true,
            Self::Granted(keys) => {
                // The last removal that names it says the role.
                let stood = |key: &FixedBytes<PublicKey>| {
                    let mut named = keys.standing.iter().rev();
                    named
                        .find(|named| named.key == *key && Some(&named.snapshot.blob) == blob)
                        .map(|named| named.role)
                };
                if !keys.present.contains(confirmer) && stood(confirmer).is_none() {
                    return false;
                }
                let owner = |key: &FixedBytes<PublicKey>| {
                    keys.owners.contains(key) || stood(key) == Some(Role::Owner)
                };
                let rooted = |bound: &FixedBytes<PublicKey>, binder: &FixedBytes<PublicKey>| {
                    owner(binder)
                        || keys
                            .owner_binders
                            .get(bound)
                            .is_some_and(|owners| owners.contains(binder))
                };
                if owner(author) || owner(confirmer) {
                    return true;
                }
                !keys.bound_by(confirmer, author)
                    && !keys.bound_by(author, confirmer)
                    && keys.climbs(confirmer, rooted, Some(author))
            }
        }
    }
}

/// One stretch of the log where a key held a writing role. It holds every
/// head from the place `from` up to the place `until`, which it excludes.
/// An open stretch runs to the end of the walk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct WriterSpan {
    pub(super) from: Seq<LogPlaces>,
    pub(super) until: Option<Seq<LogPlaces>>,
}

impl WriterSpan {
    /// Whether the head at `place` falls inside the stretch.
    pub(super) fn covers(&self, place: Seq<LogPlaces>) -> bool {
        self.from <= place && self.until.is_none_or(|until| place < until)
    }
}
