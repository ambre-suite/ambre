# AMBRE -- FEATURE: AUTO-LAYOUT

**Type:** Vertical (feature)

> A frame lays its children out by a rule instead of by their coordinates. The rule is a direction,
> a gap, a padding, an alignment on each axis and a sizing mode. The frame can fit what it holds.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The frame this feature constrains is
`features/ambre-spec-toile-frames.md`, and the group that is not a frame is
`features/ambre-spec-toile-groups.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-FEAT-005` | `INV` | Children MUST run along the rule's direction, in the frame's own order, one gap apart. | this spec section 3 | `ambre_toile::logic::autolayout::tests::horizontal_start_fixed_with_gap`; `::vertical_start_fixed_with_gap` -- each reads two boxes back where the second starts one gap past the first. The eleven other tests this row cited hold the eleven rules below, one each | none | verified |
| `TOILE-FEAT-038` | `INV` | A child MUST keep its size across the direction. | this spec section 3; `research/ambre-toile-open-choices-study.md` section 2, Figma keeps the size | `ambre_toile::logic::autolayout::tests::horizontal_start_fixed_with_gap`; `::vertical_start_fixed_with_gap` -- what the row above does not read: a ten-tall and a forty-tall child come back at their own heights | none | verified |
| `TOILE-FEAT-102` | `INV` | Across the direction, a child MUST sit where the cross alignment says: near, centred or far. A child larger than the box MUST start at its near edge. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_toile::logic::autolayout::tests::a_child_sits_where_the_cross_alignment_says` -- the three places, a child too large, and a wrap; `ambre_toile::logic::autolayout::tests::horizontal_start_fixed_with_gap`; `ambre_toile::logic::autolayout::tests::vertical_start_fixed_with_gap` | none | verified |
| `TOILE-FEAT-132` | `INV` | A stored field this build cannot read MUST show as its default, and an edit of another field MUST leave it as it was. A direction it cannot read MUST show as no rule. | this spec section 3; `SCHEMA-003` | `ambre_toile::logic::document::layout_keys::tests::a_value_of_a_later_build_shows_as_the_default_and_stays` | none | verified |
| `TOILE-FEAT-039` | `INV` | The children MUST go inside the frame's padding: the run MUST start at the padded corner. | this spec section 3 | `ambre_toile::logic::autolayout::tests::padding_offsets_origin` -- one child in a frame padded differently on each of its four sides, read back at the near two | none | verified |
| `TOILE-FEAT-040` | `INV` | The room the children have MUST be the padded room, so a far-packed run MUST stop at the inner edge and a wrapping run MUST break there. | this spec section 3 | `ambre_toile::logic::autolayout::tests::the_far_padding_bounds_the_room` -- a run packed far and a wrap, both against the right padding | none | verified |
| `TOILE-FEAT-041` | `INV` | The alignment MUST spend the room the children leave: packed near, centred, packed far, or spread with the two ends pinned. | this spec section 3 | `ambre_toile::logic::autolayout::tests::align_center`; `::align_end`; `::align_space_between` -- each reads every box back; `::horizontal_start_fixed_with_gap`; `::vertical_start_fixed_with_gap` -- the packed-near case, the two tests of `TOILE-FEAT-005` | none | verified |
| `TOILE-FEAT-042` | `INV` | Under the spreading alignment, a run of fewer than two children MUST pack at the near edge. | this spec section 3 | `ambre_toile::logic::autolayout::tests::space_between_single_child_falls_back_to_start` -- a spread with no interior gap has nothing to divide the room by, and this row is what happens instead of dividing | none | verified |
| `TOILE-FEAT-043` | `INV` | Under the filling mode, the children MUST share the leftover room equally. | this spec section 3 | `ambre_toile::logic::autolayout::tests::sizing_fill_shares_leftover` -- it reads two widths of forty-five back from two children ten wide; `ambre_toile::logic::autolayout::tests::a_fill_grows_only_what_can_grow` -- a child that keeps its size takes no share | none | verified |
| `TOILE-FEAT-103` | `INV` | Under the filling mode, a child MUST fill the direction of the layout alone, and keep its size across it. | this spec section 3; `research/ambre-toile-open-choices-study.md` section 2 | `ambre_toile::logic::autolayout::tests::sizing_fill_shares_leftover` -- the heights stay those of the children | none | verified |
| `TOILE-FEAT-044` | `INV` | Under the hugging and the fixed modes, each child MUST keep its own size along the direction. | this spec section 3 | `ambre_toile::logic::autolayout::tests::sizing_hug_equals_fixed` -- the two modes agree; `::horizontal_start_fixed_with_gap` -- the size is the child's own, where agreement alone would hold two modes that were both wrong | none | verified |
| `TOILE-FEAT-045` | `INV` | A child MUST NOT be shrunk to fit: children too big for the frame MUST overflow it at their own size. | this spec section 3; `research/ambre-toile-open-choices-study.md` section 2, Figma never shrinks a fixed child | `ambre_toile::logic::autolayout::tests::a_filled_frame_shrinks_no_child` -- on both axes | none | verified |
| `TOILE-FEAT-046` | `INV` | Under the wrapping direction, a child that would not fit the row MUST start a new one. | this spec section 3 | `ambre_toile::logic::autolayout::tests::wrap_breaks_rows` -- its third child wraps | none | verified |
| `TOILE-FEAT-104` | `INV` | Under the wrapping direction, rows MUST stack one gap apart, each as tall as its tallest child. | this spec section 3 | `ambre_toile::logic::autolayout::tests::wrap_breaks_rows` -- the wrapped child comes back one gap below a row as tall as its tallest member | none | verified |
| `TOILE-FEAT-047` | `INV` | Under the wrapping direction, each alignment MUST apply to each row on its own. | this spec section 3 | `ambre_toile::logic::autolayout::tests::wrap_align_per_row` -- its two rows hold two children and one and are each packed far against the same edge; `ambre_toile::logic::autolayout::tests::a_child_sits_where_the_cross_alignment_says` -- the alignment across | none | verified |
| `TOILE-FEAT-048` | `INV` | Spacing MUST never go negative: a run that overflows MUST extend past the frame rather than fold back on itself. | this spec section 3 | `ambre_toile::logic::autolayout::tests::overflow_does_not_produce_negative_spacing` -- the spreading alignment, where one floor guards all four: the room the alignment spends is measured once | none | verified |
| `TOILE-FEAT-049` | `INV` | A frame holding no children MUST place nothing, whatever its rule. | this spec section 3 | `ambre_toile::logic::autolayout::tests::empty_children_is_empty` -- it was cited under the combination row as though it held one of the combinations | none | verified |
| `TOILE-FEAT-030` | `INV` | A solved position MUST NOT reach the document. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_layout_rule_writes_no_solved_box` -- the children and the frame read back, after a derivation too; `ambre_toile::logic::state::layout_solve::tests::a_rule_places_what_its_frame_holds` | none | verified |
| `TOILE-FEAT-009` | `CONC` | Two users who change two fields of one rule at once MUST both keep their change. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_toile::logic::convergence_tests::concurrent_auto_layout_edits_converge` -- one turns the rule, the other changes its gap and its cross alignment; `ambre_toile::logic::convergence_tests::two_peers_converge` -- a set and a clear are two of the random operations | none | verified |
| `TOILE-FEAT-128` | `CONC` | A rule cleared while another user changes a field other than its direction MUST stay cleared. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_cleared_rule_stays_cleared_under_an_edit_of_its_gap` | none | verified |
| `TOILE-FEAT-129` | `CONC` | A rule that survives a clear made at the same moment MUST keep its gap, its padding, its alignments and its sizing. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_turned_rule_that_beats_a_clear_keeps_its_fields` -- each peer wins once | none | verified |
| `TOILE-FEAT-029` | `OBS` | A frame carrying a layout rule MUST place its children by that rule. | this spec section 3 | `ambre_toile::logic::state::layout_solve::tests::a_rule_places_what_its_frame_holds` -- on the board that writes and on a peer | none | verified |
| `TOILE-FEAT-135` | `INV` | A frame that fits MUST take the size of its content, its gaps and its padding. A wrapping one MUST keep its width. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_toile::logic::state::layout_solve::tests::a_frame_that_fits_follows_its_content` -- a card added, a card removed, and a frame in a frame; `ambre_toile::logic::autolayout::tests::a_fitted_frame_closes_on_its_children` | none | verified |
| `TOILE-FEAT-143` | `INV` | A turned child MUST take the upright room it covers. | this spec section 3 | `ambre_toile::logic::state::layout_solve::tests::a_turned_card_takes_its_upright_room` | none | verified |
| `TOILE-FEAT-144` | `INV` | A turned child MUST keep its size under the filling mode. | this spec section 3 | `ambre_toile::logic::state::layout_solve::tests::a_turned_card_takes_its_upright_room` | none | verified |
| `TOILE-384` | `INV` | A stored gap and each side of a stored padding MUST be read held inside the world bound. | this spec section 3; `TOILE-274` | `ambre_toile::logic::document::layout_keys::tests::a_length_wider_than_the_board_reads_as_wide_as_the_board` | none | verified |
| `TOILE-385` | `INV` | The solve MUST end on a frame that a peer put inside itself. | this spec section 3; `TOILE-306` | `ambre_toile::logic::state::layout_solve::tests::a_frame_in_itself_ends_the_solve` | none | verified |
| `TOILE-UI-600` | `OBS` | Each segment of the Layout section MUST lie inside its group, in each language. | this spec section 4; `TOILE-UI-572` | `ambre_app::shell::toile_edges::the_seats_of_the_layout_lie_in_their_group` -- wasm tier under the stylesheet, in English and in French | none | verified |

### 1.2 Give a frame a layout rule

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-FEAT-050` | `POST` | After a set the frame MUST carry exactly the rule given. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_auto_layout_add_change_clear` -- it reads the rule back after an add and after a change; `ambre_toile::logic::document::layout_keys::tests::each_value_reads_back_and_a_default_holds_no_key` -- each value of each field | none | verified |
| `TOILE-FEAT-130` | `POST` | A rule given to a frame that carries none MUST hold no field of an earlier rule. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_cleared_rule_stays_cleared_under_an_edit_of_its_gap` -- its second half | none | verified |
| `TOILE-FEAT-131` | `POST` | A copy of a frame MUST carry its rule. | this spec section 3; `ambre-spec-toile-clipboard.md` | `ambre_toile::logic::convergence_tests::a_copied_frame_keeps_its_layout_rule` -- with a rule, and with none | none | verified |
| `TOILE-FEAT-099` | `POST` | After a clear the frame MUST carry no rule. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_auto_layout_add_change_clear` -- its clear step: the frame is read back holding none | none | verified |
| `TOILE-FEAT-051` | `POST` | A set MUST be one undo item: one `Ctrl+Z` MUST bring back the rule the frame carried before it. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_auto_layout_add_change_clear` -- its undo step undoes a change and reads the prior rule back, on the one commit the handler makes for every set. The undo of an add and the undo of a clear are not driven | none | verified |
| `TOILE-FEAT-031` | `POST` | A user MUST be able to give a frame a layout rule, change it and clear it. | this spec section 4 | `ambre_toile::ui::view::driver::tests::layout::the_panel_gives_a_frame_a_rule_and_takes_it_back` -- the write of the panel; `ambre_toile::tests::chrome_layout::a_press_on_a_direction_lays_the_frame_out` -- the press | none | verified |
| `TOILE-FEAT-136` | `POST` | A new rule MUST take the children in the order a reader meets them on the board. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_toile::logic::state::layout_solve::tests::a_new_rule_keeps_the_order_the_user_sees`; `ambre_toile::logic::autolayout::tests::the_reading_order_follows_the_direction` | none | verified |
| `TOILE-FEAT-139` | `POST` | After a clear, each child and the frame MUST stay where they were drawn, at the size they had. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_toile::logic::state::layout_solve::tests::a_cleared_rule_moves_nothing` -- one undo gives the rule and the earlier places back | none | verified |
| `TOILE-FEAT-052` | `FRAME` | A rule identical to the one already stored MUST NOT be written, and MUST NOT reach the other users. | this spec section 3 | `ambre_toile::logic::convergence_tests::an_unchanged_layout_rule_writes_nothing` | none | verified |
| `TOILE-FEAT-053` | `FRAME` | Clearing a rule a frame does not carry MUST write nothing, and MUST reach nobody. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_auto_layout_add_change_clear` -- its last step clears an already-cleared frame and asserts that no delta leaves | none | verified |
| `TOILE-FEAT-032` | `FAIL` | Only a frame MUST carry a layout rule: any other element MUST refuse one, and MUST say so. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_auto_layout_rejects_non_frame` -- the kind-mismatch notice and the absent delta | none | verified |
| `TOILE-FEAT-054` | `FAIL` | A rule aimed at an element the board does not hold MUST be refused. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_auto_layout_rejects_non_frame` -- its second half reads the absent delta alone. That refusal sends a notice of its own and no test reads it, which is beyond what the rule claims | none | verified |

### 1.3 Move, resize and copy what a rule places

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-FEAT-137` | `POST` | A child dropped in a laid-out frame MUST take the place among the others that its middle has reached. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_toile::logic::state::layout_solve::tests::a_dragged_card_takes_the_place_it_is_dropped_at`; `ambre_toile::logic::autolayout::tests::a_drop_takes_the_place_the_pointer_shows`; `ambre_toile::ui::view::driver::tests::layout::a_dragged_card_lands_where_the_bar_stood` | none | verified |
| `TOILE-UI-586` | `POST` | While a child is dragged over a laid-out frame, a bar MUST show the place it takes. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_toile::ui::view::driver::tests::layout::a_dragged_card_lands_where_the_bar_stood`; `ambre_toile::ui::view::driver::tests::layout::a_card_dropped_outside_leaves_the_frame`; `ambre_toile::logic::autolayout::tests::the_bar_marks_the_gap_of_the_place` | none | verified |
| `TOILE-UI-577` | `POST` | An arrow key MUST move a lone child of a laid-out frame one place in the order. | this spec section 4 | `ambre_toile::ui::view::driver::tests::layout::an_arrow_moves_a_card_one_place` -- each way, and both ends | none | verified |
| `TOILE-FEAT-138` | `POST` | A resize of a frame that fits its content MUST fix the frame at the size the user gave. | this spec section 3 | `ambre_toile::logic::state::layout_solve::tests::a_resize_fixes_a_frame_that_fits` -- the width of a wrapping one leaves it fitting | none | verified |
| `TOILE-FEAT-140` | `POST` | A resize of a child MUST change its own size by what the user dragged. | this spec section 3 | `ambre_toile::logic::state::layout_solve::tests::a_resize_of_a_card_changes_its_own_size` | none | verified |
| `TOILE-FEAT-141` | `POST` | A write inside a child MUST start from the place the board draws. | this spec section 3 | `ambre_toile::logic::state::layout_solve::tests::a_write_inside_a_card_starts_from_what_is_drawn`; `ambre_toile::logic::state::layout_solve::tests::a_combination_inside_a_card_lands_where_the_shapes_are` | none | verified |
| `TOILE-FEAT-142` | `POST` | A copy of children MUST land spaced as they are drawn. | this spec section 3; `ambre-spec-toile-clipboard.md` | `ambre_toile::logic::state::layout_solve::tests::a_copy_of_cards_keeps_what_is_drawn` | none | verified |
| `TOILE-UI-578` | `FRAME` | The panel MUST show the place of a child of a laid-out frame, and MUST NOT take an edit of it. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_toile::tests::chrome_layout::the_place_of_a_laid_out_element_takes_no_edit`; `ambre_toile::ui::view::driver::tests::layout::the_panel_model_names_the_rule_and_who_places` | none | verified |

### 1.4 Edit the rule in the panel

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-572` | `OBS` | The panel of one unlocked frame MUST show each field of its rule, and a press MUST write that field alone. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_toile::tests::chrome_layout::a_press_on_a_direction_lays_the_frame_out`; `ambre_toile::tests::chrome_layout::each_row_of_the_rule_writes_its_field`; `ambre_toile::ui::view::driver::tests::layout::the_panel_model_names_the_rule_and_who_places`; `ambre_toile::ui::layout::tests::a_row_shows_the_one_seat_the_frame_holds`; `ambre_toile::ui::layout::tests::a_direction_alone_gives_a_rule`; `ambre_toile::ui::layout::tests::a_length_out_of_range_reads_as_none`; `ambre_toile::ui::layout::tests::the_alignment_waits_while_no_room_is_left`; `ambre_toile::ui::view::driver::tests::layout::the_panel_gives_a_frame_a_rule_and_takes_it_back` | none | verified |

* **Budget.** the solve under 1 ms at 200 children, a row of `ambre-spec-budgets.md section 1`. A
  board with no rule pays for one test.
* **Boundary.** none of its own: a layout rule is written to the document, and `ZK-001` seals every
  payload before it leaves the client.
* **Verification.** 49 `verified`. The solver is tested alone, then through the board: two peers, an
  undo, and the caches of a peer that opens the board. The gestures start from the pointer, the key
  and the press.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| turns a frame's rule | changes its gap | both changes | the same rule on both boards (`TOILE-FEAT-009`) | `logic::convergence_tests::concurrent_auto_layout_edits_converge` |
| clears the rule | watches | no rule on the frame | free positioning again (`TOILE-FEAT-050`) | `logic::convergence_tests::set_auto_layout_add_change_clear` |
| gives a group a rule | watches | nothing | the request refused, and no delta (`TOILE-FEAT-032`) | `logic::convergence_tests::set_auto_layout_rejects_non_frame` |
| gives a frame a rule | watches | the rule | the children in a row on both boards (`TOILE-FEAT-029`) | `logic::state::layout_solve::tests::a_rule_places_what_its_frame_holds` |
| clears the rule | adds a child meanwhile | the drawn places, and the child | the child where Bob put it | none -- accepted by the owner on 2026-12-26 |

---

## 3. MODEL

**Container.** One key per field, in the map of the frame (`ambre-spec-toile-schema.md section 3`). The
direction carries the rule: with no `layout_direction`, the frame has free positioning. A field at its
default holds no key. Each key converges by the map's own last-writer-wins, and no seeding is owed.

**The rule** (`ambre-bus`):

```rust
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutoLayout {
    pub direction: Direction,   // Horizontal | Vertical | Wrap
    pub gap:       Px<Board>,
    pub padding:   Padding,     // top, right, bottom, left: named sides, the bytes of [f64; 4]
    pub align:     Align,       // Start | Center | End | SpaceBetween
    pub sizing:    Sizing,      // Hug | Fill | Fixed
    pub cross:     CrossAlign,  // Start | Center | End
}
```

**Commands.** `EditLayout { frame, edit }` changes one field. A direction gives a rule to a frame that
has none, and no direction clears it. `StepInLayout { id, step }` moves a child one place. Each is one
commit, so one undo item.

**Steps, when the rule is set:**

1. refuse an element that is not a frame, so a group keeps free positioning (`TOILE-FEAT-032`), and
   refuse an element the board does not hold (`TOILE-FEAT-054`);
2. write the fields that differ from what the frame reads as, and no other (`TOILE-FEAT-050`). A frame
   with no rule takes every field, so a key left by an earlier rule goes (`TOILE-FEAT-130`);
3. to clear, store each drawn box, then delete the direction alone (`TOILE-FEAT-139`).
   A gap changed meanwhile then brings no rule back
   (`TOILE-FEAT-128`), and a direction that wins finds its other fields (`TOILE-FEAT-129`);
4. stop when nothing was written (`TOILE-FEAT-052`, `TOILE-FEAT-053`). Otherwise commit once, so the
   set is one undo item (`TOILE-FEAT-051`), and ask for a fresh viewport.

A copy carries the whole rule under one word, `autolayout` (`TOILE-FEAT-131`).

**Where an element is.** The coordinate a child stores is not where it is drawn. The solve gives each
child its box, and every reader takes it from one function, `drawn_box`. The stored box has a type of
its own, `StoredBox`, so the compiler refuses a reader that takes one for the other.

The solve runs in two passes. The first goes from the inner frames outward and gives each frame that
fits its size (`TOILE-FEAT-135`). The second goes inward and gives each child its place.

**Steps, when a frame is solved:**

1. inset the frame box by its padding: that box is where the children go (`TOILE-FEAT-039`). It is
   the room the alignment and the wrap measure themselves against (`TOILE-FEAT-040`);
2. size each child on the main axis -- its own size (`TOILE-FEAT-044`), or an equal share of the
   leftover under `Fill` (`TOILE-FEAT-043`);
3. place the run from the alignment: packed at the start, centred, packed at the end, or spread
   with the two ends pinned (`TOILE-FEAT-041`). A spread of fewer than two children packs at the
   start instead (`TOILE-FEAT-042`);
4. keep each child's cross size (`TOILE-FEAT-038`, `TOILE-FEAT-103`), and place it by the cross
   alignment (`TOILE-FEAT-102`);
5. break the run into rows under `Wrap` (`TOILE-FEAT-046`), and align each row on its own
   (`TOILE-FEAT-047`).

The run follows the frame's own child list, along the rule's direction and one gap apart
(`TOILE-FEAT-005`). A frame holding no children solves to nothing (`TOILE-FEAT-049`). Overflow
never produces negative spacing: the children simply extend past the box (`TOILE-FEAT-048`), and no
child is shrunk to fit (`TOILE-FEAT-045`).

**The solve is deterministic**, and it is read-only: identical state gives every peer identical
boxes, and no box is written back (`TOILE-FEAT-030`).

**Code:**

* `crates/ambre-toile/src/logic/autolayout.rs` -- the solver, the reading order and the place of a drop;
* `logic/document/layout_keys.rs` -- the keys, their defaults and the write that spares the rest;
* `logic/state/autolayout.rs` -- the command, its guard and its accessor;
* `logic/state/layout_solve.rs` -- the two passes over the board, and `drawn_box`;
* `ui/layout.rs`, `chrome/layout.rs` -- the Layout section.

---

## 4. SURFACE

**The Layout section** stands in the panel of one unlocked frame, and in the sheet of a phone
(`TOILE-UI-572`). Its first row is the direction: free places, a row, a column, or rows that wrap. A
frame with a rule adds the size, the two alignments, the gap and the padding. A new rule has a gap and
a padding of 16 and a fixed size. The alignment along the direction is greyed while the size leaves no
room to share.

**On the board**, a child dragged inside its frame changes its place in the order, and a bar shows
where it lands (`TOILE-UI-586`). Dropped outside, it leaves the frame. An arrow key moves it one place
(`TOILE-UI-577`). The panel shows its place and does not edit it (`TOILE-UI-578`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The rule is shared and the solved boxes are not | writing the solved boxes into the document | they desynchronize from the rule they came from: the boxes are a function of the rule and of the children, so a second copy is a second truth that drifts the first time a write is lost. The rule is design intent, so it is the half that must converge |
| A key per field | one binary register for the whole rule | it loses a change: Alice turns the rule while Bob changes its gap, and one of the two is dropped. The mixture is what the two users asked for. The owner ruled it on 2026-12-26 |
| A clear deletes the direction alone | deleting each key | a peer that turns the rule at the same moment can win. The rule then stands with no gap and no padding, which nobody wrote |
| Only a frame carries a rule | letting a group carry one | it needs a derived box the group does not have: a group is a transform binding with no box of its own, so it has nothing to lay children out inside. Promoting it to a frame is the way to get a rule |
| The children order is the frame's own list | a separate layout order | it is a second list to keep convergent, and the frame's own list is already the order the author set and the one the paint pass follows |
| A frame that fits takes the size of its content | reading `Hug` as `Fixed` | the name then promises what the board does not do. The owner ruled on 2026-12-26 that the frame grows and shrinks |
| A clear stores the drawn boxes | giving each child back its earlier coordinate | the content jumps to a place nobody has seen since the rule came |

---

## 6. NOT BUILT, AND NOT YET RULED

* **Four paddings, one field.** The document holds a padding for each side, and the panel writes the
  four at once.
* **The refusal of a missing frame** (`TOILE-FEAT-054`) sends a notice that no test reads.
