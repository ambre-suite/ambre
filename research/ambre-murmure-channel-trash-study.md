# AMBRE -- MURMURE: THE CATALOGUE ENTRY OF A CHANNEL IN THE TRASH

**Type:** Working note (study for the `A user leaves or deletes a space and a channel` Story,
`ambre-roadmap.md` E5)

> A working note, and not a specification. It declares no contract row and changes no code. It
> serves only if the owner of the project gives a space and a channel the 30 days of the trash.

## 1. QUESTION

A public channel has an entry in the catalogue of its space. The entry is sealed, so a client
removes it, never the relay. Today the delete is immediate, and the owner who deletes signs the
removal of the entry (`SRV-431`). Every client checks that signature before it signs the entry away
(`SYNC-373`, `MURMURE-892`). So a relay that hides a channel makes no admin sign its loss.

With a trash, the erasure comes up to 30 days after the delete, with no owner online. Who then has
the word that removes the entry?

**The first proposal.** The owner signs the removal at the delete. The relay holds it, publishes it at
the erasure, and drops it on a restore.

## 2. WHAT THE CODE DOES TODAY

| Fact | Where |
| :--- | :--- |
| The signature covers a domain, the space and the channel. It names no instant and no head of the log | `crates/ambre-protocol/src/catalogue_removal.rs` |
| A client takes a removal under the key of an owner present in the log when it reads, not when the owner signed | `membership_log/log.rs`, `removal_keys` |
| The space document accepts a write to its catalogue from an owner or an editor | `SRV-008`; `logic/delta/binary.rs`, `space_allowed` |
| A re-key of a channel that fails leaves its entry under the older space key. It holds up no other channel, and the next drive tries again | `crates/ambre-sync/src/space_rotation.rs` |

## 3. THE FIRST PROPOSAL, CASE BY CASE

| During the 30 days | At the erasure | Verdict |
| :--- | :--- | :--- |
| nothing | the signature holds, and an admin's client removes the entry | sound |
| the signer is demoted, removed, or leaves | no client takes the signature. The channel is gone, and its entry stays for good. No owner can sign again, since the relay holds no channel to delete | **broken** |
| the signer was the last owner, and leaves | the first editor becomes owner (`MURMURE-258`), and the signature still names the one who left | **broken** |
| the keys of the space rotate | the signature is over plain identifiers, so no rotation touches it | sound |
| an owner restores the channel | an honest relay drops the signature. A hostile one keeps it, and publishes it at any later day. Every client then removes the entry of a live channel | **broken** |

The last case reopens what `SRV-431` closed: the relay alone chooses when an entry goes. The first
proposal is not sound, and the message that called it so was wrong.

**Two repairs that do not hold.** To accept a signer who was an owner at the time of the signature, a
client needs the head of the log in the signature. The relay may still replay it after a restore. To
bind the signature to one delete, a client must learn from the relay which delete is the last one.

## 4. THE PROPOSAL: THE CATALOGUE CARRIES THE DELETE

The delete writes one field in the entry of the channel, `deleted_at`, in the space document. The
restore clears it. The relay holds no signature.

**Two words for each effect.** Neither the relay nor the field does anything alone:

| The entry carries the field | The relay says | A client shows | An admin's client |
| :--- | :--- | :--- | :--- |
| no | live | the channel | nothing |
| no | gone, or in the trash | an entry it cannot open, as today | keeps the entry (`MURMURE-892`) |
| yes | live | the channel | clears a field older than one day |
| yes | in the trash | nothing | nothing |
| yes | gone | nothing | removes the entry, once the field is 30 days old |

The field is written before the request, and cleared after the relay accepts the restore. A client
that stops halfway thus leaves the third row, which hides nothing and which an admin's client heals.
The day of wait keeps that client off a delete still in progress.

| During the 30 days | What happens |
| :--- | :--- |
| the owner who deleted is demoted, removed, or leaves | the field is an operation of the document, valid when written. It stays |
| the keys of the space rotate | the field is sealed as the rest of the document, and each new key covers it |
| an owner restores the channel | the clear is a later operation than the write. The relay cannot play the older one again |
| the relay says that a live channel is gone | the entry carries no field, so it stays |

**The signed removal then goes.** An erasure at once needs none either: the field and the absence at
the relay are enough. To keep a signature for that press would keep the hole of section 3. An erasure
that a restore beat to the lock is refused, and a hostile relay would hold its signature. `SRV-431`,
`SRV-432`, `SYNC-373`, `MURMURE-466`, `MURMURE-892` and `MURMURE-893` would be written again.

### 4.1 Who sets the field, and who clears it

| Act | Who may | Who checks |
| :--- | :--- | :--- |
| the delete, the restore and the erasure of the channel | an owner of the space | the relay, on the request (`SRV-431`, `SRV-457`) |
| the write and the clear of the field | an owner or an editor of the space | every client: it refuses a delta or a snapshot of anyone the log of the space never let write (`SYNC-211`) |
| the value of the field | an instant, or no key | every client, before the import. The check of a space delta takes any value under the catalogue today, so this one is to add |

**Why an editor may write it.** An editor may already remove the whole entry, and no client refuses
it. The field of an editor alone hides nothing, since the relay still holds the channel live. So the
right adds no power.

**An owner alone costs more, and buys nothing by itself.** The Logic thread would need the role that
the author of each operation held when it wrote. The check of a delta knows its author, and no role.
A snapshot holds many authors, so a reader would bind the field to its author too (`AUTHOR-039`). It
is worth its price only if the removal of an entry closes to editors in the same change.

### 4.2 One owner restores while another erases

The relay decides, under the lock of the row (`SRV-458`). No client does.

| Who takes the lock first | Alice, who restores | Bob, who erases | Every other member |
| :--- | :--- | :--- | :--- |
| Alice | the channel is back, and her client clears the field | a refusal: the channel is no longer in the trash. His list drops the row | the channel comes back once, and stays |
| Bob | a refusal: the channel is erased. Her client leaves the field as it is | the row leaves his trash | nothing changes: the channel was hidden, and stays so |

No member sees the channel come back and go again. A refusal names what happened, and never a plain
failure. Two owners who restore at once both succeed, since a second restore answers the same
(`SRV-457`). Both clears write the same absence.

A restore just before a new delete is the one race of the field itself. Alice clears as Bob writes, and
Loro keeps one of the two. If the clear wins, the channel is in the trash with no field, and its entry
shows as one nobody can open. The client of the owner who deleted reads the entry back after the
relay answers, and writes the field again if it is absent.

### 4.3 The relay that lies twice

A relay may withhold from one admin the operation that clears the field, and tell that admin that the
channel is gone. The admin's client would then remove the entry of a restored channel.

**Recommendation: accept this risk, with the wait of 30 days in the last row of the table.**

* The relay must hide the clear from that admin, at each of their sessions, until the field is 30 days
  old. With no wait, one session is enough.
* It works only on a channel an owner had put in the trash.
* It costs the entry: a name, a topic, a place and one sealed copy of the key. The members keep the
  channel and its messages. Nobody new can join until an admin lists it again, and no command does
  that today.
* A relay that wants to destroy the channel can delete its rows, with no lie at all.

To refuse the risk, the removal would wait for a proof that the admin holds the whole space document.
No such proof exists for a document today. `SYNC-207` gives one for the log of its members alone.

The price of the wait is an entry that stays in the document up to 30 days after an erasure at once.
No screen shows it.

## 5. THE KEYS OF A CHANNEL THAT WAITS

A member may leave the space while a channel waits in the trash. Three rules follow, whichever way
the entry goes:

1. The leave MUST take the member out of the channels in the trash too. A restore would otherwise give
   back a channel to someone who left. `SRV-457` restores each member at their role, so it needs
   this exception.
2. The relay refuses every write to a document in the trash (`SRV-454`), the re-key of the channel
   included. Its entry then stays under the older space key. The rotation of the space skips a
   hidden entry, so it posts no request that must fail at each drive.
3. The restore makes that entry stale, and the first admin online re-keys the channel, as after any
   leave. Until then the member who left holds the old key and no access. A private channel owes its
   rotation the same way (`SRV-136`), so the debt MUST outlive the trash.

To check before the code: an entry may wait under a space key several rotations old. The client opens
it through the chain of links, whose length `ambre-spec-budgets.md` section 6 bounds. A space that
turns its key more often than that in 30 days would leave the entry closed.

## 6. A WHOLE SPACE, AND A PRIVATE CHANNEL

Neither has an entry to remove. The catalogue of a space waits and goes with the space. A private
channel is in no catalogue. Both need the date of the trash and nothing of section 4.

A space in the trash must hide each of its channels, and a restore must bring back those that were
live alone. So a channel deleted before its space keeps its own date.

## 7. WHAT IT WOULD COST

* One version of the Murmure schema, for `deleted_at`. It can share version 5 as long as no branch
  has landed it.
* The rows of section 4 that speak of the signed removal, and the code behind them.
* The relay: the trash of `SRV-453` for a group of documents, where it takes one document today.
* The wire: a version only if a message of the socket changes. The delete and the restore are requests,
  and the notices of the trash exist (`SRV-455`). To confirm when the rows are written.
