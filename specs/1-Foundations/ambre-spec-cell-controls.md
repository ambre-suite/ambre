# AMBRE -- FEATURE: THE SHARED CELL CONTROLS

**Type:** Horizontal (framework)
**Applications:** Prose, Trame

> One set of controls formats a cell of Trame and of a Prose table. It holds the fill, the borders,
> the alignment, the merge, the rows and the columns. Each application keeps its own cells. The controls
> read and write a neutral look, and each application maps it to its own store.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `CHROME`, shared with the
other documents of the DOM side.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-651` | `INV` | In Prose and Trame, the fill, the borders, the two alignments and the merge of a cell MUST be drawn by one component of the chrome toolkit. | this spec section 2; `2-Trame/features/ambre-spec-trame-cell-styles.md section 4` | `ambre_prose::chrome_table::the_table_sections_draw_the_shared_cell_parts`; `ambre_trame::chrome_ui::the_cell_sections_draw_the_shared_cell_parts` | none | verified |
| `CHROME-635` | `INV` | The shared cell component MUST NOT name Prose, Trame or a container of either. | this spec section 2 | `ambre_chrome::cell::model::tests::the_shared_cell_component_names_no_application` -- a source check of the five files of the component | none | verified |
| `CHROME-636` | `INV` | The neutral cell look MUST NOT be stored in a document: Prose and Trame share no table object. | this spec section 2; `ambre-spec-architecture.md section 4` | `ambre_chrome::cell::model::tests::the_neutral_cell_look_has_no_stored_form` -- the toolkit links no CRDT and no encoder, and the component derives no stored form | none | verified |
| `CHROME-637` | `INV` | A border preset MUST resolve to the edges of each cell through one function that both applications call. | this spec section 2, the presets | `ambre_trame::logic::tests::group13::the_style_write_resolves_presets_through_the_shared_resolver`; `ambre_prose::logic::table_borders::tests::the_border_write_resolves_through_the_shared_resolver` -- source checks | none | verified |
| `CHROME-638` | `INV` | The move of the controls to the toolkit MUST NOT change a byte that Trame stores for a cell. | this spec section 2, the mapping | `ambre_trame::message::style::tests::the_shared_cell_values_keep_the_stored_bytes_of_a_style` -- the bytes recorded before the move; `ambre_core::cell::tests::each_stored_cell_value_keeps_its_byte` | none | verified |
| `CHROME-639` | `OBS` | In Prose and Trame, the shared rows of the cell section MUST read the fill, the borders, the alignment, the vertical alignment and the merge, in that order. | this spec section 3; `CHROME-321`; `CHROME-324` | `ambre_prose::chrome_table::the_table_sections_draw_the_shared_cell_parts`; `ambre_trame::chrome_ui::the_cell_sections_draw_the_shared_cell_parts` | none | verified |
| `CHROME-640` | `OBS` | In Prose and Trame, a row that one application alone declares MUST NOT sit between two shared rows of the cell section. | this spec section 3 | `ambre_prose::chrome_table::the_table_sections_draw_the_shared_cell_parts`; `ambre_trame::chrome_ui::the_cell_sections_draw_the_shared_cell_parts` -- the fields that hold a shared part run unbroken | none | verified |
| `CHROME-641` | `OBS` | In Prose and Trame, each shared control MUST take the form Trame shows: the fill as the colour dropdown of the text colour, the grid of eight borders with its colour dropdown and line list, alignment icons, and the merge split button. | this spec section 3; `CHROME-323`; `CHROME-416`; `CHROME-417`; `CHROME-419` | `ambre_prose::chrome_table::the_table_sections_draw_the_shared_cell_parts`; `ambre_trame::chrome_ui::the_cell_sections_draw_the_shared_cell_parts` | none | verified |
| `CHROME-642` | `OBS` | A control of the shared section MUST show only in the panel of an application that declares it. | this spec section 2, the mapping | `ambre_prose::chrome_table::the_table_sections_draw_the_shared_cell_parts`; `ambre_trame::chrome_ui::the_cell_sections_draw_the_shared_cell_parts` -- Justify and the padding in Prose alone, the wrap in Trame alone | none | verified |
| `CHROME-643` | `OBS` | In Prose and Trame, the rows and columns section MUST show the Row group, Above, Below and a trash, then the Column group, Left, Right and a trash. | this spec section 3; `CHROME-421` | `ambre_prose::chrome_table::the_table_sections_draw_the_shared_cell_parts`; `ambre_trame::chrome_ui::the_cell_sections_draw_the_shared_cell_parts` | none | verified |
| `CHROME-650` | `OBS` | In Prose and Trame, the rows and columns section MUST end on the Size group: a column width field, then a row height field. | this spec section 3; `2-Trame/features/ambre-spec-trame-resize.md section 3`; `4-Prose/features/ambre-spec-prose-table-configuration.md section 3` | `ambre_trame::chrome_ui::the_size_group_ends_the_rows_and_columns_and_refuses_a_size_out_of_range`; `ambre_trame::ui::panel::tests::the_size_group_reads_one_size_or_mixed`; `ambre_prose::chrome_table::a_selection_of_cells_opens_cell_and_rows_and_columns` | none | verified |

### 1.2 Apply a border preset

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-644` | `POST` | In Prose and Trame, a preset MUST reach the edges that the preset table names, on a rectangle of any size. | this spec section 2, the presets; `TRAME-099` | `ambre_bus::app::grid::tests::each_preset_reaches_the_edges_its_table_names` -- the corner, a side and the centre of a 3 x 3 selection | none | verified |
| `CHROME-645` | `POST` | In Prose and Trame, a preset over a merged region MUST resolve the perimeter on the whole region. | this spec section 2, the presets | `ambre_bus::app::grid::tests::a_merged_region_resolves_its_perimeter_on_its_whole_span` | none | verified |
| `CHROME-646` | `POST` | In Prose and Trame, a preset MUST carry the colour and the line that the two lists of the borders row show. | this spec section 3; `CHROME-417` | `ambre_chrome::cell_ui::a_preset_hands_one_borders_edit_with_the_pen_the_row_shows`; `ambre_prose::chrome_table::each_shared_cell_pick_reaches_the_page_as_one_table_edit` | none | verified |
| `CHROME-647` | `FRAME` | A preset MUST NOT change an edge it does not name, the fill, the alignment or the text of a cell. | this spec section 2, the presets | `ambre_trame::logic::tests::group13::a_border_preset_keeps_the_rest_of_the_cell`; `ambre_prose::logic::table_borders::tests::a_preset_keeps_the_rest_of_the_cell` | none | verified |

### 1.3 Pick a value in the shared section

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-648` | `POST` | In Prose and Trame, a pick MUST reach the application as one neutral edit, which the application turns into one command of its own. | this spec section 2, the mapping | `ambre_chrome::cell_ui::each_pick_hands_one_edit_of_the_property_its_control_names`; `ambre_chrome::cell_ui::a_preset_hands_one_borders_edit_with_the_pen_the_row_shows`; `ambre_trame::chrome_ui::each_neutral_cell_edit_becomes_one_action_of_the_sheet`; `ambre_trame::chrome_ui::a_merge_option_of_the_panel_runs_the_one_command_of_its_gesture`; `ambre_prose::chrome_table::each_shared_cell_pick_reaches_the_page_as_one_table_edit` | none | verified |
| `CHROME-649` | `FRAME` | A pick MUST NOT write a property other than the one its control names. | this spec section 2, the mapping; `CHROME-211` | `ambre_chrome::cell_ui::each_pick_hands_one_edit_of_the_property_its_control_names`; `ambre_chrome::cell_ui::a_preset_hands_one_borders_edit_with_the_pen_the_row_shows`; `ambre_trame::chrome_ui::each_neutral_cell_edit_becomes_one_action_of_the_sheet`; `ambre_prose::chrome_table::each_shared_cell_pick_reaches_the_page_as_one_table_edit` -- each patch sets its one field | none | verified |

* **Budget.** none of its own: the component moves code out of Trame, so the main wasm row of
  `ambre-spec-budgets.md section 5` holds it. One concrete component compiles once for both.
* **Boundary.** none: the neutral look is view state on the UI thread. What each application writes is
  sealed by `ZK-001` like any other change.
* **Verification.** 17 `verified`: the values, the resolver, the Size group, the shared parts, the
  neutral edit and the order of the rows.

---

## 2. MODEL

**CRDT containers.** none. The neutral look lives on the UI thread. Trame writes its cell style
register (`2-Trame/features/ambre-spec-trame-cell-styles.md section 3`). Prose writes the attributes
of its table blocks (`4-Prose/features/ambre-spec-prose-table-configuration.md section 3`).

**Where each part lives.**

| Part | Crate | Why there |
|---|---|---|
| the values both Logic threads read: the preset, the line, the pen, the two alignments and the edge set | `ambre-core`, a module `cell` | a Logic thread links no chrome. `FontSize` sets the same pattern |
| the preset resolver | `ambre-bus`, the module `app::grid` | it reads the `CellRect` that Trame and Prose already share there |
| the look a selection reads, the edit a control writes, and the controls | `ambre-chrome`, a module `cell` | the toolkit both panels mount. `FontPicker` and `FontSizeSelect` set the same pattern |
| the mapping from the look to a store, and from an edit to a command | each application, in its `chrome` module | only the application knows its containers (`CHROME-635`) |

**The shapes.** The values both threads read, in `ambre-core`:

```rust
pub enum BorderPreset {
    None, Outline, All, Inner, InnerHorizontal, InnerVertical, Top, Bottom, Left, Right,
}
pub enum BorderLine { Solid, Dashed, Dotted, Medium, Thick, Double }
pub struct BorderPen { pub line: BorderLine, pub colour: Option<Rgb> }
pub enum CellHAlign { Auto, Left, Centre, Right, Justify }
pub enum CellVAlign { Top, Middle, Bottom }
pub enum CellEdges {} // a `Flags` marker: TOP, RIGHT, BOTTOM, LEFT
```

The two alignments carry no default: a Trame cell starts at Auto and Bottom, and a Prose cell at
Left and Top. The resolver, in `ambre-bus`:

```rust
/// The edges of `cell` a preset over `selection` reaches. `cell` is the whole span of a region.
pub fn preset_edges(preset: BorderPreset, selection: CellRect, cell: CellRect) -> Flags<CellEdges>;
```

The look and the edit, in `ambre-chrome`:

```rust
pub enum CellControl { Fill, Borders, HAlign, VAlign, Merge, Padding, Wrap }
pub struct CellLook {
    pub fill: Reading<Option<Rgb>>,
    pub h_align: Reading<CellHAlign>,
    pub v_align: Reading<CellVAlign>,
    pub padding: Reading<PrintLength<Pt>>,
    pub merge: Availability,
}
pub enum MergeGesture { Merge, Across, Down, Unmerge }
pub enum CellEdit {
    Fill(Option<Rgb>),
    Borders { preset: BorderPreset, pen: BorderPen },
    HAlign(CellHAlign),
    VAlign(CellVAlign),
    Padding(PrintLength<Pt>),
    Merge(MergeGesture),
}
```

An application hands the component the controls it declares, its look as a signal, and a sink of
`CellEdit`. The component draws no control the application leaves out (`CHROME-642`). It holds no
state of its own: the borders pen is the one value it keeps, as Trame's popover keeps it today.

**The mapping.** What each control reaches in each application.

| Control | Trame | Prose |
|---|---|---|
| Fill | `bg` of the cell style | `bg` of the cell |
| Borders | the four edges of the cell style, a line and a colour each | the four edges of the cell, a width, a line and a colour each |
| Alignment | `h_align`: Auto, Left, Centre, Right | the alignment of each paragraph in the cell: Left, Centre, Right, Justify |
| Vertical | `v_align` | `va` |
| Merge | the merges of the sheet (`TRAME-019`) | the merge map of the table (`PROSE-009`) |
| Padding | not declared | `pad` |
| Wrap | the wrap of the cell | not declared: text in a Prose cell always wraps |
| Rows and columns | the line inserts and deletes of the sheet | the row and column commands of the table |
| Size | the size register of the sheet (`TRAME-UI-038`) | the column widths and the row heights of the table |

Trame keeps its stored encoding. Its message types become the `ambre-core` values, variant for
variant, so no stored byte moves (`CHROME-638`).

**What each model cannot carry.** A control a model cannot store is not declared.

| Trame alone | Prose alone | Neither |
|---|---|---|
| a number format, a formula, a wrap, an overflow or a clip, the Auto alignment by value type, a colour from a rule | a cell padding, Justify, a table width and its place on the page, header rows repeated on each page | a table style gallery, banded rows, text wrapped around the table |

**The presets.** The edges each preset reaches are the table of
`2-Trame/features/ambre-spec-trame-cell-styles.md section 3`. The resolver states it once for both
applications (`CHROME-637`). A region resolves its perimeter on its whole span (`CHROME-645`).

**Code:** the values in `crates/ambre-core/src/cell.rs`, the resolver in
`crates/ambre-bus/src/app/grid.rs`, and the controls in `crates/ambre-chrome/src/cell/`. Trame
mounts them from `crates/ambre-trame/src/chrome/panel.rs`, and Prose from
`crates/ambre-prose/src/chrome/panel_table.rs`. Each part marks its root with the name of the part,
which the tests of both applications read.

---

## 3. SURFACE

The cell section of each application, row by row. A blank cell is a row the application does not
declare.

| Row | Trame | Prose |
|---|---|---|
| Font | the family and the size, one field (`CHROME-493`) | -- (the Text section) |
| Style | bold, italic, underline, strike, colour | -- (the Text section) |
| Fill | shared | shared |
| Borders | shared | shared |
| Alignment | shared: three icons | shared: four icons, Justify last |
| Vertical | shared, then the wrap list | shared |
| Merge | shared | shared |
| Padding | -- | a length field, in the unit of the document |

Trame keeps its own rows at the head of the section, and Prose at its tail (`CHROME-640`). The rows
and columns section is shared whole (`CHROME-643`). Its Size group types a column width and a row
height (`CHROME-650`). Trame reads them in CSS pixels before the zoom, as it stores them. Prose reads
them in the measure of the document locale. Distribute columns follows the group in Prose alone.

---

## 4. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| One component, two stores | one table object in the CRDT for both applications | the two grids differ in identity. Trame keys a cell on stable row and column ids in registers per sheet; Prose keys it on a block of a movable tree, with text inside. One object would rewrite both schemas and converge nothing better. The `One resize command` Story (`ambre-roadmap.md` V1) already refuses a shared table object |
| One component, two stores | a second set of controls in Prose | two looks of one gesture drift, as the Prose and Trame bars did before `CHROME-246`. The owner asked for one set |
| A closed set of controls and a concrete look | a generic control over a trait each store implements | a generic control compiles once per store, and the main wasm sits near its ceiling (`ambre-spec-shell.md section 2`, what a primitive costs) |
| The values in `ambre-core` | the whole model in `ambre-chrome` | the preset and the line reach each Logic thread, which resolves a preset per cell. A Logic thread links no chrome |
| Prose keeps a table of its own | a Trame sheet embedded as a Prose table | a cell of Prose holds paragraphs, breaks across pages and leaves for Word as `w:tbl`. A sheet does none of the three |

---

## 5. NOT BUILT, AND NOT YET RULED

* **The pen is kept per panel.** The colour and the line of the borders row reset when the panel
  mounts again. No row says whether the pen is a setting of the user.

---

## 6. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| Where a command of a cell lives, and the form of each control | `ambre-spec-shell.md` |
| What a Trame cell stores, and how two restyles converge | `2-Trame/features/ambre-spec-trame-cell-styles.md` |
| What a Prose cell stores, and every gesture on a Prose table | `4-Prose/features/ambre-spec-prose-table-configuration.md` |
| The table model of Prose: regions, widths, inserts and deletes | `4-Prose/features/ambre-spec-prose-tables.md` |
| The primitives the component draws with | `ambre-spec-chrome.md` |
