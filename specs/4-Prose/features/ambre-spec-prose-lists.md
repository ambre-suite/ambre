# AMBRE -- FEATURE: LISTS

**Type:** Vertical (feature)

> Bulleted, numbered and checkbox lists, nested to any depth. The numbers are computed when the
> page is drawn, so two authors adding items at once never see them fight over an ordinal.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-005` | `INV` | A list item's depth MUST be derived from its ancestors; it MUST NOT be stored in the document. | this spec section 3; `ambre-spec-prose-schema.md section 3` | `ambre_prose::logic::document::numbering::tests::a_nested_run_is_numbered_and_measured_on_its_own_level` -- the depth is read from the parent chain; structural -- no key of `ambre-spec-prose-schema.md section 3` names a depth, and the freeze `crates/ambre-prose/schema/shapes.txt` carries none | none | verified |
| `PROSE-FEAT-002` | `INV` | List ordinals MUST be derived when the list is read; they MUST NOT be stored in the document. | this spec section 3 | `ambre_prose::logic::document::numbering::tests::reading_the_ordinals_leaves_the_document_untouched`; `::an_inserted_item_renumbers_the_ones_after_it` -- the items after it are not written to; structural -- no key of `ambre-spec-prose-schema.md section 3` names an ordinal, and the freeze `crates/ambre-prose/schema/shapes.txt` carries none | none | verified |
| `PROSE-FEAT-026` | `OBS` | The ordinal drawn on an ordered item MUST count only the unbroken run of neighbouring items that share one parent and one numbering style. | this spec section 3 | `ambre_prose::logic::document::numbering::tests::an_ordinal_counts_the_unbroken_run_of_one_style`; `::a_nested_run_is_numbered_and_measured_on_its_own_level` | none | verified |
| `PROSE-FEAT-136` | `OBS` | A run that resumes after an interruption MUST be drawn starting at one. | this spec section 5 | `ambre_prose::logic::document::numbering::tests::a_run_that_resumes_after_an_interruption_starts_at_one` | none | verified |
| `PROSE-FEAT-137` | `CONC` | Two peers whose block trees have converged MUST draw the same ordinal on every item of a list. | this spec section 5 | `ambre_prose::logic::convergence_tests::two_peers_appending_to_one_list_draw_the_same_ordinals` | none | verified |
| `PROSE-FEAT-458` | `CONC` | A typed marker that starts a list and a concurrent insertion in the paragraph MUST converge on one block that holds the inserted text. | this spec section 3, the typed marker | `ambre_prose::logic::convergence_tests::a_typed_list_and_a_concurrent_edit_converge` -- text before, inside and after the marker; `ambre_prose::ui::input_tests::typed_list::a_remote_insertion_before_a_marker_in_flight_keeps_it_as_text` | none | verified |
| `PROSE-UI-407` | `OBS` | The marker of a list item MUST be shaped again whenever its item is, so a face that arrives after the first paint reaches the number or the bullet as it reaches the text. | this spec section 3; `CANVAS-102` | `ambre_prose::ui::paint::tests::a_marker_is_shaped_again_with_its_item` -- a layout that leaves the item alone keeps its marker, one that shapes the item again shapes the marker again | none | verified |
| `PROSE-UI-571` | `OBS` | The area that answers for a box MUST be 44 screen pixels wide before the text of the item, and up to 44 high inside the item, at every zoom. | this spec section 4 | `ambre_prose::ui::checkbox::tests::the_area_of_the_box_fits_a_finger_and_takes_no_other_press` -- a press on the text, on the paragraph above or past the area places a caret | none | verified |

### 1.2 Add an item

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-488` | `POST` | A split of a list item MUST open an item of the same marker, and a checkbox item MUST open unticked. | this spec section 4; `PROSE-038` | `ambre_prose::ui::input_tests::entries::enter_on_an_item_opens_a_sibling_of_its_marker` -- a bullet, a number and a box of either state, split at the end and inside | none | verified |
| `PROSE-FEAT-138` | `POST` | The new item MUST be a child of the given parent, placed after the given sibling, and carry the requested style. | this spec section 3 | `ambre_prose::logic::lists::tests::a_new_item_takes_its_place_and_its_style_and_writes_nothing_else` | none | verified |
| `PROSE-FEAT-139` | `FRAME` | Adding an item MUST NOT write to any other block: no ordinal, no depth and no text is written on the items that follow it. | derived | `ambre_prose::logic::lists::tests::a_new_item_takes_its_place_and_its_style_and_writes_nothing_else` -- every other block is as it was; `ambre_prose::logic::document::numbering::tests::an_inserted_item_renumbers_the_ones_after_it` -- the numbers that follow move with no write | none | verified |

### 1.3 Change an item's style

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-140` | `POST` | The item MUST carry the requested style. | this spec section 3 | `ambre_prose::logic::lists::tests::a_style_change_reaches_the_marker_alone` | none | verified |
| `PROSE-FEAT-278` | `POST` | A checkbox item MUST carry the requested ticked state. | this spec section 3 | `ambre_prose::logic::lists::tests::a_style_change_reaches_the_marker_alone` -- the ticked state is written and read back both ways | none | verified |
| `PROSE-FEAT-141` | `FRAME` | Changing a style MUST NOT touch the item's text, its place in the block tree, or the style of any other item. | derived | `ambre_prose::logic::lists::tests::a_style_change_reaches_the_marker_alone` | none | verified |

### 1.4 Indent an item

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-142` | `POST` | The indented item MUST become a child of the item that preceded it. | this spec section 3 | `ambre_prose::logic::lists::tests::an_indented_item_carries_its_subtree_under_its_neighbour` | none | verified |
| `PROSE-FEAT-143` | `POST` | The item's descendants MUST follow it in the same operation, keeping their order and their parent chain below it. | this spec section 5 | `ambre_prose::logic::lists::tests::an_indented_item_carries_its_subtree_under_its_neighbour` -- the child keeps the parent that moved | none | verified |
| `PROSE-FEAT-028` | `FAIL` | Indenting the first item of a run MUST be refused and reported; it MUST NOT be applied. | this spec section 3 | `ambre_prose::logic::lists::tests::indenting_the_first_item_of_a_run_is_refused` | none | verified |
| `PROSE-FEAT-144` | `FRAME` | Indenting an item MUST NOT touch its text or its style. | derived | `ambre_prose::logic::lists::tests::an_indented_item_carries_its_subtree_under_its_neighbour` | none | verified |

### 1.5 Outdent an item

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-027` | `POST` | Outdenting a top-level item MUST turn it into an ordinary paragraph; it MUST NOT leave it a list item. | this spec section 3 | `ambre_prose::logic::lists::tests::outdenting_a_top_level_item_leaves_the_list` | none | verified |
| `PROSE-FEAT-145` | `POST` | Outdenting a nested item MUST make it a child of its grandparent, placed after the subtree of its former parent. | this spec section 3 | `ambre_prose::logic::lists::tests::an_outdented_item_rises_after_the_subtree_it_leaves` | none | verified |
| `PROSE-FEAT-146` | `FRAME` | Outdenting an item MUST NOT touch its text, nor the style of any item it leaves behind. | derived | `ambre_prose::logic::lists::tests::an_outdented_item_rises_after_the_subtree_it_leaves`; `ambre_prose::logic::lists::tests::outdenting_a_top_level_item_leaves_the_list` -- the item left behind keeps its marker | none | verified |

### 1.6 Draw an item

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-373` | `OBS` | A list item MUST draw its marker before its first line: a bullet that changes with its level, its number spelled in the ordered style it stores and followed by a full stop, or a box that shows its ticked state. A marker the item names MUST replace the plain one. | this spec section 3 | `ambre_prose::logic::layout::markers::tests::each_level_draws_its_bullet_and_each_style_its_number` | none | verified |
| `PROSE-FEAT-374` | `INV` | The number an ordered item draws MUST be its ordinal: two peers whose block trees have converged MUST draw the same number on each item. | this spec section 3; `PROSE-FEAT-026`; `PROSE-FEAT-137` | `ambre_prose::logic::layout::markers::tests::the_drawn_number_is_the_ordinal_of_its_item` -- a nested run, an interruption and a resumed run; `ambre_prose::logic::convergence_tests::two_peers_appending_to_one_list_draw_the_same_ordinals` -- the layouts of the two peers draw the same numbers | none | verified |
| `PROSE-FEAT-375` | `OBS` | A list item of no indent of its own MUST start its text one step past the level above it. | this spec section 3 | `ambre_prose::ui::paint::tests::a_list_item_hangs_one_step_per_level_with_its_marker_before_it` -- three levels under a paragraph | none | verified |
| `PROSE-FEAT-379` | `OBS` | The marker of a list item of no indent of its own MUST stand in the step before its text. | this spec section 3 | `ambre_prose::ui::paint::tests::a_list_item_hangs_one_step_per_level_with_its_marker_before_it` -- the paragraph above draws no marker | none | verified |
| `PROSE-FEAT-376` | `OBS` | A marker MUST take the face, the size and the colour of the first character of its item; it MUST NOT take its underline, its strike or its highlight. | this spec section 3 | `ambre_prose::ui::paint::tests::a_marker_takes_the_look_of_the_first_character` -- a later character of another size leaves the marker alone | none | verified |
| `PROSE-FEAT-377` | `OBS` | A PDF export MUST print the marker of each list item, as the screen draws it. | this spec section 3; `PROSE-IO-037` | `ambre_prose::logic::print::tests::a_list_item_prints_its_marker` | none | verified |
| `PROSE-FEAT-378` | `IO` | A Word list level whose text spells one number between one character at most on each side MUST land with that marker. A level of any other text MUST land with the plain marker, and the import report MUST name the list format approximated. | this spec section 3; `PROSE-IO-006`; `INTEROP-003` | `ambre_docx::fixtures::a_word_marker_is_carried_or_named_approximated` -- `%1-` and `(%1)` are carried, `%1.%2.` and `Step %1` are named | none | verified |

### 1.7 Start a list by typing

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-450` | `POST` | `- ` or `* ` typed at the start of a plain paragraph, of the page or of a table cell, MUST make it a bulleted item, and `1. ` a decimal one. | this spec section 3, the typed marker | `ambre_prose::ui::input_tests::typed_list::a_marker_typed_at_the_start_of_a_paragraph_starts_a_list`; `::a_marker_typed_in_a_table_cell_starts_a_list`; `ambre_belt::prose::tests::a_typed_marker_starts_a_list_and_one_undo_gives_it_back` -- browser tier | none | verified |
| `PROSE-FEAT-451` | `POST` | The typed marker MUST leave the text, and the caret MUST stand where the marker began. | this spec section 3, the typed marker | `ambre_prose::ui::input_tests::typed_list::a_marker_typed_at_the_start_of_a_paragraph_starts_a_list` -- an empty paragraph and one that holds text | none | verified |
| `PROSE-FEAT-452` | `FRAME` | Starting a list by typing MUST NOT change the text after the marker, its marks, the alignment or the named style of the paragraph, or any other block. | derived | `ambre_prose::logic::lists::tests::a_typed_list_keeps_the_text_the_settings_and_the_other_blocks` | none | verified |
| `PROSE-FEAT-453` | `POST` | One undo right after a typed marker started a list MUST give the typed characters back in a plain paragraph, with the caret after them. | this spec section 3, the typed marker; `PROSE-UI-045` | `ambre_prose::ui::input_tests::typed_list::one_undo_gives_the_typed_marker_back` -- the next key starts no list again; `::an_undo_pressed_before_the_list_answers_gives_the_marker_back`; `ambre_belt::prose::tests::a_typed_marker_starts_a_list_and_one_undo_gives_it_back` -- browser tier | none | verified |
| `PROSE-FEAT-454` | `FRAME` | A marker MUST stay text when it is typed after other text, or in a list item, a heading, a quote, a code block, a header, a footer or a footnote. | this spec section 3, the typed marker | `ambre_prose::ui::input_tests::typed_list::a_marker_typed_after_other_text_stays_text`; `::a_marker_typed_in_a_block_that_is_no_plain_paragraph_stays_text`; `ambre_prose::logic::lists::tests::a_typed_marker_stays_text_in_a_quote_a_header_and_a_note` | none | verified |
| `PROSE-FEAT-455` | `FRAME` | A marker that a paste or a drop writes MUST stay text. | this spec section 3, the typed marker | `ambre_prose::ui::input_tests::typed_list::a_pasted_or_a_dropped_marker_stays_text` | none | verified |
| `PROSE-FEAT-456` | `FRAME` | A marker typed in suggestion mode MUST stay suggested text, and the person MUST NOT be told of a refusal. | this spec section 3, the typed marker; `PROSE-FEAT-301` | `ambre_prose::logic::suggestions::tests::a_typed_marker_stays_text_while_suggesting` | none | verified |
| `PROSE-FEAT-457` | `POST` | A marker an input method composes MUST start a list once the composition commits it, and never before. | `PROSE-UI-142`; `PROSE-UI-029` | `ambre_prose::ui::input_tests::typed_list::a_composed_marker_starts_a_list_once_it_is_committed` | none | verified |
| `PROSE-UI-504` | `POST` | Text typed or pasted right after a marker MUST land in the item, in the order it came. | `PROSE-UI-502` | `ambre_prose::ui::input_tests::typed_list::text_typed_right_after_a_marker_lands_in_the_item`; `::a_paste_right_after_a_marker_lands_in_the_item`; `::a_marker_typed_before_the_layout_of_its_paragraph_starts_a_list`; `ambre_belt::prose::tests::a_typed_marker_starts_a_list_and_one_undo_gives_it_back` -- browser tier: the marker and the text in one batch of keys | none | verified |

### 1.8 End a list with Enter

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-551` | `POST` | Enter in an empty nested item MUST raise it one level, at its place on the page. | this spec section 3, the empty item | `ambre_prose::ui::input_tests::entries::enter_in_an_empty_nested_item_goes_up_one_level` -- the real key, twice, then two undos | none | verified |
| `PROSE-FEAT-552` | `POST` | Enter in an empty item of the first level MUST make it a body paragraph, add no block, and be taken back by one undo. | this spec section 3, the empty item | `ambre_prose::ui::input_tests::entries::enter_in_an_empty_item_ends_the_list` -- the real key on a bullet, a number and a box; `::text_typed_right_after_the_list_ends_lands_in_the_paragraph` | none | verified |
| `PROSE-FEAT-553` | `FRAME` | Raising an empty item with Enter MUST NOT change the level or the place of an item after it. | this spec section 3, the empty item | `ambre_prose::ui::input_tests::entries::enter_in_an_empty_nested_item_goes_up_one_level` -- the item after it keeps both | none | verified |

### 1.9 Tick an item

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-570` | `POST` | A press on the box of a checklist item MUST tick it, or clear it when it is ticked, as one undo step. | this spec section 4 | `ambre_prose::ui::checkbox::tests::a_press_on_the_box_ticks_and_clears_its_item`; `::two_presses_before_an_answer_tick_the_item_and_clear_it`; `::a_bullet_that_looks_like_a_box_is_not_ticked`; `ambre_belt::prose::tests::a_press_on_a_checklist_box_ticks_and_clears_it` | none | verified |
| `PROSE-UI-574` | `FRAME` | A press on a box MUST NOT move the caret or change another item. | this spec section 4 | `ambre_prose::ui::checkbox::tests::a_press_on_the_box_ticks_and_clears_its_item` | none | verified |
| `PROSE-UI-573` | `FAIL` | A press on a box by a viewer MUST leave the document as it was. | this spec section 4 | `ambre_logic::dispatch::tests::a_viewer_ticks_no_box` | none | verified |

* **Budget.** the ordinal and the heading numbering, one row of
  `ambre-spec-budgets.md section 1`. Both are read-time walks over the block tree, and
  pagination pays for them once per layout.
* **Boundary.** none of its own: a list item is a block like any other, and `ZK-001` seals every
  payload before it leaves the client.
* **Verification.** 43 `verified`, nothing else. A test reads the depth and the ordinal of the two
  `INV` rows of the state from the tree, and the schema freeze names neither. Every other row is one
  gesture, one drawing or one import of one document. `PROSE-FEAT-137` is the row the four commands
  were designed to earn. Two peers appending at once hold it, and it fails the moment any command
  writes a number.

---

## 2. WHAT EACH USER SEES

Two peers in one list. The last column names the test each row rests on.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| adds an item at the end | adds an item at the end at the same moment | both items, in the order the tree converged on | the same two items, numbered one after the other | `ambre_prose::logic::convergence_tests::two_peers_appending_to_one_list_draw_the_same_ordinals` |
| inserts an item in the middle | -- | one more child, no number anywhere | every following item renumbered, on both screens `ambre_prose::logic::document::numbering::tests::an_inserted_item_renumbers_the_ones_after_it` |
| indents item three | indents item three at the same moment | one move, applied once | one nesting level deeper, and the same depth on both screens | none -- `PROSE-005` holds where the depth is read from, not what two moves settle on: section 6 |
| indents item four | outdents item four | one of the two moves | the item at one depth, the same for both | none -- as above: section 6 |
| outdents a top-level item | -- | a paragraph where the item was | the bullet gone, the text kept `ambre_prose::logic::lists::tests::outdenting_a_top_level_item_leaves_the_list` |
| turns item two into a bullet in a numbered list | -- | the item, with its style changed | two runs of numbers, the second restarting at one `ambre_prose::logic::document::numbering::tests::a_run_that_resumes_after_an_interruption_starts_at_one` |

---

## 3. MODEL

**Containers.** None of its own. A list item is a block of the movable tree, and its style is an
attribute of that block; both are declared in `ambre-spec-prose-schema.md section 3`. There is no
list container node. Nesting is the tree's own parent chain, which is what makes `PROSE-005` a
statement about the format rather than about this feature.

**The styles:**

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListStyle {
    Bullet,
    Ordered(OrderedStyle),
    /// The checkbox, and whether it is ticked.
    Todo(TodoMark),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TodoMark { #[default] Open, Done }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderedStyle { Decimal = 0, LowerAlpha = 1, UpperAlpha = 2, LowerRoman = 3, UpperRoman = 4 }
```

**The ordinal, and where a run ends.** Numbering is scoped to an unbroken run of neighbouring
ordered items under one parent that share one numbering style. Any other neighbour breaks the run:
a paragraph, a bullet, a checkbox, or an ordered item numbered differently. A list that is
interrupted and resumes starts again at one (`PROSE-FEAT-026`).

```rust
/// The one-based ordinal of an ordered item within its run (`PROSE-FEAT-002`); `None` for
/// a block that is not an ordered item.
pub fn compute_ordinal(tree: &LoroTree, item_id: &TreeID) -> Option<Ordinal<ListItem>>;

/// How deep an item sits in its list, counting the items above it in the parent chain
/// (`PROSE-005`). A top-level item is at depth zero.
pub fn list_depth(tree: &LoroTree, item_id: &TreeID) -> Count<ListDepth>;

/// The numbering style of a block, when it is an ordered item. A bullet, a checkbox and a
/// block that is not a list item all answer `None`, and each of those breaks a run.
fn ordered_style_of(tree: &LoroTree, id: &TreeID) -> Option<OrderedStyle>;
```

**The commands** (`ambre_prose::message`, declared in `features/ambre-spec-prose-engine.md section 3`). An
item is created by the one insertion command every block type goes through, carrying the
initializer its type needs. Four commands of its own follow:

| Shape | Behaviour |
|---|---|
| `InsertBlock { parent_id, after_id, init: ListItem { style } }` | a new item, at a place in the tree |
| `StartTypedList { block_id, marker }` | makes an item of a plain paragraph that starts with the typed marker, and takes the marker out of its text |
| `SetListStyle { block_id, style }` | changes the style, which may break a run in two |
| `IndentList { block_id }` | reparents the item under its previous neighbour |
| `UnindentList { block_id }` | reparents the item under its grandparent, after its former parent's subtree |

**The two edges of nesting.** Indenting the first item of a run has no previous neighbour to
become its parent. The command is refused and reported rather than silently ignored
(`PROSE-FEAT-028`). Outdenting a top-level item has no grandparent to rise to, so it becomes an
ordinary paragraph (`PROSE-FEAT-027`). It keeps a style its writer picked (`PROSE-STYLE-087`).

**The empty item.** Enter in an empty item ends the list, as Word and Google Docs do. An empty
nested item goes up one level at each press (`PROSE-FEAT-551`). At the first level it becomes a
paragraph of Body (`PROSE-FEAT-552`), and the place of its marker goes with it.

The items after it under the same parent become its children. Each one then keeps its level and its
place (`PROSE-FEAT-553`). Shift with Tab moves an item that holds text, so there the item goes after
the subtree it leaves (`PROSE-FEAT-145`).

Suggestion mode refuses a split of any paragraph, and it refuses this one alike.

**The typed marker.** `- `, `* ` and `1. ` start a list at the start of a paragraph (`PROSE-FEAT-450`).
Word and Google Docs do the same; `research/ambre-prose-choices-study.md` section 8 cites them.

The view sends the marker as ordinary text, then `StartTypedList`. The Logic thread changes the
type and deletes the marker in one commit. The history holds two steps, so one undo gives the
typed characters back (`PROSE-FEAT-453`). A person who wants a hyphen gets it with one chord.

The Logic thread decides, because the view may show an older text. It converts a plain paragraph
that starts with the marker, and it leaves any other block as it is (`PROSE-FEAT-454`). A quote
stays a quote: many languages open a line of dialogue with a dash. A refusal would answer a command
nobody gave, so the characters stay text in silence, in suggestion mode too (`PROSE-FEAT-456`).
A paste and a drop bring a text written elsewhere, which keeps its characters (`PROSE-FEAT-455`).

The command holds the input after it, as a split does (`PROSE-UI-504`). A reader who may not write
sends no text the document takes, and the role gate drops this command with the text.

**The marker and the indent.** The layout draws each item's marker in the step before its text,
on its first line alone (`PROSE-FEAT-373`, `PROSE-FEAT-379`). An item of no indent of its own
hangs one step of 22 pt per level, its own level included (`PROSE-FEAT-375`). An item whose own
indents place it, as an imported Word item does, is set as Word sets it. The layout counts the
number over the flow, so it reads the same ordinal the tree reads (`PROSE-FEAT-374`).

The view shapes the marker in the look of the item's first character (`PROSE-FEAT-376`). A PDF
export shapes and prints it the same way (`PROSE-FEAT-377`).

**A Word marker.** A Word level spells its marker as a text around a placeholder, as `%1-` or
`(%1)`. One number between one character at most on each side lands as the item's own marker. Any
other text, as `%1.%2.`, lands with the plain marker of its level, and the report names it
(`PROSE-FEAT-378`).

**Code:** `crates/ambre-prose/src/ui/input/list_marker.rs` reads the marker as it is typed.
`crates/ambre-prose/src/logic/lists.rs` holds the four gestures, and
`crates/ambre-prose/src/logic/document/numbering.rs` the ordinal and the depth, beside the
heading numbering that reads the same tree. `crates/ambre-prose/src/logic/layout/markers.rs`
holds the marker text, the count the layout draws and the indent of each level.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the list controls of the format bar | starts a list, or changes the style of the items in the selection (`PROSE-UI-260`) |
| the slash command | inserts an item of the chosen style (`PROSE-UI-093`, `PROSE-FEAT-140`) |
| `- `, `* ` or `1. ` typed at the start of a plain paragraph | makes it a bulleted or a numbered item; one undo gives the characters back (`PROSE-FEAT-450`, `PROSE-FEAT-453`) |
| Tab in an item | indents it, refused on the first item of a run (`PROSE-UI-368`) |
| Shift with Tab in an item | outdents it, leaving the list at the top level (`PROSE-UI-369`) |
| Enter in an empty item | goes up one level; at the first level it ends the list (`PROSE-FEAT-551`, `PROSE-FEAT-552`) |
| Enter on an item | a new sibling item of the same style, through the ordinary paragraph split (`PROSE-FEAT-488`) |
| a press on the box of a checklist item | ticks or clears that item, and moves no caret (`PROSE-UI-570`) |

**The box.** Its area is what a finger needs in width, 44 pixels (`PROSE-UI-571`). Two items stack
closer than that, so in height the area ends with the item. More would take the press meant for the
next one.

The view reads the state from the layout, never from the glyph. A bullet may be
drawn as a box too, and it is not one. A checklist item in a table cell draws no marker, so it has no
box to press.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| Nesting is the block tree, with no list node | a list node holding its items | it turns one move into two writes that can converge apart: a second structure over the same blocks, kept in step on every insert, move and delete. The tree already moves a subtree atomically, which is exactly what indenting an item with children is |
| Depth is read from the ancestors | a depth attribute on the item | it is correct until the first concurrent indent, after which the item is stored as one number and shaped as another. Reading the chain cannot disagree with the tree, because it is the tree |
| Ordinals are computed when the list is read | storing the ordinal on each item | it makes an insertion a rewrite of the list and a merge of numbers: a stored number is wrong for every following item the moment one is inserted -- a write per item, per insertion, per peer. Reading them costs one walk of the run and converges by construction |
| A run breaks on any different neighbour | continuing the numbering across an interruption | it needs a stored intent per item to be predictable, because there is no correct answer for what a list "is" across the paragraph between two of its parts: the same document reads as one interrupted list to one author and as two lists to another |
| A resumed run restarts at one | inferring a continuation from the surrounding blocks | it guesses, and guesses differently on either side of an edit. Continuing needs to know it is a continuation, which is an explicit per-item override; restarting is what the popular editors do, and it explains itself in one sentence |
| Outdenting at the top level leaves the list | ignoring the command at the top level | it leaves a user pressing Shift and Tab with no way out of the list, at the one place they press it most: the end of a list they want to stop writing |
| Enter in an empty nested item keeps the items after it where they are | the move of Shift with Tab, after the subtree of the parent | the empty item would jump under the items after it, away from the caret. Word keeps the line where it is |
| Indenting the first item is refused, not ignored | reparenting to the item above the list | it moves the item out of the list it was in. The first item has no previous neighbour, so there is no correct target, and reporting the refusal lets the chrome answer instead of leaving a silent no-op that reads as a lost keystroke |
| One command converts after the marker is typed | converting inside the text insertion | a paste of one line takes the same insertion, so its hyphen would start a list. One step would also undo the marker with the list, and the person could never keep the characters |
| The Logic thread checks the paragraph again | the view decides alone | the view may show a text a collaborator has changed. A deletion of two characters it guessed would then take the text of somebody else |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A refusal travels, and nothing shows it.** `PROSE-FEAT-028` requires the refusal to be
  reported. The engine names the command and the reason
  (`features/ambre-spec-prose-engine.md section 3`), and the refusal now travels. No view shows
  one: the chrome that answers a refused keystroke lands with its own Story
  (`ambre-roadmap.md` E5).
* **Continuing a previous numbering has no design.** It is named as a future per-item override and
  nothing carries it, so a document imported with a continued list loses that intent.
* **The checkbox state is a style, not a property.** Ticking an item rewrites its style value,
  so two peers ticking and restyling one item race over one key rather than over two.
* **No other typed marker starts a list.** Another number, a letter and a checkbox stay text.
* **Nothing rules on how deep a list may nest**, nor on what the marker is past the styles the
  numbering offers.
* **Nothing states that two concurrent moves settle on one shape.** Two rows of section 2 rest on
  it: two peers indenting the same item, and an indent racing an outdent. They cite
  `PROSE-005`, which says only where the depth is read from. It is a property of the movable tree,
  so it belongs to `ambre-spec-prose-schema.md section 1`, and no row there carries it either.
