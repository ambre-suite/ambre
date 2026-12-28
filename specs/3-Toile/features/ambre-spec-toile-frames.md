# AMBRE -- FEATURE: FRAMES

**Type:** Vertical (feature)

> A frame is a titled region of the board. It holds the elements a user puts in it, paints behind
> them, and doubles as a slide when the board is presented.

A frame is an ordinary element with a membership list. That is why resizing one and deleting
one need no code of their own.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-011` | `INV` | A frame's children MUST paint after the frame: a child's place in the paint order MUST be later than its frame's. | this spec section 3 | `ambre_toile::logic::convergence_tests::frame_children_paint_after_their_frame` -- it creates both children before the frame so the clamp has to fire, and reads the paint order back. The two membership tests this row also cited never read that order. `ambre_toile::logic::state::groups::tests::the_frame_clamp_ends_on_a_duplicate_entry` -- the clamp ends on a paint order holding a duplicate entry; `ambre_toile::logic::convergence_tests::an_ungroup_into_a_frame_lifts_the_children_above_it` -- a framed group ungrouped: its children paint above the frame on both peers, and one undo restores the order | none | verified |
| `TOILE-348` | `INV` | What a frame takes MUST keep its own paint order as it rises above the frame, with what it holds and with the arrows that end on it. | this spec section 3; `TOILE-011` | `ambre_toile::logic::state::membership::tests::a_taken_group_rises_with_its_order_and_its_arrows` -- a group of two joined to a shape outside, all drawn before the frame | none | verified |
| `TOILE-049` | `INV` | An element MUST belong to at most one group or frame: joining a frame MUST detach it from its group. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_frame_children_detaches_from_a_group` -- both memberships are read back; `ambre_toile::logic::state::groups::cache_tests::a_member_listed_twice_leaves_its_group_for_a_frame` -- a member two concurrent adds listed twice leaves its group whole | none | verified |
| `TOILE-272` | `INV` | A frame MUST NOT count as its member an element the board no longer holds, even when its list still names it. | this spec section 3; `TOILE-120` | `ambre_toile::logic::convergence_tests::a_frame_entry_for_a_deleted_element_names_no_member` -- a frame add concurrent with the delete, read on both peers and on a fresh load of the stored bytes, each with caches equal to a rebuild | none | verified |
| `TOILE-051` | `CONC` | A frame's speaker-notes container MUST exist from its birth, so two peers editing it first MUST converge. | this spec section 3; `TOILE-029` | `ambre_toile::logic::convergence_tests::concurrent_notes_edits_converge` | none | verified |
| `TOILE-298` | `CONC` | A frame's member list MUST exist from its birth, so two peers each adding the first child to an empty frame at once MUST converge on a list holding each child once. | this spec section 3; `TOILE-029` | `ambre_toile::logic::convergence_tests::concurrent_first_children_of_one_frame_converge` -- both peer orders: the two lists equal, each child listed once, both children painting above the frame (`TOILE-011`), and each peer's caches equal to a rebuild | none | verified |
| `TOILE-252` | `CONC` | Two users naming one frame at once MUST converge on one writer's whole name. | this spec section 3; `TOILE-018` | `ambre_toile::logic::convergence_tests::concurrent_names_converge_on_one_whole_name` -- two peers naming one frame, converging on one of the two names entire | none | verified |
| `TOILE-253` | `OBS` | A frame MUST show its title on the board, outside its own box so nothing inside it is covered. A frame nobody named MUST show a placeholder in its place. | this spec section 4 | `ambre_toile::ui::render::tests::a_named_frame_reserves_a_title_band_above_itself` -- the band above the frame's own top edge, starting at its corner, widening with the title; `ambre_toile::ui::render::tests::an_unnamed_frame_reads_as_a_placeholder` -- the placeholder standing in, and never empty; `ambre_toile::ui::tool::machine::tests::an_unnamed_frame_can_still_be_pressed_by_its_band` -- the placeholder band takes a press; `ambre_toile::ui::render::tests::a_frame_title_is_drawn_above_the_frame_in_its_ink` -- the glyphs shaped with the shipped face, drawn above the frame's top edge in screen space, a title in the title ink and the placeholder in the secondary ink | none | verified |
| `TOILE-255` | `OBS` | A presentation MUST NOT paint a frame's title: a slide shows the board's content, not its structure. | this spec section 4; `TOILE-UI-083` | type-level -- the title pass has one call site, inside the content pass's `if !present`, so a slide cannot reach it | none | verified |
| `TOILE-340` | `INV` | A drop MUST put a frame in another one only when its whole box fits. | this spec section 3; section 5 | `ambre_toile::logic::state::membership::tests::a_frame_nests_only_whole` -- a frame across the edge, then inside; `ambre_toile::message::placement::tests::a_frame_takes_a_frame_whole_and_no_backdrop` -- a frame within, and one across the edge | none | verified |
| `TOILE-350` | `INV` | A drop MUST NOT put in a frame an element that covers it and reaches past it. | this spec section 3; section 5 | `ambre_toile::logic::state::membership::tests::a_frame_nests_only_whole` -- a backdrop larger than the frame, dropped over it; `ambre_toile::message::placement::tests::a_frame_takes_a_frame_whole_and_no_backdrop` -- a background of the very size of the frame is taken, and so is a banner wider than it | none | verified |
| `TOILE-345` | `CONC` | When two peers drop one element into two frames at once, every peer MUST read the same one of the two as its frame, and the next drop MUST leave the element in one list at most. | this spec section 3; `TOILE-266` | `ambre_toile::logic::state::membership::tests::two_drops_into_two_frames_read_as_one_holder` -- both lists name the element on both peers, one frame alone carries it, and one drop outside empties both lists; proptest -- `ambre_toile::logic::convergence_tests::two_peers_converge`, where each move and each create settles | none | verified |
| `TOILE-346` | `CONC` | An element dropped into a frame a peer deletes at the same time MUST stay on the board, where it was dropped. | this spec section 3; `TOILE-271` | `ambre_toile::logic::state::membership::tests::a_drop_into_a_frame_a_peer_deletes_keeps_the_element` -- both peers, their caches equal to a fresh load | none | verified |
| `TOILE-377` | `CONC` | Two frames drawn at once over one element MUST both stay, and every peer MUST read one same holder. | this spec section 3; `TOILE-345` | `ambre_toile::logic::state::slides::tests::two_frames_drawn_at_once_over_one_element_converge`; `ambre_toile::logic::convergence_tests::two_peers_converge` -- a drawn frame is one of the random operations | none | verified |
| `TOILE-UI-518` | `OBS` | A drag MUST outline each frame that its release would put a dragged element in, and no other frame. | this spec section 4; `TOILE-339` | `ambre_toile::ui::view::driver::view_tests::a_drag_outlines_the_frame_that_takes_it_and_escape_drops_it` -- over the board, then a frame, then another; `ambre_toile::ui::render::tests::a_receiving_frame_wears_the_outline_of_a_selected_shape` | none | verified |
| `TOILE-UI-520` | `OBS` | A dragged frame or group MUST paint its members at their new place during the drag. | this spec section 4; `TOILE-UI-270` | `ambre_toile::ui::view::driver::view_tests::a_dragged_frame_paints_its_members_with_it` -- a locked member painted at the offset of its frame, and the frame offered to itself by no outline | none | verified |

### 1.2 Add a selection to a frame

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-099` | `POST` | Adding elements to a frame MUST make each one a member. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_frame_children_adds_and_removes_membership` -- the membership is read back after an add of two; `ambre_app::shell::toile_entries::the_menu_adds_a_shape_to_the_frame_under_it` -- wasm tier, the entry of the menu, and one undo | none | verified |
| `TOILE-237` | `POST` | Removing elements from a frame MUST take each one out. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_frame_children_adds_and_removes_membership` -- its remove step: one of the two members leaves and the membership is read back without it; `ambre_toile::logic::convergence_tests::a_remove_takes_every_entry_a_concurrent_add_left` -- a member two concurrent adds listed twice leaves on both peers; `ambre_toile::logic::convergence_tests::an_undone_delete_after_a_concurrent_re_add_keeps_the_caches_whole` -- an undone delete finds the member a peer re-added already listed and lists it once, and one remove takes it out | none | verified |
| `TOILE-100` | `POST` | An element removed and added again in one gesture MUST end up last in the frame. | this spec section 3 | `ambre_toile::logic::structure_tests::a_member_removed_and_added_in_one_gesture_ends_last` -- the first of two members removed and added in one command, read back last | none | verified |
| `TOILE-048` | `POST` | A membership change MUST be one undo item, the clamping of the paint order included. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_clamped_membership_change_is_one_undo_item` -- it creates the child before the frame so the clamp fires, presses undo once, and reads both the membership and the paint order back | none | verified |
| `TOILE-101` | `FRAME` | An element the frame cannot take MUST NOT stop the rest: the frame itself, an id the board does not hold and a current member are skipped, and the other elements of the same gesture still join. | this spec section 3 | `ambre_toile::logic::structure_tests::an_ineligible_id_does_not_stop_the_rest` -- the frame itself, an unknown id and a current member in one gesture with an eligible element, which joins with no error | none | verified |
| `TOILE-102` | `FRAME` | A membership change that changes nothing MUST write nothing and broadcast nothing. | this spec section 3 | `ambre_toile::logic::structure_tests::a_membership_change_with_no_effect_writes_nothing` -- a current member added and a stranger removed: no change and no event | none | verified |
| `TOILE-050` | `FAIL` | A membership change aimed at an element that is not a frame MUST be refused, and MUST write nothing. | this spec section 3 | `ambre_toile::logic::structure_tests::a_membership_change_on_a_non_frame_is_refused` -- a shape named as the frame: the kind-mismatch error, no change, no member | none | verified |

### 1.3 Name a frame

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-247` | `POST` | Naming a frame MUST make the board hold that name, so every surface reading a frame's title reads what the user typed. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_named_frame_is_found_by_its_title` -- the name read back off the board, trimmed, and the search finding the frame by it; `ambre_toile::tests::chrome_ui::deck_panel_names_a_frame` -- the panel's field emitting that name for a deck frame and for one off it | none | verified |
| `TOILE-248` | `POST` | Naming a frame MUST be one undo item. | this spec section 3 | `ambre_toile::logic::convergence_tests::naming_a_frame_is_bounded_undoable_and_refused_off_a_frame` -- one undo takes the name and leaves the frame, and the redo brings it back; `ambre_toile::tests::chrome_ui::deck_panel_names_a_frame` -- one edit leaves the panel as one intent | none | verified |
| `TOILE-249` | `POST` | A name MUST be bounded, so no frame can carry a title the document cannot hold. | this spec section 3 | `ambre_toile::logic::convergence_tests::naming_a_frame_is_bounded_undoable_and_refused_off_a_frame` -- a title past the bound, read back cut to it | none | verified |
| `TOILE-250` | `FRAME` | A naming that changes nothing MUST write nothing and broadcast nothing. | this spec section 3 | `ambre_toile::logic::convergence_tests::naming_a_frame_is_bounded_undoable_and_refused_off_a_frame` -- the same name again, answering no delta and no event | none | verified |
| `TOILE-251` | `FAIL` | A naming aimed at an element that is not a frame MUST be refused, and MUST write nothing. | this spec section 3 | `ambre_toile::logic::convergence_tests::naming_a_frame_is_bounded_undoable_and_refused_off_a_frame` -- a sticky answering the kind-mismatch error, with no delta and its own body untouched | none | verified |

### 1.4 Press a frame's title

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-254` | `POST` | A press on a frame's title MUST select that frame. | this spec section 4 | `ambre_toile::ui::tool::machine::tests::a_press_on_a_frames_title_selects_the_frame` -- the board holding nothing under that point, and the press selecting the frame anyway; `ambre_toile::ui::tool::machine::tests::an_unnamed_frame_can_still_be_pressed_by_its_band` -- the same press over a placeholder; `ambre_app::shell::toile_entries::the_title_of_a_frame_selects_it_and_renames_it` -- wasm tier, a press on the title | none | verified |
| `TOILE-256` | `FRAME` | Selecting a frame by its title MUST NOT change the board: it MUST write nothing. | this spec section 4 | structural -- the press answers a selection change and the title branch reaches no command sink, so no write can leave it | none | verified |

### 1.5 Rename a frame in place

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-261` | `POST` | A double-click on a frame's title MUST open the editor on that title, carrying the title it replaces. | this spec section 4 | `ambre_toile::ui::tool::machine::tests::a_double_click_on_a_frames_title_edits_that_title` -- the band routes the gesture to the title; `ambre_toile::ui::edit::tests::the_editor_opens_on_a_frames_title` -- the editor targets the title, not the frame's body; `ambre_app::shell::toile_entries::the_title_of_a_frame_selects_it_and_renames_it` -- wasm tier, two presses, then the name typed | none | verified |
| `TOILE-262` | `FRAME` | An edit that types nothing over a frame nobody named MUST rename nothing: the placeholder is never written. | this spec section 4 | `ambre_toile::ui::edit::tests::an_untouched_placeholder_commits_nothing` | none | verified |
| `TOILE-UI-390` | `FAIL` | Given a pan that carries a frame off screen while its title is edited, the editor MUST NOT close: scrolling is not leaving. | this spec section 4; `features/ambre-spec-toile-text-editing.md` (`TOILE-UI-210`) | `ambre_toile::ui::view::driver::view_tests::a_title_editor_outlives_a_pan_and_leaves_with_the_board` -- the editor fetches its frame, a pan writes no rename, and the board's word that the frame is gone closes it with no write and one notice | none | verified |

### 1.6 Drop an element on a frame

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-339` | `POST` | A move that ends with the centre of an element inside a frame MUST make it a member of that frame, the top-most one where several overlap. A move that ends outside its frame MUST take it out. | this spec section 3 | `ambre_toile::logic::state::membership::tests::a_drop_joins_the_frame_under_it_and_leaves_the_one_behind` -- into a frame, within it, over to a second one, onto a third that overlaps it, then onto empty board; `ambre_toile::logic::state::membership::tests::each_dropped_element_is_judged_on_its_own` -- two elements of one drag, then an alignment; `ambre_toile::message::placement::tests::a_frame_takes_an_element_by_its_centre` -- the edge itself, one unit past it, and a turned frame; `ambre_belt::toile::tests::two_elements_dropped_in_a_frame_leave_with_it` -- by the real keys and presses, both ways, in Chrome and Firefox | none | verified |
| `TOILE-341` | `POST` | An element drawn, pasted, duplicated or born of a boolean operation MUST join the frame it lands in, by the rule of a drop. | this spec section 3; `TOILE-339` | `ambre_toile::logic::state::membership::tests::what_is_born_over_a_frame_joins_it` -- a shape, a stroke, a duplicate, the result of a union, then a copied frame whose member stays its own; `ambre_toile::logic::state::foreign_paste::tests::the_notes_of_a_split_join_their_frame` | none | verified |
| `TOILE-342` | `POST` | A drop MUST be one undo item: the place, the membership and the paint order go back together. | this spec section 3 | `ambre_toile::logic::state::membership::tests::a_drop_undoes_as_one` -- a drag from one frame to another, the three read back after one undo and one redo | none | verified |
| `TOILE-343` | `FRAME` | A drop MUST NOT take an element out of its group: a group joins a frame as one, by the centre of its box. | this spec section 3 | `ambre_toile::logic::state::membership::tests::a_group_joins_as_one` -- a group dropped in a frame, then one member dragged far outside it | none | verified |
| `TOILE-347` | `FRAME` | A frame moved or resized over an element MUST NOT take it, and a frame resized away from a member MUST keep it. | this spec section 3; section 6 | `ambre_toile::logic::state::membership::tests::a_frame_that_covers_an_element_takes_nothing` | none | verified |
| `TOILE-UI-519` | `FAIL` | `Escape` during a drag MUST drop the outline and leave every membership as it was. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::a_drag_outlines_the_frame_that_takes_it_and_escape_drops_it` -- no command leaves after the key, nor on the release that follows | none | verified |

### 1.7 Draw a frame

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-375` | `POST` | A frame drawn over elements MUST take each one that lies wholly inside it, and one undo MUST take back both. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_toile::logic::state::slides::tests::a_drawn_frame_takes_what_lies_wholly_inside` -- an element inside, one across the edge, a locked one, and a frame with its member | none | verified |
| `TOILE-376` | `POST` | A drawn frame MUST paint under each element the board already holds. | this spec section 3; derived | `ambre_toile::logic::state::slides::tests::a_drawn_frame_takes_what_lies_wholly_inside` -- the frame is first in the paint order | none | verified |
| `TOILE-378` | `FRAME` | A drawn frame MUST NOT take an element that crosses its edge, that is locked, or that a container already holds. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_toile::logic::state::slides::tests::a_drawn_frame_takes_what_lies_wholly_inside` -- the three stay where they were, in the container they had | none | verified |

### 1.8 Move a frame

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-344` | `POST` | A moved frame MUST carry its members, however deep the frames and the groups inside it go, a locked member included, and each of them once. | this spec section 3; `TOILE-033` | `ambre_toile::logic::state::membership::tests::a_container_carries_its_locked_members` -- a drag, a drag that names the members too, and an alignment; `ambre_toile::logic::state::membership::tests::a_frame_nests_only_whole` -- a frame in a frame; `ambre_toile::logic::state::membership::tests::a_drop_ends_on_two_frames_that_hold_each_other` -- a cycle two peers wrote | none | verified |
| `TOILE-371` | `POST` | A write of `X` or `Y` in the position section MUST move the element as a drag to that place does. | this spec section 3; `TOILE-344`; `TOILE-339`; `CHROME-688` | `ambre_toile::logic::state::membership::tests::a_written_place_carries_the_members` -- a frame carries its members, a locked one included, each write is one undo step, and a shape written into a frame joins it; `ambre_toile::logic::state::membership::tests::a_written_place_keeps_the_axis_a_peer_moved` | none | verified |
| `TOILE-349` | `FRAME` | A moved frame MUST NOT move an element it does not hold, though the element lies in its box. | this spec section 3; `TOILE-345` | `ambre_toile::logic::state::membership::tests::a_frame_that_covers_an_element_takes_nothing` -- a bystander in the box of a dragged frame; `ambre_toile::logic::state::membership::tests::two_drops_into_two_frames_read_as_one_holder` -- an element on the list of a frame that does not hold it | none | verified |

* **Budget.** the membership change under 1 ms, the transform-command row of
  `ambre-spec-budgets.md section 1`. The clamp reads the paint order once per frame that takes
  something, and no bench measures it.
* **Boundary.** none of its own: a frame and its membership live in the Logic thread's document and
  leave as bytes the Sync worker seals (`ZK-001`).
* **Verification.** 45 `verified`. What holds is membership as data and what a drop makes of it. So
  do the title, and what a press or a double-click on it does. An element joins one frame, detaches
  from its group and paints after it in one undo item, and the notes and the name converge. The
  membership gesture is driven through what it refuses and skips, and the title's glyphs are read
  back.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| adds a shape to a frame | adds the same shape to another frame | the shape in one of the two frames, never in both | the shape in the frame that won, and no duplicate | `logic::convergence_tests::set_frame_children_detaches_from_a_group` |
| drags a shape into a frame | drags the same shape into another frame | the shape on both lists | the shape in one frame, the same on both screens, until the next drop (`TOILE-345`) | `logic::state::membership::tests::two_drops_into_two_frames_read_as_one_holder` |
| drags a shape into a frame | deletes that frame | the shape where Alice dropped it, in no frame | the shape alone on the board (`TOILE-346`) | `logic::state::membership::tests::a_drop_into_a_frame_a_peer_deletes_keeps_the_element` |
| adds a shape to a frame | brings that shape to the back | the membership, and a paint order the clamp corrected | the shape above its frame on both screens (`TOILE-011`) | `logic::convergence_tests::frame_children_paint_after_their_frame` |
| adds the first shape to an empty frame | adds another shape to the same frame at the same moment | one member list holding both shapes, each once | both shapes in the frame, above it, on both screens (`TOILE-298`) | `logic::convergence_tests::concurrent_first_children_of_one_frame_converge` |
| edits the frame's speaker notes | edits the same notes at the same moment | both sentences, character by character | one merged text, with neither sentence lost | `logic::convergence_tests::concurrent_notes_edits_converge` |
| draws a frame around a shape | draws another frame around the same shape | both frames, with the shape on both lists | the shape in one frame, the same on both screens (`TOILE-377`) | `logic::state::slides::tests::two_frames_drawn_at_once_over_one_element_converge` |
| deletes the frame | moves a child of it | the frame gone; the child moved and no longer a member | the child alone on the board | `logic::convergence_tests::caches_match_a_full_rebuild` |
| names the frame "Agenda" | names it "Roadmap" at the same moment | one of the two names, whole | the same title on both screens, never a blend (`TOILE-252`) | `logic::convergence_tests::concurrent_names_converge_on_one_whole_name` |

Deleting a frame does not delete its members: only a group cascades
(`features/ambre-spec-toile-groups.md`).

---

## 3. MODEL

**Containers.** A frame is an element of the `elements` map whose kind is the frame kind. It owns two
nested containers, both declared in `ambre-spec-toile-schema.md section 3`: a membership list, and a
speaker-notes text. Its optional layout register belongs to
`features/ambre-spec-toile-auto-layout.md`.

**Commands** (`ambre-bus`): `SetFrameChildren { frame, add, remove }`, `RemoveFromFrames { ids }` and
`RenameFrame { frame, name }`, each meant as one undo item. `RemoveFromFrames` names no frame: the
handler takes each id out of every frame whose list holds it (`TOILE-UI-149`). Creating, moving,
resizing, rotating, reordering and deleting a frame use the ordinary element commands
(`features/ambre-spec-toile-elements.md`).

**Steps, when membership changes:**

1. resolve the frame and refuse anything that is not one (`TOILE-050`). A missing frame answers
   the unknown-element error, and an element of another kind answers the kind-mismatch error;
2. remove the listed ids from the membership list first, so a remove and an add of one id re-appends
   it at the end (`TOILE-099`, `TOILE-100`);
3. for each added id, skip the frame itself, an id the board does not hold, and a current member,
   without stopping the gesture (`TOILE-101`);
4. detach each survivor from its enclosing group, so it belongs to one group or frame
   (`TOILE-049`);
5. stop and write nothing when neither list changed (`TOILE-102`);
6. prune a group the move emptied;
7. clamp to just above the frame what sits below it in the paint order (`TOILE-011`). Each child
   rises with all it holds and with the arrows that end on it (`TOILE-348`);
8. commit once, so the membership and the clamp undo together (`TOILE-048`).

**Which frame takes an element.** One pure rule answers, over the unturned boxes and their angles. The
engine writes by it and the view previews by it, so a drag never promises what its release does not
do (`TOILE-UI-518`).

* An element is taken by its centre, the edge of the frame included (`TOILE-339`).
* A frame is taken only whole (`TOILE-340`).
* An element that covers the frame and reaches past it is a backdrop, and stays under it
  (`TOILE-350`).
* The top-most frame wins. A nested frame paints above the one that holds it (`TOILE-011`), so the
  inner one takes the drop.

**Steps, when a gesture places elements.** A drag, a nudge by an arrow key and an alignment run them.
Each birth does too: a drawing, a paste, a duplicate, a boolean result (`TOILE-341`). An import
does not, since its file states the membership.

1. keep the elements the gesture moves by themselves. A locked one does not move, and one that
   another of them carries follows its container (`TOILE-344`);
2. move them with all they hold, then recompute the group boxes;
3. leave a member of a group to its group (`TOILE-343`);
4. ask the rule for the frame under each one. A frame the gesture carries is not a candidate, and
   each element is judged on its own;
5. take the element off every other frame's list, and add it to that frame's, unless it is there
   already;
6. commit once, with the move (`TOILE-342`).

A lock on a frame holds its box, its style and its place in the order. It still takes and gives members, as it
does through the menu: a template locks its frames so that a user can work inside them.

**Steps, when a frame is drawn** (`DrawFrame`). The user draws it around what they see, so it takes
what it encloses (`TOILE-375`). Left behind, those elements would stay in place when the slide moves.

1. create the frame under the whole paint order, so its page hides nothing (`TOILE-376`);
2. put it in the frame it lies in, by the rule above;
3. add each unlocked element that lies wholly inside and that no container holds (`TOILE-378`);
4. put it at the end of a written order of the show
   (`features/ambre-spec-toile-presentation.md`, `TOILE-FEAT-127`), and commit once.

**One element, one frame.** Two drops at once leave the element on two lists (`TOILE-345`). The
reader takes the enclosing group first, then the frame with the smallest id, so every peer names one
holder. That frame alone carries the element, in a move and in a copy. No peer repairs the lists:
the next drop writes one.

**A list entry can outlive its element.** A delete takes the id off every list that names it
(`TOILE-271`). A frame add concurrent with that delete still leaves the entry in the merged list.
A board stored before `TOILE-271` holds such entries too, since its delete wrote no frame list. The
read skips the entry, as the paint order skips a dead entry (`TOILE-120`), and no peer repairs it
(`TOILE-272`).

**An ungroup can hand children to a frame.** When no group encloses the group, the frame with the
smallest id that holds it takes the children (`TOILE-157`). The clamp then lifts them above it
(`TOILE-011`). Two peers that saw different frames holding the group can each pick their own, so the
children land in two frames. A concurrent frame add opens the same breach of `TOILE-049`.

**Steps, when a frame is named:**

1. resolve the frame and refuse anything that is not one (`TOILE-251`);
2. trim the name and cut it to the bound, so no title outgrows what the document carries
   (`TOILE-249`);
3. stop and write nothing when the name did not change (`TOILE-250`);
4. write it as one register and commit once (`TOILE-247`, `TOILE-248`).

**The name is one register, never a shared text.** A title is short and written by one person at a
time. The whole value converging on one writer is what a user expects, where a character-wise text
would interleave two titles into a third nobody typed. That is the opposite choice from the
speaker notes beside it, which two people do write together (`TOILE-051`).

**Why the containers are seeded at birth.** The notes text and the membership list are created in the
frame's own creation write, not on the first edit. A lazy per-peer seed would mint two rival
containers under one key, and the merge would keep one and drop the other user's sentences. The rule
is the format's (`TOILE-029`), and the frame is the place the code applies it (`TOILE-051`).

**Code:**

* `crates/ambre-toile/src/message/placement.rs` -- the rule that names the frame taking an element;
* `crates/ambre-toile/src/logic/state/membership.rs` -- what a move carries, and what a drop writes;
* `logic/state/slides.rs` -- the birth of a drawn frame and of a slide;
* `logic/state/frames.rs` -- the membership handler and the clamp;
* `logic/state/groups.rs` -- the tree helpers both frames and groups share;
* `logic/state/elements.rs` -- the birth seed of the two containers;
* `logic/state/derive.rs` -- the frame's paint node, and the snapshot the presentation pass takes of
  its declared children.

---

## 4. SURFACE

| Trigger | Sends |
|---|---|
| the frame tool, dragged on the board | `CreateElement` with the frame kind (`TOILE-UI-549`, `features/ambre-spec-toile-tools.md`) |
| a drag, a nudge or an alignment that ends over a frame | the command of that gesture, which also writes the membership (`TOILE-339`) |
| a press on a frame's title | nothing: the selection is the view's own (`TOILE-254`, `TOILE-256`) |
| a double-click on a frame's title | `RenameFrame`, once the edit closes (`TOILE-261`, `TOILE-262`) |
| a pan that carries the frame off screen, its title under edit | nothing: the editor stays open on the frame it fetched (`TOILE-UI-390`) |
| "Add to frame", in the context menu over a selection inside a frame | `SetFrameChildren` adding the selection (`TOILE-099`, `features/ambre-spec-toile-menus.md`) |
| "Remove from frame", in the same menu | `RemoveFromFrames` naming the selection (`TOILE-UI-149`), offered when a frame holds part of it (`TOILE-UI-384`) |
| typing in a deck row's name field | `RenameFrame` for that frame (`TOILE-247`, `features/ambre-spec-toile-presentation.md section 4`) |

**What a frame looks like.** A rectangle painted from its own style, before its members,
so it reads as a background rather than a box drawn over them. Its title sits above its top-left
corner, outside the box, in screen space so it keeps one size through the zoom (`TOILE-253`). A
press on it selects the frame, so a user grabs one without clicking through what is inside
(`TOILE-254`). A double-click renames it in place (`TOILE-261`), and a presentation drops the titles
with the grid (`TOILE-255`).

**A frame nobody named reads as a placeholder**, in the secondary ink, so every frame has something
to read and something to double-click (`TOILE-253`). The placeholder names no rank. The deck panel
numbers a frame by its place in the deck, and a second numbering here would call one frame two
different things. It is never written to the document, and an edit that types nothing over it
renames nothing (`TOILE-262`).

**What a drag shows.** The frame that would take the dragged element wears the outline of a selected
shape, without its handles (`TOILE-UI-518`). A frame that holds the element already shows nothing,
since the release would change nothing. The outline goes with the drag: on its release, on `Escape`
(`TOILE-UI-519`), and when the element moves away. A dragged frame paints all it holds at its new
place (`TOILE-UI-520`).

**The menu stays.** "Add to frame" and "Remove from frame" write the membership without a move
(`TOILE-UI-149`). An element removed that way still lies in the frame's box, and the next move that
ends there puts it back.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A frame is an element | a parallel container map, with a duplicated lifecycle and a per-frame stack | as an element, move, resize, rotate, delete and reorder apply for free and there is one paint order rather than one per frame; only the frame-specific content needs handlers |
| Membership is a stored list, written once by the drop | membership by containment, computed by each reader | an element the user removed from a frame would be back at the next read, and a resize of the frame would change what a slide holds. The list is what a peer, a copy and a presentation read |
| Membership is a stored list, written once by the drop | the context menu alone, which the earlier design carried | nobody found the entry, and a frame moved without what lay on it |
| The centre of an element decides | its whole box | a note half over the edge would stay out while the user sees it in. The centre is what a marquee judges by as well |
| The centre of an element decides | the place of the pointer | a paste, a nudge and an alignment have none, and one selection would join as a block |
| A frame joins only whole | the centre, as every other element | two slides side by side touch and overlap, and one would swallow the other |
| A drag writes the place and the membership in one command | a second command for the membership | an undo would take back half the gesture, and a peer could see the element between the two |
| A frame's name is one register | a character-wise text, like the speaker notes | a title is short and written by one person at a time. Two writers would interleave into a third title nobody typed, where a register converges on one of the two whole |
| The ordering rule is enforced, not assumed | trusting the writers | a concurrent reorder can put a child under its frame, and the frame would then paint over its own contents. Clamping is cheap and makes the nesting a property rather than a convention |
| The ordering rule is enforced, not assumed | painting the frame in a pass of its own | a frame painted in its own pass is always in front or always behind, so the paint order stops saying anything about two frames overlapping, and the author loses a control they had |
| An element belongs to one group or frame | multiple membership, resolved at derivation | a shape in a frame and in a group has two owners for one position, and the two would fight over it on every transform |
| A member entry for a deleted element is skipped, not repaired | pruning the entry when a peer reads it | it turns a read into a write, and every peer reading the board at once would write the same removal. The skip costs one lookup per asked id |
| Deleting a frame keeps its members | cascading like a group | it makes a frame dangerous to delete. A frame is a region, so removing the region should not remove what was inside it; a group is the opposite, because a group is a binding |
| The notes and membership containers are born with the frame | seeding them on first use | the concurrent-first-write collision is silent and loses user text, and it costs two empty containers per frame to make impossible |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The title's click target is an estimate.** The band's width is measured at six tenths of an em
  per character. The exact advance is known only once the text is shaped, and the target has to
  exist on a host with no font at all. A title of wide glyphs therefore reaches past its own band,
  and one of narrow glyphs stops short of it.
* **Two titles at the same corner overlap.** Nothing staggers the bands of two frames whose
  top-left corners meet, and the one painted last wins the click (`TOILE-254`).
* **Two unnamed frames read alike.** The placeholder carries no rank, so a board of unnamed frames
  shows the same words above each of them. What tells them apart is where they are.
* **The edited title does not hold its size through a zoom.** The editor's size is pinned when it
  opens, from the camera of that moment, while the painted band is screen space. Zooming mid-edit
  grows or shrinks the text being typed, and the committed title returns to the band's own size.
* **A resized frame does not carry its members.** The members keep their world positions, so shrinking
  a frame leaves them outside it. They stay its members (`TOILE-347`).
* **A slide in a slide.** A frame joins another one (`TOILE-340`). What that means for the
  presentation deck is not ruled
  (`features/ambre-spec-toile-presentation.md`).
