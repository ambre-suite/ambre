# AMBRE -- FEATURE: THE MURMURE LAYOUT
**Type:** Vertical (feature)

> Murmure shows the channels, the conversation and a thread side by side on a desktop, and one of
> them at a time on a phone. The layout follows the three widths every application shares.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `MURMURE`, shared with
`ambre-spec-murmure-schema.md` and every feature of this application.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-158` | `OBS` | Over the desktop width, the sidebar, the message list and an open thread MUST sit side by side. | this spec section 3; `ambre-spec-adaptive-layout.md section 2` | `ambre_app::shell::murmure_regions::a_desktop_shows_the_sidebar_the_channel_and_the_thread_side_by_side` -- the shell mounted on a thread in a frame of 1025 and 1024 pixels, each region's width read off the layout | none | verified |
| `MURMURE-159` | `OBS` | Between the phone and the desktop widths, an open thread MUST replace the message list, with a way back to it. | this spec section 3; `ambre-spec-adaptive-layout.md section 2` | `ambre_app::shell::murmure_regions::a_tablet_thread_replaces_the_channel_with_a_way_back` -- a thread in a frame of 600 and 1024 pixels shows the sidebar and the thread, and the back control shows the channel | none | verified |
| `MURMURE-160` | `OBS` | Under the phone width, Murmure MUST show one view at a time: the channel list, a channel, or a thread. | this spec section 3; `ambre-spec-adaptive-layout.md section 2` | `ambre_app::shell::murmure_regions::a_phone_shows_one_view_at_a_time` -- each pane in a frame of 360 and 599 pixels shows one region, as wide as the frame | none | verified |
| `MURMURE-161` | `INV` | A region MUST collapse at a narrow width, never disappear: over the phone width, the sidebar MUST offer its fold control at every width, and under it the channel list MUST show whole. | this spec section 3, the fold of the sidebar; `CHROME-033` | `ambre_app::shell::murmure_regions::a_region_collapses_and_never_disappears` -- wasm tier: at 800, 1025 and 1440 pixels the fold control shows and the folded sidebar is a strip that unfolds, and at 360 pixels no fold control shows, a fold leaves the list whole, and the back control reaches it | none | verified |
| `MURMURE-844` | `INV` | The fold of the sidebar MUST be a setting of the account, in the Murmure section of the settings document. | this spec section 3, the fold of the sidebar; `1-Foundations/ambre-spec-user-settings.md section 3` (`SETTINGS-003`) | `ambre_client_core::settings::tests::every_released_key_keeps_its_section_and_its_name` -- the key `sidebar.fold` of the section `murmure`; `ambre_app::shell::panel::tests::the_sidebar_fold_follows_the_account` -- wasm tier: the account folds the sidebar, a press reaches the account, and no value of the account is written back | none | verified |
| `MURMURE-162` | `INV` | The layout MUST read the three widths of the adaptive layout, never a device class. | this spec section 3; `CHROME-034` | `ambre_app::shell::murmure_regions::the_layout_reads_the_three_widths` -- a channel and a thread in frames of 599, 600, 1024 and 1025 pixels, each region flipping at the two thresholds alone | none | verified |
| `MURMURE-163` | `OBS` | The sidebar MUST group the public channels of the space it shows by category, then list its other private channels and the direct messages of every space. | this spec section 3, the sidebar | `ambre_murmure::ui::sidebar::entries::tests::the_sidebar_shows_one_space_and_every_direct_message`; `ambre_murmure::ui::sidebar::entries::tests::the_sidebar_groups_public_channels_by_category_then_private_then_direct`; `ambre_app::shell::murmure_regions::the_sidebar_draws_its_sections_in_order` -- wasm tier | none | verified |
| `MURMURE-711` | `OBS` | The top of the sidebar MUST hold the space switcher, which names the space shown and lists every space of the user. | this spec section 3, the sidebar | `ambre_murmure::ui::sidebar::entries::tests::the_sidebar_shows_one_space_and_every_direct_message`; `ambre_app::shell::murmure_regions::the_space_switcher_names_the_space_and_lists_each_one` -- wasm tier | none | verified |
| `MURMURE-714` | `INV` | The space switcher MUST carry an accessible name, take the keyboard focus and carry its expanded state. | this spec section 3, the sidebar; `1-Foundations/ambre-spec-accessibility.md section 2` (`CHROME-022`) | `ambre_app::shell::murmure_regions::the_space_switcher_names_the_space_and_lists_each_one` -- wasm tier | none | verified |
| `MURMURE-715` | `OBS` | Under the phone width, the channel list MUST show a bar of tabs on its bottom edge: the channels, the direct messages and the search. | this spec section 3, the phone | `ambre_app::shell::murmure_regions::the_bar_of_tabs_shows_on_the_phone_list_alone` -- wasm tier, at a phone width; `ambre_app::shell::murmure_regions::the_bar_of_tabs_sits_on_the_bottom_edge_of_a_phone` -- wasm tier: the bar ends on the bottom edge of a 390 x 800 screen, and of a screen the list runs past | none | verified |
| `MURMURE-869` | `OBS` | Under the phone width, the channel list MUST name the space shown once, in the space switcher. | this spec section 3, the phone; `MURMURE-711` | `ambre_app::shell::murmure_regions::a_phone_list_names_its_space_once` -- wasm tier at 390 pixels: a space with no channel reads its name in the switcher alone | none | verified |
| `MURMURE-873` | `OBS` | Under the phone width, the channel list MUST head with one row that holds the space switcher and then the search, with no empty row above it. | this spec section 3, the phone; `MURMURE-711`; `MURMURE-715` | `ambre_app::shell::murmure_regions::a_phone_list_keeps_the_search_on_the_switcher_row` -- wasm tier at 390 pixels, light and dark: no command bar shows, the search sits on the row of the switcher and opens the search of the list, and a tablet keeps its command bar and lays out no such search | none | verified |
| `MURMURE-716` | `OBS` | The bar of tabs MUST NOT show over a channel or a thread. | this spec section 3, the phone | `ambre_app::shell::murmure_regions::the_bar_of_tabs_shows_on_the_phone_list_alone` -- wasm tier: a channel and a desktop show no bar | none | verified |
| `MURMURE-719` | `INV` | Each tab MUST carry an accessible name, take the keyboard focus and carry its selected state. | this spec section 3, the phone; `1-Foundations/ambre-spec-accessibility.md section 2` (`CHROME-022`) | `ambre_app::shell::murmure_regions::the_bar_of_tabs_shows_on_the_phone_list_alone` -- wasm tier | none | verified |
| `MURMURE-164` | `OBS` | A channel to join MUST be shown apart from the joined channels. | this spec section 3; `features/ambre-spec-murmure-spaces.md` | `ambre_murmure::ui::sidebar::entries::tests::a_channel_to_join_sits_apart_from_the_joined_ones` -- a section of its own, left once joined; `ambre_app::shell::murmure_regions::the_sidebar_draws_its_sections_in_order` -- the last section drawn is the one to join | none | verified |
| `MURMURE-165` | `OBS` | A channel with activity MUST show a mark, and its count once the count is known. | this spec section 3; `features/ambre-spec-murmure-unread.md` | `ambre_murmure::ui::sidebar::entries::tests::a_mark_shows_before_the_count_and_the_count_replaces_it` -- the mark, then the counts, kept when absent from an answer; `ambre_app::shell::murmure_regions::a_channel_shows_its_mark_then_its_counts` -- the entry draws the mark, then the message and mention counts | none | verified |
| `MURMURE-382` | `INV` | A split view MUST exist at the desktop width alone. | this spec section 3; `ambre-spec-adaptive-layout.md section 2` | not built | unbuilt -- lands with the `Two channels side by side` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-428` | `OBS` | The command bar of the shell MUST hold the header of the current channel. | this spec section 3; `ambre-spec-chrome.md section 2` | `ambre_app::shell::murmure_regions::the_command_bar_holds_the_channel_header_and_no_status_bar_shows` -- the channel name is read inside the channel header, inside the command bar; `ambre_murmure::tests::chrome_relay::a_channel_named_shows_its_name_in_the_header` -- the name an open channel learns is the one the header reads | none | verified |
| `MURMURE-429` | `OBS` | Murmure MUST show no status bar. | this spec section 3; `ambre-spec-chrome.md section 2` | `ambre_app::shell::murmure_regions::the_command_bar_holds_the_channel_header_and_no_status_bar_shows` -- the mounted shell holds no status bar, formula bar or tab strip | none | verified |
| `MURMURE-777` | `OBS` | The channel header MUST show the name of the channel in bold after the icon of its row in the sidebar, on the ground of the page. | this spec section 3, the channel header; `MURMURE-428` | `ambre_app::shell::murmure_regions::the_channel_header_reads_the_name_the_topic_and_its_controls` -- wasm tier: the hash and the name, in bold, in a command bar on the ground of the page, and a lock before a private name | none | verified |
| `MURMURE-1004` | `OBS` | The name of a channel longer than its room MUST end on an ellipsis, in the sidebar, in the header and in an empty composer. | this spec section 3, the channel header | `ambre_app::shell::murmure_regions::a_long_name_is_cut_in_the_list_and_in_the_header_of_a_phone` -- wasm tier: the list never scrolls sideways, and a phone keeps the chevron and the members control in its width; `ambre_murmure::ui::composer::state::tests::the_name_of_a_long_channel_is_cut_in_an_empty_composer` | none | verified |
| `MURMURE-778` | `OBS` | Over the phone width, the channel header MUST show the topic of the channel after its name, in a muted ink. | this spec section 3, the channel header; `ambre-spec-murmure-channels.md` | `ambre_app::shell::murmure_regions::the_channel_header_reads_the_name_the_topic_and_its_controls` -- wasm tier: the topic of the catalogue in the muted ink; `ambre_app::shell::murmure_regions::a_private_channel_is_placed_among_the_categories_of_its_space` -- wasm tier: the topic `meta` holds, for a private channel | none | verified |
| `MURMURE-779` | `OBS` | While the shown channel holds a call the page is not in, the channel header MUST offer a join that counts the members in the call. | this spec section 3, the channel header; `features/ambre-spec-murmure-calls.md`, `MURMURE-599` | `ambre_murmure::ui::call_controls::tests::a_live_call_offers_a_join_that_counts_its_members`; `ambre_app::shell::murmure_regions::a_live_call_offers_a_join_that_counts_its_members` -- wasm tier: the green pill in place of the call button, and the button back once the call ended | none | verified |
| `MURMURE-781` | `OBS` | The channel header MUST show the pins control with the count of the pins of the channel. | this spec section 3, the channel header; `features/ambre-spec-murmure-pins.md` | `ambre_app::shell::murmure_regions::the_header_counts_the_pins_and_opens_their_list` -- wasm tier; `ambre_belt::murmure::tests::pins::a_message_pinned_from_its_menu_shows_to_every_member` -- browser tier | none | verified |
| `MURMURE-782` | `OBS` | Over the phone width, the channel header MUST end on the members control, when the channel has one, then the search control. | this spec section 3, the channel header; `MURMURE-213` | `ambre_app::shell::murmure_regions::the_channel_header_reads_the_name_the_topic_and_its_controls` -- wasm tier: the members, then the search, close the header | none | verified |
| `MURMURE-784` | `INV` | Each control of the channel header MUST carry an accessible name and take the keyboard focus. | this spec section 3, the channel header; `1-Foundations/ambre-spec-accessibility.md section 2` (`CHROME-022`) | `ambre_app::shell::murmure_regions::the_channel_header_reads_the_name_the_topic_and_its_controls` -- wasm tier: the back, the members and the search; `ambre_app::shell::murmure_regions::a_live_call_offers_a_join_that_counts_its_members` -- and the join, each a button with its name that takes the focus | none | verified |
| `MURMURE-785` | `OBS` | Under the phone width, the channel header MUST show the back control, the name, the join with its count alone, and the members control. | this spec section 3, the channel header; `MURMURE-160` | `ambre_app::shell::murmure_regions::a_live_call_offers_a_join_that_counts_its_members` -- wasm tier at 390 pixels: the topic, the mute, the hide, the pins, the search and the word of the join hide, and the back, the name, the count and the members stay | none | verified |
| `MURMURE-786` | `OBS` | Over the phone width, the header of a channel MUST show no back control. | this spec section 3, the channel header; `MURMURE-158`; `MURMURE-159` | `ambre_app::shell::murmure_regions::the_channel_header_reads_the_name_the_topic_and_its_controls` -- wasm tier: a channel hides the back control at 1025 pixels, and a thread in place of its channel shows it at 600; `ambre_app::shell::murmure_regions::a_desktop_thread_leaves_the_channel_header_with_no_back` -- wasm tier: a thread docked at 1025 and 1440 pixels leaves no back, a resize to 800 brings it back and one to 1440 takes it away | none | verified |
| `MURMURE-486` | `OBS` | A space the user joined no channel of MUST show its channels to join. | this spec section 3; `MURMURE-164`; `ambre-spec-server.md`, `SRV-216` | `ambre_murmure::ui::sidebar::entries::tests::a_space_with_no_channel_of_the_user_shows_its_channels_to_join` -- a listed space with no channel is opened once, and its catalogue fills the section to join; `ambre_app::shell::murmure_regions::a_space_with_no_channel_of_the_user_shows_its_channels_to_join` -- the shell opens the space once and draws its channels to join alone | none | verified |
| `MURMURE-488` | `OBS` | A space the user lost MUST leave the sidebar with every channel of it, and a pane showing one MUST go back to the channel list. | this spec section 3; `features/ambre-spec-murmure-spaces.md`, `MURMURE-487` | `ambre_murmure::ui::sidebar::entries::tests::a_space_lost_leaves_the_sidebar_with_every_channel_of_it` -- its joined, private and listed channels go, where another space and the direct messages stay; `ambre_app::shell::murmure_regions::a_space_lost_leaves_the_sidebar_with_its_channels` -- the shell leaves the channel shown and draws the direct messages alone, and a later listing shows the space again | none | verified |
| `MURMURE-489` | `OBS` | A channel the user lost, opened or not, MUST leave the sidebar of every open client, and a pane showing it MUST go back to the channel list. | this spec section 3; `features/ambre-spec-murmure-channels.md`, `MURMURE-474` | `ambre_sync::channels::tests::the_loss_of_a_document_not_held_as_another_kind_lists_the_users_channels` -- the loss of a held channel document or of one not held lists the channels again, and the loss of a held Prose document does not; `ambre_murmure::ui::sidebar::entries::tests::a_channel_absent_from_a_listing_leaves_the_sidebar` -- the listing replaces the channels whole; `ambre_murmure::tests::chrome_relay::a_channel_lost_while_open_leaves_the_sidebar_and_the_pane` -- the notice of an open channel resets the pane and drops the channel, and a later listing opens it again | none | verified |
| `MURMURE-490` | `OBS` | A private channel or a named direct message MUST show its name in the sidebar before it opens. | this spec section 3; `ambre-spec-server.md`, `SRV-219`; `MURMURE-475` | `ambre_murmure::ui::sidebar::entries::tests::a_hint_names_a_channel_until_its_meta_reads_one` -- the listing's names show and are replaced whole, what meta reads wins, even no name, and a forgotten channel keeps none; `ambre_app::shell::murmure_regions::a_named_channel_not_open_shows_its_name` -- the shell draws the private channel and the direct message under their names | none | verified |
| `MURMURE-492` | `OBS` | A direct message nobody named MUST show its other members' display names, open or not. | this spec section 3; `ambre-spec-server.md`, `SRV-220`; `MURMURE-055` | `ambre_murmure::ui::sidebar::entries::tests::an_unnamed_direct_message_shows_its_other_members` -- the members show in the relay's order, a hinted or read name wins, and meta reading none brings them back; `ambre_sync::channels::tests::a_listing_of_the_users_channels_forwards_their_places` -- the members of a direct message reach Logic, a channel of a space's none; `ambre_logic::channels::tests::the_users_channels_reach_the_view_and_open_nothing` -- they reach the view whole; `ambre_app::shell::murmure_regions::an_unnamed_direct_message_shows_its_other_members` -- the sidebar and the header draw them | none | verified |
### 1.2 Select a channel

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-166` | `POST` | Selecting a channel MUST show it in the message list and mark it current in the sidebar. | this spec section 3 | `ambre_murmure::ui::view::state::tests::the_selected_channel_shows_its_list_and_is_marked_read_once` -- the channel the pane shows paints its own list, and no other, on a recording surface; `ambre_app::shell::murmure_regions::selecting_a_channel_sends_nothing_for_the_one_left_behind` -- wasm tier, a click shows the channel and marks its entry | none | verified |
| `MURMURE-167` | `FRAME` | Selecting a channel MUST NOT move the read cursor of the channel left behind. | this spec section 3; `MURMURE-116` | `ambre_app::shell::murmure_regions::selecting_a_channel_sends_nothing_for_the_one_left_behind` -- switching channels sends one open per new channel and no other command | none | verified |
| `MURMURE-549` | `FAIL` | Given a channel that could not open, the client MUST tell the user, show the channel list, keep the channel in the sidebar, and open it anew when selected again. | this spec section 3; `MURMURE-166` | `ambre_logic::channels::tests::a_refused_listing_tells_the_view_and_holds_nothing` -- a refused listing tells the view; `::a_document_that_fails_to_open_ends_the_opening` -- so does a document that fails; `ambre_murmure::tests::chrome_relay::a_channel_that_cannot_open_is_told_and_opens_anew` -- one toast without the cause, the pane back to the list, and a new open on the next selection | none | verified |
| `MURMURE-550` | `FAIL` | Given a space that could not open, the client MUST tell the user, keep its joined channels drawn, and open it anew on the next listing that names it. | this spec section 3; `MURMURE-486` | `ambre_logic::spaces::tests::a_space_with_nothing_readable_fails_to_open` -- the view is told; `ambre_murmure::ui::sidebar::entries::tests::a_space_that_failed_opens_anew_on_the_next_listing` -- its channels stay drawn, and the next listing opens it once; `ambre_murmure::tests::chrome_relay::a_space_that_cannot_open_is_told_and_opens_anew` -- one toast without the cause, then one new open | none | verified |
| `MURMURE-1005` | `FAIL` | Given a space refused because no device of the user followed its invite link, the notice MUST ask the user to open that link. | this spec section 3; `MURMURE-550`; `ambre-spec-membership.md`, `SYNC-235`, `SYNC-427` | `ambre_logic::spaces::tests::a_space_with_no_pin_asks_for_its_invite_link` -- any other failure stays a space that could not open; `ambre_murmure::ui::notices::tests::a_space_with_no_pin_asks_for_its_link` -- the words of the notice | none | verified |
| `MURMURE-580` | `FAIL` | Given a channel creation, join, delete or leave that failed, the client MUST tell the user, without the cause. | this spec section 3; `MURMURE-549` | `ambre_murmure::tests::chrome_relay::a_channel_change_that_failed_is_told` -- one toast, and the cause stays in the log | none | verified |
| `MURMURE-581` | `FAIL` | Given a direct message request that failed, the client MUST tell the user, and the text MUST NOT carry the cause. | this spec section 3; `MURMURE-580` | `ambre_murmure::ui::notices::tests::a_direct_message_that_failed_is_told_without_its_cause` -- one warning, a fixed text; type-level -- the failed event carries no cause, which the Logic thread logs | none | verified |

### 1.3 Go back on a phone

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-168` | `POST` | Back from a thread MUST show its channel at the root message; back from a channel MUST show the channel list. | this spec section 3 | `ambre_murmure::ui::layout::tests::back_from_a_thread_shows_its_channel_at_the_root_then_the_list` -- the pane before a thread, a channel and the list; `ambre_app::shell::murmure_regions::back_shows_the_channel_at_the_root_then_the_list` -- the back control clicked twice on a phone | none | verified |
| `MURMURE-169` | `FRAME` | Going back MUST NOT move a read cursor. | this spec section 3 | `ambre_app::shell::murmure_regions::back_shows_the_channel_at_the_root_then_the_list` -- the back control writes the pane alone; structural -- going back is a value of the pane, and the shell holding the control holds no command sender | none | verified |

### 1.4 Show two channels side by side

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-383` | `POST` | Opening a channel beside the current one MUST show both, each with its message list and its composer. | this spec section 3 | not built | unbuilt -- lands with the `Two channels side by side` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-384` | `POST` | A command MUST move the focus from one pane to the other. | this spec section 3; `MURMURE-170` | not built | unbuilt -- lands with the `Two channels side by side` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-385` | `POST` | Closing a pane MUST give its width back to the other. | this spec section 3 | not built | unbuilt -- lands with the `Two channels side by side` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-386` | `FRAME` | A split view MUST NOT hold in view more than the documents of the two channels it shows. | this spec section 3; `RESID-003` | not built | unbuilt -- lands with the `Two channels side by side` Story (`ambre-roadmap.md` E5) | unimplemented |

### 1.5 Switch the space shown

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-712` | `POST` | Choosing a space in the space switcher, or its chord of `ambre-spec-murmure-keyboard.md section 3`, MUST show that space in the sidebar. | this spec section 3, the sidebar; `ambre-spec-murmure-keyboard.md section 3` | `ambre_app::shell::murmure_regions::the_space_switcher_names_the_space_and_lists_each_one` -- wasm tier: a choice shows the space; `ambre_chrome::command::digit_tests::a_shifted_digit_chord_reads_the_key_and_not_the_character`; structural -- each command of `SHOW_SPACE` runs `show_space` of its rank | none | verified |
| `MURMURE-713` | `FRAME` | Switching the space shown MUST NOT change the channel the view shows, nor move a read cursor, nor open or join a channel. | this spec section 3, the sidebar | `ambre_app::shell::murmure_regions::the_space_switcher_names_the_space_and_lists_each_one` -- wasm tier: a choice sends nothing; structural -- `show_space` sets two signals of the relay | none | verified |

### 1.6 Change the tab on a phone

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-717` | `POST` | A press on a tab MUST show its view in place of the channel list. | this spec section 3, the phone | `ambre_murmure::ui::sidebar::entries::tests::a_tab_shows_its_view_in_place_of_the_list`; `ambre_app::shell::murmure_regions::the_bar_of_tabs_shows_on_the_phone_list_alone` -- wasm tier | none | verified |
| `MURMURE-718` | `FRAME` | A press on a tab MUST NOT move a read cursor, nor write into a channel. | this spec section 3, the phone | `ambre_app::shell::murmure_regions::the_bar_of_tabs_shows_on_the_phone_list_alone` -- wasm tier: a tab sends nothing | none | verified |

### 1.7 Draw the header and the sidebar

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-752` | `OBS` | The header of a Murmure page MUST name Murmure after the Ambre mark. | this spec section 3, the look of the sidebar; `ambre-spec-shell.md section 2` | `ambre_app::shell::app_root::root::tests::a_murmure_header_names_murmure_and_goes_to_a_channel` -- wasm tier, a Toile header names no application | none | verified |
| `MURMURE-753` | `OBS` | The search field of a Murmure header MUST read that it searches and goes to a channel. | this spec section 3, the look of the sidebar; `MURMURE-172` | `ambre_app::shell::app_root::root::tests::a_murmure_header_names_murmure_and_goes_to_a_channel` -- wasm tier, the words and the accessible name of the field | none | verified |
| `MURMURE-754` | `OBS` | The space switcher MUST show the mark of the space shown before its name: its initials on its colour. | this spec section 3, the look of the sidebar; `MURMURE-711` | `ambre_murmure::ui::sidebar::entries::tests::a_space_head_shows_its_mark_and_a_dot_while_a_channel_of_it_has_activity`; `ambre_app::shell::murmure_regions::the_space_switcher_names_the_space_and_lists_each_one` -- wasm tier | none | verified |
| `MURMURE-755` | `OBS` | The open switcher MUST list each space with its mark, a tick on the space shown, a dot on another space with activity, and its chord. | this spec section 3, the look of the sidebar; `MURMURE-711`, `MURMURE-165` | `ambre_murmure::ui::sidebar::entries::tests::a_space_head_shows_its_mark_and_a_dot_while_a_channel_of_it_has_activity`; `ambre_app::shell::murmure_regions::the_space_switcher_names_the_space_and_lists_each_one` -- wasm tier: the mark, the tick, the dot and the chord | none | verified |
| `MURMURE-839` | `OBS` | The header of a Murmure page MUST show no chevron after the name of Murmure. | this spec section 3, the look of the sidebar; `MURMURE-752` | `ambre_app::shell::app_root::root::tests::a_murmure_header_names_murmure_and_goes_to_a_channel` -- wasm tier: the brand of a Murmure header holds no icon, and a Prose header keeps its chevron | none | verified |
| `MURMURE-840` | `OBS` | A row of the open switcher MUST show the keyboard focus by its ground, with no outline. | this spec section 3, the look of the sidebar; `MURMURE-755`; `CHROME-026` | `ambre_app::shell::murmure_regions::the_space_switcher_names_the_space_and_lists_each_one` -- wasm tier: the focused first row draws no outline, and the row of the space shown keeps the ground of the accent | none | verified |
| `MURMURE-757` | `OBS` | Under the phone width, the switcher MUST head the channel list, and open the spaces on a sheet from the bottom edge. | this spec section 3, the look of the sidebar; `MURMURE-160` | `ambre_app::shell::murmure_regions::a_phone_opens_the_spaces_on_a_sheet_and_the_screen_on_the_whole_view` -- wasm tier, at 390 px | none | verified |
| `MURMURE-758` | `OBS` | The head of a group MUST read its title in capitals. | this spec section 3, the look of the sidebar; `MURMURE-720` | `ambre_app::shell::murmure_regions::the_sidebar_draws_the_look_of_the_mockup` -- wasm tier | none | verified |
| `MURMURE-759` | `OBS` | A public channel MUST show a hash before its name, a private channel a lock, and a direct message the avatar of its other member. | this spec section 3, the look of the sidebar; `MURMURE-163` | `ambre_app::shell::murmure_regions::the_sidebar_draws_the_look_of_the_mockup` -- wasm tier | none | verified |
| `MURMURE-760` | `OBS` | A channel with activity MUST show its name in bold. | this spec section 3, the look of the sidebar; `MURMURE-165` | `ambre_app::shell::murmure_regions::the_sidebar_draws_the_look_of_the_mockup` -- wasm tier | none | verified |
| `MURMURE-761` | `OBS` | The mentions of a channel MUST show on a badge of the mention colour, and its unread messages past them as a plain count. | this spec section 3, the look of the sidebar; `MURMURE-165` | `ambre_app::shell::murmure_regions::the_sidebar_draws_the_look_of_the_mockup` -- wasm tier, the badge on the mention token | none | verified |
| `MURMURE-762` | `OBS` | The entry of the channel the view shows MUST sit on the surface colour, raised above the ground of the sidebar. | this spec section 3, the look of the sidebar | `ambre_app::shell::murmure_regions::the_sidebar_draws_the_look_of_the_mockup` -- wasm tier, the surface on the sunken ground and a shadow | none | verified |
| `MURMURE-763` | `OBS` | Under the entry of the channel shown, a live call the page is not in MUST show that a call is in progress, and the time since it started. | this spec section 3, the look of the sidebar; `MURMURE-689` | `ambre_app::shell::murmure_regions::the_channel_shown_reads_since_when_its_call_runs` -- wasm tier | none | verified |
| `MURMURE-818` | `OBS` | The channel list MUST open on three shortcuts above its groups: `Followed threads`, `Unread` and `Bookmarks`, each with its icon. | this spec section 3, the sidebar shortcuts; `MURMURE-758` | `ambre_app::shell::murmure_regions::the_shortcuts_head_the_list_and_unread_narrows_it` -- wasm tier: the three names, before the first group | none | verified |
| `MURMURE-819` | `OBS` | The `Unread` shortcut MUST show the count of the channels of the space shown with unread messages, and no count at zero. | this spec section 3, the sidebar shortcuts; `MURMURE-165` | `ambre_murmure::ui::sidebar::entries::tests::the_unread_view_keeps_the_channels_it_counts_and_the_one_shown` -- the count; `ambre_app::shell::murmure_regions::the_shortcuts_head_the_list_and_unread_narrows_it` -- wasm tier: no count, then 2 | none | verified |
| `MURMURE-821` | `OBS` | While no view lies behind them, the `Followed threads` and `Bookmarks` shortcuts MUST read as unavailable. | this spec section 3, the sidebar shortcuts | `ambre_app::shell::murmure_regions::the_shortcuts_head_the_list_and_unread_narrows_it` -- wasm tier: each is `aria-disabled` | none | verified |
| `MURMURE-826` | `OBS` | The `Followed threads` shortcut MUST show a badge of the followed threads with unread replies. | this spec section 3, the sidebar shortcuts; `MURMURE-292` | not built | unbuilt -- lands with the `Followed threads` Story (`ambre-roadmap.md` V1) | unimplemented |

### 1.8 Open the screen of a space

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-756` | `POST` | The last row of the open switcher MUST open the screen that creates or joins a space. | this spec section 3, the look of the sidebar; `features/ambre-spec-murmure-spaces.md section 4` | `ambre_app::shell::murmure_regions::the_space_switcher_names_the_space_and_lists_each_one` -- wasm tier | none | verified |
| `MURMURE-775` | `FRAME` | Opening the list of spaces or the screen of a space MUST NOT send anything, show another space or move a read cursor. | this spec section 3, the look of the sidebar; `MURMURE-713` | `ambre_app::shell::murmure_regions::the_space_switcher_names_the_space_and_lists_each_one` -- wasm tier: the list and the screen open and send nothing | none | verified |

### 1.9 Press a control of the channel header

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-780` | `POST` | A press on the join of the channel header MUST bring the member into the call of the channel. | this spec section 3, the channel header; `MURMURE-594` | `ambre_murmure::ui::call_controls::tests::a_live_call_offers_a_join_that_counts_its_members`; structural -- the join runs the start of its channel, the verb of the call button; `ambre_sync::call_link::tests::a_start_seated_in_the_live_call_of_its_channel_joins_it` -- the relay seats that start in the live call; `ambre_belt::murmure::tests::a_member_changes_its_microphone_during_a_call_with_no_gap` -- browser tier, a press on the join opens the microphone for the call | none | verified |
| `MURMURE-783` | `POST` | A press on the search control MUST open the search box of the command bar, and a second press MUST close it. | this spec section 3, the channel header; `MURMURE-213` | `ambre_app::shell::murmure_regions::the_search_control_opens_the_box_and_closes_it` -- wasm tier: two presses open the box and close it, and the control reads its expanded state | none | verified |
| `MURMURE-794` | `FRAME` | A press on the join or the search control of the channel header MUST NOT move a read cursor. | this spec section 3, the channel header; `MURMURE-413` | `ambre_app::shell::murmure_regions::the_search_control_opens_the_box_and_closes_it` -- wasm tier: the search sends nothing; structural -- the join opens the call client of the page, as the call button does, and that client moves no read cursor | none | verified |
| `MURMURE-943` | `POST` | Each act of the pairs of section 4 MUST come off by its control, after the page is loaded again. | this spec section 4, the pairs | `ambre_murmure::ui::view::state::tests::opposites::a_message_sent_is_deleted_after_the_channel_is_opened_again`; `ambre_murmure::ui::view::state::tests::opposites::a_reaction_comes_off_after_the_channel_is_opened_again` -- each acts through the keys and the menu of the message, opens the channel from its two documents, and takes the act back; `ambre_belt::murmure::tests::a_public_channel_opens_for_everyone_after_a_member_left_it`; `ambre_belt::murmure::tests::opposites::a_mute_and_an_unread_mark_are_taken_back_after_a_reload` -- in the browser tier, each act holds over a reload, then ends | none | verified |

### 1.10 Read the thread pane

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-804` | `OBS` | Over the desktop width, the thread pane MUST head its canvas with `Thread` in bold, then a middle dot and its channel as a sentence names it, in the faint ink, then a close at its right end. | this spec section 3, the thread pane; `MURMURE-158` | `ambre_app::shell::murmure_regions::the_thread_pane_names_its_channel_and_closes_to_the_root` -- wasm tier at 1025 pixels: the words, the weight, the ink, a header 52 pixels tall over the canvas, and no header at 1024 pixels | none | verified |
| `MURMURE-855` | `OBS` | Over the desktop width, the docked thread MUST take a column 330 pixels wide, its border included, and the channel the rest. | this spec section 3, the thread pane; `MURMURE-158` | `ambre_app::shell::murmure_regions::the_docked_thread_takes_a_column_330_pixels_wide` -- wasm tier at 1025 and 1400 pixels: the panel 330 pixels wide and the three regions filling the frame, and the member list in the same column | none | verified |

### 1.11 Close the thread pane

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-805` | `POST` | A press on the close of the thread pane MUST show the channel at the root. | this spec section 3, the thread pane; `MURMURE-168` | `ambre_app::shell::murmure_regions::the_thread_pane_names_its_channel_and_closes_to_the_root` -- wasm tier: a named button, and the pane after the press | none | verified |
| `MURMURE-803` | `FRAME` | A press on the close of the thread pane MUST NOT send anything. | this spec section 3, the thread pane; `MURMURE-169` | `ambre_app::shell::murmure_regions::the_thread_pane_names_its_channel_and_closes_to_the_root` -- wasm tier: no command after the press | none | verified |

### 1.12 Press a sidebar shortcut

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-820` | `POST` | A press on `Unread` MUST narrow the channel list to the channels with unread messages and the channel shown, and a second press MUST show every channel again. | this spec section 3, the sidebar shortcuts; `MURMURE-819` | `ambre_murmure::ui::sidebar::entries::tests::the_unread_view_keeps_the_channels_it_counts_and_the_one_shown`; `ambre_app::shell::murmure_regions::the_shortcuts_head_the_list_and_unread_narrows_it` -- wasm tier: the names before and after each press | none | verified |
| `MURMURE-827` | `POST` | A press on the `Bookmarks` shortcut MUST list the messages the member bookmarked. | this spec section 3, the sidebar shortcuts; `MURMURE-277` | not built | unbuilt -- lands with the `Pin, bookmark and copy link` Story (`ambre-roadmap.md` V1) | unimplemented |
| `MURMURE-822` | `FRAME` | A press on a sidebar shortcut MUST NOT send anything, nor move a read cursor. | this spec section 3, the sidebar shortcuts; `MURMURE-718` | `ambre_app::shell::murmure_regions::the_shortcuts_head_the_list_and_unread_narrows_it` -- wasm tier: the three presses send nothing | none | verified |

### 1.13 Draw the ready card of a space

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-823` | `OBS` | While the space shown holds no channel and the user owns it, the content region MUST show its ready card in place of the channel, on the surface colour: its mark, `<name> is ready`, and a line that the user is its owner and only member. | this spec section 3, the ready card; `MURMURE-773` | `ambre_app::shell::murmure_regions::a_space_with_no_channel_shows_its_ready_card` -- wasm tier: a viewer sees no card, an owner sees it on the surface colour, a space with channels shows none | none | verified |
| `MURMURE-824` | `OBS` | While the ready card shows, the command bar MUST read the name of the space and `Only you, for now`, and no control of a channel. | this spec section 3, the ready card; `MURMURE-777` | `ambre_app::shell::murmure_regions::a_space_with_no_channel_shows_its_ready_card` -- wasm tier: the name, the words, no hash, the tools hidden, no composer controls | none | verified |

### 1.14 Press a control of the ready card

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-825` | `POST` | A press on `Create a channel` or `Invite people` of the ready card MUST open the form of that control of the space, which acts as in the sidebar. | this spec section 3, the ready card; `MURMURE-584`, `MURMURE-585` | `ambre_app::shell::murmure_regions::a_space_with_no_channel_shows_its_ready_card` -- wasm tier: a create from the card sends the channel to the Logic thread | none | verified |
| `MURMURE-828` | `FRAME` | The ready card, shown or pressed, MUST NOT send anything before a form submits, nor change the pane. | this spec section 3, the ready card; `MURMURE-775` | `ambre_app::shell::murmure_regions::a_space_with_no_channel_shows_its_ready_card` -- wasm tier: the catalogue that shows it and the press that opens a form send nothing, and the pane keeps its channel | none | verified |

* **Budget.** none of its own: the chrome regions are DOM, and the message list holds the frame
  budget of `ambre-spec-budgets.md section 2`.
* **Boundary.** none: the width of a window never leaves the client.
* **Verification.** 77 `verified`, 7 `unimplemented`. The regions, the back control, the rows of the
  shell, the sidebar entries and the list of the shown channel are built. The split view is not.

---

## 2. WHAT EACH USER SEES

| Alice does | At the width | Alice sees | Test |
|---|---|---|---|
| opens a thread | desktop | the sidebar, the channel and the thread, side by side (`MURMURE-158`) | `ambre_app::shell::murmure_regions::a_desktop_shows_the_sidebar_the_channel_and_the_thread_side_by_side` |
| opens a thread | tablet | the sidebar and the thread, with a way back to the channel (`MURMURE-159`) | `ambre_app::shell::murmure_regions::a_tablet_thread_replaces_the_channel_with_a_way_back` |
| opens a thread, then goes back | phone | the thread alone, then the channel at the root message (`MURMURE-168`) | `ambre_app::shell::murmure_regions::back_shows_the_channel_at_the_root_then_the_list` |
| widens the window from phone to desktop | phone, then desktop | the same channel, now with the sidebar beside it (`MURMURE-161`) | `ambre_app::shell::murmure_regions::the_layout_reads_the_three_widths` |

---

## 3. MODEL

**CRDT containers.** none. The layout holds view state, which no peer shares.

**The three regions, per width.** The widths are those of `ambre-spec-adaptive-layout.md section 2`.

| Region | Phone | Tablet | Desktop |
|---|---|---|---|
| the sidebar | a view of its own | beside the message list, collapsible | persistent |
| the message list | a view of its own | beside the sidebar | the centre column |
| the thread | a view of its own | in place of the message list | a right column, opened on demand |
| the member list | a view of its own | in place of the message list | the right column, in place of a thread |

**Two channels side by side.** Over the desktop width, a second channel opens beside the first,
with its own list and composer (`MURMURE-383`). The window narrows, and the second pane closes
(`MURMURE-382`). Each pane keeps its documents in view, and no more (`MURMURE-386`).

On a phone, the application switcher of the suite stays the drawer the adaptive layout declares.
The channel list is a Murmure view inside it, not a second drawer.

**The phone, a stack and a bar of tabs.** Under the phone width the views stack: the channel list
is the home, a channel stacks on it and a thread on the channel (`MURMURE-160`). Back pops one
view, as the gesture of the browser does (`MURMURE-168`).

The channel list carries a bar of tabs on the bottom edge of the screen, however long the list.
The tabs are the channels, the direct messages and the search (`MURMURE-715`). The switcher at
the top of the list names the space, and no other row of the list repeats the name
(`MURMURE-869`). The search sits on the row of the switcher, and no empty row stands above it
(`MURMURE-873`). A tab shows its view in place of the list (`MURMURE-717`). The bar leaves with
the list, so a channel and a thread keep their height for the messages and the composer
(`MURMURE-716`).

The bar is Murmure's, and no other application lays one out. `ambre-spec-shell.md` binds Prose,
Trame and Toile alone, and its bans name a toolbar, a bar of menus and a button of commands
(`CHROME-159` to `CHROME-161`). A bar of tabs holds no command: it moves between three views, as
the back control does. The adaptive layout already declares a bottom bar for the navigation of a
phone (`ambre-spec-adaptive-layout.md section 2`).

**The fold of the sidebar.** Over the phone width, the sidebar sits beside the channel. Its fold
control `<` shows at every such width, the desktop included. It folds the sidebar to a strip that
keeps the unfold control (`MURMURE-161`). The fold is a setting of the account, in the `murmure`
section. So a sidebar folded on one device folds on each other device (`MURMURE-844`).

Under the phone width the sidebar is a view of its own. It lays out no fold control, and the
channel list stays whole under a fold of the account. The `<` of a thread goes back to its channel
at the root, at every width (`MURMURE-168`).

**The sidebar shows one space.** The space switcher at its top names the space shown and lists
every space of the user (`MURMURE-711`). The sidebar groups the categories, the private channels
and the channels to join of that space alone (`MURMURE-163`). The direct messages belong to no
space, so every space shows them all. A choice in the switcher, or its chord, shows another space
(`MURMURE-712`). The channel the view shows stays, and nothing opens or joins (`MURMURE-713`).

**The look of the sidebar.** The header names Murmure after the Ambre mark (`MURMURE-752`). Its
search field reads that it searches and goes to, since the palette lists the channels first
(`MURMURE-753`). The switcher shows the mark of the space shown: its initials on its colour
(`MURMURE-754`). Open, it lists each space with its mark, a tick, a dot and its chord
(`MURMURE-755`).

Its last row opens the screen that creates or joins a space (`MURMURE-756`). Neither opening
sends anything (`MURMURE-775`). The open list takes the focus on its first row (`CHROME-026`).
A row shows that focus by its ground, as a menu of the header does, and never by an outline
(`MURMURE-840`).

The header shows no chevron after `Murmure` (`MURMURE-839`).

On a phone the switcher heads the channel list. Its spaces open on a sheet from the bottom edge,
within reach of the thumb (`MURMURE-757`).

Each group heads with its title in capitals (`MURMURE-758`). An entry starts with a hash, a lock
or the avatar of the other member (`MURMURE-759`). Activity sets the name in bold
(`MURMURE-760`). The mentions take a badge of the mention colour, the rest a plain count
(`MURMURE-761`). The channel shown sits on the surface, above the sunken ground (`MURMURE-762`).
Under it, a call the page is not in reads the time since its call message (`MURMURE-763`).

**The sidebar shortcuts.** Three shortcuts head the channel list, above its groups
(`MURMURE-818`). `Unread` counts the channels of the space shown with unread messages
(`MURMURE-819`). A press narrows the list to them and to the channel shown, and a second press
shows every channel (`MURMURE-820`). No press sends anything (`MURMURE-822`).

The page holds no followed thread and no bookmark yet. So `Followed threads` and `Bookmarks` read
as unavailable (`MURMURE-821`), until their stories bring the badge and the list (`MURMURE-826`,
`MURMURE-827`).

**The ready card.** A space with no channel opens on nothing to read. When the user owns it, its
card takes the place of the channel, on the surface colour (`MURMURE-823`). The card shows the mark,
`<name> is ready` and a line that the user is its owner and only member. The command bar reads the
name of the space and `Only you, for now` (`MURMURE-824`).

The card holds the two controls of the space box of the sidebar (`MURMURE-825`). It sends nothing
before a form submits (`MURMURE-828`). A member who does not own the space sees the
channel they left.

| The mockup draws | The sidebar draws | Why |
|---|---|---|
| a badge on `Followed threads` | no badge, and no view | no followed thread yet: `Followed threads` (`ambre-roadmap.md` V1) |
| `Bookmarks` lists the bookmarks | no view | no bookmark yet: `Pin, bookmark and copy link` (`ambre-roadmap.md` V1) |
| `Ctrl 1` to `Ctrl 9` | `Alt+Shift+1` to `Alt+Shift+9` | the browser takes `Ctrl` and a digit (`ambre-spec-murmure-keyboard.md section 5`) |
| a forum icon | no forum | the `Forum channels` Story (`ambre-roadmap.md` V1) |

**The channel header.** The command bar holds it, on the ground of the page and under a line
(`MURMURE-428`). It reads the icon of the channel and its name in bold (`MURMURE-777`), then the topic of the
channel, in a muted ink (`MURMURE-778`). The controls close it on the right, as icons.

| Order | Control | Shows |
|---|---|---|
| 1 | the join | a green pill, `Join` and the count, while the channel holds a call the page is not in (`MURMURE-779`) |
| 2 | the pins | the pin and the count of pins (`MURMURE-781`) |
| 3 | the members | the member list of the space, for a public channel of a space |
| 4 | the search | the search box of the command bar (`MURMURE-783`) |

The join runs the verb of the call button: a start that finds a live call seats the member in it
(`MURMURE-780`, `MURMURE-594`). Out of a call, with no call in the channel, the call button stays.
During a call of the channel, the call controls take the place of the join. Each control is a
button with a name that takes the focus (`MURMURE-784`).

The sidebar sits beside a channel over the phone width, so the header shows no back control
there (`MURMURE-786`). A thread in place of its channel keeps its back control. Over the desktop
width the thread docks beside the channel, so the header shows none there either.

Under the phone width, the header keeps the back control, the name, the join as the phone and its
count, and the members (`MURMURE-785`). The topic, the bell, the hide, the pins and the search leave
it, since the width holds the name alone. The menu of the name holds the bell, the hide and the
pins. A direct message keeps the control of its pins there, since its menu has none, and so does an
open list of pins. A name that is still too long ends on an ellipsis (`MURMURE-1004`).

**A channel in a sentence.** A public channel carries a `#` before its name. A private channel and
a direct message carry none, since a hash would say that the whole space reads them.

**The thread pane.** Over the desktop width the thread docks at the right of the channel. It takes a
column 330 pixels wide, under a header of its own (`MURMURE-855`, `MURMURE-804`). It reads `Thread`
in bold, then a middle dot and the name of its channel in the faint ink. A close ends it at the
right. It goes back to the channel at the root, as Escape in the thread does, and sends nothing
(`MURMURE-805`, `MURMURE-803`).

Below the desktop width the thread takes the place of the channel, and the pane shows no
header. The back control of the command bar stays at every width, since a width query adds and
never hides (`CHROME-031`). The mockup draws none beside a docked thread. The root heads the
replies, and its composer draws the frame of a channel (the Murmure threads and composer specs).

**The rows of the shell.** Murmure fills the grid of `ambre-spec-chrome.md section 2` as below.

| Row | Murmure puts there |
|---|---|
| header | the space, the sync state and the account |
| command bar | the header of the current channel: its name, its topic, the pins, the members, the call and the search (`MURMURE-428`) |
| formula bar | nothing: the row is absent |
| content | one canvas cell per list of messages, each with its composer under it. The sidebar is the sidebar region of the chrome, beside the content |
| tab strip | nothing: the row is absent |
| status bar | nothing: the row is absent (`MURMURE-429`). The frame read-out opens from the palette, in the overlay layer of the list (`CANVAS-016`) |

**The view state.**

```rust
pub enum MurmurePane {
    ChannelList,
    Channel { channel: Id<Channel>, at: Option<MessageRef> },
    Thread { channel: Id<Channel>, root: MessageRef },
    Members { channel: Id<Channel> },
}
pub struct MessageRef { pub segment: Id<Segment>, pub message: Id<Message> }
pub struct SidebarSection { pub group: SidebarGroup, pub title: Option<Validated<Name>>, pub entries: Vec<SidebarEntry> }
pub struct SidebarEntry { pub channel: Id<Channel>, pub name: Option<Validated<Name>>, pub activity: Activity }
pub enum SidebarGroup { Category { space: Id<Space>, category: Option<Id<Category>> }, Private, Direct, ToJoin }
pub enum Activity { None, Some, Count { messages: Count<Unread>, mentions: Count<Mentions> } }
```

The sidebar is rebuilt from what the Logic thread hands the view. That is the channels of the user,
the catalogue of each space they name, the activity answer and the names of open channels. A space
named for the first time is opened for its catalogue. Drawing the sidebar sends nothing.
Selecting a joined channel opens it once, and selecting one to join joins it in its space.

A channel that could not open is told with no cause, and its next selection opens it anew
(`MURMURE-549`). A space that could not open is told too, and the next listing opens it anew
(`MURMURE-550`). A space whose invite link the user followed on no device asks for that link instead
(`MURMURE-1005`).

**A name, then a hint, then the members.** A channel shows what its `meta` reads once open, else the
name sealed beside it (`MURMURE-490`). A direct message with neither shows its other members' display
names, as the relay lists them (`MURMURE-492`). That name is composed for display and never stored.

**The sealed name is a hint.** A seal that failed to reach the relay, or two renames racing, leave
an older name. A relay can also serve an older seal, and never forge or read one. So an open
channel whose `meta` reads another name than the latest listing seals that name again
(`ambre-spec-murmure-channels.md`, `MURMURE-682`). The new seal reaches every member, so a stale
hint lasts until one member opens the channel.

A member that only reads `meta` shows what `meta` reads and seals nothing, so its stale hint waits
for a writer (`ambre-spec-sync.md`, `SYNC-318`). Its hint keeps the listed name, so the same client
still reads it as stale once it can write `meta` (`ambre-spec-murmure-channels.md`, `MURMURE-729`).

A channel keeps the message it shows, so back from a thread lands on its root (`MURMURE-168`).
The pane names the region in focus, and the stylesheet alone decides which regions sit beside it.
The member list of a space takes the panel a thread takes, beside the public channel it was opened
from (`ambre-spec-murmure-members.md`). Back from it shows that channel.

**Code.** `crates/ambre-murmure/src/ui/layout.rs` holds the pane, and
`crates/ambre-murmure/src/ui/sidebar/entries.rs` the sidebar.
`crates/ambre-murmure/src/chrome/shell.rs` maps them onto the regions of
`crates/ambre-chrome/src/app_shell.rs`, and the relay absorbs the events, in
`crates/ambre-murmure/src/chrome/relay/absorb.rs`. The launcher mounts them in
`crates/ambre-app/src/shell/app_root/root.rs`, and `crates/ambre-app/styles.css` lays them out.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| a channel in the sidebar | the channel opens in the message list (`MURMURE-166`) |
| a reply count under a root | the thread opens, in the region its width gives it |
| the members button of a channel header | the member list of the space opens in the panel, and a second press closes it (`MURMURE-441`) |
| the join of a channel header | the member joins the call of the channel (`MURMURE-780`) |
| the search button of a channel header | the search box opens, and a second press closes it (`MURMURE-783`) |
| the back control on a phone or a tablet | the previous view (`MURMURE-168`) |
| the fold control of the sidebar over the phone width | the sidebar folds to a strip, and stays reachable; the account keeps the fold (`MURMURE-161`, `MURMURE-844`) |

The sidebar and the header of each pane are DOM chrome. Every list of messages is canvas content,
in a cell of its own (`MURMURE-421`).

**The pairs.** Each act has a control that takes it back in a later session. An undo is not one.

| Act | What takes it back |
|---|---|
| send a message | delete it from its menu (`MURMURE-943`) |
| react to a message | a press on the chip (`MURMURE-943`, `MURMURE-096`) |
| silence a channel | the same dialog (`MURMURE-943`) |
| mark a message unread | open the channel (`MURMURE-943`, `MURMURE-117`) |
| leave a public channel | join it again from the sidebar (`MURMURE-943`) |


---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The fold of the sidebar follows the account | the fold kept on each device | a person who folds the sidebar on a laptop finds it open on the desktop, as the fold of the context panel would without `SETTINGS-026` |
| Three columns on a desktop | a rail of space icons before the sidebar | more permanent chrome, against the rule that the messaging view stays minimal |
| Three columns on a desktop | the thread over the message list | the user loses the channel while reading the thread |
| No zoom of its own | the zoom model of the editors, with its chip | Murmure is no editor, and a chat has no page or board to fit. The browser zoom scales the chrome and the lists together (`ambre-spec-high-density.md`) |
| The channel header in the command bar | a status bar under the conversation | a chat has no count or mode to report, and the row costs a line of messages on a phone |
| One view at a time on a phone | a drawer that slides the sidebar in | the edge gesture fights the back gesture of the browser, and its swipe fights the horizontal scroll of the call band |
| A bar of tabs on the phone list alone | the bar on every view of the phone | it would take a row of height from the messages and the composer of a channel, which a thread and a call already share |
| One space at a time in the sidebar | every space in one long sidebar | a member of three spaces scrolls past two of them to reach a channel, and the categories of two spaces mix |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The members a direct message shows can be stale.** They are read with the listing, so a
  member who leaves or renames shows as before until the next one. A long list is never shortened.
  It lands with the `A composed name that follows its members` Story (`ambre-roadmap.md` E5).
* **The name a closed channel shows can be stale until one member opens it.** A member who never
  opens it shows the older name, since only an open reads what `meta` holds
  (`ambre-spec-murmure-channels.md`, `MURMURE-682`).
* **A space that failed waits for the next listing.** No timer opens it again, so a quiet session
  shows its channels to join only once a listing comes. A retry on a delay is not ruled.
* **A space made before the relay knew spaces, and with no channel, is not listed.** Only dev data
  holds one: the relay learns a space at its creation, or from its channels.
* **The personal order of the sidebar is not here.** Groups, order, mute, hide and bookmarks are
  `features/ambre-spec-murmure-sidebar.md`.
