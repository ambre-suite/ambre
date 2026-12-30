//! The walk starts at the entry whose digest is the anchor, and stops at the
//! first entry that fails (`SYNC-103`, `SYNC-104`).

use super::*;

impl Log {
    /// Walks `entries` from the first, which must hash to `anchor`, and stops
    /// at the first entry that fails a check.
    pub(crate) fn walk(
        document: Id<Document>,
        anchor: Option<FixedBytes<EntryDigest>>,
        entries: &[MembershipEntry],
        self_join: SelfJoinRule,
    ) -> Self {
        Self::walk_with(document, anchor, entries, self_join, None)
    }

    /// [`Log::walk`] of a log a space lists. `space` says who has left it.
    fn walk_with(
        document: Id<Document>,
        anchor: Option<FixedBytes<EntryDigest>>,
        entries: &[MembershipEntry],
        self_join: SelfJoinRule,
        space: Option<&SpaceWord>,
    ) -> Self {
        let mut log = Self {
            held: HashMap::new(),
            signers: HashSet::new(),
            history: WriterHistory {
                heads: vec![LogHead::EMPTY],
                ..WriterHistory::default()
            },
            named_at: Vec::new(),
            copies: Vec::new(),
            departed: None,
            leaves: HashMap::new(),
            departed_outside: None,
            standing_snapshots: Vec::new(),
            revoked: None,
            authors: HashSet::new(),
            bound: HashMap::new(),
            binders: HashMap::new(),
            vouchers: HashMap::new(),
            #[cfg(test)]
            document,
            caps: HashMap::new(),
            capped_documents: HashSet::new(),
            readmitted: HashMap::new(),
            removed_by_others: HashSet::new(),
            creator: None,
            anchored: anchor.is_some(),
            anchor,
            next: LogHead {
                position: place_after(entries.len()),
                previous: entries.last().and_then(digest),
            },
            heads: ServedHeads::of(entries),
        };
        let mut previous = None;
        let mut last: Option<&MembershipEntry> = None;
        for (place, entry) in entries.iter().enumerate() {
            let fits = entry.document == document
                && place_after(place) == entry.position
                && entry.well_formed()
                && entry.previous == previous;
            let this = digest(entry);
            let continued = last.is_some_and(|last| continues(&log.held, last, entry));
            let valid = fits
                && match previous {
                    None => this.is_some() && this == anchor && log.creates(entry),
                    Some(_) => continued || log.allows(entry, self_join),
                };
            if !valid {
                break;
            }
            last = Some(entry);
            // The copy the entry carries, and the digest it commits to
            // (`SYNC-348`). The creation commits to no copy: the seal after
            // it commits to the creator's own (`SYNC-376`).
            let commits = matches!(
                entry.act,
                MembershipAct::Invite | MembershipAct::SelfJoin | MembershipAct::Seal
            );
            if let (true, Some(key), Some(wrap)) = (commits, entry.key, entry.wrap) {
                log.copies.push(CommittedCopy {
                    member: entry.member,
                    key,
                    wrap,
                });
            }
            if let Some(key) = log.writer_names(entry) {
                let named = NamedKey {
                    place: entry.position,
                    key,
                };
                log.named_at.push(named);
                // A revoke installs the key it names, and the revoked member
                // holds every key before it (`SYNC-224`).
                if entry.act == MembershipAct::Revoke {
                    log.revoked = Some(named);
                }
            }
            if let Some(key) = log.signer_of(entry) {
                if previous.is_none() {
                    log.creator = Some(key);
                }
                log.authors.insert(key);
                // Who bound the key this entry names, read before the entry
                // applies (`AUTHOR-034`).
                if matches!(
                    entry.act,
                    MembershipAct::Create | MembershipAct::Invite | MembershipAct::SelfJoin
                ) {
                    log.binders.entry(entry.member_key).or_default().insert(key);
                }
                // An owner who leaves or loses the role later still stands
                // behind the entry. A role change binds nobody, yet it is all
                // that stands for a creator, whom nobody invites
                // (`AUTHOR-041`).
                let by_owner = log
                    .held
                    .get(&entry.author)
                    .is_some_and(|held| held.present && held.role == Role::Owner);
                let vouched = match entry.act {
                    MembershipAct::Invite => Some(entry.member_key),
                    MembershipAct::ChangeRole => log.held.get(&entry.member).map(|held| held.key),
                    _ => None,
                };
                if let Some(vouched) = vouched.filter(|vouched| by_owner && *vouched != key) {
                    log.vouchers.entry(vouched).or_default().insert(key);
                }
            }
            // A revoke its member signed is a departure (`SYNC-127`). Its
            // continuations add caps alone, so the departure stays at its
            // own place.
            if entry.act == MembershipAct::Revoke && entry.author == entry.member && !continued {
                log.departed = Some(entry.position);
                log.departed_outside = log.departed;
                log.leaves.insert(entry.member, entry.position);
            }
            let role = if log.unproven_return(entry, space) {
                Role::Viewer
            } else {
                if entry.act == MembershipAct::Invite {
                    log.removed_by_others.remove(&entry.member);
                }
                entry.role
            };
            log.apply(entry, role);
            previous = this;
            if let Some(this) = this {
                log.history.heads.push(LogHead {
                    position: entry.position.next(),
                    previous: Some(this),
                });
            }
        }
        log
    }

    /// [`Log::walk`] under `rule`, then what the space says. A self-join
    /// counts only for a member the space holds or held, under the keys the
    /// space log binds (`SYNC-227`). A space writer may sign a key link of
    /// the channel (the Murmure spaces spec). A member the space removed
    /// reads as removed here too, though no entry of this log says so.
    pub(crate) fn walk_under(
        document: Id<Document>,
        anchor: Option<FixedBytes<EntryDigest>>,
        entries: &[MembershipEntry],
        rule: &LogRule,
    ) -> Self {
        // A self-join the space does not admit ends the chain, as any invalid
        // entry does (`SYNC-227`). No space word admits none: the space log
        // is not at hand, so the check fails closed.
        let reach = entries
            .iter()
            .position(|entry| {
                entry.act == MembershipAct::SelfJoin
                    && !rule
                        .space
                        .as_ref()
                        .is_some_and(|space| space.admits_joiner(entry))
            })
            .unwrap_or(entries.len());
        let mut log = Self::walk_with(
            document,
            anchor,
            entries.get(..reach).unwrap_or(entries),
            rule.self_join,
            rule.space.as_ref(),
        );
        // The relay appends at its own end, past every entry served.
        log.next = LogHead {
            position: place_after(entries.len()),
            previous: entries.last().and_then(digest),
        };
        log.heads = ServedHeads::of(entries);
        if let Some(space) = &rule.space {
            // A present member of the space reads the key of a public channel
            // in the catalogue, in the channel or not. One the space removed
            // owes their rotation there, and it re-keys each channel. Their
            // leave of this one adds nothing (`SYNC-222`).
            log.departed_outside = log
                .leaves
                .iter()
                .filter(|(member, _)| {
                    !space.present.contains_key(*member) && !space.removed.contains_key(*member)
                })
                .map(|(_, place)| *place)
                .max();
            log.signers.extend(space.writers.iter().cloned());
            // Only a present writer of the space signs at every head. A
            // former one, and a writer of this log the space removed, keep a
            // closed stretch (audit `N29`).
            log.history.space.extend(space.writing.iter().cloned());
            for member in space.removed.keys() {
                if let Some(held) = log.held.get_mut(member) {
                    held.present = false;
                    log.history.closed.insert(held.key, Closed::RemovedMember);
                }
            }
            log.drop_strangers(space);
            for key in space.writers.difference(&space.writing) {
                log.history.closed.insert(*key, Closed::FormerSpaceWriter);
            }
            for key in &space.writing {
                log.history.closed.remove(key);
            }
        }
        log
    }

    /// Whether `entry` adds back a member another member removed from this
    /// log, on the word of people the space holds no more. No clock orders
    /// this log and the log of its space, so the entry may be older than
    /// their departure, or signed after it. It then counts as a viewer's: it
    /// lifts no cap and gives no right to write (`SYNC-407`).
    fn unproven_return(&self, entry: &MembershipEntry, space: Option<&SpaceWord>) -> bool {
        // The author of a self-join is its member.
        matches!(entry.act, MembershipAct::SelfJoin | MembershipAct::Invite)
            && self.removed_by_others.contains(&entry.member)
            && space.is_some_and(|space| {
                space.removed.contains_key(&entry.member)
                    && space.removed.contains_key(&entry.author)
            })
    }

    /// Takes out each member the space never held whom only members gone from
    /// the space invited. A member who left could else invite an account of
    /// theirs after their departure (`SYNC-227`). A stranger they invited
    /// invites no one either.
    fn drop_strangers(&mut self, space: &SpaceWord) {
        let mut gone: HashSet<_> = space.removed.values().map(|keys| keys.key).collect();
        // Each turn takes one member out, so the members held bound the turns.
        for _ in 0..self.held.len() {
            let Some((member, key)) = self.held.iter().find_map(|(member, held)| {
                let known =
                    space.present.contains_key(member) || space.removed.contains_key(member);
                let binders = self.binders.get(&held.key);
                let stranger = held.present
                    && !known
                    && binders.is_some_and(|binders| binders.iter().all(|by| gone.contains(by)));
                stranger.then_some((*member, held.key))
            }) else {
                break;
            };
            if let Some(held) = self.held.get_mut(&member) {
                held.present = false;
            }
            self.signers.remove(&key);
            self.history.spans.remove(&key);
            gone.insert(key);
        }
    }

    /// Whether `entry` is a valid first entry: the creator adds themselves as
    /// owner, and signs it.
    fn creates(&self, entry: &MembershipEntry) -> bool {
        entry.act == MembershipAct::Create
            && entry.author == entry.member
            && entry.role == Role::Owner
            && signed_by(entry, &entry.member_key)
    }

    /// Whether the state so far allows `entry`, and its author signed it.
    fn allows(&self, entry: &MembershipEntry, self_join: SelfJoinRule) -> bool {
        allowed(&self.held, entry, self_join)
    }

    /// The key the valid `entry` names, when its author held a writing role
    /// as they signed it. A creator does; a self-joiner signs for themselves
    /// alone, so a self-join names no key a writer chose (`SYNC-200`). A
    /// departure names none either: the leaver would choose the key the
    /// members who stay keep (`SYNC-130`, `SYNC-222`).
    fn writer_names(&self, entry: &MembershipEntry) -> Option<FixedBytes<KeyId>> {
        let rank = match entry.act {
            MembershipAct::Create => Some(DocumentRank::Owner),
            // A seal names the key the creation already named.
            MembershipAct::SelfJoin | MembershipAct::Seal => None,
            MembershipAct::Revoke if entry.author == entry.member => None,
            MembershipAct::Invite | MembershipAct::ChangeRole | MembershipAct::Revoke => self
                .held
                .get(&entry.author)
                .filter(|held| held.present)
                .and_then(|held| held.role.document_rank()),
        };
        entry
            .key
            .filter(|_| rank.is_some_and(|rank| rank >= DocumentRank::Editor))
    }

    /// The key that signed the valid `entry`, read before it applies: the
    /// member's own for a creation and a self-join, the author's otherwise.
    fn signer_of(&self, entry: &MembershipEntry) -> Option<FixedBytes<PublicKey>> {
        match entry.act {
            MembershipAct::Create | MembershipAct::SelfJoin => Some(entry.member_key),
            MembershipAct::Invite
            | MembershipAct::ChangeRole
            | MembershipAct::Revoke
            | MembershipAct::Seal => self.held.get(&entry.author).map(|held| held.key),
        }
    }

    /// The signing key of `member` while the log keeps them a writer.
    fn writer_key(&self, member: Id<User>) -> Option<FixedBytes<PublicKey>> {
        self.held
            .get(&member)
            .filter(|held| held.present && writing_rank(held.role).is_some())
            .map(|held| held.key)
    }

    /// Applies one valid entry to the state, granting `role`. A change of who
    /// writes takes effect at the head after the entry (`SYNC-204`).
    fn apply(&mut self, entry: &MembershipEntry, role: Role) {
        let before = self.writer_key(entry.member);
        // A revoke caps the key it ends, at the clock its entry names under
        // the author's signature. Another member names the clock it applied
        // (`SYNC-300`). A leaver names the last clock it wrote, so a key it
        // loses later writes nothing past its departure (`SYNC-306`).
        // A revoke on the log of a channel's `meta` also caps the key in
        // each document it names, at the clock of that document
        // (`SYNC-311`).
        // A floored revoke caps the key at zero in each document of the
        // channel it names no cap for. A document the census missed thus
        // takes no write of it (`SYNC-315`).
        let named: Vec<(Id<Document>, Seq<DeltaAuthor>)> = entry
            .cap
            .map(|cap| (entry.document, cap))
            .into_iter()
            .chain(entry.document_caps.iter().map(|c| (c.document, c.cap)))
            .collect();
        let floored = entry.elsewhere == ambre_protocol::Elsewhere::Zero;
        let capped = (entry.act == MembershipAct::Revoke && (!named.is_empty() || floored))
            .then(|| self.held.get(&entry.member).map(|held| held.key))
            .flatten();
        self.apply_act(entry, role);
        let after = self.writer_key(entry.member);
        if entry.act == MembershipAct::Revoke {
            // The snapshots that stood while the member was in keep the
            // trust the member's role gave them then (`SYNC-401`).
            if let Some(held) = self
                .held
                .get(&entry.member)
                .filter(|_| !entry.standing.is_empty())
            {
                let (key, role) = (held.key, held.role);
                self.standing_snapshots
                    .extend(entry.standing.iter().map(|&snapshot| Standing {
                        key,
                        snapshot,
                        role,
                    }));
            }
            self.capped_documents
                .extend(entry.document_caps.iter().map(|c| c.document));
        }
        if let Some(key) = capped {
            let held = self.caps.entry(key).or_default();
            for (document, cap) in named {
                held.named
                    .entry(document)
                    .and_modify(|held| *held = (*held).min(cap))
                    .or_insert(cap);
            }
            if floored {
                held.elsewhere = Some(Seq::<DeltaAuthor>::new(0));
            }
        }
        // A later grant of a writing role lifts the cap. The writer is
        // readmitted from the head after this entry alone, so no write of the
        // exclusion counts (`SYNC-301`).
        if let Some((key, caps)) =
            after.and_then(|key| self.caps.remove(&key).map(|caps| (key, caps)))
        {
            self.readmitted.entry(key).or_default().push(Lifted {
                caps,
                from: entry.position.next(),
            });
        }
        if before != after {
            let place = entry.position.next();
            if let Some(span) = before
                .and_then(|key| self.history.spans.get_mut(&key))
                .and_then(|spans| spans.last_mut())
                .filter(|span| span.until.is_none())
            {
                span.until = Some(place);
            }
            if let Some(key) = after {
                self.history.spans.entry(key).or_default().push(WriterSpan {
                    from: place,
                    until: None,
                });
            }
        }
    }

    /// Applies the act of one valid entry to the state.
    fn apply_act(&mut self, entry: &MembershipEntry, role: Role) {
        match entry.act {
            MembershipAct::Create | MembershipAct::Invite | MembershipAct::SelfJoin => {
                self.bound.insert(entry.member_key, entry.member);
                self.held.insert(
                    entry.member,
                    Held {
                        role,
                        key: entry.member_key,
                        keys: entry.member_keys,
                        present: true,
                        wraps: entry.key,
                    },
                );
            }
            MembershipAct::ChangeRole => {
                if let Some(held) = self.held.get_mut(&entry.member) {
                    held.role = entry.role;
                }
            }
            MembershipAct::Revoke => {
                if let Some(held) = self.held.get_mut(&entry.member) {
                    held.present = false;
                }
                if entry.author != entry.member {
                    self.removed_by_others.insert(entry.member);
                }
            }
            // A seal changes no member: it commits to a copy alone.
            MembershipAct::Seal => {}
        }
        if let Some(held) = self.held.get(&entry.member)
            && held.present
            && held
                .role
                .document_rank()
                .is_some_and(|r| r >= DocumentRank::Editor)
        {
            self.signers.insert(held.key);
        }
    }
}

/// Whether `entry` proves `head`, a head of `document`, against `vouchers`,
/// the members a walk holds (`SYNC-219`).
pub(super) fn proves(
    vouchers: &HashMap<Id<User>, Held>,
    document: Id<Document>,
    head: LogHead,
    entry: Option<&MembershipEntry>,
) -> bool {
    entry.is_some_and(|entry| {
        entry.document == document
            && entry.position.next() == head.position
            && entry.well_formed()
            && digest(entry).is_some_and(|d| head.previous == Some(d))
            && allowed(vouchers, entry, no_self_join)
    })
}

/// Whether a member other than `member`, among `held`, holds `key` (audit
/// `P58`).
pub(super) fn key_held_elsewhere(
    held: &HashMap<Id<User>, Held>,
    member: Id<User>,
    key: &FixedBytes<PublicKey>,
) -> bool {
    held.iter()
        .any(|(user, other)| *user != member && other.key == *key)
}

/// Whether `held`, the members a walk holds, allows `entry`, and its author
/// signed it.
fn allowed(
    held: &HashMap<Id<User>, Held>,
    entry: &MembershipEntry,
    self_join: SelfJoinRule,
) -> bool {
    let author = held.get(&entry.author).filter(|held| held.present);
    let bound = held.get(&entry.member);
    let target = bound.filter(|held| held.present);
    let author_rank = author.and_then(|held| held.role.document_rank());
    let granted = entry.role.document_rank();
    let permitted = match entry.act {
        MembershipAct::Create => false,
        // The creator seals its own copy of the key the creation names,
        // under the keys the creation bound (`SYNC-376`). The entry's shape
        // puts it second in the log, so the creator is the only member.
        MembershipAct::Seal => target.is_some_and(|held| {
            entry.author == entry.member
                && held.role == Role::Owner
                && held.wraps == entry.key
                && held.names(&entry.member_key, &entry.member_keys)
        }),
        // An editor or an owner adds a member at or below their own rank.
        // Only an owner re-invites a present member, as the relay checks
        // (`SRV-266`).
        MembershipAct::Invite => match (author_rank, granted) {
            (Some(by), Some(role)) => {
                by >= DocumentRank::Editor
                    && role <= by
                    && target.is_none_or(|_| by == DocumentRank::Owner)
            }
            _ => false,
        },
        MembershipAct::ChangeRole => {
            author_rank == Some(DocumentRank::Owner) && target.is_some() && granted.is_some()
        }
        // A member removes themselves, and an owner removes anyone.
        MembershipAct::Revoke => {
            target.is_some()
                && (entry.author == entry.member || author_rank == Some(DocumentRank::Owner))
        }
        // A self-join never names a present member (`SYNC-217`).
        MembershipAct::SelfJoin => {
            entry.author == entry.member
                && target.is_none()
                && granted.is_some()
                && self_join(entry)
        }
    };
    // A key binds one member alone. An entry that binds the key of another
    // member would make the latest binding win, and drop that member's
    // deltas from the directory (audit `P58`).
    let binds = matches!(entry.act, MembershipAct::Invite | MembershipAct::SelfJoin);
    let taken = binds && key_held_elsewhere(held, entry.member, &entry.member_key);
    // The keys derive from the Master Seed and never change, so a binding
    // entry names the pair the log last bound to its member. That holds
    // after a revoke too: another pair is a key the relay chose
    // (`SYNC-217`, `SYNC-325`).
    let replaced =
        binds && bound.is_some_and(|held| !held.names(&entry.member_key, &entry.member_keys));
    let key = match entry.act {
        MembershipAct::SelfJoin => Some(&entry.member_key),
        _ => author.map(|held| &held.key),
    };
    permitted && !taken && !replaced && key.is_some_and(|key| signed_by(entry, key))
}

/// Whether `entry` continues `last`, the valid entry before it. A
/// continuation revokes the same member again, by the same author, under the
/// same role. It names no key and no cap of its own. It adds caps in other
/// documents of the channel or standing snapshots alone. One entry carries at
/// most `DOCUMENT_CAPS_MAX` caps and `STANDING_SNAPSHOTS_MAX` snapshots, so a
/// larger removal spreads them over a run of entries (`SYNC-319`,
/// `SYNC-401`). The member is gone by then, so [`allowed`] refuses it.
fn continues(
    held: &HashMap<Id<User>, Held>,
    last: &MembershipEntry,
    entry: &MembershipEntry,
) -> bool {
    let adds =
        |entry: &MembershipEntry| !entry.document_caps.is_empty() || !entry.standing.is_empty();
    last.act == MembershipAct::Revoke
        && entry.elsewhere == ambre_protocol::Elsewhere::Uncapped
        && adds(last)
        && entry.act == MembershipAct::Revoke
        && entry.member == last.member
        && entry.author == last.author
        && entry.role == last.role
        && entry.member_key == last.member_key
        && entry.key.is_none()
        && entry.cap.is_none()
        && adds(entry)
        && held
            .get(&entry.member)
            .is_some_and(|member| !member.present)
        && held
            .get(&entry.author)
            .is_some_and(|author| signed_by(entry, &author.key))
}

/// Whether `key` signed `entry`.
pub(super) fn signed_by(entry: &MembershipEntry, key: &FixedBytes<PublicKey>) -> bool {
    entry.signed_bytes().is_ok_and(|bytes| {
        ambre_crypto::signature::verify_message(key, &bytes, &entry.signature).is_ok()
    })
}
