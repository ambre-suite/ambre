# AMBRE -- FEATURE: SELECTION ON THE BOARD

**Type:** Vertical (feature)

> A user clicks an element and gets it, not the one behind it. Dragging over empty board sweeps up
> what it covers. What is selected wears an outline that follows the shape and four hollow corner
> squares, tilted with the element.

Selection is local view state: never persisted, and a collaborator's arrives as presence rather than
as a document read (`features/ambre-spec-toile-presence.md`). There is no two-peer table below.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-005` | `INV` | A pick MUST test the element's exact geometry over the culled candidate set: the rotation undone first, a fill by its winding, a stroke by the distance to its outline. | this spec section 2 | `ambre_toile::ui::hit::tests::rect_inside_and_outside`; `ambre_toile::ui::hit::tests::rotated_rect_uses_local_frame`; `ambre_toile::ui::hit::tests::ellipse_corner_is_a_miss`; `ambre_toile::ui::hit::tests::triangle_fill`; `ambre_toile::ui::hit::tests::a_flow_shape_is_hit_inside_its_outline_alone`; `ambre_toile::ui::hit::tests::open_path_hits_near_the_stroke_only`; `ambre_toile::ui::hit::tests::stroke_proximity` | none | verified |
| `TOILE-UI-223` | `INV` | Of the elements a point falls inside, the front-most MUST be the one picked. | this spec section 2 | `ambre_toile::ui::hit::tests::topmost_wins_front_to_back` | none | verified |
| `TOILE-UI-006` | `INV` | A click, a marquee and select-all MUST NOT pick a locked element, nor a member of a locked group. A right-click alone reaches one (`TOILE-UI-535`). | this spec section 2; `features/ambre-spec-toile-elements.md section 3` | `ambre_toile::ui::hit::tests::locked_never_hits`; `ambre_toile::ui::view::driver::view_tests::locked::a_right_click_alone_reaches_a_locked_element`; `ambre_toile::logic::state::groups::tests::a_locked_group_locks_its_members_on_every_peer` | none | verified |
| `TOILE-UI-224` | `INV` | A group node MUST NOT be picked directly: it paints nothing, so a point inside it is a point on the space between its members. | this spec section 2; section 4 | `ambre_toile::ui::hit::tests::group_never_hits` | none | verified |
| `TOILE-UI-225` | `INV` | A hairline MUST stay clickable at every zoom. | this spec section 2 | `ambre_toile::ui::hit::tests::a_hairline_is_hit_within_the_same_screen_reach_at_every_zoom`; `ambre_toile::ui::tool::machine::tests::a_tool_picks_a_hairline_under_the_reach_of_the_zoomed_camera` | none | verified |
| `TOILE-UI-226` | `INV` | The whole edge of the selection box MUST be grabbable, even though only the corners draw a square. | this spec section 3 | `ambre_toile::ui::tool::machine::tests::edge_handle_at_picks_sides_corners_and_misses` | none | verified |
| `TOILE-UI-227` | `INV` | A handle MUST answer a hover only when exactly one element is selected, the select tool is armed and no drag is in flight. | this spec section 3 | `ambre_toile::ui::tool::machine::tests::hover_handle_only_for_a_single_select_at_rest` | none | verified |
| `TOILE-UI-228` | `INV` | A selection MUST NOT reach any container: it is per user and per moment. | this spec section 4; `ambre-spec-toile-schema.md section 2` | structural -- the id list is a field on the view and the schema declares no container for it | none | verified |
| `TOILE-UI-385` | `INV` | A selection MUST drop an element the board no longer holds, a peer's deletion included. | this spec section 2 | `ambre_toile::logic::convergence_tests::selection_data_names_the_ids_a_peer_deleted` -- a peer's delete applied, the selection's data names the lost id and only it; `ambre_toile::ui::tool::machine::tests::a_selection_drops_the_ids_the_board_lost` -- the view's reduction drops those ids and keeps the others in order; `ambre_toile::ui::view::driver::view_tests::a_peer_deletion_reaches_the_selection_through_update` -- that answer, drained by the frame, reaches the view's selection | none | verified |
| `TOILE-UI-035` | `INV` | A connector MUST be pickable: a click on an arrow, on its line or on its caption, MUST be able to name it. | this spec section 2; `features/ambre-spec-toile-connectors.md section 3` | `ambre_toile::ui::label::tests::a_click_on_the_line_picks_the_arrow`; `ambre_toile::ui::label::tests::a_click_on_the_caption_picks_the_arrow`; `ambre_toile::ui::label::tests::the_top_most_arrow_wins` | none | verified |
| `TOILE-UI-349` | `INV` | A picked connector MUST be selectable, so an arrow can be deleted, re-aimed, restyled and reordered like anything else on the board. | this spec section 2; `features/ambre-spec-toile-connectors.md section 4` | `ambre_toile::ui::arrow::tests::an_arrow_answers_delete_and_the_z_order`; `ambre_toile::ui::arrow::tests::a_release_over_a_shape_re_aims_that_end` -- together, what a selected arrow answers; structural -- the selected arrows are a list of their own beside the selected elements (`TOILE-UI-354`), and an arrow has no box, so it joins no marquee, group or transform | none | verified |
| `TOILE-UI-386` | `INV` | A selected arrow MUST stay selected wherever the camera moves, and leave the selection only when the board loses it. | this spec section 2 | `ambre_toile::ui::view::driver::view_tests::a_selected_arrow_outlives_the_frame_and_leaves_with_the_board` | none | verified |
| `TOILE-UI-525` | `INV` | On a selection that holds elements and arrows, a delete and each z-order entry MUST act on both as one undo item. Every other command acts on the elements alone. | this spec section 3; `TOILE-351`; section 5 | `ambre_toile::ui::view::driver::view_tests::a_mixed_selection_deletes_and_reorders_as_one` -- the one command each sends | none | verified |
| `TOILE-UI-034` | `OBS` | The selection box and its handles MUST follow a single element's rotation. | this spec section 3 | `ambre_toile::ui::render::tests::overlay_rotates_box_and_handles_for_a_rotated_element`; `ambre_toile::ui::tool::machine::tests::hover_handle_follows_the_element_rotation` | none | verified |
| `TOILE-UI-229` | `OBS` | A single selection MUST wear an accent outline that follows the shape, its rounded corners included, and four hollow corner squares, a group excepted (`TOILE-UI-391`). | this spec section 3, what a selection looks like | `ambre_toile::ui::render::tests::overlay_draws_box_and_handles_for_single_selection` -- one outline outside the shape and four hollow squares; `ambre_toile::ui::render::tests::the_outline_follows_the_rounded_corners_of_the_shape` -- one arc per rounded corner | none | verified |
| `TOILE-UI-442` | `OBS` | A single shape MUST wear a rotate handle, and a drag of it under `Shift` MUST snap the angle to 15 degrees. | this spec section 3; `TOILE-UI-229`; `research/ambre-toile-open-choices-study.md` section 2 | not built | unbuilt -- lands with the `Toile takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TOILE-UI-230` | `OBS` | A multi-selection MUST wear an upright union box and no resize handle, having no shared angle to resize along. | this spec section 3; section 4 | `ambre_toile::ui::render::tests::a_multi_selection_wears_an_upright_union_box_and_no_resize_handle` -- two elements, one turned: one upright box over both, and no stem, no knob and no corner handle | none | verified |
| `TOILE-UI-391` | `OBS` | A selected group MUST wear no corner square: its box is derived and cannot be stretched. It MUST keep its rotate handle, since the context panel offers no angle for a group. | this spec section 3; `TOILE-155` | `ambre_toile::ui::render::tests::overlay_draws_no_corner_square_for_a_selected_group` -- the group's box and its rotate knob paint, and no corner square does | none | verified |
| `TOILE-UI-392` | `INV` | A press on the edge of a selected group's box MUST NOT start a resize. | this spec section 3; `TOILE-155` | `ambre_toile::ui::tool::machine::tests::a_press_on_a_selected_groups_edge_starts_no_resize` -- a press on a corner and on a side starts no transform and the hover offers no resize cursor, while the rotate knob still turns the group | none | verified |
| `TOILE-UI-231` | `OBS` | A locked element MUST NOT wear a selection box. | this spec section 3 | `ambre_toile::ui::tool::machine::tests::selection_bounds_skips_a_locked_element` -- a locked-only selection has no box, and a mixed selection's box covers the unlocked element alone | none | verified |

### 1.2 Click an element

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-007` | `POST` | A click MUST resolve to the top-most enclosing group unless the user has entered that group's scope. | this spec section 2 | `ambre_toile::ui::tool::machine::tests::click_on_group_member_selects_top_most_group`; `ambre_toile::ui::tool::machine::tests::scoped_click_selects_the_member_inside_the_scope`; `ambre_toile::ui::tool::machine::tests::ungrouped_element_resolves_to_itself`; `ambre_toile::ui::tool::machine::tests::pointer_down_on_a_member_selects_the_group` | none | verified |
| `TOILE-UI-232` | `POST` | A click on an element already selected MUST keep the whole selection, so a multi-selection drags as one. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::a_click_on_a_selected_element_keeps_the_whole_selection` -- a marquee takes two stickies, and a press then a release on one keeps both | none | verified |
| `TOILE-UI-233` | `POST` | A click on empty board MUST clear the selection. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::a_click_selects_and_a_click_on_empty_board_clears` -- the view driven by a press and a release, the selection read after each click | none | verified |
| `TOILE-UI-234` | `FRAME` | A press MUST NOT write to the document. | this spec section 4 | type-level -- the press returns a local selection or nothing, and the command variant is reachable only from a release that moved | none | verified |

### 1.3 Drag over empty board

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-031` | `POST` | A marquee MUST take every element it covers. | this spec section 2 | `ambre_toile::ui::hit::tests::marquee_selects_covered_elements`; `ambre_toile::ui::view::driver::view_tests::a_marquee_takes_what_it_covers` -- a marquee drawn through the board view selects the note it covers and not the other | none | verified |
| `TOILE-UI-524` | `POST` | A marquee MUST take every arrow whose half-way point it holds. | this spec section 2; `TOILE-UI-031` | `ambre_toile::ui::view::driver::view_tests::a_marquee_takes_the_arrows_it_covers` -- the whole arrow, then one end of it alone | none | verified |
| `TOILE-UI-235` | `POST` | A marquee MUST mark the elements it would select while it is dragged, and replace the selection on release. | this spec section 3; `research/ambre-toile-open-choices-study.md` section 3, ruled by the owner on 2026-12-10 | not built | unbuilt -- lands with the `Toile takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TOILE-UI-236` | `POST` | A marquee MUST return the same target a click on the same element would return. | this spec section 2; section 4 | `ambre_toile::ui::tool::machine::tests::marquee_resolves_a_member_to_its_group` -- a marquee over a member resolves to the top-most group, the target a click returns | none | verified |
| `TOILE-UI-237` | `POST` | A rotated element MUST be judged by the shape the user sees, not by the upright box around it. | this spec section 2 | `ambre_toile::ui::hit::tests::marquee_judges_a_rotated_element_by_its_rotated_box` -- a marquee over the unrotated tip of a rotated long rect misses, and one over the rotated shape takes it | none | verified |
| `TOILE-UI-238` | `FRAME` | A marquee MUST NOT take a locked element or a group node. | this spec section 2 | `ambre_toile::ui::hit::tests::a_marquee_skips_a_locked_element_and_a_group_node` -- a locked element, a group node and a free element under one marquee: the free one alone taken | none | verified |

### 1.4 Enter and leave a group scope

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-032` | `POST` | A double-click MUST enter one nesting level of the group under it. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::a_double_click_enters_one_nesting_level` -- a leaf two groups deep, double-clicked twice through the view: the outer scope with the inner group selected, then the inner scope with the leaf | none | verified |
| `TOILE-UI-239` | `POST` | `Escape` MUST leave the scope and clear the selection in one press. | this spec section 3; `features/ambre-spec-toile-tools.md`; `research/ambre-toile-choices-study.md` section 3 | `ambre_toile::ui::view::driver::view_tests::escape_leaves_the_scope_and_clears_the_selection_in_one_press` -- one key event through the view empties both | none | verified |
| `TOILE-UI-240` | `FRAME` | A double-click on an element in no group MUST NOT change the scope. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::a_double_click_on_an_ungrouped_element_keeps_the_scope` -- an element in no group double-clicked with no scope, then with one entered: the scope as it was each time | none | verified |

### 1.5 Select the whole board

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-033` | `POST` | Select-all MUST cover the whole board, not the part the UI thread holds. | this spec section 3; section 4 | `ambre_toile::logic::convergence_tests::board_ids_returns_every_element` -- Logic answers every element id, off-screen included, and select-all selects that list; `::board_ids_covers_an_element_the_order_omits` -- the answer reads the element map, so an element the `layers` order omits is still in it; `ambre_toile::ui::view::driver::view_tests::each_select_all_asks_for_the_board_as_it_is_now` -- each select-all asks Logic again, so an element a peer adds since is in the next one | none | verified |
| `TOILE-UI-241` | `POST` | Select-all MUST obey the exclusions a pick obeys: no locked element, no group node. | this spec section 3 | `ambre_toile::logic::convergence_tests::board_ids_excludes_locked_and_group_nodes` -- the board's id list carries the unlocked members and neither a locked element nor a group node; `ambre_toile::logic::state::groups::tests::a_locked_group_locks_its_members_on_every_peer` -- nor a member of a locked group | none | verified |
| `TOILE-UI-242` | `FRAME` | Select-all MUST NOT alter the group scope the user has entered. | this spec section 3 | structural -- the walk writes the id list and the redraw flag, and no other field | none | verified |
| `TOILE-UI-396` | `POST` | A select-all answer MUST NOT overwrite a selection change the user makes after asking for it. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::a_selection_change_before_the_select_all_answer_wins` -- an `Escape`, then a click on the empty board, each before the answer: the selection stays empty | none | verified |
| `TOILE-UI-541` | `POST` | A key, a copy or a cut right behind a select-all MUST act on the whole board, and never on the selection it replaces. | this spec section 3; `TOILE-UI-033` | `ambre_toile::ui::view::driver::view_tests::an_act_right_behind_a_select_all_takes_the_whole_board` -- seven acts sent before the answer, each against a real Logic state, end as the same acts sent after it; `ambre_toile::ui::view::driver::view_tests::a_select_all_left_behind_by_a_switch_holds_no_key` | none | verified |

### 1.6 Add to a selection

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-521` | `POST` | A click under `Shift` MUST add its target to the selection, or take it out when it is in, a group as one. A drag that starts so MUST move the selection, its target included. | this spec section 3; `TOILE-UI-007` | `ambre_toile::ui::view::driver::view_tests::a_shift_click_adds_an_element_and_takes_it_out`; `ambre_toile::ui::tool::machine::tests::a_shift_click_on_a_member_takes_the_group_as_one`; `ambre_belt::toile::tests::two_elements_dropped_in_a_frame_leave_with_it` -- by the real keys and presses, both ways, in Chrome and Firefox | none | verified |
| `TOILE-UI-522` | `POST` | A marquee under `Shift` MUST add what it covers to the selection. | this spec section 3; `TOILE-UI-031` | `ambre_toile::ui::view::driver::view_tests::a_shift_marquee_adds_what_it_covers` | none | verified |
| `TOILE-UI-527` | `FRAME` | A marquee or a click on empty board under `Shift` MUST NOT take anything out of the selection. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::a_shift_marquee_adds_what_it_covers` -- a marquee over an element already selected, then a click on nothing | none | verified |
| `TOILE-UI-523` | `POST` | A click under `Shift` on an arrow with no element over it MUST add the arrow to the selection, or take it out when it is in. | this spec section 3; `TOILE-UI-350` | `ambre_toile::ui::view::driver::view_tests::a_shift_click_adds_an_arrow_and_takes_it_out` | none | verified |
| `TOILE-UI-526` | `FRAME` | `Shift` MUST NOT open an editor or enter an embed on a click, and MUST NOT change a move, a resize or a drawing. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::shift_opens_nothing_and_changes_no_other_gesture` -- a resize and a drawing, each with and without the key; `ambre_toile::ui::view::driver::view_tests::a_shift_click_adds_an_element_and_takes_it_out` -- a move on both axes; `ambre_toile::ui::view::driver::view_tests::a_shift_click_selects_an_embed_and_enters_nothing` | none | verified |

* **Budget.** the content hit-test and input dispatch under 0.2 ms, one row of
  `ambre-spec-budgets.md section 2`. It is a walk over the culled set, which the spatial index
  already bounds (`TOILE-005`), and no bench measures it. A stroke costs the distance to every
  segment of its outline, which the cull does not bound.
* **Boundary.** none: a selection is view state on the UI thread, where `UI-THREAD-004` bans a
  network, crypto or persistence path. It leaves the client only as presence, sealed like any other
  frame (`ZK-005`).
* **Verification.** 41 `verified`, 2 `unimplemented`. What holds is the geometry, what `Shift` adds,
  and select-all with the pick's exclusions. A locked element wears no box, and a deleted one leaves
  the selection. A click, a marquee, a scope and `Escape` are driven through the view. A hairline
  answers one screen reach at every zoom.

---

## 2. MODEL

**Containers.** None. A selection writes nothing; the commands it feeds do.

**View state.** A list of element ids and a list of arrow ids, plus the group scope the user has
entered -- one optional id, never synced. An arrow has no box, so it stays out of the first list.

**Picking, in steps:**

1. map the pointer to world through the camera inverse
   (`features/ambre-spec-toile-viewport.md`);
2. walk the culled sequence front to back, which is the paint order reversed;
3. skip a locked element, a member of a locked group and a group node, none of which is a pick target
   (`TOILE-UI-006`). A right-click that finds nothing walks again for a locked element
   (`TOILE-UI-535`);
4. undo the element's rotation, then test the geometry in its unrotated frame. A rectangle
   contains, an ellipse tests its normalized radius, a triangle and a closed path test the winding.
   An open path and a freehand stroke test the distance to their outline against half the stroke
   width, floored at a pick radius (`TOILE-UI-225`). That radius is four screen pixels, divided by
   the zoom at the press, so a hairline answers the same reach at every zoom. A marquee uses no
   floor: it tests whether a corner lies on the outline;
5. the first element that passes wins (`TOILE-UI-005`);
6. resolve the hit against the group scope (`TOILE-UI-007`).

**Resolving a hit to a target.** Every element carries the id of its immediate enclosing group. With
no scope entered, the walk climbs that edge to the top-most group, so a group transforms as one.
Inside a scope, it stops one level below the scope, so a click reaches a member or an immediate
sub-group. A hit outside the scope falls back to the top-most group.

**The marquee, in steps:** take every element whose bounds the rectangle fully contains. For one
that straddles the border, keep it when the rectangle holds its centre or when its geometry contains
that centre. Skip a locked element and a group (`TOILE-UI-031`, `TOILE-UI-238`).

An arrow is taken when the rectangle holds the point half-way along it (`TOILE-UI-524`). That point
is the centre of a line, and the place of its caption. A marquee over one end takes the shape there
and leaves the arrow.

The containment test reads the rotated box, the shape the user sees, not the unrotated bounds
(`TOILE-UI-237`). The marquee resolves each hit the way a click does: up the group chain to the
top-most group (`TOILE-UI-236`).

**A selection that loses an element.** A board change, a peer's deletion included, makes the view
fetch the selection's data again (`TOILE-UI-384`). The answer names the requested ids the board no
longer holds, and the view drops them from the selection (`TOILE-UI-385`). Ids are never reused, so an
answer to an older selection drops only ids that are gone for good.

**Handles.** For a single selection the box is four rotated edges with a square at each rotated
corner. A rotated rectangle drawn as a rectangle would degrade to its upright bounding box on the
surface. The pick reads a band around each corner and each side, so a side resizes without drawing a
square (`TOILE-UI-034`). A multi-selection keeps an upright union box.

**Code:**

* `crates/ambre-toile/src/ui/hit.rs` -- the exact tests and the marquee;
* `ui/tool.rs` -- the group resolution, the handle bands, the hover handle and the drop of lost ids;
* `ui/render.rs` -- the box, the handles and the rotation of both;
* `ui/view.rs` -- the scope, select-all and the right-click resolution.

---

## 3. SURFACE

**Triggers.**

| Trigger | Behaviour |
|---|---|
| a click on an element | selects the resolved target, replacing the selection, unless that element is already in it (`TOILE-UI-232`) |
| a click on empty board | clears the selection, on the release rather than the press (`TOILE-UI-233`) |
| a drag from empty board | draws a marquee and takes what it covers on release (`TOILE-UI-031`) |
| `Shift` with a click on an element or an arrow | adds it, or takes it out on the release (`TOILE-UI-521`, `TOILE-UI-523`) |
| `Shift` with a drag from empty board | draws a marquee and adds what it covers (`TOILE-UI-522`) |
| a double-click on a group | enters its scope, one level per press (`TOILE-UI-032`) |
| `Escape` | leaves the scope and clears the selection, both in one press (`TOILE-UI-239`) |
| `Ctrl/Cmd+A` | selects the board, lock and groups excluded (`TOILE-UI-033`, `TOILE-UI-241`); a key or a copy right behind it waits for the answer (`TOILE-UI-541`) |
| a right-click | keeps a selection it lands in, and collapses to the hit otherwise (`TOILE-UI-048`, `TOILE-UI-127`, `features/ambre-spec-toile-menus.md`) |

**What `Shift` does.** It extends the selection, and it changes no other gesture (`TOILE-UI-526`). A
press on a handle of a single selection still resizes. An element is added on the press, so the same
drag moves it with the rest. It is taken out on the release, and only when the pointer did not move.
The same drag from a selected element would else lose the element it holds.

`Ctrl` adds nothing: on the board it follows a link (`TOILE-112`).

**What a mixed selection answers.** A delete and the z-order entries take the elements and the arrows
together (`TOILE-UI-525`). A move needs nothing of an arrow, which follows its two ends. The style
panel shows and writes the elements. With arrows alone, it writes them all (`TOILE-352`).

**What a selection looks like.** A single shape wears four hollow corner squares and a 2 px accent
outline. The outline sits 4 px outside the shape and follows its rounded corners
(`TOILE-UI-229`). The shape wears no rotate handle: the angle field of the context panel turns it
(`TOILE-UI-442`). A single element tilts the whole set with it (`TOILE-UI-034`).

The gap keeps the outline off the shape's own stroke, so a selected shape still shows its border. A
hollow square marks a corner and hides no fill under it. The owner kept the look on 2026-12-10.

A multi-selection stays upright and wears its union box alone (`TOILE-UI-230`). A selected group
wears its box and keeps its rotate handle, because the panel offers no angle for a group. Its edge
starts no resize: its box is the union of its members (`TOILE-UI-391`, `TOILE-UI-392`). A locked
element is picked by a right-click alone, and wears no box on any surface (`TOILE-UI-231`). The
hovered handle drives the cursor (`features/ambre-spec-toile-tools.md`).

**What the user does not see.** A collaborator's selection: it travels as presence and paints as a
ghost outline, never as this box (`features/ambre-spec-toile-presence.md section 4`).

---

## 4. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The index pre-filters and the UI thread refines | testing exact geometry in the Logic thread | it moves every path and every stroke across a queue per click. The spatial index answers in the order of the visible count and indexes rotation-expanded boxes, so it over-approximates on purpose, and refining on the UI thread keeps the exact geometry next to the code that drew it |
| A group is not pickable and a click resolves upward | picking the group by its union bounds | it selects the group from empty space inside it. A group paints nothing, so a pick there is a pick on the space between its members, and resolving upward from a member is what makes a group behave as one object |
| The scope is peeled one level per double-click | a double-click reaching the leaf element directly | nesting is arbitrary, and a rule that jumps to the innermost member makes a two-level group unusable for a user who wanted the sub-group |
| A locked element is skipped by the pick, not greyed | keeping it pickable and refusing the transform later | locking exists to let a user draw over a background, so refusing the click is the whole feature. The right-click stays, so the lock has a way back. A visible difference would be noise on a board built of colour |
| A straddling element is judged by its centre | an exact intersection | it costs a tessellation per candidate per frame of the drag. The centre test is one point, and it is wrong only for a shape whose centre lies outside itself |
| A single selection rotates its box, a multi-selection does not | rotating the union box by the first member's angle | a multi-selection has no shared angle, so one member's angle tilts the box against the others |
| A marquee takes arrows with and without `Shift` | arrows under `Shift` alone | the same drag from an empty selection would take two different sets, and nothing on screen says why |
| An arrow is judged by its half-way point | any crossing of its line | a marquee over two shapes crosses every arrow that leaves them, and a delete would take arrows of the rest of the board |
| The panel styles the elements of a mixed selection | one style written on the arrows too | a note has no line, so a border set to none for the notes would make each arrow vanish |
| `Shift` never takes out what a marquee covers | a marquee that toggles each element | a second sweep over a crowded place would drop half of what the first one took |
| Selection stays out of the document | a selection register, synchronized | selection is per user and per moment. Persisting it puts a cursor in the history and makes two users fight over one field |

---

## 5. NOT BUILT, AND NOT YET RULED

* **A double-click never leaves a scope** (`TOILE-UI-032`). It enters one level, and only `Escape`
  goes back out, taking the selection with it in the same press (`TOILE-UI-239`). A user cannot step
  out one level and keep what they had.
* **A finger adds nothing to a selection.** The modifier is a key (`TOILE-UI-521`), and a phone has
  none.
* **Select-all takes no arrow** (`TOILE-UI-241`), while a marquee over the whole board takes them.
* **The group scope has no visible state.** It is a field on the view, and nothing on screen says
  which level a click will reach.
* **A scope on a deleted group lingers.** A peer that deletes or ungroups the entered group leaves the
  scope naming an id the board lost. It is harmless: no hit lies inside it, so every click resolves to
  the top-most group, and `Escape` clears it.
* **A rotate handle has no angle read-out and no constraint.** The design names neither a snap to
  fifteen degrees nor a displayed angle. A group alone keeps the handle, so a user cannot turn a
  group to a round value on purpose. A shape takes its angle from the field of the context panel.
