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
| medium | 1 | W408 |
| low | 0 | |
| info | 0 | |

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

## Not read

This list is the scope of the pass, less the sections above. Each item carries no verdict.

- **Applications:** all of `ambre-trame`, `ambre-toile`, `ambre-prose`, `ambre-canvas` and
  `ambre-draw`.
- **Murmure:** every file but `logic/delta.rs` and the cited range of `logic/channel.rs`. That
  leaves the runtime, threading, closing, finalizing, confirming, mentions, search, watchers, the
  UI, the fold check and the confirmation of unproven threads (`MURMURE-737` to `MURMURE-741`).
- **Bus and threads:** `ambre-bus`, `ambre-chrome`, `ambre-commands`, `ambre-client-core`, and
  `ambre-logic` with its role gate.
- **`ambre-crdt`:** `history.rs` and its submodules, `session.rs`.
- **The clipboard**, and what stays on disk or in browser storage after a sign-out.
- **Loro:** every file of `loro-internal` but the cited range. The binary import was not read.
- **Out of scope by the brief:** `ambre-call`, the call media of `ambre-murmure` and
  `ambre-canvas`, and `ambre-sfu`.
