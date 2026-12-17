//! What one participant connection does: its inbox, its outputs, and the seat check of each
//! packet it forwards (`CALL-116`, `CALL-139`, `CALL-140`).

use super::*;

impl Member {
    /// Whether the connection has an input to read or something new to send.
    pub(super) fn has_work(&self) -> bool {
        self.touched || self.due.is_some() || !self.inbox.is_empty()
    }

    /// Reads the datagrams and the timer of the connection, then sends what the SFU wrote to
    /// it. str0m keeps one received packet until the next poll, so each input is drained
    /// before the next.
    pub(super) fn work(&mut self, local: SocketAddr) {
        for (at, source, bytes) in std::mem::take(&mut self.inbox) {
            let Ok(contents) = DatagramRecv::try_from(bytes.as_bytes()) else {
                continue;
            };
            let input = Input::Receive(
                at,
                Receive {
                    proto: Protocol::Udp,
                    source,
                    destination: local,
                    contents,
                },
            );
            self.handle(input);
        }
        if let Some(at) = self.due.take() {
            self.handle(Input::Timeout(at));
        }
        if std::mem::take(&mut self.touched) {
            if let Some(offer) = self.negotiate() {
                self.offer = Some(offer);
            }
            self.drain();
        }
    }

    /// Hands `input` to the connection, then drains it.
    fn handle(&mut self, input: Input) {
        let (Input::Timeout(at) | Input::Receive(at, _)) = &input;
        self.now = *at;
        if self.rtc.handle_input(input).is_err() {
            self.rtc.disconnect();
        }
        self.drain();
    }

    /// Runs the connection until it waits. Its datagrams go to its outbox. What its events
    /// ask of the others goes to its event queue.
    fn drain(&mut self) {
        while self.rtc.is_alive() {
            let Ok(output) = self.rtc.poll_output() else {
                self.rtc.disconnect();
                return;
            };
            match output {
                Output::Timeout(at) => {
                    self.wake = at;
                    return;
                }
                Output::Transmit(packet) => self.outbox.push_back(packet),
                Output::Event(event) => {
                    if let Some(p) = self.on_event(event) {
                        self.events.push_back(p);
                    }
                }
            }
        }
    }

    /// The one offer of the slots of this participant, once its room carries a track of
    /// another participant (`CALL-045`). A later change of speaker remaps the slots and
    /// renegotiates nothing (`CALL-046`).
    fn negotiate(&mut self) -> Option<SdpOffer> {
        if self.pending.is_some() || !self.wants_slots || !self.slots.is_empty() {
            return None;
        }
        let mut change = self.rtc.sdp_api();
        let slots_of = |count: Count<Slots>| usize::try_from(count.get()).unwrap_or(usize::MAX);
        // The screen slot comes last, so a page reads it after the nine video slots.
        let roles = std::iter::repeat_n(Role::Audio, slots_of(AUDIO_SLOTS))
            .chain(std::iter::repeat_n(
                Role::Camera,
                slots_of(VIDEOS_PER_RECEIVER),
            ))
            .chain(std::iter::repeat_n(Role::Screen, slots_of(SCREEN_SLOTS)));
        let mut slots = Vec::new();
        for role in roles {
            let mut slot = Slot::new(role);
            let mid = change.add_media(role.kind(), Direction::SendOnly, None, None, None);
            slot.state = OutState::Negotiating(mid);
            slots.push(slot);
        }
        let (offer, pending) = change.apply()?;
        self.slots = slots;
        self.pending = Some(pending);
        Some(offer)
    }

    /// What the event `event` of this participant asks of the others.
    fn on_event(&mut self, event: Event) -> Option<Propagated> {
        match event {
            Event::IceConnectionStateChange(IceConnectionState::Disconnected) => {
                self.rtc.disconnect();
                None
            }
            Event::MediaAdded(added) if added.direction.is_receiving() => {
                let role = Role::of(added.kind, &self.tracks_in);
                self.tracks_in.push(TrackIn {
                    mid: added.mid,
                    kind: added.kind,
                    role,
                    layers: Vec::new(),
                });
                Some(Propagated::TrackOpen(self.id))
            }
            Event::EgressTwccFeedback(acks) => {
                let before = (
                    self.congestion.target(),
                    self.congestion.congested(),
                    self.congestion.probing(),
                );
                self.congestion.on_feedback(&acks);
                let pacing = self.congestion.pacing(self.now);
                self.rtc.bwe().set_estimate(Some(pacing));
                // A lower target, a change of overuse or the end of a probe takes effect at
                // once. A congested receiver then drops its layer and its padding before the
                // next period, and a probe that passed climbs.
                let (target, congested) = (self.congestion.target(), self.congestion.congested());
                if target.as_f64() < before.0.as_f64()
                    || congested != before.1
                    || self.congestion.probing() != before.2
                {
                    self.rechoose = true;
                }
                None
            }
            Event::RtpPacket(packet) => {
                let pt = packet.header.payload_type;
                let (mid, rid) = {
                    let mut api = self.rtc.direct_api();
                    let stream = api.stream_rx(&packet.header.ssrc)?;
                    (stream.mid(), stream.rid())
                };
                let params = *self.rtc.codec_config().find(|p| p.pt() == pt)?;
                // A participant forwards its own chunks alone. Every member holds the key of
                // every sender. So the index the relay signed tells Bob's chunks from the ones
                // Mallory seals under his key (`CALL-116`).
                if !leaves_its_seat(&*packet.payload, params.spec().codec, self.sender) {
                    return None;
                }
                let layer = Layer::new(rid);
                let now = self.now;
                // Only a chunk that names its own seat counts as speech. A packet with no
                // chunk header opens for no receiver, so it takes no speaker slot
                // (audit `N25`). Nor does a packet of an audio section past the first, which
                // the SFU forwards to no one (`CALL-171`).
                if self
                    .tracks_in
                    .iter()
                    .any(|t| t.mid == mid && t.role == Role::Audio)
                    && packet
                        .header
                        .ext_vals
                        .audio_level
                        .is_some_and(|l| l > SPEECH_LEVEL)
                    && names_its_seat(&*packet.payload, params.spec().codec, self.sender)
                {
                    self.spoke = Some(now);
                }
                if let Some(track) = self.tracks_in.iter_mut().find(|t| t.mid == mid) {
                    match track.layers.iter_mut().find(|(l, _)| *l == layer) {
                        Some((_, meter)) => {
                            // A layer back from a silence is offered again: choose at once.
                            self.new_layer |= meter.live_rate(now).is_none();
                            meter.count(now, Count::of(packet.payload.len()));
                        }
                        None => {
                            let mut meter = Meter::new(now);
                            meter.count(now, Count::of(packet.payload.len()));
                            track.layers.push((layer, meter));
                            self.new_layer = true;
                        }
                    }
                }
                Some(Propagated::Packet(self.id, mid, layer, params, packet))
            }
            Event::KeyframeRequest(request) => {
                let feed = self
                    .slots
                    .iter()
                    .find(|s| s.state == OutState::Open(request.mid))?
                    .current?;
                Some(Propagated::Keyframe(
                    feed.source,
                    feed.mid,
                    Some(feed.layer),
                    request.kind,
                ))
            }
            _ => None,
        }
    }

    /// Asks this participant for a keyframe on its track `mid`: of `layer`, or of every
    /// layer for none.
    pub(super) fn request_keyframe(
        &mut self,
        mid: Mid,
        layer: Option<Layer>,
        kind: KeyframeRequestKind,
    ) {
        let rids: Vec<Option<Rid>> = match layer {
            Some(layer) => vec![layer.get()],
            None => self
                .tracks_in
                .iter()
                .find(|t| t.mid == mid)
                .map(|t| t.layers.iter().map(|(layer, _)| layer.get()).collect())
                .filter(|rids: &Vec<_>| !rids.is_empty())
                .unwrap_or_else(|| vec![None]),
        };
        let mut api = self.rtc.direct_api();
        for rid in rids {
            if let Some(stream) = api.stream_rx_by_mid(mid, rid) {
                stream.request_keyframe(kind);
            }
        }
    }

    /// Writes `packet`, sent by `source` on the layer `layer` of its track `mid`, to the slot
    /// of this participant that carries it, if any (`CALL-032`). The payload and the marker
    /// stay as the sender wrote them. The sequence numbers and the timestamps of a slot
    /// continue across each switch of layer or of sender (`CALL-040`, `CALL-048`).
    pub(super) fn forward(
        &mut self,
        source: Seq<Participant>,
        mid: Mid,
        layer: Layer,
        params: PayloadParams,
        packet: &RtpPacket,
    ) {
        let now = self.now;
        // str0m holds a packet written before the connection is up. It sends the backlog in
        // one burst at connect, and the jitter buffer of the receiver then holds seconds.
        if !self.rtc.is_connected() {
            return;
        }
        let feed = Feed { source, mid, layer };
        // Most packets belong to a feed no slot of this receiver carries: they stop here.
        let Some(index) = self
            .slots
            .iter()
            .position(|s| s.current == Some(feed) || s.target == Some(feed))
        else {
            return;
        };
        let Some(pt) = self.rtc.codec_config().match_params(params).map(|p| p.pt()) else {
            return;
        };
        let Some(slot) = self.slots.get_mut(index) else {
            return;
        };
        let OutState::Open(out_mid) = slot.state else {
            return;
        };
        if slot.target == Some(feed) && slot.current != Some(feed) {
            // A video feed starts on one of its keyframes, so the receiver decodes on from it
            // (`CALL-039`, `CALL-049`). A codec whose keyframe the SFU cannot read starts
            // anywhere, and so does audio.
            let starts = slot.kind == MediaKind::Audio
                || params.spec().codec != Codec::Vp8
                || Vp8Descriptor::parse(&packet.payload)
                    .is_ok_and(|d| d.starts_keyframe(&packet.payload));
            if starts {
                slot.current = Some(feed);
                slot.asked = None;
                slot.hold = Hold::Flowing;
                slot.rewrite.switch(now, packet);
            }
        }
        if slot.current != Some(feed) || slot.hold == Hold::Lowering {
            return;
        }
        let Some(out) = slot.rewrite.apply(now, packet) else {
            return;
        };
        let nackable = slot.kind == MediaKind::Video;
        let mut api = self.rtc.direct_api();
        let Some(stream) = api.stream_tx_by_mid(out_mid, None) else {
            return;
        };
        let payload = packet.payload.clone();
        let mut write = RtpWrite::new(pt, out.seq, out.time.get(), packet.timestamp, payload)
            .marker(packet.header.marker)
            .ext_vals(packet.header.ext_vals.clone())
            // The SFU answers a receiver's NACK from its own cache, so a loss on one downlink
            // costs the sender nothing.
            .nackable(nackable);
        if let Some(patch) = out.patch {
            write = write.vp8_patch(patch);
        }
        stream.write_rtp(write);
        self.touched = true;
    }
}

/// Whether the packet `chunk` of a track in `codec` may leave the seat `seat` (`CALL-116`).
/// A packet that starts a frame passes only when its whole chunk header names `seat`. The
/// header is read as the receiver reads it. A frame start cut inside its header drops, since
/// a receiver joins the next packet to it and reads the header whole (`CALL-140`, audit
/// `P30`). A VP8 packet that continues a frame passes: a receiver drops a frame whose first
/// packet it never got. A codec the SFU cannot read drops whole (`CALL-139`).
fn leaves_its_seat<B: AsRef<[u8]> + ?Sized>(
    chunk: &B,
    codec: Codec,
    seat: Seq<SenderIndex>,
) -> bool {
    let start = match codec {
        Codec::Opus => Count::new(0),
        Codec::Vp8 => match vp8_frame_start(chunk) {
            Vp8Start::Continues => return true,
            Vp8Start::At(start) => start,
            Vp8Start::Cut => return false,
        },
        _ => return false,
    };
    KeyIdentifier::at(chunk, start).is_some_and(|kid| kid.sender == seat)
}

/// Whether the packet `chunk` of a track in `codec` opens with a chunk header that names
/// `seat`, as the receiver reads it. An Opus packet holds the header at its start. No other
/// packet speaks, so a header the SFU cannot read never counts as speech (audit `N25`).
fn names_its_seat<B: AsRef<[u8]> + ?Sized>(
    chunk: &B,
    codec: Codec,
    seat: Seq<SenderIndex>,
) -> bool {
    codec == Codec::Opus
        && KeyIdentifier::at(chunk, Count::new(0)).is_some_and(|kid| kid.sender == seat)
}

/// What the first bytes of a VP8 packet say about the start of its frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Vp8Start {
    /// The packet continues a frame, so it holds no chunk header.
    Continues,
    /// The packet starts a frame, and its sealed chunk starts this many bytes in.
    At(Count<ambre_core::Octets>),
    /// The packet holds no descriptor, or ends inside its descriptor or its clear prefix.
    Cut,
}

/// Where the sealed chunk starts in a VP8 packet. A frame start holds the payload descriptor
/// of RFC 7741, the clear prefix of the chunk, then the chunk.
fn vp8_frame_start<B: AsRef<[u8]> + ?Sized>(chunk: &B) -> Vp8Start {
    let bytes = chunk.as_ref();
    let Some(&required) = bytes.first() else {
        return Vp8Start::Cut;
    };
    // S marks the start of a partition, and the partition index 0 the start of the frame.
    if required & 0x10 == 0 || required & 0x07 != 0 {
        return Vp8Start::Continues;
    }
    vp8_chunk_at(chunk).map_or(Vp8Start::Cut, Vp8Start::At)
}

/// Where the sealed chunk starts in `chunk`, a VP8 packet that starts a frame, or `None` when
/// the bytes end before it.
fn vp8_chunk_at<B: AsRef<[u8]> + ?Sized>(chunk: &B) -> Option<Count<ambre_core::Octets>> {
    let bytes = chunk.as_ref();
    let &required = bytes.first()?;
    let mut descriptor = 1usize;
    if required & 0x80 != 0 {
        let &extension = bytes.get(descriptor)?;
        descriptor += 1;
        if extension & 0x80 != 0 {
            // The picture id: one byte, or two when its M bit is set.
            let &picture = bytes.get(descriptor)?;
            descriptor += if picture & 0x80 != 0 { 2 } else { 1 };
        }
        if extension & 0x40 != 0 {
            descriptor += 1;
        }
        if extension & 0x30 != 0 {
            descriptor += 1;
        }
    }
    let at = Count::of(descriptor);
    let (_, prefix) = PictureKind::of_vp8_at(bytes, at)?;
    let start = at.plus(prefix);
    // The clear prefix must sit whole in this packet, or the header lies past what it holds.
    (usize::try_from(start.get()).ok()? <= bytes.len()).then_some(start)
}
