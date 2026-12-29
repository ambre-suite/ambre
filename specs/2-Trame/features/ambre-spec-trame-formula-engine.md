# AMBRE -- FEATURE: FORMULA ENGINE

**Type:** Vertical (feature)

> A user types `=SUM(A1:A3)*2`. The cell shows a number. It keeps showing the right number after
> someone else edits `A2`, sorts the rows or renames the sheet the formula reads from.

Twelve behaviours here name organs, not features. A range needs a binding, a binding needs a graph,
a graph needs a cycle rule, and none of the four ships alone. They are one document. The function
catalogue and the named ranges are not organs of it, and have their own.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-006` | `INV` | A reference past the used range MUST read empty, never an error. | this spec section 3 | `ambre_trame::logic::formula::compile::tests::ref_beyond_used_range_is_virtual`; `ambre_trame::logic::formula::vm::tests::push_cell_virtual_beyond_used_range_reads_empty` | none | verified |
| `TRAME-007` | `INV` | A reference to a deleted row or column MUST read `#REF!`. | this spec section 4 | `ambre_trame::logic::formula::vm::tests::push_cell_deleted_bound_yields_ref_error` | none | verified |
| `TRAME-208` | `INV` | Every operator MUST propagate an operand error rather than coerce it. | this spec section 4 | `ambre_trame::logic::formula::vm::tests::every_operator_propagates_an_operand_error` -- it covers eleven operator shapes; `::unary_not_propagates_an_operand_error` -- the prefix form | none | verified |
| `TRAME-013` | `INV` | No text typed into a cell MUST make the engine panic. | this spec section 3 | `ambre_trame::logic::formula::prop_tests::parser_never_panics_on_arbitrary_text`; `::parser_never_panics_on_formula_noise`; `::compile_emits_balanced_bytecode`; `::vm_is_total_and_deterministic` -- four proptests; `ambre_trame::logic::formula::parser::tests::a_formula_past_a_bound_is_refused_before_it_recurses`; `::the_worst_admitted_formula_fits_a_small_stack`; `::a_brace_or_a_quote_in_a_sheet_name_hides_no_nesting_from_the_bound` -- a brace or a double quote in a quoted name, and a brace that never closes, before a nesting past the bound; cargo-fuzz -- `fuzz/fuzz_targets/formula.rs`, run by the CI `fuzz` job | none | verified |
| `TRAME-393` | `INV` | A bareword MUST read as a boolean only when the whole word is `TRUE` or `FALSE`. | this spec section 4; `ambre-spec-trame-named-ranges.md section 4` | `ambre_trame::logic::formula::parser::tests::bool_literal_matches_only_a_whole_word` | none | verified |
| `TRAME-397` | `INV` | A number of a formula MUST read with an exponent, `1E21` or `1.5E-3`, and `E21` MUST stay a cell. | this spec section 4 | `ambre_trame::logic::formula::parser::tests::literal_number_with_an_exponent`; `::an_exponent_never_takes_a_cell_of_column_e`; `::a_literal_far_from_one_is_written_with_an_exponent` -- written back so past `1E+21` and under `1E-9`; `ambre_trame::logic::xlsx_tests::a_number_with_an_exponent_survives_each_format` -- a workbook in each format; `ambre_trame::logic::formula::prop_tests::render_parse_render_is_a_fixpoint` -- over any finite number | none | verified |
| `TRAME-021` | `INV` | A formula result MUST NOT depend on what the reader is looking at. | this spec section 5 | `ambre_trame::logic::tests::group5::shared_filter_does_not_affect_sum`; `ambre_trame::logic::tests::group3::masked_cell_excluded_across_sheets_regardless_of_active_tab` | none | verified |
| `TRAME-034` | `INV` | A reference to another sheet MUST survive that sheet being renamed. | this spec section 3 | `ambre_trame::logic::formula::render::tests::canonicalize_name_to_id`; `::display_id_to_name`; `ambre_trame::logic::formula::parser::tests::id_qualified_cell_resolves_index`; `::sheet_qualified_resolves_index` | none | verified |
| `TRAME-228` | `INV` | A stored formula MUST name each reference by the row and column identities it was typed against, never by a position. | this spec section 5 | `ambre_trame::logic::formula::identity::tests::a_stored_formula_names_lines_and_reads_back_as_typed`; `::a_position_past_the_used_range_stays_a_position`; `::a_stored_reference_reparses_to_itself`; `ambre_trame::logic::tests::group8::a_stored_formula_names_its_lines` | none | verified |
| `TRAME-229` | `CONC` | A reference typed while a peer inserts or deletes a line MUST read, after the merge, the cell it was typed against. | this spec section 5 | `ambre_trame::logic::tests::group8::a_reference_typed_during_a_concurrent_insert_keeps_its_cell`; `ambre_trame::logic::tests::group8::a_reference_typed_during_a_concurrent_delete_keeps_its_cell` | none | verified |
| `TRAME-226` | `IO` | A reloaded workbook MUST read each stored reference from the cell it read when saved. | this spec section 5; `TRAME-025` | `ambre_trame::logic::tests::group8::a_reloaded_workbook_reads_each_reference_from_its_cell` -- a formula reads the same value after a reload, and a row inserted after it moves the reference with its cell | none | verified |
| `TRAME-370` | `IO` | A formula MUST show each `$` its author typed, after a reload, after an undo and on a peer. | this spec section 3; section 4 | `ambre_trame::logic::tests::group25::each_form_is_shown_as_typed_and_computes_as_the_relative_one`; `ambre_trame::logic::tests::group25::a_reload_and_a_peer_keep_the_anchors`; `ambre_trame::logic::formula::identity::tests::a_stored_reference_keeps_its_anchors` -- nine forms, bound to lines and read back; `ambre_trame::logic::formula::parser::tests::each_anchored_form_writes_back_as_typed`; `::a_stray_anchor_does_not_read`; `ambre_trame::logic::convergence_tests::two_peers_converge_under_interleaved_ops` -- three anchored formulas in the op stream, the formula texts compared | none | verified |
| `TRAME-036` | `INV` | Operators MUST bind in the order a spreadsheet user expects. | this spec section 4 | `ambre_trame::logic::formula::parser::tests::arithmetic_precedence`; `::parens_override_precedence`; `::comparison_chain`; `ambre_trame::logic::formula::vm::tests::precedence` | none | verified |
| `TRAME-037` | `INV` | The power operator MUST group to the left: `2^3^2` MUST read 64. | this spec section 4; `research/ambre-trame-choices-study.md` section 2, Excel and OpenFormula group to the left | `ambre_trame::logic::formula::parser::tests::power_left_associative`; `ambre_trame::logic::formula::render::tests::pow_left_associative`; `ambre_trame::logic::formula::vm::tests::a_chain_of_powers_groups_to_the_left` | none | verified |
| `TRAME-038` | `INV` | A cell holding plain text MUST hold no compiled formula and no dependency. | audit `H7`; this spec section 3 | `ambre_trame::logic::formula::cache::tests::non_formula_clears_cache`; `ambre_trame::logic::formula::dag::tests::clear_deps_drops_the_formula_and_its_now_orphan_node` | none | verified |
| `TRAME-046` | `INV` | An empty cell MUST compare as the zero of whatever it is compared with. | this spec section 4 | `ambre_trame::logic::formula::vm::tests::an_empty_operand_compares_at_its_peer_zero`; `::booleans_order_false_before_true` | none | verified |
| `TRAME-047` | `INV` | Two numbers MUST compare on a relative tolerance, never an absolute one. | this spec section 5 | `ambre_trame::logic::formula::vm::tests::equality_is_relative_not_absolute` | none | verified |
| `TRAME-252` | `INV` | Two texts MUST compare whatever their case, through the fold that search and lookup share. | this spec section 4 | `ambre_trame::logic::formula::vm::tests::text_compares_whatever_its_case` -- each of the six operators, and a final sigma against a plain one | none | verified |
| `TRAME-444` | `INV` | A comparison, a criterion and a condition MUST order two texts as a sort does, and find them equal only when `=` does. | this spec section 4, ruled by the owner on 2026-12-29 | `ambre_trame::logic::formula::collation::tests::a_comparison_is_equal_only_where_the_equals_sign_is`; `ambre_trame::logic::formula::vm::tests::a_formula_orders_texts_as_a_sort_does`; `::a_criterion_orders_texts_as_a_sort_does` -- `COUNTIF` and `SUMIF` | none | verified |
| `TRAME-044` | `INV` | A range too large to hold in memory MUST read `#REF!`. | this spec section 3 | `ambre_trame::logic::formula::vm::tests::eval_range_over_cell_cap_yields_ref_error` | none | verified |
| `TRAME-209` | `INV` | A range over that cap MUST NOT be materialized. | this spec section 3 | type-level -- the range buffer is sized by a `RangeGrant`, which only `grant_range` makes, after both caps; `ambre_trame::logic::formula::vm::tests::a_range_over_the_cap_is_granted_nothing` | none | verified |
| `TRAME-210` | `INV` | The cells a single recompute materializes for ranges MUST be bounded across the whole pass, not one range at a time. | this spec section 6 | `ambre_trame::logic::formula::vm::tests::ranges_of_one_pass_share_one_budget` | none | verified |
| `TRAME-313` | `INV` | A text a formula yields MUST hold at most the characters of the text bound, and a formula that would pass it MUST read `#VALUE!` without allocating past it. | this spec section 3; this spec section 4, the error codes; `ambre-spec-budgets.md section 6` | `ambre_trame::logic::formula::vm::tests::a_text_past_the_bound_reads_an_error_and_allocates_nothing` -- `REPT`, `&`, `CONCAT`, `TEXTJOIN` and `SUBSTITUTE` past the bound, a text at the bound built whole; `::replace_and_an_instance_substitute_hold_the_text_bound` -- `REPLACE` and `SUBSTITUTE` with an instance past the bound, and two counts whose sum passes a `usize` | none | verified |
| `TRAME-314` | `INV` | Evaluating a chain of cells joined by ranges MUST hold a bounded depth of the call stack, whatever the length of the chain. | this spec section 3; `ambre-spec-budgets.md section 6`; `TRAME-281` | `ambre_trame::logic::formula::vm::tests::a_chain_of_ranges_ten_thousand_deep_evaluates_on_a_small_stack` -- ten thousand cells on a stack of 1 MiB; `::a_deep_loop_through_ranges_shows_circular_on_each_cell` -- a loop past the depth bound still shows `#CIRCULAR!` from each entry | none | verified |
| `TRAME-341` | `INV` | The settle walk of one pass MUST hold at most a number of frames linear in the formula cells it settles. | this spec section 3; `TRAME-314` | `ambre_trame::logic::formula::vm::tests::formulas_that_read_every_cell_below_settle_on_a_linear_stack` -- two thousand cells that each read the minimum of every cell below them settle from the top within two frames a cell | none | verified |
| `TRAME-342` | `INV` | Clearing the ranges a cell reads MUST walk the entries of the sheets of its own ranges alone. | this spec section 3; `TRAME-210` | `ambre_trame::logic::formula::dag::tests::clearing_the_ranges_of_a_cell_leaves_every_other_entry` -- twenty thousand plain cells clear beside thirty formulas of 1 300 ranges each, and one formula clears its own entries alone | none | verified |
| `TRAME-042` | `INV` | A loop closed through a range, a name or another sheet MUST be caught while evaluating. | this spec section 3 | `ambre_trame::logic::tests::group8::a_whole_column_range_over_itself_is_a_cycle` -- the loop runs through a range, so the graph holds no edge for it and the evaluation finds it. A name and a qualifier become a range or a cell before the graph sees them | none | verified |
| `TRAME-281` | `INV` | A cell MUST show `#CIRCULAR!` when it is on a loop, whatever the feed order, the evaluation order and the tab in view. A cell outside the loop MUST read that error as any other. | this spec section 3; this spec section 4, the error codes; `TRAME-042` | `ambre_trame::logic::formula::prop_tests::a_cell_shows_circular_exactly_when_it_is_on_a_loop` -- a proptest, 1024 cases: cells and ranges read at random behind `IFERROR`, fed and entered in shuffled orders, against the components a Kosaraju pass finds; `ambre_trame::logic::write_tests::a_loop_reads_the_same_from_each_tab` -- a loop over two sheets through `IFERROR`, read with each tab in view, and a cell outside it that takes its fallback; `ambre_trame::logic::formula::engine::tests::a_loop_through_a_range_shows_circular_in_every_order` -- two pass orders over a loop whose range also holds `#DIV/0!`, and a cell outside the loop that keeps its own error; `ambre_trame::logic::structural_tests::a_carried_engine_equals_a_full_rebuild` -- the carried and the reseeded engine evaluate in different orders, change tab, and match on every value; `ambre_trame::logic::unplaced_tests::two_peers_read_the_same_over_removed_lines` -- two members with different tabs in view and one who reopens the document; `ambre_trame::logic::formula::vm::tests::a_deep_loop_through_ranges_shows_circular_on_each_cell` -- a loop past the settle depth shows `#CIRCULAR!` on each cell, whichever cell the pass enters | none | verified |
| `TRAME-383` | `INV` | A cell MUST show `#CIRCULAR!` only where a reopen of the workbook would show it, whoever closed the loop and whichever cell of it a write then changed. | this spec section 3; `TRAME-281` | `ambre_trame::logic::write_tests::a_loop_its_reader_clears_leaves_no_error` -- one person closes a loop and another clears it, through another sheet, on one sheet and through `IFERROR`; `::an_error_cleared_through_another_sheet_leaves_every_reader` -- each error, then a rename and a delete of the sheet that reads it | none | verified |
| `TRAME-048` | `INV` | A whole-column or whole-row range MUST cover the used part of its axis. | this spec section 6 | `ambre_trame::logic::tests::group8::a_whole_column_range_reads_the_used_rows` -- a row written past the old end and a row inserted above are summed; `ambre_trame::logic::tests::group8::a_whole_row_range_reads_the_used_columns`; `ambre_trame::logic::tests::group8::a_column_edit_carries_a_whole_column_range`; `ambre_trame::logic::formula::identity::tests::whole_lines_store_their_lines_and_read_back_as_typed`; `ambre_trame::logic::formula::shift::tests::whole_lines_shift_along_their_own_axis` | none | verified |
| `TRAME-033` | `OBS` | A formula shown back to its author MUST carry the parentheses the author typed. | this spec section 4; `research/ambre-trame-open-choices-study.md` section 2 | not built | unbuilt -- lands with the `Trame takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TRAME-045` | `OBS` | Every evaluation failure MUST show a named error, never a blank and never a number. | this spec section 4 | `ambre_trame::logic::formula::vm::tests::division_by_zero`; `ambre_trame::logic::formula::engine::tests::division_by_zero_displayed`; `ambre_trame::logic::formula::types::values::tests::cell_value_display` | none | verified |
| `TRAME-032` | `IO` | A formula the engine writes back MUST read as the same formula. | this spec section 3 | `ambre_trame::logic::formula::prop_tests::render_parse_render_is_a_fixpoint` -- a proptest over every node but `SheetRef` and `Name`; `ambre_trame::logic::formula::parser::tests::error_literal_reparses`; `::a_literal_far_from_one_is_written_with_an_exponent`; `ambre_trame::logic::formula::shift::tests::ref_error_text_is_reparseable` | none | verified |

### 1.2 Type into a cell

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-211` | `PRE` | A sheet a formula qualifies MUST already exist when the formula is typed. | this spec section 3 | `ambre_trame::logic::tests::group3::formula_naming_a_missing_sheet_is_refused` | none | verified |
| `TRAME-011` | `POST` | Typing into a cell MUST compile that cell again. | this spec section 3 | `ambre_trame::logic::formula::cache::tests::stale_cell_recompiled`; `::non_formula_clears_cache` | none | verified |
| `TRAME-040` | `POST` | An edit MUST update every cell that reads it, directly or through a range. | this spec section 3 | `ambre_trame::logic::formula::dag::tests::simple_dependency_propagation`; `::range_dirty_collection`; `::collect_dirty_reaches_a_fixpoint_over_chained_ranges`; `ambre_trame::logic::formula::engine::tests::cascade_after_edit`; `::range_dependency_propagates_through_a_chain` | none | verified |
| `TRAME-245` | `POST` | A cell's text that spells a number that is not finite MUST read as text. | this spec section 3 | `ambre_trame::logic::tests::group12::a_typed_number_that_is_not_finite_stays_text`; `::a_pasted_number_that_is_not_finite_stays_text`; `::an_imported_number_that_is_not_finite_stays_text`; `::a_filled_number_that_is_not_finite_stays_text` -- `NaN`, the infinities and `1e999`, in mixed case, typed, pasted, imported and filled; `ambre_trame::logic::formula::functions::tests::text_that_spells_no_finite_number_counts_in_no_total`; `::a_criterion_that_spells_no_finite_number_compares_as_text` -- an `*IF` criterion; `ambre_trame::logic::tests::group5::a_filter_operand_that_spells_no_finite_number_compares_as_text` -- a filter operand; `ambre_trame::logic::formula::parser::tests::a_literal_past_the_largest_number_is_refused` | none | verified |
| `TRAME-233` | `POST` | Writing a cell MUST update every formula that read it while it lay past the used range. | this spec section 3; `TRAME-006` | `ambre_trame::logic::tests::group8::a_formula_typed_before_its_cell_reads_the_cell_once_written` | none | verified |
| `TRAME-041` | `FRAME` | An edit MUST NOT recompute a cell that reads nothing it changed. | this spec section 3 | `ambre_trame::logic::formula::dag::tests::range_outside_no_dirty`; `ambre_trame::logic::formula::cache::tests::not_stale_no_recompile` | none | verified |
| `TRAME-212` | `FRAME` | Retyping the text a cell already holds MUST NOT recompile it. | this spec section 6 | `ambre_trame::logic::formula::engine::tests::retyping_the_same_text_does_not_recompile` | none | verified |
| `TRAME-012` | `FAIL` | A formula that reads itself, directly or through other cells, MUST show `#CIRCULAR!`, even when it hides the errors it reads. | this spec section 3; `TRAME-281` | `ambre_trame::logic::formula::engine::tests::a_loop_of_two_cells_shows_circular`; `::a_cell_that_reads_itself_shows_circular`; `ambre_trame::logic::formula::prop_tests::a_cell_shows_circular_exactly_when_it_is_on_a_loop` -- each formula of the program is an `IFERROR` | none | verified |
| `TRAME-213` | `FAIL` | A formula that reads its own cell directly MUST show `#CIRCULAR!`. | this spec section 3 | `ambre_trame::logic::formula::engine::tests::a_cell_that_reads_itself_shows_circular` | none | verified |
| `TRAME-035` | `FAIL` | A reference to a sheet that never existed MUST be refused, not evaluated. | this spec section 4 | `ambre_trame::logic::formula::parser::tests::unknown_sheet_name_is_parse_error`; `::unknown_sheet_is_error` | none | verified |
| `TRAME-039` | `FAIL` | A refused formula MUST replace the cell's previous result, never leave it on screen. | this spec section 3 | `ambre_trame::logic::formula::engine::tests::parse_error_replaces_the_stale_value`; `::cycle_replaces_the_stale_value_with_an_error` | none | verified |

### 1.3 Delete a row, a column or a sheet

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-008` | `POST` | A row or column delete MUST propagate `#REF!` to every formula that read the deleted line. | this spec section 3 | `ambre_trame::logic::tests::group2::a_reference_to_a_deleted_row_reads_ref` | none | verified |
| `TRAME-230` | `POST` | A row or column delete MUST shrink a range that loses a corner line to the lines left inside it, and break it to `#REF!` when none is left. | this spec section 3 | `ambre_trame::logic::tests::group8::a_delete_shrinks_a_range_then_breaks_it` | none | verified |
| `TRAME-009` | `POST` | Deleting a sheet MUST break the references that read it. | this spec section 3 | `ambre_trame::logic::tests::group1::cross_sheet_reference_survives_rename_and_breaks_on_delete`; `ambre_trame::logic::formula::parser::tests::deleted_sheet_id_yields_broken_ref` | none | verified |
| `TRAME-214` | `FRAME` | Renaming or reordering a sheet MUST NOT break a reference that reads it. | this spec section 3 | `ambre_trame::logic::tests::group1::cross_sheet_reference_survives_rename_and_breaks_on_delete`; `ambre_trame::logic::tests::group3::cross_sheet_reference_converges_across_peers_on_rename`; `::rename_sheet_keeps_id_and_cells`; `::move_sheet_reorders_tabs` | none | verified |
| `TRAME-215` | `FRAME` | A row or column delete MUST NOT rewrite the stored text of a reference to a cell whose lines survive it. | this spec section 3 | `ambre_trame::logic::tests::group8::a_delete_leaves_a_cell_reference_untouched` -- it compares the stored text before and after | none | verified |

### 1.4 Sort a range

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-005` | `POST` | A single-cell reference MUST follow its row through a sort or a move. | this spec section 3 | `ambre_trame::logic::tests::group4::sort_range_formulas_follow_data` | none | verified |
| `TRAME-216` | `FRAME` | A sort MUST NOT move the endpoints of a range: the range stays the positional block it was. | this spec section 3 | `ambre_trame::logic::tests::group4::sort_range_sum_block_is_stable_under_internal_sort` | none | verified |
| `TRAME-227` | `FRAME` | A sort or a line move MUST re-anchor each range endpoint it moves to the identity now at the endpoint's position, so the range keeps covering the same positions. | this spec section 5 | `ambre_trame::logic::tests::group8::a_sort_keeps_the_range_and_moves_the_cell` | none | verified |
| `TRAME-369` | `FRAME` | A `$` MUST NOT change what an insert, a delete, a move or a sort does to a reference, and none of them MUST drop it. | this spec section 3 | `ambre_trame::logic::tests::group25::a_structural_edit_moves_an_anchored_reference_with_its_cell` -- inserts on both axes, a delete that shrinks a range, an undo, a delete of the cell read; `ambre_trame::logic::tests::group25::a_sort_moves_an_anchored_cell_and_keeps_an_anchored_range`; `ambre_trame::logic::structural::insert::tests::an_insert_of_several_lines_carries_the_anchored_references` -- two rows, then two columns, and their undo | none | verified |

### 1.5 Paste or fill a formula

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-217` | `POST` | A paste or a fill MUST shift each axis of a cell or range reference that no `$` anchors by the offset the formula moved. | this spec section 4 | `ambre_trame::logic::formula::shift::tests::shifts_cell_and_range_down_right`; `::keeps_operators_and_functions` | none | verified |
| `TRAME-367` | `FRAME` | A paste or a fill MUST NOT shift an axis a `$` anchors. | this spec section 4 | `ambre_trame::logic::tests::group25::a_paste_holds_each_anchored_axis`; `ambre_trame::logic::tests::group25::a_fill_holds_each_anchored_axis`; `ambre_trame::logic::tests::group25::a_conditional_format_holds_an_anchored_axis`; `ambre_trame::logic::formula::shift::tests::an_anchored_axis_stays`; `::an_anchored_axis_holds_past_the_edge`; `ambre_trame::logic::formula::prop_tests::a_copy_moves_the_relative_axes_alone` -- a proptest over the four forms, against a text written apart from the shift; `ambre_belt::trame_grid::tests::f4_anchors_a_reference_and_a_copy_holds_it` -- in the browser | none | verified |
| `TRAME-368` | `POST` | A range whose ends cross on an axis MUST be written from its top left, each end with its own `$`. | this spec section 3 | `ambre_trame::logic::formula::shift::tests::a_corner_that_passes_the_other_keeps_its_anchors`; `ambre_trame::logic::formula::parser::tests::an_anchor_follows_its_corner_when_a_range_is_put_in_order`; `ambre_trame::logic::formula::prop_tests::two_copies_of_a_range_equal_one` -- a proptest: two shifts land where their sum lands; `ambre_trame::logic::tests::group25::a_fill_holds_each_anchored_axis` -- a fill upwards | none | verified |
| `TRAME-043` | `POST` | A reference a paste or a fill pushes off the grid MUST read `#REF!`. | this spec section 4 | `ambre_trame::logic::formula::shift::tests::off_grid_reference_becomes_ref_error`; `::ref_error_text_is_reparseable` | none | verified |
| `TRAME-218` | `FRAME` | A paste or a fill MUST NOT rewrite an operator, a literal or a function name. | this spec section 4 | `ambre_trame::logic::formula::shift::tests::keeps_operators_and_functions`; `::no_shift_is_verbatim` | none | verified |
| `TRAME-219` | `FRAME` | A paste or a fill MUST NOT shift a defined name. | this spec section 4 | `ambre_trame::logic::tests::group12::a_paste_and_a_fill_leave_a_name_in_place` | none | verified |
| `TRAME-220` | `FAIL` | A formula the parser refuses MUST be pasted verbatim, never mangled. | this spec section 4 | `ambre_trame::logic::formula::shift::tests::unparseable_left_verbatim` | none | verified |

* **Budget.** three rows of `ambre-spec-budgets.md section 1`: the 10k-cell DAG recompute, the
  `range_index` scan and a cell write to the viewport. The DAG and cache holder of section 6 is a fourth.
  **None of the four has a mechanism**: no recipe runs a Trame benchmark.
* **Boundary.** none of its own. `TRAME-010` keeps computed values out of the document, so only
  the raw source travels, and `ZK-001` seals it before it leaves the client.
* **Verification.** 59 `verified`, 1 `unimplemented`. What holds is the graph and its recompute, the
  best-covered engine of the workspace, and the stored form a structural edit carries. A range
  buffer is sized by a grant that only the caps make, so a range over them allocates nothing.

---

## 2. WHAT EACH USER SEES

| A does | B does | Converged document | What each user sees | Test |
|---|---|---|---|---|
| types `=SUM(A1:A3)` into `C1` | types `5` into `A2` | both writes, on their own cells | the same total on both screens | `ambre_trame::logic::convergence_tests::two_peers_converge_under_interleaved_ops` |
| types `=A1+1` into `B2` | deletes row 1 | the formula, still naming row 1 | both read `#REF!` (`TRAME-008`) | `ambre_trame::logic::tests::group2::a_reference_to_a_deleted_row_reads_ref` |
| types `=A2` into `B1` | inserts a row above row 2 | the formula, naming the row it was typed against | both read that row, now row 3 (`TRAME-229`) | `ambre_trame::logic::tests::group8::a_reference_typed_during_a_concurrent_insert_keeps_its_cell` |
| types `=Sheet2!A1` | renames `Sheet2` | the reference, stored by sheet id | both keep reading the value (`TRAME-034`) | `ambre_trame::logic::tests::group3::cross_sheet_reference_converges_across_peers_on_rename` |
| types `=Sheet2!A1` | deletes `Sheet2` | the reference, with no sheet to reach | both read `#REF!` (`TRAME-009`) | `ambre_trame::logic::tests::group1::cross_sheet_reference_survives_rename_and_breaks_on_delete` |
| sorts the range under a total | edits a cell inside it | the rows permuted, the edit on its own row | both read the same total (`TRAME-005`) | the same property, whose op set carries `Sort` and `SetText` |
| filters rows out of a total | reads the total | the filter, which is view state | both read the same total, filtered or not (`TRAME-021`) | `ambre_trame::logic::tests::group5::shared_filter_does_not_affect_sum` |

---

## 3. MODEL

**Containers.** None. The engine owns no CRDT state. It reads the raw text of `cells_{sheet}`
(`ambre-spec-trame-schema.md section 3`) and holds every derived structure in memory, rebuilt from
the document on load. Named ranges are the exception, and are a feature of their own.

**Three texts of one formula.** The *formula source* is the text with each reference at its
position, as the user types it and as a fill shifts it (`CellText<SourceForm>`). The *stored formula* is
that text as the document holds it, each reference bound to a sheet id and to line identities
(`CellText<StoredForm>`). The *display formula* is the text the formula bar shows, each qualifier through
the sheet's current name (`CellText<DisplayForm>`). One type per text keeps one from passing for another.

**The pipeline**, from typed text to displayed value:

1. `parse_formula` reads the text into an AST. It knows nothing of the document.
2. `identity::unbind` gives each stored row and column its position in today's layout. A line that
   is gone reads `#REF!` (`TRAME-008`).
3. `resolve_refs` stamps the formula's own sheet onto unqualified references, resolves a qualifier
   to a sheet index, and expands a name into its target.
4. `compile` walks the AST and emits bytecode, binding each reference against the sheet index.
5. `DependencyGraph::update` records what the formula reads, loops included.
6. `collect_dirty` gathers every cell downstream of the edit (`TRAME-040`).
7. `compute_all_dirty` walks the dirty set in dependency order and evaluates each cell on the stack
   machine.

**Reference identity.** A position is what the user types; a uid is what the engine keeps.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AxisId<P> {    // P is `Pos<Row>` or `Pos<Col>`
    Bound(Uid),         // a materialized row or column. #REF! once that uid is deleted
    Virtual(P),         // a position past the used range: stays positional, reads empty
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CellId { pub sheet: Pos<EngineSheet>, pub row: AxisId<Pos<Row>>, pub col: AxisId<Pos<Col>> }

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RangeId {
    pub sheet: Pos<EngineSheet>,
    pub row_start: RangeEndpoint<Pos<Row>>, pub row_end: RangeEndpoint<Pos<Row>>,
    pub col_start: RangeEndpoint<Pos<Col>>, pub col_end: RangeEndpoint<Pos<Col>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RangeEndpoint<P> {
    Specific(AxisId<P>),   // stable through the axis id
    EntireAxis,            // the far axis of A:A or 1:1: its used part (`TRAME-048`)
}
```

**The stored form.** The cell's register holds one canonical text. Each reference in it names the
uids it was typed against: `={row|col}`, each axis a uid written `peer_counter` in hex. The editor
and the formula bar render it back to `A1`, and a typed formula is turned into it before the write
(`identity::bind`). So a formula and its references stay one register, and one write replaces
both. The sheet qualifier works the same way (`TRAME-034`).

A position past the used range names no line and stays a position (`TRAME-006`). A later write at
that position dirties the formula through the position it kept (`TRAME-233`). A reload reads the
same uids back, so each reference keeps its cell (`TRAME-226`). A range of whole lines writes `*`
for the axis it takes whole: `A:C` is stored `{*|col}:{*|col}`, and `2:5` is `{row|*}:{row|*}`
(`TRAME-048`).

**A structural edit** rewrites only what it must, in the commit of the edit, so one undo reverts
both (`identity::reanchor`). A reference to a cell follows its lines, so its text does not change
(`TRAME-215`).

A range is a rectangle of positions. A sort or a move re-anchors each corner to the
line now at its position (`TRAME-227`). An insert keeps each corner's line, so lines inserted inside
widen it (`TRAME-171`). A delete moves a lost corner inward, and a range with no line left reads
`#REF!` (`TRAME-230`). A range of whole lines follows an edit on its own axis the same way. An
edit on the other axis leaves it as it is.

A paste or a fill shifts the positional source, never the stored text.

**An anchor.** Each axis of each corner is relative or anchored, and the tree of the formula holds
which. The stored form writes the `$` before the line it anchors: `$A1` is stored `={row|$col}`
(`TRAME-370`). The compiler drops it, so an anchored formula evaluates as the relative one. Only
the shift of a paste, of a fill and of a conditional format reads it (`TRAME-367`).

A range is written from its top left. When a shift or a sort carries one end of an axis past the
other, the two ends change places, each with its own anchor. `SUM(A$3:A3)` filled up one row reads
`SUM(A2:A$3)`, as in Excel (`TRAME-368`).

**The two levels.** Cell-to-cell edges live in a `petgraph` graph, which keeps the edges of a loop. A
range is not expanded into edges: it is stored whole against the formula that reads it, and a write
is tested for containment. One entire column would otherwise cost a hundred thousand edges.

**The graph judges no loop.** It sees one through cells, never one through a range, and it learns the
formulas one by one. A refusal there would fall on the last formula fed, and the tab in view decides
which is last. So an update always adds its edges, and the evaluation alone finds the loops
(`TRAME-281`).

```rust
pub struct DependencyGraph {
    pub cell_dag: StableGraph<CellId, ()>,          // level 1: cell to cell
    pub cell_to_node: HashMap<CellId, NodeIndex>,
    pub range_deps: HashMap<CellId, Vec<RangeId>>,  // level 2: whole ranges
    pub range_index: HashMap<Pos<EngineSheet>, Vec<(CellId, RangeId)>>,
}
```

**Bytecode.** `CellBytecode` carries the ops, the cells read and the ranges read. The instruction set
is a stack machine: `PushNum`, `PushStr`, `PushBool`, `PushEmpty`, `PushCell`, `EvalRange`, the
binary and unary operators and `CallFn { name, n_args }`. `PushError` carries a failure the
compiler already knows about.

**Evaluating one cell**, in order. A cell already on the evaluation stack returns a
circular-reference error (`TRAME-042`). A cell already resolved returns its memo. Otherwise it is
pushed, executed, popped and memoised.

**Two bounds a peer cannot pass.** Past a few dozen cells in progress, an evaluation settles what it
reads with a stack of its own (`TRAME-314`). A text past the cell bound reads `#VALUE!`, refused
before it is allocated (`TRAME-313`).

**A loop shows one error.** The evaluation walks the reads depth first, and finds the strongly
connected components as it goes, by Tarjan's algorithm. A cell stays open until its whole component
is evaluated. A cell that reads an open one is on a loop with it, and shows `#CIRCULAR!` whatever its
own formula computed. So `IFERROR` hides no loop from a cell that is on it. Which cells those are
depends on the reads alone, never on an order (`TRAME-281`).

The walk visits each cell once, so the
search adds no pass over the graph.

**A cell outside the loop follows its own formula.** It reads `#CIRCULAR!` as any other error. A sum
passes it on, and `IFERROR` replaces it by its fallback.

**A write opens a loop** (`TRAME-383`). The graph holds the edges of the loop, so the walk from the
written cell reaches each cell of it. No topological order covers a loop or what lies past it. The
recompute evaluates those cells after the others.

**The value domain.** What the machine pushes, what a builtin receives, and what the cache holds.
A plain cell's text is a `Number` when it spells a finite number, and `Text` otherwise. Rust's
parse also reads `NaN`, `inf` and `1e999`, but none is a number a cell holds, so each stays text,
as in Excel (`TRAME-245`). The document stores the text alone, so no stored byte moves: a sheet
that held such text before reads it as text now. A formula literal past the largest number is a
parse error.

```rust
#[derive(Debug, Clone)]
pub enum CellValue {
    Number(f64),
    Text(String),
    Boolean(bool),
    Empty,
    Range(RangeValue),       // machine-internal: never in the value cache
    Error(FormulaError),
}

#[derive(Debug, Clone)]
pub struct RangeValue { pub rows: Len<Row>, pub cols: Len<Col>, pub values: Vec<CellValue> }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormulaError {
    CircularReference,
    ParseError(ParseError), // why the text did not parse
    BrokenRef,
    DivisionByZero,
    TypeError,
    NumError,
    NaError,
    NameError,              // a name the workbook does not define (`TRAME-065`)
}
```

An error is a value, not an exception: it is pushed like any other. It reaches the screen as the
cell's displayed text (`features/ambre-spec-trame-engine.md`, `TRAME-UI-014`).

**Code.**

* `formula/parser/` -- the grammar and `resolve_refs`;
* `formula/identity.rs` -- the stored form, and what a structural edit does to it (`TRAME-228`);
* `formula/render.rs` -- rendering back, and the two qualifier rewrites (`TRAME-032`, `TRAME-034`);
* `formula/compile.rs`, `formula/cache.rs` -- binding and incremental compilation;
* `formula/dag.rs` -- the two levels;
* `formula/vm.rs` -- the stack machine, range evaluation and the search for loops;
* `formula/engine.rs` -- the dirty set and the recompute pass;
* `formula/shift.rs` -- the shift a paste or a fill applies (`TRAME-043`, `TRAME-367`).

---

## 4. SURFACE

**What a user may type**, after the leading `=`:

| Form | Example | Note |
|---|---|---|
| number, text, boolean | `12.5`, `1.5E-3`, `"ok"`, `TRUE` | a bareword starting with `TRUE` stays a name (`TRAME-393`); `1E21` is a number and `E21` a cell (`TRAME-397`) |
| cell, range | `A1`, `A1:B10` | row numbers are 1-based; `A0` is not a reference (`TRAME-005`, `TRAME-216`) |
| whole columns, whole rows | `A:C`, `2:5` | the used part of the other axis (`TRAME-048`) |
| anchored | `$A$1`, `$A1`, `A$1`, `$A$1:B2`, `$A:C`, `2:$5` | a `$` holds its axis under a paste and a fill (`TRAME-367`) |
| another sheet | `Sheet2!A1`, `'My Sheet'!A1:B2` | stored by id, shown by name (`TRAME-034`) |
| a defined name | `TOTAL` | `features/ambre-spec-trame-named-ranges.md` (`TRAME-064`) |
| a function call | `SUM(A1:A3, 2)` | `features/ambre-spec-trame-function-library.md` (`TRAME-195`) |
| an error | `#REF!`, `#DIV/0!` | the engine writes these back, so it must read them (`TRAME-032`) |

**Operators**, tightest first: `^`, then `*` `/`, then `+` `-`, then `&`, then the comparisons `=`
`<>` `<=` `>=` `<` `>`. Unary minus binds tighter than `^`, so `-2^2` is 4. Every binary operator
groups to the left, `^` included (`TRAME-036`, `TRAME-037`). A comparison reads two texts through
one case fold, as Excel does, so `="abc"="ABC"` is `TRUE` (`TRAME-252`).
Their order is the one of a sort: `="Émile"<"Eric"` is `TRUE`. Two spellings of one accent differ for
`=`, so the characters decide between them (`TRAME-444`).

**Bounds.** The parser, the compiler and the drop of the tree all recurse. So a formula is refused
before parsing past 8 192 characters, past 64 levels of parentheses or calls, or past 512
operators (`TRAME-013`). The first two are Excel's own limits.

A wasm thread gets 1 MiB of stack. A native release build overflows it past about 256 levels and
2 048 operators, so both bounds keep a margin of four. That was measured on x86, not yet on wasm.

**Errors a cell can show:**

| Value | Cause |
|---|---|
| `#REF!` | a deleted row, column or sheet, or a reference shifted off the grid (`TRAME-007`, `TRAME-043`) |
| `#DIV/0!` | a division whose divisor is zero (`TRAME-045`) |
| `#CIRCULAR!` | a formula that reads itself, directly or through others (`TRAME-012`) |
| `#VALUE!` | an operand of a type the operator refuses (`TRAME-208`) |
| `#NUM!` | a numeric argument out of the function's domain, or an operator or a function whose result is not a finite number (`TRAME-244`) |
| `#N/A` | a lookup that found nothing, or a name that is not a function (`TRAME-049`, `TRAME-205`) |
| `#PARSE!(msg)` | text that is not a formula. Evaluation produces it; no formula holds it (`TRAME-013`) |

**Why these codes.** A type error reads `#VALUE!`, the code of the three suites, which users and files
know. A loop reads `#CIRCULAR!`, which names its cause; the export writes `#VALUE!` for it and reports
the loss (`TRAME-IO-081`). The owner ruled both codes on 2026-12-10.

**Where the formula appears.** The grid paints the value, the formula bar the source; opening the
cell shows the source again. Both are specified in `features/ambre-spec-trame-cell-editing.md`.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A range is a dependency of its own, not a set of edges | expanding each range into cell-to-cell edges in `petgraph` | `=SUM(A:A)` would be a hundred thousand edges, rebuilt on every row insert. Storing the rectangle and testing containment costs one entry per formula, at the price of a linear scan the interval tree will replace |
| The evaluation alone finds the loops | a refusal as the graph learns a formula, beside the evaluation | the graph sees no loop closed through a range, so the evaluation has to look anyway. A refusal also falls on the last formula fed. Two people with different tabs in view then read two values of one cell, as soon as a formula of the loop hides errors |
| A reference is stored by the identities it names (`TRAME-228`) | storing positions and rewriting each formula's text on an insert or a delete, as the file formats do | the rewrite misses a formula a peer types during the insert, which then reads the wrong line after the merge (`TRAME-229`). A positional text is also re-bound by every reseed, so what a sort kept is lost on the next tab switch |
| A formula and the uids it names are one register | the typed text in the register, and a table of its references beside it | two concurrent writes could keep one peer's text and the other's table, a formula that reads cells it never named |
| A reorder re-anchors the range endpoints it moves (`TRAME-227`) | binding both endpoints to uids and never re-anchoring | it inverts `SUM(A1:A3)` the first time a sort moves `A3` above `A1`. A single reference follows its row; a range must stay a rectangle, and an insert inside it must widen it (`TRAME-171`) |
| A position past the used range is virtual, not an error | materializing rows on reference | reading `=A100` on a ten-row sheet would create ninety lines nobody wrote, on every peer, for one read |
| A position past the used range is virtual, not an error | refusing the formula | `=A100` on a ten-row sheet is a forward reference a user writes on purpose; refusing it forbids writing a formula before the data it will read |
| A formula compiles once and runs many times | walking the AST on every evaluation | recomputation is the hot path and parsing is not. Only a text change makes a cell stale (`TRAME-011`) |
| A sheet qualifier is stored as a stable id and shown as a name | storing the display name, as the file formats do | a rename must not rewrite every formula in the workbook, and a rewrite that fails halfway is a corrupted document |
| Numbers compare on a relative tolerance | an absolute epsilon | it calls `1e-16` and `2e-16` equal while they differ by a factor of two |
| Numbers compare on a relative tolerance | a plain `==` | it calls `0.1+0.2` different from `0.3` |
| An empty cell takes the zero of its peer | a type error on any comparison with a blank | a formula dragged one row past its data must keep working. Refusing the comparison made `=IF(A1>5,...)` fail on the blank cell instead of reading it as zero |
| Evaluation refuses a range past a million cells | clamping to the used range | it silently answers something else. A co-editor can type `A1:ZZ100000` by accident, and the cost lands on every peer, not only the author |
| A line deleted then reinserted is a different line | finding the cell by its position after a delete and a reinsert, which Excel can do | it is a heuristic that fails hardest in the case it is wanted for, where the position moved between the two operations on another peer. A delete is an explicit intent and the reinsertion mints a new identity, so `#REF!` states exactly one thing: the target no longer exists. The user retypes or copies the formula onto the new line |
| A result never depends on view state | excluding hidden rows from an aggregate | `SUBTOTAL` does that explicitly instead, over the shared filter its marks hold in the document (`TRAME-061`, `TRAME-360`). Two peers scrolled elsewhere, filtered differently or on another tab must read the same number, or the document has no single value (`TRAME-021`) |

| An anchor is part of the reference, in the tree and in the stored text (`TRAME-370`) | a second register beside the cell that names the anchored axes | two registers for one formula: a peer that writes one while another writes the other leaves the anchors of a text nobody typed |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A range typed during a concurrent sort or delete.** Only the peer that sorts or deletes
  re-anchors ranges, and only those it holds. A range another peer types meanwhile keeps the lines
  it was typed against, so after the merge it covers wherever those lines went. It reads a sound
  rectangle, but not always the block its author saw. No rule covers it yet.
* **A defined name stays positional.** A name stores `A1` text, re-read on each reseed, so an insert
  above its target moves it (`features/ambre-spec-trame-named-ranges.md`).
* **A defined name cannot take whole lines.** A name's body is a cell or a range, so `=A:A` is
  refused as a definition (`features/ambre-spec-trame-named-ranges.md`). No rule covers it.
* **No click writes a reference.** A click while a formula is open commits it, and the user types
  each reference. The day a click writes one, it writes the relative form, and `F4` turns it.
* **The range caps are code constants, not budget rows** (`TRAME-209`, `TRAME-210`).
  `MAX_RANGE_CELLS` bounds the memory of one range, and `MAX_PASS_RANGE_CELLS` bounds the reads of
  one pass, sized to clear a running total over ten thousand rows. Neither figure is a row of
  `1-Foundations/ambre-spec-budgets.md`.
* **A tab switch recompiles the workbook.** `rebuild_sheet_maps` pins the active sheet at index 0
  and every `CellId` carries that index. `activate_sheet` therefore resets the engine and re-parses
  every cell of every sheet. The numbers stay right (`TRAME-021` holds), but the engine's state is
  a function of what the reader is looking at. No budget covers the gesture.
* **The second level of the graph is tested on a shape the compiler never emits.** `resolve_range`
  binds range endpoints to `AxisId::Virtual` only; the range tests in `dag.rs` build
  `AxisId::Bound` endpoints, where a deleted line makes the endpoint unresolvable. Only
  `engine::tests::range_dependency_propagates_through_a_chain` walks the real path.
* **The graph pays for an interior mutability it no longer needs.** The memo of the evaluation
  pass is held behind a `RefCell` that results staged before write-back make redundant. It
  produces no wrong number; it is a cost nothing weighs. The walk is the
  other half, in `features/ambre-spec-trame-engine.md section 6`. Answered by the
  `A recompute bounded by what changed` Story (`ambre-roadmap.md` E6).
