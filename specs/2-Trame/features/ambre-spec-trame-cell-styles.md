# AMBRE -- FEATURE: CELL STYLES AND THE FORMATTING TOOLBAR

**Type:** Vertical (feature)

> A user selects a range and presses Bold. Every cell in the range takes the run, as one undo step,
> and the toolbar reports what the active cell now carries.

A cell's whole appearance is one value: bold, italic, underline, colours, font, alignment, wrap,
number format and four border edges. One value is the point -- two concurrent restyles then resolve
to one writer's cell, never to a blend neither user asked for.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-092` | `INV` | A style MUST stay on the cell it was applied to, never following the cursor. | this spec section 3 | `ambre_trame::logic::tests::group1::bold_stays_on_the_cell_not_the_selection` | none | verified |
| `TRAME-186` | `INV` | A cell the context panel calls a number MUST be a cell the grid aligns as one. | this spec section 6 | `ambre_trame::logic::tests::group1::a_formatted_number_aligns_as_a_number_everywhere` | none | verified |
| `TRAME-239` | `INV` | A top-N percentage MUST lie between 0 and 100 inclusive. | this spec section 3 | `ambre_trame::message::features::tests::a_percentage_runs_from_zero_to_a_hundred` -- both bounds pass, while NaN, both infinities and a value past either bound are refused | none | verified |
| `TRAME-240` | `INV` | A top-N percentage MUST keep the value it was given, with no rounding. | this spec section 3 | `ambre_trame::message::features::tests::a_percentage_runs_from_zero_to_a_hundred` -- `12.5` and `33.333_33` read back bit for bit | none | verified |
| `TRAME-259` | `INV` | A cell font size MUST read as at most 409 points, the spreadsheet cap: a stored or received size past it reads as 409. | this spec section 3; `CANVAS-088` | `ambre_trame::message::style::tests::a_cell_size_past_the_cap_reads_as_the_cap` -- a stored 4000 decodes as 409, and a size in range keeps its bytes | none | verified |
| `TRAME-317` | `IO` | A stored overflow or wrap MUST be the byte a two-way word break stores, so a style register that holds a word break reads as the matching wrapping. | this spec section 3; `TRAME-016`, `SCHEMA-009` | `ambre_core::font::tests::a_word_break_record_reads_as_its_wrapping` -- each word break and its wrapping encode to one byte string, and that string decodes as the wrapping; `ambre_trame::logic::document::schema_shape::the_shape_a_build_writes_is_the_shape_frozen_for_its_version` -- the canonical style register, set to wrap, keeps the layout frozen for the version | none | verified |
| `TRAME-326` | `INV` | A cell with no stored vertical alignment MUST sit at the bottom, a workbook of version 8 or below excepted (`TRAME-328`), and the context panel MUST show Bottom for it. A stored alignment MUST keep its value. | this spec section 3 | `ambre_trame::message::style::tests::a_cell_with_no_stored_alignment_sits_at_the_bottom` -- the default reads Bottom, and a stored Middle keeps its byte; `ambre_trame::tests::chrome_ui::a_cell_with_no_stored_alignment_shows_bottom_in_the_panel` -- wasm tier | none | verified |
| `TRAME-327` | `INV` | A cell with no stored font size MUST draw at 11 points, and the context panel MUST read `11` for it. A stored size MUST keep its value. | this spec section 3, the default font size; `TRAME-UI-177` | `ambre_trame::render::tests::a_cell_with_no_size_draws_at_eleven_points` -- the body default and its layout; `ambre_trame::tests::chrome_ui::a_cell_with_no_stored_alignment_shows_bottom_in_the_panel` -- wasm tier, the size field reads `11` | none | verified |
| `TRAME-095` | `IO` | A style MUST survive a reload. | this spec section 3 | `ambre_trame::logic::tests::group1::formatting_survives_snapshot_roundtrip`; `::set_cell_style_round_trips_and_formats_numbers` | none | verified |
| `TRAME-187` | `IO` | A stored style a reload cannot read MUST NOT come back as the default style with no notice. | this spec section 6 | `ambre_trame::logic::document::schema::tests::a_register_that_cannot_be_decoded_reaches_the_user` | none | verified |
| `TRAME-097` | `OBS` | The context panel MUST report the style of the active cell. | this spec section 4 | `ambre_trame::logic::tests::group1::bold_stays_on_the_cell_not_the_selection`; `ambre_trame::tests::chrome_ui::style_applied_mirrors_into_style_state` -- the chrome half, the style state the panel's controls read; `ambre_trame::tests::chrome_ui::the_panel_announces_the_registry_labels` -- the panel lays out those controls | none | verified |
| `TRAME-188` | `OBS` | When the cursor sits inside a merged block, the context panel MUST report the style the user sees, which is the block's. | this spec section 6 | `ambre_trame::logic::tests::group1::toolbar_reports_the_block_style_inside_a_merge` | none | verified |
| `TRAME-100` | `OBS` | A border a user asked for MUST NOT be overpainted by a grid line. | this spec section 4 | `ambre_trame::ui::renderer::tests::a_border_is_drawn_after_the_grid_and_the_merges` -- the first border stroke follows the last grid line and the merge repaint | none | verified |
| `TRAME-101` | `OBS` | A border the user did not colour MUST follow the active theme. | this spec section 6 | `ambre_trame::ui::renderer::tests::uncoloured_border_follows_the_theme` | none | verified |

### 1.2 Format the selected cells

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-189` | `PRE` | A formatting gesture MUST carry at least one attribute the user changed. | this spec section 6 | `ambre_trame::logic::tests::group13::an_empty_style_patch_writes_nothing` -- no operation, no delta, and the undo after it takes back the edit before it | none | verified |
| `TRAME-UI-302` | `POST` | Each style control of the context panel MUST write its own attribute on every selected cell, and no other attribute. | this spec section 4 | `ambre_app::shell::trame_entries::each_style_control_writes_its_own_attribute` -- the four toggles, the two alignments, the wrap, the font, the size and the two colours | none | verified |
| `TRAME-316` | `POST` | A selection set to clip MUST store the clip on its cells, report it to the context panel, hand it to the grid and keep it across a reload. | this spec section 3; `TRAME-UI-211` | `ambre_trame::logic::tests::group13::a_cell_set_to_clip_keeps_its_clip` | none | verified |
| `TRAME-093` | `POST` | Styling a selection MUST be one undo item, never one per cell. | this spec section 3 | `ambre_trame::logic::tests::group1::selection_style_is_a_single_undo` | none | verified |
| `TRAME-094` | `POST` | Styling a selection MUST reach a peer as one delta that carries every cell. | this spec section 3 | `ambre_trame::logic::tests::group7::batched_formatting_broadcasts_complete_delta` | none | verified |
| `TRAME-096` | `POST` | A cell returned to the default style MUST leave no style entry behind. | this spec section 6 | `ambre_trame::logic::tests::group13::a_cell_back_to_the_default_style_leaves_no_entry` | none | verified |
| `TRAME-190` | `POST` | A border a user drew MUST reach the document and come back out to the grid. | this spec section 4 | `ambre_trame::logic::convergence_tests::concurrent_whole_cell_style_edits_do_not_blend_across_containers`; `::subset_style_edit_does_not_tear_a_whole_cell_rewrite` -- both carry a border preset through the gesture and compare the four resulting edges after a document exchange and a viewport read; `ambre_app::shell::trame_entries::each_border_preset_draws_the_edges_it_names` | none | verified |
| `TRAME-099` | `POST` | A border preset MUST reach only the edges that preset names. | this spec section 4 | `ambre_trame::logic::tests::group13::a_border_preset_reaches_only_its_edges` -- the ten presets over a 3x3 selection, edge by edge; `ambre_app::shell::trame_entries::each_border_preset_draws_the_edges_it_names` | none | verified |
| `TRAME-098` | `FRAME` | A cell a merge covers MUST NOT take a style of its own. | this spec section 3 | `ambre_trame::logic::tests::group13::a_covered_cell_takes_no_style` | none | verified |
| `TRAME-191` | `FRAME` | Styling a selection MUST NOT change the value of any cell in it. | this spec section 2 | `ambre_trame::logic::tests::group13::styling_keeps_every_value` | none | verified |
| `TRAME-440` | `POST` | A press on bold, italic or the grouping MUST turn what the active cell holds when the press runs, whatever style the page last showed. | this spec section 3 | `ambre_trame::logic::tests::group1::a_toggle_pressed_right_after_a_move_reads_the_new_cell` -- each toggle, by its command, after a move whose answer nobody read | none | verified |
| `TRAME-UI-290` | `POST` | With the focus in the grid, a chord of the command table MUST do what its entry does: `Ctrl+B` flips bold and `Ctrl+I` flips italic. | this spec section 4; `UI-THREAD-037` | `ambre_trame::chrome_ui::each_chord_of_the_keymap_does_what_its_entry_does` -- wasm tier, each chord the keymap binds; `ambre_belt::trame_grid::tests::the_bold_and_italic_chords_style_the_cell_and_take_it_back` -- the real keys, on then off, the selection lost in between | none | verified |
| `TRAME-192` | `FRAME` | Styling a selection MUST NOT move the cursor or change what is selected. | this spec section 4 | `ambre_trame::logic::tests::group13::styling_keeps_the_selection` | none | verified |
| `TRAME-UI-294` | `FRAME` | With the focus in a text field of the chrome, `Ctrl+B` and `Ctrl+I` MUST NOT style a cell. | this spec section 4 | `ambre_trame::chrome_ui::each_chord_of_the_keymap_does_what_its_entry_does` -- wasm tier, the two chords in a text field | none | verified |
| `TRAME-260` | `FAIL` | Given a size outside 1 to 409 points, a formatting gesture MUST be refused whole, MUST write nothing, and MUST tell the user. | this spec section 3; `TRAME-259` | `ambre_trame::logic::tests::group1::a_cell_size_outside_the_range_is_refused_at_the_command` -- 410, 4000 and half a point write nothing and raise one notice, and 409 is written | none | verified |
| `TRAME-193` | `FAIL` | Given a cell the document cannot hold, a formatting gesture MUST tell the user, and MUST NOT draw a style it did not store. | this spec section 6 | `ambre_trame::logic::tests::group1::style_beyond_the_cap_is_refused_and_not_drawn` | none | verified |

### 1.3 Recolour a cell from a rule

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-017` | `POST` | Conditional formatting MUST apply every matching rule in ascending priority order, a higher rule winning a conflicting format, until a rule marked to stop matches. | this spec section 3; `research/ambre-trame-open-choices-study.md` section 2 | not built | unbuilt -- lands with the `Trame takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TRAME-FEAT-018` | `POST` | A conditional format MUST produce a display-time override of the cell's style. | this spec section 3 | `ambre_trame::logic::tests::group18::a_matching_rule_overrides_the_drawn_style_and_stores_none`; `::each_rule_kind_matches_what_it_names`; `::the_first_rule_in_priority_draws_the_cell` -- the fill and the weight a viewport read draws, per kind, and through an update, a removal and an undo | none | verified |
| `TRAME-FEAT-019` | `POST` | A `Formula` conditional rule MUST resolve its relative references from the cell being evaluated, not from the rule's anchor. | this spec section 3 | `ambre_trame::logic::tests::group18::a_formula_rule_reads_from_the_cell_tested` -- three rows, then again after a row inserted above them | none | verified |
| `TRAME-408` | `POST` | A delete of the first line of a conditional format MUST leave its formula reading, from each cell left, the cells it read from there. | this spec section 3; `TRAME-407`; `TRAME-FEAT-019` | `ambre_trame::logic::following::tests::a_format_formula_survives_the_delete_of_its_first_row` -- a relative reference beside an anchored range, which loses one end, then the other; `::a_rule_keeps_its_rectangle_through_a_sort` -- the formula reads the same positions | none | verified |
| `TRAME-357` | `POST` | A value write MUST repaint every cell coloured by a rule that reads the cell written. | this spec section 3; `TRAME-FEAT-019` | `ambre_trame::logic::tests::group18::a_formula_rule_reads_from_the_cell_tested` -- the write to column A repaints the cell of column B its rule colours; `ambre_trame::logic::cond_spread::tests::a_write_repaints_the_range_it_moves` | none | verified |
| `TRAME-358` | `FAIL` | Given a formula that names a sheet no tab carries, adding a conditional format MUST be refused with `RuleNotSupported`. | this spec section 3 | `ambre_trame::logic::tests::group18::a_rule_over_an_unknown_sheet_is_refused` -- no delta, and the refusal named | none | verified |
| `TRAME-FEAT-028` | `FRAME` | A conditional format MUST NOT change the cell's stored style. | this spec section 3; section 5 | `ambre_trame::logic::tests::group18::a_matching_rule_overrides_the_drawn_style_and_stores_none` -- the cell draws the rule's fill while the sheet holds no style register | none | verified |
| `TRAME-421` | `POST` | A new conditional format MUST draw after every other one of its sheet. | this spec section 3; `TRAME-FEAT-018` | `ambre_trame::logic::cond_formats::tests::a_new_format_draws_last` -- two older ones removed first | none | verified |
| `TRAME-422` | `FAIL` | A save of a conditional format a peer removed meanwhile MUST write it again, last. | this spec section 3; `CHROME-695` | `ambre_trame::logic::cond_formats::tests::a_save_brings_back_a_format_a_peer_removed` -- and one still there keeps its place | none | verified |
| `TRAME-423` | `POST` | A move of a conditional format MUST put it just before or just after the one named, in one undo item. | this spec section 3; `TRAME-FEAT-018` | `ambre_trame::logic::cond_formats::tests::a_format_moves_beside_another_one`; `::a_move_settles_on_ranks_that_keep_the_order` -- any ranks, the two ends of the scale included | none | verified |
| `TRAME-431` | `POST` | A colour scale MUST fill each number of its range with the colour of its place between the lowest number and the highest one. | this spec section 3; `TRAME-FEAT-018` | `ambre_trame::logic::cond_spread::tests::a_scale_colours_each_number_by_its_place` -- a word and an empty cell take none; `ambre_trame::logic::tests::group18::a_rule_reaches_a_peer` | none | verified |
| `TRAME-437` | `POST` | The middle colour of a scale of three MUST stand on the median of the range. | this spec section 3; `TRAME-431` | `ambre_trame::logic::cond_spread::tests::the_middle_colour_stands_on_the_median`; `::a_selection_agrees_with_a_sort` -- a property over any numbers | none | verified |
| `TRAME-432` | `POST` | A bar rule MUST give each number a bar from zero to its place, between the lowest and the highest of zero and the numbers. | this spec section 3; `TRAME-FEAT-018` | `ambre_trame::logic::cond_spread::tests::a_bar_starts_at_zero`; `::the_largest_numbers_have_a_place` | none | verified |
| `TRAME-433` | `POST` | A ranking MUST mark as many numbers as it names, and every number equal to the last one marked. | this spec section 3; `TRAME-FEAT-018` | `ambre_trame::logic::cond_spread::tests::a_ranking_marks_its_numbers_and_their_ties` -- in cells and in percent; `::a_selection_agrees_with_a_sort` | none | verified |
| `TRAME-434` | `POST` | After any change of a value or of a line, a rule MUST draw what a new pass over its range finds. | this spec section 3; `TRAME-431` | `ambre_trame::logic::cond_spread::tests::the_kept_result_follows_every_change` -- a formula, a deleted row, an undo, a redo and a sort. Each read of a test build checks it again | none | verified |

### 1.4 Write a rule from the panel

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-236` | `OBS` | Each condition the panel offers MUST build the rule it names from as many values as it reads, and refuse a missing value. | this spec section 3 | `ambre_trame::ui::data_tools::tests::each_condition_builds_the_rule_it_shows` | none | verified |
| `TRAME-UI-237` | `OBS` | The panel MUST offer Excel's five style presets with Excel's colours, then Custom, and show a stored style as the preset it matches. A preset label MUST name its colours and no shade: "Red fill, red text", "Yellow fill, yellow text", "Green fill, green text", "Red text", "Bold". | this spec section 3 | `ambre_trame::ui::data_tools::tests::a_preset_is_found_again_from_its_style` | none | verified |
| `TRAME-UI-242` | `OBS` | The style list MUST end with Custom, which shows a fill, a text colour and a bold control and writes the style they hold. | this spec section 3; `TRAME-UI-237` | `ambre_trame::ui::data_tools::tests::custom_writes_the_style_its_controls_hold` | none | verified |
| `TRAME-UI-240` | `OBS` | Each conditional format MUST show on one line its condition, its values and its range, after a swatch of its fill, of its scale or of its bar. | this spec section 3 | `ambre_trame::ui::data_forms::tests::a_format_reads_on_one_line` | none | verified |
| `TRAME-UI-316` | `OBS` | A press on a conditional format MUST open it in its place, in the form that adds one. | this spec section 3; `TRAME-UI-240` | `ambre_trame::ui::cond_format_form_state::tests::a_press_opens_a_format_in_its_place`; `::a_new_format_starts_from_the_selection`; `::a_peer_takes_nothing_the_user_typed` | none | verified |
| `TRAME-UI-318` | `OBS` | Two arrows MUST move a conditional format past its neighbour of the list. | this spec section 3; `TRAME-423` | `ambre_trame::ui::cond_format_form_state::tests::an_arrow_moves_a_format_past_its_neighbour` -- an end of the list goes no further | none | verified |
| `TRAME-UI-345` | `OBS` | The form MUST show one colour per end or middle of a scale, or the one of a bar, in the place of a style. | this spec section 3; `TRAME-UI-236` | `ambre_trame::ui::cond_format_form_state::tests::a_scale_and_a_bar_take_their_colours`; `ambre_trame::ui::data_tools::tests::each_condition_builds_the_rule_it_shows`; `ambre_app::shell::trame_entries::each_data_rule_leaves_by_the_button_of_its_section` | none | verified |
| `TRAME-UI-386` | `OBS` | Each form of the panel MUST end on buttons in words: Save, then Cancel where the form can be left. | this spec section 4 | `ambre_app::shell::trame_entries::each_data_rule_leaves_by_the_button_of_its_section` -- the words of the form of a conditional format | none | verified |

### 1.5 Refuse a form that does not read

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-243` | `FAIL` | A Custom style with no fill, no text colour and no bold MUST write no rule. | this spec section 3 | `ambre_trame::ui::data_tools::tests::an_empty_custom_style_writes_no_rule` | none | verified |
| `TRAME-UI-317` | `FAIL` | A save of a form that does not read MUST keep it open and say which part is wrong. | this spec section 3; `TRAME-UI-316` | `ambre_trame::ui::cond_format_form_state::tests::a_form_that_does_not_read_says_why` -- the cells, a value, the style | none | verified |
| `TRAME-UI-346` | `FAIL` | A ranking whose number is not a whole number above zero, or a percentage above zero and at most a hundred, MUST write no rule. | this spec section 3; `TRAME-UI-317` | `ambre_trame::ui::cond_format_form_state::tests::a_ranking_refuses_a_number_it_cannot_mark` | none | verified |

### 1.6 Show a scale and a bar

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-347` | `OBS` | The bar of a cell MUST be drawn over its fill and under its text, two pixels from its edges at zoom 1. | this spec section 3; `TRAME-432` | `ambre_trame::render::tests::a_bar_lies_over_the_fill_and_under_the_text` | none | verified |
| `TRAME-UI-348` | `INV` | A text that names no colour MUST contrast at 4.5 to 1 or more with the fill of its cell, in each theme. | this spec section 3; `TRAME-431` | `ambre_trame::render::tests::a_text_reads_over_the_fill_of_its_cell` -- seven fills, in a cell and in a merged block, and a colour picked stays | none | verified |
| `TRAME-UI-350` | `INV` | A text that names no colour MUST contrast at 4.5 to 1 or more with the bar under it, in each theme. | this spec section 3; `TRAME-UI-347` | `ambre_trame::render::tests::a_text_reads_over_its_bar` -- five colours of a bar, black and white among them; `::a_text_reads_over_a_fill_and_its_bar` | none | verified |

* **Budget.** The pass of a conditional format over its range, in `ambre-spec-budgets.md`. A restyle
  has none: it is one LWW register write. What the styles add to memory sits inside the `LoroDoc` holder of
  `ambre-spec-budgets.md section 6`.
* **Boundary.** none of its own: a style is a document write, and `ZK-001` seals every payload
  before it leaves the client.
* **Verification.** 58 `verified`, 1 `unimplemented`. What holds is the single-register model: where
  a style lives, how it undoes, how it broadcasts, how it reloads and what the toolbar reads. The
  gesture around it is held too. Each preset reaches its own edges over a 3x3 range, a covered cell
  takes no style, and a run keeps every value and the selection. A top-N percentage is held to its
  range, unrounded.
* **Verification of the rules.** A conditional format draws per kind, reads from the cell it tests,
  and stores no style. Its merge of every matching rule waits on `TRAME-FEAT-017`.

---

## 2. WHAT EACH USER SEES

| A does | B does | Converged document | What each user sees | Test |
|---|---|---|---|---|
| bolds `B2` | fills `B2` red | one whole style, elected by LWW | one of the two styles on both screens, never bold *and* red (`TRAME-016`) | `ambre_trame::logic::convergence_tests::concurrent_whole_cell_style_edits_do_not_blend_across_containers` |
| restyles `A1:C3` | restyles `B1:B5` | each cell one writer's | the overlap split cell by cell between them; every single cell internally whole | `ambre_trame::logic::convergence_tests::subset_style_edit_does_not_tear_a_whole_cell_rewrite` |
| bolds `B2` | types `9` into `B2` | both: text and style are separate registers | the new value, in bold | the same property, whose op set carries a cell write and `SetCellStyle` |
| bolds `B2` | deletes row 2 | no cell, and no style | the row gone on both screens, its styles purged (`TRAME-082`) | none -- the purge covers styles, the axis metrics it leaves are section 6 there |

A selection is not the unit of convergence: `SetCellStyle` writes one register per cell. Two
overlapping restyles therefore split the overlap rather than elect one selection. Restyling reconciles it.

---

## 3. MODEL

**Containers.** `cellstyle_{sheet}`, declared in `ambre-spec-trame-schema.md section 3`. The key is
the row and column uid pair, the value is one postcard-encoded record, and that record is the LWW
unit (`TRAME-016`).

**Shapes** (`ambre-bus`, plus the private record in `logic/styles.rs`):

```rust
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CellStyle {
    pub underline: Underline,     // each flag is stored as the byte of a bool
    pub strikethrough: Strikethrough,
    pub h_align: HAlign,          // Auto | Left | Center | Right
    pub v_align: VAlign,          // Top | Middle | Bottom, the default
    pub wrap: Wrapping,           // Overflow | Wrap | Clip, stored as its index
    pub fg: Option<Rgb>,          // None = the theme default
    pub bg: Option<Rgb>,          // None = transparent
    pub font: Option<FontFamily>,
    pub size: Option<FontSize>,   // points, stored as a whole `u16`; None draws 11
    pub format: CellFormat,       // `features/ambre-spec-trame-number-formats.md`
    pub decimals: Option<Bounded<Decimals>>, // 0 to 15 places, one byte
    pub borders: Borders,         // four independent Option<CellBorder> edges
}

#[derive(Serialize, Deserialize, Default)]
pub(super) struct StyleRecord {   // what the register actually holds
    pub(super) bold: Weight,      // bold and italic ride here, not in CellStyle
    pub(super) italic: Slant,
    pub(super) style: CellStyle,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StylePatch {           // one toolbar control, one sparse edit
    pub bold: Option<Weight>,
    pub italic: Option<Slant>,
    pub underline: Option<Underline>,
    pub strikethrough: Option<Strikethrough>,
    pub h_align: Option<HAlign>,
    pub v_align: Option<VAlign>,
    pub wrap: Option<Wrapping>,
    pub fg: Option<Option<Rgb>>,       // None leaves, Some(None) clears, Some(Some) sets
    pub bg: Option<Option<Rgb>>,
    pub font: Option<Option<FontFamily>>,
    pub size: Option<Option<FontSize>>,
    pub format: Option<CellFormat>,
    pub decimals: Option<Option<Bounded<Decimals>>>,
    pub decimals_step: Option<DecimalsStep>, // added to each cell's own count (`TRAME-105`)
    pub border: Option<BorderEdit>,    // a preset and a pen, resolved per cell
}
```

**The default font size.** A cell with no stored size draws at 11 points, the default of Excel.
Excel is the format Trame imports and exports most, so a cell keeps its size across a round trip.
Google Sheets and LibreOffice Calc start at 10 points. The owner ruled 11 points on 2026-12-10.

**Commands and events** (`ambre-bus`):

| Shape | Direction | Carries |
|---|---|---|
| `TrameCommand::SetCellStyle { patch }` | UI to Logic | a sparse `StylePatch`. Every `None` field leaves the cell's value alone |
| `TrameCommand::ToggleCellStyle { toggle }` | UI to Logic | bold, italic or the grouping, and no value: the Logic thread turns what the active cell holds (`TRAME-440`) |
| `TrameEvent::StyleApplied { style, bold, italic, merged, numeric }` | Logic to UI | the active cell's resolved state, for the toolbar controls |
| `TrameEvent::DataReset` | Logic to UI | emitted beside it, so the viewport re-reads the restyled cells |

A colour, a font, a size and a decimal count each carry three intents: `None` leaves the field,
`Some(None)` clears it, `Some(Some(v))` sets it. No other field needs three states.

**A restyle, in steps:**

1. Every targeted cell is materialized first, so the scaffolding commits land before the run.
2. One undo group opens over the whole selection.
3. Each cell not covered by a merge takes the patch; a border edit resolves to that cell's edges.
4. A cell whose style is now the default is dropped from the map instead of stored (`TRAME-096`).
5. One commit closes the run, so it is one undo item and one broadcast delta.

**Code.** `logic/styles.rs` -- `set_cell_style`, `write_cell_style`, `reseed_styles`,
`style_state_event`; `logic/packing.rs` -- `apply_patch_to_style`; `chrome/bars.rs` -- the toolbar;
`render/content.rs` -- the border pass.

**Conditional formatting.** Its container is `cond_formats_{sheet}`, declared in
`ambre-spec-trame-schema.md section 3`: a map of registers keyed by each rule's minted id. A register
holds the range of the rule, its priority, its kind and the style it applies.
A rule therefore converges as one LWW unit. A formula operand is stored in the form a cell keeps, written
for the top-left cell, so its references follow their lines. A delete that takes that cell moves the
formula to the next cell left, as a fill would (`TRAME-408`).

```rust
pub enum CondFormatKind {
    GreaterThan(String), LessThan(String), Between { low: String, high: String },
    Equal(String),
    Contains(String), StartsWith(String),
    Formula(CellText<SourceForm>),            // relative to the cell tested (`TRAME-FEAT-019`)
    IsEmpty, IsNotEmpty, IsError,
    ColorScale2 { min_color: Rgb, max_color: Rgb },
    ColorScale3 { min_color: Rgb, mid_color: Rgb, max_color: Rgb },
    DataBar { color: Rgb },
    TopN(Count<Ranks>), BottomN(Count<Ranks>),
    TopNPercent(Bounded<Percent>), BottomNPercent(Bounded<Percent>), // 0 to 100 (`TRAME-239`, `TRAME-240`)
}
```

| Kind | What it reads | What a mismatch means |
|---|---|---|
| the four comparisons | the cell's value, and an operand that may itself be a reference | a non-match, never an error |
| `Contains`, `StartsWith` | the displayed text | a non-match |
| `Formula` | the rule compiled in the tested cell's own context; truthy is `true` or non-zero | a non-match |
| `IsEmpty`, `IsNotEmpty`, `IsError` | the cached value directly | -- |
| the scales, the bar, the rankings | the numbers of the whole range | a cell that holds no number takes nothing |

The result is an override merged over the stored style, field by field. The first matching rule in
ascending priority wins, the id breaking a tie the same way on every peer (`TRAME-FEAT-018`). The
merge of every matching rule is `TRAME-FEAT-017`, unbuilt. A formula operand moves by the offset of
the tested cell from the top-left cell before it runs (`TRAME-FEAT-019`). It runs as a cell no other
cell reads: no bytecode kept, no dependency noted, no value cached.

**The rules over a range.** One pass reads the numbers of the range, up to the last line of the sheet.
It keeps the two ends of a scale (`TRAME-431`) or of a bar, and the median of a scale of three
(`TRAME-437`). For a ranking it keeps the last number marked (`TRAME-433`). A ranking in percent rounds
its count down, and marks one number at least. A bar starts at zero, so one below zero goes the other
way (`TRAME-432`).

The state keeps the result until a value or a line moves, so a scroll reads no range again
(`TRAME-434`).

**A text over a fill.** The theme gives its colour to a text that names none, and the dark theme draws
that text light. A pale fill, picked or imported, would then hide it. The renderer keeps the colour of
the theme where it reads over the fill, and takes black or white elsewhere (`TRAME-UI-348`). The fill of
a scale goes by the same rule. A colour the user picked stays, even where it does not read.

The renderer draws a bar over the fill of the cell (`TRAME-UI-347`), so a page printed holds it too. The
bar is mixed into that fill, and less so while the text does not read over it (`TRAME-UI-350`). Where no
share reads, the bar goes to white or to black, away from the text.

**When a rule runs.** A rule runs when the window is packed, over the cells it covers there. Each
formula is parsed once per pack.

A write repaints the range it changed. That range widens to every rule whose result can move with
another cell (`TRAME-357`). That is a formula rule or a formula operand after any write, and a rule over
a range after a write inside it. A value change and the colour it triggers therefore reach the user in
one frame. An added, updated or removed rule answers `CondFormatsUpdated`, a peer's rule re-fetches the
window, and the UI holds no rule (`TRAME-UI-001`).

**The order.** The engine ranks a rule, and no command carries a rank. A new rule comes last
(`TRAME-421`), and a change keeps the place its rule holds (`TRAME-422`). A move takes a rank between
its two neighbours, so it writes one register. Without room there, it pushes the rules after it, up to
the first gap (`TRAME-423`). A register holds a rule whole, so a move races with a change of that rule.

**The section of the panel.** It lists the rules in the order they draw in, and the first says that it
wins. A press opens a rule in its place (`TRAME-UI-316`). Two arrows move it past its neighbour of the
list, which the scope may narrow (`TRAME-UI-318`). A reader sees the list alone.

One list names every condition, the scales, the bars and the rankings last. A scale and a bar show their
colours where the others show a style (`TRAME-UI-345`). A ranking reads one number (`TRAME-UI-346`).

**The style a new rule takes.** The panel lists Excel's five presets, then Custom (`TRAME-UI-237`).
A label names no shade, because a dark theme draws the text of a preset light.

Custom shows the fill and the text colour pickers of the cell section, then a bold toggle
(`TRAME-UI-242`). A picker reset leaves the field absent, so the cell keeps its own value. A Custom
style that sets no field draws every cell as it is, so the form writes no rule (`TRAME-UI-243`).
`ui/data_tools.rs` holds `StyleChoice`; `ui/cond_format_form_state.rs` decides, and
`chrome/cond_format_panel.rs` draws.

**Code.** `logic/cond_spread.rs` holds the pass over a range, and what the state keeps of it.
`logic/cond_formats.rs` -- the store, `cond_tests` and `style_at`;
`logic/formula/engine.rs` -- `evaluate_detached`; `logic/commands.rs` -- `pack_cells`.

---

## 4. SURFACE

**The toolbar**, a DOM bar above the formula bar. Every control writes the current selection.

| Control | Emits | Reads back from |
|---|---|---|
| Bold, Italic | a `StaticKey<Commands>` on the shared command path, turned by the Logic thread (`TRAME-440`) | `StyleApplied.bold`, `.italic` (`TRAME-UI-302`) |
| Underline, Strikethrough | a `StylePatch` with that one field inverted | the matching `CellStyle` field (`TRAME-UI-302`) |
| the wrap list: overflow, wrap, clip | a `StylePatch` with that one wrapping | `CellStyle.wrap` (`TRAME-UI-302`) |
| font family, font size | a `StylePatch`; the pickers are the shared controls of `ambre-spec-chrome.md`, which Toile's inspector also uses | `CellStyle.font`, `.size` (`TRAME-UI-302`) |
| text colour, fill colour | a `StylePatch` colour, or a reset to the theme default | `CellStyle.fg`, `.bg` (`TRAME-UI-302`) |
| horizontal, vertical alignment | a `StylePatch` alignment, from a popover of the three variants | `CellStyle.h_align`, `.v_align` (`TRAME-UI-302`) |
| number format, decimals | `features/ambre-spec-trame-number-formats.md section 3` | `CellStyle.format`, `.decimals` (`TRAME-104`, `TRAME-105`) |
| borders | a `BorderEdit`: one preset, one pen (style and colour) | nothing; the control is stateless (`TRAME-190`, `TRAME-099`) |
| merge, undo, redo | the shared `StaticKey<Commands>` for each | `StyleApplied.merged`, and the undo stack state (`TRAME-130`, `TRAME-288`) |

**Border presets, and the edges each takes.** A preset is additive: it sets its own edges and leaves
the others. `None` is the exception and clears all four.

| Preset | Edges it reaches |
|---|---|
| `All` | all four edges of every selected cell (`TRAME-099`) |
| `Outline` | only the edges on the perimeter of the selection rectangle (`TRAME-099`) |
| `Inner` | only the edges shared with another selected cell (`TRAME-099`) |
| `InnerHorizontal`, `InnerVertical` | the shared edges on one axis (`TRAME-099`) |
| `Top`, `Bottom`, `Left`, `Right` | that one perimeter edge (`TRAME-099`) |
| `None` | all four, cleared (`TRAME-099`) |

A merge master resolves its perimeter against its whole span, not its top-left cell. An `Outline`
over a selection containing a merge therefore follows the block (`TRAME-099`).

**The forms of the panel.** Each ends on Save and Cancel in words, as the approved mockup of the six
stories draws them (`TRAME-UI-386`).

**Painting.** A border is drawn after the grid lines, per edge, in its own style and colour
(`TRAME-100`). `Double` is two thin parallel lines; `Dashed` and `Dotted` are runs of short
segments, because the shared surface carries no dash parameter.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| One register per cell holds the whole style | eleven per-sheet registers, one per attribute | it is what the code carried: the fan-out tore a border's presence from its colour, and dropped a colour-only cell on reload. One register makes a concurrent restyle race exactly once. The rule is cross-app and normative in `ambre-spec-architecture.md section 2`; Toile's elements follow it. |
| Concurrency is whole-cell last-writer-wins | faking a per-attribute merge | it would restore the fan-out that was removed. A real per-attribute merge needs a server that can order plaintext content; a blind relay never sees any, so the only ordering available is per-register. |
| A style is stored, a conditional format is not | writing the computed colour into the cell's style | a rule that recolours on a value must recompute when the value changes; storing its result would make the document depend on evaluation order. |
| Bold and italic travel as commands | a fourteenth `StylePatch` field for each | it duplicates the command path they already have: they are the two attributes with a keyboard chord and a shared toolbar toggle, so they already carry a `StaticKey<Commands>`. The record still stores them beside the rest. |
| The toolbar reflects the active cell | resolving a common state over the selection | it needs a tri-state on every control, for a selection of mixed styles that has no single state to show. Excel and Sheets both answer with the anchor, and one cell is also one lookup. |
| A covered cell takes no style | styling every cell in the rectangle, master or not | a covered cell renders blank under its master, so a style on it is invisible -- and an `All` border on it would draw edges *inside* the merged block. |
| A shared style dictionary is refused | a `styles` map with an `"s"` indirection from each cell | deduplication costs a dereference per read and needs a reclamation policy, because Loro never collects an orphaned entry. |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A rule's cost grows with the rules over the window.** A pack tests each cell against each rule
  that covers it, and a formula operand compiles once per cell. A budget row holds the pass over a
  range alone.
* **A user fill colour is not a palette colour, and `TRAME-UI-012` says every fill must be.** That
  row is `verified`, by a test whose fixture holds one unstyled cell. The rule needs the exception
  written into it: a colour the *user* chose is not a hardcoded product colour.
* **A cell back to the default keeps its lines.** The run materializes every row and column its
  selection reaches before it writes the style. So `TRAME-096` is narrower than it reads: the style
  entry goes, and the rows and columns the cell needed stay.
* **A style has no clear-formatting command.** A user restores the default by reversing every
  control that was used. `write_cell_style` already drops a defaulted cell, so the store is ready
  for a command that does not exist.
