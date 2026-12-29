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
| `MURMURE-348` | `INV` | A message link MUST carry the channel, the segment and the message identifiers, and for a reply its own, and nothing else. | this spec section 3; `ZK-074`; `MURMURE-984` | `ambre_murmure::ui::message_link::tests::an_address_carries_its_three_identifiers_and_nothing_else` -- the address reads back as its link, and nothing is left once the three fields are taken out; `ambre_murmure::ui::message_link::tests::a_fragment_with_a_field_missing_or_cut_reads_as_no_link` -- a missing or a cut field names no message | none | verified |

### 1.2 Copy a link

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-349` | `POST` | Copying the link of a message MUST put the link on the clipboard. | this spec section 3; `ambre-spec-clipboard.md` | `ambre_murmure::tests::chrome_relay::a_press_on_copy_link_hands_over_the_address_of_the_message` -- a press in the menu of a message asks the shell to copy the address; `ambre_belt::murmure::tests::message_link::a_copied_link_opens_its_channel_for_its_members_alone` -- in the browser: the clipboard holds the address after the press | none | verified |
| `MURMURE-350` | `FRAME` | Copying a link MUST NOT change the message. | this spec section 3 | `ambre_murmure::tests::chrome_relay::a_press_on_copy_link_hands_over_the_address_of_the_message` -- the copy sends no command | none | verified |

### 1.3 Open a link

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-351` | `POST` | Opening a link MUST open its channel at the message, loading its segment. | this spec section 3; `MURMURE-023` | `ambre_murmure::logic::threading::thread_tests::a_link_loads_down_to_its_message` -- each older segment loads, down to the one of the message; `ambre_murmure::ui::view::state::tests::a_link_waits_for_a_message_that_is_not_loaded` -- the list rests on the message once it is there; `ambre_murmure::tests::chrome_relay::a_link_opens_its_channel_and_rests_on_its_message` -- the channel opens and asks for the message; `ambre_murmure::ui::message_link::tests::a_whole_address_is_a_link_on_the_origin_of_the_page_alone` -- a link in a message opens in the page; `ambre_belt::murmure::tests::message_link::a_copied_link_opens_its_channel_for_its_members_alone` -- in the browser: a member lands in the channel | none | verified |
| `MURMURE-352` | `FAIL` | Given a link to a channel the user cannot read, the client MUST give one same answer, whether the channel exists or not, and show nothing of the channel. | this spec section 3; `SRV-047` | `ambre_murmure::ui::message_link::tests::a_link_is_refused_once_the_page_knows_every_channel` -- no refusal while a space has not answered; `ambre_app::shell::murmure_regions::a_link_the_user_cannot_follow_says_so_and_names_nothing` -- one page, and the relay is asked nothing; `ambre_belt::murmure::tests::message_link::a_copied_link_opens_its_channel_for_its_members_alone` -- in the browser: a private channel is not named | none | verified |
| `MURMURE-942` | `FAIL` | Given a link to a public channel of a space of the user that they have not joined, the client MUST name the channel and offer to join it, in place of the answer of `MURMURE-352`. | this spec section 3; `MURMURE-352` | `ambre_app::shell::murmure_regions::a_link_to_a_channel_to_join_joins_it_and_follows` -- the page names the channel, and one press joins it; `ambre_belt::murmure::tests::message_link::a_copied_link_opens_its_channel_for_its_members_alone` -- in the browser: the channel opens after the join | none | verified |
| `MURMURE-353` | `FAIL` | Given a link to a deleted message, the client MUST open the channel where it was, and show it deleted. | this spec section 3; `MURMURE-185` | `ambre_murmure::logic::threading::thread_tests::a_link_loads_down_to_its_message` -- a deleted message is reached as a live one, and its row stays (`MURMURE-185`) | none | verified |
| `MURMURE-414` | `FAIL` | Given a link to a message whose segment expired, the client MUST open the channel where its history now starts. | this spec section 3; `MURMURE-304` | `ambre_murmure::logic::threading::thread_tests::a_link_to_a_message_out_of_the_history_names_where_it_starts` -- the oldest segment loads, and its first message is named; `ambre_murmure::tests::chrome_relay::a_link_opens_its_channel_and_rests_on_its_message` -- the list rests there, and marks nothing | none | verified |
| `MURMURE-354` | `FRAME` | Opening a link MUST NOT move a read cursor. | this spec section 3 | `ambre_murmure::ui::view::state::tests::a_link_marks_its_message_and_reads_nothing_until_a_press` -- the latest message shows, and no cursor moves; `ambre_belt::murmure::tests::message_link::a_copied_link_opens_its_channel_for_its_members_alone` -- in the browser: the unread count holds | none | verified |
| `MURMURE-984` | `POST` | Opening a link to a reply MUST open its thread at the reply, beside its root in the channel. | this spec section 3; `MURMURE-351` | `ambre_murmure::ui::message_link::tests::the_link_of_a_reply_names_its_root_and_itself` -- the link names both; `ambre_murmure::tests::chrome_relay::a_link_opens_its_channel_and_rests_on_its_message` -- the thread opens once its root is loaded; `ambre_murmure::ui::message_link::tests::a_link_to_a_reply_marks_it_in_its_thread` -- the reply bears the mark, and the root does not | none | verified |
| `MURMURE-985` | `POST` | Opening a link MUST mark its message until the next press of the user. | this spec section 3 | `ambre_murmure::ui::paint::painter::tests::the_message_of_a_link_is_marked` -- a soft ground and a bar of the accent under that message alone; `ambre_murmure::ui::view::state::tests::a_link_marks_its_message_and_reads_nothing_until_a_press` -- a press takes the mark away; `ambre_murmure::tests::chrome_relay::a_link_opens_its_channel_and_rests_on_its_message` -- the start of an expired history bears no mark | none | verified |

* **Budget.** none of its own: a link loads the segments one at a time, as scrolling does.
* **Boundary.** a link carries identifiers alone (`MURMURE-348`): no key and no text. They
  sit in the fragment, so the relay learns nothing of a link (`ZK-074`). A person who is not a
  member holds no key, so the relay refuses the subscription and shows nothing.
* **Verification.** 11 `verified`. The belt holds the path between two users.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | Bob is | Bob sees | Test |
|---|---|---|---|---|
| copies the link of a message | opens it | a member of the channel | the channel at that message (`MURMURE-351`) | `a_copied_link_opens_its_channel_for_its_members_alone` |
| copies the link of a message | opens it | not a member | a notice that he cannot open the message, and nothing more (`MURMURE-352`) | `a_copied_link_opens_its_channel_for_its_members_alone` |
| copies the link of a message of a public channel | opens it | a member of the space, not of the channel | the name of the channel, and a control to join it (`MURMURE-942`) | `a_copied_link_opens_its_channel_for_its_members_alone` |
| copies a link, then deletes the message | opens it | a member | the place where it was, shown deleted (`MURMURE-353`) | none |

---

## 3. MODEL

**CRDT containers.** none: a link names a message and holds none of it.

```rust
pub struct MessageLink {  // no key, no text
    pub channel: Id<Channel>,
    pub at: MessageRef,              // the root, for a reply
    pub reply: Option<Id<Message>>,
}
```

**A link is an address, not an invitation.** It names identifiers alone (`MURMURE-348`). A reader
needs the key of the channel, which only membership gives. So a link pasted into a public place
leaks the existence of a channel and a message, and nothing of their content.

**The address.** A link reads `/murmure#channel=...&segment=...&message=...`, on the origin of the
page. The link of a reply adds `&reply=...`, and its first three fields name the root of the
thread (`MURMURE-984`). The identifiers sit after the `#`, which no request carries. The path names no space,
since the relay reads the path (`ZK-074`). The fields share the fragment with the pin of an
invitation, which sits under a name of its own (`SYNC-208`).

**One answer for every refusal.** A private, a deleted and an unknown channel get the same answer
(`MURMURE-352`). A public one differs: its catalogue already names it to each member of the space
(`MURMURE-942`). The page answers once every space did, and asks the relay nothing. So a slow space
delays a refusal, and never makes a wrong one.

**The walk.** The client loads the older segments one at a time, down to the one of the message. A
segment older than the first one of the channel has expired (`MURMURE-414`). A segment the channel
never listed loads nothing: its identifier holds the instant of its creation.

**The mark.** It has a soft ground and a bar of the accent. Until the press that takes it away, the
client reads nothing (`MURMURE-354`), so the unread line stays.

**Code.** `MessageLink` and the answer to a link are in
`crates/ambre-murmure/src/ui/message_link.rs`. The walk of the segments is in
`crates/ambre-murmure/src/logic/channel/seeking.rs`, and the relay in
`crates/ambre-murmure/src/chrome/relay/linking.rs`.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| Copy link, in the menu of a message or a reply | the address on the clipboard, and a notice that says who can open it (`MURMURE-349`) |
| a pasted link, opened | the channel at the message, or a page that says why not (`MURMURE-351`, `MURMURE-352`) |
| a link pressed in a message of Murmure | the same, in the page itself (`MURMURE-351`) |
| Join and open the message, on that page | the user joins the public channel, and the message shows (`MURMURE-942`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A link names identifiers | a link that carries the key | anyone holding the link would read the channel, which is an invitation without a signed entry |
| The identifiers in the fragment | the identifiers in the path | the path travels in the request for the page, so the relay would learn who opens a link to which message |
| One answer for every refusal | an answer per cause | anyone could test an identifier, and learn that a private channel exists |
| Each segment down to the message loads | only the segment of the message | the list would show two parts of the history side by side, with nothing to say that messages are missing between them |
| A link opens for members alone | a preview for anyone | the preview would need the key, which a non-member does not hold |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The walk to a very old message says nothing.** It loads every segment between, and no mark tells
  the user that it goes on. No measure of a long history exists yet.

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| Who belongs to a channel | `features/ambre-spec-murmure-channels.md` |
| How the clipboard carries a link | `ambre-spec-clipboard.md` |
