# AMBRE -- FEATURE: EMBEDS

**Type:** Vertical (feature)

> A board holds more than shapes: a web page, and another Ambre document a user edits in place
> without leaving the board.

This is the only Toile feature that reaches out of the application crate. The board may not name the
child's view type, so it publishes its embeds and the launcher paints them. That inversion is the
whole design, and everything below follows from it.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-021` | `INV` | A nested Ambre document MUST be stored as a reference; its content MUST NOT be inlined into this board. | this spec section 3 | `ambre_toile::logic::convergence_tests::doc_embed_reference_survives_the_crdt_round_trip` | none | verified |
| `TOILE-084` | `INV` | A nested document MUST carry its own permission: what a user can do on the board MUST NOT decide what they can do inside it. | this spec section 3; `ambre-spec-architecture.md section 2` | `ambre_logic::dispatch::tests::an_embedded_child_is_gated_by_its_own_role_not_the_boards`; `ambre_logic::dispatch::tests::owning_the_board_grants_nothing_on_a_document_embedded_in_it` | none | verified |
| `TOILE-088` | `INV` | A web page on the board MUST reach neither the board, its keys nor its storage. | README pillar "E2EE"; this spec section 4 | `ambre_toile::ui::embed::address_tests::a_scheme_that_could_run_in_the_boards_stead_is_refused`; `ambre_toile::ui::embed::address_tests::a_scheme_hidden_behind_a_control_character_is_refused`; `ambre_toile::ui::embed::address_tests::plain_http_is_refused_and_not_upgraded`; `ambre_app::host::web_embed::tests::a_web_embed_runs_sandboxed_in_an_opaque_origin` -- the frame's sandbox, `allow` and referrer attributes | none | verified |
| `TOILE-267` | `INV` | An address a peer wrote MUST pass the same check as a typed one before a frame loads it. | this spec section 4; `TOILE-088` | `ambre_toile::logic::convergence_tests::a_peers_unsafe_web_address_never_reaches_a_frame` -- a `javascript:`, `data:`, `blob:`, `http` and empty address written past the commands; `ambre_toile::message::tests::a_received_address_is_checked_again`; type-level -- the rule of `Validated<WebAddress>` is its only door, and deserialisation goes through it | none | verified |
| `TOILE-301` | `INV` | The choice for a site MUST stay on this device, keyed by the host alone: the document, the relay and every peer MUST NOT receive it. | this spec section 4; `ZK-048` | `ambre_toile::ui::embed::consent_tests::a_choice_is_keyed_by_the_host_alone`; `ambre_app::host::web_embed::tests::no_page_loads_before_its_site_is_chosen` -- the choice reads back from the storage of the browser in a fresh session; type-level -- `SiteChoice` derives no serde, and no command, event or register of the board names it | none | verified |
| `TOILE-317` | `INV` | The choice for a site MUST be kept and read under the account signed in, and a page with no account MUST keep and read none. | this spec section 4; `TOILE-301`; `ZK-048` | `ambre_app::host::web_embed::tests::a_choice_holds_for_the_account_that_made_it_alone` -- a choice of one account loads no page for another, nor for a page with no account, and an entry with no account is dropped unread | none | verified |
| `TOILE-224` | `INV` | Which embed is entered MUST be this user's own view state: a peer entering an embed MUST NOT change what this user has focused. | this spec section 5 | `ambre_toile::logic::convergence_tests::doc_embed_reference_survives_the_crdt_round_trip` -- it reads no embed as entered, whatever the document holds, so no field carries it | none | verified |
| `TOILE-UI-016` | `INV` | At most one embed MUST hold focus. | this spec section 3 | `ambre_toile::ui::embed::tests::only_the_focused_embed_comes_back_focused`; type-level -- the focus is one `Option<Id<Element>>`, so a second is unrepresentable | none | verified |
| `TOILE-UI-090` | `INV` | One session MUST serve one nested document, however many embeds point at it. | this spec section 3 | `ambre_toile::ui::embed::tests::a_visible_embed_opens_once_and_only_once`; `ambre_toile::ui::embed::tests::two_embeds_of_the_same_document_share_one_session` | none | verified |
| `TOILE-UI-095` | `INV` | The board MUST NOT name the child's view type. | `ambre-spec-architecture.md section 4` | crate-graph -- `ambre-toile` does not depend on `ambre-app`, so no signature in the crate can name `AppView` | none | verified |
| `TOILE-UI-098` | `INV` | A child's events MUST NOT reach the parent's view or the board's chrome. | this spec section 3 | `ambre_app::switchboard::tests::a_childs_event_never_reaches_the_board` | none | verified |
| `TOILE-083` | `OBS` | A reference this board cannot read MUST still paint as a placeholder rather than vanish from the board. | this spec section 3 | `ambre_toile::logic::convergence_tests::doc_embed_with_an_unreadable_reference_falls_back_to_a_frame` | none | verified |
| `TOILE-UI-096` | `OBS` | A rotated embed MUST paint its child rotated. | this spec section 3 | `ambre_toile::ui::embed::tests::the_paint_transform_is_the_inverse_of_the_pointer_transform`; `ambre_toile::ui::embed::tests::the_paint_origin_is_the_elements_corner_not_its_bounding_box`; `ambre_app::host::frame::tests::a_child_paints_inside_its_embeds_clip_and_transform` -- the launcher pushes that transform | none | verified |
| `TOILE-UI-097` | `OBS` | Each embed MUST paint its own child: two embeds of one document MUST NOT share one view. | this spec section 3 | `ambre_app::host::frame::tests::two_embeds_of_one_document_are_two_children` | none | verified |
| `TOILE-UI-320` | `OBS` | A child MUST paint its own overlay: its selection, its caret and its handles MUST be visible inside the embed. | this spec section 3 | `ambre_app::host::frame::tests::a_child_paints_inside_its_embeds_clip_and_transform` -- the one routine the content pass and the overlay pass both call | none | verified |
| `TOILE-UI-413` | `OBS` | A web embed's frame MUST be laid out at the element's world size, whatever the zoom. | this spec section 3; `research/ambre-toile-open-choices-study.md` section 3, ruled by the owner on 2026-12-10 | `ambre_toile::ui::embed::web_embed_tests::the_frames_layout_size_does_not_move_with_the_zoom` -- the same layout size at zoom 1 and 3, equal to the element's box, with the zoom carried by the transform | none | verified |
| `TOILE-UI-414` | `OBS` | A web embed's frame MUST scale on screen with the camera's zoom. | this spec section 3; `research/ambre-toile-open-choices-study.md` section 3, ruled by the owner on 2026-12-10 | `ambre_toile::ui::embed::web_embed_tests::the_frame_follows_the_element_through_the_camera` -- the screen box at zoom 2 is twice as wide as at zoom 1 | none | verified |

### 1.2 Put a document or a page on the board

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-086` | `POST` | A user MUST be able to place another Ambre document on the board. | this spec section 4 | `ambre_toile::ui::menu_bar::tests::the_placement_entries_are_shell_intents` -- the entry and its resolution; `chrome_ui::the_document_picker_places_a_reference_and_never_offers_the_open_board`; `ambre_toile::ui::embed::placement_tests::a_picked_document_lands_as_a_reference_in_the_middle_of_the_view`; `ambre_app::shell::toile_files::the_creation_bar_puts_a_document_on_the_board` -- wasm tier, on a whole page, the menu of Insert, the list and the element | none | verified |
| `TOILE-087` | `POST` | A user MUST be able to place a web page on the board. | this spec section 4 | `ambre_toile::ui::menu_bar::tests::the_placement_entries_are_shell_intents` -- the entry and its resolution; `ambre_toile::ui::embed::address_tests::a_bare_host_becomes_an_https_address`; `ambre_toile::ui::embed::address_tests::an_https_address_survives_verbatim`; `ambre_toile::ui::embed::address_tests::a_host_with_a_port_keeps_its_port`; `chrome_ui::the_web_dialog_places_a_normalised_address_and_keeps_a_refusal`; `ambre_toile::ui::embed::placement_tests::a_web_address_lands_centred_under_its_drop_point`; `ambre_toile::ui::embed::address_tests::an_address_with_no_site_in_it_is_refused` -- an address that names no host is refused before it is placed; `ambre_toile::ui::embed::address_tests::every_refusal_says_what_to_do` -- each refusal carries a sentence for the user; `ambre_app::shell::toile_entries::the_web_dialog_places_its_page` -- from the bar and from the palette | none | verified |
| `TOILE-318` | `PRE` | An address with a backslash MUST be refused before it is placed. | this spec section 4; `TOILE-301` | `ambre_toile::ui::embed::address_tests::an_address_the_browser_reads_another_way_is_refused` -- a backslash before a user part, inside a path and in a bare host are each refused, and a user part reads as the browser reads it | none | verified |
| `TOILE-225` | `FRAME` | Placing an embed MUST NOT touch the document it points at. | this spec section 3 | structural -- a placement writes two scalar fields of a new element, and the picker reads the names the launcher's document list already carries rather than opening anything | none | verified |

### 1.3 Click into an embed

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-091` | `POST` | A click on an embed MUST enter it, so that moving an embed and editing it stay two gestures. | this spec section 4 | `ambre_toile::ui::embed::tests::a_click_on_an_embed_focuses_it`; `ambre_toile::ui::view::driver::view_tests::embeds::a_click_enters_the_topmost_embed_and_a_click_beside_leaves_it` -- a press and a release on the view | none | verified |
| `TOILE-UI-321` | `POST` | The click MUST enter the topmost embed under the pointer. | this spec section 4 | `ambre_toile::ui::embed::tests::embed_at_picks_the_topmost_and_skips_locked`; `ambre_toile::ui::view::driver::view_tests::embeds::a_click_enters_the_topmost_embed_and_a_click_beside_leaves_it` -- a press and a release on the view | none | verified |
| `TOILE-UI-322` | `FRAME` | The click that enters MUST NOT reach the child. | this spec section 4 | structural -- focus is granted by the release, so both events of the entering click are dispatched while the board still holds focus and the capture arm is not reached; `ambre_toile::ui::view::driver::view_tests::embeds::a_click_enters_the_topmost_embed_and_a_click_beside_leaves_it` -- a press and a release on the view | none | verified |
| `TOILE-UI-323` | `FRAME` | A click on the embed that already holds focus MUST NOT return focus to the board. | this spec section 4 | `ambre_toile::ui::embed::tests::a_click_on_the_already_focused_embed_is_not_rearmed` | none | verified |
| `TOILE-UI-092` | `FAIL` | A locked embed MUST refuse focus, and MUST NOT shadow a live embed beneath it. | this spec section 4 | `ambre_toile::ui::embed::tests::embed_at_picks_the_topmost_and_skips_locked`; `ambre_toile::ui::view::driver::view_tests::embeds::a_locked_embed_is_not_entered_and_hides_none` -- a click on the view | none | verified |

### 1.4 Drag an embed across the board

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-324` | `POST` | A press released past the click slop MUST move the embed on the board rather than entering it. | this spec section 4 | `ambre_toile::ui::embed::tests::a_drag_from_an_embed_does_not_focus_it`; `ambre_toile::ui::view::driver::view_tests::embeds::a_drag_moves_an_embed_and_changes_no_focus` -- a drag on the view | none | verified |
| `TOILE-UI-325` | `FRAME` | A drag starting on another embed MUST leave the current focus where it is. | this spec section 4 | `ambre_toile::ui::embed::tests::a_drag_leaves_an_existing_focus_untouched`; `ambre_toile::ui::view::driver::view_tests::embeds::a_drag_moves_an_embed_and_changes_no_focus` -- a drag on the view | none | verified |

### 1.5 Point and type inside an entered embed

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-015` | `POST` | A pointer event handed to a child MUST arrive in the child's own pixels, through zoom and rotation. | this spec section 3 | `ambre_toile::ui::embed::tests::a_child_pixel_is_a_screen_pixel`; `ambre_toile::ui::embed::tests::transform_survives_a_rotated_embed`; `ambre_toile::ui::embed::tests::child_size_scales_with_zoom`; `ambre_toile::ui::embed::tests::child_origin_is_the_embeds_top_left`; `ambre_toile::ui::embed::tests::screen_aabb_contains_a_rotated_quad`; `ambre_toile::ui::view::driver::view_tests::embeds::a_press_inside_reaches_the_child_in_its_own_pixels` -- from the press, at a zoom of 2 | none | verified |
| `TOILE-UI-326` | `POST` | A key, a character, a composition step and a wheel MUST reach the child verbatim. | this spec section 4 | `ambre_toile::ui::embed::routing_tests::typing_follows_focus_not_the_pointer` -- the board's half; `ambre_app::host::frame::tests::a_key_a_character_a_composition_and_a_wheel_reach_the_child_verbatim` -- the launcher's half; `ambre_toile::ui::view::driver::view_tests::embeds::the_keys_are_the_childs_until_escape` -- the keys and the wheel of the view | none | verified |
| `TOILE-UI-327` | `FRAME` | An event handed to the child MUST NOT also run the board's own handlers. | this spec section 3 | structural -- the capture arm returns before the dispatch match, so no board handler can be reached on a captured event | none | verified |
| `TOILE-UI-328` | `FAIL` | A pointer event whose position cannot be mapped into the child MUST be dropped, not handed over unmapped. | this spec section 3 | `ambre_app::host::frame::tests::an_unmappable_pointer_event_is_dropped` | none | verified |
| `TOILE-UI-329` | `FAIL` | A wheel outside the entered embed MUST pan the board rather than scroll the child. | this spec section 4; `research/ambre-toile-open-choices-study.md` section 2, the wheel goes to the element under the pointer | `ambre_toile::ui::embed::routing_tests::a_wheel_outside_the_embed_stays_with_the_board`; `ambre_toile::ui::embed::routing_tests::a_wheel_inside_the_embed_is_the_childs`; `ambre_toile::ui::view::driver::view_tests::embeds::the_keys_are_the_childs_until_escape` -- the keys and the wheel of the view | none | verified |

### 1.6 Leave an embed

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-093` | `POST` | `Escape` MUST return focus to the board. | this spec section 4 | `ambre_toile::ui::embed::tests::escape_blurs_only_when_something_is_focused`; `ambre_toile::ui::view::driver::view_tests::embeds::the_keys_are_the_childs_until_escape` -- the keys and the wheel of the view | none | verified |
| `TOILE-UI-330` | `POST` | A click outside the entered embed MUST return focus to the board. | this spec section 4 | `ambre_toile::ui::embed::tests::a_click_outside_returns_focus_to_the_board`; `ambre_toile::ui::embed::routing_tests::a_pointer_event_is_bound_by_its_own_position` -- the bound a click outside is read against; `ambre_toile::ui::view::driver::view_tests::embeds::a_click_enters_the_topmost_embed_and_a_click_beside_leaves_it` -- a press and a release on the view | none | verified |
| `TOILE-UI-331` | `FRAME` | `Escape` MUST NOT reach the child. | this spec section 4 | `ambre_toile::ui::embed::routing_tests::escape_never_reaches_the_child` | none | verified |
| `TOILE-UI-332` | `FRAME` | Returning focus to the board MUST NOT close the child's session. | this spec section 3 | structural -- focus and sessions are two registries, and the blur path names neither the open set nor the frame clock | none | verified |

### 1.7 Draw one frame of a board carrying embeds

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-333` | `POST` | An embed entering the culled set MUST open its document's session. | this spec section 3 | `ambre_toile::ui::embed::tests::a_visible_embed_opens_once_and_only_once` | none | verified |
| `TOILE-UI-017` | `POST` | A child's session MUST close only after its embed has stayed out of view for the whole debounce. | this spec section 3 | `ambre_toile::ui::embed::tests::close_waits_the_full_debounce`; `ambre_toile::ui::embed::tests::a_scroll_oscillation_never_thrashes_the_session`; `ambre_toile::ui::embed::tests::returning_before_the_deadline_cancels_the_close` | none | verified |
| `TOILE-UI-334` | `POST` | Focus MUST be dropped when the element that held it leaves the frame. | this spec section 3 | `ambre_toile::ui::embed::tests::focus_is_dropped_when_its_element_leaves_the_frame` | none | verified |
| `TOILE-UI-335` | `POST` | A child whose own content changed MUST repaint the board it sits on. | this spec section 3 | `ambre_app::host::frame::tests::a_child_that_changed_on_its_own_repaints_the_board` | none | verified |
| `TOILE-UI-336` | `FRAME` | A frame where no embed entered and none left MUST send no session command. | this spec section 3 | `ambre_toile::ui::embed::tests::a_visible_embed_opens_once_and_only_once`; `ambre_toile::ui::embed::tests::a_scroll_oscillation_never_thrashes_the_session` | none | verified |
| `TOILE-UI-337` | `FRAME` | The published embeds MUST be those of the current culled set and no others. | this spec section 3 | `ambre_toile::ui::embed::tests::a_board_with_no_embeds_publishes_nothing`; `ambre_toile::ui::embed::tests::only_the_focused_embed_comes_back_focused`; `ambre_toile::ui::embed::web_embed_tests::only_web_embeds_are_published_for_the_shell` -- a web embed beside a nested document yields one frame, the web one; `ambre_toile::ui::embed::web_embed_tests::a_board_with_no_web_embed_publishes_nothing` -- a nested document alone yields no frame | none | verified |
| `TOILE-UI-338` | `FAIL` | An open the board could not send MUST be sent on a later frame. | this spec section 3 | `ambre_toile::ui::embed::tests::an_open_the_channel_refuses_comes_back_next_frame` | none | verified |
| `TOILE-UI-339` | `FAIL` | A close the board could not send MUST be sent on a later frame. | this spec section 3 | `ambre_toile::ui::embed::tests::a_close_the_channel_refuses_comes_back_next_frame`; `ambre_toile::ui::embed::tests::close_all_keeps_what_the_channel_refused` | none | verified |
| `TOILE-UI-340` | `FAIL` | An event for a child that its queue cannot take MUST NOT be dropped in silence. | `ambre-spec-message-bus.md section 5`; this spec section 3 | `ambre_app::switchboard::tests::a_refused_event_waits_and_arrives_in_order`; `ambre_app::switchboard::tests::an_overflowing_backlog_says_what_it_dropped` | none | verified |

### 1.8 Leave the board

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-094` | `POST` | Closing the board MUST close every child at once, with no debounce. | this spec section 3 | `ambre_toile::ui::embed::tests::close_all_takes_every_child_immediately`; `ambre_app::shell::toile_files::a_board_left_for_the_home_closes_its_nested_documents` -- wasm tier, through the route of the page: the home draws no frame, and the board opened again opens them again | none | verified |
| `TOILE-UI-341` | `FRAME` | A second close MUST send nothing. | this spec section 3 | `ambre_toile::ui::embed::tests::close_all_takes_every_child_immediately` -- the second close sends nothing | none | verified |

### 1.9 Copy an embed

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-085` | `POST` | Copying an embed MUST produce a second reference to the same document. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_copied_embed_is_a_second_reference_to_the_same_document` | none | verified |
| `TOILE-226` | `FRAME` | Copying an embed MUST NOT copy the document it points at. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_copied_embed_is_a_second_reference_to_the_same_document` -- the paste names no other document | none | verified |

### 1.10 Load a web page

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-299` | `PRE` | A web embed MUST NOT load its page until this user chose to load pages of its site, always or for this embed once. | this spec section 4; `ZK-048` | `ambre_toile::ui::embed::consent_tests::only_an_answer_loads_a_page` -- the decision as a function of the stored choice and of the answer of the session; `ambre_app::host::web_embed::tests::no_page_loads_before_its_site_is_chosen` -- no frame with an address before the answer, two passes long; `::a_page_loaded_once_leaves_the_site_asking` | none | verified |
| `TOILE-300` | `POST` | A web embed whose site holds no choice MUST show, over its placeholder, the site and three answers: load once, always for the site, never for the site. | this spec section 4; `research/ambre-toile-open-choices-study.md` section 2, the answers of Chrome | `ambre_app::host::web_embed::tests::no_page_loads_before_its_site_is_chosen` -- three buttons in the prompt, and the prompt leaves with the answer | none | verified |
| `TOILE-302` | `FAIL` | A choice the storage of the browser cannot give back MUST read as no choice, so the embed asks. | this spec section 4 | `ambre_toile::ui::embed::consent_tests::an_unreadable_choice_asks` | none | verified |
| `TOILE-303` | `POST` | A web embed of a site refused on this device MUST load no page. | this spec section 4 | `ambre_toile::ui::embed::consent_tests::a_refused_site_loads_nothing` -- even for an embed loaded once before the refusal; `ambre_app::host::web_embed::tests::a_refused_site_loads_nothing_until_asked_again` | none | verified |
| `TOILE-304` | `POST` | A refused site MUST be asked again from its placeholder, and from the list of the choices of each site. | this spec section 4; `research/ambre-toile-open-choices-study.md` section 3, ruled by the owner on 2026-12-10 | not built | unbuilt -- lands with the `Toile takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TOILE-305` | `FRAME` | An answer to the prompt of a web embed MUST NOT write to the document. | this spec section 4; `TOILE-301` | structural -- the button queues the answer for the shell's `WebFrames`, which holds the storage of the browser and no handle to the Logic thread of the board, and no `ToileCommand` names a site or a choice | none | verified |

* **Budget.** none of its own, and that is the open question rather than the answer. A child is a
  whole document view painting inside the board's frame, so an embed spends the board's 16 ms. No
  figure bounds how many a board carries.
* **Boundary.** the board stores a reference and no content, so the relay sees no embedding table
  (`TOILE-021`). A child opens through the ordinary document path, with its own key, session and
  permission (`TOILE-084`). The web page is the exception (`TOILE-088`).
* **Verification.** 55 `verified`, 1 `unimplemented`. Host tests hold what the board decides alone:
  the reference, the transforms, the focus, the routing, the address gate and the sessions. Browser
  tests hold the launcher's half: the child paint, the remap, the fan-out, the dialogs and the
  sandbox.

---

## 2. WHAT EACH USER SEES

Two documents, two convergences. The board converges on where the embed sits. The child converges on
its own content, with the peers it has rather than the ones the board has.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| moves the embed | types inside the embedded document | the board holds the reference and the geometry; the words are in the child (`TOILE-021`) | the box moves for both, the words appear for both | `logic::convergence_tests::doc_embed_reference_survives_the_crdt_round_trip` |
| deletes the embed | has the same document open on its own | the board loses the reference; the child document is untouched | the box leaves the board, and Bob keeps editing | none -- the deletion is the ordinary element delete (`TOILE-034`) |
| copies the embed and pastes it | watches | two references to one document (`TOILE-085`) | two boxes showing one document: an edit in either appears in both | `logic::convergence_tests::a_copied_embed_is_a_second_reference_to_the_same_document` |
| may read the board and not the child | may edit the child and not the board | each document's own membership (`TOILE-084`) | Alice cannot type in the embed; Bob cannot move it | `ambre_logic::dispatch::tests::an_embedded_child_is_gated_by_its_own_role_not_the_boards` |
| pans until the embed leaves the screen | edits the child meanwhile | the child's own edits, converged as always | Alice's board keeps the session alive for the debounce, then closes it (`TOILE-UI-017`) | `ui::embed::tests::close_waits_the_full_debounce` |

**What this table cannot see.** Every row above is one user's board and one user's session. The
rules that break are the ones between the two. A child that misses a delta its board already
applied (`TOILE-UI-340`) shows Bob's edit to Bob and not to Alice. No row of a convergence
table reaches it, because the divergence is between two views of one client rather than between two
peers.

---

## 3. MODEL

**Containers.** This feature owns none. The reference is two scalar fields of the element map:
`doc_id` and `doc_type` for a nested document, `url` for a web page. `ambre-spec-toile-schema.md
section 3` declares them. Geometry, lock and paint order are the element's own
(`features/ambre-spec-toile-elements.md`, `features/ambre-spec-toile-z-order.md`), so move, resize,
rotate, delete and reorder cost this feature nothing.

**What the board publishes** (`ambre-toile`):

```rust
/// One `doc_embed` of the current culled frame, projected for the launcher.
#[derive(Clone, Debug, PartialEq)]
pub struct VisibleEmbed {
    /// The board element carrying the reference: the focus and hit-test key.
    pub element: Id<Element>,
    /// The embedded document: the key into the child views, and the id the
    /// child's own commands are addressed to.
    pub document_id: Id<Document>,
    pub doc_type: DocType,
    /// Where to paint, in screen pixels: the axis-aligned box of the
    /// element's quad.
    pub screen_rect: Rect,
    /// The child's own canvas size in logical pixels: the element's world size
    /// at the current zoom.
    pub child_size: Size,
    /// Child pixels to screen pixels, so a rotated embed paints its child
    /// rotated (`TOILE-UI-096`).
    pub to_screen: Affine,
    /// View-local focus: `Board` or `Entered`. Never CRDT: a peer's focus
    /// is not ours.
    pub focused: InputFocus,
}

/// How long an embed stays out of the culled set before its child's session is
/// closed. A re-entry cancels the pending close.
pub const EMBED_CLOSE_DEBOUNCE: TimeSpan<FracMs> = TimeSpan::new(5_000.0);

/// How far the pointer may travel between press and release and still count as
/// a click that enters the embed rather than a drag that moves it.
pub const CLICK_SLOP: f64 = 4.0;
```

**What the launcher supplies** (`ambre-app`):

```rust
/// Builds a child view for a nested document. Only the launcher can: it alone
/// may name every application's view type. Given the document, its type and the
/// child canvas size, it wires a private event queue and returns the view.
pub type MakeChild = Rc<dyn Fn(Id<Document>, DocType, Size) -> AppView>;
```

**Steps, once per frame:**

1. the board reconciles the culled set against its open sessions. An embed that just appeared asks
   for its document to be opened, and one gone past the debounce asks for it to be closed. One
   document answers however many embeds point at it (`TOILE-UI-090`, `TOILE-UI-017`);
2. focus is dropped if the element that held it is no longer in the frame (`TOILE-UI-016`);
3. the board publishes its visible embeds and paints each one's placeholder box, and nothing else
   (`TOILE-UI-095`);
4. the launcher builds a child view for each new one, resizes the ones whose box changed and drops
   the ones that left. The launcher then paints each child clipped to its rect over the board's own
   pass;
5. an input event aimed at the focused embed is remapped into the child's pixels and handed to the
   child's own view. That view builds its own commands against its own document (`TOILE-UI-015`).

**Why the raw event crosses, and not a command.** The board cannot build the child's command. Turning
a pointer press into a spreadsheet edit needs the child view's own selection and edit state. The
board may not name that view. So what crosses is the event; the child translates it and addresses
the result itself.

**Why the events come back on a private queue.** A view ignores the document id on the events it
drains: it assumes every event on its queue is its own. That holds while one view reads one
queue, so a child cannot share the board's. Each child registers its own queue, and the relay
routes every document-tagged event whose id is a live child there instead (`TOILE-UI-098`).

**Code:**

* `crates/ambre-toile/src/ui/embed.rs` -- the projection, the pointer transform, the focus
  arbitration and the session debounce;
* `crates/ambre-toile/src/ui/view/frame.rs` -- the capture arm that hands an event to the child;
* `ui/view/embeds.rs` -- the per-frame lifecycle;
* `crates/ambre-app/src/host/frame.rs` -- the child views, their paint and the input remap;
* `crates/ambre-app/src/launcher.rs` -- the child factory and the event fan-out;
* `crates/ambre-logic/src/dispatch.rs` -- the flat registry a child is an ordinary entry of.

---

## 4. SURFACE

Two entries of the creation bar place an embed (`TOILE-086`, `TOILE-087`). Both are shell intents, and the
launcher owns the dialog. A web address is typed into the DOM, and the document list is the
launcher's alone. What crosses back into the board is the answer -- an address or a reference --
never the gesture, exactly as a dropped file does.

**A page loads on the word of the user who watches it.** A frame that loads tells the site the
address of this client and the time it watches the board. So no frame loads before this user
answers for its site (`TOILE-299`).

The answer is one of three: this embed once, every page of the
site, or no page of the site. The shell keeps the last two in the storage of the browser, keyed by
the host (`TOILE-301`). The choice is no part of the document, so a peer never learns it and never
makes it. A storage the browser refuses keeps nothing, and the embed asks again (`TOILE-302`).

The key also names the account that answered (`TOILE-317`). Two people share a browser, and a
choice of one never loads a page for the other. A page with no account signed in keeps and reads
no choice. The site is the host a browser loads: an address it would read another way, through a
backslash, is refused (`TOILE-318`).

The deployment decides which sites a frame may load at all. The page policy admits the sites it
names, and no frame when it names none (`ambre-spec-server.md section 3`, `SRV-312`). The answer of
the user comes after that check, and never widens it.

| Trigger | What happens |
|---|---|
| a click on an embed | the topmost one under the pointer takes focus, and the click itself does not reach the child (`TOILE-UI-091`, `TOILE-UI-321`, `TOILE-UI-322`) |
| a drag from an embed | the board moves it; focus is untouched (`TOILE-UI-324`, `TOILE-UI-325`) |
| a click on an embed that is locked | nothing: a locked embed is not enterable, and it does not shadow a live embed beneath it (`TOILE-UI-092`) |
| a pointer event inside the focused embed | the child's, remapped into its pixels (`TOILE-UI-015`) |
| a key, a character, a composition step, a wheel, while an embed is focused | the child's, verbatim (`TOILE-UI-326`). A wheel outside the embed pans the board, as a browser sends a wheel to the element under the pointer (`TOILE-UI-329`) |
| `Escape` | focus returns to the board (`TOILE-UI-093`) |
| a click outside the focused embed | focus returns to the board (`TOILE-UI-330`) |
| leaving the board | every child session closes at once (`TOILE-UI-094`) |

| Trigger | What happens |
|---|---|
| "Embed a document..." in the creation bar | the launcher's document list opens, this board excluded; picking one mints a `doc_embed` at the centre of the view holding that document's reference (`TOILE-086`, `TOILE-225`) |
| "Embed a web page..." in the creation bar | a field takes an address; only `https` survives, and a refusal is read beside the field rather than found on the board (`TOILE-087`, `TOILE-088`) |
| a web embed on screen, its site never chosen | no frame mounts and no request leaves; a prompt over the placeholder names the site and offers "Load once", "Always for this site" and "Never for this site" (`TOILE-299`, `TOILE-300`) |
| a web embed on screen, its site loaded always or this embed loaded once (`TOILE-299`) | a sandboxed frame is mounted over the canvas where the board paints its placeholder, laid out once at the element's world size and moved by the board's own transform (`TOILE-088`) |
| a web embed on screen, its site refused | no frame mounts; a line says that pages of the site do not load on this device, beside "Ask again" (`TOILE-303`) |
| a click on a web embed | the same arbitration as a nested document: a click enters it and the frame starts taking the pointer, a drag moves it on the board (`TOILE-UI-091`, `TOILE-UI-324`) |

| Event | What happens |
|---|---|
| a peer writes an address that fails the check | the placeholder paints, and no frame mounts (`TOILE-267`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The board keeps a reference, never the content | copying the child's content into the board, one key for two documents | the child has its own key and its own membership, so inlining it hands a reader of the board a document they were never granted, and gives the relay an embedding table to read |
| The launcher paints the child, not the board | a view trait the board could hold | the closed set of application views lives downstream of every application crate, so a board painting a child names a type above itself. A trait re-introduces that cycle through an object instead of a name, and the cycle is what the launcher exists to break |
| The raw event crosses into the child, not a command | an envelope command wrapping the child's | building the child's command needs the child view's own state, which the board may not name, so the envelope cannot be built on the board's side. It routes around nothing either, since the registry is flat |
| The registry is flat and a child is an ordinary entry | nesting the registry to mirror the board | it makes every lookup recursive and every permission a question about a parent. Flat, one lookup reaches the child, its outcome fans out normally, and its permission is resolved per document rather than inherited |
| Focus is view-local, never document state | a focus field in the document | it converges to one focus for everybody. Two users looking at one board are in different documents at the same moment, so a shared focus drags one into the other's embed |
| Entering an embed is a click, moving it is a drag | focusing on the press | both gestures start with a press on the same box, so only the release can tell them apart. Focusing on the press makes an embed unmovable, and without the split a drag types into it |
| A session survives a pan for the debounce | closing the instant the embed leaves the screen | visibility flips on every pan, and re-opening costs a membership fetch, a key unwrap and a snapshot, so binding the session to the cull set storms the socket on a scroll oscillation |
| A choice per site, kept in the browser of each user | a choice per embed, written in the document | the author of a board would decide what every viewer tells a third party. The flow leaves the client of the viewer, so the viewer decides, and a choice a peer could write is one a peer could make for a victim |
| A rotated embed clips to its bounding box | withholding rotation from an embed | it makes an embed the one element with a missing handle. The clip is rectangular and resolved against the transform at push time, and rotating a nested document is a degenerate gesture |

---

## 6. NOT BUILT, AND NOT YET RULED

* **What the sandbox is, and what it costs** (`TOILE-088`). A frame carries
  `sandbox="allow-scripts allow-forms allow-popups"`, `allow=""` and
  `referrerpolicy="no-referrer"`, and its address has been through a gate only `https` survives.
  **`allow-same-origin` is absent, and its absence is the rule.** With it, an embed of Ambre's own
  address could reach `parent.document` and take its own sandbox off. Without it every frame runs
  in an opaque origin. The price is that a page needing its own storage degrades inside an embed,
  and no rule says what the user then sees.
* **A frame is clipped by the viewport, not by the embed.** A CSS `clip-path` is resolved in an
  element's own box before its transform, so it cannot express a screen-space rectangle. The layer
  clips instead, which bounds every frame to the visible board. An embed inside a board frame that
  should crop it is not cropped.
* **The stacking order is the DOM's.** An `<iframe>` sits over the canvas, so a shape the board
  draws ON TOP of a web embed still paints beneath its page. The board has one paint order and the
  document has another, and they do not interleave. Short of painting the whole board in DOM, that
  is irreducible. Nothing in the corpus rules on it.
* **`Escape` does not leave a web embed.** Entering one hands the pointer and the keyboard to the
  frame, and a key pressed inside it never reaches the board. The one rule that gets a user out
  of a nested document (`TOILE-UI-093`) has no equivalent here. A click outside still returns focus
  to the board, which is the only way out today.
* **No budget bounds how many pages a board may carry.** Each frame is a whole document in the
  process, and the figure that would bound it belongs in `ambre-spec-budgets.md`. There the
  embedding row is still the open question rather than the answer.
* **What a saturated child costs.** `TOILE-UI-340` no longer drops an event, but a queue has a
  bound and a full one still drops its oldest with an error line. The busy signal `BUS-016`
  prescribes now ships, but it reads the UI to Logic outbox, which is a different hop. Nothing
  publishes the state of this queue, so the child stays saturated in silence.
* **A route is never reclaimed.** Holding `TOILE-UI-098` means a document's fan-out entry survives
  the view it was opened for, and nothing removes the empty entry afterwards. The leak is a few
  dozen bytes per document embedded at least once in this session, bounded by the boards a user
  opens. The trade
  the other way is a delta applied to the wrong document, so the leak is the cheaper side.
* **A focused embed cannot be moved.** While an embed holds focus, every pointer event inside it
  belongs to the child. The board's own move and resize are then unreachable until the user clicks
  outside. No rule says whether that is right; the transform handles stay painted, and they do not
  answer.
* **A child writes into chrome nobody reads.** The formula bar, the zoom chip, the status band and
  the floating bar are surfaces of the top-level document. A child is built against a throwaway
  set of them. A user editing an embedded spreadsheet gets no formula bar, and nothing says what
  they should get instead.
