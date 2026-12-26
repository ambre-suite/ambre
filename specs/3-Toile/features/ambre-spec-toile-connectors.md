# AMBRE -- FEATURE: CONNECTORS

**Type:** Vertical (feature)

> A user drags from one shape to another and gets an arrow. Moving either shape keeps the arrow
> attached: the board draws it between the two, rather than placing it on the board.

An arrow stores what it joins, never where it runs. That one choice is why a drag costs one write
instead of one per arrow. It is also why two users can never make an arrow contradict itself.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-006` | `INV` | A connector MUST store what it joins and never where it runs: its geometry is recomputed on read. | this spec section 3 | `ambre_toile::logic::connector::tests::straight_endpoints_are_the_anchors` -- the straight case; `ambre_toile::logic::connector::tests::every_path_type_routes` -- every path kind; structural -- the format stores endpoints and a path kind, no geometry (`ambre-spec-toile-schema.md section 3`) | none | verified |
| `TOILE-164` | `INV` | Moving an element MUST NOT write a change to the connectors that touch it: a drag costs one register write, whatever hangs off it. | this spec section 3 | structural -- no path from a move reaches the connector map, and the routing runs inside the read-only derivation | none | verified |
| `TOILE-370` | `OBS` | Each end of an arrow MUST meet the outline of its element: where a side slants, curves or is turned, the end lies on that side and not on the box around it. The preview of a drag MUST start there too. | this spec section 3 | `ambre_toile::message::outline::tests::an_end_lands_on_a_slanted_side`; `::an_end_lands_on_a_turned_side` -- seven shapes, eleven turns, four sides; `::a_free_point_off_the_outline_comes_back_to_it`; `::an_end_the_shape_already_holds_stays_where_it_was`; `ambre_toile::logic::convergence_tests::an_arrow_ends_on_the_outline_after_every_edit` -- a resize, a turn, an undo, a redo and a move; `ambre_toile::logic::convergence_tests::two_peers_converge` -- the outlines each peer holds equal a rebuild; `ambre_toile::ui::tool::machine::tests::a_connector_preview_starts_on_the_outline` | none | verified |
| `TOILE-166` | `OBS` | A connector whose endpoint element is not held MUST NOT be painted. | this spec section 2 | `ambre_toile::logic::connector::tests::missing_endpoint_yields_none` -- the routing answers nothing; structural -- the derivation drops the connector on that same `None` | none | verified |
| `TOILE-007` | `CONC` | A connector whose endpoint element is deleted by another peer MUST keep its own data: dangling is not destruction. | this spec section 2 | `ambre_toile::logic::convergence_tests::an_arrow_whose_end_a_peer_deleted_keeps_its_record` -- a delete concurrent with the create, the record read back whole on both peers | none | verified |
| `TOILE-044` | `OBS` | A dangling connector MUST be announced, so a surface can offer a repair. | this spec section 3 | `ambre_toile::logic::convergence_tests::retarget_to_missing_element_reports_dangling` -- the re-aim path; `ambre_toile::logic::convergence_tests::an_arrow_stranded_by_a_peer_is_announced` -- the endpoint that left; `ambre_belt::toile::tests::an_arrow_a_peer_strands_is_announced_on_both` -- browser tier: two users in two browsers, the second one's Sync worker paused while it draws the arrow the first one strands. Both pages raise the notice | none | verified |
| `TOILE-165` | `OBS` | A connector that goes dangling because its endpoint left MUST be announced too, not only one re-aimed at a missing element. | this spec section 3 | `ambre_toile::logic::convergence_tests::an_arrow_stranded_by_a_peer_is_announced` -- a concurrent delete announcing the arrow on both peers, and the later delta that strands nothing announcing nothing | none | verified |
| `TOILE-043` | `INV` | A connector MUST sit in the one paint order with the elements, so it can be placed behind one. | this spec section 3; `features/ambre-spec-toile-z-order.md` | `ambre_toile::logic::convergence_tests::an_arrow_goes_behind_an_element` -- the engine end; `ambre_toile::ui::arrow::tests::an_arrow_answers_delete_and_the_z_order` -- the four entries that send it; `ambre_toile::ui::view::driver::view_tests::gestures::the_keys_act_on_a_selected_arrow` -- the four keys of the order over an arrow | none | verified |
| `TOILE-045` | `INV` | A connector MUST be culled with the viewport, like an element. | this spec section 3 | `ambre_toile::logic::convergence_tests::an_arrow_off_screen_is_culled`; `ambre_toile::logic::connector::tests::the_hull_holds_the_routed_path` | none | verified |
| `TOILE-046` | `INV` | A connector MUST carry its own style, so an arrow can be coloured and thickened. | this spec section 3 | `ambre_toile::logic::convergence_tests::an_arrow_carries_its_own_style` -- it restyles one arrow of two and reads the second keeping the default: the style is per connector, not shared | none | verified |
| `TOILE-167` | `INV` | Every path kind and every anchor the format stores MUST be reachable: a shape the document can hold is one a user can make. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::arrows::the_next_arrow_takes_the_kind_last_picked`; `ambre_toile::ui::view::driver::view_tests::arrows::the_controls_of_a_line_change_it_and_change_it_back` -- the three kinds and the four pairs of ends; `ambre_toile::ui::tool::wire::tests::an_end_near_a_dot_lands_on_the_dot` -- the four sides and the centre; `ambre_toile::ui::tool::wire::tests::an_end_near_the_edge_lands_on_that_point` -- the free anchor | none | verified |
| `TOILE-381` | `OBS` | An elbow MUST leave each end along the side that holds it, with two bends when the ends share an axis and one when they do not. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_toile::logic::connector::tests::an_elbow_leaves_each_end_along_its_side` | none | verified |
| `TOILE-379` | `CONC` | The path kind and the cap of each end MUST merge apart, so two peers who change two of them keep both. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_toile::logic::convergence_tests::two_peers_change_two_parts_of_one_line` -- the merge, a write that changes nothing and one undo; `ambre_toile::logic::convergence_tests::two_peers_converge` -- the same edits among all others | none | verified |
| `TOILE-047` | `CONC` | A caption on a connector MUST converge character by character, like a note body. | this spec section 3 | `ambre_toile::logic::convergence_tests::concurrent_captions_converge` -- it holds two peers editing opposite ends of one caption and reads both surviving the merge | none | verified |
| `TOILE-263` | `CONC` | Leaving a caption editor MUST keep a peer's edit to the same caption that arrived while it was open. | this spec section 3; `TOILE-047` | `ambre_toile::logic::convergence_tests::an_open_caption_editor_keeps_a_peers_edit` -- a peer's edit lands between the open and the close, and both writers' words survive on both replicas; structural -- the close sends the caption the editor opened on as the base (`ambre_toile::ui::edit::InlineEditor::opened`) | none | verified |
| `TOILE-UI-346` | `OBS` | A caption MUST be painted on the arrow it belongs to, over a plate, so it stays readable where it crosses the line. | this spec section 4 | `ambre_toile::ui::render::tests::a_caption_plate_is_painted_over_the_element_bodies` -- one plate in the board colour, after the card it crosses | none | verified |
| `TOILE-UI-351` | `OBS` | A selected arrow MUST be shown by tracing the arrow itself, never by a box. Selected alone, it MUST wear one handle on each end: a rectangle around a diagonal says nothing about which end a drag would move. | this spec section 4 | `ambre_toile::ui::render::tests::a_selected_arrow_gets_two_handles_and_no_box` -- the two handles and the absent box; `ambre_toile::ui::render::tests::a_vanished_arrow_paints_nothing` -- the stale case; `ambre_toile::ui::render::tests::arrows_selected_together_wear_no_handle` -- two arrows, and one beside an element; `ambre_toile::ui::arrow::tests::the_handles_sit_at_the_two_ends` -- the handles sit at the two ends of a bent routed path | none | verified |
| `TOILE-UI-452` | `OBS` | An arrow with no colour of its own MUST paint in the ink that contrasts with the ground it lies on, in each theme and on each ground. | this spec section 3; `features/ambre-spec-toile-freehand.md` (`TOILE-UI-446`) | `ambre_toile::logic::convergence_tests::a_new_arrow_carries_no_colour_of_its_own` -- a new arrow stores no colour; `ambre_toile::ui::render::tests::a_stroke_with_no_colour_reads_on_every_ground_in_both_themes` -- an arrow with no colour, on the theme ground, white and ink, in each theme, at 4.5 to 1 or more | none | verified |
| `TOILE-232` | `INV` | A caption MUST store what it says and never where it sits: its place on the arrow is recomputed on read, like the arrow's own geometry (`TOILE-006`). | this spec section 3 | `ambre_toile::ui::label::tests::a_straight_arrow_anchors_at_its_midpoint` -- the straight case; `ambre_toile::ui::label::tests::an_elbow_anchors_half_way_along_the_run` -- the elbow; structural -- the format holds one text and no position (`ambre-spec-toile-schema.md section 3`) | none | verified |
| `TOILE-282` | `INV` | A stored free anchor MUST read back as written, each fraction outside 0 to 1 or not a number reading as the middle. | this spec section 3 | `ambre_toile::logic::state::codec::tests::a_free_anchor_reads_back_and_a_fraction_off_the_side_reads_as_the_middle` -- the encoded word and its decode, then 1.5 and NaN decoding to the middle | none | verified |
| `TOILE-UI-400` | `OBS` | An arrow with no routed path MUST NOT place a caption. | this spec section 4 | `ambre_toile::ui::label::tests::an_empty_path_anchors_nothing` -- an empty path answers no anchor | none | verified |

### 1.2 Drag an arrow from one shape to another

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-211` | `POST` | A drag from one element released over another MUST send one connector between the two. | this spec section 4 | `ambre_toile::ui::tool::machine::tests::connector_anchor_to_anchor_emits_create_connector` -- it reads both endpoints and the caps of the emitted command; `ambre_toile::ui::view::driver::view_tests::a_connector_drag_writes_only_its_create` -- through the view | none | verified |
| `TOILE-UI-456` | `POST` | A connector drawn with the tool MUST be created with an arrow cap at its end and a plain cap at its start, and the board MUST draw the head the cap marks. | `features/ambre-spec-toile-tools.md section 2`; `features/ambre-spec-toile-board-rendering.md section 3`, the head of an arrow | `ambre_toile::ui::tool::machine::tests::connector_anchor_to_anchor_emits_create_connector` -- the caps of the emitted command; `ambre_toile::ui::render::tests::an_arrow_paints_a_head_at_the_end_its_caps_mark` -- the head those caps paint, at the end alone | none | verified |
| `TOILE-UI-212` | `POST` | An end that lands near no dot and no edge MUST take the side of the element nearest the pointer. | this spec section 4 | `ambre_toile::ui::tool::machine::tests::nearest_anchor_picks_closest_edge` -- it reads all four sides | none | verified |
| `TOILE-UI-557` | `POST` | An end MUST land on the dot in reach of the pointer, else on the point of the edge in reach. The drag MUST show the dots and the line its release writes. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_toile::ui::tool::wire::tests::an_end_near_a_dot_lands_on_the_dot`; `::an_end_near_the_edge_lands_on_that_point`; `::an_end_well_inside_lands_on_the_nearest_side`; `::an_end_near_a_slanted_edge_lands_on_the_outline`; `::the_reach_of_a_dot_holds_on_screen`; `ambre_toile::ui::render::tests::an_arrow_over_a_shape_shows_its_dots`; `ambre_toile::ui::view::driver::view_tests::arrows::a_drag_shows_the_line_its_release_writes`; `ambre_toile::ui::view::driver::view_tests::arrows::a_handle_dropped_on_the_edge_holds_that_point` | none | verified |
| `TOILE-UI-558` | `POST` | The arrow just drawn MUST be the selection, with the Select tool armed. The next arrow MUST take the kind last picked. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_toile::ui::view::driver::view_tests::arrows::an_arrow_just_drawn_is_selected_and_the_tool_goes_back` -- the drag, then `Delete`; `ambre_toile::ui::view::driver::view_tests::arrows::a_press_after_the_drawing_keeps_its_selection`; `ambre_toile::ui::view::driver::view_tests::arrows::the_next_arrow_takes_the_kind_last_picked`; `ambre_toile::tests::chrome_arrows::the_arrow_button_opens_the_three_kinds_and_keeps_the_last` -- wasm tier; `ambre_belt::toile::tests::arrows::an_arrow_is_drawn_bent_turned_and_captioned` -- browser tier | none | verified |
| `TOILE-UI-213` | `FAIL` | Given a release over empty board, nothing MUST be sent: an arrow needs two elements. | this spec section 4 | `ambre_toile::ui::tool::machine::tests::connector_release_on_empty_emits_nothing`; `ambre_app::shell::toile_entries::an_arrow_needs_a_second_element` -- wasm tier, a drag to the empty board, then to a second rectangle | none | verified |
| `TOILE-UI-433` | `POST` | Each end of a drag MUST bind the element whose outline is under the pointer, not one whose box alone is: an ellipse, drawn or imported, binds where it paints. | this spec section 4; `features/ambre-spec-toile-selection.md` | `ambre_toile::ui::tool::machine::tests::an_arrow_end_binds_the_outline_under_it_not_the_box` -- a drawn ellipse and the path of an imported one, each over a shape that reaches into the corner of its box: inside the outline binds the ellipse, the corner binds the shape behind | none | verified |
| `TOILE-UI-214` | `FAIL` | Given a release over the element the drag started on, nothing MUST be sent: an arrow to itself is not a diagram. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::an_arrow_to_its_own_source_sends_nothing` | none | verified |
| `TOILE-UI-215` | `FRAME` | A connector drag MUST NOT move, resize or select the element it started on: the preview is local and the release is the only write. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_connector_drag_writes_only_its_create` -- nothing during the drag, one create on release, the source unselected and unmoved | none | verified |
| `TOILE-168` | `PRE` | Given an endpoint the board does not hold, a create MUST answer an error and write nothing. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_create_to_a_missing_element_is_refused` -- either end missing | none | verified |
| `TOILE-169` | `POST` | A create MUST put the connector in the shared paint order, above what is already there. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_new_arrow_lands_on_top` -- the last entry of the order | none | verified |
| `TOILE-170` | `FRAME` | A create MUST NOT touch the two elements it joins: an arrow is drawn between them, not attached to them. | this spec section 3 | structural -- the handler writes one connector map and one paint-order entry, and reads the elements only through the bounds cache | none | verified |

### 1.3 Re-aim an arrow at another shape

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-171` | `POST` | Re-aiming an arrow MUST move the endpoint named. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_re_aim_moves_only_the_named_end` -- the new element and side read back | none | verified |
| `TOILE-238` | `POST` | Re-aiming an arrow MUST leave the endpoint it does not name where it was. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_re_aim_moves_only_the_named_end` | none | verified |
| `TOILE-172` | `POST` | Re-aiming an arrow at an element nobody holds MUST announce it as dangling. | this spec section 3 | `ambre_toile::logic::convergence_tests::retarget_to_missing_element_reports_dangling` -- it reads the event and the empty paint | none | verified |
| `TOILE-173` | `FRAME` | Re-aiming MUST NOT touch the path kind, the end caps, or the connector's place in the paint order. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_re_aim_moves_only_the_named_end` | none | verified |
| `TOILE-174` | `FAIL` | Given an arrow the board does not hold, re-aiming MUST answer an error and MUST leave the document unchanged (`TOILE-036`). | this spec section 3 | `ambre_toile::logic::convergence_tests::re_aiming_an_unknown_arrow_changes_nothing` -- the error, no delta, and the same version vector | none | verified |
| `TOILE-285` | `POST` | Re-aiming an arrow at an element the board holds MUST NOT announce the arrow as dangling. | this spec section 3 | `ambre_toile::logic::convergence_tests::retarget_rebinds_endpoint_without_dangling` -- no dangling event, and the arrow still in the paint | none | verified |

### 1.4 Caption an arrow

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-344` | `POST` | A double-click on an arrow MUST open an editor on its caption, in place on the arrow. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_double_click_on_an_arrow_opens_its_caption_editor`; `ambre_toile::ui::label::tests::a_click_on_the_line_picks_the_arrow` -- which arrow a point lands on | none | verified |
| `TOILE-UI-345` | `POST` | Leaving the editor MUST send the caption. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::leaving_the_caption_editor_sends_the_caption` | none | verified |
| `TOILE-UI-363` | `POST` | Leaving the editor MUST send nothing when the caption comes back as it opened. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::an_untouched_caption_editor_sends_nothing`; `ambre_canvas::editor::tests::an_unchanged_buffer_commits_nothing` | none | verified |
| `TOILE-UI-347` | `POST` | A click on a caption MUST aim at the arrow that carries it. | this spec section 4 | `ambre_toile::ui::label::tests::a_click_on_the_caption_picks_the_arrow` -- the arrow the point resolves to | none | verified |
| `TOILE-UI-371` | `POST` | An arrow with no caption MUST NOT claim the space one would occupy. | this spec section 4 | `ambre_toile::ui::label::tests::a_click_on_the_caption_picks_the_arrow` -- the same point over an uncaptioned arrow, which answers none | none | verified |
| `TOILE-UI-348` | `FRAME` | Captioning MUST NOT touch what the arrow joins, how it runs, its caps, or its place in the paint order: a caption is a word on an arrow, not a change to it. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_caption_changes_nothing_else_on_the_arrow` | none | verified |
| `TOILE-233` | `FAIL` | Given an arrow the board does not hold, captioning MUST answer an error and MUST leave the document unchanged (`TOILE-036`). | this spec section 3 | `ambre_toile::logic::convergence_tests::captioning_a_missing_arrow_is_refused` -- it reads the error and the absent delta | none | verified |
| `TOILE-284` | `POST` | A caption written on an arrow MUST reach the arrow's node in the next viewport. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_caption_reaches_the_viewport` -- the caption read off the connector node of the derived viewport | none | verified |

### 1.5 Select an arrow

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-350` | `POST` | A click on an arrow with nothing else under the pointer MUST select it. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_click_on_a_bare_arrow_selects_it`; `ambre_toile::ui::view::driver::view_tests::a_click_takes_an_arrow_or_an_element_never_both` -- a prior element selection does not stop it | none | verified |
| `TOILE-UI-562` | `POST` | A screen reader MUST hear the selected arrow and its caption, or the count of several. | this spec section 4; `CHROME-023` | `ambre_toile::ui::a11y::tests::selected_arrows_are_announced`; `ambre_belt::toile::tests::arrows::an_arrow_is_drawn_bent_turned_and_captioned` -- browser tier | none | verified |
| `TOILE-UI-359` | `POST` | A click that lands on an element MUST NOT take the arrow under it: what the user sees on top is what the click takes. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_click_on_an_element_over_an_arrow_takes_the_element` | none | verified |
| `TOILE-UI-352` | `POST` | Dragging an endpoint handle onto a shape MUST re-aim that end at it, on the side the pointer aimed at. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::an_endpoint_dragged_onto_a_shape_re_aims_that_end`; `ambre_toile::ui::arrow::tests::a_press_grabs_the_nearer_end` | none | verified |
| `TOILE-352` | `POST` | A restyle MUST write its changed fields on every selected arrow, as one undo item. | this spec section 4 | `ambre_toile::logic::convergence_tests::a_restyle_of_many_arrows_is_one_undo_item`; `ambre_toile::ui::view::driver::view_tests::a_style_reaches_every_selected_arrow` | none | verified |
| `TOILE-UI-372` | `POST` | Releasing an endpoint handle over empty board MUST leave the arrow as it was. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::an_endpoint_released_over_empty_board_leaves_the_arrow`; `ambre_toile::ui::arrow::tests::a_release_over_empty_board_re_aims_nothing` -- a release away from every element answers no re-aim | none | verified |
| `TOILE-UI-353` | `POST` | With arrows selected, delete MUST delete them. | this spec section 4 | `ambre_toile::ui::arrow::tests::an_arrow_answers_delete_and_the_z_order` -- the delete entry the arrow answers | none | verified |
| `TOILE-UI-373` | `POST` | With arrows selected, each of the four z-order entries MUST reorder them. | this spec section 4 | `ambre_toile::ui::arrow::tests::an_arrow_answers_delete_and_the_z_order` -- the four entries it reads back | none | verified |
| `TOILE-UI-374` | `FRAME` | Every board entry other than delete, the four z-order entries, the entries of its line and its caption MUST do nothing to a selected arrow. | this spec section 4 | `ambre_toile::ui::arrow::tests::an_arrow_answers_delete_and_the_z_order` -- the silence on grouping and copying | none | verified |
| `TOILE-UI-354` | `FRAME` | A plain click on an arrow MUST empty the element selection, and MUST NOT put the arrow in a group, a transform or the clipboard: an arrow has no box. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_click_takes_an_arrow_or_an_element_never_both` -- a click each way | none | verified |

### 1.6 Change the line of an arrow

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-559` | `POST` | With arrows alone selected, the bar and the panel MUST offer the three kinds and the arrowhead of each end, and mark what every arrow holds. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_toile::ui::view::driver::view_tests::arrows::the_controls_of_a_line_change_it_and_change_it_back`; `ambre_toile::ui::view::driver::view_tests::arrows::a_line_entry_with_no_arrow_says_so`; `ambre_toile::ui::view::driver::view_tests::arrows::a_bar_stands_above_the_selected_arrow`; `ambre_toile::tests::chrome_arrows::the_bar_of_an_arrow_marks_its_line_and_runs_its_entries` -- wasm tier; `ambre_toile::tests::chrome_arrows::the_quick_sheet_of_an_arrow_opens_on_its_kinds` -- wasm tier | none | verified |
| `TOILE-UI-560` | `POST` | A right-click on an arrow MUST select it and open the menu of its line. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_toile::ui::view::driver::view_tests::arrows::a_right_click_on_an_arrow_opens_the_menu_of_its_line`; `ambre_toile::ui::view::driver::view_tests::arrows::a_right_click_on_an_arrow_over_a_locked_background_selects_the_arrow`; `ambre_toile::tests::chrome_arrows::the_menu_of_an_arrow_marks_its_line` -- wasm tier | none | verified |
| `TOILE-UI-561` | `POST` | `Enter` and the Text entry MUST open the caption of an arrow selected alone. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_toile::ui::view::driver::view_tests::arrows::enter_and_the_text_entry_open_the_caption` | none | verified |
| `TOILE-380` | `FAIL` | Given an arrow the board does not hold, an edit of a line MUST answer an error and write nothing. | this spec section 3 | `ambre_toile::logic::convergence_tests::an_edit_of_a_missing_arrow_writes_nothing` | none | verified |
| `TOILE-382` | `FRAME` | An edit of a line MUST NOT touch the two ends, the style, the caption or the paint order. | this spec section 3 | `ambre_toile::logic::convergence_tests::an_edit_of_a_line_touches_nothing_else` | none | verified |

### 1.7 Delete a shape an arrow touches

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-042` | `POST` | A local delete of an element MUST take the connectors it owns with it, in the same commit. | this spec section 3 | `ambre_toile::logic::convergence_tests::delete_drops_owned_connectors` -- it reads both the element count and the paint order after the delete | none | verified |
| `TOILE-175` | `FRAME` | A delete MUST NOT touch a connector neither of whose ends it removes. | this spec section 3 | `ambre_toile::logic::convergence_tests::deleting_an_endpoint_makes_the_connector_dangle` -- it deletes an unrelated element first and reads the connector surviving it | none | verified |
| `TOILE-176` | `POST` | A delete MUST take the connector out of the paint order as well as out of the map: an entry MUST NOT name a connector that is gone. | this spec section 3 | `ambre_toile::logic::convergence_tests::delete_drops_owned_connectors` -- it reads an order holding one element node and nothing else | none | verified |

### 1.8 Restyle an arrow

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-283` | `FAIL` | Given an arrow the board does not hold, a restyle MUST answer an error and write nothing. | this spec section 3 | `ambre_toile::logic::convergence_tests::restyling_a_missing_arrow_is_refused` -- the `NoSuchConnector` error and the absent delta | none | verified |

* **Budget.** the routing pass is inside the visible-set derivation, budgeted by the visible-set row
  of `ambre-spec-budgets.md section 1`. The cull tests each arrow's hull against the frame, then
  routes only the arrows whose hull meets it (`TOILE-045`).
* **Boundary.** none of its own: a connector lives in the Logic thread's document and leaves as bytes
  the Sync worker seals (`ZK-001`).
* **Verification.** 66 `verified`. The view tests drive the draw, the re-aim, the
  caption editor and the arrow selection end to end. Two tests found defects, now fixed: a create
  took an endpoint the board lacks, and a click on an arrow kept the element selection. The browser
  tier reads the notice of a stranded arrow on both peers (`TOILE-044`).

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| moves a shape an arrow starts from | watches | the shape's new position, and nothing about the arrow | the arrow following the shape, re-routed on both screens | `logic::connector::tests::straight_endpoints_are_the_anchors` |
| deletes the shape an arrow ends at | re-aims that arrow at a third shape | either the deletion with the arrow gone, or the arrow bound to the third shape | one consistent board: no arrow pointing at nothing | none: no test holds two peers over a connector |
| deletes the shape | keeps the arrow, offline | the arrow, referencing an element nobody holds | nothing painted where the arrow was, and the arrow still in the document | `logic::connector::tests::missing_endpoint_yields_none` holds the half that is painted; nothing reads the document afterwards (`TOILE-007`) |
| re-aims an arrow at a shape she just deleted | watches | the arrow bound to a missing element | nothing painted, and a notice naming the loss (`TOILE-044`) | `logic::convergence_tests::retarget_to_missing_element_reports_dangling` |
| deletes a shape | joins that shape to another, at the same moment | the arrow, bound to a shape nobody holds | nothing painted on either board, and both are told (`TOILE-165`) | `logic::convergence_tests::an_arrow_stranded_by_a_peer_is_announced` |
| drags a shape an arrow ends at, for a second | watches | the shape's new position, and no connector write at all | the arrow re-routed on every frame (`TOILE-164`) | none |
| types `unit cost` on an arrow's caption | types `cost in EUR` on the same caption, offline | one caption holding both edits, merged character by character | the same caption on both screens, neither user's typing dropped (`TOILE-047`) | `logic::convergence_tests::concurrent_captions_converge` |
| types `unit cost` on an arrow's caption | has that caption open, and adds `in EUR` | both changes, merged from the caption Bob opened on | both changes, from the moment Bob leaves the editor (`TOILE-263`, `TOILE-UI-382`) | `logic::convergence_tests::an_open_caption_editor_keeps_a_peers_edit` |

---

## 3. MODEL

**Containers.** The `connectors` map, one map per minted connector id, and one entry in the shared
paint order. `ambre-spec-toile-schema.md section 3` declares both, with the field layout.

**The routing shape** (`ambre-bus`). An anchor names a side, the centre, or a free point on the
element's box. A path kind decides how the arrow joins the two anchors:

```rust
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Anchor { Top, Bottom, Left, Right, Center, Free { u: Bounded<UnitFraction>, v: Bounded<UnitFraction> } }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum PathType { #[default] Straight, Elbow, Curved }

/// What one end draws; `define_flag!`, so it writes the byte of a `bool`.
pub enum Cap { Plain, Arrow }

/// Directional decoration, persisted as two flags on the connector.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct EndCaps { pub start: Cap, pub end: Cap }
```

**Commands** (`ambre-bus`), one undo item each: `CreateConnector` with both endpoints, both anchors,
the path kind and the end caps; `RetargetConnector` moving one endpoint; `RestyleConnectors`.
`EditWires` writes the path kind or one cap on each arrow named (`TOILE-379`). An arrow is deleted
by `DeleteNodes`, which takes elements too (`TOILE-351`).

**Steps, when the board paints a connector:**

1. read the two endpoint ids from the connector map;
2. resolve each anchor against the endpoint element's current box, taken from the bounds cache. When
   that point is outside the element's outline, take the point where the line from it to the centre
   meets the outline (`TOILE-370`);
3. stop and paint nothing when either endpoint is absent (`TOILE-166`);
4. dispatch on the path kind:
   * a line;
   * an orthogonal path that leaves along both sides (`TOILE-381`);
   * a cubic whose control points leave along both sides. A free point takes its nearest side, and
     the centre the axis on which the other end is farther;
5. hand the outline out with the two end caps.

Nothing in that sequence writes, which is the whole point. An element drag re-routes every connector
that touches it and produces no operation of its own (`TOILE-006`).

**Steps, when a user creates an arrow:** the handler mints an id. It writes both endpoints, both
anchors, the path kind and the caps into one connector map, then appends one entry to the paint
order. It first resolves both endpoints against the board and reads no lock. A create naming an
element the board does not hold answers an error and writes nothing (`TOILE-168`).

**Steps, when a user deletes an endpoint element locally:** the delete handler collects every
connector referencing a removed id at either end. It removes those connector maps and strips them
from the paint order, inside the delete's own commit (`TOILE-042`). Under concurrency the cleanup
can lose the race, which is exactly the dangling case above.

**Steps, when a write this viewer did not make lands:** the set of connectors missing an endpoint is
read before and after. Each one that was whole and is not any more is announced (`TOILE-165`). A
remote delta, a history step and a peer's delete all reach this. The announcement is once per arrow:
one already dangling before the write is not announced again.

**Steps, when a user captions an arrow:** the handler resolves the connector map and takes its
`label` text. It **diffs** the whole caption into that text, rather than replacing it. Two peers
typing on one arrow therefore merge inside one text, instead of one body winning (`TOILE-047`).
The caption travels whole on the wire because the surface holds a plain buffer; the document stores
the char-CRDT.

The command also names the caption the editor opened on. The handler merges the change from that
base into the stored caption, as a note body does (`TOILE-UI-381`). A peer's edit that landed while
the editor was open therefore survives the close (`TOILE-263`). The view echoes the same merge, so
those words stay painted through the close (`TOILE-UI-382`).

The handler seeds the `label` container **at the connector's birth**, not on the first caption.
Seeding at creation puts the same container on every peer, inside the creation delta, before anyone
types. A lazy seed on each peer would mint rival containers under one key, and LWW would drop a
caption whole. A connector minted before the field existed is the one lazy seed left, and the one
window where that can happen.

**Steps, when the board places a caption:** it measures the routed path. It then centres the
caption's box on the point half-way along it by arc length. The document stores none of that
(`TOILE-232`):
moving an endpoint re-routes the arrow and carries the caption with it, at no write.

**Code:**

* `crates/ambre-toile/src/message/outline.rs` -- the anchor resolution, on the outline;
* `logic/connector.rs` -- the three path kinds;
* `ui/tool/wire.rs` -- where an end lands, and what a drag shows;
* `ui/label.rs` -- the caption's anchor, its box, and which arrow a click lands on;
* `logic/state/connectors.rs` -- create, retarget, delete, and the "which connectors touch these
  elements" query the delete uses;
* `logic/state/derive.rs` -- the connector arm of the visible-set walk;
* `logic/state/codec.rs` -- the field encoding of an anchor and a path kind.

---

## 4. SURFACE

| Trigger | Sends |
|---|---|
| the connector tool, dragged from one element to another | `CreateConnector` of the kind last picked, between the places the two ends landed on (`TOILE-UI-211`, `TOILE-UI-557`, `TOILE-UI-558`). Each end takes the element whose outline is under the pointer (`TOILE-UI-433`) |
| the connector tool, released over empty board | nothing: an arrow needs two elements (`TOILE-UI-213`) |
| the connector tool, released over the element the drag started on | nothing: an arrow to itself is not a diagram (`TOILE-UI-214`) |
| a double-click on an arrow's line or its caption, with no element under the pointer | nothing yet: the caption editor opens in place on the arrow (`TOILE-UI-344`) |
| leaving that editor -- `Escape`, or a click away | `SetConnectorLabel`, and nothing at all when the caption comes back as it opened (`TOILE-UI-345`) |
| a click on an arrow, with no element under the pointer | nothing: the arrow is selected, and the element selection is emptied (`TOILE-UI-350`, `TOILE-UI-354`). `Shift` keeps it (`TOILE-UI-523`) |
| an endpoint handle of an arrow selected alone, dragged onto a shape | `RetargetConnector` at the place under the pointer (`TOILE-UI-557`); nothing on a release over empty board (`TOILE-UI-352`) |
| a kind of line or an arrowhead, from the bar, the panel or the menu | `EditWires` over the selected arrows (`TOILE-UI-559`) |
| `Delete` with an arrow selected | `DeleteNodes`, with the selected elements (`TOILE-351`) |
| a z-order entry with an arrow selected | `ReorderAll` over the shared paint order (`TOILE-043`) |
| a colour or a width from the style inspector, with arrows alone selected | `RestyleConnectors`, the changed field laid over the style of each (`TOILE-046`, `TOILE-352`) |

**What the drawer sees.** The line the release would write, local and uncommitted. The element under
the pointer shows its edge, its four sides and its centre as dots. A dot reaches 14 pixels on screen,
and the edge between two dots 9 pixels. The filled dot is where the end lands.

**What the captioner sees.** The words centred on the arrow, over a plate in the board colour so
they stay readable where they cross the line (`TOILE-UI-346`). An arrow with no caption paints
nothing there and claims no space: the click target is the line alone (`TOILE-UI-347`). While the
editor is open the selection is empty. A `Delete` typed mid-caption therefore deletes a character,
rather than the shapes the user had selected before.

**What the selector sees.** The arrow traced in the selection colour, with no box. Alone, it wears a handle
on each end (`TOILE-UI-351`). The view grabs the handle at a screen distance taken back into world units,
so it is equally easy to hit at any zoom. The drag paints the same rubber band the connector tool
draws. An arrow loses its endpoint, leaves the frame, and takes the selection with it.

**What no surface offers.** An arrow's selection never reaches the peers, because presence carries
element ids -- section 6.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A connector stores what it joins, never where it runs | persisting the routed path, which the earlier design carried | it would have to be rewritten on every frame of every drag of either endpoint, turning one register write into one per attached arrow, and giving two peers a geometry to disagree about. Recomputing costs a resolution per visible arrow per frame and cannot be wrong |
| A deleted endpoint leaves the connector in place | clearing the reference | it turns one user's delete into another user's data loss. Data is never destroyed by a merge: the local delete cleans up as an intentional batch, a concurrent one cannot, so the connector survives referencing a missing id and is simply skipped -- the same stance a merged-away cell takes in `features/ambre-spec-trame-cell-merges.md` |
| Connectors live in the shared paint order | a connector layer painted after every element | an arrow behind a shape is an ordinary diagram, and a separate always-on-top pass makes it impossible |
| An anchor is a side, not a point | a stored offset from the element origin | a side survives a resize and a rotation of the element, and a stored point does not. The free anchor exists for the case a user places deliberately |
| End caps are two flags on the connector, not a style attribute | folding the caps into the style | the direction of an arrow is what it means, so it belongs to the connector rather than to its style, and it survives a restyle |

---

## 6. NOT BUILT, AND NOT YET RULED

* **An arrow's selection is invisible to the others.** A presence sample carries element ids
  (`features/ambre-spec-toile-presence.md`), so a peer who selects an arrow shows a peer who
  selected nothing. The ghost the others paint is an element box, and an arrow has none.
* **A mixed selection styles its elements alone** (`TOILE-UI-525`). A user who wants one colour on a
  shape and its arrow makes two selections. A style written by field would lift that.
* **The notice names no arrow** (`TOILE-044`). The shell says an arrow lost an end, and the board
  paints nothing the user can point at (`TOILE-166`). The repair is the re-aim, and reaching it
  means finding an arrow that is not drawn. No rule says how a surface offers that.
* **The rounded corner of a rectangle is read as square.** An end on a corner lands on the box. A vector
  path and a line end an arrow on their box too.
* **The endpoint check is local** (`TOILE-168`). The handler refuses an endpoint its own board does
  not hold. A delta from a peer is merged, not handled. A peer running older code can still land an
  arrow to an element that is not there. The board then carries it as dangling.
* **A caption has no style and one size.** The view paints it in the theme's text ink at a fixed
  world size in the default family. The arrow now has a style (`TOILE-046`), and the
  caption does not read it: colouring an arrow colours the line, never its words.
* **A caption's box takes a constant, not a fit.** The wrap width and the click box are a constant,
  chosen before the font context exists (the editor opens outside the paint pass). A caption longer
  than the box wraps onto a second line rather than widening, and a very long one runs past its
  plate.
* **The router aims at boxes, not at corners, inside a rotated frame.** The anchor resolution reads
  the rotation-expanded box. An arrow to a rotated shape therefore lands on that box's side, rather
  than on the shape's own edge.
