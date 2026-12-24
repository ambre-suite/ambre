//! The sender keys of the other participants, as a receiver holds them, and their
//! retirement (`CALL-022`, `CALL-135`, `CALL-157`).

use super::*;

/// The sender keys of the other participants of one call, as the receiver holds them.
///
/// It opens a chunk under the key its identifier names alone. So a chunk reaches the
/// decoder with the sender that sealed it, or not at all (`CALL-022`, `CALL-025`).
#[derive(Default)]
pub struct ReceiveKeys {
    senders: HashMap<Seq<SenderIndex>, Received>,
}

/// The most wrapped keys a receiver holds per sender (audit `W732`). That covers an older
/// epoch in its grace, the current one, and a switch on the way.
const KEYS_PER_SENDER: usize = 4;

/// What a receiver holds of one sender.
#[derive(Default)]
struct Received {
    /// The keys wrapped to the receiver, by generation, at most [`KEYS_PER_SENDER`].
    keys: BTreeMap<Seq<KeyGeneration>, SenderKey>,
    /// The keys ratcheted from a held key, each derived once. So the ratchets from one held
    /// key number at most [`MAX_RATCHETS`], whatever the chunks name (audit `W724`).
    chain: BTreeMap<Seq<KeyGeneration>, SenderKey>,
    /// The ratchets this receiver ran, which a test reads.
    #[cfg(test)]
    ratchets: usize,
    /// The openers of the key identifiers that opened a chunk, the newest ones.
    openers: BTreeMap<(Seq<KeyGeneration>, Track), ChunkOpener>,
    /// No chunk below this generation opens: its opener was dropped with its window, or a
    /// newer epoch retired its key.
    floor: Seq<KeyGeneration>,
    /// The closures ahead: every epoch below the key closes at the time. A fresh key sets one
    /// (`CALL-135`), and a removal sets one (`CALL-157`). Both the epochs and the times rise
    /// along the map, so an epoch closes at the earliest time that covers it.
    deadlines: BTreeMap<Seq<KeyGeneration>, Instant<PageLoad>>,
}

impl ReceiveKeys {
    /// Holds `key` as the key of `sender` at `generation`, at `now` on the monotonic clock of
    /// the receiver.
    ///
    /// A key no newer than a held key of its own epoch is dropped. Past four held keys of one
    /// sender, one key drops (audit `W732`). The newest key of the oldest epoch stays: the
    /// sender may still seal under it (`CALL-186`).
    ///
    /// A key of a fresh epoch sets the deadline of every older epoch of `sender`. They close
    /// once [`SWITCH_DELAY`] passed after `now`, whether a chunk of the fresh epoch opened or
    /// not (`CALL-135`). A key that arrives after the fresh one closes with them. Each
    /// fresh key sets its own deadline and moves no other. The sender may already seal under
    /// an epoch between the two (`CALL-188`).
    pub fn insert(
        &mut self,
        sender: Seq<SenderIndex>,
        generation: Seq<KeyGeneration>,
        key: SenderKey,
        now: Instant<PageLoad>,
    ) {
        let received = self.senders.entry(sender).or_default();
        received.retire_due(now);
        // An older epoch may still arrive after a fresh one (`CALL-135`), so only a step
        // back inside one epoch is dropped.
        let epoch = generation.epoch_start();
        if received
            .keys
            .range(epoch..)
            .take_while(|(held, _)| held.epoch_start() == epoch)
            .any(|(&held, _)| generation <= held)
        {
            return;
        }
        received.keys.insert(generation, key);
        // The remove ends the loop once no key is left to drop, so no broken bound spins it.
        while received.keys.len() > KEYS_PER_SENDER
            && let Some(dropped) = received.evictable()
            && received.keys.remove(&dropped).is_some()
        {}
        // A derived key stays only above a held key of its own epoch, the one it ratchets from.
        let keys = &received.keys;
        received.chain.retain(|&derived, _| {
            keys.range(..derived)
                .next_back()
                .is_some_and(|(&held, _)| held.epoch_start() == derived.epoch_start())
        });
        received.close_below(epoch, now.after(SWITCH_DELAY.to_fractional()));
    }

    /// Closes every epoch of `sender` up to the epoch of `generation` once `within` passed
    /// after `now` (`CALL-157`). The sender drew those keys before it departed a removed
    /// session, so the closure holds whether its fresh key arrives or not. A second close
    /// moves no earlier one: each epoch keeps its own time (`CALL-188`).
    pub fn close(
        &mut self,
        sender: Seq<SenderIndex>,
        generation: Seq<KeyGeneration>,
        within: TimeSpan<Ms>,
        now: Instant<PageLoad>,
    ) {
        let received = self.senders.entry(sender).or_default();
        received.retire_due(now);
        let at = now.after(within.to_fractional());
        // Past the last epoch, no epoch above it exists: the closure drops every key.
        let epoch = generation.next_epoch();
        match epoch {
            Some(epoch) => received.close_below(epoch, at),
            // A key identifier carries no epoch past the last one, so nothing the sender
            // seals later opens either. The receiver forgets it now, ahead of the delay.
            None => self.forget(sender),
        }
    }

    /// Drops every key of `sender`.
    pub fn forget(&mut self, sender: Seq<SenderIndex>) {
        self.senders.remove(&sender);
    }

    /// The generations held for `sender` and the ratchets run for it, which a test reads.
    #[cfg(test)]
    pub(super) fn held(&self, sender: Seq<SenderIndex>) -> (Vec<u64>, usize) {
        self.senders.get(&sender).map_or((Vec::new(), 0), |r| {
            (r.keys.keys().map(|g| g.get()).collect(), r.ratchets)
        })
    }

    /// The generations of the keys derived for `sender`, which a test reads.
    #[cfg(test)]
    pub(super) fn chained(&self, sender: Seq<SenderIndex>) -> Vec<u64> {
        self.senders
            .get(&sender)
            .map_or_else(Vec::new, |r| r.chain.keys().map(|g| g.get()).collect())
    }

    /// The closures ahead of `sender`, which a test reads.
    #[cfg(test)]
    pub(super) fn closures(&self, sender: Seq<SenderIndex>) -> Vec<(u64, f64)> {
        self.senders.get(&sender).map_or_else(Vec::new, |r| {
            let closures = r.deadlines.iter();
            closures.map(|(e, at)| (e.get(), at.get())).collect()
        })
    }

    /// Whether the receiver holds no key of any sender.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.senders.is_empty()
    }

    /// Opens an audio chunk under the key its identifier names, and names its sender.
    ///
    /// A key it does not hold comes from ratchets of the closest key below it in the same
    /// epoch. The receiver keeps that key only once a chunk opens under it.
    ///
    /// # Errors
    ///
    /// Each [`ChunkError`] of a receiver: the chunk is dropped (`CALL-024`, `CALL-025`,
    /// `CALL-026`).
    pub fn open_audio(
        &mut self,
        chunk: Payload<SealedChunk>,
        now: Instant<PageLoad>,
    ) -> Result<(Seq<SenderIndex>, Payload<ClearChunk>), ChunkError> {
        let header = ChunkHeader::read_audio(&chunk)?;
        self.open_as(header, chunk, Track::Audio, Layout::Audio, now)
    }

    /// Opens a VP8 chunk of a camera under the key its identifier names, and names its sender.
    /// Its clear prefix comes back unchanged before the plaintext.
    ///
    /// # Errors
    ///
    /// Each [`ChunkError`] of a receiver: the chunk is dropped. A prefix of another length than
    /// its keyframe bit names moves the header, and the parse or the tag fails (`CALL-098`).
    pub fn open_video(
        &mut self,
        chunk: Payload<SealedChunk>,
        now: Instant<PageLoad>,
    ) -> Result<(Seq<SenderIndex>, Payload<ClearChunk>), ChunkError> {
        let (prefix, header) = ChunkHeader::read_video(&chunk)?;
        self.open_as(header, chunk, Track::Camera, Layout::Video(prefix), now)
    }

    /// Opens a VP8 chunk of a screen under the key its identifier names, and names its sender.
    /// A chunk of the camera does not open here, nor a chunk of the screen at the camera door
    /// (`CALL-110`).
    ///
    /// # Errors
    ///
    /// Each [`ChunkError`] of a receiver: the chunk is dropped.
    pub fn open_screen(
        &mut self,
        chunk: Payload<SealedChunk>,
        now: Instant<PageLoad>,
    ) -> Result<(Seq<SenderIndex>, Payload<ClearChunk>), ChunkError> {
        let (prefix, header) = ChunkHeader::read_video(&chunk)?;
        self.open_as(header, chunk, Track::Screen, Layout::Video(prefix), now)
    }

    /// Opens `chunk`, whose header reads `header`, for the track `track` alone, at `now` on the
    /// monotonic clock of the receiver.
    fn open_as(
        &mut self,
        header: ChunkHeader,
        chunk: Payload<SealedChunk>,
        track: Track,
        layout: Layout,
        now: Instant<PageLoad>,
    ) -> Result<(Seq<SenderIndex>, Payload<ClearChunk>), ChunkError> {
        let kid = header.kid;
        if kid.track != track {
            return Err(ChunkError::TrackNotCarried);
        }
        let received = self
            .senders
            .get_mut(&kid.sender)
            .ok_or(ChunkError::UnknownKey)?;
        received.retire_due(now);
        if kid.generation < received.floor.epoch_start() {
            return Err(ChunkError::Retired);
        }
        if kid.generation < received.floor {
            return Err(ChunkError::Replayed);
        }
        let slot = (kid.generation, kid.track);
        if let Some(opener) = received.openers.get_mut(&slot) {
            return opener
                .open(header, chunk, layout)
                .map(|clear| (kid.sender, clear));
        }
        let key = received
            .key_at(kid.generation)
            .ok_or(ChunkError::UnknownKey)?;
        let mut opener = ChunkOpener {
            key: ChunkKey::derive(&key, kid).ok_or(ChunkError::Malformed)?,
            window: ReplayWindow::default(),
        };
        let clear = opener.open(header, chunk, layout)?;
        received.openers.insert(slot, opener);
        // A chunk opened under a fresh key: the sender sealed its last chunk under the older
        // ones. A removed participant still holds those, and a malicious SFU could forward a
        // chunk of hers under them (`CALL-125`).
        received.retire_below(kid.generation.epoch_start());
        if ambre_core::Count::<Openers>::of(received.openers.len()) > OPENERS_PER_SENDER
            && let Some(((oldest, _), _)) = received.openers.pop_first()
        {
            // The floor passes the generation dropped: a fresh opener of it would start an
            // empty window and open its chunks again. Its other tracks drop with it.
            let floor = received.floor.max(oldest.next());
            received.floor = floor;
            received
                .openers
                .retain(|&(generation, _), _| generation >= floor);
        }
        Ok((kid.sender, clear))
    }
}

impl Received {
    /// The held key to drop past [`KEYS_PER_SENDER`]: the oldest one but the newest key of the
    /// oldest epoch (`CALL-186`).
    ///
    /// The sender seals under its oldest epoch until its switch. Each leave inside the switch
    /// delay draws a fresh epoch and keeps the time of the first (`CALL-027`). So an epoch
    /// between the oldest and the newest never seals, and a burst of leaves only drops those.
    fn evictable(&self) -> Option<Seq<KeyGeneration>> {
        let epoch = self.keys.first_key_value()?.0.epoch_start();
        let sealing = self
            .keys
            .keys()
            .take_while(|held| held.epoch_start() == epoch)
            .last()
            .copied();
        self.keys
            .keys()
            .copied()
            .find(|&held| Some(held) != sealing)
    }

    /// Closes every epoch below `epoch`: its keys, its openers and their windows. A deadline
    /// that `epoch` covers is spent.
    fn retire_below(&mut self, epoch: Seq<KeyGeneration>) {
        self.floor = self.floor.max(epoch);
        self.keys.retain(|&generation, _| generation >= epoch);
        self.chain.retain(|&generation, _| generation >= epoch);
        self.openers
            .retain(|&(generation, _), _| generation >= epoch);
        self.deadlines.retain(|&above, _| above > epoch);
    }

    /// Closes the epochs a deadline names once `now` reached it (`CALL-135`, `CALL-157`).
    fn retire_due(&mut self, now: Instant<PageLoad>) {
        let due = self
            .deadlines
            .iter()
            .take_while(|&(_, &at)| at <= now)
            .last()
            .map(|(&epoch, _)| epoch);
        if let Some(epoch) = due {
            self.retire_below(epoch);
        }
    }

    /// Closes every epoch below `epoch` at `at`, beside the closures already set.
    ///
    /// A closure that another one covers goes: one of a newer epoch at an earlier time. Two
    /// closures with no held key between them become one, at the earlier time. So a sender has
    /// at most one closure more than its held keys. A merge only closes an epoch sooner.
    fn close_below(&mut self, epoch: Seq<KeyGeneration>, at: Instant<PageLoad>) {
        let covered = self.deadlines.range(epoch..).any(|(_, &held)| held <= at);
        if epoch <= self.floor || covered {
            return;
        }
        self.deadlines
            .retain(|&below, &mut held| below > epoch || held < at);
        self.deadlines.insert(epoch, at);
        let mut kept = BTreeMap::new();
        for (epoch, at) in std::mem::take(&mut self.deadlines) {
            let empty = kept
                .last_key_value()
                .filter(|&(&below, _)| self.keys.range(below..epoch).next().is_none())
                .map(|(&below, &earlier)| (below, earlier));
            if let Some((below, earlier)) = empty {
                kept.remove(&below);
                kept.insert(epoch, earlier);
            } else {
                kept.insert(epoch, at);
            }
        }
        self.deadlines = kept;
    }

    /// The key at `generation`: held, or ratcheted up from the closest held key below it
    /// in the same epoch, at most [`MAX_RATCHETS`] times.
    ///
    /// A generation past the reach is refused before any ratchet. The walk starts from the
    /// closest key derived before, and keeps each key it derives, so no ratchet runs twice
    /// (audit `W724`).
    fn key_at(&mut self, generation: Seq<KeyGeneration>) -> Option<SenderKey> {
        let (&held, held_key) = self.keys.range(..=generation).next_back()?;
        if generation.ratchets_since(held)? > MAX_RATCHETS {
            return None;
        }
        let (mut at, mut key) = match self.chain.range(held..=generation).next_back() {
            Some((&derived, derived_key)) if derived > held => (derived, derived_key.clone()),
            _ => (held, held_key.clone()),
        };
        // The reach bounds the walk above; the count bounds it again, so a
        // broken check still ends after `MAX_RATCHETS` ratchets.
        let reach = usize::try_from(MAX_RATCHETS.get()).ok()?;
        for _ in 0..reach {
            if at >= generation {
                break;
            }
            key = key.ratcheted();
            at = at.next();
            #[cfg(test)]
            {
                self.ratchets += 1;
            }
            self.chain.insert(at, key.clone());
        }
        (at == generation).then_some(key)
    }
}
