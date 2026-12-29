# AMBRE -- FEATURE: MANAGING THE STYLES OF A DOCUMENT

**Type:** Vertical (feature)

> A user makes a style from the text in front of them, edits it, renames it and deletes it. A
> paragraph that names a style follows it, so one edit restyles every heading of a report. A
> panel section says which level of the cascade gives each property the user sees.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The cascade these rules extend is
`features/ambre-spec-prose-inline-styles.md section 3`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-STYLE-001` | `INV` | A style MUST keep its id when a user renames it: a block and a run name the id, never the name. | this spec section 3 | `ambre_prose::logic::styles::tests::a_rename_keeps_the_id_every_block_names` | none | verified |
| `PROSE-STYLE-002` | `INV` | A deleted style MUST stay in the document, marked deleted, so an undo and a late peer still find it. | this spec section 3 | `ambre_prose::logic::styles::tests::a_deleted_style_leaves_the_list_and_the_cascade_reads_through_it` | none | verified |
| `PROSE-STYLE-003` | `INV` | The cascade MUST skip the fields of a deleted style and read on through its parent. | this spec section 3; `features/ambre-spec-prose-inline-styles.md` (`PROSE-FEAT-365`) | `ambre_prose::logic::styles::tests::a_deleted_style_leaves_the_list_and_the_cascade_reads_through_it` | none | verified |
| `PROSE-STYLE-004` | `INV` | A block or a run that names a deleted style MUST take its format from the nearest live parent, else from the built-in of its block type. | this spec section 3; `features/ambre-spec-prose-inline-styles.md` (`PROSE-FEAT-366`) | `ambre_prose::logic::styles::tests::a_deleted_style_leaves_the_list_and_the_cascade_reads_through_it` | none | verified |
| `PROSE-STYLE-005` | `INV` | The parent of a style MUST be of its kind: a paragraph style or a built-in for a paragraph style, a character style for a character style. | this spec section 3 | `ambre_prose::logic::styles::tests::a_parent_must_be_of_the_same_kind_and_close_no_cycle` | none | verified |
| `PROSE-STYLE-006` | `INV` | Where several live styles take the place of one built-in, every peer MUST resolve that built-in to the one of least id. | this spec section 3; `features/ambre-spec-prose-inline-styles.md` (`PROSE-FEAT-361`) | `ambre_prose::logic::styles::tests::several_overrides_resolve_to_the_one_of_least_id` | none | verified |
| `PROSE-STYLE-007` | `INV` | The style of the next paragraph MUST NOT pass from a parent to a style based on it. | this spec section 3, the next paragraph | `ambre_prose::logic::styles::tests::a_split_at_the_end_opens_a_paragraph_of_the_next_style` | none | verified |
| `PROSE-STYLE-008` | `INV` | A list item with no list kind of its own MUST take the list kind of its paragraph style. | this spec section 3, the list style; `features/ambre-spec-prose-lists.md section 3` | `ambre_prose::logic::styles::tests::a_style_that_numbers_makes_list_items_that_follow_it` | none | verified |
| `PROSE-STYLE-009` | `INV` | Each gesture of this document MUST be one step of the history: one undo takes all of its writes back. | this spec section 3; `features/ambre-spec-prose-undo.md section 1` | `ambre_prose::logic::styles::tests::a_style_made_of_a_selection_takes_its_settings_and_names_every_block`; `ambre_prose::logic::styles::tests::an_edit_writes_one_field_and_a_reset_takes_it_back` | none | verified |
| `PROSE-STYLE-010` | `OBS` | The style list MUST NOT offer a deleted style. | this spec section 4 | `ambre_prose::logic::styles::tests::a_deleted_style_leaves_the_list_and_the_cascade_reads_through_it` | none | verified |
| `PROSE-STYLE-011` | `OBS` | Two live styles of one name MUST both show in the style list, the one of greater id with a number after its name. | this spec section 3, two styles of one name | `ambre_prose::ui::style_list::tests::the_list_offers_the_built_ins_then_each_kind_by_name` | none | verified |
| `PROSE-STYLE-012` | `OBS` | The style list MUST draw each name in the face, the size, the weight and the colour of its style. | this spec section 4, the style list | `ambre_prose::logic::style_list::tests::each_row_reads_the_look_of_its_style` -- host, the looks; `ambre_prose::tests::chrome_styles::the_style_list_draws_each_name_in_its_style` -- wasm tier, the drawn rows | none | verified |
| `PROSE-STYLE-013` | `OBS` | The style list MUST offer the built-ins in their order, then the paragraph styles of the document by name, then its character styles by name. | this spec section 4, the style list; `features/ambre-spec-prose-toolbar.md` (`PROSE-UI-294`) | `ambre_prose::ui::style_list::tests::the_list_offers_the_built_ins_then_each_kind_by_name` | none | verified |
| `PROSE-STYLE-014` | `OBS` | Each row of the style list MUST expose its name and its kind to the accessibility tree. | this spec section 4; `features/ambre-spec-prose-accessibility.md section 3` | `ambre_prose::ui::style_list::tests::each_row_names_its_kind` | none | verified |
| `PROSE-STYLE-015` | `OBS` | Over a caret or a selection, the Style section MUST show the style list, then New style, Update to match and Edit style. | this spec section 4, the panel; `1-Foundations/ambre-spec-shell.md section 2` | `ambre_prose::tests::chrome_styles::the_style_section_shows_the_list_then_its_actions` -- wasm tier | none | verified |
| `PROSE-STYLE-016` | `OBS` | With nothing in focus, the panel MUST show a Styles section after Default styles, one row per live style. | this spec section 4, the panel; `features/ambre-spec-prose-toolbar.md` (`PROSE-UI-291`) | `ambre_prose::tests::chrome_styles::the_styles_section_shows_one_row_per_style` -- wasm tier, one row per style with Rename and Delete | none | verified |
| `PROSE-STYLE-017` | `OBS` | The edit view MUST draw a field the style does not set in the faint ink, with the name of the style that gives it. | this spec section 4, the edit view | `ambre_prose::logic::format_source::tests::the_sources_of_a_style_name_its_own_fields_and_its_parent` -- host, own and parent rows; `ambre_prose::ui::format_source::tests::a_field_the_style_does_not_set_names_what_gives_it` -- host, the name; `ambre_prose::tests::chrome_styles::an_inherited_field_reads_faint_with_its_source` -- wasm tier, the faint field and its source | none | verified |
| `PROSE-STYLE-018` | `OBS` | The edit view of an edited built-in MUST offer Reset to built-in where another style offers Delete. | this spec section 4, the edit view | `ambre_prose::tests::chrome_styles::an_edited_built_in_offers_reset_where_a_style_offers_delete` -- wasm tier | none | verified |
| `PROSE-STYLE-085` | `OBS` | The Based on field of a style with no parent MUST read None. | this spec section 4, the edit view | `chrome_styles::a_style_with_no_parent_is_based_on_none` -- wasm tier, the field, with a parent and with none | none | verified |
| `PROSE-STYLE-086` | `INV` | A list item that names no style MUST read the style List, and List MUST read on through Body in a document that sets no List. | this spec section 3, the style List | `ambre_prose::logic::document::sheet::tests::list_reads_on_through_body` -- with no List, and under a List that sets one field; `ambre_prose::logic::interop::apply::style_files_tests::the_items_of_a_new_document_leave_under_the_list_style` -- the item stores no name | none | verified |
| `PROSE-STYLE-019` | `OBS` | The Format source section MUST name, for each property of the text at the caret, the level of the cascade that gives it. | this spec section 3, the format source | `ambre_prose::logic::format_source::tests::each_property_names_the_level_that_gives_it` -- host, direct, parent style and document default; `ambre_prose::logic::format_source::tests::a_heading_reads_its_weight_and_size_from_the_built_in` -- host, the built-in level; `ambre_prose::tests::chrome_styles::the_format_source_closes_the_panel_folded_with_one_row_per_property` -- wasm tier, the rows; `ambre_app::shell::prose_off::show_the_format_source_leaves_page_setup` -- wasm tier, the section shows from Page setup too | none | verified |
| `PROSE-STYLE-020` | `OBS` | A property that a parent of the style gives MUST name that parent after the style the block names. | this spec section 3, the format source | `ambre_prose::logic::format_source::tests::each_property_names_the_level_that_gives_it` -- host, a parent named after Lead; `ambre_prose::ui::format_source::tests::a_row_speaks_its_property_value_and_level` -- host, the words; `ambre_prose::tests::chrome_styles::the_format_source_closes_the_panel_folded_with_one_row_per_property` -- wasm tier, Lead from Body | none | verified |
| `PROSE-STYLE-021` | `OBS` | Over a selection, the Format source section MUST read the first character of the selection. | this spec section 3, the format source | `ambre_prose::logic::format_source::tests::each_property_names_the_level_that_gives_it` -- host, two selections that start on different characters | none | verified |
| `PROSE-STYLE-022` | `OBS` | Each row of the Format source section MUST expose its property, its value and its level to the accessibility tree. | this spec section 4; `features/ambre-spec-prose-accessibility.md section 3` | `ambre_prose::ui::format_source::tests::a_row_speaks_its_property_value_and_level` -- host, the line each row speaks; `ambre_prose::tests::chrome_styles::the_format_source_closes_the_panel_folded_with_one_row_per_property` -- wasm tier, a table of rows with their labels | none | verified |
| `PROSE-STYLE-023` | `OBS` | The palette MUST list each command of this document under its name, homed in the context panel. | this spec section 4, the palette; `CHROME-008` | `ambre_prose::ui::commands::tests::the_palette_lists_each_style_command_homed_in_the_panel` -- host, the six titles and their home; `ambre_prose::tests::chrome_styles::the_palette_unfolds_the_format_source` -- wasm tier, the palette opens the section | none | verified |
| `PROSE-STYLE-024` | `OBS` | On a phone, the format sheet MUST hold the Style section, and the edit view MUST fill the sheet. | this spec section 4, the phone; `features/ambre-spec-prose-toolbar.md` (`PROSE-UI-333`) | `ambre_app::shell::prose_phone::a_phone_sheet_holds_the_style_section_and_the_edit_view` -- wasm tier, a frame of 370 px under the shell stylesheet | none | verified |
| `PROSE-STYLE-025` | `CONC` | A deletion concurrent with an application of the same style MUST leave both peers drawing the block in the format of the parent. | this spec section 2; this spec section 3 | `ambre_prose::logic::styles::peer_tests::two_peers_keep_two_styles_of_one_name_and_a_delete_writes_no_block` | none | verified |
| `PROSE-STYLE-026` | `CONC` | Two peers setting one field of one style to two values MUST resolve the same one. | this spec section 2; `features/ambre-spec-prose-inline-styles.md` (`PROSE-FEAT-184`) | `ambre_prose::logic::styles::peer_tests::two_values_of_one_field_resolve_alike` | none | verified |
| `PROSE-STYLE-027` | `CONC` | Two peers editing one built-in for the first time MUST both keep their field. | this spec section 2; this spec section 3, a built-in | `ambre_prose::logic::styles::peer_tests::two_first_edits_of_one_built_in_merge_into_one_override` | none | verified |
| `PROSE-STYLE-088` | `CONC` | A list put on a paragraph and a style a peer gives it at the same moment MUST both stay. | this spec section 3, the style List | `ambre_prose::logic::convergence_tests::a_list_and_a_style_put_on_one_paragraph_at_once_both_stay` | none | verified |
| `PROSE-STYLE-028` | `CONC` | Two peers that set two parents into a cycle MUST resolve every property of both styles alike. | this spec section 2; `features/ambre-spec-prose-inline-styles.md` (`PROSE-FEAT-365`) | `ambre_prose::logic::styles::peer_tests::two_parents_set_into_a_cycle_resolve_alike` | none | verified |
| `PROSE-STYLE-029` | `CONC` | A rename concurrent with a deletion of one style MUST leave the style deleted on both peers. | this spec section 2 | `ambre_prose::logic::styles::peer_tests::a_rename_against_a_deletion_leaves_the_style_deleted` | none | verified |
| `PROSE-STYLE-030` | `CONC` | Two peers creating two styles of one name MUST both keep their style. | this spec section 2; this spec section 3, two styles of one name | `ambre_prose::logic::styles::peer_tests::two_peers_keep_two_styles_of_one_name_and_a_delete_writes_no_block` | none | verified |
| `PROSE-STYLE-079` | `CONC` | While the edit view of a style is open, a peer's edit of that style MUST reach the view. | this spec section 4, the edit view | `ambre_prose::logic::styles::peer_tests::a_peer_edit_of_the_style_in_the_edit_view_reaches_it` -- host, two peers, then a closed view that reads nothing; `ambre_prose::tests::chrome_styles::a_closed_edit_view_stops_reading_its_style` -- wasm tier, the close sends the stop | none | verified |
| `PROSE-STYLE-083` | `OBS` | While the edit view of a style is open, an undo or a redo MUST reach its values, and a style that a peer, an undo or a redo takes out of the document MUST close the view. | this spec section 4, the edit view | `ambre_prose::logic::styles::peer_tests::an_undo_and_a_peer_deletion_reach_the_edit_view` -- host, two peers; `ambre_prose::tests::chrome_styles::a_lost_style_closes_its_edit_view` -- wasm tier, the view closes for its own style alone | none | verified |
| `PROSE-STYLE-084` | `OBS` | With nothing in focus, the Styles section MUST list the live styles of the document as it stands: on a page just opened, and after a peer, a write from the section or an undo changed one. | this spec section 4, the panel; `PROSE-STYLE-016` | `ambre_prose::ui::input_tests::the_styles_listed_with_nothing_in_focus_follow_the_document` -- host, a peer's style, a rename, its undo and a deletion | none | verified |
| `PROSE-STYLE-080` | `INV` | A style that a version 7 build wrote MUST read as a live style with no next style and no numbering. | this spec section 3; `ambre-spec-prose-schema.md section 7` | `ambre_prose::logic::document::schema::tests::a_version_7_style_opens_live_with_no_next_style_and_no_numbering` -- host, a version 7 snapshot through the gate | none | verified |
| `PROSE-STYLE-031` | `IO` | A Word export MUST write no deleted style. | this spec section 3, the files | `ambre_prose::logic::interop::apply::style_files_tests::a_deleted_style_leaves_no_entry_and_its_paragraph_names_its_parent` -- host, both formats through the codec and back | none | verified |
| `PROSE-STYLE-077` | `IO` | A Word export MUST write a paragraph that names a deleted style under the style it resolves to. | this spec section 3, the files | `ambre_prose::logic::interop::apply::style_files_tests::a_deleted_style_leaves_no_entry_and_its_paragraph_names_its_parent` -- host, both formats through the codec and back | none | verified |
| `PROSE-STYLE-032` | `IO` | An OpenDocument export MUST write no deleted style. | this spec section 3, the files | `ambre_prose::logic::interop::apply::style_files_tests::a_deleted_style_leaves_no_entry_and_its_paragraph_names_its_parent` -- host, both formats through the codec and back | none | verified |
| `PROSE-STYLE-078` | `IO` | An OpenDocument export MUST write a paragraph that names a deleted style under the style it resolves to. | this spec section 3, the files | `ambre_prose::logic::interop::apply::style_files_tests::a_deleted_style_leaves_no_entry_and_its_paragraph_names_its_parent` -- host, both formats through the codec and back | none | verified |
| `PROSE-STYLE-033` | `IO` | A style a user made MUST read back from a Word export with its name, its parent, its next style and its fields. | this spec section 3, the files; `features/ambre-spec-prose-import-export.md` (`PROSE-IO-133`) | `ambre_prose::logic::interop::apply::style_files_tests::a_style_a_user_made_reads_back_with_its_parent_next_and_fields` -- host, both formats through the codec and back; `ambre_docx::tests::roundtrip::a_document_with_its_own_styles_reads_back_whole` -- host, the codec alone | none | verified |
| `PROSE-STYLE-034` | `IO` | A style a user made MUST read back from an OpenDocument export with its name, its parent, its next style and its fields. | this spec section 3, the files; `features/ambre-spec-prose-import-export.md` (`PROSE-IO-144`) | `ambre_prose::logic::interop::apply::style_files_tests::a_style_a_user_made_reads_back_with_its_parent_next_and_fields` -- host, both formats through the codec and back; `ambre_odt::tests::styles::the_next_style_a_style_names_reads_back_with_it` -- host, the codec alone | none | verified |
| `PROSE-STYLE-035` | `IO` | A paragraph style that carries a numbering MUST read back from a Word export with that numbering. | this spec section 3, the files | `ambre_prose::logic::interop::apply::style_files_tests::a_numbered_style_reads_back_with_its_numbering` -- host, both formats through the codec and back; `ambre_docx::tests::style_numbering::a_numbered_style_reads_back_with_its_numbering` -- host, the codec alone | none | verified |
| `PROSE-STYLE-036` | `IO` | A paragraph style that carries a numbering MUST read back from an OpenDocument export with that numbering. | this spec section 3, the files | `ambre_prose::logic::interop::apply::style_files_tests::a_numbered_style_reads_back_with_its_numbering` -- host, both formats through the codec and back; `ambre_odt::tests::styles::a_numbered_style_reads_back_with_its_numbering` -- host, the codec alone | none | verified |
| `PROSE-STYLE-037` | `IO` | An edited built-in MUST read back from an OpenDocument export as a style that takes the place of that built-in. | this spec section 3, the files; `features/ambre-spec-prose-import-export.md` (`PROSE-IO-147`) | `ambre_prose::logic::interop::apply::style_files_tests::an_edited_built_in_reads_back_in_the_place_of_its_built_in` -- host, both formats through the codec and back; `ambre_prose::logic::interop::apply::export_styles::tests::a_style_leaves_under_the_id_of_its_role_or_of_its_live_parent` -- host, the ids; `ambre_odt::tests::styles::a_style_in_the_place_of_a_role_takes_the_odf_name_of_the_role` -- host, the codec alone | none | verified |
| `PROSE-STYLE-038` | `IO` | A Word or an OpenDocument import MUST land the next style that each style of the file names. | this spec section 3, the files | `ambre_prose::logic::interop::apply::style_files_tests::a_style_a_user_made_reads_back_with_its_parent_next_and_fields` -- host, both formats through the codec and back; `ambre_odt::tests::styles::the_next_style_a_style_names_reads_back_with_it` -- host, the codec alone | none | verified |
| `PROSE-STYLE-039` | `IO` | A paragraph style of a Word or an OpenDocument file that numbers its paragraphs MUST land as a paragraph style that carries that numbering. | this spec section 3, the files | `ambre_prose::logic::interop::apply::style_files_tests::a_numbered_style_reads_back_with_its_numbering` -- host, both formats through the codec and back | none | verified |
| `PROSE-STYLE-081` | `IO` | A style id with a colon MUST leave an OpenDocument export under a name with no colon, and an import MUST read it back under the same id. | this spec section 3, the files | `ambre_odt::tests::styles::a_style_id_with_a_colon_leaves_as_an_ncname_and_reads_back` -- host, the codec: a paragraph style, its parent and next, and a character style | none | verified |
| `PROSE-STYLE-082` | `IO` | A Word and an OpenDocument export MUST keep the style a list item names, and an import MUST land the item back in that style. | this spec section 3, the files | `ambre_prose::logic::interop::apply::style_files_tests::a_list_item_reads_back_in_the_style_it_names` -- host, both formats through the codec and back; `ambre_convert::engine::prose::md_write::tests::the_style_a_list_item_names_is_reported_as_dropped` -- host, Markdown reports the style lost; `ambre_convert::engine::prose::html_write::tests::the_style_a_list_item_names_is_reported_as_dropped` -- host, HTML the same | none | verified |

### 1.2 Apply a list style

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-STYLE-087` | `FRAME` | Putting a list on a paragraph or taking it off MUST NOT change a style its writer picked. | this spec section 3, the style List | `ambre_prose::logic::selection::tests::a_list_keeps_the_style_its_writer_picked` -- a bullet, a number and a box, on and off | none | verified |
| `PROSE-STYLE-040` | `POST` | A paragraph style that carries a numbering MUST make each paragraph of the selection a list item that names it. | this spec section 3, the list style | `ambre_prose::logic::styles::tests::a_style_that_numbers_makes_list_items_that_follow_it` | none | verified |
| `PROSE-STYLE-041` | `POST` | A style with no numbering MUST make a paragraph of each item of the selection that has no list kind of its own. | this spec section 3, the list style | `ambre_prose::logic::styles::tests::a_style_with_no_numbering_makes_paragraphs_of_items_without_a_kind` | none | verified |
| `PROSE-STYLE-042` | `FRAME` | Applying a list style MUST NOT change the text, the marks, or a block outside the selection. | this spec section 3, the list style | `ambre_prose::logic::styles::tests::a_style_with_no_numbering_makes_paragraphs_of_items_without_a_kind` | none | verified |

### 1.3 Create a style from the selection

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-STYLE-043` | `POST` | A paragraph style made from a selection MUST carry each property the first block sets over its own style, and no other. | this spec section 3, create from the selection | `ambre_prose::logic::styles::tests::a_style_made_of_a_selection_takes_its_settings_and_names_every_block` | none | verified |
| `PROSE-STYLE-044` | `POST` | The new paragraph style MUST take the style of that first block as its parent. | this spec section 3, create from the selection | `ambre_prose::logic::styles::tests::a_style_made_of_a_selection_takes_its_settings_and_names_every_block` | none | verified |
| `PROSE-STYLE-045` | `POST` | Every block of the selection MUST name the new style, with none of the own settings the style took. | this spec section 3, create from the selection | `ambre_prose::logic::styles::tests::a_style_made_of_a_selection_takes_its_settings_and_names_every_block` | none | verified |
| `PROSE-STYLE-046` | `POST` | A character style made from a range inside one paragraph MUST carry the marks the whole range shares. | this spec section 3, create from the selection | `ambre_prose::logic::styles::tests::a_character_style_takes_the_shared_marks_and_names_the_range` | none | verified |
| `PROSE-STYLE-047` | `POST` | Every character of that range MUST name the new character style, with none of the marks the style took. | this spec section 3, create from the selection; `features/ambre-spec-prose-import-export.md` (`PROSE-IO-138`) | `ambre_prose::logic::styles::tests::a_character_style_takes_the_shared_marks_and_names_the_range` | none | verified |
| `PROSE-STYLE-048` | `POST` | The new style MUST take an id that no other peer can mint. | this spec section 3, the ids | `ambre_prose::logic::styles::tests::a_style_made_of_a_selection_takes_its_settings_and_names_every_block` | none | verified |
| `PROSE-STYLE-049` | `FAIL` | Given an empty name or the name of a live style, the command MUST write nothing and MUST say why beside the name field. | this spec section 3, two styles of one name | `ambre_prose::logic::styles::tests::an_empty_or_taken_name_is_refused_and_writes_nothing`; `ambre_prose::ui::style_list::tests::the_name_field_refuses_an_empty_or_taken_name`; `ambre_prose::tests::chrome_styles::a_taken_name_stays_in_the_field_with_its_reason` -- wasm tier, the reason shows under the field | none | verified |
| `PROSE-STYLE-050` | `FRAME` | Creating a style MUST NOT change the text, an anchor, another style, or a block outside the selection. | this spec section 3, create from the selection | `ambre_prose::logic::styles::frame_tests::a_create_leaves_the_text_and_whatever_lies_outside_the_selection` | none | verified |

### 1.4 Edit a property of a style

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-STYLE-051` | `POST` | An edit MUST write the one field it names into the style. | this spec section 3, edit a style; `features/ambre-spec-prose-inline-styles.md` (`PROSE-FEAT-367`) | `ambre_prose::logic::styles::tests::an_edit_writes_one_field_and_a_reset_takes_it_back`; `ambre_prose::tests::chrome_styles::edit_style_opens_the_edit_view_and_its_controls_write_into_the_style` -- wasm tier, a control of the edit view writes one field | none | verified |
| `PROSE-STYLE-052` | `POST` | A reset of a field MUST remove it from the style, so the field comes from the parent again. | this spec section 3, edit a style; `ambre-spec-prose-schema.md` (`PROSE-096`) | `ambre_prose::logic::styles::tests::an_edit_writes_one_field_and_a_reset_takes_it_back`; `ambre_app::shell::prose_paragraph::the_cross_of_a_style_gives_a_value_back_to_its_parent` -- wasm tier, from the cross | none | verified |
| `PROSE-STYLE-053` | `POST` | An edit of a built-in MUST write into the live style that takes its place, else into a new one that does. | this spec section 3, a built-in; `ambre-spec-prose-schema.md` (`PROSE-093`) | `ambre_prose::logic::styles::tests::an_edit_of_a_built_in_writes_into_one_override` | none | verified |
| `PROSE-STYLE-054` | `POST` | A change of the parent MUST keep each field the style sets itself. | this spec section 3, edit a style | `ambre_prose::logic::styles::tests::a_parent_must_be_of_the_same_kind_and_close_no_cycle` | none | verified |
| `PROSE-STYLE-055` | `FAIL` | Given a value its grammar refuses, a parent that closes a cycle or is of the other kind, or a next style that is no paragraph style, the edit MUST write nothing and say why. | this spec section 3, edit a style; `features/ambre-spec-prose-inline-styles.md` (`PROSE-FEAT-022`) | `ambre_prose::logic::styles::tests::a_parent_must_be_of_the_same_kind_and_close_no_cycle`; `ambre_prose::logic::styles::tests::an_edit_writes_one_field_and_a_reset_takes_it_back` | none | verified |
| `PROSE-STYLE-056` | `FRAME` | An edit MUST NOT write a block, a run, or another style. | this spec section 3, edit a style | `ambre_prose::logic::styles::tests::an_edit_a_rename_and_a_deletion_write_no_block` | none | verified |

### 1.5 Update a style to match the selection

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-STYLE-057` | `POST` | The style of the first block MUST take each property that block sets over it. | this spec section 3, update to match | `ambre_prose::logic::styles::tests::an_update_to_match_moves_the_settings_into_the_style` | none | verified |
| `PROSE-STYLE-058` | `POST` | Every block of the selection that names the style MUST lose the own settings the style took. | this spec section 3, update to match | `ambre_prose::logic::styles::tests::an_update_to_match_moves_the_settings_into_the_style` | none | verified |
| `PROSE-STYLE-059` | `FAIL` | Given a first block that sets nothing over its style, the command MUST write nothing, and its control MUST read disabled. | this spec section 3, update to match | `ambre_prose::logic::styles::tests::an_update_to_match_moves_the_settings_into_the_style`; `ambre_prose::tests::chrome_styles::update_to_match_reads_disabled_with_nothing_to_match` -- wasm tier | none | verified |
| `PROSE-STYLE-060` | `FRAME` | Updating a style MUST NOT write a block outside the selection, or another style. | this spec section 3, update to match | `ambre_prose::logic::styles::frame_tests::an_update_to_match_leaves_the_other_blocks_and_styles` | none | verified |

### 1.6 Rename a style

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-STYLE-061` | `POST` | A rename MUST write the name of the style alone. | this spec section 3, the ids | `ambre_prose::logic::styles::tests::a_rename_keeps_the_id_every_block_names` | none | verified |
| `PROSE-STYLE-062` | `POST` | F2 on a row of the Styles section MUST open the name of its style in a field. | this spec section 4, the keys | `ambre_prose::tests::chrome_styles::f2_on_a_row_opens_its_name_in_a_field` -- wasm tier | none | verified |
| `PROSE-STYLE-063` | `FAIL` | Given a built-in, an empty name or the name of another live style, a rename MUST write nothing and say why. | this spec section 3, a built-in; this spec section 3, two styles of one name | `ambre_prose::logic::styles::tests::a_rename_keeps_the_id_every_block_names`; `ambre_prose::logic::styles::tests::an_edit_of_a_built_in_writes_into_one_override` | none | verified |
| `PROSE-STYLE-064` | `FRAME` | A rename MUST NOT write a block or a run. | this spec section 3, the ids | `ambre_prose::logic::styles::tests::an_edit_a_rename_and_a_deletion_write_no_block` | none | verified |

### 1.7 Delete a style

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-STYLE-065` | `POST` | After a deletion, the style MUST read as deleted. | this spec section 3, delete a style | `ambre_prose::logic::styles::tests::a_deleted_style_leaves_the_list_and_the_cascade_reads_through_it` | none | verified |
| `PROSE-STYLE-066` | `POST` | A deletion MUST show a notice that names the style, the count of paragraphs it restyles, and Undo. | this spec section 3, delete a style | `ambre_prose::logic::styles::notice_tests::a_deletion_names_its_style_and_count_and_its_undo_restores_it` -- host, the event and the restore; `ambre_prose::logic::styles::notice_tests::an_undo_after_the_name_was_taken_writes_nothing` -- host; `ambre_prose::ui::style_list::tests::the_notice_of_a_deletion_names_the_style_and_its_count` -- host, the words; `ambre_prose::tests::chrome_styles::a_deletion_shows_a_notice_whose_undo_restores_the_style` -- wasm tier, the notice and its Undo | none | verified |
| `PROSE-STYLE-067` | `POST` | An undo of a deletion MUST give the style back to every block and run that named it. | this spec section 3, delete a style | `ambre_prose::logic::styles::tests::a_deleted_style_leaves_the_list_and_the_cascade_reads_through_it` | none | verified |
| `PROSE-STYLE-068` | `POST` | Deleting a style that takes the place of a built-in MUST give back the settings of that built-in. | this spec section 3, a built-in | `ambre_prose::logic::styles::tests::an_edit_of_a_built_in_writes_into_one_override` | none | verified |
| `PROSE-STYLE-069` | `POST` | The Delete key on a row of the Styles section MUST delete its style. | this spec section 4, the keys | `ambre_prose::tests::chrome_styles::the_delete_key_on_a_row_deletes_its_style` -- wasm tier | none | verified |
| `PROSE-STYLE-070` | `FAIL` | Given a built-in that no stored style takes the place of, a deletion MUST write nothing. | this spec section 3, a built-in | `ambre_prose::logic::styles::tests::an_edit_of_a_built_in_writes_into_one_override` | none | verified |
| `PROSE-STYLE-071` | `FRAME` | A deletion MUST NOT write a block or a run. | this spec section 3, delete a style | `ambre_prose::logic::styles::tests::an_edit_a_rename_and_a_deletion_write_no_block` | none | verified |

### 1.8 Press Enter at the end of a styled paragraph

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-STYLE-072` | `POST` | A split at the end of a paragraph whose style names a next style MUST open a paragraph of that next style. | this spec section 3, the next paragraph; `features/ambre-spec-prose-text-editing.md` (`PROSE-038`) | `ambre_prose::logic::styles::tests::a_split_at_the_end_opens_a_paragraph_of_the_next_style` | none | verified |
| `PROSE-STYLE-073` | `POST` | A next style that is deleted MUST open a paragraph of the style of the paragraph it ends. | this spec section 3, the next paragraph | `ambre_prose::logic::styles::tests::a_split_at_the_end_opens_a_paragraph_of_the_next_style` | none | verified |
| `PROSE-STYLE-074` | `FRAME` | The split MUST NOT change the style of the paragraph it ends. | this spec section 3, the next paragraph | `ambre_prose::logic::styles::tests::a_split_at_the_end_opens_a_paragraph_of_the_next_style` | none | verified |

### 1.9 Clear one property from the format source

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-STYLE-075` | `POST` | The clear of a direct row MUST remove that one property from every character or block of the selection. | this spec section 3, the format source | `ambre_prose::logic::format_source::tests::a_clear_takes_one_direct_property_off_the_selection` -- host, a mark and an indent over two blocks; `ambre_prose::tests::chrome_styles::the_clear_of_a_direct_row_asks_to_take_its_property_off` -- wasm tier, the direct row alone | none | verified |
| `PROSE-STYLE-076` | `FRAME` | The clear MUST NOT touch another property, a style, or an anchor. | this spec section 3, the format source; `features/ambre-spec-prose-inline-styles.md` (`PROSE-FEAT-182`) | `ambre_prose::logic::format_source::tests::a_clear_takes_one_direct_property_off_the_selection` -- host, the bold, the style, the sheet and the text stay | none | verified |

* **Budget.** The named-styles row of `ambre-spec-budgets.md section 6` bounds the read
  (`PROSE-162`). A deleted style stays in the store, so it counts against that row.
* **Boundary.** none of its own: a style is a document write, and `ZK-001` seals it before it
  leaves the client.
* **Verification.** 88 `verified`. Every row is unbuilt and lands with its Story.

---

## 2. WHAT EACH USER SEES

Two peers over one report. No row has a test yet: the last column names the row that will hold it.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| deletes the style Lead | applies Lead to a paragraph at the same moment | Lead, marked deleted; the paragraph names it | the paragraph in the format of Body, the parent of Lead | not built -- `PROSE-STYLE-025` |
| sets the size of Lead to 14 | sets the size of Lead to 16 | one of the two | one size, the same on both screens | not built -- `PROSE-STYLE-026` |
| sets the colour of Heading 1 | sets the space before Heading 1 | one style that takes the place of Heading 1, with both fields | every heading of level 1 in the colour, with the space | not built -- `PROSE-STYLE-027` |
| bases Note on Aside | bases Aside on Note | a cycle of two | the same format for both styles on both screens | not built -- `PROSE-STYLE-028` |
| renames Lead to Intro | deletes Lead | Lead, renamed and deleted | no Intro and no Lead in the list | not built -- `PROSE-STYLE-029` |
| creates Summary from a paragraph | creates Summary from another | two styles, each with its own id | Summary and Summary 2 in the list | not built -- `PROSE-STYLE-030` |
| deletes Lead, then undoes | -- | Lead, live again | each paragraph back in Lead | not built -- `PROSE-STYLE-067` |

---

## 3. MODEL

**Containers.** None of its own. The style store is `styles` of `ambre-spec-prose-schema.md
section 2`: one map per style, one key per field. This document adds four fields to that map,
and the schema table names them. They are the deletion marker `gn`, the next style `nx`, and the
numbering keys `ls` and `lo`. The cascade is `features/ambre-spec-prose-inline-styles.md section 3`.

**The ids.** A style is keyed by an id, and the name is its field `n`. A block names the id in
`s`, and a run names it in the `cs` mark. A rename then writes one field and no block
(`PROSE-STYLE-001`). A style a user makes takes a random 128-bit id: `u:`, then a hyphenated
`Uuid`. Two peers then never mint one id (`PROSE-STYLE-048`).

A Word import keeps the id of the file.

**A built-in.** The ten built-ins are compiled in and never stored (`PROSE-093`). An edit of one
writes into the live style whose `o` names it. With none, it writes into the key `o:` and the
built-in name. Two peers editing one built-in for the first time then write into one map
(`PROSE-STYLE-027`).

Several live styles may still take the place of one built-in after an import. Every peer then
reads the one of least id, so all peers agree (`PROSE-STYLE-006`). A built-in keeps its
name: a rename of one is refused. Delete on an edited built-in reads Reset to built-in.

**The style List.** Every item reads the built-in List, unless its writer picked another style.
The item stores no name for it: its type says so (`PROSE-STYLE-086`). So a paragraph of Body becomes
an item, and an item becomes a paragraph of Body, with no write of a style. A list and a style given
at the same moment then touch two keys, and both stay (`PROSE-STYLE-088`).

A new document sets List to stand its items close (`PROSE-UI-754`). An older document sets no List,
so its items read Body and nothing on its pages moves.

A list button changes the list alone, so a picked style stays (`PROSE-STYLE-087`). A heading or a
quote says what the block is, so it gives way to the list. The style list is the other way: a pick of
List there replaces the style of the paragraph.

**Two styles of one name.** A create and a rename refuse the name of a live style. Two peers can
still create one name at the same moment. Both styles stay, and the list numbers the second by id
order (`PROSE-STYLE-011`). The user then renames one of them.

**Delete a style.** A deletion writes the session's peer id into `gn` and writes no block
(`PROSE-STYLE-071`). The cascade skips the fields of a deleted style and follows its parent
(`PROSE-STYLE-003`). A block that names it then reads as its parent, as Word moves the paragraphs of a
deleted style to its base.

An application that crosses the deletion names the same deleted style
on both peers. Both then draw the parent, with no rule on arrival order (`PROSE-STYLE-025`). An
undo removes `gn`, and every paragraph is back in its style (`PROSE-STYLE-067`).

The deletion raises a notice that names the style, counts the paragraphs that now read as its
parent, and offers Undo (`PROSE-STYLE-066`). That Undo removes `gn` from the entry the deletion
marked, and nothing else. So an edit made after the deletion stays, where the undo of the history
would take it back first. A style that took the name meanwhile keeps it, and the Undo writes
nothing.

**Create from the selection.** The command reads the first block of the selection:

1. The kind is paragraph for a caret or whole paragraphs, character for a range inside one
   paragraph. The name field offers a switch between the two.
2. A paragraph style takes the style of that block as its parent (`PROSE-STYLE-044`).
3. It takes each paragraph field the block sets itself, and each mark that covers the whole text of
   the block. A value equal to what the parent resolves is left out (`PROSE-STYLE-043`).
4. A character style takes the marks the whole range shares, under no parent (`PROSE-STYLE-046`).
5. One commit writes the style, names it on each block or run of the selection, and removes the own
   settings the style took (`PROSE-STYLE-045`, `PROSE-STYLE-047`).

**Update to match.** The command takes the own settings of the first block, as step 3 reads them.
It writes each one into the style that block names, or into its override for a built-in. It then
removes them from each block of the selection that names that style, in the same commit. Other
paragraphs of the style follow on the next layout (`PROSE-FEAT-367`).

**Edit a style.** Each control of the edit view writes one field, in one commit, at once. A reset
removes the key, as `PROSE-096` writes every unset property. A change of parent keeps the own
fields, as Word and LibreOffice keep them. A parent that would close a cycle is refused. A cycle
two peers close at the same moment resolves through the bound of `PROSE-FEAT-365` on both.

**The next paragraph.** A paragraph style may name a next style in `nx`. A split at the end of a
paragraph opens a paragraph of that style; absent, `PROSE-038` and `PROSE-148` decide. The field is
read on the style alone, never through its parents (`PROSE-STYLE-007`). Word and OpenDocument both store
it per style, so an inherited value would change on a round trip.

**The list style.** A paragraph style may carry `ls` and `lo`, the list kind and the numbering of
`features/ambre-spec-prose-lists.md section 3`. Applying it makes each paragraph of the selection a
list item that names it (`PROSE-STYLE-040`). An item reads its own kind first, then its style
(`PROSE-STYLE-008`). A style numbers one level: the depth of an item stays the tree's.

**The format source.** A panel section reads the cascade for the first character of the selection
(`PROSE-STYLE-021`). It shows one row per property: the value, then the level that gives it. The
levels are direct, the character style, the paragraph style with its parents, the built-in and the
document default (`PROSE-STYLE-019`). Word's Reveal Formatting pane reads the same point. A direct row
carries a clear that removes that one property (`PROSE-STYLE-075`).

**The files.** Each field crosses the formats as the table says.

| Field | Word | OpenDocument |
| :--- | :--- | :--- |
| the next style | `w:next` | `style:next-style-name` |
| the parent | `w:basedOn` | `style:parent-style-name` |
| the numbering | `w:numPr` in the `w:pPr` of the style | `style:list-style-name` |
| a deleted style | not written; its paragraphs leave under the style they resolve to | the same |
| an edited built-in | the id of its role: `Normal`, `Heading1`, `Quote`, `SourceCode` | the name of its role: `Standard`, `Heading_20_1`, `Quotations`, `Preformatted_20_Text` |
| a style a user made | its id, `u:` and the uuid | its id, the colon spelled `_3a_`: a style name is an `NCName` |

**The commands** (`ambre_prose::message`, declared in `features/ambre-spec-prose-engine.md
section 3`). Shapes alone:

```rust
/// Which style a command names: a stored one, or a built-in that has no override yet.
pub enum StyleRef { Stored(StyleId), BuiltIn(BuiltInStyle) }

pub enum StyleCommand {
    CreateFromSelection { name: StyleName, kind: StyleKind },
    SetStyleField { style: StyleRef, field: StyleField },
    ResetStyleField { style: StyleRef, key: StyleFieldKey },
    UpdateStyleToMatch,
    RenameStyle { style: StyleId, name: StyleName },
    DeleteStyle { style: StyleId },
}
```

**Code:** none yet. The cascade it extends is `crates/ambre-prose/src/logic/document/style.rs`.

---

## 4. SURFACE

Every command lives in the context panel, its one home (`1-Foundations/ambre-spec-shell.md
section 2`). The palette reaches each of them; the context menu gains none, so `CHROME-214` holds.

**The panel.** Over a caret or a selection, the Paragraph style section becomes Style. It holds
the style list, then three text actions: New style, Update to match and Edit style
(`PROSE-STYLE-015`). A folded Format source section closes the text sections, before the page
of a caret. With nothing in focus, a Styles section follows Default styles. Each row holds a live
style, its preview and a menu of Edit, Rename and Delete (`PROSE-STYLE-016`).

The page asks for that list once for each layout, since no caret reads it (`PROSE-STYLE-084`).

**The style list.** A dropdown with a preview, rule 2 of the mockup. Each name is drawn in its own
format, as Word's gallery and LibreOffice's sidebar draw it (`PROSE-STYLE-012`). The size is held
between 0.9 and 1.5 times the size of the list, so a large heading still fits its row. Built-ins come
first, in the order of `PROSE-UI-294`, then the paragraph styles, then the character styles
(`PROSE-STYLE-013`). Each row names its kind for a screen reader (`PROSE-STYLE-014`).

**The edit view.** Edit style replaces the panel body, as Page setup does, with a back arrow in the
head. While it is open, the Logic thread reads the style again after each write, local or remote.
It sends the values when they moved (`PROSE-STYLE-079`). A style the document lost closes
the view (`PROSE-STYLE-083`). It holds four groups:

| Element | Fields |
| :--- | :--- |
| General | the name, the parent, the next style (a paragraph style alone) (`PROSE-STYLE-051`) |
| Text | the face, the size, bold, italic, underline, strike-through, the colour, the highlight (`PROSE-STYLE-051`) |
| Paragraph | the alignment, the indents, the space before and after, the line spacing, keep with next, keep together (`PROSE-STYLE-051`) |
| Numbering | none, a bullet or a numbering, from the libraries of the lists row (a paragraph style alone) (`PROSE-STYLE-051`) |

A field the style sets reads in the ink, with a reset beside it. A field it does not set reads in
the faint ink, with the name of the style that gives it (`PROSE-STYLE-017`).

**The keys.** The style list and the Styles section are lists of `1-Foundations/ambre-spec-shell.md
section 2`: the arrows move, and Enter applies or opens. F2 renames (`PROSE-STYLE-062`), and Delete
deletes (`PROSE-STYLE-069`). No chord is new: the palette reaches each command.

**The palette.** New style from selection, Update style to match selection, Edit style, Rename
style, Delete style and Show the format source, each tagged Context panel (`PROSE-STYLE-023`).

**The phone.** The format sheet holds the Style section. Edit style fills the sheet, with a back
arrow (`PROSE-STYLE-024`). The Styles section sits in the document sheet.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A deletion marks the style | a deletion that writes the parent into every block that names the style | it misses a block a peer styles at the same moment, so the two peers draw two formats. It writes one key per paragraph, and the undo writes them all back |
| A deletion marks the style | a deletion that leaves the blocks naming a missing style | `PROSE-FEAT-366` then draws the block type, so a deleted Lead drops its paragraphs to Body past the parent the user chose |
| The id is not the name | the name as the key of the style | a rename then writes every block and run that names the style, and a rename concurrent with an application loses the block |
| Each field writes at once | a dialog of the style with OK and Cancel, as Word's Modify Style | the dialog holds a second copy of the style while a peer edits it, and its OK writes every field back over the peer's |
| The next style is not inherited | a next style read through the parents | Word and OpenDocument store it per style, so the inherited value would not survive a round trip |
| A built-in override has a derived key | a fresh id for each first edit of a built-in | two peers editing Heading 1 at once make two styles, and one of them loses its field |
| Delete needs no confirmation | a dialog that asks before a deletion | an undo gives everything back, and the notice says what changed |
| Left out | Word's Automatically update | a direct format rewrites a style that every paragraph shares, for every collaborator, with no gesture |
| Left out | a multi-level list style, as Word links Heading 1 to 9 to one list | it needs a list definition shared by nine styles, and the tree already gives each item its depth |
| Left out | linked styles, which are a paragraph and a character style under one name | the import lands the two apart and reports it (`PROSE-IO-141`), so a third kind adds a case and no gesture |
| Left out | table styles, page styles, a style set and a template that copies styles between documents | each one is a story of its own, and none of them is needed to manage the styles of one document |
| Left out | a chord per style | the palette reaches each style by name, and a chord per style is a setting with no home in the shell |

---

## 6. NOT BUILT, AND NOT YET RULED

* **Nothing removes a deleted style for good.** A deleted style stays in the store and counts
  against the named-styles row (`PROSE-162`). No rule says when a pass may remove it.
* **The tab stops and the borders of a paragraph are not fields of a style.** A style carries the
  nine paragraph fields alone, so a tab stop stays on the block.
* **The names of the built-ins are not translated.** No rule says how a built-in name reads in a
  second language, or how a user name that equals a translated built-in name shows.
* **Two verified rows name the section Paragraph style.** `PROSE-UI-312` and `PROSE-UI-331` read
  that head, and the Style section of `PROSE-STYLE-015` renames it. The two rows change with the
  code of this story.
* **The heading numbering is not a field of a style.** A heading level numbers itself
  (`features/ambre-spec-prose-headings.md`), apart from the list style.
