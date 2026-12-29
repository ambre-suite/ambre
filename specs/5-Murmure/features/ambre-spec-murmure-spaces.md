# AMBRE -- FEATURE: SPACES AND THE CHANNEL CATALOGUE
**Type:** Vertical (feature)

> A team gathers in a space. The space lists its public channels, and any member joins one with no
> one else online. A guest reaches only the channels a member invites them into.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `MURMURE`, shared with
`ambre-spec-murmure-schema.md` and every feature of this application.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-031` | `INV` | A space MUST be a document, and its members MUST be the members of that document. | this spec section 3 | `ambre_murmure::logic::space_tests::a_new_space_is_one_document_that_holds_no_member`; `ambre_server::routes::channels::tests::a_new_space_has_its_creator_as_its_one_owner` -- database tier, the members are the relay's rows for that document | none | verified |
| `MURMURE-032` | `INV` | A member with the viewer role on the space MUST NOT change the catalogue. | this spec section 3; `SRV-008` | `ambre_logic::spaces::tests::a_viewer_creates_no_channel_and_adds_no_category` -- the client refuses before any write; `ambre_server::routes::channels::tests::a_viewer_or_a_stranger_registers_no_channel` -- database tier | none | verified |
| `MURMURE-033` | `INV` | The catalogue MUST hold the key of each public channel it lists, sealed under the key of the space. | this spec section 3; `ambre-spec-murmure-schema.md section 3` | `ambre_murmure::logic::space_tests::a_listed_channel_carries_its_name_topic_category_position_and_key`; `ambre_sync::channels::tests::a_sealed_channel_key_opens_for_its_own_channel_and_space_only`; `ambre_logic::spaces::tests::a_public_channel_is_listed_with_its_sealed_key_once_the_relay_holds_it` | none | verified |
| `MURMURE-034` | `INV` | A guest of a channel MUST NOT be a member of the space document. | this spec section 3 | `ambre_server::routes::channels::tests::a_self_join_from_outside_the_space_is_refused` -- database tier, a guest holds a row on a channel and none on the space; `ambre_server::routes::channels::tests::a_channel_takes_only_free_documents_of_its_creator` -- database tier, the space document never enters a channel | none | verified |
| `MURMURE-236` | `INV` | A removal from a channel MUST count as verified when the log of its space holds a signed removal of the same member. | this spec section 3; `SYNC-106` | `ambre_sync::membership_log::tests::a_channel_log_heeds_the_word_of_its_space`; `ambre_sync::channels::tests::a_listed_meta_walks_under_the_word_of_its_open_space` -- the channel log walks under the word of the open space | none | verified |
| `MURMURE-254` | `INV` | A key link of a public channel MUST count as verified when an admin its space still holds signed it. | this spec section 3; `SYNC-121`, `SRV-146` | `ambre_sync::membership_log::tests::a_channel_log_heeds_the_word_of_its_space` -- a link a space admin signed counts as verified; `ambre_sync::channels::tests::a_listed_meta_walks_under_the_word_of_its_open_space` | none | verified |
| `MURMURE-301` | `INV` | A space with no retention set MUST keep every segment. | this spec section 3 | not built | unbuilt -- lands with the `Space retention` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-302` | `OBS` | The interface MUST state the retention as a range: at least its duration, at most that plus the span of a segment. | this spec section 3 | not built | unbuilt -- lands with the `Space retention` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-583` | `OBS` | The sidebar MUST offer a signed-in user a control that creates a space, and the new space MUST show in the sidebar once created. | this spec section 4 | `ambre_murmure::chrome_relay::a_space_created_from_the_sidebar_shows_in_it` -- wasm tier, a blank name sends nothing, a name sends the creation and the space lists once its catalogue lands | none | verified |
| `MURMURE-584` | `OBS` | A space MUST offer its owner and its editors a control that creates a public channel in it, and the new channel MUST open once created. | this spec section 4 | `ambre_murmure::chrome_relay::an_admin_creates_a_public_channel_that_opens_once_created` -- wasm tier, an editor creates the channel last in the catalogue, a viewer is offered no control, and the created channel shows | none | verified |
| `MURMURE-585` | `OBS` | A space MUST offer its owner a control that opens its people, where the owner invites another user. | this spec section 4; `SYNC-409` | `ambre_murmure::chrome_relay::the_owner_of_a_space_opens_its_people_to_invite_another_user` -- wasm tier, an editor is offered no control; `ambre_app::shell::people::tests::an_invite_no_account_answers_keeps_the_address` -- wasm tier, the invite asks for the key of the address on the space document | none | verified |
| `MURMURE-847` | `OBS` | In a space with channels, the head of each category and of the channels to join MUST show its owner and its editors a `+` on hover or focus, whose press opens the dialog that creates a channel on a public one, and the foot of the sidebar MUST hold no control of the space. | this spec section 4; `MURMURE-584` | `ambre_app::shell::murmure_regions::a_category_head_offers_a_plus_that_creates_a_channel` -- wasm tier: a viewer sees no `+`, the direct messages offer none, the `+` is clear until pressed, and the dialog sends the creation in the space | none | verified |
| `MURMURE-969` | `OBS` | The dialog that creates a channel MUST ask an owner or an editor of the space whether it is public or private. | this spec section 4; `MURMURE-584` | `ambre_murmure::ui::channel_form_state::tests::the_dialog_creates_the_channel_the_user_picked` -- the creation it asks for follows the choice; `ambre_app::shell::murmure_regions::a_new_private_channel_offers_to_invite_until_someone_writes` -- wasm tier: an owner picks Private on a category; `ambre_belt::murmure::tests::private_channel::a_private_channel_shows_to_the_member_invited_alone` -- browser tier: a member of the space outside the channel reads nothing of it | none | verified |
| `MURMURE-970` | `OBS` | The dialog that creates a channel MUST keep the name typed when the creation fails. | this spec section 4; `MURMURE-969` | `ambre_murmure::ui::channel_form_state::tests::a_refused_creation_keeps_the_dialog_and_the_name` -- a second try mints a new channel; `ambre_app::shell::murmure_regions::a_viewer_creates_a_private_channel_and_a_refusal_keeps_its_name` -- wasm tier: the alert, the name, then the dialog closed once the relay holds the channel | none | verified |
| `MURMURE-987` | `OBS` | The forms that create a channel, create a space and join one MUST obey an Enter that follows the last letter at once. | this spec section 4; `MURMURE-970` | `ambre_app::shell::murmure_regions::an_enter_right_after_the_name_creates_the_channel` -- wasm tier: the page has not drawn its button yet, and a blank name creates nothing; `ambre_app::shell::murmure_regions::an_enter_right_after_the_text_obeys_in_the_space_screen` -- wasm tier: the space and the link | none | verified |
| `MURMURE-973` | `OBS` | The dialog that creates a channel MUST offer a viewer of the space a private one alone. | this spec section 4; `MURMURE-584`, `MURMURE-972` | `ambre_murmure::ui::channel_form_state::tests::no_sequence_creates_what_the_role_refuses` -- random messages; `ambre_app::shell::murmure_regions::a_viewer_creates_a_private_channel_and_a_refusal_keeps_its_name` -- wasm tier: no choice shows, and a line says who creates a public one | none | verified |
| `MURMURE-974` | `OBS` | The dialog that creates a channel MUST say who will read the channel. | this spec section 4; `MURMURE-969` | `ambre_app::shell::murmure_regions::a_new_private_channel_offers_to_invite_until_someone_writes` -- wasm tier: the words follow the choice | none | verified |
| `MURMURE-971` | `OBS` | A private channel just created MUST show a card that offers to invite, until another member is in it or a message is. | this spec section 4; `MURMURE-501` | `ambre_app::shell::murmure_regions::a_new_private_channel_offers_to_invite_until_someone_writes` -- wasm tier: the card opens the list of the members, and the first message takes it away; `ambre_belt::murmure::tests::private_channel::a_private_channel_shows_to_the_member_invited_alone` -- browser tier: the composer under the card takes a message | none | verified |
| `MURMURE-972` | `OBS` | The group of the private channels of the space shown MUST show every member a `+` on hover or focus, with no private channel too, whose press opens the dialog on a private channel. | this spec section 4; `MURMURE-847`, `MURMURE-969` | `ambre_app::shell::murmure_regions::a_viewer_creates_a_private_channel_and_a_refusal_keeps_its_name` -- wasm tier: a viewer of an empty space presses it; `ambre_app::shell::murmure_regions::a_space_with_no_channel_of_the_user_shows_its_channels_to_join` -- wasm tier: the head stands over the channels to join | none | verified |
| `MURMURE-980` | `OBS` | The menu of the switcher MUST let a member leave the space, and an owner delete it. | this spec section 4; `MURMURE-258` | `ambre_app::shell::murmure_regions::the_switcher_leaves_the_space_and_an_owner_deletes_it` -- wasm tier: each press asks the shell, and a viewer reads no delete | none | verified |
| `MURMURE-848` | `OBS` | The menu of the space switcher MUST open the people of the space shown, for each of its members. | this spec section 4; `MURMURE-585`, `MURMURE-711`, `SYNC-409` | `ambre_app::shell::murmure_regions::the_space_switcher_opens_the_people_of_the_space` -- wasm tier: the row follows the spaces, names the roles to an owner, who reads `Invite people` after it | none | verified |

### 1.2 Create a space

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-035` | `POST` | Creating a space MUST make its creator the owner of the space document. | this spec section 3 | `ambre_server::routes::channels::tests::a_new_space_has_its_creator_as_its_one_owner` -- database tier; `ambre_logic::spaces::tests::a_new_space_shows_at_once_and_uploads_whole_once_its_session_is_ready` -- the client creates the document on the relay | none | verified |
| `MURMURE-036` | `FRAME` | Creating a space MUST NOT add a member other than its creator. | this spec section 3 | `ambre_server::routes::channels::tests::a_new_space_has_its_creator_as_its_one_owner` -- database tier, one member row; `ambre_murmure::logic::space_tests::a_new_space_is_one_document_that_holds_no_member` | none | verified |

### 1.3 List a public channel

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-037` | `POST` | A listed channel MUST carry its name, its topic, its category, its position and its key. | this spec section 3 | `ambre_murmure::logic::space_tests::a_listed_channel_carries_its_name_topic_category_position_and_key`; `ambre_murmure::logic::space_tests::an_unset_topic_and_category_are_absent_keys`; `ambre_logic::spaces::tests::a_public_channel_is_listed_with_its_sealed_key_once_the_relay_holds_it` | none | verified |
| `MURMURE-038` | `FRAME` | Listing a channel MUST NOT change the membership of any channel. | this spec section 3 | `ambre_murmure::logic::space_tests::listing_a_channel_writes_the_space_document_alone`; `ambre_server::routes::channels::tests::an_editor_of_the_space_registers_a_public_channel` -- database tier, no member row moves | none | verified |
| `MURMURE-968` | `POST` | A new topic and category of a listed channel MUST replace the old ones, and change nothing else of the catalogue. | this spec section 3; `MURMURE-037` | `ambre_murmure::logic::space_tests::a_listed_channel_changes_its_topic_and_its_category_alone` -- a set and a clear, read by a peer, with the other entry whole | none | verified |

### 1.3a Receive a delta of a space

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-879` | `FAIL` | Given a catalogue entry for a channel in a space other than the home of that channel, the client MUST open the channel as if no catalogue listed it. | this spec section 3; `MURMURE-014`; `SYNC-299` | `ambre_logic::spaces::tests::a_catalogue_entry_of_another_space_opens_nothing` -- a direct message and a public channel of another space, both listed by Mallory, open with no space and no key of hers; `ambre_logic::spaces::tests::a_self_join_hands_the_sealed_key_to_sync_and_writes_no_catalogue` -- the space a self-join names is the home | none | verified |
| `MURMURE-877` | `FAIL` | Given a signed delta on a space document that writes its header or its version after the creating delta, or a root a space does not hold, every client MUST refuse it whole before import. | this spec section 3; `MURMURE-679` | `ambre_murmure::logic::delta::binary::tests::a_hostile_space_delta_is_refused_and_a_catalogue_write_passes` -- a rewritten header and a foreign root are refused, and a name and a catalogue entry pass | none | verified |
| `MURMURE-961` | `FAIL` | Given a signed delta that writes in a catalogue entry a `deleted_at` that is no instant, every client MUST refuse it whole before import. | this spec section 3; `MURMURE-877` | `ambre_murmure::logic::delta::binary::tests::a_hostile_space_delta_is_refused_and_a_catalogue_write_passes` -- a word, a negative number and a fraction are refused, and an instant passes | none | verified |

### 1.4 Join a public channel alone

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-039` | `POST` | A self-join MUST have the Sync worker unseal the key read from the catalogue and wrap it for the joining member alone. | this spec section 3; `SYNC-010` | `ambre_sync::channels::tests::a_self_join_unseals_the_catalogue_key_and_wraps_it_for_the_joiner_alone`; `ambre_logic::spaces::tests::a_self_join_hands_the_sealed_key_to_sync_and_writes_no_catalogue`; `ambre_server::routes::channels::tests::a_member_of_the_space_joins_a_public_channel_alone` -- database tier | none | verified |
| `MURMURE-040` | `POST` | A self-join MUST add an entry the joining member signs. | this spec section 3; `SYNC-106` | `ambre_server::routes::channels::tests::an_accepted_self_join_stores_the_entry_the_member_signed` -- database tier; `ambre_server::routes::channels::tests::a_self_join_whose_entry_claims_another_role_adds_no_member` | none | verified |
| `MURMURE-041` | `FAIL` | Given a self-join entry for a channel the catalogue does not list, every client MUST show the member as unverified. | this spec section 3; `SYNC-108` | `ambre_sync::sharing::tests::the_member_list_admits_a_self_join_only_in_a_marked_log`; `ambre_logic::channels::tests::a_channel_no_catalogue_lists_admits_no_self_join` | none | verified |
| `MURMURE-042` | `FRAME` | A self-join MUST NOT write the catalogue. | this spec section 3 | `ambre_logic::spaces::tests::a_self_join_hands_the_sealed_key_to_sync_and_writes_no_catalogue`; `ambre_server::routes::channels::tests::a_self_join_changes_no_member_of_the_space` -- database tier | none | verified |
| `MURMURE-635` | `FAIL` | Given a catalogue entry whose channel key no writer of the space signed, a member who joins the channel alone MUST NOT adopt that key. | audit `N16`; this spec section 3; `MURMURE-032`; `ambre-spec-membership.md`, `SYNC-211`, `SYNC-229` | `ambre_sync::updates::tests::a_viewers_catalogue_entry_reaches_no_space_document` -- the space document checks its writers against its own log, so a viewer's catalogue entry the relay forwards reaches no document while the owner's lands; `ambre_sync::key_vouch::tests::a_channel_log_no_space_writer_created_is_refused` -- a self-joiner who wrapped a key a viewer chose, under a log the viewer created, is refused at the open, the log a space writer created opens, and a space whose word the open holds not yet decides nothing | none | verified |

### 1.5 Leave a space

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-043` | `POST` | A member leaving a space MUST cause the rotation of the space key and of the key of each public channel. | this spec section 3; `ambre-spec-key-rotation.md` | `ambre_sync::space_rotation::tests::a_space_debt_is_paid_before_any_channel`; `::the_entries_an_older_space_key_sealed_are_rotated_once`; `::a_new_catalogue_keeps_the_rotations_running`; `ambre_sync::sharing::tests::a_public_channel_is_rekeyed_under_the_current_space_key`; `ambre_logic::spaces::tests::an_admin_hands_the_sealed_catalogue_to_sync` -- the space key first, then each public channel | none | verified |
| `MURMURE-044` | `POST` | The catalogue MUST hold the rotated key of each public channel once the rotation completes. | this spec section 3 | `ambre_logic::spaces::tests::a_resealed_channel_writes_its_new_key_once`; `ambre_murmure::logic::space_tests::a_reseal_replaces_the_key_and_nothing_else` | none | verified |
| `MURMURE-045` | `FRAME` | Leaving a space MUST NOT change a channel of the catalogue beyond its key. | this spec section 3 | `ambre_murmure::logic::space_tests::a_reseal_replaces_the_key_and_nothing_else`; `ambre_logic::spaces::tests::a_resealed_channel_writes_its_new_key_once` -- name, topic, category and place stay | none | verified |
| `MURMURE-671` | `POST` | A space leave MUST encapsulate to each member who stays once for all the public channels it re-keys. | this spec section 3; `SYNC-346` | `ambre_sync::sharing::tests::a_public_channel_is_rekeyed_under_the_current_space_key` -- a second channel of the same leave wraps for both members and encapsulates again to neither; `ambre_sync::space_rotation::tests::the_shared_wrapper_drops_once_no_channel_rotates` -- the channel rotations of one leave share one wrapper | none | verified |
| `MURMURE-672` | `FAIL` | Given a key link of a public channel whose signer the space removed or demoted, the client MUST refuse it unless a link of a signer still in force starts from the key it installs. | audit `N29`; this spec section 3; `MURMURE-254`; `ambre-spec-key-rotation.md`, `SYNC-204` | `ambre_sync::chain::tests::a_link_of_a_signer_the_space_removed_stands_only_once_built_on` -- a former space writer and a channel writer the space removed each sign a link to a key of their own at the latest head: both are dropped. An old link of the former writer stands once a present admin built on its key | none | verified |
| `MURMURE-673` | `POST` | A space admin who re-keys a public channel MUST wrap the new key for each member who joined the channel alone. | audit `N30`; this spec section 3; `MURMURE-043`; `ambre-spec-membership.md`, `SYNC-227` | `ambre_sync::sharing::tests::a_channel_rekey_wraps_for_every_self_joiner` -- the walk under the word of the space wraps for two self-joiners, and a word that holds neither wraps for the admin alone | none | verified |
| `MURMURE-234` | `POST` | Leaving a space, or being removed from it, MUST remove the member from every channel of the space, private channels included. | this spec section 3; `SRV-136` | `ambre_server::routes::channels::tests::leaving_a_space_leaves_every_channel_of_it`; `::a_removal_from_a_space_leaves_every_channel_of_it` -- a leave and a removal by an owner, over a public, a shared private and a sole-member private channel | none | verified |
| `MURMURE-235` | `POST` | Each private channel the member leaves that way MUST owe a rotation. | this spec section 3; `SYNC-127` | `ambre_server::routes::channels::tests::leaving_a_space_leaves_every_channel_of_it` -- the shared private channel owes a rotation, the public one owes none | none | verified |
| `MURMURE-237` | `FRAME` | Leaving a space MUST NOT remove the member from a direct message or from a channel of another space. | this spec section 3 | `ambre_server::routes::channels::tests::leaving_a_space_keeps_direct_messages_and_other_spaces` -- a direct message and a channel of a second space keep the member | none | verified |
| `MURMURE-258` | `FAIL` | Given the last owner leaving a space that keeps other members, the client MUST have them name the next owner first. | this spec section 3; `SRV-015`; `ambre-spec-key-rotation.md`, `SYNC-418` | `ambre_logic::spaces::tests::the_leave_of_an_only_owner_names_nobody_in_their_place` -- the engine picks nobody; `ambre_app::shell::departure::tests::the_only_owner_picks_the_next_one_and_leaves` -- wasm tier | none | verified |
| `MURMURE-479` | `FAIL` | Given a member who joined the space again, a removal of the space log signed before that join MUST NOT verify a channel removal. | this spec section 3; `MURMURE-236` | `ambre_sync::membership_log::tests::a_space_word_follows_its_latest_entries_and_adds_no_member` -- a removal, then a join of the same member, removes no one from the channel | none | verified |
| `MURMURE-480` | `FRAME` | The log of a space MUST NOT verify a member of one of its channels. | this spec section 3; `MURMURE-254` | `ambre_sync::membership_log::tests::a_space_word_follows_its_latest_entries_and_adds_no_member` -- an owner and an editor of the space stay unverified in a channel that holds no entry of theirs | none | verified |
| `MURMURE-487` | `POST` | Given the relay's notice that the user lost a space, by a leave, a removal or a delete, the client MUST close the space and tell the view once. | this spec section 3; `ambre-spec-server.md`, `SRV-218`; `MURMURE-234` | `ambre_logic::spaces::tests::a_space_the_user_lost_closes_and_the_view_learns_it` -- the space closes and the view learns it once, where another user's removal or a document no space holds changes nothing | none | verified |

### 1.6 Delete a public channel or a space

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-247` | `POST` | A client MUST hide a deleted channel of the catalogue from every member, a viewer included, unless the relay lists it live. | this spec section 3; `MURMURE-961`, `SRV-502` | `ambre_logic::spaces::tests::a_deleted_channel_shows_only_while_the_relay_lists_it` -- a date alone hides nothing, and a catalogue with no delete asks nothing; `::a_deleted_channel_leaves_the_client_and_the_catalogue_once_the_relay_answers` -- the owner's view drops it at the answer | none | verified |
| `MURMURE-962` | `POST` | A delete marked in a catalogue entry MUST keep its first date until a restore clears it. | this spec section 3; `MURMURE-961` | `ambre_murmure::logic::space_tests::the_delete_of_a_listed_channel_stays_in_its_entry_until_a_restore` -- the other fields and the other entry stay, and a peer that takes the clear before the delete ends alike | none | verified |
| `MURMURE-892` | `FAIL` | Given a catalogue entry that holds no delete and that the relay leaves out, the client MUST keep the entry. | this spec section 3; `SRV-189` | `ambre_logic::spaces::tests::an_entry_the_relay_leaves_out_with_no_delete_stays` -- an admin's client keeps it, while a delete beside it is settled | none | verified |
| `MURMURE-963` | `FRAME` | Settling an old delete MUST NOT remove an entry from the catalogue, whatever the relay says of its channel. | this spec section 3; `MURMURE-892` | `ambre_logic::spaces::tests::an_admin_settles_an_old_delete_on_the_word_of_the_relay` -- a channel the relay holds nowhere keeps its entry and its date past the delay of the trash | none | verified |
| `MURMURE-964` | `POST` | An admin's client MUST clear the delete of a live channel once it is older than one day. | this spec section 3; `MURMURE-962` | `ambre_logic::spaces::tests::an_admin_settles_an_old_delete_on_the_word_of_the_relay` -- a younger delete stays, for its request can be on its way | none | verified |
| `MURMURE-965` | `POST` | The delete of a public channel MUST write its date in the catalogue before the request, and again after the answer when the date is gone. | this spec section 3; `MURMURE-962` | `ambre_logic::spaces::tests::a_delete_writes_its_date_before_and_after_the_relay` -- the date stays when no answer comes; `::a_refused_delete_keeps_the_channel_whole` -- a refusal clears it | none | verified |
| `MURMURE-966` | `POST` | A client MUST close a channel or a space the relay put in the trash, and list the channels of the user again on a restore. | this spec section 3; `SYNC-387` | `ambre_logic::spaces::tests::a_member_loses_what_an_owner_put_in_the_trash_and_finds_it_again` | none | verified |
| `MURMURE-248` | `POST` | Deleting a space MUST delete every channel of the space, then the space document. | this spec section 3; `SRV-143` | `ambre_server::routes::channels::tests::deleting_a_space_deletes_every_channel_then_the_space` -- every channel document is gone, then the space document | none | verified |
| `MURMURE-249` | `FAIL` | Given a space delete from a member who does not own the space document, the relay MUST refuse it. | this spec section 3; `SRV-015` | `ambre_server::routes::channels::tests::a_space_delete_from_anyone_but_its_owner_is_refused` -- an editor and a stranger are refused, and the space and its channels stay | none | verified |
| `MURMURE-250` | `FRAME` | Deleting a space MUST NOT delete a direct message. | this spec section 3; `MURMURE-046` | `ambre_server::routes::channels::tests::deleting_a_space_deletes_every_channel_then_the_space` -- a direct message between the same members stays | none | verified |

### 1.7 Set the retention of a space

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-303` | `POST` | Setting the retention MUST be the act of a space admin, recorded on the relay for the whole space. | this spec section 3; `SRV-111`, `ZK-015` | not built | unbuilt -- lands with the `Space retention` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-304` | `POST` | A client that finds an expired segment MUST remove it from the `segments` list, and show where the history now starts. | this spec section 3; `MURMURE-219` | not built | unbuilt -- lands with the `Space retention` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-317` | `FRAME` | Setting the retention MUST NOT change a key or a membership. | this spec section 3 | not built | unbuilt -- lands with the `Space retention` Story (`ambre-roadmap.md` E5) | unimplemented |

### 1.8 The screen of a space

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-764` | `OBS` | The screen MUST show the way to create a space above the way to join one. | this spec section 3, one screen to create or join | `ambre_app::shell::murmure_regions::the_screen_creates_a_space_and_reads_a_link` -- wasm tier | none | verified |
| `MURMURE-769` | `OBS` | Given a whole link, the screen MUST show the pin of the inviter it carries before the join. | this spec section 3, one screen to create or join; `ambre-spec-membership.md`, `SYNC-236` | `ambre_murmure::ui::space_screen::tests::a_link_reads_no_pin_cut_or_whole`; `ambre_app::shell::murmure_regions::the_screen_creates_a_space_and_reads_a_link` -- wasm tier | none | verified |
| `MURMURE-773` | `OBS` | The sidebar of a space with no channel MUST say so, and offer to create a channel and to invite people, as the role allows. | this spec section 3, one screen to create or join; `MURMURE-584`, `MURMURE-585` | `ambre_app::shell::murmure_regions::an_empty_space_says_so_and_offers_its_controls` -- wasm tier | none | verified |
| `MURMURE-870` | `OBS` | In a space with no channel, the head of its channels MUST show its owner and its editors the `+` of a category head. | this spec section 3, the controls of a space with channels; `MURMURE-773`; `MURMURE-847` | `ambre_app::shell::murmure_regions::an_empty_space_offers_the_plus_on_its_head` -- wasm tier: the owner reads the `+` beside `Channels` and its dialog sends the creation, and a viewer reads none | none | verified |
| `MURMURE-774` | `OBS` | Under the phone width, the screen MUST take the whole view, with a way back. | this spec section 3, one screen to create or join; `features/ambre-spec-murmure-layout.md`, `MURMURE-160` | `ambre_app::shell::murmure_regions::a_phone_opens_the_spaces_on_a_sheet_and_the_screen_on_the_whole_view` -- wasm tier | none | verified |
| `MURMURE-841` | `OBS` | Over the phone width, the screen MUST dim the page behind it with the scrim, and blur nothing. | this spec section 3, one screen to create or join; `MURMURE-764` | `ambre_app::shell::murmure_regions::the_screen_creates_a_space_and_reads_a_link` -- wasm tier: the backdrop reads the scrim colour and no filter | none | verified |
| `MURMURE-842` | `OBS` | Opening the screen MUST put the keyboard focus on its title, which draws no ring. | this spec section 3, one screen to create or join; `CHROME-026` | `ambre_app::shell::murmure_regions::the_screen_creates_a_space_and_reads_a_link` -- wasm tier: the title is the active element and its outline reads none | none | verified |

### 1.9 Create or join from the screen

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-765` | `POST` | The initials of a new space MUST follow its name until the user types initials of their own. | this spec section 3, one screen to create or join | `ambre_murmure::ui::space_screen::tests::the_initials_follow_the_name_until_the_user_types_their_own`; `ambre_app::shell::murmure_regions::the_screen_creates_a_space_and_reads_a_link` -- wasm tier | none | verified |
| `MURMURE-766` | `FAIL` | Given a blank name, the create button MUST stay off, and given a blank link, the join button MUST stay off. | this spec section 3, one screen to create or join; `MURMURE-583` | `ambre_murmure::ui::space_screen::tests::a_blank_name_or_link_keeps_its_button_off`; `ambre_app::shell::murmure_regions::the_screen_creates_a_space_and_reads_a_link` -- wasm tier | none | verified |
| `MURMURE-767` | `POST` | Creating a space from the screen MUST store its initials and its colour in the space document, and show the new space. | this spec section 3, one screen to create or join; `MURMURE-583`, `MURMURE-770` | `ambre_murmure::logic::space_tests::a_marked_space_stores_its_initials_and_its_colour_for_every_member`; `ambre_app::shell::murmure_regions::the_screen_creates_a_space_and_reads_a_link` -- wasm tier, the command carries the mark and the space shows | none | verified |
| `MURMURE-768` | `FAIL` | Given a link whose pin is cut short, the screen MUST say so and join nothing. | this spec section 3, one screen to create or join; `ambre-spec-membership.md`, `SYNC-236` | `ambre_murmure::ui::space_screen::tests::a_link_reads_no_pin_cut_or_whole`; `ambre_app::shell::murmure_regions::the_screen_creates_a_space_and_reads_a_link` -- wasm tier, nothing is sent | none | verified |
| `MURMURE-771` | `POST` | A join MUST open Murmure at the link, as following the link does. | this spec section 3, one screen to create or join; `ambre-spec-membership.md`, `SYNC-236` | `ambre_belt::murmure::tests::a_join_from_the_screen_opens_the_space_and_a_stray_link_says_it_does_not` -- browser tier, the joined space shows and its channel reads | none | verified |
| `MURMURE-772` | `FAIL` | Given a joined link after which the user holds no new space, the screen MUST say that the invite no longer opens a space. | this spec section 3, one screen to create or join | `ambre_murmure::ui::space_screen::tests::a_join_after_which_no_new_space_opens_says_so`; `ambre_belt::murmure::tests::a_join_from_the_screen_opens_the_space_and_a_stray_link_says_it_does_not` -- browser tier | none | verified |
| `MURMURE-776` | `FRAME` | Typing in the screen MUST NOT send anything: only a press of create or of join acts. | this spec section 3, one screen to create or join | `ambre_app::shell::murmure_regions::the_screen_creates_a_space_and_reads_a_link` -- wasm tier: the typed name, initials, colour and link send nothing | none | verified |

* **Budget.** a leave costs one rotation per public channel, bounded by the space leave row of
  `ambre-spec-budgets.md section 1`. Each member who stays costs one exchange for all those
  rotations (`MURMURE-671`).
* **Boundary.** the catalogue and every key in it are sealed with the space document (`ZK-001`).
  The relay holds the public flag and the space of each channel (`ZK-015`).
* **Verification.** 69 `verified`, 5 `unimplemented`. The engine, the Logic thread, the Sync worker
  and the relay's database tier hold a new space, the catalogue and a signed self-join. The relay's
  database tier holds the leave and the delete, and the wasm tier the controls of the sidebar. The
  Sync worker and the Logic thread hold the key rotation on a leave. The guest and the retention are
  unbuilt.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The space holds | Each user sees | Test |
|---|---|---|---|---|
| lists a public channel | is a member of the space | the channel in the catalogue | Bob sees a channel to join | none |
| is offline | joins the public channel alone | a new member row, signed by Bob | Bob reads the channel at once (`MURMURE-039`) | none |
| -- | the relay flips a private channel to public and adds Mallory | a row the catalogue does not back | Mallory listed as unverified (`MURMURE-041`) | none |
| invites Carol into one channel as a guest | -- | Carol in that channel, not in the space | Carol sees that channel alone (`MURMURE-034`) | none |
| leaves the space | stays | rotated keys in the catalogue | Bob reads on, and Alice reads nothing new (`MURMURE-043`) | none |

---

## 3. MODEL

**CRDT containers.** the `space` document of `ambre-spec-murmure-schema.md section 3`: `space`,
`categories` and `channels`.

**Who writes the catalogue.** A space admin is an owner or an editor of the space document. A
member with the viewer role reads it, and the relay refuses a write from them (`SRV-008`).

**Which space may list a channel.** A public channel has one home: the space the relay lists it
in, or the space this session created or joined it from. An open follows an entry of the home
alone (`MURMURE-879`).

**What a delta of a space may write.** A client checks a copy of the space first. The `header`
and the version register are the creating delta's alone, and any other root is refused
(`MURMURE-877`).

**A catalogue entry can say that its channel was deleted.** Its `deleted_at` holds the time an owner
put the channel in the trash (`MURMURE-961`). The first delete keeps its date, and a restore clears
the field (`MURMURE-962`). The field hides nothing alone, because an editor can write it. The relay
hides nothing alone either (`MURMURE-892`).

**Two words settle an entry.** A client asks the relay which channels it holds (`SRV-502`), and only
when its catalogue holds a delete.

| The entry | The relay says | A client shows | An admin's client writes |
|---|---|---|---|
| no delete | anything | the channel | nothing |
| a delete | live | the channel | the clear, after one day (`MURMURE-964`) |
| a delete | in the trash | nothing (`MURMURE-247`) | nothing |
| a delete | neither | nothing | nothing (`MURMURE-963`) |

The delete writes the date first (`MURMURE-965`). A client that stops halfway thus leaves the second
row, which hides nothing. A hidden entry takes no new key of the space until its restore.

**The entry of an erased channel stays.** It costs a few bytes, and one listing at each open of the
space. A removal would rest on the word of the relay alone. A relay that hides a restore could then
take a live channel out of the catalogue.

**A self-join, in steps.**

1. The Logic thread reads the sealed key of the channel in the catalogue, a `SealedChannelKey`, and
   hands it to the Sync worker. No key material reaches the Logic thread (`MURMURE-157`).
2. The Sync worker unseals it with the space key, wraps it for its own exchange key (`SYNC-010`),
   and signs a join entry (`SYNC-106`). It reads the head of the log from the relay first, since a
   member-to-be cannot read the log itself.
3. The relay creates the row only for a member of the space and a channel it holds as public
   (`SRV-105`, `SRV-106`). It stores the signed entry beside the row (`SRV-107`).
4. Every client checks the entry against the catalogue, never against the relay flag. The Logic
   thread tells the Sync worker whether a catalogue it holds lists the channel (`MURMURE-041`).
   The space log must also hold the member, now or before, under the keys the self-join names
   (`SYNC-227`).
5. The joining client walks the key chain back from the key of the catalogue (`SYNC-119`). It
   reads the whole history of the channel, before a rotation too.
6. The open checks the key against the log of `meta` (`SYNC-229`). That log must start at a writer
   of the space, so a key and an anchor a viewer chose root nothing (`MURMURE-635`). The space
   document refuses a viewer's delta anyway (`SYNC-211`).

**A leave takes every channel of the space with it** (`MURMURE-234`). The relay removes the member
from each channel of the space, and each private one owes a rotation (`SRV-136`). The removal from
the space, signed in its log, is what verifies each channel removal (`MURMURE-236`). A guest is
never a member of the space, so a guest's channels are not touched. A space leave skips the
last-owner lockout on each channel: the member leaves the space, so no channel may keep them.

**A self-join re-checks the space.** The join takes a share lock on the space document, then reads
the membership again. A leave that commits first therefore refuses the join, and never races it.

**A deleted space waits with its channels.** Each one leaves every listing, and a restore brings
back those that were live. An erasure takes the channels first and the space document last, so a
failure halfway leaves a space to erase again (`SRV-143`).

**Retention is one setting of the space.** A space admin sets one duration for every channel of the
space (`MURMURE-303`). The relay applies it: a policy in a client would erase nothing while no admin
is online, and the erasure promise would be false. A final segment older than the duration goes,
with its index, its amendments, its thread documents and its files (`SRV-111`, `SRV-156`). A message
therefore stays at least the duration, and at most the duration plus the span of its segment. The
interface states that range, never the duration alone (`MURMURE-302`).

**The keys, on a leave.** An admin need not be a member of a public channel to re-key it
(`SRV-146`). The link it signs is verified by its role in the space, not in the channel
(`MURMURE-254`). The first admin client online after the leave rotates the space key, then the key of
each public channel. Its Sync worker seals each new key under the new space key, and the catalogue
takes the sealed value.

The channel rotations of one leave share one wrapper, so the pair key of each member who stays is
derived once (`MURMURE-671`). The leave then costs one exchange per member, and one AEAD seal per
member for each channel.

The re-key walks the log of the channel under the word of the space (`MURMURE-673`). A member who
joined the channel alone then counts as a member, and receives a copy of the new key. Without that
word, the walk stops at the first self-join, and every member past it loses the channel.

**A removal from the space closes a link signer.** No entry of the channel marks a removal from the
space. So the head a link names cannot tell whether its signer still wrote in the space. A writer
the space holds at its latest entries signs a link at every head of the channel. A signer the space
removed or demoted keeps a link only once a signer still in force built on its key (`MURMURE-672`).
A link to a key of its own, which nobody built on, then counts for nothing.

An admin who re-keyed the channel before the removal keeps that history, because the next re-key
builds on that key.

**The space log speaks from its latest entries.** A removal counts only while no later entry adds
the member back (`MURMURE-479`). Its writers sign a delta at any point of its history. A link
counts on its own only while its signer still writes in the space (`MURMURE-672`). The space log
adds link signers and removals, and never a member of a channel (`MURMURE-480`).

**A sealed entry names its space key.** It starts with the id of the space key that sealed it. An
admin therefore re-keys exactly the channels whose entry names an older space key. A last owner who
leaves names the next one, whom no client picks in silence (`MURMURE-258`).

**One screen to create or join.** The last row of the switcher opens both ways, create above
join (`MURMURE-764`). Create takes a name, initials that follow the name until the user types
their own (`MURMURE-765`), and a colour. A blank field keeps its button off (`MURMURE-766`).
The space document keeps the mark, so every member reads it (`MURMURE-767`). Typing sends
nothing (`MURMURE-776`).

The new space shows at once. Its sidebar says it has no channel, and offers the controls its role
allows (`MURMURE-773`). The content keeps its channel, as a switch of space does (`MURMURE-713`).

**The controls of a space with channels.** The head of each category holds a `+` for the owner
and the editors. The head of the channels to join holds one too, for a member who joined none.
The `+` shows while the pointer rests on the head and under the focus. A screen with no hover
shows it always, as does a phone. A press opens the form that creates a public channel under the
head (`MURMURE-847`).

A space with no channel has no category yet, so the head of its channels holds the same `+`
(`MURMURE-870`).

The menu of the switcher opens the people of the space after the spaces (`MURMURE-848`). Their list
is in `ambre-spec-murmure-members.md`. The foot of the sidebar holds no control of the space.

Join takes the link the owner sent, whose end carries the pin of the inviter (`SYNC-236`). A cut
pin says so and joins nothing (`MURMURE-768`). A whole pin shows before the join (`MURMURE-769`).
The join opens Murmure at the link, as following it does (`MURMURE-771`).

The page cannot read which space a pin opens. So it notes the spaces it held, and a join that
adds none says that the invite no longer opens a space (`MURMURE-772`). On a phone the screen
takes the whole view, with a way back (`MURMURE-774`). A wider window shows it as a dialog over
the page, which the scrim dims and nothing blurs (`MURMURE-841`). The title takes the focus as
the screen opens, so no control draws a ring before the user acts (`MURMURE-842`).

**Code.** `ambre-murmure` holds the space document and its catalogue. `ambre-logic` opens a space
and lists a channel. `ambre-sync` seals, unseals and wraps the keys. The relay registers a channel
and accepts a self-join.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| create or join a space, the last row of the switcher | one screen: a new space by name and mark, with its creator as owner, or a join by the invite link |
| create a public channel, from the `+` of a category head, or from the box of a space with no channel | an owner or an editor lists a new channel, which opens at once (`MURMURE-847`) |
| create a private channel, from the `+` of the private group, or from the dialog of any `+` | for every member: the channel opens with its creator alone, and its card offers to invite (`MURMURE-972`) |
| invite a user into a space, from `Invite people` of the switcher menu, or from the box of a space with no channel | the owner names an email and a role, and the user joins the space document once the key check passes. The owner sends the invitee the link the invite copies, and the invitee opens Murmure from it (`MURMURE-585`, `MURMURE-773`; `ambre-spec-membership.md`, `SYNC-235`) |
| the catalogue of a space | the public channels, grouped by category, joined ones marked |
| join on a public channel | the channel opens, and joins the sidebar |
| invite a guest into a channel | the guest reaches that channel alone |
| leave a space, from the menu of the switcher | a question, which asks the only owner who comes next. The space then leaves the sidebar, and its keys rotate (`MURMURE-980`) |
| delete a space, from the menu of the switcher | for an owner: the space goes to the trash, and a toast takes it back (`MURMURE-980`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The `+` of a category head creates a channel, and the switcher invites | two rows at the foot of the sidebar | the rows sit under the last channel, far from the group they add to, and take a line from the list at every visit |
| A self-join is checked against the catalogue | trusting the public flag of the relay | the relay could flip a private channel to public and show a verified member |
| A guest stays out of the space document | letting a guest read the catalogue | the catalogue holds every public key, so the guest would read every public channel |
| One key per public channel | one key for every public channel of a space | a guest or a bot of one channel would read them all. The leave holds its budget without it: the exchanges cost the leave, and one per member is enough (`MURMURE-671`) |
| The catalogue lists public channels only | private channels in the catalogue | every member of the space reads the catalogue, so it would show each private channel |
| The catalogue names a public channel | the name in the channel `meta` document | a member who has not joined holds no key for `meta`, so the channel to join would have no name |
| The catalogue carries the sealed key | a member online to wrap the key | a join would wait on another member, and a space leave pays for the catalogue with a rotation |
| A space leave takes its private channels | keeping them, and offering to leave | a member an admin removed from the space would keep reading its private channels |
| The relay applies retention | a client applies it | no erasure happens while no admin is online |
| One retention per space | one per channel | two settings for one space, and a member cannot tell which one holds |

---

## 6. NOT BUILT, AND NOT YET RULED

* **Built.** A new space, the catalogue, the public channel it lists, the signed self-join, the
  leave with its key rotation, and the delete of a space. The sidebar creates a space and a public
  channel, and invites a user into a space.
* **Not built.** The guest and the retention.
* **The home of a channel is the relay's word** (`ZK-015`). A wrong one fails the open closed.
