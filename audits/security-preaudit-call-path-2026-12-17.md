# AMBRE -- SECURITY AUDIT: THE PRE-AUDIT OF THE CALL PATH OF 2026-12-17

This record serves the MVP Story "A security pre-audit of the call path" (`ambre-roadmap.md`).
Four reviewers worked apart, with no shared context, by reading alone. Each had one area:

1. The call chunks and the sender keys: `ambre-crypto/src/call/` and the call modules of
   `ambre-sync`.
2. The call worker of `ambre-call`, and the port that links it to the Sync worker.
3. The video path of `ambre-murmure` and `ambre-canvas`.
4. `ambre-sfu`, and the routes of the relay that admit a participant to it.

Tree read: `claude/mvp-lane-c-relay` at `b7e805f81`, the integration branch merged. Nothing was
built or run for the reading. The two high findings were read again in the code before this
record; each other finding stands on its reviewer's reading, and the lane that fixes it reads it
again. This pass comes before the external `Call crypto review`, and never replaces it: the
reviewers are of the family that wrote the code.

Identifiers continue from the workspace pre-audit: `W716` to `W736`.

## Summary

| Area | High | Medium | Low |
| :-- | :-- | :-- | :-- |
| Call chunks and sender keys | 0 | 2 | 3 |
| Call worker and its port | 0 | 1 | 3 |
| Video path | 1 | 2 | 2 |
| SFU and its admission | 0 | 5 | 2 |
| **Distinct findings** | **1** | **10** | **10** |

No finding lets the relay or the SFU read media or keys, forge a chunk under another member's
key, or seat a user outside the channel. The reviewer of the video path rated `W717` high; this
record rates it medium, since the audio itself stays authenticated and only the indicator of who
speaks moves.

## Every finding

| Id | Severity | Area | Finding | Lane | Status |
| :-- | :-- | :-- | :-- | :-- | :-- |
| `W716` | high | video | A peer's frame size sizes a GPU texture with no bound, so one modified client panics or freezes every viewer's canvas | B | fixed, `CALL-178` |
| `W717` | medium | video | Who speaks is read from the clear audio level, which the SFU can rewrite | B | fixed, `MURMURE-911` |
| `W718` | medium | SFU | One member takes every audio slot of every receiver by offering several audio sections | D | fixed, `CALL-171` |
| `W719` | medium | SFU | A receiver's keyframe requests reach the sender with no throttle | D | fixed, `CALL-172` |
| `W720` | medium | relay | The call socket renews the SFU admission and TURN credentials past the expiry or revocation of its token | C | fixed, `SRV-449` |
| `W721` | medium | SFU | Unauthenticated signalling sockets are unbounded in number | D | fixed, `CALL-173` |
| `W722` | medium | SFU | An admitted participant's signalling has no rate limit, on the one loop of every room | D | fixed, `CALL-174`, `CALL-175` |
| `W723` | medium | worker | The Sync worker hands every call key to whichever port the Main instance gives it | C | answered -- a limit the browser model sets, now stated in `ambre-spec-call-media.md`, and narrowed by `CALL-184` |
| `W724` | medium | keys | One forged chunk costs every receiver up to 64 key ratchets, with nothing cached | A | fixed, `CALL-179` |
| `W725` | medium | keys | A seated session fills the shared buffer of held frames and cuts later joiners out of the key exchange | A | fixed, `CALL-181` |
| `W726` | medium | video | One member's end key, or one End cue, makes a live call read as ended for every reader | B | fixed, `MURMURE-910` |
| `W727` | low | worker | Both workers take ports and key handoffs from any message, at any time | C | fixed, `CALL-184`, `CALL-147` |
| `W728` | low | worker | The guard against a restarted seal counter compares with the last sender alone | C | fixed, `CALL-147` |
| `W729` | low | worker | The call worker takes a key that arrives after `End` | C | fixed, `CALL-029` |
| `W730` | low | keys | A malformed join key ratchets the sender key before its fallible step, so sealing and wrapping drift apart | A | fixed, `CALL-182` |
| `W731` | low | keys | The switch and removal deadlines run on the wall clock | A | fixed, `CALL-183` |
| `W732` | low | keys | The call worker keeps every key a paired sender wraps within one epoch, with no bound | A | fixed, `CALL-180` |
| `W733` | low | video | A ring cue dated in the future rings until the user acts | B | fixed, `MURMURE-912` |
| `W734` | low | video | Tile and screen labels name the display name alone | B | fixed, `MURMURE-913` |
| `W735` | low | SFU | A `share` with no screen track ends another member's presentation | D | fixed, `CALL-176` |
| `W736` | low | SFU | A panic in the media loop leaves the process up and dead | D | fixed, `CALL-177` |

## The findings

### W716 -- high -- A peer's frame size sizes a GPU texture with no bound

- **Where:** `crates/ambre-canvas/src/render/media.rs`, `QuadRenderer::push_video`.
- **Rule:** none states a bound on a video texture.
- **Facts:** the texture takes the size the browser decoded. Only a size of zero is refused;
  nothing compares the size with the device limit, often 8 192 a side. `create_texture` and the
  bind group sit outside the error scope, which wraps the copy alone and filters validation errors
  alone, and no `on_uncaptured_error` is set in the workspace. A sender that changes its size each
  frame makes a new texture each frame. Honest senders cap at 1 280 by 720 for the camera and
  1 920 by 1 080 for a screen, and the SFU checks the codec, not the size.
- **Impact:** a modified client admitted to the call panics the page of every viewer under the
  WebGL2 fallback of wgpu, or leaves its canvas frozen under WebGPU, since every frame that draws
  the tile fails. Not proven: that Chrome or Firefox decode a VP8 frame past 8 192.
- **Fix:** refuse a frame past the device limit and past a budget of video bytes, keep one texture
  per tile across sizes within the budget, and wrap every resource call of the video path in the
  error scope.

### W717 -- medium -- Who speaks is read from the clear audio level

- **Where:** `crates/ambre-app/src/call_stage.rs`, `hear` and `level_of`, feeding `Voices` in
  `crates/ambre-murmure/src/ui/call_videos/layout.rs`.
- **Rule:** `MURMURE-653`, and through it `MURMURE-831` and `MURMURE-699`.
- **Facts:** the page reads `audioLevel` from `getSynchronizationSources`, the level the RTP header
  extension carries in the clear. The SFU reads and can rewrite it. After a slot changes sender,
  the new member is outlined a moment for the speech of the previous one, with an honest SFU too.
- **Impact:** a hostile SFU shows a muted member speaking or hides a real speaker, and picks the
  video the phone layout shows large. It cannot forge the audio heard.
- **Fix:** measure the level from the decrypted audio of each slot on the page, and tie it to the
  sender the chunk authenticated.

### W718 -- medium -- One member takes every audio slot

- **Where:** `crates/ambre-sfu/src/forward/slots.rs`, `Role::of`; `forward/sfu.rs`,
  `choose_layers`.
- **Facts:** every audio section counts as audio, and the three audio slots go to the latest
  speakers by track, not by participant. A member that offers several audio sections, each sending
  packets marked as speech under its own key, takes the three slots of every receiver.
- **Impact:** one member silences the room for everyone.
- **Fix:** one audio track per participant, and the slots ranked by participant.

### W719 -- medium -- Keyframe requests reach the sender with no throttle

- **Where:** `crates/ambre-sfu/src/forward/member.rs`, `on_event`, the `KeyframeRequest` arm;
  `forward/sfu.rs`, `propagate`.
- **Rule:** `CALL-130`.
- **Facts:** every PLI or FIR a receiver sends goes to the sender; only the SFU's own asks of a
  layer change are folded.
- **Impact:** one member drives keyframe storms across the room.
- **Fix:** fold the requests of every receiver per sender and layer, at the rate `CALL-130` names.

### W720 -- medium -- The call socket outlives its token

- **Where:** `crates/ambre-server/src/ws/handler/call.rs`, `serve_seat`, `renewal`.
- **Rule:** `SRV-303`, which the document socket holds.
- **Facts:** the token is checked once at the join. Each heartbeat then renews the SFU admission,
  and with it the TURN credentials, checking channel membership alone: never the expiry of the
  token, a sign-out or a revocation.
- **Impact:** a signed-out session, or one whose token expired, keeps its seat and its media path.
- **Fix:** renew only under a token still valid, and close the seat at its expiry, as the document
  socket does. Done (`SRV-449`): the seat holds the expiry of its token, no admission outlives it,
  and the seat closes there. A call outlives one token through a `Refresh` frame that carries the
  member's fresh token after each renewal. A relay that predates the frame drops it as one that
  does not decode and keeps the seat, so no wire version moved. A sign-out ends the seat at the
  expiry of its last token, within fifteen minutes, as it ends a document socket: the relay
  revokes no access token, so nothing tells it of the sign-out sooner. Ending the seat at the
  sign-out itself would need a revocation of access tokens the relay does not hold.

### W721 -- medium -- Unauthenticated signalling sockets are unbounded

- **Where:** `crates/ambre-sfu/src/serve/process.rs`, `upgrade`, `session`.
- **Facts:** anyone opens a signalling socket, and each may hold 128 KiB for 10 s before its
  admission. No global or per-address cap stands in the SFU, Caddy or nginx.
- **Impact:** a user with no account takes signalling down for the whole SFU.
- **Fix:** a cap on sockets awaiting admission, global and per address, and a shorter wait.

### W722 -- medium -- An admitted participant's signalling has no rate limit

- **Where:** `crates/ambre-sfu/src/serve/process.rs`; `forward/sfu.rs`.
- **Facts:** offers, shares and video choices all run on the one media loop of every room, and a
  share toggled fans messages to every peer over unbounded channels. The relay's call socket has a
  rate limit; the SFU socket has none. The cost was not measured.
- **Impact:** one participant slows every room of the SFU.
- **Fix:** a rate limit per seat, and bounded channels to each peer.

### W723 -- medium -- The Sync worker hands every call key to the port the Main instance gives it

- **Where:** `crates/ambre-sync/src/worker.rs`, the `onmessage` closure;
  `crates/ambre-sync/src/call_port.rs`, `CallPort::over`; `crates/ambre-sync/src/call_link.rs`,
  `handle_join_call`; `crates/ambre-app/src/call/seat.rs`, `hand_ports`.
- **Rule:** `CALL-064`, `ARCH-001`.
- **Facts:** the page creates the channel between the Sync worker and the call worker. Main-instance
  code that keeps one end of it reads this session's sender key and every peer's.
- **Impact:** the separation the two rules state holds while the Main instance behaves, and no row
  says so. The browser model offers no full fix.
- **Fix:** state the limit in a row; take a port only from the first message of a call, and refuse
  a second one. Answered: the limit stands in the table of what the design does not protect, in
  `ambre-spec-call-media.md`. The Main instance ships with the suite and is trusted as the rest of
  its code is; a page that keeps one end of the channel is a page already compromised. The Sync
  worker now takes a port from a join or a start alone (`CALL-184`).

### W724 -- medium -- One forged chunk costs up to 64 ratchets

- **Where:** `crates/ambre-crypto/src/call/receive.rs`, `Received::key_at`, `open_as`, reached
  through `CallWorker::open`.
- **Facts:** the ratchets run before the tag is checked, even for a generation out of reach, and
  nothing is cached. The SFU forwards such chunks, since it checks the sender index alone
  (`leaves_its_seat`). The cost was not measured.
- **Impact:** any member loads the one call-worker thread of every other participant, which also
  seals their own media.
- **Fix:** cache the ratcheted keys per sender, and refuse a generation past the window before any
  ratchet.

### W725 -- medium -- A seated session cuts later joiners out of the key exchange

- **Where:** `crates/ambre-sync/src/call_client.rs`, `CallClient::on_relay`, the `Wrap` arm
  (`HELD_WRAPS = 64`).
- **Rule:** `CALL-016`, `CALL-059`.
- **Facts:** frames `CallKeys::receive` refuses as from an unknown sender go to one buffer shared by
  every sender, capped at 64; junk frames and wraps that fail to open are refused the same way. The
  relay forwards any frame from any seat to any index. A seat that sends 64 junk frames keeps the
  buffer full while it lives. A joiner's encapsulation that reaches the victim before its join is
  then dropped, and is sent once.
- **Impact:** the pair key never forms, and the two never hear each other.
- **Fix:** a cap per sender, held frames only from senders not yet admitted or paired, and frames
  that do not parse or open dropped at once.

### W726 -- medium -- One end key or End cue ends a live call for every reader

- **Where:** `crates/ambre-murmure/src/logic/call.rs`, `read`; `logic/channel/calls.rs`,
  `live_calls`; `logic/runtime/calls.rs`, `note_unheld_cue`.
- **Facts:** any member of the channel writes their own `call_end` key, in the call or not, and one
  key hides Join, shows the call ended and stops the roster asks. For a channel this thread does
  not hold, a forged End or Ring cue removes or replaces the call the sidebar tracks.
- **Impact:** one member hides a live call from the rest; the header button still joins it.
- **Fix:** a call reads as ended when its participants left, or when an end key of a participant
  of the call says so.

### W727 -- low -- Both workers take ports and handoffs from any message

- **Where:** `crates/ambre-call/src/worker.rs`, `start`, `listen`; `crates/ambre-sync/src/worker.rs`
  and the `CallPorts` queue of `crates/ambre-sync/src/call_port.rs`.
- **Facts:** Main-instance code can inject handoffs. One `Seal` at a generation of 2^48 or more
  mutes this session's media for the rest of the call. A port that came with an unrelated command
  takes the keys of the next call.
- **Fix:** one port per call, from the first message alone. Done: the call worker refuses a `Seal`
  whose key identifier does not fit the header, and keeps sealing under its key, so a handoff mutes
  nothing. The Sync worker drops a port that comes with any command but a join or a start of a
  call, so it never takes the keys of the next call (`CALL-184`).

### W728 -- low -- The seal counter guard compares with the last sender alone

- **Where:** `crates/ambre-call/src/state.rs`, `CallWorker::hand`.
- **Rule:** `CALL-147`.
- **Facts:** `Seal(A, g, K)`, then `Seal(B, ...)`, then `Seal(A, g, K)` restarts the counter under
  the same key, and `End` resets the guard. The Sync worker never sends that sequence.
- **Fix:** keep the highest generation sealed per sender index for the whole call. Done: a `Seal`
  at or below the generation of its sender is refused, whatever came between (`CALL-147`).

### W729 -- low -- The call worker takes a key after `End`

- **Where:** `crates/ambre-sync/src/call_link.rs`, `leave_call`, `call_tick`, `carry_call`;
  `crates/ambre-call/src/state.rs`, `hand`.
- **Rule:** `CALL-029`.
- **Facts:** a key switch pending at a leave can still post a `Seal`, and the call worker, which
  keeps no ended state, takes it after it reported `Erased`.
- **Fix:** an ended flag in the call worker, and the pending switch dropped at the leave. Done in
  the call worker: once `End` is taken, every key handed is refused (`CALL-029`). The switch the
  Sync worker keeps pending is left as it is, since the worker now refuses what it posts.

### W730 -- low -- A malformed join key drifts sealing from wrapping

- **Where:** `crates/ambre-sync/src/call.rs`, `CallKeys::admit`.
- **Rule:** `CALL-133`.
- **Facts:** `admit` marks the join and ratchets the keys before `encapsulate`, which fails on a
  per-call X-Wing key that fails the modulus check of ML-KEM. The `Seal` handoff is then lost.
- **Impact:** a joiner paired in that window hears nothing from this participant until the next
  join or switch.
- **Fix:** check the key before any state moves.

### W731 -- low -- The deadlines run on the wall clock

- **Where:** `crates/ambre-sync/src/call.rs`, `depart_all`, `tick`, `heed`, `open`.
- **Rule:** `CALL-027`, `CALL-157`.
- **Facts:** the deadlines read `Date::now()`; a clock stepped back by T delays a switch or a
  removal by T, during which a departed member still reads media.
- **Fix:** a monotonic clock, or the delay clamped to `SWITCH_DELAY`. Done by the clamp: the
  deadlines share the wall clock of the signed joins, so a second clock would split one notion of
  time across the call. A clock stepped forward still switches early, which costs audio and
  leaks nothing.

### W732 -- low -- Keys within one epoch grow with no bound

- **Where:** `crates/ambre-crypto/src/call/receive.rs`, `ReceiveKeys::insert`;
  `crates/ambre-sync/src/call.rs`, `CallKeys::open`.
- **Facts:** a paired member wraps steps 0, 1, 2 and on of one epoch; each adds an entry never
  removed, at up to 60 frames a second.
- **Fix:** a few keys per sender, and a wrap refused unless its generation is newer. Done in the
  call worker: four keys per sender, and a step back inside an epoch dropped. A key of an older
  epoch still lands, since the wraps of a join arrive in either order (`CALL-135`). The map of
  `CallKeys::open` holds one entry per epoch, not per step. An epoch spans 2^32 generations and
  a key identifier 2^48, so a sender opens at most 65 536 of them.

### W733 -- low -- A ring cue dated in the future rings on

- **Where:** `crates/ambre-murmure/src/ui/call_ring.rs`, `Ring::heard`.
- **Rule:** `MURMURE-643`.
- **Facts:** the author of the cue sets its time, and only a lower bound is checked, which also
  defeats the replay check. Only the other member of a direct message sends one.
- **Fix:** bound the time of a cue above by the clock of the reader.

### W734 -- low -- Tile labels name the display name alone

- **Where:** `crates/ambre-murmure/src/ui/call_videos/words.rs`, `label`, `first_name`.
- **Facts:** a member who copies another's name gets a tile and a screen chip no viewer tells
  apart. The binding of a tile to its member is sound; message authors share the limit.
- **Fix:** mark a name two members share, as the member list does.

### W735 -- low -- A share with no screen track ends another's presentation

- **Where:** `crates/ambre-sfu/src/forward/sfu.rs`, `share_started`.
- **Fix:** take a share only from a participant whose screen track is live.

### W736 -- low -- A panic in the media loop leaves the process dead

- **Where:** `crates/ambre-sfu/src/serve/process.rs`, `run`.
- **Facts:** the loop runs in a spawned task whose handle is dropped, so the process never exits and
  its supervisor never restarts it.
- **Fix:** join the task and exit the process when it ends.

## Checked and found sound

Each reviewer listed what it read and found correct. In brief: counters from 1 and one per seal,
nonces distinct per key and track, the generation guard of a handoff; the header and the clear
prefix authenticated, the tag checked before the replay window moves; ratchets kept within an
epoch and capped; joins checked against the membership log, the seat and earlier joins; fresh keys
at a leave and a removal that never reach the departed session; wraps bound to the call, both ends
and the generation; length checks on every parser of hostile input; the send path never in the
clear, the receive path checked before any state moves; the binding of a tile to the sender a chunk
authenticated, teardown at a leave, volumes kept local; the admission of the SFU, its signature,
domain and expiry, one seat per admission, rooms isolated, sender indices checked, Opus and VP8
alone, no SSRC injection, ICE before a new address, pseudonyms alone and no logs; TURN credentials
of 300 s relaying to the SFU alone.

## Not covered

- The internals of `str0m`, the DTLS, SCTP and STUN parsers, and the cost of a data-channel section
  the SFU does not refuse.
- Which other ports coturn relays to, its logs, the Helm chart.
- The relay's seat and index scripts, among them whether a removed member's seat is evicted, which
  `W725` leans on.
- The nonce generation of `crate::aead::seal`, the ProVerif model, the page's transform wiring,
  the cost of `W722` and `W724`, and whether a camera request that resolves after the call ended
  stops its track.
- Drift between spec and code: the spec named the admission domain `-v2` and no member pseudonym,
  the code uses `-v3` and carries one. The table of `ambre-spec-call-media.md` now reads as the
  code does.
