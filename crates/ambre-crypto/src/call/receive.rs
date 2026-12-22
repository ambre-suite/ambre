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
    /// The retirement a fresh key set: the epochs below `epoch` close at `at`, whether a chunk
    /// of the fresh epoch arrives or not (`CALL-135`).
    deadline: Option<Retirement>,
    /// The retirement a removal set: the epochs below `epoch` close at `at`, whether a fresh
    /// key of the sender arrives or not (`CALL-157`).
    removal: Option<Retirement>,
}

/// The epochs of one sender that close at one time on the receiver's monotonic clock.
#[derive(Clone, Copy)]
struct Retirement {
    /// Every epoch below this generation closes.
    epoch: Seq<KeyGeneration>,
    /// The time the epochs close: the arrival of the first fresh key, plus [`SWITCH_DELAY`].
    at: Instant<PageLoad>,
}

impl ReceiveKeys {
    /// Holds `key` as the key of `sender` at `generation`, at `now` on the monotonic clock of
    /// the receiver.
    ///
    /// A key no newer than a held key of its own epoch is dropped. Past four held keys of one
    /// sender, one key drops (audit `W732`). The newest key of the oldest epoch stays: the
    /// sender may still seal under it (`CALL-186`).
    ///
    /// A key of an epoch above another held key of `sender` sets a deadline. Once
    /// [`SWITCH_DELAY`] passed after `now`, every older epoch of `sender` closes, whether a
    /// chunk of the fresh epoch opened or not (`CALL-135`). A second fresh key inside the delay
    /// keeps the time of the first, as the sender does (`CALL-027`).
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
        received.schedule(now);
    }

    /// Closes every epoch of `sender` up to the epoch of `generation` once `within` passed
    /// after `now` (`CALL-157`). The sender drew those keys before it departed a removed
    /// session, so the closure holds whether its fresh key arrives or not. A second close
    /// inside the delay keeps the earlier time, and moves to the newer epoch.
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
        let closure = match (received.removal, epoch) {
            (Some(held), Some(epoch)) => Some(Retirement {
                epoch: held.epoch.max(epoch),
                at: if held.at < at { held.at } else { at },
            }),
            (None, Some(epoch)) => Some(Retirement { epoch, at }),
            (_, None) => None,
        };
        match closure {
            Some(closure) => received.removal = Some(closure),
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
        let epoch = kid.generation.epoch_start();
        if epoch > received.floor {
            // A chunk opened under a fresh key: the sender sealed its last chunk under the
            // older ones. A removed participant still holds those, and a malicious SFU could
            // forward a chunk of hers under them (`CALL-125`).
            received.retire_below(epoch);
        }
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
        if self.deadline.is_some_and(|d| d.epoch <= epoch) {
            self.deadline = None;
        }
        if self.removal.is_some_and(|d| d.epoch <= epoch) {
            self.removal = None;
        }
    }

    /// Closes the epochs a deadline names once `now` reached it (`CALL-135`, `CALL-157`).
    fn retire_due(&mut self, now: Instant<PageLoad>) {
        for due in [self.deadline, self.removal].into_iter().flatten() {
            if now >= due.at {
                self.retire_below(due.epoch);
            }
        }
    }

    /// Sets the deadline of the older epochs once a held key opens an epoch above another held
    /// key. A deadline already set keeps its time and moves to the newest epoch.
    fn schedule(&mut self, now: Instant<PageLoad>) {
        let (Some((&oldest, _)), Some((&newest, _))) =
            (self.keys.first_key_value(), self.keys.last_key_value())
        else {
            return;
        };
        let epoch = newest.epoch_start();
        if oldest >= epoch {
            return;
        }
        let at = self
            .deadline
            .map_or_else(|| now.after(SWITCH_DELAY.to_fractional()), |d| d.at);
        self.deadline = Some(Retirement { epoch, at });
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
