# AMBRE -- SPEC: TRAME CRDT SCHEMA
**Type:** Schema (persistence format, one document per application)

> The persisted shape of a Trame workbook: every Loro container, its key, its value, and the
> granularity at which two peers race. It owns identity, keys, merge granularity and the convergence
> properties that follow from that shape. It owns no gesture, no permission and no event.

---

## 0. SCOPE, AND THE MENTION RULE

A schema decision is often justified by an action. A row identity survives a sort, a delete and a
reorder, and its `{peer}_{counter}` shape answers concurrent minting. So an action appears here as a
**cause**, never as a **rule**.

| Position | Actions | Why |
|---|---|---|
| Container table (section 3), hierarchy (section 4) | forbidden | pure format |
| Container note (section 5), `Rationale` of a decision (section 6) | allowed, as a cause | the reason is the action |
| An invariant statement (section 1) | forbidden when it binds an action | "a merge MUST be refused while a covered cell is non-empty" belongs to the cell-merges feature |

**Budgets**, each with the destination its overflow takes:

| Cap | Overflow goes to |
|---|---|
| 600 words of prose for the whole document, outside tables and lists | a table, or nothing |
| 40 words for a container note (section 5) | section 6, whose `Rationale` column is not capped |

---

## 1. INVARIANTS

Prefix `TRAME`, shared with `trame-engine`: one prefix, one numbering, no renumbering.
`TRAME-003`, `TRAME-010` and `TRAME-016` sit here because each states a property of the format,
not of the engine. `TRAME-221` and `TRAME-222` are the halves those last two hid, and each states
what two peers reach, not what one holds. `TRAME-242` states the rule section 2 leans on. Grammar
and status values are normative in `ambre-spec-template.md`.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-003` | `INV` | A row's or column's identity MUST be a `Uid` carried as the `LoroMovableList` element's **value**, never its position. | this spec section 2 | `ambre_trame::logic::document::sheet_index::tests::build_maps_positions_to_stable_ids`; `::apply_move_row_permutes_order_and_reindexes`; `::cell_key_is_fixed_length_and_stable` -- the index; `ambre_trame::logic::tests::group4::sort_range_formulas_follow_data` -- the one that walks a real move on the `LoroMovableList` and reads the cells back under their unchanged keys, which is the hazard section 6 rejects the slot id for | none | verified |
| `TRAME-242` | `INV` | One session MUST NOT mint two equal row, column or sheet ids. | this spec section 2 | `ambre_core::authorship::tests::an_id_counter_ends_at_the_top_and_crosses_the_wire_bare` -- the step past `u32::MAX` answers no counter; `ambre_trame::logic::tests::group2::a_spent_uid_counter_refuses_new_lines_and_overwrites_nothing` -- two rows, two uids; `ambre_trame::logic::tests::group3::a_spent_sheet_counter_refuses_the_next_sheet_and_overwrites_nothing` -- the sheet that holds the last id keeps its name | none | verified |
| `TRAME-010` | `INV` | Computed values MUST NOT enter the CRDT: a container MUST hold the raw text alone. | this spec section 3 | `ambre_trame::logic::tests::group12::a_computed_value_stays_out_of_the_document` -- the cells map holds each raw text alone, and no result appears anywhere in the document | none | verified |
| `TRAME-221` | `CONC` | Two peers that exchanged their whole history MUST show the same computed value, and a peer rebuilt from the converged snapshot MUST show it too. | this spec section 3 | `ambre_trame::logic::convergence_tests::two_peers_converge_under_interleaved_ops` -- a proptest over 256 interleavings, comparing the rendered text of both peers, then of a third peer imported from the converged snapshot; `logic::tests::group1::sum_over_plain_literals_survives_reseed` -- the worked example; `ambre_belt::trame_grid::tests::two_peers_typing_at_once_converge_on_both_screens` -- two users in two browsers, two edits crossing, the text and the status bar total read on both screens | none | verified |
| `TRAME-016` | `INV` | A cell's whole style MUST be one binary register, keyed by that cell's identity. | this spec section 3; architecture section 2.D | `ambre_trame::logic::convergence_tests::subset_style_edit_does_not_tear_a_whole_cell_rewrite` -- it goes red on a split register, because a partial patch racing a whole rewrite is what a second style container tears on; `logic::tests::group1::bold_stays_on_the_cell_not_the_selection` -- the key | none | verified |
| `TRAME-222` | `CONC` | Two concurrent restyles of one cell MUST converge on the whole style one of the two wrote, never a per-attribute blend. | this spec section 3; architecture section 2.D | `ambre_trame::logic::convergence_tests::concurrent_whole_cell_style_edits_do_not_blend_across_containers`; `::subset_style_edit_does_not_tear_a_whole_cell_rewrite` | none | verified |
| `TRAME-270` | `INV` | A uid that one axis list holds twice MUST read as one line, at the position of its element with the smallest element id. | this spec section 2; `features/ambre-spec-trame-rows-and-columns.md section 3` (`TRAME-261`) | `ambre_trame::logic::tests::group14::a_uid_pushed_twice_reads_as_one_line_at_its_smallest_element`; `ambre_trame::logic::document::axis::axes::tests::a_repeated_uid_reads_as_one_line_at_its_smallest_element`; `ambre_trame::logic::tests::group14::four_peers::a_sweep_that_drops_a_register_keeps_a_repeated_uid_one_line` -- a register dropped while the uid sits on two elements; `ambre_trame::logic::tests::group14::four_peers::every_reference_reads_its_live_element_or_ref` -- the four-peer proptest, 512 cases, driven through `TrameState` and the formula engine | none | verified |
| `TRAME-271` | `INV` | A derived uid MUST NOT repeat a uid derived after the same line in the history the deriving peer holds. | this spec section 2; `features/ambre-spec-trame-rows-and-columns.md section 3` (`TRAME-267`) | `ambre_trame::logic::tests::group14::no_uid_comes_back::a_derived_uid_never_repeats_one_derived_after_the_same_line` -- a proptest, 256 cases: first writes, deletes and moves on one peer, and no derived uid seen twice | none | verified |
| `TRAME-272` | `IO` | A document of schema version 1 MUST read under version 2 with every line at its position and every cell on its line. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-018`) | `ambre_trame::logic::tests::group14::a_version_1_document_reads_with_every_line_and_cell_in_place`; ci-gate -- `just fixtures-check`, run in the CI host job, migrates `fixtures/frozen/trame/formula_dag@v1-s1.ambre` and compares its dump with the live artifact (`FIXTURE-019`) | none | verified |
| `TRAME-275` | `INV` | Trame code outside the axis module MUST NOT reach an axis list except through the deduplicated axis view. | this spec section 5; `TRAME-270`; `features/ambre-spec-trame-rows-and-columns.md section 3` | type-level -- `ambre_trame::logic::document::AxisView` keeps its fields and its reader private to `model/axis.rs`, and two `compile_fail` doctests of that module show a read of a list and a struct literal refused outside it; ci-gate -- the rustc driver of `crates/ambre-primitives`, run by `just primitives` in the CI `lint` job, refuses an axis family variant and a raw list call once each path resolves, and an axis container name as a literal handed to the CRDT engine or held in a constant, in any Trame file outside `model/axis.rs` above its tests (`ambre_primitives::driver::rules::an_axis_list_under_a_rename_or_a_concat_is_refused_outside_the_axis_module`); `ambre_trame::logic::document::axis::axes::tests::a_delete_hides_every_element_and_a_move_moves_the_visible_one` | none | verified |
| `TRAME-025` | `INV` | A Trame document MUST carry `meta.schema_version`. | architecture section 2.D; this spec section 7; `ambre-spec-schema-version.md`, the protocol it obeys | `ambre_trame::logic::document::schema::tests::a_new_workbook_carries_the_current_version` -- `schema::stamp` writes the key inside the scaffolding commit of `from_doc`, alongside the implicit sheet, so a workbook carries it before any user edit | none | verified |
| `TRAME-302` | `INV` | A delete of a block of lines MUST write nothing but one register of `line_hidden_{sheet}`. | this spec section 3; `features/ambre-spec-trame-rows-and-columns.md section 3` | `ambre_trame::logic::tests::group16::a_block_delete_writes_one_register_and_nothing_else` -- it counts every map and the list before and after, then undoes | none | verified |
| `TRAME-306` | `IO` | A workbook of schema version 5 MUST NOT open in a build of version 4, which would show each line a register hides. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_4_build_refuses_a_workbook_that_hides_lines` -- the gate of a version-4 build, its registry of three steps, refuses the snapshot, and the version-5 build reads it with the lines hidden | none | verified |
| `TRAME-309` | `IO` | A document of schema version 5 MUST read under version 6 with every cell in place and every sheet on the default page format. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-018`) | `ambre_trame::logic::document::schema::tests::a_version_5_workbook_reads_on_the_default_page_setup` -- the page setup map stays empty after the migration; ci-gate -- `just fixtures-check`, run in the CI host job, migrates `fixtures/frozen/trame/formula_dag@v1-s5.ambre` and compares its dump with the live artifact (`FIXTURE-019`) | none | verified |
| `TRAME-310` | `IO` | A workbook of schema version 6 MUST NOT open in a build of version 5, which would print each sheet on A4 whatever page format it stores. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_5_build_refuses_a_workbook_that_stores_a_page_setup` -- the gate of a version-5 build, its registry of four steps, refuses the snapshot, and the version-6 build reads it with its paper and orientation | none | verified |
| `TRAME-311` | `IO` | A document of schema version 6 MUST read under version 7 with every cell in place and nothing frozen. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-018`) | `ambre_trame::logic::document::schema::tests::a_version_6_workbook_reads_with_nothing_frozen` -- the frozen pane map stays empty after the migration; ci-gate -- `just fixtures-check`, run in the CI host job, migrates `fixtures/frozen/trame/formula_dag@v1-s6.ambre` and compares its dump with the live artifact (`FIXTURE-019`) | none | verified |
| `TRAME-312` | `IO` | A workbook of schema version 7 MUST NOT open in a build of version 6, which would scroll each frozen row away. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_6_build_refuses_a_workbook_that_freezes_a_pane` -- the gate of a version-6 build, its registry of five steps, refuses the snapshot, and the version-7 build reads it with its pane | none | verified |
| `TRAME-324` | `IO` | A document of schema version 7 MUST read under version 8 with every cell style in place, a wrapped cell still wrapped. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-018`) | `ambre_trame::logic::document::schema::tests::a_version_7_workbook_reads_its_wraps_unchanged` -- the style register keeps its bytes across the migration, and the cell reads wrapped | none | verified |
| `TRAME-325` | `IO` | A workbook of schema version 8 MUST NOT open in a build of version 7, which cannot decode a clipped style. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_7_build_refuses_a_workbook_that_clips` -- the gate of a version-7 build, its registry of six steps, refuses the snapshot, and the version-8 build reads it with its clip | none | verified |
| `TRAME-328` | `IO` | A workbook of schema version 8 MUST read under version 9 with each cell that stores no alignment in the middle, as version 8 drew it. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-017`); `TRAME-326` | `ambre_trame::logic::document::schema::tests::a_version_8_workbook_keeps_its_unstyled_cells_in_the_middle` -- the migrated cell reads Middle, a bottom set there is stored and survives a reload, and a new workbook reads Bottom | none | verified |
| `TRAME-334` | `IO` | A workbook of schema version 9 MUST read under version 10 with every cell style in place, and each number grouped as version 9 drew it. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-017`); `TRAME-329` | `ambre_trame::logic::document::schema::tests::a_version_9_workbook_reads_its_styles_unchanged` -- a record one byte short decodes whole, its currency still grouped and its number still not; `ambre_trame::logic::document::schema_shape::each_migration_step_writes_what_its_version_froze` -- the step from 9 rewrites no record | none | verified |
| `TRAME-335` | `IO` | A workbook of schema version 10 MUST NOT open in a build of version 9, which would draw a grouped number ungrouped. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_9_build_refuses_a_workbook_that_groups` -- the gate of a version-9 build, its registry of eight steps, refuses the snapshot, and the version-10 build reads it with its grouping | none | verified |
| `TRAME-339` | `IO` | A style record of schema version 10 MUST read under version 11 with every field in place and no currency code. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` section 2 (`SCHEMA-017`, `SCHEMA-019`); `TRAME-338` | `ambre_trame::logic::document::schema::tests::a_version_10_record_reads_with_no_currency_code` -- a record one byte short decodes whole with no code, and its currency cell shows the pound of the `en-GB` locale; `ambre_trame::logic::document::schema_shape::each_migration_step_writes_what_its_version_froze` -- the step from 10 rewrites no record | none | verified |
| `TRAME-340` | `IO` | A workbook of schema version 11 MUST NOT open in a build of version 10, which would show the currency of the locale on a cell that keeps another. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_10_build_refuses_a_workbook_that_keeps_a_currency` -- the gate of a version-10 build, its registry of nine steps, refuses the snapshot, and the version-11 build reads it with its code | none | verified |
| `TRAME-351` | `IO` | A document of schema version 12 MUST read under version 13 with every cell in place and no comment. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-018`) | `ambre_trame::logic::document::schema::tests::a_version_12_workbook_reads_with_no_comment` -- the cell reads and no thread lists; `ambre_trame::logic::document::schema_shape::each_migration_step_writes_what_its_version_froze` -- the step from 12 rewrites nothing | none | verified |
| `TRAME-352` | `IO` | A workbook of schema version 13 MUST NOT open in a build of version 12, which would drop each comment on its next export. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_12_build_refuses_a_workbook_that_holds_a_comment` -- the gate of a version-12 build, its registry of eleven steps, refuses the snapshot, and the version-13 build reads it with its thread | none | verified |
| `TRAME-353` | `IO` | A document of schema version 13 MUST read under version 14 with every cell in place and no link. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-018`) | `ambre_trame::logic::document::schema::tests::a_version_13_workbook_reads_with_no_link` -- the cell reads its text and no link; `ambre_trame::logic::document::schema_shape::each_migration_step_writes_what_its_version_froze` -- the step from 13 rewrites nothing | none | verified |
| `TRAME-354` | `IO` | A workbook of schema version 14 MUST NOT open in a build of version 13, which would drop each link on its next export. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_13_build_refuses_a_workbook_that_holds_a_link` -- the gate of a version-13 build, its registry of twelve steps, refuses the snapshot, and the version-14 build reads it with its link | none | verified |
| `TRAME-355` | `IO` | A document of schema version 14 MUST read under version 15 with every cell in place and no validation. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-018`) | `ambre_trame::logic::document::schema::tests::a_version_14_workbook_reads_with_no_validation` -- the cell reads and no rule lists; `ambre_trame::logic::document::schema_shape::each_migration_step_writes_what_its_version_froze` -- the step from 14 rewrites nothing | none | verified |
| `TRAME-356` | `IO` | A workbook of schema version 15 MUST NOT open in a build of version 14, which would take in a write against each validation without a word. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_14_build_refuses_a_workbook_that_holds_a_validation` -- the gate of a version-14 build, its registry of thirteen steps, refuses the snapshot, and the version-15 build reads it with its rule | none | verified |
| `TRAME-362` | `IO` | A document of schema version 14 MUST read under version 15 with every cell in place and no conditional format. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-018`) | `ambre_trame::logic::document::schema::tests::a_version_14_workbook_reads_with_no_validation` -- the cell reads and no conditional format lists; `ambre_trame::logic::document::schema_shape::each_migration_step_writes_what_its_version_froze` -- the step from 14 rewrites nothing | none | verified |
| `TRAME-363` | `IO` | A workbook of schema version 15 MUST NOT open in a build of version 14, which would draw each cell without its conditional format. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_14_build_refuses_a_workbook_that_holds_a_conditional_format` -- the gate of a version-14 build, its registry of thirteen steps, refuses the snapshot, and the version-15 build reads it with its rule | none | verified |
| `TRAME-364` | `IO` | A document of schema version 15 MUST read under version 16 with every cell in place and no saved filter view. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-018`) | `ambre_trame::logic::document::schema::tests::a_version_15_workbook_reads_with_no_saved_view` -- the cell reads and no view lists; `ambre_trame::logic::document::schema_shape::each_migration_step_writes_what_its_version_froze` -- the step from 15 rewrites nothing | none | verified |
| `TRAME-365` | `IO` | A workbook of schema version 16 MUST NOT open in a build of version 15, which would drop each saved filter view on its next export. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_15_build_refuses_a_workbook_that_holds_a_saved_view` -- the gate of a version-15 build, its registry of fourteen steps, refuses the snapshot, and the version-16 build reads it with its view | none | verified |
| `TRAME-371` | `IO` | A document of schema version 16 MUST read under version 17 with each formula and each value as it was. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-018`) | `ambre_trame::logic::document::schema::tests::a_version_16_workbook_reads_its_formulas_as_they_were` -- a stored reference reads its cell; `ambre_trame::logic::document::schema_shape::each_migration_step_writes_what_its_version_froze` -- the step from 16 rewrites nothing | none | verified |
| `TRAME-372` | `IO` | A workbook of schema version 17 MUST NOT open in a build of version 16, which would show each anchored formula as an error and leave its ranges behind at the next line delete. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_16_build_refuses_a_workbook_of_anchored_formulas` -- the gate of a version-16 build, its registry of fifteen steps, refuses the snapshot, and the version-17 build reads it | none | verified |
| `TRAME-404` | `IO` | A document of schema version 17 MUST read under version 18 with each name on the cells it covered. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-018`); `TRAME-403` | `ambre_trame::logic::document::schema::tests::a_version_17_name_reads_its_cells_and_follows_them` -- a name with no sheet, and a text that names no cells; `ambre_trame::logic::document::schema_shape::each_migration_step_writes_what_its_version_froze` | none | verified |
| `TRAME-405` | `IO` | A workbook of schema version 18 MUST NOT open in a build of version 17, which would write into a protected range without a word. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_17_build_refuses_a_version_18_workbook` -- the gate of a version-17 build, its registry of sixteen steps | none | verified |
| `TRAME-415` | `IO` | A document of schema version 18 MUST read under version 19 with every cell in place and nothing over them. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-018`) | `ambre_trame::logic::document::schema::tests::a_version_18_workbook_reads_with_no_object`; `ambre_trame::logic::document::schema_shape::each_migration_step_writes_what_its_version_froze` -- the step from 18 rewrites nothing | none | verified |
| `TRAME-416` | `IO` | A workbook of schema version 19 MUST NOT open in a build of version 18, which would leave every chart out of its next export. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_18_build_refuses_a_version_19_workbook` -- the gate of a version-18 build, its registry of seventeen steps | none | verified |
| `TRAME-428` | `IO` | A document of schema version 19 MUST read under version 20 with every reply in place and none marked as corrected. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-018`) | `ambre_trame::logic::document::schema::tests::a_version_19_workbook_reads_with_no_correction`; `ambre_trame::logic::document::schema_shape::each_migration_step_writes_what_its_version_froze` | none | verified |
| `TRAME-429` | `IO` | A workbook of schema version 20 MUST NOT open in a build of version 19, which would show a corrected reply with no word of it. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_19_build_refuses_a_version_20_workbook` -- the gate of a version-19 build | none | verified |
| `TRAME-438` | `IO` | A document of schema version 20 MUST read under version 21 with every cell in place and no pivot table. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-018`) | `ambre_trame::logic::document::schema::tests::a_version_20_workbook_reads_with_no_pivot_table`; `ambre_trame::logic::document::schema_shape::each_migration_step_writes_what_its_version_froze` | none | verified |
| `TRAME-439` | `IO` | A workbook of schema version 21 MUST NOT open in a build of version 20, which would show a blank where a pivot table stands. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-008`) | `ambre_trame::logic::document::schema::tests::a_version_20_build_refuses_a_version_21_workbook` -- the gate of a version-20 build | none | verified |
| `TRAME-417` | `INV` | The corner of an object over the cells MUST follow its cell. When the line of that cell goes, the corner stands on the line that takes its place. | this spec section 5, `floating_{sheet}`, ruled by the owner on 2026-12-26 | `ambre_trame::logic::floating::tests::the_corner_follows_its_cell` -- an insert above, a delete of the line, and its undo | none | verified |
| `TRAME-418` | `INV` | The range of a chart MUST follow its cells through each edit of the lines and through a cut, as a reference of a formula does. | this spec section 5, `floating_{sheet}`; `TRAME-230`; `TRAME-391` | `ambre_trame::logic::floating::tests::the_range_follows_its_cells` -- an insert inside, a delete of the end, a delete of it all, and its undo; `ambre_trame::logic::floating::tests::a_cut_of_the_range_takes_the_chart_along` | none | verified |
| `TRAME-419` | `CONC` | An object whose corner names a line a peer deleted at the same moment MUST stand on both screens at the point it was written at. | this spec section 5, `floating_{sheet}` | `ambre_trame::logic::floating::tests::a_corner_on_a_line_a_peer_deleted_keeps_its_point`; `ambre_trame::logic::floating::convergence_tests::two_peers_draw_the_same_objects` -- a proptest, 192 programs of two peers over the objects, the lines and the cells | none | verified |
| `TRAME-420` | `INV` | An object of a kind this build does not know MUST keep every key it holds. | this spec section 5, `floating_{sheet}` | `ambre_trame::logic::floating::tests::a_kind_of_a_later_build_keeps_its_frame` -- it is moved, its payload stays, and no copy leaves its content behind | none | verified |
| `TRAME-407` | `INV` | A validation and a conditional format MUST follow their cells through an insert, a delete and a move of a line, and keep their rectangle through a sort. One with no line left goes. | this spec section 3; `TRAME-227`; `TRAME-230` | `ambre_trame::logic::following::tests::a_rule_follows_its_cells` -- each edit of a row and of a column, to a peer, then undone; `::a_rule_keeps_its_rectangle_through_a_sort`; `::a_rule_over_a_whole_column_stays_whole` | none | verified |
| `TRAME-409` | `IO` | A document of schema version 17 MUST read under version 18 with each validation and each conditional format on the cells it covered. | this spec section 7; `1-Foundations/ambre-spec-schema-version.md` (`SCHEMA-018`); `TRAME-407` | `ambre_trame::logic::document::schema::tests::a_version_17_rule_covers_its_cells_and_follows_them` -- a whole column, the source of a list, a rule whose first cell went, and bytes no build writes; `ambre_trame::logic::document::schema_shape::each_migration_step_writes_what_its_version_froze` | none | verified |
| `TRAME-410` | `CONC` | A rule or a protection whose two end lines two users delete at once MUST stay on the lines left between them, on every peer. | this spec section 3; `TRAME-407` | `ambre_trame::logic::following::tests::two_ends_deleted_at_once_leave_the_rows_between` -- then one more edit on each peer | none | verified |

* **Budget.** none: a format has no operation to budget. What loading one costs is legs 3 and 4 of
  `ambre-spec-budgets.md section 4`, and both are recorded there as unbudgeted.
* **Boundary.** none: `TRAME-010` keeps computed values out of the document, and the containers
  this table declares reach the relay as ciphertext alone (`ZK-001`).
* **Verification.** 51 `verified` on 2026-12-26, counted from the rows above. What holds is the
  shape a merge reads back. The identity a cell keeps, and the single register a style lives in. The
  key set a build writes, which a CI gate holds append-only. A computed value is looked for in the
  whole document, beside the raw text too.

---

## 2. IDENTITY

One identity type serves rows, columns and sheets.

* `Uid` is `{peer: PeerId, counter: IdCounter}`, rendered `"{peer:016x}_{counter:08x}"` -- 25
  characters.
* A uid is minted or derived. An insert, and a sheet, take a minted uid. A line that a write past
  the used range adds takes a derived uid (`features/ambre-spec-trame-rows-and-columns.md section 3`).
* In a minted uid, `peer` is the document `PeerID`; `counter` is a per-session monotonic counter.
* A derived uid is 96 bits of a hash, spelled the same way. A reader cannot tell the two forms
  apart, and needs not to. The generation its line before carries keeps it from repeating
  (`TRAME-271`).
* A derived line's list element spells `"{uid}#{element}"`, each half in the canonical spelling a
  reader holds to (`TRAME-248`). A minted line's element is the bare uid.
* A session mints each counter once, and past `u32::MAX` it mints no uid, so a uid never repeats
  (`TRAME-242`). What a write answers then is `TRAME-243`, in the engine feature.
* A cell key joins two halves with `:`: `"{row_element}:{col_element}"`, each half the spelling of
  the line's element. Two minted lines make the 51-character key of version 1. A derived half
  adds 26 characters (`features/ambre-spec-trame-rows-and-columns.md section 3`).
* A key or a line element reads back from that spelling alone. Another spelling of one uid
  would give it a second key, so a reader refuses it and says so (`TRAME-248`, in the engine
  feature). A stored formula writes its line uids in compact hex, a separate spelling its own
  parser reads.
* A `sheet_id` uses the same rendering, minted from the document `PeerID` and a sheet counter, an
  `IdCounter` too. The implicit first sheet is the constant `"s0"`.
* `crates/ambre-trame/src/logic/document/sheet_index.rs` holds the type and the parser.

Both halves of the shape are decisions, with their rejected alternatives in section 6.

---

## 3. CONTAINERS

`State` is `built` when the container exists in `crates/ambre-trame/src/`, `design` when this
schema declares it and no code writes it yet. `LWW` names the unit at which two concurrent writers
race: the last writer takes that whole unit.

| Container | Loro type | Key | Value | LWW unit | Owning feature document | State |
|---|---|---|---|---|---|---|
| `meta` | Map | `schema_version`, `locale` | `u32`, a BCP 47 tag | the key | -- (foundation; this spec section 7); `1-Foundations/ambre-spec-locale.md` for `locale` | built |
| `workbook` | Map | `name`, `author`, `created` | String | the key | **-- (none; section 5)** | design |
| `sheet_order` | MovableList | position | `sheet_id` | list order, no LWW | `trame-sheets` | built |
| `sheets` | Map | `sheet_id` | sheet name (String) | the sheet entry | `trame-sheets` | built |
| `rows_{sheet}` | MovableList | position | `row_uid` | list order, no LWW | `trame-rows-and-columns` | built |
| `cols_{sheet}` | MovableList | position | `col_uid` | list order, no LWW | `trame-rows-and-columns` | built |
| `cells_{sheet}` | Map | `"{row_element}:{col_element}"` | raw text (String) | the cell | `trame-cell-editing` | built |
| `cellstyle_{sheet}` | Map | `"{row_element}:{col_element}"` | `Binary(postcard(StyleRecord))` | the whole cell style | `trame-cell-styles` | built |
| `merges_{sheet}` | Map | master `"{row_element}:{col_element}"` | bottom-right `"{row_element}:{col_element}"` | the merge | `trame-cell-merges` | built |
| `col_widths_{sheet}` | Map | `col_uid` | width in px (`f64`) | the column | `trame-resize` | built |
| `row_heights_{sheet}` | Map | `row_uid` | height in px (`f64`) | the row | `trame-resize` | built |
| `line_gen_{sheet}` | Map | `"{uid}:{generation:08x}"`; the axis root of an empty axis spells `rows` or `cols` in place of the uid | `true` | the key | `trame-rows-and-columns` | built |
| `line_hidden_{sheet}` | Map | `"{axis}:{peer:016x}:{first element}"`, the axis spelled `rows` or `cols` | `Binary`: the spelling of each element the register hides, one per line, in list order | the register | `trame-rows-and-columns` | built |
| `filters_{sheet}` | Map | `active` | `Binary(postcard(FilterRecord))` | the whole filter | `trame-shared-filter` | built |
| `filter_hidden_{sheet}` | Map | `row_uid` | `true` | the row | `trame-shared-filter` | built |
| `named_ranges` | Map | range name | a reference in the stored form of a formula, its sheet and lines by id (String) | the name | `trame-named-ranges` | built |
| `hidden_sheets` | Map | `sheet_id` | `true` | the sheet entry | `trame-sheets` | built |
| `defaults` | Map | `v_align` | the vertical alignment of a cell that stores none, the byte of its variant (`i64`); absent reads Bottom | the key | `trame-cell-styles` | built |
| `styles` | Map | `style_id` | style attribute map | the style entry | `trame-cell-styles` | design |
| `media` | Map | media address, keyed by the document key | `{dims, anchor, mime}` | the media entry | -- (foundation media flow) | design |
| `cond_formats_{sheet}` | Map | the rule's minted id | `Binary(postcard(CondFormatRecord))`: the range it covers, the priority, the predicate, the style | the whole rule | `trame-cell-styles` | built |
| `filter_views_{sheet}` | Map | the view's minted id | `Binary(postcard(FilterViewRecord))`: the name, the stable id of the column it tests, the condition | the whole view | `trame-shared-filter` | built |
| `validations_{sheet}` | Map | the rule's minted id | `Binary(postcard(ValidationRecord))`: the range it covers, the predicate, what a failure does, the message | the whole rule | `trame-cell-editing` | built |
| `protections_{sheet}` | Map | the protection's minted id | `Binary(postcard(ProtectionRecord))`: the range as a stored reference, the author, the users allowed beside them, the reason | the whole protection | `trame-cell-editing` | built |
| `floating_{sheet}` | Map | the object's minted id | one map per object: the keys of the table below, and for a chart its settings (`1-Foundations/ambre-spec-charts.md` section 3) | the key of the object map | `trame-cell-rendering` | built |
| `pivots_{sheet}` | Map | the table's minted id | one map per table: the keys of the table below | the key of the table map | `trame-pivot-tables` | built |
| `page_setup_{sheet}` | Map | `paper`, `orientation`, `margin_top_mm`, `margin_right_mm`, `margin_bottom_mm`, `margin_left_mm` | a word for the first two, millimetres (`f64`) for the margins | the key | `trame-pdf-export` | built |
| `frozen_{sheet}` | Map | `rows`, `cols` | the count of leading lines frozen (`i64`) | the key | `trame-grid-viewport` | built |
| `comments_{sheet}` | Map | thread id | one thread map: `anchor` (the cell key, String), `resolved` (`bool`), `replies` (List of reply maps: `author`, `user_id`, `created_at`, `edited_at` once corrected, `text` as Text) | the key of the thread map; list order for the replies | `trame-cell-comments` | built |
| `links_{sheet}` | Map | `"{row_element}:{col_element}"` | the address of the cell's link (String) | the cell | `trame-cell-links` | built |

**The keys of one object** of `floating_{sheet}`. The first six are of every kind.

| Key | Holds | When it is absent |
|---|---|---|
| `kind` | a word: `chart` or `picture` | a frame, with nothing in it |
| `anchor` | `Binary(postcard(Corner))`: the corner cell by its lines, the inset, and the point it stood at | the first cell |
| `size` | `Binary(postcard)`: the width and the height | 480 by 290 px |
| `stack` | its place from the back to the front (`f64`) | 0; equal ones stand by id |
| `description` | the text a screen reader hears (String) | the text Ambre builds |
| `tie` | `sizes` or `fixed`, as a file of Excel ties it to its cells | it moves with its corner |
| `range` | of a chart, the range it reads, a `FollowingRange` that names its sheet | the chart asks for a range |
| `series_in`, `series_names`, `place_names` | of a chart, the lines that are series, and what the ends hold | columns, and names on both ends |
| `series_order` | of a chart, the uid of each line, in the order of the user | the order of the range |
| `series` | of a chart, a Map keyed `"{line uid}/{setting}"` | each default |
| `solid` | of a chart, `Binary(postcard(Solid))`, the 3D settings of its file | a flat chart |
| `media` | of a picture, the address of its file (String) | a frame that says it has no picture |

**The keys of one pivot table** of `pivots_{sheet}`.

| Key | Holds | When it is absent |
|---|---|---|
| `source` | the range it reads, a `FollowingRange` that names its sheet | the table asks for a range |
| `grows` | whether the rows filled just under the range count (`bool`) | they do not |
| `corner` | `Binary(postcard(Corner))`: its first cell by its lines, and the cell it stood at | the table shows nowhere |
| `fields` | a Map keyed `"{column uid}/{part}"`, each value `Binary(postcard(FieldRecord))`: the area, the rank in it, the order | no field |
| `values` | a Map keyed by a minted id, each value `Binary(postcard(ValueRecord))`: the column, the figure, the share, the rank | no figure |
| `filters` | a Map keyed `"{column uid}/{label}"`, `true` for a label left out. A label is its kind, then its text: `n` a number by its bits, `t` a folded text, `b` a truth value, `e` an error, `-` the empty one | every label shows |
| `totals` | whether the totals show (`bool`) | they do |

**Absence is a value.** No key in `cellstyle_{sheet}` means the grid default style; no key in
`col_widths_{sheet}` means `COL_WIDTH`; an empty `filters_{sheet}` means no filter. No
container carries a "cleared" marker.

---

## 4. HIERARCHY

* `LoroDoc` root
  * `meta`
  * `workbook`
  * `sheet_order`
  * `sheets`
  * `named_ranges`
  * `hidden_sheets`
  * `styles`
  * `media`
  * per sheet, named by `sheet_id`:
    * `rows_{sheet}`, `cols_{sheet}`, `line_gen_{sheet}`, `line_hidden_{sheet}` -- the axes
    * `cells_{sheet}`, `cellstyle_{sheet}`, `merges_{sheet}` -- the grid content
    * `col_widths_{sheet}`, `row_heights_{sheet}` -- the metrics
    * `filters_{sheet}`, `filter_hidden_{sheet}`, `filter_views_{sheet}`, `cond_formats_{sheet}`,
      `validations_{sheet}`, `protections_{sheet}`, `page_setup_{sheet}` -- the data tools
    * `frozen_{sheet}` -- the view the sheet carries
    * `comments_{sheet}` -- the threads anchored to its cells
    * `links_{sheet}` -- the address of each linked cell
    * `floating_{sheet}` -- the charts and the pictures over the cells
    * `pivots_{sheet}` -- the pivot tables that open on the sheet

---

## 5. CONTAINER NOTES

Only where a schema decision needs a reason. 40 words each.

* **`workbook`.** Declared, unwritten, owned by no feature document. A workbook name is not a sheet,
  so `trame-sheets` does not claim it. No rule says what a peer reads when the three keys are
  absent.
* **`sheet_order`.** The implicit sheet `"s0"` is never pushed: two fresh peers would each push it
  and converge to a duplicate tab. It is the implicit first entry, and explicit sheets append after
  it.
* **`sheets`.** The name is stored flat. The `{name: LoroText, hidden, tab_color}` sub-map is
  declared and unbuilt; `LoroText` on the name makes two concurrent renames merge per character
  rather than race whole.
* **`hidden_sheets`.** Kept out of `sheets`, so a hidden flag races apart from a rename and the
  flat name keeps its layout. Written by an Excel import (`TRAME-IO-015`) and by a hide
  (`TRAME-344`); the tab strip leaves out each sheet it holds.
* **`rows_{sheet}`, `cols_{sheet}`.** A derived line's element is `"{uid}#{element}"`. Two peers
  deriving one line push two elements. The smallest element id is the line. No write removes the
  other, since a reference may name it (`TRAME-270`). One module owns both lists (`TRAME-275`).
* **`line_gen_{sheet}`.** A grow-only set: two peers adding one key merge into one. A derivation
  drops the key below the one it adds, and a delete purges its line's keys (`TRAME-276`).
* **`line_hidden_{sheet}`.** A block delete writes one register, its undo deletes it, and a sweep
  removes it with its lines (`TRAME-302`). The key names the hiding session, so no two writers
  race on one key. The axis module alone reaches it (`TRAME-275`).
* **`cells_{sheet}`.** The raw text is stored flat. The `{v, t, s}` sub-map is declared and unbuilt;
  the `s` indirection into `styles` is a deduplication, deferred behind a benchmark.
* **`cellstyle_{sheet}`.** One register per cell, not one per attribute: a fan-out lets a colour
  update racing a border update converge half-applied. `postcard` decodes the blob whole, so a
  layout change is a schema change (`SCHEMA-018`).
* **`merges_{sheet}`.** Keyed by the master corner, so a merge follows its cells through an insert
  or a delete of a line above it.
* **`filters_{sheet}`.** One register holds the definition whole, as `cellstyle_{sheet}` does. Two
  peers filtering at the same moment race exactly once, so the winner is one writer's, never a field
  blend (`TRAME-FEAT-025`).
* **`filter_hidden_{sheet}`.** Kept out of `rows_{sheet}` so a hidden flag never disturbs the order
  list, and keyed by `row_uid` so it follows the data through a sort.
* **`cond_formats_{sheet}`.** Keyed by a minted id, not by a cell: two rules may cover one cell, and
  each draws in its priority. One register holds the rule whole, so two authors race once.
* **`filter_views_{sheet}`.** Keyed by a minted id: two views may test one column. One register
  holds the view whole, so a rename and a delete race once. Which view a user has open is never
  stored: it is that user's alone (`TRAME-FEAT-014`).
* **`validations_{sheet}`.** Keyed by a minted id: a sort or a delete takes the first cell away from
  the rule. A key of version 17 is the key of a cell, and names nothing more.
* **A range that follows its cells.** A name, a protection, a validation, a conditional format and
  the source of a list store one form. `FollowingRange` (`logic/following.rs`) holds the reference
  of a formula, each corner named by its lines (`TRAME-407`, `TRAME-410`).
* **`floating_{sheet}`.** Charts and pictures share a corner, a size and a stack. One key per setting, so
  two changed at once both land. The corner names its lines (`TRAME-417`), and a point for the line a
  peer deletes (`TRAME-419`).
* **`pivots_{sheet}`.** The settings alone (`PIVOT-001`). A field is keyed by its column and its part, so
  two peers who place one column leave it in one area.
* **`media`.** The entry holds the content hash and the placement, never the pixels. The bytes travel
  the shared media flow of `architecture section 2.D`, so a peer resolves a hash without the document
  carrying it.
* **`frozen_{sheet}`.** One key per axis, so two axes set at once both land (`TRAME-UI-191`). A
  count, not a line uid: an insert above the edge keeps the band size, as a spreadsheet does.
* **`page_setup_{sheet}`.** Persisted state, not an export parameter (`TRAME-IO-022`). One key per
  field, so two fields set at once both land (`TRAME-IO-086`). `orientation` is a field, never derived
  from the paper. An absent key is its field's default.
* **`comments_{sheet}`.** The anchor is the cell key, so a thread follows its cell through a sort.
  A key no line places is a thread without a cell. The reply map is Prose's, under one author rule
  (`AUTHOR-039`).
* **`links_{sheet}`.** Kept out of `cells_{sheet}`, so the text and the address of a cell race
  apart. Keyed by the cell key, so a link follows its cell, and a line purge takes it with the
  cell. An address is untrusted.

---

## 6. REJECTED ALTERNATIVES

A comment keys on the move-invariant cell key, `comments_{sheet}`, so it follows its cell through a
sort and a reorder. A delete of a bound line leaves it without a cell, under the Prose model
(`4-Prose/features/ambre-spec-prose-comments.md`).

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A minted `Uid` carried as the element value | a positional `R{row}C{col}` key | inserting a row at position 5 invalidates every key below it, O(n) CRDT operations against one |
| A minted `Uid` carried as the element value | the Loro slot id (`ListItemId`) | `LoroMovableList::mov` **reassigns the moved element's op id**, so every cell keyed by that slot is orphaned on the first reorder. This reverses the earlier "Loro already gives stable ids, a uid is redundant" call: it holds for insert and delete, never for `mov` |
| A minted `Uid` carried as the element value | sorting by rewriting cell contents into fixed slots | the workaround for the slot id: O(cells) instead of O(rows), every moved cell replicates and lands on the undo stack, and an id-bound reference stays pinned to the overwritten slot |
| A rule holds a range whose corners name their lines | its first cell, and an extent counted from it | a delete of the first row took the rule away, over a whole column too, and a row inserted inside left the last one out (`TRAME-407`) |
| A derived uid for a line a write adds, a minted one for an insert | a minted uid for every line | two peers writing at once in one new line add two lines, and one value moves a row down on both screens (`TRAME-261`) |
| A derived uid for a line a write adds, a minted one for an insert | a derived uid for every line, an insert included | two peers inserting at one position mean two lines (`TRAME-091`); one derived uid would make them one |
| `{peer:016x}_{counter:08x}`, fixed width, `:` between the halves | `{client_hex}{counter_hex}` with no separator | ambiguous: without a separator the two fixed-width halves cannot be told apart once either widens |
| `{peer:016x}_{counter:08x}`, fixed width, `:` between the halves | a document-global monotonic counter | one LWW collision per concurrent insert. Two peers minting concurrently draw a distinct `peer` instead, so identity needs no coordination |
| A dense axis over the used range | sparse run-length rows with a shared `gap_before` counter and an order-statistic tree | **not convergent:** two concurrent inserts splitting the same gap both `set` the shared counter, LWW keeps one, and the absolute numbering of every following row corrupts identically on all replicas. The tree speeds the query, not the hazard; the materialization cap bounds the memory the sparse model aimed at |
| One binary register for a whole cell style | one register per attribute (the old `format_` / `style_` / `fgcolor_` fan-out) | cheap only with a server that orders content; on a blind relay, per-register LWW has no cross-register atomicity, so a whole-cell edit tears (border presence against border colour) and a colour-only or font-only cell was lost on reload. A finer model, if ever justified, is a nested per-cell map, never a flat fan-out |
| Raw text only, never a computed value | storing the computed value beside the raw text | it is derived from the raw text, so replicating it costs bandwidth and can disagree with a peer's own recompute |
| A shared `styles` dictionary, declared and deferred | building the `s` indirection now | a lookup paid before its benchmark: deduplication is a size optimization and the size is unmeasured |
| One binary register for the whole filter definition | five flat keys, or a nested `active` sub-map | the fields race one by one and converge torn (`TRAME-FEAT-025`); one register holds column and kind together, so the winner is one writer's whole filter |
| A container name as the primary key | a numeric container id | one more indirection, no new information: `merges_{sheet}` is already unique, stable, meaningful and verbatim in the code |
| One family of objects over the cells, each with its kind | a family for charts and one for pictures | the stack would span two maps, and the picture would need a schema step of its own (`TRAME-420`) |
| The corner of an object names its cell by its lines | a point on the sheet | a row inserted above the chart would leave it over other cells |
| The corner past the used range keeps a number | the lines written up to the corner | a chart below the data would add empty rows to the sheet, and to each file it leaves in |
| A comment anchored to the cell key | a positional `R{row}C{col}` anchor | every insert above the note re-points it, the same failure the row uid exists to answer |
| A comment anchored to the cell key | a Trame-private orphan model | one gesture, two behaviours across the suite, and two rules to keep in step |

---

## 7. FORMAT DUTIES

| Duty | Rule | Where |
|---|---|---|
| Version | root `meta`, key `schema_version` (`u32`); absent means 0 | architecture section 2.D; `TRAME-025` |
| Read | equal proceeds, older migrates, newer is refused whole (`SchemaError::DocumentTooNew`), read in a scratch document so a refusal writes nothing | architecture section 2.D; `ambre-spec-schema-version.md section 2` |
| Migration | the registry lives in `ambre-trame` (`logic/schema.rs`), one row per bump; the foundation owns the protocol, never the semantics. Version 1 is the first layout. The row from 1 to 2 stamps the register and rewrites nothing, and so do the rows from 2 to 3, from 3 to 4, from 4 to 5, from 5 to 6, from 6 to 7, from 7 to 8, from 9 to 10, from 10 to 11, from 12 to 13, from 13 to 14, from 14 to 15, from 15 to 16, from 16 to 17, from 18 to 19, from 19 to 20 and from 20 to 21. The row from 17 to 18 binds each name, each validation and each conditional format to its lines | architecture section 2.D; `SCHEMA-010` |
| Bump | a key, a value type or the meaning of a value changes: `SCHEMA_VERSION` rises and one named fixture is frozen in the same commit | `SCHEMA-018`; `ambre-spec-schema-version.md` `SCHEMA-017`; `ambre-spec-fixtures.md section 2` |
| Bump to version 21 | one per-sheet family, `pivots_{sheet}`, the settings of the pivot tables. An absent map holds none, so the migration from 20 stamps the register and rewrites nothing (`TRAME-438`). A version-20 reader would show a blank where a table stands, and a formula over it would read zero. So the version rises, and a build of version 20 refuses the workbook (`TRAME-439`). `formula_dag@v1-s20` is frozen in the commit that bumps. The kind `picture` and its key `media`, reserved since version 19, are written under version 21 too: no release binds the section yet (`SCHEMA-019`), and an older build keeps the object as a frame (`TRAME-420`) | `PIVOT-001`; `SCHEMA-018` |
| Bump to version 20 | one key of a reply, `edited_at`, the writer's clock at the last correction (`TRAME-FEAT-109`). An absent key means that nobody corrected it, so the migration from 19 stamps the register and rewrites nothing (`TRAME-428`). A version-19 reader would show the new text as the first one. So the version rises, and a build of version 19 refuses the workbook (`TRAME-429`). `formula_dag@v1-s19` is frozen in the commit that bumps | `TRAME-FEAT-108`; `SCHEMA-018` |
| Bump to version 19 | one per-sheet family, `floating_{sheet}`, the objects over the cells: charts now, and pictures under the reserved kind (`TRAME-420`). An absent map holds none, so the migration from 18 stamps the register and rewrites nothing (`TRAME-415`). A version-18 reader would leave each chart out of its next export without a word. So the version rises, and a build of version 18 refuses the workbook (`TRAME-416`). `formula_dag@v1-s18` is frozen in the commit that bumps | `CHART-002`; `SCHEMA-018` |
| Bump to version 18 | four changes. One per-sheet family, `protections_{sheet}`, the protected ranges (`trame-cell-editing`). The value of a name, which held positions and now names its lines (`TRAME-403`): the migration from 17 writes the lines each name covers at that moment, in the order of the names, and leaves a text that names no cells as it is (`TRAME-404`). The range of a validation and of a conditional format, which was a first cell and an extent and is now a range that follows its cells (`TRAME-407`): the same step writes the range each one covers, and drops a rule whose first cell went, which version 17 shows nowhere (`TRAME-409`). Seven predicates of a conditional format, the colours by value and the ranks, which no command writes yet. A version-17 reader would write into a protected range without a word, and read each name as undefined. So the version rises, and a build of version 17 refuses the workbook (`TRAME-405`). `formula_dag@v1-s17` is frozen in the commit that bumps | `TRAME-FEAT-048`; `TRAME-403`; `SCHEMA-018` |
| Bump to version 17 | one sign of the stored formula, the `$` before the line it anchors (`features/ambre-spec-trame-formula-engine.md section 3`). A version-16 build read no `$`, so no formula it stored holds one that computed, and the migration from 16 stamps the register and rewrites nothing (`TRAME-371`). A `=$A$1` typed under version 16 was kept as typed and showed an error: it computes under 17. A version-16 reader would show each anchored formula as an error, and skip it when a delete or a sort moves its range. So the version rises, and a build of version 16 refuses the workbook (`TRAME-372`). `formula_dag@v1-s16` is frozen in the commit that bumps | `TRAME-370`; `SCHEMA-018` |
| Bump to version 16 | one per-sheet family, `filter_views_{sheet}`, the filter views the workbook keeps (`trame-shared-filter`). A view lived in one session before, and an absent map holds none, so the migration from 15 stamps the register and rewrites nothing (`TRAME-364`). A version-15 reader would drop each view on its next export, so the version rises, and a build of version 15 refuses the workbook (`TRAME-365`). `formula_dag@v1-s15` is frozen in the commit that bumps | `TRAME-FEAT-090`; `SCHEMA-018` |
| Bump to version 15 | two per-sheet families, `validations_{sheet}`, the data validations of the sheet (`trame-cell-editing`), and `cond_formats_{sheet}`, its conditional formats (`trame-cell-styles`). An absent map holds no rule, so the migration from 14 stamps the register and rewrites nothing (`TRAME-355`, `TRAME-362`). A version-14 reader would take in a write against each validation without a word, and draw each cell without its format. It would drop each rule on its next export. So the version rises, and a build of version 14 refuses the workbook (`TRAME-356`, `TRAME-363`). `formula_dag@v1-s14` is frozen in the commit that bumps | `TRAME-FEAT-020`; `TRAME-FEAT-018`; `SCHEMA-018` |
| Bump to version 14 | one per-sheet family, `links_{sheet}`, the address of each cell's link apart from its text (`trame-cell-links`). An absent map holds no link, so the migration from 13 stamps the register and rewrites nothing (`TRAME-353`). A version-13 reader would drop each link on its next export, so the version rises, and a build of version 13 refuses the workbook (`TRAME-354`) | `TRAME-FEAT-070`; `SCHEMA-018` |
| Bump to version 13 | one per-sheet family, `comments_{sheet}`, the threads anchored to the cells (`trame-cell-comments`). An absent map holds no comment, so the migration from 12 stamps the register and rewrites nothing (`TRAME-351`). A version-12 reader would drop each comment on its next export, so the version rises, and a build of version 12 refuses the workbook (`TRAME-352`). `formula_dag@v1-s12` is frozen in the commit that bumps | `TRAME-FEAT-051`; `SCHEMA-018` |
| Bump to version 12 | the meaning of a plain text: one that opens with the quote prefix, an apostrophe, reads as the text after it, a text that never runs (`TRAME-IO-110`). A version-11 text that opened with an apostrophe showed it, so the migration from 11 writes a second one before it, and each cell shows what it showed. A formula and a verbatim Excel formula keep their bytes. A version-11 reader would show the prefix, so the version rises, and a build of version 11 refuses the workbook | `TRAME-IO-110`; `SCHEMA-017` |
| Bump to version 11 | one field of the cell style register, the ISO 4217 code of a currency, written last (`TRAME-338`). A version-10 record is the version-11 record of the same style without its last byte, the zero of an absent code. The reader pads such a record and reads no code, which shows the currency of the workbook's locale (`TRAME-339`). No peer holds a document of version 10 before the first release (`ambre-spec-schema-version.md` section 2), so the migration from 10 stamps the register and rewrites nothing. A version-10 reader drops the byte and shows the currency of the locale, so the version rises, and a build of version 10 refuses the workbook (`TRAME-340`). `formula_dag@v1-s10` is frozen in the commit that bumps | `TRAME-338`; `SCHEMA-017` |
| Bump to version 10 | one field of the cell style register, the grouping, written last (`TRAME-329`). A version-9 record is the version-10 record of the same style without its last byte, the zero of an absent grouping. The reader pads such a record and reads no grouping, the family default version 9 drew, so the migration from 9 stamps the register and rewrites nothing (`TRAME-334`). A record a version-9 peer writes live reads the same way. A version-9 reader drops the byte and draws a grouped number ungrouped, so the version rises, and a build of version 9 refuses the workbook (`TRAME-335`). `formula_dag@v1-s9` is frozen in the commit that bumps | `TRAME-329`; `SCHEMA-017` |
| Bump to version 9 | one key, `defaults.v_align`, the vertical alignment of a cell that stores none. A new workbook writes none and reads Bottom (`TRAME-326`). The migration from 8 writes Middle, so every cell of an older workbook keeps the place it showed, and a stored alignment keeps its byte (`TRAME-328`). A version-8 reader would draw a stored Bottom of an older workbook in the middle, so the version rises. `formula_dag@v1-s8` is frozen in the commit that bumps | `TRAME-326`; `SCHEMA-017` |
| Bump to version 8 | one value of the cell style register, the clip, the third wrapping (`TRAME-UI-211`). Overflow and wrap keep their byte, so the migration from 7 stamps the register and rewrites nothing (`TRAME-324`). A version-7 reader cannot decode a clipped style, so the version rises, and a build of version 7 refuses the workbook (`TRAME-325`). `formula_dag@v1-s7` is frozen in the commit that bumps | `TRAME-UI-211`; `SCHEMA-009` |
| Bump to version 7 | one per-sheet family, `frozen_{sheet}`, the rows and columns that stay on screen (`TRAME-UI-029`). An absent map freezes nothing, so the migration from 6 stamps the register and rewrites nothing (`TRAME-311`). A version-6 reader would scroll each frozen row away and export it unfrozen, so the version rises, and a build of version 6 refuses the workbook (`TRAME-312`). `formula_dag@v1-s6` is frozen in the commit that bumps | `TRAME-UI-029`; `SCHEMA-018` |
| Bump to version 6 | one per-sheet family, `page_setup_{sheet}`, the page format a PDF export prints on (`TRAME-IO-022`). An absent map reads as the default format, so the migration from 5 stamps the register and rewrites nothing (`TRAME-309`). A version-5 reader would print every sheet on A4, so the version rises, and a build of version 5 refuses the workbook (`TRAME-310`). `formula_dag@v1-s5` is frozen in the commit that bumps | `TRAME-IO-022`; `SCHEMA-018` |
| Bump to version 5 | one key, `line_hidden_{sheet}`, the registers a block delete hides its lines under (`TRAME-302`). An absent map reads as no hidden line, so the migration from 4 stamps the register and rewrites nothing. A version-4 reader would show each hidden line, so the version rises, and a build of version 4 refuses the workbook (`TRAME-306`). `formula_dag@v1-s4` is frozen in the commit that bumps | `TRAME-302`; `SCHEMA-018` |
| Bump to version 4 | one key, `hidden_sheets`, the sheets whose tab the strip leaves out (`TRAME-IO-015`). An absent map reads as no hidden sheet, so the migration from 3 stamps the register and rewrites nothing. A version-3 reader would show a hidden sheet, so the version rises. `formula_dag@v1-s3` is frozen in the commit that bumps | `TRAME-IO-015`; `SCHEMA-018` |
| Bump to version 3 | one key, `meta.locale`, the workbook's language (`ambre-spec-locale.md`). An absent key reads as no locale, so the migration from 2 stamps the register and rewrites nothing. `formula_dag@v1-s2` is frozen in the commit that bumps | `LOCALE-001`; `SCHEMA-018` |
| Bump to version 2 | four changes. A cell, style or merge key spells each line's element, so a cell follows its element through a delete (`TRAME-265`). `line_gen_{sheet}` is a new key. A uid listed twice changes its meaning: a version-1 reader would show the line twice. A derived element spells `"{uid}#{element}"`, which a version-1 reader refuses (`TRAME-248`). The migration from 1 rewrites nothing: a version-1 element is a bare minted uid, and its element id is that uid. A version-1 cell key therefore names its elements already. A version-1 reference carries no element id and binds to that element, which no derived uid can equal. A version-1 fixture is frozen in the commit that bumps |
| Unknown field | `postcard` decodes a blob whole and tolerates none, so a `StyleRecord` written by a newer client is skipped -- no longer silently: the reseed raises one warning per import (`SCHEMA-003`) | architecture section 2.D |
| Size, axes | the used range grows by at most 10 000 lines per write, and holds at most 1 000 columns | `features/ambre-spec-trame-rows-and-columns.md` |
| Size, keys | a cell key is 51 bytes on two minted lines, and up to 103 on two derived ones; a uid is 25; a 100 000-row axis is 2.5 MB of element values alone. A generation key is 34 bytes, and the record keeps about one per line that has derived a line after it. A derived element is 51 bytes, and a reference to it carries up to 26 more | this spec section 2 |
| Deltas | a remote delta carries no version and applies blind; mixed-version live editing is bounded, not solved. A version-4 peer already in a live session shows each line a version-5 peer hides, until it reopens the workbook and refuses it | architecture section 2.D; `TRAME-306` |

---

## 8. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| When a merge is refused, what an unmerge restores | the cell-merges feature |
| That a sort is a permutation and a range stays a positional block | the sort feature; `TRAME-004`, `TRAME-005` |
| When a reference becomes `#REF!` | the formula engine; `TRAME-007`, `TRAME-008` |
| That one command is one undo item | the engine; `TRAME-017` |
| That a document newer than the binary is refused whole | `ambre-spec-schema-version.md`; `SCHEMA-008` |
| Who may write, and what the server enforces | architecture section 2.D; `ambre-spec-server.md` |
