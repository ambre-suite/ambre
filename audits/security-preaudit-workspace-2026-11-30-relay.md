# AMBRE -- SECURITY AUDIT: THE WORKSPACE PRE-AUDIT OUTSIDE THE CALL PATH, RELAY PASS OF 2026-11-30

> An addendum to [`security-preaudit-workspace-2026-11-19.md`](security-preaudit-workspace-2026-11-19.md)
> and to [`security-preaudit-workspace-passes-2026-11-19.md`](security-preaudit-workspace-passes-2026-11-19.md),
> whose identifiers it continues from `W600`. A second auditor reads the applications, Murmure, the
> bus and the CRDT crates apart, under `W408` to `W599`.

This addendum holds a further pass of the MVP Story "A security pre-audit of the workspace outside
the call path". It is an audit alone: it fixes nothing, changes no code and ticks no box.

Tree: `ccr-cd7c4606-wmq4hy` at `1808a33`, read on 2026-11-30. Nothing was built, run or modified.
Every finding comes from reading the code. Where a step rests on code or on a third-party default
that was not read, the entry says so.

The pass ran as one lead read and four scoped reads. The lead read the link key, the receipts, the
census, the erasures and the relay remainders. The scoped reads took the deploy and release path,
the rest of the relay diff, the rest of the Sync and crypto diff, and the status of the earlier
findings in the application and parser crates. The lead re-read in the code each high finding and
each medium finding except `W611`, whose only premise is the default of the pinned web server.

## Scope

1. What changed since `28bd83b` in `ambre-sync`, `ambre-server`, `ambre-crypto`, `ambre-core`,
   `deploy/`, `scripts/link_key.py`, `scripts/image_provenance.py` and `.github/workflows/`.
2. The relay remainders the 2026-11-19 passes left unread.
3. The status of the findings `P33` to `P66` and `W67` to `W407`.

Out of scope: `ambre-call`, `ambre-sfu`, the call media of `ambre-murmure` and `ambre-canvas`, and
the application, Murmure, bus and CRDT crates.

## Summary

| Area | High | Medium | Low | Info |
| :-- | :-- | :-- | :-- | :-- |
| Link key, receipts, census, erasures | 0 | 3 (`W603`, `W604`, `W605`) | 0 | 2 |
| Sync worker and crypto, rest of the diff | 1 (`W600`) | 2 (`W606`, `W607`) | 2 (`W612`, `W613`) | 3 |
| Relay, rest of the diff and remainders | 0 | 1 (`W608`) | 5 (`W614` to `W618`) | 5 |
| Deploy, chart, release workflow | 2 (`W601`, `W602`) | 3 (`W609`, `W610`, `W611`) | 7 (`W619` to `W625`) | 10 |
| **Total, first round** | **3** | **9** | **14** | **20** |
| Second round, step 1: the rest of the Sync worker | 0 | 3 (`W626`, `W627`, `W628`) | 7 (`W629` to `W635`) | 6 |
| Second round, step 2: the primitives of `ambre-crypto` | 0 | 0 | 1 (`W636`) | 2 |
| Second round, step 3: the rest of the relay | 0 | 1 (`W637`) | 6 (`W638` to `W643`) | 4 |
| Second round, step 4: the specs that bind the code | 0 | 0 | 0 | 0 |
| Second round, step 5: the third-party defaults | 0 | 0 | 0 | 1 |
| **Total, both rounds** | **3** | **13** | **28** | **33** |

No finding breaks the sealed envelope, the wrap or the signature primitives. The three high findings
are a key the relay installs on an open document (`W600`), a script any writer runs in the origin
of the client on a self-hosted install (`W601`), and a TURN server that relays into the private
networks of its host (`W602`).

## Findings, high

### W600 -- high -- A rotation fetched while a document is closed runs no check, and its key lands once the document opens

- **Where:** `crates/ambre-sync/src/websocket/socket.rs:2018` (the `KeyRotationRequired` arm asks for any
  document), `:2154`-`:2164` (`doc_type`, `roots` and the footing are read at the ask), `:2231`
  (`checked = roots.is_some()`), `:2241` (the check runs only when `checked`);
  `crates/ambre-sync/src/updates/document.rs:1836`-`:1883` (`install_key` does not know whether the checks ran).
- **Rule:** `SYNC-200`, `SYNC-201`, `SYNC-202` (a key becomes current only under the checks of an
  open), `ZK-001`. The fix of `W200` holds for a document that is open at the ask, and for no other.
- **Path:** the attacker is the relay alone.
  1. Bob is signed in, and document D is not open. The relay pushes `KeyRotationRequired` for D.
  2. `fetch_rotated_key` finds no document state. So `roots` is `None`, the footing is `None` and
     `checked` is false. The task asks for the members of D, and the relay holds the answer. The
     request waits up to 30 s, and the relay can push the frame again at will.
  3. Bob opens D. The open runs every check on genuine answers and installs the genuine key K.
  4. The relay answers the held request: Bob's row wrapped under an exchange key of the relay, a
     key K' of its choice, a log of its choice. The unwrap succeeds against the wrapper the row
     names. With no footing, the walk starts from the anchor of that answer. The check is skipped.
  5. `KeyRotated` reaches `install_key`. The document now exists, K' is in neither the cache nor the
     chain, and no key is awaited. `rotate_key(K')` runs, and `keep_log` stores K' as the kept key.
- **Impact:** every edit, name and presence sample Bob seals from then on is under a key the relay
  chose, and the relay reads them. No warning is raised. The peers see frames that do not open,
  which the relay need not forward.
- **Fix:** return at once from `fetch_rotated_key` for a document that is neither open nor under a
  light subscription. Carry in `KeyRotated` whether the checks ran, and refuse an unchecked key in
  `install_key` for an open document. A generation counter per open, stamped on the task, closes the
  class.

### W601 -- high -- The install serves the object store under the origin of the page, with none of the page headers

- **Where:** `deploy/compose/Caddyfile:43`-`:47` (`handle_path /s3/*`), `:55`-`:62` (the headers
  import sits in the last `handle` alone); `deploy/chart/ambre/templates/web.yaml`, the same two
  blocks when `garage.enabled`; `crates/ambre-server/src/s3/store.rs:353`-`:378` (a presigned put signs the
  length and an optional checksum, never a content type). No download link sets a response content
  type or disposition (grep of `s3.rs`).
- **Rule:** no row. `deploy/README.md` states the choice, "under the origin of the page", and
  refuses an identity provider under that origin for the reason that applies here.
- **Path:** the attacker is any member with a writing role on one document.
  1. Mallory asks a media upload link, and gets a link under `https://<domain>/s3/`.
  2. She puts an HTML file of the declared size with `Content-Type: text/html`. That header is not
     signed, so the signature holds. Not verified: that Garage 2.3 stores the content type of a put
     and answers it on a get, as the S3 interface does.
  3. She confirms the upload, asks the download link, valid 15 min, and sends it to a victim. The
     victim need not be a member of the document.
  4. The victim opens the link. The web server proxies the answer from the origin of the suite, as
     `text/html`, with no content security policy and no `nosniff`.
  5. The script runs in the origin of the client. It reads what the client keeps on the device,
     calls `/api` as the victim, and shows a passphrase prompt under the real address.
- **Impact:** compromise of the client origin by any writer of one document, with no help from the
  operator. Every key the device of the victim keeps or later unwraps is exposed. The compose
  stack is always affected, and the chart is affected with its default `garage.enabled`.
- **Fix:** serve the store on another origin, which `S3_PUBLIC_ENDPOINT` already allows. Failing
  that, force on each answer of the `/s3` route `Content-Type: application/octet-stream`,
  `Content-Disposition: attachment`, `X-Content-Type-Options: nosniff` and
  `Content-Security-Policy: sandbox`. Sign the content type into each put. A contract row and a
  self-host test that fetches an HTML blob through `/s3/` hold the fix.

### W602 -- high on a cloud host, medium elsewhere -- The TURN server of the compose stack relays to any address that is not loopback

- **Where:** `deploy/compose/compose.yml:155`-`:175` (no `--denied-peer-ip`, no
  `--allowed-peer-ip`, no `--no-tcp-relay`), `:115` (`TRUST_PROXY_HEADERS: "1"`). The comment above
  the service names the one intended peer: "It relays to the media address of the SFU".
- **Rule:** no row. The bypass empties `SRV-285`, the one trusted proxy hop.
- **Path:** the attacker is any signed-in user who joins a call.
  1. The user receives a TURN credential for `turn:<domain>:443?transport=tcp`.
  2. The user asks an allocation, then a permission or a TCP connection to an address of its
     choice. The server runs on the network of the host. Not verified in the image: coturn 4.7.0
     refuses loopback and multicast peers by default, and no private range.
  3. Peer `169.254.169.254:80`: the metadata service of a cloud host, and its credentials where the
     service asks no session token.
  4. Peer the bridge address of the relay container, port 3000: a request that never passed the
     web server, with an `X-Forwarded-For` of the caller's choice. Each request takes a fresh rate
     window.
  5. Peers Postgres, Redis, Garage and the metrics port on the bridge: reachable, each behind its
     own secret.
- **Impact:** request forgery from any call participant into the private networks of the host. The
  rate limits by address are void. On a cloud host, the metadata credentials can give the host.
- **Fix:** `--no-tcp-relay`, `--allowed-peer-ip` for the public address of the SFU, and
  `--denied-peer-ip` for every other range. A self-host test that asks a TURN connection to the
  relay container, and finds it refused, holds the fix.

## Findings, medium

### W603 -- medium -- An owner deletes one document of a channel, and every later removal of that channel fails

- **Where:** `crates/ambre-server/src/routes/documents.rs:362`-`:380` (`delete_document` asks the
  owner role and nothing of the kind of the document); `crates/ambre-server/src/db/members.rs:99`
  (`access_document!` reads the role of a grouped document on its `meta`); schema
  `20261024000000_initial_schema.sql:266` (the channel row goes with the document);
  `crates/ambre-sync/src/erasure.rs:299`-`:304` (a hidden thread under a receipt fails before any
  request); `crates/ambre-sync/src/census.rs:497`-`:505` (a named document the listing lacks fails).
- **Rule:** `SYNC-330` and `SYNC-320` work as written. No row refuses the delete of one grouped
  document; `SRV-142` deletes a channel whole.
- **Path:** the attacker is one owner of the `meta`, a co-owner included, with a client of its own.
  1. Eve, a co-owner, sends `DELETE /api/documents/{thread}` for a linked thread whose root holds a
     receipt that counts. The relay finds her owner role through the `meta` and deletes it.
  2. The listing of the channel no longer names the thread. The sealed root still names it, with
     its receipt.
  3. Alice revokes Eve. The census finds a hidden thread under a valid receipt, and fails the
     removal before any request. `SYNC-330` takes no erasure of that thread, so nothing clears it.
  4. Every later revoke and every departure of that channel fails the same way. A deleted segment
     or amendments document gives the same end through `SYNC-320`.
- **Impact:** a co-owner makes itself, and every other member, impossible to remove. The honest
  owner can only delete the channel, with its history. A sole owner locks its members in.
- **Fix:** refuse on the relay the delete of a document a channel groups; the channel delete is the
  only path. Deleting the `meta` alone also leaves a channel that no route can reach or delete,
  which the same refusal closes.

### W604 -- medium -- The relay keeps the first erasure of a thread name and drops a later one in silence

- **Where:** `crates/ambre-server/src/db/channels.rs:1667`-`:1676` (`ON CONFLICT DO NOTHING` under
  the key `(channel_id, thread_id)`); `crates/ambre-server/src/routes/channels/handlers.rs:869`-`:871` (the
  route answers the thread as erased either way); `crates/ambre-sync/src/erasure.rs:235`-`:252`
  (an erasure counts under a present owner alone), `:339`-`:349` (a posted erasure is taken as
  cleared, and the listing is not read again); `crates/ambre-sync/src/membership_log/log.rs:1221`.
- **Rule:** `SYNC-322` (a present owner's erasure), against the storage of `SRV-347`.
- **Path:** the attacker is an owner who later leaves or is removed. An honest owner who leaves
  triggers it too.
  1. A root names a thread T that no document answers. Owner A confirms, signs the erasure and
     posts it. The relay stores the signature of A.
  2. A leaves, or is revoked. The log no longer holds A as a present owner.
  3. A later removal lists the erasures. The one of A no longer counts, so T is hidden again.
  4. Owner B confirms and posts an erasure of T. The relay verifies it, keeps the row of A and
     answers that T is erased. The client of B proceeds once.
  5. The next census reads the row of A again. B is asked again at every removal, for good.
  6. A member who owns nothing cannot sign, so its departure fails for good.
- **Impact:** once the signer of an erasure leaves, no member short of an owner can leave the
  channel, and every revoke asks the owner to confirm an erasure that is never stored. An owner
  about to be removed can plant that state on purpose.
- **Fix:** replace the stored erasure when the new signer differs, or key the table by signer as
  well. The client reads the listing again after a post and fails when its own erasure is absent.

### W605 -- medium -- A writer names threads faster than an owner can erase them, and its revoke never completes

- **Where:** `crates/ambre-sync/src/erasure.rs:339`-`:348` (one request per erased thread);
  `crates/ambre-server/src/middleware/rate_limit.rs:258`-`:262` (300 requests a minute per user);
  `crates/ambre-server/src/db/channels.rs:1689`-`:1711` (the listing answers every row, with no
  bound); `crates/ambre-murmure/src/logic/delta/update.rs:1118` ("An absent thread field takes any
  thread"), read as a comment alone: the Murmure check is the other auditor's scope.
- **Rule:** `SYNC-323` and `SYNC-333` work as written. No row bounds the thread names of a channel
  or the erasures a channel keeps.
- **Path:** the attacker is one writer of the channel, Eve, with a client of its own.
  1. Eve posts messages and sets on each root a `thread` field that names a random identifier,
     under no receipt.
  2. Alice revokes Eve. The census sets the forged names apart, and the view asks Alice once.
  3. Alice confirms. The client posts one erasure per name, at most 300 a minute, together with
     every other request of Alice.
  4. Eve keeps writing names while the erasures post. The run that follows finds new names, and
     asks Alice again. The revoke posts only on a run that finds no new name.
  5. Each erasure is a row for good, and every census of every member reads them all.
- **Impact:** an active writer delays its own removal for as long as it writes, and leaves a table
  and an answer that grow without bound.
- **Fix:** let one request carry every erasure of a removal, and let a removal that the owner
  confirmed erase the names found by its own run. Bound the erasures a channel keeps and the
  threads a writer may name per interval. Consider a revoke that caps first and clears names after.

### W606 -- medium -- A revoke whose target row the relay omits signs no entry, rotates, and reports the removal done

- **Where:** `crates/ambre-sync/src/sharing/directory.rs:1056`-`:1103` (`removed.first()` is `None`, so
  `RemovalEntries::default()`, under the comment "No row for the member: the relay refuses the
  removal itself"); the completion at `crates/ambre-sync/src/websocket/socket.rs:1485`-`:1496`.
- **Rule:** `SYNC-041` (the member removed opens nothing written after), `SYNC-126`.
- **Path:** the attacker is the relay with the member to remove, Eve.
  1. Alice, an owner, revokes Eve. The relay serves the members without the row of Eve, and the
     genuine log, so the walk from the footing passes.
  2. The client signs no revoke entry. It still wraps a new key for each served row and posts.
  3. The relay answers that the revoke is done. The client installs the new key and tells the view.
  4. The log holds no revoke. Eve is still a present member under her signed key, with no cap.
  5. At the next rotation by any member, the relay serves the row of Eve again. Her exchange key
     matches the log, so the rotation wraps the next key for her.
- **Impact:** Alice reads that Eve is removed. Eve reads everything after the next rotation, and
  her writes are never capped.
- **Fix:** read the member to remove from the walked log, not from the served rows. Fail the revoke
  locally when the log holds the member present and no entry can be signed.
- **Not read:** what the Logic thread and the view do with the completion.

### W607 -- medium -- The guard on snapshot confirmers reads one direction of the binding

- **Where:** `crates/ambre-sync/src/membership_log/log.rs:533`-`:545` (`Confirmers::admits` refuses a
  confirmer whose binding the author signed, and nothing else).
- **Rule:** `AUTHOR-034` is met as written. The closure of `W203` and of `N31` is not.
- **Path:** the attacker is one editor, Mallory, under an honest relay.
  1. Mallory invites a second account of her own, M2, as an editor. The binders of M2 are Mallory.
     The binders of Mallory are the owner who invited her.
  2. M2 seals and uploads a snapshot that holds forged operations.
  3. Mallory signs the confirmation over that blob.
  4. A cold open checks the pair: the confirmer differs from the author, and the binders of the
     confirmer do not hold the author. The confirmation counts, and the snapshot is the start.
  5. A chain of two invitations, M2 then M3, passes the same way with Mallory as the author.
- **Impact:** the impact of `W203`, unchanged: one writer makes a forged snapshot the start of
  every cold open.
- **Fix:** refuse a pair when either one bound the other, along the whole chain of bindings. A
  confirmer counts only when its chain reaches an owner without passing through the author.
- **Not read:** the import of a trusted start in the Logic thread, the same limit `W203` stated.

### W608 -- medium -- Two upload links for one snapshot identifier reopen the swap of a confirmed snapshot

- **Where:** `crates/ambre-server/src/routes/sync.rs:458`-`:494` (`snapshot_upload_url` refuses an
  identifier a row already holds, and nothing else), `:338`-`:343` (under `StoreVerifies` the row
  keeps the key of the link); `crates/ambre-server/src/s3/store.rs:353`-`:378`.
- **Rule:** `SRV-313`, audit `N44` and `P40`.
- **Path:** the attacker is one editor, Mallory, on a store that verifies digests.
  1. Mallory asks an upload identifier X.
  2. Before any record, she asks two links for X: one under the digest of an honest blob, one under
     the digest of other bytes. No row exists yet, so the relay signs both, each for 15 min.
  3. She puts the honest blob through the first link and records the snapshot. The row names the
     object key that both links name.
  4. Another member confirms the snapshot within the lifetime of the second link.
  5. Mallory puts the other bytes through the second link. The store verifies them against their
     own digest and replaces the object of a confirmed snapshot.
- **Impact:** as `N44`. Each opener computes the digest and refuses the blob, while the trim has
  dropped, or will drop, every delta at or below its horizon.
- **Fix:** copy on record under both custodies, or sign `If-None-Match: *` into each put, or record
  the identifier and its digest at the first link and sign one digest per identifier.
- **Not read:** whether a live client confirms on its own within that window, and what a client
  does with the mismatch.

### W609 -- medium -- The audit of a deployment never reads the bytes a browser runs

- **Where:** `scripts/client_digest.py:111`-`:127` (the manifest leaves out every `.br` copy);
  `deploy/compose/Caddyfile:60`-`:62` and the chart twin (`precompressed br`);
  `scripts/link_key.py:228` (the served check asks the identity encoding); the release notes of
  `.github/workflows/release.yml:66`; `deploy/chart/README.md`.
- **Rule:** `ZK-040` and `ZK-059`. The stated limit of `ZK-040` is a page served to one chosen
  user. This path needs no choice of user.
- **Path:** the attacker is the operator.
  1. The operator keeps every listed file as released, and replaces one `.br` copy, for example
     that of the application script, with the brotli text of another script.
  2. Every browser asks the brotli encoding and receives the changed code.
  3. An auditor copies the served directory, zeroes the slot and runs
     `b2sum -l 256 -c ambre-client.manifest`, as the release documents. Every listed file matches,
     and no `.br` copy is listed. Both served checks pass too.
- **Impact:** the published check passes on a deployment that serves a changed client to every
  user.
- **Fix:** make the audit decode each `.br` copy against its neighbour, as the build of the
  manifest does, and ship that as one command. Make the served check fetch both encodings and
  compare the decoded bodies.

### W610 -- medium -- No gate compares the client inside the released web image with the published manifest

- **Where:** `.github/workflows/release.yml:40`-`:68` (the manifest comes from `just reproducible`
  on the runner) against `:73`-`:120` and `deploy/Dockerfile:90`-`:111` (the image builds the client
  again, in another environment, with none of the settings of `scripts/client_digest.py:156`-`:167`).
  The chart test of a release checks the link key alone.
- **Rule:** `ZK-038` proves two builds of the runner equal. `ZK-039` publishes their digest.
  Neither binds the image.
- **Path:**
  1. A tag is pushed. The digest job publishes manifest M of build A.
  2. The image job builds the client as build B. Nothing computes the manifest of the files the
     image serves.
  3. When B differs from A, by drift of the environment or by a changed download in that job, the
     release still publishes, and the image carries a valid attestation.
- **Impact:** either every honest install of the official image fails the check of `ZK-040`, and
  the check becomes noise, or a changed client ships under a digest that does not describe it.
  Nothing was built for this audit, so whether A and B differ today is not known.
- **Fix:** in the chart test of a release, extract the served files from the pulled web image,
  compute their manifest, and fail the chart when it differs from the published one.

### W611 -- medium -- The compose web server keeps its admin interface on the loopback of the host

- **Where:** `deploy/compose/Caddyfile:12`-`:25` (the global block sets no `admin off`);
  `deploy/compose/compose.yml`, the `web` service on the host network with no `user`.
- **Rule:** no row.
- **Path:** not verified in the image: Caddy 2.10 listens on `127.0.0.1:2019` by default, with no
  credential.
  1. A local process posts a new configuration to that port. The process can be an unprivileged
     user of the host, or code running in the SFU, coturn or nginx containers, which share the
     host network. The SFU parses media that callers send.
  2. The web server then serves another client, or its own data directory with the TLS key.
- **Impact:** a compromise of the least trusted service of the host becomes control of the page
  every user runs. The port is not reachable from the internet, nor through `W602`.
- **Fix:** `admin off` in both Caddyfiles, and a user other than root for the compose `web`
  service.

## Findings, low

### W612 -- low -- A light subscription takes its writers and its key from the relay

- **Where:** `crates/ambre-sync/src/light.rs:285`-`:357`; `crates/ambre-sync/src/sharing/directory.rs:2010`-`:2015`
  (a listing with no footing walks from the served anchor); `crates/ambre-sync/src/websocket/socket.rs:2231`.
- **Rule:** `RESID-032`, audit `P23`.
- **Path:** the relay serves, for a channel never opened, a row wrapped under its own key and a log
  it signed. It then sends one update under an unknown key identifier, which starts the unchecked
  fetch of `W600`, then summaries that mention the user or carry a call cue.
- **Impact:** forged unread and mention counters, and a forged ring. No content leaks.
- **Fix:** walk a light `meta` under the checks of an open, and read the cap when counting.

### W613 -- low -- A departure signs after the log the relay serves

- **Where:** `crates/ambre-sync/src/sharing/directory.rs:1227`-`:1252`.
- **Rule:** `SYNC-266` and `SYNC-267` name four acts, and the departure is not among them.
- **Path:** the relay serves a cut or forked log to the leaver, who signs its own removal at the
  head the relay chose, with the role the served row names.
- **Impact:** small: the entry removes the leaver alone and names no key.
- **Fix:** walk from the footing when one is held.

### W614 -- low -- A sign-in state names no provider, and its take is two commands

- **Where:** `crates/ambre-server/src/routes/auth.rs:246`-`:256`;
  `crates/ambre-server/src/redis_ops/tokens.rs`, `oidc_state_set` and `oidc_state_take` (`HGETALL`, then
  `DEL`).
- **Rule:** no row.
- **Path:** a state opened with one provider is taken by the callback path of another. The relay
  then sends the code and its verifier to the token endpoint of the second provider. Two callbacks
  at once under one state both pass the take.
- **Impact:** the sign-in does not complete under two honest providers. The second provider
  receives a code and a verifier that the first issued.
- **Fix:** store the provider in the record and refuse another path before the exchange. Take the
  record in one script.

### W615 -- low -- A provider that sends no address signs in one person only

- **Where:** `crates/ambre-server/src/routes/auth.rs:263`-`:268`;
  `crates/ambre-server/src/db/users.rs:241`-`:251`.
- **Rule:** `SRV-340`.
- **Path:** the first such account stores an empty address, marked as proven. The second breaks the
  unique index on the address and is refused for good.
- **Fix:** refuse a sign-in with no proven address, or store no address for it.

### W616 -- low -- A rotation rewrites the inviter of each row, so a reclaim tells the wrong member or none

- **Where:** `crates/ambre-server/src/db/members.rs:831`-`:838`;
  `crates/ambre-server/src/db/users.rs:321`-`:324`.
- **Rule:** `SRV-295`, the fix of `W67`.
- **Path:** an account under an unproven address settles a rotation. Each row, its own included,
  then names that account as the inviter. The real holder of the address signs in, and the
  reclaim finds no inviter to tell.
- **Impact:** limited to the rows that predate the retired setup route.
- **Fix:** keep the inviter in a column no rotation writes.

### W617 -- low -- The rate window of an address holds one IPv6 address

- **Where:** `crates/ambre-server/src/middleware/rate_limit.rs:92`-`:117`.
- **Rule:** `SRV-094`, `SRV-019`.
- **Path:** a caller with one `/64` takes a fresh source address, and so a fresh window, per
  request.
- **Fix:** key an IPv6 caller by its `/64`.

### W618 -- low -- A failed index write repeats the object put

- **Where:** `crates/ambre-server/src/ws/handler/message/handlers.rs:497`-`:506` around `:645`-`:649`.
- **Rule:** `SRV-336`.
- **Path:** the put succeeds, the row write fails, and the retry loop puts again, up to four times.
- **Impact:** robustness alone, with no attacker.

### W619 -- low -- The chart of a release carries no provenance, and the provenance gate reads one way to push

- **Where:** `.github/workflows/release.yml:153`-`:156`; `scripts/image_provenance.py:98`-`:131`.
- **Rule:** `SRV-354` covers images alone; `SRV-308` gives the chart no integrity of its own.
- **Path:** a holder of the package write right replaces the chart of a version with one that names
  other digests. An operator verifies the list of images of the release, then installs the chart
  from the registry, and nothing compares the two. The gate also misses an image pushed through
  `buildx --push`, a registry output, `oras`, `crane` or `skopeo`.
- **Fix:** attest the digest of the chart, and widen the gate to those forms.

### W620 -- low -- A release runs on any pushed version tag, from any commit

- **Where:** `.github/workflows/release.yml:26`-`:28`.
- **Path:** a holder of write access tags a commit no review saw. The workflow publishes images
  whose attestation verifies against that tag. Tag rules outside the repository were not visible.
- **Fix:** check that the commit is an ancestor of `main`, and put the publishing jobs under a
  protected environment.

### W621 -- low -- A link key of 64 zeros passes the patch

- **Where:** `scripts/link_key.py:99`-`:108`, `:211`.
- **Rule:** `SRV-368`, `SRV-366`.
- **Path:** the patch writes 32 zero bytes, logs that it wrote a key, and the web server starts on
  an empty slot. The relay then refuses to start under `SRV-364`.
- **Fix:** refuse that value.

### W622 -- low -- The compose stack empties the live volume while the web server reads it

- **Where:** `deploy/compose/compose.yml:180`-`:185`, `:206`-`:230`.
- **Rule:** `SRV-369` holds the first start alone.
- **Path:** a second `up`, or a rotation, runs the copy again. For some seconds the web server
  answers from an empty or unpatched tree. The failure is closed: an empty slot names no thread.
- **Fix:** copy and patch into a new directory, then rename it into place.

### W623 -- low -- The chart names no trusted proxy

- **Where:** `deploy/chart/ambre/templates/web.yaml:15`-`:61`.
- **Rule:** `SRV-285`.
- **Path:** behind a load balancer that hides the address of the caller, every user shares one
  rate window, and one caller spends it for all.
- **Fix:** values for the trusted proxies and a PROXY protocol listener, as the compose file has.

### W624 -- low -- Two secrets ride on command lines

- **Where:** `deploy/compose/compose.yml:40` (the Redis password), `:170` (the TURN secret);
  `deploy/chart/ambre/templates/redis.yaml:25`.
- **Path:** a local user of a compose host reads both from the process list. The TURN secret mints
  a TURN credential with no account, which opens `W602` to it.
- **Fix:** a mounted configuration file for each.

### W625 -- low -- The served check trusts any certificate

- **Where:** `scripts/link_key.py:223`-`:225`; both deploy guides name the command as the check
  after a rotation.
- **Fix:** verify by default, with a flag for the test stacks.

## Info

Link key, receipts and erasures:

- A rotation of the link key is an act of the relay alone, and it turns every receipt into none
  (`ZK-058`). The check of `ZK-059` zeroes the slot, so it cannot see a changed key. After a
  rotation, a relay that hides a thread and answers no fresh receipt gets the owner asked to erase
  it, where the receipt forbade the erasure before. The owner's word is the one guard left. The
  spec rejects a pinned key in writing; a client that remembers the last key it counted under, and
  says when it changed, would keep the choice and show the event.
- A receipt signs the channel and the thread, not the root (`thread_erasure.rs`, `link_transcript`).
  A member may write one valid receipt beside another root. The census does not read the root, so
  no removal changes.

Sync worker:

- `crates/ambre-sync/src/updates/document.rs:871`, `:2430`: a 404 on the members read still opens a local
  owner copy for a document whose footing the session holds, when no catalogue pin names it.
- `crates/ambre-logic/src/persistence/store.rs`: the kept log is a plain row with no seal. A
  missing or unreadable row reads as a first open, in silence. `P43` stays open for those cases.
- `crates/ambre-sync/src/auth/sign_in.rs:572`-`:580`: a task that holds a clone of the Logic sink still
  reaches the Logic thread after a sign-out. No key travels that way.

Relay:

- `crates/ambre-server/src/db/users.rs:221`-`:251`: with two providers, an address that either
  issuer vouches for holds that address for every domain, first claimant first.
- `crates/ambre-server/src/routes/keys.rs:78`-`:80`: the one-shot guard of a key store reads the
  sealed seed alone, so a development account replaces its signing key once. `DEV_MODE` alone.
- `crates/ambre-server/src/routes/auth.rs:256`: each failed code exchange answers 500 and logs at
  the error level, at the price of one request per try to an anonymous caller.
- `crates/ambre-server/src/db/content.rs:283`-`:287`: a head position past the signed 64-bit range
  is stored as the largest value, so the served head differs from the signed one.
- `crates/ambre-server/src/log_guard.rs:67`-`:69`: the guard of `ZK-030` runs in tests alone, over
  the relay's own targets, and reads only runs of 32 hex digits or more.

Deploy:

- The headers file carries no `Strict-Transport-Security`, no `nosniff` and no referrer policy.
- The answers of `/api` and `/sfu` carry none of the page headers; they are JSON, so no path was
  found.
- The page and the loaders carry no `Cache-Control`, as `SRV-371` asks, so a heuristic cache can
  keep an older page after an upgrade.
- The image installs unpinned system packages over a base pinned by digest, and Trunk fetches its
  binding tool at build time.
- The SFU of the chart runs on the host network, outside every NetworkPolicy. The stores of the
  chart speak no TLS. The egress to the cluster DNS is open.
- The compose stack keeps the relay, the store and the SFU signalling on the loopback of the host,
  where any local process reaches them with forged proxy headers.
- The chart test of a release installs the chart of the checkout under test values, not the pinned
  chart it gates, and the release is created before the images or the chart test pass.
- The patch of the link key is not atomic. A failure between the write and the compression leaves
  a patched file, which a restarted init container then refuses until the pod is deleted.
- The setup scripts keep a private key in a temporary file that only an exit trap removes.
- `kubectl apply` of the Secret stores each value again in the annotation of that Secret.

## Status of the earlier findings

One line each, against `1808a33`. "Not verified" means the line rests on code this pass did not
read.

Blind pass of 2026-11-17:

| Finding | Status | Evidence |
| :-- | :-- | :-- |
| `P33` | fixed | `ambre-trame/src/logic/formula/functions/builtins_b.rs:104`, `vm.rs:429`; `TRAME-313` |
| `P34` | fixed | `ambre-trame/src/logic/formula/vm.rs:173`; `TRAME-314` |
| `P35` | fixed | `ambre-trame/src/logic/merges.rs:254`-`:262`; `TRAME-315` |
| `P36` | fixed | `ambre-prose/src/logic/layout/pass.rs:685`, `logic/tables.rs:147`; `PROSE-140` |
| `P37` | fixed | `ambre-toile/src/logic/interop/raster.rs:221`-`:229`; `TOILE-307` |
| `P38` (`N42`) | fixed | `ambre-server/src/routes/share.rs:651`-`:663`, `:741`-`:757` |
| `P39` (`N43`) | not verified | the marker stands at `ws/handler/mod.rs:364`; the path was not traced |
| `P40` (`N44`) | partly | one link binds one digest; two links for one identifier reopen it (`W608`) |
| `P41` | fixed | `ambre-server/src/error.rs:228`-`:281` (`FaultText`) |
| `P42` | not verified | the cited call code changed; it is out of this scope |
| `P43` | partly | a footing and a key identifier outlive the session; a first open, a lost row and the missing compare stay open |
| `P44` | fixed | `ambre-crypto/src/hash.rs:46`-`:51`; `ambre-sync/src/sharing/directory.rs:655`-`:665` |
| `P45` | fixed | `ambre-sync/src/documents.rs:278`-`:335`, `:413`-`:429` |
| `P46` | partly | a revoke caps its member; a light subscription reads no cap, and `W606` signs no cap |
| `P48` | fixed | `ambre-toile/src/logic/state/groups.rs:881`-`:905`; `TOILE-306` |
| `P49` | fixed | `ambre-toile/src/message/mod.rs:499`-`:505`; `ambre-app/src/host/mod.rs:97`-`:121` |
| `P50` | fixed | `ambre-app/src/platform/browser.rs:1050`-`:1056`; `DOCFILE-021` |
| `P51` | fixed | `ambre-xlsx/src/read.rs:103`, `ods/read.rs:541`; `TRAME-IO-097` |
| `P52` | fixed | `ambre-convert/src/engine/html.rs:150`-`:176`; no row names it |
| `P53` | fixed | `ambre-xlsx/src/read.rs:149`-`:159`; `TRAME-IO-098` |
| `P54` (`N45`) | fixed | `ambre-server/src/ws/handler/mod.rs:312`-`:326` |
| `P55` | fixed | `ambre-server/src/middleware/rate_limit.rs:177`-`:192`; the setup route is gone |
| `P56` | fixed | migration `20261119000200`; `ambre-server/src/routes/orgs.rs:441`-`:446` |
| `P57` | fixed | `ambre-sync/src/key_vouch.rs:175`-`:188` |
| `P58` | fixed | `ambre-sync/src/membership_log/log.rs:1506`-`:1513` |
| `P59` | partly | the wrap binds its document and a domain; the additional data of an update, a snapshot and an ephemeral still carry no domain (`pipeline.rs:495`-`:499`) |
| `P60` | partly | the credential lives 300 s (`ambre-sfu/src/turn.rs:21`); an open allocation outlives it, as the spec states |
| `P63` | fixed | each label ends on the handle of the resolved user; `PRESENCE-017` |
| `P64` | fixed | `ambre-app/src/host/web_embed.rs:131`-`:144`; `ZK-048` |
| `P65` | fixed | `ambre-convert/src/engine/webp.rs:29`-`:43`; the module still decodes the full size inside |
| `P66` | partly | the chain bound and the style lookup are fixed; a converter thread held lost is still never ended (`ARCH-132`) |

First pass and passes A to D of 2026-11-19. The roadmap ticks each one; this table reads the code.

| Finding | Status | Evidence |
| :-- | :-- | :-- |
| `W67` | partly | no route creates an unproven account now; a reclaim tells the inviter, except after a rotation (`W616`) |
| `W68` | fixed | `ambre-server/src/db/content.rs:637`-`:692`; `routes/sync.rs:327`-`:333` |
| `W69` | fixed | unique index of migration `20261119000100`; proof at `routes/keys.rs:33`-`:58` |
| `W70` | fixed | `ambre-server/src/main.rs:515`-`:524` |
| `W71` | partly | the hop, the count and the configuration route are fixed; an anonymous provider login still spends the window a refresh shares, and `W617` |
| `W72` | fixed | `ambre-opc/src/tree.rs:24`, `:56`-`:75` |
| `W100` | fixed | by the tests at `ambre-crypto/src/strength.rs:715`-`:721`; the estimator was not traced by hand |
| `W101` | fixed | `ambre-protocol/src/snapshot_confirm.rs:56`-`:85`; `ambre-sync/src/snapshot_trust.rs:54`-`:75` |
| `W102` | not verified | the fix lives in `ambre-logic` (`AUTHOR-032`), the other auditor's scope |
| `W103` | fixed | `ambre-crypto/src/keys/seed.rs:178`-`:211` |
| `W104` | fixed | `ambre-crypto/src/strength.rs:205`-`:211` |
| `W200` | partly | fixed for a document open at the ask; open for one that is not (`W600`) |
| `W201` | partly | fixed with a footing; without one the listing walks from the served anchor (`W612`) |
| `W202` | fixed | `ambre-sync/src/withheld.rs:182`-`:190`, `:246` |
| `W203` | partly | the author-bound confirmer is refused; the reverse and the two-hop forms pass (`W607`) |
| `W204` | fixed | `ambre-sync/src/auth/sign_in.rs:566`-`:630`; one residue under Info |
| `W205` | fixed | `ambre-sync/src/updates/document.rs:2156`-`:2158` |
| `W206` | fixed | `ambre-sync/src/websocket/socket.rs:213`-`:222`; `http.rs:836`-`:885` |
| `W207` | fixed | `ambre-sync/src/updates/document.rs:83`-`:85` |
| `W208` | partly | a 404 is refused for a pinned document alone; see Info |
| `W209` | not verified | scripts and recipes this pass did not read |
| `W300` to `W304` | fixed | `ambre-odt/src/read.rs:299`-`:303`, `:49`-`:79`; `ambre-pptx/src/read/mod.rs:108`; `ambre-prose-form/src/word_read.rs:431` |
| `W305` | fixed | each cited walk carries a lookup or a cap; the loop bodies were read at their head alone |
| `W306` | fixed | checked arithmetic at the four sites; the workspace still sets no overflow check |
| `W307` | fixed | `ambre-xlsx/src/xml.rs:130` and the four readers |
| `W400` | fixed | `ambre-murmure/src/logic/delta/update.rs:290`-`:300`, `:623`-`:634`; the overlay and the fold were not read |
| `W401` | fixed | `ambre-murmure/src/logic/delta/update.rs:383`-`:385`, `:502`-`:505` |
| `W402` | fixed | `ambre-server/src/db/channels.rs:462`, `:712`; the store script was not read |
| `W403` | fixed | `ambre-app/src/signin.rs:94`-`:105` |
| `W404` | fixed | `ambre-server/src/hot_tail/batch.rs:128` |
| `W405` | fixed | `ambre-server/src/db/members.rs:819`-`:826` |
| `W406` | fixed | `ambre-server/src/supervise.rs:50`-`:61` |
| `W407` | fixed | `ambre-server/src/oidc.rs:290`-`:300` |

## Checked and found sound

- The link receipt: its own domain, the channel and the thread at fixed widths, strict
  verification, the pinned key alone (`erasure.rs`, `linked_under`). A receipt of another channel,
  another thread or another key counts as none.
- The slot: marker then 32 atomic bytes of a `#[used]` static; an empty slot gives no key outside a
  test or a `dev-login` build, and the release hook refuses that feature.
- The link seed: required outside `DEV_MODE`; a named key that is not its public half stops the
  start (`main.rs:193`-`:216`); the seed text is a wiped type; the start logs the public key alone.
- The receipt routes: a registration asks a writing role on the `meta` and ownership of the new
  document; the ask for a receipt asks membership, signs under the current seed and writes nothing.
- The erasure route: owner, or a writer of a `meta` with no owner; strict signature under the key
  of the session; refused for a grouped document; the channel row lock orders it against a link.
- The census: a named document the listing lacks fails before any erasure; the owners come from the
  log walked from the footing; the threads set apart are a subset of the hidden ones.
- The patch script: one marker over every wasm file, bounds checked, an empty slot before a write,
  the cache rule required, the development key refused without its flag.
- The relay remainders: the guarded push, the dirty set order, the flush lock with a compared
  token, the refresh record written with its lifetime in one script, the segment lock scripts, the
  purge with its tombstone. `secrets/tests.rs` holds what it names. `hot_tail/write_cost.rs` is a
  load run under test, with no product path.
- The channel listing and delete routes: the same 403 for an unknown channel and a stranger; the
  self-join caps the role at editor.
- The workflows: every action pinned by commit, no `pull_request_target`, event data reaches a
  shell through the environment, attestation rights on the image job alone, no cache path from a
  pull request to a release.
- The images: bases pinned by digest, the toolchain installer checked by digest, locked builds, no
  seed in a layer or a build argument.
- The chart: every credential a reference to one Secret, default deny in both directions on each
  pod, non-root pods with a read-only root and no service account token.
- The provider sign-in: issuer, audience, nonce, asymmetric algorithms, time claims; discovery
  with no redirect, a deadline and a size cap; the account keyed by issuer and subject.
- The proof of a key registration: domain, account and both keys, strict verification before the
  write.
- The wrap, the sealed seed, the media address and the fingerprint: each binds its domain and its
  subject (`ecdh.rs`, `keys.rs`, `commitment.rs`, `hash.rs`).
- The log walk and the footing: anchor, position, digest chain, role clamp, one key per member.
- The parsers of relay input: `json.rs` forwards to `serde_json` and refuses trailing bytes;
  `base64.rs` reads one canonical text per value.

## Second round, 2026-12-01

The owner asked for a second round over the list this addendum left unread, in five steps. The
tree is the same, `1808a33`. The method is the same: nothing built or run, one lead read and at
most two scoped reads at a time, and the lead re-read each medium finding in the code. The
identifiers continue from `W626`.

### Step 1: the rest of the Sync worker

Read: the send path, the settle start and the snapshot upload of `updates.rs`; the unread ranges
of `websocket.rs`, `http.rs` and `auth.rs`; `lib.rs` from line 930; `rekey.rs`,
`space_rotation.rs`, `local_store.rs`, `pipeline.rs`, `settings.rs`, `media.rs`, `log.rs`,
`docfile.rs`, `renewal.rs`, and `kept.rs` 160 to 890.

#### W626 -- medium -- A renewal in flight at a sign-out writes the kept session back, seed included

- **Where:** `crates/ambre-sync/src/kept/session.rs:219`-`:265` (`rotate_under` loads the record, awaits
  the relay, then writes the record with the new refresh token), `:510`-`:518` (the erase is
  queued, and marks nothing), `:758`-`:770` (a write with no key held draws a fresh key);
  `crates/ambre-sync/src/auth/sign_in.rs:636`-`:641` (the sign-out).
- **Rule:** `SRV-324` (a sign-out erases the kept session), `ZK-051`. The spec table of the kept
  session names the sign-out as the one act that ends access for a person at the device.
- **Path:** no attacker is needed. A relay that delays its answer widens the window to 30 s.
  1. Alice runs a kept session. A renewal starts: `rotate_under` loads the record, with the seed,
     and awaits the relay.
  2. Alice signs out. The erase lands: the record is deleted and its key dropped.
  3. The relay answers the renewal. The task still holds the record it loaded. It encodes the
     user, the new refresh token and the Master Seed, and writes them. With no key held, the
     write draws a fresh key and stores it beside the record.
  4. The next load of the page opens the record and resumes the session with no passphrase,
     while the relay still honours the new token.
  5. A second tab gives the same case: one tab signs out while the renewal of the other is in
     flight.
- **Impact:** on a shared device, the next person to open the page gets the signed-out account
  and its keys. Even with the token refused, the sealed seed and its key stay on the device.
- **Fix:** after the relay answers, load the record again under the lock, and write only when it
  still holds the token that was sent. Give the vault a generation that an erase ends. Revoke the
  pair a renewal obtained after the session ended.
- **Not read:** what the relay does with a sign-out that carries a token already rotated.

#### W627 -- medium -- A snapshot is sealed under the current key while the edits it folds are held back from that key

- **Where:** `crates/ambre-sync/src/updates/document.rs:2084`-`:2097` (`snapshot_upload` reads
  `sealing_key()` alone); `crates/ambre-sync/src/lib.rs:1390`-`:1396` (`sealing_key` reads the log
  gate, not the debt); `crates/ambre-sync/src/websocket/socket.rs:2004`-`:2006` (`SnapshotRequired` asks
  the Logic thread with no condition). The edit path and the presence path both test
  `rekey.owes()` and `head_watch.holds_edits()` (`updates.rs:2157`, the fix of `W205`).
- **Rule:** `SYNC-041`, `SYNC-224`, `SYNC-274`. `SYNC-274` names presence, and no row names the
  snapshot.
- **Path:** the attacker is the relay with a member who left or was removed, Carol, who holds the
  current key.
  1. Carol leaves document D. The document of Bob owes a rotation.
  2. Bob edits. Each edit is held, unsealed, until the rotation pays. The relay fails the payment,
     so the debt stands.
  3. The relay sends `SnapshotRequired` for D.
  4. The Logic thread exports a snapshot of its state, the held edits included.
  5. `snapshot_upload` seals it under the current key and puts it through the link of the relay.
  6. Carol opens the blob.
- **Impact:** every edit Bob made after the removal reaches the removed member, on the demand of
  the relay, with no warning. The hold that `SYNC-224` puts on edits is void.
- **Fix:** refuse a snapshot upload while a rotation is owed or a head is under check, as presence
  does, and add a row beside `SYNC-274`.
- **Not read:** the export in the Logic thread beyond its call site. The path rests on the export
  holding the local edits not yet sent.

#### W628 -- medium -- A rotation that is tried again wraps the same new key for each member set it read

- **Where:** `crates/ambre-sync/src/sharing/directory.rs:1728` (the new key is drawn before the loop),
  `:1762`-`:1768` (each try wraps it for the members of that read), `:1798` (a `MembersChanged`
  answer starts another try); the same shape in the channel rotation at `:1861` and `:1933`.
- **Rule:** `SYNC-143` (build again from a fresh read), `SYNC-041`.
- **Path:** the attacker is the relay with Eve, a member removed during the rotation.
  1. Document D owes a rotation. Bob edits, and the first try walks a log that still holds Eve.
     It wraps the new key K for Eve and posts.
  2. The relay keeps the copy of Eve and answers `MembersChanged`.
  3. The revoke of Eve lands in the log.
  4. The second try walks the full log, wraps the same K without Eve, and the relay answers that
     the rotation is done.
  5. K becomes current, and the held edits of Bob are sealed under it.
- **Impact:** Eve opens what Bob writes after her revoke, until a later walk finds the key of the
  revoke.
- **Fix:** draw the key inside the loop, one per try.
- **Not read:** whether a peer that fetches K refuses it, and whether the revoke path tries again
  the same way.

#### W629 -- low -- A presigned link is any address the relay names

- **Where:** `crates/ambre-sync/src/http/rows.rs:1436`-`:1450`, `:1550`-`:1569` (`fetch_bytes` takes the
  link as served), `:914`-`:926` (no redirect, credentials or referrer mode is set);
  `crates/ambre-sync/src/websocket/socket.rs:2008`-`:2016`.
- **Rule:** no row. `ZK-008` and `ZK-014` bind the relay side alone.
- **Path:** the relay pushes `SnapshotAvailable` for an open document, then answers the download
  link with a loopback, intranet or third-party address. The worker fetches it from the network
  position of the user. A media upload link sends a put of the sealed blob the same way.
- **Impact:** blind request forgery from the browser of the user, and the address of the user
  shown to a host of the relay's choice. No token leaves: a bearer rides a relay route alone.
- **Fix:** pin the origin of the object store at install, as the link key is pinned, or at least
  require `https` and refuse loopback and private hosts. Set the redirect mode to an error.

#### W630 -- low -- Frames the relay pushes start work and state with no bound

- **Where:** `crates/ambre-sync/src/websocket/socket.rs:375`-`:402` (`ReplayStopped` adds a map entry and
  a timer for any document identifier, held or not); `crates/ambre-sync/src/updates/document.rs:238`-`:278`
  (one fetch per announce, up to 128 MiB each, with no cap in flight);
  `crates/ambre-sync/src/websocket/socket.rs:2053`-`:2102` (a members read or a listing per frame).
- **Rule:** `SYNC-277` bounds one answer. No row bounds the answers in flight.
- **Path:** the relay pushes frames with fresh identifiers, and the worker grows until it aborts.
- **Impact:** the worker and its unsent edits are lost. A relay can refuse service anyway.
- **Fix:** ignore a frame for a document that is neither open nor watched, and allow one fetch in
  flight per document.

#### W631 -- low -- Each log line of the worker leaves a mark and a measure that nothing clears

- **Where:** `crates/ambre-sync/src/log.rs:40`-`:48` (no level gate in a release worker),
  `:151`-`:157` (one mark and one measure per line); `crates/ambre-sync/src/http/rows.rs:1241`-`:1253`
  (an error text of the relay, up to the answer ceiling, goes into the line).
- **Rule:** `SYNC-305` asks for the mark and the measure. No row bounds them.
- **Path:** each update received adds two entries for the life of the worker. A relay speeds the
  growth with frames that each log a line. Not verified in a browser: the size of that buffer.
- **Impact:** the memory of the worker grows with the session. Document and user identifiers also
  sit in the console of a release build.
- **Fix:** clear each mark after its measure, gate the debug level out of a release, and cut a
  text of the relay before it is logged.

#### W632 -- low -- An upload that meets an address already held confirms a blob it never read

- **Where:** `crates/ambre-sync/src/media.rs:480`-`:501`.
- **Rule:** `SYNC-228` works as written. `SYNC-052` catches the result at each download alone.
- **Path:** the attacker is one writer, Mallory. She computes the address of a file Alice will
  attach, puts junk under it and confirms. The upload of Alice meets the conflict, skips its put,
  confirms, and reports success. Every download then refuses the blob.
- **Impact:** a chosen file can never be attached to that document, and its uploader reads that it
  was. This is the client half of the note on `routes/media.rs` in the 2026-11-19 pass.
- **Fix:** on the conflict, download and open the held blob before confirming.

#### W633 -- low -- The relay names the snapshot identifier an author confirms and adopts

- **Where:** `crates/ambre-sync/src/updates/document.rs:2291`-`:2292` (the blob seals the minted
  identifier), `:2323`-`:2325` (the confirmation signs the identifier the relay answered).
- **Rule:** `SYNC-258`, `SYNC-030`, `AUTHOR-031`.
- **Path:** the relay answers the record of a snapshot with another identifier. The author signs a
  confirmation for it, marks it known, and names it as the parent of its later updates.
- **Impact:** a signed confirmation for an identifier the blob does not seal. An opener still
  refuses that blob, so no forged start was found.
- **Fix:** fail the upload unless the answered identifier is the minted one.

#### W634 -- low -- The relay sets the author clock to any value

- **Where:** `crates/ambre-sync/src/updates/document.rs:1658`-`:1685`; `crates/ambre-sync/src/websocket/socket.rs:2033`-`:2045`.
- **Rule:** `SYNC-147`; `SYNC-306` reads the clock as the cap of a departure.
- **Path:** the relay sends `ClockRefused` with an expected clock of its choice. A low value makes
  the author sign two frames at one clock. The largest value pins every later delta there.
- **Impact:** the pair of author and clock is no longer unique under an honest key, and a cap of
  that author is void or too low. No nonce repeats: the nonce is drawn, not counted.
- **Fix:** refuse an expected clock at or below the highest one an echo confirmed.

#### W635 -- low -- The rows of one document share one additional data at rest

- **Where:** `crates/ambre-sync/src/local_store.rs:16`-`:58`.
- **Rule:** `RESID-025` and `RESID-027` hold as written. No row covers a swap or a rollback.
- **Path:** whoever writes the browser database of the origin, the script of `W601` included,
  replaces the snapshot row with an older one or with a delta row. Each row opens: the key is per
  account, and the place it binds is the document alone.
- **Impact:** an older or partial local copy opens as valid.
- **Fix:** bind the kind of the row and its horizon or sequence into the additional data.

#### Info, step 1

- `crates/ambre-sync/src/websocket/socket.rs:2081`-`:2123`: a `DocumentRevoked` frame, or a refusal of
  the relay, drops the state of a document and tells the Logic thread that the user was removed,
  on the word of the relay alone. `SYNC-160` and `SYNC-167` ask for it. What the applications
  erase afterwards was not read.
- `crates/ambre-sync/src/websocket/socket.rs:1885`-`:1936`: `PeerLeft` and `SnapshotDropped` carry no
  signature, so the relay shows a member as gone, or makes a client finalize a segment again.
- `crates/ambre-sync/src/auth/sign_in.rs:1005`-`:1010`: a recovery compares the signing key of the words
  with the key the relay served, not with the key the session holds. No gain was found.
- `crates/ambre-sync/src/auth/sign_in.rs:316`, `:1175`-`:1179`: the account a first key store signs for
  is the one the sign-in answer named. An unlock then adopts the account `/auth/me` names with
  no compare. Only a resume compares the two.
- `crates/ambre-sync/src/settings.rs:39`-`:54`: on a device that kept no pointer, a relay that
  answers 404 gets a second settings document claimed, so that device starts from defaults.
- A sign-out sends the old refresh token again when a renewal is in flight, so one token is sent
  twice.

#### Checked and found sound, step 1

- The send path: the holds run before any clock or seal, in the order refused, gate, debt, head
  check; a dropped frame is wiped; an older key is refused at install.
- The seals: the key identifier is checked against the key, and the additional data is the whole
  public part. The missing domain per frame kind is `P59`.
- The snapshot draft: both seals share one horizon, and the confirmation signs the document, the
  identifier, the horizon, the author and the digest of the blob.
- The rotation: it wraps only for a key the walked log signs for a present member; a row the relay
  adds gets no copy; the link and the copies go in one request.
- The relay address comes from the location of the worker, never from an answer.
- Tokens: in the bearer header or the refresh body alone; redacted in debug output; never on an
  object link.
- The unlock, the passphrase change and the recovery: the floor runs first, the salt is drawn on
  the client, and no passphrase, word or seed reaches a log, an error or a request.
- The development sign-in: every path sits under its feature.
- Media: a download checks the writer, the signature, the additional data and the recomputed
  address before use.
- The settings pointer: an open with no pin passes only on a wrap or an entry of the user's own
  key.
- `docfile.rs`: exact version, fixed header, cost not read from the file, one answer per failure.
- The local store key is derived per request from the seed and never stored.
- No `unwrap`, `expect` or raw index on bytes of the relay in the ranges read; the counts saturate.

### Step 2: the primitives of `ambre-crypto`

Read whole, by the lead: `aead.rs`, `signature.rs`, `passphrase.rs`, `envelope.rs` and
`keys/recovery.rs`, with `split_anchored` of `keys.rs` and the lock entries of their crates.

#### W636 -- low -- The work memory of Argon2id is freed with no wipe

- **Where:** `crates/ambre-crypto/src/passphrase.rs:113`-`:124` (`argon2id` calls
  `hash_password_into`, which allocates its 64 MiB of blocks); `Cargo.toml:110` (`argon2` with no
  feature); `Cargo.lock`, where `argon2` 0.5.3 holds no `zeroize` dependency.
- **Rule:** `ZK-019`. The spec admits the working state of a primitive on the stack, and names the
  BLAKE2b state. It says nothing of 64 MiB of heap.
- **Path:** a person unlocks, then signs out. The blocks of the last derivation stay in the freed
  heap of the worker, and a wasm memory never shrinks. The user key is a hash of the last blocks,
  so a read of that memory rebuilds the key that opens the sealed seed. Not verified: that the
  `zeroize` feature of the crate wipes the blocks.
- **Impact:** hygiene alone. The reader of that memory is a debugger, a crash dump or a device
  image, not a script of another origin. A sign-out is the moment the spec promises that nothing
  of the session stays.
- **Fix:** turn on the `zeroize` feature of the crate, or allocate the blocks through
  `hash_password_into_with_memory` and wipe them in the Secret module.

#### Info, step 2

- `crates/ambre-crypto/src/signature.rs:28`-`:45`: the signed message of an envelope opens with a
  length prefix and carries no domain text of its own. Every other transcript opens with a domain
  text, so no two read as one another today. The margin is the first four bytes.
- `crates/ambre-crypto/src/keys/seed.rs:68`-`:95`: the reader of the recovery words scans the
  list for each word, so its time follows the index of the word. No remote party measures it.

#### Checked and found sound, step 2

- The seal: a 24-byte nonce drawn per seal, the additional data passed whole, one error for every
  failed open.
- The row seal of the local store: a layout byte, exact slices, no index that can fail.
- A wrapped key opens only at 32 or 64 bytes, and a key with no anchor grants nothing to an open.
- The envelope opens in the order signature, commitment, cipher, and its debug form prints the
  length alone.
- Signatures: strict verification everywhere, and each field framed by its length.
- The passphrase: Argon2id version 0x13, 64 MiB, 3 passes, 1 lane, checked at compile time; the
  output is built in place inside a wiped type; the sealing key takes only a passphrase the floor
  admitted.
- The recovery words: 24 words, the checksum compared before the seed leaves the function, and no
  reallocation of the text that holds them.

### Step 3: the rest of the relay

Read by the lead: `routes/orgs.rs` 100 to 464, `routes/answers.rs`, `compaction.rs` and
`hot_tail.rs` outside their tests, and the guards of `db/orgs.rs`. Read by a scoped read:
`db/members.rs` and `db/content.rs` whole, `db/channels.rs` 340 to 535 and 660 to 1640,
`routes/channels.rs` 63 to 640 and 895 to 1085, and `routes/share.rs` at the call sites.

#### W637 -- medium -- Any member leaves one grouped document, and that document refuses every delta for good

- **Where:** `crates/ambre-server/src/routes/share.rs:424`-`:462` (`revoke_from_document` reads
  the role through the `meta`, and writes on the identifier of the path);
  `crates/ambre-server/src/db/members.rs:469`-`:499` (`remove_document_member` deletes no row of a
  grouped document, then marks it as owing a rotation), `:628`-`:644` (a document owes when it or
  its `meta` owes).
- **Rule:** `SRV-122`, `SRV-302`, `SRV-103`. The family of `W603`, through another route.
- **Path:** the attacker is one member of a channel or of a direct message, a viewer included.
  1. Mallory sends the removal of herself on the active segment, not on the `meta`. The relay
     finds her row through the `meta`, and a member may always remove itself.
  2. The segment holds no member row of its own, so nothing is deleted. Mallory stays a member.
  3. The relay marks the segment as owing a rotation, and raises its mirror in the ephemeral
     store.
  4. Every delta to the segment is refused. The members list of the `meta` shows no debt.
  5. A rotation of the `meta` clears the mark of the `meta` alone. A close moves writing to a new
     segment, and Mallory repeats there. A thread or an amendments document takes the same call.
- **Impact:** one viewer makes a channel unwritable, and removing her does not clear it. Only a
  rotation posted on the segment itself would. Not read: whether any client posts one.
- **Fix:** refuse the member, role and rotation routes on a grouped document that is not the
  `meta`, or resolve the write to the document that decides access. The same refusal closes
  `W603`.

#### W638 -- low -- A fold commit records the amendments horizon its caller names

- **Where:** `crates/ambre-server/src/db/channels.rs:1045`-`:1116` (the commit bounds the number
  by the earlier fold and by its range alone), `:955`, `:990` (the next lease reads it).
- **Rule:** `SRV-205`, `SRV-207`, `SRV-211`.
- **Path:** one editor takes the fold lease, records a correct snapshot, and commits with the
  largest horizon. A member confirms, and the confirmation does not carry that number. Every later
  fold lease then answers that nothing is left to fold.
- **Impact:** later erasures of that segment never fold, so the final snapshot keeps what they
  erase. After the confirmation, nothing clears it.
- **Fix:** store the horizon with the lease, and require it at the commit.

#### W639 -- low -- The last-owner guard of an organization has a write skew

- **Where:** `crates/ambre-server/src/db/orgs.rs:293`-`:345`, `:399`-`:465` (the target row is
  locked, then the owners are counted, under no common lock).
- **Rule:** the last-owner rule of `ambre-spec-organizations.md`; the row was not read.
- **Path:** an organization holds two owners. Two requests at once each remove or demote one of
  them. Each locks another row, each counts two, and both commit.
- **Impact:** an organization with no owner: nobody manages its members, its recovery or its
  delete. A document does not have the skew: each such write locks the document row first.
- **Fix:** lock the organization row first, as a document does.

#### W640 -- low -- A departure from a space leaves a private channel with members and no owner

- **Where:** `crates/ambre-server/src/db/channels.rs:1391`-`:1411` (the member row of each private
  channel is dropped with no owner check); `crates/ambre-server/src/routes/channels/handlers.rs:1012`-`:1026`
  (an owner of the space stands in for a public channel alone).
- **Rule:** `SRV-136`, `SRV-174`.
- **Path:** the sole owner of a private channel leaves its space, or is removed from it. The
  channel stays with its other members.
- **Impact:** nobody removes a member, changes a role or deletes the channel. Each writer gains
  the erasure of thread names (`SRV-359`).
- **Fix:** promote a member at that departure, or let an owner of the space delete the channel.

#### W641 -- low -- A direct message asks no consent, and a departure leaves a second channel for one member set

- **Where:** `crates/ambre-server/src/routes/channels/handlers.rs:904`-`:984` (a member needs only to
  exist); `crates/ambre-server/src/db/channels.rs:1552`-`:1564` (the lookup takes the lowest
  channel identifier, which the caller chose), `:200`-`:222` (the listing has no bound).
- **Rule:** `SRV-175`, `SRV-176`.
- **Path:** the attacker is any account, Mallory.
  1. She creates a direct message with Alice and Bob under a low channel identifier, then leaves.
  2. A later request for the direct message of Alice and Bob answers her channel, ahead of a
     genuine one.
  3. Repeated with one victim, the create and the departure add rows to the listing of that
     victim with no bound, each with a share notice.
- **Impact:** two members land in a channel a third party created, whose key she holds until a
  rotation. The listing of a victim grows at will.
- **Fix:** fix the member set of a direct message at its creation, and bound the channels an
  account may be added to. Not read: `db/limit.rs`, which may hold a quota.

#### W642 -- low -- One writer keeps a closing segment from locking

- **Where:** `crates/ambre-server/src/db/channels.rs:672`-`:675` (the grace period restarts at the
  latest delta).
- **Rule:** `SRV-199`, `SRV-196`.
- **Path:** an editor sends one delta to the closing segment within each grace period. No lease is
  granted, and each later close is refused. Not read: the delta path of a closing segment.
- **Impact:** the active segment grows without bound. A direct message cannot remove that writer.
- **Fix:** bound the grace from the close.

#### W643 -- low -- A move of the inline tail holds a database connection across a store put with no deadline

- **Where:** `crates/ambre-server/src/hot_tail/batch.rs:98`-`:131` (the transaction opens, the batch is
  put, then the rows are pointed at it); `crates/ambre-server/src/main.rs:106` (20 connections).
- **Rule:** no row. `SRV-336` gives the put of one delta a deadline, and the batch put has none.
- **Path:** the object store stalls. Each document whose tail passes its watermark holds one
  connection for the length of the stall. The tail lock is taken with no wait, so one document
  holds one connection. Twenty documents hold the pool.
- **Impact:** every route of the relay fails while the store is slow. No attacker stalls the
  store, so this is robustness.
- **Fix:** put the batch before the transaction opens, or give the put the deadline of a delta.

#### Info, step 3

- `crates/ambre-server/src/routes/orgs.rs:280`-`:326`: an owner or an admin adds any account to an
  organization with no word from that account. The recovery route answers only what that account
  escrowed for that organization, so the membership alone gives nothing.
- `crates/ambre-server/src/routes/orgs.rs:300`-`:316`: the rank clamp admits an equal rank, so an
  admin demotes or removes another admin.
- `crates/ambre-server/src/compaction.rs:79`-`:121`: the ask for a snapshot goes to the one writer
  whose delta crossed the check, and the claim holds 300 s. A writer that ignores it delays the
  snapshot by that time.
- A lease that expired can be taken again for ever by any writer. The deltas stay, so it is a
  delay.

#### Checked and found sound, step 3

- The membership log: one place per entry, counted under the document lock; the entry and the row
  change share one transaction; a stored entry binds its document.
- The re-wrap of a rotation: fewer keys than rows is refused, a member added since the read gives
  `MembersChanged`, and a removal that races stores no wrap for the removed member.
- The last owner of a document: each demotion and removal locks the document before it counts.
- The leases: a commit needs the lease identifier, live by the clock of the database; the
  snapshot is bound to its segment and to the horizon the relay chose.
- The self-join: ordered against a departure by a lock on the space, with the role capped.
- A direct message: duplicates and self refused, the member budget checked first, one member set
  serialized by an advisory lock.
- The trim: it deletes only at or under a confirmed snapshot, whose horizon the counter bounds.
- The listings answer the rows of the caller alone.
- The organization routes: each asks a role, the rank clamps hold in both directions, and a
  threshold above one is refused.

### Step 4: the specs that bind the code above

Read by the lead: `ambre-spec-zero-knowledge.md` whole, each rule by its statement and sections
2 to 4 as prose; the rule statements of `ambre-spec-architecture.md` and of
`ambre-spec-message-bus.md` that name the Sync worker, the relay, a secret, a queue or a bound.
This step adds no numbered finding. It ties six findings to the text they contradict.

- **`W600` against the model.** Section 2 states that the relay "forges no seal", whatever it
  sends. `W600` is a relay that chooses the key a member seals under, which gives it every later
  payload of that member with no forged seal. The sentence holds by its letter, and its purpose
  does not.
- **`W626` against the kept session.** The threat table of the kept session answers a person at
  an unlocked device with one line: a sign-out erases the record, and nothing else ends that
  access. `SRV-324` and `ZK-051` rest on it. The test of `SRV-324` covers a renewal that starts
  after the sign-out, not one in flight.
- **`W627` against the holds.** `SYNC-224` holds an edit back while a rotation is owed, and
  `SYNC-274` drops presence. The snapshot is the third seal of the same state, and no row names
  it. A row beside `SYNC-274` is the fix on the spec side.
- **`W601` against a rule.** `ARCH-114` requires the dev container to serve object storage under
  the origin of the page. The self-host stacks copy that shape, so the fix of `W601` changes a
  rule, not a file alone.
- **`W630` against the bus.** `BUS-026` forbids dropping an event of the Sync worker on a full
  queue, so that queue has no bound by rule. A bound belongs on what the relay may start, as
  `W630` proposes, not on the queue.
- **`W636` against the hygiene rule.** `ZK-019` lists what sits in a wiped type, and the model
  admits the working state of a primitive on the stack. The block array of Argon2id is neither.

Two statements of the zero-knowledge spec were checked against the code and hold:

- The capability bans of section 2. The relay names `ed25519-dalek` alone among the crates of
  the table, by the manifest of `ambre-server`.
- `ZK-015`, the set the relay learns of a channel. It names the root message of a thread and each
  erasure with its signer, which are the two columns the thread code added. The ask of a receipt
  stores nothing (`SRV-375`).

One statement holds by its letter and reads further than the code goes. The spec says of an
erased thread that it "loses its history". `W604` shows that the erasure itself is lost when its
signer leaves, so the thread is neither erased nor present.

### Step 5: the third-party defaults behind `W601`, `W602` and `W611`

Checked on 2026-12-01 against the documentation and the published source of each product, by web
search. No image was pulled or run, so each line names its source and its limit.

- **`W611`, confirmed.** The Caddy documentation of the global options and of the API states that
  the admin endpoint listens on `localhost:2019` by default, and that `admin off` disables it.
- **`W601`, confirmed in its two premises.** The object test suite published with Garage 2.3.0
  puts an object under a content type and asserts the same type on the get. Garage pull request
  745 states that the signature check no longer requires the content type to be signed. Not
  checked: whether a browser that receives the HTML answer runs it, which is the default for a
  top-level navigation to `text/html`.
- **`W602`, supported, not confirmed at the source.** The advisories of CVE-2020-26262 state that
  coturn refuses loopback peers by default since 4.5.2, and name no other range refused by
  default. The coturn setup guide of Synapse and a published hardening guide both add the private
  ranges by hand through `denied-peer-ip`. No primary text stating the full default list was
  found.
- **A note for `W602` and `W611`.** One summary of that CVE reports that an IPv4-mapped IPv6
  address passed the loopback refusal until coturn 4.9.0. The compose stack pins 4.7.0. If the
  report holds, a call participant also reaches the loopback listeners of the host through
  TURN: the relay on port 3000, the store, and the admin endpoint of `W611`. The first round
  wrote that `W611` is not reachable through `W602`; that sentence then falls. Not verified: the
  report rests on one secondary source.

#### Info, step 5

- The fix of `W602` should deny the IPv4-mapped forms of each range as well, and the pinned
  coturn should move to a release that carries the later fix.

## Not read

- **Third-party defaults.** Step 5 of the second round confirmed the premises of `W601` and
  `W611` from the documentation and the tests of each product, and found support for `W602`
  with no primary statement of the full list of peers coturn 4.7.0 refuses. No image was run.
  Still open: whether `docker compose up` runs an exited one-shot again (`W622`), and whether the
  client build of the image equals the build of the runner (`W610`).
- **`ambre-server`:** every test module; `routes/tests.rs`. After the second round:
  `routes/orgs.rs` 1-100; `db/orgs.rs` outside its guards and 225-465; `db/limit.rs`;
  `db/documents.rs` outside the delete; `routes/share.rs` outside 56-190, 385-600 and 640-877;
  `main.rs` outside the start of the link key and the cited lines; `ws/handler/message.rs`
  outside 440-670 and the diff; `redis_ops.rs` 710-1420 outside the diff hunks, which is mostly
  call state, and its test modules from 2004; `hot_tail/write_cost.rs` beyond its header and
  outline; the organization spec.
- **`ambre-sync`:** every test module. After the second round: `updates.rs` 1-94, 116-194 and
  690-1349; `lib.rs` 1-930 beyond its outline; `websocket.rs` 1-274, 895-1165 and 1480-1739;
  `kept.rs` 1-159 and 890-1045; `channels.rs` outside 221-304 and 700-860; `sharing.rs` 1344-1440
  and 2069-2196; `withheld.rs` outside 150-260 and 319-348. Also not verified: the fetch defaults
  of the HTTP client crate, and the browser rules on mixed content and private networks (`W629`).
- **`ambre-crypto` and `ambre-core`:** `strength.rs` outside its diff; `random.rs` beyond its one
  function; the source of the `argon2`, `chacha20poly1305` and `ed25519-dalek` crates, which the
  container does not hold; `secret.rs`, `static_key.rs`, `encoded.rs` and `provider.rs` by diff
  alone; `zoom.rs`, `color.rs`, `status.rs`, `mode.rs`.
- **Deploy and scripts:** most of `scripts/chart.py`; `scripts/trunk_post_build.py` outside the
  headers, so the content security policy of the page was not audited; every script test;
  `scripts/garage_init.py`; the job bodies of `ci.yml` beyond permissions, actions, caches and the
  diff; the flow table of the server spec against the NetworkPolicy.
- **Specs:** the zero-knowledge spec is now read whole, its mechanism columns by excerpt.
  `ambre-spec-architecture.md` and `ambre-spec-message-bus.md` were read by the statements of
  their rules alone, not their prose, their boot order or their failure model. Every row of
  another spec was read by its identifier alone.
- **Out of scope by the brief:** the call path, and the application, Murmure, bus and CRDT crates.
  Three findings name a step there, each marked: the thread field of a root (`W605`), the import
  of a trusted snapshot (`W607`), and what follows a revoke completion (`W606`).
