// ambre-sync/src/rekey.rs
// ============================================================================
// What this client sent, and what it owes, around a rotation
// (`ambre-spec-key-rotation.md section 3`, a departure in steps).
//
// The relay refuses every frame of a document that owes a rotation, before it
// reads the clock (`SRV-123`, `SRV-125`). So a refused clock is still free, and
// so is every clock after it. This client keeps each update it sent until the
// relay echoes it back. It seals the refused ones again at the same clocks,
// under the next key (`SYNC-129`). An edit made while the rotation is owed waits
// for the new key unsealed (`SYNC-128`).
//
// Two sessions of one user share one clock at the relay. So this log knows a
// delta by its signature, never by its clock. The other session's echo at the
// same clock confirms nothing here (`SYNC-148`). A delta refused for its
// clock leaves again, with every later one, at the next clocks (`SYNC-147`).
//
// Pure state, no IO: the caller seals, sends and spawns.
// ============================================================================

use std::collections::VecDeque;

use ambre_bus::Sending;
use ambre_core::index::{Axis, Len, Pos};
use ambre_core::{FixedBytes, KeyId};
use ambre_protocol::messages::{DeltaAuthor, Seq, Signature};

use crate::generation::ResendTicket;
use crate::pipeline::UpdateFrame;

/// Updates kept per document until the relay echoes them back. Past the cap a
/// later one waits its turn, unsealed (`SYNC-424`, `ambre-spec-budgets.md
/// section 6`).
pub(crate) const UNCONFIRMED_LIMIT: Len<Unconfirmed> = Len::new(1024);

/// The updates that leave at once of those that waited their turn. The relay
/// serves 60 frames a second to a connection, past a burst of 120
/// (`ambre-spec-budgets.md section 6`).
pub(crate) const QUEUE_BATCH: Len<Unconfirmed> = Len::new(32);

/// The updates sent and not yet echoed, oldest first: a place in the log.
#[derive(PartialEq, Eq)]
pub(crate) enum Unconfirmed {}

impl Axis for Unconfirmed {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Unconfirmed");
}

/// One update sent and not yet echoed back by the relay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SentFrame {
    pub clock: Seq<DeltaAuthor>,
    /// The key the frame was last sealed under.
    pub key_id: FixedBytes<KeyId>,
    /// The signature of its last seal. The relay's echo and refusal carry it.
    pub signature: FixedBytes<Signature>,
    /// The plaintext body, its session nonce ahead of the delta, kept to seal
    /// it again under another key.
    pub payload: UpdateFrame,
}

/// What a refusal asks of the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// A refusal of a frame already sealed again, or of one never sent.
    Stale,
    /// The rotation is owed under the current key: pay it, then resend.
    Settle,
    /// The rotation is owed and a payment is already running: wait for it.
    Wait,
    /// The current key is newer than the one refused: resend now.
    Resend,
}

/// Where the debt of one document stands: a rotation owed, then paid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Rotation {
    /// The document owes nothing.
    #[default]
    Settled,
    /// The document owes a rotation this client pays before it sends.
    Owed,
    /// A payment of the owed rotation is running.
    Paying,
}

ambre_core::define_flag! {
    /// Whether an answer of the relay turned what the page hears of the
    /// edits of a document.
    pub(crate) enum Change {
        /// It stands as it was.
        Same,
        /// It is another one, to tell (`BUS-070`).
        Turned,
    }
}

ambre_core::define_flag! {
    /// Whether the socket dropped since the relay last said what it holds.
    enum Link {
        /// The relay hears each delta sent.
        Up,
        /// What the relay took of the deltas sent is unknown, until its next
        /// replay tells it.
        Lost,
    }
}

ambre_core::define_flag! {
    /// Whether a timer runs for the next batch of the queue.
    enum Pace {
        /// None runs.
        Idle,
        /// One runs.
        Armed,
    }
}

/// The sent-frame log and the debt of one document.
#[derive(Debug, Default)]
pub(crate) struct Rekey {
    /// Updates sent and not yet echoed, in the order they left.
    sent: VecDeque<SentFrame>,
    /// The rotation the document owes, and whether its payment runs.
    rotation: Rotation,
    /// Lowest refused clock not yet sent again. Every frame from it on is free.
    refused_from: Option<Seq<DeltaAuthor>>,
    /// The edits that wait their turn, unsealed: the link is down, the relay
    /// fails, or the log is full (`SYNC-424`).
    queue: VecDeque<UpdateFrame>,
    /// Whether the relay heard the deltas of this log.
    link: Link,
    /// Whether the next batch of the queue has its timer.
    pace: Pace,
    /// Edits made while the rotation is owed, sealed once it lands.
    waiting: Vec<UpdateFrame>,
    /// Whether the edits leave. Once the relay refused a delta by name, no
    /// later one leaves until the document reopens (`SYNC-156`).
    sending: Sending,
    /// The delta the relay failed to sequence, waiting for its resend, and
    /// the ticket of the timer armed for it (`SYNC-159`).
    failed: Option<(FixedBytes<Signature>, Seq<ResendTicket>)>,
    /// Sequencing failures since the relay last echoed a delta of this log.
    failures: ambre_core::Count<ambre_core::Failures>,
    /// The key a revoke installed that the current key does not lead to.
    /// Every edit waits for it, and no payment starts meanwhile: the
    /// revoked member holds the current key (`SYNC-224`).
    awaited: Option<FixedBytes<KeyId>>,
    /// The highest clock of a delta the relay echoed back (`SYNC-361`). No
    /// refusal may set the clock at or below it.
    confirmed: Option<Seq<DeltaAuthor>>,
}

impl Rekey {
    /// Whether the relay takes no delta now: it failed one since its last
    /// echo, or the socket dropped.
    fn blocked(&self) -> bool {
        self.link == Link::Lost || self.failures > ambre_core::Count::<ambre_core::Failures>::ZERO
    }

    /// Whether an edit made now waits its turn (`SYNC-424`).
    pub(crate) fn must_wait(&self) -> bool {
        let full = self.sent.len() >= UNCONFIRMED_LIMIT.to_usize();
        full || self.blocked() || !self.queue.is_empty()
    }

    /// Holds an edit behind those that wait their turn.
    pub(crate) fn wait_turn(&mut self, payload: UpdateFrame) {
        self.queue.push_back(payload);
    }

    /// Puts deltas that left once ahead of every edit that waits.
    pub(crate) fn wait_first(&mut self, bodies: Vec<UpdateFrame>) {
        for body in bodies.into_iter().rev() {
            self.queue.push_front(body);
        }
    }

    /// The next deltas of the queue, in order, up to one batch.
    pub(crate) fn next_batch(&mut self) -> Vec<UpdateFrame> {
        let room = UNCONFIRMED_LIMIT.to_usize().saturating_sub(self.sent.len());
        let size = QUEUE_BATCH.to_usize().min(room).min(self.queue.len());
        self.queue.drain(..size).collect()
    }

    /// Whether the caller sends a batch of the queue now. One that no timer
    /// paces starts one.
    pub(crate) fn starts_queue(&mut self) -> bool {
        let starts = !self.queue.is_empty() && !self.blocked() && self.pace == Pace::Idle;
        if starts {
            self.pace = Pace::Armed;
        }
        starts
    }

    /// The timer of the queue fired.
    pub(crate) fn queue_due(&mut self) {
        self.pace = Pace::Idle;
    }

    /// The socket dropped. The deltas sent stay in the log until the relay
    /// tells which it took.
    pub(crate) fn link_lost(&mut self) {
        self.link = Link::Lost;
    }

    /// A replay told each delta the relay holds, so every one still in the log
    /// never reached it. They go ahead of the queue (`SYNC-424`). Returns the
    /// clock of the first, from which they leave again.
    pub(crate) fn link_back(&mut self) -> Option<Seq<DeltaAuthor>> {
        if std::mem::replace(&mut self.link, Link::Up) == Link::Up {
            return None;
        }
        self.failed = None;
        self.failures = ambre_core::Count::<ambre_core::Failures>::ZERO;
        self.refused_from = None;
        let first = self.sent.front()?.clock;
        let bodies = self.sent.drain(..).map(|frame| frame.payload).collect();
        self.wait_first(bodies);
        Some(first)
    }

    /// Records an update just sent.
    pub(crate) fn record_sent(&mut self, sent: SentFrame) {
        self.sent.push_back(sent);
    }

    /// The relay echoed our update signed `signature`: it and every delta
    /// that left before it landed. An echo of a delta not here, such as
    /// another session's at the same clock, confirms nothing (`SYNC-148`).
    ///
    /// Returns whether it ends a run of failures the page heard of.
    pub(crate) fn confirm(&mut self, signature: &FixedBytes<Signature>) -> Change {
        let Some((at, clock)) = self.position(signature) else {
            return Change::Same;
        };
        for landed in self.sent.drain(..=at.to_usize()) {
            landed.payload.wipe();
        }
        self.confirmed = self.confirmed.max(Some(clock));
        self.failures = ambre_core::Count::<ambre_core::Failures>::ZERO;
        if self.refused_from.is_some_and(|c| c <= clock) {
            self.refused_from = None;
        }
        self.answered()
    }

    /// The relay answers for the deltas of this document again, so a run of
    /// failures ends (`SYNC-159`). A refusal by name stands.
    pub(crate) fn answered(&mut self) -> Change {
        if self.sending == Sending::Retries {
            self.turn(Sending::Flows)
        } else {
            Change::Same
        }
    }

    /// The failures of the relay outlast a fault that heals by itself: the
    /// page hears that the edits wait (`SYNC-159`).
    pub(crate) fn retries(&mut self) -> Change {
        if self.sending == Sending::Flows {
            self.turn(Sending::Retries)
        } else {
            Change::Same
        }
    }

    fn turn(&mut self, sending: Sending) -> Change {
        if std::mem::replace(&mut self.sending, sending) == sending {
            Change::Same
        } else {
            Change::Turned
        }
    }

    /// Whether the relay may ask for the clock `expected` (`SYNC-361`, audit
    /// `W634`). A clock at or below one it echoed back would make this author
    /// sign two deltas at one clock.
    pub(crate) fn admits_clock(&self, expected: Seq<DeltaAuthor>) -> bool {
        self.confirmed.is_none_or(|confirmed| expected > confirmed)
    }

    /// The relay refused the delta signed `signature` for its clock. Returns
    /// its body and the body of every delta that left after it, in order, to
    /// seal again at the next clocks. The relay dropped those later deltas
    /// behind its fence (`SRV-169`, `SYNC-147`). A delta before it whose clock
    /// is `expected` or later never reached the relay either, and leaves too.
    /// `None` when no delta here carries that signature: a refusal of a delta
    /// already sent again.
    pub(crate) fn clock_refused(
        &mut self,
        signature: &FixedBytes<Signature>,
        expected: Seq<DeltaAuthor>,
    ) -> Option<Vec<UpdateFrame>> {
        self.position(signature)?;
        let first = self
            .sent
            .iter()
            .find(|frame| frame.clock >= expected || frame.signature == *signature)?
            .signature;
        self.take_from(&first).map(|(_, bodies)| bodies)
    }

    /// The relay failed to sequence the delta signed `signature` through a
    /// fault of its own (`SYNC-159`). It stays in the log, to leave again
    /// once the timer `ticket` fires. Returns the failures counted since the
    /// last echo, or `None` when no delta here carries that signature. `None`
    /// too for a delta behind one that waits already: it leaves again with it,
    /// and the wait must keep the first.
    pub(crate) fn failed(
        &mut self,
        signature: &FixedBytes<Signature>,
        ticket: Seq<ResendTicket>,
    ) -> Option<ambre_core::Count<ambre_core::Failures>> {
        let (at, _) = self.position(signature)?;
        let first = self.failed.and_then(|(first, _)| self.position(&first));
        if first.is_some_and(|(first, _)| first < at) {
            return None;
        }
        self.failed = Some((*signature, ticket));
        self.failures = self.failures.incremented();
        Some(self.failures)
    }

    /// The timer `ticket` fired. Returns the failed delta's signature and
    /// clock, with its body and every later body, to send again from that
    /// clock. `None` when a later failure or a refusal made the timer stale.
    pub(crate) fn resend_failed(
        &mut self,
        ticket: Seq<ResendTicket>,
    ) -> Option<(FixedBytes<Signature>, Seq<DeltaAuthor>, Vec<UpdateFrame>)> {
        let (signature, armed) = self.failed?;
        if armed != ticket {
            return None;
        }
        self.failed = None;
        let (clock, bodies) = self.take_from(&signature)?;
        Some((signature, clock, bodies))
    }

    /// Takes the delta signed `signature` and every later one out of the log.
    /// Returns its clock and their bodies, in order.
    fn take_from(
        &mut self,
        signature: &FixedBytes<Signature>,
    ) -> Option<(Seq<DeltaAuthor>, Vec<UpdateFrame>)> {
        let (at, from) = self.position(signature)?;
        if self.refused_from.is_some_and(|c| c >= from) {
            self.refused_from = None;
        }
        Some((
            from,
            self.sent
                .drain(at.to_usize()..)
                .map(|f| f.payload)
                .collect(),
        ))
    }

    /// The relay refused the delta signed `signature` before sequencing it
    /// (`SYNC-155`). It and every delta that left after it are dropped: those
    /// build on it, and the relay took no clock for it. Only the first refusal
    /// turns the state, so it alone is reported.
    pub(crate) fn delta_refused(&mut self, signature: &FixedBytes<Signature>) -> Change {
        if let Some((at, _)) = self.position(signature) {
            for dropped in self.sent.drain(at.to_usize()..) {
                dropped.payload.wipe();
            }
        }
        self.wipe_queue();
        self.refused_from = None;
        self.failed = None;
        self.turn(Sending::Stopped)
    }

    /// Drops the edits that wait their turn: nothing more leaves.
    fn wipe_queue(&mut self) {
        for dropped in self.queue.drain(..) {
            dropped.wipe();
        }
    }

    /// The relay refused the delta signed `signature` on the storage cap
    /// (`SYNC-338`). It and every later delta leave the log with their first
    /// clock, so they take fresh clocks from there once the cap has room.
    /// Nothing is wiped. `None` for a delta the log no longer holds.
    pub(crate) fn delta_capped(
        &mut self,
        signature: &FixedBytes<Signature>,
    ) -> Option<(Seq<DeltaAuthor>, Vec<UpdateFrame>)> {
        if self
            .failed
            .as_ref()
            .is_some_and(|(failed, _)| failed == signature)
        {
            self.failed = None;
            self.failures = ambre_core::Count::<ambre_core::Failures>::ZERO;
        }
        let (clock, mut bodies) = self.take_from(signature)?;
        bodies.extend(self.queue.drain(..));
        Some((clock, bodies))
    }

    /// The relay refused the delta signed `signature` for the lock of its
    /// segment (`SYNC-165`). It and every later delta leave the log, and
    /// their bodies return in order. Nothing is held: the lock refuses them
    /// all, and the caller moves what they wrote. `None` for a delta the log
    /// no longer holds, so a later refusal of the same batch returns nothing.
    pub(crate) fn delta_locked(
        &mut self,
        signature: &FixedBytes<Signature>,
    ) -> Option<Vec<UpdateFrame>> {
        let (_, mut bodies) = self.take_from(signature)?;
        bodies.extend(self.queue.drain(..));
        if self
            .failed
            .as_ref()
            .is_some_and(|(failed, _)| self.position(failed).is_none())
        {
            self.failed = None;
            self.failures = ambre_core::Count::<ambre_core::Failures>::ZERO;
        }
        Some(bodies)
    }

    /// The Sync worker dropped an edit it could not hold. No later delta may
    /// leave: it would build on an edit the relay never gets (`SYNC-234`).
    pub(crate) fn edit_lost(&mut self) -> Change {
        self.wipe_queue();
        self.turn(Sending::Stopped)
    }

    /// How the edits leave, as the page hears it (`BUS-070`).
    pub(crate) fn sending(&self) -> Sending {
        self.sending
    }

    /// Whether a delta was refused by name, so nothing more may leave.
    pub(crate) fn holds_refused(&self) -> bool {
        self.sending == Sending::Stopped
    }

    /// How many deltas wait for the relay's echo.
    #[cfg(test)]
    pub(crate) fn unconfirmed(&self) -> usize {
        self.sent.len()
    }

    /// The delta at `clock` was sealed again, under a new signature.
    pub(crate) fn resealed(&mut self, clock: Seq<DeltaAuthor>, signature: FixedBytes<Signature>) {
        if let Some(frame) = self.sent.iter_mut().find(|f| f.clock == clock) {
            frame.signature = signature;
        }
    }

    /// The index and the clock of the delta signed `signature`.
    fn position(
        &self,
        signature: &FixedBytes<Signature>,
    ) -> Option<(Pos<Unconfirmed>, Seq<DeltaAuthor>)> {
        self.sent
            .iter()
            .enumerate()
            .find(|(_, f)| f.signature == *signature)
            .map(|(at, f)| (Pos::from_usize(at), f.clock))
    }

    /// The relay refused the frame at `clock`, sealed under `key_id`, while
    /// `current` is the key this client now holds.
    pub(crate) fn refused(
        &mut self,
        key_id: FixedBytes<KeyId>,
        clock: Seq<DeltaAuthor>,
        current: FixedBytes<KeyId>,
    ) -> Refusal {
        let named = self
            .sent
            .iter()
            .any(|f| f.clock == clock && f.key_id == key_id);
        if !named {
            return Refusal::Stale;
        }
        self.refused_from = Some(self.refused_from.map_or(clock, |c| c.min(clock)));
        if key_id != current {
            return Refusal::Resend;
        }
        self.found_debt();
        self.begin_payment()
    }

    /// A members answer says the document owes a rotation (`SYNC-128`). The
    /// payment starts at the next edit, so a debt nobody writes after costs
    /// nothing.
    pub(crate) fn found_debt(&mut self) {
        if self.rotation == Rotation::Settled {
            self.rotation = Rotation::Owed;
        }
    }

    /// Whether an edit must wait for the rotation, or for the key a revoke
    /// installed.
    pub(crate) fn owes(&self) -> bool {
        self.rotation != Rotation::Settled || self.awaited.is_some()
    }

    /// A walk of the log holds a revoke that installed `key`, and the current
    /// key does not lead to it (`SYNC-224`). Edits wait until a key that
    /// leads to it is installed.
    pub(crate) fn await_key(&mut self, key: FixedBytes<KeyId>) {
        self.awaited = Some(key);
    }

    /// The key a revoke installed that every edit waits for (`SYNC-224`).
    pub(crate) fn awaited(&self) -> Option<FixedBytes<KeyId>> {
        self.awaited
    }

    /// Whether every frame sent was acknowledged, and no edit waits on a
    /// payment (`RESID-009`). A refused delta never settles: the relay lacks
    /// an edit this client holds.
    pub(crate) fn settled(&self) -> bool {
        self.sent.is_empty()
            && self.queue.is_empty()
            && self.waiting.is_empty()
            && self.rotation != Rotation::Paying
            && !self.holds_refused()
    }

    /// Holds an edit made while the rotation is owed. Returns whether the
    /// caller starts a payment.
    pub(crate) fn hold(&mut self, payload: UpdateFrame) -> bool {
        self.waiting.push(payload);
        self.begin_payment() == Refusal::Settle
    }

    /// Starts the payment of an owed debt now, without waiting for an edit.
    /// A space admin pays at once, so the channel keys sealed under the
    /// space key can follow it. Returns whether the caller starts it.
    pub(crate) fn pay_now(&mut self) -> bool {
        self.owes() && self.begin_payment() == Refusal::Settle
    }

    fn begin_payment(&mut self) -> Refusal {
        // A payment chains from the current key, which the revoked member
        // holds. The key the revoke installed comes from the relay instead
        // (`SYNC-224`).
        if self.rotation == Rotation::Paying || self.awaited.is_some() {
            return Refusal::Wait;
        }
        self.rotation = Rotation::Paying;
        Refusal::Settle
    }

    /// The payment failed. The debt stands, and the next edit tries again.
    pub(crate) fn payment_failed(&mut self) {
        if self.rotation == Rotation::Paying {
            self.rotation = Rotation::Owed;
        }
    }

    /// A key was installed: the debt is paid, by us or by someone else.
    /// Returns the refused frames to seal again under `current`, at their own
    /// clocks and in order, then the edits that waited.
    pub(crate) fn key_installed(
        &mut self,
        current: FixedBytes<KeyId>,
    ) -> (Vec<(Seq<DeltaAuthor>, UpdateFrame)>, Vec<UpdateFrame>) {
        self.rotation = Rotation::Settled;
        self.awaited = None;
        (
            self.take_refused(current),
            std::mem::take(&mut self.waiting),
        )
    }

    /// Every refused frame, marked as sealed under `current` from now on, so a
    /// late refusal of its earlier sealing reads as stale.
    pub(crate) fn take_refused(
        &mut self,
        current: FixedBytes<KeyId>,
    ) -> Vec<(Seq<DeltaAuthor>, UpdateFrame)> {
        let Some(from) = self.refused_from.take() else {
            return Vec::new();
        };
        self.sent
            .iter_mut()
            .filter(|f| f.clock >= from)
            .map(|f| {
                f.key_id = current;
                (f.clock, f.payload.clone())
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn sent_len(&self) -> usize {
        self.sent.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u8) -> FixedBytes<KeyId> {
        FixedBytes::from_array([n; 16])
    }

    fn sig(n: u8) -> FixedBytes<Signature> {
        FixedBytes::from_array([n; 64])
    }

    /// A frame of one byte, which no seal reads here.
    fn body(n: u8) -> UpdateFrame {
        UpdateFrame::from_bytes(vec![n])
    }

    fn frame(clock: u64, signature: u8) -> SentFrame {
        SentFrame {
            clock: Seq::<DeltaAuthor>::new(clock),
            key_id: key(1),
            signature: sig(signature),
            payload: body(clock as u8),
        }
    }

    /// A log with clocks 1 to 3 sent under key 1, each signed with its clock.
    fn three_sent() -> Rekey {
        let mut r = Rekey::default();
        for c in 1..=3 {
            r.record_sent(frame(c, c as u8));
        }
        r
    }

    /// `SYNC-361`, audit `W634`: once the relay echoed clock 2, a clock
    /// refusal may ask for clock 3 or later alone. Before any echo, any clock
    /// passes.
    #[test]
    fn a_clock_at_or_below_an_echoed_one_is_refused() {
        let mut r = three_sent();
        assert!(r.admits_clock(Seq::<DeltaAuthor>::new(1)), "no echo yet");
        r.confirm(&sig(2));
        assert!(!r.admits_clock(Seq::<DeltaAuthor>::new(1)));
        assert!(!r.admits_clock(Seq::<DeltaAuthor>::new(2)));
        assert!(r.admits_clock(Seq::<DeltaAuthor>::new(3)));
        // An echo of an older frame lowers nothing.
        r.confirm(&sig(1));
        assert!(!r.admits_clock(Seq::<DeltaAuthor>::new(2)));
    }

    /// `SYNC-129`: a frame sealed again answers to its new signature alone,
    /// and no other frame changes.
    #[test]
    fn a_frame_sealed_again_is_echoed_under_its_new_signature() {
        let mut r = three_sent();
        r.resealed(Seq::<DeltaAuthor>::new(2), sig(22));
        r.confirm(&sig(2));
        assert_eq!(r.unconfirmed(), 3, "the old signature confirmed a frame");
        r.confirm(&sig(22));
        assert_eq!(r.unconfirmed(), 1, "clock 3 still waits");
        r.confirm(&sig(3));
        assert_eq!(r.unconfirmed(), 0);
    }

    /// `SYNC-129`: a key refusal is resent once the key lands, unless the
    /// frame left the log first. An echo of an earlier frame keeps the
    /// refusal. A clock refusal at or below it takes the refusal, so a frame
    /// sealed again at that clock never leaves twice.
    #[test]
    fn a_key_refusal_resends_only_the_frames_still_refused() {
        let mut echoed = three_sent();
        echoed.refused(key(1), Seq::<DeltaAuthor>::new(3), key(1));
        echoed.confirm(&sig(2));
        let (resend, _) = echoed.key_installed(key(2));
        assert_eq!(resend, vec![(Seq::<DeltaAuthor>::new(3), body(3))]);

        let mut fenced = three_sent();
        fenced.refused(key(1), Seq::<DeltaAuthor>::new(3), key(1));
        assert_eq!(
            fenced.clock_refused(&sig(2), Seq::<DeltaAuthor>::new(2)),
            Some(vec![body(2), body(3)])
        );
        fenced.record_sent(frame(2, 12));
        fenced.record_sent(frame(3, 13));
        let (resend, _) = fenced.key_installed(key(2));
        assert!(resend.is_empty(), "a frame sealed again left twice");
    }

    /// A refusal under the current key pays the debt once and holds the edits
    /// made meanwhile. The refused frames are resent first, at their own clocks
    /// (`SYNC-128`, `SYNC-129`).
    #[test]
    fn a_refusal_under_the_current_key_pays_once_then_resends_at_the_same_clocks() {
        let mut r = three_sent();
        r.confirm(&sig(1));
        assert_eq!(
            r.refused(key(1), Seq::<DeltaAuthor>::new(2), key(1)),
            Refusal::Settle
        );
        assert_eq!(
            r.refused(key(1), Seq::<DeltaAuthor>::new(3), key(1)),
            Refusal::Wait
        );
        assert!(r.owes());
        assert!(!r.hold(body(9)), "a payment already runs");

        let (resend, waiting) = r.key_installed(key(2));
        assert_eq!(
            resend,
            vec![
                (Seq::<DeltaAuthor>::new(2), body(2)),
                (Seq::<DeltaAuthor>::new(3), body(3))
            ]
        );
        assert_eq!(waiting, vec![body(9)]);
        assert!(!r.owes());
        // A late copy of a refusal names the key the frame no longer carries.
        assert_eq!(
            r.refused(key(1), Seq::<DeltaAuthor>::new(3), key(2)),
            Refusal::Stale
        );
    }

    /// `SYNC-159`: the storage cap refuses delta 3 while delta 1 waits for its
    /// resend. Delta 1 stays in the log, so its timer still sends it again. A cap
    /// that refuses the waiting delta itself takes it out, and its timer is stale.
    #[test]
    fn a_capped_delta_leaves_the_resend_of_an_earlier_one_armed() {
        let mut r = three_sent();
        r.failed(&sig(1), Seq::nth(1));
        assert_eq!(
            r.delta_capped(&sig(3)),
            Some((Seq::<DeltaAuthor>::new(3), vec![body(3)]))
        );
        assert_eq!(
            r.resend_failed(Seq::nth(1)),
            Some((sig(1), Seq::<DeltaAuthor>::new(1), vec![body(1), body(2)]))
        );

        let mut r = three_sent();
        r.failed(&sig(2), Seq::nth(1));
        assert!(r.delta_capped(&sig(2)).is_some());
        assert_eq!(r.resend_failed(Seq::nth(1)), None);
    }

    /// A refusal of a key older than the current one resends at once: someone
    /// else already paid (`SYNC-129`).
    #[test]
    fn a_refusal_of_an_older_key_resends_without_paying() {
        let mut r = three_sent();
        assert_eq!(
            r.refused(key(1), Seq::<DeltaAuthor>::new(2), key(2)),
            Refusal::Resend
        );
        assert!(!r.owes());
        assert_eq!(
            r.take_refused(key(2)),
            vec![
                (Seq::<DeltaAuthor>::new(2), body(2)),
                (Seq::<DeltaAuthor>::new(3), body(3))
            ]
        );
        assert_eq!(r.take_refused(key(2)), Vec::new(), "sent again once");
    }

    /// A debt found in a members answer holds the next edit and starts one
    /// payment. A failed payment lets the following edit try again (`SYNC-128`).
    #[test]
    fn a_debt_found_holds_the_next_edit_until_the_key_lands() {
        let mut r = Rekey::default();
        r.found_debt();
        assert!(r.hold(body(1)));
        r.payment_failed();
        assert!(r.hold(body(2)), "the next edit tries again");
        let (resend, waiting) = r.key_installed(key(2));
        assert!(resend.is_empty());
        assert_eq!(waiting, vec![body(1), body(2)]);
    }

    /// A debt paid at once starts one payment, and none without a debt.
    #[test]
    fn a_debt_paid_now_starts_one_payment() {
        let mut r = Rekey::default();
        assert!(!r.pay_now(), "nothing is owed");
        r.found_debt();
        assert!(r.pay_now());
        assert!(!r.pay_now(), "the payment is running");
        assert!(!r.hold(body(1)), "an edit waits for it");
    }

    /// `SYNC-424`: the echo of an update clears it and every earlier one. At its
    /// cap the log takes no more, and the next edit waits for an echo.
    #[test]
    fn the_sent_log_is_cleared_by_the_echo_and_bounded() {
        let mut r = three_sent();
        r.confirm(&sig(2));
        assert_eq!(r.sent_len(), 1);
        assert_eq!(
            r.refused(key(1), Seq::<DeltaAuthor>::new(1), key(1)),
            Refusal::Stale
        );
        let mut big = Rekey::default();
        for clock in 0..u64::from(UNCONFIRMED_LIMIT.get()) {
            assert!(!big.must_wait(), "the log has room at {clock}");
            big.record_sent(frame(clock, 0));
        }
        assert!(big.must_wait(), "a full log takes no more");
        big.wait_turn(body(1));
        assert!(big.next_batch().is_empty());
        big.confirm(&sig(0));
        assert_eq!(big.next_batch(), vec![body(1)]);
    }

    /// `SYNC-148`: the echo of another session's delta, at a clock this log
    /// holds and under the same key, confirms nothing. Only the signature of
    /// a delta sent here does.
    #[test]
    fn an_echo_at_the_same_clock_from_another_session_confirms_nothing() {
        let mut r = three_sent();
        r.confirm(&sig(99));
        assert_eq!(r.sent_len(), 3, "a foreign signature takes nothing");
        r.confirm(&sig(3));
        assert_eq!(r.sent_len(), 0);
    }

    /// `SYNC-147`: a delta refused for its clock comes back with every delta
    /// that left after it, in order. A second refusal of one of them, sent
    /// before the relay read the answer, is stale.
    #[test]
    fn a_clock_refusal_returns_the_delta_and_every_later_one() {
        let mut r = three_sent();
        assert_eq!(
            r.clock_refused(&sig(2), Seq::<DeltaAuthor>::new(5)),
            Some(vec![body(2), body(3)])
        );
        assert_eq!(r.sent_len(), 1, "the delta before it stays unconfirmed");
        assert_eq!(
            r.clock_refused(&sig(3), Seq::<DeltaAuthor>::new(5)),
            None,
            "already taken back"
        );
    }
}
