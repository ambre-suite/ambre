# AMBRE -- FEATURE: THE LAUNCHER

**Type:** Horizontal (framework)

> The home screen at the root of the site: sign in, then every document you can open, whatever kind
> it is. Picking one opens it; picking a kind creates one.

It hosts no document content, only chrome, which is why it belongs to no application. One view
lists a spreadsheet, a board and a page, and gains the next kind without a change.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `CHROME`, shared with the
other six documents of the DOM side.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-035` | `INV` | The home screen MUST list every kind of document through one view: it MUST NOT belong to an application. | this spec section 2 | `ambre_app::landing::tests::creatable_types_round_trip_through_doc_path` -- every creatable kind walks one path builder and one parser, so a kind the view named separately would not round-trip | none | verified |
| `CHROME-038` | `INV` | The kind picker MUST offer exactly the kinds whose engine can be instantiated, naming no kind of its own. | this spec section 2 | `ambre_app::home::screen::tests::the_creation_row_offers_each_kind_then_the_open_of_a_file` -- the creation row mounted in a real document carries one control per creatable kind in order under its generic label, and a press creates that kind; `ambre_app::home::screen::tests::the_ambre_menu_lists_its_entries_in_order` -- New document of the Ambre menu offers the same kinds | none | verified |
| `CHROME-044` | `INV` | The home screen MUST perform no cryptography: a name MUST reach it already decrypted. | `ambre-spec-zero-knowledge.md` (`ZK-001`); `UI-THREAD-004` | cargo-deny -- `deny.toml` lets only `ambre-sync` and `ambre-logic` declare `ambre-crypto`, and only the crypto wrappers declare a cipher, so the page's crate cannot name one | none | verified |
| `CHROME-080` | `INV` | A composed name MUST NOT be stored. | this spec section 2; `ambre-spec-zero-knowledge.md` | type-level -- every composition returns a `ComposedName`, with no `Debug`, no `Display`, no `AsRef<str>` and no `Into<String>`, in a crate that takes no `serde`. Its four `compile_fail` doctests show a conversion refused, and its text reaches the tab title and a view alone; `ambre_chrome::composed::tests::only_a_missing_or_blank_name_is_the_placeholder`; ci-gate -- `scripts/crate_boundaries.py` refuses the placeholder spelled outside `composed.rs`, so no composition can be rebuilt as a `String` | none | verified |
| `CHROME-036` | `OBS` | A row of the list MUST show the document's decrypted name. | this spec section 2; `ambre-spec-zero-knowledge.md` | `ambre_app::home::screen::tests::a_row_shows_the_name_or_the_placeholder` -- a named row mounted and read back | none | verified |
| `CHROME-079` | `OBS` | An unnamed document MUST show a placeholder -- never an identifier, a hash, or the kind's own word. | this spec section 2; `ambre-spec-zero-knowledge.md` | `ambre_app::home::screen::tests::a_row_shows_the_name_or_the_placeholder` -- an unnamed row reads the placeholder, which is no creatable kind's word | none | verified |
| `CHROME-043` | `OBS` | A context that carries no kind icon MUST compose the name with the generic kind label, at the point of use. | this spec section 2 | `ambre_chrome::composed::tests::a_tab_title_composes_the_name_with_the_kind_label` -- the one function the tab title is set from | none | verified |
| `CHROME-045` | `OBS` | The sign-in panel MUST show neither route until the server has answered which one applies. | this spec section 2 | `ambre_app::before_home::tests::the_sign_in_waits_for_the_answer` -- the panel mounted with no answer shows neither route, then the answer shows its own | none | verified |
| `CHROME-099` | `OBS` | The recovery words MUST be shown once, at the setup, and be readable nowhere afterwards. | this spec section 2; `ambre-spec-zero-knowledge.md` section 3 | `ambre_belt::account::tests::the_setup_shows_the_words_once_and_the_recovery_reads_them` -- browser tier, the setup shows 24 words, and after the confirmation neither the page, a reload nor the web storage holds them; `ambre_app::account::tests::the_words_show_once_and_leave_with_the_confirmation` -- wasm tier, the list reads the words in order, and the confirmation empties the face; `ambre_app::switchboard::tests::the_words_and_a_refusal_reach_the_keys_face` -- the words reach the keys face alone; type-level -- the words cross the UI thread as a `Confidential<RecoveryWords>`, and `present_words`, named in `account.rs` alone (`ARCH-049`), is the one read of them | none | verified |
| `CHROME-130` | `OBS` | The recovery form MUST show the refusal the Sync worker answers, in the words of that refusal. | this spec section 2; `ambre-spec-zero-knowledge.md`, `ZK-043`; `CHROME-128` | `ambre_belt::account::tests::the_setup_shows_the_words_once_and_the_recovery_reads_them` -- browser tier, a mistyped word, a wrong count and a bad checksum each show their own words; `ambre_app::account::tests::the_recovery_sends_the_words_and_shows_the_refusal` -- wasm tier, the refusal reads as its words, and one with no form shown changes nothing; `ambre_app::switchboard::tests::the_words_and_a_refusal_reach_the_keys_face` -- a refusal of the worker reaches the form | none | verified |
| `CHROME-131` | `OBS` | The setup MUST show the words of a refused passphrase, its reason included, in a line a screen reader announces. | this spec section 2; `ambre-spec-zero-knowledge.md`, `ZK-036`; `ambre-spec-accessibility.md` | `ambre_app::keys_gate::view::tests::a_weak_setup_passphrase_is_announced_with_its_reason` -- wasm tier, the alert line reads the words of the refusal, and each field names it as its description; `ambre_app::switchboard::tests::a_refused_passphrase_reads_on_the_gate_that_asked` -- the refusal reaches the gate, and a toast when no gate shows | none | verified |
| `CHROME-136` | `OBS` | A passphrase the Sync worker refuses, wrong or weak, MUST raise an error toast in the words of the refusal, beside the line of the face that asked. A screen reader MUST NOT announce that toast: the alert line of the face is the one announcement. | this spec section 2; `CHROME-097`; `CHROME-131`; `ambre-spec-accessibility.md`, `CHROME-006` | `ambre_app::switchboard::tests::a_refused_passphrase_raises_a_toast_no_screen_reader_announces` -- a wrong and a weak passphrase on the gate or a form each raise one visual error toast in their words, and a refusal of the recovery words reads on the form alone; `ambre_chrome::chrome_ui::a_visual_toast_is_hidden_from_a_screen_reader` -- it reads the hidden state of a visual and of an announced toast back off a real `document`; `ambre_bus::event::tests::only_a_wrong_or_weak_passphrase_refuses_the_passphrase` -- the match on the failure has no wildcard, so a new failure takes a decision | none | verified |
| `CHROME-137` | `OBS` | The recovery words MUST show in the shared modal over the launcher, and only their confirmation MAY close it: Escape and the backdrop MUST NOT. | this spec section 2; `CHROME-099`; `CHROME-132`; `ambre-spec-accessibility.md`, `CHROME-028` | `ambre_app::account::tests::the_words_open_in_a_modal_that_only_their_confirmation_closes` -- wasm tier, the words show in an open modal that leaves the launcher in place, a native close shows them again, and the confirmation removes the modal; `ambre_chrome::chrome_ui::an_explicit_modal_closes_on_its_signal_alone` -- wasm tier, a modal only its caller closes refuses the cancel of Escape, ignores the backdrop and opens again after a native close | none | verified |
| `CHROME-134` | `OBS` | A refusal of the recovery form opened from the unlock face MUST read on that form, never on the hidden gate. | this spec section 2; `CHROME-130`; `CHROME-133` | `ambre_app::switchboard::tests::the_words_and_a_refusal_reach_the_keys_face` -- a refusal with the gate and a form shown reaches the form; `ambre_belt::account::tests::the_unlock_face_leads_to_a_recovery_that_opens_the_account` -- browser tier, a bad checksum reads on the form opened from the unlock face | none | verified |
| `CHROME-144` | `OBS` | Each face of the keys gate MUST name the account the provider signed in, by the name and the address it gave, and the setup MUST NOT ask for either. | this spec section 2; `CHROME-096`; `CHROME-098` | `ambre_app::switchboard::tests::a_provider_sign_in_names_its_account_on_the_gate` -- a provider sign-in hands the gate its name and address before the face; `ambre_app::keys_gate::view::tests::each_face_names_the_provider_account_and_asks_for_no_identity` -- wasm tier, both faces name the account and hold the address in a read-only user name field, every field the person types in is a passphrase, and the setup sends the passphrase alone | none | verified |
| `CHROME-143` | `OBS` | The passphrase form of the account settings MUST show each refusal the Sync worker answers, in the words of that refusal. | this spec section 2; `ambre-spec-sync.md`, `SYNC-252`, `SYNC-295`; `CHROME-130` | `ambre_app::account::tests::the_passphrase_change_sends_both_passphrases_and_shows_each_refusal` -- wasm tier, a wrong, a weak and a stale refusal each read on the form; `ambre_app::switchboard::tests::a_passphrase_change_closes_its_form_or_reads_its_refusal` -- each refusal reaches the form | none | verified |
| `CHROME-146` | `OBS` | Given an account whose address a provider sign-in reclaimed, the launcher MUST name the reclaim. | this spec section 2; `ambre-spec-session.md`, `SRV-029`, `SRV-321` | `ambre_app::landing::tests::the_launcher_names_a_reclaimed_address_and_what_it_means` -- wasm tier, the mounted launcher of a session shows no notice, then an alert that names the reclaim; `ambre_app::switchboard::tests::a_reclaimed_address_reaches_the_launcher` -- the reclaim reaches the launcher alone; `ambre_sync::auth::set_up_keys_tests::a_reclaimed_address_follows_the_session_it_belongs_to` -- the account answer reads its flag, and the worker tells the reclaim after the session, never for an address the account holds | none | verified |
| `CHROME-147` | `OBS` | Given a launcher that names a reclaim of the address, the notice MUST say that shares to the address now reach the verified account. | this spec section 2; `CHROME-146` | `ambre_app::landing::tests::the_launcher_names_a_reclaimed_address_and_what_it_means` -- wasm tier, the alert says where a share goes | none | verified |
| `CHROME-488` | `OBS` | On an instance that applies a retention, a row MUST show the date its document expires, and inside the warning window the days left in the accent colour. | this spec section 2, a row; `ambre-spec-server.md`, `SRV-379`; `ambre-spec-shell.md`, `CHROME-479`, `CHROME-480` | `ambre_app::home::screen::tests::the_home_shows_the_limits_the_relay_answers_and_none_without` -- wasm tier, a row past the window gives its date, a row inside it the days left in the accent colour, and a row with no expiry nothing; `ambre_app::limits::tests::an_expiry_counts_the_days_inside_the_warning_window_alone` | none | verified |
| `CHROME-135` | `INV` | The development panel MUST link to the recovery form only while a session holds: signed out, a recovery fails as not signed in. In a session on a development relay, the panel MUST show that link, and no sign-in field. | this spec section 2; `CHROME-128`; `CHROME-133` | `ambre_app::before_home::tests::the_recovery_link_shows_only_in_a_session` -- wasm tier, the panel signed out shows the setup link and no recovery link, and in a session the recovery link and no sign-in field; `ambre_belt::account::tests::the_setup_shows_the_words_once_and_the_recovery_reads_them` -- browser tier, the panel after a reload shows no recovery link, and the recovery runs from the unlock face; `ambre_belt::account::tests::a_setup_ends_in_the_session_once_the_words_are_confirmed` -- browser tier, the session the setup ends in shows the recovery link | none | verified |
| `CHROME-123` | `OBS` | The search field MUST carry an accessible name inside a search landmark, and the count a query lists MUST be announced to a screen reader. | this spec section 2; `ambre-spec-accessibility.md` | `ambre_app::home::screen::tests::the_search_field_is_named_announces_its_count_and_clears_on_escape` -- wasm tier, the name, the landmark and the status line read back: it says nothing before a search, then two documents, one, and that nothing matches | none | verified |
| `CHROME-124` | `OBS` | A query that answers nothing MUST say so, never the invitation an empty list shows. | this spec section 2 | `ambre_app::home::screen::tests::a_search_filters_the_bands_marks_the_match_and_sends_nothing` -- wasm tier, the one message shown is the search's own | none | verified |
| `CHROME-506` | `OBS` | Once a session holds, the header of the home MUST show the Ambre menu, the search field and the avatar menu, in that order, and no labelled button. | this spec section 2, the header; `ambre-spec-shell.md` section 2 | `ambre_app::home::screen::tests::the_header_holds_the_ambre_menu_the_search_and_the_avatar_menu` -- wasm tier, the header holds the Ambre menu, the search field and the avatar menu in that order, and each other control of it is an icon | none | verified |
| `CHROME-507` | `OBS` | The avatar menu of the home MUST offer the passphrase change and the sign-out. | this spec section 2, the header; `ambre-spec-shell.md`, `CHROME-309`; `CHROME-107`; `CHROME-145` | `ambre_app::home::screen::tests::the_avatar_menu_offers_the_passphrase_change_and_the_sign_out` -- wasm tier, the entry opens the passphrase form and the other sends the sign-out | none | verified |
| `CHROME-508` | `OBS` | The Ambre menu of the home MUST list Ambre home, New document, Open a file..., Trash, Keyboard shortcuts and Help, in that order. | this spec section 2, the header; `ambre-spec-shell.md`, `CHROME-296` | `ambre_app::home::screen::tests::the_ambre_menu_lists_its_entries_in_order` -- wasm tier, the six entries read in order, New document lists each creatable kind and a pick creates it | none | verified |
| `CHROME-510` | `OBS` | Above the list, the home MUST offer one control per creatable kind under its generic label, then a control that opens a file. | this spec section 2, the creation row; `CHROME-038` | `ambre_app::home::screen::tests::the_creation_row_offers_each_kind_then_the_open_of_a_file` -- wasm tier, one control per creatable kind in order under its generic label, then Open a file..., and each runs its own action | none | verified |
| `CHROME-623` | `OBS` | The account button of the home MUST be 30 px tall and round, around an avatar of 28 px. | this spec section 2, the creation row | `ambre_app::home::screen::tests::the_account_row_and_creation_buttons_take_the_look_of_the_mockup` -- wasm tier, the shell stylesheet in a frame of 1300 px: the button reads 40 x 30 px with a full radius | none | verified |
| `CHROME-624` | `OBS` | The More button of a row and the open of a file MUST read in the muted ink, and a creation button MUST read at weight 500 in a corner of 10 px. On a phone, the More button MUST take the same corner. | this spec section 2, the creation row; `CHROME-510` | `ambre_app::home::screen::tests::the_account_row_and_creation_buttons_take_the_look_of_the_mockup` -- wasm tier, the shell stylesheet in frames of 1300 and 390 px: each ink matches the muted count, a creation button reads 500 and 10 px, and the More button 8 px on a desktop and 10 px on a phone | none | verified |
| `CHROME-742` | `INV` | A button of the home that a colour fills MUST keep the ink its class sets on that colour. | this spec section 2; `CHROME-624` | `ambre_app::home::screen::tests::a_filled_button_of_the_home_keeps_its_own_ink` -- wasm tier, the shell stylesheet on a phone, light and dark: the round New button and the button of a confirmation | none | verified |
| `CHROME-511` | `OBS` | The navigation of the home MUST offer two views of the list: every document, and the documents shared with the user. | this spec section 2, the navigation | `ambre_app::home::screen::tests::the_navigation_offers_every_document_and_the_shared_ones` -- wasm tier, Documents and Shared with me with their counts before the trash, and a press on the second lists its view | none | verified |
| `CHROME-513` | `OBS` | In the view of the documents shared with the user, a row MUST show the role of the user: editor or viewer. | this spec section 2, the navigation; `ambre-spec-server.md`, `SRV-243` | `ambre_app::home::screen::tests::the_navigation_offers_every_document_and_the_shared_ones` -- wasm tier, each row of Shared with me reads Editor or Viewer | none | verified |
| `CHROME-538` | `OBS` | A row of a document the user does not own MUST name its owner: Shared by, then the owner's display name. | this spec section 2, a row; `ambre-spec-session.md`, `SRV-234` | `ambre_app::home::screen::tests::a_shared_row_names_its_owner_asked_once_per_owner` -- wasm tier, the row and its accessible name read Shared by and the name once the member list answers; `ambre_app::doc_list::tests::each_owner_is_asked_once_and_named_from_the_members` -- the owner member of the list names the owner | none | verified |
| `CHROME-524` | `OBS` | The navigation MUST list the spaces of the user under Murmure, and a press on a space MUST open Murmure on that space. | this spec section 2, the navigation; `5-Murmure/features/ambre-spec-murmure-spaces.md`, `MURMURE-031` | `ambre_app::home::screen::tests::a_space_links_to_murmure_and_shows_one_dot_from_the_activity_answer` -- wasm tier, each space of the user is a link to the Murmure page of that space; `ambre_app::route::tests::a_murmure_path_names_the_space_it_shows` -- that path chooses the space; `ambre_murmure::ui::sidebar::entries::tests::the_sidebar_shows_one_space_and_every_direct_message` -- the sidebar shows a chosen space of the user; `ambre_app::home::screen::tests::a_click_opens_the_document_and_the_browser_keeps_a_modified_one` -- wasm tier, a click on a space reaches the browser | none | verified |
| `CHROME-541` | `OBS` | Once the home loads, a space MUST show one dot while a segment of one of its channels is past the user's read cursor. | this spec section 2, Murmure; `ambre-spec-server.md`, `SRV-109` | `ambre_app::home::screen::tests::a_space_links_to_murmure_and_shows_one_dot_from_the_activity_answer` -- wasm tier, no dot before the answer, then one dot on the space of the channel the answer marks and none on the other | none | verified |
| `CHROME-544` | `OBS` | Once the home loads, a space MUST show its dot while a thread the user follows is past the user's read cursor. | this spec section 2, Murmure; `CHROME-541`; `5-Murmure/features/ambre-spec-murmure-threads.md`, `MURMURE-291` | not built | unbuilt -- lands with the `Followed threads` Story (`ambre-roadmap.md` V1) | unimplemented |
| `CHROME-514` | `OBS` | The name of a row MUST be a link to the path of its document. | this spec section 2, a row; `CHROME-040` | `ambre_app::home::screen::tests::a_row_is_a_link_that_reads_its_whole_row` -- wasm tier, the name is a link whose address is the path of its document; `ambre_app::home::screen::tests::a_click_opens_the_document_and_the_browser_keeps_a_modified_one` -- wasm tier, a `Ctrl` click on the name reaches the browser | none | verified |
| `CHROME-690` | `OBS` | A plain click on the name of a row MUST open its document in the page, and a click with a modifier key MUST stay with the browser. | this spec section 2, a row; `CHROME-514` | `ambre_app::home::screen::tests::a_click_opens_the_document_and_the_browser_keeps_a_modified_one` -- wasm tier, a click moves the address to the document and the browser follows no link, and a `Ctrl` click moves nothing and reaches the browser | none | verified |
| `CHROME-515` | `OBS` | The accessible name of a row MUST read its name, its generic kind label and its last write, then the owner, the members, the role and the expiry it shows. | this spec section 2, a row; `ambre-spec-accessibility.md` | `ambre_app::home::screen::tests::a_row_is_a_link_that_reads_its_whole_row` -- wasm tier, the link reads the name, the kind label, the last write and the members; `ambre_app::home::screen::tests::a_shared_row_names_its_owner_asked_once_per_owner` -- and the owner | none | verified |
| `CHROME-537` | `OBS` | A kind tile MUST NOT take the accent colour. | this spec section 2, a row; `ambre-spec-design-tokens.md` | `ambre_app::home::screen::tests::the_rows_read_at_four_and_a_half_to_one_and_no_tile_takes_the_accent` -- wasm tier, the shell stylesheet in a frame, in both themes: no tile takes the accent as its ink, its ground or its border | none | verified |
| `CHROME-536` | `OBS` | The text of a row and of a band heading MUST hold a contrast of 4.5:1 against its background, in both themes. | this spec section 2, a row; `ambre-spec-accessibility.md` | `ambre_app::home::screen::tests::the_rows_read_at_four_and_a_half_to_one_and_no_tile_takes_the_accent` -- wasm tier, the shell stylesheet in a frame, in both themes: the name, the placeholder, the band heading, the sharing, the owner and the last write each read at 4.5:1 or more on the ground of the list and of a lit row | none | verified |
| `CHROME-516` | `OBS` | The menu of a row MUST open from its More control, a right click, a long press and Shift+F10 on the focused row. | this spec section 2, a row; `ambre-spec-shell.md`, `CHROME-183` | `ambre_app::home::screen::tests::the_row_menu_opens_four_ways_and_the_row_takes_one_tab_stop` -- wasm tier, More, a right click the browser menu does not answer, Shift+F10 on the name and a touch held past the long press each open the menu | none | verified |
| `CHROME-517` | `OBS` | A row MUST take one stop of the Tab key: its More control MUST take none. | this spec section 2, a row; `ambre-spec-accessibility.md` | `ambre_app::home::screen::tests::the_row_menu_opens_four_ways_and_the_row_takes_one_tab_stop` -- wasm tier, the name is the one control of the row the Tab key reaches | none | verified |
| `CHROME-518` | `OBS` | The menu of a row MUST offer Delete to the owner alone, and Rename to the owner and an editor alone. | this spec section 2, a row; `CHROME-041` | `ambre_app::doc_list::tests::the_row_menu_offers_what_the_role_allows` -- the entries of each role; `ambre_app::home::screen::tests::the_row_menu_offers_what_the_role_allows` -- wasm tier, the menu of the owner, of an editor and of a viewer | none | verified |
| `CHROME-540` | `OBS` | The menu of a row MUST offer Leave to a member who does not own its document. | this spec section 2, a row; `ambre-spec-membership.md` | `ambre_app::doc_list::tests::the_row_menu_offers_what_the_role_allows` -- an editor, a viewer and every other member are offered Leave, the owner never; `ambre_app::home::screen::tests::a_member_leaves_a_shared_document_from_its_row` -- wasm tier, the menu of an editor and of a viewer shows Leave and the owner's does not, the modal names the document, only its confirmation sends one `LeaveDocument` of that document, and offline Leave is disabled; `ambre_sync::sharing::tests::a_member_who_leaves_signs_their_own_removal` -- the departure is signed by the member; `ambre_app::switchboard::tests::a_left_document_drops_its_card_and_sends_its_view_home` -- the row leaves the list | none | verified |
| `CHROME-535` | `INV` | The list MUST hold a row for each document it lists, off-screen rows included. | this spec section 2, a long list; `ambre-spec-accessibility.md` | `ambre_app::home::screen::tests::every_listed_document_has_a_row_in_the_page` -- wasm tier, 300 documents give 300 rows, none left out of the page | none | verified |
| `CHROME-519` | `OBS` | A home with no document MUST show each creatable kind with a line that says what it makes, the open of a file, and what the relay cannot read. | this spec section 2, the first launch; `ambre-spec-zero-knowledge.md`, `ZK-001` | `ambre_app::home::screen::tests::a_home_with_no_document_shows_the_kinds_the_file_and_the_guarantee` -- wasm tier, each creatable kind with its line, the open of a file, and the line on what the server reads | none | verified |
| `CHROME-748` | `OBS` | On a phone, no button MUST cover a text of a home with no document. | this spec section 2, the first launch; `CHROME-519`; `CHROME-526` | `ambre_app::home::screen::tests::nothing_covers_the_guarantee_of_an_empty_home_on_a_phone` -- wasm tier, at 390 px and each height from 560 to 900 px, at the top of the page and at its end | none | verified |
| `CHROME-520` | `OBS` | Until the first listing of the session arrives, the list MUST show placeholder rows, and the creation controls MUST stay usable. | this spec section 2, loading and offline | `ambre_app::home::screen::tests::until_the_first_listing_placeholders_show_and_creation_works` -- wasm tier, seven placeholder rows and a status line before the listing, a creation control that creates, then the rows | none | verified |
| `CHROME-587` | `OBS` | Given a first listing of the session that failed, the list MUST show a notice that names the failure, with Retry, in place of the placeholder rows. | this spec section 2, loading and offline; `CHROME-520`; `ambre-spec-sync.md`, `SYNC-343` | `ambre_app::home::screen::tests::a_failed_first_listing_shows_its_failure_and_retry_never_placeholders` -- wasm tier, the alert names the failure in its words beside Retry, with no placeholder row, and a list that arrived stays; `ambre_app::switchboard::tests::a_failed_listing_reaches_the_home_never_a_toast` -- a failed listing reaches the home, never a toast | none | verified |
| `CHROME-588` | `OBS` | Given a listing with an entry the client could not read, the list MUST show every other document. | this spec section 2, loading and offline; `ambre-spec-sync.md`, `SYNC-342` | `ambre_sync::http::tests::an_unreadable_listed_entry_is_dropped_and_the_others_read` -- the entry whose key is wrapped before the version byte drops, and the other entry reaches the list; `ambre_app::switchboard::tests::the_landing_takes_each_list_and_a_change_asks_it_again` -- the home takes the list the Sync worker hands it | none | verified |
| `CHROME-593` | `OBS` | Given a listing that fails once a list arrived, the home MUST keep that list, and a toast MUST name the failure. | this spec section 2, loading and offline; `CHROME-587` | `ambre_app::switchboard::tests::a_failed_refresh_keeps_the_list_and_names_its_failure` -- once a list arrived, a failed listing raises a toast in the words of the failure and sends no failure to the home | none | verified |
| `CHROME-766` | `OBS` | The notice of an invite into a space, a channel or a direct message MUST name Murmure, never a document. | this spec section 2 | `ambre_app::switchboard::tests::an_invite_into_murmure_is_no_shared_document` | none | verified |
| `CHROME-528` | `OBS` | While the link is down, the header of the home MUST show the offline state. | this spec section 2, loading and offline; `ambre-spec-shell.md`, `CHROME-257`; `ambre-spec-sync.md`, `SYNC-337` | `ambre_app::home::screen::tests::a_link_down_shows_the_offline_state_and_a_rename_or_a_delete_waits` -- wasm tier, a link of the session reported down shows the state in the header and the notice while the browser reports a network, and a link back up removes both; `ambre_app::switchboard::tests::the_link_of_the_session_reaches_the_home` -- the report reaches the home on each page | none | verified |
| `CHROME-577` | `OBS` | While the browser reports no network, the header of the home MUST show the offline state. | this spec section 2, loading and offline; `CHROME-528` | `ambre_app::home::screen::tests::offline_the_header_says_so_and_a_rename_or_a_delete_waits` -- wasm tier, the window's `offline` event shows the state in the header, and its `online` event removes it | none | verified |
| `CHROME-525` | `OBS` | On a phone, the home MUST lay out a tab bar on the bottom edge: the documents, the shared documents and Murmure. | this spec section 2, the phone; `ambre-spec-adaptive-layout.md` | `ambre_app::home::screen::tests::a_phone_lays_out_a_tab_bar_and_rows_of_two_lines` -- wasm tier, the shell stylesheet in a frame 390 px wide: the bar sits on the bottom edge with its three places, and at 1100 px it is gone and the navigation column shows | none | verified |
| `CHROME-526` | `OBS` | On a phone, a creation button over the tab bar of a home that lists documents MUST open a sheet of the creatable kinds and of the open of a file. | this spec section 2, the phone; `ambre-spec-adaptive-layout.md`, `CHROME-032` | `ambre_app::home::screen::tests::the_creation_button_opens_a_sheet_of_the_kinds_and_the_file` -- wasm tier, the button opens a sheet of each creatable kind and of the open of a file, and a pick creates and closes it; `ambre_app::home::screen::tests::a_phone_lays_out_a_tab_bar_and_rows_of_two_lines` -- the button shows on a phone alone | none | verified |
| `CHROME-527` | `OBS` | On a phone, a row MUST take two lines: the name, then the kind label, the last write, the members and the expiry. | this spec section 2, the phone | `ambre_app::home::screen::tests::a_phone_lays_out_a_tab_bar_and_rows_of_two_lines` -- wasm tier, at 390 px the rest of a row starts under its name, and at 1100 px a row is one line of 44 px | none | verified |
| `CHROME-607` | `OBS` | On a phone, the second line of a row MUST show one separator between two shown fields, and none before the first or after the last. | this spec section 2, the phone; `CHROME-527` | `ambre_app::home::screen::tests::a_phone_row_separates_the_fields_it_shows_and_ends_on_none` -- wasm tier, at 390 px each shown field holds a word and only a field after the first carries a separator, so a document the user alone holds reads its kind and its last write alone | none | verified |
| `CHROME-608` | `OBS` | On a phone, the second line of a row MUST sit under the name with no gap, the two lines centred in the row. | this spec section 2, the phone; `CHROME-527` | `ambre_app::home::screen::tests::a_phone_row_stacks_its_two_lines_with_no_gap` -- wasm tier, at 390 px the second line starts where the name ends, with equal room over and under, in a row of 60 px | none | verified |
| `CHROME-609` | `OBS` | The Ambre menu of the home MUST show `Ctrl+/` in a key cap beside Keyboard shortcuts. | this spec section 2, the header; `ambre-spec-shell.md`, `CHROME-375`; `CHROME-508` | `ambre_app::home::screen::tests::the_ambre_menu_shows_ctrl_slash_and_the_chord_opens_the_shortcuts` -- wasm tier, the entry holds one key cap that reads `Ctrl+/` | none | verified |
| `CHROME-610` | `OBS` | On the home, `Ctrl+/` MUST open the list of the keyboard shortcuts, as its entry does. | this spec section 2, the header; `ambre-spec-shell.md`, `CHROME-372`; `CHROME-609` | `ambre_app::home::screen::tests::the_ambre_menu_shows_ctrl_slash_and_the_chord_opens_the_shortcuts` -- wasm tier, with the menu closed, `Ctrl+/` on the window opens the dialog | none | verified |
| `CHROME-611` | `OBS` | In the Ambre menu of the home, Ambre home MUST read as the current page, in the accent colour. | this spec section 2, the header; `CHROME-508` | `ambre_app::home::screen::tests::ambre_home_reads_as_the_current_page_in_the_accent` -- wasm tier, in both themes the text and the icon of the entry take the ink of the accent, and Open a file... does not | none | verified |
| `CHROME-612` | `OBS` | In the menu of a row, Delete and Leave MUST read in the danger colour, in both themes. | this spec section 2, a row; `CHROME-518`; `CHROME-540` | `ambre_app::home::screen::tests::delete_and_leave_read_in_the_danger_colour` -- wasm tier, at 1100 px and 390 px in both themes, each entry computes the danger token | none | verified |
| `CHROME-613` | `OBS` | On a phone, the sheet of a row and the New sheet MUST show a grab bar and a close button. A press on the close button MUST close the sheet. | this spec section 2, the phone; `ambre-spec-shell.md`, `CHROME-476`; `CHROME-526` | `ambre_app::home::screen::tests::a_phone_sheet_of_the_home_shows_a_grab_bar_and_a_close_button` -- wasm tier, at 390 px both sheets show the bar and the button, and the button closes the sheet of a row, while at 1100 px the popover shows no bar | none | verified |
| `CHROME-614` | `OBS` | While a query is typed, the navigation MUST mark no view of the list as current. | this spec section 2, the order, the bands and the search; `CHROME-511`; `CHROME-120` | `ambre_app::home::screen::tests::a_query_marks_no_view_of_the_navigation` -- wasm tier, a query clears the mark of Documents, and an empty query restores it | none | verified |
| `CHROME-531` | `OBS` | On an instance that applies a cap, the foot of the navigation MUST show the space used and the cap, in the danger colour once the cap is reached. | this spec section 2, the limits; `ambre-spec-server.md`, `SRV-377`; `ambre-spec-shell.md`, `CHROME-484` | `ambre_app::home::screen::tests::the_home_shows_the_limits_the_relay_answers_and_none_without` -- wasm tier, under a cap the foot of the navigation reads the space used and the cap, and turns to the danger colour once the cap is reached; `ambre_app::limits::tests::the_space_reads_used_cap_and_left` | none | verified |
| `CHROME-532` | `OBS` | On an instance that applies a retention, the foot of the navigation MUST state how long the instance keeps a document. | this spec section 2, the limits; `ambre-spec-server.md`, `SRV-377` | `ambre_app::home::screen::tests::the_home_shows_the_limits_the_relay_answers_and_none_without` -- wasm tier, under a retention the foot states the days the instance keeps a document; `ambre_app::limits::tests::the_rule_names_the_days_of_the_retention` | none | verified |
| `CHROME-533` | `OBS` | Given a document inside the warning window, one line above the list MUST name each such document with its days left. | this spec section 2, the limits; `ambre-spec-budgets.md` section 8; `CHROME-488` | `ambre_app::home::screen::tests::the_home_shows_the_limits_the_relay_answers_and_none_without` -- wasm tier, one line above the list names the document inside the warning window with its days left, and no other | none | verified |
| `CHROME-584` | `OBS` | On an instance that applies a cap, the foot of the navigation MUST draw the space used as a meter. | this spec section 2, the limits; `CHROME-531` | `ambre_app::home::screen::tests::the_home_shows_the_limits_the_relay_answers_and_none_without` -- wasm tier, the foot holds a meter whose value is the space used and whose maximum is the cap | none | verified |
| `CHROME-585` | `OBS` | Once the cap of the user is reached, one line above the list MUST say that a change stays on this device. | this spec section 2, the limits; `ambre-spec-shell.md`, `CHROME-482` | `ambre_app::home::screen::tests::the_home_shows_the_limits_the_relay_answers_and_none_without` -- wasm tier, once the stored bytes reach the cap one line above the list says that a change stays on this device | none | verified |
| `CHROME-545` | `OBS` | Before a session holds, the home MUST show one panel under the Ambre mark, and no header. | this spec section 2, the screens before the home; `CHROME-507` | `ambre_app::landing::tests::before_a_session_the_home_shows_one_panel_and_no_header` -- wasm tier, the home signed out holds one card under the mark and no header, and the header shows once signed in | none | verified |
| `CHROME-546` | `OBS` | The provider sign-in panel MUST say that a first sign-in creates the account. | this spec section 2, the screens before the home; `ambre-spec-session.md`, `SRV-319` | `ambre_app::before_home::tests::the_provider_panel_says_a_first_sign_in_creates_the_account` -- wasm tier, the provider panel reads the line on the account creation | none | verified |
| `CHROME-547` | `OBS` | The sign-in panel MUST say that the relay reads no document and never receives the passphrase. | this spec section 2, the screens before the home; `ambre-spec-zero-knowledge.md`, `ZK-001`, `ZK-012` | `ambre_app::before_home::tests::the_provider_panel_says_a_first_sign_in_creates_the_account` -- wasm tier, the provider panel reads that the server can read no document and never receives the passphrase | none | verified |
| `CHROME-548` | `OBS` | The development sign-in panel MUST say that a name alone signs in, with no secret. | this spec section 2, the screens before the home; `ambre-spec-zero-knowledge.md`, `ZK-045` | `ambre_app::before_home::tests::the_development_panel_says_a_name_alone_signs_in` -- wasm tier, the development panel carries the band | none | verified |
| `CHROME-692` | `OBS` | A name entered in the development sign-in panel MUST open the list of that name with no page reload. | this spec section 2, the screens before the home; `CHROME-548` | `ambre_belt::opening::tests::a_name_typed_in_the_development_panel_signs_in_with_no_reload` -- browser tier, a press on the field, a typed name and Enter show the list, and a mark set on the page before is still there | none | verified |
| `CHROME-549` | `OBS` | The setup face MUST name its step and the step that follows: the passphrase, then the recovery words. | this spec section 2, the screens before the home; `CHROME-098`; `CHROME-099` | `ambre_app::keys_gate::view::tests::the_setup_names_its_step_and_the_next` -- wasm tier, the setup reads step 1 of 2 and the recovery words next, the unlock no step; `ambre_app::account::tests::the_words_show_numbered_with_print_and_no_copy` -- wasm tier, the words read step 2 of 2 | none | verified |
| `CHROME-627` | `OBS` | The step line of the setup MUST set its count, as `Step 1 of 2.`, in bold, ahead of the words that follow. | this spec section 2, the screens before the home; `CHROME-549` | `ambre_app::keys_gate::view::tests::the_step_line_sets_its_count_in_bold` -- wasm tier, the setup face sets `Step 1 of 2.` in a bold element, then the words that follow | none | verified |
| `CHROME-594` | `OBS` | The setup face, the recovery form and the passphrase form MUST each offer the passphrase the Sync worker draws, in both new fields and shown. | this spec section 2, the screens before the home; `ambre-spec-zero-knowledge.md`, `ZK-062`; `CHROME-098`; `CHROME-128`; `CHROME-145` | `ambre_app::keys_gate::view::tests::the_setup_offers_the_drawn_words_and_takes_typed_ones` -- wasm tier, the unlock shows no offer, and on the setup a press asks the worker for one offer, whose words fill both fields with Show pressed; `ambre_app::account::tests::the_change_and_the_recovery_offer_the_drawn_words_and_take_typed_ones` -- wasm tier, the same on the passphrase form and the recovery form; `ambre_app::switchboard::tests::an_offered_passphrase_reaches_the_form_alone` | none | verified |
| `CHROME-550` | `OBS` | Each passphrase field of the keys gate and of the recovery form MUST carry a visible label. | this spec section 2, the screens before the home; `ambre-spec-accessibility.md` | `ambre_app::keys_gate::view::tests::each_passphrase_field_has_a_label_a_show_control_and_a_caps_lock_line` -- wasm tier, each field of both faces has a label and no placeholder; `ambre_app::account::tests::a_refused_recovery_names_and_marks_the_unknown_word` -- wasm tier, each field of the recovery form has a label | none | verified |
| `CHROME-551` | `OBS` | Each passphrase field of the keys gate and of the recovery form MUST offer a control that shows its text in place. | this spec section 2, the screens before the home; `CHROME-100` | `ambre_app::keys_gate::view::tests::each_passphrase_field_has_a_label_a_show_control_and_a_caps_lock_line` -- wasm tier, the control flips each field of both faces to text and back, and says so by `aria-pressed`; `ambre_app::account::tests::a_refused_recovery_names_and_marks_the_unknown_word` -- wasm tier, the same on the recovery form | none | verified |
| `CHROME-552` | `OBS` | While Caps Lock is on, a focused passphrase field MUST say so. | this spec section 2, the screens before the home | `ambre_app::keys_gate::view::tests::each_passphrase_field_has_a_label_a_show_control_and_a_caps_lock_line` -- wasm tier, a key with Caps Lock on shows the line, and a key without it takes the line away; `ambre_app::account::tests::a_refused_recovery_names_and_marks_the_unknown_word` -- wasm tier, the line on the recovery form leaves with the focus | none | verified |
| `CHROME-553` | `OBS` | The recovery words MUST show numbered by their place, from 1 to 24. | this spec section 2, the screens before the home; `ambre-spec-zero-knowledge.md`, `ZK-043`; `CHROME-099` | `ambre_belt::account::tests::the_words_draw_their_numbers_in_a_modal_that_fits_the_window` -- browser tier, the layout snapshot reads the number drawn before each word, 1 to 24; `ambre_app::account::tests::the_words_show_numbered_with_print_and_no_copy` -- wasm tier, an ordered list of 24 items, each item valued by its place | none | verified |
| `CHROME-606` | `OBS` | On a desktop, the modal of the recovery words MUST show whole and centred in the window, and scroll inside its own box when the window is shorter. | this spec section 2, the screens before the home; `CHROME-137` | `ambre_belt::account::tests::the_words_draw_their_numbers_in_a_modal_that_fits_the_window` -- browser tier, in a window of 1280 x 660 px the box of the modal lies inside the window, centred on both axes | none | verified |
| `CHROME-615` | `OBS` | A focused field of the keys gate MUST draw its frame in the accent colour with a ring, and a refused field MUST draw its frame in the danger colour. | this spec section 2, the screens before the home; `CHROME-550`; `ambre-spec-accessibility.md` | `ambre_belt::account::tests::a_field_keeps_its_frame_and_each_refusal_reads_in_danger_ink` -- browser tier, the frame of the focused field reads a 1 px border in the accent colour and a ring, the field inside no border and no outline, and the frame of the field a weak passphrase refused a 1 px border in the danger colour | none | verified |
| `CHROME-616` | `OBS` | Each refusal line of the keys gate, of the recovery form and of the check of the words MUST read in the danger colour, after an alert icon. | this spec section 2, the screens before the home; `CHROME-130`; `CHROME-131`; `CHROME-555` | `ambre_belt::account::tests::a_field_keeps_its_frame_and_each_refusal_reads_in_danger_ink` -- browser tier, the refusal line of a weak passphrase, of the check of the words and of a recovery phrase that spells no seed each read in the danger colour, with an icon in that colour before the text | none | verified |
| `CHROME-617` | `OBS` | On a phone, the check of the recovery words MUST stack its two fields and its two actions inside the screen, with no sideways scroll. | this spec section 2, the screens before the home; `CHROME-555`; `ambre-spec-adaptive-layout.md` | `ambre_belt::account::tests::the_phone_check_of_the_words_stacks_inside_the_screen` -- browser tier, on a screen 370 px wide with a refusal shown, the second field and the second action each sit under the first, every part lies inside the screen, and neither the modal nor the page is wider than the screen | none | verified |
| `CHROME-626` | `OBS` | On a desktop, the check of the recovery words MUST set its two fields side by side, each inside its half of the face, with a gap between them. | this spec section 2, the screens before the home; `CHROME-555`; `CHROME-617` | `ambre_belt::account::tests::the_desktop_check_of_the_words_sets_its_fields_apart` -- browser tier, on a desktop 1280 px wide: the two fields share a row, a gap of 12 px parts them, and both lie inside the face | none | verified |
| `CHROME-621` | `OBS` | On a desktop, a button of a face before the home MUST be 40 px tall, and 48 px on a phone. | this spec section 2, the screens before the home; `CHROME-410` | `ambre_app::before_home::tests::a_desktop_button_is_40_px_and_a_notice_title_weighs_600` -- wasm tier, the sign-in panel under the shell stylesheet: its button reads 40 px in a frame of 1300 px and 48 px in one of 390 px | none | verified |
| `CHROME-622` | `OBS` | The title of a notice on a face before the home MUST read at weight 600. | this spec section 2, the screens before the home | `ambre_app::before_home::tests::a_desktop_button_is_40_px_and_a_notice_title_weighs_600` -- wasm tier, the title of the notice of an ended session reads 600 at both widths | none | verified |
| `CHROME-554` | `OBS` | The face of the recovery words MUST offer no control that copies or downloads them. | this spec section 2, the screens before the home; `CHROME-099` | `ambre_app::account::tests::the_words_show_numbered_with_print_and_no_copy` -- wasm tier, the face holds Print and Continue alone, no download link and no word of a copy | none | verified |
| `CHROME-555` | `OBS` | The modal of the recovery words MUST close only once the user types back the two words it asks for by their place. | this spec section 2, the screens before the home; `CHROME-137` | `ambre_app::account::tests::the_modal_closes_only_once_two_words_are_typed_back` -- wasm tier, a wrong word keeps the modal and names its place, two matching words close it; `ambre_core::secret::tests::a_typed_word_matches_the_word_at_its_place_alone` | none | verified |
| `CHROME-556` | `OBS` | The text of each face before the home MUST hold a contrast of 4.5:1 against its background, in both themes. | this spec section 2, the screens before the home; `ambre-spec-accessibility.md`; `CHROME-536` | `ambre_canvas::theme::canvas_palette_tests::the_faces_before_the_home_pass_aa_in_both_themes` -- each pair of an ink and a ground the sheet draws the faces in passes 4.5:1 in both themes, and the faint ink draws no text there | none | verified |
| `CHROME-564` | `OBS` | The face of the recovery words MUST offer a Print action that prints the words alone. | this spec section 2, the screens before the home; `CHROME-099` | `ambre_app::account::tests::print_prints_the_words_alone` -- wasm tier, Print prints once, and the print sheet hides every element but the list of the words while their modal is open | none | verified |
| `CHROME-565` | `OBS` | The check of the recovery words MUST ask for two places drawn at random among the 24. | this spec section 2, the screens before the home; `CHROME-555` | `ambre_core::secret::tests::a_check_draws_two_distinct_places_among_the_24`; `ambre_app::account::tests::the_modal_closes_only_once_two_words_are_typed_back` -- wasm tier, the check asks for two places in reading order among the 24 | none | verified |
| `CHROME-566` | `OBS` | The unlock and the setup faces MUST hold the account address in a read-only field marked as the user name. | this spec section 2, the screens before the home; `CHROME-144` | `ambre_app::keys_gate::view::tests::each_face_names_the_provider_account_and_asks_for_no_identity` -- wasm tier, both faces hold the address in a read-only field marked `username` | none | verified |
| `CHROME-567` | `OBS` | The passphrase field MUST be marked as the current password on the unlock face, and as a new password on the setup face. | this spec section 2, the screens before the home; `CHROME-566` | `ambre_app::keys_gate::view::tests::the_passphrase_tells_a_password_manager_its_role` -- wasm tier | none | verified |
| `CHROME-568` | `OBS` | The words of a wrong passphrase MUST name no cause but the passphrase. | this spec section 2, the screens before the home; `CHROME-097` | `ambre_commands::failure::tests::a_wrong_passphrase_names_the_passphrase_alone` | none | verified |
| `CHROME-570` | `OBS` | Before a session holds, the foot of the panel MUST offer a language picker. | this spec section 2, the screens before the home; `ambre-spec-user-settings.md`, `SETTINGS-033` | `ambre_app::before_home::tests::the_foot_of_each_panel_offers_a_language_picker` -- wasm tier, the sign-in, the unlock and the recovery form | none | verified |
| `CHROME-656` | `OBS` | The trash MUST open from the navigation of the home, and from its Ambre menu on a phone, whose header then gives the way back. | this spec section 2, the trash; `CHROME-508`, `CHROME-511` | `ambre_app::home::screen::tests::trash::a_phone_reaches_the_trash_from_the_ambre_menu_and_comes_back` -- wasm tier, on a phone the entry opens the place, the back control replaces the Ambre menu, and a desktop hides the entry; `ambre_app::home::screen::tests::trash::the_trash_lists_its_documents_and_a_restore_takes_the_row_off` -- wasm tier, the navigation opens it | none | verified |
| `CHROME-659` | `OBS` | The trash MUST show the delay, then per document the day of its delete, the time left and its size. | this spec section 2, the trash; `ambre-spec-server.md`, `SRV-456`, `SRV-460` | `ambre_app::trash::tests::the_trash_says_how_long_a_document_waits_and_what_it_holds` -- the words of a day, of a time left and of a size, and the warning inside the last week; `ambre_app::home::screen::tests::trash::the_trash_lists_its_documents_and_a_restore_takes_the_row_off` -- wasm tier, the row and the count; `ambre_belt::trash::tests::a_deleted_document_waits_in_the_trash_and_comes_back` -- browser tier, each head stands over its values | none | verified |
| `CHROME-666` | `INV` | The trash MUST NOT read as empty before its listing arrived. | this spec section 2, the trash; `CHROME-587` | `ambre_app::trash::tests::a_trash_that_did_not_load_never_reads_as_empty` -- an unread and a failed listing each show words of their own | none | verified |
| `CHROME-660` | `OBS` | A row of the trash MUST offer Restore on the row and the erasure in its menu. | this spec section 2, the trash; `CHROME-041` | `ambre_app::home::screen::tests::trash::the_trash_lists_its_documents_and_a_restore_takes_the_row_off` -- wasm tier, its control sends the restore; `ambre_app::home::screen::tests::trash::the_final_erasure_waits_for_the_confirmation_on_the_name` -- wasm tier, the menu holds the erasure | none | verified |
| `CHROME-667` | `INV` | A row of the trash MUST NOT open its document. | this spec section 2, the trash; `ambre-spec-server.md`, `SRV-454` | `ambre_app::home::screen::tests::trash::the_trash_lists_its_documents_and_a_restore_takes_the_row_off` -- wasm tier, the row holds no link | none | verified |
| `CHROME-662` | `OBS` | The page of a document in the trash MUST say so in place of its content. | this spec section 2, the trash; `ambre-spec-residency.md`, `RESID-046`; `ambre-spec-server.md`, `SRV-455` | `ambre_app::switchboard::tests::the_page_follows_its_document_into_the_trash_and_out` -- the state of the page after a delete, a restore and an erasure; `ambre_app::shell::app_root::root::tests::the_page_of_a_deleted_document_shows_its_card` -- wasm tier, the card of each state; `ambre_belt::trash::tests::a_deleted_document_waits_in_the_trash_and_comes_back`; `ambre_belt::trash::tests::the_owner_restores_from_the_page_of_the_document` -- browser tier, two pages of one document | none | verified |
| `CHROME-668` | `OBS` | The page of a document in the trash MUST offer Restore to an owner alone. | this spec section 2, the trash; `ambre-spec-server.md`, `SRV-457` | `ambre_app::trash::tests::the_page_of_a_deleted_document_tells_an_owner_from_a_member`; `ambre_app::shell::app_root::root::tests::the_page_of_a_deleted_document_shows_its_card` -- wasm tier, the card of an owner restores, the card of a member and of an erased document offer nothing; `ambre_belt::trash::tests::the_owner_restores_from_the_page_of_the_document` -- browser tier | none | verified |
| `CHROME-686` | `OBS` | The page of a document in the trash MUST show neither Share nor the insertion bar. | this spec section 2, the trash; `CHROME-662` | `ambre_belt::trash::tests::the_owner_restores_from_the_page_of_the_document` -- browser tier, both leave with the card, and both come back with the restore | none | verified |
| `CHROME-768` | `OBS` | A page that shows a card in place of a document MUST show no scroll bar of that document. | this spec section 2, the trash; `CHROME-662` | `ambre_belt::trash::tests::the_owner_restores_from_the_page_of_the_document` -- browser tier, the bar leaves with the card and comes back with the restore | none | verified |
| `CHROME-756` | `OBS` | The page of a document this build does not read MUST say so in place of its content. | this spec section 2, the document this build does not read; `ambre-spec-residency.md`, `RESID-053`; `ambre-spec-message-bus.md`, `BUS-069` | `ambre_app::switchboard::tests::the_page_of_a_document_this_build_does_not_read_says_so` -- the state of the page, no notice and no loading screen; `ambre_app::shell::app_root::root::tests::the_page_of_a_document_not_read_shows_its_card` -- wasm tier, the card of a newer document and of an unreadable one | none | verified |
| `CHROME-769` | `OBS` | The card of a document that opens again MUST leave for the loading screen, with no gesture of the user. | this spec section 2, the document this build does not read; `ambre-spec-message-bus.md`, `BUS-072` | `ambre_app::switchboard::tests::a_document_that_opens_again_takes_its_card_away` | none | verified |
| `CHROME-754` | `OBS` | The card of a document this build does not read MUST offer Reload unless the server serves this very build. | this spec section 2, the document this build does not read; `CHROME-756` | `ambre_app::platform::offered::tests::a_reload_is_offered_unless_the_server_serves_this_build`; `ambre_app::shell::app_root::root::tests::the_page_of_a_document_not_read_shows_its_card` -- wasm tier, the card with Reload, and the one that says whom to ask | none | verified |
| `CHROME-663` | `OBS` | The menu of a row and the Ambre menu of an open document MUST offer Duplicate to every member. | this spec section 2, the copy; `ambre-spec-duplicate.md`, `DUP-001` | `ambre_app::doc_list::tests::the_row_menu_offers_what_the_role_allows`; `ambre_app::home::screen::tests::the_row_menu_offers_what_the_role_allows` -- wasm tier, the entry at each role; `ambre_app::home::screen::tests::trash::duplicate_asks_for_a_named_copy_and_keeps_the_page` -- wasm tier, the press sends one copy; `ambre_belt::trash::tests::a_copy_opens_from_its_toast_and_lives_apart` -- browser tier, from both menus | none | verified |

### 1.2 Resolve a path

The address bar hands over a string. It becomes the home screen or one document, and nothing else.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-040` | `POST` | A path MUST resolve to the home screen or to exactly one document. | this spec section 2 | `ambre_app::route::tests::root_is_landing`; `::each_doc_type_slug_parses`; `::path_doc_roundtrip`; `::landing_route_has_no_doc` | none | verified |
| `CHROME-082` | `FRAME` | Resolving a path MUST NOT open or close a document. | derived | type-level -- the parser is a pure function from a string to a route and holds no handle to a document, a thread or a surface, so a resolution with a side effect has nothing in scope to act on | none | verified |
| `CHROME-081` | `FAIL` | An unknown or malformed path MUST resolve to the home screen. | this spec section 2 | `ambre_app::route::tests::unknown_slug_falls_back_to_landing`; `::malformed_id_falls_back_to_landing`; `::trailing_and_extra_segments_tolerated` | none | verified |

### 1.3 Open a document, or go back home

The route changed. Either the booted engine can draw what was asked for, or the page starts again.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-039` | `POST` | An open whose render kind equals the booted one MUST swap in place. | this spec section 2; `ambre-spec-architecture.md`, `ARCH-010` | `ambre_app::route::tests::cross_kind_open_needs_reload` -- the two of its four combinations where the kinds agree | none | verified |
| `CHROME-083` | `POST` | An open whose render kind differs from the booted one MUST reload the page. | this spec section 2; `ambre-spec-architecture.md`, `ARCH-010` | `ambre_app::route::tests::cross_kind_open_needs_reload` -- the two combinations where they differ, one engine being booted per page, so this is the rule that keeps a board from being drawn by a grid | none | verified |
| `CHROME-042` | `FRAME` | Going back home MUST NOT unmount the content surface: it MUST be covered and frozen. | this spec section 2; `ambre-spec-architecture.md`, `ARCH-010` | `ambre_canvas::frame::tests::a_closed_modal_resumes_only_what_it_suspended` -- a route away stops the loop, and a modal closing over it does not restart it; `ambre_canvas::frame::tests::a_paused_loop_relays_and_does_no_frame_work` -- a stopped loop does no frame work | none | verified |
| `CHROME-116` | `POST` | Opening a page MUST let its canvas render, a Murmure page included, though it binds no document. | this spec section 2; `CHROME-042` | `ambre_app::route::tests::a_murmure_page_renders_and_home_freezes` -- wasm tier, a Murmure page and a document page render, and home alone freezes; `ambre_belt::murmure::tests::a_message_one_member_sends_reaches_the_other` -- browser tier, the composer of a Murmure page is drawn and takes the keys | none | verified |
| `CHROME-104` | `POST` | An open that failed MUST end its loading screen and tell the user the document could not open. | this spec section 2; `ambre-spec-message-bus.md`, `BUS-030` | `ambre_app::switchboard::tests::a_failed_open_ends_the_loading_screen` -- the active document's failed open lowers the screen and raises a notice, and another document's leaves it; `ambre_app::switchboard::tests::an_open_of_an_erased_document_is_a_failed_open` -- the relay answers that it erased the document, and the open fails as any other | none | verified |
| `CHROME-672` | `POST` | An open in place MUST raise the loading screen with the change of the address, before a press can reach the page. | this spec section 2, the loading screen | `ambre_app::chrome_status::tests::the_loading_screen_rises_with_the_address`; `ambre_belt::opening::tests::a_slow_open_of_a_page_loses_no_letter_and_writes_none` -- in the browser, the screen stands at the first task after the change of address | none | verified |
| `CHROME-673` | `FRAME` | The loading screen MUST NOT leave before the view shows the first content of its document. | this spec section 2, the loading screen; `CHROME-104` | `ambre_logic::replay::tests::a_long_replay_lands_in_slices_and_yields_between_them` -- the word that the document is ready follows the last slice; `ambre_app::switchboard::tests::the_header_follows_the_routed_document_alone`; `ambre_trame::ui::view::driver::view_tests::the_grid_shows_its_document_once_its_window_came`; `ambre_belt::opening::tests::a_slow_open_of_a_sheet_loses_no_letter_and_writes_none` | none | verified |
| `CHROME-674` | `POST` | As the loading screen leaves, the text field of the page MUST hold the focus, unless a control of the page holds it. | this spec section 2, the loading screen; `CHROME-102` | `ambre_belt::opening::tests::a_slow_open_of_a_page_loses_no_letter_and_writes_none`; `ambre_belt::opening::tests::a_slow_open_of_a_sheet_loses_no_letter_and_writes_none` -- a press fell on the screen, and the field holds the focus as the screen leaves | none | verified |
| `CHROME-703` | `FRAME` | The text field of a document that opens MUST NOT ask for an on-screen keyboard before a press in the page, a document created here aside. | this spec section 2, the loading screen; `CHROME-674` | `ambre_app::host::prose::view::tests::a_press_in_the_page_focuses_the_pipe` -- wasm tier, the field asks for no keyboard until a tap; `ambre_belt::opening::tests::an_opened_page_takes_its_first_letters_at_its_start` -- browser tier | none | verified |
| `CHROME-675` | `FRAME` | Until the loading screen leaves, a press, a key or a text MUST NOT reach a document that existed before the open. | this spec section 2, the loading screen | `ambre_app::input_gate::tests::an_open_document_drops_what_is_typed_under_its_loading_screen`; `ambre_app::host::frame::tests::a_page_that_opens_hands_no_input_to_its_view` -- wasm tier; `ambre_belt::opening::tests::a_slow_open_of_a_page_loses_no_letter_and_writes_none`; `ambre_belt::opening::tests::a_slow_open_of_a_sheet_loses_no_letter_and_writes_none` -- the open is held slow, and the document reads as before | none | verified |
| `CHROME-676` | `POST` | Letters typed while a document just created here opens in place MUST land at its start, in order. | this spec section 2, the loading screen; `CHROME-675` | `ambre_app::input_gate::tests::a_new_document_keeps_its_first_letters_in_order`; `ambre_belt::opening::tests::a_new_document_keeps_the_letters_typed_while_it_opens` -- the open is held until the last letter | none | verified |
| `CHROME-677` | `FAIL` | Given a new document that fails to open, or that the user leaves before it opens, the letters typed for it MUST be dropped, and a notice MUST say so. | this spec section 2, the loading screen; `CHROME-104` | `ambre_app::input_gate::tests::a_failed_open_tells_of_the_letters_it_drops`; `ambre_app::host::frame::tests::a_page_that_opens_hands_no_input_to_its_view` -- wasm tier, the notice | none | verified |
| `CHROME-750` | `POST` | Letters typed on the page the browser loads for a document just created here MUST land at its start, in order. | this spec section 2, the loading screen; `CHROME-676`; `CHROME-083` | `ambre_app::creating::tests::the_page_loaded_for_a_new_document_keeps_its_first_letters` -- a reload, and the page of another document, drop them; `ambre_app::creating::tests::a_page_that_leaves_for_an_existing_document_records_nothing`; `ambre_belt::opening::tests::a_new_document_of_another_kind_keeps_the_letters_typed_while_it_opens` -- browser tier, a page created from the home, its open held until the last letter | none | verified |
| `CHROME-751` | `FAIL` | Given letters typed on a page that leaves for a new document of another kind, they MUST NOT reach any storage, and the next page MUST say that they are lost. | this spec section 2, the loading screen; `CHROME-677` | `ambre_app::creating::tests::a_letter_typed_on_the_page_that_leaves_is_told_lost` -- the record names the document alone; `ambre_belt::opening::tests::a_new_document_of_another_kind_keeps_the_letters_typed_while_it_opens` -- browser tier, a letter typed as the page goes; `ambre_app::input_gate::tests::a_gate_holds_letters_alone` | none | verified |
| `CHROME-655` | `POST` | A removal of this user from the open document MUST be said on its page at once. | this spec section 2; `ambre-spec-residency.md`, `RESID-050` | `ambre_app::switchboard::tests::a_member_removed_from_the_open_document_is_told` -- the removal raises an error notice and reads the list again, and a document the page does not show reads the list alone | none | verified |
| `CHROME-127` | `FAIL` | Given an open that failed on a key no member signed, the notice MUST name a security fault, as an error, never as the warning of a failed open. | this spec section 2; `CHROME-104`; `ambre-spec-membership.md`, `SYNC-212` | `ambre_app::switchboard::tests::a_key_no_member_signed_is_shown_as_a_security_fault` -- the failed open raises an error that names a security fault, and a key not received keeps the plain warning | none | verified |
| `CHROME-763` | `FAIL` | Given an open refused because no device of the user followed the invite link of the document, the page MUST ask for that link in place of the content. | this spec section 2, an open that fails; `CHROME-104`; `ambre-spec-membership.md`, `SYNC-210`, `SYNC-427` | `ambre_app::switchboard::tests::a_document_with_no_pin_asks_for_its_invite_link` -- the state of the page, no notice; `ambre_app::shell::app_root::root::tests::the_page_of_a_document_not_read_shows_its_card` -- wasm tier, the card; `ambre_belt::murmure::tests::second_device::an_invited_member_who_followed_no_link_is_asked_for_it` -- browser tier: the document asks for its link, and opens from it | none | verified |
| `CHROME-486` | `FAIL` | Given an open that failed on a document this device listed with an expiry time now past, the notice MUST name the expiry and its date, never the warning of a failed open. | this spec section 2, an open that fails; `ambre-spec-server.md`, `SRV-379`, `SRV-381`; `CHROME-104` | `ambre_app::shell::app_root::tests::the_header_and_a_failed_open_name_the_expiry` -- wasm tier, a failed open of a document listed with a past expiry shows the card that names the expiry and its date in place of the warning; `ambre_app::switchboard::tests::an_open_of_an_erased_document_is_a_failed_open` -- the word of an erased document reaches the notice as a failed open | none | verified |
| `CHROME-487` | `FAIL` | Given an open that failed on a document this device never listed, on an instance that applies a retention, the notice MUST name the retention among the causes. | this spec section 2, an open that fails; `ambre-spec-server.md`, `SRV-381`; `CHROME-104` | `ambre_app::shell::app_root::tests::the_header_and_a_failed_open_name_the_expiry` -- wasm tier, a failed open of a document never listed shows the card that names the retention among the causes | none | verified |
| `CHROME-529` | `FAIL` | Given a link down, a row whose document this device holds no copy of for the account signed in MUST say it needs the network, a press on it MUST open nothing, and its menu MUST show Open and Open in a new tab unavailable. | this spec section 2, loading and offline; `ambre-spec-residency.md` | `ambre_app::home::screen::tests::with_the_link_down_a_row_with_no_copy_needs_the_network_and_opens_nothing` -- wasm tier, the row reads Needs the network in its text and its accessible name, a press keeps the address, its menu shows both opens disabled, and a held row keeps its last write; `ambre_app::local_store::tests::a_copy_lands_sealed_and_one_that_does_not_open_leaves` -- wasm tier, the home reads a copy from its landing until it leaves; `ambre_app::local_store::tests::the_home_counts_only_the_copies_of_the_account_signed_in` -- wasm tier, two accounts land a copy each on one browser, and each page counts only its own, after a reload too; `ambre_logic::store_ledger::tests::a_copy_is_a_document_with_bytes_in_the_store`; `ambre_logic::store_ledger::tests::a_copy_counts_for_the_account_that_sealed_it` -- a delta on the rows of another account counts for neither, and the owner survives a reload | none | verified |

### 1.4 Create a document

The user picks a kind. Nothing is named.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-037` | `POST` | A new document MUST be created unnamed. | this spec section 2; `ambre-spec-zero-knowledge.md` | ci-gate -- the rustc driver of `crates/ambre-primitives`, run by `just primitives` in the CI `lint` job, reads each path once it resolves, so an alias, a re-export and a macro name what they reach. It refuses `CreateDocument`, the command that carries a name, named in any UI-thread file. It reads the body `trigger_lazy_create` builds by its type, refuses it unless its `name_enc` is the `None` of `Option`, and the judge refuses a workspace where no unit records it (`ambre_primitives::driver::chrome::an_invitation_or_a_named_create_under_a_re_export_is_refused_on_the_ui_thread`, `ambre_primitives::driver::chrome::an_open_time_create_that_sends_a_name_is_refused_and_an_unnamed_one_is_a_fact`, `ambre_primitives::boundaries::chrome::tests::an_open_time_create_no_unit_records_fails_closed`) | none | verified |
| `CHROME-084` | `FRAME` | Creating a document MUST NOT store a placeholder as its name. | this spec section 2; `ambre-spec-zero-knowledge.md` | ci-gate -- the same driver check as `CHROME-037`: the open-time create sends `None` as its name, so no placeholder can ride it | none | verified |
| `CHROME-592` | `FAIL` | Given a create from the creation row or the Ambre menu that fails or gets no answer in time, the creation row MUST show its control idle again, and a toast MUST name the failure. | this spec section 2, creating one; `ambre-spec-message-bus.md`, `BUS-048`; `CHROME-589` | `ambre_app::home::screen::tests::a_failed_create_turns_its_control_idle_again` -- wasm tier, the control that opens a new document turns idle once the create fails, for a press of the row and a pick of the Ambre menu; `ambre_app::switchboard::tests::a_stored_create_opens_its_document_and_a_lost_one_shows_the_failure` -- the failure forgets the create and raises an error | none | verified |

### 1.5 Delete a document, then restore or erase it

A delete is one press, since the trash gives the document back. The erasure has no recovery, so the
user reads the name back first.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-041` | `FAIL` | The erasure of a document in the trash MUST dispatch nothing before the user confirms it in a dialog that names the document. | this spec section 2; README pillar "E2EE" | `ambre_app::home::screen::tests::trash::the_final_erasure_waits_for_the_confirmation_on_the_name` -- wasm tier, the entry of the row dispatches nothing, the modal names the document, Cancel sends nothing, and only its confirm dispatches | none | verified |
| `CHROME-657` | `POST` | A delete MUST leave with one press, and a toast MUST offer Undo once the relay took it. | this spec section 2, the trash; `ambre-spec-server.md`, `SRV-453` | `ambre_app::trash::tests::a_delete_offers_its_undo_once_the_relay_took_it` -- a refused delete offers none; `ambre_app::home::screen::tests::trash::one_press_deletes_and_the_row_leaves_at_once` -- wasm tier, the press sends the delete and opens no dialog; `ambre_app::home::screen::tests::trash::the_toasts_undo_a_delete_and_open_a_copy` -- wasm tier, Undo sends the restore | none | verified |
| `CHROME-658` | `POST` | A row of the trash MUST leave it with the press that restores or erases its document. | this spec section 2, the trash; `CHROME-660` | `ambre_app::trash::tests::the_rows_of_the_trash_follow_a_press_at_once`; `ambre_app::home::screen::tests::trash::the_trash_lists_its_documents_and_a_restore_takes_the_row_off` -- wasm tier, the row is gone before any answer | none | verified |
| `CHROME-669` | `FAIL` | Given a refusal of the relay, the row of that document MUST come back to the trash. | this spec section 2, the trash; `CHROME-658` | `ambre_app::trash::tests::the_rows_of_the_trash_follow_a_press_at_once` -- a refused act reads the trash again | none | verified |
| `CHROME-710` | `FAIL` | Given a listing sent before a press on a row of the trash, its answer MUST NOT bring that row back. | this spec section 2, the trash; `CHROME-658` | `ambre_app::trash::tests::a_listing_sent_before_a_press_brings_no_row_back` -- the answer of the press reads the trash again, in both orders | none | verified |
| `CHROME-767` | `POST` | A trash that shows a row with no name, or no row yet, MUST be read again after each answer of the document list. | this spec section 2, the trash; `SYNC-336` | `ambre_app::trash::tests::a_trash_read_before_the_kept_logs_is_read_again` -- a trash with every name is not read again | none | verified |
| `CHROME-670` | `FRAME` | A delete MUST NOT take another document off the list. | this spec section 2, the trash; `CHROME-657` | `ambre_app::home::screen::tests::trash::one_press_deletes_and_the_row_leaves_at_once` -- wasm tier, the two other rows stay | none | verified |
| `CHROME-684` | `POST` | A restore, an erasure or an emptying asked in the trash MUST end at once the toast that undoes the delete of that document. | this spec section 2, the trash; `CHROME-657` | `ambre_app::home::screen::tests::trash::the_toasts_undo_a_delete_and_open_a_copy` -- wasm tier, each act ends its own toast and no other; `ambre_belt::trash::tests::a_deleted_document_waits_in_the_trash_and_comes_back` -- browser tier, the press on Restore | none | verified |
| `CHROME-749` | `POST` | A document that goes to the trash MUST close the share dialog open on it. | this spec section 2, the trash; `CHROME-662`; `CHROME-686` | `ambre_app::shell::share::tests::the_share_dialog_closes_when_its_document_goes_to_the_trash` -- wasm tier, a press on Share, then the trash from another device | none | verified |
| `CHROME-685` | `FAIL` | Given a document in the trash, its page MUST take no key of it, and refuse a command with the words of the card. | this spec section 2, the trash; `CHROME-662`; `ambre-spec-residency.md`, `RESID-046` | `ambre_app::trash::tests::the_page_of_a_deleted_document_tells_an_owner_from_a_member` -- the words, before and after the listing; `ambre_belt::trash::tests::the_owner_restores_from_the_page_of_the_document` -- browser tier, two chords and the letters between them, then the restored text | none | verified |
| `CHROME-755` | `FAIL` | Given a document this build does not read, its page MUST take no key of it, and refuse a command with the words of the card. | this spec section 2, the document this build does not read; `CHROME-756`; `CHROME-685` | `ambre_app::shell::share::tests::the_page_of_a_document_not_read_answers_a_key_with_its_card` -- wasm tier, a key pressed twice raises one notice and sends nothing | none | verified |
| `CHROME-661` | `FAIL` | The emptying of the trash MUST dispatch nothing before the user confirms it in a dialog that states the count of the documents. | this spec section 2, the trash; `CHROME-041` | `ambre_app::home::screen::tests::trash::the_final_erasure_waits_for_the_confirmation_on_the_name` -- wasm tier, the modal states the count, and only its confirm dispatches | none | verified |

### 1.5.1 Copy a document

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-664` | `POST` | A toast MUST say that a copy is ready and offer to open it, or MUST say why the copy failed. | this spec section 2, the copy; `ambre-spec-duplicate.md`, `DUP-007` | `ambre_app::trash::tests::a_copy_says_when_it_is_ready_and_why_it_is_not`; `ambre_app::home::screen::tests::trash::the_toasts_undo_a_delete_and_open_a_copy` -- wasm tier, Open opens the copy; `ambre_belt::trash::tests::a_copy_opens_from_its_toast_and_lives_apart` -- browser tier, the copy holds the text, and an edit of it leaves the source alone | none | verified |
| `CHROME-665` | `POST` | A copy MUST take the name of its source under the words of the language of the user, within the length of a name. | this spec section 2, the copy | `ambre_app::trash::tests::a_copy_takes_a_name_that_fits_in_the_language_of_the_reader` | none | verified |
| `CHROME-671` | `FRAME` | A copy MUST NOT change the page or the list the user asked it from. | this spec section 2, the copy; `CHROME-663` | `ambre_app::home::screen::tests::trash::duplicate_asks_for_a_named_copy_and_keeps_the_page` -- wasm tier, the list stays; `ambre_belt::trash::tests::a_copy_opens_from_its_toast_and_lives_apart` -- browser tier, the address stays until the user opens the copy | none | verified |

### 1.6 Sign in, then unlock or set up

The provider says who the person is; a passphrase opens their keys, or a setup creates them.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-095` | `POST` | The provider control MUST hand the browser to the authorization address the relay answers. | this spec section 2; `ambre-spec-session.md`, `SRV-172` | `ambre_app::before_home::tests::the_provider_control_asks_for_the_address` -- the control sends one request for the address and leaves the page where it is; `ambre_app::signin::tests::the_provider_address_is_followed_and_its_state_kept` -- the answered address is followed, and one that is not `https` is not; `ambre_core::provider::tests::a_provider_parses_from_its_word_alone` -- a word that could reach another relay route names no provider, and the bus carries a provider only as one of the closed set | none | verified |
| `CHROME-139` | `FAIL` | Given an authorization address off the authorization host of every known provider, the sign-in MUST NOT follow it. | this spec section 3; `CHROME-095` | `ambre_app::signin::tests::the_provider_address_is_followed_and_its_state_kept` -- browser tier: an address on another host, on a host that only starts with the provider's, behind a user part or on another port is refused and keeps no state; `ambre_core::provider::tests::each_provider_pins_the_host_of_its_authorization_endpoint` -- each provider names its one host | none | verified |
| `CHROME-096` | `POST` | A return from the provider MUST establish the session on the live threads, its tokens reaching the Sync worker alone. | this spec section 2; `ambre-spec-sync.md`, `SYNC-060` | `ambre_app::signin::tests::a_provider_return_is_read_from_its_address` -- the page reads the code and the state and hands them on; `ambre_sync::auth::provider_tests::a_provider_sign_in_keeps_its_tokens_on_the_worker` -- the worker stores both tokens, and what Logic hears names the person with no byte of a token | none | verified |
| `CHROME-101` | `FAIL` | A return from the provider MUST be refused unless it carries the state this tab was handed. | this spec section 2; `ambre-spec-session.md`, `SRV-022` | `ambre_app::signin::tests::a_return_this_tab_did_not_start_is_refused` | none | verified |
| `CHROME-097` | `POST` | An account that holds its keys MUST be asked for its passphrase before the list is shown. | this spec section 2; `ambre-spec-session.md` section 3 | `ambre_app::switchboard::tests::a_provider_account_is_asked_to_unlock_or_to_set_up` -- a sign-in whose keys are stored asks the unlock, and asks no list; `ambre_app::keys_gate::view::tests::an_unlock_sends_the_passphrase_once_and_empties_the_field` -- wasm tier, one field sends the unlock once; `::a_wrong_passphrase_is_said_and_the_face_stays` -- a refused unlock reads its words and keeps the face | none | verified |
| `CHROME-098` | `POST` | An account that owes its key setup MUST be shown the setup, never an error, whether the sign-in or a later refusal reveals it. | this spec section 2; `ambre-spec-sync.md`, `SYNC-134`, `SYNC-255` | `ambre_app::switchboard::tests::a_provider_account_is_asked_to_unlock_or_to_set_up` -- a sign-in that owes its keys and a setup owed, from an unlock that finds none or a refused request, each ask the setup and raise no notice; `ambre_app::keys_gate::view::tests::a_setup_sends_only_a_confirmed_passphrase` -- wasm tier, two fields that agree send the setup once; `ambre_sync::auth::tests::a_key_setup_stores_a_seed_that_a_later_unlock_opens` -- the worker stores the keys on the signed-in account | none | verified |
| `CHROME-100` | `FRAME` | A passphrase typed on this screen MUST NOT outlive its submission on the UI thread. | this spec section 2; `ambre-spec-zero-knowledge.md`, `ZK-010` | type-level -- the gate's state `KeysGate` holds its face and its refusal alone, and the text is read once from the field into a `Confidential`, which wipes it on drop; `ambre_app::keys_gate::view::tests::an_unlock_sends_the_passphrase_once_and_empties_the_field`; `::a_setup_sends_only_a_confirmed_passphrase` -- wasm tier, every field reads empty after a submission, a refused one included | none | verified |
| `CHROME-129` | `FRAME` | A passphrase typed in the recovery or the passphrase form MUST NOT outlive its submission on the UI thread. | this spec section 2; `ambre-spec-zero-knowledge.md`, `ZK-010`; `CHROME-100` | `ambre_app::account::tests::the_recovery_sends_the_words_and_shows_the_refusal` -- wasm tier, the passphrase field reads empty after a submission; `ambre_app::account::tests::the_passphrase_change_sends_both_passphrases_and_shows_each_refusal` -- wasm tier, the three fields of the passphrase form read empty after a submission, a refused one included; type-level -- the text moves from the field into a `Confidential<Passphrase>`, the type the bus carries (`ZK-010`) | none | verified |
| `CHROME-128` | `POST` | The recovery form MUST hand the words it reads to the Sync worker. | this spec section 2; `ambre-spec-zero-knowledge.md`, `ZK-043` | `ambre_belt::account::tests::the_setup_shows_the_words_once_and_the_recovery_reads_them` -- browser tier, the worker refuses a mistyped word, a wrong count and a bad checksum, and passes the words the setup showed; `ambre_app::account::tests::the_recovery_sends_the_words_and_shows_the_refusal` -- wasm tier, the form sends one recovery | none | verified |
| `CHROME-132` | `POST` | An account setup MUST end in the session of the account it created: once the recovery words are confirmed, the list MUST show, never the sign-in panel. | this spec section 2; `ambre-spec-sync.md`, `SYNC-261`; `CHROME-099` | `ambre_belt::account::tests::a_setup_ends_in_the_session_once_the_words_are_confirmed` -- browser tier, the words show in a modal over the list of the new user, and their confirmation leaves that list with no sign-in panel | none | verified |
| `CHROME-133` | `POST` | The unlock face MUST link to the recovery form, and a recovery there MUST open the list on the recovered keys, never the unlock face again. | this spec section 2; `ambre-spec-zero-knowledge.md`, `ZK-043`; `CHROME-097`; `CHROME-128`; `ambre-spec-sync.md`, `SYNC-293` | `ambre_app::keys_gate::view::tests::the_unlock_face_links_to_the_recovery_form` -- wasm tier, the unlock face links to the form and the setup face does not; `ambre_app::switchboard::tests::the_words_and_a_refusal_reach_the_keys_face` -- the answer of a recovery closes the form; `ambre_belt::account::tests::the_unlock_face_leads_to_a_recovery_that_opens_the_account` -- browser tier, a provider account recovers from the unlock face, and the list then shows with no gate | none | verified |
| `CHROME-142` | `POST` | Each face of the keys gate MUST offer a sign-out, which ends the session on the live threads. | this spec section 2; `CHROME-107` | `ambre_app::keys_gate::view::tests::each_face_offers_a_sign_out` -- wasm tier, the unlock and the setup faces each send one sign-out, however many clicks | none | verified |
| `CHROME-557` | `FRAME` | Before its submission, the page MUST NOT read a passphrase field or the recovery words field. | this spec section 2, the screens before the home; `CHROME-100`; `CHROME-129`; `ambre-spec-zero-knowledge.md`, `ZK-036` | `ambre_app::keys_gate::view::tests::a_passphrase_field_is_read_at_its_submission_alone` -- wasm tier, a getter on each field counts no read through a keystroke, the Show control and the Caps Lock line, then counts the submission; `ambre_app::account::tests::the_recovery_form_reads_its_fields_at_the_submission_alone` -- wasm tier, the same on the words and the new passphrase | none | verified |
| `CHROME-558` | `POST` | While an unlock or a setup waits on the Sync worker, its action MUST name the wait in its label. | this spec section 2, the screens before the home; `CHROME-097`; `CHROME-098` | `ambre_app::keys_gate::view::tests::a_wait_on_the_worker_names_itself_on_the_action` -- wasm tier, the unlock and the setup each name the wait on the disabled action until the answer | none | verified |
| `CHROME-559` | `POST` | After a refusal on a face of the keys gate or on the recovery form, the focus MUST move to the field the refusal names. | this spec section 2, the screens before the home; `CHROME-130`; `CHROME-131` | `ambre_app::keys_gate::view::tests::a_refusal_moves_the_focus_to_its_field` -- wasm tier, the emptied passphrase takes the focus; `ambre_app::account::tests::a_refused_recovery_names_and_marks_the_unknown_word` -- wasm tier, the words take it on a refusal of the words, the new passphrase on a weak one | none | verified |
| `CHROME-560` | `FAIL` | Given a provider return the tab drops, or one that carries an error, the sign-in panel MUST say that the sign-in did not finish. | this spec section 2, the screens before the home; `CHROME-101` | `ambre_app::signin::tests::a_return_with_an_error_or_from_another_tab_is_dropped` -- wasm tier; `ambre_app::switchboard::tests::a_refused_passphrase_reads_on_the_gate_that_asked` -- a refusal with no face shown refuses the arrival; `ambre_app::switchboard::tests::the_boot_says_why_it_opened_no_session` -- a refused return did not finish; `ambre_app::before_home::tests::the_panel_says_why_a_sign_in_did_not_finish_or_ended` -- wasm tier, the panel says so over the provider control | none | verified |
| `CHROME-561` | `FAIL` | Given a kept session the relay refuses at boot, the sign-in panel MUST say that the session on this device ended. | this spec section 2, the screens before the home; `ambre-spec-session.md`, `SRV-326` | `ambre_sync::kept::tests::a_refused_or_unreadable_record_is_erased_and_resumes_nothing` -- a refusal answers that the session ended; `ambre_app::switchboard::tests::the_boot_says_why_it_opened_no_session`; `ambre_app::before_home::tests::the_panel_says_why_a_sign_in_did_not_finish_or_ended` -- wasm tier | none | verified |
| `CHROME-562` | `FAIL` | Given a renewal at boot that fails with anything but `401`, the home MUST say that it cannot reach the relay and tries again, and MUST NOT show the provider control. | this spec section 2, the screens before the home; `ambre-spec-session.md`, `SRV-331` | `ambre_sync::kept::tests::a_transient_failure_keeps_the_record_and_retries` -- past the last retry the answer is a relay out of reach; `ambre_app::switchboard::tests::the_boot_says_why_it_opened_no_session`; `ambre_app::before_home::tests::an_unreachable_relay_offers_try_now_and_no_provider_control` -- wasm tier, the face says so, shows no provider control, and Try now asks again | none | verified |
| `CHROME-563` | `POST` | Given a kept session at boot, the home MUST show the neutral placeholder until the renewal answers. | this spec section 2, the screens before the home; `CHROME-045`; `ambre-spec-session.md`, `SRV-323` | `ambre_app::before_home::tests::a_kept_session_shows_the_placeholder_until_the_renewal_answers` -- wasm tier, the placeholder stands with the route answered, until the resume answers; `ambre_app::switchboard::tests::the_boot_says_why_it_opened_no_session` | none | verified |
| `CHROME-589` | `FAIL` | Given a sign-in from the provider control, the development field or the name of the boot that the relay refuses or does not answer, the sign-in panel MUST name the failure and show its control idle again. | this spec section 2, the screens before the home; `CHROME-560`; `ambre-spec-sync.md`, `SYNC-071` | `ambre_app::before_home::tests::a_failed_sign_in_names_its_failure_and_shows_the_control_idle` -- wasm tier, the waiting provider control turns idle under an alert in the words of the failure and asks again on a click, and the development panel names the failure too; `ambre_app::switchboard::tests::the_boot_says_why_it_opened_no_session` -- a refusal from the plain panel, an ended session, a former failure or the boot names its cause, and a relay out of reach keeps its face; `ambre_app::switchboard::tests::a_refused_passphrase_reads_on_the_gate_that_asked` -- the refusal carries its cause to the panel | none | verified |
| `CHROME-569` | `FAIL` | Given a recovery word outside the list, the recovery form MUST name its place and mark that word in the field. | this spec section 2, the screens before the home; `CHROME-130`; `ambre-spec-zero-knowledge.md`, `ZK-043` | `ambre_crypto::keys::seed::tests::a_mistyped_recovery_word_is_refused` -- the refusal carries the place of the word; `ambre_commands::failure::tests::an_unknown_recovery_word_reads_by_its_place`; `ambre_app::account::tests::a_refused_recovery_names_and_marks_the_unknown_word` -- wasm tier, the line names the place and not the word, the field keeps the words and marks that one | none | verified |
| `CHROME-571` | `POST` | A language picked before a session holds MUST join the settings of the user once that session opens them. | this spec section 2, the screens before the home; `ambre-spec-user-settings.md`, `SETTINGS-058`; `SETTINGS-028`; `SETTINGS-064` | `ambre_app::before_home::tests::a_pick_before_the_session_joins_the_settings_and_a_written_hint_does_not` -- wasm tier, the pick writes the boot hint and leaves as one change once signed in; `ambre_logic::settings_flow::tests::a_change_before_the_name_leaves_in_the_first_delta_after` -- the Logic thread holds the change until the settings document opens | none | verified |

### 1.7 Sign out

The session ends where it was opened: on this screen. So does a change of the account passphrase.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-107` | `POST` | A sign-out control MUST end the session on the live threads and show the sign-in panel. | this spec section 3; `ambre-spec-session.md`, `SRV-026`; `ambre-spec-sync.md`, `SYNC-066`, `SYNC-177` | `ambre_app::keys_gate::view::tests::each_face_offers_a_sign_out` -- wasm tier, the control sends one sign-out however often it is clicked, and the page stays put until the worker confirms; `ambre_app::signin::tests::a_sign_out_forgets_the_user_and_boots_home_afresh` -- the confirmation boots `/`, where no user is left to sign in | none | verified |
| `CHROME-108` | `FRAME` | A sign-out MUST leave nothing of the session it ended on screen: no list, no open document, no draft. | this spec section 3; `MURMURE-216` | `ambre_app::signin::tests::a_sign_out_forgets_the_user_and_boots_home_afresh` -- the page is replaced by a fresh boot, which holds no state of the one it replaced, and that boot signs no one in; `ambre_murmure::ui::drafts::tests::a_sign_out_keeps_every_draft_in_the_store` | none | verified |
| `CHROME-633` | `POST` | A sign-out in one tab MUST end the session of each other tab of the origin that holds one. | this spec section 3; `CHROME-108`; `SRV-324` | `ambre_app::tab_signal::tests::a_sign_out_in_one_tab_reaches_each_other_tab` -- a second channel stands for the other tab: the sign-out reaches the listener once, and another word leaves it in its session | none | verified |
| `CHROME-678` | `POST` | Given a session the user ended on another device, the sign-in panel MUST say so, and say that the edits not sent stay sealed on this device. | this spec section 3; `ambre-spec-session.md`, `SRV-466`; `ambre-spec-sync.md`, `SYNC-384`; `CHROME-561` | `ambre_app::before_home::tests::the_panel_says_why_a_sign_in_did_not_finish_or_ended` -- wasm tier; `ambre_app::switchboard::tests::the_boot_after_an_end_from_another_device_says_so`; `ambre_app::tab_signal::tests::a_sign_out_in_one_tab_reaches_each_other_tab` -- the other tabs hear why; `ambre_belt::sessions::tests::a_device_ended_from_another_locks_and_says_why` -- browser tier, two browsers | none | verified |
| `CHROME-679` | `POST` | The settings dialog MUST list the signed-in devices, this one first, each with its name, the day of its sign-in and the day of its last use. | this spec section 3; `ambre-spec-session.md`, `SRV-465`; `ambre-spec-sync.md`, `SYNC-382`; `CHROME-313` | `ambre_app::shell::devices_section::tests::the_settings_list_each_signed_in_device`; `::a_list_that_is_not_read_says_so_and_asks_again`; `::a_lone_device_can_still_end_the_sessions_no_row_shows` -- wasm tier; `ambre_belt::sessions::tests::a_device_ended_from_another_locks_and_says_why` -- browser tier, two browsers | none | verified |
| `CHROME-680` | `FAIL` | An end of a session MUST NOT leave before a question that names the device and says what the end does not do. | this spec section 3; `ambre-spec-session.md`, `SRV-466`; `SYNC-385` | `ambre_app::shell::devices_section::tests::an_end_passes_through_its_question_and_waits_for_the_relay` -- wasm tier, a cancel sends nothing, the confirmed end names its session, and the row stays until the relay answers | none | verified |
| `CHROME-681` | `FAIL` | The deletion dialog MUST list what is left to settle, with a transfer and a delete on each one, and MUST NOT go on before the list is empty. | this spec section 3; `ambre-spec-session.md`, `SRV-474`; `SYNC-391` | `ambre_app::shell::deletion_dialog::tests::a_shared_document_goes_to_another_owner_first`; `::a_refused_transfer_says_what_to_do`; `::a_delete_of_a_space_or_a_channel_asks_first` -- wasm tier; `ambre_belt::deletion::tests::a_shared_space_is_handed_over_or_deleted_from_the_dialog`; `ambre_belt::deletion::tests::an_account_goes_once_its_shared_document_has_another_owner` -- browser tier, two people | none | verified |
| `CHROME-682` | `POST` | A deletion that began and did not end MUST show on each device of the account, with a way to finish it and a way to keep the account. | this spec section 3; `ambre-spec-session.md`, `SRV-475`; `SETTINGS-083` | `ambre_app::shell::deletion_dialog::tests::a_run_marks_the_account_at_its_first_departure`; `::a_deletion_that_began_elsewhere_is_finished_or_given_up`; `ambre_app::deletion::tests::a_request_that_fails_leaves_no_face_waiting` -- wasm tier | none | verified |
| `CHROME-683` | `POST` | A page that learns its account is deleted MUST lock and say so on the sign-in panel. | this spec section 3; `ambre-spec-session.md`, `SRV-479`; `SYNC-388`; `ambre-spec-residency.md`, `RESID-051` | `ambre_app::before_home::tests::the_panel_says_why_a_sign_in_did_not_finish_or_ended` -- wasm tier; `ambre_app::switchboard::tests::the_boot_after_an_end_from_another_device_says_so`; `ambre_belt::deletion::tests::an_account_goes_once_its_shared_document_has_another_owner` -- browser tier, two devices | none | verified |
| `CHROME-687` | `POST` | The deletion dialog opened on a phone MUST stay inside the screen, whatever the length of a name it shows. | this spec section 3; `CHROME-681` | `ambre_app::shell::deletion_dialog::tests::the_dialog_fits_a_phone` -- wasm tier, a plan with a long name in a frame of a phone | none | verified |
| `CHROME-145` | `POST` | The passphrase form of the account settings MUST send the current and the new passphrase to the Sync worker. | this spec section 2; `ambre-spec-sync.md`, `SYNC-251`; `CHROME-129` | `ambre_app::account::tests::the_passphrase_change_sends_both_passphrases_and_shows_each_refusal` -- wasm tier, one change carries both passphrases and empties the three fields, and refused fields send nothing; `ambre_app::switchboard::tests::a_passphrase_change_closes_its_form_or_reads_its_refusal` -- the answer closes the form with a notice | none | verified |
| `CHROME-595` | `POST` | A form that offers a passphrase MUST send the passphrase the person types over the offer. | this spec section 2, the screens before the home; `CHROME-594` | `ambre_app::keys_gate::view::tests::the_setup_offers_the_drawn_words_and_takes_typed_ones` -- wasm tier, the setup sends the passphrase typed over the offer; `ambre_app::account::tests::the_change_and_the_recovery_offer_the_drawn_words_and_take_typed_ones` -- wasm tier, the same on the passphrase form and the recovery form | none | verified |

### 1.8 Order, group and search the list

The list holds every document the Sync thread listed, names decrypted. The user reads it most recent
first, in bands of age, and narrows it by a query that never leaves the page.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-118` | `POST` | The list MUST order documents by the relay's last write, the most recent first, then by name, a named document before an unnamed one, then by identifier. | this spec section 2 | `ambre_app::doc_list::tests::the_most_recent_write_comes_first_and_a_tie_is_broken_by_name` -- a tie on the write reads the folded name, then the identifier, and the reversed input reads the same; `ambre_app::home::screen::tests::a_search_filters_the_bands_marks_the_match_and_sends_nothing` -- wasm tier, the mounted list reads its cards in that order | none | verified |
| `CHROME-119` | `POST` | The list MUST group documents by the age of their last write: the past day, week and month, older, then those no relay listed. | this spec section 2 | `ambre_app::doc_list::tests::each_document_lands_in_the_band_of_its_age` -- each band at its bounds, in display order; `::a_write_ahead_of_the_reader_clock_is_in_the_first_band`; `::each_band_has_a_heading_of_its_own`; `ambre_app::home::screen::tests::a_search_filters_the_bands_marks_the_match_and_sends_nothing` -- wasm tier, the mounted list shows each band under its heading | none | verified |
| `CHROME-126` | `POST` | The list MUST NOT show a group that holds no document. | this spec section 2; `CHROME-119` | `ambre_app::doc_list::tests::an_empty_band_is_not_shown` -- two documents far apart show two bands, and an empty list none; `ambre_app::home::screen::tests::a_search_filters_the_bands_marks_the_match_and_sends_nothing` -- wasm tier, the mounted list shows the headings of its two bands alone, and a query that keeps nothing shows no heading | none | verified |
| `CHROME-120` | `POST` | A query MUST list exactly the documents whose name contains it in any case, in the order and the groups of the whole list; a blank query MUST list every document. | this spec section 2; `CHROME-008` | `ambre_app::doc_list::tests::a_query_keeps_the_names_that_contain_it_in_list_order` -- the case, the surrounding blanks and the bands; `ambre_chrome::palette::tests::a_query_matches_any_case_and_any_position` -- the one matching rule the list shares with the command palette; `ambre_app::home::screen::tests::a_search_filters_the_bands_marks_the_match_and_sends_nothing` -- wasm tier, a query typed in the field | none | verified |
| `CHROME-121` | `POST` | An unnamed document MUST answer the blank query alone: the placeholder it shows is no name. | this spec section 2; `CHROME-079` | `ambre_app::doc_list::tests::an_unnamed_document_answers_only_the_blank_query` -- an absent and an empty name, against the placeholder's own word | none | verified |
| `CHROME-122` | `FRAME` | Ordering, grouping and searching the list MUST NOT send anything off the UI thread, and MUST NOT open or decrypt a document. | this spec section 2; `ambre-spec-zero-knowledge.md` (`ZK-001`); `CHROME-044` | type-level -- `doc_list::arrange` is a pure function of the listed rows, the query and the clock, and holds no outbox, no handle and no key, so a search has nothing in scope to send or to open; `ambre_app::home::screen::tests::a_search_filters_the_bands_marks_the_match_and_sends_nothing` -- wasm tier, the list's outbox hears nothing while queries are typed | none | verified |
| `CHROME-125` | `POST` | Escape in the search field MUST empty the query and list every document again. | this spec section 2 | `ambre_app::home::screen::tests::the_search_field_is_named_announces_its_count_and_clears_on_escape` -- wasm tier, the key empties the field, the three cards return and the status goes quiet | none | verified |
| `CHROME-509` | `POST` | On the home, Ctrl+K MUST move the focus to the search field. | this spec section 2, the header; `ambre-spec-shell.md`, `CHROME-239` | `ambre_app::home::screen::tests::ctrl_k_moves_the_focus_to_the_search_field` -- wasm tier, the chord on the page puts the focus in the field | none | verified |
| `CHROME-523` | `POST` | A query MUST list from every document, whichever view of the list shows. | this spec section 2, the order, the bands and the search; `CHROME-120` | `ambre_app::doc_list::tests::a_query_lists_from_every_document_whichever_view_shows`; `ambre_app::home::screen::tests::a_query_lists_from_every_document_in_the_shared_view` -- wasm tier, a query typed in Shared with me lists the documents of the user too | none | verified |
| `CHROME-522` | `POST` | A query MUST mark, in each name it lists, the part that matches it. | this spec section 2, the order, the bands and the search; `CHROME-120` | `ambre_app::doc_list::tests::a_query_marks_the_part_of_the_name_it_matches` -- any case, an accented letter, a miss and a blank query; `ambre_app::home::screen::tests::a_search_filters_the_bands_marks_the_match_and_sends_nothing` -- wasm tier, each listed name marks its match | none | verified |
| `CHROME-521` | `POST` | A query that answers nothing MUST say that the search reads the names alone. | this spec section 2, the order, the bands and the search; `CHROME-124`; `ambre-spec-zero-knowledge.md`, `ZK-001` | `ambre_app::home::screen::tests::a_search_filters_the_bands_marks_the_match_and_sends_nothing` -- wasm tier, a query that answers nothing names the query and says that the search reads the names alone | none | verified |
| `CHROME-512` | `POST` | The view of the documents shared with the user MUST list exactly the documents whose listing names a role other than owner. | this spec section 2, the navigation; `ambre-spec-server.md`, `SRV-243` | `ambre_app::doc_list::tests::the_shared_view_lists_the_documents_another_member_owns` -- the view keeps a role other than owner, and no document of a channel; `ambre_app::home::screen::tests::the_navigation_offers_every_document_and_the_shared_ones` -- wasm tier, the view lists the two shared documents | none | verified |
| `CHROME-539` | `FRAME` | Naming the owners of the list MUST send at most one request per distinct owner in a session. | this spec section 2, a row; `CHROME-538` | `ambre_app::doc_list::tests::each_owner_is_asked_once_and_named_from_the_members` -- two documents of one owner ask once, and a second listing asks nothing; `ambre_app::home::screen::tests::a_shared_row_names_its_owner_asked_once_per_owner` -- wasm tier, three shared rows of two owners send two member requests, and a new row of a known owner sends none | none | verified |
| `CHROME-542` | `FRAME` | The mark of a space MUST NOT carry a count. | this spec section 2, Murmure; `ambre-spec-server.md`, `SRV-110`; `5-Murmure/features/ambre-spec-murmure-unread.md`, `MURMURE-495` | `ambre_app::home::screen::tests::a_space_links_to_murmure_and_shows_one_dot_from_the_activity_answer` -- wasm tier, an answer of seven messages gives one empty dot and no count | none | verified |
| `CHROME-543` | `FRAME` | Marking the spaces MUST read the activity answer alone, and MUST NOT open or load a document. | this spec section 2, Murmure; `ambre-spec-server.md`, `SRV-109`; `ambre-spec-zero-knowledge.md`, `ZK-015` | `ambre_app::home::screen::tests::a_space_links_to_murmure_and_shows_one_dot_from_the_activity_answer` -- wasm tier, the dot shows from the listing of the channels and the activity answer alone, and the answer asks for nothing | none | verified |
| `CHROME-534` | `POST` | A keystroke in the search field MUST update the list within the budget of `ambre-spec-budgets.md` section 1. | this spec section 2, a long list; `CHROME-122` | human-review -- a home of 2 000 documents opened on the reference phone, one key timed in the browser's performance panel against the row | unheld -- `reference-device` -- the count (`CHROME-579`) holds the arrangement alone, and `CHROME-580` the frame the list updates in. The update of the page runs in a browser, whose time on a CI runner fails no build | human-review |
| `CHROME-579` | `POST` | The arrangement of one keystroke over 2 000 listed documents, with the match of each name it keeps, MUST stay under the instruction ceiling its budget row sets. | this spec section 2, a long list; `ambre-spec-budgets.md` section 1, the launcher search row; `CHROME-534` | callgrind -- the `home_search` operation of `crates/ambre-app/benches/instructions.rs`, the first key of a query over 2 000 listed documents, under its ceiling in the CI `instructions` job | none | verified |
| `CHROME-580` | `POST` | A keystroke in the search field MUST update the rows of a list of 2 000 documents, and their marks, before the next frame paints. | this spec section 2, a long list; `CHROME-534` | `ambre_app::home::screen::tests::one_key_over_a_long_list_updates_it_before_the_next_frame` -- wasm tier, the rows and marks the key keeps once the next frame's callback ran | none | verified |

### 1.9 Rename or delete a row while the link is down

The relay is out of reach. The list stays, and what would change the relay waits.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-530` | `FAIL` | Given a link down, the menu of a row MUST show Rename, Duplicate and Delete unavailable, and say that they wait for the network. | this spec section 2, loading and offline; `CHROME-041` | `ambre_app::home::screen::tests::a_link_down_shows_the_offline_state_and_a_rename_or_a_delete_waits` -- wasm tier, with the link of the session down, the menu of a row shows the three disabled, Open live, and the note | none | verified |
| `CHROME-578` | `FAIL` | Given a browser that reports no network, the menu of a row MUST show Rename, Duplicate and Delete unavailable, and say that they wait for the network. | this spec section 2, loading and offline; `CHROME-530` | `ambre_app::home::screen::tests::offline_the_header_says_so_and_a_rename_or_a_delete_waits` -- wasm tier, after the window's `offline` event the menu of a row shows the three disabled, Open live, and the note | none | verified |

### 1.10 Retry a listing that failed

The first listing of the session failed, and the person asks it again.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-590` | `POST` | Retry MUST ask the listing again, and the list MUST show the placeholder rows until it answers. | this spec section 2, loading and offline; `CHROME-520`; `CHROME-587` | `ambre_app::home::screen::tests::retry_asks_the_listing_alone_and_waits_on_placeholders` -- wasm tier, one click sends one listing and shows the seven placeholder rows in place of the notice | none | verified |
| `CHROME-591` | `FRAME` | Retry MUST NOT send any request but the listing, and MUST NOT disable the creation row. | this spec section 2, loading and offline; `CHROME-590` | `ambre_app::home::screen::tests::retry_asks_the_listing_alone_and_waits_on_placeholders` -- wasm tier, the click sends the listing alone, and the creation row creates after it | none | verified |

* **Budget.** one row: a keystroke in the search field, in `ambre-spec-budgets.md` section 1
  (`CHROME-534`). Its arrangement is counted under the converted row (`CHROME-579`). The frame
  the home screen does not draw is a saving, charged to `ambre-spec-frame.md`.
* **Boundary.** the routing metadata the list shows is plaintext by design, and the name beside it
  is not: it arrives decrypted from the Sync thread (`CHROME-044`). The launcher opens one
  unauthenticated same-origin read of the sign-in configuration, keeps the sign-in's own state and
  owns the local store. Each is an exception `UI-THREAD-004` names.
* **Verification.** 206 `verified`, 1 `human-review`, 1 `unimplemented`. What holds is what a pure
  function or one mounted control carries, and what a scan of the source refuses. Creation is held
  by the gate that keeps the named command off the page. A composed name is held by its type, which
  converts to no `String` (`CHROME-080`).
---

## 2. MODEL

**CRDT containers.** none. The launcher reads a list the Sync thread built and sends commands; it
opens no document.

**The faces, and the session that picks one.** The screen is a full-bleed overlay over the content
surface, and which face it shows is decided by the state of the session.

| Session | Face |
|---|---|
| unknown, and the server has not answered | a neutral placeholder (`CHROME-045`) |
| unknown, and the server reports a development mode | a name field that signs in without reloading the page, and two links to the setup and to the recovery |
| unknown, otherwise | a single button that hands the browser to the identity provider (`CHROME-095`) |
| signed in with the provider, keys stored | the account the provider named (`CHROME-144`), a passphrase field that opens its keys (`CHROME-097`), a link to the recovery form (`CHROME-133`) and a sign-out (`CHROME-142`) |
| signed in with the provider, keys owed | the account the provider named (`CHROME-144`), the setup: a passphrase, then the recovery words once (`CHROME-098`, `CHROME-099`), and a sign-out (`CHROME-142`) |
| known | the header, the navigation, the creation row and the list (`CHROME-506`, `CHROME-510`, `CHROME-511`). A notice over them names a reclaim of the address (`CHROME-146`) |

**Why a provider sign-in is not yet a session.** The provider vouches for who the person is, and
the relay answers a token pair for that. Neither can open a key. A development sign-in derives its
keys from the name, so it skips both middle faces.

The return from the provider is exchanged on the Sync worker, never on this thread. The answer to
that exchange carries both tokens, and they live in that worker alone (`CHROME-096`). The page only
reads the code from its address, then replaces the address so the code leaves the history.

**Whose return it is.** The provider comes back to `/signin/<provider>`, which the deployment
registers as its redirect address. The relay checks that it issued the state, not that this browser
asked for it. So the tab keeps the state it was handed in its own session storage, and drops a
return that carries another (`CHROME-101`). Without it, a link forged by a third party signs the
person into the third party's account. The address the relay answers is followed only if it is
`https`: a `javascript:` one would run in this page.

The address must also lie on the authorization host of a provider the client knows. Otherwise a
relay shows a page of its choice where the person expects the provider's password prompt
(`CHROME-139`). The client build names the issuer of the `oidc` provider, and its host is the
authorization host. So the relay alone cannot move it (`ambre-spec-session.md` section 3).

**The keys gate.** The two middle faces share one gate, which stands before the sign-in panel and
the list while it shows.

The passphrase lives in the field alone. The gate reads it once, at
submission, into a wrapper that wipes it, and empties the field in the same step (`CHROME-100`).
The setup takes the passphrase twice, by the rule of the seal prompt. A typo there leaves the
recovery words as the only way in.

A refusal, the worker's or the fields' own, fills one alert line
that each field names as its description (`CHROME-131`). The worker's words for a weak passphrase
name the reason, and a screen reader announces them where a sighted user reads them.

Each face names the account the provider signed in, by the name and the address the provider gave
(`CHROME-144`). The relay already holds both, so the setup asks for neither. A person who signed in
with the wrong account sees it, and each face offers a sign-out (`CHROME-142`).
The avatar menu, which holds the other sign-out, shows only once a session holds (`CHROME-507`).

**The way back in.** The unlock face links to the recovery form, which covers the gate
(`CHROME-133`). A refusal of the form reads on the form, because the gate under it is hidden
(`CHROME-134`). A recovery re-seals the seed under the new passphrase, then opens the session on
that seed (`ambre-spec-sync.md`, `SYNC-293`). The form closes and the list shows, with no second
unlock (`CHROME-133`).

**Changing the passphrase.** The avatar menu of a session links to the passphrase form of the account
settings, which covers the launcher. The form takes the current passphrase, then the new one twice.
It sends both to the Sync worker, which re-seals the seed (`CHROME-145`, `SYNC-251`). The answer
closes the form. The form suggests six random words for the new passphrase, as the setup does
(`CHROME-594`).

Each refusal reads on the form in its own words (`CHROME-143`). A refusal names a wrong current
passphrase, a weak new one, or a seal another device changed meanwhile. A stale seal asks for a new
try (`ambre-spec-sync.md`, `SYNC-295`).

**A reclaimed address.** A provider sign-in reclaims the address of an account that only asserted
it (`ambre-spec-session.md`, `SRV-029`). The relay's account answer says so (`SRV-321`). The
launcher of that session then shows a notice for the whole session. The notice names the reclaim
(`CHROME-146`), and says that shares to the address now reach the verified account (`CHROME-147`).
A toast would leave before a person reads it.

**A setup ends in a session.** The Sync worker answers a setup with the recovery words, then
announces the session of the user the relay names (`SYNC-261`). The words cover the list until
the person confirms them, and the list of the new account then shows (`CHROME-132`).

**The screens before the home.** `research/mockups/signin.html` draws each face, in each state,
on a desktop and a phone. `research/ambre-signin-study.md` gives the reason for each choice. No
session exists yet, so the faces show one panel under the Ambre mark, and no header
(`CHROME-545`).

By a ruling of the owner of 2026-12-16, a button is 40 px tall on a desktop and 48 px on a phone
(`CHROME-621`). The title of a notice reads at 600 (`CHROME-622`). The table gives what each face
adds to the rows above.

| Face | What it adds | Reason |
|---|---|---|
| the provider sign-in | a line that a first sign-in creates the account (`CHROME-546`), a line on what the relay reads (`CHROME-547`) | no sign-up form exists (`SRV-319`); the guarantee shows where a person meets it first |
| the development sign-in | a band that a name alone signs in (`CHROME-548`) | a screenshot of a development build must not pass for a release |
| the setup | its step and the next one (`CHROME-549`) | the recovery words then come as a planned step |
| the setup and the recovery | a link that suggests six random words, which fill both new fields and show; a typed passphrase still wins (`CHROME-594`, `CHROME-595`) | a drawn phrase owes nothing to the guess order of human choices. The offer waits for a press, so the person reads the words before a seal |
| each passphrase field | a visible label, a Show control, a Caps Lock line (`CHROME-550` to `CHROME-552`) | a placeholder vanishes as the person types; the text stays in its field |
| the recovery words | their numbers, a Print action, no copy and no download (`CHROME-553`, `CHROME-564`, `CHROME-554`); two places drawn at random to type back before the modal closes (`CHROME-555`, `CHROME-565`) | the order is part of the secret. Paper is offline, while a clipboard syncs and a download lands in a folder a backup sweeps. A typed word proves the copy, where a tick proved nothing |
| the unlock and the setup | the address in a read-only user name field, the passphrase marked as current or new (`CHROME-566`, `CHROME-567`) | a password manager files the passphrase under the right account |
| a wrong passphrase | words that name the passphrase alone (`CHROME-568`) | a corrupt account has a refusal of its own |
| an unknown recovery word | its place, and a mark on it in the field (`CHROME-569`) | the person corrects one word among 24 |
| the foot of each panel | a language picker (`CHROME-570`) | a first visit reads the language of the browser, which may not be the one of the person |
| a wait on the worker | the action names it (`CHROME-558`) | the derivation takes up to 2 s on a phone, by design |
| a refusal | the focus on the field it names (`CHROME-559`) | the person corrects the field without a search for it |

**Read once, at the submission.** The page reads a secret field at its submission alone
(`CHROME-557`). So no strength meter runs as the person types. The estimator lives in the Sync
worker (`ZK-036`), and a meter would read the passphrase at each keystroke. A Caps Lock line reads
the state of the key, never the text. The check of two recovery words reads its fields at Done.

**What the user name field asks.** Nothing: the field is read-only, and shows the address the
provider gave. The setup still asks for neither the name nor the address, and its command carries
the passphrase alone (`CHROME-144`). The test of `CHROME-144` then looks for a field the person
types in, not for any field.

**A language before the session.** A first visit takes the language of the browser
(`SETTINGS-033`). A pick on the panel writes the boot hint, which outlives the round trip to the
provider. Once the session opens the settings of the user, the pick joins them as a change made
before the name (`ambre-spec-user-settings.md`, `SETTINGS-058`; `CHROME-571`). A pick record in the
storage of the tab tells the pick from a hint the client wrote back (`SETTINGS-064`).

**The failures of a sign-in.** Three return the person to the panel, and each says why. A return
the tab drops, or one that carries an error, did not finish (`CHROME-560`). A kept session the
relay refuses ended on this device (`CHROME-561`). A renewal that fails otherwise keeps the
session, so the home says that it cannot reach the relay and shows no provider control
(`CHROME-562`). Until a kept session renews, the placeholder stands (`CHROME-563`): a provider
control that shows, then leaves, reads as a fault.

A sign-in from the panel that the relay refuses or does not answer names its failure, and its
control shows idle again (`CHROME-589`). A control that waits for ever reads as a fault too.

The development route matters for a reason that is not convenience. It signs in on the live
threads, so the Sync worker keeps the keys it already holds instead of losing them to a page
reload.

**Signing out.** The control sits in the avatar menu, under the name of the user, and sends one
sign-out to the live threads. The Logic thread drops every document. The Sync worker clears its
keys, then asks the relay to revoke the refresh token (`SYNC-177`). The drafts stay sealed in the
database of the user, for that user's next sign-in (`MURMURE-216`). Once the last draft write has
landed, the page forgets who it signed in and boots `/` afresh (`CHROME-108`).

**Why it reloads.** A sign-out in place would have to empty each list, panel and sidebar an
application fills, and the next application would forget one. The fresh boot empties all of them,
at the cost of one boot per sign-out. It also ends the Sync worker, so no byte of a key outlives
the session in that worker's memory.

**The signed-in devices.** The settings dialog lists the open sessions of the account, this device
first (`CHROME-679`). This device has no End control, since the avatar menu signs it out. The list
is read at each opening and after each end, so a row leaves on the answer of the relay. The control
that ends all the others stays when no other row shows: a session older than the list is in no row
(`ambre-spec-session.md`, `SRV-471`).

Each end asks its question first (`CHROME-680`). The question says that an offline device waits for
its next connection. It says that a request already allowed may still pass for fifteen minutes, and
that the copies stay on the disk. A page whose session ended elsewhere boots afresh, as at a sign-out.
It leaves one word in the storage of the tab, and the boot reads it once to say why
(`CHROME-678`).

**The deletion of the account.** The settings dialog opens it, in a dialog of its own. The relay says
what the account holds, and the page asks again after each step, so it never works the list out
(`CHROME-681`). A transfer makes another member an owner. A document this device never opened has no
log to sign on, so its line asks the user to open it once.

The two controls of a line settle it with no other page. A document goes to the trash with one press.
The delete of a space or a private channel asks a question first, since every member loses it.
On a phone, the dialog spans the screen and a long name wraps (`CHROME-687`).

The last question says what is erased and what stays, then asks for the passphrase. It names the
operator of the instance for a lost one. The first departure marks the account in its settings, so
another page or another device offers to finish or to stop (`CHROME-682`). A stop brings back no
document already left. A page whose account is deleted boots afresh and says so (`CHROME-683`).

**The home, part by part.** `research/mockups/launcher.html` draws each part, in each state, on a
desktop and a phone. `research/ambre-launcher-study.md` gives the evidence and the comparison
with other products. The table gives the reason for each part.

| Part | What it holds | Reason |
|---|---|---|
| the header | the Ambre menu, the search field, the avatar menu, in that order; no labelled button (`CHROME-506`) | the header of every application (`ambre-spec-shell.md` section 2). The home is one more page of the shell |
| the avatar menu | the account, the space used, Settings, the theme, the passphrase change, the sign-out (`CHROME-507`) | it answers "who I am". Four labelled buttons gave the header no hierarchy |
| the Ambre menu | Ambre home, in the accent as the current page; New document, Open a file..., Trash on a phone, Keyboard shortcuts with `Ctrl+/` in a key cap, Help (`CHROME-508`, `CHROME-609`, `CHROME-611`) | the file menu, without the entries that need an open document. `Ctrl+/` opens the shortcuts, as in an application (`CHROME-610`) |
| the search field | the query of the list; `Ctrl+K` moves the focus to it (`CHROME-509`) | the chord of the palette in an application: one gesture to find something |
| the navigation | Documents, Shared with me, Trash, then the spaces of Murmure; the limits at its foot (`CHROME-511`, `CHROME-524`, `CHROME-656`) | the places a user goes, by frequency. A column costs no height in the list |
| the creation row | one control per creatable kind, then the open of a file (`CHROME-510`) | creating is the second task of the home: one click, no dialog, no name prompt |
| the list | one row per document, in the bands of age | reopening is the first task, so the list takes the rest of the page |

**Shared with me.** The view lists the documents whose listing names a role other than owner
(`CHROME-512`). The listing already carries the role, so the view costs no request. Its rows give the
role, editor or viewer, where the other view gives the member count (`CHROME-513`). The role says
what the user may do. The view holds no creation row, because a new document is shared with nobody.

**The owner of a shared row.** A row of a document the user does not own names its owner, so a team
sees who shared it (`CHROME-538`). The listing carries the identifier of the owner, and the name
comes from the relay, which holds display names in the clear (`ambre-spec-session.md`). The page
asks once per distinct owner, and keeps the answer for the session (`CHROME-539`). The relay learns
nothing new: the member already shares the document with that owner, and the relay holds that
membership.

**Murmure.** The spaces of the user head the second part of the navigation (`CHROME-524`). A team
moves between its documents and its channels many times a day, so a space is one press away. The
name of a space is sealed in the space document, and the device decrypts it. So the home lists the
channels of the user and opens each space for its name, as a Murmure page does at its boot. A space
links to the Murmure page whose path names it, and that page shows it first.

**The mark of a space.** Once the home loads, it asks the relay once for the activity answer,
`GET /api/activity` (`ambre-spec-server.md`, `SRV-109`). A space shows one dot while a segment of
one of its channels is past the user's read cursor (`CHROME-541`). A thread lights the dot only when
the user follows it (`CHROME-544`), which waits on the threads a user follows
(`5-Murmure/features/ambre-spec-murmure-threads.md`, `MURMURE-291`). The dot
carries no count, as the relay sends none (`CHROME-542`, `SRV-110`).

The page reads that answer alone, and opens no document to compute the mark (`CHROME-543`). The
relay learns nothing new: it already holds the cursors and the space of each channel (`ZK-015`).
The dot repeats the bold name of the space, so the mark never rests on a colour alone.

**A row.** One row per document, 44 CSS pixels tall on a desktop. A grid of cards needs a preview,
which is content (section 4). The list holds the kinds the home creates: a space and the documents
of a channel show under Murmure.

| Field | Source | Note |
|---|---|---|
| the kind tile | the document's kind | one monogram per kind, on a tint of its own hue. No kind takes the accent, which marks the primary action and a warning (`CHROME-537`) |
| the name | the decrypted title | a link to the document (`CHROME-514`). Absent means never named, never opened, or no key yet -- all three render the placeholder (`CHROME-036`) |
| the members, or the owner | the member count of a document the user owns; Shared by and the owner's name otherwise | the count is routing metadata. The name is the display name the relay holds in the clear (`CHROME-538`) |
| the role | in Shared with me, editor or viewer | routing metadata the relay lists (`CHROME-513`) |
| the modification time | the server's own timestamp | relative wording, and routing metadata rather than content |
| the expiry date | the expiry time the relay lists, on an instance with a retention (`CHROME-488`) | *Kept until 7 Jan*, or *Deleted in 3 days* in the accent inside the warning window: the words of the header (`CHROME-479`, `CHROME-480`) |
| the More control | the row | it opens the row menu, and shows without a hover (`CHROME-516`) |

The name is a link, so a middle click, `Ctrl+click` and a copied address work as the browser makes
them work. The accessible name of the link reads the whole row (`CHROME-515`). A row takes one stop
of the Tab key, and `Shift+F10` opens its menu, as on the content (`CHROME-517`). The text of a row
uses the muted ink: the faint ink gives about 3:1, under the 4.5:1 small text needs (`CHROME-536`).

The row menu holds Open, Open in a new tab, Rename, Duplicate and Delete. Delete shows to the owner alone, and
Rename to the owner and an editor (`CHROME-518`). The relay refuses any other member, so a control
would lead only to a refusal. A member who does not own the document sees Leave instead
(`CHROME-540`). Delete and Leave read in the danger colour, as the entries that lose access
(`CHROME-612`).

Leave asks first, in a modal that names the document, as the share dialog does: only
an owner can invite the member back. The member signs the departure into the membership log
(`ambre-spec-membership.md`), and the row leaves the list once the Sync worker answers.

A rename edits the name in place.

**The trash.** A delete sends the document to the trash of its owners, where it waits whole
(`ambre-spec-server.md` section 3). One press thus suffices, and a toast offers Undo for ten seconds
(`CHROME-657`). The toast waits for the relay, so it never offers to undo a delete the relay refused.
The trash is a place of the home beside the documents (`CHROME-656`). A phone keeps its tab bar for
the places of each day, and reaches the trash from the Ambre menu.

| What the trash shows | Reason |
|---|---|
| the delay, over the list | the user learns when a document goes, before it goes (`CHROME-659`) |
| the day of the delete, the time left and the size | the size says what an erasure frees, since a document in the trash counts in the storage of its owner |
| Restore on the row | it is the task that brings a user here (`CHROME-660`) |
| the erasure in the menu of the row, and Empty the trash over the list | both lose the document, so both ask first (`CHROME-041`, `CHROME-661`) |

A page that holds the document open shows a card over the content (`CHROME-662`). An owner reads until
when the document waits, and restores it there. A member reads that an owner can restore it. The
relay answers a member with the state alone, so the card of a member holds no date. After the
erasure, the card offers nothing.

Nothing on that page edits or shares the document. Share and the insertion bar leave it
(`CHROME-686`), and so does the scroll bar (`CHROME-768`). A share dialog already open closes
(`CHROME-749`). A chord, a menu entry or a row of the palette says why it does nothing, in the words
of the card (`CHROME-685`). The palette still opens, since it lists the rows of the shell too.

A restore or an erasure asked in the trash takes the toast of that delete away (`CHROME-684`). Its
Undo would act on a document that already left.

Two requests can cross on the way. The relay can read the trash before an erasure and answer after
it, so its list still holds the document. The page drops such a list, and reads the trash again once
the erasure answered (`CHROME-710`).

A name opens under a log this client kept, and those logs land after the page. A trash opened in the
first second so reads before them, and shows no name. The document list is read again behind the
logs (`SYNC-336`), and such a trash with it (`CHROME-767`).

**The document this build does not read.** A member can open a document with a newer Ambre while
this page still runs an older one. The page then shows nothing of the document, and a card says why
in its place (`CHROME-756`). A notice would leave, and an empty page would look like a loss.

The card compares the build that runs with the one the server serves. It offers Reload as long as
the two differ, or as long as the server does not answer (`CHROME-754`). Where they are the same, a
reload changes nothing, so the card says to ask the person who runs the server. A key and a command
answer as they do for a document in the trash (`CHROME-755`).

The relay may answer before this device read its own copy. When that copy shows the document, the
card leaves by itself and the document opens (`CHROME-769`).

**The copy.** Duplicate makes a document of the user alone, from any document the user can read
(`CHROME-663`). The page stays where it is, since a copy of large pictures takes a while, and the toast
opens the copy (`CHROME-664`). The copy is named in the language of the user (`CHROME-665`). The copy of
an unnamed document reads *Copy*: the placeholder of the source is not its name.

**The first launch.** A home with no document shows each creatable kind with a line that says what
it makes (`CHROME-519`). The open of a file and the join of a space follow. One line says that the
relay stores the names and the contents and can read none of them. A user meets the guarantee of
Ambre on this page first. No illustration and no tour: the page shows the actions themselves.

**Loading and offline.** Until the first listing arrives, placeholder rows hold the layout still,
and the creation row works (`CHROME-520`). A user who came to create waits for nothing. While the
link is down, the header shows the offline state, as an application does (`CHROME-528`). The list
stays as this device last received it.

**A listing that fails.** A first listing that fails shows its failure and Retry, never the
placeholder rows for ever (`CHROME-587`). Retry asks it again and waits on the placeholder rows
(`CHROME-590`). A listing that fails once a list arrived keeps that list, and a toast names the
failure (`CHROME-593`). An entry the Sync
worker cannot read leaves the list, the console names its document, and the other documents
show (`CHROME-588`). No notice on the home names it.

The home opens no document, so it reads the link of the session, which the Sync worker reports
apart from any document (`ambre-spec-sync.md`, `SYNC-337`). It also reads the network the browser
reports, which drops before the socket notices (`CHROME-577`, `CHROME-578`).

A row whose document this device holds no copy of says it needs the network, and opens nothing,
from its name or its menu (`CHROME-529`). The Main thread runs the ledger of the local store, so
the home reads the copies there and asks no worker. A rename, a copy and a delete wait for the
network (`CHROME-530`). A new document still opens: the Logic thread mints it, and the relay learns of it at
the first send.

A browser two accounts sign in to in turn keeps the copies of both. A copy sealed for one account
cannot open for the other. So the home counts only the copies the account signed in sealed
(`CHROME-529`).

**The limits.** On an instance with a cap, the foot of the navigation shows the space used and the
cap (`CHROME-531`). A meter draws their ratio (`CHROME-584`). Once the cap is reached, the line
turns to the danger colour and names the way out. The user deletes a document, then empties the
trash. One line above the list then says that a change stays on this device (`CHROME-585`).

The home is where a user frees space, and the avatar menu keeps the same line (`CHROME-484`). On an
instance with a retention, the foot states how long the instance keeps a document (`CHROME-532`).
Each limit is an option of the install. The foot shows the lines of the limits the relay answers,
and no other.

One line above the list names each document inside the warning window, with its days left
(`CHROME-533`). The row of an old document may sit below the fold, and the line catches it. On an
instance with no limit, the home shows none of it (`ambre-spec-shell.md`, `CHROME-586`).

**The phone.** A phone has no room for the navigation column, and the thumb reaches the bottom edge
first. A tab bar on that edge holds the documents, the shared documents and Murmure (`CHROME-525`). A
creation button over it opens a sheet of the kinds and of the open of a file (`CHROME-526`). A home
with no document offers each kind in its page, so it shows no such button (`CHROME-748`). A row takes
two lines: the name, then the rest (`CHROME-527`).

The second line shows only the fields that hold a word, one separator between two (`CHROME-607`).
It sits right under the name, and the two lines centre in the row (`CHROME-608`). The row menu is a
sheet (`CHROME-032`). The row sheet and the New sheet show a grab bar and a close button, as the
sheets of an application do (`CHROME-613`).

**A long list.** A member may list 2 000 documents after a year. The list keeps every row in the
page (`CHROME-535`), so the find of the browser and a screen reader read all of it. Each band skips
the layout of its rows off screen, through `content-visibility`. A keystroke in the search field
holds the budget of `ambre-spec-budgets.md` section 1 (`CHROME-534`). A count of instructions holds
the arrangement (`CHROME-579`), the update lands before the next frame paints (`CHROME-580`), and
the phone alone times the page.

**The order, the bands and the search.** The list arranges the rows the Sync thread listed, and
nothing else. Each row already carries its decrypted name and the relay's time of its last write.
So the arrangement opens no document, decrypts nothing more and sends no request (`CHROME-122`).

| Step | Rule | Reason |
|---|---|---|
| order | the last write, the most recent first; then the name folded to lower case, a named document first; then the identifier (`CHROME-118`) | the document a user returns to is the one they last touched. The two tie-breaks make two listings of one set read the same, whatever order the relay or the local store answered in |
| bands | the past day, the past week, the past month, older, then the documents no relay listed; an empty band is not shown (`CHROME-119`, `CHROME-126`) | the bands measure elapsed time on the reader's clock, as the relative time of a card does. They need no time zone and never contradict the card |
| search | the trimmed query, contained in the name in any case: the rule of the command palette (`CHROME-120`) | one matching rule for the suite. The query is free text on the UI thread. The relay never sees it, and could match nothing, since it holds no name |
| unnamed | an unnamed document answers the blank query alone (`CHROME-121`) | its placeholder is rendered, never stored as a name. A query for the placeholder's word would match a name that does not exist |

A query keeps the order and the bands of the whole list, so a result sits where the user finds it
without a search. A query reads every document, whatever view shows, so the navigation marks
no view while it is typed (`CHROME-614`). A query that answers nothing says so, in words that
differ from the invitation of an empty list (`CHROME-124`).

The field is a search landmark with its own accessible name. One status line under it is a polite live
region. It holds the invitation of an empty list, the count a query lists, or the news that the
query answers nothing (`CHROME-123`). It is empty, and hidden, while no query is typed. Escape
empties the query (`CHROME-125`).

**Why one line, and not a section per band.** On 2026-11-14, `just size` gave Main 3.6 KB of room
under its ceiling. A memo, a section per band and a message apart from the status cost 25 KB raw.
One flat list, the heading on the first row of its band, and one status line fit the room.

**Opening one, and the one predicate that decides how.** The view a page boots with is fixed for the
life of that page. It can be handed another document, but not another kind of document.

1. the target path is built from the kind and the identifier;
2. one predicate compares the target's render kind with the booted one;
3. same kind -- the router pushes the path and the surface swaps the document in place, keeping the
   worker and its session;
4. different kind -- the browser navigates, and the page boots the right view.

The rows, the creation row and the Ambre menu share that predicate, so creating and opening cannot
disagree (`CHROME-039`).

**The loading screen.** A page looks ready once it is, and never before. The screen rises with the
address, so no press lands on the document that leaves (`CHROME-672`). It leaves once the view shows
its first content, with the focus in the text field (`CHROME-673`, `CHROME-674`). A phone keeps its
keyboard down until a press (`CHROME-703`).

What is typed under the screen is dropped (`CHROME-675`). The user has not seen the document yet. A
letter played into it later would overwrite a cell, or land in a paragraph, they never looked at. A
document just created here is empty, and its user knows it. Its first letters wait, and land at its
start (`CHROME-676`).

A board gives a letter no place, so it keeps none. If the open fails, a notice
says the letters are gone (`CHROME-677`).

**A creation of another kind** loads the page again (`CHROME-083`). It is the common case, since the
home shows the view of a sheet. The page that leaves records the document it created in the session
storage. The next one reads the record once, and holds the letters from its first text field on
(`CHROME-750`). The letters typed on the page that leaves cannot cross the load. The record would hold
them in clear text, so it says that some are lost, and the next page tells the user (`CHROME-751`).

**Known limit.** What is typed between the two pages reaches no text field, and no notice tells it.
That lasts until the wasm of the new page runs.

**An open that fails.** The loading screen comes down, and a notice says the document could not
open (`CHROME-104`). One cause changes the notice: a key no member signed. The relay chose that key,
so the notice is an error that names a security fault, and never the warning of a wait
(`CHROME-127`).

A document shared with a user who followed its invite link on no device asks for that link
(`CHROME-763`). The link is the one thing that opens it, so asking again would not help. A card
asks for it in place of the content: a notice would leave, over an empty page that takes letters.
It offers Reload, for a link opened on another device meanwhile. The link itself may land in the
address of that page, and the page then loads again (`SYNC-431`).

An instance with a retention adds a second cause. The relay answers a deleted document as one it
never held (`ambre-spec-server.md`, `SRV-381`). A device that listed the document kept its expiry
time, so a date now past names the expiry and the date (`CHROME-486`). A device that never listed
it cannot tell an expiry from a missing access. The notice then names the retention among the
causes (`CHROME-487`).

**Creating one.** The creation row is derived from the list of kinds whose engine can actually be
instantiated. It never names a kind, and gains the next one for free (`CHROME-038`). The kinds come
in the order of the mockup: a document, a spreadsheet, then a whiteboard.

By a ruling of the owner of 2026-12-16, a creation button reads at 500 in a corner of 10 px
(`CHROME-624`). The open of a file and the More button of a row read in the muted ink. The account
button is 30 px tall and round (`CHROME-623`).

Picking a kind asks the Logic thread for a document. That thread mints the identifier and writes
the first state, and the launcher opens the document once the local store holds it (`BUS-047`).
There is no name prompt: the prompt is friction on every single creation, and the honest default is
an unnamed document.

A create that fails, or gets no answer in time, opens nothing. Its control shows idle again, and a
toast names the failure (`CHROME-592`), as a failed sign-in does (`CHROME-589`).

**Opening one from a file.** The same two steps in the other order. The file is read first, because
its header names the application, and only then is a path built and navigated to. So this screen
holds the gesture and owns none of its rules. The header read, the migration, the refusals and the
hand-off through the local snapshot store all belong to `ambre-spec-docfile.md section 4`.

One thing is shared rather than restated: the predicate that says which kinds have an engine. The
creation row offers those kinds and the file path refuses the others. A file cannot open a document the screen
would not have let the user create (`CHROME-038`).

**Naming, and why the default is nothing.**

| Rule | Reason |
|---|---|
| unnamed until the user renames | a stored placeholder is indistinguishable from a user who typed it, and "is this named yet" stops being answerable |
| no counter, such as a second document numbered two | counter state collides across offline devices, because each client holds its own decrypted list and no server has authority over a name |
| no kind word inside the name | the tile already carries the kind, and repeating it is what this design removes |
| a context with no tile composes at the point of use | the browser tab reads a name and a generic kind label together, composed on the spot and stored nowhere (`CHROME-043`) |

The generic label is the kind described plainly: a spreadsheet, a whiteboard, a document. It is
deliberately not the product name for that kind, which is what the tile carries.

**Code:** `crates/ambre-app/src/landing.rs` holds the overlay and the sign-in panel.
`crates/ambre-app/src/home/screen.rs` holds the home: the header, the navigation, the creation row, the
rows and their menu. `crates/ambre-app/src/doc_list.rs` holds the pure functions under them. They
are the order, the bands, the views, the search and its mark, the row menu and the owners asked.

`crates/ambre-app/src/keys_gate/view.rs` holds the unlock and the setup faces.
`crates/ambre-app/src/route.rs` holds the path mapping and the reload predicate.
`crates/ambre-app/src/launcher.rs` holds the switchboard closure that fills the list.
`crates/ambre-app/src/route_binding.rs` pauses the loop behind the overlay, and
`crates/ambre-app/src/tab_title.rs` keeps the tab title in step. `crates/ambre-core/src/doc_type.rs`
holds the kinds, their monograms, their generic labels and the creatable list. The style is
`crates/ambre-app/styles.css`.

---

## 3. SURFACE

| Trigger | Behaviour |
|---|---|
| a name is entered in the development panel | the session is established on the live threads, with no page reload (`CHROME-692`) |
| the identity provider button | the browser leaves for the provider and comes back signed in (`CHROME-095`, `CHROME-096`) |
| the recovery link of the unlock face | the recovery form; once it succeeds, the list of the account shows (`CHROME-133`, `CHROME-134`) |
| the recovery words are confirmed | the words leave the page and the view, and no reload shows them again (`CHROME-099`). The list of the new account shows (`CHROME-132`) |
| the recovery form is submitted | the words reach the Sync worker, and a refusal shows its own words: a mistyped word, a wrong count or a bad checksum (`CHROME-128`, `CHROME-130`) |
| the sign-out control | the session ends, and the sign-in panel shows over nothing of it (`CHROME-107`, `CHROME-108`) |
| the sign-out of a keys gate face | the session ends, and the sign-in panel shows (`CHROME-142`) |
| the passphrase entry of the avatar menu | the passphrase form; once the change lands, the form closes with a notice, and a refusal reads on the form (`CHROME-145`) |
| Retry on a listing that failed | the listing is asked again, under placeholder rows (`CHROME-590`) |
| a query is typed in the search field | the list keeps the documents whose name contains it, in their order and bands, and the count is announced (`CHROME-120`, `CHROME-123`) |
| a query answers nothing | a message says that no name contains it, and that the search reads the names alone (`CHROME-124`, `CHROME-521`) |
| `Ctrl+K` on the home | the focus moves to the search field (`CHROME-509`) |
| Escape in the search field | the query empties, and every document is listed again (`CHROME-125`) |
| a row is clicked | the document opens, in place or after a reload depending on its kind (`CHROME-690`, `CHROME-039`, `CHROME-083`) |
| a row is clicked with `Ctrl`, or with the middle button | the browser opens the document in a new tab (`CHROME-514`) |
| Shared with me in the navigation | the documents another member owns, with the role of the user (`CHROME-512`, `CHROME-513`) |
| a space under Murmure | Murmure opens on that space (`CHROME-524`) |
| New document in the Ambre menu | one entry per creatable kind, each under its generic label (`CHROME-508`) |
| a kind is picked | a document of that kind opens immediately, unnamed (`CHROME-510`, `CHROME-037`) |
| the open-a-file control is used | a picker accepts an `.ambre` file, and the document it carries opens -- in the application the file's own header names, not in the one the picker was clicked from. The rule and its refusals belong to `ambre-spec-docfile.md section 4`; what this screen owns is holding the gesture, because at the moment of picking no document is open and no engine is booted (`CHROME-510`, `DOCFILE-021`) |
| the More control of a row, a right click, a long press, `Shift+F10` | the row menu: Open, Open in a new tab, Rename, Delete or Leave, as the role allows (`CHROME-516`, `CHROME-518`, `CHROME-540`) |
| a row is renamed | the name turns into a field in place; the new name is sent, encrypted by the Sync thread, and the row updates (`SYNC-178`) |
| a row's delete is chosen | the row leaves the list with one press, and a toast offers Undo once the relay took it (`CHROME-657`, `CHROME-670`) |
| a row's leave is chosen | a modal names the document and asks; confirming sends the signed departure, and the row leaves once it is written (`CHROME-540`) |
| a document is open and renamed from its header | the same path as the row's rename (`CHROME-263`) |
| the home on a phone | a tab bar on the bottom edge, a creation button over it, rows of two lines (`CHROME-525`, `CHROME-526`, `CHROME-527`) |

These rows start from an answer, a peer or the browser, and from no act of the user.

| Event | Behaviour |
|---|---|
| the relay says that the account is deleted, here or from another device | the page locks, and the sign-in panel says that the account is deleted (`CHROME-683`) |
| the browser loads the site at its root | the overlay covers a frozen content surface, and the sign-in panel or the list appears (`CHROME-042`) |
| the server has not answered yet | a neutral placeholder, and no sign-in control that might be the wrong one (`CHROME-045`, `CHROME-563`) |
| a return this tab did not start | it is dropped, its address cleared, and the sign-in panel shows again (`CHROME-101`) |
| a return that carries an error, or one this tab did not start | the sign-in panel says that the sign-in did not finish (`CHROME-560`) |
| a kept session the relay refuses at boot | the sign-in panel says that the session on this device ended (`CHROME-561`) |
| a session the user ended on another device | the page locks, and the sign-in panel says who ended it and what stays (`CHROME-678`) |
| a relay out of reach at boot | the home says that it cannot reach the relay and tries again (`CHROME-562`) |
| a sign-in the relay refuses or does not answer | the panel names the failure, and its control shows idle (`CHROME-589`) |
| a provider account holds its keys | a passphrase field opens them, then the list appears (`CHROME-097`) |
| a provider account owes its keys, or the relay refuses it for that later | the setup: a passphrase, then the recovery words, shown once (`CHROME-098`, `CHROME-099`) |
| a setup passphrase the worker refuses as weak | the line under the fields says why, and a screen reader announces it (`CHROME-131`) |
| the list is empty | each kind, with the line that says what it makes, the open of a file and the line on encryption (`CHROME-519`) |
| the listing has not arrived | placeholder rows; the creation row already works (`CHROME-520`) |
| the first listing failed | a notice names the failure, with Retry (`CHROME-587`) |
| a listing failed once a list arrived | the list stays, and a toast names the failure (`CHROME-593`) |
| a create failed or got no answer | its control shows idle, and a toast names the failure (`CHROME-592`) |
| the listing dropped an entry it could not read | the other documents; the console names the dropped one (`CHROME-588`) |
| the list is shown | the documents, most recently written first, under the heading of their band (`CHROME-118`, `CHROME-119`) |
| a row of a document another member owns | Shared by and the owner's name, asked once per owner in the session (`CHROME-538`, `CHROME-539`) |
| the home loads | a space whose channels hold something past the read cursor shows one dot, with no count (`CHROME-541`, `CHROME-542`) |
| the creation row is shown | one control per creatable kind, each under its generic label, then the open of a file (`CHROME-510`) |
| the link goes down | the header shows the offline state; a row with no copy on this device needs the network; Rename, Delete and Leave wait (`CHROME-528` to `CHROME-530`) |
| the browser reports no network | the header shows the offline state; Rename, Delete and Leave wait (`CHROME-577`, `CHROME-578`) |
| the tab shows a page | the document's name and its generic kind label, or the product name on the home screen (`CHROME-043`) |

---

## 4. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The home screen is app-agnostic and lives in the launcher | a home screen per application | it lists documents of every kind, so one per application means every application maintains a list of the others' documents and a new kind has to be added to each. |
| The home screen is app-agnostic and lives in the launcher | one owned by whichever application shipped first | it would make one application's crate the owner of the others' entry point. Kept in the launcher, a new kind appears in the list by being creatable. |
| A new document is unnamed, with no prompt | a name prompt on create | naming is the one thing the user cannot do usefully before there is content, and asking is friction on every single creation. An unnamed document is a decidable state that a rename resolves whenever the user is ready. |
| A new document is unnamed, with no prompt | a generated default name | it is indistinguishable from a name the user chose, so nothing downstream can tell an unnamed document from a named one, and the user is left deleting a title rather than writing one. |
| A placeholder is rendered, never stored | writing the placeholder into the stored name | a stored placeholder is a name as far as every other layer can tell: the ciphertext holds it, the list shows it, and nothing can distinguish it from a deliberate title. Rendering it keeps the absence of a name a fact rather than a guess. |
| No counters in a default name | numbering new documents per kind | there is no server authority over names, and each device decrypts its own list, so two offline devices both create the same numbered name. Deletions then leave holes the counter never reclaims. |
| A cross-kind open reloads the page | swapping the view at run time | it means every view is always linked and always mountable. The booted view is a closed choice made at page load, and swapping a document inside it cannot change which view is mounted: a reload is honest and costs a session the worker rebuilds, while a push that leaves the wrong view mounted is a blank document. |
| The content surface is covered, never unmounted | unmounting the canvas while the home screen is shown | it destroys the GPU surface, the offscreen pair and the atlases, and rebuilding them is the slowest thing the client does. Covering it and pausing the loop costs a paused frame. |
| The row shows an icon, a name and a date | encrypted thumbnails on the rows | a preview of an end-to-end encrypted document is a whole pipeline: an offscreen render on save, an invalidation policy across peers, an extra encrypted object per document, and a decrypt of every image when the list loads. The gain over a tile and a name is cosmetic. |
| The list shows no content statistics | counts of cells, words or pages on the rows | a modification time, a role and a member count are routing metadata the server already holds in plaintext and hands over for free. A word count or a cell count is content, so it must be computed on the client and stored encrypted -- a second coherent object to maintain, for a number. |
| The worker exchanges the provider's code | the page posting the code and handing the tokens on | the answer to that exchange carries both tokens. Posted from the page, they would sit on the UI thread, which `SYNC-060` forbids. The page reads the code from its address and passes it on |
| The tab keeps the state it was handed | trusting the relay's check of the state | the relay knows it issued the state, not to whom. A third party starts a sign-in of their own and sends the link back to the person, who is then signed in as the third party. |
| The kind tile is a monogram | waiting for the icon pipeline before shipping the list | the icon pipeline does not exist, and a monogram is a tile of text that needs nothing. It is a stand-in and it is legible about being one. |
| The list orders by the last write | an order the user picks: by name, by kind, by creation | one order and no control is the smaller screen. A second order is a control, a stored choice and a second test of every band, for a list a search already narrows. |
| The list groups by the age of the last write | groups by kind | the tile already carries the kind. A group per kind splits the recency order: the last document written sits under every document of another kind. |
| The list groups by the age of the last write | groups by calendar day: today, yesterday | a calendar day needs the reader's time zone at every render, and a band that disagrees with the row's relative time reads as a bug. Elapsed time needs neither. |
| The list groups by the age of the last write | folders or tags | a folder name is content, so it is sealed and stored like a document name: a second encrypted object kept coherent across peers, for a list a query already narrows. |
| The search runs on the client | a search on the relay, over an index | the relay holds no name, by `ZK-001`. A blind index of names leaks the equality and the frequency of words, which is content. The client already holds every decrypted name of the list. |
| The search matches a substring, in any case | a fuzzy or subsequence match | the command palette rejected it first: three typed letters must list the rows that contain them, and one assertion falsifies that. |
| The search reads the name alone | the search also reads the content of each document | it opens and decrypts every document at each listing. The screen today decrypts one short name per row. |
| The home takes the header of an application | a header of its own, with labelled buttons for the account | a user learns two shells, and four buttons of equal weight hide the primary action. The avatar menu already answers who the user is (`ambre-spec-shell.md` section 2) |
| The list is rows | a grid of cards | a card without a preview repeats a row in three times the height, and a preview is content (the row on thumbnails above). A team scans a list faster |
| One creation control per kind above the list | one New button that opens a menu of the kinds | two clicks for the second task of the page. Three kinds fit one row, and the row gains the next kind as the menu would |
| The search filters the list in place | a popup of results, as the command palette | the list is already on screen. A popup hides it, and shows the same rows a second time |
| A rename and a delete sit in a row menu | text buttons on the row, revealed by a hover | a touch screen has no hover, and two buttons per row crowd a dense list (`ambre-spec-shell.md`, `CHROME-183`) |
| The navigation holds Shared with me | a filter by owner above the list | a filter is a control on every visit; a view is one press, and the navigation also carries Murmure |
| Every row stays in the page | a virtual list that renders the rows on screen alone | the find of the browser misses the rows off screen, and a screen reader announces a wrong count. `content-visibility` keeps most of the gain |
| A phone takes a tab bar on its bottom edge | the navigation column in a drawer from the side | a drawer hides the places behind a gesture. The thumb reaches the bottom edge first, as in Apple Pages and Google Drive |
| No kind takes the accent | the accent for the first kind | the accent marks the primary action and a warning. A kind on the accent reads as either |
| The page reads a secret field at its submission | a strength meter that updates as the person types | the estimator lives in the Sync worker (`ZK-036`). A meter on the page reads the passphrase at each keystroke, and a meter in the worker sends it there before the person chose it |
| The first sign-in with a provider creates the account | a sign-up form with an address and a password | the relay creates no account that no provider vouched for (`SRV-319`) |
| The recovery words show with Print alone | a Copy or a Download control | a clipboard syncs to other devices, and a download lands in a folder a backup sweeps. Each copy outlives the screen that shows the words once. Paper is offline |
| The person types back two words drawn at random | a tick that the words are written down | a tick proves nothing: a person ticks it with no copy made |
| The face carries a read-only user name field | the passphrase field alone | a password manager then files the passphrase under no account, or under the wrong one |
| One field takes the 24 recovery words | one field per word | a paste then fills one field, and the keyboard crosses one Tab stop, not 24 |

---

## 5. NOT BUILT, AND NOT YET RULED

* **The search folds case alone.** An accent stays a different letter, so a query without one does
  not find a name with one. `ambre-spec-find.md` leaves the fold of the suite open, and the list
  takes the palette's.
* **The bands never refresh.** As the relative time, a band is computed when the list or the query
  changes. A list left open for a day keeps a write of the day before in the past day.
* **Nothing rules on a refused development name.** The relay may refuse a name, and this screen
  states no behaviour for it.
* **The delete is optimistic and unrolled.** The row is removed as soon as the confirmation is
  taken, and a delete the server refuses leaves the list wrong until the next listing.
* **A relative time never refreshes.** It is computed when the row renders, so a list left open
  keeps saying five minutes ago.
* **The kinds that cannot be created are still routable.** A path naming a kind with no engine
  parses to a document route, and what the page then does is unstated.
* **No suggested title exists.** Deriving one from the first content -- a heading, a first cell -- is
  per kind and belongs to each application rather than here.

---

## 6. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| How a name is encrypted, and what the server sees of it | `ambre-spec-zero-knowledge.md`, `ambre-spec-sync.md` |
| The listing, rename, create and delete requests themselves | `ambre-spec-server.md` |
| What signing in establishes, and how a session is refreshed | `ambre-spec-session.md` |
| Inviting someone, and the trust step before the key is wrapped | `ambre-spec-key-verification.md` |
| The shell, the modal and the toasts the home screen is built from | `ambre-spec-chrome.md` |
| Why the modal traps focus, and what a screen reader is told | `ambre-spec-accessibility.md` |
| What a narrow window changes | `ambre-spec-adaptive-layout.md` |
| What a paused frame loop holds, and what a resume costs | `ambre-spec-frame.md` |
| What happens after the document is open | each application's feature documents |
