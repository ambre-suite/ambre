# AMBRE -- FEATURE: PRESENTATION

**Type:** Vertical (feature)

> A user orders a few frames into a deck and presents them. The board walks the audience from one
> frame to the next, animating what two neighbouring slides share.

A presentation is not a second application. A slide is a frame, and the deck is an order over
frames. What the group agrees on is shared; where each viewer is looking is not.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. Two halves are cited and never restated:
the frame as an element (`features/ambre-spec-toile-frames.md`), and the ephemeral transport that
carries a presenter's position (`features/ambre-spec-toile-presence.md section 3`).

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-FEAT-001` | `INV` | The slide order and the speaker notes MUST be document data: shared by the CRDT, and undoable. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_slide_order_produces_delta_and_is_undoable`; `ambre_toile::logic::convergence_tests::edit_notes_produces_delta_and_is_undoable` | none | verified |
| `TOILE-FEAT-075` | `INV` | Playback -- the active slide, the mode, the broadcast role and the follow role -- MUST stay local to one viewer, never synced. | this spec section 3 | `ambre_toile::logic::convergence_tests::present_mode_toggle_is_local`; `ambre_toile::logic::convergence_tests::playback_is_not_synced`; `ambre_toile::logic::convergence_tests::follow_state_is_not_synced`; `ambre_toile::logic::convergence_tests::present_broadcast_toggle_is_local` | none | verified |
| `TOILE-FEAT-002` | `INV` | The deck MUST hold a frame at most once. | this spec section 3 | `ambre_toile::logic::convergence_tests::slide_order_dedups_repeated_frames` | none | verified |
| `TOILE-FEAT-076` | `INV` | The active index MUST name a slide of the deck, whatever asked for it. | this spec section 3 | `ambre_toile::logic::convergence_tests::playback_bounds`; `ambre_toile::logic::convergence_tests::adopted_slide_is_clamped_to_deck` | none | verified |
| `TOILE-FEAT-008` | `CONC` | Concurrent speaker-notes edits MUST converge character by character, with no sentence lost. | this spec section 3 | `ambre_toile::logic::convergence_tests::concurrent_notes_edits_converge` | none | verified |
| `TOILE-FEAT-027` | `INV` | The deck MUST hold only slides whose frame still exists. | this spec section 3 | `ambre_toile::logic::convergence_tests::deleting_a_frame_drops_its_slide`; `ambre_toile::logic::convergence_tests::deleting_an_element_seeds_no_deck` | none | verified |
| `TOILE-UI-342` | `OBS` | The context panel of a board with nothing selected MUST list the slides in playback order, each with its thumbnail. | this spec section 4 | `ambre_toile::ui::deck::tests::the_section_lists_what_the_show_plays`; `ambre_toile::tests::chrome_ui::the_slides_section_lists_the_show_and_moves_a_slide` -- the rows in the show's order; `ambre_toile::ui::view::driver::view_tests::the_slides_are_pictured_once_the_board_settles`; `ambre_toile::tests::chrome_ui::a_slide_row_shows_the_picture_of_its_frame` -- wasm tier, the thumbnail asked once the board settles and drawn in its row | none | verified |
| `TOILE-UI-368` | `OBS` | The deck panel MUST name a frame the user has not titled by its rank. | this spec section 4 | `ambre_toile::ui::deck::tests::an_unnamed_frame_reads_by_rank`; `ambre_toile::ui::deck::tests::a_named_frame_reads_by_name` | none | verified |
| `TOILE-FEAT-098` | `OBS` | A deck that changed under this viewer -- by a peer, a history step or a deleted frame -- MUST reach the open panel. | this spec section 3 | `ambre_toile::logic::convergence_tests::every_path_that_moves_the_deck_says_so` -- `DeckChanged` on a local reorder, a peer's delta, an undo and a deleted frame; `ambre_toile::ui::view::driver::view_tests::a_changed_deck_is_read_again_while_the_panel_is_open` -- the view asks for the deck again while the panel is open, and not while it is closed; `ambre_toile::ui::view::driver::view_tests::a_changed_board_reads_the_frames_a_surface_lists` -- a write of the board reads the frames again for the open panel, whatever is selected | none | verified |
| `TOILE-UI-086` | `OBS` | The control bar MUST show the active slide's rank and the deck's length, and the presenter view MUST show that slide's notes. | this spec section 4 | `ambre_toile::tests::chrome_ui::presenter_panel_counter_is_one_based`; `ambre_toile::tests::chrome_effects::the_presenter_view_shows_the_slide_the_next_and_the_notes` -- wasm tier, the bar's rank over the length, and the notes in the presenter view | none | verified |
| `TOILE-UI-089` | `OBS` | The header of a co-editor outside the show MUST name a broadcasting peer, with a Follow button, exactly while the presenter signal names that peer. | this spec section 4; `TOILE-UI-315` | `ambre_toile::tests::chrome_effects::the_header_offers_to_follow_a_live_presenter` -- wasm tier, the name, Follow, and the chip gone in the show and with the broadcast | none | verified |
| `TOILE-UI-315` | `OBS` | The presenter signal MUST name a peer only while that peer is broadcasting a slide. | this spec section 4 | `ambre_toile::logic::convergence_tests::stopping_a_broadcast_sends_a_sample_naming_no_slide` -- the sample a presenter sends when it stops, and the silence of a viewer that was not broadcasting; `ambre_toile::tests::chrome_ui::the_presenter_is_named_only_while_it_broadcasts` -- the relay names the peer on a sample carrying a slide, and nobody once its sample carries none or it leaves the live set | none | verified |
| `TOILE-UI-316` | `OBS` | The notes area MUST show a peer's edit to the note on screen. | this spec section 4 | `ambre_toile::logic::convergence_tests::a_peers_note_edit_reaches_the_slide_on_screen` -- the event a remote splice raises, and the silence of a remote change that leaves the note alone; `ambre_toile::tests::chrome_effects::a_peer_note_write_keeps_the_caret` -- the area shows the write, the caret shifted past the peer's prefix; `ambre_toile::ui::presenter::tests::a_caret_keeps_its_place_under_a_peer_write` -- the caret shifts past a peer's prefix, holds under a suffix, and counts UTF-16 units | none | verified |
| `TOILE-UI-083` | `OBS` | Presentation mode MUST hide every editing surface. | this spec section 4 | `ambre_toile::ui::render::tests::overlay_paints_no_editing_surface_while_presenting` -- a selection and a find hit that draw nothing while the mode holds; `ambre_toile::ui::view::driver::view_tests::a_presentation_takes_no_edit` -- a click, a delete, an undo chord and a double click send nothing; `ambre_toile::ui::view::driver::view_tests::a_presentation_closes_the_open_editor` -- the open editor closes and keeps its text; `ambre_toile::tests::chrome_ui::the_editing_chrome_leaves_while_the_board_presents` -- the editing chrome leaves the DOM and comes back | none | verified |
| `TOILE-UI-085` | `OBS` | An element the next slide drops MUST fade out over the whole transition. | this spec section 4 | `ambre_toile::ui::present::tests::the_covering_cull_holds_both_ends_of_the_glide` -- the cull a transition asks for covers the camera it starts on and the one it lands on, so neither slide's elements leave the visible set while the fade runs | none | verified |
| `TOILE-FEAT-113` | `OBS` | A deck whose configuration asks for autoplay MUST move to the next slide on its own. | this spec section 3; section 6 | not built | unbuilt -- lands with the `Autoplay and loop in a presentation` Story (`ambre-roadmap.md` E6) | unimplemented |
| `TOILE-FEAT-114` | `OBS` | A deck whose configuration asks for a loop MUST move from the last slide back to the first. | this spec section 3; section 6 | not built | unbuilt -- lands with the `Autoplay and loop in a presentation` Story (`ambre-roadmap.md` E6) | unimplemented |
| `TOILE-UI-436` | `OBS` | The Ambre menu of the board MUST offer Start presentation right after Print, with the chord `F5`. | this spec section 4, where the start sits; `ambre-spec-shell.md` section 2, the Ambre menu | `ambre_toile::ui::commands::tests::start_presentation_lives_in_the_ambre_menu_under_f5` -- the home and the chord the table declares; `ambre_app::shell::app_root::root::tests::the_board_menu_starts_the_presentation_after_print` -- wasm tier, the entry follows Print and comes before Version history, with its icon and `F5` | none | verified |
| `TOILE-UI-438` | `OBS` | The status bar MUST NOT offer the start of the presentation. | this spec section 4; `ambre-spec-shell.md` section 2 | `ambre_toile::tests::chrome_ui::the_status_bar_offers_no_start_of_the_presentation` -- wasm tier, the band names no such command and shows no such words; `ambre_toile::ui::commands::tests::start_presentation_lives_in_the_ambre_menu_under_f5` -- the table homes it in no status bar | none | verified |
| `TOILE-UI-494` | `OBS` | The menu of Present MUST offer the start from the selected frame, the presenter view, the slide order and the Live switch. | this spec section 4 | `ambre_toile::tests::chrome_effects::present_in_the_header_starts_the_show` -- wasm tier, the three starts, the order and the switch checked by default; `ambre_toile::tests::chrome_ui::the_live_switch_of_the_menu_reaches_the_board_and_back` -- wasm tier, the choice as a command that edits nothing, and the answer the switch draws; `ambre_toile::logic::convergence_tests::a_show_set_private_before_it_starts_with_no_broadcast` -- a private start sends no sample, and the next show is live again | none | verified |
| `TOILE-UI-582` | `OBS` | On a phone, the header of a board MUST draw Present as its glyph alone, with no menu. | this spec section 4; `CHROME-713` | `ambre_app::shell::app_root::root::tests::a_phone_header_draws_present_as_a_glyph` -- wasm tier, a frame of 360 px: the box of the glyph, the width the name keeps a press, and the menu a frame of 1280 px keeps | none | verified |
| `TOILE-UI-583` | `OBS` | The command palette MUST offer the Live switch of the next show, whose row says the choice it holds. | this spec section 4; `TOILE-UI-494` | `ambre_app::shell::toile_entries::present_live_of_the_palette_sets_the_next_show` -- wasm tier, on a whole page: a show that starts live, the row pressed, the row that says off, and a show that starts private | none | verified |
| `TOILE-UI-587` | `OBS` | The menu of Present MUST leave the slide order out for a user who cannot write. | this spec section 4; `TOILE-UI-494`; `CHROME-701` | `ambre_toile::tests::chrome_off::a_reader_is_offered_no_slide_order` -- wasm tier: the menu opened by a writer, then by a reader, who keeps the ways to start | none | verified |
| `TOILE-UI-470` | `OBS` | The show MUST draw the active frame alone, fitted and letterboxed in a neutral colour. | this spec section 4 | `ambre_toile::ui::stage::tests::the_slide_paints_inside_its_frame_and_the_rest_is_letterbox`; `ambre_toile::ui::stage::tests::the_window_follows_the_frame_on_screen`; `ambre_toile::ui::view::driver::view_tests::the_show_paints_the_slide_clipped_to_its_frame` -- the frame fitted edge to edge, the letterbox first, the clip on the frame | none | verified |
| `TOILE-UI-471` | `OBS` | The show at rest MUST draw no chrome, no pointer and no speaker note. | this spec section 4 | `ambre_toile::tests::chrome_effects::the_bar_hides_at_rest_and_wakes_in_the_lower_third` -- wasm tier, the bar and the pointer hidden at rest; `ambre_toile::tests::chrome_effects::the_notes_hide_behind_their_toggle` -- the notes only on the presenter's ask | none | verified |
| `TOILE-UI-472` | `OBS` | A pointer move in the lower third MUST show the control bar, which MUST hide 2 s after the pointer stops off it. | this spec section 4 | `ambre_toile::ui::presenter::tests::a_move_in_the_lower_third_shows_the_bar`; `ambre_toile::tests::chrome_effects::the_bar_hides_at_rest_and_wakes_in_the_lower_third` -- wasm tier, the 2 s linger and a move near the top | none | verified |
| `TOILE-UI-473` | `OBS` | The control bar MUST offer previous, the counter, next, the grid, the laser, the presenter view, the Live switch and the end. | this spec section 4 | `ambre_toile::tests::chrome_ui::the_bar_offers_its_controls_in_order` -- wasm tier, the eight controls in their order on the mounted bar | none | verified |
| `TOILE-UI-474` | `OBS` | Under reduced motion a slide change MUST land on the next slide at once, with no glide and no fade. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::reduced_motion_cuts_to_the_next_slide` -- the key asks for the next slide, then the same slide change glides under full motion and lands at once under reduced motion | none | verified |
| `TOILE-UI-485` | `OBS` | A follower MUST see the presenter's laser over the slide. | this spec section 4; `features/ambre-spec-toile-presence.md` | `ambre_toile::ui::view::driver::view_tests::a_follower_sees_the_presenters_laser_over_the_slide` -- the trail and the dot on the show | none | verified |
| `TOILE-UI-486` | `OBS` | A follower who moves by hand MUST be offered to follow the presenter again. | this spec section 4 | `ambre_toile::tests::chrome_effects::a_follower_who_moved_is_offered_to_follow_again` -- wasm tier, the offer shows once the follow ends, runs Follow, and leaves a live presenter alone | none | verified |
| `TOILE-UI-487` | `OBS` | The presenter view MUST open in a window of its own, naming the current slide and the next one, with the notes, the elapsed time, the clock and the slide strip. | this spec section 4 | `ambre_toile::tests::chrome_effects::the_presenter_view_shows_the_slide_the_next_and_the_notes`; `ambre_toile::tests::chrome_effects::the_presenter_view_fills_a_window_on_the_same_show`; `ambre_toile::ui::presenter::tests::the_elapsed_time_pauses_and_resets`; `ambre_toile::ui::view::driver::view_tests::the_presenter_view_answers_s_and_its_start`; `ambre_toile::ui::commands::tests::the_start_with_the_presenter_view_answers_alt_f5`; `ambre_toile::logic::convergence_tests::the_deck_read_back_names_what_the_show_plays` -- wasm and host tiers: the window, its content, the clock, `S`, `Alt+F5` and the strip's list | none | verified |
| `TOILE-UI-495` | `OBS` | The presenter view MUST draw the current slide and the next one as the show paints them. | this spec section 4 | `ambre_toile::logic::state::presentation::pdf_tests::a_slide_picture_is_its_frame_at_the_edge_of_its_size`; `ambre_toile::logic::interop::png_export::tests::a_smaller_bound_draws_a_smaller_picture`; `ambre_toile::ui::deck::tests::the_pictures_follow_the_theme_of_the_page`; `ambre_toile::ui::view::driver::view_tests::a_switch_of_the_theme_pictures_the_slides_in_it` -- the frame's own page at the edge of its size; `ambre_logic::dispatch_tests::the_pictures_of_the_slides_rasterize_on_the_converter_thread` -- one job a frame on the converter thread, answered as its picture; `ambre_toile::ui::view::driver::view_tests::the_show_pictures_its_current_and_next_slide`; `ambre_toile::ui::deck::tests::the_stage_holds_the_current_slide_and_the_next`; `ambre_toile::ui::deck::tests::the_picture_clock_waits_for_the_board_to_settle`; `ambre_toile::ui::deck::tests::the_pictures_follow_the_show`; `ambre_toile::tests::chrome_effects::the_presenter_view_draws_the_pictures_of_its_slides` -- wasm tier, both cards and the strip draw the pictures they hold | none | verified |
| `TOILE-UI-499` | `OBS` | A board change MUST ask again for the pictures of the slides it changed, and no other. | this spec section 4 | not built | unbuilt -- lands with the `Engine and render optimization` Story (`ambre-roadmap.md` POST-V1). Each change of the board draws every thumbnail of the deck again, once the board settles | unimplemented |
| `TOILE-UI-496` | `OBS` | On a phone held upright, the show MUST give way to the presenter's remote: the notes, the next slide, the timer and two large steps. | this spec section 4 | `ambre_toile::tests::chrome_effects::the_show_holds_the_presenters_remote_for_a_phone` -- wasm tier, the remote holds the notes and two steps during the show alone. The media query that shows it on an upright phone is held by hand | none | verified |
| `TOILE-UI-497` | `OBS` | On a touch screen the show MUST name its two gestures until the first touch. | this spec section 4 | `ambre_toile::tests::chrome_effects::the_bar_hides_at_rest_and_wakes_in_the_lower_third` -- wasm tier, the hint shows on entering the show and the first touch dismisses it | none | verified |
| `TOILE-UI-491` | `OBS` | The context panel of a selected frame MUST show its speaker notes, and an edit there MUST splice them. | this spec section 4 | `ambre_toile::ui::panel::tests::a_lone_frame_shows_its_notes_first`; `ambre_toile::ui::view::driver::view_tests::a_lone_selection_watches_its_notes`; `ambre_toile::logic::convergence_tests::a_watched_frame_answers_its_notes_and_a_peers_write` -- the notes asked on the selection, answered for a frame alone, and told again on a peer's write; `ambre_toile::tests::chrome_ui::the_notes_of_a_selected_frame_show_and_splice` -- wasm tier, the notes shown and the one splice an input sends | none | verified |
| `TOILE-UI-492` | `OBS` | A frame of the deck MUST carry its slide number on the board. | this spec section 4 | `ambre_toile::logic::state::presentation::frame_tests::each_frame_of_the_show_carries_its_slide_number` -- the number in reading order, then in the written order, and none off the deck; `ambre_toile::ui::render::tests::a_frame_of_the_show_paints_its_slide_number_before_its_title` -- the accent disc, and the title moved right of it | none | verified |
| `TOILE-UI-489` | `OBS` | The notes of the presenter view MUST show at the size their two buttons set. | this spec section 4 | `ambre_toile::ui::presenter::tests::the_notes_size_steps_inside_its_bounds`; `ambre_toile::tests::chrome_effects::the_presenter_view_shows_the_slide_the_next_and_the_notes` -- the step inside its bounds, and the size the notes take | none | verified |
| `TOILE-UI-601` | `OBS` | On a phone each button of the control bar of the show MUST lie inside the window. | this spec section 4; `TOILE-UI-483` | `ambre_app::shell::toile_edges::on_a_phone_the_bar_of_the_show_lies_in_the_window` -- wasm tier, a page 360 px wide | none | verified |
| `TOILE-UI-607` | `OBS` | The title of a frame, or the number that stands for it, MUST hold a contrast of 4.5:1 in the deck, in both themes. | this spec section 4; `TOILE-UI-601` | `ambre_app::shell::toile_edges::the_title_of_a_frame_reads_in_the_deck` -- wasm tier, under the stylesheet | none | verified |
| `TOILE-FEAT-124` | `CONC` | Two peers that add a slide after the same one at once MUST both keep their slide, in one order on every peer. | this spec section 3; `TOILE-029` | `ambre_toile::logic::state::slides::tests::two_peers_adding_a_slide_at_once_keep_both` | none | verified |

### 1.2 Order the deck

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-FEAT-077` | `POST` | Writing the deck MUST leave the order the caller named, each frame at its first place, as one undo item. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_slide_order_produces_delta_and_is_undoable` -- the order and the undo item; `ambre_toile::logic::convergence_tests::slide_order_dedups_repeated_frames` -- each frame at its first place | none | verified |
| `TOILE-FEAT-078` | `POST` | Writing the order already held MUST produce neither a commit nor a delta. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_slide_order_unchanged_writes_nothing` | none | verified |
| `TOILE-FEAT-079` | `POST` | Writing a shorter deck MUST clamp this viewer's active index to the new length. | this spec section 3 | `ambre_toile::logic::convergence_tests::shorter_deck_clamps_the_active_slide` | none | verified |
| `TOILE-FEAT-125` | `POST` | In a written order, a duplicate MUST play right after its original, and pasted slides MUST play last. A board with no written order MUST get none. | this spec section 3 | `ambre_toile::logic::state::slides::tests::a_copied_slide_enters_the_written_order`; `ambre_toile::logic::state::slides::tests::a_copied_slide_writes_no_order_of_its_own` | none | verified |
| `TOILE-FEAT-080` | `FRAME` | Writing the deck MUST NOT touch an element, a membership or a note. | this spec section 3 | structural -- `set_slide_order` clears and re-pushes the order list alone, and reaches no element map, no children list and no notes container | none | verified |
| `TOILE-FEAT-026` | `POST` | A user MUST be able to add a frame to the deck, reorder it and remove it. | this spec section 4 | `ambre_toile::ui::deck::tests::adding_appends_and_a_frame_already_on_the_deck_writes_nothing`; `ambre_toile::ui::deck::tests::removing_drops_that_rank_alone`; `ambre_toile::ui::deck::tests::shifting_swaps_with_the_neighbour`; `ambre_toile::ui::deck::tests::shifting_past_either_end_writes_nothing`; `ambre_toile::tests::chrome_ui::deck_panel_edits_fire_intents` | none | verified |
| `TOILE-UI-343` | `FRAME` | The deck panel MUST NOT hold an order of its own: every edit it shows MUST be one the board answered with. | this spec section 4 | structural -- the panel renders the `DeckView` signal alone and emits a `DeckIntent`, the view turns each intent into one `SetSlideOrder` over the order it last read back, and it writes the signal only from a `DeckData` event | none | verified |
| `TOILE-UI-490` | `POST` | A drag of a slide row, or `Alt+Up` and `Alt+Down`, MUST move that slide as one undo item. | this spec section 4 | `ambre_toile::ui::deck::tests::a_drag_moves_one_slide_to_its_new_rank`; `ambre_toile::ui::deck::tests::alt_and_an_arrow_step_a_slide_row` -- the one order each gesture writes, and one order is one undo item (`TOILE-FEAT-077`); `ambre_toile::tests::chrome_ui::the_slides_section_lists_the_show_and_moves_a_slide` -- wasm tier, `Alt+Down` and a drag each leave as one intent | none | verified |
| `TOILE-FEAT-120` | `POST` | The first slide added to a board with no frame MUST be a 16:9 frame centred on the view. | this spec section 3 | `ambre_toile::logic::state::slides::tests::the_first_slide_is_centred_on_the_view` | none | verified |
| `TOILE-FEAT-121` | `POST` | An added slide MUST take the width of the current slide, and its height or that of the shape the user picks. | this spec section 3 | `ambre_toile::message::slide::tests::a_shape_keeps_the_width_of_the_current_slide`; `ambre_toile::logic::state::slides::tests::a_slide_copies_the_current_one_and_covers_nothing` | none | verified |
| `TOILE-FEAT-122` | `POST` | An added slide MUST lie to the right of the current one, its top aligned, in the first room where it covers nothing. | this spec section 3 | `ambre_toile::message::slide::tests::a_slide_stops_in_the_first_room_that_holds_it`; `ambre_toile::logic::state::slides::tests::a_slide_copies_the_current_one_and_covers_nothing` | none | verified |
| `TOILE-FEAT-123` | `POST` | An added slide MUST play right after the current one, and one undo MUST take back the slide and its place in the order. | this spec section 3 | `ambre_toile::logic::state::slides::tests::a_slide_plays_right_after_the_current_one` -- with a written order and with none | none | verified |
| `TOILE-FEAT-127` | `POST` | A drawn frame MUST play last in a written order. On a board with no written order, it MUST write none. | this spec section 3, ruled by the owner on 2026-12-26; `TOILE-375` | `ambre_toile::logic::state::slides::tests::a_drawn_frame_joins_the_end_of_a_written_order` -- a frame drawn above the others still plays last, and one undo takes it out | none | verified |
| `TOILE-UI-551` | `POST` | New slide, from Insert, the command palette or `Ctrl+M`, MUST add a slide after the current one, select it, and centre the view on it at the zoom it has. | this spec section 4, ruled by the owner on 2026-12-26; `TOILE-FEAT-123`; `CHROME-173` | `ambre_toile::ui::view::driver::view_tests::slides::new_slide_follows_the_selected_one`; `ambre_toile::tests::chrome_keys::ctrl_and_m_add_a_slide_and_the_command_key_does_not` -- wasm tier, the key event to the entry; `ambre_belt::toile::tests::slides::a_frame_is_drawn_and_a_slide_is_added_from_the_keys` -- browser tier, `Ctrl+M` and the entry of Insert | none | verified |
| `TOILE-UI-552` | `POST` | The Slides section MUST offer a new slide of the current size, and by its arrow one at 16:9, 4:3 or A4. | this spec section 4, ruled by the owner on 2026-12-26; `TOILE-FEAT-121` | `ambre_toile::tests::chrome_ui::the_slides_section_adds_a_slide_of_each_shape` -- wasm tier, one press per shape; `ambre_belt::toile::tests::slides::a_frame_is_drawn_and_a_slide_is_added_from_the_keys` -- browser tier, 4:3 from the arrow | none | verified |
| `TOILE-UI-553` | `FAIL` | New slide MUST add nothing during a show. | this spec section 4; `TOILE-UI-083` | `ambre_toile::ui::view::driver::view_tests::slides::a_show_adds_no_slide` | none | verified |

### 1.3 Move to a slide

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-FEAT-081` | `POST` | Moving to a slide MUST emit one event carrying the new index, both slides' snapshots, the camera target, the deck length, and the target frame with its notes. | this spec section 3 | type-level -- `SlideChange` carries exactly those seven fields, and `slide_change` fills every one of them on each move; `ambre_toile::logic::convergence_tests::slide_change_carries_snapshots_and_fit_rect` -- a step reads back the new index, both frame snapshots and the target frame's box; `ambre_toile::logic::convergence_tests::slide_change_carries_count_frame_and_notes` -- the deck length, the target frame and its notes, and empty notes on a slide with none | none | verified |
| `TOILE-FEAT-082` | `POST` | Moving to a slide by hand MUST clear any follow, so the viewer takes control. | this spec section 3 | `ambre_toile::logic::convergence_tests::manual_nav_breaks_follow` | none | verified |
| `TOILE-FEAT-083` | `FRAME` | Moving to a slide MUST NOT write to the document. | this spec section 3 | `ambre_toile::logic::convergence_tests::playback_is_not_synced` | none | verified |
| `TOILE-FEAT-110` | `POST` | A slide's snapshot MUST hold the frame's declared members with their box, rotation, opacity and fill. | this spec section 3 | `ambre_toile::logic::convergence_tests::frame_snapshot_captures_declared_children_props` -- the members in declared order, and one member's box, rotation, opacity and fill read back | none | verified |

### 1.4 Follow a presenter

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-FEAT-003` | `POST` | A follower MUST adopt the presenter's broadcast slide. | this spec section 3 | `ambre_toile::logic::convergence_tests::follower_adopts_presenter_slide`; `ambre_toile::logic::convergence_tests::adopted_slide_is_clamped_to_deck` | none | verified |
| `TOILE-FEAT-084` | `POST` | Starting to follow MUST snap this viewer to the presenter's last known slide, without waiting for the next broadcast. | this spec section 3 | `ambre_toile::logic::convergence_tests::follow_snaps_to_last_known_slide` | none | verified |
| `TOILE-FEAT-085` | `FRAME` | A broadcast from a peer this viewer does not follow MUST change nothing. | this spec section 3 | `ambre_toile::logic::convergence_tests::non_follower_ignores_broadcast`; `ambre_toile::logic::convergence_tests::following_other_peer_ignores_broadcast` | none | verified |
| `TOILE-UI-484` | `POST` | Follow in the header MUST enter the show on the presenter's slide, following that presenter. | this spec section 4 | `ambre_toile::logic::convergence_tests::follow_from_outside_the_show_enters_it_on_the_presenters_slide` -- the mode, the slide, and no broadcast of the follower's own | none | verified |
| `TOILE-UI-488` | `POST` | The window that opened the presenter view MUST follow the presenter view's slide. | this spec section 4 | `ambre_toile::tests::chrome_effects::the_presenter_view_fills_a_window_on_the_same_show` -- wasm tier, the window mounts on this page's signals, so a slide change shows in both, and its content leaves with the show | none | verified |
| `TOILE-UI-498` | `POST` | A refused presenter view MUST leave the show running and say so. Closing the view MUST keep the show, and ending the show MUST close the view. | this spec section 4 | `ambre_toile::tests::chrome_effects::a_blocked_presenter_view_keeps_the_show_and_says_so`; `ambre_toile::tests::chrome_effects::the_presenter_view_fills_a_window_on_the_same_show` -- wasm tier, a refusal keeps the show and runs the notice, a closed view keeps the show, and the end of the show closes the view | none | verified |

### 1.5 Broadcast this viewer's position

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-FEAT-086` | `POST` | While this viewer broadcasts, each slide change MUST attach a presence sample carrying the active index. | this spec section 3 | `ambre_toile::logic::convergence_tests::broadcast_sample_carries_active_slide` | none | verified |
| `TOILE-FEAT-087` | `FRAME` | While this viewer does not broadcast, a slide change MUST attach no sample. | this spec section 3 | `ambre_toile::logic::convergence_tests::no_broadcast_sample_when_not_broadcasting` | none | verified |
| `TOILE-FEAT-119` | `POST` | Entering the show MUST start the broadcast unless the Present menu set the show private, and the Live switch MUST stop and resume it. | this spec section 3 | `ambre_toile::logic::convergence_tests::entering_the_show_starts_the_broadcast` -- the role, its event and the first sample on entry, then the switch off and on; `ambre_app::shell::toile_files::the_live_switch_of_the_bar_stops_and_resumes_the_broadcast` -- wasm tier, on a whole page, two presses of the switch | none | verified |

### 1.6 Write a speaker note

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-088` | `POST` | A note edit MUST reach the document as the one smallest splice that explains it. | this spec section 4 | `ambre_toile::ui::presenter::tests::delta_none_on_no_change`; `ambre_toile::ui::presenter::tests::delta_pure_append`; `ambre_toile::ui::presenter::tests::delta_pure_prefix_insert`; `ambre_toile::ui::presenter::tests::delta_pure_delete`; `ambre_toile::ui::presenter::tests::delta_mid_string_replace`; `ambre_toile::ui::presenter::tests::delta_from_empty`; `ambre_toile::ui::presenter::tests::delta_to_empty`; `ambre_toile::ui::presenter::tests::delta_multibyte_indices_are_codepoints`; `ambre_toile::ui::presenter::tests::delta_multibyte_mid_replace`; `ambre_toile::ui::presenter::tests::delta_repeated_char_prefers_prefix`; `ambre_toile::tests::chrome_ui::presenter_notes_edit_fires_minimal_delta` | none | verified |
| `TOILE-FEAT-088` | `POST` | A splice measured against a note a peer has since moved MUST land where it was typed, and the panel MUST be told the merged note. | this spec section 4 | `ambre_toile::logic::convergence_tests::a_splice_measured_against_a_moved_note_lands_where_it_was_typed` -- a keystroke after a peer's prefix lands at the end, the merged note is announced, and a splice on the stored note announces nothing | none | verified |
| `TOILE-FEAT-089` | `FAIL` | A splice reaching past the end of the note MUST be clamped, not dropped. | this spec section 3 | `ambre_toile::logic::convergence_tests::edit_notes_clamps_out_of_range_splice` | none | verified |
| `TOILE-FEAT-090` | `FAIL` | A note edit naming an element that is not a frame MUST be refused. | this spec section 3 | `ambre_toile::logic::convergence_tests::edit_notes_rejects_non_frame` | none | verified |
| `TOILE-FEAT-091` | `FAIL` | A note edit made with no frame on screen MUST be refused before it reaches the document. | this spec section 4 | `ambre_toile::tests::chrome_ui::a_note_edit_with_no_frame_on_screen_is_refused` -- the intent with no frame becomes no command, and the same intent with one becomes a note edit | none | verified |
| `TOILE-FEAT-092` | `FRAME` | A note edit MUST touch that frame's notes and nothing else. | this spec section 3 | structural -- `edit_notes` resolves the named frame's notes container and splices it, and it reaches no other element and no other container | none | verified |

### 1.7 Draw one frame of a transition

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-FEAT-004` | `POST` | A transition MUST tween the elements two slides share, fade in the ones only the new slide holds, and fade out the ones only the old one holds. | this spec section 3 | `ambre_toile::logic::animate::tests::shared_id_tweens_at_midpoint`; `ambre_toile::logic::animate::tests::new_element_fades_in`; `ambre_toile::logic::animate::tests::gone_element_fades_out`; `ambre_toile::logic::animate::tests::mixed_membership_classifies_each_id`; `ambre_toile::logic::animate::tests::empty_frames` | none | verified |
| `TOILE-FEAT-093` | `POST` | A transition MUST reproduce each slide exactly at its own end. | this spec section 3 | `ambre_toile::logic::animate::tests::endpoints_reproduce_source_and_target` | none | verified |
| `TOILE-UI-084` | `POST` | The camera MUST reach the active frame at the end of a transition. | this spec section 4 | `ambre_toile::ui::present::tests::end_frame_lands_on_target_camera_and_content`; `ambre_toile::ui::present::tests::zero_duration_snaps_immediately` | none | verified |
| `TOILE-UI-317` | `POST` | The camera MUST hold the previous slide at the start of a transition, and move between the two ends only. | this spec section 4 | `ambre_toile::ui::present::tests::start_frame_holds_source_camera_and_content`; `ambre_toile::ui::present::tests::midpoint_tweens_between_endpoints` | none | verified |
| `TOILE-FEAT-028` | `POST` | A transition MUST last the time the deck's own configuration carries. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_transition_lasts_what_the_deck_configures` -- the configured length riding the slide event, and the default a register holding anything else reads as | none | verified |
| `TOILE-UI-318` | `FRAME` | Drawing a transition frame MUST NOT write to the document. | this spec section 4 | structural -- `ui::present::Transition` holds two snapshots and a clock, and its `advance` has no document handle and no command sink, so a played frame cannot be written back | none | verified |
| `TOILE-FEAT-108` | `POST` | The easing curve MUST rise from 0 at 0 to 1 at 1, never decreasing between them. | this spec section 3 | `ambre_toile::logic::animate::tests::ease_in_out_cubic_curve` -- both ends, and 101 samples read in order | none | verified |
| `TOILE-FEAT-109` | `POST` | A transition MUST clamp its phase into 0 to 1, a clock that is not a number reading as the start. | this spec section 3 | `ambre_toile::logic::animate::tests::a_phase_stays_in_the_unit_interval_and_is_never_nan` -- NaN, below and above the interval, and a NaN clock leaving the source box | none | verified |

### 1.8 Enter and leave the presentation

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-087` | `POST` | Start presentation MUST enter presentation mode on the first slide. | this spec section 4 | `ambre_toile::ui::menu_bar::tests::present_entry_emits_enter_present`; `ambre_app::shell::app_root::root::tests::the_board_menu_starts_the_presentation_after_print` -- wasm tier, the entry of the Ambre menu, its home, reports the command | none | verified |
| `TOILE-UI-437` | `POST` | `F5` MUST start the presentation, as the entry of the Ambre menu does. | this spec section 4 | `ambre_toile::ui::commands::tests::start_presentation_lives_in_the_ambre_menu_under_f5` -- the keymap the launcher seeds resolves `F5` to the start; structural -- the board handler runs a routed chord of the start through the path the entry takes, and a run key keeps the browser from reloading the page | none | verified |
| `TOILE-UI-319` | `POST` | Every control of the control bar MUST resolve to the local command it names. | this spec section 4 | `ambre_toile::tests::chrome_ui::every_control_of_the_bar_resolves_to_its_local_command` -- wasm tier, each intent of the bar becomes its slide command, and none is an edit | none | verified |
| `TOILE-FEAT-094` | `POST` | Leaving presentation mode MUST stop this viewer's broadcast. | this spec section 3 | `ambre_toile::logic::convergence_tests::leaving_the_presentation_stops_the_broadcast` -- after the exit the viewer is not broadcasting, says so, and its presence sample names no slide | none | verified |
| `TOILE-FEAT-095` | `FRAME` | Entering or leaving presentation mode MUST NOT write to the document. | this spec section 3 | `ambre_toile::logic::convergence_tests::present_mode_toggle_is_local`; `ambre_toile::logic::convergence_tests::present_broadcast_toggle_is_local` | none | verified |
| `TOILE-FEAT-111` | `POST` | Entering presentation mode MUST start from an empty source snapshot, so the first slide fades in. | this spec section 3, the entry fades in | `ambre_toile::logic::convergence_tests::enter_present_starts_from_empty_snapshot` -- the slide event on entry carries an empty source and the first frame's snapshot | none | verified |
| `TOILE-UI-493` | `POST` | The header of a board MUST offer Present, which starts the show as Start presentation does. | this spec section 4; `ambre-spec-shell.md` section 2, a reach | `ambre_toile::tests::chrome_effects::present_in_the_header_starts_the_show` -- wasm tier, the face runs Start presentation, and the menu the start from the selection and the slide order | none | verified |
| `TOILE-UI-468` | `POST` | `Shift+F5` MUST start the show on the slide of the selected frame, and on the first slide without one. | this spec section 4 | `ambre_toile::ui::commands::tests::the_start_from_the_selected_frame_answers_shift_f5`; `ambre_toile::ui::view::driver::view_tests::the_start_from_the_selected_frame_names_the_selection`; `ambre_toile::logic::convergence_tests::the_start_from_a_frame_opens_its_slide`; `ambre_toile::tests::chrome_effects::present_in_the_header_starts_the_show` -- the chord, the menu row, the selection named, the slide of the frame and the first slide without one | none | verified |
| `TOILE-FEAT-117` | `POST` | A board with frames and no slide order MUST present every frame in reading order, writing nothing. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_board_with_no_order_presents_its_frames_in_reading_order` -- three frames read top to bottom then left to right, no delta, the order unwritten; `ambre_toile::logic::convergence_tests::a_written_order_wins_over_the_reading_order` | none | verified |
| `TOILE-FEAT-118` | `FAIL` | A board with no frame MUST refuse the show, and the user MUST be told a frame is missing. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_board_with_no_frame_refuses_the_show` -- the error, no mode change and no sample; `ambre_toile::ui::view::driver::view_tests::a_refused_show_tells_the_user_a_frame_is_missing` -- one notice | none | verified |
| `TOILE-UI-469` | `POST` | The show MUST take the whole screen on entry, and leaving the whole screen MUST end the show. | this spec section 4 | `ambre_toile::ui::presenter::tests::leaving_the_whole_screen_ends_the_show` -- the decision: leaving a whole screen the show held ends it, and a refusal of the browser ends nothing. The browser call itself is glue in `chrome::presenter` | none | verified |

### 1.9 Drive the show

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-475` | `POST` | During the show the next-slide keys MUST move one slide on, and the previous-slide keys one slide back. | this spec section 4 | `ambre_toile::ui::show::tests::the_next_and_previous_keys_step_one_slide`; `ambre_toile::ui::show::tests::a_chord_is_left_to_the_keymap`; `ambre_toile::ui::view::driver::view_tests::the_keys_of_the_show_move_the_slide` -- the commands that leave; `ambre_toile::ui::view::driver::view_tests::the_show_leaves_a_chord_to_the_keymap` | none | verified |
| `TOILE-UI-476` | `POST` | During the show `Home` and `End` MUST move to the first and the last slide. | this spec section 4 | `ambre_toile::ui::show::tests::home_and_end_reach_the_two_ends`; `ambre_toile::ui::view::driver::view_tests::the_keys_of_the_show_move_the_slide` | none | verified |
| `TOILE-UI-477` | `POST` | During the show digits then `Enter` MUST move to that slide, clamped to the deck. | this spec section 4 | `ambre_toile::ui::show::tests::a_typed_number_reaches_that_slide_clamped`; `ambre_toile::ui::show::tests::a_long_number_saturates`; `ambre_toile::ui::view::driver::view_tests::the_keys_of_the_show_move_the_slide` | none | verified |
| `TOILE-UI-478` | `POST` | During the show `G` MUST open the slide grid, and a slide picked there MUST become the active slide. | this spec section 4 | `ambre_toile::ui::stage::tests::the_grid_lays_one_cell_per_slide`; `ambre_toile::ui::stage::tests::the_grid_scrolls_to_the_cursor`; `ambre_toile::ui::stage::tests::a_cell_camera_fits_the_slide_in_its_cell`; `ambre_toile::ui::view::driver::view_tests::the_grid_opens_on_g_and_a_press_picks_a_slide`; `ambre_toile::ui::show::tests::the_grid_steps_a_row_up_and_down` -- the whole deck asked for, the cursor's ring, the pick and the close | none | verified |
| `TOILE-UI-479` | `POST` | During the show `B` and `W` MUST blank the screen, and the next key MUST bring back the same slide. | this spec section 4 | `ambre_toile::ui::show::tests::a_blank_screen_comes_back_on_any_key`; `ambre_toile::ui::stage::tests::a_blank_screen_paints_its_colour_alone`; `ambre_toile::ui::view::driver::view_tests::the_key_that_lifts_a_blank_moves_nothing` | none | verified |
| `TOILE-UI-480` | `POST` | During the show `Escape` MUST close the grid, the blank screen or a typed number first, then end the show. | this spec section 4 | `ambre_toile::ui::show::tests::escape_closes_what_is_open_before_it_ends_the_show`; `ambre_toile::ui::view::driver::view_tests::the_keys_of_the_show_move_the_slide` -- `Escape` sends the exit | none | verified |
| `TOILE-UI-481` | `FRAME` | During the show the wheel and a drag MUST NOT move the camera. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::the_show_moves_no_camera_on_the_wheel_or_a_drag` -- two wheel turns and a finger drag leave the camera | none | verified |
| `TOILE-UI-482` | `POST` | During the show `L` MUST turn the laser on and off, and the laser MUST follow the pointer. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::the_laser_follows_the_pointer_and_rides_the_presence_sample`; `ambre_toile::tests::chrome_effects::the_laser_hides_the_system_cursor` -- the board point in the sample, the dot painted, and off again | none | verified |
| `TOILE-UI-483` | `POST` | On a touch screen a horizontal swipe MUST move one slide, and a tap MUST show the control bar. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_swipe_on_the_show_steps_one_slide`; `ambre_toile::ui::show::tests::a_swipe_steps_and_a_short_touch_taps`; `ambre_toile::tests::chrome_effects::the_bar_hides_at_rest_and_wakes_in_the_lower_third` -- host and wasm tiers, a horizontal swipe steps one slide, a vertical drag nothing, and a tap wakes the bar | none | verified |

* **Budget.** the transition frame under 4 ms at 500 elements, the slide-transition row of
  `ambre-spec-budgets.md section 1`. A transition frame is a full repaint and a fresh cull. It costs a frame
  of the board plus one pass over the two slides.
* **Boundary.** one outbound flow, and only while the presenter broadcasts: the slide index rides a
  presence sample, which `ZK-005` seals with the `DocumentKey`. The deck and the notes are
  document data like any other, sealed by `ZK-001`.
* **Verification.** 101 `verified`, 3 `unimplemented`. What holds is the machinery, the best-covered
  subject of the application: convergence, playback, follow, the solver endpoints, the camera and
  both panels. The presenter relay and the board locked while it presents hold too. What is loose is
  the show as the audience and the presenter see it: the rows that the slide show Story lands.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| orders three frames into a deck | watches | one order of three | the same three slides, in the same order (`TOILE-FEAT-001`) | `logic::convergence_tests::set_slide_order_produces_delta_and_is_undoable` |
| orders A, B, A | watches | one order of two | A then B: a frame is in the deck once (`TOILE-FEAT-002`) | `logic::convergence_tests::slide_order_dedups_repeated_frames` |
| presents and steps to slide 2 | reads the board | the order, unchanged | Alice on slide 2, Bob wherever he was (`TOILE-FEAT-001`) | `logic::convergence_tests::playback_is_not_synced` |
| presents and broadcasts | follows Alice | the order, unchanged | Bob's camera on Alice's slide, and no delta written (`TOILE-FEAT-003`) | `logic::convergence_tests::follower_adopts_presenter_slide` |
| broadcasts slide 4 | follows, on a deck of two | the order, unchanged | Bob on the last slide, never past the end (`TOILE-FEAT-002`) | `logic::convergence_tests::adopted_slide_is_clamped_to_deck` |
| follows Alice, then steps herself | broadcasts | the order, unchanged | Alice takes control and stops following (`TOILE-FEAT-003`) | `logic::convergence_tests::manual_nav_breaks_follow` |
| types a note on the front slide | types on the same note | both sentences, interleaved | one text, no sentence lost (`TOILE-FEAT-008`) | `logic::convergence_tests::concurrent_notes_edits_converge` |
| adds a slide after slide 1 | adds a slide after slide 1 at once | both slides, in one order | both new slides between slides 1 and 2 (`TOILE-FEAT-124`) | `logic::state::slides::tests::two_peers_adding_a_slide_at_once_keep_both` |
| deletes a frame the deck names | presents | the order, without that frame | one slide fewer, and one undo brings the frame and its slide back together (`TOILE-FEAT-027`) | `logic::convergence_tests::deleting_a_frame_drops_its_slide` |
| appends to a note her panel shows | prefixed the note a moment before | both edits, each where it was typed | Alice's keystroke at the end, and her panel told the merged note (`TOILE-FEAT-088`) | `logic::convergence_tests::a_splice_measured_against_a_moved_note_lands_where_it_was_typed` |

---

## 3. MODEL

**Containers.** The `presentation_order` list of frame ids and the `presentation_config` map, both
root containers; and one `notes` text per frame element (`ambre-spec-toile-schema.md section 3`).
The order names frames by their minted id, never by position, so reordering slides and editing a
frame never break the deck. A root container is created by no peer, so two peers ordering the deck
at the same moment write into one list (`TOILE-029`).

**Playback is a field, not a container.** The active index lives on the engine's own state and
reaches no peer (`TOILE-FEAT-001`).

**Commands** (`ambre-bus`): `SetSlideOrder { order }` writes the deck. `NextSlide`, `PrevSlide` and
`GotoSlide(index)` move this viewer; `EnterPresent` and `ExitPresent` toggle the mode.
`SetPresentBroadcast(on)` and `FollowPresenter(who)` set the two roles; `EditNotes { frame, base, delta }`
splices one frame's notes. `base` is the note the splice was measured against. Logic merges it into
a note a peer moved meanwhile, and answers `NotesChanged` when the result differs from the panel's.

`WatchNotes(element)` names the frame whose notes the context panel shows, or none. Logic answers
`NotesChanged` with those notes, and again on each write this viewer did not make (`TOILE-UI-491`).

**Events** (`ambre-bus`): `SlideChanged(SlideChange)`, `PresentModeChanged(bool)`,
`PresentBroadcastChanged(bool)` and `FollowingChanged(Option<Id<User>>)`. The engine owns the board and
the render thread owns none, so the slide event carries everything the camera pass needs:

```rust
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlideChange {
    pub position:   SlidePosition,     // the new slide, 0-based, and the deck length
    pub from:       FrameSnapshot,     // the previous slide's children, empty on entry
    pub to:         FrameSnapshot,     // the new slide's children
    pub to_rect:    Option<Rect>,      // the camera fit target, None when the frame is gone
    pub frame:      Option<Id<Element>>, // the note-edit target
    pub notes:      String,            // that frame's notes, seeding the editor
    pub transition: Duration,          // the deck's own length (`TOILE-FEAT-028`)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SnapElement {
    pub id:       Id<Element>,
    pub bounds:   Rect,       // the unrotated element box, world space
    pub rotation: Radians,
    pub opacity:  Bounded<Opacity>,
    pub fill:     Option<Rgba>,
}
```

**Adding a slide.** `AddSlide { near, at, format }` creates an empty frame after the current slide:
the frame that holds `near`, else the last slide of the show. It lies 80 units to the right, or
further past each box it would cover. No size of the deck is stored.

The slide enters a written order right after the current one, or at its end when that order leaves
the current one out. A board with no written order gets one only when the reading order would play
the slide elsewhere. A frame the user draws has no current slide, so it plays last
(`TOILE-FEAT-127`).

**Copying a slide.** A copy left out of a written order would never play, in silence
(`TOILE-FEAT-125`). A cut slide pasted back plays last.

**The deck a show plays.** The written order, when it names a frame. Otherwise every frame of the
board, in reading order: top to bottom by the top edge of the frame, then left to right. That order is
derived on each entry and never written, so presenting a board leaves no undo item (`TOILE-FEAT-117`).
A board with no frame has no deck, and the entry is refused (`TOILE-FEAT-118`).

**Steps, when the deck is written:**

1. drop a repeated frame, keeping its first place (`TOILE-FEAT-002`);
2. stop when the result equals the current order, so an unchanged deck is not an undo item;
3. rewrite the list whole, commit once, and clamp this viewer's index to the new length.

**Steps, when a frame is deleted:** the deck is pruned inside the same write. The deletion and the slides it
drops are one undo item, and can never be seen apart (`TOILE-FEAT-027`). A board with no deck writes nothing:
deleting a note must not seed a presentation. A deck the panel is showing is then re-read, because the panel
holds no order of its own (`TOILE-FEAT-098`, `TOILE-UI-343`).

**Steps, when this viewer moves to a slide:**

1. clear any follow, so a manual navigation takes control (`TOILE-FEAT-003`);
2. clamp the index to the deck, capture the two frame snapshots and the target frame's rect, and
   emit them as one event;
3. attach a presence sample carrying the index when this viewer broadcasts, and nothing otherwise.

**Steps, when a transition frame is drawn:**

1. read the phase from the frame clock, and ease it once for the camera and the content alike;
2. glide the camera from the frame it started on toward the fitted target (`TOILE-UI-084`);
3. tween each element the two slides share by id. Fade in what only the new slide holds, and fade out what
   only the old one holds (`TOILE-FEAT-004`);
4. stop at the raw phase, so the transition ends exactly on its length.

**The entry fades in.** Entering presentation mode starts from an empty snapshot, so the first slide
fades in over one transition length. The fade marks the change of mode, and the length of the deck
transition bounds it (`TOILE-FEAT-111`). The owner kept the fade on 2026-12-10.

**Membership is a list, never read off the boxes.** A slide's elements are the frame's own children, not
whatever overlaps its box. A drop writes that list (`TOILE-339`). An element in no frame never
animates.

**Code:**

* `crates/ambre-toile/src/logic/state/presentation.rs` -- the deck, playback, the roles, the notes
  and the export pages;
* `logic/animate.rs` -- the tween, the two fades and the easing curve;
* `logic/state/derive.rs` -- `frame_snapshot`, the capture the solver consumes;
* `ui/present.rs` -- the transition, one camera and one override set per frame;
* `ui/presenter.rs` and `chrome/presenter.rs` -- the counter, the note splice and the panel;
* `ui/deck.rs` and `chrome/deck.rs` -- the deck label, the three order edits and the ordering panel.

---

## 4. SURFACE

The surface follows the mockup, `research/mockups/shared-chrome.html`, section "Presenting a board".
The owner ruled its five open questions on 2026-12-22.

| Trigger | Behaviour |
|---|---|
| Present in the header, Start presentation in the Ambre menu, its palette row, or `F5` | starts the show on the first slide (`TOILE-UI-493`, `TOILE-UI-087`, `TOILE-UI-436`, `TOILE-UI-437`). The status bar offers no start (`TOILE-UI-438`) |
| the arrow of Present | opens its menu: from the selected frame, the presenter view, the slide order and the Live switch (`TOILE-UI-494`). A reader gets no slide order (`TOILE-UI-587`). A phone shows the glyph of Present alone (`TOILE-UI-582`) |
| Present live, in the palette | turns the Live switch of the next show, and the row says on or off (`TOILE-UI-583`) |
| `Shift+F5` | starts the show on the selected frame (`TOILE-UI-468`) |
| `Alt+F5`, or `S` during the show | opens the presenter view (`TOILE-UI-487`) |
| the Slides section of the context panel | lists the deck with thumbnails (`TOILE-UI-342`); a drag or `Alt+Up` and `Alt+Down` moves a slide (`TOILE-UI-490`) |
| New slide in the menu of Insert, its palette row, or `Ctrl+M` | adds a slide like the current one, right after it (`TOILE-UI-551`) |
| New slide in the Slides section, and its arrow | the same, or one at 16:9, 4:3 or A4 (`TOILE-UI-552`) |
| the frame tool | draws a slide on the board (`features/ambre-spec-toile-tools.md`, `TOILE-UI-549`) |
| a row's remove button, a frame's add button | drops or appends a slide, and leaves the frame on the board (`TOILE-FEAT-026`) |
| typing in the notes of a selected frame | splices that frame's notes (`TOILE-UI-491`, `TOILE-UI-088`) |
| `Right`, `Down`, `Space`, `PageDown`, `Enter` or `N` | the next slide (`TOILE-UI-475`) |
| `Left`, `Up`, `PageUp`, `Backspace` or `P` | the previous slide (`TOILE-UI-475`) |
| `Home`, `End`, digits then `Enter` | the first, the last, or slide n (`TOILE-UI-476`, `TOILE-UI-477`) |
| `G` | the slide grid (`TOILE-UI-478`) |
| `B`, `W` | a black or a white screen (`TOILE-UI-479`) |
| `L` | the laser (`TOILE-UI-482`) |
| `Escape`, or leaving the whole screen | closes what is open, then ends the show (`TOILE-UI-480`, `TOILE-UI-469`) |
| a pointer move in the lower third | shows the control bar for 2 s (`TOILE-UI-472`) |
| a horizontal swipe, a tap | a slide on or back, the control bar (`TOILE-UI-483`) |
| the Live switch of the control bar | stops or resumes the broadcast (`TOILE-FEAT-119`) |
| Follow in the header of a co-editor | enters the show on the presenter's slide (`TOILE-UI-089`, `TOILE-UI-484`) |
| a slide change | glides the camera and animates the content until the transition ends, or cuts under reduced motion (`TOILE-UI-474`) |

**Where the start sits.** Start presentation follows Print in the Ambre menu. A show is an output
of the board, as a print is. `F5` follows PowerPoint and Impress (`TOILE-UI-436`). Present in the
header is a reach of that command, as Share is a reach of its own (`ambre-spec-shell.md` section 2).

**The key of New slide.** `Ctrl+M` follows PowerPoint. The command key and M minimise the window of a
Mac, so they add nothing there (`UI-THREAD-093`). Firefox mutes the tab on a `Ctrl+M` the page leaves
it, so the board takes the key from a text field too.

**The show is the slide and nothing else.** The show takes the whole screen. It draws the active frame,
fitted, inside a neutral letterbox, and clips the board to that frame as the PDF export clips a page
(`TOILE-UI-470`). At rest it draws no chrome and hides the pointer. The speaker notes never reach the
audience (`TOILE-UI-471`).

**The control bar comes and goes.** A pointer move in the lower third shows it, and it hides 2 s
after the pointer stops off it (`TOILE-UI-472`). It holds previous, the counter, next, the grid, the
laser, the presenter view, the Live switch and the end (`TOILE-UI-473`). A Notes toggle opens the
speaker notes above the bar, for a presenter with one screen. A tap shows the bar. The bar is chrome, a
floating Leptos component like the find panel (`features/ambre-spec-toile-find.md section 4`).

**The show owns its keys.** A key the show takes never reaches the board, so no key edits during the
show (`TOILE-UI-083`). The wheel and a drag move no camera: one accidental scroll would leave the
slide (`TOILE-UI-481`). `Escape` closes the grid, the blank screen or a typed number before it ends
the show. In the whole screen the browser takes `Escape` itself, so leaving the whole screen ends
the show (`TOILE-UI-480`, `TOILE-UI-469`).

**A show on a shared board is live.** Entering it starts the broadcast, and the Live switch stops it
(`TOILE-FEAT-119`). The Live switch of the Present menu is a choice made before the show
(`TOILE-UI-494`). Turned off, the next show starts private and sends no sample at all.

A co-editor outside the show sees a chip in the header naming the presenter, with Follow
(`TOILE-UI-089`). Follow opens the show on the presenter's slide (`TOILE-UI-484`). A follower
sees the presenter's laser, which rides the laser point of the presence sample (`TOILE-UI-485`). A key
that moves a follower ends the follow, and the chip offers it again (`TOILE-FEAT-082`, `TOILE-UI-486`).

**The presenter view is a window of its own.** It shows the current slide, the next one and the notes
(`TOILE-UI-487`). Two buttons size the notes (`TOILE-UI-489`). It shows the elapsed time with pause
and reset, the clock and the slide strip. It draws both slides as the show paints them (`TOILE-UI-495`).

The opener's thread opens the window from the user's gesture, and mounts its content on the signals of the
show. So the window that opened it plays the same show, with no transport at all (`TOILE-UI-488`). The
presenter view is a view of the opener's client, not a second client: `ARCH-011` is untouched. Two windows
of one account would share one presence entry, so the follow path could not link them anyway.

A browser that refuses the window leaves the show on this screen, and a notice says so. Closing the
presenter view keeps the show; ending the show closes the view (`TOILE-UI-498`).

**The phone is a screen or a remote.** Held sideways, it shows the slide, and a hint names the swipe and
the tap until the first touch (`TOILE-UI-497`). Held upright, it is the presenter's remote: the notes, the
next slide, the timer and two large steps (`TOILE-UI-496`).

**The notes editor sends a splice, never a body.** A text area only reports its whole value. So the
editor trims the common head and tail, and sends what is left as one insert and one delete
(`TOILE-UI-088`). That is what a keystroke and a paste each produce, and it is what makes two authors
converge instead of overwriting each other (`TOILE-FEAT-008`).

**The Slides section is where the deck is built and a frame named.** It lists the deck in playback
order: each row holds its rank, its thumbnail, its title field and its removal. The board's other
frames follow, each addable at the end. A frame the user never titled reads by its rank (`TOILE-UI-368`).
One title edit leaves as one command (`TOILE-247`, `TOILE-248`). Each frame of the deck carries its
slide number on the board (`TOILE-UI-492`).

The section lists what the show plays. With no order written, that is every frame in reading order,
and the section says every frame is in the show. The first move, drop or addition then writes the
whole order. Order by position drops the written order, so the show plays the reading order again.

**A picture of a slide is its PNG export.** Each thumbnail of the Slides section and of the strip is
the PNG of one frame (`TOILE-UI-342`). So are the current and next slides of the presenter view
(`TOILE-UI-495`). A thumbnail is 256 px on its longest edge, a stage picture 1280 px.

The view asks with `PictureSlides`. The Logic thread records each page through the export walk, and
the converter thread rasterizes it, one job a frame (`ARCH-098`). No second GPU surface draws a
slide, and no thread waits for a pixel.

The view asks for every thumbnail once the board has been quiet for 600 ms after a change. A burst
of typing draws them once. It draws every slide again, the changed or not: a change drawing only
the slides it touched is not built (`TOILE-UI-499`). During the show it asks for the current and
next stage pictures at each slide change. A frame that cannot be drawn answers nothing, and its row
stays blank.

The pictures follow the theme of the page. Each theme keeps its own, and a switch of the theme
draws them again at once.

**A selected frame shows its notes first.** The context panel of a lone frame opens on its speaker
notes (`TOILE-UI-491`). The view asks Logic for them on the selection, and drops what it showed
until the answer lands. One frame's notes never show under another.

**The panel answers with an order, never with a patch.** Each edit is computed over the order the view last
read back and sent whole, which is the only shape `SetSlideOrder` takes. An edit the model refuses -- a frame
the deck names, a rank past its end -- sends nothing and costs no undo item (`TOILE-UI-343`).

**The show drops every editing surface** (`TOILE-UI-083`). The content pass swaps the grid for the
letterbox. The overlay pass skips the gesture preview, the selection box, the handles, the find hits
and the presence cursors. The link badges stay, because following a link is navigation.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A slide is a frame of the same board | a linear deck of its own | it duplicates every element that appears twice and animates nothing. A path through the work needs no second document, no copy and no export step, and it is what makes the transition free: two slides that share an element share its id |
| The order is shared and the playback is not | broadcasting the position as document history | it writes a delta per keystroke of navigation and cannot be left. The group agrees on the story, but each viewer looks where they want, and a reader who scrolls back must not drag everyone with them; follow-the-presenter is the opt-in that puts them together again |
| The presenter's position rides the presence samples | a shared register naming the active slide | it persists a fact nobody wants back. The position is a gesture, not a decision: momentary, per viewer, meaningless an hour later, and the sample that carries a cursor carries it for nothing |
| A transition matches elements by their minted id | matching by position, size or shape | it guesses, and guesses differently on each board. The id match is exact and costs nothing: the author moved the element, so the two snapshots hold the same id and the tween writes itself |
| The deck names frames, never positions | an index into the paint order | the first reorder invalidates it, while an id survives a move, a reorder and a regroup, so editing the board never rewrites the deck |
| The solved transition is derived per frame, never stored | writing the interpolated geometry back | it puts a frame of animation in everyone's history. Derived, the animation is a view of two states the document already holds, so a peer that joins mid-transition sees the board and not a half-played artefact |
| Speaker notes are a character-wise text seeded at frame birth | seeding on the first edit | it is the race `TOILE-029` records for the deck itself: two authors write notes on the same slide, a lazily created container mints two rivals and one side is dropped |

---

## 6. NOT BUILT, AND NOT YET RULED

* **Two of the deck's three configuration fields are read by nobody.** The transition length rides
  the slide event now (`TOILE-FEAT-028`); neither autoplay nor loop has any code at all.
* **Two slides added at once lie on the same place.** Both stay, and one covers the other until
  somebody moves it (`TOILE-FEAT-124`).
* **A keystroke with no frame is dropped in silence** (`TOILE-FEAT-091`). On a board with no frame,
  the show is refused (`TOILE-FEAT-118`), so no notes editor opens there.
