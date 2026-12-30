# AMBRE -- FEATURE: THE CHROME SHELL

**Type:** Horizontal (framework)

> Everything around the document: the frame the canvas sits in, the menus, the modals and the
> toasts. The status bar and the controls a formatting toolbar is built from are here too. It is
> DOM. It is written once, and every application dresses the same toolkit.

The chrome draws nothing and knows no application. It invokes a command and it shows what the Logic
thread reported. That is what keeps one toolkit serving a spreadsheet, a board and a page.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `CHROME`, shared with
`ambre-spec-text-input.md`, `ambre-spec-accessibility.md`, `ambre-spec-adaptive-layout.md`,
`ambre-spec-launcher.md`, `ambre-spec-key-verification.md` and `ambre-spec-shell.md`: one
numbering over the seven documents the DOM side produces.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-001` | `INV` | The chrome MUST NOT draw content nor hit-test it. | `ambre-spec-ui.md section 2` (`UI-THREAD-001`, `UI-THREAD-050`) | crate-graph -- `ambre-chrome` declares neither `wgpu` nor `ambre-draw`, so no drawing surface is reachable from it. What it does instead (invoke a command, read a signal) is `UI-THREAD-050`, and is not restated here | none | verified |
| `CHROME-002` | `INV` | The shared toolkit MUST NOT depend on an application crate. | this spec section 2 | crate-graph -- the manifest names `ambre-commands`, `leptos`, the two icon crates and the DOM bindings, and no application | none | verified |
| `CHROME-009` | `INV` | The content surface MUST be a cell of the chrome layout, so it is sized by the layout and never by the viewport. | this spec section 2 | `ambre_chrome::chrome_ui::app_shell_owns_the_named_canvas_cell` -- wasm tier, real `document` | none | verified |
| `CHROME-004` | `INV` | Every popover and floating bar MUST take its placement, flip and keyboard model from one shell. | this spec section 2 | not built | unbuilt -- lands with the `One floating-menu shell` Story (`ambre-roadmap.md` E8). Four shells exist: the shared menu, Trame's filter popover, Trame's find panel and Toile's selection toolbar | unimplemented |
| `CHROME-008` | `INV` | The command palette MUST search every command the active application declares but the one that opens it, not the subset some menu happens to show. In Prose, Trame and Toile, it MUST list five shell rows after that table: Show the panel, Back to home, Dark theme, Settings and Sign out. | this spec section 2; `ambre-spec-commands.md` | `ambre_chrome::palette::tests::an_empty_query_lists_every_declared_command`; `::a_query_matches_any_case_and_any_position`; `::a_query_that_answers_nothing_lists_nothing`; `::rows_keep_the_declaration_order`; `ambre_chrome::chrome_ui::the_palette_does_not_list_itself`; `ambre_chrome::chrome_ui::palette_lists_every_declared_command` -- the DOM belt, all five over a table the test declares; `ambre_app::shell::app_root::root::tests::the_palette_is_fed_the_whole_declared_table` -- the feed, per kind; `ambre_chrome::palette::tests::the_shell_rows_follow_the_table_in_the_mockup_order` -- the five shell rows after the table, in the mockup order; `ambre_chrome::chrome_ui::palette_lists_the_shell_rows_after_the_table` -- wasm tier, the drawn rows; `ambre_app::shell::app_root::root::tests::the_palette_lists_the_shell_rows_on_the_three_pages` -- Prose, Trame and Toile feed the shell rows, and Murmure feeds none | none | verified |
| `CHROME-727` | `OBS` | A command that cannot run now MUST keep its row in the palette, off, with its reason in place of its chord. | this spec section 3; `CHROME-008`; `CHROME-709` | `ambre_chrome::chrome_ui::a_command_that_cannot_run_shows_off_with_its_reason` -- wasm tier, the palette and a context menu read one answer; `ambre_app::shell::prose_off::what_acts_on_text_is_off_until_some_is_selected` -- wasm tier, the real page of Prose; `ambre_app::shell::trame_off::one_bare_cell_says_what_each_command_waits_for` -- wasm tier, the real page of Trame; `ambre_app::shell::toile_off::each_selection_says_what_it_lacks` -- wasm tier, the real page of Toile; `ambre_murmure::ui::commands::off::tests::a_command_says_what_it_waits_for`; `::in_a_call_one_verb_of_each_pair_runs`; `ambre_app::shell::murmure_walk::the_palette_says_what_each_command_waits_for` -- wasm tier, the real page of Murmure | none | verified |
| `CHROME-728` | `INV` | A row of the palette that is off MUST NOT run on Enter or on a press, which only announce its reason. | this spec section 3; `CHROME-727` | `ambre_chrome::chrome_ui::a_command_that_cannot_run_shows_off_with_its_reason` -- wasm tier, the palette stays open; `ambre_app::shell::prose_off::what_acts_on_text_is_off_until_some_is_selected` -- wasm tier, the real page of Prose | none | verified |
| `CHROME-733` | `OBS` | A row of the palette whose command gives a choice the document already holds MUST show a check mark in the slot of its glyph and say it is checked. The other choices of the set say they are not. | this spec section 3; `CHROME-281` | `ambre_app::shell::trame_off::the_palette_checks_the_page_setup_the_sheet_has` -- wasm tier, the real palette over a sheet | none | verified |
| `CHROME-093` | `INV` | The palette MUST list the entries an application supplies before the commands it declares. | this spec section 2 | `ambre_chrome::palette::tests::the_entries_of_the_application_come_before_the_commands` -- the pure rows, one query over both sides; `ambre_chrome::chrome_ui::palette_entry_comes_first_and_hands_back_its_key` -- the DOM belt: the entry is the first row, and choosing it hands its key back | none | verified |
| `CHROME-094` | `INV` | A palette query that starts with `>` MUST list the commands alone. | this spec section 2; `CHROME-008` | `ambre_chrome::palette::tests::a_query_that_starts_with_a_chevron_lists_the_commands_alone` -- the bare chevron and one followed by a query, over entries that would match it; `::a_blank_query_and_a_chevron_seek_no_text` -- nor the find row | none | verified |
| `CHROME-114` | `INV` | The command palette MUST be operable from the keyboard: the arrows move the highlight and wrap, Enter runs the highlighted row, and Escape closes it. | this spec section 2; `CHROME-008` | `ambre_chrome::chrome_ui::the_palette_is_operable_by_keyboard_alone` -- keys raised on the query: each arrow wraps at its end, Enter runs the highlighted command and closes the palette, and Escape closes it with nothing run | none | verified |
| `CHROME-115` | `INV` | Each opening of the command palette MUST start from a blank query, on the first row, with the caret in the query. | this spec section 2; `CHROME-008` | `ambre_chrome::chrome_ui::a_reopened_palette_starts_blank_on_the_first_row` -- a query typed and a row highlighted, then a close and an open: the query reads empty, every row is back, the first is highlighted and the query holds the focus | none | verified |
| `CHROME-280` | `OBS` | The empty palette query MUST read `Search for a command or a setting...`, as the shared chrome mockup does. | this spec section 2; `CHROME-008` | `ambre_chrome::chrome_ui::palette_query_reads_the_mockup_placeholder` -- wasm tier, the placeholder of the query | none | verified |
| `CHROME-281` | `OBS` | Each command row of the palette MUST show, in order, the glyph of the command, its name, its chord when it has one, and as a tag the home region that shows it (`CHROME-157`). | this spec section 2; `CHROME-157`; `CHROME-158` | `ambre_chrome::chrome_ui::palette_row_reads_icon_name_chord_then_home_tag` -- wasm tier, the order of the children of each row, a glyph in the slot of a resolved row and none in the others; `ambre_prose::tests::chrome_panel::each_glyph_the_table_declares_resolves` -- wasm tier, each glyph the table of Prose declares resolves, `Import a file...` among them | none | verified |
| `CHROME-282` | `OBS` | The tag of each home region MUST take the colour the shared chrome mockup gives that region, in both themes. | this spec section 2; `CHROME-281`; `ambre-spec-design-tokens.md` | `ambre_canvas::theme::stylesheet_tests::each_palette_tag_takes_the_mockup_colour_of_its_region` -- each tag rule reads its token, and the generated token holds the mockup value in the light and dark blocks; `ambre_chrome::palette::tests::each_home_region_names_its_own_tag` -- no two regions share a tag | none | verified |
| `CHROME-283` | `OBS` | The palette MUST end on a foot that names the navigation keys and what the tag says. | this spec section 2; `CHROME-114` | `ambre_chrome::chrome_ui::palette_foot_names_the_keys_and_the_tag` -- wasm tier, the four keys and the three verbs of the foot, and its note on the tag | none | verified |
| `CHROME-284` | `OBS` | A palette query that answers no row MUST show a line that says so. | this spec section 2; `CHROME-008` | `ambre_chrome::chrome_ui::a_palette_query_that_answers_nothing_says_so` -- wasm tier, no line on an opened palette, and the line that names the query once it answers nothing | none | verified |
| `CHROME-376` | `OBS` | On a desktop, the palette MUST be 560 CSS pixels wide, 70 pixels below the top of the window, over a scrim that darkens the page and blurs nothing. | this spec section 2; `CHROME-008` | `ambre_canvas::theme::stylesheet_tests::the_palette_takes_the_width_place_and_scrim_of_the_mockup` -- the width and the top of the palette rule against the `.palette` and `.scrim` rules of the mockup, a backdrop with no filter, and the soft scrim token at the mockup's colour in both themes | none | verified |
| `CHROME-465` | `OBS` | The palette row Show the panel, under the Status bar tag with `Ctrl+.`, MUST open a collapsed context panel. | this spec section 2; `CHROME-008`; `CHROME-176` | `ambre_app::shell::app_root::root::tests::the_show_the_panel_row_opens_a_collapsed_panel` -- wasm tier, the row opens a panel mounted on its rail; `ambre_chrome::palette::tests::the_shell_rows_follow_the_table_in_the_mockup_order` -- the words, the tag and the chord; `ambre_chrome::chrome_ui::palette_lists_the_shell_rows_after_the_table` -- wasm tier, the drawn tag and chord | none | verified |
| `CHROME-466` | `OBS` | The palette row Back to home, under the Ambre menu tag, MUST open the home, as All documents does. | this spec section 2; `CHROME-008` | `ambre_app::shell::app_root::root::tests::the_back_to_home_row_opens_the_home` -- wasm tier, the row runs the home path once and sends nothing; `ambre_chrome::palette::tests::the_shell_rows_follow_the_table_in_the_mockup_order` -- the words and the tag; `ambre_chrome::chrome_ui::palette_lists_the_shell_rows_after_the_table` -- wasm tier, the drawn tag and chord | none | verified |
| `CHROME-467` | `OBS` | The palette row Dark theme, under the Avatar menu tag, MUST switch the theme, as Theme of the avatar menu does. | this spec section 2; `CHROME-008`; `CHROME-311`; `SETTINGS-023` | `ambre_app::shell::app_root::root::tests::the_dark_theme_row_switches_the_theme` -- wasm tier, light to dark, and one change of the setting reaches the Logic thread; `ambre_chrome::palette::tests::the_shell_rows_follow_the_table_in_the_mockup_order` -- the words and the tag; `ambre_chrome::chrome_ui::palette_lists_the_shell_rows_after_the_table` -- wasm tier, the drawn tag and chord | none | verified |
| `CHROME-468` | `OBS` | The palette row Settings, under the Avatar menu tag with `Ctrl+,`, MUST open the settings dialog. | this spec section 2; `CHROME-008`; `CHROME-313`; `CHROME-314` | `ambre_app::shell::app_root::root::tests::the_settings_row_opens_the_settings_dialog` -- wasm tier, the row opens the dialog; `ambre_chrome::palette::tests::the_shell_rows_follow_the_table_in_the_mockup_order` -- the words, the tag and the chord; `ambre_chrome::chrome_ui::palette_lists_the_shell_rows_after_the_table` -- wasm tier, the drawn tag and chord | none | verified |
| `CHROME-469` | `OBS` | The palette row Sign out, under the Avatar menu tag, MUST ask the threads to end the session once. | this spec section 2; `CHROME-008`; `CHROME-312` | `ambre_app::shell::app_root::root::tests::the_sign_out_row_ends_the_session_once` -- wasm tier, one logout request reaches the Logic thread; `ambre_chrome::palette::tests::the_shell_rows_follow_the_table_in_the_mockup_order` -- the words and the tag; `ambre_chrome::chrome_ui::palette_lists_the_shell_rows_after_the_table` -- wasm tier, the drawn tag and chord | none | verified |
| `CHROME-199` | `INV` | Each application MUST lay out only the optional rows it declares, and an absent row MUST render no element. | this spec section 2 | `ambre_chrome::chrome_ui::an_absent_row_renders_no_element_and_a_shown_row_keeps_its_content` -- wasm tier, a formula bar, a tab strip and a command bar marked absent leave no element; `ambre_app::shell::app_root::root::tests::the_formula_bar_is_trames_alone_and_no_page_has_a_command_bar` -- the rows each application declares | none | verified |
| `CHROME-200` | `INV` | A bar of the chrome MUST NOT cover the header. | this spec section 2 | `ambre_canvas::theme::stylesheet_tests::no_fixed_surface_covers_the_header` -- every fixed surface of the shell sheet that sets its top sits under the header or is centred, and the tooltip anchor of the command bar leaves its floating menu fixed | none | verified |
| `CHROME-201` | `INV` | Every surface of the chrome MUST render in the chrome family, a surface mounted outside the shell included. | this spec section 2 | `ambre_canvas::theme::stylesheet_tests::every_family_the_chrome_names_is_the_chrome_family_or_a_monospace_one` -- the body carries the chrome family, and no declaration names a family the page does not load | none | verified |
| `CHROME-202` | `OBS` | The format bar MUST show the frame of a floating bar, and its controls MUST NOT show the native button of the browser. | this spec section 2; `CHROME-105` | `ambre_canvas::theme::stylesheet_tests::the_format_bar_has_the_frame_of_a_floating_bar` -- the bar sets a ground, a border, a radius and a shadow, and a control drops the native look | none | verified |
| `CHROME-705` | `OBS` | Near an edge of the window, or in Trame of the grid, the format bar MUST move inward, and each of its controls MUST show whole. | this spec section 2; `CHROME-105` | `ambre_app::shell::prose_phone::a_format_bar_near_an_edge_of_the_window_stays_whole_in_it` -- wasm tier, a selection at each edge of a narrow window and of a wide one; `ambre_app::shell::trame_kept::the_bar_of_a_chart_stays_in_the_window_after_a_fit` -- a chart that fills the page; `ambre_trame::tests::chrome_chart::the_bar_of_a_chart_changes_its_kind_and_copies_it` -- the panel beside the grid stays clear | none | verified |
| `CHROME-203` | `OBS` | The header of a document page MUST name the open document. | this spec section 2; `CHROME-080` | `ambre_app::shell::app_root::root::tests::the_header_links_home_and_names_the_open_document` -- wasm tier, the name the list holds shows once a document is open, and no name shows without one | none | verified |
| `CHROME-206` | `OBS` | An application that zooms MUST show its zoom in the status bar, at the end of the band, and in no other bar. | this spec section 2; `ambre-spec-zoom.md` | `ambre_toile::tests::chrome_ui::the_zoom_chip_closes_the_status_bar` -- wasm tier, the board band ends on the zoom chip; `ambre_toile::tests::chrome_ui::the_zoom_chip_ends_the_band_under_the_shell_stylesheet` -- wasm tier, the shell stylesheet keeps the toggles left of the zoom; `ambre_trame::tests::chrome_ui::the_zoom_chip_closes_the_status_bar` -- the same read over the grid band; `ambre_app::host::prose::view::tests::the_zoom_chip_closes_the_band_and_zooms_the_page` -- the same read over the page band | none | verified |
| `CHROME-693` | `INV` | The decisions of a form MUST live in a file that names no type of the interface toolkit or of the browser, and that the host compiles. | this spec section 2 | ci-gate -- `scripts/crate_boundaries.py`, run by `just crate-boundaries` in the CI `lint` job, reads each `*_form_state.rs` above its tests and each file that declares an `enum Msg`: it refuses one that names Leptos, a signal or a DOM binding, one declared for the browser alone, one without its `State`, `Msg` and `update`, and an `enum Msg` outside a `*_form_state.rs` | none | verified |
| `CHROME-695` | `INV` | An open form MUST keep what the user entered, and the focus of the field, when a change of another user reaches it. | this spec section 2; `CHROME-693` | `ambre_trame::ui::filter_form_state::tests::a_moved_column_keeps_what_the_user_wrote`; `::a_list_told_again_keeps_the_unchecked_values`; `::properties::an_open_popover_keeps_its_condition` -- Trame, the filter, on host; `ambre_trame::tests::chrome_forms::a_column_a_peer_moves_leaves_the_typed_condition_and_its_focus` -- Trame, the field is the same element, with its text and the focus; `ambre_trame::ui::sort_form_state::tests::a_moved_range_keeps_the_levels_and_the_header` -- Trame, the sort, on host; `ambre_trame::tests::chrome_forms::a_range_a_peer_moves_leaves_the_levels_and_the_focus` -- Trame, the sort in a browser; `ambre_trame::ui::validation_form_state::tests::a_rule_a_peer_changes_keeps_the_typed_values` -- Trame, the validation, on host; `ambre_trame::ui::protection_form_state::tests::a_peer_takes_nothing_the_user_typed`; `ambre_trame::ui::name_form_state::tests::a_peer_takes_nothing_the_user_typed`; `ambre_trame::ui::cond_format_form_state::tests::a_peer_takes_nothing_the_user_typed`; `ambre_trame::ui::view_form_state::tests::a_deleted_view_keeps_what_the_user_typed`; `ambre_trame::ui::number_pattern_form_state::tests::what_the_user_writes_stays_until_the_cell_has_it` | none | verified |

### 1.2 A floating menu is placed

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-003` | `POST` | A floating menu MUST stay inside the viewport: it flips at an edge, and pins to the origin when it is larger than the viewport. | this spec section 2 | `ambre_chrome::context_menu::tests::right_overflow_flips_horizontally`; `::bottom_overflow_flips_vertically`; `::corner_overflow_flips_both_axes` -- each flip; `::menu_larger_than_viewport_pins_to_origin` -- the clamp that would otherwise place it off-screen, over an arithmetic held in a free function, which is why it is testable at all | none | verified |
| `CHROME-085` | `FRAME` | Placing a menu that already fits MUST NOT move it off the point it was raised from. | this spec section 2 | `ambre_chrome::context_menu::tests::no_overflow_keeps_click_point` -- the placement returns the click point unchanged, which is what keeps the flip from becoming an unconditional offset | none | verified |
| `CHROME-111` | `POST` | A press outside an open floating menu MUST close it and run nothing. A press inside it MUST NOT close it. | this spec section 2 | `ambre_chrome::chrome_ui::a_press_outside_closes_the_floating_menu_and_one_inside_does_not` -- a press raised on a row keeps the menu, and one raised on a control beside it closes the menu with no command run | none | verified |
| `CHROME-112` | `FRAME` | A disabled menu row MUST NOT run its command, from the keyboard or from the pointer. | this spec section 2 | `ambre_chrome::chrome_ui::a_disabled_row_runs_nothing_from_the_keyboard_or_the_pointer` -- Enter, Space and a click on the disabled row run nothing, and the menu stays open | none | verified |
| `CHROME-113` | `FAIL` | A press after a floating menu is unmounted MUST NOT throw. | this spec section 2 | `ambre_chrome::chrome_ui::a_press_after_the_floating_menu_is_unmounted_throws_nothing` -- regression: the menu is unmounted and its owner disposed, as a `Show` hides its children, then a press on the page raises no error | none | verified |

### 1.3 A key event is resolved

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-005` | `FAIL` | A key event MUST resolve to a modelled key or be rejected; an unmodelled key MUST NOT reach a command. | this spec section 2; `ambre-spec-commands.md` | `ambre_commands::keybinding::tests::named_keys_map`; `::function_keys_in_range`; `::single_printable_char_maps` -- what resolves; `::function_keys_out_of_range_rejected`; `::unmodelled_keys_rejected` -- the refusal, which is the half that keeps an unknown key from binding a command by accident | none | verified |

### 1.4 A control renders, and reports a click

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-010` | `POST` | A control MUST show the state the Logic thread reported. | this spec section 2; `ambre-spec-commands.md` | `ambre_chrome::chrome_ui::command_states_defaults`; `::command_states_single_writer_propagates`; `::command_states_unknown_id_is_noop` -- one writer reaches the right signal and leaves its neighbours alone | none | verified |
| `CHROME-013` | `POST` | A shared formatting control MUST report a change. | this spec section 2 | `ambre_chrome::chrome_ui::format_toggle_reflects_pressed_and_reports_clicks` -- a real click is dispatched and the callback fires once; `::font_size_select_lists_presets_plus_auto_entry` -- the same shape for a select | none | verified |
| `CHROME-109` | `POST` | A colour picked with an alpha, as `#rrggbbaa` spells it, MUST carry that alpha into a colour that holds one. | this spec section 2 | `ambre_chrome::color::tests::a_picked_alpha_reaches_the_colour_that_holds_one` -- the alpha reaches a colour with an alpha, set or unset, and a colour with none drops it; `::parse_hex_reads_an_eight_digit_spelling_with_its_alpha` | none | verified |
| `CHROME-110` | `POST` | A colour picked without an alpha, as a swatch or `#rrggbb` spells it, MUST keep the alpha of the colour it replaces. | this spec section 2 | `ambre_chrome::color::tests::a_repaint_keeps_the_alpha_of_the_current_colour` -- a translucent colour keeps its alpha, an unset one reads as opaque | none | verified |
| `CHROME-105` | `POST` | The format bar MUST hang above the anchor it is handed, show each control with its pressed state, and report a press of that control alone. | this spec section 2; `CHROME-013` | `ambre_chrome::chrome_ui::the_format_bar_hangs_its_controls_and_reports_a_press` -- the placement, the three pressed states, and one press reported | none | verified |
| `CHROME-014` | `POST` | A status-bar chip MUST start collapsed, and a press on it MUST open it. | this spec section 2 | `ambre_chrome::chrome_ui::zoom_chip_renders_readout_from_signal_and_starts_collapsed`; `::perf_chip_renders_fps_from_signal_and_starts_collapsed` -- the menu element is absent on mount, and two presses on the perf chip open and close its detail | none | verified |
| `CHROME-086` | `POST` | A control MUST follow its signal when the value changes, not only when it mounts. | this spec section 2 | `ambre_chrome::chrome_ui::the_zoom_readout_follows_its_signal`; `::the_fps_readout_follows_its_signal` -- each changes the signal after the mount and reads the DOM after a reactive tick | none | verified |
| `CHROME-087` | `FRAME` | A control MUST NOT change the state it displays: the click leaves as a report and the value comes back from the Logic thread. | this spec section 2; `ambre-spec-commands.md` | `ambre_chrome::chrome_ui::a_toggle_reports_its_click_and_waits_for_the_value` -- the click is reported and the pressed state stays put until the test writes the answer | none | verified |
| `CHROME-753` | `FRAME` | A control MUST keep its element in the page for as long as it shows, and a change of its state or its label MUST update that element. | `ambre-spec-ui.md section 2` (`UI-THREAD-001`) | `ambre_app::shell::kept::a_control_built_again_is_reported`; `ambre_app::shell::prose_walk::walk_prose`; `ambre_app::shell::trame_walk::walk_trame`; `ambre_app::shell::toile_walk::walk_toile`; `ambre_app::shell::murmure_walk::walk_murmure` -- wasm tier, each walk compares the controls before and after each press, each selection and each write of another member. A control built again that no line of the walk names with its cause fails | none | verified |

### 1.5 A modal opens, and closes

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-011` | `POST` | A modal MUST suspend the frame loop while it is open. | this spec section 2; `ambre-spec-frame.md`, `CANVAS-012` | `ambre_chrome::chrome_ui::a_modal_follows_its_signal_and_holds_the_loop_while_open` -- the shared modal takes the shell's hold on open; ci-gate -- the rustc driver of `crates/ambre-primitives`, run by `just primitives` in the CI `lint` job, reads each path once it resolves, so an alias, a re-export and a macro name what they reach. It refuses the `<dialog>` element of the toolkit, the browser's dialog element and a `create_element("dialog")` outside `crates/ambre-chrome/src/dialog.rs`, so no modal opens without it (`ambre_primitives::driver::chrome::a_modal_a_macro_writes_or_concat_spells_is_refused_outside_the_shared_dialog`, `ambre_primitives::driver::chrome::a_static_subtree_the_toolkit_writes_as_html_is_read_where_the_inert_element_takes_it`); `ambre_belt::frame::tests::a_modal_stops_the_frames_and_escape_gives_them_back` -- the browser tier: the palette opened by its chord, and the page issues no draw call for a second. A page script installed before boot counts the WebGL draw calls | none | verified |
| `CHROME-012` | `POST` | Setting a modal's open signal MUST show the element. | this spec section 2 | `ambre_chrome::chrome_ui::a_modal_follows_its_signal_and_holds_the_loop_while_open` | none | verified |
| `CHROME-091` | `POST` | Clearing a modal's open signal MUST hide the element. | this spec section 2 | `ambre_chrome::chrome_ui::a_modal_follows_its_signal_and_holds_the_loop_while_open` | none | verified |
| `CHROME-088` | `POST` | Escape and a click on the backdrop MUST close a modal. | this spec section 2 | `ambre_chrome::chrome_ui::a_backdrop_click_dismisses_the_modal_and_clears_its_signal`; `::a_native_close_clears_the_signal_and_the_modal_reopens` -- Escape is the browser's own close, which the second test drives; `ambre_belt::frame::tests::a_modal_stops_the_frames_and_escape_gives_them_back` -- the browser tier: a trusted Escape from the driver closes the palette modal in the whole application | none | verified |
| `CHROME-092` | `POST` | A dismissed modal MUST clear its signal. | this spec section 2 | `ambre_chrome::chrome_ui::a_backdrop_click_dismisses_the_modal_and_clears_its_signal`; `::a_native_close_clears_the_signal_and_the_modal_reopens` -- the second opens the modal again after the dismissal | none | verified |
| `CHROME-106` | `FRAME` | A close that lands after its modal opened again MUST NOT close it, clear its signal, give the frame loop back or notify its caller. | this spec section 2; `CHROME-092` | `ambre_chrome::chrome_ui::a_close_landing_after_a_reopen_leaves_the_modal_open` -- the signal is cleared and set again before the queued event lands; `::a_close_landing_before_the_reopen_shows_undoes_nothing` -- the event lands once the modal is asked for again, and before it shows | none | verified |
| `CHROME-089` | `FRAME` | Closing a modal MUST NOT leave the frame loop suspended. | this spec section 2; `ambre-spec-frame.md`, `CANVAS-012` | `ambre_chrome::chrome_ui::a_modal_follows_its_signal_and_holds_the_loop_while_open`; `::a_backdrop_click_dismisses_the_modal_and_clears_its_signal`; `::an_open_modal_unmounted_releases_the_loop` -- each close path returns the hold; `ambre_canvas::frame::tests::a_closed_modal_resumes_only_what_it_suspended` -- a release keeps the loop paused while the route is away; `ambre_belt::frame::tests::a_modal_stops_the_frames_and_escape_gives_them_back` -- the browser tier: the draw calls resume once a real Escape closes the palette | none | verified |

### 1.6 A drag drives a control

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-015` | `POST` | A control driven by a drag MUST coalesce the burst into one command. | this spec section 2 | `ambre_chrome::chrome_ui::a_burst_runs_once_with_its_last_value`; ci-gate -- the rustc driver of `crates/ambre-primitives`, run by `just primitives` in the CI `lint` job, reads each path once it resolves, so an alias, a re-export and a macro name what they reach. It refuses a range or colour input type, read where the attribute call takes it, on a UI-thread control whose own handler reaches no `Debouncer`, through closures and bindings (`ambre_primitives::driver::chrome::a_drag_control_a_macro_writes_is_refused_unless_its_handler_debounces`, `ambre_primitives::driver::chrome::a_static_subtree_the_toolkit_writes_as_html_is_read_where_the_inert_element_takes_it`). A debounced control in the same file frees no other control (`ambre_primitives::driver::chrome::a_second_control_in_a_file_rides_no_guard_of_the_first`) | none | verified |
| `CHROME-090` | `FRAME` | Coalescing a burst MUST NOT drop its last value. | this spec section 2 | `ambre_chrome::chrome_ui::a_burst_runs_once_with_its_last_value` | none | verified |
| `CHROME-689` | `POST` | A press MUST run the held call of a burst before the element under the pointer hears the press. | this spec section 2; `CHROME-090` | `ambre_chrome::chrome_ui::a_press_runs_the_held_call_first` | none | verified |

### 1.7 Go back home

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-204` | `POST` | A click on the way home in the header MUST move the address bar to the home screen, from any page. | this spec section 2; `ambre-spec-launcher.md`, `CHROME-042` | `ambre_app::shell::app_root::root::tests::the_header_links_home_and_names_the_open_document` -- wasm tier, a click on the way home, the first row of the Ambre menu, from a document address leaves the address bar on `/`, which the frame loop reads | none | verified |
| `CHROME-205` | `FRAME` | Going home from the header MUST NOT reload the page. | this spec section 2; `ambre-spec-launcher.md`, `CHROME-042` | `ambre_app::shell::app_root::root::tests::the_header_links_home_and_names_the_open_document` -- wasm tier, the header mounted before the click is still in the page after it, which a reload would remove | none | verified |

### 1.8 The status bar is read

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-273` | `OBS` | The status bar MUST be 32 pixels tall and lay its controls on one line. | this spec section 2 | `ambre_toile::tests::chrome_ui::the_band_holds_one_line_and_its_zoom_menu_ends_on_the_fits_and_a_note` -- wasm tier, under the shell stylesheet: the band of the board, the widest, measures 32 pixels and every child sits inside it | none | verified |
| `CHROME-270` | `OBS` | The zoom chip MUST read its factor as a whole percent, with no space before the sign, followed by a chevron. | this spec section 2; `CHROME-206` | `ambre_chrome::chrome_ui::the_zoom_readout_follows_its_signal` -- `125%`, then `200%` after a change; `ambre_toile::tests::chrome_ui::the_band_holds_one_line_and_its_zoom_menu_ends_on_the_fits_and_a_note` -- the readout and its chevron | none | verified |
| `CHROME-271` | `OBS` | The zoom menu MUST list, under the ladder, the fit commands its application offers, the zoom to the selection only while something is selected, and then a note naming the range of the application. | this spec section 2; `ambre-spec-zoom.md` | `ambre_toile::tests::chrome_ui::the_band_holds_one_line_and_its_zoom_menu_ends_on_the_fits_and_a_note` -- the ladder, Fit to window, Zoom to selection and the note, the zoom to the selection gone with nothing selected, and a row running its command; `ambre_app::host::prose::view::tests::the_zoom_chip_closes_the_band_and_zooms_the_page` -- the page offers Fit to window alone, and its note names 25% to 400%; `ambre_app::shell::trame_entries::the_zoom_entries_scale_the_grid` | none | verified |
| `CHROME-274` | `OBS` | The zoom menu MUST open above its chip and end at the chip's right edge. | this spec section 2 | `ambre_toile::tests::chrome_ui::the_band_holds_one_line_and_its_zoom_menu_ends_on_the_fits_and_a_note` -- wasm tier, the boxes of the menu and of the chip under the shell stylesheet | none | verified |
| `CHROME-601` | `OBS` | Each step of the ladder of the zoom menu MUST be 35 px tall, within 1 px, at 13 px. | this spec section 2; `CHROME-271` | `ambre_toile::tests::chrome_ui::a_step_of_the_zoom_menu_is_35_px_tall` -- wasm tier, each step of a board's ladder under the theme and the shell stylesheet, in both themes | none | verified |
| `CHROME-625` | `OBS` | The zoom menu MUST take the height of the canvas over its chip, so a canvas tall enough shows the ladder, the fits and the note with no scroll. | this spec section 2; `CHROME-271`; `CHROME-274` | `ambre_toile::tests::chrome_ui::the_zoom_menu_takes_the_room_over_its_chip` -- wasm tier, under the theme and the shell stylesheet: the open menu may grow to the height of the window less the header, the status bar and the clearance of 14 px | none | verified |
| `CHROME-272` | `OBS` | A view toggle of the status bar MUST show an icon, a short label and whether it is pressed. A narrow band of Prose drops the label (`PROSE-UI-564`). | this spec section 2; `CHROME-149` | `ambre_toile::tests::chrome_ui::the_grid_toggle_and_the_board_section_show_their_state_and_act` -- the grid toggle of the board; `ambre_app::host::prose::view::tests::the_zoom_chip_closes_the_band_and_zooms_the_page` -- the ruler toggle of the page | none | verified |
| `CHROME-275` | `OBS` | The status bar of the page MUST offer a Page breaks toggle beside the ruler toggle. | this spec section 2; `PROSE-UI-297` | `ambre_app::host::prose::view::tests::the_zoom_chip_closes_the_band_and_zooms_the_page` -- wasm tier, the Page breaks toggle follows the ruler toggle, labelled and pressed | none | verified |
| `CHROME-276` | `OBS` | The status bar of the grid MUST offer a Gridlines toggle and a Headers toggle. A press hides or shows the separators or the header strips of this user's grid alone. | this spec section 2; `CHROME-149` | `ambre_trame::tests::chrome_ui::the_gridlines_and_headers_toggles_show_their_state_and_write_the_look` -- wasm tier, the two labelled toggles, their pressed state and the look each press writes; `ambre_trame::ui::renderer::tests::hidden_gridlines_and_headers_draw_no_separator_and_no_strip` -- no separator, no strip, the cells from the corner; `ambre_trame::ui::grid::tests::group1::hiding_the_headers_starts_the_cells_at_the_corner` -- the strips take no room and no press reaches a header | none | verified |
| `CHROME-277` | `OBS` | The status bar of the board MUST offer a Snap toggle of its own beside the grid toggle. | this spec section 2; `TOILE-UI-428` | `ambre_toile::tests::chrome_ui::the_snap_toggle_sits_beside_the_grid_and_acts` -- wasm tier, the toggle follows the grid toggle, shows the snap of this user and runs its command; `ambre_toile::ui::view::driver::view_tests::the_snap_toggle_turns_the_snap_on_for_this_user_alone` -- the command turns the snap of this user on and back off (`TOILE-UI-434`) | none | verified |
| `CHROME-502` | `OBS` | The Snap toggle of the board MUST read pressed exactly while this user keeps the snap on. | this spec section 2; `CHROME-277`; `TOILE-UI-434` | `ambre_toile::tests::chrome_ui::the_snap_toggle_sits_beside_the_grid_and_acts` -- wasm tier, off by default, on once this user turns the snap on, off again once they turn it off; `ambre_toile::ui::view::driver::view_tests::the_snap_toggle_turns_the_snap_on_for_this_user_alone` -- the look the toggle reads follows each press | none | verified |
| `CHROME-278` | `OBS` | The zoom menu of the grid MUST offer Fit to window, and that of the page a zoom to the selection while something is selected. Fit to window of the grid MUST show its used range whole from the first cell, with the objects over the cells. | this spec section 2; `CHROME-271`; `PROSE-UI-298`; `ambre-spec-zoom.md` | `ambre_trame::tests::chrome_ui::the_zoom_menu_of_the_grid_offers_fit_to_window` -- wasm tier, the grid ends its menu on Fit to window, adds the zoom to the selection over a range, and a row runs its command; `ambre_trame::ui::commands::tests::fit_to_window_answers_ctrl_alt_0_and_ctrl_shift_0` -- the row asks the Logic thread for the used range; `ambre_trame::logic::tests::group4::used_range_query_answers_the_used_range_and_writes_nothing`; `ambre_trame::logic::floating::tests::a_fit_counts_the_chart_past_the_cells`; `ambre_trame::ui::grid::tests::viewport::fit_to_window_shows_the_used_range_from_the_first_cell` -- the used range whole from the first cell, the selection kept; `ambre_prose::tests::chrome_keys::the_zoom_menu_of_the_page_offers_the_zoom_to_the_selection` -- wasm tier, the page offers the row while text is selected, and the palette reaches the view; `ambre_prose::ui::zoom::tests::a_zoom_to_the_selection_fits_its_lines_and_keeps_it` -- the selected lines fill the height, no wider than the page fits, the first at the top | none | verified |
| `CHROME-279` | `INV` | The zoom to the selection MUST answer `Shift+2` on the board. The page and the grid MUST leave `Shift+2` to the character it types. | this spec section 3; `CHROME-271`; `CHROME-387` | `ambre_toile::ui::commands::tests::zoom_to_selection_answers_shift_2` -- the keymap resolves the chord and the row shows it; `ambre_toile::tests::chrome_keys::the_zoom_to_selection_chord_runs_on_the_board_and_yields_to_a_text_field` -- wasm tier, the board runs the row and a text field keeps its character; `ambre_toile::tests::chrome_ui::the_band_holds_one_line_and_its_zoom_menu_ends_on_the_fits_and_a_note` -- the row names `Shift+2`; `ambre_prose::ui::commands::tests::shift_2_stays_a_character_of_the_page`; `ambre_trame::ui::commands::tests::shift_1_and_shift_2_stay_characters_of_the_grid` -- no chord of the page or the grid holds `Shift+2` | none | verified |
| `CHROME-387` | `INV` | Fit to window MUST answer `Ctrl+Alt+0` and `Ctrl+Shift+0` in Prose and in Toile, and `Shift+1` too in Toile. | this spec section 3; `CHROME-271`; `ambre-spec-zoom.md section 3` | `ambre_prose::ui::commands::tests::fit_to_window_answers_ctrl_alt_0_and_ctrl_shift_0`; `ambre_toile::ui::commands::tests::fit_to_window_answers_ctrl_alt_0_ctrl_shift_0_and_shift_1` -- the keymap of each table resolves the chords to the command, and the palette shows the first; `ambre_prose::tests::chrome_keys::the_fit_chord_reaches_the_view` -- wasm tier, the chord and the palette land on the signal the zoom row sets; `ambre_toile::tests::chrome_keys::the_fit_chord_runs_on_the_board_and_yields_to_a_text_field` -- wasm tier, the board runs the zoom row and a text field keeps its character; `ambre_chrome::command::digit_tests::shift_or_ctrl_alt_reads_the_key_and_altgr_reads_the_character` -- `Shift+1` and `Ctrl+Shift+0` read the key on every layout, and the `@` of AltGr stays text; `ambre_commands::tests::the_zoom_chords_step_the_zoom_in_every_application` -- `Ctrl+Shift+0` is no reset of the zoom | none | verified |
| `CHROME-388` | `INV` | The Fit to window of the grid MUST answer `Ctrl+Alt+0` and `Ctrl+Shift+0`. | this spec section 3; `CHROME-278`; `CHROME-387` | `ambre_trame::ui::commands::tests::fit_to_window_answers_ctrl_alt_0_and_ctrl_shift_0` -- the keymap resolves both chords to the command, the palette shows the first, and `Ctrl+0` stays the reset; `ambre_trame::ui::commands::tests::shift_1_and_shift_2_stay_characters_of_the_grid` -- `Shift+1` stays a character of a cell | none | verified |
| `CHROME-581` | `INV` | A chord of Shift and a bracket key, without AltGr, MUST read the bracket of the key, whatever character Shift types. | this spec section 3; `ambre-spec-shell.md section 4` (`CHROME-345`) | `ambre_chrome::command::digit_tests::a_shifted_bracket_reads_the_key` | none | verified |

### 1.9 The screenshots are seeded

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CHROME-347` | `OBS` | The seed of the chrome screenshots MUST rename each document to the name the mockup gives it, through the rename of the home screen. | `ambre-spec-testing.md section 4`; `ambre-spec-launcher.md` | `ambre_belt::chrome_shots::tests::the_seed_holds_the_content_of_the_chrome_mockup` -- browser tier, the card of each document shows `Letter to members`, `Budget 2027` or `Customer journey workshop` once the rename is sent | none | verified |
| `CHROME-348` | `OBS` | The seed MUST sign in the user `Alice Martin`, whose avatar reads the initials of the mockup avatar, `AM`. | `ambre-spec-testing.md section 4`; `PROFILE-002` | `ambre_belt::chrome_shots::tests::the_seed_holds_the_content_of_the_chrome_mockup` -- browser tier, the avatar of the header reads `AM` in each document | none | verified |
| `CHROME-349` | `OBS` | The seed MUST make the two peers of the mockup members of each document, and each peer MUST open it. | `ambre-spec-testing.md section 4`; `ambre-spec-presence.md` | `ambre_belt::chrome_shots::tests::the_seed_holds_the_content_of_the_chrome_mockup` -- browser tier, each peer opens each document from its invite link, and the share dialog of the user lists both | none | verified |
| `CHROME-350` | `OBS` | The seeded letter MUST hold the page the mockup draws and the figures its status bar reads: 312 words on 2 pages. | `ambre-spec-testing.md section 4` | `ambre_belt::chrome_shots::tests::the_seed_holds_the_content_of_the_chrome_mockup` -- browser tier, the status bar of the letter reads `312 words` and `page 1 of 2` | none | verified |
| `CHROME-351` | `OBS` | The seeded workbook MUST hold the tabs of the mockup in its order, `Expenses` first, its numbers under the format `#,##0`, and the `selection` state MUST select `B2:D5`. | `ambre-spec-testing.md section 4` | `ambre_belt::chrome_shots::tests::the_seed_holds_the_content_of_the_chrome_mockup` -- browser tier, the tabs read `Expenses`, `Income` and `Summary`, and the panel of the selection the shots make names `B2:D5`, `12 cells` and the custom number format of the workbook | none | verified |
| `CHROME-352` | `OBS` | The seeded board MUST show the shapes, the labels and the note of the mockup at its zoom of 75 %, and the `selection` state MUST select the rectangle `Discovery`. | `ambre-spec-testing.md section 4` | `ambre_belt::chrome_shots::tests::the_seed_holds_the_content_of_the_chrome_mockup` -- browser tier, the zoom chip reads `75 %`, the click of the shots selects a rectangle, and a selection of all counts the 7 elements the seed lands | none | verified |
| `CHROME-367` | `OBS` | Each step of the board seed MUST be checked on the screen or in the panel, and the first step that fails MUST stop the seed. | `ambre-spec-testing.md section 4`; `CHROME-352` | `ambre_belt::chrome_shots::tests::the_seed_holds_the_content_of_the_chrome_mockup` -- browser tier, the seed reads the colour of each shape it lands, and the panel of each element it selects again | none | verified |
| `CHROME-392` | `OBS` | The board seed MUST stroke the arrow of the mockup 2 px wide, in the muted ink `#595248` of the light mockup. | `ambre-spec-testing.md section 4`; `CHROME-352`; `TOILE-046` | `ambre_belt::chrome_shots::tests::the_seed_holds_the_content_of_the_chrome_mockup` -- browser tier, the seed selects the arrow again, and its panel reads a stroke width of 2 and the ink `#595248` | none | verified |
| `CHROME-393` | `OBS` | The board seed MUST set the words of the note in the serif face at 10 pt, the step of the size list nearest the 13 px the mockup draws. | `ambre-spec-testing.md section 4`; `CHROME-352` | `ambre_belt::chrome_shots::tests::the_seed_holds_the_content_of_the_chrome_mockup` -- browser tier, the seed selects the note again, and its panel reads `Serif` and `10` | none | verified |
| `CHROME-394` | `OBS` | The shots MUST open the letter at 100 %, the zoom the mockup draws, on each device whose status bar offers a zoom menu. | `ambre-spec-testing.md section 4`; `PROSE-UI-296` | `ambre_belt::chrome_shots::tests::the_seed_holds_the_content_of_the_chrome_mockup` -- browser tier, the zoom menu of the letter offers `100%` and the seed picks it | none | verified |
| `CHROME-395` | `OBS` | A shot of the workbook MUST select from the origin of the grid, whatever scroll an earlier pass left. | `ambre-spec-testing.md section 4`; `CHROME-351` | `ambre_belt::chrome_shots::tests::the_seed_holds_the_content_of_the_chrome_mockup` -- browser tier, the grid scrolls down three pages, and the selection of the shots still names `B2:D5` | none | verified |
| `CHROME-396` | `OBS` | Each Chrome the shots drive MUST name the language `en-US`, so a time reads as the browser locale formats it there. | `ambre-spec-testing.md section 4`; `MURMURE-418` | `ambre_belt::driver::tests::every_chrome_names_english` -- the switch `--lang=en-US` and the accepted language `en-US` | none | verified |
| `CHROME-619` | `OBS` | The seed MUST create each document through the launcher, so each takes the defaults a new document of a user takes. | `ambre-spec-testing.md section 4`; `TOILE-UI-440`; `LOCALE-019` | `ambre_belt::chrome_shots::tests::the_seed_holds_the_content_of_the_chrome_mockup` -- browser tier, the board panel reads a grid of `20 px`, and the status bar of the workbook reads the grouped sum `12,580` of `B2:D5` | none | verified |
| `CHROME-620` | `OBS` | The seeded board MUST hold the two frames of the mockup panel, `Customer journey` with 5 items and `Loose ideas` with 9, out of sight of every shot. | `ambre-spec-testing.md section 4`; `CHROME-352`; `TOILE-IO-140` | `ambre_belt::chrome_shots::tests::the_seed_holds_the_content_of_the_chrome_mockup` -- browser tier, the seed drops the frames right of the items, and waits until the Frames section names each frame with its count | none | verified |
| `CHROME-630` | `OBS` | The board seed MUST type each label of the mockup into its shape, so the band of the board reads `20 items`: three shapes, the note, the two frames and their 14 notes. | `ambre-spec-testing.md section 4`; `CHROME-352`; `TOILE-309` | `ambre_belt::chrome_shots::tests::the_seed_holds_the_content_of_the_chrome_mockup` -- browser tier, the seed draws `First trial` and `Retention` with their tools, types each label after `Enter` and reads it in the head of the panel, the band reads `20 items` with nothing selected, and a select-all announces 20 elements | none | verified |

* **Budget.** none: the chrome renders in the DOM, off the frame loop, and
  `ambre-spec-budgets.md` budgets no chrome operation. What it does spend on the frame is the pause
  of `CHROME-011`, which saves rather than costs.
* **Boundary.** none: `UI-THREAD-004` and `UI-THREAD-049` ban a network, crypto and persistence
  path on this thread, and the toolkit adds no exception. Its manifest names no transport and no
  crypto crate, which is the crate-graph fact `CHROME-001` and `CHROME-002` are read off.
* **Verification.** 89 `verified`, 1 `unimplemented`. What holds is a crate-graph fact, placement
  arithmetic, or a component mounted in a headless document and driven past its mount. The modal
  rows rest on one shared element, which a gate keeps the only one, and on a hold the loop counts.
  The drag rows rest on one debouncer, which a gate keeps every drag control behind.
---

## 2. MODEL

**CRDT containers.** none. The chrome holds view state and the display payload the Logic thread
pushed; every mutation leaves it as a command (`UI-THREAD-020`).

**The layout.** One CSS grid, five rows, each a slot the application fills. The toolkit lays out
whatever it is handed and names no application.

| Row | Holds | Optional |
|---|---|---|
| header | the Ambre menu with the way home, the name of the open document, the sync state, the share action, the avatar menu | no |
| command bar | the channel header of Murmure; Prose, Trame and Toile lay out none (`CHROME-159`) | yes |
| formula bar | a reference box and a content input | yes |
| content | one canvas element, or several side by side, plus the input pipe of `ambre-spec-text-input.md` | no |
| tab strip | a band of document tabs, such as a spreadsheet's sheets | yes |
| status bar | the caption, the statistics of the application, its view toggles, the frame chip and, at its end, the zoom chip | yes |

The content row owns the canvas element, so the drawing buffer is sized to a grid cell rather than
to the window (`CHROME-009`). A view that shows several lists, such as a channel and a thread in
Murmure, puts one canvas in each cell of the row. Each canvas is sized by its own cell.

Each application declares the optional rows it lays out, and an absent row renders no element
(`CHROME-199`). The formula bar is Trame's alone. No application lays out the tab strip: Trame's
sheet tabs sit in the status bar (`CHROME-162`). Which region holds each
command, and which bars no application lays out, is `ambre-spec-shell.md`. Trame, Toile and
Prose show their zoom at the end of the status bar alone (`CHROME-206`). A Prose page formats
from the bar over its selection, so it lays out no command bar.

**What the toolkit ships.**

| Component | Behaviour | State |
|---|---|---|
| the shell | the grid above, and the canvas cell | built |
| the floating menu | placement, flip, roving focus, first-letter typeahead, Escape and click-outside | built |
| the modal | the native dialog element, plus the pause and resume of the frame loop | built |
| the toasts | four severities, a dwell per severity, dismiss on click, one live region, one optional action button | built |
| the status chips | the caption, the zoom read-out with its preset menu, the frame read-out with a panel the application supplies | built |
| the formatting controls | a toggle, a size select, a family picker, a colour popover, and a debouncer for a drag | built |
| the format bar | the bar over a selection, which Prose and Murmure hand their controls | built |
| the keybinding half | a key event to a modelled chord, for a keymap to resolve | built |
| the shortcut chip | one chord, rendered the same way in a menu, a tooltip and a palette | built |
| the command palette | one overlay listing every command the application declares, filtered by a substring of the label | built; the entries of an application and the `>` prefix are design |
| the sidebar and the panels | a resizable region beside the content, such as the context panel of `ambre-spec-shell.md` | design |

**The command path, and the one direction it runs.** A trigger names a command, and the command
reaches the Logic thread. The mutation comes back as an event, the dispatcher writes the store, and
the control redraws. The chrome never shortens that loop by writing the store itself
(`CHROME-010`).

1. a click, a chord or a menu entry invokes a command identifier;
2. the launcher maps it to a command for the Logic thread, and sends it;
3. the mutation returns as an event the dispatcher drains;
4. the dispatcher writes the toggle and enabled signals -- it is their single writer;
5. every view of that command redraws, whichever trigger started it.

The identifier, the keymap and the registry that will describe a command once are
`ambre-spec-commands.md`, and are not restated here.

**The floating menu, and the arithmetic under it.** Placement is a pure function of the click point,
the menu size and the viewport size. Each axis that would overflow anchors at `point - size`,
clamped to zero. The DOM read stays in the effect and the decision is a host-tier function, which is
why `CHROME-003` has five tests and no browser.

**The modal.** The native dialog element supplies the focus trap and the inertness of the page
behind it, along with Escape and the backdrop. The component adds two things and no more. It keeps
the open signal and the element agreeing in both directions (`CHROME-012`). It also fires the
callbacks that pause and resume the frame loop (`CHROME-011`). A blur over a frozen canvas then
costs nothing.

**A late close.** The element's close event is queued, so a modal can open again before the event of
its last close lands. That event then describes a state already gone, and the component ignores it
(`CHROME-106`). A close asked by the open signal gives the loop back and tells its caller at once, so
nothing waits for the event. An event that lands 150 ms late was measured on a busy page.

**The application's own chrome.** An application builds its specific components on this toolkit, in
its own crate. Those are a formula bar, a filter popover, a selection toolbar and a style
inspector. The rule is one line, shared upstream and specific in the application crate. The crate
graph holds it (`CHROME-002`).

**A form.** A form is a chrome screen that decides: it holds input the user has not sent yet, and a
rule says what that input becomes. Its form state is one plain value, and each change goes through
one function. That function takes a form message, which names what happened, and returns the asks,
which the view carries out. A form is tested on the host, with no browser (`CHROME-693`).

A screen that only shows values and runs commands holds no form state. `ai/ambre-rust-style.md`
says how to write a form.

**Code:** `crates/ambre-chrome/src/app_shell.rs` holds the grid, and
`crates/ambre-chrome/src/context_menu.rs` the menu and its placement function.
`crates/ambre-chrome/src/palette.rs` holds the command palette and its filter,
`crates/ambre-chrome/src/dialog.rs` the modal, `crates/ambre-chrome/src/toast.rs` the toasts,
and `crates/ambre-chrome/src/status.rs` the chips. `crates/ambre-chrome/src/format.rs`,
`font.rs` and `color.rs` hold the formatting controls, `crates/ambre-chrome/src/debounce.rs` the
debouncer, and `crates/ambre-chrome/src/command.rs` the store and the key translation. The wiring
that mounts them is `crates/ambre-app/src/shell/app_root/root.rs`, and the belt is
`crates/ambre-chrome/tests/chrome_ui.rs`.

---

## 3. SURFACE

| Trigger | Behaviour |
|---|---|
| a right-click on the content | the menu opens under the pointer, flipped at an edge |
| an arrow key in an open menu | the highlight moves and the DOM focus follows it |
| a letter typed in an open menu | the highlight jumps to the next entry starting with it |
| Escape, or a click outside an open menu | the menu closes, and the click still reaches what is under it |
| a menu entry, a toolbar button or a chord | the same command runs, whichever of the three raised it |
| a modal opens | the page behind it goes inert and the canvas freezes on its last frame |
| Escape or a backdrop click on a modal | the modal closes and the canvas resumes |
| an action reports something | a toast appears, and dismisses itself after four seconds, seven for an error |
| a click on a toast | it dismisses immediately |
| a press on the action of a toast | the action runs once and the toast leaves; the toast waits while the focus or the pointer is in it |
| a click on the zoom chip | the preset ladder opens above it, the current factor marked, then the fit commands and a note (`CHROME-271`); each step 35 px tall (`CHROME-601`) |
| `Ctrl+Alt+0` or `Ctrl+Shift+0`, or `Shift+1` on a board | Fit to window, as its row of the zoom menu runs it (`CHROME-387`, `CHROME-388`) |
| `Shift+2` on a board | the zoom to the selection, as its row of the zoom menu runs it (`CHROME-279`) |
| a click on a view toggle | the view of this user changes, and nothing is written (`CHROME-272`) |
| a click on the frame chip | the panel the application supplied unfolds under it |
| a formatting control is used | it reports the change, and it redraws once the document confirms it |

**A command in no menu is reachable through the palette, and only there.** Ctrl+K opens the palette
in both applications. It lists the whole table of the booted application, and a substring of the
label narrows the list (`CHROME-008`). The palette is why every command carries a label
(`ambre-spec-commands.md`, `UI-THREAD-019`).

**A command that cannot run stays in the palette, off.** The owner ruled it on 2026-12-26. A row
that left would read as a command that does not exist. So the row stays under its name, faint, with
its reason where its chord was (`CHROME-727`), and Enter only announces it (`CHROME-728`). Each
application answers one question, why a command is off where the caret is.

The bars, the panel, the menus and the palette all ask it, so they agree.

**A choice already made is checked.** A command that gives the document what it has changes nothing.
Its row stays on, and a check mark takes the slot of its glyph (`CHROME-733`).
A chord asks nothing first: the view asks the same question of the state it holds, and a notice
gives the reason. The palette does not list the command that opens it.

**The palette of Prose, Trame and Toile ends on five shell rows.** They follow the table of the
application, in the order of the shared chrome mockup (`CHROME-008`). Each row acts as the
control it repeats:

| Row | Tag | Chord | What it does |
|---|---|---|---|
| Show the panel | Status bar | `Ctrl+.` | opens a collapsed context panel (`CHROME-465`) |
| Back to home | Ambre menu | none | opens the home, as All documents does (`CHROME-466`) |
| Dark theme | Avatar menu | none | switches the theme, as Theme of the avatar menu does (`CHROME-467`) |
| Settings | Avatar menu | `Ctrl+,` | opens the settings dialog (`CHROME-468`) |
| Sign out | Avatar menu | none | asks the threads to end the session (`CHROME-469`) |

A Murmure page keeps the palette of its own mockup, with no shell row.

**An application may add entries to the palette.** Murmure lists its channels and its direct
messages there. The entries of the application come first, and the commands follow
(`CHROME-093`). A query that starts with `>` drops the entries and lists the commands alone
(`CHROME-094`). An application that adds no entry sees no change.

**The palette draws its rows as the shared chrome mockup does.** The empty query reads `Search for
a command or a setting...` (`CHROME-280`). A command row shows its glyph, its name, its chord and
its home region as a tag (`CHROME-281`), and the application resolves the glyph. Each region
colours its tag as the mockup does (`CHROME-282`). A foot
names the navigation keys and what the tag says (`CHROME-283`). A query that answers nothing says
so (`CHROME-284`).

Prose, Trame and Toile add a row that finds the typed text (`CHROME-718`).

The palette lies high and narrow, as the mockup draws it (`CHROME-376`). Its scrim darkens the page
without a blur, and it is lighter than the scrim of a dialog.

---

## 4. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The chrome is DOM, and the content is not | a canvas widget framework | it is roughly two years of work to reach parity with an existing toolkit, and it still has to rebuild a hidden DOM tree for accessibility. A menu, a modal and a toolbar are what a browser is good at -- focus, tab order, screen readers, text selection and input methods all come free and correct, and none of them is on a frame path. Recomposing a rasterized DOM layer beside a canvas costs the compositor nothing per frame, so the argument for the canvas was never a performance one |
| A modal is the native dialog element | a component that traps focus and paints its own backdrop | the focus trap, the inertness of the rest of the page, Escape and the backdrop are four behaviours that are hard to get right and already correct in every browser. Reimplementing them buys a styling hook and costs four bugs |
| A menu is placed by arithmetic, not by the browser | CSS anchor positioning | it is too recent to rely on across browsers, for a decision that is two comparisons and a clamp |
| A menu is placed by arithmetic, not by the browser | a positioning library | it takes a dependency for those same two comparisons, and it takes the placement out of a pure function -- which is what makes this the one piece of floating-menu behaviour with a test |
| The toggle store has one writer | optimistic local state in each control, reconciled on the event | a control that flips itself on click is right until the command fails, is refused, or is undone from elsewhere -- and then it lies, silently, until something else repaints it. One writer means the interface can only show what the document actually holds |
| The contextual bar, never a ribbon | an office-style ribbon as the default | a ribbon is dense, adapts badly to a narrow window and is hostile on a phone. One bar showing what the selection can do carries the same commands in less space, and a ribbon remains generable from the registry later as an option |
| The shared toolkit carries only what two applications share | every application's chrome in the shared crate | a component in the shared crate that one application uses is a dependency inversion with no payoff, and it is how a shared crate learns the name of an application. The line is the crate graph, which the compiler holds |
| A drag is debounced by the caller, not by the command | debouncing inside the command dispatch | a slider and a text field want different quiet periods, and a command that debounced itself would have to guess one. The debouncer is a value a component keeps, which is why the rule is about the caller and not about the command |
| One form state per form | one form state per panel | each section of a panel then needs its share of one state, so the application needs a registry of its own. The spike that ended before 2026-12-26 read 19 KB more in Main |
| The frame chip is shared and its panel is not | a per-application status bar built from scratch | each application would invent its own read-out for a frame rate that reads the same everywhere. The timings behind it are per renderer, so the chip is one component and the panel is a slot |

---

## 5. NOT BUILT, AND NOT YET RULED

* **Four floating shells exist and `CHROME-004` names one.** The shared menu has the placement
  arithmetic and the keyboard model. Trame's filter popover, the find panel and Toile's
  selection toolbar each have their own, and reuse only the value controls. The three keyboard
  models are not the same model.
* **Closing a menu does not restore focus.** The roving tabindex moves the DOM focus into the menu
  and nothing puts it back on Escape. A keyboard user therefore lands on the document body. No row
  covers it, and `ambre-spec-accessibility.md` is where the rule would go.
* **The launcher's confirmation dialog is not the shared modal.** It opens the element directly, so
  it gets the focus trap and misses the pause of `CHROME-011`. It is harmless where it sits, because
  the loop is already paused behind the launcher. It is the counter-example that shows nothing
  enforces the rule.
* **Nothing rules on what the palette does beyond the label.** The palette matches a substring of
  the label, in declaration order. It searches neither a command's category nor its identity, and it
  keeps no list of recent commands. No rule asks for any of the three.
* **The sidebar and the resizable panels have no code.** The layout has no row for them, so an
  application that wants one has nowhere to put it.
* **Nothing bounds the toasts.** They stack without limit and each one holds its own timer, so a
  burst of errors covers the interface for seven seconds.
* **A menu entry carries its label, so a command in two menus has two.** That is `UI-THREAD-019`,
  and it is stated there rather than here.

---

## 6. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| What the canvas and the DOM each own, and the two queues between them | `ambre-spec-ui.md section 2` |
| The command identifier, the keymap and the registry a command is described in | `ambre-spec-commands.md` |
| Where the design tokens come from, and how a theme switch reaches both sides | `ambre-spec-design-tokens.md` |
| What a copy and a paste carry | `ambre-spec-clipboard.md` |
| The keyboard, the input method and the clipboard events over the canvas | `ambre-spec-text-input.md` |
| The roving focus, the live regions and what a screen reader is told | `ambre-spec-accessibility.md` |
| What a narrow window changes, and where the breakpoints are | `ambre-spec-adaptive-layout.md` |
| The home screen, the sign-in panel and the document list | `ambre-spec-launcher.md` |
| The share dialog's trust step, and the fingerprint it shows | `ambre-spec-key-verification.md` |
| When a frame runs, and what a paused loop holds | `ambre-spec-frame.md` |
| How a command reaches the Logic thread, and what comes back | `ambre-spec-architecture.md section 2` |
