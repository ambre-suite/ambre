# AMBRE -- SECURITY AUDIT: THE WORKSPACE PRE-AUDIT OF 2026-12-17

This record serves the MVP Story "A security pre-audit of the workspace outside the call path"
(`ambre-roadmap.md`). Five reviewers worked apart, with no shared context, by reading alone. Each
had one area:

1. The zero-knowledge boundary, the key hierarchy and its rotations.
2. The logs of membership and sync.
3. The parsers of foreign files.
4. The routes of the server.
5. How each application reads the state a peer wrote, and the Logic thread that routes it.

The call path is left out: `ambre-call`, the call media of `ambre-murmure` and `ambre-canvas`, and
`ambre-sfu`. Tree read: `claude/loving-albattani-vjbdm3` at `9ff743893`. Nothing was built or run
for the reading. Each finding below carries its fix, or the answer that stands for it, and the
commit that holds it.

Identifiers continue from the earlier passes: `W700` to `W715`.

## Summary

| Area | High | Medium | Low |
| :-- | :-- | :-- | :-- |
| Boundary and keys | 0 | 1 | 3 |
| Membership and sync logs | 2 | 0 | 0 |
| Parsers of foreign files | 0 | 3 | 2 |
| Routes of the server | 0 | 2 | 1 |
| Applications and Logic | 2 | 1 | 0 |
| **Distinct findings** | **3** | **7** | **6** |

Two reviewers reached `W700` apart, so the rows of the table count it twice and the last row once.
No finding breaks the sealed envelope, the wraps or the signature primitives. Three findings show
that an earlier fix closed the path its test drove and left a twin open: `W700` reopens
`W442` and `W454`, `W708` reopens `W302`, and `W709` reopens `W461`.

## Every finding

| Id | Severity | Area | Finding | Status |
| :-- | :-- | :-- | :-- | :-- |
| `W700` | high | logs, applications | The binder trusts a registry entry nobody checked, so a writer's comment reads as another member's after a reopen | fixed, `AUTHOR-043` |
| `W701` | high | logs | Any member freezes every peer's edits with a signed log entry they never post | fixed, `SYNC-378` |
| `W702` | high | applications | The sheet of named styles has no bound, and each run copies its style chain | fixed, `PROSE-162` |
| `W703` | medium | applications | A deletion inside an authored text is not read, so a member cuts another's comment under their name | fixed, `AUTHOR-039` |
| `W704` | medium | keys | A zstd frame that names a large window passes the decompression ceiling | fixed, `SYNC-009` |
| `W705` | medium | server | A channel registers on a `meta` whose rows hold users outside the space | fixed, `SRV-448` |
| `W706` | medium | server | Unasked channel memberships fill the channel cap of a victim | fixed, `SRV-446` |
| `W707` | medium | parsers | An SVG import expands with no bound | fixed, `INTEROP-027` |
| `W708` | medium | parsers | The space marks of ODS and ODP are charged after the text is built | fixed, `TRAME-IO-098`, `TOILE-IO-194` |
| `W709` | medium | parsers | A pasted table grid is minted whole in the module before the cap | fixed, `PROSE-163` |
| `W710` | low | keys | The kept session record leaves freed copies of the recovery words and the refresh token | fixed, `ZK-011` |
| `W711` | low | keys | The client never checks that the settings document the relay names is the user's alone | fixed, `SETTINGS-067` |
| `W712` | low | keys | The relay stores the kind of a document, and the boundary table does not list it | answered -- the relay needs the kind for its checks, and the boundary table lists it, `ZK-068` |
| `W713` | low | parsers | Toile and Trame imports take no byte cap, and the ZIP directory is read whole first | fixed, `INTEROP-028`, `INTEROP-029` |
| `W714` | low | parsers | A Word and an OpenDocument export write any link scheme a peer stored | fixed, `PROSE-IO-148` |
| `W715` | low | server | Two creation routes tell whether a document identifier exists | answered -- by design. The client mints the identifier, since the signed creation entry of the log names it before the relay sees it, and a free identifier is created: no answer to a taken one can match that success. The caller must already hold the random identifier, and a foreign one reads not-found, as `SRV-005` asks |

## The findings

### W700 -- high -- The binder trusts a registry entry nobody checked

- **Where:** `crates/ambre-crdt/src/authored.rs`, `Binder::user_of`, its third step;
  `crates/ambre-logic/src/data/remote.rs`, `apply_signed`; `crates/ambre-logic/src/data/lifecycle.rs`,
  `restore_local`. The readers: `ambre-prose/src/logic/document/comment.rs`, `suggest.rs`,
  `ambre-toile/src/logic/state/comments.rs`, `reactions.rs`.
- **Rule:** `AUTHOR-005`, `AUTHOR-020`, `AUTHOR-039`. Reopens `W442` and `W454`.
- **Facts:** a writer sends a delta under their own PeerID that writes the registry entry of that
  PeerID naming another member, then a comment, a reply, a suggestion or a reaction naming that
  member. No check of Prose, Trame or Toile reads what a delta writes into the registry; Murmure
  does (`entry_allowed`). A peer online then resolves the PeerID through the signers it admitted,
  and shows the item as nobody's. `Signers` lives in memory alone. A client that opens from its
  local copy or from a snapshot holds none, and the third step returns the user the entry names,
  with no check of its signature. `ambre-crdt/src/authored_tests.rs` asserts that reading.
- **Impact:** any writer posts comments, replies, suggestions and reactions that every member sees
  as another member's after a reload. The verdict also differs between two clients.
- **Fix:** a registry entry alone resolves nobody. Once a document is ready, Logic sends the
  entries no signer answers for, and the Sync worker returns those that `entry_resolves` accepts
  under a key the walked directory binds to the user named. Logic admits them as signers and draws
  its comments, suggestions and reactions again (`AUTHOR-043`). A document opened offline shows the
  items of a folded PeerID under no name until it reaches the relay.

### W701 -- high -- Any member freezes every peer's edits with an entry they never post

- **Where:** `crates/ambre-sync/src/withheld.rs`, `note_signed_head`, `holds_edits`, `served`;
  `crates/ambre-sync/src/membership_log/walk.rs`, `proves`, `allowed`.
- **Rule:** `SYNC-219`, `SYNC-220`.
- **Facts:** a head counts when the entry it names extends the log the client holds and the log
  allows it. A member may sign their own departure, and an editor an invite. A member, a reader
  included, signs such an entry over the current head and never posts it, then sends that head in
  a presence sample. Every peer lists the members again. The relay's log never passes through the
  head, so the check stays withheld and every later edit waits unsealed. The next sample arms it
  again.
- **Impact:** one member stops every other client from sending edits on a document, and the relay
  is blamed.
- **Fix:** edits wait only for a proved revoke whose author is not its member, the entry a hold
  protects against. Any other proved entry asks for the log and warns, and holds nothing. A head
  that guards nothing never replaces a check that guards a revoke, so it lifts no hold, and a
  revoke asks past a check that guards nothing (`SYNC-378`, `SYNC-220` restated). The walk of
  the log is unchanged.

### W702 -- high -- The sheet of named styles has no bound

- **Where:** `crates/ambre-prose/src/logic/document/sheet.rs`, `read_sheet`, `read_marks`,
  `marks_of`; `crates/ambre-prose/src/logic/layout/marked.rs`.
- **Rule:** none stated a bound. `PROSE-FEAT-365` bounds the length of a chain alone.
- **Facts:** a peer writes styles chained by `based_on`, each with a run map of many keys or of
  long values, then sets the `cs` mark on many short runs. Each run of a layout copies every key
  and value of its chain, and the open lays the document out whole.
- **Impact:** any editor makes a Prose document unopenable for every member, for good.
- **Fix:** the sheet reads the first 1 024 ids alone, and a style keeps only the formatting keys
  whose value its grammar accepts within 256 bytes (`PROSE-162`, a row of `ambre-spec-budgets.md`
  section 6).

### W703 -- medium -- A deletion inside an authored text is not read

- **Where:** `crates/ambre-crdt/src/authored.rs`, `written_by`, the text arm.
- **Rule:** `AUTHOR-039`.
- **Facts:** the binder reads the writer of each character that remains in an authored text. A
  member deletes characters of another member's comment body. Every character that remains is the
  author's, so the comment keeps the author's name.
- **Impact:** any editor changes the meaning of another member's comment, "Do not sign this" to
  "Do sign this", while it stays under that member's name. Characters can be removed, never
  added.
- **Fix:** an authored text binds to nobody once another peer wrote any operation inside it. The
  binder keeps, per container, the PeerIDs of every operation the log holds in it, and reads only
  the operations written since its last read. Test:
  `ambre_crdt::authored::tests::a_message_another_user_cut_binds_to_nobody`, added to
  `AUTHOR-039`.

### W704 -- medium -- A zstd frame that names a large window passes the ceiling

- **Where:** `crates/ambre-sync/src/pipeline/seal.rs`, `decompress_zstd_bounded`.
- **Rule:** `SYNC-009`.
- **Facts:** the decoder kept the default window limit of 128 MiB, and a frame names its own
  window. The decoder holds the window before `collect` hands a byte out, so the ceiling compared
  an empty output while the decoder filled 128 MiB. Run-length blocks reach that from about 4 KB.
- **Impact:** a member who holds the key, a viewer through a presence sample included, makes every
  client of the document allocate 128 MiB or more per frame.
- **Fix:** the decoder takes the ceiling as its window limit, so such a frame is refused at its
  header. Test: `ambre_sync::pipeline::tests::a_window_past_the_ceiling_is_refused_at_the_header`.

### W705 -- medium -- A channel registers on a `meta` whose rows hold users outside the space

- **Where:** `crates/ambre-server/src/routes/channels/handlers.rs`, `create_channel`;
  `crates/ambre-server/src/db/channels.rs`, `register_channel`.
- **Rule:** `SRV-225`.
- **Facts:** an editor of a space creates a `meta`, invites an outsider to it while it is no
  channel yet, then registers it as a channel of the space. The registration reads the rows of the
  `meta` to charge the cap, and never compares them with the rows of the space. The space
  identifier is never checked against the spaces either.
- **Impact:** an outsider reads a channel the space believes its own, after the insider leaves.
  A space owner cannot remove them.
- **Fix:** the registration refuses a `meta` with a row whose user holds no row on the space, and
  a space that is no space (`SRV-448`).

### W706 -- medium -- Unasked channel memberships fill a victim's cap

- **Where:** `crates/ambre-server/src/routes/share.rs`, `invite_to_document`;
  `crates/ambre-server/src/db/consent.rs`, `ensure_channel_room`.
- **Rule:** `SRV-442`. The consent of `W641` covers direct messages alone.
- **Facts:** an invite into a plain document lands at once. The inviter makes it a space, creates
  some 2 000 private channels in it and invites the victim to each. Every later add of the victim
  is then refused, the victim's own direct messages included.
- **Impact:** any signed-in user who knows an address shuts its owner out of Murmure.
- **Fix:** see the status.

### W707 -- medium -- An SVG import expands with no bound

- **Where:** `crates/ambre-convert/src/engine/svg.rs`; `crates/ambre-toile/src/logic/state/file_jobs.rs`.
- **Rule:** `TOILE-IO-092` claims bounds the SVG path does not hold.
- **Facts:** the parser admits a DTD, and entity references at depth zero have no limit. A `use`
  fans out with no node bound. Each embedded picture is decoded alone, with no budget for the file.
- **Impact:** a small file exhausts the memory of the images module, whose thread is never ended.
- **Fix:** see the status. The reader parses once, with a node limit. Before that, it bounds what the
  entities could expand to. It counts the nodes each `<use>` and each marker would copy, and charges
  every picture to one budget per file.

### W708 -- medium -- The space marks of ODS and ODP are charged late

- **Where:** `crates/ambre-xlsx/src/ods/read/content.rs`, `push_kept`;
  `crates/ambre-pptx/src/read/odp/text.rs`, `runs`; `odp/state.rs`, the notes.
- **Rule:** `TRAME-IO-098`, `TOILE-IO-194`. Reopens `W302`, which `ambre-odt` holds.
- **Facts:** each `text:s` of 1 024 spaces writes 1 024 bytes into the cell or the paragraph, and
  the text is charged once it is whole. The notes of a slide are never charged.
- **Impact:** one cell or one paragraph asks for about a gigabyte.
- **Fix:** each space mark is held to the room the text bound leaves before it is written: in an
  ODS cell, whatever the cell keeps of its text, and in each ODP paragraph, a shape's or the
  notes'. The notes of a slide now count against the bound. Tests:
  `ambre_xlsx::hostile::space_marks_past_the_text_bound_are_refused_as_they_are_written`,
  `ambre_pptx::read::odp::tests::space_marks_past_the_text_bound_are_refused_in_notes_and_shapes`.

### W709 -- medium -- A pasted table grid is minted whole before the cap

- **Where:** `crates/ambre-convert/src/engine/prose/html_read/table.rs`, `layout`, `items`;
  `crates/ambre-app/src/host/pipe.rs`.
- **Rule:** `PROSE-157`. Reopens `W461`.
- **Facts:** one cell with a span of 64, then many empty rows. Each row makes 64 cells in the
  module, which are encoded, decoded on the Logic thread, and only then refused.
- **Impact:** a copy from any page makes a paste exhaust the memory of the module and of Logic.
- **Fix:** the reader counts the slots of the grid as it lays them out, and refuses a grid past
  the paste cell bound before it fills it. Such a table reads as its blocks, as one wider than 64
  columns does (`PROSE-163`). The bound now lives in `ambre-prose-form`, shared by the reader and
  the paste.

### W710 -- low -- The kept session record leaves freed copies of its secrets

- **Where:** `crates/ambre-sync/src/kept/session.rs`, `encode`.
- **Rule:** `ZK-011`, `ZK-019`.
- **Facts:** the record is serialised into a vector that grows by doubling, and each buffer it
  outgrows is freed unwiped with a prefix of the recovery words and the refresh token.
- **Fix:** see the status.

### W711 -- low -- The settings document the relay names is not checked

- **Where:** `crates/ambre-sync/src/settings.rs`.
- **Rule:** `SETTINGS-001`.
- **Facts:** a new device takes the settings document the relay names. A document the user created
  with another member passes the key check, and its sealed kind can read as empty.
- **Impact:** with a writer of such a document, the relay reads and sets the user's preferences:
  theme, language, locale, panel state.
- **Fix:** see the status. The open of a settings document now requires a log that binds its user
  and no one else. A relay that cuts the log down to the creation and its seal also drops the other
  writer, whose deltas then fail their signature check.

### W712 -- low -- The kind of a document is outside the boundary table

- **Where:** `crates/ambre-sync/src/http/rows.rs`, `CreateDocumentRequest`; the `documents` table.
- **Rule:** `ZK-007` and the table of `ambre-spec-zero-knowledge.md` section 2 name no kind.
- **Fix:** see the status. The kind stays in the clear, and the boundary table now lists it. The
  relay reads it for retention, for the one settings document of an account, and for the spaces
  and channels of Murmure. Sealed, each of those checks would trust the client that sets it.

### W713 -- low -- Toile and Trame imports take no byte cap

- **Where:** `crates/ambre-trame/src/logic/interop.rs`; `crates/ambre-toile/src/logic/state/file_jobs.rs`;
  `crates/ambre-opc/src/package/archive.rs`.
- **Facts:** Prose caps the bytes of a file at its entry; Trame caps CSV alone, and Toile nothing.
  The ZIP reader decodes every central entry before the part count is checked.
- **Fix:** see the status.

### W714 -- low -- A Word and an OpenDocument export write any link scheme

- **Where:** `crates/ambre-prose/src/logic/interop/apply/walk.rs`, the `a` mark.
- **Facts:** the HTML and Markdown writers keep an openable link alone. The Word and OpenDocument
  writers write any scheme a peer stored, `file:` and `javascript:` included.
- **Fix:** see the status.

### W715 -- low -- Two creation routes tell whether a document exists

- **Where:** `crates/ambre-server/src/db/settings.rs`, `claim_settings_document`;
  `crates/ambre-server/src/routes/documents.rs`, `create_document`.
- **Rule:** `SRV-005`.
- **Facts:** a claim of a taken identifier answers a conflict, and a creation answers not found
  for a foreign identifier and success for a free one.
- **Impact:** a signed-in user learns whether an identifier they hold still exists. Identifiers
  are random, so nothing is enumerated.
- **Fix:** see the status.

## The post-quantum crates

`x-wing` 0.1.1 and `ml-dsa` 0.1.3 are young and have no published audit. Lane C read how
`ambre-crypto` calls them (`keys/post_quantum.rs`, `kem_wrap.rs`), outside the call path. No finding
came of it; the version risk stands in writing here.

- **Secret keys wipe.** Both crates build with `zeroize`, which reaches `ml-kem` and `x25519-dalek`.
  `x_wing::DecapsulationKey` wipes its seed on drop, and `ml_dsa::SigningKey` and its expanded key
  are `ZeroizeOnDrop`. The wrappers `XWingKey` and `MlDsaKey` implement no `Clone`, print no byte,
  and hand the derived seed by reference, so no copy of it outlives the key. The shared secret of an
  encapsulation and of a decapsulation is copied into a `Secret` and wiped. X-Wing expands its
  seed again at each decapsulation; those halves live on the stack of the call alone.
- **The API is called as its draft and FIPS 204 state.** Encapsulation takes 64 fresh bytes of the
  platform source, wiped after use. Decapsulation rejects nothing, and the AEAD of the wrap refuses
  a secret of another key. ML-DSA-65 signs deterministically in the empty context, and verifies
  in that context alone; a key or a signature of the wrong length is refused before it decodes.
- **Constant time.** Neither crate branches on a secret in its source: `ml-dsa` 0.1.3 carries the
  constant-time division in `decompose` (`algebra.rs`), and the X25519 half runs on
  `curve25519-dalek`. A WebAssembly engine promises no timing of its own, as for every primitive
  of the module.
- **Version risk.** Both crates sit at 0.1, so `cargo update` may take a patch release, and
  `x-wing` follows a CFRG draft whose combiner can still move. The frozen test of `ZK-065` holds
  the public keys a seed derives, so a change to key generation fails it. Nothing holds the
  encapsulation, the decapsulation or a signature to a known answer: a release that changed the
  combiner would leave every wrap of version 2 unreadable, and no test would fail. Done since:
  both crates are pinned to the exact version, and a known-answer test opens a stored X-Wing
  ciphertext and verifies a stored ML-DSA-65 signature (`ZK-069`). The `ml-kem` that `x-wing`
  pulls stays a range; the known answers catch a release of it that moves the scheme.
- **Conformance.** Official vectors sit beside the known answers (`ZK-070`). `x-wing` 0.1.1 answers
  the first vector of the draft repository at `984c2f7a9`, a draft dated 2026-09-23, so the crate
  matches that revision. `ml-dsa` 0.1.3 answers an ML-DSA-65 key generation vector and three
  signature verification vectors of the NIST ACVP server at `c719d09ba`, one of them refused in
  the empty context Ambre signs under. Their sources and licences are in `fixtures/THIRD_PARTY.md`.

## Notes with no identifier

- The additional data of an update, a snapshot and a sample carries no domain per kind (`P59`,
  still open). No exploit was found.
- The list of self-wiping key types of `ZK-019` names neither the X-Wing nor the ML-DSA key. Both
  crates build with their `zeroize` feature.
- The wrap of version 1 is still public, and only tests call it.
- The relay can make a writer rotate a key at will, with `KeyRefused` and an owed rotation. It
  costs rotations alone.
- A member the space removes from a public channel keeps their key among the signers of its
  `meta`. Murmure refuses their deltas for want of a directory user.
- The finalize lease locks the retired segments of the channel the path names before it checks
  that the segment belongs to it. The lock completes only what a rotation owed.
- An access token cannot be revoked within its 15 minutes, and no route signs every session out.
- The depth of 256 the Word, OpenDocument and PowerPoint readers recurse to was not measured
  against the stack of the module.
- A root named empty, or holding `/` or `\0`, after the fuzz failure of `peer_state` (checked
  2026-12-17). Loro 1.13.6, which the workspace ships, writes and imports such a root without a
  panic, and so does a snapshot under Loro 1.16. A delta under Loro 1.16 panics at `loro-common`
  `lib.rs:1001` during the import, in the receiver. The decoder refuses nothing first, so one
  delta from any member would end the Logic thread of every reader. Today `AUTHOR-046` holds:
  three such deltas, signed, reach the import and end nothing. Its test fails the day the
  workspace takes a Loro that panics there, so that upgrade needs a refusal before the import.
  Trame also escaped its sheet roots (`TRAME-343`), which a peer names through a sheet id.

## Checked and found sound

Each reviewer listed what it read and found correct. In brief: the AEAD, the envelope and its
order of checks, the derivations, the sealed seed and Argon2id, the wrap of version 2, the
acceptance and install of a key, rotations and key links; the walk of the log, its bindings,
writers, confirmers and the role it names; the ZIP and package bounds, the XML readers, the ODT
budgets, picture limits, board imports and link filters on import; authentication on every route,
membership gates, role clamps, the entry checks of the relay, SQL binds, errors and CORS; the
fixes of `W435`, `W436`, `W441`, `W452`, `W466` and of the Murmure message identifier.

## Not covered

- The Trame formula engine past `W435` and `W436`, Toile connectors and autolayout, Murmure
  threads, reactions and mentions past the identifier check.
- `census.rs`, `erasure.rs`, `catalogue.rs`, `fold.rs` and `kept/` line by line; `light.rs` past
  `W612`; `snapshot_trust.rs` and `space_rotation.rs`.
- The internals of the WebSocket message handler, the Redis scripts, the flusher, compaction,
  retention and the OIDC flow.
- The styles and numbers of XLSX and ODS, the shapes of PPTX, the internals of `html5ever`,
  `pulldown-cmark` and the picture decoders, and how a module instance behaves at its memory limit.
