# AMBRE -- FEATURE: OPERATION AUTHORSHIP

**Type:** Horizontal (framework)

> Who wrote each operation of a document. A delta is signed, and the signature names its author.
> The operations inside it carry a Loro PeerID. This document binds the two, so a member cannot
> write an operation under the PeerID of another member.

This document owns the binding between a signing key and a PeerID. What an application allows a
user to do with an operation is that application's rule, and it reads the binding from here.

---

## 1. CONTRACT

The only mandatory read. Grammar and status values are normative in `ambre-spec-template.md`. The
prefix is `AUTHOR`, and it belongs to this document alone.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `AUTHOR-001` | `INV` | A PeerID MUST be derived from the signing key of its author and a session nonce. | this spec section 3 | `ambre_crypto::peer::tests::a_peer_id_derives_from_the_key_and_the_nonce` -- another key or another nonce derives another PeerID, and one pair is pinned to a value computed outside Rust | none | verified |
| `AUTHOR-002` | `INV` | A session nonce MUST be drawn fresh each time a client opens a document. | this spec section 3 | `ambre_sync::updates::tests::each_open_draws_a_new_peer_and_a_repeated_open_keeps_it` -- an open after a close derives another PeerID, and a second open of an open document keeps it; `ambre_crypto::peer::tests::two_drawn_nonces_differ` -- the draw | none | verified |
| `AUTHOR-003` | `INV` | The derivation domain of a PeerID MUST stay frozen at `ambre-peer-v1`. | this spec section 3; `ZK-009` | `ambre_crypto::peer::tests::a_peer_id_derives_from_the_key_and_the_nonce` -- the domain is asserted, and the pinned value goes red on any change to the derivation | none | verified |
| `AUTHOR-004` | `INV` | A document MUST carry a peer registry that maps each PeerID to its user and its session nonce. | this spec section 3 | `ambre_logic::authorship_tests::the_first_delta_carries_the_registry_entry_and_this_sessions_operations_alone` -- the entry lands in the `"peers"` map under its PeerID; `ambre_core::authorship::tests::an_entry_reads_back_and_a_truncated_one_does_not` -- the entry holds the user and the nonce | none | verified |
| `AUTHOR-005` | `INV` | A registry entry MUST resolve to a user only when its PeerID derives from that user key and its nonce. | this spec section 3 | `ambre_crypto::peer::tests::an_entry_resolves_to_the_user_who_signed_it_alone` -- an entry Mallory writes for Alice over a PeerID of her own resolves to nobody | none | verified |
| `AUTHOR-019` | `INV` | A registry entry MUST carry the signature of its user over its document, its PeerID and its nonce. | this spec section 3 | `ambre_crypto::peer::tests::an_entry_resolves_to_the_user_who_signed_it_alone` -- the entry verifies under its document, and under no other | none | verified |
| `AUTHOR-020` | `INV` | A registry entry MUST resolve to a user only when its signature verifies under that user's key. | this spec section 3; `AUTHOR-019` | `ambre_crypto::peer::tests::an_entry_resolves_to_the_user_who_signed_it_alone` -- a PeerID Mallory derives from Alice's public key, under a signature of her own, resolves to nobody | none | verified |
| `AUTHOR-006` | `INV` | An operation whose PeerID has no resolving registry entry MUST resolve to no user. | this spec section 3 | `ambre_crypto::peer::tests::an_entry_resolves_to_the_user_who_signed_it_alone` -- an absent entry resolves to nobody; `ambre_core::authorship::tests::an_entry_reads_back_and_a_truncated_one_does_not` -- an entry that does not decode reads as absent | none | verified |
| `AUTHOR-007` | `CONC` | Two peers that receive the same deltas MUST accept and refuse the same deltas. | this spec section 3; derived | `ambre_logic::authorship_tests::two_peers_given_the_same_deltas_keep_the_same_ones` -- two documents fed an honest, a forged and a mixed delta keep the same operations | none | verified |

### 1.2 Send a delta

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `AUTHOR-008` | `POST` | A delta MUST carry the operations of the sending session alone. | this spec section 3 | `ambre_logic::authorship_tests::the_first_delta_carries_the_registry_entry_and_this_sessions_operations_alone` -- a document holding Alice's operations sends its own PeerID alone, on the first delta and the next; `ambre_logic::direct::tests::a_created_direct_message_is_held_and_sent_whole`; `ambre_logic::spaces::tests::a_new_space_shows_at_once_and_uploads_whole_once_its_session_is_ready` -- a Murmure document created here goes up whole under its own PeerID alone | none | verified |
| `AUTHOR-009` | `POST` | The first delta of a session MUST write the registry entry of its PeerID. | this spec section 3 | `ambre_logic::authorship_tests::the_first_delta_carries_the_registry_entry_and_this_sessions_operations_alone` -- an unedited session sends nothing, and its first delta adds its entry | none | verified |
| `AUTHOR-010` | `POST` | The session nonce MUST travel inside the sealed payload of the delta. | this spec section 3; `ZK-007`; `SYNC-112` | `ambre_sync::pipeline::tests::the_session_nonce_is_sealed_inside_the_ciphertext` -- two nonces leave the readable part unchanged, and each opens back from the ciphertext | none | verified |
| `AUTHOR-011` | `FRAME` | Sending a delta MUST NOT write a registry entry for another PeerID, nor add a field the relay reads. | this spec section 3; `ZK-007` | `ambre_logic::authorship_tests::the_first_delta_carries_the_registry_entry_and_this_sessions_operations_alone` -- the first delta adds one entry and leaves Alice's as it was; `ambre_sync::pipeline::tests::the_session_nonce_is_sealed_inside_the_ciphertext` -- the readable part does not move with the nonce | none | verified |

### 1.3 Receive a delta

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `AUTHOR-012` | `FAIL` | Given a delta that carries an operation whose PeerID does not derive from its signer and nonce, the client MUST refuse the whole delta before import. | this spec section 3 | `ambre_logic::authorship_tests::a_delta_carrying_an_operation_not_its_signers_is_refused_whole` -- a forged and a mixed delta, alone and in a batch, never land; `ambre_logic::authorship_tests::a_delta_its_signer_wrote_reaches_the_document` -- the honest delta lands, and a batch drops only the forged one | none | verified |
| `AUTHOR-046` | `FAIL` | Given a signed delta that names a root container whose name is empty or holds `/` or `\0`, the client MUST read it without ending its Logic thread. | this spec section 3; `AUTHOR-012`; `audits/security-preaudit-workspace-2026-12-17.md`, the notes with no identifier | `ambre_logic::authorship_tests::a_delta_naming_a_root_loro_refuses_ends_no_thread` -- an open workbook refuses three such deltas before their import, then takes an edit and sends it | none | verified |
| `AUTHOR-013` | `POST` | An accepted delta MUST reach the Logic thread with the user identity of its signer. | this spec section 3; `SYNC-014` | `ambre_sync::updates::tests::an_opened_update_reaches_logic_with_its_nonce_its_peer_and_its_signer` -- the delta carries the member its signer resolves to, and a stranger's carries none | none | verified |
| `AUTHOR-014` | `FRAME` | Refusing a delta MUST NOT change the document, its registry or its export cursor. | this spec section 3 | `ambre_logic::authorship_tests::a_delta_carrying_an_operation_not_its_signers_is_refused_whole` -- the document's version vector is unchanged, nothing is sent, and the next edit carries this session alone | none | verified |
| `AUTHOR-032` | `FAIL` | Given a delta of a Trame, Toile or Prose document whose PeerID carries a registry entry that the session of that PeerID wrote under another nonce, the client MUST refuse the whole delta before import. | this spec section 3, the margin of a PeerID; section 6 | `ambre_logic::authorship_tests::a_peer_id_another_session_registered_is_refused` -- a delta under Alice's PeerID with another nonce leaves the document as it was, live and in a replay; `::a_replay_keeps_a_peer_id_for_its_first_session` -- inside one replay, the first session keeps the PeerID and a free PeerID lands; `::an_entry_planted_by_another_peer_claims_nothing` -- an entry Mallory writes under Alice's PeerID does not refuse Alice | none | verified |
| `AUTHOR-033` | `FAIL` | Given a delta of an open Murmure channel or space document whose PeerID carries a registry entry that the session of that PeerID wrote under another nonce, the client MUST refuse the whole delta before import. | this spec section 3, the margin of a PeerID; `AUTHOR-032` | `ambre_murmure::logic::authorship_tests::a_segment_delta_under_a_peer_id_another_session_registered_is_refused` -- a segment delta under Alice's PeerID with another nonce leaves every document as it was, and her own session writes on; `::a_meta_delta_under_a_peer_id_another_session_registered_is_refused` -- the name of `meta` stays hers; `ambre_logic::spaces::tests::a_space_delta_under_a_peer_id_another_session_registered_is_refused` -- the catalogue of an open space stays as it was | none | verified |
| `AUTHOR-037` | `FAIL` | Given a delta of a channel `meta` or a space document that arrives before that document opens, under a PeerID whose registry entry another session wrote, the client MUST refuse it before import. | this spec section 3, the margin of a PeerID; `AUTHOR-033` | `ambre_murmure::logic::authorship_tests::a_meta_delta_before_the_open_under_a_peer_id_another_session_registered_is_refused` -- a `meta` delta under Alice's PeerID with another nonce, kept while the channel opens, leaves the name hers, and the same delta under her session lands; `ambre_logic::spaces::tests::a_space_delta_before_the_open_under_a_peer_id_another_session_registered_is_refused` -- such a space delta lists nothing once the space opens, and under her session it lists the channel; `ambre_logic::spaces::tests::a_replayed_space_delta_before_the_open_under_a_claimed_peer_id_is_refused` -- a replay that reaches an opening space is checked the same way | none | verified |
| `AUTHOR-040` | `FAIL` | Given a delta under a PeerID whose first accepted delta another session sent, the client MUST refuse it before import, whatever the registry holds and whether that first delta is imported yet. | this spec section 3, the margin of a PeerID; `AUTHOR-032` | `ambre_logic::authorship_tests::a_registry_key_another_peer_rewrote_keeps_the_claim` -- a rewrite of Alice's registry key by another writer lifts no claim; `ambre_logic::authorship_tests::a_claim_still_queued_in_a_replay_refuses_a_live_delta` -- the claim holds while the replay still queues her delta; `ambre_crdt::authored::tests::the_first_accepted_session_keeps_its_peer_id` | none | verified |

### 1.4 Open from a snapshot

A snapshot is not signed operation by operation, so its author could place any operation in it.
Another member checks it against the signed deltas before anyone opens from it.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `AUTHOR-015` | `POST` | A client that opens a document MUST start from its latest confirmed snapshot, and replay every delta after it. | this spec section 3; `SRV-126` | `ambre_sync::updates::tests::a_held_snapshot_is_checked_once_the_replay_is_done` -- the open starts from the reference and replays before anything else; `ambre_logic::authorship_tests::an_adopted_snapshot_moves_the_horizon` -- the adopted snapshot answers for the deltas below its horizon | none | verified |
| `AUTHOR-016` | `POST` | A client that holds the deltas a pending snapshot covers MUST check the snapshot against them, and confirm it when they match. | this spec section 3; `SRV-126` | `ambre_logic::authorship_tests::a_pending_snapshot_is_answered_and_never_imported` -- the snapshot holding the covered delta matches; `ambre_logic::snapshot_check::tests::one_history_cut_two_ways_holds_the_same_operations` -- the same operations match however Loro cut them; `ambre_logic::snapshot_check::tests::a_gap_in_the_covered_deltas_leaves_the_snapshot_unchecked` -- a gap is never read as a match; `ambre_sync::updates::tests::a_checked_snapshot_is_confirmed_or_reported_to_the_relay` -- a match is posted to the confirm route | none | verified |
| `AUTHOR-047` | `FAIL` | Given a delta a client refuses because its directory does not name the signer, the client MUST count it as missing. It MUST NOT cover that delta by a snapshot, a fold or a confirmation. | this spec section 3; `SRV-127`, `SRV-118` | `ambre_logic::channels::tests::a_delta_of_an_unnamed_signer_stops_the_snapshot_and_the_confirmation` -- the snapshot stops below it, and a snapshot past it is left unchecked with or without its message; `::a_delta_of_an_unnamed_signer_holds_the_final_snapshot_back`; `::an_amendment_of_an_unnamed_signer_holds_the_fold_back`; `ambre_logic::channels::tests::the_words_two_members_lack_outlive_the_trim_of_the_relay`; `ambre_logic::spaces::tests::the_catalogue_entries_an_admin_lacks_outlive_the_trim_of_the_relay` -- a client reads every delta again after the trims of `SRV-127` and `SRV-130`; `ambre_logic::spaces::tests::a_space_delta_of_an_unnamed_signer_stops_the_snapshot`; `ambre_logic::spaces::tests::an_own_delta_that_returns_unnamed_is_no_gap` -- the document holds it already; `ambre_crdt::ledger::tests::a_withheld_delta_is_a_gap_until_it_is_recorded_or_covered` | none | verified |
| `AUTHOR-052` | `FRAME` | A snapshot, a local copy or a confirmation of a client MUST NOT cover a delta that waits on an operation the client lacks, nor a later one. | this spec section 3; `SRV-083`; `ambre-spec-delta-order.md`, `SYNC-083`; `ambre-spec-residency.md`, `RESID-006` | `ambre_logic::authorship_tests::nothing_covers_a_pending_delta` -- the compaction snapshot, the confirmation and the close; `ambre_crdt::ledger::tests::the_end_stops_below_a_pending_delta`; `ambre_crdt::ledger::tests::a_delta_left_out_is_a_gap_though_it_was_recorded`; `ambre_logic::spaces::tests::a_space_delta_that_waits_stops_the_snapshot`; `ambre_logic::channels::tests::a_meta_delta_that_waits_stops_the_snapshot_and_the_confirmation`; `ambre_logic::channels::tests::a_meta_delta_that_waits_as_the_channel_opens_stops_the_snapshot`; `ambre_logic::channels::tests::a_meta_delta_that_waits_while_the_segment_arrives_stops_the_snapshot`; `ambre_logic::authorship_tests::a_relay_that_hides_a_snapshot_and_renumbers_is_caught` | none | verified |
| `AUTHOR-017` | `FAIL` | Given a pending snapshot that differs from the deltas it covers, the client MUST withhold its confirmation and report the mismatch. | this spec section 3 | `ambre_logic::authorship_tests::a_pending_snapshot_is_answered_and_never_imported` -- a forged operation is a mismatch; `ambre_logic::snapshot_check::tests::a_snapshot_omitting_a_covered_delta_is_a_mismatch` -- so is a covered delta left out; `ambre_sync::updates::tests::a_checked_snapshot_is_confirmed_or_reported_to_the_relay` -- a mismatch posts a signed report and no confirmation | none | verified |
| `AUTHOR-021` | `POST` | A client MUST confirm its own snapshot only when every operation of another user past the reference snapshot comes from a delta that user signed. | this spec section 3; `SRV-126`, `SRV-130` | `ambre_logic::authorship_tests::a_delta_carrying_an_operation_not_its_signers_is_refused_whole` -- no unsigned operation reaches the document a snapshot is built from; `ambre_sync::updates::tests::a_held_snapshot_is_adopted_only_when_its_extras_resolve_to_its_author` -- nor through a snapshot it adopted; `ambre_sync::updates::tests::an_uploaded_snapshot_is_confirmed_by_its_author_once_stored` -- the author confirms under the relay's id, and nothing once a step fails | none | verified |
| `AUTHOR-022` | `FAIL` | Given a snapshot its author confirmed, whose operations of another user past the reference snapshot differ from the deltas that user signed, the client MUST refuse it and open from the reference snapshot. | this spec section 3; `SRV-131` | `ambre_sync::updates::tests::a_held_snapshot_is_adopted_only_when_its_extras_resolve_to_its_author` -- a mismatch, or an extra signed by another key, leaves the document on its reference; `ambre_logic::snapshot_check::tests::operations_only_the_snapshot_holds_are_named_with_their_entry` -- each extra reaches Sync with its registry entry; `ambre_sync::updates::tests::a_held_snapshot_is_checked_once_the_replay_is_done` -- the held snapshot is checked only once the replay is done | none | verified |
| `AUTHOR-049` | `FAIL` | Given a held delta that waits on operations the relay dropped, the check of the snapshot MUST count what that delta carries as signed. It MUST name the operations the delta waits on, and compare the rest. | this spec section 3; `AUTHOR-022`; `SRV-130` | `ambre_logic::snapshot_check::tests::a_kept_delta_that_waits_on_a_trimmed_one_is_no_extra` -- the author of the snapshot alone is named; `::a_waiting_delta_of_two_changes_is_no_extra`; `::words_put_in_the_mouth_of_a_waiting_author_are_a_mismatch` -- changed words are a forgery; `::words_added_after_a_waiting_delta_name_its_author` -- so the author of the snapshot answers for none of them | none | verified |
| `AUTHOR-050` | `POST` | The client MUST answer each check a held snapshot asks for, once, whatever holds the document. It answers `unchecked` where nothing holds it. | this spec section 3; `AUTHOR-022` | `ambre_logic::spaces::tests::a_held_snapshot_of_an_opening_space_is_answered`; `ambre_logic::channels::tests::a_held_snapshot_of_an_opening_channel_is_answered`; `ambre_belt::murmure::tests::cold_open::a_newcomer_reads_a_space_and_a_channel_the_relay_trimmed` -- on a relay, in the browser; `::a_space_opens_after_the_trim_its_rotation_brings` | none | verified |
| `AUTHOR-023` | `POST` | A mismatch report MUST be signed by its reporter, and name the snapshot and its author. | this spec section 3; `SRV-133` | `ambre_server::routes::tests::a_signed_report_drops_a_pending_snapshot_alone` -- the relay refuses a report signed over another author, and acts on one signed over the right one; `ambre_protocol::snapshot_report::tests::the_transcript_names_the_document_the_snapshot_and_the_author` -- what is signed changes with each of the three | none | verified |
| `AUTHOR-030` | `FAIL` | A client MUST adopt a snapshot whole only when it built it, or when another member signed a confirmation of the very blob it downloaded. | this spec section 3; `SRV-284`; audit `N31` | `ambre_sync::snapshot_trust::tests::a_snapshot_the_relay_alone_calls_confirmed_is_held_back` -- a snapshot the relay calls confirmed is held back under no signature, its author's, one over another horizon or one of a key the log never bound; `ambre_sync::snapshot_trust::tests::a_confirmation_holds_for_the_blob_it_names_alone` -- a genuine confirmation served beside another blob under the same identifier and horizon trusts nothing, and the blob it names is adopted; `ambre_sync::snapshot_trust::tests::the_reference_is_the_start_only_under_its_signed_confirmation` -- the reference is the start only under its signed confirmation, and the first delta otherwise; `ambre_sync::updates::tests::a_start_blob_signed_by_another_author_is_refused` -- the blob adopted must verify under the author the confirmation names; `ambre_sync::membership_log::tests::an_anchored_log_grants_confirmation_to_its_members_alone` -- the keys an anchored log grants | none | verified |
| `AUTHOR-031` | `POST` | A confirmation MUST be signed by its confirmer over the document, the snapshot, the horizon, the author and the digest of the sealed blob it checked. | this spec section 3; `SRV-284` | `ambre_protocol::snapshot_confirm::tests::the_transcript_names_the_document_the_snapshot_the_horizon_the_author_and_the_blob` -- each of the five changes the bytes signed; `ambre_sync::updates::tests::a_checked_snapshot_is_confirmed_or_reported_to_the_relay` -- the confirmation posted verifies under the checker's key, over the horizon, the key the blob verified under and the digest of the blob checked, and the request carries that digest; `ambre_sync::snapshot_trust::tests::a_confirmation_holds_for_the_blob_it_names_alone` -- a genuine confirmation served with another blob under the same identifier and horizon is not adopted | none | verified |
| `AUTHOR-038` | `POST` | Given a walk that readmits a writer, a confirmation MUST sign the head of that walk, and the relay MUST keep and serve that head with the signature. A client whose state holds a write its walk refuses MUST confirm nothing. | this spec section 3; `AUTHOR-031`, `SRV-284`; `ambre-spec-membership.md`, `SYNC-301`, `SYNC-317` | `ambre_protocol::snapshot_confirm::tests::a_confirmation_signs_the_head_it_names` -- the head signs under its own domain, another place or last entry changes the bytes, and no head keeps the bytes of version 2; `ambre_sync::updates::tests::a_confirmation_signs_the_head_of_a_walk_that_readmits` -- the confirmation names the head of the walk that readmits Bob and verifies over it, and a state holding his write of the exclusion confirms nothing; `ambre_sync::membership_log::tests::a_confirmed_head_past_the_grant_proves_a_fold_past_its_lifted_cap` -- a walk that readmits nobody names no head; `ambre_server::routes::tests::handler_tests::a_confirmation_keeps_the_log_head_its_confirmer_signed` -- a head the signature does not cover is refused, and the signed head is served with the signature, on the database tier, behind the feature the test recipe carries (`ambre-spec-testing.md section 5`) | none | verified |
| `AUTHOR-034` | `FAIL` | Given a confirmation whose confirmer's key the snapshot's author bound to a member, and an author the log holds as no owner, a client MUST NOT adopt the snapshot whole on it. | this spec section 3; `AUTHOR-030` | `ambre_sync::membership_log::tests::a_confirmer_the_author_bound_does_not_count_for_that_author` -- the key of an account an editor invited counts for no snapshot of that editor, and still counts for another author; `ambre_sync::snapshot_trust::tests::a_confirmer_the_author_bound_does_not_make_a_snapshot_trusted` -- such a confirmation leaves the snapshot held back, and the same confirmer makes a snapshot of another author the start | none | verified |
| `AUTHOR-041` | `FAIL` | Given a confirmation whose confirmer and author no present owner stands for, a client MUST NOT adopt the snapshot whole on it when either one bound the other along the chain of bindings, or when the chain above the confirmer reaches, except through the author, no present owner and no key that an owner of that time invited or gave a role. | this spec section 3; `AUTHOR-034`, `AUTHOR-036`; `audits/security-preaudit-workspace-2026-11-30-relay.md`, finding `W607` | `ambre_sync::membership_log::tests::no_pair_along_a_chain_of_bindings_confirms_for_the_other` -- an editor, the account she invited and the account that one invited count for none of the others, in either direction, and a member the owner invited counts for each; `ambre_sync::membership_log::tests::the_members_a_past_owner_invited_still_confirm_for_each_other` -- once the owner who invited two editors left or was demoted, one still counts for the other, and a demotion another owner signed roots her, while one she signed herself roots nobody; `ambre_belt::prose::tests::leave::a_document_opens_on_a_new_device_once_a_successor_took_over` -- browser tier: the successor of a demoted first owner reads, on a new device, a document trimmed under a snapshot of two editors | none | verified |
| `AUTHOR-035` | `FAIL` | Given a confirmation whose confirmer's key the log holds for no present member, a client MUST NOT adopt the snapshot whole on it, unless the member's removal names its digest. | this spec section 3; `AUTHOR-030`; `ambre-spec-membership.md`, `SYNC-401` | `ambre_sync::membership_log::tests::a_removed_member_confirms_nothing` -- a member an owner revoked confirms no snapshot, and a present member does; `ambre_sync::snapshot_trust::tests::an_owner_snapshot_opens_under_a_confirmer_the_owner_invited` -- a confirmation by a key outside the present members leaves the snapshot held back; `ambre_sync::membership_log::tests::a_removal_names_the_snapshots_of_its_member_that_stand` -- the digest a removal names counts, and no other | none | verified |
| `AUTHOR-036` | `POST` | Given a confirmation of a snapshot whose author the log holds as a present owner, a client MUST count a present confirmer that owner bound. | this spec section 3; `AUTHOR-034` | `ambre_sync::membership_log::tests::an_owner_counts_the_confirmers_the_owner_invited` -- Bob, whom the owner invited, counts for her snapshot, and no longer once she is demoted to editor; `ambre_sync::snapshot_trust::tests::an_owner_snapshot_opens_under_a_confirmer_the_owner_invited` -- the open adopts such a snapshot whole | none | verified |
| `AUTHOR-018` | `FRAME` | Checking a snapshot MUST NOT change the document. | this spec section 3 | `ambre_logic::snapshot_check::tests::the_check_leaves_the_document_unchanged` -- the version and the value are unchanged; `ambre_logic::authorship_tests::a_pending_snapshot_is_answered_and_never_imported` -- neither verdict reaches the document | none | verified |

### 1.5 The operations no session signs

The scaffolding of a new document and each schema migration write under fixed PeerIDs, which
derive from no key. No delta ever carries them, so every client must write them alike.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `AUTHOR-024` | `INV` | A client MUST write the scaffolding and each migration of a schema version as the operations every other build writes for it. | this spec section 3; `SCHEMA-020` | `ambre_trame::logic::document::schema_shape::the_scaffold_a_build_writes_is_the_scaffold_frozen_for_its_version` -- the scaffolding's identity against `schema/scaffold.txt`; `ambre_toile::logic::state::schema_shape::the_scaffold_a_build_writes_is_the_scaffold_frozen_for_its_version` -- the same for Toile; `ambre_prose::logic::schema_shape::the_scaffold_a_build_writes_is_the_scaffold_frozen_for_its_version` -- the same for Prose; `ambre_murmure::logic::document::schema_shape::the_scaffold_a_build_writes_is_the_scaffold_frozen_for_its_version` -- for Murmure, which writes no shared scaffolding, the identities each document's operations carry: its session's alone; `ambre_trame::logic::document::schema_shape::each_migration_step_writes_what_its_version_froze` -- each step run on a canonical workbook of the version it leaves, against `schema/migrations.txt`; `ambre_toile::logic::state::schema_shape::each_migration_step_writes_what_its_version_froze` -- the same for Toile; `ambre_prose::logic::schema_shape::each_migration_step_writes_what_its_version_froze` -- the same for Prose; `ambre_murmure::logic::document::schema_shape::each_migration_step_writes_what_its_version_froze` -- the same for Murmure, whose version 1 runs no step; ci-gate -- `scripts/schema_freeze.py`, run by `just schema-freeze` in the CI `lint` job, which holds a published section of `scaffold.txt` and of `migrations.txt` append-only from the first release tag on | none | verified |

### 1.6 A delta that waits on an operation no session signs

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `AUTHOR-025` | `FAIL` | Given a delta that waits on a scaffolding or migration operation the client never wrote, the client MUST report the document as unreadable, never hold the delta for ever. | this spec section 3 | `ambre_logic::authorship_tests::a_delta_waiting_on_a_foreign_scaffold_reports_the_document` -- reported once, after the replay, and never for this build's scaffolding; `ambre_logic::authorship_tests::a_delta_past_a_gap_is_not_reported` -- a gap below the delta may still fill; `ambre_logic::authorship_tests::a_page_past_a_hole_reports_a_delta_that_still_waits`; `ambre_logic::authorship_tests::a_relay_that_hides_a_snapshot_and_renumbers_is_caught`; `ambre_logic::waiting::tests::a_delta_waiting_on_one_not_yet_held_is_not_reported` -- a dependency that arrives settles the delta; `ambre_sync::updates::tests::a_held_snapshot_is_checked_once_the_replay_is_done` -- the open is ready only after the held snapshot's verdict | none | verified |

### 1.7 The open, before and after the session identity

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `AUTHOR-026` | `POST` | An edit made before the session identity arrives MUST be applied under that identity once it arrives. | this spec section 3; `AUTHOR-008` | `ambre_logic::authorship_tests::an_edit_before_the_identity_is_applied_under_it` -- the held edit travels once, carrying the session's operations alone; `ambre_logic::channels::tests::a_message_before_the_identity_waits_then_leaves_under_it` -- a Murmure message held before its segment's identity leaves after the whole segment, under its PeerID; `ambre_murmure::logic::amending_tests::an_identity_issued_before_the_amendments_arrive_is_adopted_on_admission`; `ambre_murmure::logic::thread_tests::an_identity_issued_before_a_thread_arrives_is_adopted_on_admission` -- an identity that arrives before its amendments or its thread document is kept, and the document takes it once admitted; `ambre_murmure::logic::closing_tests::an_identity_issued_before_the_successor_arrives_is_adopted_on_admission` -- and so does a successor segment | none | verified |
| `AUTHOR-027` | `POST` | A document restored from the local cache before the session identity arrives MUST be shown at once, and rebuilt under that identity once it lands. | this spec section 3 | `ambre_logic::authorship_tests::a_cached_document_shows_before_the_identity_and_is_rebuilt_under_it` -- a workbook and an emptied page show before the identity and save nothing, and then hold the cache under its own PeerIDs and the session's alone | none | verified |
| `AUTHOR-053` | `POST` | The view of a page rebuilt under its session identity MUST go on from the changes and the layout it had taken before. | this spec section 3; `AUTHOR-027`; `PROSE-UI-182`; `PROSE-UI-016` | `ambre_logic::rebuilt_tests::a_page_rebuilt_under_its_identity_takes_the_first_letters_in_order` -- the rebuild falls between any two messages of the view, and the letters leave one by one or together; `::letters_typed_before_the_identity_land_where_they_were_typed`; `::a_view_takes_each_layout_of_a_rebuilt_page` | none | verified |
| `AUTHOR-028` | `POST` | The edits a closed session left unsent MUST travel at the next open restored from the local store, under the PeerID that wrote them. | this spec section 3; `AUTHOR-002` | `ambre_logic::authorship_tests::an_earlier_sessions_unsent_edits_travel_with_its_nonce` -- after the replay, the span past the relay's copy travels with that session's nonce and its operations alone, and the new session is saved at its identity; `ambre_logic::authorship_tests::an_earlier_session_the_relay_holds_whole_is_forgotten` -- a session the relay holds whole sends nothing and is dropped from the store; `ambre_sync::updates::tests::an_unsent_delta_is_sealed_with_its_sessions_nonce` -- Sync seals it with the nonce it was given, and a resend keeps it; `ambre_logic::persistence::store::wasm_tests::sessions_are_kept_until_forgotten` -- wasm tier, the store keeps each session per document until it is forgotten | none | verified |
| `AUTHOR-057` | `FRAME` | A delta MUST NOT leave for the relay with an operation of another session than the one that signs it. | this spec section 3; `AUTHOR-012`; `AUTHOR-028`; `ambre-spec-sync.md` section 2, the send window | `ambre_logic::own_deltas_tests::a_restored_document_sends_each_session_under_its_own_peer_id` -- Prose, Trame and Toile, a page left before the relay took anything, and another member reads both sessions; `::an_edit_after_a_reopen_carries_no_operation_of_another_member`; `::an_edit_after_a_snapshot_of_the_relay_carries_this_session_alone`; `::a_log_with_a_refused_delta_heals_from_the_copy_of_the_device` -- a log an earlier build broke; `::a_log_a_late_member_broke_heals_beside_the_snapshot`; `ambre_logic::send_window::tests::no_operation_of_another_session_leaves` -- the gate of the send window; `ambre_belt::unsent::tests::a_board_drawn_on_as_it_was_made_opens_for_every_member` -- browser tier; `::a_shared_board_loaded_with_no_link_sends_what_is_drawn` | none | verified |
| `AUTHOR-042` | `FRAME` | A document whose role gives no right to write MUST NOT send what an earlier session left unsent. | this spec section 3; `AUTHOR-028`; `ambre-spec-membership.md` (`SYNC-368`) | `ambre_logic::authorship::tests::a_role_that_may_not_write_sends_no_unsent_edit` | none | verified |
| `AUTHOR-029` | `FRAME` | An edit held until the session identity arrives MUST NOT reach the document under any other PeerID. | this spec section 3; `AUTHOR-008` | `ambre_logic::authorship_tests::an_edit_before_the_identity_is_applied_under_it` -- before the identity, the document and Sync see nothing of the edit; `ambre_logic::channels::tests::a_message_before_the_identity_waits_then_leaves_under_it` -- before the identity, nothing of a Murmure message is written or sent | none | verified |
| `AUTHOR-054` | `POST` | An edit held until the session identity arrives MUST land on the sheet and the cell the user made it on. | this spec section 3; `AUTHOR-026` | `ambre_logic::authorship_tests::a_workbook_rebuilt_under_the_identity_goes_on_from_its_view` -- one edit before a sheet switch and one after it each land on their own sheet, and the view still hears of a line a peer moves | none | verified |
| `AUTHOR-055` | `POST` | A board or a workbook rebuilt under the session identity MUST go on from the last window its view asked for. | this spec section 3; `AUTHOR-027`; `BUS-017` | `ambre_logic::authorship_tests::a_board_rebuilt_under_the_identity_goes_on_from_its_view` -- no picture after the rebuild is older than the last before it, and the first shows the same place; `ambre_logic::authorship_tests::a_workbook_rebuilt_under_the_identity_goes_on_from_its_view` -- a change after the rebuild names the last window; `ambre_logic::residency::tests::a_reopened_board_with_no_usable_copy_goes_on_from_its_view` -- a board started afresh over an unreadable copy keeps the counts too | none | verified |
| `AUTHOR-056` | `FRAME` | An edit held until the session identity arrives MUST NOT write once its sheet is gone, and the user MUST be told. | this spec section 3; `AUTHOR-054`; `TRAME-UI-176` | `ambre_logic::authorship_tests::a_held_edit_whose_sheet_is_gone_writes_nothing_and_says_so` -- two such edits write no other sheet and make one notice, and the text of a cell edit goes back to its editor | none | verified |

### 1.8 Read an authored field

An application stores the author of a comment, a reply, a suggestion or a reaction in a field the
writer fills. The delta check above holds the PeerID of each operation, and never what it writes.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `AUTHOR-039` | `INV` | A reader MUST bind an authored field to a user only when every write to it resolves to that user. | this spec section 3, bind an authored field | `ambre_crdt::authored::tests::a_message_binds_to_its_creator_until_another_user_writes_inside` -- a key another user rewrote or a character another user typed binds the map to no one; `ambre_crdt::authored::tests::a_message_under_another_name_binds_to_its_writer`; `ambre_crdt::authored::tests::a_message_another_user_cut_binds_to_nobody` -- characters another user deleted from a body bind it to no one, though every character left is its author's; `ambre_crdt::authored::tests::a_registry_entry_resolves_nobody_until_the_sync_worker_vouches_for_it` -- an entry alone resolves to no one, and a verified signer answers; `ambre_crdt::authored::tests::the_own_session_resolves_to_its_user` | none | verified |
| `AUTHOR-043` | `INV` | A reader MUST resolve a PeerID through its registry entry only once the Sync worker verified the entry's signature under a key the membership directory binds to the user the entry names, or as `AUTHOR-044` says. | this spec section 3, bind an authored field; `AUTHOR-005`, `AUTHOR-020` | `ambre_crdt::authored::tests::a_registry_entry_resolves_nobody_until_the_sync_worker_vouches_for_it` -- an entry alone resolves to no one, and only the entries their own session wrote go to the check; `ambre_sync::dispatch::tests::a_check_vouches_for_a_registry_entry_only_under_its_users_key` -- an entry another key signed naming Alice, an entry naming a stranger, and the entries of a closed document are not vouched for; `ambre_logic::authorship_tests::a_folded_registry_entry_resolves_once_the_sync_worker_vouches_for_it` -- an entry a snapshot folded resolves to no one, goes to the check once the document is ready, and resolves once vouched for | none | verified |
| `AUTHOR-044` | `INV` | In a document the relay does not hold, an entry the signed-in user's own key signed MUST resolve to that user. | this spec section 3, bind an authored field; `AUTHOR-043` | `ambre_sync::dispatch::tests::a_check_vouches_for_the_users_own_entries_in_a_document_the_relay_lacks` -- an entry another key signed under that name is refused, and a document the relay holds answers by its directory alone | none | verified |
| `AUTHOR-048` | `INV` | Given a delta or a registry entry of a member who left or was removed, that the caps of the walked log admit, the client MUST name the member the signed log bound its key to. | this spec section 3, bind an authored field; `ambre-spec-membership.md`, `SYNC-215`, `SYNC-300`, `SYNC-306` | `ambre_sync::updates::tests::a_past_member_is_named_for_what_the_log_admits_of_them` -- a member who left, one an owner removed and one who left the space alone are named, a delta past the signed cap reaches no document, and a cursor of the three resolves to nobody; `ambre_sync::dispatch::tests::a_check_vouches_for_the_entry_of_a_member_who_left` -- the entry their own key signed is vouched for, and one another key signed is refused; `ambre_belt::murmure::tests::the_words_of_a_member_who_left_stay_under_their_name` -- browser tier: Bob leaves a public channel, and Ada reloads and reads his words under his name; `ambre_belt::murmure::tests::a_direct_message_outlives_the_leave_of_its_creator` -- browser tier: the member who created a direct message leaves it, and it opens with his words under his name | none | verified |
| `AUTHOR-045` | `INV` | The registry entries of a local copy MUST go to the check whether the copy lands before or after the document is ready. | this spec section 3, bind an authored field; `AUTHOR-043` | `ambre_logic::authorship_tests::a_copy_restored_after_the_ready_has_its_entries_checked`; `ambre_logic::authorship_tests::a_folded_registry_entry_resolves_once_the_sync_worker_vouches_for_it` -- entries held at the ready | none | verified |

* **Budget.** one row of `ambre-spec-budgets.md section 1`, the check of one received delta. It
  decodes the blob metadata without importing it, and compares one PeerID per author. An
  application check on top of it cites its own row. Checking a snapshot costs one import and one
  comparison.
* **Boundary.** the session nonce rides inside the sealed payload (`AUTHOR-010`), so the relay
  learns nothing beyond the `ZK-007` set. The registry is document content, sealed like the rest.
* **Verification.** 56 `verified`. Every delta is checked, and every row on it holds by a test.

---

## 2. WHAT EACH USER SEES

| Alice does | Mallory does | The document | What each user sees | Test |
|---|---|---|---|---|
| sends a message | nothing | one message, under the PeerID of Alice's session | the message, by Alice | none |
| nothing | signs a delta that edits Alice's message under the PeerID of Alice's session | unchanged: every client refuses the delta (`AUTHOR-012`) | the message as Alice wrote it | `ambre_logic::authorship_tests::a_delta_carrying_an_operation_not_its_signers_is_refused_whole` |
| opens the document on a second device | nothing | a second PeerID and registry entry for Alice | both sessions resolve to Alice | none |
| writes under a PeerID her session registered | searches a nonce that derives the same PeerID from her own key, and signs a delta under it | unchanged: every client refuses the delta (`AUTHOR-032`) | Alice's operations stay Alice's | `ambre_logic::authorship_tests::a_peer_id_another_session_registered_is_refused` |
| nothing | writes a registry entry that maps a PeerID of Mallory to Alice | the entry is present and resolves to nobody (`AUTHOR-005`, `AUTHOR-020`) | Mallory's operations stay Mallory's | `ambre_crypto::peer::tests::an_entry_resolves_to_the_user_who_signed_it_alone` |

---

## 3. MODEL

**CRDT containers.** one per document, the peer registry.

- `"peers"` (Map) -- from a PeerID, as 16 hexadecimal digits, to a `PeerEntry` as bytes. An absent
  key means the PeerID resolves to no user.

**The derivation.**

```text
nonce   = 128 random bits, drawn when the client opens the document
peer_id = first 8 bytes, little-endian, of BLAKE2b-512(b"ambre-peer-v1" || signing_pubkey || nonce)
entry   = Ed25519 signature over b"ambre-peer-entry-v1" || document || peer_id || nonce
```

A PeerID of `u64::MAX` is moved to the value below it, because Loro reserves that one.

```rust
pub struct PeerId(u64);
pub enum SessionNonce {}  // the role of `FixedBytes<SessionNonce>`, 16 bytes
pub struct PeerEntry {
    pub user: Id<User>,
    pub nonce: FixedBytes<SessionNonce>,
    pub signature: FixedBytes<Signature>,  // by `user`, over the document, the PeerID and the nonce
}
pub fn derive_peer_id(
    signing_pub: &FixedBytes<PublicKey>,
    nonce: &FixedBytes<SessionNonce>,
) -> PeerId;
```

**Sync derives, Logic compares.** The Sync worker holds the signing key and the directory, so it
derives every PeerID. The Logic thread holds the document, so it compares. Neither needs the
other's state.

**Open a document.**

1. The Sync worker draws the nonce of the session, or keeps the one an open document holds.
2. It derives the PeerID, signs the registry entry, and sends both to the Logic thread.
3. The Logic thread sets the PeerID on the document and writes the entry at once.
4. Until the PeerID arrives, the Logic thread holds each edit, applied under the PeerID once it lands
   (`AUTHOR-026`). A switch of sheet or a move of the active cell is applied at once, and held among
   the edits too. Each edit then lands where the user made it (`AUTHOR-054`). One whose sheet is gone
   writes nothing, and the user is told (`AUTHOR-056`).
5. A local restore in that wait is shown at once and kept. A restore may write, and a write under
   the provisional PeerID never travels. So the PeerID rebuilds the document from a fresh state and
   runs the restore again (`AUTHOR-027`). The Sync worker sends the PeerID before it fetches, so
   the rebuild drops nothing from the relay.
   The view stays the same one across the rebuild. The fresh state takes the last window that view
   asked for, and counts its answers on from there (`AUTHOR-055`).

   The view shows that copy already, and may have told the Logic thread what it applied. The rebuilt
   page keeps those counts, and tells the view no change of the text (`AUTHOR-053`). With counts
   that began again, a first letter moves past text the view had seen.

   The document a page opens at boot reads its copy back only once its session identity landed.
   Its open waits for the kept pins of the signed-in user (`ambre-spec-membership.md`,
   `SYNC-244`). Its copy lands under that identity and takes no rebuild.
6. A document this client creates is rebuilt the same way. It is written at once, so it shows, and
   written again from a fresh state under the PeerID. That whole content is its first update, sent
   once the Sync worker holds the document. Each edit waits until that update has left. Murmure
   does so for each document of a channel and for the document of a space.
7. The local store saves the PeerID and its nonce at the identity, before any operation under it.
8. Once the relay's replay is done, each earlier session in the store sends what it wrote past what
   the relay is known to hold. Its own nonce seals it. A session the relay holds whole
   is dropped from the store (`AUTHOR-028`). What the relay holds is a lower bound, so an operation
   may travel twice, and an import skips it.

A second device, a second tab and a reopen each draw a new nonce, so each writes under its own
PeerID. Two writers never share one, which is the invariant a Loro document needs.

**Send a delta.**

1. The Logic thread exports the operations of its own PeerID since the last export.
2. The first delta of the session carries the registry entry, written at the open. The entry alone
   never sends, and the undo stack never sees it.
3. The Sync worker seals the nonce and the delta together, and signs the envelope.

**Receive a delta.**

1. The Sync worker checks the signature and opens the payload (`ambre-spec-sealed-envelope.md`).
2. It derives the PeerID from the signer key and the nonce of the body.
3. It forwards the delta, the nonce, that PeerID and the user its signer resolves to (`SYNC-114`).
4. The Logic thread reads the PeerIDs of the delta from the Loro blob metadata, with no import.
5. One PeerID other than the derived one refuses the whole delta, and so does a blob that is not
   an update. The log names the document and the user, never the payload.
6. It imports the delta. An application check on the operations, when one exists, runs just before.
   Murmure carries its deltas as Loro JSON updates, so its check reads them with no document.

**Resolving a PeerID to a user.** A reader looks the PeerID up in the registry and recomputes the
hash from the entry. A match resolves to the user of the entry. A mismatch or an absent entry
resolves to nobody. The registry survives a snapshot, where the signed deltas do not.

**Bind an authored field** (`AUTHOR-039`). A comment, a reply, a suggestion and a reaction name
their author in a field the writer fills. The Logic thread reads no operation of a Trame, Toile or
Prose delta before import, so the reader binds the field instead. The PeerID that created a
container never changes, and Loro names the last writer of each key and each character.

1. Each PeerID resolves to a user: this session's own, or the signer of an accepted delta.
   Any other PeerID resolves once the Sync worker vouched for the entry its own session wrote,
   and to nobody before (`AUTHOR-043`).
   A document the relay does not hold has no directory. Its one member is the signed-in user, whose
   own key vouches there for what an earlier session of theirs wrote (`AUTHOR-044`).
   A member who left or was removed has no row in the members answer. The signed log bound their
   key, so it still names them for what its caps admit (`AUTHOR-048`).
2. A map binds to the user its creating PeerID resolves to.
3. It binds to no user once a write to one of its authored keys, or inside the container a key
   holds, resolves to another user. A deletion inside that container is such a write: the reader
   keeps, per container, the PeerIDs of every operation the log holds in it.
4. The application shows the map only when the bound user equals the user its field names.

A forged message then shows under no name, and a correction by another member hides the message
rather than speak for its author. Every peer holds the same operations, so every peer binds alike.
The application rows are `TOILE-FEAT-115`, `TOILE-FEAT-116`, `PROSE-FEAT-358` and `PROSE-FEAT-359`.
Murmure checks each operation before import instead (`MURMURE-082`). Trame stores no authored field.

**Open from a snapshot, in steps.** A snapshot is pending until a member other than its author
confirms it (`SRV-126`).

1. A cold open starts from the latest confirmed snapshot, and replays every delta after it
   (`AUTHOR-015`). Every one of those deltas passes the check above.
2. A client that now holds the deltas a pending snapshot covers imports the snapshot on the side.
3. It compares the operations of the snapshot with its own, up to the horizon of the snapshot.
4. It confirms a match (`AUTHOR-016`), and reports a mismatch (`AUTHOR-017`).

The next member to open cold is the natural confirmer: it has just replayed the very deltas the
snapshot covers.

**A confirmation is signed** (`AUTHOR-031`). The confirmer signs the document, the snapshot, its
horizon, its author and the digest of the sealed blob it checked. The relay keeps the signature and
serves it with the snapshot (`SRV-284`). The relay sees every byte of the blob, so it learns nothing
new. The digest binds the signature to one blob. A writer who seals a second blob under the same
identifier and horizon carries no confirmation over to it (audit `W101`).

**A confirmation signs a head where the walk readmits** (`AUTHOR-038`). A confirmer whose walk
readmits a writer signs the head of that walk too, under a new domain. Its state took each delta of
that writer under the head the delta signed, so the head dates what it vouches for. An open then
admits a fold past the lifted cap (`ambre-spec-membership.md`, `SYNC-317`). A state that holds a
write the walk refuses is read again, and confirms nothing. A confirmation with no head keeps the
bytes of version 2, so no stored signature changes.

**A cold open trusts a snapshot whole only under that signature** (`AUTHOR-030`, audit `N31`).
The relay's word that a member confirmed a snapshot proves nothing. The open checks four things:

1. The confirmer is the key the membership log holds for a present member, and not the author
   (`AUTHOR-035`). A past member counts for a digest their removal names (`SYNC-401`).
2. The author signed no binding of the confirmer's key, unless the author is a present owner
   (`AUTHOR-034`, `AUTHOR-036`).
3. The signature verifies over the snapshot the relay names, its horizon, its author and the
   digest of the blob the open downloads.
4. That blob verifies under that author.

**A confirmer is a member at the horizon.** The open reads the log at the head of its walk. That
head holds every removal up to the horizon, so a removed member confirms nothing new. A horizon is
a relay number, and no log place maps to it. So the removal names the snapshots that stood then, and
any other one is checked after the replay.

**An editor never counts their own guest.** An editor may invite a second account of their own. A
confirmation by that account would let the editor vouch for their own snapshot, so the open does
not count it (audit `W203`). The rule reads every binding: a member an editor ever bound counts for
none of that editor's snapshots.

**An owner counts the members the owner invited.** The owner chose so on 2026-11-19. An owner
invites most members, so the editor rule would leave every owner snapshot unconfirmed. The price is
stated: an owner and a guest of that owner make a forged snapshot read as checked. An owner demoted
to editor falls under the editor rule again.

**A binding keeps the standing its owner had.** The first owner of a document invites most members,
then may leave or lose the role. The members they invited as an owner still confirm for each other
(`AUTHOR-041`). The creator of a document has no other binding, since nobody invites them. So the
role change that demotes them stands for them too, under the owner who signed it. A creator who
demotes themself has none, and a member they invite after that counts for nobody.

The limit is stated. The members a past owner invited can vouch for each other's snapshot, even a
forged one. A present owner who distrusts a past owner thus removes these members too.

A snapshot this user built opens whole on its own word. Any other snapshot is held back and
checked once the replay is done, as a snapshot its author confirmed alone is. The open then starts
from a reference whose confirmation holds, or from the first delta.

**A registry entry is signed by its user** (`AUTHOR-019`). The PeerID is a public hash, so anyone
could write an entry that derives correctly for another user. The signature is what only that user
can make. A snapshot can therefore attribute an operation only to a user who wrote in the document
(`AUTHOR-020`). So an author cannot forge the work of a member invited later.

**An author may confirm its own snapshot** (`AUTHOR-021`). The reference is the latest snapshot
another member confirmed, which the relay keeps (`SRV-131`). Past it, the snapshot may hold
operations of another user only where that user signed the delta, and the relay keeps those
deltas (`SRV-130`).

A reader checks it on open. It reads the operations of each other user past the reference, and
compares them with the deltas that user signed. A difference is a forgery: the reader refuses the
snapshot and opens from the reference (`AUTHOR-022`). The deltas kept are only what others wrote,
so they stop growing while one author writes alone (`SRV-132`).

**A kept delta may wait on a dropped one.** The relay drops the deltas of the author, and keeps
those of the others. A kept delta written on top of a dropped one then waits, and the document
shows none of it. The check reads it on a copy, over the operations the snapshot lends
(`AUTHOR-049`). A lent operation counts as signed by no one, so the snapshot gains nothing by
moving one there.

**A pending delta is covered by nothing** (`AUTHOR-052`). The CRDT keeps a delta that waits on a
missing operation, and leaves it out of each export. A snapshot that named its number would let the
relay drop it, and a local copy that named it would never ask for it again. So one function gives
the last number covered, to every caller.

**What an author gains by a false snapshot.** They change their own dropped history, and nothing
else. Each other operation is compared with a signed delta, or names a session that is not the
author's. Murmure also puts each unsigned operation through the rules of a delta
(`ambre-spec-murmure-engine.md`, `MURMURE-950`). Trame, Toile and Prose have no such rule: there,
any writer may write anything in the document.

**Every check has an answer** (`AUTHOR-050`). An open that waits on a held snapshot is ready only
once the check answers. The answer needs no network, so no timer bounds it. A mismatch or an
`unchecked` answer makes the document ready without the snapshot. It then holds the reference and
the deltas kept.

**What the user reads without the snapshot.** Where a kept delta waits on a dropped one, the user
reads a notice that some changes cannot be shown. A Murmure space or channel whose creation was
dropped fails to open.

**Why the check is deterministic.** It reads the delta, its signer and its nonce, and the
registry as the deltas before it left the document. It reads no arrival order of its own: the relay
numbers every delta, and each peer applies them in that order. So every peer reaches the same
verdict on the same delta (`AUTHOR-007`).

**The margin of a PeerID.** A PeerID is 64 bits, because Loro holds a PeerID in a `u64`. A writer
who knows a PeerID of another member can search a nonce that derives it from the writer's own key.
The search costs 2^64 BLAKE2b blocks, divided by the number of PeerIDs the target holds. The
attacker of `ambre-spec-zero-knowledge.md` section 2, 100 GPUs for one year, computes about that
many. So the derivation alone does not bind a PeerID to one author.

The registry binds it: the first session that registers a PeerID keeps it. A delta under that
PeerID from another nonce is refused (`AUTHOR-032`). Only an entry the session of that PeerID wrote
counts, so an entry another writer planted claims nothing. A collision search buys a refused delta,
and no operation under the PeerID of another member. The relay cannot hold this check: the nonce
and the PeerID ride sealed (`AUTHOR-010`).

The client keeps the nonce of the first accepted delta of each PeerID, outside the document, and
reads it first (`AUTHOR-040`). A writer can rewrite any key of the registry, so the registry alone
answers only for a PeerID no accepted delta named (audit `W430`). The nonce is kept at acceptance,
before a replay imports the delta (audit `W431`).

An open Murmure channel and an open space hold the check (`AUTHOR-033`). A `meta` or a space
delta that arrives while its document opens keeps its signer. The open then checks each delta in
arrival order, against the registry the payloads before it built (`AUTHOR-037`).

**Code.**

* `crates/ambre-crypto/src/peer.rs` -- the nonce, the derivation, the signed entry and its resolution;
* `crates/ambre-core/src/authorship.rs` -- the registry map and the entry bytes;
* `crates/ambre-sync/src/updates/open.rs` -- the session identity per open, and the derived PeerID;
* `crates/ambre-crdt/src/session.rs` -- the check of a PeerID against the registry, which the
  Logic thread and the Murmure engine share;
* `crates/ambre-crdt/src/authored.rs` -- the signers of the accepted deltas, and the binding of an
  authored field to its user;
* `crates/ambre-logic/src/data/command.rs` -- the gate on edits;
* `crates/ambre-logic/src/data/remote.rs` -- the check before import;
* `crates/ambre-logic/src/data/lifecycle.rs` -- the unsent edits of earlier sessions;
* `crates/ambre-murmure/src/logic/delta/authorship.rs` -- the check of a channel delta, the
  registry included;
* `crates/ambre-murmure/src/logic/delta/import.rs` -- the check of a payload kept while its
  document opens;
* `crates/ambre-murmure/src/logic/opening.rs` -- the `meta` deltas an opening channel keeps;
* `crates/ambre-murmure/src/logic/runtime/spaces/lifecycle.rs` -- the deltas an opening space keeps;
* `crates/ambre-logic/src/persistence/store.rs` -- the sessions the local store keeps;
* `crates/ambre-trame/src/logic/sync.rs` -- the entry write and the export cursor, as in Toile
  and Prose.

---

## 4. SURFACE

The binding has no control of its own.

| Trigger | Behaviour |
|---|---|
| a delta arrives with a forged PeerID | nothing changes on screen, and the client logs the document and the signer, never the payload (`ZK-006`) |
| a document opens | the client draws a new nonce and a new PeerID for the session |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A PeerID derives from a key and a nonce | a PeerID equal to a hash of the signing key alone | two sessions of one user, on two devices or two tabs, would write under one PeerID, and a Loro document forbids two concurrent writers on one PeerID |
| A PeerID derives from a key and a nonce | a PeerID bound on first sight, with no derivation | the binding would depend on which delta a client receives first, and two clients could disagree |
| The registry binds a PeerID to its first session | the relay refuses a PeerID that another user registered | the relay would read the PeerID and the nonce, which ride sealed (`AUTHOR-010`, `ZK-007`), and would learn which sessions write together |
| The registry binds a PeerID to its first session | a PeerID wider than 64 bits | Loro holds a PeerID in a `u64`, so a wider hash is truncated back to 64 bits before any operation carries it |
| The registry is document content | a registry held and signed by the relay | the relay would become the authority on who wrote what, which the key model per member refuses |
| An authored field binds at read | a check of each operation before import, as Murmure runs | a binary Loro delta names its operations only once imported, and a copy of the document per delta costs its whole size on every arrival |
| A forged delta is refused before import | an import followed by a filter at display | the filter detects and prevents nothing: a last-writer-wins value is already overwritten when the display reads it |
| One check per delta | a signature on each operation | a signature per operation multiplies the cost by the operation count, and the delta signature already covers every operation it carries |
| Sync derives the PeerID, Logic compares | the Logic thread derives it | the Logic thread would need the signer key of every delta and the hash, and it holds neither today |
| The registry entry is written at the open | the entry written on the first export | the entry would split the undo group of the first edit, and two edits would undo as two steps |
| A snapshot is confirmed by another member | trusting the snapshot whole | its author could write any operation under the PeerID of another member, and every cold open would believe it |
| A snapshot is confirmed by another member | a signature on each operation | it would sign every keystroke, and the delta already carries one signature |
| A confirmation is signed by its confirmer | the relay's status alone | the relay and one writer would make a forged snapshot read as checked, and every cold open would adopt it (audit `N31`) |
| The confirmer is one the author did not bind | any key the log bound | an editor would invite a second account and confirm their own snapshot with it (audit `W203`) |
| The confirmation signs a digest of the blob | the identifier and the horizon alone | a writer would seal a second blob under the same identifier, and a genuine confirmation would vouch for it (audit `W101`) |
| The confirmer is a key the log ever bound | a member the log still holds | a snapshot confirmed by a member who left would lose its trust, and every open would replay from the first delta |
| A registry entry is signed by its user | dating each operation against the membership log | an operation carries no trusted time, and a log position per operation would weigh on every delta |
| An author alone confirms its own snapshot, checked after the fact | no snapshot until another member confirms | a document shared once and then edited alone would pile up deltas for ever, and replay them all at each open |
| An author alone confirms its own snapshot, checked after the fact | a purge after a delay, the snapshot marked unverified | a forged snapshot would stay the only record, and a mark does not tell the reader what was forged |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A PeerID holds 64 bits of margin, and no more.** Section 3 states why the registry binds it
  and the derivation does not. A delta can wait on an operation, and its PeerID's first entry with
  it. The next delta under that PeerID is then checked against the registry the peer holds.

* **A gap no directory names stops the compaction.** The relay keeps each delta past the gap, and a
  cold open replays them all. The relay asks again while members write, and each ask uploads a
  snapshot that covers nothing new. A segment keeps the bound of its size, on the messages a client
  reads. A space document and a `meta` have none. A relay that injects a delta no member signed
  gains no more than one that never asks for a snapshot.
* **A local restore is not checked.** It imports with no check, so whoever wrote the local store
  can still place any operation in it. A snapshot from the relay is checked (section 1.4).
* **A folded entry resolves once the Sync worker vouched for it.** A writer may name another user
  in the entry of their own PeerID, and Logic holds no signing key to check it. Once the document
  is ready, Logic sends the entries no accepted delta answers for. The Sync worker answers with
  those that verify under the walked directory (`AUTHOR-043`, audit `W700`). Until then, and for a
  document opened offline, a comment, a suggestion or a reaction of a folded PeerID shows under no
  name. The check costs one Ed25519 verification per folded session, once per open.
* **The first nonce of a folded PeerID is the registry's.** A peer that opened from a snapshot did
  not see the first delta of each PeerID the snapshot folds. A rewrite of such a key still lifts
  its claim on that peer, at the cost of a second preimage (`W102`).
* **A removal leaves no writer.** A member may still delete a reaction or a message of another, as
  any edit of the document may delete what another wrote. A cut inside an authored text unbinds it
  instead (audit `W703`).
* **The writers of each container cost one read of the log.** The first read after an open reads
  every operation the log holds. Each later read takes only the operations written since. The
  index keeps one entry per container ever written.
* **A migration step is frozen on one canonical document.** Each step runs on a document of the
  version it leaves (`AUTHOR-024`). A step whose output depends on content that document lacks can
  still drift unseen, and the document is then reported unreadable (`AUTHOR-025`).
* **An edit held past its cap is dropped.** The cap is a row of `ambre-spec-budgets.md section 6`,
  and only a session opened before its unlock reaches it. A held edit naming a block the shown
  restore grew finds no such block after the rebuild, since the block regrows under another id.
* **Unsent edits wait for an open from the local store.** Only the boot open restores the cache, so
  a document reopened inside the page sends an earlier session's edits at the next boot open
  (`AUTHOR-028`). Edits left unsent before the store kept sessions never travel: no nonce was kept.
* **The relay history of an older build no longer opens.** Its deltas carry random PeerIDs.
  Nothing has shipped, so no migration is planned.
