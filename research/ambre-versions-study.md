# Named versions of Prose, Trame and Toile: the design

**Date:** 2026-12-26. **Status:** a proposal for the owner. No code and no spec follows it yet.
**Mockup:** `mockups/document-versions.html`, with the eight questions for the owner.

## 1. The choice: a marker, not a stored copy

A version is a marker in the document: the Loro frontier it stood at, a name, a time and a kind (named,
automatic, before a restore). It holds no content.

The roadmap row and `ambre-spec-prose-schema.md` section 3 say the reverse: a snapshot sealed beside the
document. This page advises against it. The snapshot of a document already carries each operation since its
birth (`ambre-spec-duplicate.md` section 3), so a stored copy would hold the same content twice.

A scratch program on loro 1.13.6 measured both, in a native release build. Its document has 3 000 paragraphs
of 500 letters, then 60 000 small edits: 1.5 MB of text, 4.3 MB of full snapshot.

| | A marker | A stored snapshot |
|---|---|---|
| Size of one version | 62 bytes, its name included | 2.1 MB, even without history |
| Opening the oldest version | 0.40 s, by a checkout on a second copy | not measured |
| What the relay learns | nothing: it travels in a sealed delta | that a version exists, when, and its size |
| A key rotation | nothing to do | each old object needs its old key, through the key chain |
| Offline | works | needs the object on the device |

**What the marker costs.** It lives as long as the history does. A shallow snapshot would break every version
older than its start: the program confirms that Loro refuses that checkout. So these three applications must
never cut their history without a rule on versions. Murmure does cut it, and stays out of this feature.

## 2. The questions asked

* **Trimmed or compacted log.** Nothing is lost. The relay drops deltas that a confirmed snapshot covers, and
  that snapshot is full. A version whose frontier the document does not hold reads as unavailable.
* **Who may.** Owner and editors save, rename, restore and delete. A viewer reads and copies. The relay refuses
  the deltas of a viewer, which holds the write side. It cannot tell a deletion of a marker from any other
  edit, so "the owner alone deletes" would bind honest clients only.
* **Automatic versions.** Yes. The first local edit after an hour with no marker first marks the state before
  it. Two editors may mark at once: the list shows one entry per frontier. One marker an hour, day and night,
  is about 540 KB a year; a working day of eight hours gives about 130 KB.
* **The relay learns no name.** The name, the time and the frontier are document content. An automatic marker
  leaves in the delta of the edit that caused it. A named one is a small delta among the others.
* **Storage.** The markers and the restore count as any delta, on the account of the owner. The restore of the
  program's document, 30 000 edits back, is one change of 235 KB. It must be cut at the delta goal, as a copy is.
* **A removed member.** They keep what their device already held, old versions included. They read no version
  made after the rotation. A new member reads every old version, since they receive the full history. The
  owner should know that: a version is no place to hide a sentence. A duplicate is, for it carries no history.
* **Deleting a version** removes the marker and erases no content.
* **Pictures.** No rule collects the picture a user removed, so old versions show theirs today. The story
  `A removed picture's blob is collected, to design` must count a version as a holder.
* **Author and time.** The author is the user the session of the write binds to. The time is the clock of that
  device, so it is a claim, as for a comment.
* **Copy of a version.** The existing copy, run on the old state: a new key, no history.

## 3. The restore

A restore is a new edit, never a rewind and never a fork. It writes the difference between now and the version,
in one undo item, after a marker of the state before it.

| Alice does | Bob does | Result |
|---|---|---|
| restores a version | types in a paragraph that both states hold | his words stay in the restored paragraph (measured) |
| restores a version | types in a block the version does not hold | the block goes, and his words with it; "Before the restore" lacks an edit that arrived after it |
| restores a version | restores another one | both devices converge; the mix may equal neither version, and each marker still opens |
| restores a version | edits offline, and comes back | as in the first two rows |

The second row is the real limit of "nobody loses work". The words are in the history, and no marker names
them. The proposal: a client whose edit lands in a block that a restore removed marks its own state too.

Four things forbid the plain `revert_to` of Loro, so each application writes the difference itself:

1. It brings back a deleted tree node under a new identifier (measured). A block that is hidden and not yet
   swept must be shown again instead, so its comments and references hold.
2. It deletes nodes for good, which ends the undo history (`ambre-spec-undo.md` section 3). `TRAME-124` asks
   for a restore that an undo takes back.
3. It would take back the comments, the registry of the sessions and the list of versions itself.
4. It would take back `meta.schema_version`. The old state must pass the migrations first, then be compared.

## 4. Where it runs, and what to build

The old state opens on the converter thread, over one snapshot, as a copy does: 0.4 s natively is far past a
slice of the Logic thread, and wasm is slower. The view then paints it read only. The memory holds two
documents during that time, a cost to measure on a phone before the code.

One shared root `versions` in the three applications, owned by a new foundation document, and one panel in
`ambre-chrome`. Each application adds its difference writer. The root changes the frozen shape of each schema.

Order: the shared root and the list, the read-only view, the restore in Trame, then Toile, then Prose, whose
hidden blocks make it the hardest.

## 5. The three proofs

Three scratch programs answer what section 4 left open. None of their code is in the repository.

**The difference writer of Prose holds.** It ran on the real `ProseState`, over blocks edited, hidden, moved,
added and set in bold. The restored document equals the version, letters, marks, fields and order.

| Case | Result |
|---|---|
| a block hidden, not swept | it shows again under its own identity, and a cursor set in it before still resolves |
| a block already swept | it returns with its content under a new identity. Its old cursors point into an empty body, so a comment on it is lost: a limit of the feature |
| two users restore the same swept block at once | both devices converge, and the block stands twice |
| the size | 1 000 paragraphs, half of them changed: one delta of 7 KB, against 235 KB for the plain `revert_to` on another document |

The double block needs a rule, accepted in review. A block a restore creates carries the identity it replaces, and every reader
keeps one block per such identity. The schema already does so for the paragraph each peer grows in an empty
document. The writer must also map a cross reference or a note that names a swept block. The program did not
cover those two.

**The undo of a restore holds.** One undo gives back the exact state before the restore, and one redo the
version again. The older steps of the stack still undo. Words another user typed after the restore survive the
undo. Words typed in a block the restore had hidden come back with it.

**The memory is the real cost.** Loro ran in Chromium, in a release wasm build with the default allocator. The
figures are the size of the linear memory, which never shrinks.

| Document | Snapshot | Open alone | With an old version open | Time to open the version |
|---|---|---|---|---|
| 600 paragraphs, 12 000 edits | 0.9 MB | 4 MB | 18 MB | 0.15 s |
| 3 000 paragraphs, 60 000 edits | 4.5 MB | 16 MB | 86 MB | 0.48 s |
| 6 000 paragraphs, 240 000 edits | 11.8 MB | 38 MB | 259 MB | 1.9 s |

A checkout expands the whole history, so its cost follows the count of edits and not the text. Closing the
version and opening another adds nothing: the freed memory serves again. But the converter thread shares the
heap of the page (`ARCH-001`). The peak then stays until a reload, for a feature a user opens once a month.

**The ruling (2026-12-26): a module with its own memory**, loaded on the first use and dropped after the
answer. The shared heap with a ceiling is rejected: it would refuse the long documents, which need versions
most. The same program measured such a module. It opens the snapshot, goes to the version and answers its
state alone, without the history.

| Document | Memory of the module, then freed | Its answer | The page before, with the answer open | Time |
|---|---|---|---|---|
| 600 paragraphs, 12 000 edits | 17 MB | 0.4 MB | 4 MB, 5 MB | 0.14 s |
| 3 000 paragraphs, 60 000 edits | 84 MB | 1.9 MB | 16 MB, 22 MB | 0.52 s |
| 6 000 paragraphs, 240 000 edits | 269 MB | 4.4 MB | 38 MB, 49 MB | 2.0 s |

* **Size.** 411 KB in brotli when built for size, 525 KB when built for speed, under the limit of 700 KB. The
  module holds Loro and one function, before any `wasm-opt` pass.
* **What the view reads.** The CRDT never leaves the Logic thread (`PROSE-001`), and the view reads pages, cells
  or items that Logic lays out. So something must hold the old state while the user reads it. A second
  application state over the answer costs the page 6 MB on the second document, and goes with the view. The
  other way puts the whole logic of each application in the module, which would then pass the limit.
* **Offline.** A module fetched once stays in the cache under its hashed name, so it opens offline from then on.
  A first use offline shows "Connect once to open old versions". Keeping it with the offline files would cost
  every user 411 KB for a rare action.
* **The copy of a document stays where it is.** It opens the present state and runs no checkout. On the second
  document an open costs 16 MB, not 70. Moving it would save little.

**Accepted in review (2026-12-26), with three conditions.** The second state is read-only by construction: a
type with no path to a command that writes, no sync and no undo. It is dropped when the view closes, and a test
holds that. The module takes its own ceiling in `scripts/wasm_size.py` and a row in the budget spec.

The peak of the module still exists while it runs. A phone that refuses 269 MB must read a clear message, and
the document must stay open.

Not measured: a real phone, and the layout of the old state in the view.

## 6. Two additions of the review

* **The history is never cut** becomes a contract row for the three applications. A test refuses a shallow
  snapshot in their export and in their import, and a gate finds the call in their code.
* **The Share dialog says that a new member can read the older versions**, and offers to share a copy without
  history. The duplicate exists already. The owner rules on the words.
