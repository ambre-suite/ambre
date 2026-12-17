//! What the forwarding core does: the joins, the datagrams and the ticks it reads, the layer
//! choice, and the transmits it answers.

use super::*;

impl Sfu {
    /// An SFU with no participant, that receives media on `local`.
    pub fn new(local: SocketAddr) -> Self {
        Self {
            local,
            issuer: Issuer::default(),
            members: Vec::new(),
            signals: VecDeque::new(),
            propagated: VecDeque::new(),
            next_choice: None,
            routes: HashMap::new(),
            ufrags: HashMap::new(),
            workers: WORKERS,
            keyframes_asked: Vec::new(),
        }
    }

    /// An SFU that runs every connection on the thread of its poll. str0m draws its random
    /// numbers from a generator per thread, and the simulation seeds the one of its thread.
    #[cfg(test)]
    pub fn serial(local: SocketAddr) -> Self {
        Self {
            workers: Count::new(1),
            ..Self::new(local)
        }
    }

    /// Admits the browser that sent `offer` into `room`, and answers it.
    ///
    /// The joiner receives every track the room carries already (`CALL-034`). The SFU offers
    /// them once the joiner has the answer.
    ///
    /// # Errors
    ///
    /// [`JoinError`] when str0m refuses the offer or the local address.
    pub fn join(
        &mut self,
        now: Instant,
        room: Validated<Room>,
        sender: Seq<SenderIndex>,
        offer: SdpOffer,
    ) -> Result<(Seq<Participant>, SdpAnswer), JoinError> {
        let mut rtc = participant_config().set_rtp_mode(true).build(now);
        // The congestion control of the SFU drives the pacer and the padding of the connection,
        // never str0m's estimate.
        rtc.bwe().set_estimate(Some(INITIAL_ESTIMATE));
        let host = Candidate::host(self.local, "udp").map_err(JoinError::Candidate)?;
        rtc.add_local_candidate(host);
        let answer = rtc
            .sdp_api()
            .accept_offer(without_candidates(&offer).map_err(JoinError::Offer)?)
            .map_err(JoinError::Offer)?;
        let wants_slots = self
            .members
            .iter()
            .any(|m| m.room == room && !m.tracks_in.is_empty());
        let id = self.issuer.issue();
        // str0m draws the fragment at the build. An offer that restarts ICE draws another one,
        // and [`Sfu::accept_offer`] moves the index to it.
        let ufrag = Validated::<Ufrag>::parse(rtc.direct_api().local_ice_credentials().ufrag).ok();
        if let Some(ufrag) = &ufrag {
            self.ufrags.insert(ufrag.clone(), id);
        }
        self.members.push(Member {
            id,
            room,
            sender,
            rtc,
            sources: VecDeque::new(),
            pending: None,
            tracks_in: Vec::new(),
            slots: Vec::new(),
            wants_slots,
            wake: now,
            now,
            congestion: Congestion::new(INITIAL_ESTIMATE),
            spoke: None,
            shared: None,
            share_waits: None,
            choice: VideoChoice::default(),
            new_layer: false,
            rechoose: false,
            touched: true,
            inbox: Vec::new(),
            due: None,
            outbox: VecDeque::new(),
            events: VecDeque::new(),
            offer: None,
        });
        Ok((id, answer))
    }

    /// Applies the answer of participant `id` to the last offer the SFU sent it.
    ///
    /// The layer choice then fills the slots the answer opens. It asks the sender of each video
    /// for a keyframe, so that the receiver decodes from its first picture.
    pub fn accept_answer(&mut self, id: Seq<Participant>, answer: SdpAnswer) {
        let Some(member) = self.members.iter_mut().find(|m| m.id == id) else {
            return;
        };
        let Some(pending) = member.pending.take() else {
            return;
        };
        member.touched = true;
        if member.rtc.sdp_api().accept_answer(pending, answer).is_err() {
            member.rtc.disconnect();
            return;
        }
        for slot in &mut member.slots {
            if let OutState::Negotiating(mid) = slot.state {
                slot.state = OutState::Open(mid);
            }
        }
        // The slots fill at the next poll, not 100 ms later.
        self.next_choice = None;
    }

    /// Starts a share of participant `id`, whose page marks it when its screen sender takes a
    /// track. The screen of the room moves to the share that started last, at once
    /// (`CALL-106`). A start that comes before the screen section of the participant holds
    /// until the section opens.
    ///
    /// The participant whose share held the screen of the room until now hears that it lost it
    /// (`CALL-107`). The SFU alone knows the order of the starts, so no chunk in flight and no
    /// silence of a slot stands in for it.
    ///
    /// A mark whose screen track has carried no packet takes nothing yet. It waits for the
    /// first packet of that track, then takes the screen at the time of the mark (`CALL-176`).
    /// A mark alone ends no other presentation.
    pub fn share_started(&mut self, now: Instant, id: Seq<Participant>) {
        let Some(member) = self.members.iter_mut().find(|m| m.id == id) else {
            return;
        };
        if screen_carries(member) {
            self.take_screen(now, id);
        } else {
            member.share_waits = Some(now);
        }
    }

    /// Hands the screen of the room to each waiting share whose track now carries a packet, at
    /// the time its page marked it (`CALL-176`).
    fn settle_shares(&mut self) {
        let ready: Vec<(Instant, Seq<Participant>)> = self
            .members
            .iter_mut()
            .filter(|m| screen_carries(m))
            .filter_map(|m| m.share_waits.take().map(|at| (at, m.id)))
            .collect();
        for (started, id) in ready {
            self.take_screen(started, id);
        }
    }

    /// The screen of the room moves to the share of participant `id`, started at `now`. The
    /// share that held it hears that it lost it (`CALL-106`, `CALL-107`).
    fn take_screen(&mut self, now: Instant, id: Seq<Participant>) {
        let Some(room) = self
            .members
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.room.clone())
        else {
            return;
        };
        let former = self
            .members
            .iter()
            .filter(|m| m.room == room && m.id != id)
            .filter_map(|m| m.shared.map(|at| (at, m.id)))
            .max()
            .map(|(_, former)| former);
        if let Some(member) = self.members.iter_mut().find(|m| m.id == id) {
            member.shared = Some(now);
            member.rechoose = true;
        }
        if let Some(former) = former {
            // The former share stops on its page: it never takes the screen back once a later
            // share stops.
            if let Some(member) = self.members.iter_mut().find(|m| m.id == former) {
                member.shared = None;
            }
            self.signals.push_back((former, Signal::TakenOver));
        }
    }

    /// Stops the share of participant `id`, whose page marks it when its screen sender gives
    /// its track up. Nothing of the stop reaches the SFU but that mark.
    ///
    /// When that share held the screen of the room, each other participant of the room hears
    /// that the screen ended. A receiver cannot read it from its screen slot: the slot keeps
    /// its last picture, and a still screen sends nothing for seconds too.
    pub fn share_stopped(&mut self, id: Seq<Participant>) {
        let Some(member) = self.members.iter_mut().find(|m| m.id == id) else {
            return;
        };
        member.share_waits = None;
        if member.shared.take().is_none() {
            return;
        }
        member.rechoose = true;
        let room = member.room.clone();
        if self
            .members
            .iter()
            .any(|m| m.room == room && m.shared.is_some())
        {
            return;
        }
        for other in self
            .members
            .iter_mut()
            .filter(|m| m.room == room && m.id != id)
        {
            other.rechoose = true;
            self.signals.push_back((other.id, Signal::ScreenEnded));
        }
    }

    /// Takes the choice of videos of receiver `id`, which replaces its choice before
    /// (`CALL-126`). The layer choice runs again at the next poll, and asks a keyframe of each
    /// sender the choice brings in (`CALL-129`).
    pub fn choose_videos(&mut self, id: Seq<Participant>, choice: VideoChoice) {
        if let Some(member) = self.members.iter_mut().find(|m| m.id == id) {
            member.choice = choice;
            member.rechoose = true;
        }
    }

    /// Answers a later offer of participant `id`, which adds its screen section at its first
    /// share (`CALL-112`). An offer that crosses an unanswered offer of the SFU gets no answer
    /// (`CALL-114`). The page rolls its offer back, answers the SFU, then offers again.
    ///
    /// An offer that restarts ICE, under a fresh TURN credential, gives the connection a fresh
    /// local fragment. The index of fragments follows it, so a check from the new allocation
    /// finds the connection (`CALL-155`). The old fragment names nothing from then on.
    pub fn accept_offer(&mut self, id: Seq<Participant>, offer: SdpOffer) -> Option<SdpAnswer> {
        let member = self.members.iter_mut().find(|m| m.id == id)?;
        if member.pending.is_some() {
            return None;
        }
        let offer = without_candidates(&offer).ok()?;
        let answer = member.rtc.sdp_api().accept_offer(offer).ok()?;
        member.touched = true;
        let fresh =
            Validated::<Ufrag>::parse(member.rtc.direct_api().local_ice_credentials().ufrag).ok();
        if let Some(fresh) = fresh
            && self.ufrags.get(&fresh) != Some(&id)
        {
            self.ufrags.retain(|_, owner| *owner != id);
            self.ufrags.insert(fresh, id);
        }
        Some(answer)
    }

    /// Ends the session of participant `id`.
    pub fn leave(&mut self, id: Seq<Participant>) {
        // A sharer who leaves stops its share: the others drop its last picture.
        self.share_stopped(id);
        if let Some(member) = self.members.iter_mut().find(|m| m.id == id) {
            member.rtc.disconnect();
        }
    }

    /// Hands a datagram from `source` to the participant whose connection accepts it, and
    /// drops it when none does. The connection reads it at the next poll.
    ///
    /// A known source names its participant. A new source reaches a participant by a STUN
    /// check alone, through the username fragment the check names, in one lookup. Any other
    /// datagram of a new source is dropped before any connection reads it (audit `N41`).
    pub fn receive(&mut self, now: Instant, source: SocketAddr, contents: Payload<Datagram>) {
        let Ok(datagram) = DatagramRecv::try_from(contents.as_bytes()) else {
            return;
        };
        let input = Input::Receive(
            now,
            Receive {
                proto: Protocol::Udp,
                source,
                destination: self.local,
                contents: datagram,
            },
        );
        let known = self.routes.get(&source).copied();
        let accepting = |id: Seq<Participant>| {
            self.members
                .iter()
                .position(|m| m.id == id)
                .filter(|i| self.members.get(*i).is_some_and(|m| m.rtc.accepts(&input)))
        };
        let index = known.and_then(accepting).or_else(|| {
            let named = named_ufrag(&contents).and_then(|u| self.ufrags.get(&u).copied())?;
            Some(named)
                .filter(|id| known != Some(*id))
                .and_then(accepting)
        });
        let Some(member) = index.and_then(|i| self.members.get_mut(i)) else {
            return;
        };
        if known != Some(member.id) {
            self.routes.insert(source, member.id);
            member.sources.retain(|s| *s != source);
            member.sources.push_back(source);
            while Count::<Routes>::of(member.sources.len()) > ROUTES_PER_PARTICIPANT {
                let Some(oldest) = member.sources.pop_front() else {
                    break;
                };
                if self.routes.get(&oldest) == Some(&member.id) {
                    self.routes.remove(&oldest);
                }
            }
        }
        member.inbox.push((now, source, contents));
    }

    /// How many source addresses route to participant `id`.
    #[cfg(test)]
    pub(crate) fn routes_of(&self, id: Seq<Participant>) -> Count<Routes> {
        Count::of(self.routes.values().filter(|r| **r == id).count())
    }

    /// Moves the clock of every connection whose timer is due to `now`, at the next poll.
    pub fn tick(&mut self, now: Instant) {
        for member in self.members.iter_mut().filter(|m| m.wake <= now) {
            member.due = Some(now);
        }
    }

    /// Forwards what the inputs so far ask, sends every datagram through `send`, and answers
    /// when the earliest connection must be woken.
    pub fn poll(&mut self, now: Instant, mut send: impl FnMut(Transmit)) -> Instant {
        if self.members.iter().any(|m| !m.rtc.is_alive()) {
            self.members.retain(|m| m.rtc.is_alive());
            let live: Vec<Seq<Participant>> = self.members.iter().map(|m| m.id).collect();
            let gone = |f: &Option<Feed>| f.is_some_and(|f| !live.contains(&f.source));
            for slot in self.members.iter_mut().flat_map(|m| m.slots.iter_mut()) {
                if gone(&slot.current) {
                    slot.current = None;
                }
                if gone(&slot.target) {
                    slot.target = None;
                }
            }
            self.routes.retain(|_, id| live.contains(id));
            self.ufrags.retain(|_, id| live.contains(id));
        }
        self.work();
        self.settle_shares();
        // A new layer is chosen at once, so the first packets of a track reach the receivers.
        // Every flag is cleared, so the count reads them all where `any` would stop early.
        let fresh = self
            .members
            .iter_mut()
            .map(|m| std::mem::take(&mut m.new_layer) | std::mem::take(&mut m.rechoose))
            .filter(|seen| *seen)
            .count()
            > 0;
        if fresh || self.next_choice.is_none_or(|at| now >= at) {
            self.next_choice = Some(now + CHOICE_PERIOD);
            self.choose_layers(now);
        }
        while !self.propagated.is_empty() {
            while let Some(p) = self.propagated.pop_front() {
                self.propagate(p, now);
            }
            self.work();
        }
        for member in &mut self.members {
            member.outbox.drain(..).for_each(&mut send);
        }
        let soonest = self.members.iter().map(|m| m.wake).min();
        let idle = now + std::time::Duration::from_millis(100);
        soonest.map_or(idle, |at| at.min(idle))
    }

    /// Runs every connection that has work: its datagrams, its timer, what the SFU wrote to
    /// it. The connections share nothing, so they run on several threads, and what they ask
    /// of each other is gathered after.
    fn work(&mut self) {
        let local = self.local;
        let busy: Vec<&mut Member> = self.members.iter_mut().filter(|m| m.has_work()).collect();
        let threads = Count::<Threads>::of(
            std::thread::available_parallelism().map_or(1, std::num::NonZero::get),
        )
        .min(self.workers);
        if Count::<Connections>::of(busy.len()) < PARALLEL_FROM || threads < Count::new(2) {
            busy.into_iter().for_each(|m| m.work(local));
        } else {
            let per = busy
                .len()
                .div_ceil(usize::try_from(threads.get()).unwrap_or(usize::MAX));
            let mut busy = busy;
            std::thread::scope(|scope| {
                while !busy.is_empty() {
                    let rest = busy.split_off(per.min(busy.len()));
                    let chunk = std::mem::replace(&mut busy, rest);
                    scope.spawn(move || chunk.into_iter().for_each(|m| m.work(local)));
                }
            });
        }
        for member in &mut self.members {
            self.propagated.append(&mut member.events);
            if let Some(offer) = member.offer.take() {
                self.signals.push_back((member.id, Signal::Offer(offer)));
            }
        }
    }

    #[cfg(test)]
    pub fn estimate_of(&self, id: Seq<Participant>) -> Option<Bitrate> {
        self.members
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.congestion.target())
    }

    /// The next session description to send, and the participant it goes to.
    pub fn poll_signal(&mut self) -> Option<(Seq<Participant>, Signal)> {
        self.signals.pop_front()
    }

    /// Chooses again what each slot of each receiver carries: the most recent speakers. The
    /// target of the congestion control of the receiver sets the layer of each video
    /// (`CALL-038`, `CALL-041`, `CALL-047`).
    fn choose_layers(&mut self, now: Instant) {
        // Each track of the call, with its sender's room and last speech.
        let tracks: Vec<Track> = self
            .members
            .iter()
            .flat_map(|m| {
                m.tracks_in.iter().map(|t| Track {
                    source: m.id,
                    sender: m.sender,
                    room: m.room.clone(),
                    spoke: m.spoke,
                    mid: t.mid,
                    role: t.role,
                    started: m.shared.filter(|_| t.role == Role::Screen),
                    offered: t.offered(now),
                })
            })
            .collect();
        let mut asks = Vec::new();
        for member in &mut self.members {
            if member.slots.is_empty() {
                continue;
            }
            // The tracks of the others of the room, the most recent speaker first. A sender who
            // never spoke comes after every speaker, in the order of the joins.
            let mut ranked: Vec<&Track> = tracks
                .iter()
                .filter(|t| t.source != member.id && t.room == member.room)
                .collect();
            ranked.sort_by_key(|t| (std::cmp::Reverse(t.spoke), t.source));
            // The screen of the room: the share that started last, at its one encoding, whoever
            // speaks and whatever the estimate (`CALL-105`, `CALL-106`). Its sharer gets none
            // (`CALL-111`).
            let presenter = tracks
                .iter()
                .filter(|t| t.role == Role::Screen && t.room == member.room)
                .filter_map(|t| t.started.map(|at| (at, t)))
                .max_by_key(|(at, t)| (*at, std::cmp::Reverse(t.source)))
                .map(|(_, t)| t);
            let shown = presenter.filter(|t| t.source != member.id).and_then(|t| {
                t.offered.first().map(|o| {
                    (
                        Feed {
                            source: t.source,
                            mid: t.mid,
                            layer: o.layer,
                        },
                        o.rate,
                    )
                })
            });
            let screen: Vec<Feed> = shown.iter().map(|(feed, _)| *feed).collect();
            let screen_rate = shown.map_or(Bitrate::bps(0), |(_, rate)| rate);
            let audio: Vec<Feed> = ranked
                .iter()
                .filter(|t| t.role == Role::Audio)
                .take(usize::try_from(AUDIO_SLOTS.get()).unwrap_or(usize::MAX))
                .map(|t| Feed {
                    source: t.source,
                    mid: t.mid,
                    layer: Layer::new(None),
                })
                .collect();
            let videos: Vec<&Track> = ranked
                .iter()
                .copied()
                .filter(|t| t.role == Role::Camera)
                .collect();
            let ordered = forwarded(&videos, &member.choice);
            let choices: Vec<Choice> = ordered
                .iter()
                .map(|t| Choice {
                    layers: t.offered.clone(),
                    current: member
                        .slots
                        .iter()
                        .filter_map(|s| s.current)
                        .find(|f| f.is_track(t.source, t.mid))
                        .map(|f| f.layer),
                })
                .collect();
            // The cameras share what the screen leaves of the estimate (`CALL-105`).
            let left = Bitrate::from(
                (member.congestion.target().as_f64() - screen_rate.as_f64()).max(0.0),
            );
            let chosen = choose(left, &choices);
            let rates = rates(&choices, &chosen);
            let video: Vec<Feed> = ordered
                .iter()
                .zip(&chosen)
                .filter_map(|(t, layer)| {
                    layer.map(|layer| Feed {
                        source: t.source,
                        mid: t.mid,
                        layer,
                    })
                })
                .take(usize::try_from(VIDEOS_PER_RECEIVER.get()).unwrap_or(usize::MAX))
                .collect();
            for (role, wanted) in [
                (Role::Audio, &audio),
                (Role::Camera, &video),
                (Role::Screen, &screen),
            ] {
                let mut slots: Vec<&mut Slot> = member
                    .slots
                    .iter_mut()
                    .filter(|s| s.role == role && matches!(s.state, OutState::Open(_)))
                    .collect();
                assign(&mut slots, wanted);
            }
            // The rate the current feeds take. Above the target, the downlink is congested, and a
            // lower layer holds the current one back. A drop that only follows a change of
            // speaker keeps the current layer flowing until the lower keyframe.
            let current_rate: f64 = member
                .slots
                .iter()
                .filter_map(|s| s.current)
                .filter_map(|f| {
                    videos
                        .iter()
                        .find(|t| t.source == f.source && t.mid == f.mid)
                        .and_then(|t| t.offered.iter().find(|o| o.layer == f.layer))
                        .map(|o| o.rate.as_f64())
                })
                .sum::<f64>()
                + screen_rate.as_f64();
            let congested = if current_rate > member.congestion.target().as_f64() {
                Congested::Yes
            } else {
                Congested::No
            };
            for slot in member
                .slots
                .iter_mut()
                .filter(|s| s.kind == MediaKind::Video)
            {
                let Some(target) = slot.target else {
                    slot.hold = Hold::Flowing;
                    continue;
                };
                // A lower layer of the same track holds the current layer back.
                let offered = videos
                    .iter()
                    .find(|t| t.source == target.source && t.mid == target.mid)
                    .map(|t| t.offered.as_slice())
                    .unwrap_or_default();
                let rank = |feed: Option<Feed>| {
                    let feed = feed.filter(|f| f.is_track(target.source, target.mid))?;
                    offered.iter().position(|o| o.layer == feed.layer)
                };
                let lowering = match (rank(Some(target)), rank(slot.current)) {
                    (Some(to), Some(from)) => to < from,
                    _ => false,
                };
                slot.hold = match (slot.hold, lowering, congested) {
                    (_, true, Congested::Yes) | (Hold::Lowering, true, Congested::No) => {
                        Hold::Lowering
                    }
                    (Hold::Lowering, false, _) => {
                        // The held layer missed pictures, so it resumes on a keyframe alone,
                        // and its sequence numbers continue from the last packet written
                        // (`CALL-040`).
                        slot.current = None;
                        Hold::Flowing
                    }
                    (Hold::Flowing, _, _) => Hold::Flowing,
                };
                if slot.current != Some(target)
                    && slot.asked.is_none_or(|at| now >= at + KEYFRAME_RETRY)
                {
                    slot.asked = Some(now);
                    asks.push(target);
                }
            }
            // Under overuse, the padding would hold the queue of the bottleneck full, and the
            // keyframe of the lower layer would wait behind it.
            let minimum = if member.congestion.congested() {
                Bitrate::bps(0)
            } else {
                rates.minimum
            };
            // A probe pads above the next layer step for a short span (`CALL-050`).
            member.congestion.probe(rates.probe, now);
            let pacing = member.congestion.pacing(now);
            // The pacer carries the screen beside the cameras.
            let (minimum, desired) = (minimum + screen_rate, rates.desired + screen_rate);
            let (minimum, desired) = match member.congestion.padding(now) {
                Some(pace) => (minimum.max(pace), desired.max(pace)),
                None => (minimum, desired),
            };
            let mut bwe = member.rtc.bwe();
            bwe.set_estimate(Some(pacing));
            bwe.set_bitrate(minimum, desired);
            member.touched = true;
        }
        // One keyframe of a layer serves every receiver that waits for it. The asks go out
        // through the one fold of [`Self::keyframe_due`] (`CALL-130`).
        for feed in asks {
            self.propagated.push_back(Propagated::Keyframe(
                feed.source,
                feed.mid,
                Some(feed.layer),
                KeyframeRequestKind::Pli,
            ));
        }
    }

    /// Whether a keyframe of `feed` may be asked of its sender at `now`, and if so, records the
    /// ask. One keyframe of a layer serves every receiver that waits for it. So a layer is asked
    /// once per retry, or again once a keyframe of it passes. The fold holds for the asks of the
    /// layer choice and the requests of receivers alike. No receiver drives the keyframes of a
    /// sender (`CALL-130`, `CALL-172`).
    pub(super) fn keyframe_due(&mut self, feed: Feed, now: Instant) -> bool {
        self.keyframes_asked
            .retain(|(_, at)| now < *at + KEYFRAME_RETRY);
        if self.keyframes_asked.iter().any(|(asked, _)| *asked == feed) {
            return false;
        }
        self.keyframes_asked.push((feed, now));
        true
    }

    /// Hands `p` to every participant it concerns.
    fn propagate(&mut self, p: Propagated, now: Instant) {
        let origin = match &p {
            Propagated::TrackOpen(id, ..) | Propagated::Packet(id, ..) => *id,
            Propagated::Keyframe(source, mid, layer, kind) => {
                let due = layer.is_none_or(|layer| {
                    self.keyframe_due(
                        Feed {
                            source: *source,
                            mid: *mid,
                            layer,
                        },
                        now,
                    )
                });
                if !due {
                    return;
                }
                if let Some(member) = self.members.iter_mut().find(|m| m.id == *source) {
                    member.request_keyframe(*mid, *layer, *kind);
                    member.touched = true;
                }
                return;
            }
        };
        // A keyframe of a layer that the choice asked for answers the ask. A receiver that
        // waits for that layer later then asks again at once, not after the retry.
        if let Propagated::Packet(_, mid, layer, params, packet) = &p
            && self
                .keyframes_asked
                .iter()
                .any(|(f, _)| f.source == origin && f.mid == *mid && f.layer == *layer)
            && params.spec().codec == Codec::Vp8
            && Vp8Descriptor::parse(&packet.payload)
                .is_ok_and(|d| d.starts_keyframe(&packet.payload))
        {
            self.keyframes_asked
                .retain(|(f, _)| !(f.source == origin && f.mid == *mid && f.layer == *layer));
        }
        let Some(room) = self
            .members
            .iter()
            .find(|m| m.id == origin)
            .map(|m| m.room.clone())
        else {
            return;
        };
        // Never back to the sender, never into another room (`CALL-033`).
        for member in self
            .members
            .iter_mut()
            .filter(|m| m.id != origin && m.room == room)
        {
            match &p {
                Propagated::TrackOpen(..) => {
                    if !member.wants_slots {
                        member.wants_slots = true;
                        member.touched = true;
                    }
                }
                Propagated::Packet(_, mid, layer, params, packet) => {
                    member.forward(origin, *mid, *layer, *params, packet);
                }
                Propagated::Keyframe(..) => {}
            }
        }
    }
}

/// Whether the screen track of `member` has carried a packet: the one sign of a share the SFU
/// reads itself (`CALL-176`).
fn screen_carries(member: &Member) -> bool {
    member
        .tracks_in
        .iter()
        .any(|t| t.role == Role::Screen && !t.layers.is_empty())
}
