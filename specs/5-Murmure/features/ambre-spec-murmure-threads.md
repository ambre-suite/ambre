# AMBRE -- FEATURE: MURMURE THREADS
**Type:** Vertical (feature)

> A member replies to a message, and the replies gather in a thread beside the channel. The root
> shows how many replies it has, even when nobody opened the thread.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `MURMURE`, shared with
`ambre-spec-murmure-schema.md` and every feature of this application.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-105` | `INV` | The replies to a message MUST live in one thread document per root message. | this spec section 3; `ambre-spec-murmure-schema.md section 2`; `SRV-213` | `ambre_murmure::logic::thread_tests::every_reply_to_a_root_writes_its_one_thread_document` -- a first reply creates the thread, later ones write it, and another root has its own; `::a_failed_link_drops_the_own_thread_and_a_locked_root_waits` -- a failed link drops the thread, and a locked root waits for its amendments; `ambre_logic::channels::tests::a_first_reply_waits_for_the_thread_it_creates` -- the reply leaves for the thread once it went up whole | none | verified |
| `MURMURE-106` | `INV` | The reply count and the last replier of a root MUST be read from its thread document. | this spec section 3 | `ambre_murmure::logic::thread_tests::the_root_reads_its_reply_count_and_last_replier_from_its_thread` -- a deleted reply aside, and a peer without the thread reads none; `ambre_logic::channels::tests::a_first_reply_waits_for_the_thread_it_creates` -- the root's head counts the reply; `::a_root_another_member_threaded_opens_its_thread` -- a member who did not link the thread opens it and reads its replies | none | verified |
| `MURMURE-108` | `CONC` | Two peers sending the first reply at once MUST converge on one thread document. | this spec section 3; `ambre-spec-murmure-schema.md section 6`; `SRV-214` | `ambre_murmure::logic::thread_tests::two_first_replies_converge_on_the_thread_the_relay_linked` -- the loser drops its own, and both roots name one document; `ambre_logic::channels::tests::a_lost_or_failed_thread_link_moves_the_reply_to_another_document` -- the reply waits on the winner, and a failed link creates again | none | verified |
| `MURMURE-261` | `INV` | A mention in a reply MUST count on the channel of its thread. | this spec section 3; `MURMURE-233` | `ambre_murmure::logic::thread_tests::a_mention_in_a_held_thread_counts_past_its_read_cursor` -- a reply naming me counts past my cursor, never at it; `ambre_logic::channels::tests::a_mention_in_a_held_thread_counts_on_its_open_channel` -- the mention marks the open channel, unread unmoved; `::a_mention_in_a_watched_thread_counts_on_its_channel` -- a watched thread marks its open and its closed channel | none | verified |
| `MURMURE-532` | `OBS` | A reply also sent to the channel MUST read, in the channel, a line saying it was sent in a thread. | this spec section 3; `MURMURE-109` | `ambre_murmure::ui::list::messages::tests::a_reply_sent_to_the_channel_too_names_its_thread` -- the line under the copy, which a screen reader hears after the text | none | verified |
| `MURMURE-290` | `INV` | A followed thread MUST stay in the Threads view until the user unfollows it, never leaving on a delay. | this spec section 3 | not built | unbuilt -- lands with the `Followed threads` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-891` | `OBS` | A root MUST show no thread until the Sync worker vouched for a link receipt of that thread, under the link key of this client. | this spec section 3, a thread vouched for; `MURMURE-733`; `ambre-spec-membership.md`, `SYNC-372`; `ambre-spec-sequencer.md`, `SRV-363`, the role the relay checks at the registration it signs | `ambre_logic::channels::tests::a_root_shows_its_thread_only_once_a_receipt_vouched_for_it` -- the view asks the check with the receipt of the link, shows the root bare, and shows the thread once the verdict comes, while the document names it all along | none | verified |

### 1.2 Reply in a thread

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-107` | `POST` | The first reply to a message whose `thread` field is absent MUST set it to the thread document. | this spec section 3 | `ambre_murmure::logic::thread_tests::the_link_sets_the_root_thread_field_and_nothing_else` -- the link writes the field, and a second link writes nothing | none | verified |
| `MURMURE-109` | `POST` | A reply also sent to the channel MUST write a copy in the active segment that names its thread. | this spec section 3 | `ambre_murmure::logic::thread_tests::a_reply_also_sent_to_the_channel_writes_a_copy_naming_its_thread` -- the copy reads the reply's text and its thread; `ambre_logic::channels::tests::a_first_reply_waits_for_the_thread_it_creates` -- the copy leaves under the active segment; `ambre_murmure::logic::thread_tests::a_reply_to_its_thread_alone_needs_no_active_session` -- before the active segment's PeerID lands, a thread-only reply leaves and a copy waits | none | verified |
| `MURMURE-858` | `POST` | A reply also sent to the channel MUST carry its files in its copy. | this spec section 3; `MURMURE-109`; `features/ambre-spec-murmure-attachments.md`, `MURMURE-857` | `ambre_murmure::logic::attachment_tests::a_reply_and_its_copy_carry_their_files_by_their_address` -- the copy names its thread and holds the reply's files; `ambre_logic::channels::tests::a_reply_carries_its_file_and_its_delete_erases_it` -- the copy the Logic thread writes carries the file; `ambre_murmure::ui::view::state::tests::a_file_handed_to_the_thread_uploads_and_its_reply_carries_it` -- a reply with the box checked asks the copy with its file | none | verified |
| `MURMURE-588` | `POST` | A reply one member sends in a thread MUST reach the thread of every other member who opens it. | this spec section 3; `MURMURE-106` | `ambre_belt::murmure::tests::a_thread_reply_reaches_the_other_member` -- in the browser tier, the other member's thread reads the reply with its author; `ambre_logic::channels::tests::a_root_names_its_own_thread_once_the_thread_went_up` -- the root names the thread only after the thread and its reply leave | none | verified |
| `MURMURE-110` | `FRAME` | Replying MUST NOT change the root message beyond its `thread` field and the link receipt beside it (`MURMURE-732`). | this spec section 3 | `ambre_murmure::logic::thread_tests::the_link_sets_the_root_thread_field_and_nothing_else` -- the delta of the link holds one operation, on that field | none | verified |
| `MURMURE-484` | `POST` | The first reply to a message of a locked segment MUST record its thread in the amendments of that segment. | this spec section 3; `MURMURE-013` | `ambre_murmure::logic::amending_tests::a_thread_of_a_locked_root_is_recorded_in_its_amendments` -- the reply waits for the amendments, which record the thread; `::another_member_finds_the_thread_of_a_locked_root` -- a second member reads the record and opens the thread; `::a_thread_record_outside_the_rule_is_refused` -- the check refuses a foreign key, a second thread, a bad value and a removal; `::a_fold_carries_the_thread_of_a_locked_root` -- the fold writes the root's field; `ambre_logic::channels::tests::a_reply_to_a_locked_root_waits_for_its_amendments` -- the link leaves under the amendments | none | verified |
| `MURMURE-732` | `POST` | The first link of a thread MUST write the relay's link receipt beside the `thread` field of its root in the same delta, or beside the record of its thread in the amendments of a locked segment. | this spec section 3; `MURMURE-107`, `MURMURE-484`; `ambre-spec-sequencer.md`, `SRV-363` | `ambre_murmure::logic::thread_tests::a_link_writes_its_receipt_with_the_thread_field_alone` -- the delta that names the thread carries the receipt; `ambre_murmure::logic::amending_tests::a_locked_record_carries_its_receipt_and_a_fold_keeps_it` -- the record of a locked root carries it; `ambre_logic::channels::tests::a_reply_to_a_locked_root_waits_for_its_amendments` -- the receipt the relay answers waits with the root until the thread went up, then rides with the record | none | verified |
| `MURMURE-733` | `POST` | The check MUST accept a link receipt that another member writes on a root or in the amendments only while the root names no thread before that delta, and only a receipt that reads as a signature. | this spec section 3; `MURMURE-255`, `MURMURE-732` | `ambre_murmure::logic::thread_tests::a_link_writes_its_receipt_with_the_thread_field_alone` -- a receipt with the thread field passes, and a receipt on a named root or one that is no signature is refused with its delta; `ambre_murmure::logic::amending_tests::a_locked_record_carries_its_receipt_and_a_fold_keeps_it` -- the same in the amendments | none | verified |
| `MURMURE-734` | `POST` | A removal MUST name, with its thread, each link receipt that the roots and the amendments of the channel hold. | this spec section 3; `MURMURE-732`; `ambre-spec-membership.md`, `SYNC-321`, `SYNC-330` | `ambre_murmure::logic::thread_tests::a_link_writes_its_receipt_with_the_thread_field_alone` -- the read of a removal names the receipt with its thread; `ambre_murmure::logic::amending_tests::a_locked_record_carries_its_receipt_and_a_fold_keeps_it` -- the amendments yield the receipt with the thread they record | none | verified |
| `MURMURE-735` | `POST` | A fold MUST carry the link receipt of a recorded thread into its root, beside the thread. | this spec section 3; `MURMURE-484`, `MURMURE-732` | `ambre_murmure::logic::amending_tests::a_locked_record_carries_its_receipt_and_a_fold_keeps_it` -- after the fold, the segment holds the receipt beside the thread | none | verified |
| `MURMURE-737` | `POST` | Given a removal whose census set threads apart (`SYNC-333`), the view MUST ask the owner, in one question that names each of those threads, whether to erase them. | this spec section 3; `ambre-spec-membership.md`, `SYNC-333` | `ambre_logic::channels::tests::a_confirmed_erasure_runs_the_revoke_again_with_its_threads_alone` -- the threads set apart reach the view; `ambre_murmure::tests::chrome_relay::the_unproven_threads_question_erases_on_erase_and_keeps_on_keep` -- the question opens and names each thread | none | verified |
| `MURMURE-738` | `POST` | Erase MUST run each removal the census set apart again, with the erasure of the threads it set apart that the owner confirmed, and of no other. Keep MUST send nothing. | this spec section 3; `MURMURE-737`; `ambre-spec-membership.md`, `SYNC-333` | `ambre_logic::channels::tests::a_confirmed_erasure_runs_the_revoke_again_with_its_threads_alone` -- a confirmation of no thread set apart runs nothing, and one that names a thread past them runs the revoke again under its id, erasing the thread set apart alone; `ambre_murmure::tests::chrome_relay::the_unproven_threads_question_erases_on_erase_and_keeps_on_keep` -- Keep sends nothing, and Erase sends the erasure of the named threads once | none | verified |
| `MURMURE-739` | `POST` | The check MUST accept a fresh link receipt only under the key of its writer and of a thread the document names. It MUST refuse a value that reads as no signature, and any removal. | this spec section 3, a fresh receipt; `MURMURE-733`; `ambre-spec-budgets.md section 6`, the fresh link receipts row | `ambre_murmure::logic::thread_tests::a_member_adds_a_fresh_receipt_under_their_own_key_alone` -- each member adds one beside the first receipt, and a removal names all three. An entry under another member's key, of a thread no root names, of no signature, under another spelling, or removed, is refused with its delta; `ambre_murmure::logic::amending_tests::a_fresh_receipt_of_a_locked_root_rides_in_the_amendments_and_a_fold_keeps_it` -- the same in the amendments | none | verified |
| `MURMURE-740` | `POST` | A fold MUST carry each fresh link receipt of the amendments into its segment. | this spec section 3, a fresh receipt; `MURMURE-735`, `MURMURE-739` | `ambre_murmure::logic::amending_tests::a_fresh_receipt_of_a_locked_root_rides_in_the_amendments_and_a_fold_keeps_it` -- after the fold, the segment yields the first receipt and the fresh one | none | verified |
| `MURMURE-741` | `POST` | Given a reply in a thread its root names, the client MUST hand the Sync worker every receipt the root holds. It MUST write a receipt the Sync worker answers for that root under its own key, unless the root holds it. | this spec section 3, a fresh receipt; `MURMURE-739`; `ambre-spec-membership.md`, `SYNC-334` | `ambre_logic::channels::tests::a_reply_in_a_named_thread_asks_a_fresh_receipt_and_writes_it` -- a first reply asks nothing, and a later one hands the first receipt. The answer leaves in a delta of the root's segment, and the next reply hands both; `ambre_murmure::logic::thread_tests::a_member_adds_a_fresh_receipt_under_their_own_key_alone` -- a receipt the root holds, or one of a thread it does not name, takes no entry | none | verified |
| `MURMURE-485` | `POST` | An edit, a delete or a reaction on a reply MUST write in its thread document. | this spec section 3; `MURMURE-084`, `MURMURE-091` | `ambre_murmure::logic::thread_tests::an_edit_a_reaction_and_a_delete_on_a_reply_write_in_its_thread` -- each change writes the thread, and a delete leaves the count; `::another_member_reacts_to_a_reply_and_never_edits_it` -- the check takes a reaction, and an edit is refused; `ambre_logic::channels::tests::a_change_on_a_reply_leaves_for_its_thread` -- each change leaves under the thread | none | verified |
| `MURMURE-538` | `POST` | An edit of a reply also sent to the channel MUST write the same edit to its copy. | this spec section 3; `MURMURE-109`; `MURMURE-084` | `ambre_logic::channels::tests::a_copy_follows_the_edit_and_the_delete_of_its_reply` -- the edit leaves under the thread, then under the copy's segment, where the copy reads it; `ambre_murmure::logic::thread_tests::a_copy_is_found_from_its_reply` -- the copy is found from its reply, a copy another member writes in its name is not, and a reply sent alone has none | none | verified |
| `MURMURE-539` | `POST` | A delete of a reply also sent to the channel MUST delete its copy too. | this spec section 3; `MURMURE-109`; `MURMURE-087` | `ambre_logic::channels::tests::a_copy_follows_the_edit_and_the_delete_of_its_reply` -- the copy reads deleted and empty, and a reaction stayed on the reply | none | verified |
| `MURMURE-533` | `POST` | The reply action on a reply also sent to the channel MUST open the thread it was sent in, at its root. | this spec section 3; `MURMURE-109` | `ambre_murmure::ui::view::state::tests::the_reply_on_a_copy_opens_its_thread` -- the copy under the pointer names the root its list holds; `ambre_murmure::ui::commands::registry::tests::the_reply_on_a_copy_opens_the_thread_it_came_from` -- that root's thread opens, never one of the copy's own | none | verified |
| `MURMURE-545` | `POST` | The reply action on a copy whose root lies in no loaded segment MUST load the segments down to the root's, then open its thread at its root. | this spec section 3; `MURMURE-533`; `MURMURE-023` | `ambre_murmure::logic::thread_tests::the_reply_on_a_far_copy_loads_down_to_its_root` -- a probe reads the header, the segments load one at a time, and the root is found; `ambre_logic::channels::tests::the_reply_on_a_far_copy_loads_its_root_then_names_it` -- the probe is closed, the segment opens, and the view is told the root; `ambre_murmure::ui::commands::registry::tests::the_reply_on_a_copy_opens_the_thread_it_came_from` -- such a copy asks Logic to seek its root; `ambre_murmure::tests::chrome_relay::a_root_found_opens_its_thread_in_the_channel_shown` -- the found root opens its thread in the channel still shown | none | verified |
| `MURMURE-941` | `POST` | A click or a tap on the thread summary of a root, or on the line a copy carries, MUST do what the reply action of that message does. | this spec section 3, the pane; `MURMURE-533`, `MURMURE-545`; `MURMURE-742` | `ambre_murmure::ui::view::state::tests::a_click_on_the_reply_count_opens_the_thread` -- a click on either line opens the thread at its root, and one beside the words or on the body opens nothing; `ambre_murmure::ui::view::state::tests::a_tap_on_the_reply_count_opens_the_thread` -- a finger does the same; `ambre_murmure::ui::view::state::tests::a_click_on_the_line_of_a_far_copy_seeks_its_root` -- a root not loaded is sought, and the pane stays | none | verified |
| `MURMURE-546` | `FRAME` | Seeking the root of a copy MUST NOT load a segment older than the one its thread's header names. | this spec section 3; `MURMURE-545` | `ambre_murmure::logic::thread_tests::the_reply_on_a_far_copy_loads_down_to_its_root` -- the seek stops at the named segment, and a found root ends it; `::a_seek_ends_on_what_it_cannot_follow` -- a named segment without the root asks nothing older | none | verified |
| `MURMURE-547` | `FAIL` | Given a thread whose header names no segment `meta` lists, or a segment on the way that fails, the seek MUST end with no thread opened. | this spec section 3; `MURMURE-545`; `MURMURE-221` | `ambre_murmure::logic::thread_tests::a_seek_ends_on_what_it_cannot_follow` -- an unlisted segment, a failed segment, a failed probe and a missing root each end it; `ambre_logic::channels::tests::the_reply_on_a_far_copy_loads_its_root_then_names_it` -- a probe that fails asks nothing more; `ambre_murmure::logic::thread_tests::a_failed_probe_of_another_thread_leaves_the_seek_waiting` -- only the failure of the seek's own probe ends it | none | verified |
| `MURMURE-548` | `FAIL` | Given a seek that ends with no root, the client MUST tell the user once that the thread cannot open. | this spec section 3; `MURMURE-547` | `ambre_murmure::logic::thread_tests::a_seek_ends_on_what_it_cannot_follow` -- each end of a seek steps lost once, then nothing; `ambre_logic::channels::tests::the_reply_on_a_far_copy_loads_its_root_then_names_it` -- a failed probe tells the view once; `ambre_murmure::tests::chrome_relay::a_root_lost_tells_the_user_the_thread_cannot_open` -- one toast says so, and the pane stays | none | verified |

### 1.3 Follow a thread that is not open

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-111` | `POST` | A client MUST reload the head of a thread when the relay signals activity on it and its root is on screen. | this spec section 3; `SRV-161` | `ambre_logic::channels::tests::a_root_another_member_threaded_opens_its_thread` -- a root on screen opens its thread, which reads each new reply; `ambre_murmure::logic::thread_tests::the_root_reads_its_reply_count_and_last_replier_from_its_thread` -- the head reads the thread held; `ambre_sync::light::tests::a_thread_signal_reaches_logic_only_for_a_thread_not_held` -- a held thread takes its deltas, never the signal | none | verified |
| `MURMURE-260` | `POST` | An activity signal on a thread MUST make the client fetch the summaries of its new deltas, with no document loaded. | this spec section 3; `RESID-014`, `SRV-161` | `ambre_sync::light::tests::a_watched_thread_counts_after_its_read_cursor` -- the light subscription asks the deltas past the cursor and reads their summaries; `ambre_logic::channels::tests::a_signalled_thread_is_watched_from_its_read_cursor` -- a signal watches the thread from its cursor, once its channel is known | none | verified |
| `MURMURE-112` | `FRAME` | An activity signal MUST NOT load a thread whose root is off screen. | this spec section 3; `RESID-016` | `ambre_logic::channels::tests::a_signalled_thread_is_watched_from_its_read_cursor` -- the signal opens no document, only a watch; `::a_signal_on_a_held_thread_or_an_unopened_channel_watches_nothing` -- a held thread and an unopened channel ask nothing | none | verified |

### 1.4 Follow a thread

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-291` | `POST` | Writing the root, replying, or being mentioned in a thread MUST follow it. | this spec section 3; `SETTINGS-004` | not built | unbuilt -- lands with the `Followed threads` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-292` | `POST` | The Threads view MUST list every followed thread with unread replies, newest first. | this spec section 3; `MURMURE-260` | not built | unbuilt -- lands with the `Followed threads` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-293` | `POST` | Marking a thread read MUST move its read cursor to its last reply. | this spec section 3; `MURMURE-114` | `ambre_logic::channels::tests::marking_a_thread_read_moves_its_cursor_to_its_last_reply` -- the cursor takes the last reply delivered, the mention stops counting, and a thread not held moves nothing; `ambre_sync::updates::tests::a_read_reaches_the_last_update_delivered_and_no_further` -- the number the worker sends stops at what it delivered | none | verified |
| `MURMURE-497` | `POST` | Showing the last reply of a thread MUST mark the thread read. | this spec section 3; `MURMURE-293`; `MURMURE-115` | `ambre_murmure::ui::list::messages::tests::a_drawn_last_reply_marks_the_thread_read_once` -- each new last reply drawn marks the thread read once, apart from its channel; `ambre_murmure::ui::view::state::tests::the_thread_region_shows_the_thread_through_the_same_list` -- the thread's region sends it once its last reply paints, on a recording surface | none | verified |
| `MURMURE-294` | `POST` | Unfollowing a thread MUST remove it from the Threads view and from the user settings. | this spec section 3 | not built | unbuilt -- lands with the `Followed threads` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-415` | `FAIL` | Given a followed thread whose document expired, the client MUST drop it from the Threads view and from the user settings. | this spec section 3; `SRV-156` | not built | unbuilt -- lands with the `Followed threads` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-295` | `FRAME` | Following a thread MUST NOT subscribe the client to it. | this spec section 3; `MURMURE-112` | not built | unbuilt -- lands with the `Followed threads` Story (`ambre-roadmap.md` E5) | unimplemented |

### 1.5 Read a thread

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-806` | `OBS` | An open thread MUST show its root at the head of its replies: its header, its body and its files, with no reaction and no summary of the thread. | this spec section 3, the pane; `features/ambre-spec-murmure-layout.md section 3`, the thread pane | `ambre_murmure::ui::paint::painter::look_tests::a_thread_heads_its_replies_with_its_root_and_their_count` -- the root above the replies, no count in the accent, one avatar for the reply's author, and a thread with no reply listed showing its root alone | none | verified |
| `MURMURE-807` | `OBS` | Under the root, a divider MUST count the replies of the thread, in place of the day divider of the first reply. | this spec section 3, the pane; `MURMURE-106`; `MURMURE-749` | `ambre_murmure::ui::paint::painter::look_tests::a_thread_heads_its_replies_with_its_root_and_their_count` -- one faint label, `2 replies`, between the root and the first reply, and no day | none | verified |
| `MURMURE-915` | `OBS` | An open thread MUST draw the unread line above its first unread reply, and hold it while the thread stays on screen. | this spec section 3, reading a thread; `MURMURE-914`; `MURMURE-497`; `features/ambre-spec-murmure-message-list.md`, `MURMURE-184` | `ambre_murmure::ui::list::messages::tests::the_unread_line_of_a_thread_holds_while_the_thread_stays_on_screen` -- the line keeps the first reply known while the thread stays on screen, apart from its channel, and a channel left forgets it; `ambre_murmure::ui::view::state::tests::the_unread_line_of_a_thread_stays_after_the_thread_is_marked_read` -- the thread region paints the line, marks the thread read and still paints it, and a thread reopened all read paints none | none | verified |

### 1.6 Find the first unread reply

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-914` | `POST` | Each list of the replies of a thread MUST reach the view with the first reply past the thread's read cursor that another member wrote. | this spec section 3, reading a thread; `MURMURE-293`; `features/ambre-spec-murmure-unread.md`, `MURMURE-499` | `ambre_murmure::logic::thread_tests::the_first_unread_reply_is_the_first_past_the_thread_cursor_by_another` -- the first reply past the cursor by another member, never the reader's own, none once read, and none for a document that is no held thread; `ambre_logic::channels::tests::the_replies_of_a_thread_reach_the_view_with_their_first_unread` -- Logic names it in each list of replies, from zero with no cursor, and past the cursor once the thread is read | none | verified |
| `MURMURE-916` | `FRAME` | Naming the first unread reply of a thread MUST NOT move its read cursor. | this spec section 3, reading a thread; `MURMURE-914`; `MURMURE-293` | `ambre_logic::channels::tests::naming_the_first_unread_reply_moves_no_read_cursor` -- the replies leave with their first unread, the thread keeps no cursor, and the Sync worker is asked to mark nothing read | none | verified |

* **Budget.** a thread head is a small read per visible root, inside the memory rows of
  `ambre-spec-budgets.md section 6`.
* **Boundary.** a thread is a document of its channel, sealed like the others (`ZK-001`). The relay
  learns that a document is a thread of the channel, the identifier of its root, and when it
  changes (`ZK-015`, `SRV-162`).
* **Verification.** 40 `verified`, 6 `unimplemented`. The engine tests hold the thread document, the
  link, the count, the changes on a reply, a locked root and the mentions. The Logic tests hold the
  waits, the race, the watch and the read cursor. The Sync tests hold the signal, the light thread
  and the number a read reaches. The view's host tests hold the read a thread shown sends.


---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The channel holds | Each user sees | Test |
|---|---|---|---|---|
| replies to Bob's message | watches the channel | a thread document, and `thread` on the root | "1 reply" under the root, on both screens (`MURMURE-106`) | `ambre_logic::channels::tests::a_root_another_member_threaded_opens_its_thread` |
| sends the first reply | sends the first reply at the same instant | one thread with both replies | one thread on both screens (`MURMURE-108`) | `ambre_murmure::logic::thread_tests::two_first_replies_converge_on_the_thread_the_relay_linked` |
| replies, and sends to the channel too | watches the channel | the reply in the thread, and a copy in the channel | the reply in the channel, with a link to its thread (`MURMURE-109`) | `ambre_murmure::logic::thread_tests::a_reply_also_sent_to_the_channel_writes_a_copy_naming_its_thread` |
| deletes that reply | watches the channel | the reply and its copy, both deleted | the text gone from the thread and the channel (`MURMURE-539`) | `ambre_logic::channels::tests::a_copy_follows_the_edit_and_the_delete_of_its_reply` |

---

## 3. MODEL

**CRDT containers.** the thread document of `ambre-spec-murmure-schema.md section 3`: its `header`
names the root and its segment, and its `messages` list holds the replies.

**On screen.** A thread shows its root and its replies through the message list of a channel, in a
canvas of its own (`MURMURE-420`, `MURMURE-421`). Reactions, attachments, edits and selection work
there as in the channel, with no second renderer (`MURMURE-485`).

**The pane.** The root heads the replies, as the channel draws it but bare: no reaction, and no
summary of the thread the pane already shows (`MURMURE-806`). A divider under it counts the replies
in the words of that summary, in place of the day of the first reply (`MURMURE-807`). The count is
the one the root reads from its thread, else the replies the pane lists. A thread with no reply
yet shows its root alone, so the member sees what they answer.

**The way in.** The summary under a root and the line of a copy are controls. A press on one runs
the reply action of its message, so a far root is sought first (`MURMURE-941`). The press lands on
the words and the faces, never on the empty room to their right.

**The first reply.** The client creates a thread document, and the relay registers it for the
root (`SRV-213`). The reply waits until the document went up whole. The link then sets the
`thread` field of the root, so a member who opens it finds the thread on the relay (`MURMURE-107`,
`MURMURE-588`). Of two first replies, the loser deletes its own (`MURMURE-108`).
Any other member opens the thread the root names (`MURMURE-106`).

**A reply sent to the channel too.** Its copy reads a line saying so (`MURMURE-532`). Its reply
action opens the thread of the loaded root that names its thread document, and no other
(`MURMURE-533`).

**A copy of a far root.** A probe reads the segment the thread's header names, then closes. The
older segments load one at a time, so the list keeps no gap, down to that one (`MURMURE-545`,
`MURMURE-546`, `MURMURE-547`). The cost is the thread fetched twice, and each segment between.
A seek with no root says so once; replying again seeks anew (`MURMURE-548`).

**A copy follows its reply.** It names its reply under `copy_of`, under the reply's author. An edit of the
reply reaches the copy (`MURMURE-538`), and so does a delete (`MURMURE-539`), as an amendment once
its segment is locked. A copy lies after its root, so a held root leaves it held. A copy
carries the files of its reply (`MURMURE-858`).

**A locked root.** No delta may set its `thread` field. The first reply waits for the amendments
of its segment, and the link records the thread there, under the root's identifier
(`MURMURE-484`). Any member writes that entry once. A fold carries it into the root's field.

**The link receipt.** The relay answers each registration with its signature over the channel and
the thread (`SRV-363`). The link writes it beside the `thread` field, in the same delta, or beside
the record of a locked root (`MURMURE-732`). The delta that names the thread thus carries its
proof, and no later delta of another member replaces it (`MURMURE-733`). A removal names each
receipt with its thread (`MURMURE-734`), and a fold keeps it (`MURMURE-735`). The census then
refuses to erase a thread whose receipt verifies (`ambre-spec-membership.md`, `SYNC-330`).

**A fresh receipt.** A rotation of the link key makes every older receipt count as none
(`ambre-spec-zero-knowledge.md`, `ZK-058`). So a reply in a thread its root names hands the Sync
worker every receipt the root holds. When none counts, the Sync worker asks the relay for the receipt
of the link it holds (`SYNC-334`), and the client writes it (`MURMURE-741`).

The receipt goes into the `thread_receipts` root of the segment, or of its amendments once locked.
Its key names the thread and the writer, and only that writer writes it (`MURMURE-739`). So a member
erases or shadows no receipt of another, and a garbage entry costs a hostile member its own entry
alone. The root holds one entry per member at most (`ambre-spec-budgets.md section 6`). The census
counts the thread when any receipt verifies, and a fold carries the entries into the segment
(`MURMURE-740`).

**A thread vouched for** (audit W421). A verdict on a receipt would split the documents, since each
client may hold another link key (`MURMURE-079`). So the delta lands, and the root shows no thread
until the Sync worker vouched for a receipt (`MURMURE-891`, `SYNC-372`).

**A thread with no proof.** A member can name a thread with code of its own, under no receipt. A
relay can hide that thread, and nothing tells it from a phantom. So the census erases no such
thread until the owner says so (`SYNC-333`).

The view asks once, and names each thread (`MURMURE-737`). Erase runs the removal again with those
erasures alone, and Keep leaves the member in the channel (`MURMURE-738`). An erased thread loses
its history.

**A thread not open.** A root is on screen when a segment the open channel holds carries it. Its
thread is then held, so each delta reloads the head (`MURMURE-111`). A delta on any other thread
makes the relay publish a signal on the topic of the channel. The client
watches it from its read cursor, and reads the sealed summaries alone (`MURMURE-260`,
`MURMURE-112`). A channel never opened in the session watches none of its threads.

**What a reply counts.** A mention in a reply counts on the channel of its thread, and can notify
(`MURMURE-261`). A reply counts in no unread count of the channel, as in Slack. It lights no mark
of the channel or of its space (`MURMURE-864`). Its unread replies belong to the Threads view. The
thread pane marks its thread read once its last reply shows, as the channel does for its latest
message (`MURMURE-497`).

**Followed threads.** The `followed` map of the user settings names each thread the user follows
(`MURMURE-291`). A followed thread is not subscribed: its activity signals and their summaries
count its unread replies, as for any thread not open (`MURMURE-260`). The Threads view gathers the
followed threads with unread replies (`MURMURE-292`). A thread never archives on a delay
(`MURMURE-290`).

**Reading a thread.** Its cursor moves to the last reply this client was delivered, so its
mentions stop counting (`MURMURE-293`).

**The unread line of a thread.** Each list of replies names the first one past the thread's cursor
by another member (`MURMURE-914`). The Logic runtime names it, since the engine holds no cursor.
The pane holds the line while the thread stays open (`MURMURE-915`). Naming moves no cursor
(`MURMURE-916`).

**Code.** `ChannelState::reply_target`, `thread_linked`, `thread_failed`, `threads_to_open`,
`thread_view` are in `crates/ambre-murmure/src/logic/channel/threading.rs`, and `reply` is in
`crates/ambre-murmure/src/logic/channel/replying.rs`. The Logic side is
`crates/ambre-murmure/src/logic/runtime/threads.rs`, and the Sync side is `thread_task` in
`crates/ambre-sync/src/sharing/segments.rs`. The thread pane draws through
`crates/ambre-murmure/src/ui/view/state.rs`.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| reply on a message | the thread opens beside the channel, caret in its composer |
| "also send to channel" in a thread composer | the reply, and its copy in the channel |
| a click or a tap on the reply count under a root | the thread opens (`MURMURE-941`) |
| a click or a tap on the line of a reply also sent to the channel | its thread opens (`MURMURE-941`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| One document per thread | one `threads` document per channel | it grows with every thread of the channel for years |
| The relay registers one thread document per root | each peer keeps the thread it created | two first replies at once would open two threads for one root |
| The client creates the thread document | the relay creates it on the first reply | the client already creates every document it writes, under its own key |
| The client fetches the summaries a signal points at | a signal that names the users mentioned | the relay would learn who mentions whom in every thread |
| A followed thread stays until unfollowed | an archive after a fixed delay | Discord users find the delay too short, and lose threads they meant to keep |
| Followed threads live in the user settings | local storage in the browser | a new device would start with no followed thread |
| The copy's identifier derives from its reply's | a key on the copy naming its reply | a new key raises the frozen schema version, and an older build refuses every newer document whole |
| The author writes the change to both | the copy reads its text through the reply | a member who holds no thread would still read a deleted text |
| The receipt takes a key of its own beside `thread` | the receipt inside the value of `thread` | every reader of the field parses one document identifier, so a joined value would name no thread for them. No release froze the shape yet, so the key enters section `v1` (`SCHEMA-019`) |
| A fresh receipt is one entry per thread and member | an append-only set of receipts, capped by a count | a hostile member fills the cap with garbage signatures, and no member can add the receipt that counts. The check cannot tell garbage apart: each client holds its own link key, so a check that verified would split the verdict (`MURMURE-079`) |
| A fresh receipt is one entry per thread and member | a fresh receipt in place of the first one | a member would replace a receipt that counts for a client that still holds the older key |
| The receipt is text in hex | binary bytes | a delta carries the document as JSON, which reads a byte string back as a list of numbers. The sender and the receiver would then hold two values |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A lost root names no cause.** One notice covers a failed segment and a header naming none.
  Telling them apart is not ruled.
* **An open channel holds every thread its loaded segments name.** A root scrolled off screen
  keeps its thread held. Releasing it is not ruled.
