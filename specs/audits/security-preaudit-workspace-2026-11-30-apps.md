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

The pass is written scope by scope. One reader read each scope apart, and the author of this
addendum read again the code of each high and each medium finding. No scope was read whole
but scope 1: the last section lists what was not read, and it is long.

## Summary

Counted on 2026-11-30, from the sections below.

| Severity | Count | Findings |
| :-- | :-- | :-- |
| high | 8 | W420, W435, W436, W441, W442, W448, W453, W454 |
| medium | 14 | W408, W409, W421, W422, W423, W424, W429, W430, W437, W438, W443, W449, W452, W458 |
| low | 22 | W410, W411, W412, W415, W416, W417, W418, W419, W425, W426, W427, W431, W432, W433, W439, W444, W445, W446, W450, W455, W456, W459 |
| info | 9 | W413, W414, W428, W434, W440, W447, W451, W457, W460 |

Four shapes repeat across the scopes.

1. **A fix closed the path its test drives.** `W401` left out the `meta` and space documents
   (W420). `P33` left out two text functions (W436). The parser guard and the grammar read
   one formula two ways (W435). The claim of `W102` rests on a map a peer writes (W430).
2. **An author is a text the writer fills.** Toile and Prose read the author of a comment, a
   reaction and a suggestion from the document (W442, W454). Only Murmure checks an operation
   against its signer.
3. **A read of peer state has no bound.** A path outline, a mark span, a merged region, a
   nested container and a glyph each size an allocation (W441, W453, W452, W409, W458).
4. **A verdict depends on what a client holds.** The identifier check, the thread field and
   the snapshot checks each read the local copy, so two clients disagree (W408, W421 to W424).

## Scope 1: the Murmure author check, and the lead on reactions aliasing

**Files read whole:** `ambre-murmure/src/logic/delta/update.rs` (production part, lines 1 to 1114).

**Read in part:** `ambre-murmure/src/logic/channel/state.rs` (1770 to 1845, `apply_signed`);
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

- **Where:** `crates/ambre-murmure/src/logic/delta/update.rs:293-307` (the `id` rule reads
  `held.elsewhere`), `:640-654` (`held_elsewhere` reads the document the receiver holds),
  `:1005-1006` (`verdict` binds the lookup to that copy);
  `crates/ambre-murmure/src/logic/channel/state.rs:1824` (`apply_signed` refuses, and returns).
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
  `crates/ambre-toile/src/ui/view/driver.rs:4673-4695` (`paste_clipboard`);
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

## Scope 5: the document logic of Murmure

One reader read this scope. The author of this addendum read again the code of W420, W424 and
the two snapshot checks of W422 and W423. The reader fetched Loro 1.13.6 from crates.io too.

**Files read whole:** `ambre-murmure/src/logic/delta/update.rs`, `reaction.rs`, `schema.rs`,
`sequence.rs`, `opening.rs`, `mention.rs`; `logic/channel/confirming.rs`, `folding.rs`,
`threading.rs`, `sweeping.rs`, `closing.rs`, `finalizing.rs`.

**Read in part:** `logic/channel.rs` (405 to 594, 950 to 972, 1625 to 1914, 2040 to 2424),
`logic/channel/amending.rs` (240 to 671), `logic/space.rs` (92 to 108, 208 to 216),
`logic/attachment.rs` (1 to 80); the contract rows of the Murmure specs these findings cite;
`loro-internal` 1.13.6: `loro.rs` (718 to 848), `oplog.rs` (225 to 287),
`state/list_state.rs` (585 to 630), `state/richtext_state.rs` (888 to 893).

**The state of `W400` and `W401`.** Both are fixed on the documents pass D traced: the segment,
the thread and the amendments document. `W401` is open on a second path, the `meta` document of
a channel and the document of a space, which W420 holds. W408 holds what is left of `W400`. The
reader confirmed one step W408 left open: Loro accepts a change whose dependencies it lacks as
pending, and returns no error (`loro.rs:750-766`).

**The fold check.** `check_fold` is no check of a delta. A fold is a snapshot a member uploads
under a lease of the relay, and `check_fold` is the comparison a confirmer runs. W422 and W423
hold its two gaps.

### W420 -- high -- One signed delta on the `meta` document makes a channel unopenable, or drops every late edit and delete

- **Where:** `crates/ambre-murmure/src/logic/channel/state.rs:1781-1789` (`apply_signed`, the `meta`
  branch); `crates/ambre-murmure/src/logic/opening.rs:168-186`;
  `crates/ambre-murmure/src/logic/delta/update.rs:1107-1112` (`binary_by`), `:953-976`
  (`import_kept`); `crates/ambre-murmure/src/logic/document/schema/containers.rs:654-682` (`admit_with`);
  `crates/ambre-murmure/src/logic/channel/state.rs:2125-2150` (`live_segments`);
  `crates/ambre-murmure/src/logic/channel/amending.rs:592-605`;
  `crates/ambre-murmure/src/logic/channel/folding.rs:397-431` (`settle_folds`);
  `crates/ambre-murmure/src/logic/space.rs:97-106`, `:213-216`.
- **Rule:** `MURMURE-679`. Its statement names "a document", and the code holds it for three
  kinds alone. `MURMURE-079` and `MURMURE-022` follow. This is the shape of `W401`, on the two
  documents its fix left out.
- **Path:**
  1. Mallory is a member of the channel. Every client writes `meta`: a close, a finalization
     and a fold each mark it. She signs one binary Loro update under her own PeerID.
  2. `apply_signed` checks the PeerID of the update and the PeerID claim, then imports. It
     reads no operation. The clients that hold the channel open keep working.
  3. The update does one of three things.
     - It changes `header.kind`, deletes `header.channel_id`, or raises the schema version of
       the `meta` root. Each later open fails in `admit_with`.
     - It deletes the active entry of `segments`, or marks it `final`. `live_segments` answers
       `NoActiveSegment`, and each later open fails. A delete of the final entries hides the
       history instead.
     - It sets the `folded` key of a segment entry to the amendments document that entry
       names. `live_amendments` then answers `None` to each later opener, which loads the final
       snapshot with no fold.
  4. A snapshot of `meta` taken later carries the write, so the effect outlives the delta.
- **Impact:** one writer ends a channel for every later opener. With the third write, every
  edit and every delete written after the lock is gone for them, so a message its author
  deleted reads again. The clients that were open see another channel than the new ones. The
  space document takes the same writes, with the same effect on a space.
- **Not verified:** that the relay grants each member of a channel the writing role on `meta`.
  The read of `settle_folds` on the clients that are open, and the route of a space delta
  through `ambre-logic`, stand on one reader.
- **Fix:** check `meta` and the space document per operation, as the three other kinds are.
  The header and the version close after the creating delta. The `segments` list takes no
  delete, a state moves forward alone, and `folded` takes the amendments of its own entry
  alone, once the relay recorded the fold.

### W421 -- medium -- Any member names any document as the thread of any message, for good

- **Where:** `crates/ambre-murmure/src/logic/delta/update.rs:274-279`, `:726-739` (`thread_set`),
  `:745-756` (`receipt_set`), `:462-477` (the `threads` root of an amendments document);
  `crates/ambre-murmure/src/logic/channel/threading.rs:193-228` (`reply_target`), `:415-426`.
- **Rule:** `MURMURE-255`, `MURMURE-108`, `MURMURE-733`.
- **Path, direct:**
  1. Mallory signs one delta with one map insert per message of the active segment. Each sets
     `thread` to a random document identifier, on a message that names none.
  2. `thread_set` accepts any value that reads as a document identifier. It asks for no receipt.
  3. For a locked segment she writes the same in the `threads` root of its amendments.
  4. A later reply finds a thread named. The named document does not exist, no branch creates
     another, and the check refuses a second value at every receiver.
- **Path, on a thread that exists:** the check runs when a delta arrives, and Loro may apply the
  delta later. Mallory plants a change that sets `thread` while the message names none. The
  change depends on an operation the receivers lack, so Loro holds it as pending. Once an
  honest first reply linked the true thread, she sends the dependency. Her value wins the map
  register, and no check runs again.
- **Not verified:** that Loro accepts a declared Lamport stamp above the stamps of its
  dependencies; what the client shows for a thread that does not open; what the relay erases
  for a thread the removal census sets apart.
- **Impact:** threads are dead on every message she touches. With the second path, the replies
  of a thread that exists leave the view of every member.
- **Fix:** accept a `thread` write on the message of another member only with a receipt the
  receiver verifies, or let a value the relay linked replace one it did not. Refuse a signed
  delta that Loro reports as pending, or check it again when it applies.

### W422 -- medium -- The snapshot check compares deep values, so marks and container identities pass unseen

- **Where:** `crates/ambre-murmure/src/logic/channel/confirming.rs:70-82`;
  `crates/ambre-murmure/src/logic/channel/folding.rs:333-336`; `loro-internal` 1.13.6,
  `state/richtext_state.rs:888-893` (the value of a text is its plain string).
- **Rule:** `MURMURE-071`, `MURMURE-072`, `MURMURE-012`.
- **Path:**
  1. Mallory takes the finalize lease or the fold lease of a segment.
  2. She uploads a snapshot with the honest version vector and the honest plain values. A body
     of Alice carries other marks: a link to another address, a mention added or removed.
  3. An honest confirmer passes the two version checks, finds the deep values equal, and
     answers `Match`. The relay then purges the deltas (`SRV-118`).
- **Not verified:** no such snapshot was built. It takes a state encoded by hand.
- **Impact:** a message of Alice keeps her name and her text, and links elsewhere or mentions
  people she did not mention, for every later opener. Honest members confirmed it.
- **Fix:** compare what a reader reads: per message, the text with its attributes, and the
  identifier of each container.

### W423 -- medium -- A snapshot whose header names a fold the confirmer does not hold is never a mismatch

- **Where:** `crates/ambre-murmure/src/logic/channel/confirming.rs:46-50`;
  `crates/ambre-murmure/src/logic/channel/folding.rs:321-332`.
- **Rule:** `MURMURE-072` (a snapshot at odds with the deltas is reported), `MURMURE-075`.
- **Path:**
  1. Mallory holds the finalize lease of a segment. No fold is due.
  2. She uploads a snapshot of any content, whose header names a random amendments document
     as folded.
  3. Each honest client reads the header first, and skips the two version checks and the value
     comparison. `check_fold` holds no such amendments and answers `Unchecked`. Nobody reports.
  4. A second account of Mallory confirms, and the relay purges the deltas.
- **Not verified:** what the relay does between the commit and the confirmation.
- **Impact:** a forged final segment, with messages dropped or text changed, is what every later
  opener reads, and no honest client ever objects. Without the header, the same forgery meets
  the reports of honest clients.
- **Fix:** answer `Mismatch` when the header names other amendments than `meta` names for the
  segment, or when no fold lease was granted.

### W424 -- medium -- One refused or pending delta makes honest clients report every honest snapshot of a segment

- **Where:** `crates/ambre-murmure/src/logic/opening.rs:188-194` (`note_range` runs before any
  verdict); `crates/ambre-murmure/src/logic/channel/state.rs:1811-1814`, `:1835-1836`;
  `crates/ambre-murmure/src/logic/sequence.rs:138-146`, `:153-171`;
  `crates/ambre-murmure/src/logic/channel/confirming.rs:59-69`.
- **Rule:** `MURMURE-071`, `MURMURE-072`; on the relay, `SRV-133` and `SRV-200`.
- **Path:**
  1. Mallory sends one delta to the active segment that the check refuses, with change
     counters far above what her PeerID wrote. The relay numbers it, and it stays in the log.
  2. A client that opens the channel later notes the range of the delta before the verdict.
     The check then refuses the delta, and the noted range stays.
  3. A delta the check accepts, whose dependencies never come, does the same to the clients
     that are open: Loro holds it as pending, and the range is noted.
  4. The segment closes, and an honest member uploads the final snapshot. `check_snapshot`
     finds a relayed range the snapshot does not hold, and answers `Mismatch`.
  5. The relay drops the pending snapshot and clears the finalization. The next snapshot meets
     the same verdict.
- **Not verified:** the relay rows, read by their text alone; whether the confirmation of a
  client that was open lands first.
- **Impact:** honest clients veto honest finalizations. The segment stays closing, and no later
  close of the channel is allowed. The close that a key rotation owes cannot happen.
- **Fix:** note a range only for the operations the document imported, on the open path and on
  the live path.

### W425 -- low -- The author check is quadratic in the operations of one delta

- **Where:** `crates/ambre-murmure/src/logic/delta/update.rs:249-254` (five lists), `:260`, `:266`,
  `:300-303`, `:389` (a `contains` per operation), `:640-654` (`held_elsewhere` walks the whole
  list per new identifier).
- **Rule:** `MURMURE-226`, and the budget that row cites.
- **Path:** Mallory signs one delta that inserts N message maps. Each operation scans the
  lists. A delta built to be refused on its last operation costs the same and shows nothing.
  Each later opener pays it again until a snapshot covers it.
- **Impact:** the Logic thread of each receiver stalls. The frame bound of the relay alone
  bounds N, and that bound was not read.
- **Fix:** hold the created containers in a set, build the held identifiers once per delta,
  and cap the operations of one delta.

### W426 -- low -- A reaction key is validated neither at the check nor at the read

- **Where:** `crates/ambre-murmure/src/logic/delta/update.rs:803-814` (`reaction_allowed`);
  `crates/ambre-murmure/src/logic/reaction.rs:46-49`, `:63-86`.
- **Rule:** `MURMURE-092`, `MURMURE-006` (a reaction is keyed by its emoji).
- **Path:** Mallory writes entries under her own identifier and any text, in any number and of
  any length, in the `reactions` map of any message. The check reads the writer part of the key
  alone, and the read turns each entry into a reaction.
- **Impact:** free text shows as reaction chips on the message of another member. Thousands of
  entries are read and sorted on each remote delta of the segment.
- **Fix:** test the emoji in the check and in the read, and cap the entries per member and
  message.

### W427 -- low -- A message is accepted at any place of the list, with any time

- **Where:** `crates/ambre-murmure/src/logic/delta/update.rs:358-374` (the position of the insert is not
  read); `crates/ambre-murmure/src/logic/channel/state.rs:2231-2238`, `:2271`.
- **Rule:** `MURMURE-080` (a message is appended).
- **Path:** Mallory inserts a message of her own between two old messages, with an old time.
  Every client accepts it, and it reads as said then. Pass D noted the missing position rule.
- **Impact:** a member forges an earlier statement of her own. The name is hers, so she acts
  as no other member.
- **Fix:** refuse an insert that is not at the end of the list the receiver holds, concurrent
  appends apart. Or mark a message whose place and number disagree.

### W428 -- info -- A lead on Loro: a planted pending change may roll back the delta of another member

- **Where:** `loro-internal` 1.13.6, `loro.rs:768-802`, `state/list_state.rs:590-626`,
  `oplog.rs:227-267`; `crates/ambre-murmure/src/logic/delta/update.rs:358-374`.
- **The lead:** Mallory plants a change that passes the check, with a list position past the
  end, and makes it depend on the next operation of Alice. When that delta of Alice arrives,
  Loro applies it, releases the pending change, fails to apply the state, and rolls back both.
- **Not verified:** that a position past the end reaches that error. The tracker holds an
  assertion on the same path, and a panic there would trap the Logic thread from one delta.
  One test with a hostile JSON update settles it. The Loro import on forged bytes stays
  uncovered, as the blind pass left it.

### Checked and found sound

- **The author check, per operation.** Scope 1 lists it. The reader confirmed each item, and
  that the check and the import read one parsed update, so no second parse differs.
- **Amendments.** An entry names a message the locked segment holds once, of the signer. Only
  the user that created an entry writes in it. The header must name its segment.
- **Thread documents.** The header must name the channel, the segment and the root that names
  the thread. `Rules::Thread` runs the same check, so no member writes as another in a thread.
- **Fresh link receipts.** A member writes its own key, of a thread the document names, with a
  value that reads as a signature. No entry is removed. The verification of a receipt is the
  Sync worker's, and it was not read.
- **Mentions.** A mention is read from the marks of a body, and the body belongs to its author.
- **Frame parsing of `sequence.rs`.** Every length is checked before it is used.
- **Peer data.** No `unwrap`, `expect` or index reads peer data in the files read.

## Scope 6: `ambre-logic`, and its role gate

One reader read this scope. The author of this addendum read again the code of W429 and W430.

In this tree, `channels.rs`, `spaces.rs`, `direct.rs`, `unopened.rs` and `view_load.rs` of
`ambre-logic` are test modules (`lib.rs:43-86`). The production logic of Murmure lives in
`ambre-murmure/src/logic/runtime/`, which scope 5 did not read.

**Files read whole, production part:** `lib.rs` (1 to 1578), `dispatch.rs` (1 to 1078),
`data.rs`, `app.rs`, `replay.rs`, `waiting.rs`, `residency.rs`, `snapshot_check.rs`,
`send_window.rs`, `seal_queue.rs`, `store_ledger.rs`, `persistence.rs`, `converter_thread.rs`,
`converting.rs`, `pictures.rs`, `settings_flow.rs`; the code of `settings.rs` and
`deck_export.rs`.

### W429 -- medium -- A document the relay names as the settings document takes the settings marker and every setting

- **Where:** `crates/ambre-logic/src/settings.rs:305-330` (`SettingsDoc::adopt_session`),
  `:482-491`, `:599-606`; `crates/ambre-logic/src/settings_flow.rs:57-85` (`settings_found`),
  `:96-111` (`settings_identified`), `:170-176`; `crates/ambre-sync/src/updates.rs:724`.
- **Rule:** `SETTINGS-030`, which reads `verified`, and `SETTINGS-018`. Section 3 of
  `ambre-spec-user-settings.md` names this very case: the relay points a new phone at a
  document that is no settings document, and that document must stay unchanged.
- **Path:**
  1. A device holds no settings document yet. The relay answers that the settings document is
     W, a workbook the user shares with others.
  2. `settings_found` builds a session over an empty document, keeps W as the settings
     document of the device, and asks the Sync worker to open W.
  3. The Sync worker issues the session identity before it fetches anything. So the identity
     reaches Logic while the document is still empty.
  4. `adopt_session` reads an empty document as a new one. It writes the marker
     `meta.kind = "settings"` and the registry entry, and arms the send window.
  5. One second later, the window sends these operations into W. No kind check sits there.
  6. The content of W arrives. The kind still reads as settings, because the marker is a local
     operation. Each later setting is written into W.
- **Not verified:** whether the Sync worker refuses to open W under the settings type. The
  relay is the attacker, so the type it stores is its own. A device that holds a local copy of
  W reads it as foreign and refuses: the defect is the empty case.
- **Impact:** the theme, the language and the panel choices of the user land as operations in
  a document its members read. On that device W opens as no document again, its local copy
  and unsent deltas are replaced, and a sign-out erases it. The test of `SETTINGS-030` imports
  the foreign content before the identity, an order a new device never meets.
- **Fix:** write the marker only where this client creates the document, or once the replay is
  done. Send nothing while the kind, read from served content, is not the settings kind.

### W430 -- medium -- A writer lifts the PeerID claim of `AUTHOR-032` with one write to the registry key

- **Where:** `crates/ambre-crdt/src/session.rs:57-68` (`peer_unclaimed`);
  `crates/ambre-logic/src/lib.rs:543-576`; `crates/ambre-logic/src/data.rs:1157-1197`
  (`apply_signed`), `:1277-1342`.
- **Rule:** `AUTHOR-032`, and section 6 of `ambre-spec-op-authorship.md`: a collision search
  buys a refused delta, and no operation under the PeerID of another member. `AUTHOR-011`
  binds the sender alone: no receiver of Trame, Toile or Prose enforces it.
- **Relation to `W102`:** this is the fix of `W102`, bypassed. The cost stays that of `W102`:
  a second preimage of a PeerID of 64 bits.
- **Path:**
  1. The session of Alice registered PeerID P. The last editor of the registry key P is P.
  2. Mallory, a writer, sends an honest delta under her own PeerID that writes the key P. The
     bytes of the entry of Alice serve, so P still resolves to Alice. The author check of
     Trame, Toile and Prose reads the PeerID of each operation alone, so the delta passes.
  3. The last editor of the key is now Mallory, and `peer_unclaimed` answers true for any nonce.
  4. The delta of Mallory under P, with the nonce of her collision, passes both checks.
- **Not verified:** what `get_last_editor` answers, taken from the documentation of Loro.
- **Impact:** that of `W102`. Operations of Mallory sit under the PeerID of Alice, and read as
  hers once a snapshot folds them. Murmure is not concerned: its check refuses a write to the
  registry key of another PeerID.
- **Fix:** refuse on receipt a delta in which a peer writes another registry key than its own.
  Or keep, per document, the first PeerID and nonce pair seen, outside a map a peer can write.

### W431 -- low -- The claim verdict is read before a queued replay lands

- **Where:** `crates/ambre-logic/src/data.rs:1165-1167` against `:1191` and `:1354`;
  `:1287-1310`; `crates/ambre-logic/src/replay.rs:26-36`.
- **Rule:** `AUTHOR-007`, `AUTHOR-032`.
- **Path:** a first batch holds the first delta of Alice, past the first slice of the replay.
  A live delta of Mallory under the same PeerID arrives. The verdict reads a document that
  holds no entry of Alice yet, and accepts. A peer that took both in one batch refuses.
- **Impact:** two peers disagree, and the claim check sleeps during a long replay. The path
  matters under the collision of `W102` alone.
- **Fix:** settle the replay before the verdict.

### W432 -- low -- The role gate opens by default, reads a role the relay states, and never refreshes

- **Where:** `crates/ambre-logic/src/data.rs:277-283` (the one gate);
  `crates/ambre-logic/src/lib.rs:691-695` (a document starts as owner);
  `crates/ambre-logic/src/dispatch.rs:752-764`; `crates/ambre-sync/src/updates.rs:1233-1234`.
- **Rule:** `BUS-007`, `BUS-008`, `SYNC-016`. The bus spec calls the gate a comfort, never a
  security rule.
- **Facts:**
  - The Sync worker reads the role from the members answer of the relay, not from the walked
    membership log.
  - Each document starts as owner. An edit of a viewer made before the role arrives passes the
    gate, is written to the local document, and is sent. The later role rolls nothing back,
    and each open sends the edit again.
  - A role change during a session reaches the Murmure runtime alone.
  - An unknown role is refused: the gate admits owner and editor alone.
  - The channel commands of Murmure carry no gate on the Logic side. Whether a channel may
    hold a viewer was not verified.
- **Impact:** none on other peers was found: the writers come from the log in the Sync worker,
  so a peer refuses what a viewer sends. The viewer sees local edits that never land.
- **Fix:** derive the role from the walked log, hold an edit until the role is known, and
  forward a role change to the open documents.

The gate, command by command, read on 2026-11-30. `Gated` counts the commands that change the
shared document and sit behind `data.rs:277`. No such command was found outside the gate.

| Family | Commands | Gated | Not gated, and why |
| :-- | :-- | :-- | :-- |
| Trame | 73 | 60, and an import | 13: scroll, selection, reads, a copy, a find, an export |
| Toile | 57 | 39, and an import | 18: slide moves, the viewport, reads, a copy, presence, an export |
| Prose | 90 | 74, and an import | 16: the cursor, counts, a find, spelling reads, an export |
| Murmure | 23 | none | no role gate reads its predicate |
| Relay requests | 32 | none | the relay is the authority (`BUS-009`) |

A new command of Trame, Toile or Prose is gated by default. The handlers of the commands
listed as not gated were not all read.

### W433 -- low -- The snapshot check runs whole on the Logic thread

- **Where:** `crates/ambre-logic/src/snapshot_check.rs:28-89`, `:114-125`, `:151`;
  `crates/ambre-logic/src/data.rs:1613-1641`.
- **Rule:** `AUTHOR-016` and `AUTHOR-018` hold. No budget row was found for the check.
- **Facts:** each pending snapshot is imported whole into a fresh document, and the history of
  each common peer is exported on both sides, in one call. A writer that uploads snapshots
  makes each holder pay. Line 151 takes a range that panics when its start passes its end, and
  rests on the order in which Loro returns operations.
- **Not verified:** whether the Sync worker bounds how often a pending snapshot arrives. The
  check compares operations and never the state section of the snapshot.
- **Fix:** slice the check across passes, and guard the range.

### W434 -- info -- The seal of a local row binds its document, not its kind or its version

- **Where:** `crates/ambre-sync/src/local_store.rs:16-21`.
- **Fact:** the additional data of a row is the document identifier alone. A party that writes
  the storage of the profile swaps a snapshot row and a delta row of one document, or serves
  an old row again. A row moved to another document does not open.

### Checked and found sound

- **`P50`.** Fixed: a clear `.ambre` file lands under a fresh document identifier
  (`ambre-app/src/platform/browser.rs:1050-1056`).
- **`W102`, step 4.** The compare exists. `authored_by` reads the header of the blob before any
  import: an update alone, each PeerID equal to the one the Sync worker derived. A refused
  delta imports nothing. W430 and W431 hold the two ways around the claim check beside it.
- **`W101` and `W203`, on the Logic side.** `check_snapshot` never imports into the live
  document, and answers `Unchecked` on any gap. An adopted snapshot takes no check in Logic:
  Logic trusts the verdict of the Sync worker whole.
- **`W201`, on the Logic side.** Logic verifies none of the role, the user of a signed delta
  and the sender of a presence sample. The authorship of an operation rests on none of them.
- **The gate.** It sits before each side path of a command. A command for a document that is
  not held is dropped.
- **`replay.rs`, `send_window.rs`, `seal_queue.rs`.** A slice always takes one delta. A merge
  drops nothing. A write that waits for its seal holds no clear text, and a failed seal drops
  the write.
- **The store.** Each row parser checks its length. The inviter, the kept log and the settings
  name are keyed by user, and written once.
- **The converter thread.** Jobs in flight and waiting commands are bounded. A late answer of
  a lost thread is dropped, as is an answer of the wrong kind. `P66` is unchanged.
- **Pictures.** The header size is held to 4 096 per edge before any decode.
- **Logs and panics.** No `unwrap`, `expect` or index in the production part read. Logs print
  lengths and identifiers, never payload bytes.

## Scope 7: `ambre-trame`

One reader read this scope, in part: the formula engine and the path of a remote delta. The
author of this addendum read again the code of W435, W436 and W437. Most of the crate carries
no verdict, as the last section lists.

**Files read whole:** `ambre-trame/src/logic/remote/apply.rs`, `logic/sync.rs`, `lib.rs`,
`formula/text.rs`.

**Read in part:** `formula/vm.rs` (1 to 760), `formula/engine.rs` (1 to 640), `formula/dag.rs`
(1 to 400), `formula/parser/mod.rs` (1 to 730), `formula/cache.rs` (150 to 300),
`formula/functions/mod.rs` (89 to 342), `functions/builtins_b.rs` (1 to 180),
`functions/builtins_c.rs` (560 to 640); `logic/sheets.rs` (27 to 175), `logic/merges.rs` (150
to 300), `logic/interop.rs` (548 to 608), `logic/number_format.rs` (205 to 365).

**The state of `P33`, `P34` and `P35`.** Each reads fixed on the path the blind pass reported
(`TRAME-313`, `TRAME-314`, `TRAME-315`). W435, W436 and W437 are gaps those fixes and the
parser guard left. They are no second report of the same paths.

### W435 -- high -- A brace in a quoted sheet name switches off the bound guard of the formula parser

- **Where:** `crates/ambre-trame/src/logic/formula/parser/mod.rs:570-602` (`within_bounds`),
  `:236-255` (`sheet_name`), `:351-386` (`atom_inner`), `:610-615` (`parse_formula`);
  `crates/ambre-trame/src/logic/sheets.rs:119-124` (`reseed_engine` feeds every stored cell).
- **Rule:** `TRAME-013` (no text typed into a cell MUST make the engine panic), which reads
  `verified`. The comment of the nesting bound states that the stack overflows past about 256
  levels.
- **Path:**
  1. An editor writes one cell: a reference to a sheet named by one opening brace, between
     apostrophes, then `+`, then a few thousand opening parentheses, `1`, and as many closing
     ones. The text is about 6 KB. It can be typed or pasted.
  2. `within_bounds` skips text between double quotes, and does not know the apostrophe. The
     brace sets `braced`, and no closing brace follows. Every later character is skipped: no
     character, parenthesis or operator is counted. The guard answers `Ok`.
  3. `sheet_name` reads the quoted name as written, and `atom_inner` then recurses once per
     parenthesis.
  4. The stack of the Logic thread overflows, and the instance traps.
  5. `reseed_engine` parses every stored cell at each open, so each opener traps again.
- **Not verified:** what the host does after the trap. `sheet_qualifier` was read through
  `sheet_name` alone. The same bypass lifts the bounds on length and on operators.
- **Impact:** one small write by any editor makes the workbook trap for every member, at every
  open.
- **Fix:** count the depth inside the parser itself, in `atom_inner`, so the guard and the
  grammar cannot disagree. At the least, make `within_bounds` read a quoted sheet name as
  `sheet_name` does. Add the case to the property test and to the fuzz corpus.

### W436 -- high -- `REPLACE`, and `SUBSTITUTE` with an instance, build a text with no bound

- **Where:** `crates/ambre-trame/src/logic/formula/functions/builtins_c.rs:565-584` (`replace_fn`);
  `crates/ambre-trame/src/logic/formula/functions/builtins_b.rs:67-86` (`substitute`, the arm with
  an instance). The bounded arm stands at `builtins_b.rs:52-66`.
- **Rule:** `TRAME-313` (a text a formula yields MUST hold at most the text bound, with no
  allocation past it), which reads `verified`. Its test names `REPT`, `&`, `CONCAT`,
  `TEXTJOIN` and `SUBSTITUTE` with no instance. This is the class of `P33`, on two functions
  its fix left out.
- **Path:**
  1. An editor writes `x` in A1, and `=REPLACE(A1,1,0,A1)` in A2, filled down to A40. Each
     cell reads the cell above.
  2. Each peer evaluates the chain on its Logic thread. `replace_fn` collects the text into a
     vector of characters, then appends the new text and the tail. It tests no bound, and the
     length doubles at each cell.
  3. Near the thirtieth cell the allocation passes what the instance can give. The allocator
     aborts, and the instance traps.
  4. The reseed of each open evaluates the chain again.
- **Impact:** forty small cells, which the grid itself can write, make the document
  unopenable for every member.
- **Fix:** build both results through `BoundedText`, or compute the length first and answer
  the error of `TRAME-313` past the bound. Then read each site that returns a text against
  the bound: `PROPER`, `UPPER`, `LOWER` and `TEXT` pass it by a constant factor.

### W437 -- medium -- The settle walk holds a quadratic stack of frames on formulas that each sum the cells below

- **Where:** `crates/ambre-trame/src/logic/formula/vm.rs:200-235` (`settle`), `:242-252`
  (`reads_of`), `:265-291` (`range_reads`, which debits no budget).
- **Rule:** `TRAME-314` holds for the call stack. The walk moved the chain to the heap, and
  no row bounds the heap. `TRAME-210` (one budget of range cells per pass) does not apply on
  this path.
- **Path:**
  1. An editor writes N formulas in one column, where cell i sums the cells from i+1 to N.
     A running total filled down has this shape. N is about 10 000.
  2. The pass meets a cell near the top first, and `settle` opens it. `reads_of` lists every
     formula cell of the range, and the walk pushes one frame for each.
  3. The next frame opens the next cell, which pushes the cells below it again. No frame
     closes until the last cell opens, so the stack peaks near N squared over two frames.
  4. At about 56 bytes a frame, 10 000 cells ask for about 2.8 GB. The growth fails, and the
     instance traps.
- **Not verified:** which cell the pass evaluates first. The order of the topological pass
  was not read, and range edges sit outside the cell graph. The attacker chooses the keys and
  the positions, and can write the mirror shape in a second column. Nothing was run.
- **Impact:** a write of about 1 MB aborts the Logic thread of every opener. A smaller N costs
  hundreds of megabytes against the client memory row of `ambre-spec-budgets.md` section 6.
- **Fix:** mark a cell as queued when its frame is pushed, so no cell is pushed twice. Debit
  the range budget in `range_reads`.

### W438 -- medium -- A reseed costs the cells fed times the range dependencies registered

- **Where:** `crates/ambre-trame/src/logic/formula/dag.rs:200-205` (`clear_range_deps`), `:270-286`
  (`collect_dirty_from`); `crates/ambre-trame/src/logic/formula/engine.rs:79-94`;
  `crates/ambre-trame/src/logic/sheets.rs:102-124`.
- **Rule:** no row found. A code comment names the linear scan as a first version.
- **Path:**
  1. An editor writes a few hundred formulas, each a `SUM` over about 1 300 small ranges. The
     colon and the comma are no operators, so the operator bound does not count them. 300
     formulas register about 390 000 range entries in about 2.4 MB.
  2. The editor writes 20 000 plain cells too.
  3. At each open, the reseed feeds each cell, and each feed scans every range entry of the
     sheet twice.
- **Not verified:** the cost was estimated, not measured: about 8 billion containment tests.
- **Impact:** a document that opens after minutes of a held Logic thread, for every member.
  No instance traps. An honest sheet of 10 000 range formulas drifts the same way.
- **Fix:** in a reseed, compile every cell first and mark all dirty once. Cap the ranges one
  formula registers.

### W439 -- low -- The CSV export writes the text of a peer that a desktop spreadsheet reads as a formula

- **Where:** `crates/ambre-trame/src/logic/interop.rs:553-581` (`export_cell_text`).
- **Rule:** no row found.
- **Path:** a hostile editor writes a plain cell that starts with `+`, `@` or `=`, in the form
  a desktop spreadsheet runs. Another member exports the sheet to CSV and opens the file there.
- **Not verified:** the CSV writer of `ambre-convert`, outside this scope. No neutralisation
  was found on the side of Trame.
- **Impact:** a formula of the attacker runs in the desktop spreadsheet of the victim, behind
  the prompts of that program.
- **Fix:** on a CSV export, put an apostrophe before a field that starts with `=`, `+`, `-`,
  `@`, a tab or a carriage return.

### W440 -- info -- `REPLACE` adds two counts a peer chooses, unchecked

- **Where:** `crates/ambre-trame/src/logic/formula/functions/builtins_c.rs:570-579`.
- **Fact:** a count of `1E300` saturates at the largest `usize`, and `start + count` then
  overflows. A release build wraps and answers a wrong text. A build with overflow checks
  panics on the Logic thread. `W306` reported the same class in the file readers.
- **Fix:** `saturating_add`.

### Checked and found sound

- **`P33`, `P34`, `P35`, as reported.** `REPT` checks the size before it allocates. `&`,
  `CONCAT` and `TEXTJOIN` go through `BoundedText`. The call stack of a chain of ranges is
  bounded. The merges bound their count and their area, and test overlap by rectangle.
- **Ranges.** One range is capped at 1 000 000 cells and one pass at 64 000 000.
- **A remote delta.** A nested container, an unknown root or a key that is not canonical falls
  back to a full reseed, or is flagged. Nothing indexes by a value of a peer.
- **Presence.** The handler of a presence sample is a stub: no cursor of a peer is read.
- **Links and the DOM.** The crate holds no code that opens an address, and no `inner_html`.
  Its one `href` is a local blob address for a download.
- **Number formats.** The engine is written by hand and linear in the pattern. No regular
  expression engine is linked.
- **CSV import.** A file past the size bound is refused before any scan.
- **Logs.** The log lines read print counts, lengths and errors, and no cell text.

## Scope 8: `ambre-toile`

One reader read this scope, in part. The author of this addendum read again the code of W441,
W442 and W443, and fetched `kurbo` 0.13.1, the version `Cargo.lock` pins, for W441.

**Files read whole:** `ambre-toile/src/logic/state/codec.rs`, `derive.rs`, `caches.rs`,
`presence.rs`; `logic/document/schema.rs`, `logic/stroke.rs`; `logic/interop/limits.rs`, `showcase.rs`.

**Read in part:** `logic/state/mod.rs` (1 to 1400), `comments.rs` (1 to 461), `reactions.rs`
(1 to 140), `clipboard.rs` (150 to 334), `export.rs` (1 to 330, 1190 to 1300);
`logic/index.rs` (1 to 260), `logic/connector.rs` (1 to 200); `logic/interop/svg_export.rs`
(1 to 335), `svg_import.rs` (1 to 300), `raster.rs` (195 to 260); `message/mod.rs` (150 to 670,
2590 to 2755); `ui/walk.rs` (1 to 700), `ui/presence.rs` (1 to 520), `ui/grid.rs` (1 to 330),
`ui/link.rs` (1 to 160), `ui/embed.rs` (618 to 740); `chrome/comments.rs` (100 to 140).

**The state of earlier findings.** `P49` is fixed: a stored link is validated at the read
(`TOILE-308`). `P37` is fixed: a thumbnail reads its header before its pixels (`TOILE-307`).
`P48` reads fixed by a survey of `groups.rs` alone. `P64` is fixed in part by the consent
gate, and W443 is a way around that gate.

### W441 -- high -- A stored path outline is parsed with no bound, and one arc of a few dozen bytes exhausts the Logic thread

- **Where:** `crates/ambre-toile/src/logic/state/codec.rs:205-207` (`path_of`);
  `crates/ambre-toile/src/logic/state/derive.rs:285-287` (`geom_for`), `:236-272`, `:93-146`
  (`derive_viewport_at`); `logic/state/export.rs:174-177`; `kurbo` 0.13.1, `src/svg.rs:201-222`
  and `src/arc.rs:77-85` (`Arc::append_iter`).
- **Rule:** no row found for the outline. `TOILE-274` bounds each stored coordinate and size,
  and the code holds it for the box and the rotation alone.
- **Path:**
  1. Mallory, an editor, sends a signed delta that creates a path element with a small box at
     the origin. Its `path` text is one arc with two radii of `1e45`.
  2. Each peer imports the delta and derives its viewport. The box is small and near the
     origin, so the index returns the element for the default camera.
  3. `geom_for` calls `path_of`, which hands the text of the peer to `BezPath::from_svg`.
  4. `kurbo` turns the arc into cubic segments at a tolerance of 0.1. `append_iter` computes
     their count as the sixth root of the radius over the tolerance, times the sweep. A radius
     of `1e45` gives about 40 million segments, about 2 GB. A larger radius saturates the count.
  5. The allocation fails, and the Logic thread aborts. The operation is in the history, so
     each later open derives the same viewport.
- **A second entry:** a crafted clipboard payload writes the same text under the signature of
  an honest editor, since a paste checks no value against its key (W412).
- **Not verified:** nothing was run. The figure of step 4 is computed from the formula read.
  A cubic with huge coordinates on a small box also reaches the tessellation of the UI thread,
  and its cost there was not established.
- **Impact:** any editor makes a board unopenable for every member, for good. Nobody can open
  the board to delete the element.
- **Fix:** in `path_of`, cap the length of the text and the count of elements, refuse a number
  that is not finite, and clamp each coordinate and radius to the world bound, as the SVG
  import does for a file. Refuse the arc command: no writer of Ambre emits it. Keep the parsed
  outline per element.

### W442 -- high -- The author of a comment and the owner of a reaction are texts the writer chooses

- **Where:** `crates/ambre-toile/src/logic/state/comments.rs:402-417` (`push_message`),
  `:441-461` (`read_message`), `:170-205` (`edit_comment`);
  `crates/ambre-toile/src/chrome/comments.rs:124-128`;
  `crates/ambre-toile/src/logic/state/reactions.rs:7-28`, `:95-131`;
  `crates/ambre-logic/src/lib.rs:543-554` (`authored_by`, the one check of a delta).
- **Rule:** `TOILE-FEAT-014` (a message carries the person who wrote it) and `TOILE-FEAT-096`
  (a correction of the message of another member MUST be refused). Both hold on the local
  command alone. `AUTHOR-004`, `AUTHOR-005` and `AUTHOR-012` bind each operation to a user
  through the registry, and no reader of Toile uses that binding.
- **Path:**
  1. Mallory builds a delta under her own PeerID. It pushes a message map into a comment
     thread, with the user identifier of Alice in its `author` key.
  2. The delta check reads PeerIDs alone, so the delta passes on each peer.
  3. `read_message` parses `author` and answers a message of Alice. Nothing compares the key
     with the user that the registry resolves for the creating operation.
  4. The panel shows the message under the name of Alice.
- **By the same absence:** Mallory edits the body of a true message of Alice, rewrites the
  `author` key of a message that exists, or writes and removes the reaction entry of Alice.
- **Impact:** statements and votes forged under the name of another member, with no mark that
  anything changed. No key and no signature is forged: the defect is attribution inside the
  document. The rating follows the brief, which rates high a member that acts as another.
- **Not verified:** how the reaction counts are derived, past line 140 of `reactions.rs`.
  Whether Prose and Trame comments share the defect is for their own scopes.
- **Fix:** at the read, resolve the user from the operation that created the message map, and
  keep the message only when that user equals the stored author. Refuse an edit of the body
  by another user at the admission of the delta, as the check of Murmure does. Accept a
  reaction entry only when its last writer resolves to the user of its key.

### W443 -- medium -- The consent to an embed is keyed on a host the browser does not load

- **Where:** `crates/ambre-toile/src/message/mod.rs:546-580` (`WebAddress::admit`);
  `crates/ambre-toile/src/ui/embed.rs:640-653` (`site_of`);
  `crates/ambre-app/src/host/web_embed.rs:162` (`set_src` takes the stored text).
- **Rule:** `TOILE-299`, `TOILE-300`, `TOILE-301`, and `ZK-048` behind them.
- **Path:**
  1. Mallory writes an embed whose address is `https://evil.example\@trusted.example/x`.
  2. `admit` ends the authority at the first `/`, `?` or `#`, and takes the host after the
     last `@`. It reads the host `trusted.example`, and stores the text as written.
  3. `site_of` splits the same way and answers the site `trusted.example`.
  4. A viewer that chose "always" for that site loads the frame with no gesture. Any other
     viewer sees a prompt that names `trusted.example`.
  5. The browser reads the text under the URL standard, where a backslash ends the authority
     of an `https` address. It loads `evil.example`.
- **Not verified:** the browser was not run, and the frame source list of the page policy was
  not read.
- **Impact:** a member makes the browser of each viewer contact a host of her choice, in
  silence for a site the viewer trusts. That host learns the address and the time of each
  viewer. The sandbox of the frame holds, so no script reaches the board. A link takes the
  same split, and then opens another host than the one shown.
- **Fix:** refuse a backslash in an address. Better, derive the stored address and the site
  from one parse by the browser itself, at the shell.

### W444 -- low -- Any editor rewrites the schema version register, and each local restore is then refused

- **Where:** `crates/ambre-toile/src/logic/document/schema.rs:63-83`, `:132-147`;
  `crates/ambre-toile/src/logic/state/mod.rs:828-882` (the relay path reads no version),
  `:996-1010` (the local path does); `crates/ambre-logic/src/data.rs:915-941`.
- **Rule:** `SCHEMA-006` (every read of a full state MUST compare the version) does not hold
  for a snapshot of the relay.
- **Path:** Mallory sets `meta.schema_version` to 999. Each peer that is open imports it and
  stores the merged state. Each later open refuses the local copy, tells the user, and loads
  the same state from the relay, with no check.
- **Not verified:** what the view does with the refusal once the relay copy loads, and whether
  unsent offline edits survive a refused restore. This is the case pass D left untraced
  under `W401`, for Toile.
- **Impact:** a refusal notice at each open for every member, and no offline open.
- **Fix:** refuse a write to the `meta` root at the admission of a delta, or read the version
  on the relay path too.

### W445 -- low -- Stroke samples and style lengths of a peer are read with no bound

- **Where:** `crates/ambre-toile/src/logic/state/derive.rs:48-54`, `:326-340` (`stroke_of`
  clamps the pressure alone); `crates/ambre-toile/src/message/mod.rs:242-255`, `:432-439`;
  `crates/ambre-toile/src/ui/walk/board.rs:381-388`, `:526-533`.
- **Rule:** `TOILE-274` in what it is for. No row covers a sample or a style length.
- **Path:** a peer stores samples whose coordinates are not finite, or a stroke width that is
  infinite. The polyline carries them to the tessellation of the UI thread. Each derivation
  also decodes and smooths each visible stroke again, with no cap on the sample count.
- **Not verified:** what the tessellation does with such values. Its source was not read.
- **Impact:** a cost per frame that a peer sizes, at the least.
- **Fix:** clamp each sample to the world bound, cap the sample count, and clamp the lengths
  of a style where it is decoded.

### W446 -- low -- Two costs per frame that a peer sizes

- **Where:** `crates/ambre-toile/src/logic/state/comments.rs:312-346` (`comment_pins`), called
  from `derive.rs:159`; `crates/ambre-toile/src/ui/presence.rs:255-266`, `:413-418`.
- **Rule:** no row found.
- **Path:** each derivation of the viewport reads the deep value of the whole `comments` root,
  then one more per thread. A presence sample carries a selection list of any length under
  the 64 KiB bound of an ephemeral, and the painter searches the visible nodes once per
  identifier, per frame.
- **Impact:** a member that writes many threads, or sends a long selection, slows each pan of
  every peer.
- **Fix:** derive the pins from the anchor registers alone, and keep them. Cap the selection
  at decode.

### W447 -- info -- A paste takes any count of elements, and a peer text reaches a client log

- **Where:** `crates/ambre-toile/src/logic/state/clipboard.rs:164-167`;
  `crates/ambre-toile/src/logic/document/schema.rs:76-78`.
- **Fact:** a paste mints one element per entry of the payload, and the import limit of
  10 000 elements does not apply. W412 holds the path. Apart from that, an unreadable version
  register is formatted into an error that the client console logs. The text is a peer's, and
  the log is the client's own.

### Checked and found sound

- **Box geometry.** Each coordinate and size is clamped, and a value that is not finite reads
  as zero. The index guards the same. The group box pass is capped.
- **Schemes.** A link and an embed refuse `javascript:`, `data:`, `blob:`, `file:` and `http:`
  at the read, and a control character in the middle of an address.
- **Presence.** A sample carries no identity: it is keyed by the user the Sync worker resolved.
- **SVG and showcase export.** Numbers go through one formatter, colours are typed, text is
  escaped, and the showcase page sets a policy with no script.
- **The comment panel.** Author, time and body are text nodes. The crate holds no `inner_html`.
- **SVG file import.** Paths come from the segments of the converter, under count, depth and
  coordinate bounds.
- **A failed import.** It is reported and never panics.

## Scope 9: the runtime and the UI of Murmure, outside the call media

One reader read this scope, in part. The author of this addendum read again the code of W448,
its steps in the Sync worker included, and of W449.

**Files read whole:** `ambre-murmure/src/logic/runtime/mod.rs`, `channels.rs`, `spaces.rs`,
`removals.rs`, `unopened.rs`; `logic/watchers.rs`, `search.rs`, `mention.rs`, `style.rs`,
`space.rs`; `ui/drafts.rs`, `pictures.rs`, `uploads.rs`, `read_aloud.rs`.

**Read in part:** `logic/runtime/segments.rs` (1 to 345), `threads.rs` (205 to 419);
`chrome/mod.rs` (780 to 1240); `ui/paint.rs` (641 to 670); in `ambre-sync`, `channels.rs` (20
to 360), `key_vouch.rs` (355 to 495), `membership_log.rs` (640 to 700), `websocket.rs` (1585 to
1650, 2095 to 2126).

### W448 -- high -- A catalogue entry in any open space takes over the open of any channel

- **Where:** `crates/ambre-murmure/src/logic/runtime/spaces/lifecycle.rs:814-822` (`listing`),
  `:295-321` (`mark_listed_channels`), `:266-289` (`apply_space_remote`);
  `crates/ambre-murmure/src/logic/runtime/channels/state.rs:321-343` (`open_channel`), `:1054-1071`
  (`end_rooted_outside`); `crates/ambre-sync/src/channels.rs:297-319` (`pin_catalogue`);
  `crates/ambre-sync/src/key_vouch.rs:472-489`;
  `crates/ambre-sync/src/membership_log.rs:675-686` (`root_of`);
  `crates/ambre-sync/src/websocket.rs:1621-1626`.
- **Rule:** `MURMURE-014` (the catalogue MUST list public channels alone) holds at the local
  write alone. `SYNC-231`, `SYNC-233` and `SYNC-299` are the rows whose refusal the attacker
  triggers. No row binds a channel to the one space that may list it.
- **Path:**
  1. Mallory is an editor of space S2. The victim holds S2 open, and is a member of channel
     X: a direct message, a private channel, or a public channel of another space.
  2. Mallory sends one signed delta on the document of S2. It adds a catalogue entry for X,
     with key bytes of her choice. A space document takes the PeerID check alone (W420).
  3. `mark_listed_channels` tells the Sync worker that S2 lists X, for each open channel.
     For a later open, `listing` answers the first open space that holds an entry for X.
     Neither reads the sealed type of X, nor the space its header names.
  4. The Sync worker pins the catalogue entry under the key of S2, which Mallory holds. An
     entry that does not unseal, or that seals another key, makes every key of X read as off
     the catalogue. Every open of every document of X then fails closed.
  5. The Sync worker also walks the log of X under S2. When the creator of X is no writer of
     S2, the log reads as rooted outside its space, and the open fails.
  6. `end_rooted_outside` ends the channel, open or closed, and erases each local copy.
  7. The entry is CRDT state. It acts again at each delta of S2 and at each open of X.
- **Not verified:** the body of the handler that computes the root before
  `websocket.rs:1621`. A second risk stays untraced: once the log of a private channel walks
  under the rule of a public one, a self-join entry may become valid in it.
- **Impact:** an editor of one space makes a direct message, a private channel or a channel
  of another space unopenable for each user who shares that space with her, and erases their
  local copies. A member removed from a channel keeps this power while she edits a space.
- **Fix:** honour a catalogue entry for X only when the sealed `meta` of X reads public and
  its header names that space. Until `meta` is admitted, bind on the space under which this
  user joined or created X. Refuse a channel that two spaces list. Add a row that holds
  `MURMURE-014` at the read.

### W449 -- medium -- A "not found" of the relay makes a member sign that amendments were folded

- **Where:** `crates/ambre-murmure/src/logic/runtime/segments.rs:304-331` (`document_gone`);
  `crates/ambre-murmure/src/logic/channel/folding.rs:375-386` (`amendments_gone`), `:351-364`
  (`mark_folded`); `crates/ambre-murmure/src/logic/channel/amending.rs:593-599`;
  `crates/ambre-sync/src/websocket.rs:2112-2123`.
- **Rule:** `MURMURE-483` and `SYNC-167` state the honest case. No row asks for a proof of
  the fold.
- **Path:**
  1. A segment is locked, and its amendments document holds edits and deletes written after
     the lock. No fold happened.
  2. A malicious relay answers "not found" for that document to one writer that holds it.
  3. `document_gone` calls `amendments_gone`, which marks the amendments as folded in `meta`,
     under the session of that member. The runtime sends the mark as a signed delta. Nothing
     checks that a fold snapshot exists.
  4. Each later opener reads the mark, opens no amendments, and loads the final snapshot
     with no fold.
- **Impact:** the relay forges no content, and it still rolls a locked segment back to its
  state at the lock. A message its author deleted reads again, for every session that opens
  later. W420 reaches the same state from a writer, with no relay.
- **Fix:** read the `meta` mark as a claim. An opener accepts it only when the segment it
  loaded carries the same amendments in its own header. `amendments_gone` writes the mark only
  after it checked such a snapshot.

### W450 -- low -- An answer of the relay makes each space admin sign the removal of catalogue entries

- **Where:** `crates/ambre-murmure/src/logic/runtime/spaces/lifecycle.rs:552-567` (`check_catalogue`),
  `:571-597` (`space_channels`); `crates/ambre-murmure/src/logic/space.rs:285-297`.
- **Rule:** `MURMURE-466` asks for this very act, and trusts the list of the relay.
- **Path:** the client of an admin opens a space and asks the relay for its channels. The
  relay answers an empty list, or leaves chosen channels out. The client removes each missing
  entry, sealed channel key included, in signed deltas. No path lists the channel again.
- **Impact:** the relay turns a refusal to serve into a lasting loss that a member signed.
  A public channel leaves the catalogue, and no member can join it alone. A relay can already
  deny service, so the rating is low.
- **Fix:** remove an entry on evidence a member signed: a deletion in the log of the channel,
  or the delete answer of its owner. Otherwise keep the entry, and mark it unavailable locally.

### W451 -- info -- The sign-out of the Murmure runtime leaves the pending `meta` asks

- **Where:** `crates/ambre-murmure/src/logic/runtime/mod.rs:291-331`, and `:159`, `:277`.
- **Fact:** `logout` clears each map of the session but `meta_asks`. A join ask of the user
  that signed out may be answered in the next session. The function that settles the asks
  sits in the call files, and was not read, so the effect is not proven. The page reload of a
  sign-out ends the thread in the normal case.

### Checked and found sound

- **Link schemes.** Checked at the local entry, at the read, at the decode of a draft and at
  the click. The shape of `P49` does not exist in Murmure.
- **The DOM.** The files read hold no `inner_html` and no attribute built from a peer string.
  Bodies are painted on the canvas.
- **Search.** It reads memory alone, sends nothing to the Sync worker, and persists nothing.
- **Drafts.** Sealed at rest, keyed by user, deleted at a sign-out and at the loss of a channel.
- **Read aloud.** It speaks the local draft alone, through the live region.
- **Watchers and typing.** A fixed sample, a strict decode, dated by the local tick alone.
- **Pictures and attachments.** The header bound holds before a decode. Only raster types
  open in a tab, and the download name goes through the export filename rule.
- **Notifications.** The title holds the channel or peer name, and goes to the local
  notification interface alone (`MURMURE-143`).
- **Logs.** Identifiers and error kinds alone, in the files read.
- **Removals.** A removal leaves with the documents the sealed `meta` names.

## Scope 10: `ambre-prose`

One reader read this scope, in part. The author of this addendum read again the code of W452,
W453 and W454.

**Files read whole, production part:** `ambre-prose/src/doc.rs`, `comment.rs`, `suggest.rs`,
`note.rs`, `lib.rs`, `link.rs`, `mark.rs`, `xref.rs`, `numbering.rs`; `layout/pass.rs` (1 to
1200), `place.rs`, `geometry.rs`, `measure.rs`; `logic/tables.rs` (1 to 1000), `sweep.rs`,
`comments.rs`, `suggestions.rs`, `presence.rs`, `xrefs.rs`; `logic/clipboard/html_write.rs`,
`table_paste.rs`, `mod.rs` (16 to 435).

**Read in part:** `logic/mod.rs` (1 to 1600), `logic/roots.rs`, `logic/derived.rs`,
`picture.rs` (1 to 529), `band.rs`, `chrome/mod.rs` (225 to 524), `input.rs` (440 to 519),
`message/mod.rs` (2300 to 2470), `logic/print.rs` (196 to 295), `ui.rs` (1022 to 1055).

**The state of `P36`.** Fixed: the layout walk and each tree walk read keep a stack of their
own (`PROSE-140`). W455 holds the CPU cost that the same deep chain still has.

### W452 -- medium -- A merged region over a ragged table lists rows times columns

- **Where:** `crates/ambre-prose/src/logic/tables.rs:39-53` (`Grid::read`), `:95-99`
  (`rect_of`), `:783-810` (`validate_tables`); `crates/ambre-prose/src/logic/layout/pass.rs:933-937`
  (`table_metrics`, the `covered` set); `crates/ambre-bus/src/app/grid.rs:68-73`.
- **Rule:** no row found that bounds the read of a table. `PROSE-FEAT-044` (one cell per
  column) is held by the commands alone. This is the shape of `P35`, in Prose.
- **Path:**
  1. Mallory, an editor, signs a delta with one table of R rows. The first row has one cell,
     and the last row has C cells. The tree takes R + C + 1 nodes.
  2. She writes one merge record: its anchor is the lone cell of the first row, and its
     extent is the last cell of the last row.
  3. On each peer, `rect_of` resolves both corners and spans a rectangle of R by C positions.
  4. `validate_tables` walks every position of the rectangle, at this import and at each
     later one. The next layout collects every position into a hash set.
  5. With R and C at 5 000, the set holds 25 million entries. At 15 000 it asks for several
     gigabytes, and the instance traps.
- **Not verified:** the byte size of such a delta, and whether a frame bound upstream caps
  it. Nothing was run. The write is some tens of thousands of nodes, so the rating is medium.
- **Impact:** the Logic thread runs out of memory at each open, for every member. Before
  that, each remote keystroke costs R times C steps.
- **Fix:** in `rect_of`, refuse a region whose rectangle live cells do not back whole, and
  cap its area. Build the covered set from the cells that exist.

### W453 -- high -- A cross-reference mark is copied once per character it covers, label included

- **Where:** `crates/ambre-prose/src/logic/document/anchors.rs:45-86` (`anchors`, the clone at `:73-81`);
  `crates/ambre-prose/src/logic/document/xref.rs:60-77` (`decode`), `:96-98`, `:118-135` (`resolve_all`);
  `crates/ambre-prose/src/logic/xrefs.rs:79-84`; `crates/ambre-prose/src/logic/derived.rs:150`;
  `crates/ambre-prose/src/ui/state.rs:1041-1052` (the view asks for a count 500 ms after a change).
- **Rule:** `PROSE-FEAT-072` fixes the form of the record alone. No row bounds the label, nor
  the span a `ref` mark covers. The honest writer marks one carrier character.
- **Path:**
  1. Mallory writes a paragraph of N characters, and marks all of it with the key `ref`. The
     value is a record of the custom text kind, with a label of L bytes.
  2. The view of each reader asks for a word count. `count_words` resolves the
     cross-references, and `anchors` reads one span of N characters with that mark.
  3. `anchors` pushes one anchor per character, each with a clone of the value. `resolve_all`
     clones each label once more into the event.
  4. N and L at 30 000 make a write of about 90 KB, and ask for about 1.8 GB.
- **Not verified:** what sets the change flag of the view, so whether the count runs right
  after an open with no edit. Whether Loro bounds the value of a mark. Nothing was run. If
  the count does not run after an open, the rating drops to medium.
- **Impact:** one small signed write makes the Logic thread of each reader run out of memory
  at the next count. The count is no mutating command, so a viewer is hit too. The PDF export
  walks the same anchors.
- **Fix:** emit one anchor per run, or per carrier character alone, and share the value.
  Refuse a record or a label past a small cap in `decode`.

### W454 -- high -- The author of a comment reply and of a suggestion is read from fields the writer fills

- **Where:** `crates/ambre-prose/src/logic/document/comment.rs:105-120` (`read_reply`);
  `crates/ambre-prose/src/logic/document/suggest.rs:60-64` (`owner`), `:212-223` (`pending`);
  `crates/ambre-prose/src/chrome/mod.rs:326-333`;
  `crates/ambre-prose/src/logic/comments.rs:304-327`;
  `crates/ambre-prose/src/logic/suggestions.rs:389-411`.
- **Rule:** `PROSE-FEAT-077` (the author of a reply MUST be stamped from the session
  identity). Its mechanism covers the honest write alone. Section 6 of
  `ambre-spec-prose-comments.md` states that the stamp leaves nothing to forge. `AUTHOR-012`
  and `AUTHOR-013` bind each operation to its signer, and no reader here uses them. This is
  the defect of W442, in Prose.
- **Path:**
  1. Mallory, an editor, signs a delta that pushes a reply map onto a thread. Its `author`
     reads "Alice", and its `user_id` is the identifier of Alice. Each operation is under the
     PeerID of Mallory, so the delta check passes.
  2. `read_reply` builds the reply from those two texts alone, and the panel prints the name.
  3. A suggestion entry takes the same fields, so a tracked change reads as one of Alice.
  4. A side effect: Mallory marks real text as a suggestion of Alice. In suggestion mode, a
     delete of Alice over that text reads as a delete of her own suggestion, and removes the
     text outright.
- **Impact:** any writer shows a comment or a tracked change under the name and the
  identifier of another member, in the panel where each reader judges it. A code comment
  beside `own_reply` states that the check is a guard for an honest interface.
- **Not verified:** whether a role under editor may write the annotations.
- **Fix:** derive the author from the PeerID of the operation that created the map, through
  the registry, and show that. Read the stored fields as a cache, and flag an entry where
  they disagree.

### W455 -- low -- Each read of a block walks its whole chain of parents

- **Where:** `crates/ambre-prose/src/logic/document/tree.rs:28-33` (`node_of`), `:38-49` (`is_hidden`).
- **Rule:** `PROSE-140` bounds the call stack alone.
- **Path:** Mallory writes D blocks, each the child of the block before. Each `node_of` climbs
  to the root, and the layout calls it several times per block. A full layout costs D squared
  steps. The test of `PROSE-140` runs D at 10 000.
- **Impact:** an open, and each reflow of the structure, stalls for a time that grows with the
  square of the depth. The cost was estimated, not measured.
- **Fix:** carry the hidden state down the walk, and refuse to measure past a nesting depth.

### W456 -- low -- Four walks are quadratic on counts a peer chooses

- **Where:** `crates/ambre-prose/src/logic/mod.rs:1517-1533` (`gone`, a `contains` on a vector
  per node); `crates/ambre-prose/src/logic/document/comment.rs:231-238` (`threads`);
  `crates/ambre-prose/src/logic/tables.rs:112-126`, `:56-63`;
  `crates/ambre-prose/src/logic/layout/place.rs:592-601` with `layout/measure.rs:301-311`.
- **Rule:** no row found. `PROSE-017` covers termination alone.
- **Path:** a hidden subtree of n nodes costs n squared at the import. The comment walk and the
  region walk test membership in a vector. A stored page height under the margins puts one
  line per page, and a block of L lines then costs L squared.
- **Fix:** sets and maps for the membership tests, a cursor for the lines, and a floor on the
  content box at the read.

### W457 -- info -- A stored picture size is not held to the display bound, and each reader writes repairs

- **Where:** `crates/ambre-prose/src/logic/document/picture.rs:498-502` (`read_image`), `:459-465`;
  `crates/ambre-prose/src/logic/mod.rs:1180-1184`; `crates/ambre-prose/src/logic/tables.rs:790-795`.
- **Fact:** a peer stores a width of `1e300`. The test of a finite value runs on the 64-bit
  number, and the cast to 32 bits is infinite (`PROSE-FEAT-059`). The placement ends and
  recovers. The view and the PDF export with such a box were not traced. Apart from that, a
  stale region record of a peer makes each reader write one delete at the import, a viewer
  included. A viewer holds writes it can never send.
- **Fix:** clamp the size in `read_image`.

### Checked and found sound

- **Links.** The scheme is checked at the read: `http`, `https` and `mailto` alone. The host
  checks again, and the PDF writer drops a target that does not open.
- **The DOM.** The crate holds no `inner_html`. The comment panel renders the author and the
  text as text nodes.
- **The HTML of a copy.** Text and attributes are escaped. The link, the colour, the size and
  the family are each filtered. No event handler and no class come from data.
- **The private clip format.** The magic is checked, and each mark of a pasted payload is
  validated again. No anchor mark can be pasted in.
- **Presence.** The identity is the user the Sync worker resolved, never the payload.
- **Numbers that are not finite.** Paragraph lengths, line height, column widths, the page
  format and the font size are filtered or capped at the read.
- **Network.** The crate depends on neither `ambre-crypto` nor `ambre-sync`.
- **Panics and logs.** No `unwrap`, `expect` or `panic!` outside test code, by search. Three
  log sites print a mark key or a comment identifier, and none prints text.

## Scope 11: the bus, the chrome, the client core, the canvas and the drawing surface

One reader read this scope, in part, and searched the logging calls of the whole client. The
author of this addendum read again the code of W458 and W459.

**Files read whole, production part:** `ambre-bus/src/token.rs`;
`ambre-client-core/src/docfile.rs`, `export_file.rs`; `ambre-chrome/src/passphrase.rs`;
`ambre-canvas/src/render/mipmap.rs`.

**Read in part:** `ambre-bus/src/lib.rs` (1 to 250), `rest.rs`, `conduit.rs` (1 to 560),
`app/murmure.rs` (155 to 262); `ambre-chrome/src/dialog.rs` (60 to 202);
`ambre-canvas/src/render/atlas.rs` (1 to 784), `renderer.rs` (978 to 1090, 1127 to 1197, 1296
to 1322), `surface.rs` (350 to 392, 470 to 700); `ambre-app/src/platform/browser.rs` (520 to 640),
`route.rs` (140 to 192).

### W458 -- medium -- A glyph wider than the atlas takes a place past its edge, and the upload panics the UI thread

- **Where:** `crates/ambre-canvas/src/render/atlas.rs:252-268` (`ShelfPacker::allocate`),
  `:496-517` (`GlyphCache::insert`), `:741-782` (`upload_glyph`), `:30-34` (the atlas side of
  2 048 and the raster cap of 1 024); `crates/ambre-canvas/src/render/renderer.rs:1319`
  (`flush_uploads`), `:1067-1073`.
- **Rule:** no row found for a glyph wider than the atlas. `CANVAS-087` bounds the size a
  glyph is rasterized at, and so its height. It does not bound the width of the bitmap.
- **Path:**
  1. A member writes the character U+FDFD in a text of Prose, Toile or Trame, at a large
     size. In the Arabic face the build ships, the reader measured its advance at 9.78 em.
     Past a raster size of about 210 device pixels, its bitmap is wider than 2 048 texels.
     A long dash of the Latin faces does the same near the raster cap.
  2. Each peer that shows the text rasterizes the glyph. The size is capped, the width is not.
  3. `allocate` finds no room on the shelf, opens a new shelf, and sets the cursor to zero.
     It then tests the height alone, and answers a place for a rectangle wider than the atlas.
  4. `upload_glyph` writes that rectangle to the texture. The copy fails validation, and no
     error scope is open on this path. A comment of the same file, on the video copy, states
     that the default handler then panics the page.
  5. The text is in the document, so each open that draws it traps again.
- **Not verified:** the source of `wgpu` is not in the container, so step 4 rests on that
  comment. That the text engine picks the Arabic face for the character, and what the
  rasterizer answers for a mask this large. The advance was measured, not the ink box.
- **Impact:** any writer makes a document trap the UI thread of each member that shows the
  text at that size, at each open. An honest Arabic title at heading size does the same. No
  key and no content is exposed.
- **Fix:** in `allocate`, refuse a rectangle wider or taller than the atlas. When a bitmap at
  the cap does not fit, rasterize smaller and scale, as `CANVAS-087` does for the size. Cache
  a glyph that can never fit as an empty slot.

### W459 -- low -- The passphrase prompt of a sealed file keeps the passphrase in plain signals

- **Where:** `crates/ambre-chrome/src/passphrase.rs:121-136` (two signals of `String`, and a
  `clear` that wipes nothing), `:177` (the dialog takes no close handler), `:180-204`;
  `crates/ambre-chrome/src/dialog.rs:136-165`, `:171-179`.
- **Rule:** no row covers this prompt. `CHROME-129` (a typed passphrase MUST NOT outlive its
  submission on the UI thread) covers the account forms alone, which read the field once into
  a wiping type. `ZK-010` covers the bus, which this prompt respects.
- **Path:**
  1. The user opens the prompt to seal or to open a file, and types a passphrase. Each
     keystroke stores a fresh plain text in a signal, and the one before is dropped unwiped.
  2. The user presses Escape, or clicks the backdrop. The dialog closes, and `clear` does not
     run. The passphrase stays in both signals and in the hidden input, for the life of the
     page. The next open of the prompt shows it filled, and Enter submits the old text.
- **Impact:** a file passphrase outlives its use on the heap of the UI thread and in the DOM.
  A person at the unlocked screen submits it again. No network path was found.
- **Fix:** read each field once at the submission, into the wiping type of the account forms.
  Give the dialog a close handler that empties the fields. Extend `CHROME-129` to this prompt.

### W460 -- info -- A few client log lines print a text a peer wrote

- **Where:** `crates/ambre-trame/src/logic/document/axis/axes.rs:1810-1817` (a key of the hiding register);
  `crates/ambre-prose/src/logic/text.rs:385-388`, `logic/marks.rs:125` (a mark key);
  `crates/ambre-bus/src/app/murmure.rs:166-168` (`Emoji` derives `Debug` over its text);
  `crates/ambre-bus/src/rest.rs:155-157` (`DraftKey`).
- **Fact:** the console of the browser stays on the device, so nothing reaches the relay, and
  `ZK-030` binds the relay alone. A hostile writer fills the console with error lines, and
  places a text of her choice in a log that a user may paste into a report. W426 lets a
  reaction key carry free text, which the `Debug` of `Emoji` would then print.
- **Fix:** print a length or a redacted form, as the rest of the workspace does.

### Checked and found sound

- **Secrets on the bus.** A passphrase, the recovery words, the sign-in code and a file
  plaintext each cross in a wiping or redacting type. The reader found no raw key, seed or
  access token in a request, an answer or an event. The three largest enums were read by
  search, not variant by variant.
- **`Debug` of bus types.** Names, addresses, payloads and sealed keys print a length or a
  name. So a log line that prints a whole envelope prints redacted forms, for the types read.
- **The worker hop.** One decode site, which logs an error and never panics. The four queues
  of the main side are bounded, and a full backlog tells the Sync worker to stop reading.
- **The `.ambre` reader.** Each read is checked. No allocation is sized from a header field.
  An unknown version or document type is refused, and the migration walk cannot loop.
- **Export file names.** Separators, control characters and direction marks are stripped.
- **The DOM.** No `inner_html`, `srcdoc` or `eval` in the production code of the chrome, the
  commands, the application shell or the canvas. A peer text reaches the DOM as a text node.
- **Key verification.** The name, the address and the fingerprint are separate elements, and
  the fingerprint comes from the Sync worker. A display name takes any 128 characters, so a
  name may carry misleading text inside its own span.
- **The command registry.** Static tables. Nothing builds a command from an address, a
  fragment or peer content. The role gate is that of scope 6.
- **The canvas.** The raster size is checked and capped. The atlas never grows. An image
  buffer shorter than its size draws nothing.
- **The logging search.** 543 call sites of the client, read on 2026-11-30 by search. None
  prints a passphrase, a key, a token, a message body or a cell text.

## Not read

This list is the scope of the pass, less the sections above. Each item carries no verdict.

- **Canvas and drawing surface:** in `ambre-canvas`, `editor.rs`, `text_cache.rs`,
  `text_input.rs`, `frame.rs`, `view.rs`, `render/mod.rs`, and the unread ranges of
  `renderer.rs`, `surface.rs` and `host.rs`; all of `ambre-draw` but one range of `text.rs`.
  So the tessellation of coordinates that are not finite, the growth of the draw lists and
  about 40 `unwrap` and index sites of the text code carry no verdict.
- **Prose:** `logic/clipboard/html_paste.rs` and the HTML and Markdown code of the converter
  behind it; `logic/interop.rs` outside lines 196 to 275, so the escaping of each export;
  `logic/docfile.rs`, `conversion.rs`, `pictures.rs`, `text.rs`, `blocks.rs`, `marks.rs`,
  `lists.rs`, `notes.rs`, `bands.rs`, `find.rs`, `history.rs`; `layout/reflow.rs`, `run.rs`,
  `fonts.rs`; all of `view/`; most of `ui.rs`, `input.rs`, `chrome/` and `message/`.
- **Toile:** in `logic/state/`, `elements.rs`, `connectors.rs`, `import.rs`, `file_jobs.rs`,
  `find.rs`, `names.rs`, `boolean.rs`, the bodies of `groups.rs`, and the unread ranges of the
  files scope 8 cites; `logic/animate.rs`, `align.rs`, `autolayout.rs`, `text_merge.rs`; the
  PDF, PPTX and PNG exports and the deck and board imports of `logic/interop/`; most of `ui/`
  and `chrome/`. The sources of `lyon` were not read.
- **Trame:** `model/axis.rs`, `model/sheet_index.rs` and `model/line.rs`, which hold the line
  lists and the hiding registers a peer writes; every file of `logic/` but the ranges scope 7
  cites; `formula/compile.rs`, `shift.rs`, `render.rs` and the date, lookup, statistics and
  finance functions; all of `message/`, `render/`, `ui/` and `chrome/`. So the paste of HTML and
  text, conditional formats, validation, names, charts, comments and the spreadsheet and PDF
  exports carry no verdict.
- **Murmure:** `ui/view.rs`, `list.rs`, `sidebar.rs`, `composer.rs`, `commands.rs`,
  `markers.rs`, `select.rs`, `emoji.rs`, `mention_list.rs`, read by search for sinks and panics
  alone; `ui/paint.rs` and `chrome/mod.rs` outside the cited ranges, so the components that
  render names and search results; `logic/members.rs`, `error.rs`, `session.rs`,
  `message/mod.rs`; `logic/runtime/segments.rs` past line 345, `threads.rs` before line 205,
  `direct.rs`, `erasing.rs`; the unread ranges of `logic/channel.rs` and `channel/amending.rs`.
- **Bus and threads:** the bodies of `ui.rs`, `logic.rs`, `event.rs` and `command.rs` of
  `ambre-bus`, and its other files; `locale.rs`, `settings.rs` and `cover.rs` of
  `ambre-client-core`; every file of `ambre-chrome` but `passphrase.rs` and one range of
  `dialog.rs`; the bodies of `ambre-commands`. In `ambre-logic`: `fixtures.rs`, `bin/`, the
  test modules, and the handlers of the commands the gate lets through.
- **`ambre-sync` and the relay,** beyond the cited lines: how a signer resolves to a user, the
  verification of a link receipt, the report of a mismatch, the role the relay grants on `meta`.
- **`ambre-crdt`:** the test modules, and `history/rich.rs` outside the cited ranges.
- **The clipboard:** `ambre-prose-form/src/clip.rs`, the HTML reader and writer of the converter
  module, `ambre-prose/src/logic/clipboard/html_paste.rs` and `table_paste.rs`, the paste of the
  Murmure composer, and the clipboard specs of the three applications.
- **Storage:** `ambre-logic/src/residency.rs`, `settings.rs`, and the rest of `persistence.rs`,
  `settings_flow.rs` and `store_ledger.rs`; `ambre-app/src/kept.rs`, `vault.rs`, `dev_login.rs`;
  the cache headers of the relay; `ambre-spec-key-verification.md`.
- **Third-party sources:** every file of `loro-internal` but the cited ranges, its binary
  import included; `kurbo` but two ranges; `wgpu`, `swash`, `parley` and `lyon` whole.
- **Out of scope by the brief:** `ambre-call`, the call media of `ambre-murmure` and
  `ambre-canvas`, and `ambre-sfu`.
