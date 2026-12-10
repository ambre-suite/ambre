//! Two browsers in one call, through the SFU binary (`ambre-spec-call-media.md`).
//!
//! The belt starts the `ambre-sfu` binary on free ports, and serves one test page. The belt
//! signs each admission in the place of the relay. The page hands it to the SFU and opens the
//! fake camera and microphone of the engine. It sends both tracks to the SFU, and plays back what
//! the SFU forwards. The test reads the decoder counters through `getStats()`, as
//! the engine reports them, and reaches no internal state of the SFU.
//!
//! The page is a test fixture, not the call client: the client seals each chunk in a worker,
//! and this page seals nothing. The SFU forwards a frame start only under a chunk header that
//! names the seat of its admission (`CALL-116`, `CALL-140`). So the page writes that header,
//! in the clear, where the receiver reads one, and strips it from what it receives.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use axum::Router;
use axum::response::Html;
use axum::routing::get;

/// The test page. It joins the room the query names on the SFU the query names, then keeps
/// its counters in `window.callStats()`.
const PAGE: &str = r#"<!doctype html>
<meta charset="utf-8">
<title>call belt</title>
<body>
<script>
const query = new URLSearchParams(location.search);
window.joinedAt = Date.now();
// The peer connection exists once the SFU has answered the admission with its TURN servers.
let pc = null;
window.callState = 'starting';
window.callError = null;
window.beeps = [];
window.heard = [];
window.firstPicture = null;
window.firstAudio = null;
// Writes the chunk header of seat 0 into each frame it sends, where the receiver reads one.
// That is past the clear prefix of a VP8 frame, and at the start of an Opus frame. It strips
// the header from each frame it receives, so the decoder reads the frame the encoder wrote.
// `forge` names another sender index for the header, as a member who forges a chunk does.
const framing = URL.createObjectURL(new Blob([`
onrtctransform = (event) => {
  const { side, kind, index } = event.transformer.options;
  const header = new Uint8Array(9);
  header[0] = 0xff;
  // The key identifier: the sender index in bits 2 to 15, the track in bits 0 and 1.
  header[7] = (index >> 6) & 0xff;
  header[8] = ((index & 0x3f) << 2) | (kind === 'video' ? 1 : 0);
  event.transformer.readable.pipeThrough(new TransformStream({
    transform(frame, out) {
      const data = new Uint8Array(frame.data);
      const at = kind === 'video' ? (frame.type === 'key' ? 10 : 1) : 0;
      let framed;
      if (side === 'send') {
        framed = new Uint8Array(data.length + 9);
        framed.set(data.subarray(0, at));
        framed.set(header, at);
        framed.set(data.subarray(at), at + 9);
      } else {
        if (data.length < at + 9) return;
        framed = new Uint8Array(data.length - 9);
        framed.set(data.subarray(0, at));
        framed.set(data.subarray(at + 9), at);
      }
      frame.data = framed.buffer;
      out.enqueue(frame);
    },
  })).pipeTo(event.transformer.writable);
};
`], { type: 'text/javascript' }));
const framer = new Worker(framing);
const index = Number(query.get('forge') || 0);
const frame = (side, kind) => new RTCRtpScriptTransform(framer, { side, kind, index });
// Hears the onset of each tone in a remote audio track, by its peak.
const listen = (track) => {
  const ac = new AudioContext();
  const src = ac.createMediaStreamSource(new MediaStream([track]));
  const an = ac.createAnalyser();
  an.fftSize = 256;
  src.connect(an);
  const buf = new Float32Array(an.fftSize);
  let loud = false;
  setInterval(() => {
    an.getFloatTimeDomainData(buf);
    let peak = 0;
    for (const v of buf) peak = Math.max(peak, Math.abs(v));
    if (!loud && peak > 0.3) { loud = true; window.heard.push(Date.now()); }
    if (loud && peak < 0.05) loud = false;
  }, 2);
};
const onTrack = (e) => {
  e.receiver.transform = frame('recv', e.track.kind);
  const el = document.createElement(e.track.kind === 'video' ? 'video' : 'audio');
  el.autoplay = true;
  el.muted = true;
  el.srcObject = new MediaStream([e.track]);
  document.body.appendChild(el);
  if (e.track.kind === 'audio' && query.get('beep')) listen(e.track);
};
window.callStats = async () => {
  const out = { samples: null, packets: 0, video: 0, sent: 0, state: pc && pc.connectionState, relay: null,
    local: null, restarts: window.restarts };
  if (!pc) return out;
  const stats = await pc.getStats();
  stats.forEach((s) => {
    // The pair the transport selected. Chrome leaves `nominated` unset on the pair an ICE-lite
    // peer was nominated on, so the pair's own flag cannot name it.
    // Firefox reports no transport, and flags the pair it nominated instead.
    const pair = (s.type === 'transport' && stats.get(s.selectedCandidatePairId))
      || (s.type === 'candidate-pair' && s.nominated && s);
    if (pair && pair.state === 'succeeded') {
      const local = stats.get(pair.localCandidateId);
      if (local) {
        out.relay = local.candidateType + '/' + (local.relayProtocol || local.protocol);
        out.local = local.address + ':' + local.port;
      }
    }
    if (s.type === 'outbound-rtp') out.sent += s.packetsSent || 0;
    if (s.type !== 'inbound-rtp') return;
    if (s.kind === 'audio' && s.jitterBufferEmittedCount) out.audioBuffer = 1000 * s.jitterBufferDelay / s.jitterBufferEmittedCount;
    if (s.kind === 'audio') out.audioDetail = { jitter: s.jitter, lost: s.packetsLost, nack: s.nackCount, target: s.jitterBufferTargetDelay / (s.jitterBufferEmittedCount || 1) * 1000, minimum: s.jitterBufferMinimumDelay / (s.jitterBufferEmittedCount || 1) * 1000, accel: s.removedSamplesForAcceleration, decel: s.insertedSamplesForDeceleration, concealed: s.concealedSamples, received: s.totalSamplesReceived };
    if (s.kind === 'video') out.video += s.framesDecoded || 0;
    if (s.kind === 'audio') {
      out.packets += s.packetsReceived || 0;
      // Samples the decoder produced, without the ones it concealed.
      if (s.totalSamplesReceived !== undefined) {
        out.samples = (out.samples || 0) + s.totalSamplesReceived - (s.concealedSamples || 0);
      }
    }
  });
  return out;
};
// The first decoded picture and the first audio packet, from the join on.
const watch = setInterval(async () => {
  const s = await window.callStats();
  if (window.firstPicture === null && s.video > 0) window.firstPicture = Date.now() - window.joinedAt;
  if (window.firstAudio === null && s.packets > 0) window.firstAudio = Date.now() - window.joinedAt;
  if (window.firstPicture !== null && window.firstAudio !== null) clearInterval(watch);
}, 20);
// `beep` replaces the microphone with a tone of 80 ms every second. It keeps the send time of
// each onset, so the other page measures mouth to ear.
const tone = () => {
  const ac = new AudioContext();
  const osc = ac.createOscillator();
  osc.frequency.value = 1000;
  const gain = ac.createGain();
  gain.gain.value = 0;
  osc.connect(gain);
  const dest = ac.createMediaStreamDestination();
  gain.connect(dest);
  osc.start();
  setInterval(() => {
    const at = ac.currentTime + 0.05;
    gain.gain.setValueAtTime(0.8, at);
    gain.gain.setValueAtTime(0, at + 0.08);
    window.beeps.push(Date.now() + (at - ac.currentTime) * 1000);
  }, 1000);
  return dest.stream.getAudioTracks()[0];
};
(async () => {
  try {
    const media = await navigator.mediaDevices.getUserMedia({ audio: true, video: true });
    if (query.get('beep')) {
      media.removeTrack(media.getAudioTracks()[0]);
      media.addTrack(tone());
    }
    const ws = new WebSocket(query.get('sfu'));
    // One message at a time: an offer of the SFU waits for the answer before it.
    let chain = Promise.resolve();
    let iced;
    const ice = new Promise((ok) => { iced = ok; });
    // A later credential of the SFU restarts ICE, as the call client does (`CALL-156`):
    // 'due' until the offer leaves, 'offered' until its answer lands. An offer of the SFU
    // that crosses it rolls it back, so it leaves again after the answer.
    let restart = 'settled';
    window.restarts = 0;
    const config = (servers) => (query.get('turn')
      ? { iceServers: servers, iceTransportPolicy: 'relay' } : {});
    const restartIce = async () => {
      if (restart !== 'due' || pc.signalingState !== 'stable') return;
      await pc.setLocalDescription(await pc.createOffer({ iceRestart: true }));
      restart = 'offered';
      ws.send(JSON.stringify({ offer: pc.localDescription.sdp }));
    };
    ws.onmessage = (m) => {
      const msg = JSON.parse(m.data);
      chain = chain.then(async () => {
        if (msg.ice !== undefined && pc === null) {
          iced(msg.ice);
        } else if (msg.ice !== undefined) {
          pc.setConfiguration(config(msg.ice));
          restart = 'due';
          await restartIce();
        } else if (msg.answer !== undefined) {
          await pc.setRemoteDescription({ type: 'answer', sdp: msg.answer });
          if (restart === 'offered') { restart = 'settled'; window.restarts += 1; }
        } else if (msg.offer !== undefined) {
          if (restart === 'offered') restart = 'due';
          await pc.setRemoteDescription({ type: 'offer', sdp: msg.offer });
          await pc.setLocalDescription(await pc.createAnswer());
          ws.send(JSON.stringify({ answer: pc.localDescription.sdp }));
          await restartIce();
        }
      }).catch((e) => { window.callError = String(e); });
    };
    await new Promise((ok, fail) => { ws.onopen = ok; ws.onerror = fail; });
    // The admission the relay would issue, then the TURN servers the SFU minted a credential
    // for. `turn` makes the page gather relay candidates alone, as a network that opens TCP on
    // port 443 alone allows.
    ws.send(JSON.stringify({ admission: query.get('admission') }));
    const servers = await ice;
    pc = new RTCPeerConnection(config(servers));
    // The renewals the relay would send, one every `every` ms. The SFU keeps the seat, and
    // answers a fresh TURN credential once the last one nears its expiry.
    const renewals = (query.get('renewals') || '').split(',').filter((t) => t);
    renewals.forEach((token, k) => setTimeout(() => {
      if (ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify({ admission: token }));
    }, (k + 1) * Number(query.get('every') || 0)));
    pc.ontrack = onTrack;
    media.getTracks().forEach((t) => {
      pc.addTrack(t, media).transform = frame('send', t.kind);
    });
    await pc.setLocalDescription(await pc.createOffer());
    ws.send(JSON.stringify({ offer: pc.localDescription.sdp }));
    window.callState = 'offered';
  } catch (e) {
    window.callError = String(e);
  }
})();
</script>
"#;

/// A free local port of TCP.
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .expect("a free local port")
}

/// The SFU binary: `BELT_SFU`, or the debug build of the workspace.
fn binary() -> String {
    std::env::var("BELT_SFU").unwrap_or_else(|_| {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/debug/ambre-sfu")
            .display()
            .to_string()
    })
}

/// One running SFU process, killed when the test ends.
pub struct Sfu {
    /// The WebSocket address of its signalling, on a port of its own.
    pub signal: String,
    /// The UDP port of its media, the one peer of every page (`CALL-009`).
    pub media_port: u16,
    /// The key the belt signs admissions with, in the place of the relay's. Drawn per run.
    relay: ed25519_dalek::SigningKey,
    process: Child,
}

/// 32 bytes from the generator of the OS.
fn drawn<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).expect("the generator of the OS");
    bytes
}

impl Sfu {
    /// Starts the SFU, and waits until its signalling port accepts a connection. With `turn`,
    /// the SFU mints credentials for that TURN server under its secret.
    pub async fn start(turn: Option<&Turn>) -> Self {
        Self::start_on(turn, std::net::Ipv4Addr::LOCALHOST.into()).await
    }

    /// As [`Sfu::start`], with its media on `media`: an address of the machine that a phone on
    /// the same network reaches. The signalling stays on the loopback, behind the proof host.
    pub async fn start_on(turn: Option<&Turn>, media: std::net::IpAddr) -> Self {
        Self::launch(turn, media, &[]).await
    }

    /// As [`Sfu::start`] with `turn`, each credential valid for `lifetime` and renewed
    /// `margin` before its expiry, so a test crosses an expiry within its run.
    pub async fn start_lasting(turn: &Turn, lifetime: Duration, margin: Duration) -> Self {
        let env = [
            ("SFU_TURN_LIFETIME", lifetime.as_secs().to_string()),
            ("SFU_TURN_MARGIN", margin.as_secs().to_string()),
        ];
        Self::launch(Some(turn), std::net::Ipv4Addr::LOCALHOST.into(), &env).await
    }

    /// Starts the SFU with its media on `media`, and the variables `env` besides its own.
    async fn launch(
        turn: Option<&Turn>,
        media: std::net::IpAddr,
        env: &[(&'static str, String)],
    ) -> Self {
        let signal_port = free_port();
        let media_port = std::net::UdpSocket::bind((media, 0))
            .and_then(|s| s.local_addr())
            .map(|a| a.port())
            .expect("a free port on the media address");
        let relay = ed25519_dalek::SigningKey::from_bytes(&drawn());
        let mut command = Command::new(binary());
        command.envs(env.iter().map(|(k, v)| (*k, v.as_str())));
        if let Some(turn) = turn {
            command
                .env("SFU_TURN_URLS", &turn.url)
                .env("SFU_TURN_SECRET", &turn.secret);
        }
        let process = command
            .env("SFU_SIGNAL_ADDR", format!("127.0.0.1:{signal_port}"))
            // Each SFU of a parallel run scrapes on a port of its own.
            .env("SFU_METRICS_ADDR", "127.0.0.1:0")
            .env(
                "SFU_MEDIA_ADDR",
                std::net::SocketAddr::from((media, media_port)).to_string(),
            )
            .env(
                "SFU_ADMISSION_KEY",
                hex::encode(relay.verifying_key().as_bytes()),
            )
            .stdout(Stdio::null())
            .stderr(if std::env::var_os("BELT_VERBOSE").is_some() {
                Stdio::inherit()
            } else {
                Stdio::null()
            })
            .spawn()
            .expect("start the SFU: run `cargo build -p ambre-sfu`, or set BELT_SFU");
        let deadline = Instant::now() + Duration::from_secs(20);
        while tokio::net::TcpStream::connect(("127.0.0.1", signal_port))
            .await
            .is_err()
        {
            assert!(Instant::now() < deadline, "the SFU did not listen");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Self {
            signal: format!("ws://127.0.0.1:{signal_port}/call"),
            media_port,
            relay,
            process,
        }
    }

    /// The variables that make a relay issue the admissions of this SFU. They are the seed of
    /// the key it signs them with, and the address it names.
    pub fn relay_env(&self) -> [(&'static str, String); 2] {
        self.relay_env_at(&self.signal)
    }

    /// As [`Sfu::relay_env`], with the address `url` in the place of the signalling port. A
    /// proof host serves the signalling of the SFU under an address of its own.
    pub fn relay_env_at(&self, url: &str) -> [(&'static str, String); 2] {
        [
            ("CALL_ADMISSION_SEED", hex::encode(self.relay.to_bytes())),
            ("CALL_SFU_URL", url.to_owned()),
        ]
    }

    /// An admission to `room` for a fresh participant, signed as the relay signs one.
    pub fn admission(&self, room: [u8; 16]) -> String {
        use ed25519_dalek::Signer;
        let admission = ambre_protocol::signaling::Admission {
            room: ambre_core::FixedBytes::from_array(room),
            participant: ambre_core::FixedBytes::from_array(drawn()),
            // Each admission seats a member of its own, so no join ends another seat.
            member: ambre_core::FixedBytes::from_array(drawn()),
            // The page writes this index into the chunk header of each frame it sends.
            sender: ambre_core::Seq::new(0),
            // No relay renews it, so it outlives the longest run of the belt: the SFU ends
            // a seat whose admission expired (audit `N25`).
            expires: ambre_core::Instant::new(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .expect("a clock after 1970")
                    .as_secs()
                    + 3600,
            ),
        };
        let signed = admission.signed_bytes().expect("an admission encodes");
        let signature = self.relay.sign(signed.as_bytes()).to_bytes();
        let token = admission
            .token(&ambre_core::FixedBytes::from_array(signature))
            .expect("a token encodes");
        serde_json::to_value(&token)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .expect("a token is text")
    }

    /// An admission to `room` for a fresh participant, then `count` renewals of its seat, one
    /// every `every`. The first expires after three periods, and each renewal one period
    /// later, as the heartbeats of the relay issue them.
    pub fn renewed(&self, room: [u8; 16], count: u32, every: Duration) -> Vec<String> {
        use ed25519_dalek::Signer;
        let participant = ambre_core::FixedBytes::from_array(drawn());
        let member = ambre_core::FixedBytes::from_array(drawn());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("a clock after 1970");
        (0..=count)
            .map(|k| {
                let admission = ambre_protocol::signaling::Admission {
                    room: ambre_core::FixedBytes::from_array(room),
                    participant,
                    member,
                    sender: ambre_core::Seq::new(0),
                    expires: ambre_core::Instant::new((now + every * (3 + k)).as_secs()),
                };
                let signed = admission.signed_bytes().expect("an admission encodes");
                let signature = self.relay.sign(signed.as_bytes()).to_bytes();
                let token = admission
                    .token(&ambre_core::FixedBytes::from_array(signature))
                    .expect("a token encodes");
                serde_json::to_value(&token)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .expect("a token is text")
            })
            .collect()
    }

    /// The page URL that joins `room` on this SFU, then renews its seat `count` times, one
    /// every `every`.
    pub fn renewed_page(&self, page: &str, room: [u8; 16], count: u32, every: Duration) -> String {
        let tokens = self.renewed(room, count, every);
        let (first, renewals) = tokens.split_first().expect("a first admission");
        format!(
            "{page}?sfu={}&admission={first}&renewals={}&every={}",
            self.signal,
            renewals.join(","),
            every.as_millis()
        )
    }

    /// The page URL that joins `room` on this SFU, with a fresh admission.
    pub fn page(&self, page: &str, room: [u8; 16]) -> String {
        format!(
            "{page}?sfu={}&admission={}",
            self.signal,
            self.admission(room)
        )
    }
}

impl Drop for Sfu {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// Serves the test page on a free port, and answers its root URL.
pub async fn serve_page() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a page port");
    let addr = listener.local_addr().expect("a page address");
    let app = Router::new().route("/", get(|| async { Html(PAGE) }));
    tokio::spawn(async move { axum::serve(listener, app).await });
    format!("http://{addr}/")
}

/// The port of the TCP front of the TURN relay: `BELT_TURN_PORT`, or 443.
fn turn_port() -> u16 {
    std::env::var("BELT_TURN_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(443)
}

/// A coturn process that serves TURN over TCP alone, behind a TCP front that delays each
/// direction by a fixed time. The front holds the port a network open on TCP 443 allows. It
/// checks the credentials the SFU mints, under the REST API of coturn (`CALL-014`).
pub struct Turn {
    /// The TURN URL the SFU hands a page.
    pub url: String,
    /// The secret coturn shares with the SFU alone. Drawn per run.
    secret: String,
    process: Child,
}

impl Turn {
    /// Starts coturn on a free port and the front on [`turn_port`], each direction delayed by
    /// `delay`. `BELT_TURNSERVER` names the coturn binary, `turnserver` by default.
    pub async fn start(delay: Duration) -> Self {
        let inner = free_port();
        let binary = std::env::var("BELT_TURNSERVER").unwrap_or_else(|_| "turnserver".into());
        let secret = hex::encode(drawn::<16>());
        let process = Command::new(binary)
            .args([
                "-n",
                "--no-udp",
                "--no-tls",
                "--no-dtls",
                "--no-cli",
                "--listening-ip=127.0.0.1",
                "--relay-ip=127.0.0.1",
                "--allow-loopback-peers",
                "--use-auth-secret",
                "--realm=ambre",
                "--min-port=49160",
                "--max-port=49999",
                "--log-file=stdout",
            ])
            .arg(format!("--listening-port={inner}"))
            .arg(format!("--static-auth-secret={secret}"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("start coturn: install it, or set BELT_TURNSERVER");
        let deadline = Instant::now() + Duration::from_secs(20);
        while tokio::net::TcpStream::connect(("127.0.0.1", inner))
            .await
            .is_err()
        {
            assert!(Instant::now() < deadline, "coturn did not listen");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let port = turn_port();
        let front = tokio::net::TcpListener::bind(("127.0.0.1", port))
            .await
            .expect(
                "the TURN front binds its port: run as root, or lower ip_unprivileged_port_start",
            );
        tokio::spawn(async move {
            while let Ok((client, _)) = front.accept().await {
                if let Ok(server) = tokio::net::TcpStream::connect(("127.0.0.1", inner)).await {
                    // Nagle would hold small TURN frames back, which no TURN relay does.
                    let _ = client.set_nodelay(true);
                    let _ = server.set_nodelay(true);
                    let (cr, cw) = client.into_split();
                    let (sr, sw) = server.into_split();
                    tokio::spawn(delayed(cr, sw, delay));
                    tokio::spawn(delayed(sr, cw, delay));
                }
            }
        });
        Self {
            url: format!("turn:127.0.0.1:{port}?transport=tcp"),
            secret,
            process,
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// Copies `from` to `to`, each chunk held for `delay`. The chunks keep their order.
async fn delayed(
    mut from: tokio::net::tcp::OwnedReadHalf,
    mut to: tokio::net::tcp::OwnedWriteHalf,
    delay: Duration,
) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(Instant, Vec<u8>)>();
    tokio::spawn(async move {
        while let Some((at, bytes)) = rx.recv().await {
            tokio::time::sleep_until(at.into()).await;
            if to.write_all(&bytes).await.is_err() {
                return;
            }
        }
    });
    let mut buf = vec![0u8; 16 * 1024];
    loop {
        match from.read(&mut buf).await {
            Ok(0) | Err(_) => return,
            Ok(n) => {
                let Some(bytes) = buf.get(..n) else { return };
                if tx.send((Instant::now() + delay, bytes.to_vec())).is_err() {
                    return;
                }
            }
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "call_tests.rs"]
mod tests;
