//! The forwarding core: one str0m connection per participant, and the packets between them.
//!
//! The core does no I/O. A driver hands it each datagram and each tick, and sends what it
//! answers (`serve.rs` over a UDP socket, the tests over an in-memory link). It forwards in RTP
//! mode: it copies the payload of each packet, and never reassembles a frame (`CALL-032`).

use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use ambre_core::{
    Count, Issuer, KeyIdentifier, Payload, PayloadKind, PictureKind, Rule, SenderIndex, Seq,
    SeqKind, Validated,
};
use ambre_protocol::signaling::VideoChoice;
use str0m::bwe::Bitrate;
use str0m::change::{SdpAnswer, SdpOffer, SdpPendingOffer};
use str0m::error::IceError;
use str0m::format::{Codec, PayloadParams};
use str0m::media::Rid;
use str0m::media::{Direction, KeyframeRequestKind, MediaKind, Mid};
use str0m::net::{DatagramRecv, Protocol, Receive, Transmit};
use str0m::rtp::{RtpPacket, RtpWrite, Vp8Descriptor};
use str0m::{Candidate, Event, IceConnectionState, Input, Output, Rtc, RtcError};

use crate::congestion::Congestion;
use crate::layer::{AUDIO_SLOTS, Candidate as Choice, Layer, Meter, Offered, choose, rates};
use crate::layer::{SCREEN_SLOTS, Slots, VIDEOS_PER_RECEIVER};
use crate::participant_config;
use crate::rewrite::{Clock, Rewrite};
use ambre_core::NarrowCount;

/// How many threads run the connections of one poll.
enum Threads {}

impl NarrowCount for Threads {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ThreadCount");
}

/// How many connections have work in one poll.
enum Connections {}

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
const WORKERS: Count<Threads> = Count::new(4);

/// The count of busy connections from which a poll spreads them over threads. Below it, the
/// start of a thread costs more than it saves.
const PARALLEL_FROM: Count<Connections> = Count::new(8);

/// How often the SFU chooses the layers of every receiver again.
const CHOICE_PERIOD: Duration = Duration::from_millis(100);

/// How long the SFU waits for a keyframe of a layer before it asks the sender again.
const KEYFRAME_RETRY: Duration = Duration::from_millis(300);

/// The audio level of RFC 6464, in -dBov, above which a packet counts as speech.
const SPEECH_LEVEL: i8 = -50;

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
fn named_ufrag(datagram: &Payload<Datagram>) -> Option<Validated<Ufrag>> {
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
fn without_candidates(offer: &SdpOffer) -> Result<SdpOffer, RtcError> {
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
enum OutState {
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
struct Feed {
    source: Seq<Participant>,
    mid: Mid,
    layer: Layer,
}

impl Feed {
    /// Whether this feed comes from the track `mid` of `source`, at any layer.
    fn is_track(&self, source: Seq<Participant>, mid: Mid) -> bool {
        self.source == source && self.mid == mid
    }
}

/// Whether the current feeds of a receiver take more than the target of its congestion control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Congested {
    No,
    Yes,
}

/// Whether a slot holds back its current feed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Hold {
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
enum Role {
    Audio,
    Camera,
    Screen,
    /// A video section past the screen, which the SFU forwards to no one.
    Unused,
}

impl Role {
    /// The role of a new section of `kind`, after the sections `before` of the same offer.
    fn of(kind: MediaKind, before: &[TrackIn]) -> Self {
        if kind == MediaKind::Audio {
            return Self::Audio;
        }
        let videos = before.iter().filter(|t| t.kind == MediaKind::Video).count();
        match videos {
            0 => Self::Camera,
            1 => Self::Screen,
            _ => Self::Unused,
        }
    }

    /// The kind of media a slot of this role carries.
    fn kind(self) -> MediaKind {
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
struct Slot {
    /// Audio, a camera or the screen. A screen travels over the screen slot alone (`CALL-104`).
    role: Role,
    kind: MediaKind,
    state: OutState,
    /// The feed whose packets flow to the receiver.
    current: Option<Feed>,
    /// The feed the choice wants. A video slot switches to it on one of its keyframes
    /// (`CALL-039`, `CALL-049`), an audio slot at its next packet.
    target: Option<Feed>,
    /// When the SFU last asked the sender of the target for a keyframe.
    asked: Option<Instant>,
    hold: Hold,
    rewrite: Rewrite,
}

impl Slot {
    fn new(role: Role) -> Self {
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
fn assign(slots: &mut [&mut Slot], wanted: &[Feed]) {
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
fn forwarded<'a>(videos: &[&'a Track], choice: &VideoChoice) -> Vec<&'a Track> {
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
struct Track {
    source: Seq<Participant>,
    /// The sender index of its participant, which a choice of videos names (`CALL-126`).
    sender: Seq<SenderIndex>,
    room: Validated<Room>,
    /// When its sender last spoke.
    spoke: Option<Instant>,
    mid: Mid,
    role: Role,
    /// When its current share started, for a screen that has sent a packet.
    started: Option<Instant>,
    /// Its layers, from the lowest measured bitrate up.
    offered: Vec<Offered>,
}

/// One track a participant sends.
#[derive(Debug)]
struct TrackIn {
    mid: Mid,
    kind: MediaKind,
    role: Role,
    /// The layers seen so far, each with its measured bitrate.
    layers: Vec<(Layer, Meter)>,
}

impl TrackIn {
    /// The layers of the track at `now`, from the lowest measured bitrate up.
    ///
    /// A camera layer that sent nothing for the silence of the meter is not offered. The
    /// choice then moves its receivers to a layer that still sends (`CALL-164`). The screen keeps
    /// its one layer: a still screen sends nothing for seconds, and its slot must hold.
    fn offered(&self, now: Instant) -> Vec<Offered> {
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
struct Member {
    id: Seq<Participant>,
    room: Validated<Room>,
    /// The sender index the relay signed into the admission of this participant. A chunk it
    /// sends under another index never leaves the SFU (`CALL-116`).
    sender: Seq<SenderIndex>,
    rtc: Rtc,
    /// The source addresses this participant reached the SFU from, oldest first, at most
    /// [`ROUTES_PER_PARTICIPANT`] (audit `N41`).
    sources: VecDeque<SocketAddr>,
    pending: Option<SdpPendingOffer>,
    tracks_in: Vec<TrackIn>,
    /// The fixed audio and video slots of this receiver, empty until its room carries a track
    /// of another participant.
    slots: Vec<Slot>,
    /// Whether the room carries a track of another participant, so the slots should open.
    wants_slots: bool,
    /// When the connection asks to be woken.
    wake: Instant,
    /// The clock of the last input, which stamps what the events of that input start.
    now: Instant,
    /// The congestion control of the downlink of this participant (`CALL-044`).
    congestion: Congestion,
    /// When this participant last spoke, from the audio level of its packets.
    spoke: Option<Instant>,
    /// When the current share of this participant started: the last start its page marked on
    /// the signalling socket (`CALL-106`). A still screen sends no packet for seconds, so no
    /// pause in the packets tells a share apart. A start may come before the screen section.
    shared: Option<Instant>,
    /// The senders whose video this receiver chose, and the one it shows large (`CALL-126`,
    /// `CALL-128`). Empty until its page chooses.
    choice: VideoChoice,
    /// Whether a track of this participant showed a layer the last choice did not know.
    new_layer: bool,
    /// Whether the congestion control of this participant lowered its target, or entered or
    /// left overuse, since the last choice.
    rechoose: bool,
    /// Whether the SFU wrote to this connection since its last drain: a packet, an answer, a
    /// new track to offer, or new rates.
    touched: bool,
    /// The datagrams that reached this connection since the last poll.
    inbox: Vec<(Instant, SocketAddr, Payload<Datagram>)>,
    /// The clock of a timer due since the last poll.
    due: Option<Instant>,
    /// The datagrams this connection sends.
    outbox: VecDeque<Transmit>,
    /// What the events of this connection ask of the others.
    events: VecDeque<Propagated>,
    /// An offer to send to this participant.
    offer: Option<SdpOffer>,
}

/// What one participant's output asks of the others.
#[expect(
    clippy::large_enum_variant,
    reason = "nearly every entry is a packet, and a box would allocate once per packet"
)]
enum Propagated {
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
    local: SocketAddr,
    issuer: Issuer<Participant>,
    members: Vec<Member>,
    signals: VecDeque<(Seq<Participant>, Signal)>,
    propagated: VecDeque<Propagated>,
    /// When the SFU next chooses the layers of every receiver.
    next_choice: Option<Instant>,
    /// The participant each source address reached last, so a datagram skips the search.
    routes: HashMap<SocketAddr, Seq<Participant>>,
    /// The participant each local ICE username fragment names, so a check from a new source
    /// finds its connection in one lookup (audit `N41`).
    ufrags: HashMap<Validated<Ufrag>, Seq<Participant>>,
    /// The most threads that run the connections of one poll.
    workers: Count<Threads>,
    /// The keyframes the layer choice asked of each layer of each track, and when. A layer
    /// is asked once per [`KEYFRAME_RETRY`], whatever the count of receivers that wait for it,
    /// or until a keyframe of it passes (`CALL-130`).
    keyframes_asked: Vec<(Feed, Instant)>,
}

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
    pub fn share_started(&mut self, now: Instant, id: Seq<Participant>) {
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
                self.propagate(p);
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
        // One keyframe of a layer serves every receiver that waits for it. So a layer is asked
        // once per retry, however many receivers page to its sender (`CALL-130`).
        self.keyframes_asked
            .retain(|(_, at)| now < *at + KEYFRAME_RETRY);
        for feed in asks {
            if self.keyframes_asked.iter().any(|(asked, _)| *asked == feed) {
                continue;
            }
            self.keyframes_asked.push((feed, now));
            self.propagated.push_back(Propagated::Keyframe(
                feed.source,
                feed.mid,
                Some(feed.layer),
                KeyframeRequestKind::Pli,
            ));
        }
    }

    /// Hands `p` to every participant it concerns.
    fn propagate(&mut self, p: Propagated) {
        let origin = match &p {
            Propagated::TrackOpen(id, ..) | Propagated::Packet(id, ..) => *id,
            Propagated::Keyframe(source, mid, layer, kind) => {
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

impl Member {
    /// Whether the connection has an input to read or something new to send.
    fn has_work(&self) -> bool {
        self.touched || self.due.is_some() || !self.inbox.is_empty()
    }

    /// Reads the datagrams and the timer of the connection, then sends what the SFU wrote to
    /// it. str0m keeps one received packet until the next poll, so each input is drained
    /// before the next.
    fn work(&mut self, local: SocketAddr) {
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
                // (audit `N25`).
                if packet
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
    fn request_keyframe(&mut self, mid: Mid, layer: Option<Layer>, kind: KeyframeRequestKind) {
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
    fn forward(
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

#[cfg(test)]
mod tests;
