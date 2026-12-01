# AMBRE -- SECURITY AUDIT: THE CONSOLIDATED REPORT OF THE WORKSPACE PRE-AUDIT OF 2026-11-30

> Consolidates [`security-preaudit-workspace-2026-11-30-apps.md`](security-preaudit-workspace-2026-11-30-apps.md)
> (`W408` to `W460`) and [`security-preaudit-workspace-2026-11-30-relay.md`](security-preaudit-workspace-2026-11-30-relay.md)
> (`W600` to `W643`, two rounds), and the third pass on the input surfaces,
> [`security-preaudit-workspace-2026-12-01-surfaces.md`](security-preaudit-workspace-2026-12-01-surfaces.md)
> (`W461` to `W481`). Each finding keeps its identifier, its evidence and its path in its addendum.
> This file restates none of them.

This report serves the MVP Story "A security pre-audit of the workspace outside the call path". It
counts the findings of the three addenda, groups them by cause into stories of `ambre-roadmap.md`,
records the decisions of the owner, and lists what no reader covered. It fixes nothing and ticks no
box.

Tree of the first two addenda: `ccr-cd7c4606-wmq4hy` at `1808a33`. Tree of the third: the same
branch at `f95c5cb`. Nothing was built or run: every finding comes from a read of the code.

## Summary

| Addendum | High | Medium | Low | Info |
| :-- | :-- | :-- | :-- | :-- |
| Applications (`W408` to `W460`) | 8 | 14 | 22 | 9 |
| Relay, both rounds (`W600` to `W643`) | 3 | 13 | 28 | 0 |
| Input surfaces (`W461` to `W481`) | 0 | 8 | 9 | 4 |
| **Total** | **11** | **35** | **59** | **13** |

The relay addendum also lists 33 notes with no identifier. They carry no story; each stays in its
addendum. `W602` is high on a cloud host and medium elsewhere, and counts as high here.

No finding breaks the sealed envelope, the wrap or the signature primitives. The high findings fall
in four groups:

- **The relay installs a key.** A rotation fetched while a document is closed runs no check
  (`W600`).
- **One member acts as another.** The author of a comment, a reply, a reaction or a suggestion is a
  text the writer fills (`W442`, `W454`). A catalogue entry takes over the open of any channel
  (`W448`). One signed delta on a `meta` document makes a channel unopenable (`W420`).
- **A peer exhausts the Logic thread.** A formula, a path outline and a mark each size an
  allocation with no bound (`W435`, `W436`, `W441`, `W453`).
- **The self-hosting stack exposes its origin and its host.** The object store answers under the
  origin of the page (`W601`), and the TURN server relays into the private networks of the host
  (`W602`).

The third addendum holds no high finding. Its medium findings add to two causes below: a paste, an
import, an export, a message or a canvas path that a peer sizes (`W461`, `W462`, `W464`, `W466`,
`W467`, `W474`, `W480`), and a display name that passes for another member (`W473`).

## Causes that repeat

The count of this pre-audit is close to that of each earlier pass. Fixed one by one, the findings
come back on the paths each fix left out. Three causes hold most of them, and each is a story of its
own that fixes the cause:

1. **A peer sizes an allocation or a walk.** A formula, a path outline, a mark span, a merged
   region, a removed container and a glyph each let a peer exhaust the Logic or the UI thread. The
   fuzz targets feed decoders alone and catch a panic, not a cost. The story "A document state a
   peer writes is read within budget, held by fuzzing" holds 29 findings, four of them high.
2. **An author is a text the writer fills.** Murmure alone checks an operation against its
   signer. The story "Every application checks each operation against its signer" makes that check
   one layer for every application.
3. **A key path skips the checks of an open.** A rotation fetched while closed, a snapshot seal
   and a retried rotation each install or use a key outside the open (`W600`, `W627`, `W628`), as
   `W200` to `W202` did before. The story "Every path that installs or seals under a key runs the
   checks of an open" makes one entry point and a gate.

Two other causes repeat: a verdict that depends on what one client holds (`W408`, `W421` to
`W424`), and a target a member route trusts (`W603`, `W637`). A fix of this report names every path
of its cause, not the path of its scenario.

## Stories

On 2026-12-01 the owner ruled that a known security finding is fixed in the milestone in
progress, whatever its severity, and that no release ships with one open (`ambre-roadmap.md`
section 1). A finding published in this repository is disclosed. Every story below is therefore
MVP. The stories sit in the section "Foundations: security and zero
knowledge" of `ambre-roadmap.md`. A story closes when each of its findings is fixed or answered in
writing, and each of its high findings is a contract row that reads `verified`.

| Story | Findings | Highest |
| :-- | :-- | :-- |
| A document state a peer writes is read within budget, held by fuzzing | `W409`, `W410`, `W435`, `W436`, `W437`, `W438`, `W440`, `W441`, `W445`, `W446`, `W447`, `W452`, `W453`, `W455`, `W456`, `W457`, `W458`, `W460`, `W461`, `W462`, `W464`, `W466`, `W467`, `W468`, `W470`, `W471`, `W474`, `W476`, `W480` | high |
| Every application checks each operation against its signer | `W411`, `W430`, `W431`, `W442`, `W454` | high |
| Every path that installs or seals under a key runs the checks of an open | `W600`, `W606`, `W613`, `W616`, `W627`, `W628` | high |
| One signed delta on a meta document breaks no channel | `W420` | high |
| A catalogue entry opens only the channel it names | `W448` | high |
| The object store answers under an origin of its own | `W601`, `W481` | high |
| The TURN server and the web server of the stack reach no private address | `W602`, `W611` | high |
| A confirmed snapshot is the blob its confirmer read | `W607`, `W608`, `W632`, `W633` | medium |
| A sign-out leaves nothing that a later user of the device resumes or reads | `W415`, `W416`, `W417`, `W419`, `W451`, `W626` | medium |
| A member route takes only the document it is meant for | `W603`, `W637` | medium |
| A thread name and its erasure hold against a hostile writer and the relay | `W421`, `W449`, `W450`, `W604`, `W605`, `W638` | medium |
| The Murmure checks read what every peer holds | `W408`, `W422`, `W423`, `W424`, `W425`, `W426`, `W427`, `W428`, `W433` | medium |
| The settings marker and the role gate hold against the relay | `W429`, `W432`, `W434`, `W444` | medium |
| An embed consent names the host the browser loads and the account that gave it | `W418`, `W443` | medium |
| A deployment proves the client it serves | `W609`, `W610`, `W619`, `W620` | medium |
| A name in Murmure passes for no other member, mention or message | `W473`, `W475`, `W477`, `W478`, `W479` | medium |
| A secret leaves no unwiped copy | `W459`, `W636` | low |
| A paste and an export carry no payload of another origin | `W412`, `W413`, `W414`, `W439`, `W463`, `W465`, `W469`, `W472` | low |
| The self-hosting stack holds its secrets, its proxies and its link key | `W621`, `W622`, `W623`, `W624`, `W625` | low |
| The Sync worker takes no address, clock or count from the relay unchecked | `W612`, `W629`, `W630`, `W631`, `W634`, `W635` | low |
| A sign-in state holds one provider and one person | `W614`, `W615`, `W617` | low |
| A space, an organization and a direct message keep an owner and a consent | `W639`, `W640`, `W641` | low |
| The relay bounds its hot tail and its closing segments | `W618`, `W642`, `W643` | low |

## Every finding

| Finding | Severity | Addendum | Title | Story |
| :-- | :-- | :-- | :-- | :-- |
| `W420` | high | apps | One signed delta on the `meta` document makes a channel unopenable, or drops every late edit and delete | One signed delta on a meta document breaks no channel |
| `W435` | high | apps | A brace in a quoted sheet name switches off the bound guard of the formula parser | A document state a peer writes is read within budget, held by fuzzing |
| `W436` | high | apps | `REPLACE`, and `SUBSTITUTE` with an instance, build a text with no bound | A document state a peer writes is read within budget, held by fuzzing |
| `W441` | high | apps | A stored path outline is parsed with no bound, and one arc of a few dozen bytes exhausts the Logic thread | A document state a peer writes is read within budget, held by fuzzing |
| `W442` | high | apps | The author of a comment and the owner of a reaction are texts the writer chooses | Every application checks each operation against its signer |
| `W448` | high | apps | A catalogue entry in any open space takes over the open of any channel | A catalogue entry opens only the channel it names |
| `W453` | high | apps | A cross-reference mark is copied once per character it covers, label included | A document state a peer writes is read within budget, held by fuzzing |
| `W454` | high | apps | The author of a comment reply and of a suggestion is read from fields the writer fills | Every application checks each operation against its signer |
| `W600` | high | relay | A rotation fetched while a document is closed runs no check, and its key lands once the document opens | Every path that installs or seals under a key runs the checks of an open |
| `W601` | high | relay | The install serves the object store under the origin of the page, with none of the page headers | The object store answers under an origin of its own |
| `W602` | high | relay | The TURN server of the compose stack relays to any address that is not loopback | The TURN server and the web server of the stack reach no private address |
| `W408` | medium | apps | The check of a message identifier reads the receiver's copy, so the relay and one writer make every peer refuse a member's message | The Murmure checks read what every peer holds |
| `W409` | medium | apps | The mirror of the undo history copies by recursion each container a peer removes | A document state a peer writes is read within budget, held by fuzzing |
| `W421` | medium | apps | Any member names any document as the thread of any message, for good | A thread name and its erasure hold against a hostile writer and the relay |
| `W422` | medium | apps | The snapshot check compares deep values, so marks and container identities pass unseen | The Murmure checks read what every peer holds |
| `W423` | medium | apps | A snapshot whose header names a fold the confirmer does not hold is never a mismatch | The Murmure checks read what every peer holds |
| `W424` | medium | apps | One refused or pending delta makes honest clients report every honest snapshot of a segment | The Murmure checks read what every peer holds |
| `W429` | medium | apps | A document the relay names as the settings document takes the settings marker and every setting | The settings marker and the role gate hold against the relay |
| `W430` | medium | apps | A writer lifts the PeerID claim of `AUTHOR-032` with one write to the registry key | Every application checks each operation against its signer |
| `W437` | medium | apps | The settle walk holds a quadratic stack of frames on formulas that each sum the cells below | A document state a peer writes is read within budget, held by fuzzing |
| `W438` | medium | apps | A reseed costs the cells fed times the range dependencies registered | A document state a peer writes is read within budget, held by fuzzing |
| `W443` | medium | apps | The consent to an embed is keyed on a host the browser does not load | An embed consent names the host the browser loads and the account that gave it |
| `W449` | medium | apps | A "not found" of the relay makes a member sign that amendments were folded | A thread name and its erasure hold against a hostile writer and the relay |
| `W452` | medium | apps | A merged region over a ragged table lists rows times columns | A document state a peer writes is read within budget, held by fuzzing |
| `W458` | medium | apps | A glyph wider than the atlas takes a place past its edge, and the upload panics the UI thread | A document state a peer writes is read within budget, held by fuzzing |
| `W461` | medium | surfaces | A pasted HTML table of empty rows mints 64 cells for each four bytes | A document state a peer writes is read within budget, held by fuzzing |
| `W462` | medium | surfaces | The export walk of Prose recurses once per nested list item or cell | A document state a peer writes is read within budget, held by fuzzing |
| `W464` | medium | surfaces | One far cell sizes the dense grid of a CSV export and the pages of a PDF export | A document state a peer writes is read within budget, held by fuzzing |
| `W466` | medium | surfaces | An imported file adds any count of connectors | A document state a peer writes is read within budget, held by fuzzing |
| `W467` | medium | surfaces | An import rebuilds every group once per group and once per frame | A document state a peer writes is read within budget, held by fuzzing |
| `W473` | medium | surfaces | A display name takes any character, and passes for another member or for a message | A name in Murmure passes for no other member, mention or message |
| `W474` | medium | surfaces | One message with many picture attachments makes each viewer fetch and decode them all | A document state a peer writes is read within budget, held by fuzzing |
| `W480` | medium | surfaces | The canvas tessellates a path of any size or value, and grows its GPU buffers with no cap | A document state a peer writes is read within budget, held by fuzzing |
| `W603` | medium | relay | An owner deletes one document of a channel, and every later removal of that channel fails | A member route takes only the document it is meant for |
| `W604` | medium | relay | The relay keeps the first erasure of a thread name and drops a later one in silence | A thread name and its erasure hold against a hostile writer and the relay |
| `W605` | medium | relay | A writer names threads faster than an owner can erase them, and its revoke never completes | A thread name and its erasure hold against a hostile writer and the relay |
| `W606` | medium | relay | A revoke whose target row the relay omits signs no entry, rotates, and reports the removal done | Every path that installs or seals under a key runs the checks of an open |
| `W607` | medium | relay | The guard on snapshot confirmers reads one direction of the binding | A confirmed snapshot is the blob its confirmer read |
| `W608` | medium | relay | Two upload links for one snapshot identifier reopen the swap of a confirmed snapshot | A confirmed snapshot is the blob its confirmer read |
| `W609` | medium | relay | The audit of a deployment never reads the bytes a browser runs | A deployment proves the client it serves |
| `W610` | medium | relay | No gate compares the client inside the released web image with the published manifest | A deployment proves the client it serves |
| `W611` | medium | relay | The compose web server keeps its admin interface on the loopback of the host | The TURN server and the web server of the stack reach no private address |
| `W626` | medium | relay | A renewal in flight at a sign-out writes the kept session back, seed included | A sign-out leaves nothing that a later user of the device resumes or reads |
| `W627` | medium | relay | A snapshot is sealed under the current key while the edits it folds are held back from that key | Every path that installs or seals under a key runs the checks of an open |
| `W628` | medium | relay | A rotation that is tried again wraps the same new key for each member set it read | Every path that installs or seals under a key runs the checks of an open |
| `W637` | medium | relay | Any member leaves one grouped document, and that document refuses every delta for good | A member route takes only the document it is meant for |
| `W410` | low | apps | Two walks of the mirror are quadratic on a diff a peer writes | A document state a peer writes is read within budget, held by fuzzing |
| `W411` | low | apps | The undo of a creation removes what peers wrote inside, and its redo writes it back under the undoer | Every application checks each operation against its signer |
| `W412` | low | apps | Bytes of the private clipboard type from any page are pasted as a payload of Ambre | A paste and an export carry no payload of another origin |
| `W415` | low | apps | The pins of key verification are stored in the clear, and the pin of a contact belongs to no account | A sign-out leaves nothing that a later user of the device resumes or reads |
| `W416` | low | apps | After a sign-out the profile still names the account, its documents and its contacts | A sign-out leaves nothing that a later user of the device resumes or reads |
| `W417` | low | apps | A second account that opens a shared document deletes the local copy of the first | A sign-out leaves nothing that a later user of the device resumes or reads |
| `W418` | low | apps | The consent to a web embed outlives the account that gave it | An embed consent names the host the browser loads and the account that gave it |
| `W419` | low | apps | The erase of the kept session is queued, and a sign-out reaches one tab alone | A sign-out leaves nothing that a later user of the device resumes or reads |
| `W425` | low | apps | The author check is quadratic in the operations of one delta | The Murmure checks read what every peer holds |
| `W426` | low | apps | A reaction key is validated neither at the check nor at the read | The Murmure checks read what every peer holds |
| `W427` | low | apps | A message is accepted at any place of the list, with any time | The Murmure checks read what every peer holds |
| `W431` | low | apps | The claim verdict is read before a queued replay lands | Every application checks each operation against its signer |
| `W432` | low | apps | The role gate opens by default, reads a role the relay states, and never refreshes | The settings marker and the role gate hold against the relay |
| `W433` | low | apps | The snapshot check runs whole on the Logic thread | The Murmure checks read what every peer holds |
| `W439` | low | apps | The CSV export writes the text of a peer that a desktop spreadsheet reads as a formula | A paste and an export carry no payload of another origin |
| `W444` | low | apps | Any editor rewrites the schema version register, and each local restore is then refused | The settings marker and the role gate hold against the relay |
| `W445` | low | apps | Stroke samples and style lengths of a peer are read with no bound | A document state a peer writes is read within budget, held by fuzzing |
| `W446` | low | apps | Two costs per frame that a peer sizes | A document state a peer writes is read within budget, held by fuzzing |
| `W450` | low | apps | An answer of the relay makes each space admin sign the removal of catalogue entries | A thread name and its erasure hold against a hostile writer and the relay |
| `W455` | low | apps | Each read of a block walks its whole chain of parents | A document state a peer writes is read within budget, held by fuzzing |
| `W456` | low | apps | Four walks are quadratic on counts a peer chooses | A document state a peer writes is read within budget, held by fuzzing |
| `W459` | low | apps | The passphrase prompt of a sealed file keeps the passphrase in plain signals | A secret leaves no unwiped copy |
| `W465` | low | surfaces | The XLSX export writes any Excel formula that a peer stores behind the verbatim marker | A paste and an export carry no payload of another origin |
| `W468` | low | surfaces | The pictures of one import share no decode budget, on the Logic thread | A document state a peer writes is read within budget, held by fuzzing |
| `W469` | low | surfaces | An export embeds the stored thumbnail bytes that the board never showed | A paste and an export carry no payload of another origin |
| `W470` | low | surfaces | The deck import takes a rotation that is not finite | A document state a peer writes is read within budget, held by fuzzing |
| `W471` | low | surfaces | The media cache evicts no entry that is still loading | A document state a peer writes is read within budget, held by fuzzing |
| `W475` | low | surfaces | The text of a link can name another address than its target | A name in Murmure passes for no other member, mention or message |
| `W476` | low | surfaces | The mention lookup of a row is quadratic, on each paint | A document state a peer writes is read within budget, held by fuzzing |
| `W477` | low | surfaces | A member named `channel` reads as the `@channel` mention | A name in Murmure passes for no other member, mention or message |
| `W478` | low | surfaces | The name of a member comes from the first space that lists the member | A name in Murmure passes for no other member, mention or message |
| `W612` | low | relay | A light subscription takes its writers and its key from the relay | The Sync worker takes no address, clock or count from the relay unchecked |
| `W613` | low | relay | A departure signs after the log the relay serves | Every path that installs or seals under a key runs the checks of an open |
| `W614` | low | relay | A sign-in state names no provider, and its take is two commands | A sign-in state holds one provider and one person |
| `W615` | low | relay | A provider that sends no address signs in one person only | A sign-in state holds one provider and one person |
| `W616` | low | relay | A rotation rewrites the inviter of each row, so a reclaim tells the wrong member or none | Every path that installs or seals under a key runs the checks of an open |
| `W617` | low | relay | The rate window of an address holds one IPv6 address | A sign-in state holds one provider and one person |
| `W618` | low | relay | A failed index write repeats the object put | The relay bounds its hot tail and its closing segments |
| `W619` | low | relay | The chart of a release carries no provenance, and the provenance gate reads one way to push | A deployment proves the client it serves |
| `W620` | low | relay | A release runs on any pushed version tag, from any commit | A deployment proves the client it serves |
| `W621` | low | relay | A link key of 64 zeros passes the patch | The self-hosting stack holds its secrets, its proxies and its link key |
| `W622` | low | relay | The compose stack empties the live volume while the web server reads it | The self-hosting stack holds its secrets, its proxies and its link key |
| `W623` | low | relay | The chart names no trusted proxy | The self-hosting stack holds its secrets, its proxies and its link key |
| `W624` | low | relay | Two secrets ride on command lines | The self-hosting stack holds its secrets, its proxies and its link key |
| `W625` | low | relay | The served check trusts any certificate | The self-hosting stack holds its secrets, its proxies and its link key |
| `W629` | low | relay | A presigned link is any address the relay names | The Sync worker takes no address, clock or count from the relay unchecked |
| `W630` | low | relay | Frames the relay pushes start work and state with no bound | The Sync worker takes no address, clock or count from the relay unchecked |
| `W631` | low | relay | Each log line of the worker leaves a mark and a measure that nothing clears | The Sync worker takes no address, clock or count from the relay unchecked |
| `W632` | low | relay | An upload that meets an address already held confirms a blob it never read | A confirmed snapshot is the blob its confirmer read |
| `W633` | low | relay | The relay names the snapshot identifier an author confirms and adopts | A confirmed snapshot is the blob its confirmer read |
| `W634` | low | relay | The relay sets the author clock to any value | The Sync worker takes no address, clock or count from the relay unchecked |
| `W635` | low | relay | The rows of one document share one additional data at rest | The Sync worker takes no address, clock or count from the relay unchecked |
| `W636` | low | relay | The work memory of Argon2id is freed with no wipe | A secret leaves no unwiped copy |
| `W638` | low | relay | A fold commit records the amendments horizon its caller names | A thread name and its erasure hold against a hostile writer and the relay |
| `W639` | low | relay | The last-owner guard of an organization has a write skew | A space, an organization and a direct message keep an owner and a consent |
| `W640` | low | relay | A departure from a space leaves a private channel with members and no owner | A space, an organization and a direct message keep an owner and a consent |
| `W641` | low | relay | A direct message asks no consent, and a departure leaves a second channel for one member set | A space, an organization and a direct message keep an owner and a consent |
| `W642` | low | relay | One writer keeps a closing segment from locking | The relay bounds its hot tail and its closing segments |
| `W643` | low | relay | A move of the inline tail holds a database connection across a store put with no deadline | The relay bounds its hot tail and its closing segments |
| `W413` | info | apps | The ownership token of the clipboard is neither secret nor hard to guess | A paste and an export carry no payload of another origin |
| `W414` | info | apps | Text pasted into a sheet is written as formulas | A paste and an export carry no payload of another origin |
| `W428` | info | apps | A lead on Loro: a planted pending change may roll back the delta of another member | The Murmure checks read what every peer holds |
| `W434` | info | apps | The seal of a local row binds its document, not its kind or its version | The settings marker and the role gate hold against the relay |
| `W440` | info | apps | `REPLACE` adds two counts a peer chooses, unchecked | A document state a peer writes is read within budget, held by fuzzing |
| `W447` | info | apps | A paste takes any count of elements, and a peer text reaches a client log | A document state a peer writes is read within budget, held by fuzzing |
| `W451` | info | apps | The sign-out of the Murmure runtime leaves the pending `meta` asks | A sign-out leaves nothing that a later user of the device resumes or reads |
| `W457` | info | apps | A stored picture size is not held to the display bound, and each reader writes repairs | A document state a peer writes is read within budget, held by fuzzing |
| `W460` | info | apps | A few client log lines print a text a peer wrote | A document state a peer writes is read within budget, held by fuzzing |
| `W463` | info | surfaces | A plaintext `.ambre` file carries the whole history of the document | A paste and an export carry no payload of another origin |
| `W472` | info | surfaces | A JPEG keeps its metadata, the place of the photograph included | A paste and an export carry no payload of another origin |
| `W479` | info | surfaces | A body can fake the marker of an edit | A name in Murmure passes for no other member, mention or message |
| `W481` | info | surfaces | The policy of a worker opens every connection, and `'self'` admits what the object store serves | The object store answers under an origin of its own |

## The self-hosting stack

On 2026-12-01 the owner set the place of the compose stack. It is for tests and demos, not for
production. It keeps one copy of each object (`replication_factor = 1` in `deploy/compose/garage.toml`)
and ships no backup procedure, and that is acceptable for its use once the documentation says so.
The story "The self-hosting stack says it is for tests" makes `deploy/README.md` and `SRV-310`
state it.

The owner will run a public demo on that stack. A public demo needs a byte cap per account and a
document retention, which the relay does not have today. Both are options of the install, off by
default: the stories "An operator caps the bytes each account stores", "An operator sets how long
the instance keeps a document" and "A client shows the limits of its instance". The retention is
applied by the relay through its own delete path, not by a lifecycle rule of the bucket.

The stack being a demo stack does not remove its findings. A demo on a cloud host is exposed like
any other install: `W601`, `W602` and `W611` apply to it, and so do the low findings of the stack.
Step 5 of the relay addendum reports, from one secondary source, that coturn passed an IPv4-mapped
IPv6 address through its loopback refusal until 4.9.0. The stack pins 4.7.0. The story of `W602`
checks this claim and moves the pin if it holds.

Redundancy and backup apply to the chart alone, if it is ever offered as a production install. No
story schedules them.

## Coverage left

The third addendum read the surfaces that the first two left: the pastes, imports and exports of
the three editors, the Murmure UI, the bus and the gated handlers, the canvas, residency and the
content security policy. Its section "Not read" is the scope still left to the MVP Story "A
security pre-audit of the workspace outside the call path". The parts with the most exposure are:

- the writers of Word and ODT in Prose, which take the form of `W462`;
- the formula compiler and the functions of Trame, and its conditional formats and charts;
- the key and pointer handlers of the Murmure UI, and the caps of its logic side;
- the text code of `ambre-draw`, whose `unwrap` and index sites carry no verdict;
- the third-party sources `lyon`, `wgpu`, `usvg`, `html5ever` and the binary import of
  `loro-internal`;
- the test modules of `ambre-sync` and `ambre-server`, and the unread ranges of `updates.rs`,
  `lib.rs`, `websocket.rs` and `channels.rs`.

## Disclosure after the first release

No release has shipped, so this report exposes no user. After the first release, an audit
published before its fix discloses a flaw that users run. The story "An audit published after a
release names no open finding" keeps each later audit private until its findings are fixed.
