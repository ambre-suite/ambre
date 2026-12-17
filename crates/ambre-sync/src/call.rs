//! The sender keys of one call, as the Sync worker keeps them
//! (`ambre-spec-call-media.md section 3`, the join and the leave).
//!
//! The Sync worker holds the identity of the member and the membership log of the
//! channel. It checks each joiner against that log, and encapsulates once to the X-Wing key
//! of its join. It wraps its sender key to each participant alone, under the pair key of
//! the two (`CALL-169`). It switches to a fresh key when a participant leaves or the log
//! removes one. The call worker receives the symmetric keys alone, as handoffs, and seals
//! and opens the chunks.
//!
//! Nothing here sends a byte: the caller carries each wrap to the relay route, and each
//! handoff to the call worker.

use std::collections::{BTreeMap, HashMap, HashSet};

use ambre_core::id::{Call, Channel, Id, User};
use ambre_core::{
    Authored, FixedBytes, Instant, KeyGeneration, LogPlaces, Ms, Payload, PublicKey,
    SENDER_INDEX_LIMIT, SenderIndex, SenderKeyWraps, Seq, TimeSpan, UnixMs, XWingPublicKey,
};
use ambre_crypto::MlDsaKey;
use ambre_crypto::call::{
    AccountKeys, CallKemKey, Departures, Encapsulation, JoinClaim, KeyHandoff, PairHalf, PairKey,
    PairSide, SenderKey, SignedJoin, WrapBinding, WrappedSenderKey, encapsulate, unwrap_sender_key,
    wrap_sender_key,
};
use ed25519_dalek::SigningKey;

use crate::membership_log::Log;

/// The delay between a leave and the fresh key in use. Late wraps arrive within it. The
/// receiver closes the older epochs on the same figure, so `ambre-crypto` holds it.
pub(crate) use ambre_crypto::call::SWITCH_DELAY;

/// How far the clock of a later joiner may lag behind the clock of this participant: the
/// join clock skew row of `ambre-spec-budgets.md section 8`. Past it, a join that arrives
/// after this participant's own is older than its own, and is refused (`CALL-124`).
pub(crate) const JOIN_CLOCK_SKEW: TimeSpan<Ms> = TimeSpan::new(60_000);

/// How a joiner meets this participant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arrival {
    /// The joiner was in the call before this participant joined: this participant
    /// learns of it from the roster, and moves no key.
    Present,
    /// The joiner arrives after this participant: this participant moves its key one
    /// generation up before it wraps (`CALL-017`).
    New,
}

/// Why a join or a wrap was refused. No key is wrapped for a refused joiner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// The signature does not verify under the identity the join names.
    Signature,
    /// The join names another call or another channel.
    OtherCall,
    /// The membership log of the channel does not hold the joiner under that identity, or
    /// under the account keys its join names (`CALL-019`, `CALL-169`).
    NotAMember,
    /// The client saw this exchange key or this sender index already (`CALL-020`).
    Replayed,
    /// The join arrives after this participant's own, but is older than it past the clock
    /// skew. A relay replays a join of an earlier session (`CALL-124`).
    Stale,
    /// The frame comes from no participant this client admitted, or from one whose pair
    /// key has not formed yet. It may open later, so the client holds it.
    UnknownSender,
    /// The frame does not parse, or the wrap does not open under the pair key. It never
    /// opens, so the client drops it at once (audit `W725`).
    Unopened,
    /// The sender index or the generation is past the width of a key identifier.
    Exhausted,
    /// The wrap carries a key its sender drew before a removal, and the switch delay of that
    /// removal passed. A removed session holds that key (`CALL-157`).
    Retired,
}

/// A frame for one participant, which the relay route forwards as a wrap. It holds a
/// wrapped sender key, or the encapsulation that is one half of the pair key of the two.
#[derive(Debug)]
pub(crate) struct OutgoingWrap {
    /// The participant the frame is for.
    pub(crate) to: Seq<SenderIndex>,
    /// The bytes of the frame.
    pub(crate) bytes: Payload<SenderKeyWraps>,
}

/// What a change of the call hands out: the wraps to forward, the handoffs to the call
/// worker.
#[derive(Debug, Default)]
pub(crate) struct Moves {
    pub(crate) wraps: Vec<OutgoingWrap>,
    pub(crate) handoffs: Vec<KeyHandoff>,
}

/// One generation of the sender key of this participant, and what it had heeded when it
/// drew the key of that epoch.
#[derive(Clone)]
struct Held {
    generation: Seq<KeyGeneration>,
    key: SenderKey,
    drawn: Drawn,
}

impl Held {
    fn ratcheted(&self) -> Option<Self> {
        Some(Self {
            generation: self.generation.ratcheted()?,
            key: self.key.ratcheted(),
            drawn: self.drawn.clone(),
        })
    }
}

/// What a participant had heeded when it drew the key of an epoch. It holds the sessions it
/// had departed (`CALL-157`) and the place of the membership log it had walked (`CALL-159`).
/// A ratchet keeps both: it draws no key.
#[derive(Clone, Default)]
struct Drawn {
    departures: Departures,
    heeded: Seq<LogPlaces>,
}

/// A removal this client heeded: the sessions it departed and the participants it still held.
/// It also holds the place of the log that removed them and the end of its switch delay.
struct RemovalMark {
    sessions: Vec<Seq<SenderIndex>>,
    /// The participants this client held at the removal. Their departures tell a key drawn
    /// after the removal from one drawn before it (`CALL-157`).
    held: HashSet<Seq<SenderIndex>>,
    /// The place of the log this client walked when it heeded the removal. A later joiner
    /// chose whom it wraps to from its own log, which the relay may have rolled back. So its
    /// key clears only when it names a log at least this far (`CALL-159`).
    place: Seq<LogPlaces>,
    at: Instant<UnixMs>,
    /// For each sender, the oldest epoch of a key drawn after the removal. Every epoch of that
    /// sender from it up was drawn after, since the departures of a sender only grow.
    cleared: HashMap<Seq<SenderIndex>, Seq<KeyGeneration>>,
}

impl RemovalMark {
    /// Whether `sender` drew the key of `epoch`, which carries `drawn`, after this removal.
    /// A held participant whose key names a removed session as departed never wrapped it
    /// to one. A later joiner whose key names a log that holds the removal never admitted
    /// a removed member under it.
    fn clears(
        &mut self,
        sender: Seq<SenderIndex>,
        epoch: Seq<KeyGeneration>,
        drawn: &Drawn,
    ) -> bool {
        let after = if self.held.contains(&sender) {
            drawn.departures.names_any(&self.sessions)
        } else {
            drawn.heeded >= self.place
        };
        if after {
            let oldest = self.cleared.entry(sender).or_insert(epoch);
            *oldest = (*oldest).min(epoch);
            return true;
        }
        self.cleared.get(&sender).is_some_and(|&from| from <= epoch)
    }
}

/// A fresh key that waits for the switch delay before it seals.
struct Pending {
    held: Held,
    at: Instant<UnixMs>,
}

/// A participant this client admitted.
struct Peer {
    member: Id<User>,
    identity: FixedBytes<PublicKey>,
    /// The X-Wing key of its join.
    kem: Box<FixedBytes<XWingPublicKey>>,
    /// The secret this client encapsulated to it.
    sent: PairHalf,
    /// The pair key of the two, once its encapsulation arrived. No wrap leaves or opens
    /// before it.
    pair: Option<PairKey>,
    /// What each epoch of its key carried, by the first generation of the epoch.
    epochs: BTreeMap<Seq<KeyGeneration>, Drawn>,
}

/// The sender keys of this participant in one call, and what it knows of the others.
pub(crate) struct CallKeys {
    call: Id<Call>,
    channel: Id<Channel>,
    own: Seq<SenderIndex>,
    kem: CallKemKey,
    join: SignedJoin,
    /// The time this session signed its join, on its own clock.
    joined: Instant<Authored>,
    current: Held,
    pending: Option<Pending>,
    peers: HashMap<Seq<SenderIndex>, Peer>,
    /// Every session this participant departed, the newest kept. A key it draws carries them.
    departed: Departures,
    /// The place of the membership log this participant walked last. A key it draws carries
    /// it (`CALL-159`).
    heeded: Seq<LogPlaces>,
    /// Every removal this client heeded in the call (`CALL-157`).
    removals: Vec<RemovalMark>,
    /// Every join key, under the identity that signed it, and every sender index of a join
    /// this client admitted. A refused join marks nothing, so a join that claims the key or
    /// the index of another and fails a check evicts no one (`CALL-133`).
    seen_keys: HashSet<(FixedBytes<PublicKey>, Box<FixedBytes<XWingPublicKey>>)>,
    seen_senders: HashSet<Seq<SenderIndex>>,
}

/// Who joins, where and when: the fields of the join this client signs.
pub(crate) struct Joining {
    pub(crate) call: Id<Call>,
    pub(crate) channel: Id<Channel>,
    pub(crate) member: Id<User>,
    pub(crate) sender: Seq<SenderIndex>,
    pub(crate) at: Instant<Authored>,
}

/// The keys of the member who joins. The Ed25519 identity and the ML-DSA-65 key sign the
/// join, which names the account keys (`CALL-169`).
pub(crate) struct Identity<'a> {
    pub(crate) signing: &'a SigningKey,
    pub(crate) pq: &'a MlDsaKey,
    pub(crate) keys: AccountKeys,
}

/// The account keys a Master Seed derives beside its signing key, `pq` its ML-DSA-65 key.
/// A join names them for the log to check (`CALL-169`).
pub(crate) fn account_keys(seed: &ambre_crypto::MasterSeed, pq: &MlDsaKey) -> AccountKeys {
    let exchange = x25519_dalek::PublicKey::from(&seed.derive_exchange_key());
    AccountKeys {
        exchange: FixedBytes::from_array(exchange.to_bytes()),
        xwing: Box::new(seed.derive_xwing_key().public_key()),
        mldsa: Box::new(pq.public_key()),
    }
}

impl CallKeys {
    /// Joins a call: draws the X-Wing key and the first sender key of this session, and
    /// signs the join with both keys of `identity`. The first key names the place of `log`,
    /// the membership log this session admits joiners under (`CALL-159`).
    ///
    /// # Errors
    ///
    /// [`Refusal::Exhausted`] for a sender index past the width of a key identifier, and
    /// [`Refusal::Signature`] when a key of `identity` refuses to sign.
    pub(crate) fn start(
        identity: &Identity<'_>,
        joining: Joining,
        log: &Log,
    ) -> Result<(Self, KeyHandoff), Refusal> {
        if joining.sender >= SENDER_INDEX_LIMIT {
            return Err(Refusal::Exhausted);
        }
        let kem = CallKemKey::generate();
        let own_identity = FixedBytes::from_array(identity.signing.verifying_key().to_bytes());
        let claim = JoinClaim {
            call: joining.call,
            channel: joining.channel,
            member: joining.member,
            identity: own_identity,
            keys: identity.keys.clone(),
            at: joining.at,
            sender: joining.sender,
            kem: Box::new(kem.public()),
        };
        let join = SignedJoin::sign(identity.signing, identity.pq, claim)
            .map_err(|_| Refusal::Signature)?;
        let heeded = log.walked_head().position;
        let current = Held {
            generation: Seq::ZERO,
            key: SenderKey::generate(),
            drawn: Drawn {
                departures: Departures::default(),
                heeded,
            },
        };
        let handoff = KeyHandoff::Seal {
            sender: joining.sender,
            generation: current.generation,
            key: current.key.clone(),
        };
        let keys = Self {
            call: joining.call,
            channel: joining.channel,
            own: joining.sender,
            seen_keys: HashSet::from([(own_identity, Box::new(kem.public()))]),
            seen_senders: HashSet::from([joining.sender]),
            kem,
            join,
            joined: joining.at,
            current,
            pending: None,
            peers: HashMap::new(),
            departed: Departures::default(),
            heeded,
            removals: Vec::new(),
        };
        Ok((keys, handoff))
    }

    /// The signed join of this session, which the relay route hands each participant.
    pub(crate) const fn join(&self) -> &SignedJoin {
        &self.join
    }

    /// The sender index of this session.
    pub(crate) const fn own(&self) -> Seq<SenderIndex> {
        self.own
    }

    /// Admits a joiner: checks its signatures, its call, the membership log of the channel
    /// and its freshness, and the time of a new joiner. The log must hold the account keys
    /// the join names (`CALL-169`). Then encapsulates once to the X-Wing key of the join,
    /// for the joiner alone. This participant's keys reach the joiner once the pair key of
    /// the two holds, at [`CallKeys::receive`]. A joiner that `arrival` names new first
    /// moves this participant one generation up.
    ///
    /// # Errors
    ///
    /// Each [`Refusal`] of a join. A refused joiner gets no wrap and changes no key.
    pub(crate) fn admit(
        &mut self,
        join: &SignedJoin,
        log: &Log,
        arrival: Arrival,
    ) -> Result<Moves, Refusal> {
        let claim = join.verified().map_err(|_| Refusal::Signature)?;
        if claim.call != self.call || claim.channel != self.channel {
            return Err(Refusal::OtherCall);
        }
        let seen = (claim.identity, claim.kem.clone());
        if self.seen_keys.contains(&seen) || self.seen_senders.contains(&claim.sender) {
            return Err(Refusal::Replayed);
        }
        let named = ambre_protocol::member_keys_digest(
            &claim.keys.exchange,
            &claim.keys.xwing,
            &claim.keys.mldsa,
        );
        if log.present_key(claim.member) != Some(claim.identity)
            || log.present_keys_digest(claim.member) != Some(named)
        {
            return Err(Refusal::NotAMember);
        }
        // A joiner the roster names was in the call before this participant, so its join is
        // older by right. A new joiner signed after this participant did.
        if arrival == Arrival::New && self.joined.since(claim.at) > JOIN_CLOCK_SKEW {
            return Err(Refusal::Stale);
        }
        // The encapsulation fails on a key the join carries, so it runs before any state
        // moves. A refused key marks nothing and ratchets nothing (`CALL-182`, audit `W730`).
        let (encapsulation, sent) = encapsulate(&claim.kem).map_err(|_| Refusal::Signature)?;
        // Only an admitted join marks its key and its index (`CALL-133`).
        self.seen_keys.insert(seen);
        self.seen_senders.insert(claim.sender);
        let mut moves = Moves::default();
        if arrival == Arrival::New {
            let current = self.current.ratcheted().ok_or(Refusal::Exhausted)?;
            let pending = match &self.pending {
                Some(pending) => Some(Pending {
                    held: pending.held.ratcheted().ok_or(Refusal::Exhausted)?,
                    at: pending.at,
                }),
                None => None,
            };
            self.current = current;
            self.pending = pending;
            moves.handoffs.push(KeyHandoff::Seal {
                sender: self.own,
                generation: self.current.generation,
                key: self.current.key.clone(),
            });
        }
        self.peers.insert(
            claim.sender,
            Peer {
                member: claim.member,
                identity: claim.identity,
                kem: claim.kem.clone(),
                sent,
                pair: None,
                epochs: BTreeMap::new(),
            },
        );
        moves.wraps.push(OutgoingWrap {
            to: claim.sender,
            bytes: encapsulation.to_bytes(),
        });
        Ok(moves)
    }

    /// Reads a frame a participant this client admitted sent it, at `now`: its
    /// encapsulation, or a wrap of its key.
    ///
    /// The encapsulation completes the pair key of the two. This participant then wraps
    /// each key it holds to that participant alone (`CALL-016`, `CALL-169`). A wrap opens
    /// under the pair key alone, as [`CallKeys::open`] does.
    ///
    /// # Errors
    ///
    /// [`Refusal::UnknownSender`] for a frame from no admitted participant, a wrap before
    /// the pair key, or one that does not open. [`Refusal::Retired`] for a key a removal
    /// closed.
    pub(crate) fn receive(
        &mut self,
        from: Seq<SenderIndex>,
        bytes: &Payload<SenderKeyWraps>,
        now: Instant<UnixMs>,
    ) -> Result<Moves, Refusal> {
        if let Some(encapsulation) = Encapsulation::from_bytes(bytes) {
            return self.paired(from, &encapsulation);
        }
        let wrapped = WrappedSenderKey::from_bytes(bytes).map_err(|_| Refusal::Unopened)?;
        let handoffs = self.open(from, &wrapped, now)?;
        Ok(Moves {
            wraps: Vec::new(),
            handoffs,
        })
    }

    /// The encapsulation of `from`, an admitted participant: the pair key of the two now
    /// holds, and each key this participant holds goes to `from` alone. A second
    /// encapsulation of the same participant changes nothing.
    fn paired(
        &mut self,
        from: Seq<SenderIndex>,
        encapsulation: &Encapsulation,
    ) -> Result<Moves, Refusal> {
        let got = self.kem.decapsulate(encapsulation);
        let own_kem = self.kem.public();
        let peer = self.peers.get_mut(&from).ok_or(Refusal::UnknownSender)?;
        if peer.pair.is_some() {
            return Ok(Moves::default());
        }
        peer.pair = Some(PairKey::derive(
            self.call,
            PairSide {
                sender: self.own,
                kem: &own_kem,
                sent: &peer.sent,
            },
            PairSide {
                sender: from,
                kem: &peer.kem,
                sent: &got,
            },
        ));
        let mut moves = Moves::default();
        let held = std::iter::once(&self.current).chain(self.pending.as_ref().map(|p| &p.held));
        for held in held {
            moves.wraps.push(self.wrap_to(from, held)?);
        }
        Ok(moves)
    }

    /// Opens a wrap a participant this client admitted made for it, at `now`.
    ///
    /// A key the sender drew before a removal this client heeded reached a removed session.
    /// Inside the switch delay of that removal, the handoff to open it comes with a close at
    /// the end of the delay. Past it, the wrap is refused (`CALL-157`). A key of a later
    /// joiner drawn under a log behind that removal counts as drawn before it (`CALL-159`).
    ///
    /// # Errors
    ///
    /// [`Refusal::UnknownSender`] for a wrap from no admitted participant, or one that
    /// does not open, and [`Refusal::Retired`] for a key a removal closed.
    fn open(
        &mut self,
        from: Seq<SenderIndex>,
        wrapped: &WrappedSenderKey,
        now: Instant<UnixMs>,
    ) -> Result<Vec<KeyHandoff>, Refusal> {
        self.clamp_deadlines(now);
        let peer = self.peers.get_mut(&from).ok_or(Refusal::UnknownSender)?;
        let pair = peer.pair.as_ref().ok_or(Refusal::UnknownSender)?;
        let binding = WrapBinding {
            call: self.call,
            sender: from,
            recipient: self.own,
        };
        let opened = unwrap_sender_key(pair, binding, wrapped).map_err(|_| Refusal::Unopened)?;
        let epoch = opened.generation.epoch_start();
        let drawn = Drawn {
            departures: opened.departures,
            heeded: opened.heeded,
        };
        let mut within: Option<TimeSpan<Ms>> = None;
        for mark in &mut self.removals {
            if mark.clears(from, epoch, &drawn) {
                continue;
            }
            if now >= mark.at {
                return Err(Refusal::Retired);
            }
            let left = mark.at.since(now);
            within = Some(within.map_or(left, |w| w.min(left)));
        }
        peer.epochs.insert(epoch, drawn);
        let mut handoffs = vec![KeyHandoff::Open {
            sender: from,
            generation: opened.generation,
            key: opened.key,
        }];
        if let Some(within) = within {
            handoffs.push(KeyHandoff::Close {
                sender: from,
                generation: opened.generation,
                within,
            });
        }
        Ok(handoffs)
    }

    /// A participant left at `now`: forgets it, draws a fresh key, and wraps that key to
    /// each remaining participant alone (`CALL-030`). The fresh key seals once the switch
    /// delay of the first leave since the last switch has passed (`CALL-027`).
    ///
    /// # Errors
    ///
    /// [`Refusal::Exhausted`] past the last epoch, and [`Refusal::UnknownSender`] when a
    /// wrap fails.
    pub(crate) fn depart(
        &mut self,
        sender: Seq<SenderIndex>,
        now: Instant<UnixMs>,
    ) -> Result<Moves, Refusal> {
        self.depart_all(&[sender], now)
    }

    /// The sessions `senders` left at `now`, all at once: forgets each, then draws one fresh
    /// key and wraps it to each remaining participant alone. No fresh key is wrapped while one
    /// of `senders` is still held, so none reaches a second session of a removed member
    /// (`CALL-158`).
    fn depart_all(
        &mut self,
        senders: &[Seq<SenderIndex>],
        now: Instant<UnixMs>,
    ) -> Result<Moves, Refusal> {
        self.clamp_deadlines(now);
        let mut moves = Moves::default();
        for &sender in senders {
            if self.peers.remove(&sender).is_some() {
                self.departed.depart(sender);
                moves.handoffs.push(KeyHandoff::Forget { sender });
            }
        }
        if moves.handoffs.is_empty() {
            return Ok(moves);
        }
        let top = self
            .pending
            .as_ref()
            .map_or(self.current.generation, |p| p.held.generation);
        let held = Held {
            generation: top.next_epoch().ok_or(Refusal::Exhausted)?,
            key: SenderKey::generate(),
            drawn: Drawn {
                departures: self.departed.clone(),
                heeded: self.heeded,
            },
        };
        let at = self
            .pending
            .as_ref()
            .map_or(now.plus(SWITCH_DELAY), |p| p.at);
        // A participant whose pair key does not hold yet gets this key once it holds.
        let remaining: Vec<_> = self
            .peers
            .iter()
            .filter(|(_, peer)| peer.pair.is_some())
            .map(|(&index, _)| index)
            .collect();
        for index in remaining {
            moves.wraps.push(self.wrap_to(index, &held)?);
        }
        self.pending = Some(Pending { held, at });
        Ok(moves)
    }

    /// Reads a new state of the membership log of the channel. Every session of a member the
    /// log no longer holds departs at `now`, all at once (`CALL-028`, `CALL-158`).
    ///
    /// Each key a remaining participant drew before the removal reached a removed session.
    /// So each one closes once the switch delay passed, whether the fresh key of that
    /// participant arrives or not (`CALL-157`).
    ///
    /// # Errors
    ///
    /// Each error of [`Self::depart`].
    pub(crate) fn heed(&mut self, log: &Log, now: Instant<UnixMs>) -> Result<Moves, Refusal> {
        self.clamp_deadlines(now);
        // A key drawn from here on names this log, the fresh key of this removal included.
        let place = log.walked_head().position;
        self.heeded = self.heeded.max(place);
        let removed: Vec<_> = self
            .peers
            .iter()
            .filter(|(_, peer)| log.present_key(peer.member) != Some(peer.identity))
            .map(|(&index, _)| index)
            .collect();
        if removed.is_empty() {
            return Ok(Moves::default());
        }
        let mut moves = self.depart_all(&removed, now)?;
        let mut mark = RemovalMark {
            sessions: removed,
            held: self.peers.keys().copied().collect(),
            place,
            at: now.plus(SWITCH_DELAY),
            cleared: HashMap::new(),
        };
        for (&index, peer) in &self.peers {
            let mut before = None;
            for (&epoch, drawn) in &peer.epochs {
                if !mark.clears(index, epoch, drawn) {
                    before = Some(epoch);
                }
            }
            if let Some(epoch) = before {
                // The close names the epoch: each step of it the receiver ratchets to closes
                // with it.
                moves.handoffs.push(KeyHandoff::Close {
                    sender: index,
                    generation: epoch,
                    within: SWITCH_DELAY,
                });
            }
        }
        self.removals.push(mark);
        Ok(moves)
    }

    /// Pulls every deadline back within one switch delay of `now`.
    ///
    /// The deadlines read the wall clock, the one the signed joins carry. A clock stepped back
    /// by a span would delay each deadline by that span, while a departed member still reads
    /// media. Clamped, a step back delays a deadline by one switch delay at most
    /// (`CALL-183`, audit `W731`).
    fn clamp_deadlines(&mut self, now: Instant<UnixMs>) {
        let latest = now.plus(SWITCH_DELAY);
        if let Some(pending) = &mut self.pending {
            pending.at = pending.at.min(latest);
        }
        for mark in &mut self.removals {
            mark.at = mark.at.min(latest);
        }
    }

    /// Whether a fresh key waits for its switch.
    pub(crate) fn switch_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Switches to the fresh key once its delay has passed at `now`.
    pub(crate) fn tick(&mut self, now: Instant<UnixMs>) -> Option<KeyHandoff> {
        self.clamp_deadlines(now);
        let due = self.pending.as_ref().is_some_and(|p| p.at <= now);
        let pending = self.pending.take_if(|_| due)?;
        self.current = pending.held;
        Some(KeyHandoff::Seal {
            sender: self.own,
            generation: self.current.generation,
            key: self.current.key.clone(),
        })
    }

    /// Wraps one held key to the participant at `index`, under the pair key of the two.
    fn wrap_to(&self, index: Seq<SenderIndex>, held: &Held) -> Result<OutgoingWrap, Refusal> {
        let pair = self
            .peers
            .get(&index)
            .and_then(|peer| peer.pair.as_ref())
            .ok_or(Refusal::UnknownSender)?;
        let binding = WrapBinding {
            call: self.call,
            sender: self.own,
            recipient: index,
        };
        let wrapped = wrap_sender_key(
            pair,
            binding,
            held.generation,
            &held.drawn.departures,
            held.drawn.heeded,
            &held.key,
        )
        .map_err(|_| Refusal::UnknownSender)?;
        Ok(OutgoingWrap {
            to: index,
            bytes: wrapped.to_bytes(),
        })
    }
}

// The reference model runs on `proptest`, which does not build on wasm32.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "call_tests.rs"]
mod tests;
