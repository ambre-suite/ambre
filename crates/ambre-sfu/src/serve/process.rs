use super::*;

/// Where the SFU listens.
#[derive(Clone, Copy, Debug)]
pub struct Addresses {
    /// The TCP address of the signalling WebSocket.
    pub signal: SocketAddr,
    /// The UDP address of the media. It is the candidate each browser connects to, so it names
    /// an address the browsers reach, never an unspecified one.
    pub media: SocketAddr,
    /// The TCP address of the metrics, which neither listener above serves (`CALL-101`).
    pub metrics: SocketAddr,
}

/// Who the SFU admits, and the TURN servers it hands them.
#[derive(Debug)]
pub struct Admitting {
    /// The relay's public key, which signs every admission.
    pub key: AdmissionKey,
    /// The TURN servers, and the secret their credentials are minted under. `None` when the
    /// deployment runs none.
    pub turn: Option<TurnServers>,
    /// Who may read a scrape of the metrics listener (`CALL-153`).
    pub scrape: ScrapeAccess,
}

/// What a signalling session asks of the task that owns the SFU.
enum Command {
    /// A socket verified an admission: the media loop marks it spent, and answers whether no
    /// socket spent it before. Only then does the socket mint a TURN credential (audit `N39`).
    Spend {
        participant: FixedBytes<ParticipantPseudonym>,
        expires: ambre_core::Instant<UnixSec>,
        fresh: oneshot::Sender<Freshness>,
    },
    Join {
        room: Validated<Room>,
        participant: FixedBytes<ParticipantPseudonym>,
        member: FixedBytes<MemberPseudonym>,
        sender: Seq<SenderIndex>,
        expires: ambre_core::Instant<UnixSec>,
        offer: SdpOffer,
        signals: mpsc::Sender<Wire>,
        joined: oneshot::Sender<Seq<Participant>>,
    },
    Answer(Seq<Participant>, SdpAnswer),
    /// The participant's screen sender took a track: a share starts (`CALL-106`).
    Share(Seq<Participant>),
    /// The participant's screen sender gave its track up: its share stops.
    Unshare(Seq<Participant>),
    /// The participant chose the videos it receives (`CALL-126`).
    Videos(Seq<Participant>, VideoChoice),
    /// A later offer of the participant, which adds its screen section (`CALL-112`).
    Offer(Seq<Participant>, SdpOffer),
    /// A renewal of the participant's admission, verified: it keeps the seat while it names
    /// the seat (audit `N25`). The media loop answers whether it kept it.
    Renew(Seq<Participant>, Claims, oneshot::Sender<Renewal>),
    Leave(Seq<Participant>),
}

/// Binds both sockets, then serves until the signalling listener fails or the media loop ends.
///
/// # Errors
///
/// The I/O error of a bind, or of the signalling listener. An error too when the media loop
/// ends, a panic in it included: the process then exits, and its supervisor starts it again
/// (`CALL-177`).
pub async fn run(addresses: Addresses, admitting: Admitting) -> std::io::Result<()> {
    let udp = UdpSocket::bind(addresses.media).await?;
    let media = udp.local_addr()?;
    let listener = TcpListener::bind(addresses.signal).await?;
    let metrics = TcpListener::bind(addresses.metrics).await?;
    let scrape = crate::metrics::router(admitting.scrape.clone());
    tokio::spawn(async move { axum::serve(metrics, scrape).await });
    let (commands, inbox) = mpsc::channel(64);
    let app = Router::new().route("/call", get(upgrade)).with_state(Gate {
        commands,
        admitting: Arc::new(admitting),
        waiting: Arc::default(),
    });
    let media = tokio::spawn(media_loop(udp, media, inbox));
    let serving = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    );
    first_end(serving.into_future(), media).await
}

/// Serves until `serving` ends or the media loop `media` ends, whichever comes first. The
/// handle of the loop is held. A panic in it ends the process, which no longer stays up with
/// no loop to serve a seat (`CALL-177`).
pub(super) async fn first_end(
    serving: impl std::future::Future<Output = std::io::Result<()>>,
    media: tokio::task::JoinHandle<()>,
) -> std::io::Result<()> {
    tokio::select! {
        served = serving => served,
        ended = media => Err(std::io::Error::other(match ended {
            Err(e) if e.is_panic() => "the media loop panicked",
            _ => "the media loop ended",
        })),
    }
}

/// How many datagrams one turn of the media loop reads.
enum Datagrams {}

impl NarrowCount for Datagrams {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("DatagramCount");
}

/// Whether an admission opened a socket before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Freshness {
    /// A socket spent the admission already: it serves this one nothing.
    Spent,
    /// No socket spent it before: this socket holds it now.
    Fresh,
}

/// What a verified renewal did to the seat of its socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Renewal {
    /// The renewal names another seat, or the seat ended: it keeps nothing.
    Ignored,
    /// The renewal names the seat, which lives to its expiry now.
    Kept,
}

/// The most datagrams one turn of the media loop reads before it polls the SFU.
const BATCH: Count<Datagrams> = Count::new(64);

/// How often the media loop ends the seats whose admission expired with no renewal. An
/// admission expires on a whole Unix second, so a finer sweep ends no seat sooner.
const EXPIRY_SWEEP: Duration = Duration::from_secs(1);

/// Owns the SFU: reads the socket and the commands, and sends what the SFU answers.
async fn media_loop(udp: UdpSocket, media: SocketAddr, mut inbox: mpsc::Receiver<Command>) {
    let mut sfu = Sfu::new(media);
    let mut sessions: Vec<Session> = Vec::new();
    // Every participant pseudonym a socket spent, until its admission expires. A token whose
    // socket closed serves no other socket: one admission seats one connection (`CALL-117`).
    let mut spent: Vec<(
        FixedBytes<ParticipantPseudonym>,
        ambre_core::Instant<UnixSec>,
    )> = Vec::new();
    let mut buf = vec![0; 2000];
    let mut sweep = Instant::now();
    let mut behind: Vec<Seq<Participant>> = Vec::new();
    loop {
        if Instant::now() >= sweep {
            sweep = Instant::now() + EXPIRY_SWEEP;
            expire(&mut sfu, &mut sessions, unix_now());
        }
        let wake = sfu.poll(Instant::now(), |t| {
            // UDP may drop a datagram anyway: a full socket buffer drops it here instead.
            let sent = udp.try_send_to(&t.contents, t.destination);
            SFU.datagrams.inc(if sent.is_ok() {
                Direction::Out
            } else {
                Direction::Dropped
            });
        });
        while let Some((id, signal)) = sfu.poll_signal() {
            let Some(session) = sessions.iter().find(|s| s.id == id) else {
                continue;
            };
            let wire = match signal {
                Signal::Offer(offer) => {
                    Validated::<SessionDescription>::parse(offer.to_sdp_string())
                        .ok()
                        .map(Wire::Offer)
                }
                Signal::TakenOver => Some(Wire::Unshared),
                Signal::ScreenEnded => Some(Wire::ShareStopped),
            };
            if let Some(wire) = wire
                && queue(&session.signals, wire) == Queued::Behind
            {
                behind.push(id);
            }
        }
        end(&mut sfu, &mut sessions, &behind);
        behind.clear();
        tokio::select! {
            read = udp.recv_from(&mut buf) => {
                if let Ok((n, source)) = read
                    && let Some(datagram) = buf.get(..n)
                {
                    SFU.datagrams.inc(Direction::In);
                    sfu.receive(Instant::now(), source, Payload::new(datagram.to_vec()));
                }
                // Every datagram already queued goes in before one poll, so the cost of a
                // poll spreads over a batch.
                for _ in 0..BATCH.get() {
                    let Ok((n, source)) = udp.try_recv_from(&mut buf) else {
                        break;
                    };
                    if let Some(datagram) = buf.get(..n) {
                        SFU.datagrams.inc(Direction::In);
                        sfu.receive(Instant::now(), source, Payload::new(datagram.to_vec()));
                    }
                }
            }
            command = inbox.recv() => match command {
                Some(Command::Spend { participant, expires, fresh }) => {
                    // One admission serves one socket: a second socket under it, after the
                    // first closed too, reads nothing (`CALL-117`, audit `N39`).
                    let now = unix_now();
                    spent.retain(|(_, until)| *until >= now);
                    let answer = if spent.iter().any(|(p, _)| *p == participant) {
                        Freshness::Spent
                    } else {
                        spent.push((participant, expires));
                        Freshness::Fresh
                    };
                    let _ = fresh.send(answer);
                }
                Some(Command::Join { room, participant, member, sender, expires, offer, signals, joined }) => {
                    // The socket spent its admission before it sent the offer, so the cap
                    // alone refuses here. A refusal drops `joined`, which closes the socket.
                    // One seat per member: a later join of the member ends the older seat,
                    // so a member who rejoins holds no stale seat (audit `N25`).
                    let older: Vec<Seq<Participant>> = sessions
                        .iter()
                        .filter(|s| s.room == room && s.member == member)
                        .map(|s| s.id)
                        .collect();
                    end(&mut sfu, &mut sessions, &older);
                    let in_room = Count::<CallParticipants>::of(
                        sessions.iter().filter(|s| s.room == room).count(),
                    );
                    if in_room < PARTICIPANT_CAP
                        && let Ok((id, answer)) = sfu.join(Instant::now(), room.clone(), sender, offer)
                    {
                        if let Ok(answer) = Validated::<SessionDescription>::parse(answer.to_sdp_string()) {
                            let _ = signals.try_send(Wire::Answer(answer));
                        }
                        let _ = joined.send(id);
                        sessions.push(Session { id, room, participant, member, sender, expires, signals });
                        SFU.admissions.inc(Admission::Seated);
                    } else {
                        SFU.admissions.inc(Admission::Full);
                    }
                    occupancy(&sessions);
                }
                Some(Command::Renew(id, claims, kept)) => {
                    // A renewal keeps the seat it names alone. One for another room,
                    // participant, member or sender index keeps nothing (audit `N25`).
                    let mut renewal = Renewal::Ignored;
                    if let Some(session) = sessions.iter_mut().find(|s| s.id == id && s.renewed_by(&claims)) {
                        renewal = Renewal::Kept;
                        session.expires = session.expires.max(claims.expires);
                        // The token of a renewal admits the participant too: it stays spent
                        // while it is valid, so it seats no second connection (`CALL-117`).
                        for (p, until) in &mut spent {
                            if *p == claims.participant {
                                *until = (*until).max(claims.expires);
                            }
                        }
                    }
                    let _ = kept.send(renewal);
                }
                Some(Command::Answer(id, answer)) => sfu.accept_answer(id, answer),
                Some(Command::Share(id)) => sfu.share_started(Instant::now(), id),
                Some(Command::Unshare(id)) => sfu.share_stopped(id),
                Some(Command::Videos(id, choice)) => sfu.choose_videos(id, choice),
                Some(Command::Offer(id, offer)) => {
                    let answer = sfu.accept_offer(id, offer).and_then(|answer| {
                        Validated::<SessionDescription>::parse(answer.to_sdp_string()).ok()
                    });
                    if let (Some(answer), Some(session)) =
                        (answer, sessions.iter().find(|s| s.id == id))
                        && queue(&session.signals, Wire::Answer(answer)) == Queued::Behind
                    {
                        end(&mut sfu, &mut sessions, &[id]);
                    }
                }
                Some(Command::Leave(id)) => {
                    sfu.leave(id);
                    sessions.retain(|s| s.id != id);
                    occupancy(&sessions);
                }
                None => return,
            },
            () = tokio::time::sleep_until(wake.min(sweep).into()) => {}
        }
        sfu.tick(Instant::now());
    }
}

/// Where a message the media loop hands a seat went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Queued {
    /// In the queue of the seat's socket.
    Sent,
    /// Nowhere: the queue is full, and the seat loses its seat.
    Behind,
    /// Nowhere: the socket closed already.
    Gone,
}

/// Queues `wire` to a seat's socket, and never waits. A socket that fell a whole queue behind
/// answers [`Queued::Behind`], and the media loop ends its seat (`CALL-175`).
pub(super) fn queue(signals: &mpsc::Sender<Wire>, wire: Wire) -> Queued {
    match signals.try_send(wire) {
        Ok(()) => Queued::Sent,
        Err(mpsc::error::TrySendError::Full(_)) => Queued::Behind,
        Err(mpsc::error::TrySendError::Closed(_)) => Queued::Gone,
    }
}

/// Ends the seats whose admission expired before `now` with no renewal (audit `N25`).
fn expire(sfu: &mut Sfu, sessions: &mut Vec<Session>, now: ambre_core::Instant<UnixSec>) {
    let expired: Vec<Seq<Participant>> = sessions
        .iter()
        .filter(|s| s.expires < now)
        .map(|s| s.id)
        .collect();
    end(sfu, sessions, &expired);
}

/// Ends the seats `ids`. The connection drops, and so does the way to the signalling of
/// each, which closes its socket.
fn end(sfu: &mut Sfu, sessions: &mut Vec<Session>, ids: &[Seq<Participant>]) {
    if ids.is_empty() {
        return;
    }
    for id in ids {
        sfu.leave(*id);
    }
    sessions.retain(|s| !ids.contains(&s.id));
    occupancy(sessions);
}

/// Sets the two gauges of occupancy from the sessions the media loop serves.
fn occupancy(sessions: &[Session]) {
    SFU.participants.set(Whole::All, Count::of(sessions.len()));
    let mut rooms: Vec<&Validated<Room>> = sessions.iter().map(|s| &s.room).collect();
    rooms.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
    rooms.dedup_by(|a, b| a.as_str() == b.as_str());
    SFU.rooms.set(Whole::All, Count::of(rooms.len()));
}

/// One connection the media loop serves: what the SFU knows of a participant, its
/// pseudonyms alone (`ZK-023`).
struct Session {
    id: Seq<Participant>,
    room: Validated<Room>,
    participant: FixedBytes<ParticipantPseudonym>,
    member: FixedBytes<MemberPseudonym>,
    sender: Seq<SenderIndex>,
    /// When the last admission of the seat expires. The media loop ends the seat past it.
    expires: ambre_core::Instant<UnixSec>,
    signals: mpsc::Sender<Wire>,
}

impl Session {
    /// Whether `claims` renew this seat: the same room, participant, member and sender.
    fn renewed_by(&self, claims: &Claims) -> bool {
        room_of(&claims.room).is_some_and(|room| room == self.room)
            && claims.participant == self.participant
            && claims.member == self.member
            && claims.sender == self.sender
    }
}

/// What the signalling sessions share: the way to the media loop, and the admission.
#[derive(Clone)]
struct Gate {
    commands: mpsc::Sender<Command>,
    admitting: Arc<Admitting>,
    /// The sockets that wait for their admission (`CALL-173`).
    waiting: Arc<std::sync::Mutex<Waiting>>,
}

/// How long an open socket may wait for its admission, and then for its offer (audit `N39`).
/// A page sends its admission as the socket opens, so a few seconds hold a slow link
/// (`CALL-173`).
pub(super) const ADMISSION_DEADLINE: Duration = Duration::from_secs(5);

/// The largest message, and the largest frame, the signalling socket reads (audit `N39`). It
/// holds an offer at the cap of a session description, each of its bytes escaped once in JSON.
/// Past it the socket closes, so one socket holds that much of the SFU at most.
pub const SIGNAL_MESSAGE_MAX: Count<Octets> =
    Count::new(SESSION_DESCRIPTION_MAX.get().saturating_mul(2));

/// Opens the signalling session of one browser, under the message bound. A socket past the
/// bound of the sockets that wait for their admission is refused before it opens
/// (`CALL-173`).
async fn upgrade(
    ws: WebSocketUpgrade,
    State(gate): State<Gate>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let Some(place) = WaitingPlace::take(&gate.waiting, client_address(peer, &headers)) else {
        SFU.admissions.inc(Admission::Refused);
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let max = SIGNAL_MESSAGE_MAX.saturating_len().to_usize();
    ws.max_message_size(max)
        .max_frame_size(max)
        .on_upgrade(move |socket| session(socket, gate, place))
}

/// The instant of the wall clock, in Unix seconds, which an admission expires on.
pub(super) fn unix_now() -> ambre_core::Instant<UnixSec> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(ambre_core::Instant::EPOCH, |d| {
            ambre_core::Instant::after_epoch(TimeSpan::from_duration(d))
        })
}

/// The room of a call on the SFU: its pseudonym, in hex, which the room rule admits.
fn room_of(room: &FixedBytes<RoomPseudonym>) -> Option<Validated<Room>> {
    Validated::parse(room.to_hex()).ok()
}

/// The text of the next message of `socket` as a [`Wire`], or `None` once it closes.
async fn next_wire(socket: &mut WebSocket) -> Option<Option<Wire>> {
    match socket.recv().await? {
        Ok(Message::Text(text)) => Some(serde_json::from_str(text.as_str()).ok()),
        Ok(Message::Close(_)) | Err(_) => None,
        Ok(_) => Some(None),
    }
}

/// Sends `wire` on `socket` as JSON text. Answers whether it left.
async fn send_wire(socket: &mut WebSocket, wire: &Wire) -> bool {
    match serde_json::to_string(wire) {
        Ok(text) => socket.send(Message::Text(text.into())).await.is_ok(),
        Err(_) => false,
    }
}

/// One browser's signalling: its admission, the TURN servers, its offer, then the SFU's
/// offers and its answers. A socket without a valid admission closes before the SFU reads an
/// offer.
async fn session(mut socket: WebSocket, gate: Gate, place: WaitingPlace) {
    let first = tokio::time::timeout(ADMISSION_DEADLINE, next_wire(&mut socket)).await;
    let Ok(Some(Some(Wire::Admission(token)))) = first else {
        SFU.admissions.inc(Admission::Refused);
        return;
    };
    let Ok(admission) = gate.admitting.key.admit(&token, unix_now()) else {
        SFU.admissions.inc(Admission::Refused);
        return;
    };
    let Some(room) = room_of(&admission.room) else {
        SFU.admissions.inc(Admission::Refused);
        return;
    };
    // The socket spends the admission before the SFU mints a credential. A second socket
    // under it gets no TURN credential, and holds no unfinished message (audit `N39`).
    let (fresh, answer) = oneshot::channel();
    let spend = Command::Spend {
        participant: admission.participant,
        expires: admission.expires,
        fresh,
    };
    if gate.commands.send(spend).await.is_err() || answer.await != Ok(Freshness::Fresh) {
        SFU.admissions.inc(Admission::Refused);
        return;
    }
    // The socket holds a spent admission: it waits no more (`CALL-173`).
    drop(place);
    let minted = unix_now();
    // When the last credential the socket read expires. A renewal near it mints a fresh one.
    let mut held = gate.admitting.turn.as_ref().map(|turn| turn.expiry(minted));
    let ice = gate
        .admitting
        .turn
        .iter()
        .map(|turn| turn.credential(admission.participant, minted))
        .collect();
    if !send_wire(&mut socket, &Wire::Ice(ice)).await {
        return;
    }
    // An admitted socket that sends no offer within the deadline closes (audit `N39`).
    let offered = tokio::time::timeout(ADMISSION_DEADLINE, next_wire(&mut socket)).await;
    let Ok(Some(Some(Wire::Offer(offer)))) = offered else {
        return;
    };
    let Ok(offer) = SdpOffer::from_sdp_string(offer.as_str()) else {
        return;
    };
    let commands = gate.commands;
    let admitting = gate.admitting;
    let (signals, mut outbox) = mpsc::channel(SIGNAL_QUEUE);
    let (joined, id) = oneshot::channel();
    let join = Command::Join {
        room,
        participant: admission.participant,
        member: admission.member,
        sender: admission.sender,
        expires: admission.expires,
        offer,
        signals,
        joined,
    };
    if commands.send(join).await.is_err() {
        return;
    }
    let Ok(id) = id.await else {
        return;
    };
    let mut budget = SignalBudget::new(Instant::now());
    loop {
        tokio::select! {
            out = outbox.recv() => {
                let Some(text) = out.and_then(|w| serde_json::to_string(&w).ok()) else {
                    break;
                };
                if socket.send(Message::Text(text.into())).await.is_err() {
                    break;
                }
            }
            read = next_wire(&mut socket) => match read {
                // A seat past its budget of messages closes: one participant never holds the
                // loop of every room (`CALL-174`).
                Some(_) if budget.spend(Instant::now()) == Spent::Over => break,
                Some(Some(Wire::Answer(answer))) => {
                    let Ok(answer) = SdpAnswer::from_sdp_string(answer.as_str()) else {
                        continue;
                    };
                    if commands.send(Command::Answer(id, answer)).await.is_err() {
                        break;
                    }
                }
                // A renewal verifies as the first admission did. A forged or expired one
                // keeps nothing, and the seat ends when its last admission expires.
                Some(Some(Wire::Admission(token))) => {
                    let Ok(claims) = admitting.key.admit(&token, unix_now()) else {
                        continue;
                    };
                    let (kept, renewal) = oneshot::channel();
                    if commands.send(Command::Renew(id, claims, kept)).await.is_err() {
                        break;
                    }
                    // A renewal that kept the seat answers a fresh credential once the last
                    // one nears its expiry, under the pseudonym of the seat (`CALL-154`).
                    let kept = renewal.await == Ok(Renewal::Kept);
                    let now = unix_now();
                    let fresh = match (admitting.turn.as_ref(), held) {
                        (Some(turn), Some(last)) if kept && turn.is_due(last, now) => {
                            held = Some(turn.expiry(now));
                            Some(turn.credential(admission.participant, now))
                        }
                        _ => None,
                    };
                    if let Some(fresh) = fresh
                        && !send_wire(&mut socket, &Wire::Ice(vec![fresh])).await
                    {
                        break;
                    }
                }
                Some(Some(Wire::Share)) => {
                    if commands.send(Command::Share(id)).await.is_err() {
                        break;
                    }
                }
                Some(Some(Wire::ShareStopped)) => {
                    if commands.send(Command::Unshare(id)).await.is_err() {
                        break;
                    }
                }
                Some(Some(Wire::Videos(choice))) => {
                    if commands.send(Command::Videos(id, choice)).await.is_err() {
                        break;
                    }
                }
                Some(Some(Wire::Offer(offer))) => {
                    let Ok(offer) = SdpOffer::from_sdp_string(offer.as_str()) else {
                        continue;
                    };
                    if commands.send(Command::Offer(id, offer)).await.is_err() {
                        break;
                    }
                }
                Some(_) => {}
                None => break,
            },
        }
    }
    let _ = commands.send(Command::Leave(id)).await;
}
