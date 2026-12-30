# AMBRE -- FEATURE: DUPLICATE ROWS AND SPLIT TEXTS

**Type:** Vertical (feature)

> A user removes the rows that repeat another one, or splits the texts of a column into several
> columns. The sheet shows the result first, and a press writes it.

Both tools work the same way. A section of the panel holds the choices, and the cells show what a
press would do. One button does it.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-473` | `INV` | The answer a tool shows MUST follow each change of the cells it reads. | this spec section 2, row 1 | `ambre_trame::logic::tests::group30::a_press_writes_what_the_user_saw`; `::an_open_tool_follows_its_rows` | none | verified |
| `TRAME-UI-416` | `OBS` | A cell that goes MUST show struck through, on the ground of the headers. | this spec section 4 | `ambre_trame::ui::renderer::tests::an_open_tool_shows_its_result_over_the_cells` | none | verified |
| `TRAME-UI-417` | `OBS` | A part MUST show in the cell it will take, on another ground where that cell holds a text. | this spec section 4 | `ambre_trame::ui::renderer::tests::an_open_tool_shows_its_result_over_the_cells` -- the two grounds, light and dark | none | verified |
| `TRAME-UI-418` | `OBS` | The button MUST name what the press does: the rows that go, or the filled cells it replaces. | this spec section 4 | `ambre_trame::ui::tidy_form_state::tests::the_button_names_the_rows_that_go`; `::the_button_names_the_cells_in_the_way`; `::what_a_press_did_stays_written`; `ambre_app::shell::trame_entries::a_text_splits_from_its_button` | none | verified |

### 1.2 Look at the result

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-419` | `POST` | Each of the two commands MUST open its section with the result shown on the sheet. | this spec section 4 | `ambre_app::shell::trame_entries::the_duplicate_rows_go_from_their_button`; `ambre_app::shell::trame_entries::a_text_splits_from_its_button` | none | verified |
| `TRAME-UI-415` | `POST` | Each choice of a section MUST show its own result over the same cells. | this spec section 4 | `ambre_trame::ui::tidy_form_state::tests::a_choice_asks_again_over_the_same_cells`; `ambre_app::shell::trame_entries::the_duplicate_rows_go_from_their_button` | none | verified |
| `TRAME-472` | `FRAME` | A tool that opens, or that takes a choice, MUST NOT write a cell. | this spec section 3 | `ambre_trame::logic::tests::group30::capitals_make_no_difference_and_a_space_does`; `::each_part_takes_its_own_column` -- each answer carries no delta | none | verified |
| `TRAME-458` | `POST` | Two rows MUST count as duplicates when each compared column holds the same value, whatever its capitals. | this spec section 3, ruled by the owner on 2026-12-28 | `ambre_trame::logic::tests::group30::capitals_make_no_difference_and_a_space_does`; `::a_row_is_compared_on_what_its_cells_hold` -- a space, or a text beside a number, keeps two rows apart | none | verified |
| `TRAME-465` | `POST` | The separator offered first MUST be the one the texts hold most often. | this spec section 3 | `ambre_trame::logic::tests::group30::the_most_frequent_separator_comes_first`; `ambre_app::shell::trame_entries::a_text_splits_from_its_button` | none | verified |

### 1.3 Remove the duplicate rows

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-474` | `POST` | The press MUST remove each row but the first of its group. | this spec section 3 | `ambre_trame::logic::tests::group30::the_rows_go_inside_the_range_in_one_undo` | none | verified |
| `TRAME-456` | `POST` | Each reference, name and rule MUST follow the rows that move up, and read a row gone as a deleted one. | this spec section 3; `features/ambre-spec-trame-rows-and-columns.md` | `ambre_trame::logic::tests::group30::what_reads_the_rows_follows_them`; `::a_data_rule_moves_with_its_rows`; `ambre_trame::logic::formula::closing::tests::a_row_moves_up_by_the_rows_gone_above_it`; `::a_run_gives_up_the_rows_that_went` | none | verified |
| `TRAME-470` | `POST` | The comments of a row gone MUST stand on the row it repeats. | this spec section 5 | `ambre_trame::logic::tests::group30::the_comments_of_a_row_gone_join_the_row_it_repeats` | none | verified |
| `TRAME-457` | `FRAME` | The press MUST NOT move a cell beside or under the range. | this spec section 5 | `ambre_trame::logic::tests::group30::the_rows_go_inside_the_range_in_one_undo` | none | verified |
| `TRAME-459` | `FRAME` | A row with no value in any compared column MUST stay. | this spec section 3, ruled by the owner on 2026-12-28 | `ambre_trame::logic::tests::group30::a_blank_row_and_the_title_stay` | none | verified |
| `TRAME-460` | `FRAME` | A row a filter hides MUST stay, and MUST NOT count as a duplicate. | this spec section 5 | `ambre_trame::logic::tests::group30::a_hidden_row_is_not_compared` | none | verified |
| `TRAME-461` | `FRAME` | A first row said to be a title MUST stay. | this spec section 3, ruled by the owner on 2026-12-28 | `ambre_trame::logic::tests::group30::a_blank_row_and_the_title_stay`; `ambre_app::shell::trame_entries::the_duplicate_rows_go_from_their_button` | none | verified |

### 1.4 Split the texts

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-464` | `POST` | The press MUST write each part, without the spaces around it, in its own column from the cell of the text. | this spec section 3 | `ambre_trame::logic::tests::group30::each_part_takes_its_own_column`; `ambre_app::shell::trame_entries::a_text_splits_from_its_button` | none | verified |
| `TRAME-469` | `POST` | Each part MUST read as if typed, except that one which looks like a formula stays a text. | this spec section 5 | `ambre_trame::logic::tests::group30::each_part_takes_its_own_column` -- `12` is a number, and `=1+1` a text | none | verified |
| `TRAME-466` | `FRAME` | The press MUST leave whole a formula, a number, and a row a filter hides. | this spec section 3, ruled by the owner on 2026-12-28 | `ambre_trame::logic::tests::group30::only_a_text_splits` | none | verified |
| `TRAME-467` | `FAIL` | Given one part a data rule refuses, the press MUST write nothing, and say why. | this spec section 3 | `ambre_trame::logic::tests::group30::a_refused_part_keeps_every_text_whole` | none | verified |

### 1.5 Press either button

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-463` | `POST` | One undo MUST take back the whole press. | this spec section 3 | `ambre_trame::logic::tests::group30::the_rows_go_inside_the_range_in_one_undo`; `::each_part_takes_its_own_column` | none | verified |
| `TRAME-475` | `FRAME` | The press MUST NOT write a cell the sheet did not show as changed. | this spec section 2, row 1 | `ambre_trame::logic::tests::group30::a_press_writes_what_the_user_saw` | none | verified |
| `TRAME-462` | `FAIL` | Given cells that changed since the user saw the result, the press MUST write nothing, and show the new result. | this spec section 2, row 1 | `ambre_trame::logic::tests::group30::a_press_writes_what_the_user_saw` | none | verified |
| `TRAME-468` | `FAIL` | Given a merged block among the cells it writes, the press MUST write nothing, and say why. | this spec section 5 | `ambre_trame::logic::tests::group30::a_merged_block_refuses_the_press`; `::a_split_over_a_merged_block_writes_nothing` | none | verified |
| `TRAME-471` | `FAIL` | Given a protected cell among those it writes, the press MUST write nothing, and name the range. | `features/ambre-spec-trame-cell-editing.md` | `ambre_trame::logic::protections::tests::a_tidy_press_over_a_closed_range_writes_nothing` | none | verified |

* **Budget.** none: each tool reads the range once per answer, and `ambre-spec-budgets.md` budgets
  no such read. A press lands under its batch row.
* **Boundary.** none of its own: a press is an edit of the document, and `ZK-001` seals every
  payload before it leaves the client.
* **Verification.** 25 `verified`. The two gestures run in a browser, from the menu and the
  palette to the button.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| looks at the rows that go | corrects a name in one of them | the correction | the row leaves the list, and an old press writes nothing (`TRAME-462`) | `logic::tests::group30::a_press_writes_what_the_user_saw` |
| looks at the rows that go | inserts a row above the range | the inserted row | the same rows struck, one row lower | `logic::tests::group30::an_open_tool_follows_its_rows` |

---

## 3. MODEL

**Containers.** None of its own. A press writes the cells of the sheet, as a paste of a cut does.

**Commands and events:**

| Shape | Direction | Carries |
|---|---|---|
| `TrameCommand::TryTidy(TidyAsk)` | UI to Logic | the tool and its choices, or the tool that closes; it writes nothing |
| `TrameEvent::Tidy(Option<TidyView>)` | Logic to UI | the result to show, after each ask and each change of the cells |
| `TrameCommand::Tidy { seen }` | UI to Logic | the result the user saw |
| `TrameEvent::Tidied(Tidied)` | Logic to UI | what the press did |

**The rows compared.** The range is the selection, or the filled block around a lone cell. A cell
counts for the value it shows: a formula for its result, and a number apart from the text of its
digits. Capitals make no difference, and a space does (`TRAME-458`). A row with no compared value is
never a duplicate (`TRAME-459`).

**The rows removed.** The rows that stay move up inside the range, and the block takes its last lines
back empty. A reference to a row that moved follows it. A reference to a row gone reads `#REF!`, and
a range over it gets shorter (`TRAME-456`).

**The texts split.** The tool takes the first column of the selection. It offers the comma, the
semicolon, the space and the tab. A space next to another separator belongs to that one, so
`Lea, Paris` splits on its comma (`TRAME-465`). Several spaces in a row cut once. Nothing between
two commas makes an empty part, which takes its column.

**One press, one answer.** The press carries the result the user saw. The Logic thread works the
result out again, and writes only when both are equal (`TRAME-462`).

**Code:** `crates/ambre-trame/src/logic/tidy/` works out the results and writes them.
`logic/formula/closing.rs` moves the references. `ui/tidy_form_state.rs` holds the two sections, and
`chrome/tidy_panel.rs` draws them. `ui/tidy_preview.rs` holds what the cells show.

---

## 4. SURFACE

| Trigger | Opens |
|---|---|
| "Remove duplicate rows...", in the menu of a cell, the "+" row of the panel and the palette | the section "Duplicate rows" (`TRAME-UI-419`) |
| "Split the text into columns...", in the same three places | the section "Split into columns" (`TRAME-UI-419`) |

| Part | Behaviour |
|---|---|
| "The first row is a title" | keeps the first row out, and names the columns after it (`TRAME-461`) |
| "Columns to compare" | one box per column, all ticked at first (`TRAME-UI-415`) |
| "Separator" | the most frequent one first (`TRAME-465`) |
| the line above the button | what a press will do, then what it did (`TRAME-UI-418`) |
| the button | "Remove 2 rows", "Split" or "Replace 1 cell"; off when a press would do nothing (`TRAME-UI-418`) |

A row that goes is struck through. A part shows on a green ground, and on an orange one over a
filled cell. One tool shows at a time, and nothing shows once its section closes.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The rows go inside the range (`TRAME-457`) | deleting the whole lines | a second table beside the range would lose rows nobody looked at |
| A row a filter hides stays (`TRAME-460`) | comparing every row, as Excel does | the user would lose a row the sheet never showed them |
| The comments of a row gone join the row it repeats (`TRAME-470`) | deleting them with the row | the two rows say the same thing, so what was said of one holds for the other |
| A merged block refuses the press (`TRAME-468`) | splitting the block first | the user would find their layout undone by a tool that says nothing of it |
| A part that looks like a formula stays a text (`TRAME-469`) | computing it | a text pasted from outside would then run in the sheet |
| The result shows on the sheet itself | a table of the result in a dialog | the user would look for their rows a second time |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A separator typed by the user.** The four offered cover the files the import meets.
* **A press judges no data rule on the rows that move up**, as a sort does not.
