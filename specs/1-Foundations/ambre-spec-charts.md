# AMBRE -- FEATURE: CHARTS

**Type:** Horizontal (framework)

> A user turns figures into a drawing: columns of sales, a line of measures, a pie of shares. This
> document owns what a chart is, how it is drawn and what a file keeps of it. The sheet and the board
> each own how a user makes one and where it stands.

---

## 1. CONTRACT

The only mandatory read. Grammar and status values are normative in `ambre-spec-template.md`. The
prefix is `CHART`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHART-001` | `INV` | The definition of a chart, its scales and its painter MUST live in one crate that reaches no CRDT, no GPU and no application. | this spec section 3; section 5 | ci-gate -- `just primitives` reads the graph cargo resolves and refuses a crate the charts link that reaches one (`ambre_primitives::boundaries::tests::the_charts_reaching_a_crdt_or_an_application_are_refused`) | none | verified |
| `CHART-002` | `INV` | A chart over a sheet MUST store the range it reads, and never a value of it. | this spec section 3; section 5 | `ambre_trame::logic::floating::tests::a_chart_stores_its_range_and_no_value` | none | verified |
| `CHART-003` | `INV` | A chart on a board MUST store its own values. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_toile::logic::state::charts::tests::a_chart_shows_the_values_it_was_born_with` | none | verified |
| `CHART-004` | `INV` | Each setting of a chart MUST have its own key. | this spec section 3; `TOILE-018` | `ambre_trame::logic::floating::tests::each_setting_has_its_own_key` -- in the document of a sheet; `ambre_chart::setting::tests::each_setting_reads_back_from_its_own_key` -- every setting of a chart and of a series; `ambre_chart::setting::tests::a_default_stores_nothing`; `ambre_chart::setting::tests::a_value_no_build_writes_is_no_setting`; `ambre_toile::logic::document::chart::tests::a_default_stores_no_key` -- in the document of a board; `ambre_toile::logic::document::chart::tests::a_value_no_build_writes_reads_as_the_default` | none | verified |
| `CHART-005` | `CONC` | Two peers that change two settings of one chart at once MUST both keep their change. | this spec section 3; section 2, row 1 | `ambre_trame::logic::floating::tests::two_settings_at_once_are_both_kept`; `ambre_trame::logic::floating::convergence_tests::two_peers_draw_the_same_objects`; `ambre_toile::logic::state::charts::tests::two_settings_changed_at_once_both_stay`; `ambre_toile::logic::state::charts::tests::properties::two_people_on_one_chart_end_on_one_chart` -- a proptest, two peers on a board, edits, undos and redos | none | verified |
| `CHART-006` | `CONC` | A chart one peer deletes while another edits it MUST be gone on both. | this spec section 3; section 2, row 2 | `ambre_trame::logic::floating::tests::a_chart_deleted_while_edited_is_gone_on_both` | none | verified |
| `CHART-007` | `OBS` | A chart MUST draw as the kind it stores: columns, bars, lines, area, pie, doughnut, scatter or combined. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_chart::paint::tests::each_kind_draws_its_marks`; `ambre_chart::paint::tests::a_column_is_as_tall_as_its_value` | none | verified |
| `CHART-008` | `OBS` | A stacked bar MUST start where the values of its sign before it end. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_chart::reduce::tests::a_stacked_column_starts_where_its_side_ends`; `ambre_chart::paint::tests::a_stack_draws_its_segments_end_to_end` | none | verified |
| `CHART-009` | `OBS` | In a chart stacked to 100 %, each value MUST take its share of the sum of the sizes at its place. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_chart::reduce::tests::a_full_stack_draws_shares` | none | verified |
| `CHART-010` | `OBS` | In a combined chart, a series MUST read against the axis it stores, the main or the second. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_chart::reduce::tests::a_combined_chart_reads_each_series_against_its_axis`; `ambre_chart::paint::tests::the_second_axis_has_its_own_height`; `ambre_chart_codec::drawingml::tests::another_program_draws_the_axes_where_ambre_does` | none | verified |
| `CHART-011` | `OBS` | The ticks of an axis with no step set MUST be multiples of 1, 2 or 5 times a power of ten. | this spec section 3, the scales | `ambre_chart::scale::tests::the_ticks_are_round_numbers`; `ambre_chart::scale::tests::properties::an_axis_always_holds` | none | verified |
| `CHART-012` | `OBS` | The value axis of columns, bars and area MUST hold zero when the user set no bound. | this spec section 3, the scales | `ambre_chart::scale::tests::a_length_holds_zero_and_a_height_may_start_near_its_values` | none | verified |
| `CHART-013` | `OBS` | A mark that passes a bound the user set MUST stop at the edge of the plot. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_chart::scale::tests::a_set_bound_is_the_end_of_the_axis`; `ambre_chart::paint::tests::a_mark_past_a_bound_stops_at_the_edge` | none | verified |
| `CHART-014` | `OBS` | A text or an error among the numbers MUST be a missing point, never a zero. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_chart::reduce::tests::a_text_is_a_missing_point`; `ambre_toile::ui::chart_panel::tests::the_panel_says_what_the_chart_leaves_out`; `ambre_trame::logic::floating::tests::a_text_among_the_numbers_is_named` -- the panel names the cell; `ambre_trame::ui::view::view_tests::chart_panel::the_panel_names_the_cell_that_holds_no_number`; `ambre_toile::logic::chart_view::tests::a_text_among_the_numbers_is_named` -- the cell the panel of a board will name | none | verified |
| `CHART-015` | `OBS` | An empty cell MUST draw as the chart says: a gap, a zero or a joined line, and a gap when it says nothing. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_chart::reduce::tests::an_empty_cell_draws_as_the_chart_says` | none | verified |
| `CHART-016` | `OBS` | A negative value of a pie or a doughnut MUST be left out. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_chart::reduce::tests::a_pie_leaves_out_what_is_below_zero` | none | verified |
| `CHART-017` | `OBS` | A hidden or filtered line of the range MUST NOT draw. | this spec section 3, the values | `ambre_trame::logic::floating::tests::a_filtered_row_does_not_draw` | none | verified |
| `CHART-018` | `OBS` | A smoothed line MUST pass through each value and stay between two neighbours. | this spec section 3, the painter | `ambre_chart::paint::tests::a_smooth_line_stays_between_its_points` | none | verified |
| `CHART-019` | `OBS` | A date axis at true intervals MUST place each point at the distance of its date. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_chart::reduce::tests::a_date_places_its_point`; `ambre_chart::paint::tests::a_day_stands_at_its_distance`; `ambre_toile::logic::chart_view::tests::numbers_shown_as_dates_make_an_axis_of_dates` | none | verified |
| `CHART-020` | `OBS` | A scatter MUST read the first line of its range as the X of every series that names no X of its own. | this spec section 3, the values | `ambre_chart::reduce::tests::a_scatter_reads_its_x`; `ambre_toile::logic::chart_view::tests::a_scatter_reads_its_first_column_as_numbers` | none | verified |
| `CHART-057` | `OBS` | A chart with nothing to draw MUST say why, in its own box. | this spec section 3, the values | `ambre_chart::reduce::tests::a_chart_with_no_mark_says_why`; `ambre_trame::logic::floating::tests::each_kind_draws_or_says_why_over_each_range` -- each kind over thirteen shapes of range; `ambre_trame::logic::print::tests::a_chart_with_nothing_to_draw_says_why` -- in a PDF, by the painter of the screen; `ambre_toile::ui::walk::chart::tests::a_chart_with_no_number_says_so` | none | verified |
| `CHART-058` | `OBS` | A scatter MUST place its points at 1, 2 and 3 when fewer than half of the filled cells of its first line are numbers. | this spec section 3, the values | `ambre_trame::logic::floating::tests::a_scatter_over_texts_counts_its_points` | none | verified |
| `CHART-059` | `OBS` | A doughnut MUST draw one ring per series, the first inside, and a label MUST keep its colour in each ring. | this spec section 3, ruled by the owner on 2026-12-28 | `ambre_chart::paint::tests::a_doughnut_draws_a_ring_per_series`; `ambre_chart::reduce::tests::the_rings_pool_the_same_places` | none | verified |
| `CHART-060` | `OBS` | A mark under the pointer MUST name its series, its label and its value. | this spec section 3, the painter, ruled by the owner on 2026-12-26 | `ambre_chart::paint::tests::a_mark_says_what_it_is_worth`; `ambre_chart::paint::tests::the_pooled_slice_says_its_share`; `ambre_chart::paint::tests::the_bubble_stays_in_its_room` | none | verified |
| `CHART-061` | `OBS` | The view MUST ask for the face of each script that a chart writes and no base face draws. | this spec section 3, the painter; `CANVAS-102` | `ambre_toile::ui::walk::chart::tests::a_chart_asks_for_the_faces_its_letters_lack`; `ambre_trame::ui::view::view_tests::floating::a_chart_asks_for_the_face_of_its_title` -- in a sheet, once, and drawn again when the face lands | none | verified |
| `CHART-062` | `OBS` | The panel over a selected chart MUST offer its settings, and none that would change nothing on it. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_chart_panel::facts::tests::a_kind_offers_no_setting_that_would_change_nothing`; `ambre_chart_panel::facts::tests::a_series_goes_up_one_place`; `ambre_toile::tests::chrome_chart::a_press_on_a_kind_changes_the_chart_and_its_sections`; `ambre_trame::ui::view::view_tests::chart_panel::each_setting_of_a_chart_goes_and_comes_back` -- in a sheet; `ambre_trame::tests::chrome_chart::a_press_on_a_choice_writes_it` -- wasm tier | none | verified |
| `CHART-063` | `OBS` | The panel MUST write no axis whose minimum reaches its maximum, and say why. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_chart_panel::axis_form_state::tests::an_end_the_user_leaves_is_written_and_an_empty_one_is_automatic`; `ambre_chart_panel::axis_form_state::tests::a_field_that_reads_wrong_says_why_and_writes_nothing`; `ambre_chart_panel::axis_form_state::tests::a_value_of_another_user_leaves_the_field_being_filled`; `ambre_chart_panel::axis_form_state::tests::an_end_reads_and_shows_in_the_number_form_of_the_document`; `ambre_chart_panel::axis_form_state::tests::the_form_never_writes_an_axis_nobody_can_draw`; `ambre_trame::ui::view::view_tests::chart_panel::a_format_of_the_panel_reads_back`; `ambre_trame::tests::chrome_chart::the_ends_of_an_axis_are_typed_and_emptied` | none | verified |
| `CHART-064` | `OBS` | The panel of a pie or a doughnut over several series MUST name the ones it draws. | this spec section 4; `CHART-016`, `CHART-059` | `ambre_chart_panel::facts::tests::a_round_chart_names_the_series_it_draws`; `ambre_trame::ui::view::view_tests::chart_panel::the_panel_names_the_series_of_a_round_chart`; `ambre_trame::tests::chrome_chart::the_panel_of_a_pie_says_what_it_draws` | none | verified |
| `CHART-065` | `OBS` | The panel MUST say that a chart pools slices, or leaves out bars it has no room for. | this spec section 4; `CHART-038`, `CHART-040` | `ambre_chart_panel::facts::tests::the_panel_says_what_the_drawing_leaves_out`; `ambre_trame::ui::view::view_tests::chart_panel::the_panel_says_what_the_drawing_leaves_out` | none | verified |
| `CHART-021` | `OBS` | The first six colours MUST be six that colour-blind readers tell apart, in light and in dark. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_chart::paint::tests::the_six_colours_stay_apart_for_a_colour_blind_reader` | none | verified |
| `CHART-022` | `OBS` | A series past the sixth colour MUST carry a dash the first six lack. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_chart::paint::tests::a_repeated_colour_takes_a_dash` | none | verified |
| `CHART-023` | `OBS` | A series MUST keep its colour when another series goes. | this spec section 3, the painter | `ambre_chart::paint::tests::a_series_keeps_its_colour_when_another_goes`; `ambre_toile::logic::state::charts::tests::a_series_keeps_its_colour_when_the_others_move`; `ambre_toile::logic::state::charts::tests::two_series_removed_at_once_leave_the_colours_of_the_others` | none | verified |
| `CHART-024` | `OBS` | A label that does not fit its place MUST be left out, never cut. | this spec section 3, the painter | `ambre_chart::paint::tests::a_text_that_does_not_fit_is_left_out` | none | verified |
| `CHART-025` | `OBS` | The screen and the PDF MUST draw a chart through one painter. | this spec section 3; `1-Foundations/ambre-spec-pdf-export.md section 3` | `ambre_trame::logic::print::tests::a_chart_prints_over_its_cells`; `ambre_trame::logic::print::tests::a_chart_past_the_cells_opens_the_pages_it_needs` | none | verified |
| `CHART-026` | `OBS` | A chart in a PDF, a print or a saved picture MUST take the light colours. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_trame::logic::print::tests::a_printed_chart_takes_the_light_colours`; `ambre_trame::logic::floating::picture::tests::a_picture_takes_the_light_colours`; `ambre_toile::logic::state::chart_picture::tests::a_picture_takes_the_light_colours_or_the_picked_ground` | none | verified |
| `CHART-056` | `OBS` | The words Ambre adds to a chart MUST leave in a PDF in the language its exporter reads. | this spec section 3, the painter; `SETTINGS-044` | `ambre_trame::logic::print::tests::a_printed_chart_speaks_the_language_of_the_user` | none | verified |
| `CHART-027` | `OBS` | A screen reader MUST hear the kind, the title, the count of series and points, the highest and the lowest value. | this spec section 3, the text | `ambre_trame::ui::view::view_tests::floating::a_chart_is_spoken_and_the_user_may_say_it_better`; `ambre_toile::ui::view::driver::view_tests::charts::a_chart_is_spoken_and_the_user_may_say_it_better`; `ambre_belt::trame_grid::tests::charts::a_chart_is_made_changed_and_deleted` -- the new chart is said at once; `ambre_belt::toile::tests::charts::a_chart_is_inserted_typed_and_deleted` | none | verified |
| `CHART-028` | `OBS` | The description a user writes MUST replace the text Ambre builds. | this spec section 3, the text | `ambre_trame::ui::view::view_tests::floating::a_chart_is_spoken_and_the_user_may_say_it_better`; `ambre_toile::ui::view::driver::view_tests::charts::a_chart_is_spoken_and_the_user_may_say_it_better`; `ambre_trame::ui::view::view_tests::chart_panel::a_description_replaces_the_built_one`; `ambre_trame::tests::chrome_chart::a_text_is_written_when_the_user_leaves_its_field` | none | verified |
| `CHART-029` | `IO` | A chart of a kind Ambre draws MUST come back from an Excel or OpenDocument file with the settings of the table in section 3. | this spec section 3, the files | `ambre_trame::logic::floating::tests::files::a_chart_comes_back_from_a_file_with_its_settings`; `ambre_trame::logic::floating::tests::files::a_chart_finds_the_rows_of_another_sheet`; `ambre_trame::logic::floating::tests::files::an_axis_comes_back_from_a_file`; `ambre_trame::logic::floating::tests::files::the_charts_of_another_program_land_on_their_sheets`; `ambre_trame::logic::floating::tests::files::a_chart_with_no_cells_is_named_in_the_report`; `ambre_xlsx::book::block::tests::ranges_side_by_side_are_one_block`; `ambre_xlsx::book::block::tests::a_chart_that_cites_no_cell_has_no_block`; `ambre_xlsx::book::block::tests::a_place_on_the_sheet_finds_its_cell` | none | verified |
| `CHART-030` | `IO` | A chart of a board MUST come back from a PowerPoint or OpenDocument file with its values and the settings of the table in section 3. | this spec section 3, the files | `ambre_toile::logic::state::import::pptx_tests::a_chart_of_each_kind_comes_back_from_a_deck` -- the eight kinds, through the PowerPoint file; `ambre_pptx::pml::chart::tests::a_chart_of_a_deck_comes_back_as_it_left`; `ambre_pptx::read::odp::tests::a_chart_of_an_odp_lands_as_a_chart`; `ambre_belt::toile::tests::charts::a_chart_leaves_in_a_drawing_and_in_a_deck` -- browser tier | none | verified |
| `CHART-031` | `IO` | An imported 3D chart MUST draw as its flat kind. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_trame::logic::floating::tests::files::a_solid_chart_draws_flat_and_leaves_solid`; `ambre_toile::logic::state::import::pptx_tests::a_solid_chart_of_a_deck_draws_flat_and_leaves_solid` | none | verified |
| `CHART-032` | `IO` | The report MUST name an imported 3D chart as approximated. | this spec section 3, ruled by the owner on 2026-12-26; `INTEROP-003` | `ambre_trame::logic::floating::tests::files::a_solid_chart_draws_flat_and_leaves_solid`; `ambre_toile::logic::state::import::pptx_tests::a_solid_chart_of_a_deck_draws_flat_and_leaves_solid` | none | verified |
| `CHART-033` | `IO` | The 3D settings of an imported chart MUST leave with its next export. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_trame::logic::floating::tests::files::a_solid_chart_draws_flat_and_leaves_solid`; `ambre_toile::logic::state::import::pptx_tests::a_solid_chart_of_a_deck_draws_flat_and_leaves_solid` | none | verified |
| `CHART-034` | `IO` | The report MUST name each chart of a kind Ambre does not draw. | this spec section 3, ruled by the owner on 2026-12-26; `INTEROP-003` | `ambre_trame::logic::floating::tests::files::the_charts_of_another_program_land_on_their_sheets`; `ambre_pptx::read::tests::a_chart_of_a_foreign_kind_lands_as_the_text_of_its_cached_values` | none | verified |
| `CHART-055` | `IO` | A chart whose series share no block of the sheet MUST read the block that holds most of them, and the report MUST name it as approximated. | this spec section 3, the files; `INTEROP-003` | `ambre_xlsx::book::block::tests::ranges_apart_give_the_nearest_block` | none | verified |
| `CHART-035` | `IO` | The workbook a PowerPoint export embeds MUST hold the values of its chart and nothing else. | this spec section 3, the files | `ambre_pptx::pml::chart::tests::the_workbook_of_a_chart_holds_its_values_alone` | none | verified |
| `CHART-050` | `OBS` | The main axis of a chart stacked to 100 % MUST read in percent. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_chart::paint::tests::the_axis_of_a_full_stack_reads_in_percent`; `ambre_chart_codec::drawingml::tests::another_program_draws_the_axes_where_ambre_does` | none | verified |
| `CHART-051` | `OBS` | A series of a scatter past 300 dots MUST draw each one smaller and with no ring. | this spec section 3, the painter | `ambre_chart::paint::tests::a_dense_scatter_draws_small_dots` | none | verified |
| `CHART-052` | `OBS` | Horizontal bars MUST stand in the order the chart stores: from the top, or from the foot as Excel draws them. | this spec section 3, the files | `ambre_chart::paint::tests::bars_from_the_foot_turn_the_labels_and_the_series_over`; `ambre_chart_codec::drawingml::tests::the_bars_of_a_file_keep_their_order`; `ambre_trame::ui::view::view_tests::chart_panel::the_bars_start_from_the_bottom_and_from_the_top_again` | none | verified |
| `CHART-053` | `OBS` | A written workbook that holds a chart MUST hold a theme whose six accents are the six colours of Ambre. | this spec section 3, the files; `CHART-021` | `ambre_chart_codec::theme::tests::the_accents_of_the_theme_are_the_colours_of_a_chart`; `ambre_xlsx::drawing::tests::a_workbook_with_a_chart_holds_its_theme` | none | verified |
| `CHART-054` | `OBS` | A chart written into an `.ods` file MUST follow the cells it cites, not a copy of their values. | this spec section 3, the files | `ambre_chart_codec::odf::tests::a_chart_that_cites_cells_follows_them_and_keeps_a_typed_name`; `ambre_xlsx::fixtures::libreoffice_links_the_charts_the_codec_writes_to_their_cells` | none | verified |

### 1.2 Reduce a long series

A series may hold more points than the chart has pixels. The reduction runs on the Logic thread, and
the UI thread receives what it can draw.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHART-036` | `POST` | A line MUST keep the lowest and the highest value of each pixel column, each at its place. | this spec section 3, the reduction | `ambre_chart::reduce::tests::properties::a_line_keeps_the_ends_of_each_column` | none | verified |
| `CHART-037` | `POST` | A stacked series MUST be added point by point before it is reduced. | this spec section 3, the reduction | `ambre_chart::reduce::tests::a_stacked_area_adds_before_it_is_reduced` | none | verified |
| `CHART-038` | `POST` | Bars thinner than a pixel MUST draw as the one value farthest above zero and the one farthest below, per pixel column. | this spec section 3, the reduction | `ambre_chart::reduce::tests::thin_bars_keep_the_farthest_on_each_side`; `ambre_chart::reduce::tests::thin_stacks_stay_whole` | none | verified |
| `CHART-039` | `POST` | A scatter MUST keep one point per cell of two pixels, the first in the order of the range. | this spec section 3, the reduction | `ambre_chart::reduce::tests::a_scatter_keeps_one_dot_per_cell` | none | verified |
| `CHART-040` | `POST` | A pie past the bound of its slices MUST pool the smallest ones into one slice. | this spec section 3, the reduction | `ambre_chart::reduce::tests::a_pie_pools_its_smallest_slices`; `ambre_chart::reduce::tests::the_rings_pool_the_same_places` | none | verified |
| `CHART-041` | `FRAME` | A reduction MUST NOT join two runs a gap parts, nor place a point the range does not hold. | this spec section 3, the reduction | `ambre_chart::reduce::tests::properties::no_reduction_joins_two_runs_nor_adds_a_point` | none | verified |

### 1.3 Propose a kind for a range

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHART-042` | `POST` | A range whose first column holds dates MUST propose lines. | this spec section 3, the proposal | `ambre_chart::propose::tests::dates_propose_lines` | none | verified |
| `CHART-043` | `POST` | A range of two columns of numbers with no label MUST propose a scatter. | this spec section 3, the proposal | `ambre_chart::propose::tests::two_columns_of_numbers_propose_a_scatter` | none | verified |
| `CHART-044` | `POST` | A range where the numbers of one series alone are percentages MUST propose a combined chart, that series on the second axis. | this spec section 3, the proposal | `ambre_chart::propose::tests::a_lone_percentage_proposes_a_second_axis` | none | verified |
| `CHART-045` | `POST` | A range of more than twelve labels MUST propose bars. | this spec section 3, the proposal | `ambre_chart::propose::tests::the_number_of_labels_picks_columns_or_bars` | none | verified |
| `CHART-046` | `POST` | Any other range MUST propose columns. | this spec section 3, the proposal | `ambre_chart::propose::tests::the_number_of_labels_picks_columns_or_bars` | none | verified |
| `CHART-047` | `FRAME` | A proposal MUST NOT write a cell of the range. | this spec section 3, the proposal | `ambre_trame::logic::floating::tests::a_chart_stores_its_range_and_no_value` -- the cells of the sheet before and after | none | verified |

### 1.4 Take a picture of a chart

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHART-048` | `POST` | Copy as a picture MUST hand the clipboard the chart alone, drawn by the painter of the screen. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_trame::logic::floating::picture::tests::a_copy_answers_the_picture_of_the_chart_and_writes_nothing`; `ambre_toile::logic::state::chart_picture::tests::a_copy_answers_the_picture_of_the_chart_and_writes_nothing` -- on a board; `ambre_toile::logic::state::chart_picture::tests::a_saved_picture_takes_the_title_of_the_chart`; `ambre_toile::ui::view::driver::view_tests::charts::the_menu_asks_for_the_picture_of_the_chart`; `ambre_toile::ui::view::driver::view_tests::charts::the_menu_over_a_chart_holds_its_pictures`; `ambre_belt::toile::tests::charts::a_chart_of_the_board_leaves_as_a_picture`; `ambre_trame::logic::floating::picture::tests::a_saved_picture_takes_the_title_of_the_chart`; `ambre_trame::ui::view::view_tests::floating::copy_as_a_picture_opens_the_clipboard_at_once`; `ambre_belt::trame_grid::tests::charts::a_chart_leaves_as_a_picture` -- browser tier: the clipboard and the file hold the PNG | none | verified |
| `CHART-049` | `FRAME` | Copy as a picture and Save as a picture MUST NOT write the document. | this spec section 4 | `ambre_trame::logic::floating::picture::tests::a_copy_answers_the_picture_of_the_chart_and_writes_nothing`; `ambre_toile::logic::state::chart_picture::tests::a_copy_answers_the_picture_of_the_chart_and_writes_nothing`; `ambre_toile::ui::view::driver::view_tests::charts::the_menu_asks_for_the_picture_of_the_chart` | none | verified |

* **Budget.** the two chart rows of `ambre-spec-budgets.md section 1`: the read and the reduction of
  10 000 points, and the paint of one chart.
* **Boundary.** none of its own. A chart is document content, so `ZK-001` seals its definition before
  it leaves the client. The relay learns neither its title nor its range.
* **Verification.** 65 `verified`. The model, the reductions and the painter are
  built, and a sheet shows its charts (`2-Trame/features/ambre-spec-trame-sheet-charts.md`).

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| turns the columns into lines | writes a title at the same moment | both keys (`CHART-004`) | lines, with the title (`CHART-005`) | Trame `logic::floating::tests::two_settings_at_once_are_both_kept`; Toile `logic::state::charts::tests::two_settings_changed_at_once_both_stay` |
| deletes the chart | moves the legend at the same moment | no chart | no chart (`CHART-006`). Undo on the side of Alice brings it back | Trame `logic::floating::tests::a_chart_deleted_while_edited_is_gone_on_both` |
| changes a cell of the range | looks at the chart | the cell, and nothing in the chart (`CHART-002`) | the new value in the drawing | Trame `logic::floating::tests::a_chart_stores_its_range_and_no_value` |

---

## 3. MODEL

**Containers.** one map per chart, one key per setting (`CHART-004`). The family of a sheet is
`2-Trame/ambre-spec-trame-schema.md`, the element of a board `3-Toile/ambre-spec-toile-schema.md`.

| Key | Holds | When it is absent |
|---|---|---|
| kind | the chart kind, one of the eight | the chart does not read |
| stacking | apart, stacked, or stacked to 100 % | apart |
| source | in a sheet, the range; on a board, a table of its own values | the chart asks for a range |
| first line, first column | whether they hold names and labels | both do |
| title, title of each axis, description | a text | none, and the text Ambre builds |
| legend | none, below, or on the right | below |
| labels | none, value, or percentage | none; the percentage in a pie |
| axis, main and second | minimum, maximum, step, number format, grid lines, true dates | automatic |
| empty cells | gap, zero, or joined | gap |
| gap between bars | a share of the place of one label | 30 % |
| order of horizontal bars | from the top, or from the foot | from the top |
| each series, by the identity of its line | hidden, colour, order, kind, axis, markers, smoothed, X of its own | the next colour, the order of the range, columns in a combined chart and a line for its last series, the main axis |
| 3D settings | shape of the bars, rotation, perspective, depth, as the file gave them | a flat chart |
| anchor mode | the way the file of Excel ties the chart to its cells | moves, and keeps its size |

**The range** follows its cells as a reference of a formula does (`TRAME-230`). A line inserted inside
widens it, and a lost corner moves inward. With no line left, the chart asks for a range. It is the
range type of the sheet, and this document adds no second one. The chart draws up to the last line
that holds a value. The blank end of a whole column so draws nothing.

**The values.** The Logic thread reads the range when one of its cells changes. A text, an error and
an empty cell are not numbers (`CHART-014`, `CHART-015`). The panel names the first cell left out. A
line the user hid or filtered away is not read (`CHART-017`), as in Excel.

A scatter over names, such as months, counts its points from one (`CHART-058`). When at least half of
the filled cells are numbers, the line is an X, and a name is a missing point. Excel counts from one as
soon as one cell is a text. Ambre does not, so one stray name does not move the whole drawing.

A chart left with nothing to draw says why in its box (`CHART-057`), since an empty box reads as a
fault. A doughnut draws one ring per series, the first inside, as Excel and LibreOffice do
(`CHART-059`). A pie draws its first series alone.

**The scales.** An axis starts from the lowest and the highest value it holds. Its step is the smallest
of 1, 2 or 5 times a power of ten that cuts the axis in five or fewer. Zero is held where a length
carries the value (`CHART-012`): a column cut at its foot lies about its size. A line starts higher
when its lowest value is past three fifths of its highest.

**The reduction.** Each kind has its own, since each says another thing with a mark.

1. a line, and an area set apart: the lowest and the highest value per pixel column, in order;
2. a stack: the sums first, over every point, then each edge as a line. The other order adds the peaks
   of two series that never met;
3. columns and bars: each bar as it is, until a bar is thinner than a pixel. The panel then says that
   there are too many to tell apart, and offers lines. A stack is kept whole, that of the highest sum;
4. a scatter: one point per series and per cell of two pixels;
5. a pie: thirty slices, the last one pooling the smallest. The panel says so. The rings of a doughnut
   pool the same labels, those of the smallest shares over every ring.

**The proposal** reads the range from the top of section 1.3, and the first rule that fits answers. It
never proposes a pie, an area or a stack: each supposes a meaning that no cell states.

**The stack** adds bars on each side of zero (`CHART-008`), so a loss never hides a gain. The edge of an
area is one line, and its values add up with their sign.

**The painter** draws through `DrawSurface`, so the screen, the PDF and a saved picture share it
(`CHART-025`). A colour the user did not set is a slot of the theme, resolved at the paint. It is never
stored as a colour, which would freeze one theme in the document. In a dense scatter the rings of the
dots would hide the cloud, so they go (`CHART-051`).

Ambre adds a few words of its own, such as the name of the pooled slices of a pie. The Logic thread writes
the PDF, so the command brings it the language (`CHART-056`).

**The words of a mark** follow its kind (`CHART-060`). A scatter gives the X and the value. A slice adds
its share, and leaves the series out when the pie has one alone. The slices drawn as one give their share
together. The bubble that holds the words stays whole inside its room.

**The text** a screen reader hears is built from the same values as the drawing (`CHART-027`).

The layout of a chart is made on the UI thread, so the view asks for the faces its letters lack
(`CHART-061`). It makes the layout again once a face lands.

**The files.** One codec writes the chart parts of Excel and PowerPoint, and one those of
OpenDocument. The report is that of `ambre-spec-interop.md`.

In an Excel file, a series with no colour of its own names an accent of the theme. LibreOffice draws no
fill for an accent that no theme holds (`CHART-053`). OpenDocument has no theme, so each series
leaves with its colour. A colour that is the one its place would take reads back as no colour. An
OpenDocument chart holds a copy of its values, and only a link to the document around it makes
LibreOffice read the cells (`CHART-054`). The number format of an axis and the angles of a 3D chart do not
leave in it, and the report names both.

A PowerPoint file and an `.odp` keep the description of a chart too. The series of a chart
share their labels. The series of a scatter each keep their own X, on lines of their own. A series that
kept the colour of an earlier place leaves with that colour written out.

| What the file holds | Excel, `.ods` | PowerPoint, `.odp` | Outcome |
|---|---|---|---|
| the eight kinds, apart, stacked and 100 % | both ways | both ways | kept |
| title, axes, legend, labels, colours, markers, smoothed lines, gap and order of the bars | both ways | both ways | kept |
| the ranges of the series | both ways, as one block with hidden lines | no: the values, in an embedded workbook (`CHART-035`) | kept |
| series that share no block of the sheet | the nearest block (`CHART-055`) | the values | approximated |
| a chart whose values stand in no cell | nothing lands | the values | dropped, and named |
| a 3D chart | flat on screen, 3D again in the file (`CHART-031`, `CHART-033`) | the same | approximated |
| bubble, radar, stock, surface, histogram, waterfall and later kinds | nothing lands, the cells stay | the values land as a text (`TOILE-IO-175`) | named (`CHART-034`): dropped from a workbook, approximated from a deck |
| trend line, error bars, drop lines, data table, logarithmic scale | the chart without it | the same | dropped, and named |

**Code:** `crates/ambre-chart/src`: `look.rs` holds the settings, `table.rs` the values read, `scale.rs`
the axes, `reduce/` the reductions, `propose.rs` the proposal and `paint/` the painter. `file.rs` holds
the chart of a file. `crates/ambre-chart-codec/src/drawingml` reads and writes the part of Excel and
PowerPoint, and `odf` beside it those of OpenDocument. `crates/ambre-xlsx/src/drawing` and
`ods/frames.rs` place the charts of a workbook. `book/block.rs` finds the one block behind the ranges of
a file, and `crates/ambre-trame/src/logic/floating/files.rs` writes it in the document.

---

## 4. SURFACE

| Trigger | What happens |
|---|---|
| a press on a kind, in the panel or in the bar above the chart | the chart redraws as that kind and keeps every other setting |
| Data, Look, Axes, Description, in the panel | one section opens, with the settings of section 3 that the kind draws (`CHART-062`) |
| the pointer over a mark | its series, its label and its value, for a reader too (`CHART-060`) |
| Copy as a picture, Save as a picture | the chart alone, in the light colours (`CHART-026`, `CHART-048`), as a PNG at twice its size, for a reader too |

A sheet and a board share the panel, the crate `ambre-chart-panel`. A control sends an act, and each
application turns it into its own command. The fields of an axis refuse a minimum past the maximum
(`CHART-063`). The panel names the series a round chart draws (`CHART-064`) and what the drawing left out
(`CHART-065`).

The mockup the owner approved is `research/mockups/charts.html`. Making, moving, resizing and deleting
a chart belong to each application (section 7).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| One crate, one painter | a painter per application | a chart copied from a sheet to a board would change its look, and each repair would be made twice |
| The range is stored | the values beside it | a copy goes stale at the first edit of a peer, and two peers would then see two charts |
| One key per setting | the definition as one value | two users who change two settings at once would lose one of them |
| A text is a missing point | a zero, as Excel draws it | a zero reads as a real figure |
| A 3D chart draws flat | a drawing in three dimensions now | a slanted pie enlarges its front slices. The drawing is work of a later release, and the file loses nothing meanwhile |
| A chart Ambre cannot draw is reported | its XML kept in the document, unread | its references go stale at the first inserted row, and the export would write a wrong chart as a right one |
| The painter stays in the main module | a module loaded at the first chart | a second module costs a fetch and a boot of its own for a painter of this size |

---

## 6. NOT BUILT, AND NOT YET RULED

* **Later kinds and settings.** The Stories `The second set of charts` and `The third set of charts`
  of `ambre-roadmap.md` name them. The table of settings takes each one as a new key.
* **A chart of the board tied to a sheet.** It would read a second document, sealed under another key,
  that the members of the board may have no right to open.

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| What a user does to a chart of the board | `3-Toile/features/ambre-spec-toile-charts.md` |
| How a chart is made over a range, where it stands and how it is clipped | `2-Trame/features/ambre-spec-trame-cell-rendering.md` |
| The containers of a sheet, and its version | `2-Trame/ambre-spec-trame-schema.md` |
| The containers of a board, and its version | `3-Toile/ambre-spec-toile-schema.md` |
| What an Excel or OpenDocument workbook keeps besides its charts | `2-Trame/features/ambre-spec-trame-import-export.md` |
| What a PowerPoint deck keeps besides its charts | `3-Toile/features/ambre-spec-toile-pptx-import.md` |
| How a page of a PDF is written | `1-Foundations/ambre-spec-pdf-export.md` |
