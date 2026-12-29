# AMBRE -- FEATURE: THE MURMURE COMPOSER
**Type:** Vertical (feature)

> The field where a member writes. It takes light Markdown as it is typed, mentions and emoji, with
> no toolbar in the way. Enter sends, and each channel keeps its own draft.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `MURMURE`, shared with
`ambre-spec-murmure-schema.md` and every feature of this application.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-193` | `INV` | The composer MUST hold its marks as a layer over the inline editor of the canvas, restricted to the Murmure mark set. | this spec section 3; `CANVAS-076` | `ambre_murmure::ui::view::state::tests::a_chord_puts_its_style_on_the_selection` -- a style is a mark over the draft, and the message sent carries it | none | verified |
| `MURMURE-194` | `INV` | The Murmure mark set MUST be bold, italic, strikethrough, inline code, code block, link, list, quote and mention. | this spec section 3; `MURMURE-008` | `ambre_murmure::logic::style_tests::a_block_mark_travels_with_the_body` -- a code block, a quote and a list are marks a second peer reads, each under its key, and text at a block's edge stays out; `ambre_murmure::logic::style_tests::a_style_is_a_mark_on_the_body_that_travels_with_it` -- and the inline styles | none | verified |
| `MURMURE-867` | `INV` | A message body MUST carry a strikethrough mark that a second peer reads. | this spec section 3; `MURMURE-194` | `ambre_murmure::logic::style_tests::a_strikethrough_is_a_mark_a_second_peer_reads` -- the mark sits under its own key, and a second peer reads it from the delta; `ambre_murmure::ui::paint::painter::tests::a_sent_strikethrough_draws_a_rule_through_its_words` -- the list draws one rule through the struck words | none | verified |
| `MURMURE-561` | `INV` | A link MUST hold an `http` or `https` address: the engine refuses another one, and reads one stored as text. | this spec section 3; `MURMURE-562` | `ambre_murmure::logic::style_tests::a_style_outside_the_body_or_a_bad_link_is_refused` -- a send, an edit and a reply with another scheme are refused; `::a_link_to_another_scheme_reads_as_text` -- a stored `javascript:` link reads as text | none | verified |
| `MURMURE-562` | `INV` | Each style MUST be a mark on the body beside the mentions, carried through an edit, an amendment, a fold and a relocation. | this spec section 3; `ambre-spec-murmure-schema.md` | `ambre_murmure::logic::style_tests::a_style_is_a_mark_on_the_body_that_travels_with_it` -- each style is a mark a second peer reads; `::runs_of_one_style_read_as_one` -- touching runs read as one; `::an_edit_rewrites_the_styles_of_the_body` -- an edit replaces them; `ambre_murmure::logic::amending_tests::a_member_reads_the_amendments_over_the_segment` -- an amendment carries them; `ambre_murmure::logic::amending_tests::a_change_refused_by_the_lock_is_replayed` -- and its replay; `ambre_murmure::logic::folding_tests::the_lease_holder_folds_the_amendments_into_the_segment` -- a fold keeps them; `ambre_murmure::logic::closing_tests::a_message_refused_by_the_lock_moves_to_the_active_segment` -- a relocated message keeps them; `ambre_murmure::ui::view::state::tests::an_edit_of_the_styles_alone_is_sent` -- an edit of the styles alone is sent | none | verified |
| `MURMURE-564` | `OBS` | The composer MUST draw each style of its draft as it is typed. | this spec section 3; `MURMURE-193` | `ambre_murmure::ui::view::state::tests::the_field_draws_each_mark_as_it_is_typed` -- markers typed past a wide char give a bold span, a code span on its tint and an underlined link, each at its byte range, and a draft with no mark draws none; `ambre_murmure::ui::view::state::tests::a_block_marker_becomes_its_mark_and_the_field_draws_it` -- a quote's rule and a list's dot in the margin, a code block in the code face on its tint | none | verified |
| `MURMURE-570` | `OBS` | A quote and a list MUST draw their lines past their margin mark, in the composer and in the list. | this spec section 3; `MURMURE-564`; `MURMURE-565` | `ambre_murmure::ui::view::state::tests::the_field_draws_a_blocks_lines_past_its_margin_mark` -- a wrapped quote's lines start past its indent and the plain line after it at the edge; `ambre_murmure::ui::paint::painter::tests::a_sent_block_draws_its_lines_past_its_margin_mark` -- the same for a sent quote and list | none | verified |
| `MURMURE-195` | `INV` | A draft MUST be kept per channel while the user moves between channels. | this spec section 3 | `ambre_murmure::ui::view::state::tests::each_channel_keeps_its_own_draft` -- a draft typed in one channel is there when the user comes back from another | none | verified |
| `MURMURE-863` | `OBS` | Given a send the relay refused on the cap, a banner above the composer MUST say that the message is not sent and whose storage is full: the user's, or that of the owner of the document the relay refused, and the composer MUST frame the held draft in the danger colour and read Retry in place of Send until a send leaves the channel. | this spec section 3, a send over the cap; `1-Foundations/ambre-spec-shell.md`, `CHROME-483` | `ambre_app::shell::murmure_regions::a_send_the_cap_refused_lays_its_banner_and_send_reads_retry` -- an alert names the user's full storage with Free space, ends over the frame, Send reads Retry, and a send takes both away; `ambre_murmure::ui::view::tests::a_draft_the_cap_sent_back_returns_to_the_composer_and_leaves_on_retry` -- the band leaves the banner its room, the frame strokes in the danger colour, and Enter ends the hold | none | verified |
| `MURMURE-525` | `INV` | A draft MUST be kept per thread, apart from the draft of its channel. | this spec section 3; `MURMURE-195` | `ambre_murmure::ui::view::state::tests::a_thread_keeps_its_own_draft_apart_from_the_channels` -- the thread's draft is not the channel's, and another thread opens on an empty one | none | verified |
| `MURMURE-530` | `INV` | A thread's draft MUST survive the thread closing and opening again. | this spec section 3; `MURMURE-525` | `ambre_murmure::ui::view::state::tests::a_threads_draft_survives_the_thread_closing` -- the region dropped and built again shows the draft, and the field does not take the keys | none | verified |
| `MURMURE-196` | `OBS` | The composer MUST show no permanent formatting toolbar. | this spec section 3 | `ambre_murmure::ui::view::state::tests::the_band_holds_a_rounded_frame_and_no_toolbar` -- the band paints its fill and one rounded frame, and no button and no toolbar, under a list cut to the band's top | none | verified |
| `MURMURE-210` | `INV` | A draft MUST survive a reload of the page. | this spec section 3; `ambre-spec-launcher.md` | `ambre_murmure::ui::view::state::tests::a_draft_comes_back_after_a_reload` -- a page typed into, then a page built over the same rows, shows the draft with its marks and takes no focus; `ambre_murmure::ui::drafts::tests::a_reload_reads_back_the_users_rows`; `::a_row_keeps_the_draft_whole` | none | verified |
| `MURMURE-211` | `INV` | A draft MUST NOT leave the device before it is sent. | this spec section 3; `ZK-007` | `ambre_murmure::ui::view::state::tests::a_draft_comes_back_after_a_reload` -- no command the page sends while the draft is typed carries its text | none | verified |
| `MURMURE-214` | `INV` | Eviction from the local store MUST NOT drop a draft. | this spec section 3; `RESID-009` | `ambre_logic::persistence::store::wasm_tests::drafts_outlive_an_eviction` -- wasm tier, a real browser database: drafts sit in a store of their own, which an eviction of documents leaves whole | none | verified |
| `MURMURE-430` | `INV` | The composer MUST be canvas content, fed by the shared input pipe. | this spec section 3; `UI-THREAD-014`; `ambre-spec-text-input.md` | `ambre_murmure::ui::view::state::tests::the_composer_takes_the_pipe_until_escape` -- a press in the band focuses the pipe, and its text and keys reach the draft, never the list, until Escape; `ambre_murmure::ui::view::state::tests::paste_copy_and_cut_go_through_the_draft` -- a paste lands in the draft, and a copy or a cut reads its selection; `ambre_murmure::ui::view::state::tests::a_tap_in_the_band_focuses_the_composer` -- a tap focuses the pipe, and a press in the list takes the focus back | none | verified |
| `MURMURE-431` | `INV` | A formatting chord of the composer MUST take the chord Prose binds to the same mark, and put the mark on the selection or take it off. | this spec section 3; `UI-THREAD-019` | `ambre_murmure::ui::markers::tests::a_chord_names_its_style` -- `b`, `i`, `e` and `Shift+X` name bold, italic, code and strikethrough; `::a_chord_puts_a_style_on_or_takes_it_off` -- a chord takes off a mark covering the whole selection; `ambre_murmure::ui::view::state::tests::a_chord_puts_its_style_on_the_selection` -- the chord reaches the draft, and none changes an empty selection; `ambre_app::shell::murmure_regions::a_style_takes_the_chord_prose_binds_to_its_mark` -- each chord is the one Prose binds | none | verified |
| `MURMURE-432` | `OBS` | A selection in the composer MUST show the Prose format bar, with the Murmure marks alone. | this spec section 3; `MURMURE-194`; `CHROME-105` | `ambre_murmure::ui::view::state::tests::a_selection_shows_the_format_bar_and_a_press_toggles_its_style` -- a selection hands the bar over, a press on its own region's bar toggles the style, and the bar leaves with the selection; `ambre_murmure::ui::markers::tests::a_control_shows_how_much_of_the_selection_its_style_covers` -- the pressed state of each control; `ambre_murmure::tests::chrome_relay::the_format_bar_shows_the_murmure_marks_and_a_press_toggles_one` -- the DOM belt, one region's press and close; `ambre_app::shell::murmure_regions::the_format_bar_shows_the_prose_controls_of_the_murmure_marks` -- each control is Prose's, in Prose's order | none | verified |
| `MURMURE-544` | `OBS` | The box of a thread's composer MUST name Alt+Enter after its words at the desktop width, where the row of the controls leaves it room, and never below that width. | this spec section 3; `MURMURE-534`; `CHROME-057`; `MURMURE-801` | `ambre_murmure::ui::view::state::tests::the_box_names_its_chord_at_the_desktop_width_only` -- a region 300 pixels wide leaves no room at the desktop width, and at 600 pixels the desktop width adds one run of the chord's glyphs, and a narrow window drops it; `ambre_app::shell::murmure_regions::the_canvas_reads_the_desktop_width_as_the_stylesheet_does` -- the host reads a desktop at 1025 pixels and not at 1024, where the stylesheet shows and hides a chord | none | verified |
| `MURMURE-853` | `OBS` | At the desktop width, the words of the box MUST wrap onto a second line before the row drops the chord, and never onto a third. | this spec section 3, the box of a thread; `MURMURE-544` | `ambre_murmure::ui::view::state::tests::the_box_wraps_its_words_before_it_drops_its_chord` -- a region 359 pixels wide draws the words on two lines and the chord after them, its narrow width one line and no chord, and a region 310 pixels wide no chord | none | verified |
| `MURMURE-854` | `OBS` | The chord of the box MUST read in a keycap: on the surface, under the strong line, in the muted ink of the words. | this spec section 3, the box of a thread; `MURMURE-544` | `ambre_murmure::ui::view::state::tests::the_chord_reads_in_a_keycap` -- one fill in the strong line under the chord, the words and the chord in one ink, and no keycap below the desktop width | none | verified |
| `MURMURE-874` | `OBS` | At the desktop width, a row too narrow for the chord beside the words MUST set the words on one line and the chord on the line under them. | this spec section 3, the box of a thread; `MURMURE-544`; `MURMURE-853` | `ambre_murmure::ui::view::state::tests::the_box_of_a_thread_in_the_panel_shows_its_chord` -- a region 329 pixels wide, the panel of a desktop inside its border, draws the words in one run and the chord after them in a keycap | none | verified |
| `MURMURE-787` | `OBS` | The composer of a channel MUST draw its field in a rounded frame that reads `Message` and the name of the channel while the draft is empty. | this spec section 3, the frame | `ambre_murmure::ui::composer::state::tests::an_empty_channel_reads_message_and_its_name` -- a public and a private name, in English and in French; `ambre_murmure::ui::view::state::tests::the_band_holds_a_rounded_frame_and_no_toolbar` -- one rounded frame on the surface ink under the strong line, and the hint in the faint ink | none | verified |
| `MURMURE-788` | `OBS` | Under its field, the composer of a channel MUST show the attach, emoji and mention controls, and the send control at the right end. | this spec section 3, the frame; `MURMURE-196` | `ambre_app::shell::murmure_regions::the_composer_controls_name_themselves_and_reach_their_pickers` -- wasm tier: attach, emoji, mention, then send at the right end, over the foot of the frame | none | verified |
| `MURMURE-789` | `INV` | Each control of the composer MUST carry an accessible name and take the keyboard focus. | this spec section 3, the frame; `1-Foundations/ambre-spec-accessibility.md section 2` (`CHROME-022`) | `ambre_app::shell::murmure_regions::the_composer_controls_name_themselves_and_reach_their_pickers` -- wasm tier: each control is a button with its name that takes the focus | none | verified |

### 1.2 Type Markdown

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-197` | `POST` | An inline Markdown marker MUST become its mark as soon as it closes. | this spec section 3 | `ambre_murmure::ui::markers::tests::each_marker_becomes_its_mark_as_it_closes` -- bold, italic, code and a link, each with its chars out; `::a_marker_that_holds_no_text_or_no_address_stays_text` -- an empty marker stays text; `ambre_murmure::ui::view::state::tests::a_closed_marker_becomes_its_mark_and_an_undo_gives_it_back` -- the draft takes the mark, one undo gives the chars back, and a marker closed in the frame of Enter is sent as its mark | none | verified |
| `MURMURE-198` | `FRAME` | A marker typed inside code MUST stay text. | this spec section 3 | `ambre_murmure::ui::markers::tests::a_marker_typed_in_code_stays_text` -- a marker touching code closes nothing; `ambre_murmure::ui::view::state::tests::a_marker_typed_in_code_stays_text` -- the asterisks stay in the code span of the draft; `ambre_murmure::ui::markers::tests::a_block_marker_typed_in_a_code_block_stays_text` -- a block marker in code or under an open fence stays text | none | verified |
| `MURMURE-563` | `POST` | A block marker at the start of a line MUST become its mark as soon as it closes. | this spec section 3; `MURMURE-194` | `ambre_murmure::ui::markers::tests::each_block_marker_becomes_its_mark_as_it_closes` -- a quote and a list item on their line break or the send, a code block on its fence; `::a_block_marker_that_holds_no_text_stays_text` -- an empty or misplaced marker stays text; `::a_block_marker_typed_in_a_code_block_stays_text` -- and one in code or under an open fence; `ambre_murmure::ui::view::state::tests::a_block_marker_becomes_its_mark_and_the_field_draws_it` -- the draft takes each mark as typed, and the send closes the last line | none | verified |

### 1.3 Send

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-199` | `POST` | Enter MUST send the draft as a message. | this spec section 3; `features/ambre-spec-murmure-messages.md` | `ambre_murmure::ui::view::state::tests::enter_sends_the_draft_and_shift_enter_breaks_the_line` -- Enter sends the draft's text at the user's wall clock, and the draft is gone | none | verified |
| `MURMURE-200` | `POST` | Shift+Enter MUST insert a line break. | this spec section 3 | `ambre_murmure::ui::view::state::tests::enter_sends_the_draft_and_shift_enter_breaks_the_line` -- Shift+Enter puts a line break in the draft and sends nothing | none | verified |
| `MURMURE-960` | `POST` | What the member types after Enter MUST open the next draft, even before the page paints the send. | this spec section 3; `MURMURE-199` | `ambre_murmure::ui::view::state::tests::letters_typed_before_the_send_paints_open_the_next_draft` -- three texts and two Enters in one frame leave two messages and a draft, each with its own letters; `::a_paste_and_a_composition_before_the_send_paints_open_the_next_draft` -- they wait too, and Enter under a composition sends nothing; `::letters_typed_after_a_refused_send_join_the_draft_that_stays` -- a blank draft keeps what follows; `::send_pressed_before_the_send_paints_sends_the_next_draft`; `::a_cut_before_the_send_paints_leaves_the_message_whole`; `::escape_before_the_send_paints_leaves_the_composer`; `::letters_typed_after_enter_go_with_a_lost_channel`; `::a_key_before_the_send_paints_is_taken_as_any_other` -- each key is taken, or left to the page, as at any other time | none | verified |
| `MURMURE-201` | `FAIL` | Given an empty draft, Enter MUST send nothing. | this spec section 3 | `ambre_murmure::ui::view::state::tests::an_empty_or_blank_draft_sends_nothing` -- an empty draft, and one of white space alone, send nothing and stay | none | verified |
| `MURMURE-212` | `POST` | Sending a message MUST delete its stored draft. | this spec section 3 | `ambre_murmure::ui::view::state::tests::a_sent_draft_leaves_the_store` -- Enter sends, and the row is gone; `ambre_murmure::ui::drafts::tests::a_change_writes_its_row_and_a_send_deletes_it` | none | verified |
| `MURMURE-202` | `FRAME` | Sending MUST NOT clear the draft of another channel. | this spec section 3 | `ambre_murmure::ui::view::state::tests::each_channel_keeps_its_own_draft` -- a send in one channel leaves the draft of the other as it was, unsent | none | verified |
| `MURMURE-523` | `POST` | Enter in the composer of a thread MUST send the draft as a reply to the thread's root. | this spec section 3; `features/ambre-spec-murmure-threads.md` | `ambre_murmure::ui::view::state::tests::enter_in_a_thread_sends_a_reply_to_its_root` -- the thread shows a composer, and Enter sends a reply to the root at the user's wall clock and posts nothing in the channel | none | verified |
| `MURMURE-524` | `FRAME` | Sending a reply MUST NOT clear the draft of the channel. | this spec section 3; `MURMURE-202` | `ambre_murmure::ui::view::state::tests::a_thread_keeps_its_own_draft_apart_from_the_channels` -- a reply sent leaves the channel's draft as it was | none | verified |
| `MURMURE-531` | `POST` | With the box under the thread's composer checked, Enter MUST send the reply to the channel as well, then uncheck the box. | this spec section 3; `MURMURE-109` | `ambre_murmure::ui::view::state::tests::the_box_sends_the_reply_to_the_channel_too_once` -- a press checks it and keeps the keys in the field, one reply asks for the copy, and the next one does not; `::a_tap_on_the_box_checks_it` -- a tap checks it and a second one unchecks it | none | verified |
| `MURMURE-534` | `POST` | Alt+Enter in the composer of a thread MUST check the box or uncheck it, and send nothing. | this spec section 3; this spec section 5; `MURMURE-531` | `ambre_murmure::ui::view::state::tests::alt_enter_turns_the_box` -- the chord checks the box and sends nothing, Enter then sends the copy, and two chords leave it unchecked; `::alt_enter_in_a_channel_sends` -- a channel's composer has no box, so the chord sends | none | verified |
| `MURMURE-535` | `POST` | A turn of the box by a key MUST be announced with its new state. | this spec section 3; `MURMURE-534` | `ambre_murmure::ui::view::state::tests::a_turn_of_the_box_by_a_key_is_said` -- two chords announce the box checked, then unchecked | none | verified |
| `MURMURE-862` | `FAIL` | Given a message the relay refused on the cap, the composer of its channel MUST get the draft back with its files, unsent, once it holds no draft typed since. | this spec section 3, a send over the cap; `1-Foundations/ambre-spec-server.md`, `SRV-384`; `MURMURE-868`; `MURMURE-212` | `ambre_murmure::ui::view::tests::a_draft_the_cap_sent_back_returns_to_the_composer_and_leaves_on_retry` -- a draft typed since stays, and the one given back takes the emptied composer; `ambre_logic::channels::tests::messages_the_cap_refused_come_back_as_one_draft_and_retry_sends_it` -- the refused messages reach the view as one held draft | none | verified |
| `MURMURE-868` | `FAIL` | Given messages of the active segment the relay refused on the cap, the channel MUST take every operation of this client from the first refused out of the segment, give the messages back to the composer as one draft in segment order, one line apart, with their mentions, styles and files, write their edits and deletes of older messages again ahead of the next send, and leave another document of the channel held by the Sync worker. | this spec section 3, a send over the cap; `1-Foundations/ambre-spec-sync.md`, `SYNC-338`, `SYNC-340` | `ambre_logic::channels::tests::messages_the_cap_refused_come_back_as_one_draft_and_retry_sends_it` -- two refused messages leave the segment and come back as `one` and `two` on two lines, and the retry leaves as one delta; `ambre_logic::channels::tests::an_edit_the_cap_refused_leaves_with_the_next_send_and_other_documents_stay_held` -- a refused edit leaves before the next message, and another document is reported held; `ambre_murmure::ui::list::tests::messages_the_cap_sent_back_leave_the_list_as_one_draft` -- the list drops them, and a mention lands on its words; `ambre_murmure::logic::closing_tests::a_send_the_storage_cap_refuses_comes_back_to_its_author` -- the refused send leaves the channel and comes back as a draft | none | verified |

### 1.4 Edit a message

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-203` | `POST` | Editing MUST load the message into the composer and send an edit, never a new message. | this spec section 3; `MURMURE-084` | `ambre_murmure::ui::view::state::tests::an_edit_loads_the_message_and_sends_an_edit_never_a_new_one` -- the message loads, Enter sends an edit of it and no message, and a blank or unchanged edit sends nothing; `ambre_murmure::ui::composer::state::tests::an_edit_keeps_the_mentions_it_leaves_whole` -- the mentions the edit leaves whole stay; `ambre_murmure::ui::commands::registry::tests::only_the_author_edits_a_message_or_a_reply` -- only the author is offered the action; `ambre_murmure::tests::chrome_relay::an_edit_is_handed_to_the_region_and_sends_nothing` -- the action hands the message to the region once | none | verified |
| `MURMURE-204` | `FRAME` | Cancelling an edit MUST NOT change the message. | this spec section 3 | `ambre_murmure::ui::view::state::tests::escape_cancels_an_edit_and_leaves_the_message` -- Escape ends the edit and sends nothing | none | verified |
| `MURMURE-259` | `FRAME` | Editing a message MUST NOT drop the draft of the channel: the draft MUST return once the edit is sent or cancelled. | this spec section 3; `MURMURE-195` | `ambre_murmure::ui::view::state::tests::an_edit_loads_the_message_and_sends_an_edit_never_a_new_one` -- the draft returns once the edit is sent; `ambre_murmure::ui::view::state::tests::escape_cancels_an_edit_and_leaves_the_message` -- and once it is cancelled | none | verified |
| `MURMURE-526` | `POST` | The edit action on an own reply MUST load it into the composer of its thread. | this spec section 3; `MURMURE-203` | `ambre_murmure::ui::view::state::tests::the_edit_of_a_reply_loads_the_threads_composer` -- the channel leaves the edit, the thread's composer loads it and takes the keys, and Enter sends an edit of the reply; `ambre_murmure::ui::commands::registry::tests::only_the_author_edits_a_message_or_a_reply` -- a reply offers the action to its author; `ambre_murmure::tests::chrome_relay::an_edit_is_handed_to_the_region_and_sends_nothing` -- a reply goes to the thread's region alone | none | verified |

### 1.5 Lose access to a channel, or sign out

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-215` | `POST` | Losing access to a channel MUST delete its stored draft. | this spec section 3; `SYNC-109` | `ambre_murmure::tests::chrome_relay::a_lost_channel_and_a_sign_out_take_their_drafts` -- a leave, and a channel left or deleted in its space, each take the draft of their channel and of its threads, and a failed open takes none; `ambre_murmure::ui::view::state::tests::a_lost_channel_takes_its_draft_from_the_composer` -- a composer holding the draft writes nothing back | none | verified |
| `MURMURE-216` | `POST` | A sign-out MUST keep every stored draft of the user, sealed in that user's database, and show none on the page. | this spec section 3; `ambre-spec-session.md`; `ambre-spec-residency.md`, `RESID-037` | `ambre_murmure::ui::drafts::tests::a_sign_out_keeps_every_draft_in_the_store` -- the store is sent no write, and the shelf shows none; `ambre_murmure::tests::chrome_relay::a_lost_channel_and_a_sign_out_take_their_drafts` -- a `LoggedOut` empties the shelf of the page | none | verified |
| `MURMURE-217` | `FRAME` | Deleting the draft of one channel MUST NOT touch the draft of another. | this spec section 3 | `ambre_murmure::ui::drafts::tests::a_lost_channel_takes_its_drafts_and_no_other` -- the drafts of the channel and its threads go, another channel's stay; `::a_users_range_holds_their_keys_alone`; `ambre_murmure::ui::view::state::tests::a_lost_channel_takes_its_draft_from_the_composer` | none | verified |

### 1.6 Undo while writing

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-433` | `POST` | An undo in the composer MUST revert the last edit of the draft. | this spec section 3; `UNDO-010` | `ambre_murmure::ui::view::state::tests::undo_and_redo_walk_the_draft_a_word_at_a_time` -- a word, a run of deletions and a paste are each one step, a redo brings them back, and an edit drops the redo; `ambre_murmure::ui::composer::state::tests::a_seal_closes_the_waiting_edit_and_never_the_next_one` -- a caret move closes the step and never the next | none | verified |
| `MURMURE-434` | `FRAME` | An undo in the composer MUST NOT reach a message already sent. | this spec section 3; `UNDO-001` | `ambre_murmure::ui::view::state::tests::an_undo_after_a_send_reaches_no_message` -- after a send, an undo and a redo leave the draft empty and send nothing | none | verified |

### 1.7 Hear the draft

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-571` | `POST` | A caret move in the composer MUST say the char, the word or the line it reaches. | this spec section 3 | `ambre_murmure::ui::read_aloud::tests::a_move_says_the_char_or_the_word_after_the_caret` -- a char by its name, a word, no caret; `ambre_murmure::ui::read_aloud::tests::a_line_move_says_the_line_of_the_caret` -- the logical line, an empty one; `ambre_murmure::ui::view::state::tests::the_keys_on_the_draft_are_said_once_they_land` -- a key on the view, said once | none | verified |
| `MURMURE-572` | `POST` | A delete in the composer MUST say the text it took. | this spec section 3 | `ambre_murmure::ui::read_aloud::tests::a_delete_says_what_it_took` -- a char, a word, a key that typed; `ambre_murmure::ui::view::state::tests::the_keys_on_the_draft_are_said_once_they_land` -- a Backspace on the view | none | verified |
| `MURMURE-573` | `POST` | A selection in the composer MUST say the text selected. | this spec section 3 | `ambre_murmure::ui::read_aloud::tests::a_selection_says_its_text` -- the text, then `selected`; `ambre_murmure::ui::view::state::tests::the_keys_on_the_draft_are_said_once_they_land` -- a Shift move on the view | none | verified |
| `MURMURE-574` | `POST` | The composer MUST say its draft as it takes the focus or an undo lands. | this spec section 3 | `ambre_murmure::ui::read_aloud::tests::the_draft_is_said_by_its_start` -- trimmed, clipped, `blank`; `ambre_murmure::ui::view::state::tests::the_keys_on_the_draft_are_said_once_they_land` -- a press and an undo on the view | none | verified |
| `MURMURE-575` | `FRAME` | A key that types text MUST NOT be said by the composer. | this spec section 3 | `ambre_murmure::ui::view::state::tests::the_keys_on_the_draft_are_said_once_they_land` -- a typed draft adds nothing to what was said | none | verified |
| `MURMURE-576` | `POST` | A line move in the composer MUST say the line the field draws, so a draft wrapped on the screen says its wrapped line. | this spec section 3; `CANVAS-083` | `ambre_murmure::ui::read_aloud::tests::a_line_move_says_the_line_drawn` -- the line drawn over the text between breaks, and the breaks with no layout or a line off the text; `ambre_murmure::ui::view::state::tests::a_line_move_on_a_wrapped_draft_says_the_line_drawn` -- Home on a draft of no break, wider than the field, says less than the draft | none | verified |

### 1.8 Press a control of the composer

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-790` | `POST` | A press on attach MUST open the file picker, and each file picked MUST join the draft as a dropped file does. | this spec section 3, the frame; `features/ambre-spec-murmure-attachments.md` | `ambre_app::shell::murmure_regions::the_composer_controls_name_themselves_and_reach_their_pickers` -- wasm tier: attach clicks the file field; `::a_file_picked_by_attach_joins_the_files_of_the_draft` -- a file picked reaches the channel's region as a drop does | none | verified |
| `MURMURE-791` | `POST` | A press on emoji MUST open the emoji picker on the composer. | this spec section 3, the frame; `features/ambre-spec-murmure-emoji.md` | `ambre_app::shell::murmure_regions::the_composer_controls_name_themselves_and_reach_their_pickers` -- wasm tier: the picker opens on the composer of the channel | none | verified |
| `MURMURE-792` | `POST` | A press on mention MUST type `@` at the caret and give the composer the keys. | this spec section 3, the frame; `features/ambre-spec-murmure-mentions.md` | `ambre_murmure::ui::view::state::tests::mention_types_an_at_and_send_sends_as_enter_does` -- `@` at the caret, the keys and the `@` list; `ambre_app::shell::murmure_regions::the_composer_controls_name_themselves_and_reach_their_pickers` -- wasm tier: the press reaches the channel's region alone | none | verified |
| `MURMURE-793` | `POST` | A press on send MUST send the draft as Enter does. | this spec section 3, the frame; `MURMURE-199`; `MURMURE-201` | `ambre_murmure::ui::view::state::tests::mention_types_an_at_and_send_sends_as_enter_does` -- the draft leaves at the wall clock, and an empty one sends nothing; `ambre_app::shell::murmure_regions::the_composer_controls_name_themselves_and_reach_their_pickers` -- wasm tier: the press reaches the channel's region | none | verified |
| `MURMURE-795` | `FRAME` | A press on attach, emoji or mention MUST NOT send the draft. | this spec section 3, the frame; `MURMURE-793` | `ambre_murmure::ui::view::state::tests::mention_types_an_at_and_send_sends_as_enter_does` -- a mention sends nothing; `ambre_app::shell::murmure_regions::the_composer_controls_name_themselves_and_reach_their_pickers` -- wasm tier: no press of attach, emoji or mention sends a command | none | verified |
| `MURMURE-856` | `POST` | A press on the attach of a thread's composer MUST open the file picker, and each file picked MUST join the thread's draft, never the channel's. | this spec section 3, the box of a thread; `MURMURE-790`; `features/ambre-spec-murmure-attachments.md` | `ambre_app::shell::murmure_regions::a_file_picked_by_the_threads_attach_joins_the_threads_draft` -- wasm tier: a file picked reaches the thread's region, and the channel's takes none; `ambre_murmure::tests::chrome_relay::dropped_files_wait_for_the_region_and_are_taken_once` -- a file for the thread waits for the thread's region alone; `ambre_murmure::ui::view::state::tests::a_file_handed_to_the_thread_uploads_and_its_reply_carries_it` -- the channel's region uploads none of it, and the thread's draft alone carries it | none | verified |

### 1.9 Draw the composer of a thread

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-800` | `OBS` | The composer of a thread MUST draw the rounded frame of a channel's, and its empty draft MUST read `Reply` and an ellipsis. | this spec section 3, a reply in the slice; `MURMURE-787` | `ambre_murmure::ui::view::state::tests::the_threads_composer_frames_its_draft_and_names_its_channel` -- the frame under the strong line, its margins, and the hint in the faint ink | none | verified |
| `MURMURE-801` | `OBS` | The box of a thread's composer MUST open the row of its controls, and its words MUST read `Also send to` and the name of the channel. | this spec section 3, the box of a thread; `MURMURE-531` | `ambre_murmure::ui::view::state::tests::the_threads_composer_frames_its_draft_and_names_its_channel` -- the box inside the frame, under the strong line, and the words of `#design`, and a channel with no name reads `the channel`; `::the_box_sends_the_reply_to_the_channel_too_once` -- a press on the box checks it | none | verified |
| `MURMURE-802` | `OBS` | The row of a thread's controls MUST lay attach, emoji, mention and send at its right end, past the box. | this spec section 3, the box of a thread; `MURMURE-788` | `ambre_app::shell::murmure_regions::the_thread_composer_lays_attach_emoji_mention_and_send` -- wasm tier: the four named buttons in order, the thread's own file field, send at the frame's corner, attach clicking that field, emoji, mention and send reaching the thread's region alone, and no press sending a command | none | verified |

* **Budget.** a keystroke holds the input rows of `ambre-spec-budgets.md section 1`, as in Prose.
* **Boundary.** none: a draft stays in the client until it is sent, and a sent message is sealed
  like any delta (`ZK-001`).
* **Verification.** 65 `verified`. The host tier drives the view with the events the page sends: a
  press, a tap, text, keys, a paste. The marks are built, drawn in the field and sent, and the
  format bar shows. The host tier holds a stored draft over a store in memory. The wasm tier holds
  its store in a real browser database.

---

## 2. WHAT EACH USER SEES

| Alice does | Alice sees | Test |
|---|---|---|
| types `**done**` | "done" in bold, as she closes the marker (`MURMURE-197`) | none |
| types `**x**` inside a code span | the asterisks, as text (`MURMURE-198`) | none |
| drafts in one channel, opens another, and comes back | her draft, as she left it (`MURMURE-195`) | `ambre_murmure::ui::view::state::tests::each_channel_keeps_its_own_draft` |
| presses Enter on an empty composer | nothing sent (`MURMURE-201`) | `ambre_murmure::ui::view::state::tests::an_empty_or_blank_draft_sends_nothing` |

---

## 3. MODEL

**CRDT containers.** none while drafting: a draft is local text with its marks, never shared. It
is kept in the local store the launcher owns, so a reload finds it (`MURMURE-210`). Each draft is
a row of a store of its own, keyed by the user, the channel and the thread. A reload reads the
rows of its user alone, and a lost channel takes its rows by their prefix (`MURMURE-217`). The row
is plain text on the device, as a document copy is, and never travels (`MURMURE-211`).

**How long a draft lives.** A draft is work the user has not sent, so no delay removes it and no
eviction drops it (`MURMURE-214`). It goes in three cases only.

| Case | The draft |
|---|---|
| the message is sent | deleted (`MURMURE-212`) |
| the user loses access to the channel: a leave, a revoke | deleted, since it names a channel the user may no longer read (`MURMURE-215`) |
| the user signs out | every draft kept, sealed under its tag in the user's database: the next sign-in finds it, the next person on the device reads none (`MURMURE-216`) |

A sent message becomes a `content` text of `ambre-spec-murmure-schema.md section 3`.

**A layer of marks on the inline editor.** The composer stands on the inline editor of the canvas
crate, and holds its marks beside the text as ranges of chars (`MURMURE-193`). The set is the one
of `MURMURE-194`, and a mark outside it has no type to be written in. The composer is canvas
content. It takes its keys, its input method and its clipboard events from the pipe of
`ambre-spec-text-input.md`, like every editor of the suite (`MURMURE-430`).

**The chords of Prose, for the marks they share.** A mark Prose declares keeps the Prose chord:
`Ctrl+B` bold, `Ctrl+I` italic, `Ctrl+Shift+X` strikethrough, `Ctrl+E` inline code
(`MURMURE-431`). A chord puts the mark on the selection, or takes it off a selection it covers
whole. A selection shows the format bar Prose shows, with the controls of the set alone
(`MURMURE-432`). A press toggles its mark as the chord does. The bar leaves with the selection, so
nothing stays on screen (`MURMURE-196`).

**The frame.** The composer of a channel draws its field in a rounded frame, on the surface ink
and under the strong line (`MURMURE-787`). An empty draft reads `Message` and the name of the
channel, with a `#` for a public one alone. A row of four controls closes the frame (`MURMURE-788`).

| Control | A press |
|---|---|
| attach | opens the file picker of the browser, and each file picked uploads as a drop does (`MURMURE-790`) |
| emoji | opens the emoji picker on the composer, as its chord does (`MURMURE-791`) |
| mention | types `@` at the caret, so the mention list opens, and gives the composer the keys (`MURMURE-792`) |
| send | sends the draft as Enter does, so an empty draft sends nothing (`MURMURE-793`) |

The stylesheet sets the margins of the frame per width, and the page hands them to the canvas.
The members typing read in the row of the controls, between mention and send, so the frame
never moves (`MURMURE-517`).

The field is canvas content (`MURMURE-430`). The four controls are DOM buttons over the canvas,
at the foot of the frame the field leaves them. So each one carries its name and takes the
focus (`MURMURE-789`). None of them formats, so the composer still shows no formatting toolbar
(`MURMURE-196`).

The thread's composer draws the same frame, its draft reading `Reply` and an ellipsis
(`MURMURE-800`). Its row lays the same four controls past its box (`MURMURE-802`). Its attach
picks files for the thread's draft alone, and a reply carries them as a message does
(`MURMURE-856`, `features/ambre-spec-murmure-attachments.md`).

**A draft read aloud.** The pipe holds no text, so the composer says what a key did in the polite
live region (`MURMURE-571` to `MURMURE-574`). The screen reader echoes a typed key itself
(`MURMURE-575`). A line move says the line the layout of the field draws around the caret. So a
wrapped draft says the part the caret is on (`MURMURE-576`).

**A style on the body.** A sent style is a mark on the `content` text, beside the mentions
(`MURMURE-562`). An edit, an amendment, a fold and a relocation carry it. A link holds an `http`
or `https` address: the engine refuses another one, and reads one stored as text (`MURMURE-561`).

**A send over the cap.** The relay may refuse a message because the storage of the owner of the
segment is full (`1-Foundations/ambre-spec-server.md`, `SRV-384`). The channel takes the refused
deltas back from the Sync worker (`SYNC-340`). Their messages leave the list and come back as one
draft, in segment order, one line apart, as the mockup draws one draft (`MURMURE-868`). A draft
typed since stays first (`MURMURE-862`).

The draft given back is framed in the danger colour, and Send reads Retry, an ordinary send. A
banner above the composer says the message is not sent, and whose storage is full, from the listed
owner of the refused document (`MURMURE-863`). Free space, offered on the user's own storage alone,
opens the home. No toast repeats the banner. A reply keeps the hold of the Sync worker, since the
mockup draws no banner in a thread (`SYNC-338`).

**Undo.** A draft has the local history of `ambre-spec-undo.md`. `Ctrl+Z` and `Ctrl+Shift+Z` walk
the edits of the draft and of its marks (`MURMURE-433`). Sending ends that history: a sent message
is changed by an edit or a delete, never by an undo (`MURMURE-434`).

```rust
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TextStyle { Bold, Italic, Strike, Code, Link(LinkUrl), CodeBlock, Quote, List }
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StyleMark { pub style: TextStyle, pub range: Span<Char> }
```

**Markdown, as typed.** An inline marker closes on its second half: `**` bold, `_` italic,
a backtick code (`MURMURE-197`). A link is written `[text](address)`. The marker's chars leave
the draft, and one undo gives them back. A marker touching code stays text (`MURMURE-198`).

**Block markers, on their end** (`MURMURE-563`). `> ` and `- ` at a line's start close on the
line break or the send, three backticks on three more. A mark covers its lines and their breaks,
so a list reads as one. A quote's rule and a list's dots stand in their indent (`MURMURE-564`,
`MURMURE-570`).

**A mark through an edit.** Each mark follows its text as the draft changes. Text typed at either
end of a mark stays out of it, as in most chat editors. A chord or a marker typed in the frame of
Enter lands before the draft leaves.

**The slice.** Each channel holds one draft, in memory. The next paint applies the keys, so Enter
only asks for the send. Each flush pins the marks on the field as spans, so each mark is drawn
as it is typed (`MURMURE-564`).

**A reply in the slice.** The thread's region has a composer of its own, and each thread holds a
draft apart from its channel's (`MURMURE-525`). Enter there sends a reply to the root
(`MURMURE-523`). The page has one pipe, and it writes into the region whose composer last took
the keys (`CANVAS-076`). The channel's region keeps the thread's composer while the panel is shut,
so a draft outlives it (`MURMURE-530`).

**The box of a thread.** A box opens the row of the thread's controls, and reads `Also send to`
and the name of its channel (`MURMURE-801`). It sends the next reply to the channel as well, and
unchecks once it left
(`MURMURE-531`). Alt+Enter turns it from the keys, and the turn is announced, since the box is drawn
(`MURMURE-534`, `MURMURE-535`). At the desktop width, the label names the chord where the row leaves
it room (`MURMURE-544`). The words wrap onto a second line to leave it that room, and never onto
a third (`MURMURE-853`).

By a ruling of the owner of 2026-12-16, the panel of a desktop shows the chord too. It is too narrow
for the chord beside two lines, so the chord takes the line under the words (`MURMURE-874`). The
chord reads in a keycap, the mono face on the surface under the strong line (`MURMURE-854`). The
host reads a token the stylesheet sets at that width, so no width lives outside the sheet.

**The history of the slice.** The composer keeps one history per draft. A caret move, a space or a
line break closes a step, and a paste or a cut is a step of its own.

**An edit in the slice.** The edit action puts the draft aside and loads the message. Either way
the edit ends, the draft comes back (`MURMURE-259`). The edit keeps each mention outside the
changed text.

**Code.** `crates/ambre-murmure/src/ui/composer/state.rs` holds the drafts and the band. The view in
`crates/ambre-murmure/src/ui/view/input.rs` routes the pipe's events to it and sends the message.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| Enter | send (`MURMURE-199`) |
| Shift+Enter | a line break (`MURMURE-200`) |
| Alt+Enter, in a thread | the box checked or unchecked (`MURMURE-534`) |
| `@` | the mention list of `features/ambre-spec-murmure-mentions.md` (`MURMURE-551`) |
| `:` then a name | the emoji list of `features/ambre-spec-murmure-emoji.md` (`MURMURE-949`) |
| a file dropped or pasted | an attachment (`features/ambre-spec-murmure-attachments.md`) (`MURMURE-926`, `MURMURE-927`) |
| Escape while editing | the edit is cancelled (`MURMURE-204`) |
| `Ctrl+Z`, `Ctrl+Shift+Z` | undo or redo the last edit of the draft (`MURMURE-433`) |
| `Ctrl+B`, `Ctrl+I`, `Ctrl+Shift+X`, `Ctrl+E` | bold, italic, strikethrough, inline code, as in Prose (`MURMURE-431`) |
| a selection | the format bar of Prose, with the Murmure marks (`MURMURE-432`) |
| attach, emoji, mention, send | the file picker, the emoji picker, `@` at the caret, the send (`MURMURE-790`, `MURMURE-791`, `MURMURE-792`, `MURMURE-793`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| Light Markdown as typed | a permanent formatting toolbar | more chrome on the view that must stay minimal |
| Light Markdown as typed | plain text with mentions alone | a code block is what a technical team shares most |
| A draft lives until it is sent or its channel is lost | a draft that expires after a delay | the user loses a message they were still writing, with no warning |
| A layer of marks on the inline editor | a second text editor for chat | two editors to keep aligned on input, selection and composition |
| Alt+Enter turns the box of a thread | no chord, or Ctrl+Shift+Enter | the owner ruled on 2026-12-10 to keep Alt+Enter. No browser takes it, and it sits beside Enter, which sends (`MURMURE-534`) |
| A layer of marks on the inline editor | a Prose document per draft | a Prose document lives on the Logic thread: a round trip per keystroke, against `PROSE-UI-001`, and Murmure would depend on Prose |

---

## 6. NOT BUILT, AND NOT YET RULED

* **An undo puts the caret at the end.** The history keeps the text of each step, not its caret.
  That waits for the `The caret after an undo` Story (`ambre-roadmap.md` E5).
