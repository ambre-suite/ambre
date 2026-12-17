use super::*;

/// How many threads run the connections of one poll.
pub(super) enum Threads {}

impl NarrowCount for Threads {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ThreadCount");
}

/// How many connections have work in one poll.
pub(super) enum Connections {}

impl NarrowCount for Connections {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ConnectionCount");
}

/// The bytes of one datagram the socket read, before str0m parses them.
pub enum Datagram {}

impl PayloadKind for Datagram {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Datagram");
}

/// The most threads that run the connections of one poll.
pub(super) const WORKERS: Count<Threads> = Count::new(4);

/// The count of busy connections from which a poll spreads them over threads. Below it, the
/// start of a thread costs more than it saves.
pub(super) const PARALLEL_FROM: Count<Connections> = Count::new(8);

/// How often the SFU chooses the layers of every receiver again.
pub(super) const CHOICE_PERIOD: Duration = Duration::from_millis(100);

/// How long the SFU waits for a keyframe of a layer before it asks the sender again.
pub(super) const KEYFRAME_RETRY: Duration = Duration::from_millis(300);

/// The audio level of RFC 6464, in -dBov, above which a packet counts as speech.
pub(super) const SPEECH_LEVEL: i8 = -50;

/// The downlink a receiver is assumed to hold before its first estimate.
pub const INITIAL_ESTIMATE: Bitrate = Bitrate::kbps(1000);

/// The participant sessions of one SFU process, numbered from 1 as each joins. A reload is a
/// new join, under a new number.
pub enum Participant {}

impl SeqKind for Participant {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Participant");
}

/// The rule of a room name: 1 to 64 ASCII letters, digits, `-` or `_`. Packets never cross two
/// rooms (`CALL-033`).
pub enum Room {}

impl Rule for Room {
    type Error = &'static str;
    const LOGGED_AS: Option<&'static str> = Some("Room");

    fn admit(text: String) -> Result<String, Self::Error> {
        let fits = (1..=64).contains(&text.len())
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if fits {
            Ok(text)
        } else {
            Err("a room name is 1 to 64 ASCII letters, digits, '-' or '_'")
        }
    }
}

/// The rule of the local ICE username fragment of a connection, as RFC 8445 section 5.3
/// spells it. A fragment holds 4 to 256 ASCII letters, digits, `+` or `/`. A check of a browser names
/// its connection by this fragment. So the SFU finds that connection in one lookup, whatever
/// the count of participants (audit `N41`).
pub enum Ufrag {}

impl Rule for Ufrag {
    type Error = &'static str;
    const LOGGED_AS: Option<&'static str> = Some("Ufrag");

    fn admit(text: String) -> Result<String, Self::Error> {
        let fits = (4..=256).contains(&text.len())
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/');
        if fits {
            Ok(text)
        } else {
            Err("an ICE username fragment is 4 to 256 ASCII letters, digits, '+' or '/'")
        }
    }
}

/// How many source addresses one participant may reach the SFU from.
pub enum Routes {}

impl NarrowCount for Routes {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("RouteCount");
}

/// The most source addresses the SFU remembers for one participant (audit `N41`). A browser
/// checks from a host, a reflexive and a relayed candidate on each address family, so 8
/// holds every honest path. A new source past it forgets the oldest one of the participant.
pub const ROUTES_PER_PARTICIPANT: Count<Routes> = Count::new(8);

/// The local username fragment a STUN request names: the part of its USERNAME before the
/// colon. That part is the fragment of the agent that receives the request (RFC 8445 section
/// 7.2.2). `None` for a datagram that is no STUN message, or that names no valid fragment.
/// The integrity of the message stays the check of the connection it names.
pub(super) fn named_ufrag(datagram: &Payload<Datagram>) -> Option<Validated<Ufrag>> {
    let bytes = datagram.as_bytes();
    let head = bytes.get(..20)?;
    // RFC 7983: the two top bits of a STUN message are zero. RFC 8489 section 5: bytes 4 to 7
    // hold the magic cookie.
    if head.first().is_none_or(|b| b & 0xC0 != 0)
        || head.get(4..8) != Some(&[0x21, 0x12, 0xA4, 0x42][..])
    {
        return None;
    }
    let length = usize::from(u16::from_be_bytes([*head.get(2)?, *head.get(3)?]));
    let mut attributes = bytes.get(20..20usize.checked_add(length)?)?;
    while let Some(header) = attributes.get(..4) {
        let size = usize::from(u16::from_be_bytes([*header.get(2)?, *header.get(3)?]));
        let value = attributes.get(4..4usize.checked_add(size)?)?;
        // The attribute type of USERNAME, RFC 8489 section 14.3.
        if header.get(..2) == Some(&[0x00, 0x06][..]) {
            let text = std::str::from_utf8(value).ok()?;
            let (local, _) = text.split_once(':')?;
            return Validated::parse(local.to_owned()).ok();
        }
        // Each attribute pads its value to a multiple of 4 bytes.
        let next = 4usize.checked_add(size.checked_add(3)? & !3)?;
        attributes = attributes.get(next..).unwrap_or_default();
    }
    None
}

/// `offer` with none of its candidates.
///
/// The SFU runs ICE-lite: it answers the checks of each browser and sends none. It learns the
/// address of a browser from its first check, as a peer-reflexive candidate. So a candidate of
/// the offer serves it nothing, and one that pairs with no candidate of the SFU ends the seat.
/// str0m reads such a connection as disconnected at its next timeout, before the first check.
/// The SFU then drops it.
///
/// An offer holds what the browser gathered by the time the page read it.
/// Chrome gathers its TCP candidates first, and no UDP candidate of the SFU pairs with them.
///
/// # Errors
///
/// [`RtcError::Sdp`] when the description without its candidates no longer parses.
pub(super) fn without_candidates(offer: &SdpOffer) -> Result<SdpOffer, RtcError> {
    let text = offer.to_sdp_string();
    let kept: String = text
        .split_inclusive('\n')
        .filter(|line| !line.starts_with("a=candidate:"))
        .collect();
    SdpOffer::from_sdp_string(&kept).map_err(RtcError::Sdp)
}

/// Why a join failed.
#[derive(Debug)]
pub enum JoinError {
    /// str0m refused the offer of the browser.
    Offer(RtcError),
    /// str0m refused the address of the SFU as a candidate.
    Candidate(IceError),
}

/// A session description the SFU sends to one participant, over its signalling socket.
#[derive(Debug)]
pub enum Signal {
    /// A new offer: the room carries a track this participant does not receive yet.
    Offer(SdpOffer),
    /// A later share of another participant took the screen of the room from the share of
    /// this one, which its page stops (`CALL-107`).
    TakenOver,
    /// The share that held the screen of the room stopped, and no share holds it now. The page
    /// drops the last picture of its screen slot (`CALL-165`).
    ScreenEnded,
}

/// What one slot of a receiver has reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OutState {
    /// No offer names it yet.
    ToOpen,
    /// An offer names it under this mid, and the answer has not come back.
    Negotiating(Mid),
    /// The answer came back: the slot flows under this mid.
    Open(Mid),
}

/// One track of another participant, at one layer: what a slot carries. An audio track has
/// one layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Feed {
    pub(super) source: Seq<Participant>,
    pub(super) mid: Mid,
    pub(super) layer: Layer,
}

impl Feed {
    /// Whether this feed comes from the track `mid` of `source`, at any layer.
    pub(super) fn is_track(&self, source: Seq<Participant>, mid: Mid) -> bool {
        self.source == source && self.mid == mid
    }
}

/// Whether the current feeds of a receiver take more than the target of its congestion control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Congested {
    No,
    Yes,
}

/// Whether a slot holds back its current feed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Hold {
    /// The current feed flows.
    #[default]
    Flowing,
    /// The target is a lower layer of the same track, and the downlink is congested. The current
    /// layer stops: its packets would queue in the pacer, ahead of the lower layer.
    Lowering,
}

/// What a track of a participant carries, from the order of the sections of its offer: its
/// audio, then its camera, then its screen (`CALL-104`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Audio,
    Camera,
    Screen,
    /// An audio section past the first, or a video section past the screen, which the SFU
    /// forwards to no one. One participant holds one audio track, so it holds one audio slot of
    /// a receiver at most (`CALL-171`).
    Unused,
}

impl Role {
    /// The role of a new section of `kind`, after the sections `before` of the same offer.
    pub(super) fn of(kind: MediaKind, before: &[TrackIn]) -> Self {
        let same = before.iter().filter(|t| t.kind == kind).count();
        match (kind, same) {
            (MediaKind::Audio, 0) => Self::Audio,
            (MediaKind::Video, 0) => Self::Camera,
            (MediaKind::Video, 1) => Self::Screen,
            _ => Self::Unused,
        }
    }

    /// The kind of media a slot of this role carries.
    pub(super) fn kind(self) -> MediaKind {
        if self == Self::Audio {
            MediaKind::Audio
        } else {
            MediaKind::Video
        }
    }
}

/// One outgoing track of a receiver, which carries the track of one other participant at a
/// time (`CALL-045`). A change of speaker remaps a slot, and never renegotiates (`CALL-046`).
#[derive(Debug)]
pub(super) struct Slot {
    /// Audio, a camera or the screen. A screen travels over the screen slot alone (`CALL-104`).
    pub(super) role: Role,
    pub(super) kind: MediaKind,
    pub(super) state: OutState,
    /// The feed whose packets flow to the receiver.
    pub(super) current: Option<Feed>,
    /// The feed the choice wants. A video slot switches to it on one of its keyframes
    /// (`CALL-039`, `CALL-049`), an audio slot at its next packet.
    pub(super) target: Option<Feed>,
    /// When the SFU last asked the sender of the target for a keyframe.
    pub(super) asked: Option<Instant>,
    pub(super) hold: Hold,
    pub(super) rewrite: Rewrite,
}

impl Slot {
    pub(super) fn new(role: Role) -> Self {
        let kind = role.kind();
        let clock = if kind == MediaKind::Audio {
            Clock::Audio
        } else {
            Clock::Video
        };
        Self {
            role,
            kind,
            state: OutState::ToOpen,
            current: None,
            target: None,
            asked: None,
            hold: Hold::Flowing,
            rewrite: Rewrite::new(clock),
        }
    }

    /// Whether the slot carries, or waits for, the track `mid` of `source`.
    fn carries(&self, source: Seq<Participant>, mid: Mid) -> bool {
        self.current.is_some_and(|f| f.is_track(source, mid))
            || self.target.is_some_and(|f| f.is_track(source, mid))
    }
}

/// Places the feeds `wanted` into the slots `slots` of one kind. A feed whose track a slot
/// carries already stays in that slot, so its picture or its voice does not move. A new feed
/// takes a slot whose track nobody wants. A slot left without a feed stops.
pub(super) fn assign(slots: &mut [&mut Slot], wanted: &[Feed]) {
    let mut placed = vec![false; wanted.len()];
    let mut kept = vec![false; slots.len()];
    for (slot, keep) in slots.iter_mut().zip(kept.iter_mut()) {
        let found = wanted
            .iter()
            .zip(placed.iter_mut())
            .find(|(feed, done)| !**done && slot.carries(feed.source, feed.mid));
        if let Some((feed, done)) = found {
            *done = true;
            *keep = true;
            slot.target = Some(*feed);
        }
    }
    let mut free = slots
        .iter_mut()
        .zip(kept)
        .filter(|(_, keep)| !keep)
        .map(|(slot, _)| slot);
    for (feed, _) in wanted.iter().zip(placed).filter(|(_, done)| !done) {
        if let Some(slot) = free.next() {
            slot.target = Some(*feed);
        }
    }
    for slot in free {
        slot.target = None;
        slot.current = None;
    }
}

/// The cameras a receiver gets, in the order the layer choice serves them, from `videos`
/// ranked by their senders' last speech.
///
/// The senders the receiver chose come first, as long as they send a layer (`CALL-126`). The
/// most recent speakers fill the slots they leave (`CALL-041`). A sender who left is in no
/// track, so its slot falls to a speaker (`CALL-127`). The first track gets the top layer the
/// estimate holds. It is the large sender of the choice, or else the most recent speaker
/// served (`CALL-128`). The tracks past the count of videos the choice names get nothing, and
/// that count never passes the slots of a receiver.
pub(super) fn forwarded<'a>(videos: &[&'a Track], choice: &VideoChoice) -> Vec<&'a Track> {
    let cap =
        usize::try_from(VIDEOS_PER_RECEIVER.get().min(choice.count().get())).unwrap_or(usize::MAX);
    let chosen = |t: &Track| choice.senders().contains(&t.sender) && !t.offered.is_empty();
    let picked = videos.iter().copied().filter(|t| chosen(t)).take(cap);
    let filled = videos.iter().copied().filter(|t| !chosen(t));
    let mut served: Vec<&Track> = picked.chain(filled).take(cap).collect();
    let lead = choice
        .large()
        .and_then(|large| served.iter().position(|t| t.sender == large))
        .or_else(|| {
            // The most recent speaker of those served: `videos` ranks them, so the first of
            // `videos` in `served`.
            videos
                .iter()
                .find_map(|v| served.iter().position(|t| t.source == v.source))
        });
    if let Some(lead) = lead
        && lead > 0
    {
        let track = served.remove(lead);
        served.insert(0, track);
    }
    served
}

/// One track of the call, as one layer choice reads it.
pub(super) struct Track {
    pub(super) source: Seq<Participant>,
    /// The sender index of its participant, which a choice of videos names (`CALL-126`).
    pub(super) sender: Seq<SenderIndex>,
    pub(super) room: Validated<Room>,
    /// When its sender last spoke.
    pub(super) spoke: Option<Instant>,
    pub(super) mid: Mid,
    pub(super) role: Role,
    /// When its current share started, for a screen that has sent a packet.
    pub(super) started: Option<Instant>,
    /// Its layers, from the lowest measured bitrate up.
    pub(super) offered: Vec<Offered>,
}

/// One track a participant sends.
#[derive(Debug)]
pub(super) struct TrackIn {
    pub(super) mid: Mid,
    pub(super) kind: MediaKind,
    pub(super) role: Role,
    /// The layers seen so far, each with its measured bitrate.
    pub(super) layers: Vec<(Layer, Meter)>,
}

impl TrackIn {
    /// The layers of the track at `now`, from the lowest measured bitrate up.
    ///
    /// A camera layer that sent nothing for the silence of the meter is not offered. The
    /// choice then moves its receivers to a layer that still sends (`CALL-164`). The screen keeps
    /// its one layer: a still screen sends nothing for seconds, and its slot must hold.
    pub(super) fn offered(&self, now: Instant) -> Vec<Offered> {
        let mut offered: Vec<Offered> = self
            .layers
            .iter()
            .filter_map(|(layer, meter)| {
                let rate = match self.role {
                    Role::Camera => meter.live_rate(now)?,
                    Role::Audio | Role::Screen | Role::Unused => meter.rate(),
                };
                Some(Offered {
                    layer: *layer,
                    rate,
                })
            })
            .collect();
        offered.sort_by(|a, b| a.rate.as_f64().total_cmp(&b.rate.as_f64()));
        offered
    }
}

/// One participant: its connection and the tracks it sends and receives.
pub(super) struct Member {
    pub(super) id: Seq<Participant>,
    pub(super) room: Validated<Room>,
    /// The sender index the relay signed into the admission of this participant. A chunk it
    /// sends under another index never leaves the SFU (`CALL-116`).
    pub(super) sender: Seq<SenderIndex>,
    pub(super) rtc: Rtc,
    /// The source addresses this participant reached the SFU from, oldest first, at most
    /// [`ROUTES_PER_PARTICIPANT`] (audit `N41`).
    pub(super) sources: VecDeque<SocketAddr>,
    pub(super) pending: Option<SdpPendingOffer>,
    pub(super) tracks_in: Vec<TrackIn>,
    /// The fixed audio and video slots of this receiver, empty until its room carries a track
    /// of another participant.
    pub(super) slots: Vec<Slot>,
    /// Whether the room carries a track of another participant, so the slots should open.
    pub(super) wants_slots: bool,
    /// When the connection asks to be woken.
    pub(super) wake: Instant,
    /// The clock of the last input, which stamps what the events of that input start.
    pub(super) now: Instant,
    /// The congestion control of the downlink of this participant (`CALL-044`).
    pub(super) congestion: Congestion,
    /// When this participant last spoke, from the audio level of its packets.
    pub(super) spoke: Option<Instant>,
    /// When the current share of this participant started: the last start its page marked on
    /// the signalling socket (`CALL-106`). A still screen sends no packet for seconds, so no
    /// pause in the packets tells a share apart. A start may come before the screen section.
    pub(super) shared: Option<Instant>,
    /// When this participant's page marked a share whose screen track has carried no packet
    /// yet. The share takes the screen of the room at this start, once the track carries one.
    /// So a mark with no screen ends no other presentation (`CALL-176`).
    pub(super) share_waits: Option<Instant>,
    /// The senders whose video this receiver chose, and the one it shows large (`CALL-126`,
    /// `CALL-128`). Empty until its page chooses.
    pub(super) choice: VideoChoice,
    /// Whether a track of this participant showed a layer the last choice did not know.
    pub(super) new_layer: bool,
    /// Whether the congestion control of this participant lowered its target, or entered or
    /// left overuse, since the last choice.
    pub(super) rechoose: bool,
    /// Whether the SFU wrote to this connection since its last drain: a packet, an answer, a
    /// new track to offer, or new rates.
    pub(super) touched: bool,
    /// The datagrams that reached this connection since the last poll.
    pub(super) inbox: Vec<(Instant, SocketAddr, Payload<Datagram>)>,
    /// The clock of a timer due since the last poll.
    pub(super) due: Option<Instant>,
    /// The datagrams this connection sends.
    pub(super) outbox: VecDeque<Transmit>,
    /// What the events of this connection ask of the others.
    pub(super) events: VecDeque<Propagated>,
    /// An offer to send to this participant.
    pub(super) offer: Option<SdpOffer>,
}

/// What one participant's output asks of the others.
#[expect(
    clippy::large_enum_variant,
    reason = "nearly every entry is a packet, and a box would allocate once per packet"
)]
pub(super) enum Propagated {
    /// A track this participant sends opened.
    TrackOpen(Seq<Participant>),
    /// A packet of this participant, on the layer of the track of this mid.
    Packet(Seq<Participant>, Mid, Layer, PayloadParams, RtpPacket),
    /// A receiver asked the sender of this track for a keyframe: of one layer, or of every
    /// layer for none.
    Keyframe(Seq<Participant>, Mid, Option<Layer>, KeyframeRequestKind),
}

/// The SFU of one process: every participant of every room on one UDP address.
pub struct Sfu {
    pub(super) local: SocketAddr,
    pub(super) issuer: Issuer<Participant>,
    pub(super) members: Vec<Member>,
    pub(super) signals: VecDeque<(Seq<Participant>, Signal)>,
    pub(super) propagated: VecDeque<Propagated>,
    /// When the SFU next chooses the layers of every receiver.
    pub(super) next_choice: Option<Instant>,
    /// The participant each source address reached last, so a datagram skips the search.
    pub(super) routes: HashMap<SocketAddr, Seq<Participant>>,
    /// The participant each local ICE username fragment names, so a check from a new source
    /// finds its connection in one lookup (audit `N41`).
    pub(super) ufrags: HashMap<Validated<Ufrag>, Seq<Participant>>,
    /// The most threads that run the connections of one poll.
    pub(super) workers: Count<Threads>,
    /// The keyframes the layer choice asked of each layer of each track, and when. A layer
    /// is asked once per [`KEYFRAME_RETRY`], whatever the count of receivers that wait for it,
    /// or until a keyframe of it passes (`CALL-130`).
    pub(super) keyframes_asked: Vec<(Feed, Instant)>,
}
