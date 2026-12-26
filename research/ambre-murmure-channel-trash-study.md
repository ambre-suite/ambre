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
restore clears it. The relay holds no signature for the wait.

1. An owner deletes a public channel. Its client writes `deleted_at`, and asks the relay for the trash.
2. Every client hides an entry that carries the field.
3. A restore clears the field, and the relay makes the channel live again.
4. An admin's client removes an entry when it carries the field **and** the relay holds the channel no
   more, neither live nor in the trash. One of the two alone removes nothing.
5. An owner who erases at once from the trash is present. The path of `SRV-431` stays for that press.

| During the 30 days | What happens |
| :--- | :--- |
| the signer is demoted, removed, or leaves | the field is an operation of the document, valid when written. It stays |
| the keys of the space rotate | the field is sealed as the rest of the document, and each new key covers it |
| an owner restores the channel | the clear is a later operation than the write. The relay cannot play the older one again |
| the relay says that a live channel is gone | the entry carries no field, so it stays (`MURMURE-892`) |

**It gives no new power.** An editor of the space may already remove an entry from the catalogue. The
field says less than that.

**What remains.** A relay may withhold the restore from one admin, and tell that admin that the
channel is gone. The client then removes the entry of a restored channel. The relay must lie twice, on
a channel an owner had put in the trash. The members of the channel keep it, and lose its entry alone.

| | Signature held by the relay | Field in the catalogue |
| :--- | :--- | :--- |
| Signer gone | entry stays for good | sound |
| Replay after a restore | yes | no |
| What the relay learns | the date, the signer, the channel | the date alone, as `ZK-071` admits |
| Schema | none | one field of an entry, one version of Murmure |
| Relay | one more table state to hold and drop | none for the removal |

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

* One version of the Murmure schema, for `deleted_at`. It can share version 5, which no branch has
  landed.
* The relay: the trash of `SRV-453` for a group of documents, where it takes one document today.
* The wire: a version only if a message of the socket changes. The delete and the restore are requests,
  and the notices of the trash exist (`SRV-455`). To confirm when the rows are written.
