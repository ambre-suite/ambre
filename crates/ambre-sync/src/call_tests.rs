//! The key model of a call (`ambre-spec-call-media.md section 3`). A reference model runs
//! over sequences of joins, leaves, removals and delays. Each member opens exactly the
//! chunks it should.
//!
//! Each actor runs the real keys of a session. Its Sync worker holds the `CallKeys`, and a
//! call worker would hold the sealer and the receive keys. A test relay carries every join
//! and every wrap at once. An actor who leaves or is removed keeps what it holds. It also
//! keeps receiving every wrap addressed to its old index, as a curious member would. The model
//! knows none of the keys: it states who may open a chunk from who was in the call when.
//!
//! The same world runs a long call to check that no key and nonce pair seals two chunks
//! (`CALL-147`). It reads the pair from the cipher itself. ChaCha20 writes one keystream under
//! one key and one nonce, so two chunks that share a pair share a keystream.

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};

use ambre_core::Role;
use ambre_core::id::{Call, Channel, Id};
use ambre_core::{
    Authored, ClearChunk, FixedBytes, Instant, KeyGeneration, KeyIdentifier, Ms, PageLoad, Payload,
    SealedChunk, SenderIndex, SenderKeyWraps, Seq, TimeSpan, Track, UnixMs, XWingPublicKey,
};
use ambre_crypto::call::{ChunkHeader, ChunkSealer, ReceiveKeys, SenderKey, SignedJoin};
use ambre_protocol::MembershipAct;
use proptest::prelude::*;

use super::{Arrival, CallKeys, Identity, JOIN_CLOCK_SKEW, Joining, Moves, Refusal, SWITCH_DELAY};
use crate::membership_log::tests::{DOC, Person, append_account as append};
use crate::membership_log::{Log, digest, no_self_join};
use ambre_crypto::call::KeyHandoff;

const CALL: Id<Call> = Id::<Call>::from_bytes([11; 16]);
const CHANNEL: Id<Channel> = Id::<Channel>::from_bytes([12; 16]);
/// The actors who are members of the channel; the last actor is not.
const MEMBERS: usize = 5;
const ACTORS: usize = MEMBERS + 1;

/// The real state of one session of an actor.
struct Session {
    keys: CallKeys,
    sealer: Option<ChunkSealer>,
    receive: ReceiveKeys,
    /// Every key ever handed to the session, which a curious member keeps.
    held: Vec<SenderKey>,
    /// The generation of the last `Seal` handed to the session.
    top: Option<Seq<KeyGeneration>>,
    /// Every key another participant wrapped to it, with its sender and its generation.
    wrapped: Vec<(Seq<SenderIndex>, Seq<KeyGeneration>, SenderKey)>,
}

/// One fresh key a sender drew: its epoch, its place among the events of the world, and its
/// time.
#[derive(Clone, Copy, Debug)]
struct Draw {
    epoch: Seq<KeyGeneration>,
    order: u64,
    at: u64,
}

/// What the model reads of one session, by its sender index, to say when a key closes.
#[derive(Debug)]
struct Timeline {
    joined: u64,
    draws: Vec<Draw>,
    /// The place and the time of each removal that took a session of this call from it.
    removals: Vec<(u64, u64)>,
}

/// Whether any key of `held`, or a ratchet of one, opens `chunk` under its own identifier.
/// A member who kept every key could open that much.
fn curious_open(held: &[SenderKey], chunk: &Payload<SealedChunk>) -> bool {
    let Ok(header) = ChunkHeader::read_audio(chunk) else {
        return false;
    };
    held.iter().any(|key| {
        let mut key = key.clone();
        (0..16).any(|_| {
            let mut keys = ReceiveKeys::default();
            keys.insert(
                header.kid.sender,
                header.kid.generation,
                key.clone(),
                Instant::<PageLoad>::default(),
            );
            let opened = keys
                .open_audio(
                    Payload::new(chunk.as_bytes().to_vec()),
                    Instant::<PageLoad>::default(),
                )
                .is_ok();
            key = key.ratcheted();
            opened
        })
    })
}

impl Session {
    /// Takes `handoff` at `now` on the clock of the receiver.
    fn hand(&mut self, handoff: KeyHandoff, now: Instant<PageLoad>) {
        match handoff {
            KeyHandoff::Seal {
                generation, key, ..
            } => {
                // The Sync worker moves the generation of its own key up at each `Seal`, so
                // the call worker never takes one twice (`CALL-147`).
                assert!(
                    self.top.is_none_or(|top| generation > top),
                    "a Seal at generation {generation:?} after {:?}",
                    self.top
                );
                self.top = Some(generation);
                self.held.push(key.clone());
                let kid = KeyIdentifier {
                    track: Track::Audio,
                    sender: self.keys.own(),
                    generation,
                };
                self.sealer = ChunkSealer::new(&key, kid).ok();
            }
            KeyHandoff::Open {
                sender,
                generation,
                key,
            } => {
                self.held.push(key.clone());
                self.wrapped.push((sender, generation, key.clone()));
                self.receive.insert(sender, generation, key, now);
            }
            KeyHandoff::Forget { sender } => self.receive.forget(sender),
            KeyHandoff::Close {
                sender,
                generation,
                within,
            } => self.receive.close(sender, generation, within, now),
            // A curious member keeps every key it held past the end of the call.
            KeyHandoff::End => {}
        }
    }
}

/// Where a session of an actor stands.
enum Standing {
    /// In the call, since the time it joined.
    In,
    /// Left or removed at a time, and still holding what it held.
    Gone { at: u64 },
    /// Refused by the participants: it holds nothing of theirs.
    Refused,
}

/// What a chunk a participant seals is checked against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Check {
    /// Every reader opens exactly what the model allows, and the keystream is new.
    EveryReader,
    /// The keystream alone is new: a long call, where reading every chunk costs too much.
    KeystreamAlone,
}

/// The test world: the channel log, the sessions, the clock, and the reference model.
struct World {
    check: Check,
    /// The keystream of every chunk sealed so far: the sealed body XOR its clear body.
    keystreams: HashSet<Vec<u8>>,
    owner: Person,
    people: Vec<Person>,
    entries: Vec<ambre_protocol::MembershipEntry>,
    log: Log,
    sessions: BTreeMap<usize, (Session, Standing)>,
    next_index: u64,
    now: u64,
    removed: BTreeSet<usize>,
    /// The reference model: for each sender in the call, the time of the first leave
    /// since its last switch, and the times of its switches.
    first_leave: BTreeMap<usize, u64>,
    switches: BTreeMap<usize, Vec<u64>>,
    /// When each actor in the call joined, and which actors were in the call with it.
    met: BTreeMap<usize, BTreeSet<usize>>,
    /// The fresh keys and the removals each session saw, by its sender index.
    timelines: BTreeMap<Seq<SenderIndex>, Timeline>,
    /// The count of the draws and the removals so far: their order inside one millisecond.
    order: u64,
    /// The chunks sealed so far, with their sender and their time, newest last.
    archive: Vec<(usize, u64, Payload<SealedChunk>)>,
    /// The frames the test relay carries, in the order they left: sender index, recipient
    /// index, bytes. Each sender's frames arrive in order, as one socket carries them.
    relay: VecDeque<(Seq<SenderIndex>, Seq<SenderIndex>, Payload<SenderKeyWraps>)>,
}

/// The session of `person` under `joining` and `log`, signed with its account keys.
fn start_as(
    person: &Person,
    joining: Joining,
    log: &Log,
) -> Result<(CallKeys, KeyHandoff), Refusal> {
    let (pq, keys) = person.account();
    let identity = Identity {
        signing: &person.key,
        pq: &pq,
        keys,
    };
    CallKeys::start(&identity, joining, log)
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Join(usize),
    Leave(usize),
    Remove(usize),
    Advance(u64),
    Speak(usize),
    Replay(usize),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        3 => (0..ACTORS).prop_map(Op::Join),
        1 => (0..ACTORS).prop_map(Op::Leave),
        1 => (0..MEMBERS).prop_map(Op::Remove),
        2 => (0u64..4_000).prop_map(Op::Advance),
        4 => (0..ACTORS).prop_map(Op::Speak),
        1 => (0..ACTORS).prop_map(Op::Replay),
    ]
}

/// The operations of a long call: members join and leave again and again, and two of them
/// may be removed. Most operations speak, so each key seals many chunks.
fn long_op() -> impl Strategy<Value = Op> {
    prop_oneof![
        4 => (0..ACTORS).prop_map(Op::Join),
        3 => (0..ACTORS).prop_map(Op::Leave),
        1 => (0..2usize).prop_map(Op::Remove),
        3 => (0u64..4_000).prop_map(Op::Advance),
        12 => (0..ACTORS).prop_map(Op::Speak),
    ]
}

/// The keystream that sealed the body of an audio chunk: its sealed body XOR its clear body.
/// The seal pads `clear` to a big-endian length, the chunk, then zeros (`CALL-007`).
fn keystream_of(chunk: &Payload<SealedChunk>, clear: &Payload<ClearChunk>) -> Vec<u8> {
    const HEADER: usize = 17;
    const BODY: usize = 162;
    let clear = clear.as_bytes();
    let length = u16::try_from(clear.len()).unwrap_or_else(|e| panic!("{e}"));
    let mut body = length.to_be_bytes().to_vec();
    body.extend_from_slice(clear);
    body.resize(BODY, 0);
    let sealed = chunk
        .as_bytes()
        .get(HEADER..HEADER + BODY)
        .unwrap_or_else(|| panic!("a sealed chunk shorter than its body"));
    sealed.iter().zip(&body).map(|(s, c)| s ^ c).collect()
}

fn walk(entries: &[ambre_protocol::MembershipEntry]) -> Log {
    Log::walk(DOC, entries.first().and_then(digest), entries, no_self_join)
}

impl World {
    fn new() -> Self {
        let owner = Person::new(100);
        let people: Vec<Person> = (0..ACTORS)
            .map(|i| Person::new(u8::try_from(i + 1).unwrap_or(1)))
            .collect();
        let mut entries = Vec::new();
        append(
            &mut entries,
            &owner,
            &owner,
            MembershipAct::Create,
            Role::Owner,
        );
        for person in people.iter().take(MEMBERS) {
            append(
                &mut entries,
                &owner,
                person,
                MembershipAct::Invite,
                Role::Editor,
            );
        }
        let log = walk(&entries);
        Self {
            check: Check::EveryReader,
            keystreams: HashSet::new(),
            owner,
            people,
            entries,
            log,
            sessions: BTreeMap::new(),
            next_index: 1,
            now: 1_000_000,
            removed: BTreeSet::new(),
            first_leave: BTreeMap::new(),
            switches: BTreeMap::new(),
            met: BTreeMap::new(),
            timelines: BTreeMap::new(),
            order: 0,
            archive: Vec::new(),
            relay: VecDeque::new(),
        }
    }

    fn instant(&self) -> Instant<UnixMs> {
        Instant::new(self.now)
    }

    /// The monotonic clock of every receiver. It moves with the world, since a receiver
    /// retires an older epoch on it (`CALL-135`).
    fn receiver_clock(&self) -> Instant<PageLoad> {
        Instant::<PageLoad>::default().after(TimeSpan::<Ms>::new(self.now).to_fractional())
    }

    fn in_call(&self) -> Vec<usize> {
        self.sessions
            .iter()
            .filter(|(_, (_, standing))| matches!(standing, Standing::In))
            .map(|(&actor, _)| actor)
            .collect()
    }

    fn index_of(&self, actor: usize) -> Option<Seq<SenderIndex>> {
        self.sessions.get(&actor).map(|(s, _)| s.keys.own())
    }

    /// Hands the handoffs of `moves` to `from`, and puts each of its frames on the relay.
    fn queue(&mut self, from: usize, moves: Moves) {
        let Some(from_index) = self.index_of(from) else {
            return;
        };
        let now = self.receiver_clock();
        if let Some((session, _)) = self.sessions.get_mut(&from) {
            for handoff in moves.handoffs {
                session.hand(handoff, now);
            }
        }
        for wrap in moves.wraps {
            self.relay.push_back((from_index, wrap.to, wrap.bytes));
        }
    }

    /// Hands out `moves` of `from`, then carries every frame on the relay to the session
    /// that holds its index, in order. A frame that completes a pair key puts the wraps of
    /// its recipient on the relay in turn.
    fn deliver(&mut self, from: usize, moves: Moves) {
        self.queue(from, moves);
        self.flush();
    }

    fn flush(&mut self) {
        while let Some((from_index, to_index, bytes)) = self.relay.pop_front() {
            let to = self
                .sessions
                .iter()
                .find(|(_, (s, _))| s.keys.own() == to_index)
                .map(|(&actor, _)| actor);
            let to = to.unwrap_or_else(|| panic!("a frame to no session"));
            // A frame goes to a participant in the call alone (`CALL-030`, `CALL-019`).
            assert!(
                matches!(self.sessions.get(&to), Some((_, Standing::In))),
                "a frame reached actor {to}, who is not in the call"
            );
            let now = Instant::<UnixMs>::new(self.now);
            let moves = self
                .sessions
                .get_mut(&to)
                .map(|(session, _)| session.keys.receive(from_index, &bytes, now));
            if let Some(moves) = moves {
                let moves = moves.unwrap_or_else(|e| panic!("a frame does not open: {e:?}"));
                self.queue(to, moves);
            }
        }
    }

    fn join(&mut self, actor: usize) {
        if matches!(self.sessions.get(&actor), Some((_, Standing::In))) {
            return;
        }
        // A rejoin is a new session: the old one and what it held are dropped.
        self.sessions.remove(&actor);
        let Some(person) = self.people.get(actor) else {
            return;
        };
        let joining = Joining {
            call: CALL,
            channel: CHANNEL,
            member: person.id,
            sender: Seq::new(self.next_index),
            at: Instant::<Authored>::new(self.now),
        };
        self.next_index += 1;
        let (keys, handoff) =
            start_as(person, joining, &self.log).unwrap_or_else(|e| panic!("{e:?}"));
        let join: SignedJoin = keys.join().clone();
        let mut session = Session {
            keys,
            sealer: None,
            receive: ReceiveKeys::default(),
            held: Vec::new(),
            top: None,
            wrapped: Vec::new(),
        };
        session.hand(handoff, self.receiver_clock());
        let present = self.in_call();
        let member = actor < MEMBERS && !self.removed.contains(&actor);
        // The joiner admits each participant it finds in the roster.
        let mut own_moves = Vec::new();
        for &other in &present {
            let other_join = self
                .sessions
                .get(&other)
                .map(|(s, _)| s.keys.join().clone());
            let Some(other_join) = other_join else {
                continue;
            };
            let moves = session.keys.admit(&other_join, &self.log, Arrival::Present);
            own_moves.push(moves.unwrap_or_else(|e| panic!("a member refused: {e:?}")));
        }
        self.order += 1;
        let first = Draw {
            epoch: Seq::ZERO,
            order: self.order,
            at: self.now,
        };
        let timeline = Timeline {
            joined: self.now,
            draws: vec![first],
            removals: Vec::new(),
        };
        self.timelines.insert(session.keys.own(), timeline);
        let standing = if member {
            Standing::In
        } else {
            Standing::Refused
        };
        self.sessions.insert(actor, (session, standing));
        // Each participant admits the joiner, or refuses a joiner the log does not hold. The
        // encapsulations of the participants and of the joiner left at their admits; the relay
        // carries them, then the wraps each pair key lets out.
        for &other in &present {
            let result = self
                .sessions
                .get_mut(&other)
                .map(|(s, _)| s.keys.admit(&join, &self.log, Arrival::New));
            match (member, result) {
                (true, Some(Ok(moves))) => self.queue(other, moves),
                (false, Some(Err(Refusal::NotAMember))) => {}
                (_, result) => panic!("admit of actor {actor} gave {result:?}"),
            }
        }
        if member {
            for moves in own_moves {
                self.queue(actor, moves);
            }
            self.flush();
            let mut with: BTreeSet<usize> = present.iter().copied().collect();
            with.insert(actor);
            for &other in &present {
                self.met.entry(other).or_default().insert(actor);
            }
            self.met.insert(actor, with);
            self.switches.insert(actor, Vec::new());
        }
    }

    /// Every participant still in the call learns that `actor` is gone.
    fn gone(&mut self, actor: usize) {
        let Some(index) = self.index_of(actor) else {
            return;
        };
        if let Some((_, standing)) = self.sessions.get_mut(&actor) {
            *standing = Standing::Gone { at: self.now };
        }
        self.first_leave.remove(&actor);
        self.switches.remove(&actor);
        for other in self.in_call() {
            self.first_leave.entry(other).or_insert(self.now);
            self.drew(other);
            let now = self.instant();
            let moves = self
                .sessions
                .get_mut(&other)
                .map(|(s, _)| s.keys.depart(index, now));
            if let Some(moves) = moves {
                self.deliver(other, moves.unwrap_or_else(|e| panic!("{e:?}")));
            }
        }
    }

    /// Notes that `actor` draws a fresh key now: each departure it learns of makes it.
    fn drew(&mut self, actor: usize) {
        self.order += 1;
        let (order, at) = (self.order, self.now);
        let timeline = self
            .index_of(actor)
            .and_then(|index| self.timelines.get_mut(&index));
        if let Some(timeline) = timeline
            && let Some(epoch) = timeline.draws.last().and_then(|d| d.epoch.next_epoch())
        {
            timeline.draws.push(Draw { epoch, order, at });
        }
    }

    /// The time the two rules close the key `sender` drew for `epoch`, at the session
    /// `reader`: one switch delay after the first of two events. A newer key of the sender
    /// reached the reader (`CALL-135`), or a removal the reader heeded followed the draw
    /// (`CALL-157`). It reads the draws and the removals alone, no key and no deadline.
    fn closes_at(
        &self,
        reader: Seq<SenderIndex>,
        sender: Seq<SenderIndex>,
        epoch: Seq<KeyGeneration>,
    ) -> Option<u64> {
        let (reader, sender) = (self.timelines.get(&reader)?, self.timelines.get(&sender)?);
        let met = reader.joined.max(sender.joined);
        let newer = sender.draws.iter().filter(|draw| draw.epoch > epoch);
        let superseded = newer.map(|draw| draw.at.max(met));
        let drawn = sender.draws.iter().find(|draw| draw.epoch == epoch)?.order;
        let removals = reader.removals.iter();
        let removed = removals.filter_map(|&(order, at)| (order > drawn).then_some(at));
        let first = superseded.chain(removed).min()?;
        Some(first + SWITCH_DELAY.get())
    }

    /// Whether `reader` may have dropped the key `sender` seals under (`CALL-187`, not built).
    /// The reader met the sender before its last switch. Then three fresh keys followed that
    /// switch while an older epoch was still open. The reader holds four keys, and keeps the
    /// oldest one.
    fn crowded(&self, reader: usize, sender: usize) -> bool {
        let sealing = self.sessions.get(&sender).and_then(|(s, _)| s.top);
        let switched = self.switches.get(&sender).and_then(|times| times.last());
        let (Some(reader), Some(sender), Some(sealing), Some(&switched)) = (
            self.index_of(reader),
            self.index_of(sender),
            sealing.map(Seq::epoch_start),
            switched,
        ) else {
            return false;
        };
        let (Some(met), Some(timeline)) = (
            self.timelines.get(&reader).map(|t| t.joined),
            self.timelines.get(&sender),
        ) else {
            return false;
        };
        let third = timeline.draws.iter().filter(|d| d.epoch > sealing).nth(2);
        third.is_some_and(|third| {
            let older = timeline.draws.iter().filter(|d| d.epoch < sealing);
            met < switched
                && older
                    .filter_map(|d| self.closes_at(reader, sender, d.epoch))
                    .any(|closes| closes > third.at)
        })
    }

    /// Forges a chunk under each key a participant holds past its time, and under the
    /// ratchet of that key. A removed member holds both. No participant opens one.
    fn probe_closed(&mut self) {
        if self.check == Check::KeystreamAlone {
            return;
        }
        let clock = self.receiver_clock();
        for reader in self.in_call() {
            let Some((session, _)) = self.sessions.get(&reader) else {
                continue;
            };
            let own = session.keys.own();
            let past = session.wrapped.iter().filter(|(sender, generation, _)| {
                self.closes_at(own, *sender, generation.epoch_start())
                    .is_some_and(|at| at <= self.now)
            });
            let past: Vec<_> = past.cloned().collect();
            for (sender, generation, key) in past {
                let up = (generation.next(), key.ratcheted());
                for (generation, key) in [(generation, key), up] {
                    let kid = KeyIdentifier {
                        track: Track::Audio,
                        sender,
                        generation,
                    };
                    let forged = ChunkSealer::new(&key, kid)
                        .and_then(|mut eve| eve.seal(&Payload::<ClearChunk>::new(vec![1; 40])))
                        .unwrap_or_else(|e| panic!("{e}"));
                    let opened = self
                        .sessions
                        .get_mut(&reader)
                        .map(|(s, _)| s.receive.open_audio(forged, clock).is_ok());
                    assert_eq!(
                        opened,
                        Some(false),
                        "actor {reader} opens {generation:?} of {sender:?} past its time, at {}",
                        self.now
                    );
                }
            }
        }
    }

    fn leave(&mut self, actor: usize) {
        if matches!(self.sessions.get(&actor), Some((_, Standing::In))) {
            self.gone(actor);
        }
    }

    fn remove(&mut self, actor: usize) {
        if self.removed.contains(&actor) {
            return;
        }
        let Some(person) = self.people.get(actor) else {
            return;
        };
        append(
            &mut self.entries,
            &self.owner,
            person,
            MembershipAct::Revoke,
            Role::Editor,
        );
        self.log = walk(&self.entries);
        self.removed.insert(actor);
        if !matches!(self.sessions.get(&actor), Some((_, Standing::In))) {
            return;
        }
        if let Some((_, standing)) = self.sessions.get_mut(&actor) {
            *standing = Standing::Gone { at: self.now };
        }
        self.first_leave.remove(&actor);
        self.switches.remove(&actor);
        self.order += 1;
        let present = self.in_call();
        let heeding: Vec<_> = present.iter().filter_map(|&a| self.index_of(a)).collect();
        for index in heeding {
            if let Some(timeline) = self.timelines.get_mut(&index) {
                timeline.removals.push((self.order, self.now));
            }
        }
        // Each participant reads the removal from the log alone (`CALL-028`).
        for other in self.in_call() {
            self.first_leave.entry(other).or_insert(self.now);
            self.drew(other);
            let now = self.instant();
            let moves = self
                .sessions
                .get_mut(&other)
                .map(|(s, _)| s.keys.heed(&self.log, now));
            if let Some(moves) = moves {
                self.deliver(other, moves.unwrap_or_else(|e| panic!("{e:?}")));
            }
        }
    }

    fn advance(&mut self, by: u64) {
        self.now += by;
        let now = self.instant();
        let clock = self.receiver_clock();
        for actor in self.in_call() {
            let handoff = self
                .sessions
                .get_mut(&actor)
                .and_then(|(s, _)| s.keys.tick(now));
            let model_due = self
                .first_leave
                .get(&actor)
                .is_some_and(|&first| first + SWITCH_DELAY.get() <= self.now);
            assert_eq!(handoff.is_some(), model_due, "the switch of actor {actor}");
            if model_due {
                self.first_leave.remove(&actor);
                self.switches.entry(actor).or_default().push(self.now);
            }
            if let (Some(handoff), Some((session, _))) = (handoff, self.sessions.get_mut(&actor)) {
                session.hand(handoff, clock);
            }
        }
    }

    /// Whether the model lets `reader` open a chunk `sender` sealed at `at`.
    fn may_open(&self, reader: usize, sender: usize, at: u64) -> bool {
        if reader == sender {
            return false;
        }
        let met = self.met.get(&reader).is_some_and(|m| m.contains(&sender))
            && self.met.get(&sender).is_some_and(|m| m.contains(&reader));
        match self.sessions.get(&reader).map(|(_, standing)| standing) {
            Some(Standing::In) => met,
            Some(Standing::Gone { at: gone }) => {
                let switched = self
                    .switches
                    .get(&sender)
                    .is_some_and(|times| times.iter().any(|&t| t > *gone && t <= at));
                met && !switched
            }
            Some(Standing::Refused) | None => false,
        }
    }

    fn speak(&mut self, actor: usize) {
        if !matches!(self.sessions.get(&actor), Some((_, Standing::In))) {
            return;
        }
        let clear = Payload::<ClearChunk>::new(vec![u8::try_from(actor).unwrap_or(0); 40]);
        let chunk = self
            .sessions
            .get_mut(&actor)
            .and_then(|(s, _)| s.sealer.as_mut())
            .map(|sealer| sealer.seal(&clear));
        let chunk = chunk
            .unwrap_or_else(|| panic!("no sealer"))
            .unwrap_or_else(|e| panic!("{e}"));
        let keystream = keystream_of(&chunk, &clear);
        assert!(
            self.keystreams.insert(keystream),
            "actor {actor} sealed a chunk under a key and a nonce already used, at {}",
            self.now
        );
        if self.check == Check::KeystreamAlone {
            return;
        }
        let readers: Vec<usize> = self.sessions.keys().copied().collect();
        let clock = self.receiver_clock();
        for reader in readers {
            let expected = self.may_open(reader, actor, self.now);
            let crowded = self.crowded(reader, actor);
            let present = matches!(self.sessions.get(&reader), Some((_, Standing::In)));
            // A participant in the call opens through its receive keys alone. Any other
            // reader tries every key it ever held.
            let opened = match self.sessions.get_mut(&reader) {
                Some((session, Standing::In)) => session
                    .receive
                    .open_audio(Payload::new(chunk.as_bytes().to_vec()), clock)
                    .is_ok(),
                Some((session, _)) => curious_open(&session.held, &chunk),
                None => false,
            };
            if present && crowded {
                continue;
            }
            assert_eq!(
                opened, expected,
                "actor {reader} opening a chunk of actor {actor} at {}",
                self.now
            );
        }
        self.archive.push((actor, self.now, chunk));
        if self.archive.len() > 12 {
            self.archive.remove(0);
        }
    }

    /// A joiner opens no chunk sealed before its join.
    fn probe_history(&mut self, actor: usize) {
        if self.check == Check::KeystreamAlone {
            return;
        }
        let Some((session, Standing::In)) = self.sessions.get(&actor) else {
            return;
        };
        for (sender, _, chunk) in &self.archive {
            if *sender != actor {
                assert!(
                    !curious_open(&session.held, chunk),
                    "a joiner opened a chunk sealed before its join"
                );
            }
        }
    }

    /// Delivers again the join of a session in the call, which every participant saw.
    fn replay(&mut self, pick: usize) {
        let present = self.in_call();
        let Some(&from) = present.get(pick % present.len().max(1)) else {
            return;
        };
        let Some(join) = self.sessions.get(&from).map(|(s, _)| s.keys.join().clone()) else {
            return;
        };
        for actor in self.in_call() {
            let result = self
                .sessions
                .get_mut(&actor)
                .map(|(s, _)| s.keys.admit(&join, &self.log, Arrival::New));
            assert!(
                matches!(result, Some(Err(_))),
                "a replayed join was admitted: {result:?}"
            );
        }
    }

    fn apply(&mut self, op: Op) {
        match op {
            Op::Join(actor) => {
                if !matches!(self.sessions.get(&actor), Some((_, Standing::In))) {
                    self.join(actor);
                    self.probe_history(actor);
                }
            }
            Op::Leave(actor) => self.leave(actor),
            Op::Remove(actor) => self.remove(actor),
            Op::Advance(by) => self.advance(by),
            Op::Speak(actor) => self.speak(actor),
            Op::Replay(pick) => self.replay(pick),
        }
        self.probe_closed();
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Over any sequence of joins, leaves, removals and delays, each actor opens exactly
    /// what the model allows. A participant opens every chunk of the others. A joiner opens
    /// nothing sealed before its join. A member who left or was removed opens nothing after
    /// the switch of each sender. An outsider opens nothing. No participant opens a chunk under
    /// a key past the time the two rules give it (`CALL-135`, `CALL-157`).
    #[test]
    fn each_member_opens_exactly_what_it_should(ops in prop::collection::vec(op(), 1..60)) {
        let mut world = World::new();
        for op in ops {
            world.apply(op);
        }
    }
}

/// `CALL-188`: a sender that switched stays heard after another departure. In the first call
/// Alice joins while a key waits, and a member is removed after the switch. In the second,
/// two removals fall on each side of the switch. The third is a burst long after a switch: the
/// older epoch is retired by then, and takes no slot of the four.
#[test]
fn a_departure_after_a_switch_keeps_the_sender_heard() {
    use Op::{Advance, Join, Leave, Remove, Speak};
    let calls: [&[Op]; 3] = [
        &[
            Join(4),
            Join(2),
            Leave(2),
            Advance(1_040),
            Join(1),
            Join(0),
            Advance(3_960),
            Remove(0),
            Advance(1_040),
            Speak(4),
        ],
        &[
            Join(1),
            Join(4),
            Leave(1),
            Join(0),
            Join(1),
            Join(3),
            Advance(2_429),
            Remove(1),
            Advance(2_571),
            Remove(0),
            Advance(2_429),
            Speak(4),
        ],
        &[
            Join(0),
            Join(2),
            Join(3),
            Leave(0),
            Advance(5_000),
            Join(1),
            Join(0),
            Remove(0),
            Leave(1),
            Join(1),
            Leave(1),
            Speak(2),
        ],
    ];
    for ops in calls {
        let mut world = World::new();
        for &op in ops {
            world.apply(op);
        }
    }
}

/// `CALL-147`: over a long call, where members leave and join again and the others switch
/// their keys, no two chunks share a keystream. So no key and nonce pair sealed twice, and
/// each `Seal` the Sync worker hands moves the generation of its session up.
///
/// Sixteen calls run, four on each of four threads. One thread set the length of the whole
/// suite, which each mutant of the nightly runs once.
#[test]
fn no_key_and_nonce_pair_repeats_over_a_long_call() {
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                proptest!(ProptestConfig::with_cases(4), |(
                    ops in prop::collection::vec(long_op(), 800..1600)
                )| {
                    let mut world = World::new();
                    world.check = Check::KeystreamAlone;
                    for op in ops {
                        world.apply(op);
                    }
                    prop_assert!(world.keystreams.len() > 50, "a call too short to tell");
                });
            });
        }
    });
}

fn person_join(world: &mut World, actor: usize) -> Seq<SenderIndex> {
    world.join(actor);
    world.index_of(actor).unwrap_or(Seq::ZERO)
}

/// A leave switches each remaining sender within the delay, and not before it.
#[test]
fn a_leave_switches_each_remaining_sender_within_the_delay() {
    let mut world = World::new();
    for actor in 0..3 {
        person_join(&mut world, actor);
    }
    world.leave(2);
    world.advance(SWITCH_DELAY.get() - 1);
    world.speak(0);
    assert!(world.switches.get(&0).is_some_and(Vec::is_empty));
    world.advance(1);
    world.speak(0);
    assert_eq!(world.switches.get(&0).map(Vec::len), Some(1));
}

/// A join a client has seen is refused, and so is a new key under an index seen before.
#[test]
fn a_join_seen_already_is_refused() {
    let mut world = World::new();
    person_join(&mut world, 0);
    person_join(&mut world, 1);
    let join = world.sessions.get(&1).map(|(s, _)| s.keys.join().clone());
    let Some(join) = join else { panic!("no join") };
    let result = world
        .sessions
        .get_mut(&0)
        .map(|(s, _)| s.keys.admit(&join, &world.log, Arrival::New).map(|_| ()));
    assert_eq!(result, Some(Err(Refusal::Replayed)));
}

/// A relay that replays to a later joiner the join of an earlier session gets no wrap
/// (`CALL-124`, audit P5). A join whose clock lags by the skew alone still gets one.
#[test]
fn a_join_older_than_its_own_is_refused() {
    let mut world = World::new();
    let old = join_of(&world, 1, CALL, CHANNEL, 60);
    world.advance(JOIN_CLOCK_SKEW.get() + 1);
    person_join(&mut world, 0);
    assert_eq!(admit_of(&mut world, 0, &old), Some(Err(Refusal::Stale)));
    let person = &world.people[1];
    let (keys, _) = start_as(
        person,
        Joining {
            call: CALL,
            channel: CHANNEL,
            member: person.id,
            sender: Seq::new(61),
            at: Instant::<Authored>::new(world.now - JOIN_CLOCK_SKEW.get()),
        },
        &world.log,
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    let lagging = keys.join().clone();
    let wraps = world.sessions.get_mut(&0).map(|(s, _)| {
        s.keys
            .admit(&lagging, &world.log, Arrival::New)
            .map(|m| m.wraps.len())
    });
    assert_eq!(wraps, Some(Ok(1)));
}

/// A joiner the log of the channel does not hold gets no wrap.
#[test]
fn a_joiner_outside_the_channel_gets_no_wrap() {
    let mut world = World::new();
    person_join(&mut world, 0);
    let outsider = &world.people[MEMBERS];
    let (keys, _) = start_as(
        outsider,
        Joining {
            call: CALL,
            channel: CHANNEL,
            member: outsider.id,
            sender: Seq::new(99),
            at: Instant::<Authored>::new(0),
        },
        &world.log,
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    let join = keys.join().clone();
    let result = world.sessions.get_mut(&0).map(|(s, _)| {
        s.keys
            .admit(&join, &world.log, Arrival::New)
            .map(|m| m.wraps.len())
    });
    assert_eq!(result, Some(Err(Refusal::NotAMember)));
}

/// The join of member `actor` under `sender`, for `call` in `channel`.
fn join_of(
    world: &World,
    actor: usize,
    call: Id<Call>,
    channel: Id<Channel>,
    sender: u64,
) -> SignedJoin {
    let person = &world.people[actor];
    let (keys, _) = start_as(
        person,
        Joining {
            call,
            channel,
            member: person.id,
            sender: Seq::new(sender),
            at: Instant::<Authored>::new(world.now),
        },
        &world.log,
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    keys.join().clone()
}

fn admit_of(world: &mut World, actor: usize, join: &SignedJoin) -> Option<Result<(), Refusal>> {
    let log = &world.log;
    world
        .sessions
        .get_mut(&actor)
        .map(|(s, _)| s.keys.admit(join, log, Arrival::New).map(|_| ()))
}

/// A join for another call, or for the same call in another channel, gets no wrap.
#[test]
fn a_join_for_another_call_or_channel_is_refused() {
    let mut world = World::new();
    person_join(&mut world, 0);
    let other_call = Id::<Call>::from_bytes([21; 16]);
    let other_channel = Id::<Channel>::from_bytes([22; 16]);
    let to_call = join_of(&world, 1, other_call, CHANNEL, 50);
    assert_eq!(
        admit_of(&mut world, 0, &to_call),
        Some(Err(Refusal::OtherCall))
    );
    let to_channel = join_of(&world, 1, CALL, other_channel, 51);
    assert_eq!(
        admit_of(&mut world, 0, &to_channel),
        Some(Err(Refusal::OtherCall))
    );
}

/// A fresh exchange key under a sender index seen before is refused.
#[test]
fn a_fresh_key_under_an_index_seen_before_is_refused() {
    let mut world = World::new();
    person_join(&mut world, 0);
    let index = person_join(&mut world, 1);
    let again = join_of(&world, 2, CALL, CHANNEL, index.get());
    assert_eq!(
        admit_of(&mut world, 0, &again),
        Some(Err(Refusal::Replayed))
    );
}

/// The join `signer` signs for `member` under `sender`, carrying the X-Wing key `kem` that
/// another join drew.
fn claiming(
    world: &World,
    signer: &Person,
    member: Id<ambre_core::id::User>,
    sender: u64,
    kem: Box<FixedBytes<XWingPublicKey>>,
) -> SignedJoin {
    let (pq, keys) = signer.account();
    let claim = ambre_crypto::call::JoinClaim {
        call: CALL,
        channel: CHANNEL,
        member,
        identity: FixedBytes::from_array(signer.key.verifying_key().to_bytes()),
        keys,
        at: Instant::<Authored>::new(world.now),
        sender: Seq::new(sender),
        kem,
    };
    SignedJoin::sign(&signer.key, &pq, claim).unwrap_or_else(|e| panic!("{e:?}"))
}

/// A join that claims the X-Wing key of a later joiner evicts nobody (`CALL-133`, audit
/// `N28`). A stranger's claim is refused and marks nothing. A member's claim under its own
/// identity is admitted, and the genuine joiner is still admitted after both.
#[test]
fn a_join_claiming_another_exchange_key_evicts_nobody() {
    let mut world = World::new();
    person_join(&mut world, 0);
    let genuine = join_of(&world, 1, CALL, CHANNEL, 70);
    let kem = genuine
        .verified()
        .map(|claim| claim.kem.clone())
        .unwrap_or_else(|e| panic!("{e:?}"));
    let stranger = Person::new(200);
    let burn = claiming(&world, &stranger, stranger.id, 68, kem.clone());
    assert_eq!(
        admit_of(&mut world, 0, &burn),
        Some(Err(Refusal::NotAMember))
    );
    let mallory = &world.people[2];
    let squat = claiming(&world, mallory, mallory.id, 69, kem);
    assert_eq!(admit_of(&mut world, 0, &squat), Some(Ok(())));
    assert_eq!(admit_of(&mut world, 0, &genuine), Some(Ok(())));
    assert_eq!(
        admit_of(&mut world, 0, &genuine),
        Some(Err(Refusal::Replayed))
    );
}

/// `CALL-169`: a join under the identity of a member that names other account keys than the
/// log holds is refused. The Ed25519 key of a member alone brings no one into a call.
#[test]
fn a_join_that_names_other_account_keys_than_the_log_is_refused() {
    let mut world = World::new();
    person_join(&mut world, 0);
    let bob = &world.people[1];
    let (pq, keys) = Person::new(200).account();
    let claim = ambre_crypto::call::JoinClaim {
        call: CALL,
        channel: CHANNEL,
        member: bob.id,
        identity: bob.public(),
        keys,
        at: Instant::<Authored>::new(world.now),
        sender: Seq::new(68),
        kem: Box::new(ambre_crypto::call::CallKemKey::generate().public()),
    };
    let join = SignedJoin::sign(&bob.key, &pq, claim).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(
        admit_of(&mut world, 0, &join),
        Some(Err(Refusal::NotAMember))
    );
}

/// The keys of the session `sender` of member `actor`, joined at the time of `world`.
fn session_of(world: &World, actor: usize, sender: u64) -> CallKeys {
    session_under(world, actor, sender, &world.log)
}

/// The keys of the session `sender` of member `actor`, joined under `log` at the time of
/// `world`.
fn session_under(world: &World, actor: usize, sender: u64, log: &Log) -> CallKeys {
    let person = &world.people[actor];
    let (keys, _) = start_as(
        person,
        Joining {
            call: CALL,
            channel: CHANNEL,
            member: person.id,
            sender: Seq::new(sender),
            at: Instant::<Authored>::new(world.now),
        },
        log,
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    keys
}

/// The frame among `moves` for the session `to`.
fn frame_to(moves: &Moves, to: Seq<SenderIndex>) -> Payload<SenderKeyWraps> {
    moves
        .wraps
        .iter()
        .find(|wrap| wrap.to == to)
        .map(|wrap| wrap.bytes.clone())
        .unwrap_or_else(|| panic!("no frame to {to:?}"))
}

/// `a` admits `b` under `log_a` as `arrival` names it, and `b` admits `a` under `log_b`, both
/// in the call already. Each sends the other its encapsulation, so the pair key of the two
/// holds on both sides (`CALL-169`). Answers the moves each made then: the wraps of its keys
/// to the other.
fn meet(
    (a, log_a, arrival): (&mut CallKeys, &Log, Arrival),
    (b, log_b): (&mut CallKeys, &Log),
) -> (Moves, Moves) {
    let at = Instant::<UnixMs>::new(0);
    let to_b = a
        .admit(b.join(), log_a, arrival)
        .unwrap_or_else(|e| panic!("{e:?}"));
    let to_a = b
        .admit(a.join(), log_b, Arrival::Present)
        .unwrap_or_else(|e| panic!("{e:?}"));
    let from_a = frame_to(&to_b, b.own());
    let from_b = frame_to(&to_a, a.own());
    let a_moves = a
        .receive(b.own(), &from_b, at)
        .unwrap_or_else(|e| panic!("{e:?}"));
    let b_moves = b
        .receive(a.own(), &from_a, at)
        .unwrap_or_else(|e| panic!("{e:?}"));
    (a_moves, b_moves)
}

/// `a` and `b` meet under one `log`, as two sessions already in the call.
fn meet_in(a: &mut CallKeys, b: &mut CallKeys, log: &Log) -> (Moves, Moves) {
    meet((a, log, Arrival::Present), (b, log))
}

/// The log of `world` once its owner revoked `actor`.
fn revoked(world: &World, actor: usize) -> Log {
    let mut entries = world.entries.clone();
    append(
        &mut entries,
        &world.owner,
        &world.people[actor],
        MembershipAct::Revoke,
        Role::Editor,
    );
    walk(&entries)
}

/// `CALL-158`: Eve sits in the call from two sessions. The log removes her, and Alice heeds it.
/// Both sessions of Eve depart before Alice wraps a fresh key. The one fresh key goes to
/// Roger alone, never to the second session of Eve.
#[test]
fn a_removal_departs_every_session_of_the_member_before_a_fresh_key() {
    let world = World::new();
    let mut alice = session_of(&world, 0, 1);
    let mut roger = session_of(&world, 1, 2);
    let mut eve_laptop = session_of(&world, 2, 3);
    let mut eve_phone = session_of(&world, 2, 4);
    for other in [&mut roger, &mut eve_laptop, &mut eve_phone] {
        meet_in(&mut alice, other, &world.log);
    }

    let now = Instant::<UnixMs>::new(world.now);
    let moves = alice
        .heed(&revoked(&world, 2), now)
        .unwrap_or_else(|e| panic!("{e:?}"));
    let to: Vec<_> = moves.wraps.iter().map(|wrap| wrap.to).collect();
    assert_eq!(to, [roger.own()], "a fresh key reached a session of Eve");
    let forgotten: BTreeSet<_> = moves
        .handoffs
        .iter()
        .filter_map(|handoff| match handoff {
            KeyHandoff::Forget { sender } => Some(*sender),
            _ => None,
        })
        .collect();
    assert_eq!(
        forgotten,
        BTreeSet::from([eve_laptop.own(), eve_phone.own()])
    );
}

/// `CALL-157`: Eve is removed, and a malicious relay withholds from Roger the wrap of the fresh
/// key of Alice. Roger hands the call worker the close of the older key of Alice anyway. Past
/// the switch delay, no chunk Eve seals under that key opens, and a replayed wrap of it is
/// refused. The fresh key of Alice still opens when its wrap arrives late.
#[test]
fn a_removal_closes_the_older_key_of_a_sender_whose_fresh_wrap_is_withheld() {
    let world = World::new();
    let mut alice = session_of(&world, 0, 1);
    let mut roger = session_of(&world, 1, 2);
    let mut eve = session_of(&world, 2, 3);
    let (alice_to_roger, _) = meet_in(&mut alice, &mut roger, &world.log);
    let (alice_to_eve, _) = meet_in(&mut alice, &mut eve, &world.log);
    meet_in(&mut roger, &mut eve, &world.log);
    let start = Instant::<UnixMs>::new(world.now);
    let old_to_roger = frame_to(&alice_to_roger, roger.own());
    let old_to_eve = frame_to(&alice_to_eve, eve.own());

    // The call worker of Roger, on its own monotonic clock.
    let mut worker = ReceiveKeys::default();
    let t0 = Instant::<PageLoad>::new(0.0);
    for handoff in roger
        .receive(alice.own(), &old_to_roger, start)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .handoffs
    {
        if let KeyHandoff::Open {
            sender,
            generation,
            key,
        } = handoff
        {
            worker.insert(sender, generation, key, t0);
        }
    }
    let eve_key = eve
        .receive(alice.own(), &old_to_eve, start)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .handoffs
        .into_iter()
        .find_map(|handoff| match handoff {
            KeyHandoff::Open { key, .. } => Some(key),
            _ => None,
        })
        .unwrap_or_else(|| panic!("Eve opened no key of Alice"));

    let log = revoked(&world, 2);
    let fresh = alice.heed(&log, start).unwrap_or_else(|e| panic!("{e:?}"));
    let closes: Vec<_> = roger
        .heed(&log, start)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .handoffs
        .into_iter()
        .filter(|handoff| matches!(handoff, KeyHandoff::Close { .. }))
        .collect();
    let [
        KeyHandoff::Close {
            sender,
            generation,
            within,
        },
    ] = closes.as_slice()
    else {
        panic!("the removal closed {closes:?}");
    };
    assert_eq!((*sender, *generation), (alice.own(), Seq::ZERO));
    worker.close(*sender, *generation, *within, t0);

    // The wrap of the fresh key never reaches Roger. Eve seals under the older key of Alice.
    let kid = KeyIdentifier {
        track: Track::Audio,
        sender: alice.own(),
        generation: Seq::ZERO,
    };
    let mut forger = ChunkSealer::new(&eve_key, kid).unwrap_or_else(|e| panic!("{e:?}"));
    let mut forged = |text: &[u8]| {
        forger
            .seal(&Payload::new(text.to_vec()))
            .unwrap_or_else(|e| panic!("{e:?}"))
    };
    let delay = SWITCH_DELAY.to_fractional();
    let just_before = t0.after(delay).before(ambre_core::TimeSpan::new(1.0));
    assert!(worker.open_audio(forged(b"in time"), just_before).is_ok());
    let due = t0.after(delay);
    assert!(worker.open_audio(forged(b"forged"), due).is_err());

    // A replay of the older wrap past the delay hands no key.
    let past = start.plus(SWITCH_DELAY);
    assert_eq!(
        roger
            .receive(alice.own(), &old_to_roger, past)
            .map(|m| m.handoffs.len()),
        Err(Refusal::Retired)
    );
    // The wrap of the fresh key, delivered late, opens with no close.
    let fresh_to_roger = frame_to(&fresh, roger.own());
    let handoffs = roger
        .receive(alice.own(), &fresh_to_roger, past)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .handoffs;
    assert!(matches!(handoffs.as_slice(), [KeyHandoff::Open { .. }]));
}

/// `CALL-157`: Eve is removed, and Roger opens the fresh key of Alice before her older wrap
/// arrives. The fresh key clears the epochs of Alice from its own up, never an older one. So a
/// replay of the older wrap past the switch delay is still refused.
#[test]
fn a_fresh_key_opened_first_clears_no_older_wrap_of_its_sender() {
    let world = World::new();
    let mut alice = session_of(&world, 0, 1);
    let mut roger = session_of(&world, 1, 2);
    let mut eve = session_of(&world, 2, 3);
    let (alice_to_roger, _) = meet_in(&mut alice, &mut roger, &world.log);
    meet_in(&mut alice, &mut eve, &world.log);
    meet_in(&mut roger, &mut eve, &world.log);
    let old_to_roger = frame_to(&alice_to_roger, roger.own());
    let start = Instant::<UnixMs>::new(world.now);
    let log = revoked(&world, 2);
    let fresh = alice.heed(&log, start).unwrap_or_else(|e| panic!("{e:?}"));
    roger.heed(&log, start).unwrap_or_else(|e| panic!("{e:?}"));

    let past = start.plus(SWITCH_DELAY);
    let handoffs = roger
        .receive(alice.own(), &frame_to(&fresh, roger.own()), past)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .handoffs;
    assert!(matches!(handoffs.as_slice(), [KeyHandoff::Open { .. }]));
    assert_eq!(
        roger
            .receive(alice.own(), &old_to_roger, past)
            .map(|m| m.handoffs.len()),
        Err(Refusal::Retired)
    );
}

/// `CALL-159`: Eve is removed, and Roger heeds it. Carol joins after the removal, and the relay
/// serves her the log before it. Her own log holds Eve, so Carol wraps her key to Eve. Roger
/// admits Carol under the current log. Her key names the place of the log before the removal.
/// Roger hands its close with it inside the switch delay, and refuses it past the delay.
///
/// Dave joins under the current log, and his key opens at Roger with no close.
#[test]
fn a_joiner_under_a_rolled_back_log_has_its_key_closed_at_the_removal() {
    let world = World::new();
    let mut alice = session_of(&world, 0, 1);
    let mut roger = session_of(&world, 1, 2);
    let mut eve = session_of(&world, 2, 3);
    meet_in(&mut alice, &mut roger, &world.log);
    meet_in(&mut alice, &mut eve, &world.log);
    meet_in(&mut roger, &mut eve, &world.log);
    let start = Instant::<UnixMs>::new(world.now);
    let log = revoked(&world, 2);
    alice.heed(&log, start).unwrap_or_else(|e| panic!("{e:?}"));
    roger.heed(&log, start).unwrap_or_else(|e| panic!("{e:?}"));

    // The relay serves Carol the log before the removal, and the roster with Eve in it.
    let mut carol = session_under(&world, 3, 4, &world.log);
    let (carol_to_eve, _) = meet_in(&mut carol, &mut eve, &world.log);
    frame_to(&carol_to_eve, eve.own());
    let (carol_moves, _) = meet(
        (&mut carol, &world.log, Arrival::Present),
        (&mut roger, &log),
    );
    let carol_to_roger = frame_to(&carol_moves, roger.own());
    let handoffs = roger
        .receive(carol.own(), &carol_to_roger, start)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .handoffs;
    assert!(
        matches!(
            handoffs.as_slice(),
            [KeyHandoff::Open { .. }, KeyHandoff::Close { sender, within, .. }]
                if *sender == carol.own() && *within <= SWITCH_DELAY
        ),
        "the key of Carol opened with no close: {handoffs:?}"
    );
    let past = start.plus(SWITCH_DELAY);
    assert_eq!(
        roger
            .receive(carol.own(), &carol_to_roger, past)
            .map(|m| m.handoffs.len()),
        Err(Refusal::Retired)
    );

    // Dave reads the current log: his key names a place that holds the removal.
    let mut dave = session_under(&world, 4, 5, &log);
    let (dave_moves, _) = meet((&mut dave, &log, Arrival::Present), (&mut roger, &log));
    let handoffs = roger
        .receive(dave.own(), &frame_to(&dave_moves, roger.own()), past)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .handoffs;
    assert!(matches!(handoffs.as_slice(), [KeyHandoff::Open { .. }]));
}

/// `CALL-159`: Carol joined under the log the relay rolled back, and wrapped her key to Eve.
/// Once Carol reads the current log, she departs Eve and draws a fresh key that names its
/// place. Roger opens that fresh key past the switch delay of the removal, with no close, and
/// the fresh key reaches no session of Eve.
#[test]
fn a_rolled_back_joiner_opens_again_once_it_heeds_the_removal() {
    let world = World::new();
    let mut roger = session_of(&world, 1, 2);
    let mut eve = session_of(&world, 2, 3);
    meet_in(&mut roger, &mut eve, &world.log);
    let start = Instant::<UnixMs>::new(world.now);
    let log = revoked(&world, 2);
    roger.heed(&log, start).unwrap_or_else(|e| panic!("{e:?}"));

    let mut carol = session_under(&world, 3, 4, &world.log);
    meet_in(&mut carol, &mut eve, &world.log);
    meet(
        (&mut carol, &world.log, Arrival::Present),
        (&mut roger, &log),
    );
    let fresh = carol.heed(&log, start).unwrap_or_else(|e| panic!("{e:?}"));
    let to: Vec<_> = fresh.wraps.iter().map(|wrap| wrap.to).collect();
    assert_eq!(to, [roger.own()], "the fresh key of Carol reached Eve");
    let past = start.plus(SWITCH_DELAY);
    let handoffs = roger
        .receive(carol.own(), &frame_to(&fresh, roger.own()), past)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .handoffs;
    assert!(matches!(handoffs.as_slice(), [KeyHandoff::Open { .. }]));
}

/// `CALL-182`: a member's join whose X-Wing key fails the check of ML-KEM is refused before
/// any state moves. This participant's key does not ratchet, the index stays free, and the
/// same member's honest join under that index is admitted (audit `W730`).
#[test]
fn a_join_whose_key_fails_to_encapsulate_moves_nothing() {
    let mut world = World::new();
    person_join(&mut world, 0);
    let generation = |world: &World| {
        world
            .sessions
            .get(&0)
            .map(|(s, _)| s.keys.current.generation)
    };
    let before = generation(&world);
    let bob = &world.people[1];
    let broken = claiming(
        &world,
        bob,
        bob.id,
        60,
        Box::new(FixedBytes::<XWingPublicKey>::from_array([0xFF; 1216])),
    );
    assert!(matches!(admit_of(&mut world, 0, &broken), Some(Err(_))));
    assert_eq!(
        generation(&world),
        before,
        "a refused join ratcheted the key"
    );
    let honest = join_of(&world, 1, CALL, CHANNEL, 60);
    assert_eq!(admit_of(&mut world, 0, &honest), Some(Ok(())));
}

/// `CALL-183`: after a leave, the wall clock steps back a minute. The switch still comes one
/// switch delay after the step, not a minute later (audit `W731`).
#[test]
fn a_clock_stepped_back_delays_a_switch_by_one_delay_at_most() {
    let mut world = World::new();
    for actor in 0..3 {
        person_join(&mut world, actor);
    }
    world.leave(2);
    let back = Instant::<UnixMs>::new(world.now - 60_000);
    let keys = world
        .sessions
        .get_mut(&0)
        .map(|(s, _)| &mut s.keys)
        .expect("a seated session");
    assert!(keys.switch_pending());
    assert!(keys.tick(back).is_none(), "the switch came at once");
    assert!(
        keys.tick(back.plus(SWITCH_DELAY)).is_some(),
        "the switch waited for the clock to catch up"
    );
}

/// `CALL-186`: the shrunk case of the seed in `proptest-regressions/call_tests.txt`. Four
/// sessions depart inside one switch delay, the last one by a removal. Each remaining sender
/// wraps four fresh epochs, and still seals under its oldest: the others open its chunks.
#[test]
fn a_burst_of_departures_keeps_each_sender_audible() {
    use Op::{Join, Leave, Remove, Speak};
    let mut world = World::new();
    for op in [
        Join(2),
        Join(0),
        Join(4),
        Join(3),
        Join(1),
        Leave(2),
        Join(2),
        Leave(4),
        Leave(3),
        Remove(2),
        Speak(0),
        Speak(1),
    ] {
        world.apply(op);
    }
}
