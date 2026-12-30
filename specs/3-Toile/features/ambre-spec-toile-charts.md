# AMBRE -- FEATURE: THE CHARTS OF THE BOARD

**Type:** Vertical (feature)

> A user presses the chart of the Insert menu during a workshop. A chart stands in the middle of
> the board at once, and the user types the votes over its sample values.

What a chart is stands in `1-Foundations/ambre-spec-charts.md`.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-609` | `OBS` | The panel over a chart MUST hold its values in a table, one named field per cell. | this spec section 4, ruled by the owner on 2026-12-26; `CHART-003` | `ambre_toile::ui::chart_table_form_state::tests::each_field_has_a_name`; `ambre_toile::ui::chart_table_form_state::tests::a_label_that_is_a_day_shows_as_a_date`; `ambre_toile::ui::chart_table_form_state::tests::the_table_shows_what_the_chart_holds` -- under any run of presses and of writes by a peer; `ambre_toile::tests::chrome_chart::a_value_typed_in_the_table_reaches_the_chart` -- wasm tier | none | verified |
| `TOILE-UI-612` | `OBS` | A long table MUST show its first lines, and the rest at a press. | this spec section 4 | `ambre_toile::ui::chart_table_form_state::tests::a_long_table_shows_more_on_demand`; `ambre_toile::tests::chrome_chart::a_press_shows_more_lines` -- wasm tier | none | verified |
| `TOILE-UI-615` | `OBS` | The panel MUST show the settings of the one selected chart, and none of a locked one. | this spec section 4, ruled by the owner on 2026-12-26; `CHART-062` | `ambre_toile::ui::chart_panel::tests::the_panel_shows_the_one_unlocked_chart`; `ambre_toile::ui::chart_panel::tests::a_press_of_the_shared_controls_writes_and_comes_back`; `ambre_toile::tests::chrome_chart::a_press_on_a_kind_changes_the_chart_and_its_sections` -- wasm tier | none | verified |
| `TOILE-UI-617` | `OBS` | A shape over a chart MUST cover the letters of the chart. | this spec section 3; `CANVAS-122` | `ambre_toile::ui::walk::chart::tests::a_shape_over_a_chart_covers_its_letters` | none | verified |

### 1.2 Make a chart

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-613` | `OBS` | Insert a chart MUST put a chart of sample values in the middle of the view at once, selected. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_toile::ui::view::driver::view_tests::charts::insert_a_chart_puts_one_in_the_middle_of_the_view`; `ambre_toile::ui::view::driver::view_tests::charts::a_show_adds_no_chart`; `ambre_belt::toile::tests::charts::a_chart_is_inserted_typed_and_deleted` | none | verified |

### 1.3 Type the values

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-610` | `OBS` | A text typed in a cell MUST reach the chart as one write, when the user leaves the cell. | this spec section 3 | `ambre_toile::ui::chart_table_form_state::tests::a_cell_writes_when_the_user_leaves_it`; `ambre_toile::ui::chart_table_form_state::tests::enter_goes_down_the_column`; `ambre_toile::ui::chart_table_form_state::tests::a_text_reads_as_the_number_it_spells`; `ambre_toile::ui::chart_table_form_state::tests::a_peer_leaves_the_text_being_typed`; `ambre_toile::ui::chart_table_form_state::tests::a_label_that_is_a_day_shows_as_a_date`; `ambre_toile::ui::chart_table_form_state::tests::the_table_shows_what_the_chart_holds`; `ambre_belt::toile::tests::charts::a_chart_is_inserted_typed_and_deleted`; `ambre_toile::tests::chrome_chart::a_value_typed_in_the_table_reaches_the_chart` -- wasm tier | none | verified |
| `TOILE-UI-611` | `OBS` | Cells copied from a sheet MUST fill the table from the cell they are pasted in, and the panel MUST say when the table is full. | this spec section 4 | `ambre_toile::ui::chart_table_form_state::tests::cells_of_a_sheet_fill_the_table`; `ambre_toile::ui::chart_table_form_state::tests::a_block_too_large_is_cut_and_said`; `ambre_toile::tests::chrome_chart::a_pasted_block_fills_the_table` -- wasm tier | none | verified |
| `TOILE-UI-616` | `OBS` | The panel MUST add a place or a series at the end of the table, take each one out, and exchange the two sides. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_toile::ui::chart_panel::tests::a_line_comes_and_goes`; `ambre_toile::ui::chart_panel::tests::the_switch_turns_the_table_and_back`; `ambre_toile::tests::chrome_chart::the_buttons_of_the_table_add_and_remove_a_line` -- wasm tier | none | verified |

### 1.4 Read a chart

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-614` | `OBS` | The pointer over a mark of a chart MUST open a bubble with its words, which closes when the chart changes or the user presses, scrolls or types. | this spec section 4; `CHART-060` | `ambre_toile::ui::view::driver::view_tests::charts::the_pointer_over_a_mark_says_its_value`; `ambre_toile::ui::view::driver::view_tests::charts::a_turned_chart_says_the_value_of_a_mark`; `ambre_toile::ui::view::driver::view_tests::charts::a_bubble_goes_when_its_chart_changes` | none | verified |

* **Budget.** none of its own: a chart draws and reduces inside `1-Foundations/ambre-spec-budgets.md`.
* **Boundary.** none of its own: a chart is document content, sealed with it (`ZK-001`).
* **Verification.** 9 `verified`.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| adds a series | adds a series at the same moment | both, each with its values | two series more | `logic::state::charts::tests` |
| types in a cell | changes that cell | the value of Bob, then the one of Alice when she leaves the cell | the letters of Alice stay under her hand | `ui::chart_table_form_state::tests` |
| rests the pointer on a bar | types a new value for it | the new value | the bubble of Alice closes | `ui::view::driver::view_tests::charts` |

---

## 3. MODEL

**Container.** the element of a chart, and its table (`ambre-spec-toile-schema.md section 5`).

**The table is a form.** The document holds the cells. The form holds the one text the user is
typing, so a write of a peer never takes a letter from it (`TOILE-UI-610`).

**A text reads as a number** in the language of the board: a decimal comma, a percentage, an
amount. A date is a number where the labels of the chart are days, and a text elsewhere. A text
that says what the cell holds writes nothing.

**A chart covers what lies under it.** The painter raises the surface around each chart
(`TOILE-UI-617`). The text of a note is drawn after every shape, so it stands over a chart placed
on the note.

**Code:** `ambre_toile::ui::chart_panel`, `ambre_toile::ui::chart_table_form_state`,
`ambre_toile::ui::view` and `ambre_toile::logic::state`; the shared controls in `ambre_chart_panel`.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| Insert a chart, in the Insert menu, the Insert sheet of a phone and the palette | a chart of two series over three labels, in the middle of the view (`TOILE-UI-613`) |
| the pointer over a mark | a bubble with the series, the label and the value (`TOILE-UI-614`, `CHART-060`) |
| Kind, in the panel | the kind, and Apart, Stacked or 100% where the kind stacks (`TOILE-UI-615`) |
| a text in a cell of the table | the value, once the user leaves the cell; Enter goes down, Escape drops the text (`TOILE-UI-610`) |
| Ctrl+V in a cell | the copied cells, from there (`TOILE-UI-611`) |
| Show more lines | the next lines of a long table (`TOILE-UI-612`) |
| Add a row, Add a series, the cross of a line, Switch rows and columns | the lines of the table (`TOILE-UI-616`) |
| the lines of the series, Look, Axes, Description | the controls of a sheet (`TOILE-UI-615`, `CHART-062`) |
| Copy as a picture, Save as a picture, in the panel, the menu of the chart and the palette | the chart alone as a PNG, for a reader too (`CHART-048`, `CHART-049`) |

The panel quotes under the table a text the chart leaves out (`CHART-014`). A locked chart shows no
setting, and its pictures stay in its menu. A chart moves, turns and locks as each element does.
It leaves in a PowerPoint file as a chart (`TOILE-IO-227`), and in an SVG as shapes (`TOILE-IO-226`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A new chart holds sample values | an empty table | every kind would then show the same empty box, and the user could not choose one |
| The values live in the panel | a sheet that opens over the board | a second window for a few figures, and a phone has no room for it |
| A cell writes when the user leaves it | a write per letter | each letter would redraw the chart and be one step of the undo |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A chart holds a copy of the cells pasted in it** (`TOILE-UI-611`). A chart tied to a sheet is
  section 6 of `1-Foundations/ambre-spec-charts.md`.
* **A date typed among labels that are texts** stays a text, so the axis stays one of labels.
