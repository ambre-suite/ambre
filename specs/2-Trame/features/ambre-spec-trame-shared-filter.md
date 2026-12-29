# AMBRE -- FEATURE: SHARED FILTER
**Type:** Vertical (feature)

> A user hides the rows of a column that fail a test. Every collaborator sees the same hidden rows.
> A hidden row keeps its value and still counts in every formula: a filter is a view over the data,
> never a change to it.

A filter view is the same predicate, saved in the workbook for every member to open. The view a
user has open hides its rows for that user alone, as a filter view does in Google Sheets.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-002` | `INV` | A hidden row MUST stay hidden when the data moves: a sort or an insert MUST NOT transfer the hidden mark to another row. | this spec section 3 | `ambre_trame::logic::tests::group5::shared_filter_hidden_follows_sort` | none | verified |
| `TRAME-FEAT-003` | `INV` | A hidden row MUST still count in every formula: a filter changes what a user sees, never what the sheet holds. | this spec section 2, row 5 | `ambre_trame::logic::tests::group5::shared_filter_does_not_affect_sum` | none | verified |
| `TRAME-FEAT-005` | `INV` | Every collaborator MUST see the same hidden rows as the user who applied the filter. | this spec section 2, row 3 | `ambre_trame::logic::tests::group5::shared_filter_applies_on_remote_import` | none | verified |
| `TRAME-FEAT-031` | `INV` | The hidden rows MUST agree with the data: an edit to a filtered column MUST re-test that row. | this spec section 2, row 1 | `ambre_trame::logic::tests::group5::shared_filter_recomputes_on_edit` -- it drives the condition kind; `::filter_by_values_survives_a_reload` -- the values kind reads back and re-tests | none | verified |
| `TRAME-FEAT-030` | `INV` | A filter MUST NOT outlive the column it tests. | this spec section 3 | `ambre_trame::logic::tests::group5::filter_goes_with_its_column` | none | verified |
| `TRAME-FEAT-006` | `CONC` | When two users filter one sheet at the same moment, every peer MUST end on one filter and one hidden set. | this spec section 2, row 4 | `ambre_trame::logic::tests::group5::concurrent_filters_converge_lww`; `ambre_trame::logic::convergence_tests::two_peers_converge_under_interleaved_ops` -- a proptest that drives `ApplyFilter` and `ClearFilter` and asserts the elected hidden set | none | verified |
| `TRAME-FEAT-025` | `CONC` | A filter that wins a concurrent race MUST be one a user applied, whole: no peer MUST see one user's column joined to another user's operator or operand. | this spec section 2, row 7; section 6 | `ambre_trame::logic::tests::group5::concurrent_filters_elect_a_whole_definition` -- two peers filter at once and the elected definition is one of the two whole ones, on both peers | none | verified |
| `TRAME-UI-008` | `OBS` | A hidden row MUST occupy no height. | this spec section 4 | `ambre_trame::render::tests::cell_rect_collapses_over_hidden_rows` -- it reads the rectangle of a cell below a hidden row and finds it risen by that row's height | none | verified |
| `TRAME-UI-173` | `OBS` | A click MUST land on the row the user sees, never on the one the collapse moved out of the way. | this spec section 4 | `ambre_trame::ui::grid::tests::group2::filtered_rows_collapse_geometry_and_nav` -- it hit-tests a point over the collapsed range and reads back the visible row | none | verified |
| `TRAME-UI-154` | `OBS` | Arrow-key navigation MUST step over a hidden row. | this spec section 4 | `ambre_trame::ui::grid::tests::group2::filtered_rows_collapse_geometry_and_nav` -- the `nav` half of the same case | none | verified |
| `TRAME-FEAT-027` | `OBS` | While the sheet holds a filter, every column of the filtered block MUST carry a button on its first row, and a sheet with no filter MUST show none. | this spec section 4 | `ambre_trame::ui::renderer::tests::no_filter_button_shows_until_the_sheet_holds_a_filter` -- a header row of text with no filter draws none; `ambre_trame::ui::renderer::tests::autofilter_buttons_drawn_on_region_header_row`; `ambre_trame::ui::grid::tests::group1::filter_button_hit_test_matches_drawn_rect`; `::filter_button_scales_with_zoom` | none | verified |
| `TRAME-FEAT-043` | `OBS` | The button MUST show whether a filter is active on its column. | this spec section 4 | `ambre_trame::ui::renderer::tests::autofilter_button_shows_funnel_on_filtered_column` | none | verified |
| `TRAME-FEAT-046` | `OBS` | While a filter holds, the status bar MUST read the rows it shows out of the rows of its range. | this spec section 4; `research/ambre-trame-open-choices-study.md` section 2 | not built | unbuilt -- lands with the `Trame takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TRAME-FEAT-029` | `OBS` | What the status bar totals MUST be what a formula over the same cells totals, save text that reads as a number and a boolean, which only the formula counts. | this spec section 4 | `ambre_trame::logic::tests::group5::status_bar_total_matches_sum_under_a_filter`; `ambre_trame::logic::tests::group4::selection_stats_sums_as_a_formula_over_the_same_cells_does` -- a small term between two large ones, terms that cancel near the largest number, and an overflow | none | verified |
| `TRAME-FEAT-004` | `IO` | A filter MUST read back from the document as the filter the user applied. | this spec section 2, row 1 | `ambre_trame::logic::tests::group5::filter_by_values_survives_a_reload` -- a values filter exports, reloads and still hides the same row | none | verified |
| `TRAME-FEAT-009` | `IO` | A filter MUST hide the same rows after a reload as before it, for every operator it offers. | this spec section 3 | `ambre_trame::logic::tests::group5::condition_pass_covers_every_operator`; `::filter_pass_values` -- the predicate of a values filter; `::filter_by_values_survives_a_reload` -- the definition reads back from the document | none | verified |

### 1.2 Filter a column

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-034` | `PRE` | The rows MUST be tested on their computed value, never on their text. | this spec section 3 | `ambre_trame::logic::tests::group13::a_filter_reads_the_computed_value` | none | verified |
| `TRAME-FEAT-032` | `POST` | A filter MUST hold one condition per column, and show a row only when the row meets every condition. | this spec section 3; `research/ambre-trame-open-choices-study.md` section 2 | not built | unbuilt -- lands with the `Trame takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TRAME-256` | `POST` | A condition MUST compare text whatever its case. | this spec section 3 | `ambre_trame::logic::tests::group5::a_condition_compares_text_whatever_its_case` -- equality, the order and the substring tests | none | verified |
| `TRAME-FEAT-045` | `POST` | Applying a filter MUST hide every row that fails the test and no other. | this spec section 3 | `ambre_trame::logic::tests::group4::shared_filter_by_values_hides_nonmatching`; `::shared_filter_condition_greater_than` -- both assert the hidden mark row by row, one per filter kind; `ambre_app::shell::trame_entries::the_filter_entries_hide_rows_and_show_them_again` | none | verified |
| `TRAME-UI-304` | `POST` | Apply MUST send the filter the popover shows. | this spec section 4 | `ambre_trame::ui::filter_form_state::tests::properties::apply_sends_what_the_popover_shows` -- a property over random messages; `ambre_trame::tests::chrome_forms::a_reopened_filter_applies_the_condition_it_shows`; `::a_change_of_mode_and_back_shows_the_kept_condition` -- wasm tier, the shown fields | none | verified |
| `TRAME-FEAT-033` | `POST` | Applying a filter MUST report the number of rows it shows out of the rows of its range. | this spec section 4; `research/ambre-trame-open-choices-study.md` section 2 | not built | unbuilt -- lands with the `Trame takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TRAME-FEAT-007` | `POST` | An undo MUST remove a filter in one step, like any other change to the sheet. | this spec section 2, row 6 | `ambre_trame::logic::tests::group5::shared_filter_is_undoable`; `ambre_trame::logic::tests::group2::filtered_column_edit_is_one_undo_item` | none | verified |
| `TRAME-FEAT-035` | `FRAME` | Applying a filter MUST NOT change any cell value. | this spec section 5 | `ambre_trame::logic::tests::group13::a_filter_and_its_clear_keep_every_cell` -- the whole cells map compared; `ambre_trame::logic::tests::group5::shared_filter_does_not_affect_sum` | none | verified |
| `TRAME-FEAT-036` | `FRAME` | An edit outside the filtered column MUST NOT rewrite the hidden set. | this spec section 3 | `ambre_trame::logic::tests::group5::edit_outside_the_filtered_column_leaves_the_hidden_set_alone` | none | verified |
| `TRAME-FEAT-008` | `FAIL` | A filter that cannot apply MUST leave the sheet unchanged. | this spec section 4 | `ambre_trame::logic::tests::group5::shared_filter_noop_guards` -- a wrong sheet and a virtual column; `::clear_filter_unhides_and_noops_when_absent` | none | verified |
| `TRAME-FEAT-044` | `FAIL` | A filter that cannot apply MUST reach no collaborator. | this spec section 4 | `ambre_trame::logic::tests::group5::shared_filter_noop_guards` -- it asserts `update.is_none()` on each guard | none | verified |
| `TRAME-FEAT-037` | `FAIL` | A filter that cannot apply MUST say so. | this spec section 4 | `ambre_trame::logic::tests::group5::shared_filter_noop_guards` | none | verified |

### 1.3 Clear the filter

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-038` | `POST` | Clearing MUST remove both the definition and the hidden rows. | this spec section 3 | `ambre_trame::logic::tests::group5::clear_filter_unhides_and_noops_when_absent` -- the `unhides` half; `ambre_app::shell::trame_entries::the_filter_entries_hide_rows_and_show_them_again` | none | verified |
| `TRAME-FEAT-039` | `FRAME` | Clearing MUST NOT change any cell value. | this spec section 5 | `ambre_trame::logic::tests::group13::a_filter_and_its_clear_keep_every_cell` | none | verified |
| `TRAME-FEAT-040` | `FAIL` | Clearing with no filter active MUST reach no collaborator. | this spec section 4 | `ambre_trame::logic::tests::group5::clear_filter_unhides_and_noops_when_absent` -- the `noops_when_absent` half; `::shared_filter_noop_guards` | none | verified |

### 1.4 List the values of a column

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-026` | `POST` | The values offered for a column MUST hold each distinct visible value once. | this spec section 4 | `ambre_trame::logic::tests::group4::active_column_values_are_distinct_sorted_and_visible` | none | verified |
| `TRAME-FEAT-041` | `POST` | The values MUST be ordered as the column reads them, not as text. | this spec section 4 | `ambre_trame::logic::tests::group5::filter_values_are_ordered_as_the_column_reads` | none | verified |
| `TRAME-257` | `POST` | Two values that differ in case alone MUST be listed as one entry. | this spec section 4; `research/ambre-trame-open-choices-study.md` section 3, ruled by the owner on 2026-12-10 | not built | unbuilt -- lands with the `Trame takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TRAME-FEAT-042` | `FRAME` | Listing the values MUST reach no collaborator. | this spec section 3 | type-level -- the handler returns `TrameOutcome::display_only`, which builds `update: None`, so a read-only query cannot carry a delta | none | verified |

### 1.5 Keep a filter of one's own

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-015` | `POST` | Opening a filter view MUST recompute its hidden rows against the current document, never trust a stored set. | this spec section 3 | `ambre_trame::logic::tests::group21::a_view_hides_its_own_rows_and_leaves_the_document_alone` -- a value written after the save is tested on opening | none | verified |
| `TRAME-FEAT-087` | `POST` | While a filter view is open on a sheet, the rows hidden from its user MUST be those the view hides, whatever the shared filter hides. Leaving the view MUST show the shared filter again. | this spec section 3 | `ambre_trame::logic::tests::group21::a_view_replaces_the_shared_filter_until_it_is_left` | none | verified |
| `TRAME-FEAT-088` | `POST` | An open filter view MUST keep its rows tested against each edit. | this spec section 3 | `ambre_trame::logic::tests::group21::a_view_hides_its_own_rows_and_leaves_the_document_alone` -- a write into the view's column hides its row | none | verified |
| `TRAME-FEAT-089` | `FAIL` | Opening a view whose column is gone, or that names another sheet, MUST change nothing and say why. | this spec section 3 | `ambre_trame::logic::tests::group21::a_view_whose_column_is_gone_is_refused` | none | verified |
| `TRAME-FEAT-090` | `POST` | Saving, renaming and deleting a filter view MUST each be one write of the workbook and one undo item. Each command of a view MUST answer with the views of the sheet and the one open. | this spec section 3; section 4 | `ambre_trame::logic::tests::group23::each_write_of_a_view_is_one_undo_item`; `ambre_trame::logic::tests::group21::each_view_command_answers_with_the_list` | none | verified |
| `TRAME-FEAT-091` | `POST` | A saved filter view MUST reach every member and survive a reload. | this spec section 3 | `ambre_trame::logic::tests::group23::a_saved_view_reaches_every_member_and_survives_a_reload` | none | verified |
| `TRAME-FEAT-097` | `POST` | A filter view saved without a column and a condition MUST keep what the sheet shows: the view open, else the shared filter. With neither, the save MUST change nothing and say why. | this spec section 3 | `ambre_trame::logic::tests::group23::a_save_without_a_criterion_keeps_what_the_sheet_shows` | none | verified |
| `TRAME-FEAT-112` | `POST` | A temporary view saved for everyone MUST be the view its user has open from then on, with the same rows. No other save MUST open a view. | this spec section 3; section 4; `TRAME-FEAT-098` | `ambre_trame::logic::tests::group23::a_temporary_view_once_saved_is_the_one_open`; `ambre_app::shell::trame_entries::a_user_filters_for_their_eyes_alone` -- wasm tier, the bar shows the name and offers no second save | none | verified |
| `TRAME-FEAT-098` | `POST` | A member MUST be able to open a filter view that is never saved, for themselves alone, even without the right to write; leaving it MUST forget it. | this spec section 3 | `ambre_trame::logic::tests::group23::a_temporary_view_filters_without_a_write` -- it writes nothing, the role gate lets it pass, and the writes of a view are gated | none | verified |
| `TRAME-FEAT-099` | `POST` | A member's rename of a view MUST reach the list of every member. A member's delete of the view another user has open MUST show that user the shared filter again. | this spec section 3 | `ambre_trame::logic::tests::group23::a_members_delete_closes_the_view_another_has_open` | none | verified |
| `TRAME-FEAT-014` | `FRAME` | Opening or leaving a filter view MUST NOT emit any CRDT delta: which view a user has open is theirs alone, and no member receives it. | this spec section 3 | `ambre_trame::logic::tests::group21::a_view_hides_its_own_rows_and_leaves_the_document_alone` -- the document's version does not move; `ambre_trame::logic::tests::group23::a_saved_view_reaches_every_member_and_survives_a_reload` -- the member who saved it does not see it open | none | verified |
| `TRAME-FEAT-016` | `FRAME` | Opening a filter view MUST NOT be an undo item. | this spec section 3 | `ambre_trame::logic::tests::group21::a_view_hides_its_own_rows_and_leaves_the_document_alone` -- an undo after the opening reverts the edit before it | none | verified |
| `TRAME-FEAT-092` | `FRAME` | A filter view MUST NOT change the value of a formula: a total that skips hidden rows reads the shared filter alone. | this spec section 3; `TRAME-061` | `ambre_trame::logic::tests::group21::a_view_replaces_the_shared_filter_until_it_is_left` -- a `SUBTOTAL` reads one value inside and outside the view | none | verified |

### 1.6 Reach the views from the panel

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-238` | `OBS` | Under the filter controls, a sheet filtered for everyone MUST offer to save its filter as a view, and an open view MUST offer to close it. | this spec section 3 | `ambre_trame::ui::data_tools::tests::the_filter_views_offer_to_save_and_to_close` | none | verified |
| `TRAME-UI-241` | `OBS` | The sort and filter section MUST list each view of the sheet on one line that opens it, or leaves it when open. A name typed under the list MUST save what the sheet shows, and a blank one MUST save nothing. | this spec section 3 | `ambre_trame::ui::data_forms::tests::the_view_list_opens_leaves_and_saves`; `ambre_trame::ui::view_form_state::tests::a_press_opens_or_leaves_and_a_name_saves` | none | verified |
| `TRAME-UI-244` | `OBS` | While this reader has a filter view open, a bar over the grid MUST name the view, act on it, and offer a labelled Leave that shows the shared filter again. With no view open, no bar MUST show. | this spec section 4; `TRAME-FEAT-087` | `ambre_trame::ui::data_forms::tests::the_bar_names_the_open_view_and_leaves_it`; `ambre_trame::tests::chrome_ui::the_view_bar_names_the_open_view_and_leaves_it` -- wasm tier, a saved view, its menu, Leave, then no view; `ambre_app::shell::trame_entries::a_user_filters_for_their_eyes_alone` -- wasm tier, a temporary one saved for everyone | none | verified |
| `TRAME-UI-382` | `OBS` | The bar of an open filter view MUST show in a row of its own, over the grid, in an edit and out of one. On a phone, its name, its note and its buttons MUST stay inside the window. | this spec section 4; `TRAME-UI-244`; `TRAME-UI-208` | `ambre_app::shell::trame_entries::the_bar_of_a_view_fits_a_phone` -- wasm tier under the stylesheets of the shell, at 390 px, a view of one's own out of an edit and in one, then a saved one | none | verified |
| `TRAME-UI-328` | `OBS` | The filter popover MUST offer the filter for everyone, or for this user alone. A user who cannot write MUST see the second alone. | this spec section 4; `TRAME-FEAT-098` | `ambre_trame::ui::filter_form_state::tests::a_filter_goes_to_everyone_or_to_this_user`; `ambre_app::shell::trame_entries::a_user_filters_for_their_eyes_alone` -- wasm tier, a writer then a reader | none | verified |
| `TRAME-UI-356` | `OBS` | The operators of a condition MUST read in the language of the interface. | this spec section 4; `SETTINGS-074` | `ambre_trame::tests::chrome_forms::the_operators_of_a_condition_speak_the_language_of_the_page` -- wasm tier, the page in French | none | verified |
| `TRAME-UI-329` | `OBS` | The list of views MUST rename a view in its place. A blank name, or a view deleted meanwhile, MUST keep the field open and say so. | this spec section 4; `TRAME-FEAT-090`; `CHROME-695` | `ambre_trame::ui::view_form_state::tests::a_view_is_renamed_in_its_place`; `::a_blank_name_keeps_the_field_open`; `::a_deleted_view_keeps_what_the_user_typed`; `ambre_app::shell::trame_entries::a_user_filters_for_their_eyes_alone` -- wasm tier | none | verified |
| `TRAME-UI-245` | `OBS` | While this reader has a filter view open, the header strips MUST draw on the grey ground of the grid lines, and the headers of the active cell MUST keep their accent tint. | this spec section 4 | `ambre_trame::ui::renderer::tests::an_open_view_greys_the_headers_and_keeps_the_active_tint` | none | verified |

* **Budget.** none: the filter is one predicate pass over the rows a sheet holds, and
  `ambre-spec-budgets.md` budgets no filter.
* **Boundary.** none of its own: the filter is shared, so its definition is a document write, and
  `ZK-001` seals every payload before it leaves the client.
* **Verification.** 52 `verified`, 4 `unimplemented`. The definition is one register, so a
  concurrent race converges whole (`TRAME-FEAT-025`) and a filter by values reads back and re-tests
  correctly (`TRAME-FEAT-004`, `TRAME-FEAT-009`, `TRAME-FEAT-031`). The remaining gaps are stated
  once in section 6.

---

## 2. WHAT EACH USER SEES

Two peers, one sheet. The last column joins the example to the test that holds it.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| filters column A to show `a` alone | writes `a` into a row Alice's filter hides | the filter and Bob's text | the row returns, for both users | `logic::tests::group5::shared_filter_recomputes_on_edit` |
| filters column A | sorts the same range | the filter and the new row order | the same rows hidden, at their new positions | `logic::tests::group5::shared_filter_hidden_follows_sort` |
| filters column A | opens the sheet after her | one filter, one hidden set | the same collapsed grid; Bob's client applies the set, it does not re-test the rows | `logic::tests::group5::shared_filter_applies_on_remote_import` |
| filters column A on "greater than 1" | filters column A on "less than 3" at the same moment | one whole definition, elected as one register | the same rows hidden for both, from a test that proves the winner is one of the two whole filters (`TRAME-FEAT-025`) | `logic::tests::group5::concurrent_filters_elect_a_whole_definition` |
| filters column A | sums column A | the filter alone | a total over every row, hidden ones included | `logic::tests::group5::shared_filter_does_not_affect_sum` |
| filters column A, then undoes | -- | no filter | every row visible again, for both | `logic::tests::group5::shared_filter_is_undoable` |
| filters column A by values | filters column C by condition at the same moment | one whole definition, column and kind together | every peer sees one of the two filters, whole: never a column joined to another's kind | `logic::tests::group5::concurrent_filters_elect_a_whole_definition` |

---

## 3. MODEL

**Containers**, both declared in `ambre-spec-trame-schema.md section 3`:

* `filters_{sheet}` holds the definition as one register: the column and the kind together,
  postcard-encoded whole. An empty map is no filter.
* `filter_hidden_{sheet}` holds one entry per hidden row, keyed by the row identity. The mark
  follows its row through a sort, an insert or a delete (`TRAME-FEAT-002`).

**Commands and events** (`ambre-bus`):

| Shape | Direction | Carries |
|---|---|---|
| `StaticKey<Commands>::FilterColumn` / `ClearFilter` | chrome to Logic | no geometry: the Logic thread resolves the column against the active cell it tracks |
| `TrameCommand::ApplyFilterToActiveColumn { kind }` / `ClearActiveFilter` | UI to Logic | the definition alone, resolved against the tracked selection |
| `TrameCommand::RequestActiveColumnValues` | UI to Logic | nothing: a read-only query for the value list |
| `TrameEvent::ColumnValues { col, values }` | Logic to UI | the distinct visible values (`TRAME-FEAT-026`) |
| `TrameEvent::FilterApplied { hidden_row_count, col }` | Logic to UI | the count for the notice, the column for the button glyph |
| `TrameEvent::FilterCleared` | Logic to UI | the clearing, surfaced as a notice |

**Definition shape**, typed in `ambre-bus` and postcard-encoded whole into the register above:

* `FilterKind::Values(Vec<String>)` -- the listed values are the visible ones;
* `FilterKind::Condition { op: FilterOp, value }` -- one operator over one operand;
* `FilterOp` covers `eq`, `ne`, `gt`, `lt`, `gte`, `lte`, `contains`, `not_contains`,
  `starts_with`, `is_empty` and `is_not_empty` (`TRAME-FEAT-009`). A comparison and a substring
  test read text whatever its case, through the fold the formula operators read (`TRAME-256`).

**Engine state.** One field of `TrameState`, and its mirror on the UI side:

```rust
/// Grid positions of the rows the active filter hides. Derived from
/// `filter_hidden_{sheet}` on every filter or structural change, never persisted.
hidden_rows: HashSet<Pos<Row>>,
```

**Display shape.** A hidden row rides the viewport flagged, never dropped from it:

```rust
DisplayCell { is_filtered: true, /* the value and the style are unchanged */ }
```

**Steps, when a user applies a filter:**

1. resolve the column; a column with no data is a silent no-op (`TRAME-FEAT-008`);
2. bring the formula cache up to date, so each row is tested on its evaluated value, not its raw
   text;
3. write the identity of every failing row into `filter_hidden_{sheet}`, replacing the previous set;
4. store the definition in `filters_{sheet}`, replacing the previous one;
5. derive the grid positions and reply with the count.

**Steps, when the data changes:**

1. an edit to a cell of the filtered column re-tests the rows and rewrites the hidden set;
2. a sort, an insert or a delete rewrites nothing: the marks are keyed by row identity, so deriving
   the positions again is enough (`TRAME-FEAT-002`).

**Code:**

* `crates/ambre-trame/src/logic/filters.rs` -- apply, clear, recompute, the value list;
* `logic/filter_views.rs` -- the filter views: save, rename, delete, open, leave, the overlay;
* `logic/helpers.rs` -- `filter_pass`, the predicate for one row;
* `ui/grid/` -- the hidden-row set, the button geometry, the collapsed axis;
* `ui/renderer/` -- the buttons and the funnel glyph;
* `ui/filter_form_state.rs` -- the form state of the popover, and `chrome/popovers/filter.rs` its view;
* `chrome/commands.rs` -- the two context-menu entries.

**Filter views.** A saved view is a register of the workbook, in `filter_views_{sheet}`
(`ambre-spec-trame-schema.md section 7`). Which view a user has open is session state, held outside
the document:

| Shape | Direction | Carries |
|---|---|---|
| `TrameCommand::SaveFilterView { name, sheet_id, criterion }` | UI to Logic | one view, written to the workbook; no criterion keeps what the sheet shows (`TRAME-FEAT-097`) |
| `TrameCommand::RenameFilterView { view_id, name }` | UI to Logic | a new name, written to the workbook |
| `TrameCommand::DeleteFilterView { view_id }` | UI to Logic | the view to delete from the workbook; its user leaves it |
| `TrameCommand::ActivateFilterView { view_id }` | UI to Logic | the view to open; an unknown identity is a no-op |
| `TrameCommand::OpenTemporaryView { sheet_id, criterion }` | UI to Logic | a view opened and never saved (`TRAME-FEAT-098`) |
| `TrameCommand::LeaveFilterView { sheet_id }` | UI to Logic | the sheet whose view the user leaves |
| `TrameCommand::RequestFilterViews { sheet_id }` | UI to Logic | a read-only query for the list |
| `TrameEvent::FilterViewSaved { view_id }` | Logic to UI | the identity minted for the saved view |
| `TrameEvent::FilterViews { sheet_id, views, active, temporary }` | Logic to UI | each view of the sheet with its criterion, the one open and the temporary one (`TRAME-FEAT-090`) |

```rust
pub struct FilterViewRecord {   // postcard-encoded whole, under the view's minted id
    pub name: String,
    pub col:  Uid,               // the column's identity, so the view follows a sort
    pub kind: FilterKind,        // the same predicate the shared filter stores
}
```

The save, the rename and the delete are document writes, so each is one delta and one undo item.
The role gate refuses them to a member who cannot write. Opening and leaving are local, so a
reader opens a saved view or a temporary one (`TRAME-FEAT-098`).

At most `FILTER_VIEW_MAX` views are
read per sheet. Opening one re-tests the rows, then sends the viewport without those that fail
(`TRAME-FEAT-015`). An edit re-tests them while the view is open (`TRAME-FEAT-088`). A member's
delete of the view another user has open shows that user the shared filter (`TRAME-FEAT-099`).

An active view replaces the shared filter in what its user sees (`TRAME-FEAT-087`). A peer that
applies or clears the shared filter changes nothing under the view. Leaving the view shows the shared
filter again. A shared filter applied or cleared by the user in a view leaves the view first. A
total that skips hidden rows reads the shared filter alone, so every peer computes one value and an
export holds it (`TRAME-FEAT-092`).

---

## 4. SURFACE

Everything the user touches. The menu carrying the two entries is
`features/ambre-spec-trame-context-menu.md`.

**Triggers.**

| Trigger | Sends | Behaviour |
|---|---|---|
| the button on the range's first row | opens the popover | a click selects the button's column first, so the popover and the menu path are one path with two entry points (`TRAME-FEAT-045`) |
| context menu, "Filter the column" | opens the popover | over the active column. The entry reads "Remove filter" while a filter is active (`TRAME-FEAT-045`) |
| context menu, "Remove filter" | `ClearActiveFilter` | with no filter active it is a no-op, and nothing reaches the other users (`TRAME-FEAT-038`) |
| the popover, "For everyone" | `ApplyFilterToActiveColumn { kind }` | the Logic thread resolves the column against the active cell it tracks (`TRAME-FEAT-045`) |
| the popover, "Only for me" | `OpenTemporaryView { sheet_id, criterion }` | the column is the one the popover names (`TRAME-UI-328`) |

**The popover** offers the two kinds:

* a checkbox list of the column's distinct visible values;
* one condition: an operator and an operand.

"For everyone" sends the filter the popover shows (`TRAME-UI-304`). "Only for me" opens it as a
temporary view, and a reader gets that button alone (`TRAME-UI-328`). A popover opened again starts on
an empty condition. A peer that moves the column leaves the entry of the user as it is (`CHROME-695`).

The list arrives through a read-only round trip -- `RequestActiveColumnValues`, then `ColumnValues`
-- so the UI evaluates nothing (`TRAME-FEAT-026`).

**The buttons** (`TRAME-FEAT-027`), on the first row of the data block around the active cell:

* drawn only while the sheet holds a filter on a column of that block;
* one button per column of that block, at the right edge of its first-row cell;
* a chevron while the column is unfiltered, a funnel while a filter is active on it;
* before any filter exists, the context menu and the Filter row of the context panel reach the
  popover;
* a funnel badge on the column letter is a second cue.

**The collapsed axis** (`TRAME-UI-008`):

* a hidden row occupies no height, and the row numbers keep their values;
* vertical navigation steps over it;
* hit-testing uses the geometry the drawing uses, so a click lands on the row the user sees.

**An open filter view** shows a slim bar under the formula bar. The bar names the view, says that
nobody else sees it, and offers a labelled Leave (`TRAME-UI-244`). Its menu deletes a saved view. A
phone hides the formula bar out of an edit, and never this one, whose buttons go to a second line
(`TRAME-UI-382`).

On a temporary view, "Save for everyone" keeps it under the first free name `View N`. The bar then
shows that name and "Open for you alone.", with the saved view open (`TRAME-FEAT-112`). The panel
lists the saved views, and renames one in its place (`TRAME-UI-329`).

The header strips draw on the grey of the grid
lines, a neutral token. The headers of the active cell stay the only accent ones
(`TRAME-UI-245`). The grid takes no outline, as the owner ruled on 2026-12-22. The bar, the tint and
the hidden rows are this reader's alone (`TRAME-FEAT-014`).

**Events reaching the user.** `FilterApplied` and `FilterCleared` are chrome-only: the chrome relay
turns each into a notice. The column of the glyph travels with each window of cells, in
`ViewportData::filtered`. So an undo, a peer, a sheet switch and a load move it too (`TRAME-UI-251`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A filter hides rows and changes no value | dropping the rows from the data | a filter is a reading gesture, and it would make one an irreversible deletion of everyone's data |
| A filter hides rows and changes no value | excluding them from every formula | a user filters to read a subset, and expects the totals to hold |
| The author evaluates the rows, and the others apply the result | every peer re-tests the rows against its own state | one evaluation gives one answer; two peers evaluating a formula at different moments can disagree |
| The hidden set is keyed by row identity | marking a row by its position | a single insert invalidates it. An identity follows its row through a sort, an insert and a delete, with no recompute |
| The definition is stored in the document | keeping the filter in the local session, like the open filter view | the filter is shared, so it must survive a reload and reach a peer that connects later |
| A filter is an ordinary change to the sheet | making a filter non-undoable, as Google Sheets does | the user then carries an exception in mind: one gesture on the sheet that the undo key does not answer |
| A filter is an ordinary change to the sheet | a separate history for view changes | two stacks have to be ordered against each other on every undo, and the ordinary path already undoes, redoes and converges |
| An edit recomputes the hidden set, a structural change does not | recomputing after every change | it costs one pass over the column for nothing: only an edit can change the outcome of the test, and a move changes positions alone |
| The buttons show only while the sheet holds a filter | drawing them on the first row of every data block | a row of headers then reads as a filter nobody set, and each button covers the end of a header text |
| The buttons sit on the data's first row | the funnel badge on the column letter alone | it sits far from the values it describes; the affordance belongs where the data is, as it does in Excel |
| A saved view is a register of the workbook | keeping each view on the device of the user who saved it | a view is often made for others: a manager saves "my team", and each member opens it. Google Sheets and Excel keep views in the file for that reason. The open view stays personal, so no member's reading moves another's |
| Which view a user has open is session state | a per-user container in the document | every peer would merge and undo the switch of one reader. Opening a view is a reading gesture, so it reaches no collaborator and enters no history |
| A view re-tests the rows on each opening | trusting the persisted set | it shows a stale view of live data: the document changed since the view was saved, so a stored hidden set names rows that may now pass. The predicate is cheap and the set is not a fact |
| The value list excludes hidden rows | listing every value of the column, including those the active filter hides | the list shows what the current view holds, so a second filter narrows the first |
| The popover is DOM chrome anchored under its column | drawing the popover on the `DrawSurface`, beside the cells it filters | it needs a scrolling list, a search field and checkboxes, which the chrome toolkit already gives; a canvas overlay would reimplement all three and take the keyboard from the grid |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A filter over a merged block** is unspecified. `features/ambre-spec-trame-cell-merges.md
  section 6` states the same gap from the other side.
* **`SUBTOTAL`** is not built: no function excludes the hidden rows today (`TRAME-FEAT-003` is the
  reason a user needs one).
* **Colour filters** are not built: the kinds are values and condition.
* **The view a user has open does not survive a reload.** A saved view does; reopening the last
  one is not ruled.
