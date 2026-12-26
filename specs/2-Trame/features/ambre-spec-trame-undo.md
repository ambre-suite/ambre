# AMBRE -- FEATURE: TRAME UNDO AND REDO

**Type:** Vertical (feature)

> Trame's half of the shared undo model (`ambre-spec-undo.md`): what one item is on a grid, and
> which caches an undo rebuilds. The spreadsheet restates none of the shared rules.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The shared rules are `ambre-spec-undo.md`,
`UNDO-001` through `UNDO-009`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-017` | `INV` | One gesture that writes cells MUST become one undo item, however many times the document is committed to carry it out. | this spec section 3; architecture section 2.D | `ambre_trame::logic::tests::group2::batch_write_is_one_undo_item`; `::filtered_column_edit_is_one_undo_item` -- the two-commit case; `ambre_trame::logic::tests::group1::selection_style_is_a_single_undo`; `ambre_trame::logic::tests::group6::replace_all_rewrites_and_undoes_as_one_group` -- four gestures that write cells, the gesture that deletes lines being outside this row and held by `TRAME-088` | none | verified |
| `TRAME-151` | `INV` | `Ctrl+Y` MUST redo, the binding users of other spreadsheets reach for. | this spec section 4 | `ambre_trame::ui::commands::tests::the_keymap_binds_both_redo_chords` -- it seeds the keymap from the declared table and reads the three chords back, so a removed `Ctrl+Y` binding fails it; `ambre_belt::trame_grid::tests::undo_takes_back_one_edit_and_redo_brings_it_back` -- in the browser | none | verified |
| `TRAME-288` | `INV` | Undo and redo MUST walk every edit in the order the user made them, one step per command. | this spec section 3 | `ambre_trame::logic::history_tests::a_recorded_line_delete_undoes_as_the_undo_manager` -- a proptest, 256 cases: after each step the history and the undo manager, one item per command, offer the same undo and the same redo, over writes, inserts, deletes, moves, sorts, merges and remote writes; `ambre_app::shell::trame_entries::undo_and_redo_walk_the_edits_from_each_way_in` | none | verified |
| `TRAME-366` | `INV` | Adding, changing or removing a validation or a conditional format MUST be one undo item, as in Excel and Google Sheets. | this spec section 3; `features/ambre-spec-trame-cell-editing.md section 3` | `ambre_trame::logic::tests::group24::a_rule_change_is_one_undo_item` | none | verified |
| `TRAME-290` | `INV` | An edit whose write holds a container, or lands in a list or a text nested in one, MUST end the history: no undo crosses it. A plain key of a nested map MUST be a step. | this spec section 3 | `ambre_trame::logic::history_tests::a_commit_over_a_container_ends_the_history` -- a write that leaves a container, a write to a nested list and a write over a container, each after a cell write the history holds, each emptying it. The undo of a key of a nested map puts its value back; `::a_line_delete_over_a_container_keeps_the_history` -- a delete hides the row and writes no cell, so it is a step, and its undo brings the container back | none | verified |
| `TRAME-123` | `IO` | A named snapshot MUST be restorable after the session that made it. | this spec section 6 | not built | unbuilt -- lands with the `Version history` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `TRAME-153` | `CONC` | Two peers MUST converge when one restores a snapshot while the other edits. | this spec section 2 | not built | unbuilt -- lands with the `Version history` Story (`ambre-roadmap.md` MVP) | unimplemented |

### 1.2 Restore a named snapshot

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-124` | `POST` | Restoring a snapshot MUST be undoable, like any other change to the document. | this spec section 6 | not built | unbuilt -- lands with the `Version history` Story (`ambre-roadmap.md` MVP) | unimplemented |
| `TRAME-154` | `FRAME` | Restoring a snapshot MUST NOT remove a snapshot from the list, the restored one included. | derived | not built | unbuilt -- lands with the `Version history` Story (`ambre-roadmap.md` MVP) | unimplemented |
### 1.3 Undo a line insert or delete

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-286` | `POST` | An undo of a line delete MUST leave the document the undo manager would leave, and so MUST its redo. | this spec section 3; `ambre-spec-undo.md` (`UNDO-001`, `UNDO-002`) | `ambre_trame::logic::history_tests::a_recorded_line_delete_undoes_as_the_undo_manager` -- the proptest of `TRAME-288`: after each step the two store the same document, on every key no peer wrote; `::an_undone_delete_keeps_one_element_through_a_managed_sort` -- a program that broke this row while two histories ran; `::an_undone_delete_of_an_inserted_row_lets_its_insert_undo` -- the other | none | verified |
| `TRAME-291` | `POST` | An undo and a redo of a line insert MUST each hold the Trame whole line delete row of `ambre-spec-budgets.md section 1`. | `ambre-spec-budgets.md section 1`; this spec section 3 | `callgrind` -- the `line_insert_undo` and `line_insert_redo` operations of `crates/ambre-trame/benches/instructions.rs`, under their ceilings in the CI `instructions` job | none | verified |
| `TRAME-298` | `POST` | An undo and a redo of a delete of a block of lines MUST each cost no more than the ceiling the block row of `ambre-spec-budgets.md section 1` records. | `ambre-spec-budgets.md section 1`; this spec section 3 | `callgrind` -- the `many_line_delete_undo` and `many_line_delete_redo` operations of `crates/ambre-trame/benches/instructions.rs`, five hundred rows on a sheet of 10k formulas, under their ceilings in the CI `instructions` job | none | verified |
| `TRAME-299` | `POST` | An undo and a redo of a delete of a block of lines MUST each hold the block row of `ambre-spec-budgets.md section 1`. | `ambre-spec-budgets.md section 1`; this spec section 3 | `callgrind` -- the `many_line_delete_undo` and `many_line_delete_redo` operations of `crates/ambre-trame/benches/instructions.rs`, five hundred rows on a sheet of 10k formulas, under ceilings below the 12.8 million of the row in the CI `instructions` job | none | verified |
| `TRAME-300` | `POST` | An undo of a line delete MUST NOT compile again a restored formula whose text and named lines are those it was compiled against. | this spec section 3; `features/ambre-spec-trame-formula-engine.md` (`TRAME-212`) | `ambre_trame::logic::parked_tests::an_undone_block_delete_compiles_no_restored_formula` -- the undo of a delete of ten rows, then a redo and a second undo, each compiling none of the ten; `::a_parked_formula_follows_a_line_that_moved` -- a peer moves a row the formula names, and the undo compiles nothing; `::an_emptied_history_drops_the_parked_formulas`; `ambre_trame::logic::formula::engine::tests::a_parked_formula_written_back_with_its_text_compiles_nothing` | none | verified |
| `TRAME-301` | `POST` | A formula an undo restores MUST hold the bytecode and the value a compile of its restored text gives. | this spec section 3; `features/ambre-spec-trame-formula-engine.md` section 6 | `ambre_trame::logic::parked_tests::a_reused_bytecode_equals_a_fresh_compile` -- a proptest, 256 cases: block deletes, undos and redos, while a peer deletes rows and columns and moves rows. After each step the engine holds each bytecode, each edge and each value a full reseed compiles. A reuse that skips the line check fails it; `ambre_trame::logic::structural_tests::a_carried_engine_equals_a_full_rebuild` -- the same comparison over the structural program; `ambre_trame::logic::formula::engine::tests::a_parked_formula_written_back_with_another_text_compiles`; `::a_peer_write_between_the_delete_and_the_undo_drops_the_parked_formula`; `ambre_trame::logic::parked_tests::a_formula_whose_line_went_meanwhile_compiles_on_the_undo` -- a named line a peer deleted compiles to `#REF!`; `::a_formula_that_reads_positions_compiles_on_the_undo` -- a range a peer's move shifted compiles | none | verified |
| `TRAME-287` | `FRAME` | An undo or a redo of a line delete MUST NOT overwrite a value a peer wrote after the delete. | this spec section 2, row 2; `ambre-spec-undo.md` (`UNDO-007`) | `ambre_trame::logic::history_tests::an_undone_line_delete_keeps_a_later_write_of_a_peer` -- the peer types over a formula the delete rewrote, and the value stands through the undo and the redo, on both peers | none | verified |

* **Budget.** an undo and a redo of a line insert or delete each hold the Trame whole line delete
  row of `ambre-spec-budgets.md section 1`. Any other undo runs under the command rows there. The stack
  sits inside the `LoroDoc` holder of section 6, and the cap is `UI-THREAD-016`.
* **Boundary.** none of its own: an undo emits the reverting operations into the document, and
  `ZK-001` seals every payload before it leaves the client.
* **Verification.** 12 `verified`, 4 `unimplemented`. What holds is the granularity rule, four ways,
  and the multi-line delete keeps it (`TRAME-088`). The three chords are read back off the seeded
  keymap, and version history is unbuilt on both sides of the grammar. What a restore owes the
  snapshot list is open, and so is what two peers reach when one restores while the other edits. The
  shared rules and their coverage are `ambre-spec-undo.md`.

---

## 2. WHAT EACH USER SEES

The shared scenarios are `ambre-spec-undo.md section 2`: an undo reverts the local peer alone, a
revert travels as a delta, two peers undo into each other. Trame's own:

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| replaces every match in the sheet, then undoes | types into a cell the replace rewrote, after it lands | the replace reverted, Bob's value standing | one undo takes the whole replace back, and never the cell Bob typed (`TRAME-017`, `UNDO-001`) | none -- no two-peer test presses undo (`ambre-spec-undo.md section 6`) |
| deletes a row a formula reads, then undoes | types over that formula once the delete lands | the row back, Bob's value standing | the row comes back with its cells, and the cell Bob typed keeps Bob's value (`TRAME-287`) | `ambre_trame::logic::history_tests::an_undone_line_delete_keeps_a_later_write_of_a_peer` |
| restores a named snapshot | edits a cell while the restore lands | not ruled | undecided: whether a restore is a write Bob receives or a fork of his document is open (`TRAME-153`) | not built |

---

## 3. MODEL

**Containers.** None of its own: an undo item is one commit, not one container write.

**Every edit records its own step** (`TRAME-288`). The undo manager answers an undo by a checkout,
and a checkout rebuilds the state of every map the item wrote. On a sheet of 10k formulas the undo
of one cell write costs about 250 million instructions, about 300 ms on a phone. So no undo manager
runs, and Trame undoes through the one history of the suite (`ambre-spec-undo.md section 3`).

A subscription keeps a plain copy of every root container, the mirror. Each local commit reads
the value each key held from the mirror, before the mirror takes the commit. It reads the place
each list element held there too, with the element before it. That is the step: no write site
notes anything. A commit
of the materialized lines, of the registry entry or of a replay is no step.

An undo writes each value back, takes each inserted element out, and puts each removed or moved
element back after its old neighbour. A redo writes the edit again. A step names an element by its
value, never by its identity in the list. An element a replay put back is still the one it names. A key a
later write changed keeps that write (`TRAME-287`, `UNDO-007`).

**An undo of a block delete writes one key** (`TRAME-299`). The delete hides its lines under one
register (`features/ambre-spec-trame-rows-and-columns.md section 3`), so the step holds that key
alone. The undo deletes it, and the redo writes it again. The tail reads the cells of the lines that
come back from the index by line. That index holds each value as the map does, so no key is spelled
and no map is read. On the sheet of 10k formulas, 500 rows, 2026-11-12: the undo 10 329 819 instructions,
the redo 6 499 149.

**A delete parks the formulas it removes** (`TRAME-300`, `TRAME-301`). The formula engine keeps
the bytecode and the source text of each one, by cell. An undo that writes the same text back can take
the parked bytecode. It takes it when every line the formula names is back on the element its text
names. It then updates
the graph alone, with no parse and no compile. Any other text compiles, as a write does.

A formula
that reads positions or a virtual axis is never parked: its bytecode depends on the layout
(`TRAME-280`). Nor is one refused for a cycle.

A redo of the delete parks the formulas again. A peer's delete parks nothing. The park lives until
no undo step is left, or the engine reseeds. The history has no bound yet (`UI-THREAD-016`).

| Memory, 2026-11-11 | Bytes |
| :--- | ---: |
| A block of 500 parked formulas of the bench, `=A2*2`, the heap the engine held before the delete (`parked_tests::a_parked_block_of_five_hundred_rows_holds_its_bytecode`) | 472 217 |
| The line check each live formula keeps: per cell named, plus 16 per formula | 72 |
| That check on the sheet of 10k formulas of the bench | about 880 000 |

**One command is one step** (`TRAME-017`). Every commit a command makes joins the step it opens. A
peer's change that meets what the step wrote ends it, and each later commit is a step of its own. A
new step clears the redo side. A new identity of the session empties the history.

**An edit no step can replay ends the history** (`TRAME-290`). Three writes do
that: a write to a nested list or text, a write over a container, and a write that leaves one. No
recorded write of this build does any of them. A peer's write can still leave a container under a
key a delete purges.

A plain key of a nested map is a step. One recorded write reaches one: a move of a block writes the
anchor of each comment thread it carries (`TRAME-389`). A map a peer deleted since takes nothing back
(`UNDO-012`).

**Commands and events** (`ambre-bus`), the shared shape of `ambre-spec-undo.md section 3`:

| Shape | Direction | Carries |
|---|---|---|
| `TrameCommand::Undo` / `Redo` | UI to Logic | nothing: the history is the Logic thread's |
| `StaticKey<Commands>::UNDO` / `REDO` | chrome to Logic | the same two intents, from the toolbar or the keymap |
| `TrameEvent::UndoState { undo, redo }` | Logic to UI | what the two affordances may offer (`UNDO-006`) |

The engine field is the shared history of `ambre-spec-undo.md section 3`. The undo manager runs in
the test of `TRAME-286` alone, as the reference model.

**Which caches step 3 of the shared sequence reseeds** (`UNDO-005`), whole and from the document:

* the sheet index;
* the formula engine;
* the merge spans;
* the styles;
* the filter.

**What one undo item is** (`TRAME-017`):

| Gesture | Items |
|---|---|
| typing into a cell, however many keystrokes | one, sealed when the cell is left |
| one value typed into a whole selection | one (`TRAME-UI-053`) |
| a style applied to a whole selection | one (`TRAME-093`) |
| inserting a row, a column, or a sort | one each |
| applying or clearing a shared filter | one (`TRAME-FEAT-007`) |
| replacing every match in the sheet | one (`ambre-spec-find.md`, `FIND-006`) |
| opening or leaving a filter view | none: it changes no document (`TRAME-FEAT-016`) |
| saving, renaming or deleting a filter view | one each: the view is in the workbook (`TRAME-FEAT-090`) |
| adding, changing or removing a validation or a conditional format | one each (`TRAME-366`) |
| adding or removing a protection | none: a rule over the cells is configuration, not data (`features/ambre-spec-trame-cell-editing.md section 3`) |
| deleting a selection of five rows | one (`TRAME-088`) |

**Code:**

* `crates/ambre-trame/src/logic/commands.rs` -- `undo_state_event`, and the seal of the step at
  the head of the dispatcher;
* `crates/ambre-crdt/src/history/` -- the step each commit records, its replay, and the
  history, one type for the suite (`ambre-spec-undo.md section 3`); `history/record.rs` -- the
  mirror;
* `crates/ambre-trame/src/logic/history.rs` -- the seal of a step per command, and the tail an
  undo runs on what the step wrote;
* `chrome/commands.rs` -- the two command identifiers, the three chords, the enabled state.

---

## 4. SURFACE

| Trigger | Sends |
|---|---|
| `Ctrl+Z` | `Undo` (`UNDO-010`) |
| `Ctrl+Shift+Z` | `Redo` (`UNDO-011`) |
| `Ctrl+Y` | `Redo` (`TRAME-151`), the second binding users of other spreadsheets reach for |
| Undo and Redo, in the command palette | the same two intents, through the shared command path (`TRAME-288`) |

The two affordances are disabled from `UndoState` alone (`UNDO-006`): the chrome counts nothing.

---

## 5. REJECTED ALTERNATIVES

The shared decisions are `ambre-spec-undo.md section 5`. They are the local-only revert, the
broadcast inverse, the caches held equal to a whole reseed and the stack that dies with the
document. Trame's own:

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| One value or one style over a whole selection is one item | one item per cell written | a user who styles a thousand cells means one gesture, and pressing `Ctrl+Z` a thousand times to take it back is not an undo. The selection is what the user acted on, so the selection is what the item holds |
| A validation and a protection stay outside the history | recording them like any other write | a rule over the cells is configuration, not data. An undo that removes the protection a user just set takes back a decision rather than a change, and the two live at different speeds |
| Opening a filter view enters no history | recording the opening | it writes no document, so there is nothing to revert and nothing a peer would receive. What it changes is what this user looks at, and `TRAME-FEAT-016` keeps that local |
| Every edit records its own step | the undo manager's item, as for every other edit | on a sheet of 10k formulas, the manager spends about 336 million instructions undoing one line delete and 288 million redoing it, measured on 2026-11-07 under `callgrind`. On 2026-11-08 it spent 247 030 884 undoing one cell write, 299 192 706 for a second undo and 199 521 206 for a redo, 99.9 % of it in the checkout. The cost grows with the maps the item wrote, not with what it changed. The recorded step undoes that write in 231 789 |
| One history | two, the undo manager for most edits and a step of Trame's own for the line edits the manager replays too slowly | kept in step by counting items, the two disagreed on a list element. The manager names an element by its identity, a recorded step by its value, and an undo of a recorded delete puts back a new element. A later undo of an older move, sort or insert then revived or missed the old one, on origin/main, measured on 2026-11-08. A recorded insert failed the same way on its redo. Two histories stay sound only when every list write is recorded, and then the manager still spends about 250 million on each undo of a cell write |
| The inverse is recorded by Trame | a fix of the checkout inside Loro, on a fork | a fork of the CRDT engine is a second engine to keep, and every upstream release must be merged into it. The checkout rebuilds a map at a version by design, and the step of one edit is a few keys |
| The step is read from the commit against a mirror | each write site notes the key it writes before it writes | Trame writes the document in about five hundred places. A site that forgets to note leaves a write no undo takes back, and nothing fails. The mirror sees every commit, so no site can forget. It costs a copy of the plain content, and a walk of what each commit changed |
| A key a peer wrote after the edit keeps the peer's value | the undo manager's answer, the old value back over the peer's | that reverts a peer's operation, which `UNDO-007` forbids. The test of `TRAME-286` compares the two on every other key |
| A delete parks each removed formula in the formula engine, by cell | the bytecode in the history step itself | the step is a type of `ambre-crdt`, shared by the four applications. A Trame payload on it takes a generic parameter or a trait object on the one history of the suite. A second stack of Trame, kept in step by counting, is the two histories rejected above. The engine checks the text and the lines before each reuse, so a park that outlives its step costs memory and never a wrong value |
| A delete parks the bytecode of each formula | the parsed tree, compiled again on the undo | the tree skips the parse alone, about 6.4 million of the 9.7 million instructions the 500 compiles of the block cost on 2026-11-11. The bytecode skips both, and the undo checks the same lines either way |
| A block delete keeps its cells under hidden lines, and a sweep removes them once no session can undo (`TRAME-305`) | the cells removed at the delete, and written back by the undo | the undo of 500 rows wrote 1 000 keys and put 500 elements back: about 55 million instructions on 2026-11-11, against 12.8 million. The hidden lines cost the document their cells until the sweep, and the sweep takes the rule of `PROSE-121` |
| The movable list's cost per removed element is reported upstream | a fork of Loro that drains a run of elements at once | the fork is rejected above. The report is ready to file (`research/ambre-trame-block-delete-schema.md section 11`), and the sweep pays the cost off the gesture |
| Version history is a named snapshot the user asks for | a longer stack, or one persisted across sessions | a stack deeper than the session offers to revert operations the user cannot see, and no depth is the right one. A name is what a user recognizes a month later, and the roadmap schedules it as such (`ambre-roadmap.md` post-V1) |

---

## 6. NOT BUILT, AND NOT YET RULED

The shared gaps are in `ambre-spec-undo.md section 6`. Trame's own:

* **Version history does not exist** (`TRAME-123`, `TRAME-124`, `TRAME-153`, `TRAME-154`). No
  container, no command, no surface. A user who closes a document loses every step of it, and the
  roadmap's answer is a named snapshot rather than a longer stack. Prose carries a design for the
  same feature and Trame carries none (`features/ambre-spec-prose-undo.md section 5`). The shape is
  open: whether the snapshot list is per document or per application, and whether restoring one is
  a write or a fork.
