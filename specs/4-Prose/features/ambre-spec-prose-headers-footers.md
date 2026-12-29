# AMBRE -- FEATURE: HEADERS AND FOOTERS

**Type:** Vertical (feature)

> A band at the top of every page and a band at the bottom, each holding ordinary text. A page
> number, a page count, a date or the title may be placed in either one. None of them is
> written down: they are resolved when the page is drawn.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-006` | `INV` | A header and a footer MUST be ordinary blocks addressed by a stable identity. | this spec section 3; `ambre-spec-prose-schema.md section 3` | `ambre_prose::logic::bands::tests::a_band_is_an_ordinary_block_edited_by_the_text_commands`; `::a_band_stays_out_of_the_body_flow`; `::a_band_block_cannot_be_deleted_moved_or_split` | none | verified |
| `PROSE-FEAT-160` | `INV` | No command MUST carry a band's edits inside another command: the text of a band MUST be edited by the ordinary text commands, against the block the metadata names. | this spec section 3 | `ambre_prose::logic::bands::tests::a_band_is_an_ordinary_block_edited_by_the_text_commands` | none | verified |
| `PROSE-FEAT-161` | `INV` | A band's configuration MUST hold the identity of its block, whether the side is shown, and its alignment. | this spec section 3 | `ambre_prose::logic::bands::tests::the_configuration_names_the_block_and_holds_no_text` | none | verified |
| `PROSE-FEAT-281` | `INV` | A band's configuration MUST hold no copy of its block's text. | this spec section 3 | `ambre_prose::logic::bands::tests::the_configuration_names_the_block_and_holds_no_text` | none | verified |
| `PROSE-FEAT-063` | `INV` | One document-level setting MUST govern the first page's header and its footer together. | this spec section 3 | `ambre_prose::logic::bands::tests::one_setting_governs_both_first_page_bands_and_touches_nothing_else` | none | verified |
| `PROSE-FEAT-064` | `INV` | While that setting is off, the first page's own blocks MUST be kept. | this spec section 3 | `ambre_prose::logic::bands::tests::one_setting_governs_both_first_page_bands_and_touches_nothing_else` | none | verified |
| `PROSE-UI-133` | `OBS` | While that setting is off, no page MUST draw the first page's own blocks: the first page MUST draw the same two bands as every other page. | this spec section 3 | `ambre_prose::logic::bands::tests::the_first_page_draws_its_own_bands_only_while_the_setting_is_on` | none | verified |
| `PROSE-FEAT-065` | `INV` | A field MUST store no rendered value in the document: it MUST store what to show, never what it shows today. | this spec section 3 | `ambre_prose::logic::bands::tests::the_date_field_stores_a_format_and_no_date`; `::a_field_lands_in_the_target_block_as_one_marked_character` | none | verified |
| `PROSE-FEAT-487` | `INV` | The title field MUST show the name the user gave the document, and the document MUST hold no copy of that name. | this spec section 3; `PROSE-FEAT-065`; `ZK-001` | `ambre_app::shell::prose_band::a_rename_reaches_the_title_field` -- wasm tier; `ambre_prose::logic::interop::word_tests::the_title_of_a_file_names_a_new_document_with_no_name` -- the name a file carries as its title | none | verified |
| `PROSE-FEAT-162` | `INV` | The date field MUST store a format, never a locale. | this spec section 3 | `ambre_prose::logic::bands::tests::the_date_field_stores_a_format_and_no_date` | none | verified |
| `PROSE-FEAT-282` | `INV` | The date field MUST be rendered in the document's language. | this spec section 3 | `ambre_prose::logic::bands::tests::the_date_is_drawn_in_the_document_language`; `ambre_prose::logic::document::band::tests::the_date_follows_the_document_language`; `::a_language_without_names_draws_the_calendar_form` | none | verified |
| `PROSE-FEAT-066` | `INV` | The date field MUST be resolved from the document's own last-modified stamp, never from the reader's clock. | this spec section 3 | `ambre_prose::logic::bands::tests::two_readers_resolve_one_date_from_the_stamp_and_never_their_clock`; `::a_stamp_dates_this_peers_writes_and_never_undoes`; `ambre_prose::logic::document::band::tests::a_stamp_reads_as_its_utc_calendar_date` | none | verified |
| `PROSE-FEAT-163` | `INV` | A field MUST be one atom to the caret: typing beside it never extends it. | this spec section 3; this spec section 4 | `ambre_prose::logic::bands::tests::typing_beside_a_field_never_extends_it_and_a_deletion_takes_it_whole` | none | verified |
| `PROSE-FEAT-283` | `INV` | A field MUST be selected whole and deleted whole. | this spec section 3; this spec section 4 | `ambre_prose::logic::bands::tests::typing_beside_a_field_never_extends_it_and_a_deletion_takes_it_whole` | none | verified |
| `PROSE-UI-047` | `OBS` | A field MUST be resolved when the page is drawn, from the page it is drawn on. | this spec section 4 | `ambre_prose::logic::bands::tests::a_field_is_resolved_from_the_page_it_is_drawn_on`; `ambre_prose::logic::interop::apply::tests::word::a_word_footer_lands_with_its_page_number` -- the run each page of the view draws | none | verified |
| `PROSE-FEAT-164` | `CONC` | Two peers editing one band's block concurrently MUST converge on the text a body paragraph would carry for the same two edits. | this spec section 3 | `ambre_prose::logic::bands::tests::two_peers_typing_in_one_band_converge_as_a_paragraph_would` | none | verified |
| `PROSE-UI-618` | `OBS` | An arrow key MUST pass a field in one step, and Backspace beside a field MUST delete it whole. | this spec section 4; `PROSE-FEAT-163`; `PROSE-FEAT-283` | `ambre_prose::ui::input_tests::bands::a_field_is_one_step_and_one_backspace`; `ambre_prose::ui::input_tests::words::a_field_of_a_header_goes_as_a_word` | none | verified |
| `PROSE-UI-619` | `OBS` | While the caret is in a band, the keys of the document ends and the selection of everything MUST stay in that band. | this spec section 4 | `ambre_prose::ui::input_tests::bands::select_all_and_the_ends_stay_in_the_band` | none | verified |
| `PROSE-UI-605` | `OBS` | While the caret is in a band, the page MUST show a dashed frame around it, a label that names it, a paler body and a grey ground behind each field. | this spec section 4 | `ambre_prose::ui::input_tests::bands::the_band_is_framed_and_the_body_is_veiled`; `ambre_prose::ui::input_tests::bands::entering_a_band_shows_it_whole_with_its_label`; `ambre_app::shell::prose_band::a_double_press_in_the_margin_writes_a_header` -- wasm tier; `ambre_app::shell::prose_band::the_veil_has_the_colour_of_the_sheet_in_both_themes` -- wasm tier | none | verified |
| `PROSE-UI-606` | `OBS` | An empty band that holds the caret MUST show its name as a hint, until the first character. | this spec section 4 | `ambre_prose::ui::input_tests::bands::the_band_is_framed_and_the_body_is_veiled` | none | verified |
| `PROSE-UI-607` | `OBS` | A canvas that shows the document as a flow MUST show its pages while the caret is in a band, and the flow again after. | this spec section 4; `PROSE-UI-354` | `ambre_prose::ui::input_tests::bands::a_narrow_canvas_shows_its_pages_while_a_band_is_written` | none | verified |
| `PROSE-UI-608` | `OBS` | While the caret is in a band, the panel MUST name the band and the pages that draw it. | this spec section 4 | `ambre_app::shell::prose_band::the_panel_of_a_header_inserts_a_field_and_aligns_it` -- wasm tier | none | verified |
| `PROSE-UI-611` | `OBS` | The page of a reader MUST offer no way into a band, and draw no frame. | this spec section 4; `CHROME-696` | `ambre_prose::ui::input_tests::bands::a_reader_has_no_way_into_a_band`; `ambre_app::shell::prose_band::a_reader_is_offered_no_band` -- wasm tier | none | verified |
| `PROSE-UI-615` | `OBS` | The caret of a band MUST stay in view on a canvas narrower than the page. | this spec section 4; `PROSE-UI-607` | `ambre_prose::ui::input_tests::bands::the_caret_of_a_band_stays_in_view_sideways` | none | verified |

### 1.2 Put a field in a band

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-165` | `POST` | The field's mark MUST be written into the block the insertion's target names, and into no other block of that side. | this spec section 3 | `ambre_prose::logic::bands::tests::a_field_lands_in_the_target_block_as_one_marked_character` | none | verified |
| `PROSE-FEAT-068` | `POST` | A field position past the end of its target MUST be clamped to that end. | this spec section 3 | `ambre_prose::logic::bands::tests::a_position_past_the_end_is_clamped_to_it` | none | verified |
| `PROSE-FEAT-498` | `POST` | The page number command MUST write the page number at the end of the footer the page in view draws, and show the footer. | this spec section 3 | `ambre_prose::logic::bands::tests::a_page_number_lands_at_the_end_of_a_footer_that_shows` | none | verified |
| `PROSE-FEAT-496` | `POST` | The page number command MUST centre a footer that holds no text, and keep the alignment of one that holds some. | this spec section 3; `PROSE-FEAT-498` | `ambre_prose::logic::bands::tests::a_page_number_lands_at_the_end_of_a_footer_that_shows` | none | verified |
| `PROSE-UI-617` | `POST` | On a phone, while the caret is in a band, the bar over the keyboard MUST offer three fields, the next alignment and the way back to the text. | this spec section 4; `PROSE-UI-612` | `ambre_app::shell::prose_band::the_phone_bar_writes_the_fields_of_a_band` -- wasm tier | none | verified |
| `PROSE-UI-613` | `POST` | The page number command MUST leave the caret after the number. | this spec section 4; `PROSE-FEAT-498` | `ambre_prose::ui::input_tests::bands::the_page_number_command_leaves_the_caret_after_the_number`; `ambre_app::shell::prose_band::the_page_number_row_numbers_the_footer` -- wasm tier | none | verified |
| `PROSE-UI-612` | `POST` | A field or an alignment picked in the panel MUST apply to the band that holds the caret, the field at the caret. | this spec section 4; `PROSE-FEAT-165`; `PROSE-FEAT-171` | `ambre_prose::ui::input_tests::bands::the_picks_of_the_panel_act_on_the_band_of_the_caret`; `ambre_app::shell::prose_band::the_panel_of_a_header_inserts_a_field_and_aligns_it` -- wasm tier | none | verified |
| `PROSE-UI-723` | `POST` | The panel MUST insert the date in the format picked: long, short, or year, month and day in figures. | this spec section 4; `PROSE-FEAT-162`; `PROSE-UI-612` | `ambre_app::shell::prose_band::the_panel_inserts_a_date_in_each_format` -- wasm tier; `ambre_prose::logic::document::band::tests::the_date_follows_the_document_language` -- what each format draws | none | verified |
| `PROSE-UI-712` | `FAIL` | With the caret in a band, Justify MUST be off, since a band stands left, centred or right. | this spec section 4; `CHROME-727` | `ambre_prose::ui::why_off::tests::a_band_and_a_note_hold_one_line_of_text`; `ambre_app::shell::prose_off::a_header_says_that_it_is_not_justified` -- wasm tier, the chord raises the notice | none | verified |
| `PROSE-FEAT-067` | `FAIL` | Inserting a field into the first page's own block MUST be refused while the setting is off, and the refusal MUST be reported. | this spec section 3 | `ambre_prose::logic::bands::tests::a_field_in_the_first_page_block_is_refused_while_the_setting_is_off` | none | verified |
| `PROSE-FEAT-166` | `FRAME` | An insertion MUST NOT change any band's configuration, the document-level setting, or the text on either side of the mark. | this spec section 3 | `ambre_prose::logic::bands::tests::a_field_lands_in_the_target_block_as_one_marked_character` | none | verified |

### 1.3 Show or hide a band

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-167` | `POST` | Showing or hiding one side MUST change that side's own setting. | this spec section 3 | `ambre_prose::logic::bands::tests::showing_one_side_changes_that_side_alone` | none | verified |
| `PROSE-FEAT-284` | `POST` | Showing or hiding one side MUST leave the other side shown or hidden as it was. | this spec section 3 | `ambre_prose::logic::bands::tests::showing_one_side_changes_that_side_alone` | none | verified |
| `PROSE-UI-616` | `POST` | The switches of the Page section MUST show or hide the header and the footer, and turn the bands of the first page on or off. | this spec section 4; `PROSE-FEAT-167`; `PROSE-FEAT-169` | `ambre_app::shell::prose_band::the_switches_of_the_page_section_show_the_bands` -- wasm tier | none | verified |
| `PROSE-FEAT-168` | `FRAME` | Hiding a side MUST NOT touch the block it names: the text MUST be kept, so showing the side again MUST bring back what was written there. | this spec section 3 | `ambre_prose::logic::bands::tests::hiding_a_side_keeps_its_text_for_when_it_returns` | none | verified |

### 1.4 Turn the first page's own bands on

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-169` | `POST` | Turning the setting on MUST make the first page, and only the first page, draw its own header and its own footer. | this spec section 3 | `ambre_prose::logic::bands::tests::the_first_page_draws_its_own_bands_only_while_the_setting_is_on` | none | verified |
| `PROSE-FEAT-170` | `FRAME` | The setting MUST NOT change whether a side is shown, and MUST NOT touch the four blocks the bands name. | this spec section 3 | `ambre_prose::logic::bands::tests::one_setting_governs_both_first_page_bands_and_touches_nothing_else` | none | verified |

### 1.5 Align a band

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-171` | `POST` | An alignment MUST be written into the configuration of the band the caret is in. | this spec section 3; this spec section 4 | `ambre_prose::logic::bands::tests::an_alignment_lands_on_the_band_named_and_on_no_other`; `ambre_prose::ui::input_tests::an_alignment_chord_aligns_the_band_that_holds_the_caret` -- from the chord, and the panel reads the alignment back | none | verified |
| `PROSE-FEAT-285` | `POST` | An alignment MUST apply to its band on every page that band is drawn on. | this spec section 3; this spec section 4 | `ambre_prose::logic::bands::tests::an_alignment_applies_on_every_page_its_band_is_drawn_on` | none | verified |
| `PROSE-FEAT-172` | `FRAME` | An alignment MUST NOT change the block's text, the paragraph styles inside it, or the alignment of any other band. | this spec section 3 | `ambre_prose::logic::bands::tests::an_alignment_lands_on_the_band_named_and_on_no_other` | none | verified |
| `PROSE-UI-706` | `FAIL` | While the caret is in a band, Justify MUST be off under a name that says why. | this spec section 3; `PROSE-FEAT-171`; `CHROME-727` | `ambre_app::shell::prose_band::justify_says_why_it_is_off_in_a_header` -- wasm tier, from the chord and the palette; `ambre_prose::ui::why_off::tests::a_band_is_never_justified` | none | verified |

### 1.6 Enter and leave a band

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-620` | `POST` | A double press in the top or bottom margin MUST put the caret in the header or the footer of that page, and show it when it is hidden. | this spec section 4 | `ambre_prose::ui::input_tests::bands::a_double_press_in_a_margin_shows_the_band_and_enters_it`; `ambre_prose::ui::input_tests::bands::a_double_press_by_a_shown_band_writes_nothing` -- one press does nothing; `ambre_app::shell::prose_band::a_double_press_in_the_margin_writes_a_header` -- wasm tier | none | verified |
| `PROSE-UI-602` | `POST` | The Header and the Footer commands MUST put the caret in that band of the page in view, shown. | this spec section 4; `CHROME-254` | `ambre_prose::ui::input_tests::bands::the_commands_enter_the_band_of_the_page_in_view`; `ambre_app::shell::prose_band::the_menu_of_the_creation_bar_enters_the_header_and_the_footer` -- wasm tier | none | verified |
| `PROSE-UI-603` | `POST` | Text typed after such a command, before the band is laid out, MUST land in the band. | this spec section 4; `PROSE-UI-602` | `ambre_prose::ui::input_tests::bands::text_typed_while_the_band_is_awaited_lands_in_it`; `ambre_prose::ui::input_tests::bands::escape_ends_the_wait_for_a_band` | none | verified |
| `PROSE-UI-604` | `POST` | Escape in a band MUST put the caret back where it was in the body, and a press in the body MUST put it at the press. | this spec section 4 | `ambre_prose::ui::input_tests::bands::escape_goes_back_and_a_press_goes_where_it_lands`; `ambre_app::shell::prose_band::a_double_press_in_the_margin_writes_a_header` -- wasm tier | none | verified |
| `PROSE-UI-614` | `POST` | A band that its page draws no more MUST give the caret back to the band in its place, or to the body. | this spec section 4; `PROSE-FEAT-169` | `ambre_prose::ui::input_tests::bands::a_band_that_leaves_its_page_lets_the_caret_go` | none | verified |
| `PROSE-UI-609` | `FRAME` | Enter in a band MUST change nothing. | this spec section 3 | `ambre_prose::ui::input_tests::bands::enter_in_a_band_does_nothing` | none | verified |
| `PROSE-UI-610` | `FAIL` | While the caret is in a band, a text, a picture, a table, a separator and a footnote MUST be off, each under a name that says why. | this spec section 4; `CHROME-709` | `ambre_prose::ui::input_tests::bands::a_band_takes_no_block`; `ambre_app::shell::prose_band::the_entries_of_a_block_are_off_in_a_header` -- wasm tier; `ambre_prose::ui::why_off::tests::a_band_and_a_note_hold_one_line_of_text` | none | verified |

### 1.7 Date the document

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-495` | `POST` | A page that wrote the document MUST stamp it once its text rests, once a day. | this spec section 3; `PROSE-FEAT-066` | `ambre_prose::logic::bands::tests::a_day_is_stamped_once`; `ambre_app::shell::prose_band::a_page_that_writes_dates_the_document_once` -- wasm tier | none | verified |
| `PROSE-FEAT-497` | `FRAME` | A page that only opened the document MUST NOT stamp it. | this spec section 3; `PROSE-FEAT-495` | `ambre_app::shell::prose_band::a_page_that_writes_dates_the_document_once` -- wasm tier | none | verified |

* **Budget.** none of its own: a band is measured once per document and subtracted from every page.
  That is the second step of `features/ambre-spec-prose-pagination.md section 3`, charged to
  the pagination rows of `ambre-spec-budgets.md section 1`.
* **Boundary.** none of its own: a header is a block like any other, and `ZK-001` seals every
  payload before it leaves the client.
* **Verification.** 54 `verified`. `PROSE-FEAT-160` is compiler-held the day the command enum
  exists, because a nested content command is a variant that is not there. `PROSE-FEAT-065`,
  `PROSE-FEAT-066` and `PROSE-FEAT-164` are the three a two-peer test reaches without a page. Two
  peers whose clocks differ must render one date, and two peers typing in one band must converge.
  The rows of section 1.6 and of the panel start from the real press, menu row or key.

---

## 2. WHAT EACH USER SEES

Two peers over one band. No test resolves yet: the last column names the row each row rests on.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| types in the header | types in the header at the same moment | both sentences, merged as in any paragraph | the same header on both screens | none -- `PROSE-FEAT-164` |
| inserts a page number in the footer | -- | the field, and no number | page one on page one, page two on page two | none -- `PROSE-UI-047` |
| inserts a date field | reads the document in another time zone | the field and the format | the same date on both screens | none -- `PROSE-FEAT-066` |
| turns the first-page setting on | -- | the setting | the first page taking its own header, the rest unchanged | none -- `PROSE-FEAT-169` |
| turns it off again | -- | the setting, and the first page's blocks | the ordinary header everywhere, and the first page's text kept for later | none -- `PROSE-FEAT-064`, `PROSE-UI-133` |
| types a page of text | -- | the text | the page count in the footer one higher, on both screens | none -- `PROSE-UI-047` |

---

## 3. MODEL

**Containers.** The document metadata carries the configuration of four bands: the header, the
footer, and the first page's own header and footer. It also carries the document-level setting that
turns the last two on. Each configuration holds whether the side is shown, the identity of the block that
holds its text, and its alignment. All of them are declared in
`ambre-spec-prose-schema.md section 3`.

**The text is a block, not a field.** The metadata holds the block's identity and nothing of its
text (`PROSE-FEAT-161`); the text lives in the block tree like any other text (`PROSE-006`). Every
ordinary editing command therefore works on a header by naming that block: typing, marks, paragraph
styles, the cascade. There is no second editing surface and no command that carries another command
(`PROSE-FEAT-160`). Two peers in one band merge as they would in a body paragraph
(`PROSE-FEAT-164`).

**A band a file brings.** A Word or OpenDocument file that replaces a new document brings its
header and its footer with its page. The first line of each that shows anything lands in the band's
block, and the side shows. A page number or a page count lands as the document's own field. A
band holds one line, so a second line, a table or a picture is reported approximated.

An export writes each shown band back, its fields as fields (`PROSE-IO-165`). The file's margin
holds its band, so the margin gives the height of the band's line back. The body ends where the
file ends it (`PROSE-IO-166`).

**A field drawn on its page.** A band that holds a field is shaped again for each page the view
draws, in the band's alignment. Its fields resolve from that page (`PROSE-UI-047`). Its text then
draws without its marks.

**The four fields.** A field is an inline mark carrying no rendered text
(`ambre-spec-prose-schema.md section 3`): the page number, the page count, the last-modified date
and the document title. The mark's key is the field, and adjacent typing never joins it, so a field
is one atom to the caret (`PROSE-FEAT-163`).

The title is the name of the document. The home already holds it: the relay stores it sealed, and
the Sync worker opens it. The page hands that name to the engine as state of the session, at the
open and at each rename. The layout, the PDF and the Word file read it there (`PROSE-FEAT-487`).

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderField { PageNumber, PageCount, Date(DateFieldFormat), Title }

/// What the date field stores: a format, never a rendered date (`PROSE-FEAT-065`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateFieldFormat {
    /// The language's short form.
    Short,
    /// The language's long form.
    Long,
    /// The calendar date, the same in every language.
    Iso,
}

/// Which of the two blocks of a side a field insertion targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HfTarget { Regular, FirstPage }
```

The page number and the page count are resolved from the page the band is drawn on
(`PROSE-UI-047`). The date is resolved from the document's own last-modified stamp and its
language. A reader's wall clock is never read: two readers would then render two dates for
one document (`PROSE-FEAT-066`). The short and the long forms follow the document's language, and
the calendar form is the same everywhere. The field stores which of the three, never a locale
(`PROSE-FEAT-162`).

**The stamp.** A page stamps the document after its own edits, once the text rests. A second stamp
of one UTC day writes nothing (`PROSE-FEAT-495`). The date field shows a day, so nothing it draws is
lost, and the history grows by one operation a day. A page that only reads stamps nothing
(`PROSE-FEAT-497`).

**The first page.** One setting, on the document and not on a side, turns both first-page blocks on
at once (`PROSE-FEAT-063`, `PROSE-FEAT-169`). While it is off, the two blocks are kept
(`PROSE-FEAT-064`) and never drawn (`PROSE-UI-133`), so turning it on again brings back what was
written there. Pagination reads this one setting
to decide, on the first page alone, which of the two blocks a side draws. Whether a side is drawn
at all is that side's own setting.

**The commands** (`ambre_prose::message`, declared in `features/ambre-spec-prose-engine.md section 3`):

| Shape | Behaviour |
|---|---|
| `SetHeaderEnabled { shown }` | shows or hides the top band (`PROSE-FEAT-167`) |
| `SetFooterEnabled { shown }` | shows or hides the bottom band (`PROSE-FEAT-167`) |
| `SetDifferentFirstPage { first_page }` | turns both first-page blocks on or off |
| `InsertHeaderField { field, target, pos }` | a field in the header block the target names |
| `InsertFooterField { field, target, pos }` | a field in the footer block the target names |
| `InsertPageNumber { target }` | the page number at the end of the footer, shown (`PROSE-FEAT-498`) |
| `SetDocumentName { name }` | the name of the document, held by the session and never written (`PROSE-FEAT-487`) |
| `StampModified { now }` | the last-modified stamp, once a day (`PROSE-FEAT-495`) |

Editing the text of a band uses the ordinary text commands against the block the metadata names.

**What a field insertion does, in order:**

1. resolve the target: the regular block, or the first page's own.
2. refuse the first page's block while the setting is off (`PROSE-FEAT-067`). It has no surface to
   appear on, so the insertion would be invisible and unexplained.
3. clamp a position past the end of the target's text to that end (`PROSE-FEAT-068`).
4. write the field's mark at that position, in the block the target names (`PROSE-FEAT-165`).

**Where a band is measured.** The two bands are measured once against the content width, and the
first-page variants beside them, before any page is placed. A band is capped at a quarter of the
page height. Both are `features/ambre-spec-prose-pagination.md`, `PROSE-016`.

**Code:** `crates/ambre-prose/src/logic/bands.rs` holds the commands,
`crates/ambre-prose/src/logic/document/band.rs` reads the configuration and resolves the fields.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| a double click in the top or bottom margin | shows the band of that page and puts the caret in it (`PROSE-UI-620`) |
| Header or Footer, in the menu of the creation bar | the same, on the page in view (`PROSE-UI-602`) |
| Page number, in the same menu | the number lands in the footer, and the caret after it (`PROSE-UI-613`) |
| a field button of the panel or of the phone bar | a page number, a page count, the title or a date, at the caret (`PROSE-UI-612`) |
| one of the three dates of the panel | the date in that format (`PROSE-UI-723`); the phone bar has room for the long one alone |
| the alignment chips of the panel | left, centre or right for that band (`PROSE-UI-612`) |
| the three switches of the Page section | the header, the footer, and a different first page (`PROSE-UI-616`) |
| Escape in a band, or a click in the body | returns the caret to the document (`PROSE-UI-604`) |
| Enter in a band | nothing: a band is one paragraph (`PROSE-UI-609`) |
| a text, a picture, a table, a separator or a footnote, from a band | its button is off, and its name says why (`PROSE-UI-610`) |

**On screen.** The page the caret is in shows the frame and the label, and a veil lies over the body
of each page in view (`PROSE-UI-605`). The canvas draws every fill under the glyphs, so the veil and
the frame lie in the chrome, over the canvas. The pointer passes through them. The frame takes its
room in the margin, since the body starts where the band ends. Entering a band scrolls to the whole
of it: a header with the margin above, a footer with the margin below.

**On a phone.** The flow draws no band. The page shows its sheets while the caret is in one
(`PROSE-UI-607`), and scrolls sideways with the caret (`PROSE-UI-615`). The bar over the keyboard
holds the page number, the page count, the date, the alignment and Done (`PROSE-UI-617`).

**The menu.** The creation bar has one entry for the three commands, which opens a menu
(`CHROME-707`). The palette and the insert sheet of a phone list the three apart.

**A document of several sections.** Each command and each switch acts on the bands the section draws.
Those may be the ones of a section before (`features/ambre-spec-prose-sections.md section 4`).

A field is drawn as its resolved value and behaves as one character to the caret. It is selected
whole, deleted whole, and never edited in place (`PROSE-FEAT-163`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A band's text is an ordinary block | a command carrying the header's own edits | it must be recursive to carry a mark, and it duplicates the whole editing plane: a second editing surface with its own rules, growing a variant for every command the body already has. As an ordinary block a header inherits typing, marks, styles and the cascade with nothing written for it (`PROSE-006`) |
| The metadata holds the identity, never the text | copying the header's text into the metadata | it is a second copy of a paragraph and it merges as one blob. Holding the identity keeps the text where text lives, leaves the metadata a configuration a reader takes in at a glance, and lets a header be restyled the way any block is |
| A field stores what to show, never what it shows | writing the resolved text into the document | it desynchronizes on the first edit and puts a page number in the merge path. Every field's value changes with the layout, the locale or the clock, so a stored value is stale the moment anything moves and two peers store two of them (`PROSE-FEAT-065`) |
| The date comes from the document's stamp | resolving from the reader's clock | it renders a different date per peer and makes the displayed document diverge. A wall clock is per reader and untrusted, while the last-modified stamp is in the document, so both peers resolve the same value (`PROSE-FEAT-066`) |
| The title comes from the name of the document | a copy of the name in the metadata | a rename writes the name and not the document, so the copy is stale at once. Two peers would merge two names, and a rename would need the right to write the document |
| The date field stores a format, not a locale | storing the rendered string per locale | it is the stored-value defect one layer down. The format is the author's intent -- short, long, or the calendar form -- and the locale is the document's, so keeping them apart lets one document re-localize with no rewrite |
| One setting for both first-page blocks | a setting on each side | it doubles the states and makes the common gesture two gestures, producing the two nobody asks for: a first-page header with the ordinary footer, and the reverse. One flag is the checkbox every word processor shows, and one thing to converge (`PROSE-FEAT-063`) |
| The first page's blocks are kept while the setting is off | deleting the two blocks when the setting goes off | it loses the first page's text on a switch that reads as a preference, and the author cannot undo it by turning the setting back on. Kept, the switch is lossless in both directions (`PROSE-FEAT-064`) |
| A field insertion into an inert block is refused | writing it anyway | it is a silent no-op the author repeats until they give up: the field lands where nothing draws it, so they see no result and have no way to learn why. Refusing lets the chrome answer at the one moment they can act (`PROSE-FEAT-067`) |
| The field insertion names its target | a position alone | it is the ambiguity that made the first-page design unbuildable: with the first-page blocks on, a position cannot say which of the two blocks a field lands in, and the two are edited from the same band on screen |
| A position past the end is clamped | refusing the insertion | it turns a normal click into an error, and it would fail a click at the end of a short header. The end is the only correct place left, and the insertion is a gesture rather than a document rule |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A band touches the body.** No room lies between a header and the first line of the page, on
  screen and in print. Nothing rules on a gap.
* **The page number of a flow lands on the slice in view.** With a different first page, a flow
  cannot say which page the user means.
* **A band is one paragraph.** Splitting a band block is refused, so a two-line header cannot be
  written. Nothing rules on a band of several blocks.
* **Two peers can each create one band.** A band block is created on first use. Two peers doing so
  at once leave one block the metadata no longer names, kept in the tree and never drawn.
* **Every page has one body height.** Every page loses the taller of the regular bands and the
  first page's own, so a tall first-page header costs room on every other page.
* **The date is drawn in UTC.** Every reader resolves one date, and a stamp written near midnight
  shows the UTC day. The stamp reads as a civil date, a valid year, month and day. Month names
  exist for seven languages; any other draws the calendar form.
* **A field in a hidden side is not refused.** `PROSE-FEAT-067` refuses a field in the first
  page's own block while the setting is off, because nothing would draw it. A side whose own
  setting is off is invisible for the same reason. `PROSE-FEAT-165` writes the mark there
  without a word. The two inert blocks are told apart by which flag turned them off.
* **Nothing rules on two peers moving one flag.** The three settings are metadata a peer writes
  without reading the others. No row says what the document holds when one peer hides a side
  while the other turns the first page's bands on for it.
* **Nothing rules on a header per section.** The document has one header and one footer, plus the
  first page's pair; a header per section is named as a design nobody has written.
* **Nothing rules on odd and even pages.** A document printed on both sides wants a mirrored band,
  and the four bands above cannot express one.
* **A field of the body is not ruled on.** The four fields are described in a band. Nothing
  says whether a page number may be placed in the body text. Its resolution there would be the
  same, and its behaviour under editing would not.
* **A peer reads a new name late.** The relay tells no one of a rename. A peer sees the new name at
  the next list of the documents, so its title field can lag behind.
* **Nothing rules on a band taller than its cap.** Pagination clips it (`PROSE-016`); no rule says
  what the author sees when their header is clipped.
