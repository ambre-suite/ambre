# AMBRE -- FEATURE: DOCUMENT RESIDENCY

**Type:** Horizontal (framework)

> Which documents a client holds, in memory and on disk, and what a document it does not hold still
> costs. A user can belong to hundreds of documents that change at once. The client keeps the few
> it shows, and still knows where there is activity.

This document owns the two caches, the order of eviction and the light subscription. What an
application counts as activity, and which of its documents it pins, is that application's rule.

---

## 1. CONTRACT

The only mandatory read. Grammar and status values are normative in `ambre-spec-template.md`. The
prefix is `RESID`, and it belongs to this document alone.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `RESID-001` | `INV` | A document no view shows MUST leave memory once its view closes. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_logic::residency::tests::a_closed_document_reaches_the_store_then_leaves_memory` -- it closes the view of a document and finds no document left in the Logic state | none | verified |
| `RESID-002` | `INV` | The local store MUST stay within its byte budget. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_logic::store_ledger::tests::the_store_stays_within_its_budget` -- a copy past the budget is named for deletion and no longer counted | none | verified |
| `RESID-003` | `INV` | A document a view shows MUST NOT leave memory. | this spec section 3 | `ambre_logic::residency::tests::a_shown_document_never_leaves_memory` -- it closes one document and finds the one still shown in memory | none | verified |
| `RESID-004` | `INV` | A document not held in memory MUST cost only a light subscription: its key, its counters and its cursor. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_sync::light::tests::an_evicted_document_costs_only_a_light_subscription` -- it releases a document, finds its full session gone, and bounds the entry left by the budget row | none | verified |
| `RESID-005` | `INV` | The activity counters of a document not held in memory MUST come from the activity summaries alone. | this spec section 3; `SYNC-113` | `ambre_sync::light::tests::a_light_update_moves_its_counters_from_the_summary` -- the counters it reads back are the ones the sealed summaries name | none | verified |
| `RESID-020` | `INV` | The local store MUST be requested from the browser as persistent storage. | this spec section 3; `ambre-spec-launcher.md` | `ambre_belt::store::tests::the_local_store_is_asked_to_persist` -- browser tier: the store reads best-effort before the permission, and persistent once a document opens after it | none | verified |
| `RESID-025` | `INV` | Every row of the local store, a document copy and a draft alike, MUST be sealed under a key the device never stores. | this spec section 3; `ambre-spec-zero-knowledge.md`, `ZK-002`; `MURMURE-211` | `ambre_sync::local_store::tests::a_row_is_sealed_under_the_seed_and_opens_on_a_later_session` -- the stored bytes carry no plaintext and the same seed opens them on a later session, `ambre_sync::local_store::tests::without_a_session_the_store_is_locked` -- without a seed nothing is sealed or opened, `ambre_app::local_store::tests::a_copy_lands_sealed_and_one_that_does_not_open_leaves` -- a copy reaches the store only as the worker's sealed bytes | none | verified |
| `RESID-026` | `INV` | The key that seals the local store MUST NOT reach the UI thread. | this spec section 3; `ambre-spec-launcher.md`, `CHROME-044` | cargo-deny -- `deny.toml` lets only `ambre-sync` and `ambre-logic` declare `ambre-crypto`, so the page's crate cannot derive the key, and `ambre_app::vault::tests::a_seal_asks_the_worker_and_takes_its_answer` -- the page asks the worker for each seal and receives only sealed bytes | none | verified |
| `RESID-033` | `INV` | The seal of a document row MUST bind whether the row is the snapshot or a delta of that document, so a row served as the other kind does not open. | this spec section 3; `RESID-025`, `RESID-027` | `ambre_sync::local_store::tests::a_row_opens_as_the_kind_it_was_sealed_as` -- a snapshot row served as a delta and a delta row served as the snapshot do not open, and each opens as its own kind; `ambre_app::local_store::tests::a_copy_lands_sealed_and_one_that_does_not_open_leaves` -- the store seals a snapshot as a snapshot and a delta as a delta | none | verified |
| `RESID-035` | `INV` | A tag of the local store MUST be derived from the session's seed under a key apart from the seal key, the same for one label on every device, and apart for two labels or two seeds. | this spec section 3; `RESID-025`, `RESID-026` | `ambre_sync::local_store::tests::a_label_tags_alike_under_one_seed_and_apart_under_two` -- a user, a document and a contact of one identifier under two seeds; `ambre_sync::local_store::tests::without_a_session_the_store_is_locked` -- no seed, no tag | none | verified |
| `RESID-036` | `INV` | A row key of the local store MUST NOT name a user, a document, a channel or a contact. | this spec section 3; `RESID-035`; `audits/security-preaudit-workspace-2026-11-30-apps.md`, finding `W416` | type-level -- every method of `PersistenceStore` takes a tag, never an identifier; `ambre_app::local_store::tests::no_row_key_names_a_document_a_user_or_a_contact` -- browser tier: a copy, a delta, a session, an inviter, a log, the settings, a pin and a draft land, and no key names an identifier; `ambre_logic::store_rows::tests::a_record_names_its_document_in_its_plaintext` -- each record reads its document back from its plaintext; `::a_write_waits_behind_one_whose_tag_is_on_its_way` -- a write keeps its turn while its tag is asked | none | verified |
| `RESID-037` | `INV` | The rows of a user MUST sit in a database of that user alone, named by the tag of the user. | this spec section 3; `RESID-035`; `audits/security-preaudit-workspace-2026-11-30-apps.md`, finding `W417` | `ambre_logic::persistence::store::wasm_tests::a_second_account_reads_and_deletes_none_of_the_firsts_rows` -- browser tier: two user tags open two databases, and a copy, an inviter and a ledger row of the first are missing from the second | none | verified |
| `RESID-038` | `INV` | A pin MUST be sealed, keyed by the tag of its contact, with a seal bound to its kind and its tag. | this spec section 3; `ambre-spec-key-verification.md`; `audits/security-preaudit-workspace-2026-11-30-apps.md`, finding `W415` | `ambre_sync::local_store::tests::a_record_opens_at_its_kind_and_its_tag_alone` -- a pin served under another tag or as another record does not open; `ambre_app::local_store::tests::no_row_key_names_a_document_a_user_or_a_contact` -- browser tier: the pin lands under `pin:` and the tag of its contact, and its value holds no key in the clear | none | verified |
| `RESID-044` | `INV` | A session row MUST be sealed at the tag of its document, under a key that holds the tags of its document and of its session alone. | this spec section 3; `RESID-025`; `AUTHOR-028` | `ambre_logic::store_rows::tests::a_session_row_reads_back_as_its_peer_and_its_nonce` -- the PeerID and the nonce ride inside; `ambre_sync::local_store::tests::a_record_opens_at_its_kind_and_its_tag_alone` -- a row served as a session does not open as a pin; `ambre_logic::persistence::store::wasm_tests::sessions_are_kept_until_forgotten` -- wasm tier: the rows keyed by two tags, read back sealed, forgotten one by one | none | verified |

### 1.2 Evict a document

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `RESID-006` | `POST` | An evicted document MUST reach the local store before its memory is freed. | this spec section 3 | `ambre_logic::residency::tests::a_closed_document_reaches_the_store_then_leaves_memory` -- the snapshot write is queued before the release reaches Sync | none | verified |
| `RESID-055` | `POST` | A session row MUST be durable in the local store, or lost, before any later write of the page lands, save the pin of `RESID-056`. | this spec section 3; `RESID-044`; `AUTHOR-028`; `BUS-048` | `ambre_logic::seal_queue::tests::nothing_passes_a_session_row_on_its_way_to_the_store` -- the copy and the answer behind the row wait, sealed or not; `ambre_app::local_store::tests::a_created_document_is_answered_once_its_session_row_landed` -- wasm tier: no answer and no copy before the row; `ambre_belt::unsent::tests::a_board_drawn_on_as_it_was_made_opens_for_every_member` -- browser tier: what the launcher wrote reaches the other member | none | verified |
| `RESID-056` | `POST` | An inviter pin that an open proved MUST reach the local store before any copy the page still seals, save an erase of its document. | this spec section 3; `RESID-055`; `SYNC-238` | `ambre_logic::seal_queue::tests::a_proved_inviter_waits_for_no_other_row` -- a sealing copy and the erase of another document hold nothing back, and an erase of the same document goes first; `ambre_belt::prose::tests::an_invitee_reopens_from_the_list_on_the_pin_its_link_proved` -- browser tier: the invitee leaves the page as soon as the text shows, and opens it again with no link | none | verified |
| `RESID-007` | `POST` | Eviction MUST take a document its application marks immutable before any other. | this spec section 3 | `ambre_core::residency::tests::an_immutable_document_leaves_before_any_other` -- an immutable copy leaves before an older mutable one | none | verified |
| `RESID-008` | `POST` | Among the documents of one rank, eviction MUST take the least recently viewed first. | this spec section 3 | `ambre_core::residency::tests::the_least_recently_viewed_leaves_first` -- the order survives a restore; `ambre_logic::store_ledger::tests::a_reload_keeps_the_order_of_the_views` -- the ledger row round-trips; `ambre_logic::persistence::store::wasm_tests::ledger_rows_come_back_until_the_copy_leaves` -- wasm tier, a real browser database | none | verified |
| `RESID-009` | `FRAME` | Evicting a document MUST NOT drop a local change the relay has not acknowledged. | this spec section 3; `ambre-spec-sync.md` | `ambre_sync::light::tests::a_release_waits_for_the_echo_of_every_frame_sent` -- the full session stays while a sent frame waits on its echo, and leaves with it; `ambre_sync::light::tests::a_release_waits_on_every_frame_not_yet_sent` -- an update queued before the session, a creation in flight and a pending frame each hold the release, and another document's queue does not | none | verified |

### 1.3 Reopen an evicted document

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `RESID-010` | `POST` | A reopened document MUST start from its local snapshot and replay only the deltas after it. | this spec section 3; `ambre-spec-sequencer.md` | `ambre_logic::residency::tests::a_reopen_starts_from_the_local_copy` -- Sync opens only once the local copy landed, and the ledger resumes at the horizon; `ambre_sync::light::tests::a_reopen_resumes_after_the_horizon_it_holds` -- the open skips a relay snapshot that folds in nothing past the horizon | none | verified |
| `RESID-011` | `POST` | A reopened document MUST replace the counters its summaries produced with the counts it holds. | this spec section 3 | `ambre_logic::residency::tests::a_reopen_starts_from_the_local_copy` -- the reopen sends the badge back to empty counters | none | verified |
| `RESID-012` | `FAIL` | Given a local snapshot that fails to open, the client MUST fetch the document from the relay. | this spec section 3; `SYNC-012` | `ambre_logic::residency::tests::a_reopen_with_no_usable_copy_fetches_from_the_relay` -- a missing copy and a refused one each drop the light subscription before the open; `ambre_logic::standing_tests::a_refused_copy_gives_way_to_what_the_relay_serves` -- a boot copy, and a relay that serves a snapshot or deltas alone | none | verified |
| `RESID-053` | `FAIL` | Given a document this build cannot read, the client MUST take no edit of it, send nothing of it and leave the local copy as it was. | this spec section 3; `SCHEMA-008`; `SCHEMA-012`; `AUTHOR-025` | `ambre_logic::standing_tests::a_newer_document_the_relay_serves_is_refused_in_every_application` -- no edit, no snapshot, no verdict and no save leaves it, up to its close; `ambre_logic::standing_tests::bytes_no_engine_reads_from_the_relay_seal_the_document`; `ambre_logic::standing_tests::a_document_of_foreign_deltas_alone_is_sealed`; `ambre_logic::standing_tests::a_newer_copy_the_relay_knows_nothing_of_is_kept`; `ambre_logic::standing_tests::a_peer_that_moves_to_a_newer_version_seals_the_older_one` -- the edits made before stay on the device; `ambre_logic::standing_tests::a_refused_copy_gives_way_to_what_the_relay_serves`; `ambre_logic::standing_tests::a_sealed_document_reopens_once_it_can_be_read`; `ambre_logic::duplicate::tests::a_source_this_build_cannot_read_makes_no_copy` | none | verified |
| `RESID-054` | `FAIL` | Given a document sealed because the deltas of the relay wait, a boot copy that holds all they lack MUST open it again from that copy. | this spec section 3; `RESID-053`; `AUTHOR-025` | `ambre_logic::own_deltas_tests::a_copy_that_lands_after_the_refusal_opens_the_document` -- Prose, Trame and Toile, nothing written over the copy, then every operation shown and an edit that leaves; `::a_late_copy_that_shows_nothing_more_leaves_the_card` -- a damaged copy, and one that holds nothing the deltas lack | none | verified |
| `RESID-013` | `FRAME` | Reopening a document MUST NOT move its read cursor. | this spec section 3 | `ambre_logic::channels::tests::reopening_a_channel_leaves_its_read_cursor_where_it_was` -- a closed channel reopens with the cursors it had, and nothing marks it read | none | verified |

### 1.4 Count activity in the background

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `RESID-014` | `POST` | An update that carries a summary MUST advance the counters of its document. | this spec section 3; `SYNC-113` | `ambre_sync::light::tests::a_light_update_moves_its_counters_from_the_summary` -- a sealed update with a mention moves the content and mention counts by one | none | verified |
| `RESID-015` | `FAIL` | Given an update with no summary, the client MUST mark its document as active, with no count. | this spec section 3 | `ambre_sync::light::tests::a_light_update_with_no_summary_marks_activity_alone` -- an update with no summary, and one that does not open, each mark activity and count nothing | none | verified |
| `RESID-016` | `FRAME` | Counting activity MUST NOT load the document. | this spec section 3 | `ambre_sync::light::tests::a_light_update_moves_its_counters_from_the_summary` -- nothing but the counters reaches the Logic thread, and no full session appears | none | verified |
| `RESID-021` | `FRAME` | An update this user signed MUST NOT advance the counters of its document. | this spec section 3; `RESID-014` | `ambre_sync::light::tests::an_update_this_user_signed_counts_nothing` -- an update under the user's own key counts nothing, and another member's counts | none | verified |
| `RESID-022` | `POST` | A document the client never held MUST be counted after the last number the relay gave for it, with no replay of the deltas up to it. | this spec section 3; `RESID-014`; `SRV-222`; `SRV-223` | `ambre_sync::light::tests::a_channel_never_opened_is_watched_after_its_last_number` -- a segment asks for what follows its last number and a reconnection resumes there, a delta at it counts nothing and the next counts; `ambre_sync::light::tests::the_meta_of_a_channel_never_opened_is_watched_after_its_last_number` -- a `meta` with a listed last number asks for what follows it and resumes there; `ambre_logic::unopened::tests::a_channel_never_opened_is_watched_once_listed_and_answered` -- each segment reaches the watch with the last number the answer gave, its `meta` with the listing's | none | verified |
| `RESID-023` | `POST` | A rotation of a document held as a light subscription MUST give it the new key, and a document watched after under its key the same. | this spec section 3; `RESID-014`; `ambre-spec-key-rotation.md`, `SYNC-080` | `ambre_sync::light::tests::a_rotation_rekeys_a_channel_watched_unopened` -- a mention under the new key counts nothing before the rotation and one after it, the listed key follows, and a segment watched after counts under it | none | verified |
| `RESID-024` | `POST` | A frame sealed under a key a light subscription lacks MUST ask for the document's current key once per key, and the key taken MUST replay from that frame. | this spec section 3; `RESID-023`; `ambre-spec-key-rotation.md`, `SYNC-080` | `ambre_sync::light::tests::a_frame_under_a_missing_key_fetches_it_and_replays` -- two frames under a missing key mark activity and ask once, the key taken asks from the first again and both mentions count, a key already held replays nothing | none | verified |
| `RESID-028` | `FRAME` | A light subscription of a document the relay does not hold yet MUST NOT be subscribed on the socket. | this spec section 3; `RESID-004` | `ambre_sync::light::tests::a_local_document_released_is_never_subscribed` -- a local document released keeps its light subscription, and the socket neither replays nor subscribes it | none | verified |
| `RESID-029` | `POST` | Given a delta whose number passes the next one a light subscription expects, the client MUST ask the relay once for the deltas after its cursor. | this spec section 3; `RESID-014`; `ambre-spec-sequencer.md` | `ambre_sync::light::tests::a_lost_broadcast_is_asked_for_and_counted_once` -- a skipped number asks once after the cursor, a later number and the same one again ask nothing, and the holes kept stay at their bound | none | verified |
| `RESID-031` | `POST` | A delta that fills a hole of a light subscription MUST advance its counters once. | this spec section 3; `RESID-014`; `RESID-029` | `ambre_sync::light::tests::a_lost_broadcast_is_asked_for_and_counted_once` -- the replay counts each missing delta once and nothing else, and a hole split by a late delta counts each part once | none | verified |
| `RESID-030` | `FRAME` | A light subscription watched from the head MUST NOT ask for the deltas before its first number. | this spec section 3; `RESID-022`; `RESID-029` | `ambre_sync::light::tests::a_document_watched_from_the_head_asks_for_nothing_before_its_first_delta` -- a first delta at 500 asks nothing and counts, and a later skipped number asks after it | none | verified |
| `RESID-032` | `FAIL` | Given an update whose signer the walk of its log granted no writing role, a light subscription MUST count nothing of it; until that log walks, it MUST count a summary as activity alone. | this spec section 3; `RESID-014`; `SYNC-211` | `ambre_sync::light::tests::a_light_subscription_counts_the_summaries_of_writers_alone` -- an unwalked channel marks activity with no mention, a non-writer's summary counts nothing once the log walks, and a writer's summary counts its mention; `ambre_sync::light::tests::the_walk_of_a_meta_never_opened_counts_its_writers_alone` -- the answer of the walk reaches the light subscription, and a non-writer's summary counts nothing | none | verified |

### 1.5 Meet the browser quota

The browser can refuse a write before the local store reaches its own budget.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `RESID-017` | `POST` | A write the browser refuses for its quota MUST evict what the relay already holds from the local store, then retry once. | this spec section 3; `RESID-007`, `RESID-008` | `ambre_logic::store_ledger::tests::a_refused_write_frees_what_the_relay_holds_then_retries_once` -- the decision; `ambre_belt::store::tests::a_refused_write_evicts_what_the_relay_holds_then_retries` -- browser tier: a page script makes each store write abort with the quota error, since Chrome applies no driver-set quota to IndexedDB. The write is tried twice, and the copy of a document the relay holds is gone | none | verified |
| `RESID-018` | `FAIL` | Given a change the relay has not acknowledged that the browser still refuses to store, the client MUST stop taking local edits and warn the user until the change is sent or space frees. | this spec section 3 | `ambre_logic::residency::tests::a_full_store_pauses_editing_until_the_change_is_safe` -- one warning, an edit refused, then taken again once space frees or the relay acknowledges | none | verified |
| `RESID-019` | `FRAME` | Meeting the quota MUST NOT evict a change the relay has not acknowledged. | this spec section 3; `RESID-009` | `ambre_core::residency::tests::an_unsent_change_keeps_its_document`; `ambre_logic::store_ledger::tests::a_shown_or_unsent_copy_never_leaves` -- past the budget and under the quota alike; `ambre_sync::light::tests::a_release_waits_for_the_echo_of_every_frame_sent` -- the acknowledgement reaches the Logic thread only after the echo | none | verified |

### 1.6 Read back a sealed row

A row sealed under one session may meet another.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `RESID-027` | `FAIL` | Given a row that fails to open under the session's key, the client MUST drop it and treat its document as having no local copy. | this spec section 3; `RESID-012` | `ambre_sync::local_store::tests::a_row_that_does_not_open_answers_none_in_its_slot` -- a foreign, a moved and a clear row each answer `None` beside a row that opens, `ambre_app::local_store::tests::a_copy_lands_sealed_and_one_that_does_not_open_leaves` -- a copy with a row that fails is deleted and restores as empty | none | verified |
| `RESID-034` | `FAIL` | Given a document row sealed before its seal bound the kind, the client MUST NOT open it. | this spec section 3; `RESID-033`; `RESID-039` | `ambre_sync::local_store::tests::a_row_opens_as_the_kind_it_was_sealed_as` -- a row sealed under the earlier binding opens as neither a snapshot nor a delta | none | verified |

### 1.7 Sign in, and sign out

A browser profile may serve several accounts in turn.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `RESID-039` | `POST` | The open of a user's database MUST delete, unread, the database all users shared before. | this spec section 3; `RESID-037` | `ambre_logic::persistence::store::wasm_tests::the_shared_database_of_the_earlier_build_is_dropped_at_the_open` -- browser tier: a shared database with a row is gone once a user's database opened | none | verified |
| `RESID-040` | `FRAME` | A sign-in of a second account MUST NOT read or delete a row of the first account. | this spec section 3; `RESID-019`; `audits/security-preaudit-workspace-2026-11-30-apps.md`, finding `W417` | `ambre_app::local_store::tests::a_second_account_that_opens_a_shared_document_leaves_the_firsts_copy` -- browser tier: the second account reads back no copy of a document the first holds, and every row of the first stays as it was; `ambre_logic::persistence::store::wasm_tests::a_second_account_reads_and_deletes_none_of_the_firsts_rows` -- a delete in the second database leaves the first | none | verified |
| `RESID-041` | `POST` | A sign-in MUST resume the copies its user left on the device at an earlier sign-out. | this spec section 3; `CHROME-529` | `ambre_app::local_store::tests::the_home_counts_only_the_copies_of_the_account_signed_in` -- browser tier: two accounts in turn, and each later page of an account counts that account's copy alone | none | verified |
| `RESID-042` | `FRAME` | A page whose session names no user MUST NOT open the local store. | this spec section 3; `RESID-037` | structural -- `PersistLink::open` holds no store, and only `PersistLink::signed_in` starts the open of a user's database | none | verified |
| `RESID-045` | `FAIL` | Given a second account that signs in on a page whose store is open for another, the page MUST write nothing to any database until it loads again. | this spec section 3; `RESID-040` | structural -- `PersistLink::signed_in` drops the store of the page and closes it for good at a second user, so every write waiting for it goes | none | verified |
| `RESID-043` | `POST` | A sign-out MUST remove from the device store each key that names an account or a contact. | this spec section 3; `RESID-036` | `ambre_app::signin::tests::a_sign_out_forgets_the_user_and_boots_home_afresh` -- an embed choice keyed by an account and a host, and the volumes of a call keyed by member, are gone after the sign-out | none | verified |
| `RESID-051` | `POST` | A device that learns its account is deleted MUST erase the database of that user, and no other one. | this spec section 3; `RESID-037`; `ambre-spec-session.md`, `SRV-479` | `store_wasm_tests::the_store_of_a_deleted_account_is_erased` -- wasm tier, two users and an open connection; `ambre_belt::deletion::tests::an_account_goes_once_its_shared_document_has_another_owner` -- browser tier, two devices | none | verified |

### 1.8 Follow a document through the trash

An owner may delete a document that this device shows, holds or edited while offline.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `RESID-046` | `FAIL` | Given a document in the trash, the client MUST take no edit of it. | this spec section 3; `ambre-spec-server.md`, `SRV-454` | `ambre_logic::authorship_tests::an_edit_the_trash_caught_travels_after_the_restore` -- an edit after the word of the trash leaves the document unchanged | none | verified |
| `RESID-047` | `POST` | A restore MUST send each change that this device wrote and the relay lacks. | this spec section 3; `AUTHOR-028`; `ambre-spec-sync.md`, `SYNC-387` | `ambre_logic::authorship_tests::an_edit_the_trash_caught_travels_after_the_restore` -- the edit the delete caught leaves once the replay is done, under the nonce of the session that wrote it | none | verified |
| `RESID-048` | `FRAME` | The trash MUST NOT drop a change the local store lacks. | this spec section 3; `RESID-019` | `ambre_logic::authorship_tests::an_edit_the_trash_caught_travels_after_the_restore` -- the edit that waited in the send window reaches the store and not the relay, and the restore reads it back | none | verified |
| `RESID-049` | `FAIL` | Given a picture upload in flight, the trash MUST end it and write none of it later. | this spec section 3; `RESID-046` | `ambre_logic::dispatch::tests::the_trash_ends_a_picture_upload_in_flight` -- the import answers its failure, and the upload that lands after it leaves the document unchanged | none | verified |
| `RESID-050` | `FAIL` | Given a user removed from an open document, the client MUST take no edit of it and send none. | this spec section 3; `RESID-046`; `ambre-spec-sync.md`, `SYNC-160` | `ambre_logic::authorship_tests::a_removed_member_writes_no_more_of_an_open_document` -- an edit after the removal leaves the document unchanged and reaches no socket, and the removal of another member refuses nothing | none | verified |
| `RESID-052` | `FAIL` | Given a boot copy that lands after its document closed, the client MUST join it to the newer copy and never bring the document back from it. | this spec section 3; `RESID-006`; `RESID-010` | `ambre_logic::rebuilt_tests::a_late_boot_copy_takes_nothing_from_a_page_that_closed` -- a copy that lands before and during the reopen, each with a change no other copy has | none | verified |

* **Budget.** three rows of `ambre-spec-budgets.md section 6`: the documents in memory, the local
  store, and one light subscription. All three wait on a measure.
* **Boundary.** the summary rides inside the ciphertext (`SYNC-113`), so the relay learns nothing
  of it. The local store stays on the device, owned by the launcher (`ambre-spec-launcher.md`).
* **Verification.** 56 `verified`, by host tests on the Logic, Sync and ledger states. The browser
  tier holds the quota refusal, the persistent storage request and the database of each user.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | Bob's client holds | What Bob sees | Test |
|---|---|---|---|---|
| mentions Bob in a document Bob has not loaded | reads another document | a light subscription, and one more mention on its counter | a mention badge on that document (`RESID-014`) | `ambre_sync::light::tests::a_light_update_moves_its_counters_from_the_summary` |
| edits a document Bob closed an hour ago | opens thirty other documents | the old document in the local store, and a light subscription | nothing, until Bob reopens it from the local store (`RESID-010`) | `ambre_logic::residency::tests::a_reopen_starts_from_the_local_copy` |
| nothing | reads the document on screen while closing another | the document on screen, and no other | the document stays open (`RESID-003`) | `ambre_logic::residency::tests::a_shown_document_never_leaves_memory` |
| Mallory writes a summary that claims a mention, with no mention in the delta | opens the document | the counts the document holds | the false badge disappears on open (`RESID-011`) | `ambre_logic::residency::tests::a_reopen_starts_from_the_local_copy` |

---

## 3. MODEL

**CRDT containers.** none. Residency decides where a document lives, and reads none of it.

**Three tiers.**

| Tier | Holds | Bound |
|---|---|---|
| in memory | the Loro document and its full Sync state | the documents a view shows (`RESID-001`) |
| on disk | a local snapshot and the deltas after it | a byte budget, inside the browser quota (`RESID-002`) |
| light subscription | the key, the counters and the cursor | a few hundred bytes per document (`RESID-004`) |

**The activity summary.** The application that writes an update may add a summary, sealed with it
(`SYNC-113`).

```rust
pub struct ActivitySummary {
    pub kind: ActivityKind,              // Content, Reaction, Edit or Other
    pub mentions: Vec<Id<User>>,         // the users the update names
    pub mentions_all: MentionScope,      // Named, or All: every member, an `@channel`
    pub anchor: Option<ActivityAnchor>,  // an application key, for example a thread root
    pub call: Option<CallCue>,           // the cue of a call: its ring, a decline or its end
}
pub enum ActivityKind { Content, Reaction, Edit, Other }
pub enum MentionScope { Named, All }   // `define_flag!`: the seal keeps its flag bit
pub struct ActivityAnchor(Vec<u8>);     // opaque to the foundation, typed by the application
pub struct CallCue { pub call: Id<Call>, pub kind: CueKind, pub at: Instant<Authored> }
pub enum CueKind { Ring, Decline, End } // two bits of the flag byte; the call and the instant follow the anchor
```

A call cue lets a page ring for a call message of a channel it does not hold. The Sync worker
hands a cue of another member to the Logic thread beside the counters
(`5-Murmure/features/ambre-spec-murmure-calls.md section 3`, the ring).

`ActivityAnchor::new` bounds an anchor to `MAX_ANCHOR_LEN` bytes. Serde reads an anchor with no
bound, so the seal checks it again and drops one past the bound.

The Sync worker reads the summary with no Loro document and advances the counters (`RESID-014`).
A member can lie in a summary. The lie costs one false badge, and the document corrects it on open
(`RESID-011`).

**A summary counts from a writer alone** (`RESID-032`, audit `P23`). A light subscription keeps
the writers its last walk of the log granted. A viewer and the relay therefore inflate no mention
and ring no call. A channel never opened walks the log of its `meta` first. Until that walk
answers, a summary marks its document active and counts nothing else.

**A lost delta.** The relay numbers the deltas of a document one by one, so a light subscription
reads the number of each delta it receives. A number past the next one leaves a hole. The worker
asks the relay once for the deltas after the cursor it held before the hole (`RESID-029`).

A delta of the replay that fills the hole counts once, and every other delta of the replay was
read already (`RESID-031`). The subscription remembers `MAX_LIGHT_HOLES` holes at most, so its
entry stays within its budget row. A document watched from the head owes nothing before its first
delta, so that first number leaves no hole (`RESID-030`).

**Leaving memory, in steps.** Memory holds what a view shows, and nothing else (`RESID-001`,
`RESID-003`). When a view closes:

1. Write the document to the local store, then free the memory (`RESID-006`).
2. Sync keeps the full session while a frame it sent waits on its echo (`RESID-009`).
3. Sync then keeps a light subscription at the horizon the document held, so the counters still
   move (`RESID-004`).

**Eviction from the local store.** The order holds the local store within its budget:

1. Skip every document a view shows (`RESID-003`).
2. Take the documents the application marks immutable first, such as a final Murmure segment
   (`RESID-007`).
3. Within a rank, take the least recently viewed (`RESID-008`).

**A full browser quota.** Two kinds of data sit in the local store. What the relay already holds
is a copy: losing it costs a download. A change the relay has not acknowledged exists nowhere
else, so it is never evicted (`RESID-019`).

1. The client asks the browser for persistent storage, so the browser does not clear the store on
   its own (`RESID-020`).
2. A refused write evicts what the relay already holds, in the usual order, and retries once
   (`RESID-017`).
3. When even an unsent change cannot be stored, the client stops taking edits and warns the user.
   Editing resumes once the change is sent or space frees (`RESID-018`). No edit is accepted
   that could be lost.

**A reopen** starts from the local snapshot, replays the deltas after its horizon, and replaces the
counters with the counts it holds (`RESID-010`, `RESID-011`). Sync skips the relay's snapshot when
it folds in nothing past the horizon. A copy that is missing or refused drops the light
subscription, and the open fetches the whole document (`RESID-012`).

**A document this build cannot read** is sealed (`RESID-053`). What memory holds is then a blank page
or an older state, and not the document. An edit, a snapshot or a save would replace the good one
with it.

* A snapshot of the relay the schema gate refuses seals the document.
* A refused local copy waits for the relay. It seals the document when the relay brings nothing to
  show.
* So does a replay whose every delta waits on another build (`AUTHOR-025`).
* The page hears of a role that only reads. What the user wrote before stays on the device.
* The copy of the device may land after such a replay. When it holds all the deltas lack, the document
  opens again from it (`RESID-054`). It starts over, since a sealed document dropped what came since.
* A close keeps no horizon. The reopen reads the local copy, then the relay from its first delta.

**A boot copy that lands late** is older than the one the close wrote, so it never brings the
document back. It may hold a change never sent, so it joins the newer copy (`RESID-052`).

**A document in the trash.** The relay takes no write of it, so the client takes no edit of it
(`RESID-046`). A picture still on its way ends as a failed upload. The local copy stays, with each
change the relay lacks. A restore starts the open over from that copy, and the changes travel as
those of an earlier session do.

**A user removed from an open document** meets the same gate (`RESID-050`), and the page says so
(`CHROME-655`). What they wrote before stays on the device, and nothing sends it.

An erased document opens no more. What its user never sent stays on the device, and no path sends it. A new
document under the old identifier would come back to one member alone (`SYNC-381`).

**The ledger of the local store.** The Main thread counts what each write costs, by document. Logic
tells it which document a view shows and when the relay holds every change. Any write marks its
document unsent, and only that acknowledgement clears it. One row per document keeps its bytes,
its last view, its flags and the account whose session sealed the copy. A reload restores the order
(`RESID-008`), and the launcher counts a copy for its account alone (`CHROME-529`).

**At rest.** Every content row is sealed: snapshots, deltas and drafts. The key derives from the
session's master seed and is never written down (`RESID-025`). The Sync worker seals and opens on
request over the service plane, so the Main thread moves sealed bytes it cannot read
(`RESID-026`). A row that fails to open deletes its copy, which then counts as missing
(`RESID-027`).

**One database per user.** Each user keeps a database of its own on the device. Its name is
`ambre-store-` and the hex digits of the tag of the user (`RESID-037`). The Sync worker derives
each tag from the session's seed, under a key apart from the seal key (`RESID-035`). So the Main
thread opens the store only once a session names its user (`RESID-042`).

A signed-out page reads no store, and a cold boot offline opens no local copy. That is the
accepted cost of a key never stored.

**Row keys name no identifier.** Inside a user's database, a row key holds the tag of its
document or its contact, never the identifier (`RESID-036`). A draft is keyed by the tag of the
composer's key, which names a channel and a thread. A record a boot reads back seals its document
into its plaintext. Such are the ledger row, the inviter (`SYNC-238`), the log (`SYNC-290`) and
the settings. The Main thread keeps each tag for the page, and a write waits for its tag
behind every write before it.

A session row keeps a PeerID and a nonce. A PeerID is a lasting pseudonym, so the row is sealed
under the tag of its document. Its key holds that tag and the tag of the session (`RESID-044`).

The row lands first (`RESID-055`). A copy with no row for the session that wrote it can send
nothing of that session, and every member then waits for it.

**Pins.** The keys pinned for a contact sit under the tag of that contact, sealed (`RESID-038`).
The seal binds the kind of the record and its tag. A pin served under another contact, or as an
inviter, does not open. A row planted in the profile opens as nothing (audit `W415`).

**A deleted account.** Its copies open under no later sign-in, so the device erases the database of
that user (`RESID-051`). It empties each store first, then deletes the database. Another tab can hold
the database open and block the delete, so the next boot deletes it again. A device that is offline
erases nothing before it learns of the deletion.

**Sign-out, and a second account.** A sign-out closes the user's database and keeps it, so the
next sign-in of that user resumes its copies, pins, records and drafts (`RESID-041`,
`MURMURE-216`). A sign-out deletes no row. A second account
opens its own database, so it reads, replaces and deletes none of the first's rows (`RESID-040`,
audit `W417`). The next person on the profile reads no account, document or contact in a name or
a key (audit `W416`). That person still reads how many databases the profile holds, their sizes
and the time of each write.

**The store before this one.** Every user once shared one database, `ambre-persistence`, keyed by
identifiers. The open of a user's database deletes it, unread (`RESID-039`). An unsent edit it
held is lost, and a reopen fetches each document from the relay. A document row sealed before
its seal bound the kind opens nowhere (`RESID-034`).

**Code.** `ambre_core::activity` holds the summary and the counters. `ambre_sync::light` holds the
light subscription, and `ambre_logic::residency` the close and the reopen. `ambre_core::residency`
holds the eviction order, and `ambre_logic::store_ledger` the budget and the quota decision.
`ambre_logic::store_rows` holds the plaintext of each record and the queue that waits for a tag.
The launcher's `local_store` performs them on the browser database it opens.

---

## 4. SURFACE

Residency has no control of its own.

| Trigger | Behaviour |
|---|---|
| a document leaves the screen | it reaches the local store and leaves memory, and its badge keeps moving |
| a document comes back on screen | it reopens from the local store, and its badge clears |
| the local store past its budget | the least recently viewed copy that no view shows leaves the store |
| an update arrives for a document not held | its badge moves, and nothing loads |
| the browser refuses a write for its quota | older copies leave the local store; past that, editing pauses with a warning until the unsent changes reach the relay |
| the user signs out | the user's database stays on the device, and the next sign-in of that user reads it back |
| another account signs in on the same browser | it opens a database of its own, and reads nothing of the first |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| Memory holds what a view shows | a memory cache within a byte budget | a closed document reopens from the local store in one read, and a cache buys little for a budget no one has measured |
| A byte budget for the local store | a cap on the number of documents | documents differ in size by orders of magnitude, so a count holds no byte budget |
| Counters from a sealed summary | decoding each background delta | a Loro delta decodes only against its document, so every active document would stay in memory |
| Counters from a sealed summary | a wire message kind the relay reads | one more field outside the `ZK-007` set, for a count the client computes itself |
| A light subscription | the full Sync state for every document | the full state runs up to 1 MB, and hundreds of documents break the memory budget |
| Immutable documents leave first | least recently viewed alone | an immutable document reloads with no loss, so it is the cheapest to drop |
| A refused write evicts, then retries | stopping the document | the relay holds every acknowledged change, so losing the local copy costs a download, never data |
| Editing pauses when an unsent change cannot be stored | keeping the change in memory alone | a reload or a closed tab offline would lose it, and the user would never know |
| A sealed row binds its document and its kind | a version in its associated data, so an old row served again does not open | a party that writes the profile's storage can delete any row, and an old row served again only takes the copy back to a state the relay brings forward at the next open. A version would need a counter that party cannot write, which the browser does not offer. Audit `W434` named the replay |

---

## 6. NOT BUILT, AND NOT YET RULED

* **No application marks a document immutable yet.** The order takes such a document first, and
  Murmure will mark its final segments.
* **No application writes a summary yet.** Every update counts as activity alone, until an
  application writes summaries with its own messages.
* **A delta that outruns a replay asks again.** A live delta can arrive before the answer to a
  replay ask, and leave a hole that replay already covers. The worker asks once more, one replay
  window later, and the second replay counts nothing new. No budget row bounds that traffic yet.
* **A hole the relay never fills stays.** A delta lost for good never arrives, and the hole leaves
  only once `MAX_LIGHT_HOLES` newer holes push it out.
* **A light subscription trusts the relay for its writers and its key.** A channel never opened
  walks no log under the checks of an open. So the relay can forge its unread and mention
  counters and a ring (audit `W612` of `audits/security-preaudit-workspace-2026-11-30-relay.md`). No
  content leaks: a counter reads a sealed summary, and an open runs every check. The answer is
  written here and not built: a light walk of `meta` under the checks of an open, and a cap read
  when counting.
* **A row of the local store binds its document alone.** A script that writes the browser
  database of the origin can put an older row of a document in the place of a newer one. That
  row opens (audit `W635` of `audits/security-preaudit-workspace-2026-11-30-relay.md`). The
  store keeps one row per document, so no delta row stands in for a snapshot. A rollback opens
  a stale copy, which the replay of the relay then brings forward. The answer is written here
  and not built: the horizon of the row in its additional data.
* **A removed user is not told what was left unsent.** The text typed just before the removal stays on
  the page and on the device (`RESID-050`), and the notice does not name it. Logic knows its own send
  window alone, and Sync holds the rest. So an exact notice needs a new field in each message
  between Sync, Logic and the page.
* **The three budgets are not measured.** The figures in `ambre-spec-budgets.md section 6` are
  estimates, marked as such.

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| How the summary is sealed, and where it sits in the payload | `ambre-spec-sealed-envelope.md` |
| What each application writes in a summary, and what it pins | the application |
| How a reopened document replays the deltas after its snapshot | `ambre-spec-sequencer.md` |
| Where the local store lives, and on which thread | `ambre-spec-launcher.md`, `ambre-spec-architecture.md` |
| What the memory budgets are | `ambre-spec-budgets.md` |
