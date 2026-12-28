# AMBRE -- FEATURE: VECTOR PATHS

**Type:** Vertical (feature)

> A user clicks a sequence of points and gets a shape of their own making, straight or curved. It is
> then an ordinary element of the board.

Drawing a path is a whiteboard gesture. Reshaping one afterwards is a vector-illustration gesture,
and this application is deliberately not that (`features/ambre-spec-toile-engine.md section 5`).

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-FEAT-006` | `INV` | Each combinator MUST be area-correct: a union is the two areas minus their overlap, an intersection is the overlap, a subtraction is the subject minus the union of the rest, an exclusion is the symmetric difference. | this spec section 3 | `ambre_toile::logic::boolean::tests::union_area_is_combined_minus_overlap`; `::intersect_area_is_overlap`; `::subtract_removes_the_clip`; `::exclude_is_symmetric_difference`; `::union_of_disjoint_keeps_both` -- a degenerate input; `::intersect_of_disjoint_is_empty` -- another; `::subtract_folds_over_multiple_clips` -- the subject against several clips | none | verified |
| `TOILE-FEAT-033` | `INV` | A combinator MUST return the same outline for the same inputs. | this spec section 3 | `ambre_toile::logic::boolean::tests::deterministic_across_runs` -- it calls the solver twice in one process and compares the SVG, so it holds one build against itself, which is the rule as stated. Nothing compares two builds or two platforms, which is the wider rule the row once carried | none | verified |
| `TOILE-FEAT-018` | `INV` | The union, the intersection and the subtraction MUST each be an entry of the bar, the panel, the context menu, the quick sheet and the palette, over several elements. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_toile::ui::view::driver::view_tests::opposites::two_pressed_shapes_become_one` -- two presses, then each entry; `ambre_belt::toile::tests::combine::two_shapes_become_one_that_moves_with_its_ink`; `ambre_toile::tests::chrome_combine::the_bar_opens_the_combinations`; `ambre_toile::tests::chrome_combine::the_panel_combines_the_shapes`; `ambre_toile::tests::chrome_combine::the_menu_combines_the_shapes`; `ambre_toile::tests::chrome_combine::the_quick_sheet_combines_the_shapes`; `ambre_toile::ui::combine::tests::each_entry_sends_its_rule`; `ambre_toile::ui::panel::tests::the_bar_of_several_drops_the_text` | none | verified |
| `TOILE-FEAT-112` | `INV` | The flatten tolerance MUST be finite and positive. | this spec section 3 | `ambre_toile::logic::boolean::tests::a_flatten_tolerance_is_finite_and_positive` -- the constructor refuses zero, a negative, NaN and infinity | none | verified |

### 1.2 Draw a path with the pen

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-057` | `POST` | Finishing a path MUST emit exactly one create. | this spec section 3 | `ambre_toile::ui::tool::machine::tests::pen_clicks_then_double_click_emits_path` -- it reads the one outcome the double-click returns. The two tests this row also cited drive a Shape and a Sticky, never the pen; `ambre_toile::ui::view::driver::view_tests::draw::clicks_then_a_double_click_make_one_straight_path` -- the clicks as a browser sends them | none | verified |
| `TOILE-UI-058` | `POST` | A node dragged out MUST make a curved segment. | this spec section 3 | `ambre_toile::ui::tool::machine::tests::a_dragged_pen_node_makes_a_curved_segment`; `ambre_toile::ui::view::driver::view_tests::draw::a_node_dragged_out_makes_a_curve` -- through the view | none | verified |
| `TOILE-UI-102` | `POST` | A node clicked without a drag MUST make a straight segment. | this spec section 3 | `ambre_toile::ui::tool::machine::tests::clicked_pen_nodes_make_straight_segments`; `ambre_toile::ui::view::driver::view_tests::draw::clicks_then_a_double_click_make_one_straight_path` -- the clicks as a browser sends them | none | verified |
| `TOILE-UI-103` | `FRAME` | Placing a node MUST NOT write to the document. | this spec section 3 | `ambre_toile::ui::tool::machine::tests::placing_a_pen_node_writes_nothing` -- what every press, drag and release answered; `ambre_toile::ui::view::driver::view_tests::draw::clicks_then_a_double_click_make_one_straight_path` -- the clicks as a browser sends them | none | verified |
| `TOILE-UI-104` | `FAIL` | A finish left with fewer than two distinct nodes MUST emit nothing. | this spec section 3 | `ambre_toile::ui::tool::machine::tests::a_pen_finish_on_one_node_emits_nothing` | none | verified |
| `TOILE-UI-105` | `FAIL` | A path abandoned by `Escape` or a tool change MUST emit nothing. | this spec section 3 | `ambre_toile::ui::tool::machine::tests::an_abandoned_pen_path_emits_nothing` -- `Escape` and a tool change; `ambre_toile::ui::view::driver::view_tests::draw::escape_and_another_tool_drop_the_drawing` -- through the view | none | verified |

### 1.3 Combine paths

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-FEAT-034` | `POST` | Combining MUST write one path element carrying the result and the style of section 3, and consume the sources in the same commit unless the caller keeps them. | this spec section 3, the style of the result; `research/ambre-toile-choices-study.md` section 2 | `ambre_toile::logic::state::boolean::tests::union_of_two_rects_makes_one_path_element`; `::boolean_is_one_undo_item`; `::keep_sources_leaves_inputs`; `ambre_toile::logic::convergence_tests::a_combined_path_wears_the_top_sources_style_and_a_cut_its_subjects` -- each combinator, the bottom source selected first; `ambre_toile::logic::state::boolean::tests::a_subtraction_cuts_the_bottom_shape` -- either one selected first | none | verified |
| `TOILE-FEAT-134` | `POST` | The result of a combination MUST take the place of the source whose style it keeps, in the paint order and in its group. | this spec section 3 | `ambre_toile::logic::state::boolean::tests::the_result_takes_the_place_of_its_source` | none | verified |
| `TOILE-FEAT-035` | `FRAME` | Combining MUST NOT delete an element it did not resolve as a source: a locked element, an open outline and a non-shape are ignored, not consumed. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_combine_consumes_only_its_sources` -- a locked shape and a note among the ids; `ambre_toile::logic::state::boolean::tests::a_line_is_no_source` | none | verified |
| `TOILE-FEAT-036` | `FAIL` | Fewer than two eligible outlines MUST be refused rather than write a degenerate element. | this spec section 3 | `ambre_toile::logic::state::boolean::tests::fewer_than_two_eligible_is_rejected` -- the handler; `ambre_toile::logic::boolean::tests::fewer_than_two_paths_is_empty` -- the solver | none | verified |
| `TOILE-UI-573` | `FAIL` | With fewer than two unlocked elements of closed outline selected, an entry that combines MUST send nothing and say what it needs. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_toile::ui::combine::tests::two_closed_and_unlocked_shapes_combine`; `ambre_toile::ui::view::driver::view_tests::opposites::two_pressed_shapes_become_one` -- one shape, from the palette; `ambre_toile::tests::chrome_combine::the_bar_opens_the_combinations`; `ambre_toile::tests::chrome_combine::the_panel_combines_the_shapes`; `ambre_toile::tests::chrome_combine::the_menu_combines_the_shapes` -- the entries refuse the press; `ambre_toile::tests::chrome_combine::the_quick_sheet_combines_the_shapes` -- the sheet leaves them out | none | verified |
| `TOILE-FEAT-037` | `FAIL` | An empty result MUST be refused rather than write an element with no outline. | this spec section 3 | `ambre_toile::logic::convergence_tests::an_empty_combine_is_refused` | none | verified |
| `TOILE-UI-594` | `FAIL` | Given shapes that share no area, Intersect MUST write nothing and raise a notice that they do not overlap. | this spec section 3; `TOILE-FEAT-037` | `ambre_toile::logic::convergence_tests::an_empty_combine_is_refused`; `ambre_app::shell::toile_off::shapes_that_do_not_overlap_say_so` -- wasm tier, from the palette to the notice | none | verified |

* **Budget.** the in-flight preview under 0.5 ms, one row of
  `ambre-spec-budgets.md section 2` -- it is a view-state update per click, not per frame.
* **Boundary.** none: the pen is view state on the UI thread, where `UI-THREAD-004` bans a network,
  crypto or persistence path. The finished path enters the document as one create and leaves as
  bytes the Sync worker seals (`ZK-001`).
* **Verification.** 17 `verified`. The tests read the span each pen gesture places and both
  refusals. They also read the frame conditions that keep a path in flight off the board. Each entry
  that combines is pressed on its surface, and the result is read from the board.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| draws a path | draws a path at the same moment | both paths, as two independent elements | both shapes | `logic::convergence_tests::two_peers_converge` |
| combines two paths, consuming them | watches | one path element, and the two sources gone, from one change | the combined shape alone, on both screens | `logic::state::boolean::tests::boolean_is_one_undo_item` |
| combines two paths, keeping them | deletes one source | the result and one surviving source | the result, unaffected by the deletion: it is a plain element | `logic::state::boolean::tests::keep_sources_leaves_inputs` |
| is drawing, three nodes placed | watches | nothing yet | Alice's outline under her pointer, and nothing on Bob's screen | `ui::tool::machine::tests::pen_clicks_then_double_click_emits_path` |

An in-flight path is not presence: unlike a freehand stroke, nothing streams it
(`features/ambre-spec-toile-freehand.md`).

---

## 3. MODEL

**Containers.** None of its own. A path is an element of the `elements` map whose kind is the shape
kind and whose shape tag is the path tag. It carries its outline as path data
(`ambre-spec-toile-schema.md section 3`).

**View state, while the pen is active.** A list of nodes, each a point plus an optional handle, and a
flag saying whether the current node is being dragged. Both die with the gesture.

**Where a path draws.** The outline is written once, where the user drew it, and a move or a resize
writes the box alone. So the outline is read into the box each time (`TOILE-383`). A stroke of the pen
follows the same rule.

**Steps, when a path is drawn:**

1. each click appends a node at the pointer; holding and dragging gives that node a handle;
2. the preview is rebuilt from the nodes on every change and painted locally
   (`features/ambre-spec-toile-tools.md`);
3. a double-click finishes: the nodes become one outline -- a cubic span where either end carries a
   handle (`TOILE-UI-058`), a straight span otherwise (`TOILE-UI-102`). A finish left with fewer than
   two distinct nodes emits nothing (`TOILE-UI-104`);
4. one create is emitted, with the outline as its content (`TOILE-UI-057`);
5. `Escape` or a tool change drops the nodes and emits nothing (`TOILE-UI-105`).

**Command** (`ambre-bus`): `BooleanOp { op, ids, sources, correlate }`, one undo item. The reply names the
new element under the token the surface sent, so the surface selects it.

**Steps, when paths are combined:**

1. resolve each listed element to its world outline, in paint order. Skip a locked one, any kind that
   is not a shape, and an outline that does not close, such as a line;
2. refuse the operation below two eligible outlines (`TOILE-FEAT-036`), consuming none of them
   (`TOILE-FEAT-035`);
3. flatten each outline to polygon contours and combine them under the matching rule. A subtraction
   cuts the bottom one by the others;
4. refuse an empty result rather than write a degenerate element (`TOILE-FEAT-037`);
5. write one new path element carrying the result and the style below, in the place of the source that
   gives the style (`TOILE-FEAT-134`);
6. delete the sources in the same commit unless they are kept, then commit once.

**The style of the result.** A union and an intersection keep the style of the top source in paint
order. A subtraction keeps the style of its subject, the bottom shape, which it cuts. Figma does both,
and Illustrator keeps the frontmost style on a union (`research/ambre-toile-choices-study.md`
section 2). The owner ruled the rule on 2026-12-10, and the subject of a subtraction on 2026-12-26.

**What a source loses.** A path holds no text and no link. So the label and the link of a consumed
shape go with it, and an undo brings both back.

**Why the contours are flattened.** The geometry library carries no path-versus-path booleans, so the
combinators run on a polygon overlay library instead. Curves become polylines, which is acceptable on a
whiteboard.

**Code:**

* `crates/ambre-toile/src/ui/tool/machine.rs` -- the pen nodes and the preview;
* `ui/tool/geometry.rs` -- the outline builder;
* `logic/boolean.rs` -- the pure combinators;
* `logic/state/boolean.rs` -- the handler, the eligibility filter and the single commit;
* `logic/state/derive.rs` -- the path read back for painting.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the pen tool, then a click | places a node (`TOILE-UI-103`, `TOILE-UI-102`) |
| the pen tool, then a click and drag | places a node with a handle, giving the span its curve (`TOILE-UI-058`) |
| a double-click | finishes the path and emits the create (`TOILE-UI-057`) |
| `Escape`, or switching tools | drops the gesture, and nothing reaches the document (`TOILE-UI-105`) |
| Combine in the bar of several elements | opens Unite, Intersect and Subtract the top shapes (`TOILE-FEAT-018`) |
| the Combine section of the panel, the context menu, the quick sheet, the palette | the same three (`TOILE-FEAT-018`) |
| one of the three, over fewer than two closed shapes | refused: a control reads disabled, the palette says what it needs, and the quick sheet leaves it out (`TOILE-UI-573`) |

**After a combination** the new shape is the selection, so the next press acts on it. The exclusion
has no entry, by the ruling of 2026-12-26: the command keeps it.

**What is deliberately absent.** Selecting a path and dragging its nodes. The behaviour is
vector-illustration work, which this application rejects at the product line. The earlier design's
claim is withdrawn here rather than turned into an unbuilt row (section 5, section 6).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The pen builds the whole path before emitting anything | emitting a create on the first node and editing it per node | it puts an unfinished shape in everyone's history. A node is a view-state append, so a path of twelve nodes is one create rather than twelve and an abandoned path costs nothing -- the same rule the other creation tools follow |
| A finished path is an ordinary element | a path element with its own commands | as an ordinary element it moves, resizes, rotates, restyles, groups and deletes with everything else, so the pen adds a tool and no lifecycle |
| Node editing is not part of the product | a node-editing mode, which three sections of the earlier design described | reshaping a curve node by node is an illustration tool's job, and this application is a whiteboard. Naming it in the spec while nothing built it made the corpus describe a competitor |
| Curves are flattened to combine | an exact boolean | the geometry library has no path booleans, and an exact curve-boolean implementation is a project of its own |
| Curves are flattened to combine | no combinators at all | a whiteboard reads a flattened outline as the same shape, so dropping the operation would cost a tool to avoid a difference nobody on this surface can see |
| A subtraction cuts the bottom shape | the first shape selected | a board shows no selection order, and a marquee selects in none. The paint order is what the user sees |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A path cannot be reshaped.** The design named a node-editing mode: select a path, drag its nodes
  and handles. No command changes a path's outline after its create, the combinators aside. The
  claim is withdrawn above rather than recorded as owed.
* **The combinators ignore rotation of the sources.** Each source outline is transformed by the same
  rotation the renderer uses, so the result is correct. The result element is written unrotated, and
  nothing says what a subsequent rotation of it should do to its stored outline.
