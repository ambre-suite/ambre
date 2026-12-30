# AMBRE -- FEATURE: CALLS FROM A CHANNEL
**Type:** Vertical (feature)

> A member starts an audio and video call from a channel in one click. The members of the channel
> join it, and the call is encrypted end to end.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `MURMURE`, shared with
`ambre-spec-murmure-schema.md` and every feature of this application.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-407` | `INV` | A call started from a channel MUST admit the members of that channel alone. | this spec section 3; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-019`) | `ambre_server::ws::handler::call::tests::a_member_joins_under_pseudonyms_the_relay_draws_per_join` -- database tier: a stranger to the channel takes no seat; `ambre_sync::call::tests::a_joiner_outside_the_channel_gets_no_wrap` -- no key reaches a joiner the log does not hold | none | verified |
| `MURMURE-594` | `CONC` | Two members who start a call in one channel at once MUST sit in one call, named by one call message. | this spec section 3, racing starts; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-160`) | `ambre_server::ws::handler::call::tests::two_starts_at_once_make_one_call_that_holds_both_starters` -- database tier: one room, a roster of both starters, and a new call once the last left; `ambre_sync::call_link::tests::a_start_seated_in_the_live_call_of_its_channel_joins_it` -- the start the relay seats in another call posts no call message | none | verified |
| `MURMURE-592` | `OBS` | Given a call message with no end written, whose call the relay holds no state of, the reader MUST show the call ended. | this spec section 3, the end of a call; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-070`) | `ambre_murmure::logic::call_tests::a_call_message_shows_who_is_in_it_then_ended_once_the_relay_holds_no_state`; `ambre_server::ws::handler::call::tests::a_call_whose_last_seat_stops_its_heartbeat_reads_as_gone` -- database tier; `ambre_belt::murmure::tests::a_call_whose_last_participant_crashed_reads_ended` -- browser tier, under Chrome and under Firefox | none | verified |
| `MURMURE-602` | `OBS` | Given a microphone that the browser refuses or does not have, the header MUST show why the call did not start, and that no call waits for an answer. | this spec section 3, the call controls | `ambre_murmure::ui::call_controls::tests::a_refusal_says_why_and_leaves_the_call_button`; `ambre_app::shell::murmure_regions::the_call_controls_name_themselves_and_take_the_focus` -- wasm tier: the refusal is an alert beside the call button; `ambre_belt::murmure::tests::a_refused_microphone_starts_no_call_and_says_why` -- browser tier, under Chrome and under Firefox: a refusal and a missing device each read their reason; `ambre_app::shell::murmure_walk::a_refused_microphone_leaves_no_call_that_waits` -- wasm tier, a direct message | none | verified |
| `MURMURE-728` | `OBS` | While the page is in a call, the header of another channel, and of a pane that shows no channel, MUST offer no call control. | this spec section 3, the call controls; `MURMURE-696`; `MURMURE-697` | `ambre_murmure::ui::call_controls::tests::the_header_away_from_the_call_offers_no_call_control` -- the call floats on each such pane, so its bubble or its pill holds the controls; `ambre_app::shell::murmure_regions::the_call_floats_away_from_its_channel_and_brings_it_back` -- wasm tier: the header holds none until the way back shows the channel of the call | none | verified |
| `MURMURE-605` | `INV` | Each call control MUST carry an accessible name and take the keyboard focus, and mute MUST carry its pressed state. | this spec section 3, the call controls; `1-Foundations/ambre-spec-accessibility.md section 2` (`CHROME-022`) | `ambre_app::shell::murmure_regions::the_call_controls_name_themselves_and_take_the_focus` -- wasm tier: each control is a button with its name that takes the focus, and mute reads its pressed state; `ambre_belt::murmure::tests::a_call_from_the_header_of_a_direct_message_mutes_and_hangs_up` -- browser tier, under Chrome and under Firefox: the call button names itself and takes the focus | none | verified |
| `MURMURE-730` | `INV` | Each icon of the call controls, of the call bubble and of the ring MUST reach a command of the Murmure table. | this spec section 3, the call controls; `1-Foundations/ambre-spec-shell.md section 2` (`CHROME-185`) | `ambre_murmure::ui::commands::registry::tests::each_call_command_names_one_verb_and_back` -- each verb has one command of the table; `ambre_app::shell::murmure_regions::each_icon_of_the_call_names_its_command_in_a_tooltip` -- wasm tier, the reach of each icon is a command of `ambre_murmure::ui::commands::COMMANDS`, and the probe of untipped icons reads none | none | verified |
| `MURMURE-607` | `OBS` | The device panel MUST list each microphone the browser names, after the default one. | this spec section 3, the devices | `ambre_murmure::ui::call_devices::tests::the_panel_lists_each_named_device_after_the_default_one`; `ambre_belt::murmure::tests::a_member_changes_its_microphone_during_a_call_with_no_gap` -- browser tier, under Chrome and under Firefox: the default microphone comes first | none | verified |
| `MURMURE-608` | `OBS` | Before the browser grants the microphone, the device panel MUST show the default microphone alone, and say that the names show once the microphone is allowed. | this spec section 3, the devices | `ambre_murmure::ui::call_devices::tests::before_the_grant_the_panel_shows_the_default_microphone_alone_and_says_why`; `ambre_belt::murmure::tests::a_member_changes_its_microphone_during_a_call_with_no_gap` -- browser tier, under Chrome and under Firefox: a list with no name shows the default microphone alone, and the hint | none | verified |
| `MURMURE-609` | `OBS` | The device panel MUST offer a choice of speaker only where the browser routes the audio of a call to a chosen output. | this spec section 3, the devices; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-082`) | `ambre_murmure::ui::call_devices::tests::the_panel_lists_each_named_device_after_the_default_one` -- no element that routes, or no output by its identifier, offers no speaker; `ambre_belt::murmure::tests::a_chosen_speaker_plays_every_slot_and_gives_way_when_it_goes` -- browser tier: Chrome offers the speakers it lists, and Firefox, which lists none, offers no choice | none | verified |
| `MURMURE-610` | `OBS` | While a call uses the default device in place of a chosen one that went away, the header MUST say so. | this spec section 3, the devices; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-081`, `CALL-083`) | `ambre_belt::murmure::tests::a_member_changes_its_microphone_during_a_call_with_no_gap` -- browser tier, under Chrome and under Firefox: a status reads that the call sends the default microphone; `ambre_belt::murmure::tests::a_chosen_speaker_plays_every_slot_and_gives_way_when_it_goes` -- browser tier, under Chrome: a status reads that the call plays on the default speaker | none | verified |
| `MURMURE-611` | `INV` | Each control of the device panel MUST carry an accessible name and take the keyboard focus. | this spec section 3, the devices; `1-Foundations/ambre-spec-accessibility.md section 2` (`CHROME-022`) | `ambre_app::shell::murmure_regions::the_device_controls_name_themselves_and_take_the_focus` -- wasm tier: each chevron of the devices is a button with its name and its open state, and the choice of microphone is the shared list under its name, and each takes the focus; `ambre_app::shell::settings_dialog::tests::the_settings_dialog_holds_the_devices_of_a_call` -- wasm tier, the same list in Settings | none | verified |
| `MURMURE-845` | `OBS` | During a call, a chevron beside mute and a chevron beside the camera MUST open the device panel, in the header of the channel of the call and in the call bubble, and the header MUST offer no other control of the devices. | this spec section 3, the devices; `MURMURE-603` | `ambre_app::shell::murmure_regions::the_device_controls_name_themselves_and_take_the_focus` -- wasm tier: out of a call the header offers no control of the devices, in a call the pill reads mute, its chevron, the camera, its chevron, and each chevron opens and closes the panel; `ambre_app::shell::murmure_regions::the_bubble_draws_the_faces_and_the_controls_of_the_mockup` -- wasm tier: each chevron follows its control in the bubble, and the bubble holds the panel it opens | none | verified |
| `MURMURE-846` | `OBS` | Settings MUST offer the choice of microphone and of speaker of the device panel, in a call and out of one. | this spec section 3, the devices; `CHROME-313` | `ambre_app::shell::settings_dialog::tests::the_settings_dialog_holds_the_devices_of_a_call` -- wasm tier: the dialog holds the shared list of the microphones under its name, and a press on a row closes it; `ambre_belt::murmure::tests::a_chosen_speaker_plays_every_slot_and_gives_way_when_it_goes` -- browser tier, under Chrome: out of the call, Bob picks the speaker in Settings and the call plays on it | none | verified |
| `MURMURE-614` | `OBS` | During a call, the device panel MUST offer a volume for each other participant of the call, named by its member. | this spec section 3, the volumes; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-086`) | `ambre_belt::murmure::tests::a_participant_turned_down_stays_silent_from_slot_to_slot` -- browser tier, under Chrome and under Firefox: during the call, Ada's panel offers a volume named for Bob and one for Carol; `ambre_murmure::ui::call_volumes::tests::a_read_only_volume_offers_no_volume_for_a_participant` -- a volume read back unchanged offers the volumes | none | verified |
| `MURMURE-615` | `OBS` | Where the browser cannot set the volume of an audio element, the device panel MUST offer no volume for a participant. | this spec section 3, the volumes; `1-Foundations/ambre-spec-call-media.md section 3` | `ambre_murmure::ui::call_volumes::tests::a_read_only_volume_offers_no_volume_for_a_participant`; `ambre_belt::murmure::tests::a_participant_turned_down_stays_silent_from_slot_to_slot` -- browser tier, under Chrome and under Firefox: once an element keeps its own volume, the panel offers the gain and no volume | none | verified |
| `MURMURE-616` | `OBS` | During a call, the device panel MUST offer the gain of the microphone, a return to the automatic gain, and a meter of the level the microphone sends. | this spec section 3, the volumes; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-088`) | `ambre_belt::murmure::tests::a_gain_set_by_hand_scales_the_sound_at_one_rate` -- browser tier, under Chrome and under Firefox: the panel offers the gain and its automatic return, and its meter reads the microphone; `ambre_murmure::ui::call_volumes::tests::the_meter_shows_the_root_mean_square_of_a_window` | none | verified |
| `MURMURE-617` | `INV` | Each volume, the gain, its return to the automatic gain and the meter MUST carry an accessible name, and each slider MUST take the keyboard focus and move by the arrow keys. | this spec section 3, the volumes; `1-Foundations/ambre-spec-accessibility.md section 2` (`CHROME-022`) | `ambre_belt::murmure::tests::a_gain_set_by_hand_scales_the_sound_at_one_rate` -- browser tier, under Chrome and under Firefox: the gain is a slider named, which takes the focus and which the left arrow moves, and the meter is a meter named; `ambre_belt::murmure::tests::a_participant_turned_down_stays_silent_from_slot_to_slot` -- browser tier, under Chrome and under Firefox: each volume is a slider named for its member, which takes the focus and which the left arrow moves; `ambre_murmure::ui::call_volumes::tests::a_slider_spells_a_volume_and_a_gain_in_percent` | none | verified |
| `MURMURE-624` | `INV` | The camera button MUST carry an accessible name, take the keyboard focus and carry its pressed state. | this spec section 3, the camera; `1-Foundations/ambre-spec-accessibility.md section 2` (`CHROME-022`) | `ambre_app::shell::murmure_regions::the_camera_button_names_itself_and_carries_its_pressed_state` -- wasm tier: the camera control is a button with its name, which takes the focus and reads its pressed state; `ambre_murmure::ui::call_controls::tests::a_press_opens_the_camera_and_a_second_stops_it` -- the name says what a press does | none | verified |
| `MURMURE-659` | `INV` | The fill button MUST carry an accessible name, take the keyboard focus and carry its pressed state. | this spec section 3, the video region; `1-Foundations/ambre-spec-accessibility.md section 2` (`CHROME-022`) | `ambre_app::shell::murmure_regions::the_fill_button_names_itself_and_widens_the_call` -- wasm tier: a native button, which the keyboard reaches and presses | none | verified |
| `MURMURE-669` | `INV` | The page buttons and each pin button MUST carry an accessible name and take the keyboard focus, and a pin button MUST carry its pressed state. | this spec section 3, the video region; `1-Foundations/ambre-spec-accessibility.md section 2` (`CHROME-022`) | `ambre_app::shell::murmure_regions::the_page_buttons_name_themselves_and_turn_the_page`; `ambre_app::shell::murmure_regions::the_participants_button_names_itself_and_lists_each_participant` | none | verified |
| `MURMURE-865` | `OBS` | The tile of another participant MUST show its pin button while the pointer is over it, and no other tile MUST show one. | this spec section 3, the video region; `research/ambre-chord-study.md section 6` | `ambre_murmure::ui::call_videos::tests::a_hovered_tile_shows_its_pin_button_alone` -- the hovered tile paints one button, and the member's own tile none; `ambre_murmure::ui::view::state::tests::a_tile_shows_its_pin_button_while_the_pointer_is_over_it` -- the pointer moves over a tile, then away | none | verified |
| `MURMURE-633` | `INV` | The share button MUST carry an accessible name, take the keyboard focus and carry its pressed state. | this spec section 3, the screen; `1-Foundations/ambre-spec-accessibility.md section 2` (`CHROME-022`) | `ambre_app::shell::murmure_regions::the_share_button_names_itself_and_carries_its_pressed_state` -- wasm tier: the share control is a button with its name, which takes the focus and reads its pressed state; `ambre_murmure::ui::call_controls::tests::a_press_shares_the_screen_and_a_second_stops_it` -- the name says what a press does | none | verified |
| `MURMURE-693` | `INV` | Each control of the call bubble and of the call pill MUST carry an accessible name and take the keyboard focus, and mute MUST carry its pressed state. | this spec section 3, away from the channel of the call; `1-Foundations/ambre-spec-accessibility.md section 2` (`CHROME-022`) | `ambre_app::shell::murmure_regions::the_call_floats_away_from_its_channel_and_brings_it_back` -- wasm tier: mute and hang up name themselves at both widths; `ambre_app::shell::murmure_regions::the_bubble_publishes_the_box_of_its_mini_video` -- wasm tier: the faces are a button with its name and its pressed state, which takes the focus; structural -- the camera and the share of the bubble are the buttons of the header, which `MURMURE-624` and `MURMURE-633` hold | none | verified |
| `MURMURE-689` | `OBS` | A sidebar entry whose channel holds a live call the page knows MUST show a call mark and no name. Off the channel the view shows, it MUST add the count of its participants, which the faces of `MURMURE-690` stand for on the channel shown. | this spec section 3, who is in the call; `ZK-024` | `ambre_murmure::ui::sidebar::entries::tests::a_live_call_shows_its_count_and_leaves_once_gone`; `ambre_app::shell::murmure_regions::a_live_call_shows_its_mark_its_count_and_its_faces_on_the_channel_shown` -- wasm tier: a mark and a count, no face off the channel shown; `ambre_app::shell::murmure_regions::a_crowded_call_keeps_four_faces_and_every_count_in_view` -- wasm tier: the entry of the channel shown reads no count; `ambre_logic::channels::tests::a_tick_asks_who_is_in_the_live_call_of_each_held_channel` | none | verified |
| `MURMURE-690` | `OBS` | The sidebar entry of the channel the view shows MUST show the initials of at most four participants of its live call, in their order of arrival, then `+N` for the N others. | this spec section 3, who is in the call; `ZK-024` | `ambre_murmure::ui::sidebar::calls::tests::a_call_shows_four_faces_then_counts_the_others` -- the first four to arrive, and the others counted; `ambre_app::shell::murmure_regions::a_live_call_shows_its_mark_its_count_and_its_faces_on_the_channel_shown` -- wasm tier; `ambre_app::shell::murmure_regions::a_crowded_call_keeps_four_faces_and_every_count_in_view` -- wasm tier: a call of ten draws four faces, then `+6` | none | verified |
| `MURMURE-871` | `INV` | The sidebar MUST hold every count of its entries in view, with no horizontal scroll, whatever the size of a call. | this spec section 3, who is in the call; `MURMURE-690` | `ambre_app::shell::murmure_regions::a_crowded_call_keeps_four_faces_and_every_count_in_view` -- wasm tier: with a call of ten on the channel shown, the sidebar scrolls across in no direction and each count ends inside it | none | verified |
| `MURMURE-691` | `OBS` | A sidebar entry whose channel the page never opened MUST show the live call of that channel. | this spec section 3, who is in the call; `ZK-024`; `ZK-056` | `ambre_logic::unopened::tests::a_channel_never_opened_shows_the_live_call_its_cue_or_the_listing_names` -- a ring cue or the listing names the call, the tick asks who is in it, and an end cue or a gone answer takes it away; `ambre_sync::channels::tests::the_live_call_of_a_listed_channel_rides_its_meta`; `ambre_app::shell::murmure_regions::a_live_call_shows_its_mark_its_count_and_its_faces_on_the_channel_shown` -- wasm tier: the answer draws the mark under its channel | none | verified |
| `MURMURE-696` | `OBS` | While the page is in a call and shows no channel region of it, over the phone width it MUST show the call bubble: the channel, the time since the member entered the call, the faces, mute, the camera, the share, the way back and hang up. | this spec section 3, away from the channel of the call | `ambre_murmure::ui::call_float::tests::the_call_floats_away_from_its_channel_alone`; `ambre_app::shell::murmure_regions::the_call_floats_away_from_its_channel_and_brings_it_back` -- wasm tier, at a desktop width | none | verified |
| `MURMURE-697` | `OBS` | While the page is in a call and shows no channel region of it, under the phone width it MUST show the call pill under the header: the channel, the time since the member entered the call, the faces, mute and hang up. | this spec section 3, away from the channel of the call | `ambre_murmure::ui::call_float::tests::the_call_floats_away_from_its_channel_alone`; `ambre_app::shell::murmure_regions::the_call_floats_away_from_its_channel_and_brings_it_back` -- wasm tier, at a phone width: the camera, the share and the way back hide | none | verified |
| `MURMURE-698` | `INV` | The call bubble MUST publish the part of the canvas it covers. | this spec section 3, away from the channel of the call; `1-Foundations/ambre-spec-shell.md section 2` (`CHROME-171`) | `ambre_app::shell::murmure_regions::the_call_bubble_publishes_its_box_and_clears_it_when_it_leaves` -- wasm tier: the bubble publishes its box, measures it again once a drag rests it in another corner, and clears it when it leaves | none | verified |
| `MURMURE-699` | `OBS` | A press on the faces of the call bubble MUST show the video of the member who speaks, or the received screen, drawn by the render runtime of the page. | this spec section 3, away from the channel of the call; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-015`) | `ambre_belt::murmure::tests::a_press_on_the_faces_of_the_bubble_shows_the_video_of_the_speaker` -- browser tier, in Murmure: readbacks after a first one move 300 pixels of Bob's canvas and of the page, each pixel counted once, every moved pixel lies in the box, and the page shows them through it; `ambre_murmure::ui::call_float::tests::the_mini_video_draws_the_screen_then_the_speaker`; `ambre_murmure::ui::call_float::tests::the_mini_video_lands_at_its_box_less_the_corner_of_the_canvas`; `ambre_app::shell::murmure_regions::the_bubble_publishes_the_box_of_its_mini_video` -- wasm tier: over a picture, the box is topmost and paints nothing; structural -- `FrameHost` draws the mini video after the overlay of every application, so only Murmure verifies it end to end until `MURMURE-726` ships | none | verified |
| `MURMURE-796` | `OBS` | Over the phone width, the call bubble MUST name the channel after a hash, and the time after a live dot in the success colour. Its faces MUST read the identity colour of each member, a ring MUST mark the member who speaks, and hang up MUST paint the error colour. | this spec section 3, away from the channel of the call; `MURMURE-696` | `ambre_app::shell::murmure_regions::the_bubble_draws_the_faces_and_the_controls_of_the_mockup` -- wasm tier: the computed colours of the clock, of each face and of hang up, the ring of the speaker alone and the rule over the controls | none | verified |
| `MURMURE-797` | `OBS` | While the member follows a presenter, the page MUST show the follow banner in the mention ink: the face of the presenter on their identity colour, the first word of their name, and `Stop following`. | this spec section 3, present a document; `MURMURE-705` | `ambre_murmure::ui::call_float::tests::the_banner_names_the_presenter_until_the_member_stops`; `ambre_murmure::ui::call_videos::layout::tests::a_shared_screen_and_the_banner_name_the_member_by_the_first_word`; `ambre_app::shell::murmure_regions::the_follow_banner_names_the_presenter_until_stop_following` -- wasm tier: no banner while the member follows nobody, then the first name of the presenter, the mention ink of the banner and the identity colour of the face | none | verified |
| `MURMURE-849` | `OBS` | Over the phone width, a call bubble at rest MUST keep 20 px from the side of the content and 46 px from its foot. | this spec section 3, away from the channel of the call; `MURMURE-703` | `ambre_app::shell::murmure_regions::the_bubble_rests_clear_of_the_corner_and_opposite_a_followed_panel` -- wasm tier at 1025 pixels: the computed right and bottom of the bubble in its first corner | none | verified |
| `MURMURE-850` | `OBS` | Over the phone width, the call bubble MUST round its corners by 16 px, and its grip MUST end on three dots in the faint ink. | this spec section 3, away from the channel of the call; `MURMURE-796` | `ambre_app::shell::murmure_regions::the_bubble_rests_clear_of_the_corner_and_opposite_a_followed_panel` -- wasm tier: the computed radius of the bubble, the dots inside the grip, after the clock, and their computed colour | none | verified |
| `MURMURE-852` | `OBS` | Over the phone width, the follow banner MUST read a middle dot and `presenting` after the name of the presenter, and a phone MUST show neither. | this spec section 3, present a document; `MURMURE-797` | `ambre_app::shell::murmure_regions::the_follow_banner_names_the_presenter_until_stop_following` -- wasm tier at 1025 pixels: the text and the display of the word; `ambre_app::shell::murmure_regions::a_phone_banner_reads_no_presenting` -- wasm tier at 390 pixels: the word hides | none | verified |
| `MURMURE-875` | `OBS` | While the member follows a presenter, the page MUST frame the view the presenter drives in the mention ink. | this spec section 3, present a document; `MURMURE-797` | not built | unbuilt -- lands with the `Present a document in a call` Story (`ambre-roadmap.md` V1). The page shows the follow banner over a channel, and no presented view exists to frame | unimplemented |
| `MURMURE-799` | `INV` | The follow banner MUST publish the part of the canvas it covers. | this spec section 3, present a document; `1-Foundations/ambre-spec-shell.md section 2` (`CHROME-171`) | `ambre_app::shell::murmure_regions::the_follow_banner_names_the_presenter_until_stop_following` -- wasm tier: the banner publishes its box, and clears it when it leaves | none | verified |
| `MURMURE-872` | `OBS` | While the follow banner floats over a channel, the list of the channel MUST start under the banner, so the banner covers no line of it. | this spec section 3, present a document; `MURMURE-799` | `ambre_murmure::ui::view::state::tests::a_banner_over_the_channel_pushes_the_list_under_it` -- a banner of 48 pixels moves the list, its height and a press under it by 48, and its leave gives them back | none | verified |
| `MURMURE-629` | `OBS` | While the page receives a screen, the video region MUST draw it in a tile taller than each tile of a camera. | this spec section 3, the video region; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-015`) | `ambre_murmure::ui::call_videos::layout::tests::a_screen_takes_a_tile_taller_than_each_camera_above_their_row`; `ambre_belt::murmure::tests::a_member_shares_its_screen_and_a_later_share_takes_it_over` -- browser tier, under Chrome and under Firefox: the moved pixels of Bob's canvas span more than the tallest tile of a camera | none | verified |
| `MURMURE-630` | `OBS` | Given a share that the screen of another member took over, the header MUST say that another member shares. | this spec section 3, the screen; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-107`) | `ambre_murmure::ui::call_controls::tests::another_screen_takes_over_a_share_and_the_header_says_so`; `ambre_app::shell::murmure_regions::the_share_button_names_itself_and_carries_its_pressed_state` -- wasm tier: the take-over is a status; `ambre_belt::murmure::tests::a_member_shares_its_screen_and_a_later_share_takes_it_over` -- browser tier, under Chrome and under Firefox: Ada's header reads that another member shares | none | verified |
| `MURMURE-645` | `OBS` | Given a ring of the caller that ended with no answer, the header MUST say whether the member declined or did not answer, until the next call gesture. | this spec section 3, the ring | `ambre_murmure::ui::call_ring::tests::the_header_says_why_a_ring_ended_with_no_answer`; `ambre_app::shell::murmure_regions::the_header_says_why_a_call_rang_with_no_answer` -- wasm tier: the notice is a status beside the call button | none | verified |
| `MURMURE-646` | `INV` | The title of the ring alert MUST read as an alert, and accept and decline MUST each carry an accessible name and take the keyboard focus. | this spec section 3, the ring; `1-Foundations/ambre-spec-accessibility.md section 2` (`CHROME-022`) | `ambre_app::shell::murmure_regions::the_ring_alert_names_the_caller_and_offers_accept_and_decline` -- wasm tier: the title is an alert, and each control is a button with its name that takes the focus | none | verified |
| `MURMURE-745` | `OBS` | A call message MUST show as a card: a phone icon, `Call in progress` or `Call ended`, who started it and when, the faces of the members in the call, and a `Join` button while the member is out of a live call. | this spec section 3, the call card; `MURMURE-409`; `MURMURE-592` | `ambre_murmure::ui::paint::painter::look_tests::a_call_message_paints_as_a_card_with_its_faces_and_join` -- the frame, the phone, the title, who started it, the faces and `Join` while out of a live call, no `Join` inside it, and an ended card muted | none | verified |

### 1.2 Start a call

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-408` | `POST` | Starting a call MUST post one call message in the channel once the relay seats its starter. | this spec section 3 | `ambre_murmure::logic::call_tests::a_start_posts_one_call_message_and_leaves_the_members`; `ambre_sync::call_link::tests::a_start_is_heard_once_seated_and_the_last_leave_asks_for_the_end` -- no call message before the seat; `ambre_logic::channels::tests::a_start_and_a_last_leave_heard_write_the_call_message_and_its_end`; `ambre_belt::murmure::tests::a_call_message_shows_who_is_in_the_call_until_it_ended` -- browser tier, under Chrome and under Firefox | none | verified |
| `MURMURE-409` | `POST` | The call message MUST show the members the relay seats in its call, read from the relay and never written into the message. | this spec section 3, who is in the call; `CALL-070` | `ambre_server::ws::handler::call::tests::a_member_out_of_the_call_reads_the_signed_join_of_each_seat` -- database tier; `ambre_murmure::logic::call_tests::a_call_message_shows_who_is_in_it_then_ended_once_the_relay_holds_no_state`; `ambre_logic::channels::tests::who_is_in_a_call_reaches_the_view_and_writes_nothing`; `ambre_belt::murmure::tests::a_call_message_shows_who_is_in_the_call_until_it_ended` -- browser tier, under Chrome and under Firefox: Carol, out of the call, reads both participants | none | verified |
| `MURMURE-410` | `FRAME` | Starting a call MUST NOT change the membership of the channel. | this spec section 3 | `ambre_murmure::logic::call_tests::a_start_posts_one_call_message_and_leaves_the_members` -- the `meta` document reads the same after the post | none | verified |
| `MURMURE-599` | `POST` | The call button in the header of a channel or a direct message MUST start a call in that channel. | this spec section 3, the call controls; `MURMURE-408` | `ambre_murmure::ui::call_controls::tests::a_channel_offers_the_call_button_and_a_call_offers_mute_and_hang_up_in_its_place`; `ambre_belt::murmure::tests::a_call_from_the_header_of_a_direct_message_mutes_and_hangs_up` -- browser tier, under Chrome and under Firefox: Ada calls Bob by the button in the header of their direct message, and each decodes the other | none | verified |

### 1.3 Join a call

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-411` | `POST` | Joining from a call message MUST bring the member into that call. | this spec section 3; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-016`) | `ambre_murmure::ui::commands::registry::tests::a_live_call_message_offers_a_join_of_its_call`; `ambre_belt::murmure::tests::a_call_message_shows_who_is_in_the_call_until_it_ended` -- browser tier, under Chrome and under Firefox: Bob joins from the menu of the message, and the two decode each other | none | verified |
| `MURMURE-412` | `FAIL` | Given a call that has ended, the call message MUST offer no join. | this spec section 3 | `ambre_murmure::ui::commands::registry::tests::a_call_that_ended_offers_no_join`; `ambre_server::ws::handler::call::tests::a_join_of_a_call_the_relay_holds_no_state_of_is_refused_as_ended` -- database tier; `ambre_belt::murmure::tests::a_call_message_shows_who_is_in_the_call_until_it_ended` -- browser tier, under Chrome and under Firefox: the menu of an ended call holds no join | none | verified |
| `MURMURE-413` | `FRAME` | Joining a call MUST NOT move a read cursor. | this spec section 3 | structural -- `MessageAction::JoinCall` carries no command of the Logic thread, and the shell hands it to the call client of the page; `ambre_murmure::ui::commands::registry::tests::a_live_call_message_offers_a_join_of_its_call` | none | verified |
| `MURMURE-746` | `POST` | A click or a tap on the `Join` button of a call card MUST join its call, as the `Join call` action of the message does. | this spec section 3, the call card; `MURMURE-411` | `ambre_murmure::ui::paint::painter::look_tests::a_click_on_join_names_the_call_of_its_card` -- a click on the button names the call, one beside it none; `ambre_murmure::ui::view::state::tests::a_click_on_join_hands_the_page_the_call_and_its_channel` -- the view hands the page the call and its channel | none | verified |

### 1.4 Show who is in the call

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-595` | `POST` | A reader MUST ask the relay who is in a live call only while its view shows the channel, at most once per interval of `ambre-spec-budgets.md section 1`. | this spec section 3, who is in the call; `ZK-024` | `ambre_logic::channels::tests::a_tick_asks_who_is_in_each_live_call_once_per_interval` | none | verified |
| `MURMURE-596` | `FAIL` | Given a signed join whose member the membership log of the channel does not hold under its key, the reader MUST leave it out of who is in the call. | this spec section 3, who is in the call; `CALL-019` | `ambre_sync::call_roster::tests::a_join_the_log_does_not_hold_names_no_one_in_the_call`; `ambre_sync::call_link::tests::who_is_in_a_call_reaches_the_logic_thread_once_the_log_checks_it` | none | verified |
| `MURMURE-597` | `FRAME` | Asking who is in a call MUST NOT write into the channel. | this spec section 3, who is in the call | `ambre_logic::channels::tests::who_is_in_a_call_reaches_the_view_and_writes_nothing` -- no document moves, and nothing leaves for the relay | none | verified |

### 1.5 End a call

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-591` | `POST` | The leave the relay counts as the last of a call MUST write the end into its call message. | this spec section 3, the end of a call; `CALL-069` | `ambre_murmure::logic::call_tests::the_last_leave_writes_an_end_every_member_reads`; `ambre_sync::call_link::tests::a_start_is_heard_once_seated_and_the_last_leave_asks_for_the_end`; `ambre_sync::call_link::tests::a_leave_with_no_answer_ends_the_call_and_writes_no_end`; `ambre_logic::channels::tests::a_start_and_a_last_leave_heard_write_the_call_message_and_its_end`; `ambre_belt::murmure::tests::a_call_message_shows_who_is_in_the_call_until_it_ended` -- browser tier, under Chrome and under Firefox | none | verified |
| `MURMURE-593` | `FAIL` | Given a delta that writes an end under another member's key, every client MUST refuse the delta. | this spec section 3, the end of a call; `MURMURE-094` | `ambre_murmure::logic::call_tests::an_end_under_another_members_key_is_refused` | none | verified |
| `MURMURE-910` | `FAIL` | Given an end key or an end cue of one member while the relay names a seat in the call, every reader MUST keep showing the call live, and the sidebar MUST keep its call. | this spec section 3, the end of a call; `MURMURE-592`; `MURMURE-691` | `ambre_murmure::logic::call_tests::an_end_key_ends_no_call_the_relay_names_a_seat_of`; `ambre_logic::unopened::tests::a_channel_never_opened_shows_the_live_call_its_cue_or_the_listing_names` -- a later ring adds its call beside the first, and an end cue only asks again | none | verified |
| `MURMURE-598` | `FRAME` | Writing the end MUST NOT change the call message beyond the entry of its writer. | this spec section 3, the end of a call; `MURMURE-095` | `ambre_murmure::logic::call_tests::the_last_leave_writes_an_end_every_member_reads` -- the message reads the same but its call | none | verified |

### 1.6 The call controls

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-601` | `FAIL` | Given a microphone that the browser refuses or does not have, a call gesture MUST post no call message and take no seat. | this spec section 3, the call controls; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-076`) | `ambre_belt::murmure::tests::a_refused_microphone_starts_no_call_and_says_why` -- browser tier, under Chrome and under Firefox: the page spawns no call worker, makes no peer connection and opens no call socket | none | verified |
| `MURMURE-603` | `POST` | While the page is in a call and shows the channel of the call, the header MUST offer mute and hang up in place of the call button. | this spec section 3, the call controls | `ambre_murmure::ui::call_controls::tests::a_channel_offers_the_call_button_and_a_call_offers_mute_and_hang_up_in_its_place`; `ambre_app::shell::murmure_regions::the_call_controls_name_themselves_and_take_the_focus` -- wasm tier; `ambre_belt::murmure::tests::a_call_from_the_header_of_a_direct_message_mutes_and_hangs_up` -- browser tier, under Chrome and under Firefox: a page in a call shows no call button | none | verified |
| `MURMURE-604` | `POST` | Hang up MUST leave the call, so that each other member reads the member who hung up out of it. | this spec section 3, the call controls; `MURMURE-409`; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-069`) | `ambre_belt::murmure::tests::a_call_from_the_header_of_a_direct_message_mutes_and_hangs_up` -- browser tier, under Chrome and under Firefox: Ada hangs up, her call worker erases its keys, and Bob reads himself alone in the call | none | verified |
| `MURMURE-606` | `FRAME` | A mute MUST NOT write into the channel. | this spec section 3, the call controls; `ZK-025` | structural -- the mute control runs `toggle_mute` of the page, which disables the track and posts nothing to a worker; `ambre_belt::murmure::tests::a_call_from_the_header_of_a_direct_message_mutes_and_hangs_up` -- browser tier, under Chrome and under Firefox: the channel reads the same call message through the mute | none | verified |
| `MURMURE-731` | `POST` | A call command run from the palette MUST perform the verb its icon performs. | this spec section 3, the call controls; `1-Foundations/ambre-spec-commands.md section 2` (`UI-THREAD-019`) | `ambre_murmure::ui::commands::registry::tests::each_call_command_names_one_verb_and_back`; `ambre_murmure::tests::chrome_relay::the_palette_hands_the_shell_the_verb_of_a_call_command` -- wasm tier, the handler answers the verb of the command, and the icons run the same `run` of the page | none | verified |


### 1.7 Choose a device

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-612` | `POST` | A device chosen in the panel MUST be the one each later call of this browser opens. | this spec section 3, the devices | `ambre_murmure::ui::call_devices::tests::a_choice_reads_back_from_the_local_storage`; `ambre_belt::murmure::tests::a_member_changes_its_microphone_during_a_call_with_no_gap` -- browser tier, under Chrome and under Firefox: the local storage holds the identifier, and the next call of Ada opens that microphone | none | verified |
| `MURMURE-613` | `FRAME` | A choice of device MUST NOT write into a channel or into the settings of the user. | this spec section 3, the devices; `ZK-026` | structural -- a choice writes the local storage of the browser alone, and no command of the bus can carry an `Opaque<DeviceIds>`, which has no serde form (`ZK-026`) | none | verified |

### 1.8 Set a volume

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-618` | `POST` | A volume set for a member, and a gain set by hand, MUST be the ones each later call of this browser applies. | this spec section 3, the volumes | `ambre_murmure::ui::call_volumes::tests::the_volumes_and_the_gain_read_back_from_the_local_storage`; `ambre_belt::murmure::tests::a_participant_turned_down_stays_silent_from_slot_to_slot` -- browser tier, under Chrome and under Firefox: the volume of Bob stays in the local storage of Ada; `ambre_belt::murmure::tests::a_gain_set_by_hand_scales_the_sound_at_one_rate` -- browser tier, under Chrome and under Firefox: the return to the automatic gain removes its entry | none | verified |
| `MURMURE-619` | `FRAME` | A volume or a gain MUST NOT write into a channel or into the settings of the user. | this spec section 3, the volumes; `ZK-027` | structural -- the volumes and the gain write the local storage of the browser alone, and no command of the bus carries a volume or a gain; `ambre_belt::murmure::tests::a_participant_turned_down_stays_silent_from_slot_to_slot` -- browser tier, under Chrome and under Firefox: setting a volume posts no message to a worker or a port | none | verified |

### 1.9 Show the videos of a call

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-620` | `OBS` | While the page receives a video of its call, the channel region MUST draw each such video in its video region, at the top of the channel region, above the message list. | this spec section 3, the video region; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-015`) | `ambre_murmure::ui::view::state::tests::a_received_video_draws_in_a_band_above_the_list`; `ambre_murmure::ui::call_videos::layout::tests::the_band_places_each_slot_in_its_tile`; `ambre_belt::murmure::tests::a_member_draws_the_video_of_another_on_its_canvas` -- browser tier, under Chrome and under Firefox: the moved pixels of Bob's canvas lie in one band | none | verified |
| `MURMURE-621` | `OBS` | While the page is in no call, the channel region MUST show no video region. | this spec section 3, the video region | `ambre_murmure::ui::view::state::tests::no_video_shows_no_video_region` -- the region comes with the call and goes with its end; `ambre_murmure::ui::call_videos::layout::tests::no_call_takes_no_band_and_a_short_region_keeps_its_list` | none | verified |
| `MURMURE-727` | `OBS` | While the page is in a call, the channel region of another channel MUST show no video region. | this spec section 3, away from the channel of the call; `MURMURE-696` | `ambre_app::call_stage::tests::another_channel_shows_no_video_region` -- wasm tier | none | verified |
| `MURMURE-651` | `OBS` | During a call, the video region MUST show a tile for each participant of the page it shows: its picture while a video of it arrives, else its avatar, and its name below. | this spec section 3, the video region; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-084`); `1-Foundations/ambre-spec-profile.md` (`PROFILE-003`) | `ambre_murmure::ui::call_videos::layout::tests::each_participant_of_the_page_takes_a_tile`; `ambre_murmure::ui::call_videos::layout::tests::a_tile_without_video_shows_the_initials_and_each_tile_its_name`; `ambre_murmure::ui::call_volumes::tests::a_video_slot_follows_the_member_of_its_sender`; `ambre_call::tests::a_video_slot_tells_the_page_of_each_new_sender_once`; `ambre_murmure::ui::view::state::tests::no_video_shows_no_video_region` -- a call with every camera off shows its region; `ambre_murmure::ui::call_videos::layout::tests::a_tile_without_video_shows_the_picture_of_its_member` -- a member with a picture shows it in place of the initials | none | verified |
| `MURMURE-652` | `OBS` | Over the phone width, in the fill grid and in the strip of the scene, the member's own tile MUST take the last place, at the size of each other tile. | this spec section 3, the video region | `ambre_murmure::ui::call_videos::layout::tests::the_fill_grid_ends_on_the_own_tile_at_the_size_of_every_cell`; `ambre_murmure::ui::call_videos::layout::tests::a_screen_or_a_pin_widened_lays_out_the_scene` -- the own tile last in the strip on a desktop | none | verified |
| `MURMURE-684` | `OBS` | Over the phone width, in the band, the member's own tile MUST sit apart from the other tiles, at the end of the band, smaller than each of them. | this spec section 3, the video region | `ambre_murmure::ui::call_videos::layout::tests::the_own_tile_is_small_and_marks_a_mute` | none | verified |
| `MURMURE-685` | `OBS` | The member's own tile MUST mark a mute of the member. | this spec section 3, the video region; `ZK-025` | `ambre_murmure::ui::call_videos::layout::tests::the_own_tile_is_small_and_marks_a_mute` | none | verified |
| `MURMURE-686` | `OBS` | Over the phone width, in the fill grid, the video region MUST lay out the tiles of the page and the member's own tile in two columns up to four tiles, three up to six, and four past six. | this spec section 3, the video region | `ambre_murmure::ui::call_videos::layout::tests::the_fill_grid_takes_its_columns_from_the_count_of_its_tiles` -- each count in a wide and in a tall region; `ambre_murmure::ui::call_videos::layout::tests::the_fill_grid_ends_on_the_own_tile_at_the_size_of_every_cell` -- four by three for ten tiles | none | verified |
| `MURMURE-687` | `OBS` | While the call is widened and receives a screen or holds a pin, the video region MUST lay out the scene: the screen, else the pinned tile, across the region, with the other tiles in a strip beside it. | this spec section 3, the video region; `MURMURE-629` | `ambre_murmure::ui::call_videos::layout::tests::a_screen_or_a_pin_widened_lays_out_the_scene` | none | verified |
| `MURMURE-688` | `OBS` | While a participant on another page speaks, the arrow toward that page MUST be marked. | this spec section 3, the video region; `MURMURE-653` | `ambre_murmure::ui::call_videos::layout::tests::a_speaker_on_another_page_marks_the_arrow_toward_it` | none | verified |
| `MURMURE-656` | `OBS` | While the camera of the member goes into the call, its own tile MUST draw its picture, mirrored. | this spec section 3, the video region; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-015`, `CALL-100`) | `ambre_murmure::ui::call_videos::layout::tests::the_own_tile_draws_the_camera_mirrored_while_it_is_on`; `ambre_canvas::video::tests::a_mirrored_picture_swaps_its_left_and_right`; `ambre_app::call_stage::tests::the_own_camera_reaches_the_render_runtime_while_it_is_on` -- wasm tier: the track of the camera reaches the render runtime and leaves it once the camera stops | none | verified |
| `MURMURE-653` | `OBS` | The tile of a participant whose received audio carries speech MUST be outlined, until the hold of `ambre-spec-budgets.md section 1` after its last speech. | this spec section 3, the video region; `ZK-025` | `ambre_murmure::ui::call_videos::layout::tests::a_member_who_speaks_is_outlined_for_the_hold` -- the level of speech, the hold and the outline of that tile alone; `ambre_app::call_stage::tests::the_level_of_a_slot_is_read_from_its_decoded_audio` -- wasm tier: a tone reads past the level of speech, a silent track under it | none | verified |

### 1.10 Turn the camera on or off

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-622` | `POST` | During a call, the camera button MUST send the camera into the call, and a second press MUST stop it. | this spec section 3, the camera; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-100`) | `ambre_murmure::ui::call_controls::tests::a_press_opens_the_camera_and_a_second_stops_it`; `ambre_belt::murmure::tests::a_member_draws_the_video_of_another_on_its_canvas` -- browser tier, under Chrome and under Firefox: Ada's press sends her camera, which Bob's canvas draws, and a second press leaves her sender with no track | none | verified |
| `MURMURE-623` | `FAIL` | Given a camera that the browser refuses or does not have, the call MUST go on with its audio, and the header MUST show that the camera did not open, and why. | this spec section 3, the camera | `ambre_murmure::ui::call_controls::tests::a_refused_camera_says_why_and_keeps_the_call`; `ambre_app::shell::murmure_regions::the_camera_button_names_itself_and_carries_its_pressed_state` -- wasm tier: the refusal is an alert, and mute and hang up stay; `ambre_belt::murmure::tests::a_member_draws_the_video_of_another_on_its_canvas` -- browser tier, under Chrome and under Firefox: Bob's refused camera reads its reason, and Bob still decodes Ada | none | verified |
| `MURMURE-625` | `FRAME` | Turning the camera on or off MUST NOT write into the channel. | this spec section 3, the camera; `ZK-001` | structural -- the camera button runs `toggle_camera` of the page, which posts no command to a worker; `ambre_belt::murmure::tests::a_member_draws_the_video_of_another_on_its_canvas` -- browser tier, under Chrome and under Firefox: Ada's press posts nothing to a worker or a port but the roster ask | none | verified |

### 1.11 Share a screen

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-632` | `POST` | During a call, the share button MUST send a screen or a window the member picks into the call, and a second press MUST stop it. | this spec section 3, the screen; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-103`) | `ambre_murmure::ui::call_controls::tests::a_press_shares_the_screen_and_a_second_stops_it`; `ambre_belt::murmure::tests::a_member_shares_its_screen_and_a_later_share_takes_it_over` -- browser tier, under Chrome and under Firefox: Ada's press sends her screen, which Bob decodes | none | verified |
| `MURMURE-634` | `FAIL` | Given a capture of the screen that the browser refuses or the member cancels, the header MUST show that no screen is shared, and why. | this spec section 3, the screen; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-109`) | `ambre_murmure::ui::call_controls::tests::a_refused_screen_says_why_and_a_press_tries_again`; `ambre_app::shell::murmure_regions::the_share_button_names_itself_and_carries_its_pressed_state` -- wasm tier: the refusal is an alert, and mute and hang up stay; `ambre_belt::murmure::tests::a_member_shares_its_screen_and_a_later_share_takes_it_over` -- browser tier, under Chrome and under Firefox: Bob's refused capture reads its reason | none | verified |
| `MURMURE-631` | `FRAME` | A share of the screen MUST NOT write into the channel. | this spec section 3, the screen; `ZK-032` | structural -- the share button runs `toggle_share` of the page, whose one command marks the start for the socket of the SFU (`ZK-032`); `ambre_belt::murmure::tests::a_member_shares_its_screen_and_a_later_share_takes_it_over` -- browser tier, under Chrome and under Firefox: Ada's share posts that start and nothing else but the roster ask | none | verified |

### 1.12 Ring a direct message

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-641` | `POST` | Given a call message that another member posts in a direct message, each open page of the member MUST ring, with an accept and a decline, whatever application it shows. | this spec section 3, the ring; `1-Foundations/ambre-spec-residency.md section 3` | `ambre_sync::light::tests::a_call_cue_of_a_light_document_reaches_logic_with_no_document_loaded` -- a channel the page does not hold cues its call with no document loaded; `ambre_logic::channels::tests::a_cue_of_a_closed_channel_names_its_channel_to_the_view`; `ambre_logic::channels::tests::a_call_message_of_another_member_cues_a_ring_and_the_last_leave_cues_its_end` -- an open channel cues the call message of another member; `ambre_murmure::ui::call_ring::tests::a_ring_cue_of_a_direct_message_rings_a_free_page_until_its_timeout`; `ambre_app::shell::murmure_regions::the_ring_alert_names_the_caller_and_offers_accept_and_decline` -- wasm tier: the cue of the direct message shows the alert, with its accept and its decline; `ambre_belt::murmure::tests::ring::a_call_rings_a_document_and_opens_in_a_new_tab` -- browser tier: the header button of Ada rings the Prose page of Bob | none | verified |
| `MURMURE-642` | `POST` | Accept MUST join the call as Join call does, the microphone first, and decline MUST write the end of the member into the call message. | this spec section 3, the ring; `MURMURE-411`; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-076`) | `ambre_murmure::ui::call_ring::tests::accept_joins_the_call_and_decline_writes_the_decline`; structural -- the join of a ring runs `crate::call::join`, the path of Join call; `ambre_logic::channels::tests::a_decline_opens_the_channel_and_writes_its_end_once_open` -- a channel the page does not hold opens, and the end leaves once its segment may be written; `ambre_app::shell::murmure_regions::the_ring_alert_names_the_caller_and_offers_accept_and_decline` -- wasm tier: a press of decline sends the decline of the call to the Logic thread | none | verified |
| `MURMURE-643` | `POST` | A ring with no answer MUST stop on the page of the member once the ring timeout of `ambre-spec-budgets.md section 1` has passed since the call message, and MUST write nothing. | this spec section 3, the ring | `ambre_murmure::ui::call_ring::tests::a_ring_cue_of_a_direct_message_rings_a_free_page_until_its_timeout` -- the tick at the timeout stops the ring, and asks the page to do nothing | none | verified |
| `MURMURE-644` | `POST` | On the page of the caller, a decline or the ring timeout with no answer MUST end the ring and hang up the call, and another member admitted into the call MUST end the ring with no hang-up. | this spec section 3, the ring; `MURMURE-604` | `ambre_murmure::ui::call_ring::tests::a_decline_or_the_timeout_ends_the_ring_of_the_caller`; `ambre_logic::channels::tests::a_decline_opens_the_channel_and_writes_its_end_once_open` -- the end of a decline leaves under a decline cue | none | verified |
| `MURMURE-647` | `FRAME` | A ring MUST NOT show the relay anything beyond the call message, and, on a decline, the open of its channel and the end of the member who declines. | this spec section 3, the ring; `1-Foundations/ambre-spec-zero-knowledge.md section 2` (`ZK-001`); `1-Foundations/ambre-spec-residency.md section 3` | type-level -- the cue rides the activity summary, which the Sync worker seals inside its update, and no command of the Sync worker names a ring; `ambre_logic::channels::tests::a_decline_opens_the_channel_and_writes_its_end_once_open` -- the decline asks for the channel, then leaves as one update of its segment | none | verified |
| `MURMURE-648` | `FAIL` | Given a ring cue older than the ring timeout, or a page in a call, the page MUST NOT ring. | this spec section 3, the ring | `ambre_murmure::ui::call_ring::tests::a_ring_cue_of_a_direct_message_rings_a_free_page_until_its_timeout` -- a cue replayed past the timeout and a page on the line ring nothing | none | verified |
| `MURMURE-912` | `FAIL` | Given a ring cue dated past the clock of the page, the page MUST ring no longer than the ring timeout of `ambre-spec-budgets.md section 1` from its own clock, and a cue dated past one timeout ahead MUST ring nothing. | this spec section 3, the ring; `MURMURE-643` | `ambre_murmure::ui::call_ring::tests::a_ring_cue_dated_ahead_rings_one_timeout_at_most` | none | verified |
| `MURMURE-649` | `FRAME` | A call of a channel that is no direct message MUST ring no page. | this spec section 3, the ring | `ambre_murmure::ui::call_ring::tests::a_ring_cue_of_a_direct_message_rings_a_free_page_until_its_timeout` -- the cue of a channel rings nothing; `ambre_app::shell::murmure_regions::the_ring_alert_names_the_caller_and_offers_accept_and_decline` -- wasm tier: the cue of a public channel shows no alert | none | verified |
| `MURMURE-650` | `POST` | A decline or an end written into the call message MUST stop its ring on each page that hears it. | this spec section 3, the ring; `MURMURE-591` | `ambre_murmure::ui::call_ring::tests::a_decline_or_an_end_of_the_call_stops_its_ring`; `ambre_logic::channels::tests::a_call_message_of_another_member_cues_a_ring_and_the_last_leave_cues_its_end` -- the last leave writes its end under an end cue | none | verified |
| `MURMURE-1008` | `FRAME` | A page that shows a document MUST ask for the segments of the direct messages of its user alone, and MUST NOT open a channel. | this spec section 3, the ring; `MURMURE-641` | `ambre_logic::unopened::tests::a_page_that_shows_no_channel_watches_the_direct_messages_alone` -- the channel of a space is not watched, and nothing is opened | none | verified |
| `MURMURE-1009` | `POST` | Accept on a page that shows a document MUST open Murmure in a new tab, which shows the direct message and joins the call, and the document MUST stay. | this spec section 3, the ring; `MURMURE-642` | `ambre_app::shell::murmure_regions::a_document_page_answers_in_a_new_tab_of_murmure` -- wasm tier: the press opens the tab, and the page joins nothing; `ambre_belt::murmure::tests::ring::a_call_rings_a_document_and_opens_in_a_new_tab` -- browser tier: the new tab is in the call, and the document keeps its address and its text | none | verified |
| `MURMURE-1010` | `POST` | An accept or a decline on one page MUST end the ring on every other page of the same browser, with no word. | this spec section 3, the ring | `ambre_murmure::ui::call_ring::tests::an_answer_on_another_page_ends_the_ring_with_no_word`; `ambre_app::shell::murmure_regions::a_missed_call_leaves_one_line_and_an_answered_one_none` -- wasm tier: the word of another tab takes the alert away, and no line shows; `ambre_app::shell::murmure_regions::a_document_page_answers_in_a_new_tab_of_murmure` -- wasm tier: the page that answers tells the other tabs | none | verified |
| `MURMURE-1018` | `POST` | An accept or a decline on one device MUST end the ring on every other device of the member, with no word. | this spec section 3, the ring; `MURMURE-1010`; `SRV-510` | `ambre_logic::channels::tests::a_call_message_of_another_member_cues_a_ring_and_the_last_leave_cues_its_end` -- a decline of the member cues its own open channel; `ambre_sync::light::tests::a_decline_of_this_user_cues_with_nothing_counted` -- and a channel the page does not hold; `ambre_app::shell::murmure_regions::a_missed_call_leaves_one_line_and_an_answered_one_none` -- wasm tier: the word of the relay takes the alert away, and no line shows; `ambre_belt::murmure::tests::ring::an_answer_on_one_device_silences_the_other` -- browser tier: two browsers of one member, an accept on the one and a decline on the other | none | verified |
| `MURMURE-1011` | `FRAME` | A page that opens at an address MUST NOT join a call by it, whatever the address. | this spec section 3, the ring; `ZK-074` | `ambre_app::shell::murmure_regions::a_document_page_answers_in_a_new_tab_of_murmure` -- wasm tier: the new tab opens the bare address of Murmure, and the storage of the tab names the call; `ambre_app::call_ring::arrival::tests::a_new_tab_takes_its_call_once` -- wasm tier: a tab no page opened joins nothing, and a reload joins nothing | none | verified |
| `MURMURE-1012` | `POST` | A ring that ends with no answer, and a call that reaches a page in another call, MUST leave one line that names the caller and offers to write back. | this spec section 3, the ring | `ambre_murmure::ui::call_ring::tests::a_call_nobody_answered_is_told`; `ambre_murmure::ui::call_ring::tests::the_line_of_a_missed_call_names_who_called`; `ambre_app::shell::murmure_regions::a_missed_call_leaves_one_line_and_an_answered_one_none` -- wasm tier: one page alone says it, and its press shows the direct message; `ambre_belt::murmure::tests::ring::a_document_declines_a_call_and_says_the_one_it_missed` -- browser tier | none | verified |
| `MURMURE-1013` | `POST` | A ring MUST sound on one page of a browser alone, however many pages are open. | this spec section 3, the ring | `ambre_app::call_ring::tone::tests::a_page_sounds_only_while_it_holds_the_turn` -- wasm tier: a page waits while another holds the lock, and sounds once it is free | none | verified |

### 1.13 Page through the participants and pin one

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-654` | `POST` | Past the page size that section 3 gives the layout and the width, the video region MUST show the other participants in pages of that size, in the order the call admitted them, and a press on an arrow MUST show the next or the previous page. | this spec section 3, the video region; `CHROME-029` | `ambre_murmure::ui::call_videos::layout::tests::the_pages_take_the_size_of_their_layout_and_width` -- the six sizes, the turns and their stops; `ambre_murmure::ui::view::tests::a_press_on_an_arrow_turns_the_page_and_a_press_on_a_pin_button_pins_it` -- the press asks the page, and sends no command to the Logic thread; `ambre_app::shell::murmure_regions::the_page_buttons_name_themselves_and_turn_the_page` -- wasm tier: the header turns the page too; `ambre_belt::murmure::tests::a_page_switch_and_a_pin_choose_the_videos_the_grid_shows` -- browser tier: twelve participants, three pages of the band | none | verified |
| `MURMURE-667` | `POST` | During a call, the page MUST ask the SFU for the video of exactly the participants whose tile the grid shows, the pinned one included, at each change of the page, the pin or the participants. | this spec section 3, the video region; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-126`) | `ambre_murmure::ui::call_videos::layout::tests::the_choice_names_exactly_the_tiles_the_grid_shows`; `ambre_murmure::ui::call_volumes::tests::a_member_is_chosen_by_the_sender_it_was_admitted_with_last`; `ambre_belt::murmure::tests::a_page_switch_and_a_pin_choose_the_videos_the_grid_shows` -- browser tier: a turn of the page posts the senders of the next page, and each post names the senders of the tiles shown | none | verified |
| `MURMURE-668` | `POST` | A press on the pin button of another participant's tile, or on its pin button in the list of the participants, MUST pin it, and a second press MUST unpin it. The pinned tile MUST stay in view on every page, larger than each tile of the grid, and the page MUST ask its video large. | this spec section 3, the video region; `research/ambre-chord-study.md section 6`; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-128`) | `ambre_murmure::ui::call_videos::layout::tests::a_pinned_participant_stays_large_on_every_page` -- the pin button of the pinned tile unpins it; `ambre_murmure::ui::view::tests::a_press_on_an_arrow_turns_the_page_and_a_press_on_a_pin_button_pins_it`; `ambre_app::shell::murmure_regions::the_participants_button_names_itself_and_lists_each_participant` -- wasm tier: the pin button of the list pins and unpins; `ambre_belt::murmure::tests::a_page_switch_and_a_pin_choose_the_videos_the_grid_shows` -- browser tier: Ada pins Bob, and decodes his video at the top size while Carol alone speaks | none | verified |
| `MURMURE-866` | `POST` | A press on a tile outside its pin button MUST pin nothing. | this spec section 3, the video region; `research/ambre-chord-study.md section 6` | `ambre_murmure::ui::call_videos::layout::tests::a_pinned_participant_stays_large_on_every_page` -- a press at the centre of a tile asks nothing | none | verified |
| `MURMURE-704` | `POST` | Under the phone width, the choice of videos MUST name the phone count of `ambre-spec-budgets.md section 1`, and over it the desktop count. | this spec section 3, the video region; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-041`) | `ambre_app::call_stage::tests::the_choice_names_the_count_of_videos_of_its_width` -- wasm tier; structural -- `ambre_app::call_stage::choose` names the count of `videos_of` the width of the stage in each choice | none | verified |
| `MURMURE-655` | `FRAME` | Opening the list of the participants MUST NOT write into the channel. | this spec section 3, the video region; `ZK-025` | structural -- the list reads the participants the page holds, and the participants button posts nothing to a worker | none | verified |
| `MURMURE-670` | `FRAME` | A turn of the page or a pin MUST NOT write into the channel, and the choice of videos it changes MUST reach the socket of the SFU alone. | this spec section 3, the video region; `1-Foundations/ambre-spec-zero-knowledge.md section 2` (`ZK-044`) | `ambre_belt::murmure::tests::a_page_switch_and_a_pin_choose_the_videos_the_grid_shows` -- browser tier: Ada's turns and pins post a choice of videos and nothing else but the roster ask; `ambre_sync::call_link::tests::a_choice_of_videos_reaches_the_sfu_alone_and_never_the_relay` | none | verified |

### 1.14 Fill the channel region with a call

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-657` | `POST` | Over the phone width, during a call, the fill button MUST widen the video region to the whole height above the composer, and a second press MUST bring back the band. | this spec section 3, the video region | `ambre_murmure::ui::call_videos::layout::tests::a_filled_call_takes_the_whole_height_above_the_composer`; `ambre_murmure::ui::view::state::tests::a_filled_call_leaves_the_list_no_height_and_keeps_the_composer`; `ambre_app::shell::murmure_regions::the_fill_button_names_itself_and_widens_the_call` -- wasm tier: a press widens the call and a second shrinks it | none | verified |
| `MURMURE-658` | `FRAME` | Widening the call or bringing back the band MUST NOT write into the channel. Over the phone width, it MUST leave the composer in place. | this spec section 3, the video region; `ZK-025` | `ambre_murmure::ui::view::state::tests::a_filled_call_leaves_the_list_no_height_and_keeps_the_composer` -- the composer still takes a press; structural -- the fill button runs `toggle_fill` of the page, which sets a signal of the page and posts nothing to a worker | none | verified |

### 1.15 Widen the call on a screen

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-692` | `POST` | The first picture of a received screen MUST widen the call into the scene. | this spec section 3, the video region; `MURMURE-687` | `ambre_murmure::ui::call_videos::layout::tests::the_first_picture_of_a_screen_widens_the_call_once`; structural -- `ambre_app::call_stage::stage` runs `Fill::after_screen` on each stage it builds | none | verified |
| `MURMURE-694` | `POST` | Given a call the member brought back to the band while it received a screen, the call MUST stay a band until another share starts. | this spec section 3, the video region | `ambre_murmure::ui::call_videos::layout::tests::the_first_picture_of_a_screen_widens_the_call_once` | none | verified |
| `MURMURE-695` | `FRAME` | Widening the call on a screen MUST NOT write into the channel, nor move the keyboard focus. | this spec section 3, the video region; `ZK-025` | structural -- `Fill::after_screen` is a pure function, and the page sets a signal of its own with the fill it answers: it posts nothing to a worker and calls no focus | none | verified |

### 1.16 Leave the channel of a call

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-700` | `POST` | The way back of the bubble, or a press on the pill, MUST show the channel of the call in Murmure. | this spec section 3, away from the channel of the call | `ambre_app::shell::murmure_regions::the_call_floats_away_from_its_channel_and_brings_it_back` -- wasm tier: a press on the grip shows the channel of the call, and the float leaves | none | verified |
| `MURMURE-701` | `POST` | Showing another channel of Murmure, a thread or the channel list MUST keep the page in its call. | this spec section 3, away from the channel of the call | structural -- the call lives in the thread-local session of the page, which a change of the pane of Murmure leaves alone; `ambre_app::shell::murmure_regions::the_call_floats_away_from_its_channel_and_brings_it_back` -- wasm tier: the phase stays in a call across the change of channel | none | verified |
| `MURMURE-726` | `POST` | Showing another application of the suite MUST keep the page in its call. | this spec section 3, away from the channel of the call; `1-Foundations/ambre-spec-launcher.md section 2` | not built | unbuilt -- lands with the `A call follows the member into another application` Story (`ambre-roadmap.md` V1) | unimplemented |
| `MURMURE-703` | `POST` | A drag of the call bubble MUST move it, and its release MUST rest it in the nearest corner of the content. | this spec section 3, away from the channel of the call | `ambre_murmure::ui::call_float::tests::a_released_bubble_rests_in_the_nearest_corner`; structural -- the bubble follows the pointer while a drag holds it, and its release sets the corner `Corner::nearest` answers; `ambre_app::shell::murmure_regions::a_drag_of_the_bubble_moves_it_to_the_nearest_corner` -- wasm tier, a press, a move and a release | none | verified |
| `MURMURE-851` | `POST` | While the member follows a presenter, a call bubble that no drag rested MUST rest in the bottom corner opposite the context panel. | this spec section 3, present a document; `MURMURE-703`; `MURMURE-797` | `ambre_murmure::ui::call_float::tests::a_followed_presenter_rests_the_bubble_opposite_the_panel`; `ambre_app::shell::murmure_regions::the_bubble_rests_clear_of_the_corner_and_opposite_a_followed_panel` -- wasm tier: the corner of the bubble while the member follows, for each side of the panel, then once free again | none | verified |
| `MURMURE-702` | `FRAME` | Leaving the channel of a call, or coming back to it, MUST NOT write into a channel, nor move a read cursor, nor change the choice of videos. | this spec section 3, away from the channel of the call; `ZK-025` | `ambre_app::shell::murmure_regions::the_call_floats_away_from_its_channel_and_brings_it_back` -- wasm tier: the way back sends nothing; structural -- the float reads the participants and sets the pane, and no handler of it posts a choice of videos or a command | none | verified |

### 1.17 Present a document

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-705` | `POST` | Present MUST open the document of the presenter for each participant who is a member of it, following the view of the presenter. | this spec section 3, present a document | not built | unbuilt -- lands with the `Present a document in a call` Story (`ambre-roadmap.md` V1) | unimplemented |
| `MURMURE-706` | `FAIL` | Given a participant who is no member of the document, Present MUST show that participant nothing of it, and MUST offer the presenter to invite them as a viewer or to share the screen. | this spec section 3, present a document; `1-Foundations/ambre-spec-key-rotation.md section 3` (`SYNC-116`, `SYNC-119`) | not built | unbuilt -- lands with the `Present a document in a call` Story (`ambre-roadmap.md` V1) | unimplemented |
| `MURMURE-707` | `POST` | An edit or a scroll of a follower MUST stop it following the presenter. | this spec section 3, present a document | not built | unbuilt -- lands with the `Present a document in a call` Story (`ambre-roadmap.md` V1) | unimplemented |
| `MURMURE-708` | `POST` | A press on the follow bar MUST bring the follower back to the view of the presenter. | this spec section 3, present a document | not built | unbuilt -- lands with the `Present a document in a call` Story (`ambre-roadmap.md` V1) | unimplemented |
| `MURMURE-709` | `FRAME` | Presenting MUST NOT derive a key of the call from a key of the document, nor carry any part of the document over the media of the call. | this spec section 3, present a document; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-002`, `CALL-010`) | not built | unbuilt -- lands with the `Present a document in a call` Story (`ambre-roadmap.md` V1) | unimplemented |
| `MURMURE-710` | `FRAME` | Presenting MUST NOT change the membership of the document. | this spec section 3, present a document; `ZK-001` | not built | unbuilt -- lands with the `Present a document in a call` Story (`ambre-roadmap.md` V1) | unimplemented |
| `MURMURE-798` | `POST` | A press on `Stop following` MUST leave the member following nobody, remove the banner and send nothing. | this spec section 3, present a document | `ambre_app::shell::murmure_regions::the_follow_banner_names_the_presenter_until_stop_following` -- wasm tier: the state reads free, the banner leaves and the relay receives no command | none | verified |

### 1.18 The look of a call

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-808` | `OBS` | Over the phone width, in the band, the video region MUST lay its tiles on the ground of the stage, each tile rounded, as tall as the band past its margins and 200 pixels wide at most, centred across the band, the own tile at its right end on the foot of the row. | this spec section 3, the look of a call; `MURMURE-684` | `ambre_murmure::ui::call_videos::layout::tests::the_band_lays_rounded_tiles_on_the_stage` | none | verified |
| `MURMURE-809` | `OBS` | Each tile MUST name its member on a chip at the left of its foot, and the own tile MUST read `You` on a chip at the right of its foot. The chips MUST paint over the picture of the tile. | this spec section 3, the look of a call; `MURMURE-651` | `ambre_murmure::ui::call_videos::layout::tests::each_tile_names_its_member_on_a_chip_over_its_picture`; structural -- `ambre_app::host::AppView::paint_overlay` draws the videos, then the marks of the view, and the overlay pass of the render runtime draws each quad pushed after the first picture over the pictures | none | verified |
| `MURMURE-810` | `OBS` | A tile without video MUST show the initials of its member in the ink that reads on the peer colour (`PROFILE-010`), on a round face of the peer colour of the member, in the middle of the tile. | this spec section 3, the look of a call; `MURMURE-651`; `PRESENCE-006` | `ambre_murmure::ui::call_videos::layout::tests::a_tile_without_video_shows_its_initials_on_a_round_face` | none | verified |
| `MURMURE-811` | `OBS` | The outline of a speaker MUST be a ring of the success ink around its tile, inside a faint halo of that ink. | this spec section 3, the look of a call; `MURMURE-653` | `ambre_murmure::ui::call_videos::layout::tests::a_member_who_speaks_is_outlined_for_the_hold` -- the ring on the frame of the tile, and the halo around it | none | verified |
| `MURMURE-812` | `OBS` | The mark of a mute on the own tile MUST be a square of the error ink at the top left of the tile, with a microphone struck out in white. | this spec section 3, the look of a call; `MURMURE-685` | `ambre_murmure::ui::call_videos::layout::tests::the_own_tile_is_small_and_marks_a_mute` | none | verified |
| `MURMURE-813` | `OBS` | Over the phone width, during a call, the header of the channel of the call MUST hold the call controls on one pill of a faint tint of the success ink: the time since the call started beside a live dot, mute, the camera, the share, the fill, the people with the count of the participants, and `Leave` on the ground of an error. | this spec section 3, the look of a call; `MURMURE-603` | `ambre_app::shell::murmure_regions::the_header_groups_the_call_on_one_pill` -- wasm tier: the order, the time, the count and the ground of `Leave` | none | verified |
| `MURMURE-814` | `OBS` | In the fill grid, the tiles MUST fill the region past its margins in cells of one size, the last row from its left, and the own tile MUST take the strong line. | this spec section 3, the look of a call; `MURMURE-686` | `ambre_murmure::ui::call_videos::layout::tests::the_fill_grid_fills_the_region_from_the_left_of_its_last_row` | none | verified |
| `MURMURE-815` | `OBS` | Past one page, the band and the fill grid MUST show a round arrow at each side they turn to, and at their foot a dot per page, the page shown in the accent, beside the rank of the participants of the page among all of them. | this spec section 3, the look of a call; `MURMURE-654` | `ambre_murmure::ui::call_videos::layout::tests::the_pages_show_round_arrows_and_dots_with_the_rank_of_the_page` | none | verified |
| `MURMURE-816` | `OBS` | In the scene, the screen MUST sit in a rounded frame, with a chip at the left of its foot that names whose screen it is by the first word of the name of the member. | this spec section 3, the look of a call; `MURMURE-687` | `ambre_murmure::ui::call_videos::layout::tests::the_scene_frames_the_screen_and_names_whose_it_is`; `ambre_murmure::ui::call_videos::layout::tests::a_shared_screen_and_the_banner_name_the_member_by_the_first_word` | none | verified |
| `MURMURE-817` | `OBS` | On a desktop, the strip of the scene MUST be 176 pixels wide at the right of the screen, its tiles of one size down its height, the own tile last. | this spec section 3, the look of a call; `MURMURE-652`; `MURMURE-687` | `ambre_murmure::ui::call_videos::layout::tests::the_strip_of_the_scene_takes_its_tiles_down_its_height` | none | verified |
| `MURMURE-843` | `OBS` | The picture of a face MUST cover its tile with its aspect kept, and a shared screen MUST show whole inside its frame. | this spec section 3, the look of a call; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-015`) | `ambre_murmure::ui::call_videos::layout::tests::a_face_covers_its_tile_and_a_screen_shows_whole` -- each tile draws its face under `Fit::Cover` and the screen under `Fit::Contain`; `ambre_canvas::video::tests::a_face_covers_its_tile_and_shows_its_centre` -- the cover samples the centre part of the picture that fills the box; `ambre_canvas::video::tests::a_picture_keeps_its_aspect_inside_its_tile` -- the contain keeps the whole picture | none | verified |

### 1.19 The call on a phone

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-829` | `OBS` | Under the phone width, a page of the band and of the strip of a scene MUST hold three other participants, and a page of a filled call four. | this spec section 3, the call on a phone; `MURMURE-654` | `ambre_murmure::ui::call_videos::layout::tests::the_pages_take_the_size_of_their_layout_and_width`; `ambre_murmure::ui::call_videos::layout::tests::a_filled_phone_shows_the_speaker_large_over_a_strip_of_three` | none | verified |
| `MURMURE-830` | `OBS` | Under the phone width, the band MUST be 150 pixels tall, lay three tiles of one size across its width past margins of 8 pixels, and show no own tile. | this spec section 3, the call on a phone; `MURMURE-684` | `ambre_murmure::ui::call_videos::layout::tests::a_phone_band_lays_three_faces_across_its_width_and_no_own_tile` | none | verified |
| `MURMURE-831` | `OBS` | Under the phone width, a filled call MUST show one participant across the region: the pinned one, else the one who speaks, else the first of the page. The other tiles of the page MUST lie in a strip of tiles of four by five under it, and no own tile MUST show. | this spec section 3, the call on a phone; `MURMURE-686` | `ambre_murmure::ui::call_videos::layout::tests::a_filled_phone_shows_the_speaker_large_over_a_strip_of_three` | none | verified |
| `MURMURE-832` | `OBS` | Under the phone width, a filled call MUST take the place of the composer, and show at its foot round controls: mute, the camera, the share, the messages and hang up. The messages control MUST bring back the band. | this spec section 3, the call on a phone; `MURMURE-657`; `MURMURE-658` | `ambre_murmure::ui::view::state::tests::a_filled_phone_call_takes_the_place_of_the_composer`; `ambre_murmure::ui::call_videos::layout::tests::a_filled_phone_shows_the_speaker_large_over_a_strip_of_three` -- the foot stays free; `ambre_app::shell::murmure_regions::a_phone_keeps_the_fill_in_its_header_and_the_round_controls_at_its_foot` -- wasm tier: the order, the size, hang up on the error ink, the composer controls gone, and messages brings back the band | none | verified |
| `MURMURE-833` | `OBS` | Under the phone width, the scene of a screen MUST lay the screen across its top at sixteen by ten, a strip of three faces under it, and the own tile of 96 by 128 pixels under the strip at the right. | this spec section 3, the call on a phone; `MURMURE-687` | `ambre_murmure::ui::call_videos::layout::tests::a_phone_scene_frames_the_screen_over_a_strip_and_the_own_tile`; `ambre_murmure::ui::call_videos::layout::tests::a_screen_or_a_pin_widened_lays_out_the_scene` -- the strip under the screen | none | verified |
| `MURMURE-834` | `OBS` | Under the phone width, the arrows that turn the page MUST lie over the ends of the row of tiles, inside the region. | this spec section 3, the call on a phone; `MURMURE-815` | `ambre_murmure::ui::call_videos::layout::tests::a_phone_band_lays_three_faces_across_its_width_and_no_own_tile` | none | verified |
| `MURMURE-835` | `OBS` | Under the phone width, the header of the channel of a call MUST keep the fill of the call controls alone, as an icon between the name and the members control. | this spec section 3, the call on a phone; `MURMURE-785`; `MURMURE-813` | `ambre_app::shell::murmure_regions::a_phone_keeps_the_fill_in_its_header_and_the_round_controls_at_its_foot` -- wasm tier at 390 pixels: the clock, the toggles, the people, `Leave` and the devices hide, and the fill stands on no pill | none | verified |
| `MURMURE-836` | `OBS` | Under the phone width, the call pill MUST open on a phone before the channel, and hang up MUST take a dark tint of the ground of the pill. | this spec section 3, the call on a phone; `MURMURE-697`; `MURMURE-796` | `ambre_app::shell::murmure_regions::the_call_floats_away_from_its_channel_and_brings_it_back` -- wasm tier at 390 and 1025 pixels: the phone shows on the pill alone, and hang up keeps the error ink on the bubble alone | none | verified |
| `MURMURE-837` | `OBS` | The chip of a tile MUST keep its name on one line, and clip it to the tile when the tile is too narrow. | this spec section 3, the call on a phone; `MURMURE-809` | `ambre_murmure::ui::call_videos::layout::tests::a_name_keeps_one_line_in_a_narrow_tile` | none | verified |

### 1.20 Tell who speaks and who is who

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-911` | `FAIL` | Given an audio level that the SFU writes into the header extension of a packet, the page MUST NOT outline a tile from it: the level comes from the decrypted audio alone. | this spec section 3, the video region; `MURMURE-653` | `ambre_app::call_stage::tests::the_level_of_a_slot_is_read_from_its_decoded_audio` -- wasm tier: the level of a slot is that of its decoded track, read by an analyser of its own | none | verified |
| `MURMURE-913` | `FAIL` | Given two participants of a call who share a display name, each tile, the chip of a shared screen and the follow banner MUST tell them apart by the handle, as the member list does. | this spec section 3, the video region; `MURMURE-816`; `MURMURE-797` | `ambre_murmure::ui::call_videos::layout::tests::the_first_word_of_a_shared_name_keeps_its_handle` | none | verified |

### 1.21 Hear a call without video

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-921` | `POST` | During a call, the device panel MUST offer an audio-only switch, and while it is on, the page MUST send no camera and ask the SFU for no camera video. | this spec section 3, audio only; `1-Foundations/ambre-spec-call-media.md section 3` (`CALL-185`) | `ambre_belt::murmure::tests::audio_only::an_audio_only_member_gets_no_video_sends_no_camera_and_still_hears` -- browser tier, under Chrome: Ada's switch leaves her sender with no track and her camera button disabled, and no byte of video reaches her and no frame leaves her camera, while she decodes Bob's audio | none | verified |
| `MURMURE-922` | `POST` | Turning the audio-only switch off MUST ask the SFU for the videos of the page again, and send the camera again that the switch stopped. | this spec section 3, audio only; `MURMURE-921` | `ambre_belt::murmure::tests::audio_only::an_audio_only_member_gets_no_video_sends_no_camera_and_still_hears` -- browser tier, under Chrome: the switch off puts Ada's camera back on its sender, and the videos of both members arrive again | none | verified |
| `MURMURE-923` | `POST` | The audio-only switch MUST be the one each later call of this browser starts with. | this spec section 3, audio only | `ambre_murmure::ui::call_devices::tests::the_audio_only_switch_reads_back_from_the_local_storage`; `ambre_belt::murmure::tests::audio_only::an_audio_only_member_gets_no_video_sends_no_camera_and_still_hears` -- browser tier, under Chrome: the local storage holds the switch, and Ada's next call posts the choice of no video alone and receives no video | none | verified |
| `MURMURE-924` | `FRAME` | The audio-only switch MUST NOT write into a channel or into the settings of the user. | this spec section 3, audio only; `ZK-044` | structural -- the switch writes the local storage of the browser alone, and the one command of the bus it posts is a choice of videos, for the SFU alone (`CALL-132`); `ambre_murmure::ui::call_devices::tests::the_audio_only_switch_reads_back_from_the_local_storage` | none | verified |

* **Budget.** the interval between two asks of who is in a call is the call roster row of
  `ambre-spec-budgets.md section 1`. The time a call rings is the call ring row. The call rows of
  that section hold the participant cap, the videos per receiver and the time to live. The paint of
  the videos is the call video paint row.
* **Boundary.** the call message and its end are sealed like any message (`ZK-001`). A ring
  rides their sealed summaries, so the relay learns no ring and no decline (`MURMURE-647`). What the relay
  learns from an ask of who is in a call is `ZK-024`. `ZK-021` and `ZK-022` bound the rest.
* **Verification.** 146 `verified`, 8 `unimplemented`. The relay half holds in the database tier.
  The engine and the two workers hold on the host, and the whole path in the browser tier, under
  Chrome and Firefox.

---

## 2. WHAT EACH USER SEES

| Ada does | Bob does | The channel holds | Each member sees | Test |
|---|---|---|---|---|
| calls Bob from the header of their direct message | joins from the message | a call message | each hears the other (`MURMURE-599`) | `ambre_belt::murmure::tests::a_call_from_the_header_of_a_direct_message_mutes_and_hangs_up` |
| mutes | listens | the same message | Bob hears silence from Ada (`CALL-074`) | `ambre_belt::murmure::tests::a_call_from_the_header_of_a_direct_message_mutes_and_hangs_up` |
| hangs up | stays | the same message | Bob alone in the call (`MURMURE-604`) | `ambre_belt::murmure::tests::a_call_from_the_header_of_a_direct_message_mutes_and_hangs_up` |
| mutes, then picks another microphone in the device panel | listens | the same message | Bob hears silence from Ada until her unmute, then the new microphone (`CALL-078`, `CALL-080`) | `ambre_belt::murmure::tests::a_member_changes_its_microphone_during_a_call_with_no_gap` |
| unplugs the microphone she chose | listens | the same message | Bob hears the default microphone of Ada, and her header says so (`CALL-081`, `MURMURE-610`) | `ambre_belt::murmure::tests::a_member_changes_its_microphone_during_a_call_with_no_gap` |
| turns her camera on during the call | is in the call | the same message | Bob's channel draws Ada's video above his message list (`MURMURE-620`, `MURMURE-622`) | `ambre_belt::murmure::tests::a_member_draws_the_video_of_another_on_its_canvas` |
| turns her camera on, and her browser refuses it | is in the call | the same message | Ada reads that the camera is blocked, and each still hears the other (`MURMURE-623`) | `ambre_belt::murmure::tests::a_member_draws_the_video_of_another_on_its_canvas` |
| calls, and her browser refuses the microphone | nothing | nothing new | Ada reads that the microphone is blocked (`MURMURE-601`, `MURMURE-602`) | `ambre_belt::murmure::tests::a_refused_microphone_starts_no_call_and_says_why` |
| starts a call | nothing | a call message | Ada in the call, and a join (`MURMURE-408`, `MURMURE-409`) | `ambre_belt::murmure::tests::a_call_message_shows_who_is_in_the_call_until_it_ended` |
| is in the call | joins from the message | the same message | Ada and Bob in the call (`MURMURE-411`) | `ambre_belt::murmure::tests::a_call_message_shows_who_is_in_the_call_until_it_ended` |
| leaves | leaves last | the message and its end | the call ended, and no join (`MURMURE-591`, `MURMURE-412`) | `ambre_belt::murmure::tests::a_call_message_shows_who_is_in_the_call_until_it_ended` |
| is alone in the call, and her browser dies | nothing | the message, no end | the call ended, one time to live later at most (`MURMURE-592`) | `ambre_belt::murmure::tests::a_call_whose_last_participant_crashed_reads_ended` |
| calls Bob from the header of their direct message | reads another channel | a call message | Bob's page rings, with an accept and a decline (`MURMURE-641`) | `ambre_app::shell::murmure_regions::the_ring_alert_names_the_caller_and_offers_accept_and_decline` |
| calls Bob from the header of their direct message | writes in a Prose document, then accepts | a call message | Murmure opens in the call in a new tab, and the document stays (`MURMURE-1009`) | `ambre_belt::murmure::tests::ring::a_call_rings_a_document_and_opens_in_a_new_tab` |
| calls, then hangs up | writes in a Prose document | the message and Ada's end | Bob reads that Ada called, with the way to write back (`MURMURE-1012`) | `ambre_belt::murmure::tests::ring::a_document_declines_a_call_and_says_the_one_it_missed` |
| waits | declines | the message and Bob's end | Ada's call ends, and her header says the call was declined (`MURMURE-644`, `MURMURE-645`) | `ambre_murmure::ui::call_ring::tests::a_decline_or_the_timeout_ends_the_ring_of_the_caller` |
| waits | does not answer | the message and Ada's end | the ring stops on both pages at the timeout, and Ada's header says no answer (`MURMURE-643`, `MURMURE-644`) | `ambre_murmure::ui::call_ring::tests::a_decline_or_the_timeout_ends_the_ring_of_the_caller` |
| starts a call | starts a call at the same instant | one call message | one call that holds both (`MURMURE-594`) | `ambre_server::ws::handler::call::tests::two_starts_at_once_make_one_call_that_holds_both_starters` |

---

## 3. MODEL

**CRDT containers.** the `call` and the `call_end` of a message, in
`ambre-spec-murmure-schema.md section 3`. `call` names the call. `call_end` holds one entry per
member who wrote the end, keyed by that member, as `reactions` is.

**A start, in steps.**

1. The client mints the call identifier, its random bits from the generator of the OS.
2. It joins the call as a start. The relay creates the state of the call and seats the starter.
3. Once seated, the client posts the call message in the channel (`MURMURE-408`).

So a call message never names a call the relay did not hold. A join from the message is no start:
the relay refuses it once the state of the call is gone (`CALL-068`). The membership of the channel
admits the call, and the start writes nothing to it (`MURMURE-407`, `MURMURE-410`).

**Racing starts.** The relay holds one key per channel that names its live call. A start takes
that key in one script, and creates its call. A start that finds the key on another call joins
that call in its place (`CALL-160`). The admission names that call, and the start posts no call
message (`MURMURE-594`).

A join of that call refused as ended frees the key, so a call lost with no last leave never
holds the channel (`CALL-161`). The heartbeat of each seat refreshes the key, and the last leave
deletes it. The relay learns nothing new: the state of each call already names its channel.

**Who is in the call.** The relay holds the signed join of each seat (`ZK-022`). A reader asks the
relay for them, and verifies each against the membership log of the channel (`MURMURE-596`). The
message shows the members that pass. Nothing of the list is written into the message
(`MURMURE-409`).

The view ticks while it shows the channel. Each tick asks for each call of the held segments
that the relay has not answered gone, once per interval at most (`MURMURE-595`). A call with an
end written is asked about too, so each ended call costs one ask.

**The call card.** The list draws a call message as a card, never as text (`MURMURE-745`):

| Part | Live call | Ended call |
|---|---|---|
| icon | a phone on the success ink | a phone on the faint ink |
| title | `Call in progress` | `Call ended` |
| line | `Started by`, the author, the time of the message | the same |
| faces | who is in the call, at its right | none |
| button | `Join` while the member is out of it (`MURMURE-746`) | none |

The card shows the start, not a running duration. The header counts the duration already.

**A live call in the sidebar.** The sidebar marks each channel whose held segments name a live
call, with no name. Off the channel the view shows, the mark adds the count of its participants
(`MURMURE-689`). The entry of the channel the view shows draws their initials in its place. It
draws four at most in their order of arrival, then `+N` for the others (`MURMURE-690`).

So a crowded call keeps every count of the sidebar in view, and the sidebar never scrolls across
(`MURMURE-871`). The count comes from the same ask, so the sidebar asks for each live call of each
held channel at the same interval.

A channel never opened shows its live call too (`MURMURE-691`). The ring cue of its call message
names the call. Any member seals a cue, so no cue removes or replaces a call by itself
(`MURMURE-910`). A later ring adds its call beside the first. The end cue asks the relay at the
next tick, and its answer of no state takes the call away.

The listing of the channels names each live call, so a call that started before the watch shows
too (`CALL-162`). The tick then asks for that call
as for a held one. The listing asks nothing more: the boot of a page and a join list already.

`ZK-024` holds for each such ask: the relay learns the session, the call, the channel and the
instant, and stores none of it. An ask for a channel the view does not show tells it no more.
The relay already holds the subscription of that session to the channel, and the seats of the
call. The instant of the ask says that the page is open, which its socket already says. The count
and the initials read the same answer, so a name in the sidebar would cost the relay nothing
either. The sidebar keeps names out for its own width, never for the relay.

**What the relay learns by the ask** is `ZK-024`: the session, the call and the instant. The
watching sample of the same tick already tells the relay that this session shows the channel
(`MURMURE-121`). The relay knows the calls of the channel from their
state. The ask reads that state and writes nothing.

**The end of a call.** Two sources, in order:

1. **The end written.** The relay answers a leave with whether its seat was the last (`CALL-069`).
   That client writes its end into the call message, sealed (`MURMURE-591`). Each member writes
   under its own key alone (`MURMURE-593`). A message of a final segment takes no end.
2. **The state gone.** A last participant who crashes, or loses its network, writes no end. The
   relay closes a socket that answered no ping for one time to live. It drops the state of
   the call with its last seat (`CALL-073`, `SRV-251`). The next ask answers that the relay
   holds none, and the reader shows the call ended (`MURMURE-592`).

Any member of the channel writes an end key, in the call or not. So the key reads ended only
until the relay answers. A roster with a seat in it outweighs every key, and the call shows live
(`MURMURE-910`). The trade is that a relay could show an ended call live by replaying the signed
joins of its seats. It gains nothing it lacks: it already decides who it seats.

The relay keeps no record that a call ended: the absence of its state is all it holds. So the
relay never learns which calls of a channel ended, and holds no history and no duration
(`ZK-022`). An end written by a member stays when the relay forgets the call.

**The call controls.** The header of a shown channel holds them, a direct message included. Each
control is a button with an icon of its own and an accessible name (`MURMURE-605`).
Each icon reaches a command of the Murmure table, so its tooltip names that command
(`MURMURE-730`). The palette reaches the same commands, and the page performs the same verb for
each (`MURMURE-731`). A pin acts on one participant, so the palette runs no pin.

| The page | The header offers |
|---|---|
| in no call, a channel shown | the call button (`MURMURE-599`) |
| asking for the microphone | the call button, whose tooltip says what it waits for; a press does nothing |
| in a call, its channel shown | mute and hang up (`MURMURE-603`) |
| in a call, another pane shown | no control: the call bubble or the call pill holds them (`MURMURE-728`) |

A start in a channel whose call runs sits in that call: the relay holds one call per channel
(`CALL-160`). So the call button joins a call that runs, and the page reads no list to decide it.

A call gesture is the call button, or Join call in the menu of a call message. The page asks the
browser for the microphone first. Only once it holds the microphone does the page start or join
the call (`CALL-076`). So a refusal posts no call message and takes no seat (`MURMURE-601`). The
header then shows why the call did not start, until the next call gesture (`MURMURE-602`):

| The browser answers | The header shows |
|---|---|
| a refusal of the user or of a policy | the microphone is blocked |
| no capture device | no microphone is found |
| any other failure | the microphone did not open |

Mute stops the sound of the member and keeps the call. What mute does on the wire is
`CALL-074` and `CALL-075`. Hang up is a leave, so the relay takes the seat out of the roster. Each
reader of the call message then reads the member out of the call (`MURMURE-604`). A last hang-up
writes the end, as any last leave does (`MURMURE-591`).

**The ring.** A call of a direct message rings the other member. The call message alone tells
that member's pages of the call. Its sealed summary carries a cue: the call, a ring, and the
instant its writer wrote it (`1-Foundations/ambre-spec-residency.md section 3`). A page that does
not hold the channel reads the cue from the summary alone, as it counts a badge (`MURMURE-641`).

1. The caller starts the call from the header, and posts the call message once seated
   (`MURMURE-408`). Its header says that it waits for an answer.
2. Each open page of the other member hears the cue, whatever application it shows. A free page
   rings: an alert names the caller, and offers accept and decline. One page alone sounds
   (`MURMURE-1013`).
3. Accept joins the call as Join call does, the microphone first (`MURMURE-642`). A page that
   shows a document opens Murmure in a new tab, which joins (`MURMURE-1009`).
4. Decline writes the end of the member into the call message, under a decline cue. A page
   that does not hold the channel opens it to write the end (`MURMURE-642`).

The ring ends at the first of these:

| The event | The page of the member | The page of the caller |
|---|---|---|
| the member accepts | stops ringing, and joins | stops waiting once the call admits the member (`MURMURE-644`) |
| the member declines | stops ringing | hangs up, and says the call was declined (`MURMURE-644`, `MURMURE-645`) |
| the ring timeout passes | stops ringing, and writes nothing (`MURMURE-643`) | hangs up, and says no answer (`MURMURE-644`, `MURMURE-645`) |
| the caller hangs up | stops ringing at the end cue (`MURMURE-650`) | ends the call |

A hang-up of the caller is the last leave, so it writes the end under an end cue. That end
also stops the ring of another tab of the member that declined. A page in a call rings for no
other call, and a cue older than the timeout rings nothing: a reconnect replays old cues
(`MURMURE-648`). A call of any other channel rings no page: its members join from the call
message (`MURMURE-649`).

The timeout reads the instant of the cue on the clock of the reader. So a drift between the two
clocks moves the end of the ring on the page of the member. The ring timeout is the call ring row of
`ambre-spec-budgets.md section 1`. The caller dates the cue, so the clock of the reader bounds it.
A cue ahead of that clock rings one timeout from now at most. A cue dated past one timeout ahead
rings nothing, replayed or not (`MURMURE-912`).

**A page that shows a document** holds no channel. It asks for the list of the channels, then for
the segments of the direct messages alone, and hears their cues (`MURMURE-1008`). Its document opens
first, so the ring never delays it. The new tab of an accept opens the bare address of Murmure. The
page leaves the call in the storage of its own tab, and the browser copies it into the new one. An
address that named a call would open the microphone of whoever follows a link (`MURMURE-1011`).

**The pages of one browser** tell each other that the user answered, so the others stop at once
(`MURMURE-1010`). They share one lock, and the page that holds it sounds. Nothing of this leaves the
browser.

**The other devices of the member** stop too (`MURMURE-1018`). For an accept, the relay tells each
connection of the member that one of them took a seat, and names the call (`SRV-510`). It knows both
from the seat, so it learns nothing. For a decline, the cue of the member's own end reaches them. A
device that connects after an accept hears no such word, and rings until the timeout.

**A call nobody answered** leaves one line on the page the user looks at, or on the next one
(`MURMURE-1012`). It names the caller and the hour, or says that the call came during another one.
Its button opens the direct message. A page that shows that direct message says nothing, since its
call message is on screen.

The title of the alert reads as an alert, so a screen reader reads it when it shows. Accept and
decline are buttons with an accessible name, each in the order of the keyboard (`MURMURE-646`).
The alert takes no focus: a member who types keeps the key in the field. The tone is
synthesized by the page, two pitches together, one second on and two off. A browser that holds
audio until a gesture keeps the tone silent, and the alert still shows.

**What the relay learns by a ring** is what a call message and an end tell it (`ZK-001`). That
is an update of the channel, at its instant. The cue travels sealed inside it. A page that declines
and does not hold the channel asks for its documents, as a read does (`MURMURE-647`).

**The devices.** During a call, a chevron sits beside mute and another beside the camera. Both
show in the header of the channel of the call and in the call bubble. Each opens the device panel,
and the header offers no other control of the devices (`MURMURE-845`). The panel offers a choice of
microphone, and a choice of speaker where the browser can route the audio of a call
(`MURMURE-609`).

Out of a call, Settings holds the same two choices, where the member sets the
devices of the next call (`MURMURE-846`). Settings shows them, and still writes them to this
browser alone (`MURMURE-613`).

| The browser lists | The panel shows |
|---|---|
| no name, before the microphone is granted | the default microphone alone, and that names show once it is allowed (`MURMURE-608`) |
| each device by name | the default one, then each device (`MURMURE-607`) |
| no output by its identifier | no choice of speaker |

The choice stays in the storage of the browser on this device (`MURMURE-612`). It never reaches a
channel or the settings document of the user (`MURMURE-613`). A device identifier names nothing on
another device, and a list of devices nearly names a machine (`ZK-026`).

A chosen device can go away. The call goes on with the default one, which
`1-Foundations/ambre-spec-call-media.md` states. The header then shows which device the call uses,
until the member chooses again or the call ends (`MURMURE-610`):

| A device goes away | The header shows |
|---|---|
| the chosen microphone | the call sends the default microphone |
| the chosen speaker | the call plays on the default output |

The choice stays stored: the device that comes back serves the next call.

**The volumes.** During a call, the device panel also offers the volumes of the call:

| The panel shows | When |
|---|---|
| a volume for each other participant, named by its member (`MURMURE-614`) | the browser sets the volume of an audio element |
| no volume for a participant (`MURMURE-615`) | the volume of an element is read-only, as on iOS |
| the gain of the microphone, a return to the automatic gain, and a meter of the level sent (`MURMURE-616`) | always, during a call |

Each volume and the gain is a slider with an accessible name, which the arrow keys move. The
return to the automatic gain is a checkbox, and the meter names the level it shows
(`MURMURE-617`). A slider moved by hand turns the automatic gain off. What a volume and a gain do
to the sound is `1-Foundations/ambre-spec-call-media.md section 3`. The panel shows no volume for
the whole call: the system holds it.

The page keeps each volume by member, and the gain, in the storage of the browser on this device
(`MURMURE-618`). A volume suits one listener on one device. It never reaches a channel
or the settings document of the user (`MURMURE-619`, `ZK-027`).

**Audio only.** A member on a weak machine or link can drop the videos of a call and keep its
sound. During a call, the device panel offers an audio-only switch, a labelled checkbox. While it
is on, three things hold (`MURMURE-921`):

1. The page stops the camera, and the camera button reads disabled.
2. The page asks the SFU for a choice of no video, so no camera reaches it
   (`1-Foundations/ambre-spec-call-media.md section 3`, `CALL-185`).
3. The audio of the call plays as before.

The other members keep their videos, since the choice of one receiver bounds its own downlink alone.
A share still arrives: the screen does not follow a choice of videos. Turning the switch off asks
the SFU for the videos the page shows again. It also opens again the camera that the switch stopped
(`MURMURE-922`).

The page keeps the switch in the storage of the browser on this device. Each later call of this
browser starts with it (`MURMURE-923`). The switch suits one machine and one link, so it never
reaches a channel or the settings document of the user (`MURMURE-924`). The SFU learns that the
member watches no sender, which `ZK-044` already grants it.

**The camera.** During a call, the header offers the camera button beside mute. A press opens the
camera and sends it into the call. A second press stops it (`MURMURE-622`). How the sender takes the
camera is `1-Foundations/ambre-spec-call-media.md section 3`. The call button starts a call with the
camera off, and a press of the camera button makes it a video call.

| The camera | The button shows | Its pressed state |
|---|---|---|
| off | `MdiVideo`: turn the camera on | not pressed |
| asked of the browser | `MdiVideo`, disabled | not pressed |
| sent into the call | `MdiVideoOff`: turn the camera off | pressed |

The camera button is a button with an accessible name, and it takes the focus (`MURMURE-624`). A
press writes nothing into the channel (`MURMURE-625`).

A camera the browser does not open leaves the call on its audio. The header then shows why, until the
next press of the camera button or the end of the call (`MURMURE-623`):

| The browser answers | The header shows |
|---|---|
| a refusal of the user or of a policy | the camera is blocked, and the call goes on with its audio |
| no capture device | no camera is found, and the call goes on with its audio |
| any other failure | the camera did not open, and the call goes on with its audio |

**The screen.** During a call, the header offers the share button beside the camera button. A
press asks the browser for a screen or a window, and the browser shows its own picker. The pick
goes into the call, and a second press stops it (`MURMURE-632`). How the sender takes the screen is
`1-Foundations/ambre-spec-call-media.md section 3`.

| The share | The button shows | Its pressed state |
|---|---|---|
| off | `MdiMonitorShare`: share the screen | not pressed |
| asked of the browser | `MdiMonitorShare`, disabled | not pressed |
| sent into the call | `MdiMonitorOff`: stop sharing the screen | pressed |

The share button is a button with an accessible name, and it takes the focus (`MURMURE-633`). A
press writes nothing into the channel (`MURMURE-631`).

A capture the browser does not give leaves the call as it was. The header then shows why, until the
next press of the share button or the end of the call (`MURMURE-634`):

| The browser answers | The header shows |
|---|---|
| a refusal of the user or of a policy, or a picker the member closed | the screen is not shared: the share was refused or cancelled |
| no screen to capture | the screen is not shared: no screen is found |
| any other failure | the screen is not shared: the capture did not open |

A browser cannot tell a refusal from a picker the member closed: both read as a refusal.

The browser bar also stops a share, and so does the close of a shared window. The button then
reads off. A later share of another member takes the screen, and the member who shared stops. The
header then says that another member shares now, until the next press or the end of the call
(`MURMURE-630`).

**The video region.** While the page is in a call, the channel region shows a video region at its
top, above its message list (`MURMURE-620`). The list gives up the height of the region. A
call with every camera off shows the region too: it says who is in the call and who speaks.

Each participant of the page shown takes a tile (`MURMURE-651`). The region takes one of three
layouts, and none is a menu: the region picks it from the call.

| Layout | When | Its page of other participants | The member's own tile |
|---|---|---|---|
| band | by default, a row above the message list | 5 over the phone width, 3 under it | apart, at the end, smaller (`MURMURE-684`); none on a phone (`MURMURE-830`) |
| fill grid | after the fill button, with no screen and no pin | 9 over the phone width; on a phone, one large and 3 in a strip | the last cell, the size of every cell (`MURMURE-652`); none on a phone (`MURMURE-831`) |
| scene | widened, with a received screen or a pin | 4 in the strip, 3 on a phone | the last place of the strip (`MURMURE-652`); under the strip on a phone (`MURMURE-833`) |

The page sizes follow the room each layout has. Nine tiles in a band of about 200 pixels draw faces
of 50 pixels, which nobody reads. The count of the tiles of the fill grid sets its columns, as the
mockup does, its own tile counted. Two columns hold up to four tiles, three up to six, and four past
six (`MURMURE-686`). A full page is then four by three, its last row short of two cells. It never
sets a column aside for the member.

A phone fills its call otherwise (`MURMURE-831`). The rules of the tiles:

1. The participants keep the order the call admitted them, with a video or without one.
2. A choice of videos moves no tile: a page shows the same members before and after its videos
   arrive.
3. The fill grid takes its columns from the count of its tiles. A row takes the count of columns
   that gives the largest tiles, and sits centred.
4. A picture keeps the aspect of its camera inside its tile, and a chip at its foot names its member.
5. A tile whose member sends no video shows the initials of its member.

The page learns the member of each video slot as it learns the member of an audio slot. The call
worker names the sender of the slot at its first chunk (`CALL-084`). The Sync worker names the
member of that sender. The render runtime draws the picture inside its tile (`CALL-015`).

The SFU forwards nine videos at most to a desktop and to a phone (`CALL-041`). So the largest
page of each width holds each picture a receiver gets. No tile of a page waits on a picture the
SFU never sends.

Past the page size of its layout, the region shows the other participants in pages
(`MURMURE-654`). An arrow at each end of the band, the grid or the strip turns the page. The header
offers the same two turns as buttons. A participant who speaks on another page marks the arrow
toward it (`MURMURE-688`).

The page names the count of videos of its width in each choice (`MURMURE-704`). The two counts
are equal today. A desktop count of eleven would fill the grid of four by three. It waits on the
`Forward eleven videos to a desktop` Story (`ambre-roadmap.md`).

The grid opens on the first page, and the turns stop at the first and at the last. A page past the
last, after a leave, shows the last. The list of every participant opens from the participants
button of the header. That list is in the page, so a participant the canvas draws no tile for
still reaches a screen reader (`CHROME-029`).

The page asks the SFU for the video of exactly the members whose tile the grid shows
(`MURMURE-667`). It names each one by its sender index, in the order of the grid. A member who
joined again names the sender the call admitted last. A new choice leaves at each turn of the
page, each pin and each change of the participants, and never twice the same. The order of the
grid follows the admission, so a turn of the page asks for the senders of that page alone.

The SFU fills a slot that a short last page leaves with the most recent speakers (`CALL-041`). The
grid draws no tile for them.

The tile of another participant shows a pin button while the pointer is over it (`MURMURE-865`).
A press on that button pins the member, and a second press unpins it (`MURMURE-668`). A press
elsewhere on the tile pins nothing (`MURMURE-866`). The pin button of the list does the same. The
keyboard and a touch screen, which shows no hover, reach the pin through the list.

In the band, the pinned tile sits at the start, larger than each other tile, on every page.
Widened, a pin lays out the scene with the pinned tile as its subject (`MURMURE-687`). The pinned
member takes a place of the page, so the choice still names the count of the width at most.

The choice marks the pinned member large. The SFU then sends the top layer of that member that
the estimate holds, even while another member speaks (`CALL-128`). A pinned member who leaves the
call frees the pin. A turn of the page, a pin and the list write nothing into the channel. The
choice reaches the socket of the SFU alone (`MURMURE-670`, `ZK-044`).

In the band, the member's own tile sits apart, at the right end, smaller than each other tile
(`MURMURE-684`). It reads "You", and it marks a mute of the member (`MURMURE-685`). While the camera
goes into the call, the tile draws it mirrored, as a mirror shows a face (`MURMURE-656`). The page
hands the render runtime the track the video sender already carries, so the preview opens no second
capture and touches no session (`CALL-100`). With the camera off, the tile shows the initials of the
member. No other tile marks a mute: a mute sends silence, and nothing tells a receiver of it
(`ZK-025`).

The tile of a participant who speaks is outlined (`MURMURE-653`). The page reads the audio level of
each received audio slot, once per interval of the call speaker row of `ambre-spec-budgets.md
section 1`. A level past the level of speech of that row outlines the member of the slot. The
outline stays until the hold of that row after its last speech.

The page reads that level from the decrypted audio of the slot, by an analyser of its own. Each
packet also carries a level in a clear header extension, which the SFU reads to rank speakers
(`CALL-047`). The SFU can rewrite that one, so the outline never reads it (`MURMURE-911`). The
analysers touch no playout, and the page writes nothing of the level (`ZK-025`).

A received screen takes a tile taller than each tile of a camera (`MURMURE-629`). The first
picture of a screen widens the call into the scene (`MURMURE-692`). The screen spans the region and
the faces move to a strip beside it, or under it on a phone (`MURMURE-687`). Text on a screen
needs the room, and the faces stay in view.

A member who brings the band back keeps it until
another share starts (`MURMURE-694`). The widening writes nothing and leaves the focus where it
was, so a member who types keeps typing (`MURMURE-695`). The page shows no screen it shares
itself.

The fill button of the header widens the call to the whole height above the composer, and a
second press brings back the band (`MURMURE-657`). The list then keeps no height, and the composer
stays, so the member still writes during the call (`MURMURE-658`). A phone gives the foot to the
round call controls instead (`MURMURE-832`). The grid grows with the region,
which makes a face among nine readable. The button carries an accessible name and its pressed
state, and the keyboard reaches it (`MURMURE-659`). The band comes back at the end of the call.

| The call | The button shows | Its pressed state |
|---|---|---|
| a band | `MdiFullscreen`: fill the channel region with the call | not pressed |
| the whole region | `MdiFullscreenExit`: shrink the call to a band | pressed |

Out of a call, the region takes no height (`MURMURE-621`). The thread panel shows no video
region.

**The look of a call.** The region follows the Murmure calls mockup of `research/mockups`. It
lies on a stage, a ground of its own token, a shade apart from the sunken ground of a tile.

| Element | Look |
|---|---|
| band | 204 pixels tall; tiles 200 pixels wide at most, centred; the own tile 150 by 94 at the right end, on the foot of the row (`MURMURE-808`) |
| tile | rounded corners on the sunken ground; a chip at its foot names its member, `You` at the right on the own tile (`MURMURE-809`) |
| no video | the initials in the ink of the peer colour on a round face of that colour (`MURMURE-810`) |
| speaker | a ring of the success ink inside a faint halo of it (`MURMURE-811`) |
| mute | a square of the error ink with a microphone struck out, at the top left of the own tile (`MURMURE-812`) |
| fill grid | cells of one size that fill the region, the last row from its left, the own tile on the strong line (`MURMURE-814`) |
| pages | a round arrow at each side, and dots at the foot beside `1-9 of 20` (`MURMURE-815`) |
| scene | the screen in a rounded frame, a chip that names whose screen it is, and a strip 176 pixels wide (`MURMURE-816`, `MURMURE-817`) |
| fill of a picture | a face covers its tile and shows its centre part; a shared screen shows whole inside its frame (`MURMURE-843`) |

The render runtime draws each picture over the ground of its tile. The chips, the marks and the
rings paint after the pictures, so a picture hides none of them (`MURMURE-809`).

A face covers its tile, so a tile of the grid shows no margin around a picture of another aspect.
Its edges hold nothing the call needs. A shared screen shows whole, since its every edge may hold a
word: its frame keeps a margin on the free axis (`MURMURE-843`). The mini video of the bubble
follows the same rule.

The header holds the controls of a call on one pill (`MURMURE-813`). It reads the time since the
call started beside a live dot. Mute, the camera, the share, the fill and the people with their
count follow. A chevron of the devices follows mute and the camera (`MURMURE-845`). A red
`Leave` ends it, and hangs up as the hang up of the bubble does. The pages stay beside the pill.

**The call on a phone.** Under the phone width the call follows the phone view of the calls
mockup. A page holds three faces in a row, the width of the phone (`MURMURE-829`).

| Element | Look on a phone |
|---|---|
| header | the back control, the name, the fill as an icon and the members control (`MURMURE-835`) |
| band | 150 pixels tall, three tiles across past margins of 8 pixels, no own tile (`MURMURE-830`) |
| filled call | the pinned one, else the speaker, else the first of the page, large; three tiles of four by five under it; no own tile (`MURMURE-831`) |
| scene of a screen | the screen at sixteen by ten, three tiles under it, the own tile of 96 by 128 under them at the right (`MURMURE-833`) |
| call pill | a phone before the channel, and hang up on a dark tint of its green (`MURMURE-836`) |
| foot of a filled call | round controls in place of the composer: mute, the camera, the share, the messages and hang up (`MURMURE-832`) |
| pages | the arrows over the ends of the row, and the dots at its foot (`MURMURE-834`) |
| chip | the name on one line, clipped to a narrow tile (`MURMURE-837`) |

The header has no room for the pill of a desktop beside the name. So the band offers the fill
alone, and a filled call holds the other controls at its foot. The messages control brings
back the band, the list and the composer.

The mockup turns the pages of a phone with a swipe, and draws no arrow. The video region is
canvas content, and the canvas takes no swipe of a row today. So the arrows stay, over the ends
of the row, and the three faces keep the width of the mockup (`MURMURE-834`).

**Away from the channel of the call.** The call lives in the page, so it goes on while Murmure
shows another channel, a thread or the list (`MURMURE-701`). Another application does not keep
it yet. A page boots one kind of document, and a switch of kind loads the page again
(`ambre-spec-launcher.md`). The call then ends with the page (`MURMURE-726`). The page shows the
call where the member is:

| Width | Shows | Holds |
|---|---|---|
| over the phone width | the call bubble, floating over the content | the channel, the time in the call, the faces, mute, the camera, the share, the way back and hang up (`MURMURE-696`) |
| under the phone width | the call pill, under the header | the channel, the time in the call, the faces, mute and hang up (`MURMURE-697`) |

Another channel shows no video region: the call floats over it instead (`MURMURE-727`). The way
back of the bubble, and a press on the pill, show the channel of the call in Murmure
(`MURMURE-700`). Neither writes into a channel, moves a read cursor or changes the choice of
videos (`MURMURE-702`). Each control names itself and takes the focus (`MURMURE-693`).

The bubble draws as the mockup of calls. The grip names the channel after a hash, and the time in
the success colour after a live dot. Each face is an avatar on the identity colour of its member,
and a ring in the success colour marks the member who speaks. The controls sit under a rule, and
hang up paints the error colour (`MURMURE-796`). The bubble rounds its corners by 16 px, and its
grip ends on three dots in the faint ink, the mark of a handle (`MURMURE-850`).

The bubble rests in a corner of the content. A drag moves it, and its release rests it in the
nearest corner (`MURMURE-703`). At rest it keeps 20 px from the side of the content and 46 px from
its foot (`MURMURE-849`). That margin clears a status bar of 32 px. It floats over the canvas, so it
publishes the box it covers (`MURMURE-698`, `CHROME-171`), and the box of its mini video. A press
on its faces opens the mini video, and a second press folds it (`MURMURE-699`):

| The call brings | The mini video shows |
|---|---|
| a received screen | the screen |
| no screen, and a slot that carries the camera of the member who spoke last | that camera |
| neither | no video, and the page asks the SFU for no other video (`MURMURE-702`) |

The render runtime draws the picture through the box, never an element over the canvas
(`CALL-015`). The host draws it over the overlay of every application alike. Only Murmure
verifies it end to end today, since a call ends with a switch of application (`MURMURE-726`). The
overlay repaints at each frame the picture shows, and the content keeps its paint. On
2026-11-25, the two video tests of the browser tier read the same paint time on one build, with
the bubble and with the region. The pill shows no video.

**Present a document.** A screen share of an Ambre document sends pixels of what every member
could open. Present opens the document itself for each participant who is a member of it, and
each follows the view of the presenter (`MURMURE-705`). Each keeps their own panel, selection and
tools. An edit or a scroll stops following, and a press on the follow bar resumes it
(`MURMURE-707`, `MURMURE-708`).

A member who follows reads the follow banner over the top of the content, in the mention ink. The
banner shows the face of the presenter on their identity colour, their name, and `Stop following`
(`MURMURE-797`). A press on `Stop following` leaves the member free, and the banner leaves
(`MURMURE-798`). The banner floats over the canvas, so it publishes the box it covers
(`MURMURE-799`, `CHROME-171`). The list of a channel starts under the banner, so the banner
covers none of its lines (`MURMURE-872`).

Present sets the presenter once it lands (`MURMURE-705`). Over the phone width, a middle dot and
`presenting` follow the name; a phone has no room for them (`MURMURE-852`).

The presented document keeps its context panel. A bubble that no drag rested takes the bottom
corner on the other side of the panel (`MURMURE-851`). It then covers neither the panel nor the
text beside it.

A participant who is no member sees nothing of the document (`MURMURE-706`). The presenter is
offered to invite them as a viewer, and to share the screen meanwhile. An invite hands the key
chain of the document, so the viewer reads its whole history (`SYNC-116`, `SYNC-119`). Taking it
back owes a rotation. Present writes no membership on its own (`MURMURE-710`).

The call carries none of the document. A sender key derives from no document key (`CALL-002`), and
the call opens no data channel (`CALL-010`). The document reaches each follower through its own
sync, under its own key (`MURMURE-709`).

**Code.**

| File | Holds |
|---|---|
| `crates/ambre-murmure/src/logic/call.rs` | the call of a message, its end and who is in it |
| `crates/ambre-murmure/src/logic/delta/authorship.rs` | the check of an end under the key of its writer |
| `crates/ambre-murmure/src/logic/runtime/calls.rs` | the start, the end and the asks of a channel |
| `crates/ambre-sync/src/call_roster.rs` | the ask of the relay and the check of each signed join |
| `crates/ambre-server/src/routes/calls.rs` | the answer of the relay to an ask |
| `crates/ambre-murmure/src/ui/call_controls.rs` | the controls the header offers in each phase, and the refusal it shows |
| `crates/ambre-app/src/shell/call_bar/controls.rs` | the view of the call controls, with their icons |
| `crates/ambre-app/src/call/session.rs` | the microphone, the mute and the hang-up of the page |
| `crates/ambre-murmure/src/ui/call_devices.rs` | the device panel, the fallback, the stored choice and the stored audio-only switch |
| `crates/ambre-app/src/call_devices.rs` | the device list, the change of a device and the stored choice of the page |
| `crates/ambre-murmure/src/ui/call_volumes.rs` | the volume of each slot, the stored volumes, the gain and the level of the meter |
| `crates/ambre-app/src/call_volumes.rs` | the volume of each element, the graph of the gain and the meter of the page |
| `crates/ambre-murmure/src/ui/call_ring.rs` | the steps of a ring, on the page of the member and on the page of the caller |
| `crates/ambre-app/src/call_ring/mod.rs` | the ring of the page: its timer, and the join, the decline or the hang-up a step asks for |
| `crates/ambre-app/src/call_ring/` | the words between the pages of a browser, the tone and its lock, the call a new tab joins, and the line of a missed call |
| `crates/ambre-murmure/src/ui/call_videos/layout.rs`, `crates/ambre-murmure/src/ui/call_videos/placing.rs` | the band, the grid and the tiles of the video region, the screen included, and who speaks |
| `crates/ambre-murmure/src/ui/call_float.rs` | when the bubble and the pill show, the corner of the bubble, its clock, its cover and the choice of its mini video |
| `crates/ambre-app/src/call_stage.rs` | what the page shows of its call: the participants, the video of each, the level of each audio slot, and the mini video of the bubble |
| `crates/ambre-canvas/src/video.rs` | the detached video element of each slot, which the render runtime copies |

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| a start, from the page or the bus | a call starts, and a call message appears once the starter is seated (`MURMURE-599`, `MURMURE-408`) |
| Join call, in the menu of a live call message | the member joins the call (`MURMURE-411`) |
| the last leave | the call message shows the call ended (`MURMURE-591`) |
| the call button in the header | the microphone opens, then a call starts in the shown channel, or the relay seats the member in its call (`MURMURE-599`) |
| mute, during a call | the others hear silence from the member, until a second press (`MURMURE-603`) |
| hang up, during a call | the member leaves the call (`MURMURE-604`) |
| a refused microphone | the header shows why the call did not start (`MURMURE-602`) |
| a chevron beside mute or the camera, in the header or the bubble | the device panel opens, and a second press closes it (`MURMURE-845`) |
| the call devices of Settings | the choice of microphone and of speaker, out of a call too (`MURMURE-846`) |
| a device chosen in the panel | the next call opens it, and a call in progress moves to it (`MURMURE-612`) |
| a chosen device that goes away | the call goes on with the default one, and the header says so (`MURMURE-610`) |
| a volume or the gain set in the panel | the call plays or sends at it, and the next call keeps it (`MURMURE-618`) |
| the audio-only switch of the panel | the camera stops and no camera video arrives, or both come back, and the next call keeps it (`MURMURE-921`, `MURMURE-922`) |
| the camera button, during a call | the camera goes into the call, or leaves it (`MURMURE-622`) |
| the share button, during a call | a screen or a window goes into the call, or leaves it (`MURMURE-632`) |
| a refused or a cancelled capture of the screen | the header shows why no screen is shared (`MURMURE-634`) |
| a share of another member, while the page shares | the share stops, and the header says so (`MURMURE-630`) |
| a refused camera | the call goes on with its audio, and the header shows why (`MURMURE-623`) |
| a video received | the video region shows it in the tile of its member, above the message list (`MURMURE-620`) |
| a call message of another member, in a direct message | the page rings, with an accept and a decline (`MURMURE-641`) |
| accept, on the ring alert | the member joins the call, in a new tab from a document (`MURMURE-642`, `MURMURE-1009`) |
| decline, on the ring alert | the end of the member goes into the call message, and the caller hangs up (`MURMURE-642`) |
| the fill button, during a call | the call takes the whole channel region above the composer, or its band again (`MURMURE-657`) |
| the participants button, during a call | the list of every participant opens, with a pin button for each (`MURMURE-668`) |
| a press on an arrow of the grid, or a page button of the header | the grid shows the next or the previous page, and the page asks the SFU for its videos (`MURMURE-654`, `MURMURE-667`) |
| the pointer over the tile of another participant | the tile shows its pin button (`MURMURE-865`) |
| a press on the pin button of a tile, or of the list | the participant is pinned large on every page, or unpinned (`MURMURE-668`) |
| another channel or another application, during a call | the call bubble on a desktop, the call pill on a phone (`MURMURE-696`, `MURMURE-697`) |
| the way back of the bubble, or a press on the pill | the channel of the call opens in Murmure (`MURMURE-700`) |
| a drag of the bubble | the bubble follows, and rests in the nearest corner (`MURMURE-703`) |
| Present, during a call | each participant who is a member follows the document of the presenter (`MURMURE-705`) |

| Event | Behaviour |
|---|---|
| the tick of a channel the view shows | each live call of the held segments is asked for, once per interval (`MURMURE-595`) |
| the ring timeout | the ring stops, and the caller hangs up (`MURMURE-643`, `MURMURE-644`) |
| a ring that ended with no answer | one line names the caller, with the way to write back (`MURMURE-1012`) |
| a call joined or started | the video region shows a tile for each participant, and the member's own tile (`MURMURE-651`) |
| a participant who speaks | its tile is outlined (`MURMURE-653`) |
| the camera of the member goes into the call, or out of it | the member's own tile draws the camera mirrored, or its initials (`MURMURE-656`) |
| the first picture of a received screen | the call widens into the scene, the screen across it and the faces in a strip (`MURMURE-692`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A pin button on the hovered tile pins | a press anywhere on the tile pins | the owner ruled on 2026-12-10 for the button. Zoom, Google Meet and Microsoft Teams pin from a control the hover shows, and a stray press then pins nothing (`research/ambre-chord-study.md section 6`, `MURMURE-865`) |
| A call message in the channel | a call outside any channel | the members would share a link by hand, and anyone holding it could join |
| A call message in the channel | a voice room that stays open in the channel | a room shows presence at every instant, and it holds a connection to the SFU for each member who waits in it |
| Calls are a feature of Murmure | a separate application for calls | a call has no document of its own, and it starts only from a channel. Its admission is the membership of that channel |
| One live call per channel, held by a key of the relay | two racing starts make two calls | two members who press at one instant would each wait alone in a call of their own |
| Who is in the call comes from the relay | each participant writes its join and leave into the message | every join would be a write into a message of another author, and the history of the channel would hold who was in each call |
| The end is written by the last leave | the relay keeps that a call ended | the relay would hold the call history of the channel past the time to live (`ZK-022`) |
| The microphone opens before the start or the join | a call that starts, then asks for the microphone | a refusal would leave a call message and a seat that no sound reaches, a silent call |
| Mute silences the track | mute stops the sender of the track | the SFU would read a mute apart from a silence (`ZK-025`) |
| The device choice stays in the storage of the browser | the settings document of the user | the document reaches every device of the user, where an identifier names no device, and the relay would store a list that nearly names each machine |
| The volumes stay in the storage of the browser | the settings document of the user | a volume suits one listener on one device and its speaker, and the relay would store whom each member turns down |
| The canvas draws the videos | a video element over the canvas | the page would hold an element over the canvas, which no overlay of the canvas could cover (`CALL-015`) |
| The video region sits at the top of the channel region, above the list | the region between the list and the composer | the faces would sit far from the pill of the header that holds their controls. The list lays out under the region and keeps its latest messages beside the composer: one translation moves its paint and its hit test |
| The own tile draws the camera mirrored | the camera as the others receive it | a face that moves left on the screen when its owner moves right reads as wrong, and every call client mirrors its preview |
| The fill button widens the call inside the channel region | the full screen of the browser | the composer and the header would leave the screen, and the browser asks a gesture and shows its own notice each time |
| Only the member's own tile marks a mute | each tile marks the mute of its member | a mute would travel on the wire, and the SFU would read a mute apart from a silence (`ZK-025`) |
| The page reads who speaks from the audio level of each received slot | who speaks from the slots of the SFU | a slot changes its sender only when a fourth member speaks, so the slots tell who spoke last, never who speaks now |
| A page size per layout | pages of nine in every layout | nine tiles in a band of about 200 pixels draw faces of 50 pixels, and a filled desktop leaves a column empty |
| A page size per layout | a tile for each participant, past the page | the SFU forwards nine videos, and fifty tiles in one region leave no face readable |
| A page size per layout | a last tile that counts the others and opens their list | a member past the page would reach no tile and no video, only a name in a list |
| The count of the tiles sets the columns of the fill grid | the count of columns that gives the largest picture of a camera | the grid changes shape with the height of the window, so five tiles read two by three on one desktop and three and two on another; the mockup keeps one shape per count |
| The own tile is the last cell of the fill grid | the own tile apart from the fill grid, smaller | it keeps a column for one small tile, so a grid of nine loses a column |
| Three layouts the call picks | a gallery and speaker menu | the member chooses a layout the content already tells: a screen wants the room, and a pin names its subject |
| A screen widens the call | the screen waits in the band for the fill button | text in a band cannot be read, and each member would press the button at each share |
| A bubble away from the channel | the call ends when the member leaves its channel | a member who opens the document under discussion would drop out of the discussion |
| A bubble away from the channel | a bar of call controls across the bottom of every page | it costs a row of height on every page of the suite, and the controls already sit in the channel header |
| Present opens the document | a screen share of the document | the others read pixels, at the bitrate of a screen, of a document each member could open sharp, with tools of their own |
| Present for members alone | a projection of the document to a participant who is no member | the projection must draw a view with no key of the document, which no spec designs yet: a story of its own |
| The sidebar shows a count | the names of the participants in the sidebar | the sidebar is narrow, and a list of names under each channel pushes the channels out of view |
| The grid keeps the order of admission | the participants with a video first | each choice brings videos, so the tiles would move under each turn, and a page would not know its senders |
| The page asks for the tiles it shows | the page lets the SFU pick the speakers | a member on the page who does not speak would show its initials, and a speaker off the page would cost a video that no tile draws |
| The pinned tile takes a place of the page | a pinned tile beside a full page | the choice would name one sender past the count the SFU forwards |
| A phone asks for the phone count of videos | a phone receives the desktop count | the desktop count may grow past what a phone lays out, and the fill would then send videos no tile of the phone draws, over the downlink of a phone |
| The call button starts a call with the camera off | a second button that starts a video call | the header would offer two buttons for one call, and a press of the camera button reaches the same call |
| A received screen takes the scene | the screen in a tile of the row of the cameras | the tile of a camera is about 160 pixels tall, where the text of a screen cannot be read |
| A share stops when another member shares | a share that goes on unseen | the member would show a screen that no other member sees |
| A reader asks while the view shows the channel | the relay pushes the roster to every member of the channel | the relay would send who is in a call to sessions that show nothing of it |
| The ring rides the sealed summary of the call message | a ring frame the relay forwards to the members of the direct message | the relay would learn whom a call rings and who declines it, beyond the call it already holds |
| A decline writes the end of the member | a decline that writes nothing | the caller would wait the whole timeout for a member who already said no |
| A call of a direct message rings | every call of a channel rings | each member of a large channel would ring for each call |
| Accept opens a new tab from a document | the call joins in the page of the document | the document would show no participant and no control of the call |
| The alert takes no focus | the alert takes the focus | a member who types would accept or decline with the next key |
| The tone is synthesized by the page | a sound file | the page would ship and fetch a file for one tone |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A removed member stays in the list until it leaves.** The reader keeps the membership log it
  read, and reads it again only when a join names a member that log does not hold.
* **A page with every tab closed rings nothing.** A ring then needs a push, which lands with the
  `A call rings with every tab closed` Story (`ambre-roadmap.md` V1).
* **A device that connects during an answered ring still rings.** The relay tells an accept to the
  connections open at that instant, and keeps nothing of it. The device rings until the timeout.
* **A dialog that holds the page hides the alert.** The tone still sounds.
* **A second call during a ring shows nothing.** Its call message stays in its direct message.
* **A long-hidden tab may ring late or stop late.** A browser may slow the timers of a hidden
  tab, which delays the timeout.
* **No key turns the page of the call.** Page Up and Page Down scroll the message list, a key of
  the region (`MURMURE-541`). The arrows and the header buttons turn it.
* **The label on the screen is not chosen.** The term is `call` in the corpus; the word the
  interface shows belongs to `ambre-spec-locale.md`.

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| How the audio and video of a call are encrypted, signalled and carried | `1-Foundations/ambre-spec-call-media.md` |
| What the relay and the SFU learn of a call | `1-Foundations/ambre-spec-zero-knowledge.md` |
