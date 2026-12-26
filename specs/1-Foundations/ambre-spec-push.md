# AMBRE -- FEATURE: WEB PUSH

**Type:** Horizontal (framework)

> The relay wakes a device whose every tab is closed. It learns which device to wake and who a
> message names, and nothing of the message. The browser vendors' push services carry the wake,
> with no account and no payload.

This document owns the subscription of a device, the copy of the levels the relay keeps, and how
the relay picks and wakes a device. What a notification shows, and when an open tab raises one, is
`5-Murmure/features/ambre-spec-murmure-notifications.md`. What the relay may learn is `ZK-016`.

---

## 1. CONTRACT

The only mandatory read. Grammar and status values are normative in `ambre-spec-template.md`. The
prefix is `PUSH`, and it belongs to this document alone.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PUSH-001` | `INV` | A channel past the member threshold of the budget register MUST default to the mentions level, and any other channel to all. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_core::push::tests::a_channel_past_the_threshold_defaults_to_mentions_and_a_smaller_one_to_all` | none | verified |
| `PUSH-002` | `INV` | A routing header MUST name each member once, at most as many as a sealed summary names, and an `@channel` MUST name the channel alone. | this spec section 3; `ZK-016` | `ambre_core::push::tests::a_route_names_each_member_once_up_to_the_cap_and_the_channel_alone` | none | verified |
| `PUSH-027` | `INV` | A push MUST carry no body. | this spec section 3; `ZK-004`; `ZK-016` | `ambre_server::push::send::tests::a_push_carries_no_body` | none | verified |
| `PUSH-028` | `INV` | Every push MUST raise a visible notification that names no channel, no sender and no text. | this spec section 3; `ARCH-146` | ci-gate -- `scripts/crate_boundaries.py`, run by `just crate-boundaries` in the CI `lint` job, refuses a service worker whose push listener shows no notification, and a page that subscribes without the visible-only rule (`scripts/test_crate_boundaries.py`, run by `just test-scripts` in the CI `lint` job: its `ServiceWorker` tests plant a silent push) | none | verified |

### 1.2 Subscribe a device

The user allowed notifications, and the browser subscribed under the key of the relay.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PUSH-003` | `POST` | Subscribing a device MUST store its push subscription under the account of the caller. | this spec section 3; `ZK-016` | `ambre_server::routes::tests::handler_tests::a_listed_endpoint_is_stored_and_one_off_the_list_refused` -- database tier; `ambre_server::db::push::tests::a_subscription_is_kept_under_its_caller_and_the_oldest_past_the_cap_goes` | none | verified |
| `PUSH-004` | `FRAME` | Subscribing a device MUST NOT remove a subscription of another device while the account holds fewer than the cap of the budget register. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_server::db::push::tests::a_subscription_is_kept_under_its_caller_and_the_oldest_past_the_cap_goes` -- database tier | none | verified |
| `PUSH-005` | `FAIL` | Given an endpoint outside the push services the relay lists, the relay MUST refuse the subscription. | this spec section 3; README pillar "Security" | `ambre_server::push::endpoint::tests::an_endpoint_outside_the_listed_services_is_refused`; `ambre_server::routes::tests::handler_tests::a_listed_endpoint_is_stored_and_one_off_the_list_refused` -- database tier, the route answers 400 | none | verified |
| `PUSH-006` | `FAIL` | Given no push key in its secret, the relay MUST answer that push is off. | this spec section 3 | `ambre_server::routes::tests::handler_tests::a_relay_without_a_push_key_answers_that_push_is_off` -- database tier, the key and the subscription answer 404 | none | verified |
| `PUSH-007` | `POST` | Removing a subscription MUST delete the row of its owner, and a row of another account MUST stay. | this spec section 3; `PUSH-023` | `ambre_server::db::push::tests::signing_out_removes_the_subscription_of_the_device_alone` -- database tier | none | verified |
| `PUSH-029` | `POST` | The end of a session MUST remove the push subscription of its device. | this spec section 3; `ambre-spec-session.md`, `SRV-466` | `ambre_server::sessions::tests::the_push_subscription_goes_with_its_session` -- database tier: the row of the ended device goes, the other stays, and the end of all the others also removes a subscription that names no session | none | verified |
| `PUSH-030` | `FAIL` | An ended session MUST NOT store a push subscription. | this spec section 3; `PUSH-029`; `ambre-spec-session.md`, `SRV-466` | `ambre_server::sessions::tests::the_push_subscription_goes_with_its_session` -- database tier: a subscribe that names the ended session writes nothing | none | verified |

### 1.3 Hold a device online

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PUSH-008` | `POST` | A socket that names the subscription of its device MUST count as an open connection of that device. | this spec section 3 | `ambre_server::ws::handler::session::tests::a_socket_naming_its_own_device_holds_it_online` -- database tier; `ambre_server::redis_ops::redis_integration_tests::a_device_stays_online_while_one_of_its_sockets_is_open` | none | verified |
| `PUSH-009` | `FAIL` | Given a subscription of another account, a socket MUST hold no device online. | this spec section 3 | `ambre_server::ws::handler::session::tests::a_socket_naming_its_own_device_holds_it_online` -- database tier | none | verified |
| `PUSH-018` | `FRAME` | Closing a socket MUST NOT release a device that another of its sockets holds. | this spec section 3 | `ambre_server::redis_ops::redis_integration_tests::a_device_stays_online_while_one_of_its_sockets_is_open` -- database tier | none | verified |

### 1.4 Set the relay's copy of a level

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PUSH-010` | `POST` | Setting a level MUST write the relay's copy for the caller on that channel. | this spec section 3; `PUSH-025` | `ambre_server::db::push::tests::the_targets_are_the_devices_of_the_other_members_with_their_own_level` -- database tier | none | verified |
| `PUSH-011` | `FRAME` | Setting a level MUST NOT change the relay's copy on another channel. | this spec section 3; `PUSH-026` | `ambre_server::db::push::tests::the_targets_are_the_devices_of_the_other_members_with_their_own_level` -- database tier | none | verified |
| `PUSH-025` | `POST` | Changing the level of a channel MUST write the setting, then send the relay its copy. | this spec section 3; `SETTINGS-004`; `SETTINGS-068` | `ambre_logic::settings_flow::tests::a_channel_level_is_written_then_copied_to_the_relay_for_that_channel_alone` | none | verified |
| `PUSH-026` | `FRAME` | Changing the level of a channel MUST NOT change the level of another, in the settings or on the relay. | this spec section 3 | `ambre_logic::settings_flow::tests::a_channel_level_is_written_then_copied_to_the_relay_for_that_channel_alone` | none | verified |
| `PUSH-031` | `FAIL` | Given a level the relay did not store, the page MUST tell the user. | this spec section 3; `PUSH-010` | not built | unbuilt -- lands with the `Every control on the page does something` Story (`ambre-roadmap.md` MVP). The answer of the relay reaches the Logic thread, and no page reads it | unimplemented |

### 1.5 Wake the devices of a message

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PUSH-012` | `POST` | A new message of a channel MUST hand the push worker its channel, its sender and its routing header. | this spec section 3; `PUSH-019` | `ambre_server::ws::handler::message::push_route_tests::a_new_message_hands_the_worker_its_route_and_an_edit_hands_it_nothing` -- database tier | none | verified |
| `PUSH-013` | `FRAME` | An update that adds no message MUST NOT wake a device. | this spec section 3 | `ambre_server::ws::handler::message::push_route_tests::a_new_message_hands_the_worker_its_route_and_an_edit_hands_it_nothing` -- database tier | none | verified |
| `PUSH-014` | `POST` | The relay MUST push a message to a member whose level is all, or mentions when the message names them or the channel. | this spec section 3 | `ambre_server::push::send::tests::a_message_wakes_the_offline_devices_whose_level_admits_it` -- database tier; `ambre_core::push::tests::each_level_wakes_a_member_on_the_routes_it_admits` | none | verified |
| `PUSH-015` | `FRAME` | The relay MUST NOT push to a device that holds an open connection. | this spec section 3 | `ambre_server::push::send::tests::a_message_wakes_the_offline_devices_whose_level_admits_it` -- database tier, a device with an open socket is skipped until it closes | none | verified |
| `PUSH-016` | `FRAME` | Sending a push MUST NOT delay the store or the broadcast of its message. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_server::push::send::tests::a_full_queue_drops_the_job_without_waiting` -- the write path hands the queue a job without waiting | none | verified |
| `PUSH-017` | `FAIL` | Given a subscription the push service refuses, the relay MUST drop that subscription. | this spec section 3 | `ambre_server::push::send::tests::a_gone_answer_drops_the_subscription_and_another_failure_keeps_it`; `ambre_server::db::push::tests::a_dropped_subscription_wakes_its_device_no_more` -- database tier | none | verified |

### 1.6 Mark a message for the relay

The Sync worker seals an update, and its sealed summary says what the update adds.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PUSH-019` | `POST` | An update whose sealed summary says new content MUST travel as a new message, with the members and the channel its summary names. | this spec section 3; `PUSH-002`; `ZK-016` | `ambre_sync::pipeline::tests::only_new_content_posts_a_message_and_names_its_mentions`; `ambre_sync::seal_tests::a_summary_handed_with_a_delta_leaves_sealed_beside_it` -- the Sync worker sends the routed frame | none | verified |
| `PUSH-020` | `FRAME` | An edit, a reaction or an update with no summary MUST travel as an update that adds no message. | this spec section 3; `PUSH-013` | `ambre_sync::pipeline::tests::only_new_content_posts_a_message_and_names_its_mentions` | none | verified |

### 1.7 Hold the subscription of this device

The page subscribed the browser, and the Sync worker holds the id the relay answered.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PUSH-021` | `FAIL` | Given a relay with push off, the page MUST NOT ask the browser for a subscription. | this spec section 3; `PUSH-006` | `ambre_app::switchboard::tests::the_page_subscribes_under_a_key_and_not_without_one` -- no key, no subscription | none | verified |
| `PUSH-022` | `POST` | A client MUST name its stored device on each socket it opens, after the token. | this spec section 3; `PUSH-008` | `ambre_sync::push::tests::a_stored_device_is_named_on_the_socket_and_a_refused_one_is_not` | none | verified |
| `PUSH-023` | `POST` | A sign-out MUST remove the subscription of its device before it revokes its tokens. | this spec section 3; `PUSH-007`; `SETTINGS-014` | `ambre_sync::push::tests::a_sign_out_removes_this_device_alone` -- the removal names the device, and `finish_sign_out` runs it before the revocation | none | verified |
| `PUSH-024` | `FRAME` | A sign-out MUST NOT remove the subscription of another device of the account. | this spec section 3; `PUSH-007` | `ambre_sync::push::tests::a_sign_out_removes_this_device_alone` -- one `DELETE`, of this device's id | none | verified |

* **Budget.** three rows of `ambre-spec-budgets.md` section 6: the member threshold of the default
  level, the subscriptions of one account, and the pushes the queue holds.
* **Boundary.** the relay learns the endpoint of each device, the levels and who a message names,
  as `ZK-016` bounds them. A push carries no payload, so the relay holds no key of a subscription.
* **Verification.** 30 `verified`, 1 `unimplemented`. The relay side runs on the database tier,
  and reads a post by its status alone. The service worker is held by a gate on its text.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The relay holds | Each user sees | Test |
|---|---|---|---|---|
| mentions Bob in a channel of 40 | closed every tab | Bob at the default mentions level | Bob's phone wakes (`PUSH-001`, `PUSH-014`) | `ambre_server::push::send::tests::a_message_wakes_the_offline_devices_whose_level_admits_it` |
| writes a plain message | holds a tab open | Bob at all | Bob's tab notifies, and no push goes (`PUSH-015`) | `ambre_server::push::send::tests::a_message_wakes_the_offline_devices_whose_level_admits_it` |
| edits a message | closed every tab | Bob at all | nothing (`PUSH-013`) | `ambre_server::ws::handler::message::push_route_tests::a_new_message_hands_the_worker_its_route_and_an_edit_hands_it_nothing` |

---

## 3. MODEL

**CRDT containers.** none. The relay keeps two tables of its own register.

**A device subscribes, in steps.**

1. The client asks the relay for its VAPID key. A relay without one answers that push is off
   (`PUSH-006`).
2. The browser subscribes under that key. The client hands the relay the endpoint alone.
3. The relay stores the endpoint under the caller when its host is a listed push service, over
   HTTPS on the default port (`PUSH-003`, `PUSH-005`). An account keeps a cap of devices, and a new
   one past it replaces the oldest (`PUSH-004`).
4. Each socket names the subscription of its device, and the relay records it as open in the
   ephemeral store (`PUSH-008`). The socket renews the claim at each membership sweep, so a dead
   instance leaves a device silent for one claim at most.

**A message wakes devices, in steps.**

1. The Sync worker sends a new message as a routed update. Its routing header names the members its
   sealed summary names, or the channel (`PUSH-002`, `PUSH-019`). Any other update travels
   unrouted (`PUSH-020`).
2. The relay stores and broadcasts the update. Then it hands the push worker one job, without
   waiting: a full queue drops the job (`PUSH-012`, `PUSH-016`).
3. The worker reads each device of the other members, with the level each member set
   (`PUSH-010`). A member who set none takes the default of the channel's size (`PUSH-001`).
4. It keeps the devices whose level the message wakes, and skips each one a socket holds open
   (`PUSH-014`, `PUSH-015`).
5. It posts an empty push to each, signed with the VAPID key. The topic is the channel, so a backlog
   collapses to one wake, and a mention is urgent. An answer of 404 or 410 drops the row
   (`PUSH-017`).

**The key.** `VAPID_PRIVATE_KEY` holds the P-256 scalar in hex, as the other seeds of the relay.
`VAPID_SUBJECT` names the operator's contact. The relay signs with ECDSA alone and derives no shared
secret (`ZK-004`). A development relay draws a key, which a restart replaces.

**Code.** `ambre_core::push` holds the level and the routing header. In `ambre-server`, `push/`
holds the endpoint list, the key and the worker. The rows live in `db/push.rs`, the online claims
in `redis_ops/push.rs`, and the routes in `routes/push.rs`.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| `GET /api/push/key` | the VAPID public key, or 404 when push is off |
| `POST /api/push/subscriptions` | stores the endpoint, and answers its id |
| `DELETE /api/push/subscriptions/{id}` | removes a subscription of the caller |
| `PUT /api/channels/{id}/push-level` | writes the relay's copy of the caller's level on a channel |
| the `PushDevice` frame of a socket | holds the named device online while the socket lives |
| the `Routed` frame of a socket | an update that adds a message, with its routing header |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A push carries no payload | a payload encrypted to the subscription (RFC 8291) | the relay would derive a shared secret with each browser, a capability `ZK-004` bans |
| The relay signs with the `p256` crate, ECDSA alone | the `web-push` crate | it encrypts a payload, and its `ece` dependency links OpenSSL, a C library the Rust-first pillar refuses |
| The relay posts to listed services alone | any HTTPS endpoint a browser hands it | a member could aim the relay at an internal host, a metadata address or another tenant |
| The open sockets live in the ephemeral store | the memory of each instance | a socket held by one instance must silence the push another instance sends |
| The routing header rides the frame | a field of the signed envelope | the relay would store and replay who a message named, which no later reader needs |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A Home Screen app on iOS is not ruled.** Safari pushes only to a site added to the Home Screen,
  with a manifest this client does not ship. A tab of Safari on iOS gets no push.
* **No browser test subscribes.** The registration and the subscription run in a real browser
  alone, and no belt test drives one yet.
* **No test reaches a real push service.** The post is read by its status, and a service that
  answers otherwise than RFC 8030 is not caught.

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
| :--- | :--- |
| What a notification shows, and when an open tab raises one | `5-Murmure/features/ambre-spec-murmure-notifications.md` |
| What the relay may learn of a push | `ambre-spec-zero-knowledge.md` (`ZK-016`) |
| Where the user's level lives on the client | `ambre-spec-user-settings.md` |
| Each figure of a cap | `ambre-spec-budgets.md` section 6 |
