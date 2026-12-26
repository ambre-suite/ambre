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

**To prove first, before any contract row:** the difference writer of Prose over a block already swept, the undo
of a restore, and the memory of two large documents in the browser.
