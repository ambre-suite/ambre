# AMBRE -- FEATURE: NAMED RANGES

**Type:** Vertical (feature)

> A user gives a range a name -- `TOTAL` for `A1:A3` -- and writes `=SUM(TOTAL)` instead of the
> coordinates. The name is stored with the document, so every collaborator reads the same one.

One container, two commands and one resolution step. It is small, and it is where five rules the
formula engine holds elsewhere stop holding. The same name resolves differently per reader, and a
rename breaks what a formula would have survived.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-062` | `INV` | A name MUST resolve to the same cells for every reader. | this spec section 2, row 3 | `ambre_trame::logic::tests::group1::unqualified_name_resolves_the_same_for_every_reader` | none | verified |
| `TRAME-066` | `INV` | A name MUST NOT be defined in terms of another name. | this spec section 3 | type-level -- the rebuild resolves every stored reference against an empty name table, and a bareword absent from it is a hard error, so the definition is dropped | none | verified |
| `TRAME-064` | `INV` | A formula using a name MUST read the cells the name covers now, not the values they held when it was defined. | this spec section 3 | `ambre_trame::logic::tests::group1::named_range_defines_resolves_and_deletes` -- it edits a covered cell and reads the new total | none | verified |
| `TRAME-067` | `INV` | A name reaching another sheet MUST survive that sheet being renamed. | this spec section 5 | `ambre_trame::logic::tests::group1::name_on_another_sheet_survives_its_rename` | none | verified |
| `TRAME-373` | `INV` | A name MUST cover the same cells whether its definition was typed with `$` or without, and wherever a formula that reads it is copied. | this spec section 3; `features/ambre-spec-trame-formula-engine.md` (`TRAME-219`, `TRAME-367`) | `ambre_trame::logic::tests::group25::a_name_reads_as_absolute` -- two anchored definitions stored as the bare one, and a formula pasted elsewhere | none | verified |
| `TRAME-403` | `INV` | A name MUST follow the cells it covers through each edit of the lines, as a range of a formula does. | this spec section 3; `TRAME-228`; `TRAME-227` | `ambre_trame::logic::named::tests::a_name_follows_the_rows_inserted_above_and_inside`; `::a_name_shrinks_with_its_rows_and_breaks_with_the_last`; `::a_name_keeps_its_rectangle_through_a_sort` -- each on the peer that edits and on one that opens the document | none | verified |
| `TRAME-430` | `INV` | A name MUST hold whole columns or whole rows, and count the lines added later. | this spec section 3; `TRAME-048` | `ambre_trame::ui::view::view_tests::moved_lines::bands::a_name_of_a_column_holds_the_column` -- a sum over the name reads a row written after it | none | verified |
| `TRAME-063` | `IO` | A name MUST survive closing and reopening the document. | this spec section 3 | `ambre_trame::logic::tests::group1::named_range_defines_resolves_and_deletes` -- it runs over a snapshot export and import | none | verified |
| `TRAME-065` | `OBS` | A formula reading a name that no longer exists MUST show an error. | this spec section 5 | `ambre_trame::logic::tests::group1::named_range_defines_resolves_and_deletes`; `ambre_trame::logic::formula::parser::tests::undefined_name_is_error` | none | verified |
| `TRAME-068` | `CONC` | Two users defining the same name at once MUST converge on one definition. | this spec section 2, row 1 | `ambre_trame::logic::convergence_tests::two_peers_converge_under_interleaved_ops` -- proptest: concurrent defines and removals of one name, the named-range map compared on both peers | none | verified |
| `TRAME-399` | `CONC` | Two users renaming one name at once MUST converge, on the names as on the formulas. | this spec section 2, row 5 | `ambre_trame::logic::convergence_tests::two_peers_converge_under_interleaved_ops` -- proptest: concurrent defines, renames and removals, the names and the cells compared on both peers | none | verified |
| `TRAME-401` | `CONC` | A formula written with the old name while another user renames it MUST keep its text and show an error. | this spec section 2, row 6; `TRAME-065` | `ambre_trame::logic::rename_name_tests::a_formula_written_with_the_old_name_meanwhile_shows_an_error` | none | verified |
| `TRAME-406` | `CONC` | A line inserted while another user renames the name MUST leave the name on its cells for both. | this spec section 2, row 7; `TRAME-399` | `ambre_trame::logic::named::tests::an_insert_and_a_rename_at_once_keep_the_total` | none | verified |
| `TRAME-412` | `OBS` | The list of names MUST follow each change of any user, with every name of the workbook, its cells, and an alphabetical order. | this spec section 4 | `ambre_trame::logic::name_list::tests::the_list_follows_each_change_of_a_name`; `::the_list_follows_a_peer` | none | verified |
| `TRAME-414` | `OBS` | The count of the formulas that use a name MUST leave out a text that quotes it, a longer name and a removed row. | this spec section 3 | `ambre_trame::logic::name_list::tests::the_count_holds_the_formulas_that_use_the_name` | none | verified |
| `TRAME-UI-311` | `OBS` | The name box MUST show the name of the selection when it covers exactly the cells of a name on the sheet, and its reference otherwise. | this spec section 4; `TRAME-UI-091` | `ambre_trame::ui::names::tests::the_box_reads_the_name_of_the_selection` | none | verified |

### 1.2 Give a range a name

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-069` | `FAIL` | A definition that is not a reference MUST be refused when it is made. | this spec section 5 | `ambre_trame::logic::tests::group1::definition_that_is_not_a_reference_is_refused` | none | verified |
| `TRAME-155` | `FAIL` | A definition whose name no formula can read MUST be refused when it is made. | this spec section 4 | `ambre_trame::logic::tests::group1::name_a_formula_cannot_read_is_refused` | none | verified |
| `TRAME-UI-313` | `POST` | The names section MUST name the selection, and change a name or its cells. | this spec section 4 | `ambre_trame::ui::name_form_state::tests::a_new_name_starts_from_the_selection`; `::a_change_sends_what_changed_alone`; `ambre_trame::tests::chrome_forms::a_name_is_made_from_the_selection` -- wasm tier | none | verified |
| `TRAME-UI-319` | `FRAME` | A change of a name MUST NOT send the part the user left as it was. | this spec section 4; `TRAME-UI-313` | `ambre_trame::ui::name_form_state::tests::a_change_sends_what_changed_alone` | none | verified |
| `TRAME-UI-314` | `FAIL` | A name no formula reads, a name another range has, or a text that names no cells MUST write nothing, keep the form open and say which. | this spec section 4; `TRAME-155` | `ambre_trame::ui::name_form_state::tests::an_unreadable_form_stays_open_and_says_why`; `ambre_trame::tests::chrome_forms::a_name_is_made_from_the_selection` -- wasm tier, the words of the refusal | none | verified |

### 1.3 Rename a name

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-398` | `POST` | A rename MUST rewrite every formula that uses the name, those of the conditional formats among them, in the one undo item of the rename. | this spec section 3 | `ambre_trame::logic::rename_name_tests::a_rename_rewrites_each_formula_that_uses_the_name`; `::one_undo_takes_a_rename_back`; `::a_formula_on_a_removed_line_takes_the_new_name`; `::a_rename_rewrites_the_formula_of_a_conditional_format` | none | verified |
| `TRAME-402` | `FRAME` | A rename MUST NOT change a text, a longer name that starts the same, or the cells the name covers. | this spec section 3 | `ambre_trame::logic::rename_name_tests::a_rename_rewrites_each_formula_that_uses_the_name` -- a typed text, a quoted one, `TOTAL_2`, and the same totals | none | verified |
| `TRAME-400` | `FAIL` | A rename to a name that exists, or that no formula can read, MUST be refused and change nothing. | this spec section 3; `TRAME-155` | `ambre_trame::logic::rename_name_tests::a_rename_to_a_taken_or_unreadable_name_is_refused` -- an unknown name and an unchanged one change nothing either | none | verified |

### 1.4 Remove a name

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-156` | `FRAME` | Removing a name that was never defined MUST change nothing. | this spec section 3 | `ambre_trame::logic::tests::group12::removing_an_unknown_name_changes_nothing` | none | verified |
| `TRAME-UI-315` | `PRE` | A delete of a name that formulas use MUST first say how many, and wait for the user. A name nothing uses MUST leave at once. | this spec section 4; `TRAME-414` | `ambre_trame::ui::name_form_state::tests::a_delete_says_how_many_formulas_use_the_name`; `::a_name_nothing_uses_leaves_at_once` | none | verified |

### 1.5 Go to a name

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-413` | `POST` | Going to a name MUST select its cells, on the sheet that holds them. A name with no cell left MUST say so. | this spec section 4 | `ambre_trame::logic::name_list::tests::going_to_a_name_selects_its_cells_on_their_sheet`; `::going_to_a_broken_name_says_so` | none | verified |
| `TRAME-424` | `FRAME` | Going to a name MUST NOT write the document. | this spec section 4; `TRAME-413` | `ambre_trame::logic::name_list::tests::going_to_a_name_selects_its_cells_on_their_sheet` -- no delta | none | verified |
| `TRAME-UI-312` | `POST` | Enter in the name box MUST go to the cells or the name typed, and name the selection with a new name. A text that is neither MUST stay, marked, and send nothing. | this spec section 4; `CHROME-696` | `ambre_trame::ui::name_box_form_state::tests::a_reference_and_a_known_name_go_to_their_cells`; `::a_new_name_names_the_selection`; `::a_text_that_leads_nowhere_stays_marked`; `ambre_trame::ui::names::tests::a_reference_and_a_boolean_are_no_names`; `ambre_trame::tests::chrome_forms::the_name_box_goes_to_cells_and_marks_a_text_it_cannot_read` -- wasm tier | none | verified |

* **Budget.** none: a name resolves through one map lookup while a formula compiles, and
  `ambre-spec-budgets.md` budgets no name resolution.
* **Boundary.** none of its own: a name is a document write, and `ZK-001` seals every payload
  before it leaves the client.
* **Verification.** 29 `verified`. What holds is the definition. It is refused when it could not
  resolve. It is stored by sheet id, so every reader resolves one target whatever tab it looks at
  (`TRAME-021`). The convergence property drives concurrent definitions and removals of one name.

---

## 2. WHAT EACH USER SEES

| A does | B does | Converged document | What each user sees | Test |
|---|---|---|---|---|
| defines `TOTAL` as `A1:A3` | defines `TOTAL` as `B1:B9` | one definition, elected by last write | one range on both screens, and the other user's definition is gone with no notice | none (`TRAME-068`) |
| writes `=SUM(TOTAL)` | deletes `TOTAL` | the formula, and no name to reach | both read `=SUM(TOTAL)` as text where the total stood (`TRAME-065`) | `ambre_trame::logic::tests::group1::named_range_defines_resolves_and_deletes`, one peer |
| defines `TOTAL` as `A1:A3` while on `Sheet1` | reads `=SUM(TOTAL)` while on `Sheet2` | one definition, one text | different numbers, from the same document (`TRAME-062`) | none |
| renames `TOTAL` to `Sales` | renames `TOTAL` to `Rate` | both names, over the same range | each formula reads one of the two, and the same total (`TRAME-399`) | the convergence property |
| renames `TOTAL` to `Sales` | writes `=SUM(TOTAL)` in the same second | the formula, and no name to reach | both read `#NAME?` in that cell (`TRAME-401`) | `ambre_trame::logic::rename_name_tests::a_formula_written_with_the_old_name_meanwhile_shows_an_error` |
| inserts a row above the range | renames `TOTAL` to `Sales` | the row, and the name on the cells it covered | the same total as before (`TRAME-406`) | `ambre_trame::logic::named::tests::an_insert_and_a_rename_at_once_keep_the_total` |
| edits `A2`, inside `TOTAL` | reads `=SUM(TOTAL)` | the edit | the same new total (`TRAME-064`) | the same test |

---

## 3. MODEL

**Container.** `named_ranges`, a workbook-level map declared in
`ambre-spec-trame-schema.md section 3`. The key is the name. The value is a reference in the stored form
of a formula, each corner named by its lines (`TRAME-403`). The name is the unit two concurrent
writers race for.

**Commands** (`ambre-bus`):

| Shape | Direction | Carries |
|---|---|---|
| `TrameCommand::DefineName { name, reference }` | UI to Logic | the name and its reference text. Redefining is the same command |
| `TrameCommand::RenameName { from, to }` | UI to Logic | the name and its new spelling. An unknown name is a no-op (`TRAME-400`) |
| `TrameCommand::DeleteName { name }` | UI to Logic | the name alone. An unknown name is a no-op that emits nothing (`TRAME-156`) |
| `TrameCommand::GoTo` | UI to Logic | the cells or the name to select (`TRAME-413`) |
| `TrameCommand::CountNameUses { name }` | UI to Logic | the name a user asks to delete |
| `TrameEvent::Names` | Logic to UI | each name, its cells as a user writes them, and where they stand. Sent when the list changed (`TRAME-412`) |
| `TrameEvent::NameUses { name, formulas }` | Logic to UI | the count of the formulas that use it (`TRAME-414`) |

**Resolving, in steps.** The in-memory table is derived, never stored:

1. Every reseed clears the table and reads the container.
2. Each stored reference is parsed as a formula and resolved with an **empty** name table, so a
   nested name fails (`TRAME-066`).
3. A reference that fails to parse or to resolve is dropped, and the name is left absent. Only a
   document written elsewhere holds one: `DefineName` refuses it (`TRAME-069`).
4. A definition an older build stored unqualified binds to the first sheet of the strip, the one
   every reader agrees on (`TRAME-062`).
4. Compilation expands a bareword in a formula into the target the table holds, before any binding
   happens. A name is not a reference kind, it is a rewrite.

**Defining, in steps.** Both commands follow one shape:

1. For a definition, refuse a key the grammar would not read as a name (`TRAME-155`). The
   command carries a `Validated<DefinedName>`, which only a text with a name's shape makes. The grammar reads
   some such words as something else first, `A1` or `TRUE`, and those are refused here. Refuse a
   text that is not a reference to a live sheet (`TRAME-069`). Whole lines, such as `C:C`, are a
   reference (`TRAME-430`). A refusal answers with an error and
   writes nothing.
2. Store the reference qualified by a sheet id: the active sheet's for an unqualified one, the
   named sheet's id for a display name (`TRAME-062`, `TRAME-067`).
3. Write the container, and commit -- one command is one undo item.
4. Reseed the engine, so every formula using the name recomputes.
5. Send the delta to Sync, and a full data reset to the UI.

**Renaming, in steps.** A formula stores the name it reads, so a rename touches each one:

1. Refuse a new name that exists, or that the grammar would not read (`TRAME-400`).
2. Move the definition to the new key as it is stored.
3. Rewrite each formula that uses the name (`TRAME-398`): the cells of every sheet and the operands
   of the rules. The cells of a removed line are among them.
4. Commit once, reseed the engine, and send the delta.

**Code.** `logic/name_list.rs` -- the list and the jump; `logic/rename_name.rs` -- `rename_name`;
`logic/named.rs` -- `rebuild_named`, `define_name`, `delete_name`; `formula/parser/resolve.rs` --
`resolve_refs`, which performs the expansion.

---

## 4. SURFACE

| Question | Answer |
|---|---|
| How a name is written | a bareword inside a formula: `=SUM(TOTAL)` (`TRAME-064`) |
| When the grammar tries it | last: after a function call, a qualified reference, an error literal and a plain reference (`TRAME-155`) |
| What a name may be called | an ASCII letter or underscore, then ASCII letters, digits and underscores: a `Validated<DefinedName>`. `DefineName` also refuses a word the grammar reads first (`TRAME-155`) |
| What `TRUEVALUE` is | a name. A bareword merely starting with `TRUE` is not the boolean (`TRAME-393`) |
| Where a name may be used | any formula in the workbook. There is no per-sheet scope (`TRAME-062`) |
| What the formula bar shows | the name, never the coordinates: the expansion happens after the text is stored (`TRAME-032`) |

**The name box**, on the left of the formula bar, is a field. It shows the name of the selection, or
its reference (`TRAME-UI-311`). `Enter` goes to the cells or the name typed, or names the selection
(`TRAME-UI-312`), and gives the focus back to the grid. `Escape` takes the text back. A reader goes
to a name and gives none.

**The names section** of the context panel lists every name of the workbook. It shows over a selection
that meets a name (`TRAME-UI-233`). "Name the cells..." opens it from the cell menu, the "+" row or
the palette. A press on a line goes to its cells. A pencil changes the name or its
cells, and a bin deletes it (`TRAME-UI-313`, `TRAME-UI-315`). A name whose cells are gone stays
listed, and says so.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A name is stored in the form of a formula, by its lines | storing the reference as A1 text, read again on each reseed | an insert above the range moved the name off its cells, and a delete never broke it. A formula beside it followed the same edit, so `=SUM(TOTAL)` and `=SUM(A1:A3)` parted. |
| A name is expanded before compilation | a `PushName` instruction resolved at evaluation | it makes names a third reference shape, needing its own binding rule, its own dirty rule and its own cycle rule. Expanded before compilation, the compiler, the graph and the machine handle exactly two. |
| A name cannot be defined in terms of another | resolving names transitively, with a depth limit | names would then form a graph of their own, needing a second cycle detector before the first one runs (`TRAME-066`). |
| The namespace is the workbook | sheet-scoped names, as the file formats carry | a name is a vocabulary a document agrees on; scoping it per sheet means two definitions of `TOTAL` that look identical in the formula bar. |
| Redefining is the same command as defining | a separate `RedefineName` | a name manager that distinguishes defining from redefining needs a "does it exist" round trip that races another writer. |
| A rename rewrites the formulas | storing an id in each formula, and the name once | it changes what every formula stores, for a gesture that is rare; the text of a formula stays readable in an export. |
| Redefining is the same command as defining | a refusal when the name is taken | it turns an ordinary edit into an error the user has to clear before retyping what they meant. |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The box does not open a list.** Excel and Google Sheets show the names under an arrow of the box.
  Here the panel lists them, and the box only reads what a user types.
* **A phone shows the name box during an edit alone.** Its bar is hidden otherwise (`TRAME-UI-208`),
  so the panel is the way to the names there.
