# AMBRE -- FEATURE: PINNED MESSAGES
**Type:** Vertical (feature)

> A member pins a message for every member of the channel: a decision, a link, the rules of the
> room. The pinned list opens without loading the history around it.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `MURMURE`, shared with
`ambre-spec-murmure-schema.md` and every feature of this application.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-338` | `INV` | A pin MUST be one entry of the `pinned` map of the channel, keyed by its message. | this spec section 3; `ambre-spec-murmure-schema.md section 3` | `ambre_murmure::logic::pin_tests::two_members_pinning_one_message_hold_one_pin` -- two concurrent pins of one message leave one entry, the same on both sides | none | verified |
| `MURMURE-339` | `OBS` | The pinned list MUST show at most the pin cap of the budget register, newest first. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_murmure::logic::pin_tests::pins_past_the_cap_leave_the_newest`; `ambre_app::shell::murmure_regions::the_header_counts_the_pins_and_opens_their_list` -- wasm tier: the list keeps the order it is given | none | verified |

### 1.2 Pin a message

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-340` | `POST` | Pinning a message MUST add its entry, naming its segment, for every member of the channel. | this spec section 3 | `ambre_murmure::logic::pin_tests::a_pin_names_its_message_and_segment_for_every_member`; `ambre_murmure::chrome_relay::a_press_in_the_menu_of_a_message_pins_and_unpins_it` -- wasm tier: the press in the menu; `ambre_belt::murmure::tests::pins::a_message_pinned_from_its_menu_shows_to_every_member` -- browser tier | none | verified |
| `MURMURE-341` | `FAIL` | Given a channel at its pin cap, the client MUST refuse a new pin and say so. | this spec section 3; `MURMURE-339` | `ambre_murmure::logic::pin_tests::a_channel_at_its_cap_refuses_a_pin`; `ambre_app::shell::murmure_regions::a_refused_pin_says_why` -- wasm tier: the notice names the count | none | verified |
| `MURMURE-342` | `FRAME` | Pinning a message MUST NOT change the message. | this spec section 3 | `ambre_murmure::logic::pin_tests::a_pin_leaves_the_message_as_it_was`; `ambre_logic::channels::tests::a_pin_writes_the_meta_alone_and_tells_the_pins` -- the pin writes the `meta` document alone | none | verified |

### 1.3 Unpin a message

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-343` | `POST` | Unpinning a message MUST remove its entry. | this spec section 3 | `ambre_murmure::logic::pin_tests::an_unpin_removes_its_own_pin_alone`; `ambre_murmure::chrome_relay::a_press_in_the_menu_of_a_message_pins_and_unpins_it` -- wasm tier: the press in the menu; `ambre_app::shell::murmure_regions::an_editor_unpins_from_the_list_and_a_viewer_cannot` -- wasm tier; `ambre_belt::murmure::tests::pins::a_message_pinned_from_its_menu_shows_to_every_member` -- browser tier | none | verified |
| `MURMURE-344` | `FRAME` | Unpinning a message MUST NOT remove another pin. | this spec section 3 | `ambre_murmure::logic::pin_tests::an_unpin_removes_its_own_pin_alone` -- the other pin stays | none | verified |

### 1.4 Show the pins

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-345` | `POST` | The pinned list MUST show the pins newest first, loading their segments alone. | this spec section 3; `MURMURE-023` | `ambre_murmure::logic::folding_tests::a_pin_of_an_old_segment_reads_that_segment_alone` -- the pin of a segment not loaded reads it, and the history stays unloaded; `ambre_belt::murmure::tests::pins::a_message_pinned_from_its_menu_shows_to_every_member` -- browser tier, after a reload too | none | verified |
| `MURMURE-346` | `FAIL` | Given a pin whose message was deleted, or whose segment expired, the list MUST leave it out. | this spec section 3 | `ambre_murmure::logic::pin_tests::a_pin_with_no_message_left_is_not_listed`; `ambre_murmure::logic::folding_tests::a_pin_of_an_old_segment_reads_that_segment_alone` -- a message found deleted once its segment is read; `ambre_murmure::logic::folding_tests::amendments_that_say_nothing_revive_no_deleted_message` | none | verified |
| `MURMURE-347` | `FRAME` | Showing the pins MUST NOT move a read cursor. | this spec section 3 | `ambre_app::shell::murmure_regions::the_header_counts_the_pins_and_opens_their_list` -- wasm tier: the press sends the list command alone | none | verified |

* **Budget.** a pin is one small entry of `meta`, and the pin cap of `ambre-spec-budgets.md
  section 6` bounds the list. A list reads the pinned messages alone: the client keeps
  where each one lies, which never changes (`MURMURE-002`).
* **Boundary.** the pins live in the sealed `meta` document (`ZK-001`). The relay never learns
  which message is pinned.
* **Verification.** 10 `verified`. The host tier holds the engine, and the read of a segment for its
  pins alone. The wasm tier holds the presses, and the browser tier two users on a real relay.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The channel holds | Each user sees | Test |
|---|---|---|---|---|
| pins the decision of the week | -- | one pin | the message in the pinned list (`MURMURE-340`) | `a_message_pinned_from_its_menu_shows_to_every_member` |
| pins a message | pins the same message at once | one entry, keyed by the message | one pin, not two (`MURMURE-338`) | `two_members_pinning_one_message_hold_one_pin` |
| pins the fiftieth message | pins another at the same moment | fifty-one entries | the fifty newest pins (`MURMURE-339`) | `pins_past_the_cap_leave_the_newest` |
| deletes a pinned message | opens the pinned list | the pin, and the deleted message | no line for it (`MURMURE-346`) | `a_pin_with_no_message_left_is_not_listed` |

---

## 3. MODEL

**CRDT containers.** the `pinned` map of the `meta` document, in
`ambre-spec-murmure-schema.md section 3`: one entry per message, naming its segment and the time it
was pinned.

**A map, not a list.** Two members pinning one message at once write one key, so the channel holds
one pin (`MURMURE-338`). A list would hold it twice, and two unpins would race for one slot.

**A member who can write pins.** A reader cannot, since the relay refuses the write (`SRV-008`).

**What the list leaves out.** A pin whose segment `meta` no longer lists, and a pin whose message is
deleted or absent. The pins of a segment not loaded stay listed, until the list reads them. A pin
left out frees its place under the cap.

**One segment at a time.** The open list opens each segment its pins need alone, then closes it. A
segment the history asks for meanwhile opens after that read.

**Who pins.** An owner or an editor: of the space in a public channel, of the channel in a private
one. Every member of a direct message pins in it.

**Code.** `ChannelState::pin`, `unpin` and `pins` are in
`crates/ambre-murmure/src/logic/channel/pinning.rs`. The read of one segment for its pins is in
`pin_reading.rs` beside it. The list is `chrome/pins.rs`, and what it offers `ui/pins.rs`.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| Pin to the channel, in the menu of a message | the message joins the list, and a notice offers to undo it (`MURMURE-340`) |
| Unpin, in the menu of a pinned message or in the list | the message leaves the list (`MURMURE-343`) |
| the pin of the header, or Pinned messages in the menu of the channel | the list, newest first, in the place of the thread (`MURMURE-345`) |
| Show in the channel, on a pinned message | the channel loads up to the message and marks it, as a link does (`MURMURE-351`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A map keyed by the message | a list of pins | two members pinning one message at once would pin it twice |
| An entry is one plain value, written whole | a container per entry | two concurrent pins would mix the segment of one with the time of the other |
| A pin is shared | a pin per member | that is a bookmark, which `features/ambre-spec-murmure-sidebar.md` holds |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A deletion not read yet counts.** The header counts such a pin until the list reads its segment.
* **An old message takes time.** Show in the channel loads each segment down to it, as a link does.
* **No entry in the menu of a direct message.** The pin of its header opens the list.
* **A reply is not pinned.** Its pin would name its thread too, which changes the entry.

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| How a bookmark, which is personal, works | `features/ambre-spec-murmure-sidebar.md` |
| How a segment is loaded | `features/ambre-spec-murmure-engine.md` |
