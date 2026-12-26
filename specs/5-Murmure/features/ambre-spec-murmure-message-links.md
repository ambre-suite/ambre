# AMBRE -- FEATURE: A LINK TO A MESSAGE
**Type:** Vertical (feature)

> A member copies a link to one message and pastes it anywhere. A member of the channel who opens it
> lands on that message; anyone else learns nothing.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `MURMURE`, shared with
`ambre-spec-murmure-schema.md` and every feature of this application.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-348` | `INV` | A message link MUST carry the channel, the segment and the message identifiers, and nothing else. | this spec section 3; `ZK-074` | `ambre_murmure::ui::message_link::tests::an_address_carries_its_three_identifiers_and_nothing_else` -- the address reads back as its link, and nothing is left once the three fields are taken out; `ambre_murmure::ui::message_link::tests::a_fragment_with_a_field_missing_or_cut_reads_as_no_link` -- a missing or a cut field names no message | none | verified |

### 1.2 Copy a link

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-349` | `POST` | Copying the link of a message MUST put the link on the clipboard. | this spec section 3; `ambre-spec-clipboard.md` | not built | unbuilt -- lands with the `A link to a message` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-350` | `FRAME` | Copying a link MUST NOT change the message. | this spec section 3 | not built | unbuilt -- lands with the `A link to a message` Story (`ambre-roadmap.md` E5) | unimplemented |

### 1.3 Open a link

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-351` | `POST` | Opening a link MUST open its channel at the message, loading its segment. | this spec section 3; `MURMURE-023` | not built | unbuilt -- lands with the `A link to a message` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-352` | `FAIL` | Given a link to a channel the user cannot read, the client MUST give one same answer, whether the channel exists or not, and show nothing of the channel. | this spec section 3; `SRV-047` | not built | unbuilt -- lands with the `A link to a message` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-942` | `FAIL` | Given a link to a public channel of a space of the user that they have not joined, the client MUST name the channel and offer to join it, in place of the answer of `MURMURE-352`. | this spec section 3; `MURMURE-352` | not built | unbuilt -- lands with the `A link to a message` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-353` | `FAIL` | Given a link to a deleted message, the client MUST open the channel where it was, and show it deleted. | this spec section 3; `MURMURE-185` | not built | unbuilt -- lands with the `A link to a message` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-414` | `FAIL` | Given a link to a message whose segment expired, the client MUST open the channel where its history now starts. | this spec section 3; `MURMURE-304` | not built | unbuilt -- lands with the `A link to a message` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-354` | `FRAME` | Opening a link MUST NOT move a read cursor. | this spec section 3 | not built | unbuilt -- lands with the `A link to a message` Story (`ambre-roadmap.md` E5) | unimplemented |

* **Budget.** none of its own: opening a link loads one segment, as scrolling does.
* **Boundary.** a link carries identifiers alone (`MURMURE-348`): no key and no text. They
  sit in the fragment, so the relay learns nothing of a link (`ZK-074`). A person who is not a
  member holds no key, so the relay refuses the subscription and shows nothing.
* **Verification.** 1 `verified`, 8 `unimplemented`. The host tests hold the address of a link. No
  control copies a link or opens one.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | Bob is | Bob sees | Test |
|---|---|---|---|---|
| copies the link of a message | opens it | a member of the channel | the channel at that message (`MURMURE-351`) | none |
| copies the link of a message | opens it | not a member | a notice that he cannot open the message, and nothing more (`MURMURE-352`) | none |
| copies the link of a message of a public channel | opens it | a member of the space, not of the channel | the name of the channel, and a control to join it (`MURMURE-942`) | none |
| copies a link, then deletes the message | opens it | a member | the place where it was, shown deleted (`MURMURE-353`) | none |

---

## 3. MODEL

**CRDT containers.** none: a link names a message and holds none of it.

```rust
pub struct MessageLink { pub channel: Id<Channel>, pub at: MessageRef }  // no key, no text
```

**A link is an address, not an invitation.** It names three identifiers (`MURMURE-348`). A reader
needs the key of the channel, which only membership gives. So a link pasted into a public place
leaks the existence of a channel and a message, and nothing of their content.

**The address.** A link reads `/murmure#channel=...&segment=...&message=...`, on the origin of the
page. The three identifiers sit after the `#`, which no request carries. The path names no space,
since the relay reads the path (`ZK-074`). The fields share the fragment with the pin of an
invitation, which sits under a name of its own (`SYNC-208`).

**One answer for every refusal.** The channel may be private, deleted or unknown. The client gives
the same answer to all three, so a link never tells a missing channel from a hidden one
(`MURMURE-352`). One case differs. The catalogue of a space already lists its public channels to
each member of the space, so their names are no secret there (`MURMURE-942`). The client reads that
catalogue, and asks the relay nothing.

**Code.** `MessageLink` is in `crates/ambre-murmure/src/ui/message_link.rs`. Nothing calls it yet.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| copy link, on a message | the link on the clipboard |
| a pasted link, opened | the channel at the message, or a notice of no access |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A link names identifiers | a link that carries the key | anyone holding the link would read the channel, which is an invitation without a signed entry |
| The identifiers in the fragment | the identifiers in the path | the path travels in the request for the page, so the relay would learn who opens a link to which message |
| One answer for every refusal | an answer per cause | anyone could test an identifier, and learn that a private channel exists |
| A link opens for members alone | a preview for anyone | the preview would need the key, which a non-member does not hold |

---

## 6. NOT BUILT, AND NOT YET RULED

* **No control reaches a link.** Its address is built. The copy, the open and the page `/murmure`
  with no space are not.
* **A link to a reply is not ruled.** It would name the root of its thread too.

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| Who belongs to a channel | `features/ambre-spec-murmure-channels.md` |
| How the clipboard carries a link | `ambre-spec-clipboard.md` |
