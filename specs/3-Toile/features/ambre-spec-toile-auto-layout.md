# AMBRE -- FEATURE: AUTO-LAYOUT

**Type:** Vertical (feature)

> A frame lays its children out by a rule instead of by their coordinates. The rule is a direction,
> a gap, a padding, an alignment and a sizing mode.

**Frozen.** Laying out a frame by constraints is the vector-fabrication job, not the whiteboard one
(`features/ambre-spec-toile-engine.md section 5`). The code stays in the tree, earns no stabilization
budget and carries no
promise; it is a candidate for a later version or for removal.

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
| `TOILE-FEAT-043` | `INV` | Under the filling mode, the children MUST share the leftover room equally. | this spec section 3 | `ambre_toile::logic::autolayout::tests::sizing_fill_shares_leftover` -- it reads two widths of forty-five back from two children ten wide | none | verified |
| `TOILE-FEAT-103` | `INV` | Under the filling mode, a child MUST fill the direction of the layout alone, and keep its size across it. | this spec section 3; `research/ambre-toile-open-choices-study.md` section 2 | not built | unbuilt -- lands with the `Toile takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TOILE-FEAT-044` | `INV` | Under the hugging and the fixed modes, each child MUST keep its own size along the direction. | this spec section 3 | `ambre_toile::logic::autolayout::tests::sizing_hug_equals_fixed` -- the two modes agree; `::horizontal_start_fixed_with_gap` -- the size is the child's own, where agreement alone would hold two modes that were both wrong | none | verified |
| `TOILE-FEAT-045` | `INV` | A child MUST NOT be shrunk to fit: children too big for the frame MUST overflow it at their own size. | this spec section 3; `research/ambre-toile-open-choices-study.md` section 2, Figma never shrinks a fixed child | `ambre_toile::logic::autolayout::tests::a_filled_frame_shrinks_no_child` -- on both axes | none | verified |
| `TOILE-FEAT-046` | `INV` | Under the wrapping direction, a child that would not fit the row MUST start a new one. | this spec section 3 | `ambre_toile::logic::autolayout::tests::wrap_breaks_rows` -- its third child wraps | none | verified |
| `TOILE-FEAT-104` | `INV` | Under the wrapping direction, rows MUST stack one gap apart, each as tall as its tallest child. | this spec section 3 | `ambre_toile::logic::autolayout::tests::wrap_breaks_rows` -- the wrapped child comes back one gap below a row as tall as its tallest member | none | verified |
| `TOILE-FEAT-047` | `INV` | Under the wrapping direction, each alignment MUST apply to each row on its own. | this spec section 3 | `ambre_toile::logic::autolayout::tests::wrap_align_per_row` -- its two rows hold two children and one and are each packed far against the same edge; `ambre_toile::logic::autolayout::tests::a_child_sits_where_the_cross_alignment_says` -- the alignment across | none | verified |
| `TOILE-FEAT-048` | `INV` | Spacing MUST never go negative: a run that overflows MUST extend past the frame rather than fold back on itself. | this spec section 3 | `ambre_toile::logic::autolayout::tests::overflow_does_not_produce_negative_spacing` -- the spreading alignment, where one floor guards all four: the room the alignment spends is measured once | none | verified |
| `TOILE-FEAT-049` | `INV` | A frame holding no children MUST place nothing, whatever its rule. | this spec section 3 | `ambre_toile::logic::autolayout::tests::empty_children_is_empty` -- it was cited under the combination row as though it held one of the combinations | none | verified |
| `TOILE-FEAT-030` | `INV` | A solved position MUST NOT reach the document. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_layout_rule_writes_no_solved_box` -- the children and the frame read back, after a derivation too | none | verified |
| `TOILE-FEAT-009` | `CONC` | Two users who change two fields of one rule at once MUST both keep their change. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_toile::logic::convergence_tests::concurrent_auto_layout_edits_converge` -- one turns the rule, the other changes its gap and its cross alignment; `ambre_toile::logic::convergence_tests::two_peers_converge` -- a set and a clear are two of the random operations | none | verified |
| `TOILE-FEAT-128` | `CONC` | A rule cleared while another user changes a field other than its direction MUST stay cleared. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_cleared_rule_stays_cleared_under_an_edit_of_its_gap` | none | verified |
| `TOILE-FEAT-129` | `CONC` | A rule that survives a clear made at the same moment MUST keep its gap, its padding, its alignments and its sizing. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_turned_rule_that_beats_a_clear_keeps_its_fields` -- each peer wins once | none | verified |
| `TOILE-FEAT-029` | `OBS` | A frame carrying a layout rule MUST place its children by that rule. | this spec section 3 | not built | unbuilt -- lands with the `Auto-layout reaches a frame` Story (`ambre-roadmap.md` E6). The solver has no caller outside its own tests, so the rule moves nothing on screen, section 6 | unimplemented |

### 1.2 Give a frame a layout rule

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-FEAT-050` | `POST` | After a set the frame MUST carry exactly the rule given. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_auto_layout_add_change_clear` -- it reads the rule back after an add and after a change; `ambre_toile::logic::document::layout_keys::tests::each_value_reads_back_and_a_default_holds_no_key` -- each value of each field | none | verified |
| `TOILE-FEAT-130` | `POST` | A rule given to a frame that carries none MUST hold no field of an earlier rule. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_cleared_rule_stays_cleared_under_an_edit_of_its_gap` -- its second half | none | verified |
| `TOILE-FEAT-131` | `POST` | A copy of a frame MUST carry its rule. | this spec section 3; `ambre-spec-toile-clipboard.md` | `ambre_toile::logic::convergence_tests::a_copied_frame_keeps_its_layout_rule` -- with a rule, and with none | none | verified |
| `TOILE-FEAT-099` | `POST` | After a clear the frame MUST carry no rule. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_auto_layout_add_change_clear` -- its clear step: the frame is read back holding none | none | verified |
| `TOILE-FEAT-051` | `POST` | A set MUST be one undo item: one `Ctrl+Z` MUST bring back the rule the frame carried before it. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_auto_layout_add_change_clear` -- its undo step undoes a change and reads the prior rule back, on the one commit the handler makes for every set. The undo of an add and the undo of a clear are not driven | none | verified |
| `TOILE-FEAT-031` | `POST` | A user MUST be able to give a frame a layout rule, change it and clear it. | this spec section 4 | not built | unbuilt -- lands with the `Auto-layout reaches a frame` Story (`ambre-roadmap.md` E6). The command has no menu entry, no inspector row and no chord anywhere in the workspace, section 6 | unimplemented |
| `TOILE-FEAT-052` | `FRAME` | A rule identical to the one already stored MUST NOT be written, and MUST NOT reach the other users. | this spec section 3 | `ambre_toile::logic::convergence_tests::an_unchanged_layout_rule_writes_nothing` | none | verified |
| `TOILE-FEAT-053` | `FRAME` | Clearing a rule a frame does not carry MUST write nothing, and MUST reach nobody. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_auto_layout_add_change_clear` -- its last step clears an already-cleared frame and asserts that no delta leaves | none | verified |
| `TOILE-FEAT-032` | `FAIL` | Only a frame MUST carry a layout rule: any other element MUST refuse one, and MUST say so. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_auto_layout_rejects_non_frame` -- the kind-mismatch notice and the absent delta | none | verified |
| `TOILE-FEAT-054` | `FAIL` | A rule aimed at an element the board does not hold MUST be refused. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_auto_layout_rejects_non_frame` -- its second half reads the absent delta alone. That refusal sends a notice of its own and no test reads it, which is beyond what the rule claims | none | verified |

* **Budget.** the solve under 1 ms at 200 children, a row of
  `ambre-spec-budgets.md section 1`. It is a budget for a call nobody makes
  (`TOILE-FEAT-029`).
* **Boundary.** none of its own: a layout rule is written to the document, and `ZK-001` seals every
  payload before it leaves the client.
* **Verification.** 29 `verified`, 3 `unimplemented`. Tests hold each combination the solver pins,
  the far padding, and a filled frame too small for its children. That last test found a defect: a
  fill shrank a child below its own size, and the cross size now has a floor. Tests also read back
  the unchanged rule and the solved box that is never stored. What is owed is a caller for the
  solver and a gesture that sets a rule.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| turns a frame's rule | changes its gap | both changes | the same rule on both boards (`TOILE-FEAT-009`) | `logic::convergence_tests::concurrent_auto_layout_edits_converge` |
| clears the rule | watches | no rule on the frame | free positioning again (`TOILE-FEAT-050`) | `logic::convergence_tests::set_auto_layout_add_change_clear` |
| gives a group a rule | watches | nothing | the request refused, and no delta (`TOILE-FEAT-032`) | `logic::convergence_tests::set_auto_layout_rejects_non_frame` |
| gives a frame a rule | watches | the rule | the children where they already were (`TOILE-FEAT-029`) | none -- section 6 |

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

**Command** (`ambre-bus`): `SetAutoLayout { frame, layout }`, where an absent layout clears the rule.
One commit, so one undo item.

**Steps, when the rule is set:**

1. refuse an element that is not a frame, so a group keeps free positioning (`TOILE-FEAT-032`), and
   refuse an element the board does not hold (`TOILE-FEAT-054`);
2. write the fields that differ from what the frame reads as, and no other (`TOILE-FEAT-050`). A frame
   with no rule takes every field, so a key left by an earlier rule goes (`TOILE-FEAT-130`);
3. to clear, delete the direction alone. A gap changed meanwhile then brings no rule back
   (`TOILE-FEAT-128`), and a direction that wins finds its other fields (`TOILE-FEAT-129`);
4. stop when nothing was written (`TOILE-FEAT-052`, `TOILE-FEAT-053`). Otherwise commit once, so the
   set is one undo item (`TOILE-FEAT-051`), and ask for a fresh viewport.

A copy carries the whole rule under one word, `autolayout` (`TOILE-FEAT-131`).

**Steps, when a frame is solved:**

1. inset the frame box by its padding: that box is where the children go (`TOILE-FEAT-039`). It is
   the room the alignment and the wrap measure themselves against (`TOILE-FEAT-040`);
2. size each child on the main axis -- its own size (`TOILE-FEAT-044`), or an equal share of the
   leftover under `Fill` (`TOILE-FEAT-043`);
3. place the run from the alignment: packed at the start, centred, packed at the end, or spread
   with the two ends pinned (`TOILE-FEAT-041`). A spread of fewer than two children packs at the
   start instead (`TOILE-FEAT-042`);
4. keep each child's cross size (`TOILE-FEAT-038`), stretching only under `Fill`, and place it by the
   cross alignment (`TOILE-FEAT-102`);
5. break the run into rows under `Wrap` (`TOILE-FEAT-046`), and align each row on its own
   (`TOILE-FEAT-047`).

The run follows the frame's own child list, along the rule's direction and one gap apart
(`TOILE-FEAT-005`). A frame holding no children solves to nothing (`TOILE-FEAT-049`). Overflow
never produces negative spacing: the children simply extend past the box (`TOILE-FEAT-048`), and no
child is shrunk to fit (`TOILE-FEAT-045`).

**The solve is deterministic**, and it is read-only: identical state gives every peer identical
boxes, and no box is written back (`TOILE-FEAT-030`).

**Code:**

* `crates/ambre-toile/src/logic/autolayout.rs` -- the solver;
* `logic/document/layout_keys.rs` -- the keys, their defaults and the write that spares the rest;
* `logic/state/autolayout.rs` -- the command, its guard and its accessor.

---

## 4. SURFACE

**There is none** (`TOILE-FEAT-031`). No menu entry, no inspector row, no floating-bar control and no
chord emits the command. The style inspector that an earlier design placed it in
(`features/ambre-spec-toile-styles.md section 4`) carries no layout control. The rule can be written
by a test and by nothing a user can reach.

A frame with a rule is painted like a frame without one, because the solve never runs
(`TOILE-FEAT-029`). There is nothing on screen that says a frame carries a rule at all.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The rule is shared and the solved boxes are not | writing the solved boxes into the document | they desynchronize from the rule they came from: the boxes are a function of the rule and of the children, so a second copy is a second truth that drifts the first time a write is lost. The rule is design intent, so it is the half that must converge |
| A key per field | one binary register for the whole rule | it loses a change: Alice turns the rule while Bob changes its gap, and one of the two is dropped. The mixture is what the two users asked for. The owner ruled it on 2026-12-26 |
| A clear deletes the direction alone | deleting each key | a peer that turns the rule at the same moment can win. The rule then stands with no gap and no padding, which nobody wrote |
| Only a frame carries a rule | letting a group carry one | it needs a derived box the group does not have: a group is a transform binding with no box of its own, so it has nothing to lay children out inside. Promoting it to a frame is the way to get a rule |
| The children order is the frame's own list | a separate layout order | it is a second list to keep convergent, and the frame's own list is already the order the author set and the one the paint pass follows |
| The solver stays in the tree, frozen | removing it | it drops working geometry that is complete, passes, and costs nothing to keep |
| The solver stays in the tree, frozen | wiring it up and promising it | stabilizing it spends MVP time on another product's job |
| Hug and Fixed are one case for the solver | growing the frame from its children | it makes the frame box an output and the layout a fixed point. The frame box is an input here, so a rule that hugs its content and one that keeps a fixed size place the children identically |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The solver has no caller** (`TOILE-FEAT-029`). Thirteen tests cover every combination of
  direction, alignment and sizing; the derivation reads each element's stored coordinates and calls
  none of it. A frame's rule converges between peers and changes nothing anyone can see.
* **Nothing sets a rule** (`TOILE-FEAT-031`). Same shape as the boolean combinators
  (`TOILE-FEAT-018`): a command, a guard, a convergence belt, and no gesture. The freeze explains why
  no surface was built; it does not explain why the corpus described one.
* **Two refusals, two standards** (`TOILE-FEAT-032`, `TOILE-FEAT-054`). A rule aimed at a group
  reports a kind mismatch and the test reads the notice. A rule aimed at an element the board does
  not hold sends a notice too, and no test reads it. The rule claims the refusal alone.
* **A frame that hugs its content cannot grow.** The solver takes the frame box as an input, so
  `Hug` and `Fixed` place children the same way. The rule the name promises -- a frame that shrinks
  to what it holds -- needs the frame box to become an output. No code makes it one.
