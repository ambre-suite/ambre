# AMBRE -- FEATURE: USER SETTINGS

**Type:** Horizontal (framework)

> The choices one user makes for themselves, kept in one sealed document that follows them from
> device to device. A theme or a panel docked to the left on the laptop holds on the phone. The
> relay reads none of them.

This document owns the settings document and the key that seals it. It also owns where the relay
keeps it, how two devices merge their changes, and what a page shows before the unlock. What each
setting does is the rule of the document that owns its section.

---

## 1. CONTRACT

The only mandatory read. Grammar and status values are normative in `ambre-spec-template.md`. The
prefix is `SETTINGS`, and it belongs to this document alone.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `SETTINGS-001` | `INV` | The settings of a user MUST live in one document whose only member is that user. | this spec section 3, the store; `ambre-spec-membership.md` | `ambre_server::routes::tests::handler_tests::the_settings_document_takes_no_member_and_is_never_listed` -- the invite answers 409; `ambre_logic::settings_flow::tests::a_delta_of_the_user_moves_the_view_and_another_users_does_not` -- another user's delta changes nothing | none | verified |
| `SETTINGS-002` | `INV` | The relay MUST hold at most one settings document per user. | this spec section 3, the store | `ambre_server::routes::tests::handler_tests::an_account_holds_one_settings_document` -- a second claim stores nothing | none | verified |
| `SETTINGS-003` | `INV` | Each setting MUST belong to exactly one section, and each section to one owning document. | this spec section 3, the catalogue | `ambre_client_core::settings::tests::each_setting_belongs_to_one_section_under_one_key` | none | verified |
| `SETTINGS-004` | `INV` | A setting MUST be one last-writer-wins entry, keyed by what it configures. | this spec section 3, the merge | `ambre_logic::settings::tests::two_devices_converge_after_writing_apart` | none | verified |
| `SETTINGS-005` | `INV` | The settings document MUST stay pinned while its user is signed in. | this spec section 3, the store; `RESID-003` | structural -- the Logic thread holds the settings session beside the document table that residency evicts, and no eviction reads it | none | verified |
| `SETTINGS-006` | `INV` | The settings document MUST stay within its byte budget. | this spec section 3, the store; `ambre-spec-budgets.md section 6` | `ambre_logic::settings::tests::the_whole_catalogue_stays_within_its_byte_budget` -- every setting of the catalogue at its longest word; `ambre_logic::settings::tests::a_thousand_muted_and_hidden_channels_stay_within_the_byte_budget` -- the entries of a thousand channels; `ambre_logic::settings::tests::a_full_share_of_inviter_pins_stays_within_the_byte_budget` -- the pins of 500 documents | none | verified |
| `SETTINGS-009` | `CONC` | Two devices signing in for the first time at once MUST converge on one settings document. | this spec section 3, the store; `SETTINGS-002` | `ambre_server::routes::tests::handler_tests::two_first_claims_at_once_converge_on_one_document` | none | verified |
| `SETTINGS-016` | `CONC` | Two devices that change one setting, one of them offline, MUST converge on one value once both reach the relay. | this spec section 3, the merge; `ambre-spec-delta-order.md` | `ambre_logic::settings::tests::two_devices_converge_after_writing_apart`; `ambre_belt::settings::tests::a_theme_changed_offline_leaves_later_and_outlives_a_sign_out` -- browser tier, a theme changed offline shows on the other device once the socket is back | none | verified |
| `SETTINGS-017` | `INV` | The key of the settings document MUST be wrapped for the exchange key of its user, as the key of any document. | this spec section 3, the key; `ambre-spec-membership.md section 3` | `ambre_sync::settings::tests::an_account_with_none_claims_one_and_opens_the_relay_answer` -- the self-wrap of the creation rides the claim | none | verified |
| `SETTINGS-045` | `INV` | Every device of the user MUST open the settings key from its first self-wrap, after a recovery too. | this spec section 3, the key; `SETTINGS-017`; `ambre-spec-zero-knowledge.md`, `ZK-009`, `ZK-043`; `ambre-spec-session.md`, `SRV-030`; `ambre-spec-sync.md`, `SYNC-249` | `ambre_sync::settings::tests::the_settings_self_wrap_opens_under_the_key_a_recovery_derives` -- the words of the account derive the registered exchange key and open the copy, and another seed opens nothing; `ambre_server::routes::tests::handler_tests::store_master_keys_is_first_time_only` -- the relay writes the exchange key of an account once, database tier | none | verified |
| `SETTINGS-018` | `INV` | The settings document MUST declare its kind inside its sealed content. | this spec section 3, the store | `ambre_logic::settings::tests::a_created_document_names_its_kind_in_its_first_delta`; `ambre_logic::settings_flow::tests::a_burst_of_changes_leaves_as_one_delta_after_the_delay` -- the first delta names the kind | none | verified |
| `SETTINGS-019` | `INV` | Every setting MUST declare a default value. | this spec section 3, the catalogue | type-level -- `SettingValue` requires `Default`, and `Setting::read` falls back on it | none | verified |
| `SETTINGS-020` | `INV` | A setting whose meaning or type changes MUST take a new key, and never reuse the old one. | this spec section 3, the catalogue | `ambre_client_core::settings::tests::every_released_key_keeps_its_section_and_its_name` | none | verified |
| `SETTINGS-021` | `INV` | A setting whose stored value a client cannot decode MUST read as its default on that client. | this spec section 3, the merge | `ambre_client_core::settings::tests::an_absent_or_unknown_word_reads_as_the_default`; `ambre_logic::settings::tests::an_unknown_setting_survives_an_older_client`; `ambre_logic::settings::tests::an_unknown_channel_word_reads_as_unset_and_survives` -- an entry per channel too | none | verified |
| `SETTINGS-022` | `INV` | The width of the context panel MUST stay on the device, outside the settings document. | this spec section 3, the catalogue | `ambre_client_core::settings::tests::every_released_key_keeps_its_section_and_its_name` -- the frozen catalogue holds no width | none | verified |
| `SETTINGS-023` | `INV` | The theme MUST be a setting of the account. | this spec section 3, the catalogue; `ambre-spec-design-tokens.md section 2` | `ambre_client_core::settings::tests::every_released_key_keeps_its_section_and_its_name` | none | verified |
| `SETTINGS-024` | `INV` | The interface language MUST be a setting of the account. | this spec section 3, the catalogue; `ambre-spec-locale.md section 3` | `ambre_client_core::settings::tests::every_released_key_keeps_its_section_and_its_name` | none | verified |
| `SETTINGS-056` | `INV` | The ruler of Prose MUST be a setting of the account, hidden by default. | this spec section 3, the catalogue; `features/ambre-spec-prose-ruler.md`, `PROSE-UI-307` | `ambre_client_core::settings::tests::every_released_key_keeps_its_section_and_its_name`; `ambre_client_core::settings::tests::an_absent_or_unknown_word_reads_as_the_default` -- an absent or unknown word reads as hidden | none | verified |
| `SETTINGS-069` | `INV` | The snap of Toile MUST be a setting of the account, off by default. | this spec section 3, the catalogue; `3-Toile/features/ambre-spec-toile-viewport.md`, `TOILE-UI-434` | `ambre_client_core::settings::tests::every_released_key_keeps_its_section_and_its_name`; `ambre_client_core::settings::tests::an_absent_or_unknown_word_reads_as_the_default` -- an absent or unknown word reads as off; `ambre_logic::settings::tests::the_snap_of_toile_follows_the_account_to_another_device`; `ambre_app::shell::toile_snap::tests::the_snap_follows_the_account` -- wasm tier, a press reaches the account; `ambre_toile::ui::view::driver::view_tests::the_view_adopts_the_snap_the_account_keeps` | none | verified |
| `SETTINGS-070` | `INV` | The formatting marks of Prose MUST be a setting of the account, hidden by default. | this spec section 3, the catalogue; `features/ambre-spec-prose-formatting-marks.md`, `PROSE-UI-443` | `ambre_client_core::settings::tests::every_released_key_keeps_its_section_and_its_name`; `ambre_client_core::settings::tests::an_absent_or_unknown_word_reads_as_the_default` -- an absent or unknown word reads as hidden | none | verified |
| `SETTINGS-081` | `INV` | The form of the punctuation typed in Prose MUST be a setting of the account, typographic by default. | this spec section 3, the catalogue; `features/ambre-spec-prose-typographic-punctuation.md`, `PROSE-FEAT-473` | `ambre_client_core::settings::tests::every_released_key_keeps_its_section_and_its_name`; `ambre_client_core::settings::tests::an_absent_or_unknown_word_reads_as_the_default` -- an absent or unknown word reads as typographic | none | verified |
| `SETTINGS-083` | `INV` | The mark of a deletion that began MUST be a setting of the account, absent by default. | this spec section 3, the catalogue; `ambre-spec-launcher.md`, `CHROME-682` | `ambre_client_core::settings::tests::every_released_key_keeps_its_section_and_its_name` | none | verified |
| `SETTINGS-085` | `INV` | The last sixteen special characters inserted in Prose MUST be a setting of the account, and no device keeps them outside it. | this spec section 3, the catalogue; `features/ambre-spec-prose-special-characters.md`, `PROSE-UI-731` | `ambre_client_core::settings::tests::every_released_key_keeps_its_section_and_its_name`; `ambre_client_core::signs::tests::the_latest_sign_comes_first_and_the_oldest_leaves`; `::the_word_gives_the_signs_back`; `ambre_app::shell::prose_status::tests::the_last_signs_follow_the_account` -- wasm tier, the store of the browser gains no word; `ambre_app::shell::prose_sign::the_picker_opens_again_on_the_signs_just_used` -- wasm tier | none | verified |
| `SETTINGS-044` | `INV` | Every command and property title MUST carry its words in each interface language that ships. | this spec section 3, the catalogue | type-level -- `ambre_commands::TitleWords` holds one field per language, so a table that omits one does not compile; `ambre_commands::tests::a_table_names_each_missing_part_of_a_description` -- a blank language is a defect | none | verified |
| `SETTINGS-074` | `INV` | Every French word of the interface MUST come from the catalogue `fr.po`, under its English words. | this spec section 3, the catalogue of words; `SETTINGS-044` | type-level -- `ambre_commands::tr!`, `trf!`, `trn!` and `words!` read the French from the catalogue at compile time, so a word with no French does not compile; `ambre_commands::catalogue::tests::the_catalogue_reads_every_form_of_an_entry`; `ambre_commands::catalogue::tests::a_key_held_twice_and_an_unknown_line_are_refused`; `ambre_commands::catalogue::tests::the_french_must_name_the_values_of_the_english`; `ambre_commands::locale::tests::a_counted_sentence_reads_its_plural_from_the_catalogue` | none | verified |
| `SETTINGS-076` | `INV` | The catalogue MUST hold no entry that no word of the interface reads, and no word in the two-language form. | this spec section 3, the catalogue of words | ci-gate -- `just po-check` runs `scripts/po_catalogue.py`, which `scripts/test_po_catalogue.py` holds | none | verified |
| `SETTINGS-084` | `INV` | A constant that holds words of the interface MUST read them from the catalogue. | this spec section 3, the catalogue of words; `SETTINGS-074` | ci-gate -- `just po-check` runs `scripts/po_catalogue.py`, which `scripts/test_po_catalogue.py` holds | none | verified |
| `SETTINGS-025` | `INV` | The side of the context panel MUST be a setting of the account. | this spec section 3, the catalogue | `ambre_client_core::settings::tests::every_released_key_keeps_its_section_and_its_name` | none | verified |
| `SETTINGS-026` | `INV` | The fold of the context panel MUST be a setting of the account, one value per application. | this spec section 3, the catalogue | `ambre_client_core::settings::tests::every_released_key_keeps_its_section_and_its_name` | none | verified |
| `SETTINGS-027` | `INV` | The number convention of a reader and their own locale MUST be settings of the account. | this spec section 3, the catalogue; `ambre-spec-locale.md section 3` | `ambre_client_core::settings::tests::every_released_key_keeps_its_section_and_its_name` | none | verified |
| `SETTINGS-071` | `INV` | The personal dictionary MUST be a setting of the account, one entry per word in the Prose section, so two devices that add two words apart keep both. | this spec section 3, the catalogue; `features/ambre-spec-prose-spell-check.md`, `PROSE-FEAT-043` | `ambre_client_core::dictionary::tests::each_word_takes_its_own_key_under_a_frozen_prefix`; `ambre_logic::settings::tests::two_devices_that_add_two_words_apart_keep_both` -- and a word removed on one device and kept on the other converges on one state; `ambre_logic::settings::tests::held_changes_keep_one_entry_per_word` -- an add then a remove of one word hold one change; `ambre_logic::dispatch::tests::add_to_dictionary_writes_the_word_into_the_settings_and_clears_every_document` -- the add from the page menu lands there, and no sync command names the word | none | verified |
| `SETTINGS-072` | `INV` | The personal dictionary MUST hold at most 1 000 words. An add past that count MUST change nothing. | this spec section 3, the catalogue; `SETTINGS-006` | `ambre_client_core::dictionary::tests::an_add_past_the_cap_changes_nothing`; `ambre_logic::settings::tests::a_full_personal_dictionary_stays_within_the_byte_budget` | none | verified |
| `SETTINGS-068` | `INV` | The notification level and the sidebar visibility of each channel MUST be settings of the account, one entry per channel in the Murmure section. | this spec section 3, the catalogue; `5-Murmure/features/ambre-spec-murmure-sidebar.md section 3`, mute and hide | `ambre_client_core::channel_settings::tests::each_channel_entry_takes_its_own_key_under_a_frozen_prefix` -- one key per channel under a frozen prefix, which no static key of the section starts with; `ambre_logic::settings::tests::two_devices_that_mute_and_hide_two_channels_apart_keep_both`; `ambre_logic::settings::tests::a_thousand_muted_and_hidden_channels_stay_within_the_byte_budget` | none | verified |
| `SETTINGS-059` | `INV` | The held changes MUST number at most one per setting of the catalogue, the later change of a setting replacing the earlier. | this spec section 3, a change before the name; `SETTINGS-004` | `ambre_logic::settings::tests::held_changes_keep_one_entry_per_setting_in_the_order_of_the_last` -- every setting changed fifty times leaves one entry each, in the order of the last change; `ambre_logic::settings::tests::held_changes_keep_one_entry_per_channel_and_kind` -- one entry per channel and kind | none | verified |
| `SETTINGS-028` | `INV` | The boot hint MUST carry the theme and the interface language, and no other setting. | this spec section 3, the boot | type-level -- `BootHint` holds the theme and the interface language alone | none | verified |

### 1.2 Open the settings on a device

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `SETTINGS-007` | `POST` | A client that unlocks its account MUST ask the relay for its settings document and open it like any document. | this spec section 3, the store | `ambre_sync::settings::tests::a_known_settings_document_is_opened_without_a_claim`; `ambre_logic::settings_flow::tests::the_named_settings_document_opens_and_the_view_reads_the_defaults` | none | verified |
| `SETTINGS-008` | `POST` | A user with no settings document MUST get one at the first unlock. | this spec section 3, the store | `ambre_sync::settings::tests::an_account_with_none_claims_one_and_opens_the_relay_answer`; `ambre_server::routes::tests::handler_tests::an_account_holds_one_settings_document` | none | verified |
| `SETTINGS-010` | `POST` | Until the settings document is loaded, every setting the boot hint does not carry MUST read as its default. | this spec section 3, the boot | `ambre_client_core::settings::tests::an_absent_or_unknown_word_reads_as_the_default`; `ambre_logic::settings_flow::tests::the_named_settings_document_opens_and_the_view_reads_the_defaults` | none | verified |
| `SETTINGS-029` | `POST` | Once the settings document is loaded, the client MUST write the boot hint from it. | this spec section 3, the boot | `ambre_app::switchboard::tests::the_settings_of_the_account_reach_the_page_as_one_effect` -- each settings change calls for the effect that writes the hint; `ambre_app::platform::browser::tests::the_boot_hint_reads_back_from_the_storage_and_a_sign_out_deletes_it` -- wasm tier, the written hint reads back | none | verified |
| `SETTINGS-011` | `FRAME` | Opening the settings MUST NOT hold back the open of another document. | this spec section 3, the store | `ambre_logic::settings_flow::tests::the_settings_open_holds_back_no_other_open` | none | verified |
| `SETTINGS-030` | `FAIL` | Given a settings document whose sealed kind is not the settings kind, the client MUST refuse it, write nothing into it and keep the defaults. | this spec section 3, the store; `SETTINGS-018` | `ambre_logic::settings::tests::a_document_with_no_settings_marker_takes_no_write` | none | verified |
| `SETTINGS-067` | `FAIL` | Given a settings document whose log binds a member other than its user, revoked or not, the client MUST refuse to open it and keep the defaults. | this spec section 3, the store; `SETTINGS-001`; `audits/security-preaudit-workspace-2026-12-17.md`, finding `W711` | `ambre_sync::updates::tests::an_open_is_alone_only_while_the_log_binds_its_user_alone` -- the creation and its seal open alone, an invite after them does not, and an unanchored log never does; structural -- the open of a settings document that is not alone fails as `KeyUnsigned` before any key is installed | none | verified |
| `SETTINGS-066` | `FAIL` | Given a session identity that lands while the settings document holds nothing and the replay of the relay is not in, the client MUST write no marker and send nothing until that replay is in. | this spec section 3, the store; `SETTINGS-030` | `ambre_logic::settings_flow::tests::an_identity_before_the_content_claims_no_document_the_relay_named` -- a workbook the relay names reads as foreign once its content lands, and nothing is sent into it | none | verified |
| `SETTINGS-031` | `FAIL` | Given a device that already opened the settings document of its user, a relay answer naming another one MUST be refused, and the device MUST keep the one it opened. | this spec section 3, the store; `SETTINGS-002` | `ambre_logic::settings_flow::tests::the_kept_settings_document_opens_and_another_relay_answer_is_refused` -- the relay answer waits for the store, and the kept document opens whichever answer comes first; `ambre_logic::persistence::tests::a_kept_settings_document_outlives_the_page_and_is_never_replaced` -- wasm tier, the kept name reads back on a later page and a second one never replaces it | none | verified |
| `SETTINGS-040` | `FAIL` | Given a second settings document named in one session, the client MUST refuse it and keep the one it opened. | this spec section 3, the store; `SETTINGS-031` | `ambre_logic::settings_flow::tests::a_second_settings_document_named_in_a_session_is_refused` | none | verified |
| `SETTINGS-050` | `FAIL` | Given a second settings document named in one session, the client MUST show its user an error toast that names the refusal and what to do, in the interface language. | this spec section 3, the store; `SETTINGS-040`; `ambre-spec-chrome.md` | `ambre_logic::settings_flow::tests::a_refused_settings_document_warns_the_user` -- the refusal reaches the view as a warning, and the kept document named again raises none; `ambre_app::switchboard::tests::a_refused_settings_document_raises_an_error_toast_in_the_page_language` -- one announced error toast, in English and in French | none | verified |

### 1.3 Boot a page before the unlock

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `SETTINGS-032` | `POST` | A page with a boot hint MUST boot in the theme the hint names. | this spec section 3, the boot | `ambre_app::platform::browser::tests::a_page_boots_in_the_theme_of_the_stored_boot_hint` -- wasm tier; `ambre_app::settings_view::tests::a_page_boots_in_the_theme_of_its_boot_hint` | none | verified |
| `SETTINGS-033` | `POST` | A page with a boot hint MUST boot in the interface language the hint names. | this spec section 3, the boot | `ambre_app::platform::browser::tests::a_page_boots_in_the_language_of_the_stored_boot_hint` -- wasm tier; `ambre_app::settings_view::tests::a_page_boots_in_the_language_of_its_boot_hint`; `ambre_chrome::language::tests::a_french_tag_of_any_region_shows_french`; `ambre_chrome::language::tests::a_tag_of_none_takes_the_browser_language` | none | verified |
| `SETTINGS-055` | `FRAME` | Until the settings document is loaded from its local copy or the relay, the client MUST NOT hand the view a setting, so the page keeps the theme and the language of its boot hint and the hint is not rewritten. | this spec section 3, the boot; `SETTINGS-010`; `SETTINGS-029` | `ambre_logic::settings_flow::tests::the_view_keeps_the_boot_hint_until_the_local_copy_lands` -- the empty document hands the view nothing, and the copy shows once it lands | none | verified |
| `SETTINGS-034` | `FRAME` | Reading the boot hint MUST NOT wait on the network, on a key or on the local store. | this spec section 3, the boot | structural -- the page reads the hint through the synchronous local storage, before the first frame and before any wait | none | verified |
| `SETTINGS-064` | `POST` | Once a session holds, the client MUST send a language picked before it as one change of the interface language. | this spec section 3, the boot; `SETTINGS-028`; `SETTINGS-058`; `ambre-spec-launcher.md`, `CHROME-571` | `ambre_app::before_home::tests::a_pick_before_the_session_joins_the_settings_and_a_written_hint_does_not` -- wasm tier, a pick leaves as one change once, and a sign-out drops a pick | none | verified |
| `SETTINGS-065` | `FRAME` | The client MUST NOT send a boot hint it wrote back itself as a change of the interface language. | this spec section 3, the boot; `SETTINGS-064`; `SETTINGS-029` | `ambre_app::before_home::tests::a_pick_before_the_session_joins_the_settings_and_a_written_hint_does_not` -- wasm tier, a hint written back with no pick leaves no change | none | verified |
| `SETTINGS-042` | `POST` | A pick in the language picker of the settings dialog MUST change the interface language of the page and of the account. | this spec section 3, the catalogue; `ambre-spec-locale.md section 3`; `CHROME-313` | `ambre_app::shell::settings_dialog::tests::the_settings_dialog_picks_the_interface_language` -- wasm tier, the French option writes `fr` | none | verified |
| `SETTINGS-077` | `POST` | The language picker of the settings dialog MUST offer the language of the browser, then each language that ships. | this spec section 3, the interface language; `SETTINGS-042` | `ambre_app::shell::settings_dialog::tests::the_settings_dialog_offers_the_language_of_the_browser` -- wasm tier, three options, the first names the browser; `ambre_chrome::language::tests::the_choices_list_the_browser_then_each_language` | none | verified |
| `SETTINGS-078` | `POST` | A pick of the language of the browser MUST store a tag of none, so each boot of each device follows its browser. | this spec section 3, the interface language; `SETTINGS-024`; `SETTINGS-033` | `ambre_app::shell::settings_dialog::tests::the_settings_dialog_offers_the_language_of_the_browser` -- wasm tier, the pick writes no tag to the account and to the boot hint; `ambre_chrome::language::tests::a_choice_stores_its_tag_and_reads_it_back` | none | verified |
| `SETTINGS-079` | `POST` | A stored tag of none MUST show the language of the browser as the choice of the picker, never the language it resolves to. | this spec section 3, the interface language | `ambre_chrome::language::tests::a_choice_stores_its_tag_and_reads_it_back`; `ambre_app::shell::settings_dialog::tests::the_settings_dialog_offers_the_language_of_the_browser` -- wasm tier, a hint of no tag marks the browser | none | verified |
| `SETTINGS-043` | `POST` | A new interface language MUST redraw every label that reads it, with no reload. | this spec section 3, the boot | `ambre_chrome::language::tests::a_label_read_in_a_reactive_scope_follows_a_new_language` | none | verified |
| `SETTINGS-047` | `POST` | A word of the Prose chrome MUST show in the interface language of the page. | this spec section 3, the interface language | `ambre_prose::ui::slash::language_tests::the_slash_menu_reads_and_finds_its_items_in_the_interface_language` | none | verified |
| `SETTINGS-048` | `POST` | A change of the interface language MUST show every word in the new language, the titles at once and the rest from the next load of the page. | this spec section 3, the interface language; `SETTINGS-035` | `ambre_logic::settings_flow::tests::a_language_change_reloads_the_page_after_its_copy` -- the reload follows its copy; `ambre_app::local_store::tests::the_page_reloads_once_the_copy_before_the_reload_landed` -- wasm tier, no reload while a write is in flight; `ambre_app::shell::settings_dialog::tests::the_settings_dialog_picks_the_interface_language` -- wasm tier, the pick writes the boot hint first | none | verified |
| `SETTINGS-075` | `POST` | A sentence that counts MUST take the plural form its language gives the count. | this spec section 3, the catalogue of words | `ambre_commands::locale::tests::a_count_picks_the_plural_form_of_each_language`; `ambre_commands::locale::tests::a_counted_sentence_reads_its_plural_from_the_catalogue`; `ambre_commands::catalogue::tests::the_catalogue_reads_every_form_of_an_entry`; `ambre_commands::catalogue::tests::a_catalogue_with_another_plural_rule_is_refused` | none | verified |
| `SETTINGS-049` | `POST` | After a reload, the page MUST keep the interface language of its local copy over an earlier one the relay replays. | this spec section 3, the interface language; `SETTINGS-035` | `ambre_logic::settings_flow::tests::the_reloaded_page_keeps_the_language_of_its_copy_over_the_replay` | none | verified |
| `SETTINGS-051` | `POST` | A word of the Trame chrome MUST show in the interface language of the page. | this spec section 3, the interface language | `ambre_trame::ui::locale::tests::the_locale_notice_reads_the_interface_language`; `ambre_trame::message::event::vocabulary::tests::a_refusal_reads_the_interface_language` | none | verified |
| `SETTINGS-052` | `POST` | A word of the Toile chrome MUST show in the interface language of the page. | this spec section 3, the interface language | `ambre_toile::ui::a11y::tests::a_board_announces_its_selection_in_the_interface_language` | none | verified |
| `SETTINGS-053` | `POST` | A word of the Murmure chrome MUST show in the interface language of the page. | this spec section 3, the interface language | `ambre_murmure::ui::sidebar::entries::tests::the_phone_tabs_and_the_notices_read_the_interface_language`; `ambre_murmure::ui::emoji::tests::the_picker_names_and_finds_each_emoji_in_the_interface_language` | none | verified |
| `SETTINGS-054` | `POST` | A word of the shell and of the shared chrome MUST show in the interface language of the page. | this spec section 3, the interface language | `ambre_app::doc_list::tests::the_band_headings_read_the_interface_language`; `ambre_chrome::color::tests::the_swatches_name_their_colour_in_the_interface_language`; `ambre_app::switchboard::tests::a_sync_warning_reads_the_interface_language`; `ambre_commands::failure::tests::a_failure_reads_the_interface_language`; `ambre_commands::interop::tests::a_report_and_a_failure_read_the_interface_language` | none | verified |

### 1.4 Change a setting

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `SETTINGS-012` | `POST` | A change MUST reach every other signed-in device of the user as a delta of the settings document. | this spec section 3, the merge | `ambre_logic::settings::tests::a_change_reaches_the_other_device_as_one_delta`; `ambre_logic::settings_flow::tests::a_burst_of_changes_leaves_as_one_delta_after_the_delay` -- a second device takes the delta | none | verified |
| `SETTINGS-041` | `POST` | Once the settings document answers, the side and the fold of the context panel MUST follow the account on every device. | this spec section 3, the catalogue; `SETTINGS-025`; `SETTINGS-026` | `ambre_app::shell::panel::tests::the_side_and_the_fold_follow_the_account` -- wasm tier, the account moves the panel, a change of the person reaches it, and no value of the account is written back; `ambre_app::shell::settings_dialog::tests::the_settings_dialog_sets_the_side_of_the_panel` -- wasm tier, a press on the side docks the panel and writes the account; `ambre_belt::settings::tests::the_settings_follow_the_account_across_two_devices` -- browser tier, the fold across two devices of one account | none | verified |
| `SETTINGS-080` | `POST` | A change of a setting the page binds to the account MUST reach the account when the person makes it before the account answers. The bound settings are the side and the fold of the context panel, the fold of the Murmure sidebar, the ruler and the formatting marks of Prose, and the snap of Toile. | this spec section 3, a change before the name; `SETTINGS-058`; `SETTINGS-063` | `ambre_app::shell::panel::tests::the_side_and_the_fold_follow_the_account`; `ambre_app::shell::panel::tests::the_sidebar_fold_follows_the_account`; `ambre_app::shell::prose_status::tests::the_ruler_follows_the_account`; `ambre_app::shell::prose_status::tests::the_formatting_marks_follow_the_account`; `ambre_app::shell::toile_snap::tests::the_snap_follows_the_account` -- wasm tier, each change leaves with no answer of the account yet, and the boot writes nothing | none | verified |
| `SETTINGS-057` | `POST` | On a page with a context panel, a pick in the side control of the settings dialog MUST dock the panel to that side and write the side to the account. | this spec section 3, the catalogue; `SETTINGS-041`; `CHROME-313` | `ambre_app::shell::settings_dialog::tests::the_settings_dialog_sets_the_side_of_the_panel` -- wasm tier, a press on the left segment docks the panel left, checks the segment and sends one change of the side; `ambre_app::shell::settings_dialog::tests::a_page_with_no_panel_shows_no_side_control` -- wasm tier | none | verified |
| `SETTINGS-082` | `POST` | A pick in the punctuation control of the settings dialog MUST write the account, and each open Prose document MUST follow. | this spec section 3, the catalogue; `SETTINGS-081`; `CHROME-313` | `ambre_app::shell::settings_dialog::tests::the_settings_dialog_sets_the_typed_punctuation` -- wasm tier, a press on the second segment checks it and sends one change; `ambre_logic::settings_flow::tests::the_typed_punctuation_reaches_each_open_prose_document` -- an open document, and one opened after | none | verified |
| `SETTINGS-086` | `POST` | The special characters inserted before the account answers MUST go before the ones it holds, and reach the account. | this spec section 3, a change before the name; `SETTINGS-085` | `ambre_app::shell::prose_status::tests::the_last_signs_follow_the_account` -- wasm tier; `ambre_client_core::signs::tests::the_signs_of_the_page_come_before_those_of_the_account` | none | verified |
| `SETTINGS-073` | `POST` | The Personal dictionary section of the settings dialog MUST list the words of the account in alphabetical order, and a press on the remove of a word MUST send the removal of that word alone. | this spec section 3, the catalogue; `CHROME-313` | `ambre_app::shell::settings_dialog::tests::the_settings_dialog_lists_the_personal_dictionary_and_removes_a_word` -- wasm tier | none | verified |
| `SETTINGS-046` | `POST` | A change of the interface language MUST reach the boot hint of every other signed-in device of the user. | this spec section 3, the boot; `SETTINGS-024`; `SETTINGS-037` | `ambre_belt::settings::tests::the_settings_follow_the_account_across_two_devices` -- browser tier, two devices of one account, one way and back, the language picked in the avatar menu | none | verified |
| `SETTINGS-035` | `POST` | A change made while the socket is down MUST reach the relay once the socket is back. | this spec section 3, the merge; `RESID-019` | `ambre_logic::settings_flow::tests::a_change_made_while_the_socket_is_down_leaves_once_it_is_back` -- in the page, the change past the last echo leaves again; `ambre_logic::settings_flow::tests::a_change_left_offline_by_an_earlier_page_leaves_at_the_next_open` -- after a reload, the local copy sends it under the nonce of its session once the replay is in | none | verified |
| `SETTINGS-036` | `POST` | Changes made within one coalescing delay MUST leave the device as one delta. | this spec section 3, the budget; `ambre-spec-budgets.md section 8` | `ambre_logic::settings::tests::a_burst_of_writes_leaves_as_one_delta`; `ambre_logic::settings_flow::tests::a_burst_of_changes_leaves_as_one_delta_after_the_delay` | none | verified |
| `SETTINGS-037` | `POST` | A change of the theme or of the interface language MUST rewrite the boot hint of the device. | this spec section 3, the boot | `ambre_app::switchboard::tests::the_settings_of_the_account_reach_the_page_as_one_effect`; `ambre_app::platform::browser::tests::the_boot_hint_reads_back_from_the_storage_and_a_sign_out_deletes_it` -- wasm tier, a later hint replaces the first | none | verified |
| `SETTINGS-058` | `POST` | A change made before the relay names the settings document MUST be held, and written into the document once it opens, in the order the user made it. | this spec section 3, a change before the name; `SETTINGS-012` | `ambre_logic::settings_flow::tests::a_change_before_the_name_leaves_in_the_first_delta_after` -- three changes before the name leave in the first delta after the identity, and a second device reads them | none | verified |
| `SETTINGS-060` | `FRAME` | Before the settings document opens, a held change MUST NOT reach the local store or the relay. | this spec section 3, a change before the name; `RESID-025`; `ZK-054` | `ambre_logic::settings_flow::tests::a_change_before_the_name_leaves_in_the_first_delta_after` -- neither Sync nor the store receives a command before the name; `ambre_belt::settings::tests::a_theme_changed_offline_leaves_later_and_outlives_a_sign_out` -- browser tier, another device keeps its theme until the socket is back | none | verified |
| `SETTINGS-063` | `POST` | Once the settings document is loaded, the view MUST show each change still held over the value the document stores. | this spec section 3, a change before the name; `SETTINGS-055` | `ambre_logic::settings_flow::tests::a_change_before_the_name_leaves_in_the_first_delta_after` -- a light theme held before the name shows over the dark theme of the local copy; `ambre_logic::settings_flow::tests::a_change_before_the_identity_shows_at_once_and_lands_after`; `ambre_belt::settings::tests::a_theme_changed_offline_leaves_later_and_outlives_a_sign_out` -- browser tier, the theme a person presses with no socket shows at once | none | verified |
| `SETTINGS-062` | `POST` | A change of the interface language MUST reload the page only once a local copy that holds it is written. | this spec section 3, a change before the name; `SETTINGS-048` | `ambre_logic::settings_flow::tests::a_held_language_change_reloads_once_the_copy_holds_it` -- no reload before the identity, then one reload after a copy that holds the language; `ambre_logic::settings_flow::tests::a_language_change_reloads_the_page_after_its_copy` | none | verified |
| `SETTINGS-013` | `FRAME` | Changing a setting MUST NOT change a setting of another section. | this spec section 3, the catalogue; `SETTINGS-003` | `ambre_logic::settings::tests::a_write_changes_no_other_section` | none | verified |
| `SETTINGS-038` | `FRAME` | Changing a setting MUST NOT remove or rewrite a setting the client does not know. | this spec section 3, the merge; `SETTINGS-021` | `ambre_logic::settings::tests::an_unknown_setting_survives_an_older_client`; `ambre_logic::settings::tests::an_unknown_channel_word_reads_as_unset_and_survives` -- a channel write keeps it | none | verified |

### 1.5 Sign out

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `SETTINGS-014` | `POST` | Signing out MUST delete the local copy of the settings document. | this spec section 3, the store; `ambre-spec-residency.md` | `ambre_logic::settings_flow::tests::signing_out_erases_the_local_copy_of_the_settings` -- the sign-out hands the store the erase of the copy | none | verified |
| `SETTINGS-039` | `POST` | Signing out MUST delete the boot hint. | this spec section 3, the boot | `ambre_app::platform::browser::tests::the_boot_hint_reads_back_from_the_storage_and_a_sign_out_deletes_it` -- wasm tier, the delete leaves no hint; `ambre_belt::settings::tests::a_theme_changed_offline_leaves_later_and_outlives_a_sign_out` -- browser tier, the browser of a person who signs out keeps no hint | none | verified |
| `SETTINGS-061` | `POST` | Signing out MUST drop the changes still held. | this spec section 3, a change before the name | `ambre_logic::settings_flow::tests::signing_out_drops_the_changes_still_held` -- a change held across a sign-out shows nowhere and leaves in no delta | none | verified |
| `SETTINGS-015` | `FRAME` | Signing out MUST NOT delete the settings document on the relay. | this spec section 3, the store | `ambre_server::routes::tests::handler_tests::a_sign_out_keeps_the_settings_document_on_the_relay`; `ambre_belt::settings::tests::a_theme_changed_offline_leaves_later_and_outlives_a_sign_out` -- browser tier, the next sign-in shows the theme of the account | none | verified |

* **Budget.** the settings document row of `ambre-spec-budgets.md section 6`, and the coalescing
  delay of `ambre-spec-budgets.md section 8`. Both wait on a measure.
* **Boundary.** the settings document is sealed like any document (`ZK-001`), and no setting leaves
  in another field (`ZK-054`). The relay learns which document holds the settings, and the size and
  time of each delta (`ZK-055`).
* **Verification.** 86 `verified`.

---

## 2. WHAT EACH USER SEES

| Alice does | on | The settings document holds | What Alice sees | Test |
|---|---|---|---|---|
| docks the panel to the left in Prose | her laptop | the side `left` in the `shell` section | the panel on the left on her desktop too, in Prose, Trame and Toile (`SETTINGS-012`, `SETTINGS-025`) | none |
| drags the panel wider | her laptop | nothing | the panel wider on the laptop alone (`SETTINGS-022`) | none |
| switches to the dark theme, then reloads | her laptop | the theme `dark` | the unlock screen dark, with no light frame first (`SETTINGS-032`) | none |
| folds the panel in Trame, offline on the train | her laptop | the fold of Trame, once the laptop is back online | the panel folded in Trame on her phone, open in Prose (`SETTINGS-016`, `SETTINGS-026`) | none |
| sets the theme to light on the phone, while the offline laptop sets it to dark | both | one theme, the same on both devices | one theme on both, whichever write wins (`SETTINGS-016`) | none |
| signs in on a new phone | the phone | nothing yet, on the phone | the default theme, then her settings once they load (`SETTINGS-010`) | none |
| signs in on two new devices at the same moment | both | one document | the same settings on both (`SETTINGS-009`) | none |
| signs out | her phone | her settings, on the relay | nothing left on the phone, and everything back at the next sign-in (`SETTINGS-014`, `SETTINGS-039`) | none |
| forgets her passphrase, and recovers with her 24 words on a new laptop | the laptop | her settings, under the same copy of the key | her settings, with no re-wrap and no prompt (`SETTINGS-045`) | none |
| switches to the dark theme before the relay names her settings document | her laptop | the theme `dark`, once the document opens | the dark theme at once, and on her phone after the next delta (`SETTINGS-058`, `SETTINGS-063`) | none |
| -- | -- | the relay points her new phone at a document of her own that is no settings document | the defaults, and that document unchanged (`SETTINGS-030`) | none |
| -- | her laptop | the relay names another settings document after the first | her own settings, and an error toast that tells her to warn her administrator if it repeats (`SETTINGS-050`) | none |

---

## 3. MODEL

**The store: an ordinary document, with one member.** The settings take the document pipeline
whole: the sealed envelope, the sequencer, the snapshots, residency and the offline queue. The relay
records which document holds the settings of a user, once (`SETTINGS-002`). Two first unlocks at
once receive the same document (`SETTINGS-009`).

| What one settings document costs | Figure | Why it stays small |
|---|---|---|
| relay rows | one document, one member row, one log entry, one pointer on the account | the member row is a self-wrap, and the log holds the creation alone |
| keys | one document key | no member can be removed, so no rotation runs (`ambre-spec-key-rotation.md`) |
| relay work, per session | one subscription and one open | the open walks a log of one entry, and its first entry carries the user's own signature |
| a device signed out or lost | nothing | every device of a user holds the same Master Seed, so no device has a key to revoke |

**The creation, at the first unlock.** The client takes three steps:

1. It asks the relay for the settings document of its user (`SETTINGS-007`).
2. With none, it mints a document, its first log entry and its self-wrap (`SETTINGS-008`).
3. It sends all three and the pointer in one request. The relay stores them in one transaction when
   the account holds no pointer. Otherwise it stores nothing and answers the winner, which the
   client opens (`SETTINGS-009`).

A first unlock needs the relay, so the creation never runs offline.

**The kind is sealed.** The first delta writes the settings kind into the document (`SETTINGS-018`).
A relay could point a client at another document of that user, whose log the user also signed. The
sealed kind refuses it, and no setting is written into a Prose document (`SETTINGS-030`). A device
keeps the identifier it opened, and refuses an answer naming another (`SETTINGS-031`).

**An empty document waits for the replay.** The Sync worker names the session before it fetches.
So an empty document is claimed only once the replay is in (`SETTINGS-066`, audit `W429`).

**A refusal warns the user.** A relay that names another settings document tries to swap the
settings of the user, which is a sign of attack. The client keeps its own, and an error toast says
so (`SETTINGS-050`). The toast tells the user to warn the administrator if the refusal repeats. The
toast asks for no decision: the client refused the document already.

**Offline.** The device keeps the identifier beside its trust pins, in the clear: the relay knows it
already. At sign-in, the relay's answer waits for that row, and the kept document opens first. The
document keeps a sealed local copy, as any document does, and no eviction takes it. A sign-out
erases the copy and keeps the identifier (`SETTINGS-014`). A change made offline reaches the relay in
one of two ways (`SETTINGS-035`):

1. The socket comes back in the same page: what the relay never echoed leaves again.
2. The page closed first: the next open sends it under the nonce of the session that wrote it, once
   the relay's replay is in (`AUTHOR-028`).

**A change before the name.** The settings session opens once the relay names the document, or once
the store answers with the name the device kept. A change of the view before that is held in the
memory of the Logic thread (`SETTINGS-058`). The view shows it at once, since the view made it.

Once the document opens, the held changes land as any change does. They wait on the identity, then
leave in one delta after the coalescing delay. The view shows them over the local copy when it lands
(`SETTINGS-063`).

| Case | What happens |
|---|---|
| a setting changed twice | the later change replaces the earlier, at the place of the later (`SETTINGS-059`). Each setting is one last-writer-wins entry and the held changes leave in one delta, so the earlier value would reach no device. One entry per setting of the catalogue bounds the queue with no figure |
| a reload before the name | the held changes are lost with the memory of the page. Nothing is written before the name (`SETTINGS-060`): each row of the local store is sealed and filed under a document (`RESID-025`), and none is named yet. The window closes on the store's answer on a device that kept a name. It stays open only while a device that kept none cannot reach the relay |
| a sign-out | the held changes are dropped (`SETTINGS-061`), as the local copy is erased (`SETTINGS-014`). The next account of the device starts from its own settings |
| a change of the interface language | the page reloads once a copy that holds the change is written, after the identity (`SETTINGS-062`). A reload asked earlier would boot in the new language and lose the change |

**The key.** The document key is random, and wrapped for the user's own exchange key, as any
document key is (`SETTINGS-017`). The exchange key derives from the Master Seed, so the account
derives the wrap and no new derivation domain exists (`ZK-009`).

| Event | What happens to the key |
|---|---|
| a passphrase change | nothing: the same seed is sealed again, and the exchange key does not move (`SYNC-251`) |
| a recovery | nothing: the words spell the same seed (`ZK-043`) |
| a new device | nothing: the device unlocks the same seed, then unwraps the same copy |
| a new exchange key of the user | none exists: the relay writes the exchange key once (`SRV-030`), and a recovery refuses another seed (`SYNC-249`) |

**One exchange key for the life of the account.** Every event above unlocks the same seed, and the
seed derives the same exchange key (`ZK-009`). So each device opens the copy of the creation, and
no re-wrap exists (`SETTINGS-045`). A new seed needs a new account, since the relay keeps the keys
of an account once. That account claims a settings document of its own (`SETTINGS-008`).

**The merge.** Each section is a map, and each entry is one last-writer-wins value
(`SETTINGS-004`). Two devices changing two settings never race. Two devices changing one setting
converge on the write the CRDT orders last (`SETTINGS-016`). The order is a logical clock, so the
winner is the same on both devices. It is not always the later write by the wall clock.

**An unknown setting survives an older client.** A client reads the keys it knows and leaves the
others alone (`SETTINGS-038`). A value it cannot decode, such as a theme a later release added,
reads as the default on that client, and stays stored (`SETTINGS-021`).

**The boot.** The settings document opens only once the account unlocks, and a local copy would be
sealed under a key of the session too (`RESID-025`). So each device keeps a boot hint: the theme
and the interface language, in the clear, in the browser's local storage (`SETTINGS-028`).

1. The page reads the hint before the first frame, with no wait (`SETTINGS-034`).
2. With a hint, the page boots in its theme and its language (`SETTINGS-032`, `SETTINGS-033`).
3. With none, the page boots in the default theme of `ambre-spec-design-tokens.md`.
4. Once the settings load, the client writes the hint from them (`SETTINGS-029`). Each later change
   of either setting writes it again (`SETTINGS-037`).

The document opens empty, and its defaults are not the settings of the user. So the view receives
no setting until the local copy lands, or a delta or the session identity writes into it
(`SETTINGS-055`). Without that wait, the theme `system` of the empty document moved the page to the
scheme of the system and wrote the hint over. A reload in that window lost the choice.

A kept session unlocks a reload with no passphrase (`ambre-spec-session.md`). That unlock still
ends after the first frame, so the hint serves it too.

The hint mirrors two settings of the account, and holds no choice of its own. It names no document
and no user. A sign-out deletes it (`SETTINGS-039`). The panel shows only once a document opens,
which is after the unlock, so no panel setting enters the hint.

**A language before the session.** The panels before the home offer a language picker
(`ambre-spec-launcher.md`, `CHROME-570`). A pick writes the boot hint, which outlives the round trip
to the provider. The client also writes a pick record in the storage of the tab. Once the session
holds, the client sends the recorded language as one change, and forgets the record (`SETTINGS-064`).
The Logic thread holds that change until the settings document opens (`SETTINGS-058`).

A hint the client wrote back from the settings carries no record, so it never becomes a change
(`SETTINGS-065`). The two writes of the hint look the same, and the record alone tells them
apart. A sign-out forgets the record, as it drops the held changes (`SETTINGS-061`).

**The catalogue.**

| Setting | Section | Values | Default | Owner |
|---|---|---|---|---|
| theme | `shell` | `system`, `light`, `dark` | `system` | `ambre-spec-design-tokens.md` |
| side of the context panel | `shell` | `left`, `right` | `right` | the shell, with its context panel |
| fold of the context panel, one per application | `shell` | `open`, `folded` | `open` | the shell, with its context panel |
| interface language | `locale` | a BCP 47 tag | the browser's language at the first run | `ambre-spec-locale.md` |
| the reader's own locale | `locale` | a BCP 47 tag, or none | the browser's language at the first run | `ambre-spec-locale.md` |
| number convention | `locale` | `document`, `type-mine`, `all-mine` | `type-mine` | `ambre-spec-locale.md` |
| ruler above the Prose page | `prose` | `hidden`, `shown` | `hidden` | `features/ambre-spec-prose-ruler.md` |
| a word of the personal dictionary, one entry per word, under the key `dictionary.` then the word | `prose` | `added`, `removed` | `removed`: the word is not in it | `features/ambre-spec-prose-spell-check.md` |
| snap of the gestures on a board | `toile` | `off`, `on` | `off` | `3-Toile/features/ambre-spec-toile-viewport.md` |
| notification level of a channel, one per channel | `murmure` | `all`, `mentions`, `none` | unset: the rule of `PUSH-001` | `features/ambre-spec-murmure-notifications.md` |
| visibility of a channel in the sidebar, one per channel | `murmure` | `shown`, `hidden` | `shown` | `features/ambre-spec-murmure-sidebar.md` |
| formatting marks over the Prose page | `prose` | `hidden`, `shown` | `hidden` | `features/ambre-spec-prose-formatting-marks.md` |
| punctuation typed in Prose | `prose` | `typographic`, `as-typed` | `typographic` | `features/ambre-spec-prose-typographic-punctuation.md` |
| last special characters inserted in Prose, under the key `signs` | `prose` | up to sixteen characters | none | `features/ambre-spec-prose-special-characters.md` |
| mark of a deletion that began, under the key `account.end` | `shell` | `kept`, `begun` | `kept` | `ambre-spec-launcher.md` |
| inviter pin of a shared document, one per document, under the key `inviter.` then its identifier | `shell` | a pin in hexadecimal | none | `ambre-spec-membership.md`, `SYNC-424` |
| the rest of the Murmure layout, the macro approvals | `murmure`, `macros` | the rule of each owner | the rule of each owner | the owner of each section |
| no entry yet | `trame` | -- | -- | the Trame engine |

Each application has a section, even one that holds no setting yet. A section with no entry is an
empty map, so a later setting of an application adds a declaration and never a section.

A theme at `system` follows the scheme of each device. So two devices of one account can show two
themes, each the one its system asks for.

**The interface language.** The settings dialog, which Settings in the avatar menu opens, holds a
picker. Its first choice is the language of the browser, then one choice per language that ships:
English and French (`SETTINGS-042`, `SETTINGS-077`, `CHROME-313`). The first choice names the language
it shows today, as `Language of the browser (English)`.

A pick of the first choice stores a tag of none (`SETTINGS-078`). So each device follows its own
browser, and a new browser language shows at the next boot. A stored tag of none marks the first
choice, never the language it resolves to (`SETTINGS-079`).

A French tag of any region shows French, and every other tag shows English. A stored tag of none
takes the browser's language. The page holds one language, and every label that reads it redraws on
a change (`SETTINGS-043`). Each title carries its words in every language, on its description
(`SETTINGS-044`).

**The side of the panel.** The settings dialog holds the side of the context panel, left or right
(`SETTINGS-057`). A pick moves the panel at once, and the panel writes the side to the account. A
Murmure page lays out no context panel, so its dialog shows no side control.

**The catalogue of words.** English is written in the code, and is the key of each word. The French
lives in one catalogue, `crates/ambre-commands/locales/fr.po`, in the gettext format (`SETTINGS-074`).
A build script reads it, and each word reads its French at compile time. So a word with no French
fails the build, and the page fetches and parses nothing. The catalogue is UTF-8: it holds French,
not English prose.

A sentence that counts names its singular and its plural. Each language picks its form from the
count (`SETTINGS-075`). The plural rule of each language is written in Rust, and the build refuses a
catalogue whose `Plural-Forms` header states another. The build also refuses a French that names
other values than its English, so a translated sentence never loses a value. The catalogue gate
refuses an entry no word reads, and a word that still carries its French in the code
(`SETTINGS-076`). It refuses too a table of labels in plain text, which would stay in English
(`SETTINGS-084`).

Every other word reads the language once, where the view draws it: in Prose (`SETTINGS-047`),
Trame (`SETTINGS-051`), Toile (`SETTINGS-052`), Murmure (`SETTINGS-053`) and the shell
(`SETTINGS-054`). A field of a context panel reads the title of its property. A control that names
a command reads the title of that command, not words of its own. A change of
language reloads the page once the local copy holds it (`SETTINGS-048`). The change leaves for
the relay after the coalescing delay, as any change does. The copy opens before the relay answers,
so the reloaded page keeps the new language over an earlier one the relay replays (`SETTINGS-049`).

**The personal dictionary.** Each word is an entry of its own, so the merge of two devices keeps
every word each one added (`SETTINGS-071`). A removal writes `removed` under the word, and the
later write of the CRDT order wins, as for any entry. The dictionary holds at most 1 000 words
(`SETTINGS-072`). A word holds at most 64 code points, so a full dictionary stays far under the
budget of `SETTINGS-006`.

The settings dialog lists the words in alphabetical order, each with a remove button
(`SETTINGS-073`). An add happens in the Prose page menu, never in the dialog.

| Value | Figure | Reason |
| :--- | :--- | :--- |
| the most words of the personal dictionary | 1 000 | a reader adds names and terms of a trade, tens or hundreds of words. 1 000 words of 64 code points stay well under the budget of `SETTINGS-006`. Proposed on 2026-12-22, for the owner to confirm |
| the most inviter pins | 500 | measured: 500 pins weigh 83 KB, and a thousand muted and hidden channels 58 KB. Both stay under the budget of `SETTINGS-006` with a full dictionary. Proposed on 2026-12-29, for the owner to confirm |

**The width stays on the device.** A width in CSS pixels takes another share of each screen. So
300 px is a quarter of a laptop and a tenth of a large monitor. The width lives in the local store of the
device (`SETTINGS-022`).

**A new setting.** An owner adds one declaration: a section, a key, a type and a default
(`SETTINGS-019`). A key is frozen. A new meaning or a new type takes a new key (`SETTINGS-020`).

**A setting per channel.** A family of settings names one entry per channel (`SETTINGS-068`). Its
declaration is a section, a frozen prefix and a type. The key of an entry is the prefix, then the
hyphenated identifier of the channel, so each channel is its own last-writer-wins entry. An unset
entry carries a meaning the owner states, so a family declares no default.

No static key of the section starts with a prefix, which a test holds. The budget row bounds the
entries: a thousand channels muted and hidden stay under it.

```rust
pub enum SettingsSection { Shell, Locale, Prose, Trame, Toile, Murmure, Macros }
pub enum DocType { Prose, Trame, Toile, Murmure, Settings }  // Settings: no page shows it

/// A value of a setting: a word in the document, and a default (`SETTINGS-019`).
pub trait SettingValue: Default + Clone + PartialEq {
    fn to_word(&self) -> SettingWord;
    fn from_word(word: &SettingWord) -> Option<Self>;  // None: a word this release does not know
}

/// One entry: its section and its frozen key (`SETTINGS-020`).
pub struct Setting<V> { section: SettingsSection, key: StaticKey<SettingKeys>, value: PhantomData<fn() -> V> }

pub enum ThemeChoice { System, Light, Dark }
pub enum PanelSide { Left, Right }
pub enum PanelFold { Open, Folded }
pub enum RulerShown { Hidden, Shown }
pub enum FormattingMarks { Hidden, Shown }
pub enum TypedPunctuation { Typographic, AsTyped }

/// What the shell reads: every setting, read whole (`SETTINGS-010`).
pub struct UserSettings { pub theme: ThemeChoice, pub panel_side: PanelSide, /* one field per setting */ }
/// What the shell writes, through `LogicCommand::ChangeSetting` (`SETTINGS-012`).
pub enum SettingChange { Theme(ThemeChoice), PanelSide(PanelSide), PanelFold(PanelApplication, PanelFold), /* ... */ }

/// The two settings a page reads before the unlock (`SETTINGS-028`).
pub struct BootHint { pub theme: ThemeChoice, pub interface_language: DocumentLocale }
```

The view receives `UiEvent::SettingsChanged` after every change, here or on another device. The
shell reads the side and the fold from it once the panel lands, and writes them through
`LogicCommand::ChangeSetting` (`SETTINGS-041`). Until the settings answer, the panel boots from the
words the device kept, so it does not move at boot. A change made in that time leaves at once, and
the Logic thread holds it (`SETTINGS-080`). The answer of the account then carries it.

**The budget.** The catalogue above weighs under 1 KB, against the row of
`ambre-spec-budgets.md section 6`. A burst of changes leaves as one delta per coalescing delay of
`ambre-spec-budgets.md section 8` (`SETTINGS-036`). A drag of the width writes nothing to the
relay, since the width stays on the device.

**The boundary.** The relay learns which document holds the settings of a user, from the pointer
it keeps. It learns the size and the instant of each delta, as for any document (`ZK-007`). A size
can tell which setting changed, since a client of known code writes it. That is the timing and size
metadata `ambre-spec-zero-knowledge.md` accepts (`ZK-055`).

**Code.**

* `crates/ambre-client-core/src/settings.rs` -- the catalogue, the values, the boot hint;
* `crates/ambre-client-core/src/channel_settings.rs` -- the settings per channel;
* `crates/ambre-client-core/src/inviter_pins.rs` -- the entry of an inviter pin;
* `crates/ambre-logic/src/settings.rs` -- the document, its checks and the coalescing delay;
* `crates/ambre-logic/src/settings_flow.rs` -- the open, the imports, the writes, the copy and the view;
* `crates/ambre-logic/src/persistence/store.rs` and `crates/ambre-app/src/persist.rs` -- the kept identifier;
* `crates/ambre-sync/src/settings.rs` -- the read or the claim at each unlock;
* `crates/ambre-server/src/routes/settings.rs` and `src/db/settings.rs` -- the pointer and the claim;
* `crates/ambre-app/src/settings_view.rs` and `src/platform.rs` -- the boot and the hint;
* `crates/ambre-chrome/src/language.rs` -- the interface language of the page;
* `crates/ambre-commands/locales/fr.po`, `build.rs` and `src/catalogue.rs` -- the catalogue of words;
* `scripts/po_catalogue.py` -- the catalogue gate and the move of a word into the catalogue;
* `crates/ambre-app/src/shell/settings_dialog.rs` -- the settings dialog, its language and its side.

---

## 4. SURFACE

The settings document has no screen of its own. Each owner shows its settings where the user
changes them. The theme sits in the avatar menu, the side in the settings dialog, and the fold on the panel.

| Trigger | Behaviour |
|---|---|
| a setting changed on one device | the other signed-in devices show it at their next delta (`SETTINGS-012`, `SETTINGS-041`) |
| a setting changed before the settings open | the view shows it at once, and it leaves once the settings open (`SETTINGS-063`, `SETTINGS-060`) |
| a setting changed offline | the change waits in the local store and leaves once the socket is back (`SETTINGS-016`) |
| a sign-out | the boot hint goes, and the relay copy stays (`SETTINGS-039`, `SETTINGS-015`) |

These rows start from an answer, a peer or the browser, and from no act of the user.

| Event | Behaviour |
|---|---|
| a page boots | it takes the theme and the language of the boot hint, or the default theme without one (`SETTINGS-032`, `SETTINGS-033`) |
| the account unlocks | the settings open from the relay, and replace the defaults (`SETTINGS-007`, `SETTINGS-029`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| An ordinary document with one member | a sealed blob per account, replaced by compare-and-swap | it needs a route, a table and a seal of its own, and a merge of two offline writes the client codes again by hand. No other device learns of a change until it asks. The document pipeline already holds the seal, the order, the offline queue and the push, for one member row and one log entry |
| An ordinary document with one member | the settings in the clear on the account record | the relay would read every setting, which `ZK-054` refuses |
| An ordinary document with one member | a key derived from the Master Seed for the settings alone | a third derivation domain beside the two `ZK-009` freezes, for a document the existing wrap already opens |
| One self-wrap for the life of the account | a new wrap of the settings key at each new device or recovery | the exchange key does not move, so the new wrap equals the old one. A route that replaces the copy would let a hostile relay offer a key of its own |
| A pointer the relay keeps | a document identifier derived from the Master Seed | a third derivation domain again, and an identifier derived from a secret where every other is a UUID v7. It hides nothing: a document with one member, opened first at every unlock, names itself |
| One document per user | one document per application | each application would find, create and pin its own, and a new device would open several to show one screen |
| Settings in a document | the browser's local storage | a new device starts empty, and a new device is where the user needs the settings most |
| One section per owner | one flat map for every owner | two owners could write one key, and nothing would say which owns it |
| One last-writer-wins entry per setting | one value holding every setting | two devices changing two settings would lose one of the two changes |
| The order of the CRDT decides | a wall-clock instant in each value | the clocks of two devices differ, and a device whose clock runs ahead would win every race for as long as it runs ahead |
| An error toast for a refused settings document | a modal, as for a key change | a key change asks the user for a decision (`ambre-spec-key-verification.md`). Here the client refused the document already, so a modal would stop the page for nothing to decide |
| Held changes in memory alone | a sealed row of the local store for the held changes | each row is sealed and filed under a document (`RESID-025`), and no document is named yet. A row of its own adds a row kind and its merge with the copy, for a window that only a device with no kept name and no relay keeps open |
| Held changes in memory alone | the held changes in the clear beside the boot hint | each setting in the clear tells more to whoever holds the device, and the hint holds two settings alone (`SETTINGS-028`) |
| One held entry per setting | every held change replayed in order | the held changes leave in one delta, and the later write of an entry hides the earlier on every device. The replay changes nothing a device reads, and leaves the queue with no bound |
| French in a gettext catalogue, read at compile time | the French beside the English at each call site | a translator works on one file with the usual tools, and a third language adds a catalogue, not an argument at each of about 1 500 sites |
| French in a gettext catalogue, read at compile time | a compiled `.mo` read at run time | the page would fetch or embed a catalogue and a parser, and a missing word would show only at run time |
| French in a gettext catalogue, read at compile time | a procedural macro that reads the catalogue | a new crate, and a procedural macro cannot tell Cargo to rebuild when the catalogue changes. A build script can |
| A boot hint in the clear | the default theme until the unlock | each unlock screen would flash the wrong theme, in the wrong language, before the settings load |
| A boot hint in the clear | a sealed boot hint | no key exists before the unlock (`RESID-025`), so a sealed hint cannot be read when it is needed |
| A pick record in the storage of the tab | a mark in the boot hint for a pick | the hint carries two settings and nothing else (`SETTINGS-028`) |
| A pick record in the storage of the tab | the pick record in the local storage | a pick made on another day would override the language of a later account. The storage of the tab outlives the round trip to the provider, and no closed tab |
| A boot hint of two settings | every setting in the hint | the panel shows after the unlock, when the sealed copy opens. Each setting in the clear tells more to whoever holds the device |
| The width stays on the device | the width in the settings document | a width in pixels is a different share of each screen, so a width chosen on a laptop is wrong on a large monitor. A drag would also write to the relay at each release |
| One delta per coalescing delay | one delta per change | a user who folds and opens the panel five times writes five deltas, and the relay learns the rhythm of each click |
| Size and time of a delta are accepted | each settings delta padded to one size | the sealed envelope pads nothing today, so a padding is a change of the envelope for a few bits about appearance. `ZK-007` already admits the size of every delta |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The reader's locale still reads the device.** The locale and the convention are settings of the
  account, and the boot still reads the reader's locale from the browser's local storage.
* **No control returns the theme to `system`.** The theme switch has two values. A third entry of
  the avatar menu, or a long press, is the owner's to rule (`ambre-spec-design-tokens.md`).
* **The context panel is not specified here.** Its side, its width and its fold are named in the
  catalogue. The rows that read them are written with the panel itself.

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| What the theme changes on screen | `ambre-spec-design-tokens.md` |
| Where the panel docks, how it folds, and the bounds of its width | the shell, with its context panel |
| What the interface language, the reader's locale and the convention change | `ambre-spec-locale.md` |
| What the `murmure` section holds, and what each entry does | the Murmure feature specs |
| How a macro approval and a secret value are used | `ambre-spec-macros.md` |
| How the key of a document is wrapped for its member | `ambre-spec-membership.md` |
| How a document is held in memory and on disk | `ambre-spec-residency.md` |
| What the relay may learn of any document | `ambre-spec-zero-knowledge.md` |
