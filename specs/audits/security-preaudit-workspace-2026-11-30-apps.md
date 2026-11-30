# AMBRE -- SECURITY AUDIT: THE WORKSPACE PRE-AUDIT OUTSIDE THE CALL PATH, THE APPLICATIONS PASS

> An addendum to [`security-preaudit-workspace-passes-2026-11-19.md`](security-preaudit-workspace-passes-2026-11-19.md),
> whose identifiers it continues, and to [`security-audit.md`](security-audit.md).

This addendum holds one further pass of the MVP Story A security pre-audit of the workspace
outside the call path. Its scope is the "Not read" list of the 2026-11-19 passes, on the side of
the applications. It is an audit alone: it fixes nothing and ticks no box. Identifiers run from
`W408`, after `W407` of pass D.

Tree: `ccr-cd7c4606-wmq4hy` at `1808a33`, read on 2026-11-30. Nothing was built, run or modified.
Every finding comes from a read of the code, and none was executed. Where a step rests on code
this pass did not read, the entry says so.

The pass is written scope by scope, and each scope lands in its own commit. A scope with no
section below carries no verdict yet: the last section lists what was not read.

## Summary

Counted on 2026-11-30, from the sections below.

| Severity | Count | Findings |
| :-- | :-- | :-- |
| high | 0 | |
| medium | 2 | W408, W409 |
| low | 8 | W410, W411, W412, W415, W416, W417, W418, W419 |
| info | 2 | W413, W414 |

## Scope 1: the Murmure author check, and the lead on reactions aliasing

**Files read whole:** `ambre-murmure/src/logic/delta.rs` (production part, lines 1 to 1114).

**Read in part:** `ambre-murmure/src/logic/channel.rs` (1770 to 1845, `apply_signed`);
`ambre-spec-murmure-messages.md` section 3; `ambre-spec-murmure-engine.md` section 3.

**Third-party source:** `loro-internal` 1.13.6, the version `Cargo.lock` pins, fetched from
crates.io for this read: `src/encoding/json_schema.rs` lines 538 to 775.

### The lead of pass D on reactions aliasing: closed

Pass D left one lead open. A JSON update might name an existing container as the `reactions` value
of a new message, and so reach another member's container through the rule of a fresh map.

The lead does not hold on this tree, for two reasons that do not depend on each other.

1. The check refuses it. `delta.rs:316-334` admits a `reactions` value only when `creates` holds,
   and `creates` (`delta.rs:592-594`) compares the PeerID and the counter of the container with the
   operation that inserts it. The `call_end` map (`delta.rs:336-354`) and each message map of a
   list insert (`delta.rs:357-374`) take the same test. `MURMURE-681` states the rule.
2. Loro refuses it. `decode_changes` calls `validate_json_op_created_container_ids` on every
   operation (`json_schema.rs:578`). A container value of a map insert, a list insert or a list
   set must carry the identifier of its own operation (`json_schema.rs:759-772`). A container
   nested inside a plain value is refused too (`json_schema.rs:732-757`).

One limit stays. Neither test reads the type of the created container. A `reactions` value may
be a list or a text. No path was found from there: an operation on such a container decodes as
a list or text operation, and `reaction_allowed` admits a map operation alone.

### W408 -- medium -- The check of a message identifier reads the receiver's copy, so the relay and one writer make every peer refuse a member's message

- **Where:** `crates/ambre-murmure/src/logic/delta.rs:293-307` (the `id` rule reads
  `held.elsewhere`), `:640-654` (`held_elsewhere` reads the document the receiver holds),
  `:1005-1006` (`verdict` binds the lookup to that copy);
  `crates/ambre-murmure/src/logic/channel.rs:1824` (`apply_signed` refuses, and returns).
- **Rule:** `MURMURE-079` (two peers MUST accept and refuse the same deltas on a message), and
  `MURMURE-002` (the peer that creates a message mints its identity). `MURMURE-678` holds as
  written. Its verdict depends on which of two deltas a peer holds first, and the row does not
  say so. `ambre-spec-murmure-messages.md` section 3 states that every client reaches the same
  verdict because every client runs the same check on the same delta. The check also reads the
  copy, and two copies differ.
- **Path:** Mallory is a writer of the channel and works with the relay.
  1. Alice posts a message with identifier `M`. Her delta reaches the relay.
  2. The relay shows the delta to Mallory before it gives the delta a number. Mallory holds
     the document key, so she reads `M`.
  3. Mallory signs a delta that creates a message of her own with `id = M`, `author = Mallory`
     and `deleted = true`. The relay numbers this delta before the delta of Alice.
  4. Each peer but Alice imports the delta of Mallory: no map of its copy holds `M`.
  5. The same peer then checks the delta of Alice. `held_elsewhere` finds `M` on the map of
     Mallory, and the check answers `Refusal::MessageId`. The refusal is silent, and the delta
     counts as delivered (`ambre-spec-murmure-engine.md` section 3, step 3).
  6. Alice holds her own message, so her copy refuses the delta of Mallory instead.
- **Impact:** no peer but Alice shows her message, and nothing tells Alice or the peers. The
  relay alone cannot do this: a withheld delta leaves a hole in the numbers, and this refusal
  leaves none. Two more effects follow.
  - The later operations of that session of Alice depend, in Loro, on the change each peer
    refused. This pass did not trace what Loro does with them. If Loro holds them as pending,
    every later message of that session is lost to each peer too.
  - Once the segment locks, each peer but Alice names Mallory as the author of `M`. Alice
    cannot amend or delete her own message on those peers (`MURMURE-253` refuses her), and
    Mallory can amend `M` there.
- **Not traced:** whether the snapshot check of a later cold open reports the two copies, and
  what a peer that opens from the local store of Alice then holds.
- **Fix:** make the verdict a function of the delta alone, or of state both orders reach.
  Derive the identifier of a message from the operation that creates its map, as Loro derives a
  container identifier, so no second map can claim it. As a smaller step, bind an amendment to
  the creating operation of the message, and let two maps hold one `id` without a refusal.

### Checked and found sound

- **`W400`, on the path pass D traced.** A delta that writes an `id` another map of the document
  holds is refused, as is an `id` on a map the delta did not create, a second `id` in one delta
  and a delete of the `id` (`delta.rs:293-313`). `sole_message` names no author when two maps
  hold one identifier (`delta.rs:627-636`). W408 above is a second path to a part of that state.
- **`W401`.** A write to the `header` or the `meta` root passes only as an echo, or as a plain
  value on a document that holds neither root. Every other root is refused
  (`delta.rs:600-621`). A root of a known name and another container type takes the same branch,
  since `is_root` compares both.
- **PeerID of each change.** Every change must carry the signer's PeerID before any operation is
  read (`delta.rs:233-239`, `:420-426`), and `verdict` refuses a PeerID another session
  registered (`delta.rs:1002-1004`).
- **Registry writes.** A member writes the key of its own PeerID alone, never deletes an entry,
  and an entry that reads must name the signer (`delta.rs:780-799`).
- **Reactions and call ends.** A member writes under its own key, a plain value alone
  (`delta.rs:803-828`).
- **Binary and unknown forms.** A Loro blob, a peer table and another schema version are refused
  before any operation is read (`delta.rs:161-181`).

## Scope 2: `ambre-crdt`, the undo history and the session

One reader read this scope, and the author of this addendum read the code of W409 again. The
low findings stand on the read of that one reader.

**Files read whole:** `ambre-crdt/src/session.rs`, `history/shot.rs`, `history/list.rs`,
`history/tree.rs`, `history/text.rs`, `history/ident.rs`; `history.rs` lines 1 to 1256, which is
all but its test module.

**Read in part:** `history/rich.rs` (160 to 260, 296 to 412), `ledger.rs` (25 to 122), `lib.rs`
by signature; `ambre-spec-undo.md` and `ambre-spec-op-authorship.md` by their contract rows.

### W409 -- medium -- The mirror of the undo history copies by recursion each container a peer removes

- **Where:** `crates/ambre-crdt/src/history.rs:948-960` (`Mirror::take`, the map arm, which runs
  whether a journal records or not), `:542-545` (the subscription takes every event, an import
  included); `crates/ambre-crdt/src/history/shot.rs:69-89` (`Shot::from_mirror`), `:94-124`
  (`Shot::from_doc`), `:157-195` (`attach`).
- **Rule:** no row found. `ambre-spec-undo.md` states no depth bound. `MURMURE-683` holds the same
  hazard for Murmure alone: a deep tree a peer nests overflows the stack of a recursive read.
- **Path:**
  1. Mallory, a writer of a Prose, Trame or Toile document, sends signed deltas that nest a map
     inside a map, N levels deep, under any key. The author check of these applications reads
     the PeerID of each operation alone, so each delta passes.
  2. On each receiver, the subscription of `UndoHistory` runs `Mirror::take` for the import.
     The mirror holds every level: it creates an entry for any container an event names.
  3. Mallory deletes or overwrites the top key.
  4. On each receiver, the map arm calls `Shot::from_mirror` on the removed container. The call
     runs for an import as for a local commit, and its result is dropped when no journal records.
  5. `from_mirror` calls itself once per nested container. No depth bound stops it.
- **Not verified:** the depth that overflows the stack of the Logic thread, and whether Loro
  imports a nesting of that depth. `MURMURE-683` suggests that Loro does. Whether a cold open
  that replays these deltas runs the same subscription was not traced.
- **Impact:** one writer traps the Logic thread of every member who holds the document open. The
  three applications share the crate, so the defect is in each. Under the overflow depth, each
  remote delete of a large container still costs every receiver one whole copy of it. The class
  is that of `P36` and `P48`.
- **Fix:** take the shot only when the commit is recorded. Walk `from_mirror`, `from_doc` and
  `attach` with an explicit stack, under a depth bound and a node bound. Past a bound, the step
  reads `Replayable::Lost`.

### W410 -- low -- Two walks of the mirror are quadratic on a diff a peer writes

- **Where:** `crates/ambre-crdt/src/history/list.rs:184-208` (`take_list`, the match of a move);
  `crates/ambre-crdt/src/history/rich.rs:168-197` (`cut`), `:200-217` (`tidy`), `:244-251`
  (`splice`), `:361-412` (`Rich::take`).
- **Rule:** no row found.
- **Path:** both walks run for an import.
  1. For each inserted item that is a move, `take_list` scans the removed items with `position`,
     then calls `remove`. A diff of n moves over n removed items costs n squared compares.
  2. `Rich::take` calls `splice` for each item of a text diff. `splice` runs `cut` twice and
     `tidy` once, each linear in the mark runs of the text.
- **Not verified:** that one import event carries tens of thousands of such items. No time was
  measured.
- **Impact:** a writer holds the Logic thread of each receiver for seconds. The class of `P48`.
- **Fix:** index the removed items by value for the match. Cut and tidy once per event.

### W411 -- low -- The undo of a creation removes what peers wrote inside, and its redo writes it back under the undoer

- **Where:** `crates/ambre-crdt/src/history.rs:1142-1159` (`MapWrite::write`);
  `crates/ambre-crdt/src/history/shot.rs:157-195` (`attach`).
- **Rule:** `UNDO-007` (an undo MUST NOT revert the operation of a remote peer). Section 3 of
  `ambre-spec-undo.md` states that a container comes back by value.
- **Path:**
  1. Alice creates a nested container under a key. Bob writes inside it.
  2. Alice undoes. The key still holds the same container, so the write proceeds.
     `Shot::from_doc` copies the container as it stands, the writes of Bob included, and the
     map deletes the key.
  3. Alice redoes. `attach` creates a new container and writes the content of Bob into it, as
     operations of the PeerID of Alice, in a delta Alice signs.
- **Impact:** the undo of Alice reverts operations of Bob. After the redo, each reader
  attributes the content of Bob to Alice. The path needs the undo and the redo of the victim:
  a peer alone forges nothing.
- **Fix:** refuse the undo of a creation when the container holds an operation of another peer,
  or state the exception under `UNDO-007`.

### Checked and found sound

- **What becomes a step.** A local commit alone is recorded. An import only closes an open group.
- **Writes of a peer.** A map key a peer changed since keeps the value of the peer. A map, a list
  or a text a peer deleted takes no write.
- **Typing.** An undo removes only the characters between the two cursors of this peer, and only
  when their digest still matches.
- **Trees.** A replay never deletes or creates a node, and a move a peer changed since stays.
- **Peer data.** No `unwrap`, index or slice reads peer data in the files read. `Mirror::read`,
  `Mirror::forget` and the two `resolve` walks are bounded or iterative.
- **`session.rs`.** `peer_unclaimed` reads the last editor of the registry key before it trusts
  the entry, so a planted entry claims nothing (`AUTHOR-032`).

## Scope 3: the clipboard

One reader read this scope by search, then by the modules the search named.

**Read in part:** `ambre-app/src/host/pipe.rs` (196 to 355), `host/mod.rs` (85 to 110, 150 to
360), `host/run.rs` (line 100); `ambre-bus/src/lib.rs` (125 to 206);
`ambre-toile/src/logic/state/clipboard.rs` (whole), `logic/state/codec.rs` (95 to 190),
`ui/view.rs` (4660 to 4730); `ambre-trame/src/logic/clipboard.rs` (1 to 140),
`message/clipboard.rs` (18 to 110), `ui/view/interact.rs` (470 to 520);
`ambre-prose/src/logic/clipboard/mod.rs` (1 to 560); `ambre-spec-clipboard.md` whole.

### W412 -- low -- Bytes of the private clipboard type from any page are pasted as a payload of Ambre

- **Where:** `crates/ambre-app/src/host/pipe.rs:263-267` and `:327-349` (the paste listener);
  `crates/ambre-app/src/host/mod.rs:197-199` (`base64_decode`, with no size bound);
  `crates/ambre-toile/src/ui/view.rs:4673-4695` (`paste_clipboard`);
  `crates/ambre-toile/src/logic/state/clipboard.rs:157-253` (`insert_clipboard`);
  `crates/ambre-toile/src/logic/state/codec.rs:117-160` (`write_clip_fields`);
  `crates/ambre-trame/src/logic/clipboard.rs:29-80` (`paste_range`).
- **Rule:** `UI-THREAD-022`, rung 3 (the clipboard carries the bytes of the application).
  Section 5 of `ambre-spec-clipboard.md` already states that nothing caps a payload. No row
  states who may have written the bytes.
- **Path:**
  1. A page of another origin handles `copy`. It sets `application/x-ambre` to bytes of its
     choice, beside a harmless `text/plain`. That a browser hands a custom type to another page
     is browser behaviour, not verified here.
  2. The user pastes into a Toile board. The listener decodes the base64 with no size bound.
  3. `paste_clipboard` decodes the bytes as a `ToileClipboardPayload` and sends `PasteElements`.
  4. `insert_clipboard` mints one element per entry, and `write_clip_fields` writes each schema
     key with the value of the payload. Only the four box values are bounded. The origin of the
     paste comes from the payload, so the elements may land out of sight.
  5. The commit is signed by the victim, and it reaches every member.
  Trame takes the same rung: `paste_range` writes the raw text of each cell, a formula included.
- **What holds already:** a link is read back through the scheme check, a web embed still waits
  for consent (`ZK-048`), and Prose checks each mark of a private payload again.
- **Not verified:** each validator of Toile on the read side, for a number that is not finite
  or a large blob; the row arithmetic of Trame on extreme offsets.
- **Impact:** a web page writes elements or cells that the text of the clipboard never showed,
  in any number, under the signature of the user. A paste of hundreds of megabytes is decoded
  on the UI thread, then on the Logic thread.
- **Fix:** cap the decoded size at the host. Bound the counts of elements, connectors and cells.
  Read rung 3 as foreign input: validate each field as a typed command does, and place the
  paste against the cursor.

### W413 -- info -- The ownership token of the clipboard is neither secret nor hard to guess

- **Where:** `crates/ambre-app/src/host/run.rs:100`; `crates/ambre-bus/src/lib.rs:149-161`;
  `crates/ambre-app/src/host/pipe.rs:226-232`, `:280-292`.
- **Rule:** `UI-THREAD-007`. Section 4 of `ambre-spec-clipboard.md` calls the token a value no
  other page can produce.
- **Fact:** the token is drawn once per page load from `Math.random`. Each copy writes it to
  the clipboard, so any page the user pastes into reads it. A page that replays it makes the
  next paste take the copy the view kept. Nothing foreign enters, and no data leaves.
- **Fix:** draw the token from `crypto.getRandomValues`, once per copy.

### W414 -- info -- Text pasted into a sheet is written as formulas

- **Where:** `crates/ambre-trame/src/logic/clipboard.rs:84-118` (`paste_text`).
- **Fact:** a field of pasted text that starts with `=` becomes a formula. So a page that fills
  the clipboard reaches the formula engine through the paste of the victim, and `P33` and `P34`
  are reachable from a web page. No formula has a network effect.
- **Fix:** none beyond the fixes of `P33` and `P34`.

### Checked and found sound

- **No pasted HTML reaches the DOM.** The client crates hold no `set_inner_html`, `DOMParser`,
  `insertAdjacentHTML` or editable element as a sink. HTML goes to the converter module as text,
  so no handler runs and no picture is fetched.
- **Prose.** A private payload needs its magic bytes. Each mark is checked against the formatting
  roots, each link against the scheme list, each family against the family list.
- **Toile.** A payload carries no identifier that is kept: each element takes a fresh one.
  Unknown keys are dropped at decode.
- **HTML written on a copy.** Trame escapes each cell. Prose escapes text and attribute values.
- **What a copy carries.** No document identifier, member identifier or presigned address was
  found in a payload, but for the document identifier of a Toile document embed.

## Scope 4: what stays on the device after a sign-out

One reader built the inventory below from a search of the client for each storage interface.

**Read in part:** `ambre-logic/src/persistence.rs` (86 to 296, 495 to 612, 1045 to 1150),
`settings_flow.rs` (165 to 200), `dispatch.rs` (290 to 312), `store_ledger.rs` (64 to 108);
`ambre-sync/src/local_store.rs` (whole), `auth.rs` (540 to 690), `kept.rs` (215 to 300, 372 to
396, 505 to 535, 606 to 790); `ambre-app/src/lib.rs` (1228 to 1262, 1325 to 1350), `signin.rs`
(153 to 175), `local_store.rs` (270 to 350), `platform.rs` (190 to 424), `tofu.rs` (30 to 60),
`host/web_embed.rs` (228 to 268); `ambre-murmure/src/ui/call_volumes.rs` (93 to 165),
`ui/drafts.rs` (176 to 245).

### The inventory

Read on 2026-11-30. `Cleared` reads whether a sign-out removes the entry.

| Where | Entry | Holds | Sealed | Cleared |
| :-- | :-- | :-- | :-- | :-- |
| IndexedDB `ambre-persistence` | `snapshots`, by document | the latest snapshot | yes, under the store key of the seed | no |
| | `deltas`, by document and time | the deltas since the snapshot | yes | no |
| | `sessions`, by document and PeerID | a PeerID and its session nonce | no | no |
| | `meta`, by document | sizes, a view rank, two flags | no | no |
| | `trusted_keys`, by recipient | the pinned keys of a contact | no | no |
| | `trusted_keys`, `inviter` by user and document | the pinned inviter | no | no |
| | `trusted_keys`, `log` by user and document | the kept log head, key id and key links | no | no |
| | `trusted_keys`, `settings` by user | which document holds the settings | no | no, by design |
| | `drafts`, by user and channel | an unsent message | yes | yes |
| IndexedDB `ambre-session` | the kept session | the refresh token, the seed, the profile | yes, under a key kept beside it (`ZK-051`) | yes, queued (W419) |
| `localStorage` | `ambre.boot_hint` | the theme and the language | no | yes |
| | `ambre.panel.*`, `ambre.reader_locale` | panel side, width, fold; a language tag | no | no |
| | `ambre.embed-site.<host>` | a consent word per host | no | no (W418) |
| | `ambre.call.*` | device identifiers, a gain, a volume per user | no | no |
| | `ambre.dev_user` | the development name, in `dev-login` builds alone | no | yes |
| `sessionStorage` | `ambre.signin.state` | the pending sign-in state | no | yes |

The search found no service worker, no `CacheStorage`, no script cookie, no private file system
and no `BroadcastChannel` in the client. The HTTP cache of the browser was not audited.

### W415 -- low -- The pins of key verification are stored in the clear, and the pin of a contact belongs to no account

- **Where:** `crates/ambre-logic/src/persistence.rs:143-156` (the row keys), `:1055-1068`
  (`load_trusted_key`), `:1121-1147` (`save_trusted_key`), `:503-526` (`save_inviter`),
  `:583-610` (`save_kept_log`); `crates/ambre-app/src/lib.rs:1238-1259`
  (`classify_against_pin`); `crates/ambre-app/src/tofu.rs:36-42`.
- **Rule:** no row found for the pins. `RESID-025` seals a document copy and a draft alone. The
  rows of `ambre-spec-key-verification.md` were not read.
- **Path, with no write by an attacker:**
  1. Alice accepts a key for Bob on a shared browser profile. The page stores the pin under
     the user identifier of Bob alone. Alice signs out, and the pin stays.
  2. Carol signs in on the same profile and invites Bob. `classify_against_pin` reads the pin
     of Alice, finds the fetched key equal, and proceeds. Carol sees no first-contact prompt.
- **Path, with one write to the storage of the profile and a malicious relay:**
  1. A person with the profile writes 64 bytes of their choice under the identifier of Bob.
     The row takes no key and no authentication tag.
  2. The victim signs in later and invites Bob. The relay serves the planted keys. The pin
     matches, so no prompt and no key-change alert shows.
  3. The Sync worker wraps the document key for the exchange key of the attacker.
  The same store holds the pinned inviter and the kept log that close the roll back of `P43`
  and `W200`. A delete of those rows removes that defence for the next session.
- **Impact:** the first-contact prompt and the key-change alert go silent for the next user of
  a shared profile. The attacker of the second path already holds the profile, so the rating
  is low.
- **Fix:** seal each row of the store under a key the seed derives, with the row key as
  additional data. Key the pin of a contact by owner and recipient. A row that does not open
  reads as no pin.

### W416 -- low -- After a sign-out the profile still names the account, its documents and its contacts

- **Where:** `crates/ambre-app/src/lib.rs:1339-1350`; `crates/ambre-app/src/signin.rs:159-163`
  (`leave_session`); `crates/ambre-logic/src/settings_flow.rs:170-176`;
  `crates/ambre-sync/src/auth.rs:636-668`; the row keys of
  `crates/ambre-logic/src/persistence.rs:143-240`.
- **Rule:** section 3 of `ambre-spec-user-settings.md` states that a sign-out leaves nothing on
  the phone (`SETTINGS-014`, `SETTINGS-039`). `ZK-051` bounds the kept session alone.
- **Path:** a sign-out erases the kept session, the boot hint, the drafts, the local copy of
  the settings document and the sign-in state, then reloads. It deletes no other row of the
  inventory above, and each row key is in the clear.
- **Impact:** the next user of the profile reads the user identifier of the account, the
  identifier of each document it opened, the identifiers and public keys of each contact it
  invited, the hosts whose embeds it accepted, and the time of each offline edit. No title,
  name, address or content is among them.
- **Fix:** on a sign-out, delete the rows of the user that signs out, and each `ambre.*` key
  that is no device preference. Or state the residue in the spec.

### W417 -- low -- A second account that opens a shared document deletes the local copy of the first

- **Where:** `crates/ambre-logic/src/persistence.rs:143-147` (a document row is keyed by the
  document alone); `crates/ambre-app/src/local_store.rs:278-340` (`read_back`, `forget`).
- **Rule:** `RESID-019` (a change the relay has not acknowledged MUST NOT be lost).
- **Path:**
  1. Alice edits document D offline and signs out. Her rows stay, sealed under her store key.
  2. Bob, a member of D too, signs in on the same profile and opens D.
  3. `read_back` loads the rows under D. None opens under the key of Bob.
  4. The page reads a copy that did not open as a damaged copy, and `forget` deletes the
     snapshot, the deltas, the sessions and the ledger row.
- **Impact:** the unsent edits of Alice are lost. Bob reads none of her rows.
- **Fix:** key the document, session and ledger rows by user and document.

### W418 -- low -- The consent to a web embed outlives the account that gave it

- **Where:** `crates/ambre-app/src/host/web_embed.rs:241-266` (`read_choice`, `store_choice`).
- **Rule:** `ZK-048` (a host learns of a client only after the user of that client chose it).
- **Path:** Alice answers "always" for a host, and the page stores the word in `localStorage`.
  Alice signs out. Bob signs in and opens a board with an embed of that host. The frame loads
  with no prompt.
- **Not verified:** that the stored word of "always" loads with no question. The reader took
  it from the test names.
- **Impact:** the host learns the address of Bob and the time, and Bob never chose it.
- **Fix:** hold the choice in the sealed settings document, or delete it at a sign-out.

### W419 -- low -- The erase of the kept session is queued, and a sign-out reaches one tab alone

- **Where:** `crates/ambre-sync/src/auth.rs:636-668` (`handle_sign_out`);
  `crates/ambre-sync/src/kept.rs:513-519`, `:615-618`, `:743-777`;
  `crates/ambre-app/src/lib.rs:1339-1350`.
- **Rule:** `SRV-324` (a sign-out MUST erase the kept session from the device).
- **Path, the order:** `handle_sign_out` enqueues the erase and does not await it. The worker
  answers `LoggedOut` at once when it holds no token. The page then replaces its location,
  which ends the worker. If the reload wins, the record stays with the seed and a refresh
  token, and the next boot resumes the session.
- **Path, the tabs:** no message tells the other tabs of the origin. A second tab keeps its
  seed, its document keys and its open documents after the first tab signs out.
- **Not verified:** that the delete can lose the race in a real browser.
- **Impact:** the first path would hand the session to the next user of the profile, and it is
  a race this read could not confirm. The second path leaves a tab signed in on a shared
  computer after the user chose to sign out.
- **Fix:** answer `LoggedOut` only once the erase is done. Tell the other tabs, and end them.

### Checked and found sound

- **`W204`.** `handle_logout` clears each map that finding listed, and a late task lands nowhere.
- **The store key.** It is derived per request and dropped. With no seed, both requests of the
  local store answer that the store is locked. A row moved to another place does not open.
- **Rows of another account.** A row sealed under another seed never opens, so nothing of the
  first user is served to the second. The kept record of another user is refused.
- **A renewal after an erase.** It writes no record back.
- **The boot read before the unlock.** It reads the boot hint and the reader locale alone. The
  hint names no user and no document, as the reader took it from the type description.

## Not read

This list is the scope of the pass, less the sections above. Each item carries no verdict.

- **Applications:** all of `ambre-trame`, `ambre-toile`, `ambre-prose`, `ambre-canvas` and
  `ambre-draw`.
- **Murmure:** every file but `logic/delta.rs` and the cited range of `logic/channel.rs`. That
  leaves the runtime, threading, closing, finalizing, confirming, mentions, search, watchers, the
  UI, the fold check and the confirmation of unproven threads (`MURMURE-737` to `MURMURE-741`).
- **Bus and threads:** `ambre-bus`, `ambre-chrome`, `ambre-commands`, `ambre-client-core`, and
  `ambre-logic` with its role gate.
- **`ambre-crdt`:** the test modules, and `history/rich.rs` outside the cited ranges.
- **The clipboard:** `ambre-prose-form/src/clip.rs`, the HTML reader and writer of the converter
  module, `ambre-prose/src/logic/clipboard/html_paste.rs` and `table_paste.rs`, the paste of the
  Murmure composer, and the clipboard specs of the three applications.
- **Storage:** `ambre-logic/src/residency.rs`, `settings.rs`, and the rest of `persistence.rs`,
  `settings_flow.rs` and `store_ledger.rs`; `ambre-app/src/kept.rs`, `vault.rs`, `dev_login.rs`;
  the cache headers of the relay; `ambre-spec-key-verification.md`.
- **Loro:** every file of `loro-internal` but the cited range. The binary import was not read.
- **Out of scope by the brief:** `ambre-call`, the call media of `ambre-murmure` and
  `ambre-canvas`, and `ambre-sfu`.
