# AMBRE -- FEATURE: MURMURE NOTIFICATIONS
**Type:** Vertical (feature)

> A member learns that someone mentioned them or wrote to them directly. In an open tab the client
> decides with the content in hand. With every tab closed, the relay wakes the device, knowing only
> who was named.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `MURMURE`, shared with
`ambre-spec-murmure-schema.md` and every feature of this application.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-142` | `INV` | Without a push subscription, a notification MUST be raised only while a tab of the client is open. | this spec section 3 | `ambre_canvas::frame::tests::a_hidden_page_relays_on_its_timer_and_a_shown_one_does_not` -- a hidden tab still drains its events, so it raises; ci-gate -- only `crates/ambre-app/src/push.rs` names a service-worker type of `web-sys` (`ARCH-145`), and it registers the worker in the same step that subscribes, so with no subscription nothing outside a tab raises one | none | verified |
| `MURMURE-143` | `INV` | A notification MUST be raised for a mention of the user or a direct message, unless `MURMURE-1014` holds it back. | this spec section 3 | `ambre_murmure::tests::chrome_relay::a_mention_or_a_direct_message_notifies_and_a_plain_message_does_not` -- a mention and a direct message each notify under their title, and a plain public message does not | none | verified |
| `MURMURE-493` | `INV` | When the user set its channel to the all level, a notification MUST be raised for any other message. | this spec section 3 | `ambre_murmure::ui::sidebar::quiet::tests::a_channel_at_the_all_level_notifies_any_other_message` -- host, the level the user set decides, and a mention notifies at every level | none | verified |
| `MURMURE-925` | `INV` | In an open tab, a channel with no level set MUST notify as the default of `PUSH-001` sets its level. | this spec section 3; `ambre-spec-push.md` (`PUSH-001`); `SRV-452` | `ambre_murmure::ui::sidebar::quiet::tests::a_channel_with_no_level_notifies_at_the_default_its_members_give` -- host, at and past the threshold, a level set, and no count | none | verified |
| `MURMURE-494` | `INV` | A channel of the user never opened in the session MUST notify its first message, as an opened one does. | this spec section 3; `MURMURE-144`; `RESID-022` | `ambre_logic::unopened::tests::the_first_message_of_a_channel_never_opened_notifies` -- a listed channel no session held is watched once its segments are known, and its first message is news; `ambre_logic::unopened::tests::a_channel_never_opened_is_watched_once_listed_and_answered` -- the watch waits on both the listing and the activity | none | verified |
| `MURMURE-1014` | `INV` | A channel at the level Nothing MUST raise no notification, even for a mention of the user. | this spec section 3; `MURMURE-143` | `ambre_murmure::ui::sidebar::quiet::tests::a_channel_at_nothing_notifies_of_no_message_and_still_counts_a_mention` -- a direct message at that level notifies of nothing either | none | verified |

### 1.2 Raise a notification

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-144` | `POST` | A notification MUST come from the sealed summary, with no document loaded. | this spec section 3; `RESID-016` | `ambre_logic::channels::tests::a_message_of_another_member_is_news_and_names_a_mention` -- the summary of an open channel's delta says news and mention, the user's own message is none; `::a_closed_channel_counts_its_mentions_from_the_summaries` -- a closed channel's counters say it, no document loaded | none | verified |
| `MURMURE-145` | `FAIL` | Given a permission the browser refuses, the client MUST keep the badges and raise nothing. | this spec section 3 | `ambre_app::notify::tests::a_refused_permission_raises_nothing_and_an_open_one_is_asked_once` -- browser tier, a refused permission raises nothing, and an unanswered one is asked once | none | verified |
| `MURMURE-146` | `FRAME` | A notification MUST NOT be raised for a message of the channel the user is reading. | this spec section 3 | `ambre_murmure::tests::chrome_relay::the_channel_being_read_notifies_nothing_until_the_page_is_hidden` -- the channel on screen notifies nothing, and the same channel behind a hidden page does | none | verified |

### 1.3 Choose what a channel notifies of

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-1015` | `POST` | The bell of the header and the menu of a channel MUST open one dialog of its levels, which says the level in force and applies a choice at once. | this spec section 3; `PUSH-025` | `ambre_app::shell::murmure_regions::the_bell_opens_the_levels_and_a_choice_applies_at_once` -- wasm tier: the bell names the level, and the dialog stays after a choice; `ambre_app::shell::murmure_regions::a_direct_message_offers_two_levels_and_rings_nothing_at_nothing` -- wasm tier: from the menu; `ambre_belt::murmure::tests::opposites::a_mute_and_an_unread_mark_are_taken_back_after_a_reload` -- browser tier: the level holds after the page is loaded again | none | verified |
| `MURMURE-1017` | `POST` | A call of a direct message at the level Nothing MUST ring no page of the user. | this spec section 3; `MURMURE-641` | `ambre_app::shell::murmure_regions::a_direct_message_offers_two_levels_and_rings_nothing_at_nothing` -- wasm tier | none | verified |

**Frame:** `PUSH-026`, `MURMURE-279`

### 1.4 Open a notification

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-507` | `POST` | A click on a notification of an open channel MUST open the channel at its message. | this spec section 3; `MURMURE-150` | `ambre_murmure::logic::channel_tests::a_remote_delta_names_the_message_it_brought_once` -- the engine names the message a remote delta created, once, and none for the user's own; `ambre_logic::channels::tests::a_message_of_another_member_is_news_and_names_a_mention` -- the news names the segment of its message; `ambre_murmure::tests::chrome_relay::a_notice_opens_its_channel_at_its_message` -- browser tier, the notice carries the message and the click rests the list on it, a closed channel's notice on the latest one; `ambre_app::notify::tests::a_click_on_a_notification_opens_its_message` -- wasm tier, the click event of a notification | none | verified |
| `MURMURE-508` | `FRAME` | A click on a notification MUST NOT move the read cursor of another channel. | this spec section 3 | `ambre_murmure::tests::chrome_relay::a_notice_asks_nothing_of_another_channel` -- browser tier, the click asks Logic to open its own channel and nothing else | none | verified |

The relay's copy of a level, the subscription of a device and the route of a message are
`1-Foundations/ambre-spec-push.md`.

* **Budget.** none of its own: a notification reads a summary the client already opened.
* **Boundary.** in an open tab the client decides from the sealed summary (`SYNC-113`), so the
  relay learns nothing. The member count of a channel sets its default level. It comes in the
  listing the client asks anyway (`SRV-452`), a count the relay routes by. A push is the one path
  that tells the relay the levels and the members a message names, and `ZK-016` bounds it to
  those.
* **Verification.** 13 `verified`. Logic reads the news off the summaries, a host test. The view
  decides which news notifies, a host test for the level set or defaulted, and the page raises it:
  browser-tier tests.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The channel holds | Each user sees | Test |
|---|---|---|---|---|
| mentions Bob | works in another tab | one message | a system notification for Bob (`MURMURE-143`) | `ambre_murmure::tests::chrome_relay::a_mention_or_a_direct_message_notifies_and_a_plain_message_does_not` |
| writes in a channel without mentioning Bob | works in another tab | one message | a badge, and no notification | `ambre_murmure::tests::chrome_relay::a_mention_or_a_direct_message_notifies_and_a_plain_message_does_not` |
| mentions Bob | reads that channel | one message | no notification (`MURMURE-146`) | `ambre_murmure::tests::chrome_relay::the_channel_being_read_notifies_nothing_until_the_page_is_hidden` |
| mentions Bob | set that channel to Nothing | one message | a mention badge, and no notification (`MURMURE-1014`) | `ambre_murmure::ui::sidebar::quiet::tests::a_channel_at_nothing_notifies_of_no_message_and_still_counts_a_mention` |
| writes to Bob directly | clicks the notification | one message | Bob's list resting on that message (`MURMURE-507`) | `ambre_murmure::tests::chrome_relay::a_notice_opens_its_channel_at_its_message` |

---

## 3. MODEL

**CRDT containers.** none.

**The decision, in steps.**

1. The Sync worker opens an update and hands its summary to Logic.
2. Logic sends news of a message from another member, and says whether it names the user.
3. The view raises nothing for a channel at the level Nothing (`MURMURE-1014`). For any other, it
   raises a notification for a mention or a direct message. It raises one for any message
   of a channel the user set to all (`MURMURE-493`). A channel with no level set takes the default
   of its member count, which the listing of the relay carries (`MURMURE-925`). A channel on a
   visible screen raises none.
4. The text shown is decrypted on the client, never by a server.

**The message a click opens.** An open channel's engine reads the identity of the message a remote
delta created, from the update itself. The news carries it with its segment, and a click rests the
list on it (`MURMURE-507`). A closed channel is counted by the relay alone, which never learns a
message. Its notification names none, and its list opens on the latest message.

A hidden tab gets no animation frame, so a timer runs the relay instead (`CANVAS-075`).

**A push, in steps.**

1. The Sync worker sends a new message as a routed update. Its header names the members the sealed
   summary names, or the channel for an `@channel` (`PUSH-019`). An edit or a reaction travels
   unrouted (`PUSH-020`).
2. The relay picks the devices to wake and posts each an empty push (`PUSH-014`).
3. The service worker raises one notification at once, since a push that shows nothing is refused
   (`PUSH-028`). It names no channel and no text: the push carries no payload (`PUSH-027`).
4. A click opens or focuses the client, which syncs and shows its badges.

**The level has two copies.** The user settings hold the level the interface reads (`PUSH-025`).
It is the entry `notify.` and the channel of the `murmure` section, read as
`ChannelPrefs::level` (`SETTINGS-068`). An unset entry takes the default of `PUSH-001`, and a
mute writes `mentions` (`features/ambre-spec-murmure-sidebar.md`, `MURMURE-278`).

**Three levels, one dialog.** Every message, Mentions and Nothing. The bell reads the level in force
in its name and its drawing, and the menu of the channel writes it beside its row. A press applies at
once on every device, and the dialog stays until Close, so a wrong press is one press away
(`MURMURE-1015`). A direct message at Nothing rings for no call either (`MURMURE-1017`).

The relay holds a copy, since it alone decides which push to send (`PUSH-010`). A large channel
starts at mentions, so a busy room wakes nobody for every line (`PUSH-001`).

**Code.** `ambre-logic` sends `UiEvent::NewMessage` from `channels.rs` and `threads.rs`. The view
decides in `MurmureRelay::notice` of `ambre-murmure`. The page raises it in `notify.rs` of
`ambre-app`, and `ambre-canvas` runs the hidden tab's timer.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| a click on a notification | the channel opens at the message (`MURMURE-507`) |
| the bell, in the header of a channel, or Notifications in its menu | the dialog of the levels (`MURMURE-1015`) |

| Event | Behaviour |
|---|---|
| the first mention, when no permission was asked | the browser asks for the permission once (`MURMURE-145`) |
| a push, with every tab closed | one notification that says Ambre has news, and names nothing (`PUSH-028`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The client decides | the relay filters | the relay would learn the mentions, which only a push notification needs |
| The relay picks who to push | the client filters each push after decryption | Web Push requires a visible notification for each push, and Safari cancels a subscription after three silent ones |
| A push carries no payload | the text, decrypted by the service worker | the worker would hold the keys with no tab open, a store of keys the rest of the design never leaves at rest |
| A push carries no payload | the kind and the channel, encrypted to the subscription | the relay would derive a shared secret with each browser, a capability `ZK-004` bans |
| The sender names the mentioned members | a push to every member at the mentions level | every member would be woken by every message, which is what the level exists to prevent |

---

## 6. NOT BUILT, AND NOT YET RULED

* **Each channel never opened costs a subscription per live segment.** No ceiling bounds them yet.
  It lands with the `A ceiling on the channels watched unopened` Story (`ambre-roadmap.md` E5).
* **A long-hidden tab may lag.** A browser may slow the timers of a tab hidden for minutes, which
  delays a notification. The `Wake a hidden tab from the worker` Story (`ambre-roadmap.md` E5)
  owns it.
