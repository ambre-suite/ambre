# AMBRE -- FEATURE: THE MURMURE MESSAGE LIST
**Type:** Vertical (feature)

> The conversation of a channel, newest at the bottom. It scrolls through years of history without
> a pause, and shows where the unread messages start.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `MURMURE`, shared with
`ambre-spec-murmure-schema.md` and every feature of this application.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-182` | `OBS` | Messages MUST be shown oldest at the top and newest at the bottom. | this spec section 3 | `ambre_murmure::ui::list::messages::tests::segments_read_oldest_at_the_top_whatever_their_order_of_arrival` -- the closing segment reads above the active one, whichever arrives first; `ambre_murmure::ui::list::messages::tests::a_changed_message_takes_its_place_and_a_moved_one_leaves_its_old_segment` -- a delta replaces in place and never shows a message twice; `ambre_murmure::ui::paint::painter::tests::the_rows_paint_top_to_bottom_under_one_header` -- the rows paint top to bottom in list order | none | verified |
| `MURMURE-958` | `OBS` | The list MUST place the segments of a channel in the order its `meta` lists them, and never by a time. | this spec section 3; `MURMURE-182`, `MURMURE-066` | `ambre_murmure::ui::list::messages::tests::a_late_clock_moves_no_segment` -- a segment whose first message reads ten minutes ahead stays above the next one, and one `meta` names later moves to its place; `ambre_logic::channels::tests::a_channel_that_opens_on_no_message_opens_the_segment_before` -- an opening tells the order once, before its first messages | none | verified |
| `MURMURE-183` | `OBS` | Consecutive messages of one author inside the grouping span MUST share one header. | this spec section 3; `ambre-spec-budgets.md section 8` | `ambre_murmure::ui::list::messages::tests::one_author_inside_the_span_shares_one_header` -- inside the span one header, past it, another author or a notice a new one; `ambre_murmure::ui::list::messages::tests::a_clock_running_back_keeps_the_group` -- a clock running back keeps the group; `ambre_murmure::ui::paint::painter::tests::the_rows_paint_top_to_bottom_under_one_header` -- one author name paints over three bodies | none | verified |
| `MURMURE-184` | `OBS` | The first unread message MUST follow a separator that marks it. | this spec section 3; `features/ambre-spec-murmure-unread.md`; `MURMURE-499` | `ambre_murmure::ui::list::messages::tests::the_unread_line_holds_while_its_channel_stays_on_screen` -- the line keeps the first message known while its channel stays on screen, and starts over on another; `ambre_murmure::ui::paint::painter::tests::the_unread_line_paints_above_the_first_unread_message` -- the label paints between the read rows and the first unread one; `ambre_murmure::ui::view::state::tests::the_unread_line_stays_after_the_channel_is_marked_read` -- the view marks the channel read and the line still paints | none | verified |
| `MURMURE-185` | `OBS` | A deleted message MUST show as deleted, with no text. | this spec section 3; `MURMURE-087` | `ambre_murmure::ui::list::messages::tests::a_deleted_message_shows_a_muted_line` -- a deleted message shows a muted stand-in line; `ambre_murmure::ui::paint::painter::tests::a_deleted_body_paints_muted_and_a_reply_count_in_the_accent` -- the stand-in paints in the muted colour, and no body text paints | none | verified |
| `MURMURE-186` | `OBS` | An edited message MUST show that it was edited. | this spec section 3; `MURMURE-084` | `ambre_murmure::ui::list::messages::tests::an_edited_message_carries_the_marker` -- an edited body ends with the marker, a plain one does not | none | verified |
| `MURMURE-889` | `OBS` | The mark of an edit MUST paint in an ink that no text of a body takes. | this spec section 3; `MURMURE-186` | `ambre_murmure::ui::list::messages::tests::the_edit_marker_is_a_span_no_body_takes` -- the marker is a span of its own, and a body that ends with its words names none; `ambre_murmure::ui::paint::painter::look_tests::the_edit_marker_paints_in_an_ink_no_body_takes` -- the marker paints in the muted ink, and the same words in a body do not | none | verified |
| `MURMURE-187` | `INV` | The list MUST paint only the messages near the viewport. | this spec section 3; `ambre-spec-budgets.md section 2` | `ambre_murmure::ui::list::messages::tests::the_walk_from_the_bottom_measures_only_the_rows_it_reaches` -- five rows of ten thousand are measured; `ambre_murmure::ui::list::messages::tests::a_window_measures_only_the_rows_it_reaches_once_each` -- a window far up measures only its rows, each once; `ambre_murmure::ui::paint::painter::tests::ten_thousand_messages_lay_out_only_one_viewport` -- ten thousand messages lay out one viewport of rows | none | verified |
| `MURMURE-188` | `INV` | The list MUST be canvas content, its text shaped by the shared text pipeline. | this spec section 3; `ambre-spec-ui.md section 2` | `ambre_murmure::ui::paint::painter::tests::ten_thousand_messages_lay_out_only_one_viewport` -- the list paints on a drawing surface, its text shaped by the shared text cache; `ambre_murmure::ui::paint::painter::tests::the_rows_paint_top_to_bottom_under_one_header` -- each text paints as shaped glyph runs | none | verified |
| `MURMURE-207` | `OBS` | The focused message MUST be announced to a screen reader with its author, its time and its text. | this spec section 3; `ambre-spec-accessibility.md section 2`; `CHROME-023` | `ambre_murmure::ui::list::messages::tests::a_message_is_announced_with_its_author_its_time_and_its_text` -- a message reads its author, its time, its text and its replies, a band its words; `ambre_murmure::ui::view::state::tests::up_and_down_move_the_focus_and_say_each_message` -- each move says the focused message | none | verified |
| `MURMURE-208` | `OBS` | A new message MUST be announced to a screen reader when the user was at the bottom of the list. | this spec section 3; `ambre-spec-accessibility.md section 2` | `ambre_murmure::ui::view::state::tests::a_new_message_is_said_at_the_bottom_and_leaves_the_focus` -- at the bottom a new message is said, higher up it is not; `ambre_app::host::murmure::tests::an_announcement_writes_the_live_region_and_leaves_the_focus` -- the words land in the polite live region, in the browser tier | none | verified |
| `MURMURE-417` | `INV` | The list MUST scroll through the shared kinetic model, never through a speed or a decay of its own. | this spec section 3; `KINETIC-001` | type-level -- the list's `scroll_by` takes a `ScrollStep`, which only the model builds; `ambre_murmure::ui::view::state::tests::a_paused_glide_coasts_and_a_notch_never_does` -- a paused glide coasts on the model's ticks, a notch never does; `ambre_murmure::ui::view::state::tests::a_finger_drags_the_list_and_a_still_one_taps` -- a finger drags past the slop, a still one taps; ci-gate -- the rustc driver of `crates/ambre-primitives`, run by `just primitives` in the CI `lint` job, refuses an anchor moved by a distance outside `scroll_by`, and a friction or a decay outside the model (`KINETIC-001`, `KINETIC-012`) | none | verified |
| `MURMURE-418` | `OBS` | The time of a message MUST show in the reader's own language and time zone. | this spec section 3 | `ambre_app::host::murmure::tests::the_time_reads_in_the_readers_language_and_zone` -- the time reads as the browser writes it in its own language and zone, in the browser tier | none | verified |
| `MURMURE-419` | `INV` | Every action on a message MUST be a command of the command table. | this spec section 3; `UI-THREAD-019` | `ambre_murmure::ui::commands::registry::tests::every_action_of_a_message_is_a_command_of_the_table` -- each action offered is a row of the command table, with its title; `ambre_murmure::ui::commands::registry::tests::the_actions_follow_the_message` -- a notice, a reply and an empty text each drop the actions they cannot take; `ambre_murmure::ui::commands::registry::tests::each_action_does_what_its_title_says` -- reply opens the thread, mark unread asks the engine, copy text copies the text; `ambre_murmure::chrome_relay::the_menu_of_a_message_runs_its_actions_on_it` -- the menu lists the commands by their labels and runs each on its message | none | verified |
| `MURMURE-420` | `INV` | A thread MUST show its messages through the same list as a channel. | this spec section 3; `features/ambre-spec-murmure-threads.md` | `ambre_murmure::ui::list::messages::tests::a_thread_fills_its_own_list_and_leaving_drops_the_channel` -- a thread fills a list of the same type as a channel; `ambre_murmure::ui::view::state::tests::the_thread_region_shows_the_thread_through_the_same_list` -- the thread's region paints the thread through the same painter, on a recording surface | none | verified |
| `MURMURE-421` | `INV` | Each region that shows messages MUST be a canvas of its own, one cell of the chrome layout. | this spec section 3; `CHROME-009`; `CANVAS-070` | `ambre_app::shell::murmure_regions::tests::the_channel_and_the_thread_are_each_a_canvas_of_their_cell` -- the channel and the thread each hold a canvas of their cell's width; `ambre_app::host::cell::tests::the_thread_is_a_canvas_of_its_own_sized_by_its_cell` -- the thread's canvas takes its own size, input and resize, in the browser tier | none | verified |
| `MURMURE-509` | `OBS` | The control back to the latest message MUST be reachable from the keyboard and announced to a screen reader. | this spec section 3; `ambre-spec-accessibility.md section 2` | `ambre_murmure::ui::view::state::tests::the_control_is_said_with_its_key_each_time_it_shows` -- each time the control shows, the words name End, the key that answers it | none | verified |
| `MURMURE-510` | `OBS` | The list of a thread MUST take Up, Down, Page Up, Page Down and End as the list of a channel does. | this spec section 3; `MURMURE-205`; `MURMURE-504` | `ambre_murmure::ui::view::state::tests::the_thread_takes_the_keys_of_the_channel` -- the thread moves its focus, pages, comes back with End and says a new reply, and the channel's focus stays; `ambre_app::host::cell::tests::a_key_on_a_cell_reaches_its_view_and_not_the_page` -- a key the thread's canvas took never reaches the page, in the browser tier; `ambre_app::shell::murmure_regions::the_channel_and_the_thread_are_each_a_canvas_of_their_cell` -- the thread's canvas takes the focus as a named application | none | verified |

### 1.2 A message arrives

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-189` | `POST` | A new message MUST scroll into view when the user was at the bottom of the list. | this spec section 3 | `ambre_murmure::ui::list::messages::tests::a_window_past_the_bottom_rests_on_the_latest_row` -- a row pushed past the bottom rests the list on its latest row; `ambre_murmure::ui::view::state::tests::a_new_message_scrolls_into_view_at_the_bottom` -- at the bottom the new message paints, and is read | none | verified |
| `MURMURE-190` | `FRAME` | A new message MUST NOT move the list when the user was reading higher up. | this spec section 3 | `ambre_murmure::ui::list::messages::tests::a_window_on_a_row_keeps_it_in_place_as_rows_arrive_below` -- rows added below keep the resting row in place; `ambre_murmure::ui::paint::painter::tests::a_list_resting_on_a_row_paints_from_it` -- the paint starts at the resting row; `ambre_murmure::ui::view::state::tests::a_new_message_leaves_a_reader_higher_up_in_place` -- higher up the same rows paint, and nothing is read | none | verified |
| `MURMURE-209` | `FRAME` | Announcing a message MUST NOT move the focus. | this spec section 3; `CHROME-065` | type-level -- the view holds only an announce closure, never the pipe, so it cannot move the focus; `ambre_murmure::ui::view::state::tests::a_new_message_is_said_at_the_bottom_and_leaves_the_focus` -- a new message is said and the focused row stays; `ambre_app::host::murmure::tests::an_announcement_writes_the_live_region_and_leaves_the_focus` -- the focused button keeps the focus, in the browser tier | none | verified |

### 1.3 Scroll up

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-191` | `POST` | Reaching the oldest loaded message MUST ask the engine for the previous segment. | this spec section 3; `MURMURE-023` | `ambre_murmure::ui::list::messages::tests::each_row_has_a_key_and_the_oldest_segment_leads` -- the oldest segment is the first the list holds; `ambre_murmure::ui::paint::painter::tests::a_list_resting_on_a_row_paints_from_it` -- the paint says when the oldest row shows; `ambre_murmure::ui::view::state::tests::the_oldest_row_asks_for_the_segment_before_and_its_rows_move_nothing` -- the view asks once per segment | none | verified |
| `MURMURE-192` | `FRAME` | Loading older messages MUST NOT move the messages on screen. | this spec section 3 | `ambre_murmure::ui::view::state::tests::the_oldest_row_asks_for_the_segment_before_and_its_rows_move_nothing` -- the rows of the older segment land above, and the rows on screen paint where they were | none | verified |
| `MURMURE-988` | `FRAME` | Opening or closing a thread, the members or the pins MUST NOT move the list of the channel. | this spec section 3; `MURMURE-192` | `ambre_murmure::ui::view::state::tests::a_panel_beside_the_channel_leaves_its_list_where_it_was` -- each panel over older messages, then another channel rests on its newest | none | verified |


### 1.4 Move through the messages

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-205` | `POST` | Up and Down in the list MUST move the focus from one message to the next. | this spec section 3 | `ambre_murmure::ui::view::state::tests::up_and_down_move_the_focus_and_say_each_message` -- Up starts at the last row on screen, Down moves to the next, and the list scrolls to show it; `ambre_murmure::ui::paint::painter::tests::the_focused_row_is_ringed_and_one_off_screen_is_not` -- the focused row paints one ring around its text, and one off screen paints none | none | verified |
| `MURMURE-206` | `FRAME` | Moving the focus MUST NOT move a read cursor. | this spec section 3 | `ambre_murmure::ui::view::state::tests::moving_the_focus_moves_no_read_cursor` -- moving the focus up and down asks the engine for no mark | none | verified |

### 1.5 A segment cannot be opened

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-218` | `FAIL` | Given a segment whose key this client does not hold, the list MUST show one band in its place, naming its time span, the cause and the remedy. | this spec section 3; `ambre-spec-murmure-schema.md section 3`; `SYNC-173` | `ambre_logic::channels::tests::a_key_not_received_shows_one_band_for_the_segment` -- a key not received hands the view one band, and the segment can be asked again; `ambre_logic::channels::tests::a_transient_failure_shows_no_band` -- a relay out of reach hands none; `ambre_murmure::logic::channel_tests::a_band_spans_its_segment_up_to_the_next_one` -- the band spans its segment up to the next listed one; `ambre_murmure::ui::list::messages::tests::an_unreadable_segment_shows_as_one_band_in_its_place` -- one muted row in its place names the span, the cause and the remedy; `ambre_murmure::ui::paint::painter::tests::a_band_paints_as_one_muted_row` -- it paints muted, with no header | none | verified |
| `MURMURE-219` | `FAIL` | Given a segment older than the member's history boundary, the list MUST show the boundary as the start of the channel, never as a failure. | this spec section 3; `features/ambre-spec-murmure-channels.md` | not built | unbuilt -- lands with the `Direct message conversion` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-220` | `FAIL` | Given a segment that fails to open under the key it names, the list MUST show it as damaged, never as a missing key. | this spec section 3; `SYNC-045` | `ambre_logic::channels::tests::a_segment_that_fails_its_check_shows_as_damaged` -- bytes that fail the check hand the view a damaged band, and the document closes; `ambre_murmure::ui::list::messages::tests::an_unreadable_segment_shows_as_one_band_in_its_place` -- a damaged band names no missing key | none | verified |
| `MURMURE-221` | `FRAME` | A segment the client cannot open MUST NOT stop the list from loading the segments before it. | this spec section 3 | `ambre_murmure::logic::channel_tests::a_segment_given_up_still_leads_to_the_one_before` -- a segment given up still leads to the one listed before it; `ambre_murmure::ui::list::messages::tests::messages_replace_the_band_of_their_segment` -- the band holds one row, and the messages of its segment replace it | none | verified |
| `MURMURE-513` | `POST` | A click, a tap or Enter on a band that names a remedy MUST ask for its segment again (`MURMURE-514`); a band before the history boundary MUST ask for nothing. | this spec section 3; `MURMURE-218`; `MURMURE-220` | `ambre_murmure::ui::view::state::tests::a_click_a_tap_or_enter_on_a_band_asks_for_it_again` -- each of the three asks once for the band's segment, and a click on a message asks for nothing; `ambre_murmure::ui::view::state::tests::a_band_before_the_history_boundary_asks_for_nothing` -- its tap passes on; `ambre_murmure::ui::list::messages::tests::an_unreadable_segment_shows_as_one_band_in_its_place` -- the band names the three gestures | none | verified |

### 1.6 Act on a message

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-422` | `POST` | A right-click on a message MUST open its actions in the shared floating menu. | this spec section 3; `CHROME-004` | `ambre_murmure::ui::view::state::tests::a_right_click_hands_the_page_its_message_and_sends_nothing` -- a right-click on a message hands the page that message, and one off any message hands none; `ambre_app::platform::browser::tests::a_right_click_on_either_canvas_opens_the_menu_at_its_point` -- a right-click on the channel or the thread canvas opens the shared menu at its point, in the browser tier | none | verified |
| `MURMURE-423` | `POST` | A long press on a message MUST open its actions on a touch screen. | this spec section 3; `KINETIC-003`; `KINETIC-014` | `ambre_murmure::ui::view::state::tests::a_long_press_hands_the_page_its_message_where_it_held` -- a finger held still past the delay hands the page its message and the point it held; `ambre_draw::kinetic::tests::a_press_held_inside_the_slop_is_a_long_press_and_no_tap` -- the model calls a press held inside the slop a long press, and its release no tap | none | verified |
| `MURMURE-511` | `POST` | The ContextMenu key, or Shift+F10, on the focused message MUST open its actions in the shared floating menu. | this spec section 3; `MURMURE-205`; `MURMURE-422`; `CHROME-027` | `ambre_murmure::ui::view::state::tests::the_menu_key_hands_the_page_the_focused_message_at_its_row` -- both keys hand the page the focused message at the foot of its row, none with no focus, and a plain F10 stays the browser's; `ambre_app::platform::browser::tests::a_menu_the_page_placed_keeps_its_point_and_the_browsers_stays_shut` -- the menu the page placed keeps its point, and the browser menu of the focused element stays shut, in the browser tier | none | verified |
| `MURMURE-590` | `POST` | The ContextMenu key, or Shift+F10, MUST act on the message that holds the focus, even when rows arrived above it since the last paint. | this spec section 3; `MURMURE-511`; `MURMURE-205` | `ambre_murmure::ui::view::state::tests::the_menu_key_acts_on_the_focused_message_after_the_list_shifts` -- older rows land above the focus with no paint between, and Shift+F10 still hands the page the focused message | none | verified |
| `MURMURE-512` | `POST` | Deleting a message of the member from its actions MUST ask for a confirmation first, since a deletion cannot be undone. | this spec section 3; `MURMURE-087` | `ambre_murmure::ui::commands::registry::tests::only_the_author_deletes_a_message_and_only_once_confirmed` -- only the author is offered the delete, once, and the action asks for a confirmation; `ambre_murmure::chrome_relay::a_deletion_is_sent_only_once_the_dialog_confirms_it` -- the dialog opens, Cancel and a close send nothing, and Delete sends the stamped deletion | none | verified |
| `MURMURE-935` | `POST` | The main actions of a message MUST show in a bar over it once the pointer rests on it, or once the focus reaches it. One bar serves the page. | this spec section 3, the hover bar; `MURMURE-205` | `ambre_murmure::ui::view::state::tests::bar::the_bar_shows_over_the_message_the_pointer_rests_on`; `ambre_murmure::ui::view::state::tests::bar::the_bar_shows_over_the_focused_message`; `ambre_murmure::chrome_row_bar::one_bar_moves_over_the_canvas_of_its_message` -- one element over the channel, then over the thread; `ambre_belt::murmure::tests::row_bar::the_bar_follows_the_mouse_and_opens_the_thread` -- browser tier, a real mouse | none | verified |
| `MURMURE-937` | `POST` | A pointer that has not rested on a message MUST meet no bar, so a press on a link or a mention lands on it. | this spec section 3, the hover bar | `ambre_murmure::ui::view::state::tests::bar::a_pointer_on_its_way_meets_no_bar` -- six frames on each point of a way across every row | none | verified |
| `MURMURE-938` | `POST` | The bar MUST leave as the list starts to scroll, and with the pointer, a finger, a selection or the channel. | this spec section 3, the hover bar | `ambre_murmure::ui::view::state::tests::bar::the_bar_leaves_with_a_scroll_a_drag_and_the_pointer` -- gone before the next frame of a scroll; `ambre_belt::murmure::tests::row_bar::the_bar_follows_the_mouse_and_opens_the_thread` -- browser tier, a mouse that leaves the canvas; `ambre_murmure::chrome_row_bar::the_wheel_over_the_bar_moves_the_list` | none | verified |
| `MURMURE-940` | `POST` | A press on a button of the bar MUST run its command of the table on the message of the bar. The last button opens the menu of `MURMURE-422`. | this spec section 3, the hover bar; `MURMURE-419` | `ambre_murmure::chrome_row_bar::the_bar_runs_the_commands_of_the_table_on_its_message` -- no edit on the message of another, and no stop of the Tab key; `ambre_belt::murmure::tests::row_bar::the_bar_follows_the_mouse_and_opens_the_thread` -- the menu, then the thread | none | verified |
| `MURMURE-939` | `POST` | A write to the message under the bar MUST reach the bar at once, with no move of the pointer. | this spec section 3, the hover bar | `ambre_murmure::ui::view::state::tests::bar::the_bar_follows_the_write_of_its_message` -- an edit from another device, and the bar never leaves | none | verified |
| `MURMURE-936` | `FRAME` | The bar MUST NOT cover the text of its message, move a row or paint the list. | this spec section 3, the hover bar | `ambre_murmure::ui::view::state::tests::bar::the_bar_shows_over_the_message_the_pointer_rests_on` -- its foot on the top of the body, and no frame paints; `ambre_murmure::ui::view::state::tests::bar::a_bar_with_no_room_over_its_row_hangs_under_it` | none | verified |
| `MURMURE-424` | `FRAME` | Opening the actions of a message MUST NOT change the message. | this spec section 3 | `ambre_murmure::ui::view::state::tests::a_right_click_hands_the_page_its_message_and_sends_nothing` -- a right-click sends the engine nothing; `ambre_murmure::ui::view::state::tests::a_long_press_hands_the_page_its_message_where_it_held` -- a long press sends the engine nothing | none | verified |

### 1.7 Select and copy text

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-425` | `POST` | A mouse drag across the messages MUST select their text, from one character to several messages. | this spec section 3; `CANVAS-036` | `ambre_murmure::ui::paint::painter::tests::a_drag_selects_text_across_rows_behind_their_words` -- a press and a drag resolve into the ends of a selection, from one byte to several rows, each tinted behind its words; `ambre_murmure::ui::view::state::tests::a_drag_selects_text_that_a_copy_reads_and_sends_nothing` -- a drag across two messages selects both, and a click clears it; `ambre_murmure::ui::view::state::tests::a_drag_past_the_top_scrolls_the_list_under_it` -- a drag past the edge scrolls the list; `ambre_app::host::cell::tests::a_copy_on_a_cell_writes_the_text_it_selects` -- a press on a canvas starts a drag the canvas keeps, in the browser tier | none | verified |
| `MURMURE-426` | `POST` | Copying a selection MUST put its text on the clipboard, each message under its author and its time. | this spec section 3; `UI-THREAD-006` | `ambre_murmure::ui::select::tests::a_copy_puts_each_message_under_its_author_and_time` -- one character or three messages, each under its author and its time; `ambre_murmure::ui::select::tests::a_copy_holds_only_text_a_member_wrote` -- a deleted message, a notice and the edited mark add nothing; `ambre_murmure::ui::view::state::tests::a_drag_selects_text_that_a_copy_reads_and_sends_nothing` -- the view copies what the drag selected; `ambre_app::host::cell::tests::a_copy_on_a_cell_writes_the_text_it_selects` -- a copy event writes the text, a cut writes nothing, and with nothing selected the copy is the browser's, in the browser tier | none | verified |
| `MURMURE-427` | `FRAME` | Selecting text MUST NOT move a read cursor. | this spec section 3; `MURMURE-206` | `ambre_murmure::ui::view::state::tests::a_drag_selects_text_that_a_copy_reads_and_sends_nothing` -- the drag, its paints, the copy and the click that clears it send the engine no command | none | verified |

**Frame:** `UI-THREAD-044`

### 1.8 Jump through the list

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-504` | `POST` | Page Up and Page Down in the list MUST move it by one viewport, through the shared kinetic model. | this spec section 3; `MURMURE-417` | `ambre_murmure::ui::view::state::tests::page_up_and_page_down_move_the_list_by_one_viewport` -- Page Up rests the list where a wheel step of one page does, Page Down brings it back, a chord stays the browser's | none | verified |
| `MURMURE-505` | `POST` | End, or the control a list read higher up shows, MUST bring the list back to its latest message. | this spec section 3; `MURMURE-189` | `ambre_murmure::ui::view::state::tests::end_or_the_control_brings_back_the_latest_message` -- End, a click and a tap on the control each bring back the latest message, and the control shows only higher up; `ambre_murmure::ui::paint::painter::tests::the_jump_control_paints_its_words_inside_what_it_answers` -- the control paints its words inside the rectangle a press hits | none | verified |
| `MURMURE-506` | `FRAME` | A jump through the list MUST NOT mark read a message it did not show. | this spec section 3; `MURMURE-206` | `ambre_murmure::ui::view::state::tests::a_jump_marks_read_only_what_it_showed` -- pages short of a new message mark nothing, and End marks it once it paints | none | verified |

### 1.9 The look of a row

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-747` | `OBS` | Messages that fill less than the viewport MUST start at its top, never at its foot. | this spec section 3, the look of a row; `MURMURE-182` | `ambre_murmure::ui::list::messages::tests::a_window_past_the_bottom_rests_on_the_latest_row` -- a short window starts at the top, anchored or not; `ambre_murmure::ui::paint::painter::look_tests::a_short_list_paints_from_the_top_of_the_viewport` -- two rows paint from the top of a tall viewport | none | verified |
| `MURMURE-748` | `OBS` | A row that opens a group MUST show the avatar of its author left of the header: the initials on the author's peer colour, or the picture the author set. | this spec section 3, the look of a row; `MURMURE-183`; `1-Foundations/ambre-spec-profile.md` (`PROFILE-003`) | `ambre_murmure::ui::paint::painter::look_tests::a_header_draws_the_initials_of_its_author_on_the_peer_colour` -- one avatar on the peer colour, its initials in white, none on a joined row; `ambre_murmure::ui::paint::painter::tests::a_member_with_a_picture_shows_it_in_place_of_the_initials` -- an author with a picture shows it in that box | none | verified |
| `MURMURE-749` | `OBS` | The first message of each day in the reader's zone MUST follow a divider that names the day: today, yesterday, or its date. | this spec section 3, the look of a row; `MURMURE-418` | `ambre_murmure::ui::paint::painter::look_tests::a_divider_names_the_day_above_its_first_message` -- `Today`, `Yesterday` or the date, above the first message of each day alone, a rule each side | none | verified |
| `MURMURE-750` | `OBS` | The separator above the first unread message MUST read `New`, in the mention ink. | this spec section 3, the look of a row; `MURMURE-184` | `ambre_murmure::ui::paint::painter::tests::the_unread_line_paints_above_the_first_unread_message` -- the label `New` and its rule paint in the mention ink, between the read row and the unread one | none | verified |
| `MURMURE-751` | `OBS` | A reaction MUST show as a pill with its emoji and its count, in the accent when it holds the member's own. The pills MUST run from the most chosen. | this spec section 3, the look of a row; `features/ambre-spec-murmure-reactions.md` | `ambre_murmure::ui::paint::painter::tests::the_reactions_paint_as_chips_under_the_body` -- one framed pill each, the most chosen first, the member's own in the accent; `ambre_murmure::ui::view::state::tests::a_click_on_a_chip_adds_or_takes_away_the_members_reaction` -- a click on each pill reaches its emoji | none | verified |
| `MURMURE-742` | `OBS` | A root MUST show its thread as a summary: the faces of its latest repliers other than the member, its reply count, the last replier and how long ago. | this spec section 3, the look of a row; `MURMURE-106` | `ambre_murmure::logic::thread_tests::the_root_reads_its_latest_repliers_and_the_time_of_the_last_reply` -- the head names each replier once, the latest first, and the time of the latest reply; `ambre_murmure::ui::paint::painter::look_tests::a_root_shows_its_repliers_its_count_and_its_last_reply` -- the faces but the member's, the count in the accent, the last replier and the age | none | verified |
| `MURMURE-743` | `OBS` | A mention of a member MUST show as a chip in the mention ink. | this spec section 3, the look of a row; `MURMURE-098` | `ambre_murmure::ui::paint::painter::look_tests::a_mention_paints_as_a_chip_in_the_mention_ink` -- the name paints in the mention ink on a ground of a faint tint of it | none | verified |
| `MURMURE-744` | `OBS` | Inline code MUST show in the mono family on a framed chip. | this spec section 3, the look of a row; `MURMURE-565` | `ambre_murmure::ui::paint::painter::tests::a_sent_body_draws_each_of_its_marks` -- inline code shapes in the mono family, on a chip framed by the line, under its words | none | verified |
| `MURMURE-934` | `OBS` | A row MUST show inside the height of the list alone, never through the composer, a banner or the call over it. | this spec section 3, the look of a row; `CANVAS-114` | `ambre_murmure::ui::view::state::tests::a_row_paints_inside_the_list_alone` -- the clip of a channel under a banner and of a thread, with the composer painted past it; `ambre_belt::murmure::tests::pasted_files::a_tall_picture_ends_at_the_composer` -- browser tier: a tall picture of a channel and of the root of a thread | none | verified |

* **Budget.** the frame budget of `ambre-spec-budgets.md section 2` holds the scroll, and the
  memory rows of section 6 hold the loaded segments.
* **Boundary.** none: the list paints what the engine decrypted, and holds no key. A band shows
  only what `meta` already tells every member: the span of a segment.
* **Verification.** 57 `verified`, 1 `unimplemented`. The host tier holds the order, the groups, the
  words and the paint of the rows and the bands. It holds the scroll, the jumps, the focus and the
  thread's list too, the actions of a message and the selection. The browser tier holds each canvas,
  the finger, the local time and the live region. It holds the menu's listener, the dialog of a
  delete and the copy event too.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | Alice sees | Test |
|---|---|---|---|
| reads the bottom of the channel | posts | Bob's message scrolls into view (`MURMURE-189`) | `ambre_murmure::ui::view::state::tests::a_new_message_scrolls_into_view_at_the_bottom` |
| reads last week, higher up | posts | the list stays where she reads (`MURMURE-190`) | `ambre_murmure::ui::view::state::tests::a_new_message_leaves_a_reader_higher_up_in_place` |
| scrolls past the oldest loaded message | -- | older messages appear above, and nothing on screen jumps (`MURMURE-192`) | `ambre_murmure::ui::view::state::tests::the_oldest_row_asks_for_the_segment_before_and_its_rows_move_nothing` |
| reads higher up, then presses End or the control | posts | Bob's message at the bottom, read once shown (`MURMURE-505`, `MURMURE-506`) | `ambre_murmure::ui::view::state::tests::a_jump_marks_read_only_what_it_showed` |
| presses Up, then Down, with a screen reader | -- | a ring on each message in turn, read with its author and its time (`MURMURE-205`, `MURMURE-207`) | `ambre_murmure::ui::view::state::tests::up_and_down_move_the_focus_and_say_each_message` |
| reads the bottom with a screen reader | posts | Bob's message is read out, and her focus stays put (`MURMURE-208`, `MURMURE-209`) | `ambre_murmure::ui::view::state::tests::a_new_message_is_said_at_the_bottom_and_leaves_the_focus` |
| posts three messages within a minute | -- | one header over the three (`MURMURE-183`) | none |
| opens a channel on a new phone, before its keys arrive | -- | one band per unreadable segment, with its dates, its cause and how to try again (`MURMURE-218`) | none |
| joins a channel invited without history | -- | the boundary at the top, and no error (`MURMURE-219`) | none |

---

## 3. MODEL

**CRDT containers.** none of its own: the list reads the messages of the loaded segments through
the engine.

**The order.** `meta` alone orders the segments (`MURMURE-958`). The engine tells the list before
the messages it places, and again when it changes. The time of a message is the clock of its author.

**Virtualized in one dimension.** The list keeps the height of each message it measured, and paints
the messages that cross the viewport plus a margin. The scroll anchor is a message, not a pixel
offset, so a load above keeps the anchor in place (`MURMURE-192`).

```rust
// ambre-murmure/src/ui/view/state.rs: where the list of a region rests
#[derive(Debug, Clone, Copy, PartialEq)]
enum Rest {
    Latest,                                // on the latest row: a new message scrolls into view
    Row { key: RowKey, anchor_y: Px<View> }, // a row at a height, which loads leave in place
}
pub enum RowKey { Message(Id<Message>), Band(Id<Segment>) }
```

**Canvas and DOM.** The messages are canvas content, shaped by the text pipeline every application
uses (`ambre-spec-ui.md section 2`). An image and an animated GIF are painted in place
(`features/ambre-spec-murmure-attachments.md`). The fonts, the colour emoji and the decoded images
come from `ambre-spec-render-assets.md`. The list paints through the drawing surface of
`ambre-spec-drawing-surface.md`, inside the frame loop of `ambre-spec-frame.md`.

**One list, in every place a message shows.** A channel, a thread and the second pane of a split
view each show one list (`MURMURE-420`). Each list is a canvas of its own, in its own cell of the
chrome layout (`MURMURE-421`). A list owns its scroll, its hit-test and its repaint plan. A closed
list costs nothing. The DOM around a list holds its header and its controls, never a message.

**The scroll.** The list takes its pan, its flick, its wheel momentum and its edge scroll from
`ambre-spec-kinetic-scroll.md` (`MURMURE-417`). The list owns step 4 of that model alone: it moves
its anchor by the distance of each tick. A page key steps it by a viewport (`MURMURE-504`), and
End or the control over the list rests it on the latest message (`MURMURE-505`).

**The look of a row.** The list follows the mockup of the Murmure calls, in the research folder.
Short of a viewport, the rows start at its top (`MURMURE-747`).

A row that opens a group shows a square of the
author's initials on the author's peer colour, `PRESENCE-006` (`MURMURE-748`). The page
names the day of each message in the reader's zone. A divider reads that day above its first
message: `Today`, `Yesterday` or the date (`MURMURE-749`). The unread separator reads `New`, in
the mention ink of the design tokens (`MURMURE-750`).

The renderer draws a picture and a text over every fill, the band of the composer included. So the
list paints under a clip of its own height, and a row that crosses its edge is cut there
(`MURMURE-934`).

The decorations under a body read the same message and add no state:

| Element | Look |
|---|---|
| reaction | a pill, the emoji and the count; the accent when the member is among its members; the most chosen first (`MURMURE-751`) |
| thread | the faces of up to three repliers, newest first, the member aside; the count in the accent; the last replier and how long ago (`MURMURE-742`) |
| mention | a chip in the mention ink on a faint tint of it (`MURMURE-743`) |
| inline code | the mono family on a framed chip of the sunken tint (`MURMURE-744`) |

**The time of a message.** The `ts` of a message is Unix milliseconds. The list formats it in the
language and the time zone of the reader (`MURMURE-418`). A channel carries no locale: two members
in two countries read one message at two local times.

**The actions of a message.** Each action is a command of the table of `ambre-spec-commands.md`,
with its label, its icon and its chord where it has one (`MURMURE-419`). The hover bar, the context
menu, the long press and the palette read the same description. A long press is a press held
inside the tap slop of `ambre-spec-kinetic-scroll.md`, past the delay of the platform.

A right-click or a long press hands the page the message under it. The page opens the shared
floating menu at that point (`MURMURE-422`, `MURMURE-423`). The menu lists the actions the
message offers now: reply, mark unread, copy text, edit and delete. The keyboard opens the same menu on
the focused message (`MURMURE-511`). The focus names its message, not a place on screen. A
message that lands above it between a paint and the key moves no target (`MURMURE-590`).

**The hover bar.** A pointer that rests on a message for 120 ms shows its main actions in a bar
(`MURMURE-935`). They are react, reply in thread, and edit on a message of the member. A last button
opens the menu of the message (`MURMURE-940`). The focused message shows the same bar.

The page lays the bar over the canvas, as it lays the controls of the composer. So its buttons carry
their names and their tooltips, and no frame of the list paints for it. It is one element, which moves
from message to message and between the channel and the thread. The view hands it a change alone.

Its foot meets the top of the body, so it covers no text of its message (`MURMURE-936`). It then
lies over the header line, or over the end of the line above a grouped message. A pointer on its way
to that line meets no bar, since it has not rested (`MURMURE-937`). With no room above, the bar hangs
under the row.

The bar leaves as soon as the list moves, and comes back once it rests (`MURMURE-938`). A turn of the
wheel over the bar moves the list under it. A touch screen shows no bar: the long press stays the way
to the actions. Its buttons are no stop of the Tab key, since the keys open the menu on the focused
message (`MURMURE-511`).

A delete takes the message from every member, and no edit brings it back. So the action sends
nothing: it opens a dialog, and only its Delete button sends the deletion (`MURMURE-512`). The
dialog opens on Cancel, and Cancel, Escape or the backdrop send nothing. The view stamps the
deletion, since the Logic thread reads no clock.

| Command | Offered on |
|---|---|
| react, reply, copy link, pin, bookmark, mark unread | every message the member can read |
| edit, delete | a message of the member |
| remove | a message of another member, for a moderator |
| copy text | a message with text |

**Selection.** A mouse drag across the list selects text (`MURMURE-425`). The text is read-only,
so a selection has two ends and no caret, and the editor core of `ambre-spec-text-editor.md` is
not driven. Each end is a row and a byte of the body it paints. Input records the press and the
drag point; the paint resolves them on the shaped body, as an editing action is resolved
(`CANVAS-036`). The layout's own cursor and selection geometry give the byte and the tint.

A drag past an edge scrolls the list by how far it passed. On a touch screen a drag scrolls, so
the copy text action takes the whole message.

A copy writes the `text/plain` mirror (`MURMURE-426`). The mirror puts each message under its
author and its time. A band, a notice, a deleted message and the edited mark add nothing.

**A screen reader** reaches the list through the mirror of `ambre-spec-accessibility.md section 2`:
the live region carries the focused message, with its author and its time (`MURMURE-207`). Up and
Down move a ring from one message to the next, and the list scrolls to keep it in view
(`MURMURE-205`). The first press starts from the last message on screen. A new message at the
bottom is announced there too, politely, and the focus stays put (`MURMURE-209`).

The control back to the latest message is painted. So its words are said each time it shows, with
End, the key that answers it (`MURMURE-509`). The view holds only a closure that writes the live
region, never the element that takes the focus. The thread's canvas takes these keys in its own
region, and keeps a key it took from the channel (`MURMURE-510`). It is an application to assistive
technology, so a screen reader hands it the arrows rather than reading the page with them.

**A segment that cannot be opened** keeps its place. Its entry in the `segments` list of `meta`
gives its start, and the next entry its end. So the band says which messages it stands for. The
Sync worker tells a missing key from a failure that may clear (`SYNC-173`). The engine names the
cause; the list names the remedy.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreadable {
    KeyNotReceived,         // the key chain did not reach the key of this segment
    BeforeHistoryBoundary,  // the member was invited without this history
    Damaged,                // the key it names is held, and the segment does not open
}
```

| Cause | The band says | Remedy |
|---|---|---|
| `KeyNotReceived` | the keys for these messages have not reached this device | retry, which fetches the key chain again from the relay |
| `BeforeHistoryBoundary` | the history before this date was not shared with you | none: the band is the start of the channel |
| `Damaged` | these messages could not be verified | retry, which fetches the segment again from the relay |

A click, a tap or Enter on a band applies its remedy (`MURMURE-513`). The Sync worker walks the
key chain again at each open, so one new open serves a missing key and damaged bytes alike. A
final segment loads in place, and its messages replace the band. The closing segment has no place
to load into, so the channel opens anew from its local copies (`MURMURE-514`).

A bare "unable to decrypt" names no cause and no remedy, so no band shows it (`MURMURE-218`).
A band is one row of the list, whatever the segment holds, so scrolling goes on past it
(`MURMURE-221`).

**Code.** `ambre_murmure::list` folds the events into one list per channel and per thread, and
`ambre_murmure::paint` lays out and paints the rows a viewport reaches. `ambre_murmure::view` binds
both to each region, and `ambre_app::host::murmure` hands it the pane, the names and the time.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the wheel, a finger or a key | the list scrolls, and coasts after a flick (`MURMURE-417`, `MURMURE-504`) |
| the pointer at rest on a message, or the focus on it | its main actions, in a bar over the message (`MURMURE-935`) |
| a right-click on a message | every action of the message, in the floating menu (`MURMURE-422`) |
| a long press on a message, on a touch screen | every action of the message, in the floating menu (`MURMURE-423`) |
| a mouse drag across the text | a selection, and the list scrolls when the drag reaches an edge (`MURMURE-425`) |
| the copy chord over a selection | the text on the clipboard, each message under its author and its time (`MURMURE-426`) |
| a band of unreadable messages | its cause and its remedy, read out to a screen reader as one row (`MURMURE-513`) |

| Element | Behaviour |
|---|---|
| the new-messages separator | shown once, at the first unread message (`MURMURE-184`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| Messages on the canvas | a DOM list | a DOM node per message breaks the frame budget on a channel of years, and the other applications already paint their content on the canvas |
| Messages of a thread in the canvas list | a DOM thread panel | two renderers of one message drift, and each feature of a message would be written twice |
| One canvas per list | one canvas for every list, cut into views | a canvas per cell keeps the chrome layout whole, and gives each list its own scroll and hit-test |
| Text selection drawn by the list | a transparent DOM text layer over the list | two layouts of one text drift apart, and the layer costs the DOM node per message the canvas avoids |
| One bar of the page over the canvas | a bar painted on each row | a painted button has no name for a screen reader and no tooltip, and it repaints the list at each move |
| A message as the scroll anchor | a pixel offset | a load above shifts every offset, and the reader loses the line |
| A band per unreadable segment | one line per message that did not decrypt | the whole segment shares one key, so one cause covers it, and a thousand identical lines bury the readable ones |
| A band that names cause and remedy | a bare "unable to decrypt" | Element users rank that state among their main complaints: it says nothing they can act on |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A closing segment is asked again by a new opening.** The channel closes and opens, so its
  watchers and its typing go and come back. A retry in place waits for the
  `Retrying a closing segment in place` Story (`ambre-roadmap.md` E5).
* **Only six actions are built.** Reply, react, mark unread, copy text, edit and delete.
  Pin and bookmark wait for the `Pin, bookmark and copy link` Story (`ambre-roadmap.md` E5).
  Remove waits for the `Moderation` Story (`ambre-roadmap.md` E5).
* **A copy carries no private type.** The mirror alone reaches the clipboard, so a paste drops the
  mentions. The type waits for the
  `A copied quote that pastes back with its mentions` Story (`ambre-roadmap.md` E5).
* **The bar holds no recent emoji.** The picker keeps none, so a reaction from the bar opens it.
* **The bar of a message in a tall row may not show.** With its header and its foot off screen, no
  place is free of its text. The right-click opens the same actions.
* **A message command in the palette does nothing.** The palette lists it with no message to act
  on, so running it there leaves everything as it was.
* **Only the focused message reaches a screen reader.** The list is not mirrored whole, by the rule
  of `ambre-spec-accessibility.md section 2`, so a reader moves through it message by message.
