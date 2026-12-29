# AMBRE -- FEATURE: THE CONTEXTUAL TOOLBAR

**Type:** Vertical (feature)

> Select a few words and a small bar appears above them. It shows what the selection already is --
> bold, italic, a heading -- and lets the author change it.

The bar shows a state and sends a command; it owns neither. What a mark means is
`features/ambre-spec-prose-inline-styles.md`, what a heading level is
`features/ambre-spec-prose-headings.md`, and where the selection is
`features/ambre-spec-prose-selection.md`.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-054` | `OBS` | Each control MUST report the state of the whole selection. | this spec section 3 | `ambre_prose::ui::input_tests::a_selection_bold_in_part_reads_mixed` | none | verified |
| `PROSE-UI-096` | `OBS` | A selection that is formatted in part MUST be reported as mixed, never as the state of either end. | this spec section 3 | `ambre_prose::ui::input_tests::a_selection_bold_in_part_reads_mixed`; `ambre_prose::tests::chrome_ui::the_format_bar_follows_its_anchor_and_reports_each_mark` -- wasm tier: a mixed mark reads `aria-pressed="mixed"` | none | verified |
| `PROSE-UI-055` | `OBS` | The bar MUST stay over the text it was raised on while the page scrolls or zooms. | this spec section 3 | `ambre_prose::ui::input_tests::the_bar_follows_its_text_through_a_scroll_and_a_zoom` | none | verified |
| `PROSE-UI-057` | `INV` | The bar MUST NOT hold document content: the state it renders MUST arrive from the Logic thread with the selection it describes. | this spec section 3; `PROSE-UI-001` | `ambre_prose::ui::input_tests::the_marks_shown_are_the_ones_read_for_this_selection` | none | verified |
| `PROSE-UI-097` | `INV` | The state a control shows MUST be rebuilt from the current selection; a mark MUST NOT be carried over from the selection before it. | this spec section 5 | `ambre_prose::ui::input_tests::the_marks_shown_are_the_ones_read_for_this_selection` | none | verified |
| `PROSE-UI-056` | `INV` | A control and the keyboard chord for the same formatting MUST resolve to one command id. | this spec section 3; `ambre-spec-chrome.md` | `ambre_prose::ui::commands::tests::a_control_and_its_chord_resolve_to_one_command_id`; `ambre_belt::prose::tests::a_chord_and_its_control_toggle_one_mark` -- browser tier: `Ctrl+B` bolds a selected word, and the Bold control then takes the same mark off; `ambre_app::platform::browser::tests::a_modifier_chord_on_a_typing_pipe_is_the_pages` -- wasm tier: a chord with the modifier on the page's pipe reaches the keymap, and a chrome field keeps it | none | verified |
| `PROSE-UI-098` | `INV` | The bar MUST NOT have a path into the document of its own: every control MUST reach it through a command the plane already declares. | this spec section 5 | `ambre_prose::ui::input_tests::a_mixed_control_applies_its_mark_to_the_whole_selection`; `ambre_prose::tests::chrome_ui::a_control_press_hands_its_command_back_and_keeps_the_focus` -- wasm tier: a click on each control writes its declared command id, and its press keeps the focus | none | verified |
| `PROSE-UI-192` | `INV` | One gesture on a control MUST be taken back by one undo, whatever the number of blocks it covers. | derived | `ambre_prose::ui::input_tests::a_mixed_control_applies_its_mark_to_the_whole_selection` | none | verified |
| `PROSE-UI-258` | `OBS` | The selection MUST report to the context panel a reading of each value it edits, and a value two parts of the selection disagree on MUST read mixed. | this spec section 3; `CHROME-210` | `ambre_prose::logic::selection::tests::the_reading_reports_each_value_and_mixed_where_parts_disagree`; `ambre_prose::tests::chrome_panel::with_a_selection_the_panel_shows_each_text_and_paragraph_control` -- wasm tier, each control reads its value; `ambre_prose::tests::chrome_panel::a_mixed_paragraph_reads_mixed_in_the_panel` -- wasm tier | none | verified |
| `PROSE-UI-262` | `OBS` | The bar MUST show, in order, bold, italic, underline, the link, a paragraph style list, the comment and Copy formatting; a comment from its field MUST open a thread over the part of the selection in its first block. | this spec section 3; `CHROME-208`; `PROSE-UI-290` | `ambre_prose::tests::chrome_ui::the_format_bar_follows_the_mockup_and_opens_its_fields` -- wasm tier, the order of the controls, the list, the comment control and the two fields; `ambre_prose::tests::chrome_ui::the_format_copy_ends_the_bar_and_shows_its_mode` -- wasm tier; `ambre_prose::ui::input_tests::a_comment_from_the_bar_anchors_in_the_first_block_of_the_selection` | none | verified |
| `PROSE-UI-282` | `OBS` | With no text selected, the comment of the creation bar MUST open no field. | this spec section 3; `CHROME-180`; `PROSE-FEAT-295` | `ambre_prose::ui::input_tests::the_comment_of_the_creation_bar_opens_its_field_over_a_selection_alone` -- no caret and a caret alone open nothing, a selection opens the comment field; `ambre_prose::tests::chrome_panel::the_comment_of_the_creation_bar_reaches_the_view` -- wasm tier, the press lands where the view drains a control's id | none | verified |
| `PROSE-UI-689` | `OBS` | With no text selected, Link, Comment and Clear formatting MUST be off, under a tooltip that asks to select some text. | this spec section 3; `PROSE-UI-282`; `CHROME-727` | `ambre_prose::ui::why_off::tests::a_command_of_a_selection_asks_for_one`; `ambre_app::shell::prose_off::what_acts_on_text_is_off_until_some_is_selected` -- wasm tier, the panel, the creation bar and the palette | none | verified |
| `PROSE-UI-692` | `OBS` | A command that needs a suggestion at the caret, or a caret in a footnote, MUST be off without it. | this spec section 3; `CHROME-727` | `ambre_prose::ui::why_off::tests::suggestions_turn_off_what_they_cannot_hold`; `::a_band_and_a_note_hold_one_line_of_text`; `ambre_app::shell::prose_walk::each_branch::editor_with_a_caret` -- wasm tier, no such row of the palette runs and does nothing | none | verified |
| `PROSE-UI-693` | `OBS` | A command of a picture or of a table of contents MUST be off outside that block, a mark in either, and Justify and the copy of a format over a picture. | this spec section 3; `CHROME-727` | `ambre_prose::ui::why_off::tests::a_command_of_a_block_asks_for_its_block`; `ambre_app::shell::prose_walk::each_branch::editor_with_a_caret` -- wasm tier, no such row of the palette runs and does nothing | none | verified |
| `PROSE-UI-705` | `OBS` | With no letter selected, the control of a mark MUST show the mark the next letter takes. | this spec section 3; `PROSE-FEAT-522` | `ambre_prose::ui::input_tests::held::each_mark_pressed_at_a_caret_marks_the_next_letters`; `ambre_app::shell::prose_held::a_mark_pressed_at_a_caret_marks_what_is_typed` -- wasm tier, the button reads pressed | none | verified |
| `PROSE-UI-711` | `OBS` | In a block of code and in a table of contents, the six headings MUST be off, and a footnote in the second. | this spec section 3; `CHROME-727` | `ambre_prose::ui::why_off::tests::code_and_contents_become_no_heading`; `ambre_app::shell::prose_off::a_heading_chord_in_code_says_why_it_does_nothing` -- wasm tier, the chord raises the notice | none | verified |
| `PROSE-UI-393` | `OBS` | The text mode of the creation bar MUST read `Write text`, on the bar, on the phone Insert sheet and in the palette. | this spec section 3; `CHROME-152` | `ambre_prose::ui::commands::tests::the_text_mode_reads_write_text` -- the text mode of the table, which the bar, the Insert sheet and the palette each read, holds `Write text` and its French, homed in the creation bar | none | verified |
| `PROSE-UI-263` | `OBS` | A quote MUST be laid out italic and set in from the left, unless the paragraph names a left indent of its own. | this spec section 3; `ambre-spec-prose-schema.md section 5`; this spec section 3, the values the owner ruled | `ambre_prose::logic::selection::tests::a_quote_is_laid_out_italic_and_set_in` | none | verified |
| `PROSE-UI-253` | `OBS` | With nothing in focus, the context panel MUST show the page format, the orientation and the four margins the document holds. | `ambre-spec-prose-schema.md section 3`; `CHROME-163` | `ambre_prose::tests::chrome_panel::with_no_selection_the_panel_shows_the_page_the_layout_holds` -- wasm tier, the paper, the orientation and the four margins of a landscape page; `ambre_prose::logic::bands::tests::a_page_write_sets_the_whole_format_and_one_undo_takes_it_back` -- the layout carries the format the panel reads | none | verified |
| `PROSE-UI-290` | `OBS` | The bar MUST show a separator before the paragraph style list, the list MUST name the style of the selection after the heading glyph, and the comment after it MUST open the comment field. | `chrome-audit-2026-12-01.md section 4`; `mockup-comparison-2026-12-02.md section 1`; `CHROME-150`; this spec section 3, the values the owner ruled | `ambre_prose::tests::chrome_ui::the_format_bar_follows_the_mockup_and_opens_its_fields` -- wasm tier, the trigger reads Body then Heading 2 after its glyph, and a press of the comment opens its field; `ambre_prose::view::panel::tests::the_bar_list_names_the_style_of_the_selection` -- each style, a deeper heading, a list and a mixed selection; `ambre_prose::ui::panel::tests::each_bar_reaches_the_panel_and_holds_no_clipboard` -- the comment of the bar is homed in the context panel | none | verified |
| `PROSE-UI-397` | `OBS` | The paragraph style list of the bar MUST offer, after the built-in styles, each paragraph style the document holds, under its name. | this spec section 3; `PROSE-UI-262`; `features/ambre-spec-prose-inline-styles.md` (`PROSE-FEAT-020`) | `ambre_prose::logic::selection::tests::a_style_of_the_document_lands_on_every_block_of_the_selection` -- the reading the bar builds its rows from lists the paragraph style under its name, and no character style | none | verified |
| `PROSE-UI-395` | `OBS` | The paragraph style list of the bar MUST mark the style of the document that the selection carries. | this spec section 3; `PROSE-UI-290`; `PROSE-UI-397` | `ambre_prose::logic::selection::tests::a_style_of_the_document_lands_on_every_block_of_the_selection` -- the reading names the style the blocks carry, and none once a pick of the body took it off | none | verified |
| `PROSE-UI-291` | `OBS` | With nothing in focus, the panel MUST show the paper as a list in text, the orientation as two icons, the four margins with a note, then the default styles. | `CHROME-399`; `CHROME-400`; `PROSE-UI-253` | `ambre_prose::tests::chrome_panel::with_nothing_in_focus_the_panel_shows_the_page_then_the_default_styles` -- wasm tier, the paper as a list in text, the two orientation icons, the four margins and the note, then Default styles; `ambre_prose::tests::chrome_panel::with_no_selection_the_panel_shows_the_page_the_layout_holds` -- the values the layout holds; `ambre_prose::ui::panel::tests::each_kind_shows_its_sections_in_the_order_of_the_mockup` | none | verified |
| `PROSE-UI-392` | `OBS` | With nothing in focus, each default styles field MUST read its face, then the size the body draws at or the weight every heading draws at. | this spec section 3, the default styles fields; `CHROME-618`; `PROSE-UI-261`; `PROSE-UI-266` | `ambre_prose::tests::chrome_panel::the_default_styles_fields_read_the_face_then_the_size_or_the_weight` -- wasm tier, `Noto Serif 11` and `Noto Sans 700`; `ambre_prose::tests::chrome_panel::the_heading_font_picker_names_the_body_font_and_hands_each_pick` -- `Body font 700` while the headings follow the body font | none | verified |
| `PROSE-UI-292` | `OBS` | With text selected, the text section MUST show the font, the size beside a list of the place on the line, the style chips, four colour swatches with the page ink first, and the highlight. | `chrome-audit-2026-12-01.md section 4`; `CHROME-166`; `PROSE-UI-191`; this spec section 3, the values the owner ruled | `ambre_prose::tests::chrome_panel::the_sections_of_a_selection_follow_the_mockup` -- wasm tier, the order of the style chips, the four swatches and the write of one; `ambre_prose::tests::chrome_panel::superscript_subscript_and_clearing_reach_a_control_of_the_panel` -- wasm tier, the list reaches superscript and subscript | none | verified |
| `PROSE-UI-293` | `OBS` | With text selected, the paragraph section MUST show the line spacing, and the left and first-line indents side by side, in the measure system of the document locale: centimetres, or inches under a region that measures in US units. | `chrome-audit-2026-12-01.md section 4`; `PROSE-UI-259`; this spec section 3, the values the owner ruled | `ambre_prose::tests::chrome_panel::the_sections_of_a_selection_follow_the_mockup` -- wasm tier, the indents read cm, then 0.5 in for 36 points under US units; `ambre_client_core::locale::tests::a_us_measure_region_reads_inches_and_any_other_the_metric_system`; `ambre_prose::tests::chrome_panel::with_a_selection_the_panel_shows_each_text_and_paragraph_control` -- the line spacing and the indents reached | none | verified |
| `PROSE-UI-391` | `OBS` | The indents of the paragraph section MUST read in the unit of the ruler, whatever holds the focus. | `PROSE-UI-293`; `PROSE-UI-375` | `ambre_prose::tests::chrome_panel::a_caret_reads_the_indents_in_the_unit_of_the_ruler` -- wasm tier, a caret with no marks read: the indents read `in`, then `cm`, as the ruler does | none | verified |
| `PROSE-UI-668` | `OBS` | Over text or a caret, the paragraph section MUST show the space before and the space after the paragraphs, side by side and in points; each field MUST read empty where the paragraphs differ. | this spec section 3; `PROSE-UI-258` | `ambre_app::shell::prose_space::the_two_fields_set_the_space_of_a_paragraph` -- wasm tier, the two fields; `ambre_prose::logic::selection::tests::the_reading_reports_each_value_and_mixed_where_parts_disagree` | none | verified |
| `PROSE-UI-737` | `OBS` | The paragraph section MUST show, for each setting a paragraph does not store, the value its style gives. | this spec section 3; `PROSE-UI-285`; `PROSE-UI-668` | `ambre_app::shell::prose_space::the_space_a_style_gives_shows_in_the_field_and_a_step_starts_from_it` -- wasm tier, 9 points from Body, then a step to 10 | none | verified |
| `PROSE-UI-747` | `OBS` | The text section and each format bar MUST show the font, the size, the marks and the colours the text draws in, whichever of the text, its style or its block gives them. | this spec section 3; `PROSE-UI-737`; `features/ambre-spec-prose-inline-styles.md` (`PROSE-FEAT-020`) | `ambre_prose::logic::shown::tests::a_block_reads_the_look_its_style_gives` -- a heading with text and with none, and a quote; `::a_paragraph_reads_the_colour_and_the_line_of_its_style`; `ambre_app::shell::prose_look::the_panel_reads_the_look_a_heading_gives` -- wasm tier, from Ctrl+Alt+1, at a caret and over the text | none | verified |
| `PROSE-UI-330` | `OBS` | Over text or a caret, the paragraph section MUST show the alignment as four icons, the three lists and two indent steps as icons, the line spacing, the space, then the indents. | `CHROME-398`; `PROSE-UI-259` | `ambre_prose::tests::chrome_panel::the_sections_of_a_selection_follow_the_mockup` -- wasm tier, four alignment icons and the three lists and two steps as icons, the indents in cm; `ambre_prose::tests::chrome_panel::with_a_selection_the_panel_shows_each_text_and_paragraph_control` -- each writes its value | none | verified |
| `PROSE-UI-406` | `OBS` | A list button of the paragraph section pressed over paragraphs that are all its list MUST make them body paragraphs; over any other selection, a mixed one included, it MUST make every paragraph its list. With no selection, it acts on the paragraph of the caret. | `PROSE-UI-330`; `PROSE-UI-189` | `ambre_prose::tests::chrome_panel::a_list_button_takes_its_list_off_a_paragraph_that_is_one` -- wasm tier, a numbered reading hands a body paragraph, a mixed one the numbered list, a bulleted one a body paragraph | none | verified |
| `PROSE-UI-408` | `OBS` | A caret in a table cell MUST be read as a caret by the context panel, which names the table's place in the flow as its paragraph. | this spec section 3 | `ambre_prose::ui::paint::tests::a_caret_in_a_cell_is_a_caret_for_the_panel` | none | verified |
| `PROSE-UI-409` | `OBS` | While the read of a new caret or selection is on its way, the context panel MUST keep the values it shows, and the format bar MUST show none of the old read. | this spec section 3; `PROSE-UI-258` | `ambre_prose::ui::input_tests::the_panel_keeps_its_values_until_the_next_read_arrives` | none | verified |
| `PROSE-UI-410` | `OBS` | Each check box of the page breaks MUST read on, off or mixed over the selected paragraphs. | this spec section 3; `PROSE-164` | `ambre_prose::logic::selection::tests::the_reading_names_what_a_page_break_may_do`; `ambre_app::shell::prose_paragraph::the_check_boxes_set_the_page_breaks` -- wasm tier, the dash of a mixed one | none | verified |
| `PROSE-UI-719` | `OBS` | The head of the closed fold More MUST name each value under it that is not the default. | this spec section 3 | `ambre_prose::ui::panel_more::tests::the_fold_names_what_it_hides`; `ambre_app::shell::prose_paragraph::the_check_boxes_set_the_page_breaks` -- wasm tier | none | verified |
| `PROSE-UI-294` | `OBS` | With text selected, the paragraph style list MUST offer the body, the six headings, the quote and the list, in that order. | this spec section 3; `CHROME-250` | `ambre_prose::ui::panel::tests::the_paragraph_style_list_offers_the_six_headings`; `ambre_app::shell::prose_paragraph::the_style_list_gives_the_six_headings` -- wasm tier | none | verified |
| `PROSE-UI-331` | `OBS` | Over text or a caret, the panel MUST open on the paragraph style as one list in text. | this spec section 3, the panel of the caret; `CHROME-400` | `ambre_prose::tests::chrome_panel::the_sections_of_a_selection_follow_the_mockup` -- wasm tier, the paragraph style section first holds one list; `ambre_prose::tests::chrome_panel::with_a_selection_the_panel_shows_each_text_and_paragraph_control` -- the list reads the style of the selection | none | verified |
| `PROSE-UI-295` | `OBS` | The panel MUST keep the controls the mockup omits and another row requires: strike-through and inline code after the three style chips, the highlight, the right alignment, and the two indent steps. | `CHROME-166`; `PROSE-UI-191`; `PROSE-UI-267`; `PROSE-UI-259` | `ambre_prose::tests::chrome_panel::the_sections_of_a_selection_follow_the_mockup` -- wasm tier, strike-through and code after underline, the Right chip; `ambre_prose::ui::panel::tests::the_clipboard_homes_in_the_menu_and_the_panel_holds_every_formatting_command` -- every formatting command stays a control of the panel | none | verified |
| `PROSE-UI-309` | `OBS` | With a caret and no selection, the panel MUST show the sections it shows over a selection of text. | this spec section 3, the panel of the caret; `CHROME-164` | `ambre_prose::tests::chrome_panel::a_caret_shows_the_text_sections_then_a_folded_page` -- wasm tier, the four sections of a selection in their order; `ambre_prose::ui::panel::tests::each_kind_shows_its_sections_in_the_order_of_the_mockup` | none | verified |
| `PROSE-UI-310` | `OBS` | With a caret and no selection, the panel MUST end on a page section that starts folded. | this spec section 3, the panel of the caret; `CHROME-235` | `ambre_prose::tests::chrome_panel::a_caret_shows_the_text_sections_then_a_folded_page` -- wasm tier, Page last and folded; `ambre_prose::ui::panel::tests::each_kind_shows_its_sections_in_the_order_of_the_mockup` | none | verified |
| `PROSE-UI-311` | `OBS` | Over a selection of text, the panel MUST show no page section. | this spec section 3, the panel of the caret | `ambre_prose::tests::chrome_panel::the_sections_of_a_selection_follow_the_mockup` -- wasm tier, no page section over a selection; `ambre_prose::ui::panel::tests::each_kind_shows_its_sections_in_the_order_of_the_mockup` | none | verified |
| `PROSE-UI-312` | `OBS` | Over text or a caret, the sections MUST read Paragraph style, Text, Paragraph and Actions, in that order. | this spec section 3, the panel of the caret | `ambre_prose::tests::chrome_panel::the_sections_of_a_selection_follow_the_mockup` -- wasm tier, the four heads in order; `ambre_prose::tests::chrome_panel::a_caret_shows_the_text_sections_then_a_folded_page` -- wasm tier | none | verified |
| `PROSE-UI-313` | `OBS` | The actions section MUST start folded. | this spec section 3, the panel of the caret; `CHROME-235` | `ambre_prose::tests::chrome_panel::the_sections_of_a_selection_follow_the_mockup` -- wasm tier, the actions folded on their first showing; `ambre_prose::tests::chrome_panel::a_caret_shows_the_text_sections_then_a_folded_page` -- wasm tier; `ambre_prose::ui::panel::tests::each_kind_shows_its_sections_in_the_order_of_the_mockup` | none | verified |
| `PROSE-UI-314` | `OBS` | The actions section MUST hold the link, the comment, clearing the formatting, Copy formatting and Paste formatting as text actions, in that order. | `CHROME-401`; `CHROME-402`; this spec section 3, the values the owner ruled | `ambre_prose::tests::chrome_panel::the_sections_of_a_selection_follow_the_mockup` -- wasm tier, five text actions in order, each icon then label, the chord inside the tooltip alone | none | verified |
| `PROSE-UI-315` | `OBS` | The size row MUST end on superscript and subscript, as two icons. | `CHROME-398`; `PROSE-UI-191` | `ambre_prose::tests::chrome_panel::the_sections_of_a_selection_follow_the_mockup` -- wasm tier, superscript and subscript end the size row as two icons | none | verified |
| `PROSE-UI-316` | `OBS` | The colour row MUST show the text colour as an icon that opens its palette, then the highlight as an icon. | `CHROME-399`; `PROSE-UI-295` | `ambre_prose::tests::chrome_panel::the_sections_of_a_selection_follow_the_mockup` -- wasm tier, the text colour then the highlight icon in one row, a swatch of the palette writing the colour | none | verified |
| `PROSE-UI-317` | `OBS` | With the caret in a suggestion, the suggestion section MUST come first, before the sections of the caret. | this spec section 3, the panel of the caret; `PROSE-UI-273` | `ambre_prose::tests::chrome_panel::the_suggestion_section_comes_first_with_two_text_actions` -- wasm tier, Suggestion is the first head; `ambre_prose::ui::panel::tests::the_suggestion_comes_first_and_no_section_holds_the_mode` | none | verified |
| `PROSE-UI-318` | `OBS` | The accept and the reject of the suggestion section MUST each show as a text action that leads with its icon. | `CHROME-401`; `PROSE-UI-273` | `ambre_prose::tests::chrome_panel::the_suggestion_section_comes_first_with_two_text_actions` -- wasm tier, accept and reject each a text action with its icon and its label | none | verified |
| `PROSE-UI-319` | `OBS` | With a caret and no selection, the head of the panel MUST read `Caret` over `no selection` and the paragraph of the caret. | this spec section 3, the panel of the caret; `CHROME-241`; this spec section 3, the values the owner ruled | `ambre_prose::tests::chrome_panel::a_caret_shows_the_text_sections_then_a_folded_page` -- wasm tier, the head and its subtitle; `ambre_prose::ui::panel::tests::the_head_names_the_caret_and_its_paragraph_or_nothing_in_focus` | none | verified |
| `PROSE-UI-320` | `OBS` | With nothing in focus, the head of the panel MUST read `Document` over `nothing in focus`. | this spec section 3, the panel of the caret; `CHROME-241`; this spec section 3, the values the owner ruled | `ambre_prose::tests::chrome_panel::with_nothing_in_focus_the_panel_shows_the_page_then_the_default_styles` -- wasm tier, the head and its subtitle; `ambre_prose::ui::panel::tests::the_head_names_the_caret_and_its_paragraph_or_nothing_in_focus` | none | verified |
| `PROSE-UI-321` | `OBS` | The context panel MUST hold no control of the suggestion mode. | `features/ambre-spec-prose-track-changes.md section 4`; `PROSE-UI-332` | `ambre_prose::tests::chrome_panel::the_suggestion_mode_leaves_the_panel_for_the_chip_the_chord_and_the_palette` -- wasm tier, no control reaches the mode over the page, a caret or a selection; `ambre_prose::ui::panel::tests::the_suggestion_comes_first_and_no_section_holds_the_mode` | none | verified |
| `PROSE-UI-322` | `OBS` | The Ambre menu MUST list Page setup... between Export and Print. | this spec section 3, the panel of the caret; `CHROME-307`; this spec section 3, the values the owner ruled | `ambre_app::shell::app_root::root::tests::the_header_links_home_and_names_the_open_document` -- wasm tier, Page setup... between Export and Print in the Prose menu; `ambre_prose::tests::chrome_panel::page_setup_shows_the_page_over_the_caret_and_writes_nothing` -- wasm tier, the file menu names it | none | verified |
| `PROSE-UI-300` | `OBS` | With text selected, a font, a size or a line spacing the selection does not name MUST read as the document's own, and a document spacing no choice offers MUST read as itself. | `mockup-comparison-2026-12-02.md section 1`; `PROSE-UI-258`; `PROSE-UI-261` | `ambre_prose::tests::chrome_panel::a_selection_with_no_value_of_its_own_reads_the_document_defaults` -- wasm tier, Noto Serif, 11 and 1.1 where the selection names none; `ambre_prose::tests::chrome_panel::a_document_spacing_no_choice_offers_reads_as_itself` -- wasm tier, 1.08; `ambre_prose::ui::panel_more::tests::a_spacing_of_a_file_joins_the_list` | none | verified |
| `PROSE-UI-301` | `OBS` | With text selected, the highlight MUST close the colour row, after the text colour. | `mockup-comparison-2026-12-02.md section 1`; `PROSE-UI-295`; this spec section 3, the values the owner ruled | `ambre_prose::tests::chrome_panel::a_selection_with_no_value_of_its_own_reads_the_document_defaults` -- wasm tier, the highlight follows the swatches in one row | none | verified |
| `PROSE-UI-348` | `OBS` | In the panel, a font size MUST name its unit, as `11 pt`. | this spec section 3; `PROSE-UI-300`; `CHROME-505`; this spec section 3, the values the owner ruled | `ambre_prose::tests::chrome_panel::a_selection_with_no_value_of_its_own_reads_the_document_defaults` -- wasm tier, the size of the document reads `11 pt` | none | verified |
| `PROSE-UI-349` | `OBS` | In the panel, the lists and the indent steps MUST be two joined groups in one row, and the superscript and the subscript one joined group. | this spec section 3; `PROSE-UI-330`; this spec section 3, the values the owner ruled | `ambre_prose::tests::chrome_panel::the_lists_the_steps_and_the_scripts_join_their_icons` -- wasm tier | none | verified |
| `PROSE-UI-350` | `OBS` | `Ctrl+Space` and `Ctrl+\` MUST each clear the formatting of the selection, and the command MUST announce `Ctrl+Space`. | this spec section 3, the chords of clearing | `ambre_prose::ui::commands::tests::ctrl_space_and_ctrl_backslash_clear_the_formatting` -- both chords resolve to the command, and the command announces the first | none | verified |
| `PROSE-UI-351` | `OBS` | Before a query, the palette of Prose MUST list first the commands this reader ran last, the most recent first. | this spec section 3; `CHROME-008`; `research/ambre-prose-v1-choices-study.md` section 9 | not built | unbuilt -- lands with the `Prose takes the behaviours its choice study settled` Story (`ambre-roadmap.md` V1) | unimplemented |
| `PROSE-UI-366` | `OBS` | A reader who ran no command MUST see the palette of Prose open on Bold, Italic, Underline, Link, Import a file, Export and Page setup, in that order. | this spec section 3; `CHROME-008` | `ambre_prose::ui::commands::tests::the_palette_opens_on_the_rows_of_the_mockup` | none | verified |
| `PROSE-UI-535` | `OBS` | While the mode is on, Copy formatting MUST read pressed in the bar and in the panel, and the pointer over the page MUST show the copy cursor. | this spec section 3, the copy of a format | `ambre_prose::ui::input_tests::format_copy::the_pointer_shows_the_copy_over_a_link_too`; `ambre_prose::tests::chrome_ui::the_format_copy_ends_the_bar_and_shows_its_mode` -- wasm tier; `ambre_prose::tests::chrome_panel::the_sections_of_a_selection_follow_the_mockup` -- wasm tier, the action of the panel; `ambre_belt::prose::tests::a_format_copied_from_the_bar_lands_on_the_next_drag` -- browser tier, the cursor of the canvas | none | verified |
| `PROSE-UI-758` | `OBS` | The panel, the bar over cells and the options of a PDF MUST show each text whole and each entry inside its button, in any locale. At a width under the first one, the value of a list MAY end in an ellipsis. | this spec section 3; `CHROME-720`; `PROSE-UI-478` | `ambre_app::shell::prose_fit::the_panel_and_the_bar_over_cells_cut_no_text` -- wasm tier, a caret, a style under edit, a new style and cells, each locale, at the first and the least width of the panel; `ambre_app::shell::prose_fit::the_options_of_a_pdf_cut_no_text` -- wasm tier, a phone | none | verified |
| `PROSE-UI-759` | `OBS` | The label of a field a style inherits, and the hint of an empty field, MUST have a contrast of 4.5 with their ground, in each theme. | this spec section 3; `PROSE-STYLE-017` | `ambre_app::shell::prose_fit::a_label_and_an_empty_field_read_in_each_theme` -- wasm tier | none | verified |

### 1.2 Raise the bar

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-053` | `POST` | The bar MUST appear only over a non-empty selection. | this spec section 3 | `ambre_prose::ui::input_tests::the_bar_shows_over_a_selection_and_goes_with_it`; `ambre_prose::tests::chrome_ui::the_format_bar_follows_its_anchor_and_reports_each_mark` -- wasm tier: the bar element is on the page only while the view gives it an anchor | none | verified |
| `PROSE-UI-099` | `FRAME` | Raising the bar MUST NOT write to the document, and MUST NOT move or shrink the selection it was raised on. | derived | `ambre_prose::ui::input_tests::raising_the_bar_writes_nothing_and_keeps_the_selection` | none | verified |

### 1.3 Dismiss the bar

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-100` | `POST` | The bar MUST disappear when the selection is emptied or cancelled. | this spec section 3 | `ambre_prose::ui::input_tests::the_bar_shows_over_a_selection_and_goes_with_it` | none | verified |
| `PROSE-UI-101` | `FRAME` | Dismissing the bar MUST NOT write to the document: a formatting applied before it closed MUST stay applied. | derived | `ambre_prose::ui::input_tests::dismissing_the_bar_writes_nothing` | none | verified |

### 1.4 Format from a control

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-102` | `POST` | A control MUST apply or remove its formatting over the whole selection. | this spec section 4 | `ambre_prose::ui::input_tests::a_mixed_control_applies_its_mark_to_the_whole_selection` | none | verified |
| `PROSE-UI-103` | `POST` | A control reporting mixed MUST apply its formatting to the whole selection rather than remove it. | this spec section 3 | `ambre_prose::ui::input_tests::a_mixed_control_applies_its_mark_to_the_whole_selection` | none | verified |
| `PROSE-UI-104` | `FRAME` | A control MUST NOT change the text of the selection, its extent, or any formatting the control does not name. | derived | `ambre_prose::ui::input_tests::a_control_leaves_the_text_the_selection_and_other_marks` | none | verified |
| `PROSE-UI-760` | `POST` | A mark pressed over a selection MUST be taken off when the document gives it to the whole selection, and applied when it does not, whatever the page last heard. | this spec section 3, the document says which way; `PROSE-UI-103` | `ambre_prose::ui::input_tests::held::a_mark_pressed_before_the_answer_turns_what_the_document_holds` -- the seven marks, after a move and twice at once; `ambre_app::shell::prose_held::a_chord_pressed_faster_than_the_answers_turns_the_text_it_lands_on` -- wasm tier, the real keys | none | verified |
| `PROSE-UI-761` | `POST` | A list button MUST take the list off when each paragraph of the selection is an item of that kind in the document, and give it when one is not. | this spec section 3, the document says which way; `PROSE-UI-260` | `ambre_prose::logic::selection::tests::a_list_button_reads_the_document_it_writes`; `ambre_app::shell::prose_held::a_list_button_pressed_before_the_answer_turns_the_list_of_the_caret` -- wasm tier | none | verified |
| `PROSE-UI-762` | `POST` | A mark pressed at a caret before the answer of the document MUST turn the mark of the text the page draws before the caret. | this spec section 3, the document says which way; `PROSE-FEAT-522` | `ambre_prose::ui::input_tests::held::a_mark_pressed_at_a_caret_before_the_answer_reads_the_text_drawn` -- the five marks the page draws; `ambre_app::shell::prose_held::a_chord_pressed_faster_than_the_answers_turns_the_text_it_lands_on` -- wasm tier | none | verified |
| `PROSE-UI-188` | `POST` | The link control MUST apply a link to the whole selection, or remove the one it carries. | this spec section 3 | `ambre_prose::logic::selection::tests::a_link_covers_the_selection_and_none_takes_it_off`; `ambre_prose::ui::input_tests::each_panel_write_is_one_command_over_the_selection_and_one_undo_item` -- an address of blanks takes the link off; `ambre_prose::tests::chrome_ui::the_format_bar_follows_the_mockup_and_opens_its_fields` -- wasm tier, the field of the bar hands the address to the view | none | verified |
| `PROSE-UI-189` | `POST` | A heading or quote control MUST set its style on every block the selection covers. | this spec section 3; `PROSE-UI-102` | `ambre_prose::logic::selection::tests::a_heading_a_quote_and_the_body_land_on_every_block`; `ambre_prose::tests::chrome_panel::with_a_selection_the_panel_shows_each_text_and_paragraph_control` -- wasm tier, the quote chip hands its kind to the view | none | verified |
| `PROSE-UI-398` | `POST` | A pick of a style of the document MUST give it to every paragraph, heading and list item of the selection, in one commit. | this spec section 3; `PROSE-UI-189`; `PROSE-UI-397` | `ambre_prose::logic::selection::tests::a_style_of_the_document_lands_on_every_block_of_the_selection` -- both blocks, and one undo takes them back | none | verified |
| `PROSE-UI-396` | `FAIL` | A pick of a style that is no paragraph style of the document MUST write nothing. | this spec section 3; `PROSE-UI-398` | `ambre_prose::logic::selection::tests::a_style_of_the_document_lands_on_every_block_of_the_selection` -- a character style writes no delta | none | verified |
| `PROSE-UI-190` | `POST` | A colour or size control MUST apply its value to the whole selection, and a value the registry refuses MUST be shown to the author. | this spec section 3; `PROSE-FEAT-022` | `ambre_prose::logic::selection::tests::a_colour_a_highlight_and_a_size_reach_the_whole_selection` -- a size past the cap is refused, and the document is left as it was; `ambre_app::shell::prose_entries::the_size_and_the_colour_controls_mark_the_whole_selection` | none | verified |
| `PROSE-UI-259` | `POST` | An alignment, line spacing, space or indent control MUST write its property on every block the selection covers, and one undo MUST take it back. | this spec section 3; `CHROME-173` | `ambre_prose::logic::selection::tests::a_paragraph_property_over_two_blocks_is_one_undo_item`; `ambre_prose::tests::chrome_panel::with_a_selection_the_panel_shows_each_text_and_paragraph_control` -- wasm tier, the alignment and the left indent each hand one paragraph write; `ambre_app::shell::prose_space::the_two_fields_set_the_space_of_a_paragraph` -- wasm tier | none | verified |
| `PROSE-UI-718` | `POST` | With Exactly or At least, the field under the line spacing MUST set the height of a line, in points, on every block the selection covers. | this spec section 3 | `ambre_app::shell::prose_paragraph::a_fixed_line_height_takes_its_points` -- wasm tier; `ambre_prose::ui::panel_more::tests::a_fixed_height_starts_where_the_lines_stand` | none | verified |
| `PROSE-UI-720` | `POST` | A check box of the page breaks MUST set its choice on every paragraph of the selection. | this spec section 3; `PROSE-164` | `ambre_app::shell::prose_paragraph::the_check_boxes_set_the_page_breaks` -- wasm tier, over two paragraphs | none | verified |
| `PROSE-UI-753` | `POST` | The check box "No space between paragraphs of the same style" MUST set that choice on every paragraph of the selection. | this spec section 3; `PROSE-UI-752` | `ambre_app::shell::prose_paragraph::the_check_box_closes_the_space_in_one_style` -- wasm tier, on, off and given back to the style | none | verified |
| `PROSE-UI-721` | `POST` | The line of a tab stop MUST set its position, its alignment and its leader, or remove it, on the paragraph of the caret. | this spec section 3; `PROSE-FEAT-347` | `ambre_app::shell::prose_paragraph::a_tab_stop_is_set_from_the_panel` -- wasm tier; `ambre_prose::ui::panel_more::tests::a_new_stop_stands_past_the_last_one` | none | verified |
| `PROSE-UI-722` | `POST` | The cross of a field MUST remove the value that the selection, or the style under edit, sets itself. | this spec section 3; `PROSE-STYLE-052`; `PROSE-STYLE-075` | `ambre_app::shell::prose_paragraph::the_cross_of_a_style_gives_a_value_back_to_its_parent` -- wasm tier; `ambre_app::shell::prose_paragraph::a_fixed_line_height_takes_its_points` -- wasm tier, over a paragraph; `ambre_prose::ui::format_source::tests::a_cross_shows_where_the_value_is_set` | none | verified |
| `PROSE-UI-260` | `POST` | A list control MUST turn every paragraph of the selection into a list item, and the body control MUST turn each back, its text kept. | this spec section 3; `features/ambre-spec-prose-lists.md` | `ambre_prose::logic::selection::tests::a_selection_becomes_a_list_and_back` -- each direction is one undo item; `ambre_prose::tests::chrome_panel::with_a_selection_the_panel_shows_each_text_and_paragraph_control` -- wasm tier, the List chip hands a bulleted list to the view | none | verified |
| `PROSE-UI-264` | `FAIL` | A paragraph style the tree cannot hold where one block of the selection sits MUST refuse the whole command, and MUST write nothing. | this spec section 3; `PROSE-095` | `ambre_prose::logic::selection::tests::a_heading_inside_a_list_item_refuses_the_whole_command` | none | verified |
| `PROSE-UI-265` | `POST` | Each write of the context panel MUST reach the document as one command over the selection of its pick. | this spec section 3; `PROSE-UI-098`; `CHROME-173` | `ambre_prose::ui::input_tests::each_panel_write_is_one_command_over_the_selection_and_one_undo_item` -- each of the eight writes, and one undo restores the document | none | verified |
| `PROSE-UI-281` | `POST` | A write of the context panel MUST reach the selection shown when its control was picked, even when the caret moves before the write is sent. | this spec section 3; `PROSE-UI-265`; `BUS-016` | `ambre_prose::ui::input_tests::a_panel_write_waiting_on_the_outbox_keeps_the_selection_of_its_pick` -- a full outbox holds the write, the caret moves, and the write still lands on the block picked; `ambre_prose::tests::chrome_panel::with_a_selection_the_panel_shows_each_text_and_paragraph_control` -- wasm tier, a pick carries the selection the view published | none | verified |
| `PROSE-UI-261` | `POST` | With nothing in focus, the context panel MUST show the body font of the document, and a pick MUST write it, one undo taking it back. | `ambre-spec-prose-schema.md section 3`; `CHROME-163` | `ambre_prose::logic::selection::tests::the_body_font_is_written_and_reaches_every_run` -- the layout carries the font the panel reads; `ambre_prose::tests::chrome_panel::with_no_selection_the_panel_shows_the_default_fonts` -- wasm tier | none | verified |
| `PROSE-UI-266` | `POST` | With nothing in focus, the context panel MUST show the heading font of the document, a pick MUST write it, and every heading MUST be set in it. | `ambre-spec-prose-schema.md section 3`; `PROSE-UI-261` | `ambre_prose::logic::selection::tests::the_heading_font_reaches_every_heading_and_no_body_run` -- each of the six levels takes the font and the shaper sets the heading in it, a body run keeps the body font, an `ff` mark still wins, the Body font entry deletes the key, and one undo takes each write back; `ambre_prose::tests::chrome_panel::the_heading_font_picker_names_the_body_font_and_hands_each_pick` -- wasm tier, the picker names the Body font while the key is absent and hands each pick to the view | none | verified |
| `PROSE-UI-191` | `POST` | Superscript, subscript and clearing the formatting MUST each reach a control of the context panel. | `ambre-spec-prose-schema.md section 3`; `CHROME-164` | `ambre_prose::tests::chrome_panel::superscript_subscript_and_clearing_reach_a_control_of_the_panel` -- wasm tier, the three controls show over a selection and each hands its id to the view; `ambre_prose::logic::marks::tests::superscript_from_the_panel_applies_and_reads_back_on`; `ambre_prose::logic::marks::tests::clearing_a_selection_over_two_blocks_is_one_undo_item` | none | verified |
| `PROSE-UI-252` | `POST` | A page control of the context panel MUST write the format, the orientation or a margin of the document, and one undo MUST take that write back. | `ambre-spec-prose-schema.md section 3`; `CHROME-163`; `CHROME-203` | `ambre_prose::tests::chrome_panel::a_page_control_hands_the_whole_format_to_the_view` -- wasm tier, a margin stepper and the orientation each hand the whole format, one field changed; `ambre_prose::logic::bands::tests::a_page_write_sets_the_whole_format_and_one_undo_takes_it_back` -- the command writes the format, the layout is measured on it, one undo restores the page | none | verified |
| `PROSE-UI-254` | `POST` | Clearing the formatting MUST remove all inline formatting over the whole selection, and one undo MUST take it back, whatever the number of blocks. | `ambre-spec-prose-schema.md section 3`; `PROSE-UI-191` | `ambre_prose::logic::marks::tests::clearing_a_selection_over_two_blocks_is_one_undo_item` -- bold and italic over two blocks clear in one command, and one undo puts both back | none | verified |
| `PROSE-UI-575` | `POST` | Each act of the pairs of section 4 MUST come off by its control, after the document is loaded again. | this spec section 4, the pairs | `ambre_prose::ui::opposites_tests::a_ticked_box_is_cleared_after_the_document_is_opened_again`; `ambre_prose::ui::opposites_tests::a_table_and_its_lines_leave_after_the_document_is_opened_again`; `ambre_prose::ui::opposites_tests::merged_cells_come_apart_after_the_document_is_opened_again`; `ambre_prose::ui::opposites_tests::a_mark_comes_off_after_the_document_is_opened_again`; `ambre_prose::ui::opposites_tests::the_suggestion_mode_is_left_by_its_control`; `ambre_prose::ui::opposites_tests::a_comment_is_reopened_and_deleted_after_the_document_is_opened_again` -- each acts from a press or an entry offered there, opens the document from its stored bytes with no caret, and takes the act back; `ambre_belt::prose::tests::leave::a_document_one_member_left_opens_for_both` -- the owner who stays opens and writes it after a reload, and the member invited back reads it all; `ambre_prose::tests::chrome_table::each_entry_of_the_cell_menu_reports_its_command` -- wasm tier, a press on each entry | none | verified |

### 1.5 Indent and leave a list over a selection

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-277` | `FAIL` | A key the value controls do not write MUST be refused before any block of the selection is written. | this spec section 3; `PROSE-UI-190` | `ambre_prose::logic::selection::tests::the_value_command_refuses_a_presence_mark_and_an_anchor` -- a presence key and an anchor key, and no block carries either | none | verified |
| `PROSE-UI-278` | `POST` | Leaving a list MUST keep the text and the order of every block of the selection, nested items included. | this spec section 3; `PROSE-UI-260`; `features/ambre-spec-prose-lists.md` | `ambre_prose::logic::selection::tests::leaving_a_nested_list_keeps_every_block_in_its_order` -- three items, two nested, all to the body in their order, and one undo | none | verified |
| `PROSE-UI-279` | `POST` | A paragraph style control MUST leave no block inside a paragraph or a heading. | this spec section 3; `PROSE-095`; `PROSE-UI-278` | `ambre_prose::logic::selection::tests::a_heading_from_an_item_takes_its_items_out` -- the nested item follows its heading; `ambre_prose::logic::selection::tests::leaving_a_nested_list_keeps_every_block_in_its_order` -- every block of a nested list lands at the top | none | verified |
| `PROSE-UI-267` | `POST` | An indent control MUST move every list item of the selection one level, and every other block one step of left indent, never left of the margin. | this spec section 3; `PROSE-FEAT-142`; `PROSE-FEAT-145` | `ambre_prose::logic::selection::tests::an_indent_moves_each_block_one_step`; `ambre_prose::ui::input_tests::each_panel_write_is_one_command_over_the_selection_and_one_undo_item` -- the step in is one command and one undo item; `ambre_prose::tests::chrome_panel::with_a_selection_the_panel_shows_each_text_and_paragraph_control` -- wasm tier, the step in hands its step to the view | none | verified |
| `PROSE-UI-271` | `FRAME` | A write of the context panel MUST NOT change the text of the selection, or a property its control does not name. | derived; `PROSE-FEAT-179`; `PROSE-FEAT-183` | `ambre_prose::logic::selection::tests::a_text_section_write_leaves_the_text_and_every_other_property` -- a size and an alignment over two blocks leave the text, the bold and the heading level | none | verified |

### 1.6 Open the page setup

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-323` | `POST` | Page setup... MUST show the page and the default styles sections, both open, and open a closed panel first. | this spec section 3, the panel of the caret; `CHROME-176` | `ambre_prose::tests::chrome_panel::page_setup_shows_the_page_over_the_caret_and_writes_nothing` -- wasm tier, Page and Default styles both open over a caret; `ambre_chrome::context_panel_ui::show_panel_opens_a_collapsed_panel` -- wasm tier, the call opens a collapsed panel; `ambre_prose::ui::panel::tests::page_setup_shows_the_page_whatever_holds_the_focus` | none | verified |
| `PROSE-UI-324` | `POST` | Page setup... MUST move the keyboard focus to the first control of the page section. | this spec section 3, the panel of the caret; `1-Foundations/ambre-spec-accessibility.md` | `ambre_prose::tests::chrome_panel::page_setup_shows_the_page_over_the_caret_and_writes_nothing` -- wasm tier, the focus in the page section one frame later | none | verified |
| `PROSE-UI-325` | `POST` | After Page setup..., a typed character or Escape MUST bring back the sections of the caret. | this spec section 3, the panel of the caret | `ambre_app::host::prose::view::tests::a_typed_character_or_escape_closes_page_setup` -- wasm tier, the inputs that close it; `ambre_prose::ui::panel::tests::page_setup_shows_the_page_whatever_holds_the_focus` -- the caret comes back once it closes; `ambre_prose::tests::chrome_panel::page_setup_shows_the_page_over_the_caret_and_writes_nothing` -- wasm tier, the sections of the caret after the close | none | verified |
| `PROSE-UI-326` | `FRAME` | Page setup... MUST NOT move the caret, write to the document or open a dialog. | this spec section 3, the panel of the caret; `CHROME-208` | `ambre_prose::tests::chrome_panel::page_setup_shows_the_page_over_the_caret_and_writes_nothing` -- wasm tier, no action for the shell, no page or text write, the caret kept | none | verified |

### 1.7 Click the margin around the page

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-327` | `POST` | A click in the margin around the page, outside the text, MUST leave nothing in focus. | this spec section 3, the panel of the caret; `PROSE-UI-320` | `ambre_prose::ui::input_tests::a_press_on_the_ground_around_the_page_leaves_nothing_in_focus` -- no caret after a press beside the sheet; `ambre_prose::ui::column::tests::a_point_on_the_ground_around_the_sheets_is_on_no_sheet` | none | verified |
| `PROSE-UI-328` | `FRAME` | A click in the margin around the page MUST NOT write to the document. | this spec section 3, the panel of the caret | `ambre_prose::ui::input_tests::a_press_on_the_ground_around_the_page_leaves_nothing_in_focus` -- no command sent, the blocks kept | none | verified |

### 1.8 The phone text bar

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-333` | `OBS` | On a phone, a selection or a caret in the page MUST NOT show the context panel. | this spec section 3, the phone text bar; `CHROME-459` | `ambre_app::shell::prose_phone::a_prose_phone_holds_the_panel_back_until_asked` -- wasm tier, frames of 370 and 800 px under the shell stylesheet: a held sheet hides the panel on the phone alone | none | verified |
| `PROSE-UI-334` | `OBS` | While text is selected or the caret is in the page, the text bar MUST show Bold, Italic, Underline, Link and Bulleted list, then `Aa`, then the key that hides the keyboard, in that order. | this spec section 3, the phone text bar | `ambre_prose::tests::chrome_ui::the_phone_text_bar_follows_the_mockup` -- wasm tier, the order of the seven buttons over a selection and over a caret, and no bar with neither; `ambre_app::shell::prose_entries::the_phone_text_bar_acts_on_the_selection` | none | verified |
| `PROSE-UI-335` | `OBS` | Bold, Italic, Underline and Link of the text bar MUST each report the state of the whole selection. | this spec section 3, the phone text bar; `PROSE-UI-054` | `ambre_prose::tests::chrome_ui::the_phone_text_bar_follows_the_mockup` -- wasm tier, on, mixed and off read from the marks of the selection | none | verified |
| `PROSE-UI-336` | `OBS` | While the context panel shows as a sheet, the text bar MUST NOT show. | this spec section 3, the phone text bar | `ambre_prose::tests::chrome_ui::aa_opens_the_sheet_and_hides_the_keyboard` -- wasm tier, the bar leaves with the open sheet and comes back once it closes | none | verified |
| `PROSE-UI-337` | `OBS` | The text bar MUST rest on the top edge of the on-screen keyboard, as the visual viewport reports it. | this spec section 3, the phone text bar | `ambre_chrome::keyboard::tests::the_inset_is_the_strip_the_visual_viewport_leaves_at_the_bottom` -- the inset with no keyboard, under a keyboard and under a scrolled visual viewport | none | verified |
| `PROSE-UI-338` | `OBS` | A window wider than a phone MUST show no text bar. | this spec section 3, the phone text bar; `ambre-spec-adaptive-layout.md section 2` | `ambre_app::shell::prose_phone::the_prose_text_bar_shows_on_a_phone_alone` -- wasm tier, frames of 370 and 800 px under the shell stylesheet | none | verified |
| `PROSE-UI-339` | `OBS` | On a phone, the format bar over a selection MUST show no control. | this spec section 3, the phone text bar; `PROSE-UI-262` | `ambre_app::shell::prose_phone::a_phone_format_bar_shows_its_field_alone` -- wasm tier, frames of 370 and 800 px under the shell stylesheet: no bar on the phone until a field opens, and no control in it | none | verified |
| `PROSE-UI-347` | `OBS` | On a phone, the format bar MUST show the field of the link or of the comment once one opens. | this spec section 3, the phone text bar; `PROSE-UI-339` | `ambre_app::shell::prose_phone::a_phone_format_bar_shows_its_field_alone` -- wasm tier, the open field of the link shows in a frame of 370 px | none | verified |

### 1.9 Format from the text bar

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-340` | `POST` | A mark or the link of the text bar MUST hand the view the command id its chord hands it. | this spec section 3, the phone text bar; `PROSE-UI-056` | `ambre_prose::tests::chrome_ui::a_text_bar_press_hands_its_command_back_and_keeps_the_keyboard` -- wasm tier, each press hands back its id | none | verified |
| `PROSE-UI-341` | `POST` | The bulleted list of the text bar MUST turn the bulleted list of the selection or of the paragraph of the caret on or off. | this spec section 3, the phone text bar; `PROSE-UI-260` | `ambre_prose::tests::chrome_ui::a_text_bar_press_hands_its_command_back_and_keeps_the_keyboard` -- wasm tier, the press hands the view one turn of the bulleted list | none | verified |
| `PROSE-UI-342` | `FRAME` | A press on a control of the text bar MUST NOT take the keyboard focus from the text. | this spec section 3, the phone text bar | `ambre_prose::tests::chrome_ui::a_text_bar_press_hands_its_command_back_and_keeps_the_keyboard` -- wasm tier, each button holds the default of its `mousedown` | none | verified |

### 1.10 Open the sheet or hide the keyboard from the text bar

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-343` | `POST` | `Aa` MUST open the context panel as a sheet, and hide the keyboard. | this spec section 3, the phone text bar; `CHROME-212` | `ambre_prose::tests::chrome_ui::aa_opens_the_sheet_and_hides_the_keyboard` -- wasm tier, the sheet opens and the focused text field loses the focus | none | verified |
| `PROSE-UI-344` | `POST` | The key that hides the keyboard MUST take the focus off the text of the page. | this spec section 3, the phone text bar | `ambre_prose::tests::chrome_ui::the_keyboard_key_hides_the_keyboard_and_writes_nothing` -- wasm tier, the focused text field loses the focus | none | verified |
| `PROSE-UI-345` | `FRAME` | `Aa` and the key that hides the keyboard MUST NOT write to the document, or change the selection. | derived | `ambre_prose::tests::chrome_ui::the_keyboard_key_hides_the_keyboard_and_writes_nothing` -- wasm tier, no command, no write and the same selection after each press | none | verified |

### 1.11 Copy a format with the pointer or the keys

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-533` | `POST` | After one press of Copy formatting, the next non-empty selection made with the pointer MUST take the format, which ends the mode. | this spec section 3, the copy of a format; `PROSE-FEAT-461` | `ambre_prose::ui::input_tests::format_copy::one_press_formats_the_next_selection_of_the_pointer_once` -- a press that selects nothing keeps the mode; `ambre_prose::ui::input_tests::format_copy::a_double_press_on_a_word_takes_the_format`; `ambre_belt::prose::tests::a_format_copied_from_the_bar_lands_on_the_next_drag` -- browser tier, a drag in the app | none | verified |
| `PROSE-UI-534` | `POST` | A second press on the same selection MUST keep the mode over each selection that follows, and a third MUST end it. | this spec section 3, the copy of a format | `ambre_prose::ui::input_tests::format_copy::a_double_press_keeps_the_mode_and_a_third_ends_it` | none | verified |
| `PROSE-UI-536` | `POST` | Escape MUST end the mode, and leave the selection and the bar as they were. | this spec section 3, the copy of a format; `PROSE-UI-164` | `ambre_prose::ui::input_tests::format_copy::escape_ends_the_mode_and_nothing_else` | none | verified |
| `PROSE-UI-537` | `POST` | `Ctrl+Alt+C` MUST take the format, and `Ctrl+Alt+V` MUST lay it over the selection or the word of the caret. | this spec section 3, the copy of a format; `CHROME-158` | `ambre_prose::ui::input_tests::format_copy::the_paste_lays_over_a_selection_or_the_word_of_the_caret`; `::a_format_laid_over_a_select_all_leaves_the_pictures_alone`; `ambre_prose::ui::commands::tests::ctrl_alt_c_and_ctrl_alt_v_copy_and_paste_the_formatting`; `ambre_prose::tests::chrome_keys::the_chords_of_the_format_copy_reach_the_view_from_the_page_alone` -- wasm tier, the chords, the panel and the palette leave one id | none | verified |
| `PROSE-UI-538` | `FRAME` | A selection of cells MUST NOT give or take a format, and with nothing in focus Copy formatting MUST NOT start the mode. | this spec section 3, the copy of a format | `ambre_prose::ui::input_tests::format_copy::a_selection_of_cells_takes_no_format`; `ambre_prose::ui::input_tests::format_copy::nothing_in_focus_starts_no_mode` | none | verified |
| `PROSE-UI-690` | `FAIL` | Over a selection of cells, Copy formatting and Paste formatting MUST be off, and their chords MUST raise a notice that says why. | this spec section 3, the copy of a format; `PROSE-UI-538`; `CHROME-727` | `ambre_prose::ui::why_off::tests::cells_say_that_they_copy_no_format`; `ambre_app::shell::prose_off::a_format_chord_over_cells_says_why_it_does_nothing` -- wasm tier, the two chords | none | verified |
| `PROSE-UI-709` | `FAIL` | With no format copied, Paste formatting MUST be off, and its chord MUST raise a notice that says why. | this spec section 3, the copy of a format; `CHROME-727` | `ambre_prose::ui::why_off::tests::a_paste_of_a_format_asks_for_a_copy`; `ambre_app::shell::prose_walk::each_branch::editor_with_a_caret` -- wasm tier, the row, the button and the chord | none | verified |
| `PROSE-UI-539` | `FRAME` | A character typed with AltGr MUST reach the text, and MUST NOT take or lay a format, though Windows reports AltGr as `Ctrl` with `Alt`. | this spec section 3, the copy of a format; `CHROME-387` | `ambre_app::platform::browser::tests::a_letter_typed_with_altgr_runs_no_format_chord` -- wasm tier, five characters on the two keys run nothing and keep their default, and `Ctrl+Alt` on the same keys runs the commands; `ambre_belt::prose::tests::a_letter_typed_with_altgr_reaches_the_document` -- browser tier, no listener of the page takes the press as Windows reports it, and the letter is in the exported file | none | verified |
| `PROSE-UI-540` | `FRAME` | A format chord held down MUST run once: each press the held key sends again MUST NOT take, lay or end the mode. | this spec section 3, the copy of a format; `PROSE-UI-534` | `ambre_app::platform::browser::tests::a_held_format_chord_runs_once` -- wasm tier, each repeat runs nothing and is kept from the browser, and another chord still repeats | none | verified |

* **Budget.** none of its own. The bar is repositioned inside the frame that paints the page, the
  row of `ambre-spec-budgets.md section 2`. A static element over the canvas costs a compositor
  recomposition and no layout pass (`ambre-spec-ui.md section 4`).
* **Boundary.** none: the bar reads view state and emits commands. It holds no key, opens no
  socket, and every mutation it starts is a `ProseCommand` (`PROSE-UI-002`).
* **Verification.** 127 `verified`, 1 `unimplemented`. Every row runs on the host against the view
  state and the Logic thread, with no browser. The wasm tier adds the bar and the panel elements:
  their controls, their order and the value each hands to the view. The glyphs take the size, the
  font, the colour and the highlight the panel writes (`PROSE-UI-210`, `PROSE-UI-280`).
---

## 2. WHAT EACH USER SEES

The bar is local: it is raised by a selection, and a selection stays on the peer that made it
(`PROSE-UI-010`). What converges is what its controls write. The last column names the test, or
the row a scenario rests on when no test resolves it.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| selects a sentence | selects nothing | nothing: a selection is local | a bar over Alice's sentence, and no bar for Bob | `ambre_prose::ui::input_tests::the_bar_shows_over_a_selection_and_goes_with_it` |
| makes the sentence bold | reads it | the bold mark over the range | the bold mark in both documents, the control lit for Alice | `ambre_prose::ui::input_tests::a_mixed_control_applies_its_mark_to_the_whole_selection` |
| selects a range half of which is bold | -- | nothing | the bold control mixed, neither on nor off | `ambre_prose::ui::input_tests::a_selection_bold_in_part_reads_mixed` |
| makes it bold | makes the same range italic at the same moment | both marks, neither lost | both marks in both documents | none -- `PROSE-FEAT-008` |
| scrolls while the bar is open | -- | nothing | the bar still over the same words | `ambre_prose::ui::input_tests::the_bar_follows_its_text_through_a_scroll_and_a_zoom` |

---

## 3. MODEL

**Containers.** This feature owns none. It reads the marks of the selected range and writes them
through the commands of `features/ambre-spec-prose-inline-styles.md`.

**The state the view publishes.** The bar is a DOM element, and the canvas view is what knows where
the selection is. The view publishes a state and the element renders it
(`ambre-spec-ui.md section 2`, Canvas to DOM by signal).

```rust
// ambre-prose/src/ui/toolbar.rs -- published to the chrome component, never drawn on the canvas

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolbarState {
    /// The top-centre of the selection's first line, in view pixels. `None` hides the bar.
    pub anchor: Option<Point<Px<View>>>,
    /// `None` until the Logic thread answered for this very selection.
    pub active: Option<ActiveMarks>,
}

// ambre-prose/src/message/mod.rs -- read by `ProseCommand::ReadMarks`,
// answered by `ProseEvent::SelectionMarks` with the selection it describes

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActiveMarks {
    pub bold:          TriState,
    pub italic:        TriState,
    pub underline:     TriState,
    pub strikethrough: TriState,
    pub code:          TriState,
    /// The address, when the whole selection carries one link and the same one.
    pub link:          Option<LinkUrl>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TriState { #[default] Off, On, Mixed }
```

**Three states, not two.** A selection covering formatted and unformatted text is neither on nor
off. Reporting it as either makes the next click do the opposite of what the author expects
(`PROSE-UI-096`). `Mixed` is what a control shows, and a click on a mixed control applies the mark
to the whole range rather than removing it (`PROSE-UI-103`).

**The document says which way.** What the bar shows is the last answer of the Logic thread. A user
who moves and presses a button at once is ahead of that answer. So a button sends a turn, and no
direction. The Logic thread reads the selection as the command runs (`PROSE-UI-760`,
`PROSE-UI-761`).

At a caret the view holds the mark itself, so it reads the text it draws
(`PROSE-UI-762`). The box of a checklist needs neither: the input after a press waits for its answer
(`PROSE-UI-570`).

**Steps, on every selection change:**

1. the view reads the new selection; an empty one hides the bar and stops (`PROSE-UI-053`);
2. it sends `ReadMarks` for the range. The Logic thread folds its marks into `ActiveMarks`, one
   `TriState` per control, and answers with the range (`PROSE-UI-054`);
3. it computes the anchor rectangle from the selection's geometry and raises the signal;
4. the element positions itself against the anchor, and follows it each frame while it is visible
   (`PROSE-UI-055`).

**What a control sends.** A control invokes a command id of `ambre-commands`, the same id the
keyboard chord invokes. That id resolves to one command of the plane
(`features/ambre-spec-prose-engine.md section 3`). There is no toolbar-only path into the document
(`PROSE-UI-098`).

| Control | Command |
|---|---|
| bold, italic, underline, strikethrough, inline code | `ToggleSelectionMark`, on the selected range, in one commit |
| the link control | opens the address field; Enter sends `MarkSelection` with the `a` key, or with no value to take the link off |
| the font, size, colour and highlight controls of the panel | `MarkSelection`, with the `ff`, `fs`, `fg` or `bg` key |
| the alignment, line spacing, space and indent controls of the panel | `SetSelectionParagraph`, naming the one property |
| the check boxes of the page breaks, and the height of a line | `SetSelectionParagraph`, naming the one property |
| a line of the tab stops | `SetTabStop`, on the block of the caret |
| the cross of a field | `ClearSourceProperty` over the selection, or `EditStyle` with a reset in the edit view |
| the paragraph style list, the heading, quote and body chips | `SetSelectionKind`, on every paragraph, heading and list item the selection covers |
| the three list buttons, and the one of the phone text bar | `SetSelectionList` with a turn of that kind of list, on the same blocks |
| the chord of a heading level | `ToggleSelectionHeading`, on the same blocks (`PROSE-UI-588`) |
| the two indent steps of the panel | `IndentSelection`: a list item changes level, another block moves 36 pt of left indent (`PROSE-UI-267`) |
| the comment of the creation bar | opens the comment field under the bar, over a selection alone; Enter sends `AddComment` over the part of the selection in its first block |
| the body font and the heading font, with no selection | `SetDefaultFont`, naming the font; the Body font entry of the heading picker sends no family, which deletes the key |

Each of these commands writes every block it reaches, then commits once, so one undo takes the
gesture back (`CHROME-173`). The panel holds no selection of its own (`PROSE-UI-265`).

**A write keeps the selection of its pick.** The view publishes its selection every frame. A pick
copies it into the write, which waits in its signal while the outbox is busy. The view then
writes over that copy, never over the selection it holds when the outbox frees. A caret that
moved meanwhile neither drops the write nor moves it (`PROSE-UI-281`).

**The reading.** `ReadMarks` answers with `SelectionValues` beside the mark states. It reads the
font, the size, the colour and the highlight. It reads the alignment, the line spacing, the two
indents and the paragraph style too. Each is a value or mixed (`PROSE-UI-258`). An absent mark
reads as no value: the block or the document decides.

**The blocks a paragraph control reaches.** A selection that ends at the start of a block selects
no character of it. The paragraph, kind and indent commands leave that block out, and so does the
reading. A list item that leaves its list takes its own items out after it, in their order. Only a
list item holds a block (`PROSE-UI-278`, `PROSE-UI-279`).

**A quote is a paragraph style.** The quote control writes the built-in `quote` style on a
paragraph, never a block type (`ambre-spec-prose-schema.md section 5`). The layout sets it italic
and in from the left by 24 points, unless the paragraph names a left indent (`PROSE-UI-263`).

**The bar holds nothing.** `ToolbarState` is view state, rebuilt from the selection and from what
the Logic thread reports about it. The bar never remembers a mark across a selection change
(`PROSE-UI-097`).

**Code:** `crates/ambre-prose/src/ui/toolbar.rs` for the state and the commands a control sends,
`crates/ambre-prose/src/logic/marks.rs` for the fold. `crates/ambre-prose/src/logic/selection.rs`
holds the writes over a selection, and `ProseFormatBar` in `crates/ambre-prose/src/chrome/format_bar.rs`
the element. The bar shows bold, italic, underline, the link, the paragraph style list and the
comment, as the chrome mockup draws them (`PROSE-UI-262`, `PROSE-UI-290`). Copy formatting, which
the mockup does not draw, comes last. Strike-through, inline
code and the colours live in the panel.

The comment of the bar is the Comment command of the actions section, homed in the context panel.
The creation bar keeps Add a comment, a command of its own (`CHROME-180`). Both open one field
under this bar. With no text selected, no bar shows. The two commands and Clear formatting are then
off, and say why (`PROSE-UI-282`, `PROSE-UI-689`).

**The copy of a format.** `crates/ambre-prose/src/ui/format_copy.rs` holds the mode, and the Logic
thread holds the format (`PROSE-UI-057`). Word and Google Docs draw one control, which takes the
format and lays it on the next selection. Both also lay it on several after a double press. Here a
second press on the same selection is the double press, however late it comes
(`PROSE-UI-534`). A finger then has the same gesture as a mouse, and no clock decides.

The mode serves the selections of the pointer alone. A selection of the keys grows one character
at a time, so no moment ends it: the paste chord does (`PROSE-UI-537`). A double press on a word
lays the format on the word. A third press then selects the paragraph, and the mode that served
once is over.

The two chords are those of Google Docs. The keymap reads a letter from the character the key
types, never from its place on the keyboard. The letter that AltGr types is therefore another
key than `C` or `V`, and it stays text (`PROSE-UI-539`). A phone has no pointer to show the mode, so
the panel shows it too (`PROSE-UI-535`). The text bar of the phone keeps its controls.

**The panel follows the chrome mockup.** `crates/ambre-prose/src/chrome/panel.rs` writes the
sections of `research/mockups/shared-chrome.html` (`PROSE-UI-291`, `PROSE-UI-309` to `PROSE-UI-331`). A margin
reads in centimetres. An indent reads in the measure system of the document locale, and inches
under a region that measures in US units (`PROSE-UI-293`). Each length stores millimetres or
points as before. The panel keeps the controls the mockup omits and another row requires
(`PROSE-UI-295`).

The space before and after a paragraph reads in points, as Word shows it (`PROSE-UI-668`). Between
two paragraphs the page keeps the larger of the two spaces.

**The fold of the paragraph section.** The rows a writer sets every day stay in sight, and the
seldom ones lie under **More**, closed at first (`PROSE-UI-719`). It holds the page breaks, the tab
stops and the drop cap, as the approved mockup of the paragraph panel draws them
(`research/mockups/`). Above them, one check box closes the space toward a neighbour of the same
style (`PROSE-UI-753`). A selection has one caret, so the tab stops are those of its paragraph, as on
the ruler. A style stores no tab stop and no drop cap, so its edit view shows neither.

**A value set here shows a cross.** The value then comes from what stands above it: the style of the
paragraph, or the parent of the style under edit (`PROSE-UI-722`). Word calls it Reset. In the text
section the cross shows in the edit view alone, since the Format source section has one.

A fixed height starts at the height the lines have, so the text does not jump (`PROSE-UI-718`). A
spacing the list does not offer, as a Word file can hold, joins the list while it is in force.

**The default styles fields.** Each field reads as the mockup does: its face, then the size or the
weight it sets. The body field reads the size of every run no mark sizes, as `Noto Serif 11`. The
heading field reads the weight every heading draws at, as `Noto Sans 700`. The mockup reads 600,
but the page draws its headings bold, and the field names what the page draws (`PROSE-UI-392`).

**The panel of the caret.** A caret shows the formatting, as Word, Docs and Pages apply it at the
caret. The study
`research/ambre-context-panel-study.md` (sections 6.1 and 7) gives the evidence. What holds
the focus picks the sections:

| State | Sections, in order | Rows |
|---|---|---|
| a selection of text | Paragraph style, Text, Paragraph, Actions folded, Format source folded | `PROSE-UI-311`, `PROSE-UI-312`, `PROSE-UI-331` |
| a caret, no selection | the same, then Page folded | `PROSE-UI-309`, `PROSE-UI-310` |
| the caret in a suggestion | Suggestion, then the sections of the caret | `PROSE-UI-317` |
| a picture | Picture, then Page folded | `PROSE-UI-644` |
| the caret in a table of contents | Table of contents, then Page folded | `PROSE-UI-639` |
| nothing in focus | Page, then Default styles, both open | `PROSE-UI-253`, `PROSE-UI-291` |

A caret or a selection in a table adds the sections of
`features/ambre-spec-prose-table-configuration.md section 4`.

Nothing is in focus after a click in the margin around the page (`PROSE-UI-327`). Page setup...,
in the Ambre menu and the palette, shows the same view while the caret keeps its place
(`PROSE-UI-323`). It opens no dialog: a dialog would repeat the controls of the panel, against
`CHROME-208`. The suggestion mode leaves the panel for the chip of the status bar
(`PROSE-UI-332`, `PROSE-UI-321`).

The size row ends on superscript and subscript, as two icons (`PROSE-UI-315`). The paragraph
section shows the alignment, the lists and the indent steps as icons (`PROSE-UI-330`), and the
paragraph style is one list in text (`PROSE-UI-331`). Each action is a text action of the button
system of the shell, its chord in the tooltip (`PROSE-UI-314`).

**The chords of clearing.** Word clears the formatting on `Ctrl+Space`, and Google Docs on
`Ctrl+\`. Many systems take `Ctrl+Space` to switch the input source, and then no page receives
it. So Prose binds both chords, and the owner ruled the pair on 2026-12-10 (`PROSE-UI-350`). The
command announces `Ctrl+Space`, the chord of Word.


**The phone text bar.** On a phone, the keyboard and the panel share the bottom of the screen, as
the phone of `research/mockups/shared-chrome.html` draws it. A selection or a caret raises no
panel (`PROSE-UI-333`). A bar rests on the keyboard instead: Bold, Italic, Underline, Link and
Bulleted list, then `Aa` and the key that hides the keyboard (`PROSE-UI-334`). `Aa` opens the
panel as a sheet in place of the keyboard (`PROSE-UI-343`). The floating format bar keeps the
field of the link and of the comment alone (`PROSE-UI-339`, `PROSE-UI-347`).

The bar reads the visual viewport of the browser. The layout viewport keeps its height under the
keyboard of a phone, and the visual viewport shrinks above it. The strip between the two is the
height the bar rises by (`PROSE-UI-337`). The stylesheet shows the bar under the phone width alone,
so a desktop keeps its layout (`PROSE-UI-338`). `ProseTextBar` in
`crates/ambre-prose/src/chrome/text_bar.rs` is the element.

**The values the owner ruled.** The owner ruled each value of this table on 2026-12-10. Each row
it names cites the reason the table gives.

| Row | Value | Reason |
| :--- | :--- | :--- |
| `PROSE-UI-290` | the bar list names the style of the selection | a list that always reads Heading misreports body text, as `PROSE-UI-096` forbids for a mark |
| `PROSE-UI-293` | an indent reads in the measure system of the document locale: inches in the United States | Word and Google Docs show inches there, and the document locale is the form a reader sees by default (`LOCALE-016`) |
| `PROSE-UI-322` | Page setup sits between Export and Print | page settings come before printing in the file menus of Office and Google Docs |
| `PROSE-UI-314` | the link, the comment, then clearing the formatting | `research/ambre-context-panel-study.md` lists the three actions by frequency. The copy and the paste of a format came after the ruling, and follow them |
| `PROSE-UI-292` | four colour swatches, the page ink first | four swatches and the highlight fill one row of the 284 px panel |
| `PROSE-UI-301` | the highlight closes the colour row | the text colour is one icon, and the highlight follows it |
| `PROSE-UI-319` | the head of a caret reads `Caret` over `no selection` | the word is short and plain, and it names what the panel follows |
| `PROSE-UI-320` | the head of an empty focus reads `Document` over `nothing in focus` | the view shows the settings of the document, and the subtitle says why |
| `PROSE-UI-349` | the lists, the steps and the scripts draw as joined groups | a joined group reads as one family, as the context panel study groups the lists with the steps |
| `PROSE-UI-348` | a font size names its unit, as `11 pt` | the panel mixes points, lengths and ratios, so the unit prevents a misread |
| `PROSE-UI-263` | a quote is italic, 24 pt in from the left | a plain quote that prints the same on every printer |

---

## 4. SURFACE

| Trigger | What happens |
|---|---|
| a pointer release leaving a non-empty selection | the bar appears above it (`PROSE-UI-053`) |
| a keyboard selection reaching a non-empty range | the same (`PROSE-UI-053`) |
| the selection is emptied, or a click lands outside it | the bar disappears (`PROSE-UI-100`) |
| a control | applies or removes the formatting on the whole selection (`PROSE-UI-098`, `PROSE-UI-102`) |
| Copy formatting, then a selection | the selection takes the format, once, or until Escape after a second press (`PROSE-UI-533`, `PROSE-UI-534`) |
| a phone, a selection or a caret | the format bar shows no control, and the text bar rests on the keyboard (`PROSE-UI-334`, `PROSE-UI-339`) |
| `Aa` of the text bar | the context panel opens as a sheet, and the keyboard hides (`PROSE-UI-343`) |

The element, its keyboard order and its dismissal are the shared chrome toolkit's, and are not
respecified here (`ambre-spec-chrome.md`).

**The pairs.** Each act has a control that takes it back in a later session. An undo is not one.

| Act | What takes it back |
|---|---|
| tick a box of a checklist | a second press on the box (`PROSE-UI-575`, `PROSE-UI-570`) |
| insert a table, a row or a column | delete it (`PROSE-UI-575`, `PROSE-UI-486`) |
| merge cells | unmerge (`PROSE-UI-575`) |
| set a mark | the same control (`PROSE-UI-575`) |
| comment, or resolve a thread | delete it, or reopen it, from the review (`PROSE-UI-575`, `PROSE-UI-657`) |
| suggest changes | the same control, in the session that set the mode (`PROSE-UI-575`, `PROSE-UI-332`) |
| leave a shared document | an owner invites the member again (`PROSE-UI-575`, `SYNC-141`) |


---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The bar is a DOM element over the canvas | drawing the bar on the `DrawSurface`, beside the text it formats | the canvas owns content and the DOM owns everything else (`UI-THREAD-001`), and a DOM element inherits keyboard order, focus and a screen-reader name from the browser. A canvas bar reimplements all three and is still not reachable by a screen reader |
| The view computes the anchor, the element follows it | letting the element hit-test the document | it puts a second geometry model in the chrome. Only the canvas knows where a selection is on screen and only the DOM can place an element, which is the boundary the framework already draws |
| A mixed selection is a third state | reporting the state of the selection's first character | it is what a two-state control does, and why it toggles the wrong way: the control lies about half the selections a user makes, and the lie decides what the next click does. Three states cost one enum variant |
| A control invokes a command id, never a command | wiring each control straight to a `ProseCommand` | it duplicates the mapping once per surface. The chord, the menu and the bar are three surfaces for one operation, and one id keeps them one operation and the keymap remappable |
| The bar carries no document state | caching the marks of the last selection to avoid a fold | it makes the bar wrong after any concurrent change. The UI thread holds no document (`PROSE-UI-001`), and a remembered mark is a second truth a remote edit puts out of step |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The context panel offers the built-in styles alone.** The list of the bar offers the styles of
  the document (`PROSE-UI-397`). The panel's list takes labels the build names, so a name a file
  brought has no row there yet. `features/ambre-spec-prose-style-management.md` rules the list.
* **No control opens a suggestion.** The comment of the creation bar opens a thread
  (`PROSE-UI-262`); a suggestion is still started by the mode alone
  (`features/ambre-spec-prose-track-changes.md section 6`).
* **A remote edit does not move a waiting write.** The view moves its caret through a remote
  edit, but a write that waits on the outbox keeps the offsets of its pick. No rule says
  whether such a write follows the text it was picked on.
* **A selection of cells takes no format.** The text of one cell does. A lay over
  several cells waits for V1: it would write the text of each, and leave the fill and the borders
  (`PROSE-UI-538`).
* **The anchor has no rule when the selection leaves the window.** A selection scrolled off screen
  keeps an anchor with no pixels under it. Nothing says whether the bar hides, sticks to the
  edge or follows the anchor out of view.
