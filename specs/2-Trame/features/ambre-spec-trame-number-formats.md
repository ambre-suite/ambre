# AMBRE -- FEATURE: NUMBER FORMATS

**Type:** Vertical (feature)

> A user picks Percent. The cell shows `314.2%` and still holds `3.14159`, so a formula reading it
> reads the number, not the text a reader sees.

A format is a field of the cell style, applied once per viewport pack. It owns no container and no
command. What it owns is the mapping from a value to the text a reader sees, and the rule that the
two never swap places. The register, the toolbar and the convergence of a format change are
`features/ambre-spec-trame-cell-styles.md`.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-102` | `INV` | A format MUST NOT change what a cell holds. | this spec section 2 | type-level -- `format_display` takes `&self` and returns a `String`, and its one call site is the viewport packing loop, so no formatted text can reach `cells_{sheet}` | none | verified |
| `TRAME-157` | `OBS` | A formatted cell MUST show the text its family renders for the value it holds. | this spec section 2 | `ambre_trame::logic::tests::group1::set_cell_style_round_trips_and_formats_numbers` -- it reads `314.2%` off the packed viewport for a cell holding `3.14159` under Percent with one decimal, one family of the nine and the only test that reaches `format_display` at all; `ambre_app::shell::trame_entries::the_number_controls_change_what_the_cell_shows` | none | verified |
| `TRAME-103` | `OBS` | A value that is not a number MUST be shown unchanged, whatever format the cell carries. | this spec section 2 | `ambre_trame::logic::tests::group13::a_word_ignores_its_number_format` | none | verified |
| `TRAME-395` | `OBS` | A shown number MUST be rounded half away from zero, on the decimal a reader sees and not on its binary value. | this spec section 2 | `ambre_trame::logic::tests::group28::a_number_rounds_a_half_away_from_zero`; `::each_family_and_a_computed_value_round_the_same_way`; `::the_csv_export_rounds_as_the_cell_does`; `ambre_trame::logic::print::tests::a_printed_number_rounds_as_the_cell_does`; `ambre_client_core::decimal::tests::a_long_number_loses_no_digit` | none | verified |
| `TRAME-104` | `OBS` | A decimal count MUST be offered only for a family that renders decimal places, or for a number in General. | this spec section 3; `TRAME-332` | `ambre_trame::message::has_decimals_is_true_only_for_numeric_families` -- exhaustive over the ten families; `ambre_trame::ui::panel::tests::the_steps_and_the_grouping_take_a_number_in_general` -- every family against a word and a number, the predicate's one use being the `disabled` attribute of the two buttons, so it guards the control and never the write (section 5); `ambre_trame::tests::chrome_ui::the_grouping_toggle_takes_a_number_in_general` -- wasm tier, the step off on a word in General and on on a number; `ambre_app::shell::trame_entries::the_number_controls_change_what_the_cell_shows` | none | verified |
| `TRAME-106` | `OBS` | A fraction MUST keep the sign of a value below one. | this spec section 2 | `ambre_trame::logic::packing::tests::fraction_format_keeps_the_sign_and_carries` -- the sign half. It calls the renderer directly, not through a packed cell | none | verified |
| `TRAME-223` | `OBS` | A fraction MUST NOT print a whole as sixteenths. | this spec section 2 | `ambre_trame::logic::packing::tests::fraction_format_keeps_the_sign_and_carries` -- the carry half, on the same direct call | none | verified |
| `TRAME-107` | `OBS` | A date-formatted cell MUST show a calendar date, never the day serial behind it. | this spec section 5 | `ambre_trame::logic::tests::group1::date_and_time_cells_show_the_calendar`; `ambre_client_core::number_pattern::render::tests::date_and_time_render_the_calendar` | none | verified |
| `TRAME-379` | `OBS` | A number outside the years 1 to 9999 MUST show a row of `#` under a date format, and never a date. | this spec section 5; `TRAME-107` | `ambre_trame::logic::tests::group27::a_number_past_the_calendar_shows_marks_under_a_date` -- the Date family and a custom pattern, past either end, and the last day that shows | none | verified |
| `TRAME-108` | `OBS` | A formatted value MUST read the same everywhere it is shown as text. | this spec section 5 | `ambre_trame::logic::tests::group7::find_matches_the_formatted_value`; `ambre_trame::logic::tests::group7::csv_export_writes_the_formatted_value` | none | verified |
| `TRAME-109` | `OBS` | A cell carrying a custom pattern MUST show that pattern applied. | this spec section 5 | `ambre_trame::logic::tests::group1::custom_pattern_is_applied`; `ambre_client_core::number_pattern::render::tests::custom_numeric_patterns`; `::custom_literals_and_interleaved_digits`; `::custom_sections_choose_by_sign`; `::custom_date_and_time_tokens` | none | verified |
| `TRAME-110` | `OBS` | A currency and a date MUST follow the document's locale, not the machine's. | this spec section 5; `1-Foundations/ambre-spec-locale.md` section 3 | `ambre_trame::logic::tests::group15::a_currency_and_a_date_follow_the_document_locale`; `ambre_trame::logic::number_format::tests::a_pattern_prints_the_marks_and_names_of_its_locale` -- the forms come from the CLDR table `just locale-table-check` holds | none | verified |
| `TRAME-337` | `OBS` | A currency MUST show the symbol of the currency the region of the workbook's locale tenders, and the euro when the locale names no region. | this spec section 4; `1-Foundations/ambre-spec-shell.md section 4` (`CHROME-381`) | `ambre_trame::logic::tests::group15::the_currency_follows_the_region_of_the_workbook_and_else_is_the_euro` -- the pound under `en-GB`, kept for a reader who sees French forms, the franc under `fr-CH`, the euro under `en`; `ambre_client_core::locale::tests::the_currency_follows_the_region_of_the_locale_and_else_is_the_euro` | none | verified |
| `TRAME-338` | `INV` | A cell given the Currency format MUST keep its currency whatever locale the workbook takes later. | this spec section 2; `1-Foundations/ambre-spec-shell.md section 4` (`CHROME-381`) | `ambre_trame::logic::tests::group15::a_currency_cell_keeps_its_currency_whatever_locale_comes_later` -- the pound kept under a later `en-US` and `fr-CH`, the dollar on a cell given the format after, the code kept across a reload and dropped by another format; `ambre_client_core::locale::currency::tests::a_region_names_its_currency_code_and_the_code_its_symbol` | none | verified |
| `TRAME-329` | `OBS` | A grouped number MUST show its whole part grouped by the group mark of the forms the reader sees it in. | this spec section 2; `1-Foundations/ambre-spec-locale.md` section 3, `LOCALE-015` | `ambre_trame::logic::tests::group17::a_grouped_number_takes_the_group_mark_of_the_readers_forms` -- a comma in English, a narrow no-break space in French, the reader's own mark under `AllMine`, and the stored text unchanged; `::each_grouping_family_honours_its_grouping`; `ambre_trame::message::has_grouping_is_true_only_for_the_grouping_families` | none | verified |
| `TRAME-333` | `OBS` | The grouping toggle MUST be offered only for a family that groups, or for a number in General. | this spec section 3 | `ambre_trame::ui::panel::tests::the_steps_and_the_grouping_take_a_number_in_general` -- every family against a word and a number; `ambre_trame::tests::chrome_ui::the_grouping_toggle_takes_a_number_in_general` -- wasm tier, the toggle off on a word and on a date, and on on a number in General; `ambre_app::shell::trame_entries::the_number_controls_change_what_the_cell_shows` | none | verified |
| `TRAME-336` | `OBS` | The grouping toggle MUST read pressed while the active cell groups. | this spec section 3 | `ambre_trame::tests::chrome_ui::the_grouping_toggle_takes_a_number_in_general` -- wasm tier, unpressed on a number in General, pressed on a grouped Number; `ambre_app::shell::trame_entries::the_number_controls_change_what_the_cell_shows` | none | verified |
| `TRAME-445` | `INV` | A text MUST read alike typed in a cell, filled over a selection, pasted from another program, or read from a CSV file. | this spec section 2, the reading of a text, ruled by the owner on 2026-12-29 | `ambre_trame::logic::tests::group29::the_four_ways_in_read_a_text_alike` -- a date, a percentage, an amount, brackets, a time, a code and a score, each way in | none | verified |

### 1.2 Change the decimal count

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-105` | `POST` | Increasing the decimals MUST add one place to the count the cell already carries. | this spec section 3 | `ambre_trame::logic::tests::group1::decimal_step_adds_one_place_to_the_count`; `ambre_app::shell::trame_entries::the_number_controls_change_what_the_cell_shows` | none | verified |
| `TRAME-158` | `FRAME` | Changing the decimal count MUST NOT change a computed value. | this spec section 3 | `ambre_trame::logic::tests::group13::a_decimal_step_keeps_the_computed_value` -- the engine result and the cells map compared across the step | none | verified |

### 1.3 Type a number

A reader types a number into a cell. The reader convention picks the separators it is read with.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-237` | `POST` | By default, a reader MUST type and read a number in the forms of the document locale. | `1-Foundations/ambre-spec-locale.md` section 3, `LOCALE-016`; `research/ambre-trame-open-choices-study.md` section 3, ruled by the owner on 2026-12-10 | not built | unbuilt -- lands with the `Trame takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TRAME-238` | `FRAME` | A typed number MUST be stored without the locale it was typed in. | `1-Foundations/ambre-spec-locale.md` section 3, `LOCALE-014` | `ambre_trame::logic::tests::group15::a_number_typed_in_the_readers_locale_is_stored_in_none`; `ambre_client_core::locale::tests::a_localized_number_reads_back_as_the_canonical_one` | none | verified |
| `TRAME-446` | `POST` | A date typed in digits MUST read in the ISO form or in the order of the reader, behind `/` or `-` in every language, and behind a point only where the language writes its dates so. | this spec section 2, ruled by the owner on 2026-12-29 | `ambre_client_core::locale::entry::tests::a_date_in_digits_takes_the_order_of_the_reader` -- nine languages and no language | none | verified |
| `TRAME-447` | `POST` | A month name with a day and a year MUST read as a date. | this spec section 2, ruled by the owner on 2026-12-29 | `ambre_client_core::locale::entry::tests::a_date_in_words_takes_a_day_and_a_year` -- a whole name and a cut one, in four languages | none | verified |
| `TRAME-448` | `POST` | A year of two digits MUST count in a date of three parts behind one separator: `00` to `29` mean 2000 to 2029, and `30` to `99` mean 1930 to 1999. | this spec section 2, ruled by the owner on 2026-12-29 | `ambre_client_core::locale::entry::tests::a_year_of_two_digits_reads_from_1930_to_2029` | none | verified |
| `TRAME-449` | `POST` | A percentage MUST store the fraction it stands for, digit for digit. | this spec section 2, ruled by the owner on 2026-12-29 | `ambre_client_core::locale::entry::tests::a_percentage_moves_its_point_as_text` | none | verified |
| `TRAME-450` | `POST` | An amount MUST store its number and the currency its sign names, and a sign of several currencies MUST name the one of the workbook when it has that sign. | this spec section 2, ruled by the owner on 2026-12-29; `TRAME-338` | `ambre_client_core::locale::entry::tests::an_amount_names_its_currency` -- the dollar in the United States and in Canada | none | verified |
| `TRAME-451` | `POST` | A number in brackets MUST read as a negative one. | this spec section 2, ruled by the owner on 2026-12-29 | `ambre_client_core::locale::entry::tests::a_number_in_brackets_is_negative` | none | verified |
| `TRAME-452` | `POST` | A time of day MUST store the fraction of the day it stands at. | this spec section 2, ruled by the owner on 2026-12-29 | `ambre_client_core::locale::entry::tests::a_time_is_a_fraction_of_the_day` | none | verified |
| `TRAME-453` | `POST` | A cell in General MUST take the format of the date, the time, the percentage or the amount it read. A cell with a format of its own MUST keep it, and one in the Text format MUST keep the text as typed. | this spec section 2, ruled by the owner on 2026-12-29 | `ambre_trame::logic::tests::group29::a_general_cell_takes_the_format_of_what_it_read`; `::an_undo_takes_the_value_and_its_format` -- one undo step | none | verified |
| `TRAME-454` | `FRAME` | `1-2`, `3/4`, `Jan 5`, `007` and a whole number of 16 digits or more MUST stay texts. | this spec section 2, ruled by the owner on 2026-12-29 | `ambre_client_core::locale::entry::tests::a_code_and_a_score_stay_texts`; `ambre_trame::logic::tests::group29::a_code_keeps_its_digits` -- in the sheet, and no number to a formula | none | verified |
| `TRAME-455` | `FRAME` | A commit of the text the edit bar shows for a date, a time or a percentage MUST NOT change what the cell holds. | this spec section 2; `LOCALE-023` | `ambre_trame::logic::tests::group29::the_edit_bar_types_the_value_again` -- each reads as it is typed, and a day with an hour shows as its number | none | verified |

### 1.4 Group the thousands

A reader presses `1 000` beside the decimal steps. The whole part of each number takes the group
mark of the forms the reader sees it in, and the cell keeps the same value.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-330` | `FRAME` | Grouping a number MUST NOT change what a cell holds, nor a computed value. | this spec section 2; `TRAME-102` | `ambre_trame::logic::tests::group17::grouping_keeps_the_computed_value` -- the engine result and the cells map compared across the toggle | none | verified |
| `TRAME-331` | `POST` | The grouping toggle MUST set the grouping of each selected cell whose family groups, and leave every other cell alone. | this spec section 3 | `ambre_trame::logic::tests::group17::the_grouping_sets_each_cell_whose_family_groups` -- a number groups, a date, a text and a word keep their text, and a second press ungroups; `ambre_app::shell::trame_entries::the_number_controls_change_what_the_cell_shows`; `ambre_trame::ui::view::view_tests::moved_lines::bands::a_merged_number_takes_the_grouping` | none | verified |
| `TRAME-332` | `POST` | A decimal step or the grouping toggle on a number in General MUST turn the cell to Number, with the decimal places its value shows. | this spec section 3 | `ambre_trame::logic::tests::group17::a_step_on_a_number_in_general_turns_it_to_number` -- `3.14159` steps to `3.141590` and to `3.1416`, and `1234.5` groups to `1,234.5`; `::a_step_on_no_number_in_general_leaves_it_alone`; `ambre_app::shell::trame_entries::the_number_controls_change_what_the_cell_shows` | none | verified |

### 1.5 Type a pattern

A user writes `0" kg"` in the panel and reads what the active cell would show. Apply then gives the
pattern to the selected cells.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-425` | `PRE` | A typed pattern MUST close its quotes, hold at most three parts, and hold a place for a digit, a date or a time. | this spec section 2 | `ambre_trame::logic::number_format::tests::a_pattern_says_why_it_does_not_read` | none | verified |
| `TRAME-426` | `FRAME` | Trying a pattern MUST answer what the active cell would show, and write nothing. | this spec section 3 | `ambre_trame::logic::try_pattern::tests::a_try_answers_what_the_cell_would_show` -- a number, a word, an empty cell and a refused pattern | none | verified |
| `TRAME-427` | `FRAME` | A typed pattern that does not read MUST be refused whole, and each selected cell keep its format. | `TRAME-425` | `ambre_trame::logic::try_pattern::tests::an_unreadable_pattern_formats_nothing` | none | verified |
| `TRAME-436` | `POST` | A pattern typed with the decimal and group marks of the document MUST be stored in one form, and shown again in those marks. | this spec section 2, ruled by the owner with the mockup of the six stories | `ambre_trame::logic::number_format::tests::a_pattern_typed_in_the_marks_of_the_document_is_stored_in_one_form`; `::a_stored_pattern_reads_in_the_marks_of_the_document_and_comes_back`; `ambre_trame::logic::try_pattern::tests::a_pattern_typed_in_french_reads_as_it_is_written`; `ambre_trame::ui::number_pattern_form_state::tests::the_field_takes_the_marks_of_the_document` | none | verified |
| `TRAME-UI-330` | `POST` | Each key in the pattern field MUST show what the active cell would show, or why the pattern does not read. | `TRAME-426` | `ambre_trame::ui::number_pattern_form_state::tests::a_key_asks_for_its_result_and_writes_nothing`; `ambre_app::shell::trame_entries::a_typed_pattern_shows_its_result_then_formats_the_cell` | none | verified |
| `TRAME-UI-385` | `POST` | The pattern field MUST show only once the user chose the last row of the format list, while the active cell holds a pattern, or while a typed pattern is not applied. | this spec section 3 | `ambre_trame::ui::number_pattern_form_state::tests::the_form_waits_behind_the_last_row_of_the_list`; `ambre_app::shell::trame_entries::a_typed_pattern_shows_its_result_then_formats_the_cell` -- in the page, no field before the choice | none | verified |
| `TRAME-UI-331` | `POST` | Apply MUST give the pattern of the field to the selected cells, and General MUST clear their format. | this spec section 3 | `ambre_trame::ui::number_pattern_form_state::tests::apply_writes_a_pattern_that_reads`; `::general_clears_the_format_and_the_field`; `ambre_app::shell::trame_entries::a_typed_pattern_shows_its_result_then_formats_the_cell` | none | verified |

* **Budget.** none of its own. A format is a pure function of a value and a pattern, applied per
  displayed cell inside the frame phases of `ambre-spec-budgets.md section 2`.
* **Boundary.** none of its own: a format is a document write, and `ZK-001` seals every payload
  before it leaves the client.
* **Verification.** 41 `verified`, 1 `unimplemented` on 2026-12-30, counted from the rows above.
  What holds is the pair at the root of the area. A type-level argument gives what a cell holds
  (`TRAME-102`), and one test that packs a formatted cell gives what it shows (`TRAME-157`). The
  decimal step, the grouping, the calendar, the custom pattern and the reach past the grid each have
  their test.

---

## 2. MODEL

**Containers.** None of its own. The family, the decimal count, the grouping and the currency are
four fields of `CellStyle`, in `cellstyle_{sheet}` (`features/ambre-spec-trame-cell-styles.md
section 3`). The currency is the last field, and a record of schema version 10 lacks it
(`TRAME-339`). A record of version 9 lacks the grouping too (`TRAME-334`).

**Shapes** (`ambre-bus`):

```rust
pub enum CellFormat {
    General,                 // no reformatting: the value is shown as-is
    Number, Currency, Percent, Scientific, Fraction,
    Date, Time,              // the value is a day or second serial
    Text,                    // no numeric coercion
    Custom(String),          // the pattern the user typed
}
```

**The families, and what each renders.** `decimals` is the cell's count when it carries one, and
`grouping` its grouping when it carries one.

| Family | A numeric value renders as | Default decimals | Default grouping |
|---|---|---|---|
| `General` | the computed text, verbatim | -- | -- |
| `Number` | a fixed-point decimal | 2 | ungrouped |
| `Currency` | a fixed-point decimal and the symbol of the cell's currency, placed by the forms (`TRAME-337`, `TRAME-338`) | 2 | grouped |
| `Percent` | the value times a hundred, then `%` | 0 | ungrouped |
| `Scientific` | exponent notation | 2 | -- |
| `Fraction` | a whole part and sixteenths, both signed together (`TRAME-106`) | -- | -- |
| `Date`, `Time` | the calendar date `2026-09-29`, the time of day `14:05:09` (`TRAME-107`) | -- | -- |
| `Text` | the text, verbatim | -- | -- |
| `Custom` | the value through the pattern (`TRAME-109`), in the language below | -- | -- |

**The rounding.** One function, `Decimal`, rounds each number a reader sees: a cell, a pattern, an
aggregate, the CSV and the PDF (`TRAME-395`). `2.675` is stored a hair under itself, and two
decimals still show `2.68`. A cut within fifteen digits reads fifteen digits, as Excel does. So
`=1.1*1.15`, a hair under `1.265`, shows `1.27`.

A cut past fifteen digits reads them all, so a long whole number loses none. A number that rounds
to zero shows no sign.

**The grouping.** A cell stores whether it groups, never a mark (`TRAME-330`). The mark comes
from the forms the reader sees the cell in (`TRAME-329`, `LOCALE-015`). Those are the document's
locale, or the reader's own under `AllMine`. English groups with a comma, and French with a narrow
no-break space. The neutral forms group with nothing, so a document with no locale shows `1234.5`
grouped or not (`LOCALE-013`).

A currency groups unless told otherwise, as it drew before the grouping existed. So a record that
names no grouping reads as version 9 drew it (`TRAME-334`).

**The currency.** A cell given the Currency format keeps the ISO 4217 code of the currency the
region of the workbook's locale tenders at that moment (`TRAME-338`). Excel writes the symbol into
the format in the same way. A later locale shows its currency on a cell given the format after it,
and leaves the others as they showed. Another format drops the code.

A record that keeps no code shows the currency of the workbook's locale (`TRAME-339`). The symbol
of a code comes from the CLDR table of the locales, and a code the table lacks shows itself.

**A step on a number in General.** General carries no decimal count. A decimal step or the
grouping on a number in General first turns the cell to Number, with the places its value shows
(`TRAME-332`). `3.14159` steps up to `3.141590`, and down to `3.1416`. Excel and LibreOffice do
the same.

The reason: the reader asked for one place more than they see, never for the two places of the
Number default. A word or an empty cell in General shows no number to count, so it stays in
General.

**Where it happens**, per cell, once:

1. The engine recomputes every dirty cell in the requested window.
2. The packing loop reads the cell's computed text and its resolved `CellStyle`.
3. `format_display` parses the text as an `f64`. A parse that fails returns the text (`TRAME-103`),
   which lets `#REF!` and a column header survive a format applied to the whole column.
4. `format_number` renders the value for the family and the decimal count.

Find, replace and CSV export read the same rendered text, never the computed one (`TRAME-108`).

**The reading of a text.** `NumberForms::read_entry` reads a text once, whatever way it came in
(`TRAME-445`). It answers one of these, or nothing, and the cell then keeps the text.

| A text | Stores | The format of a General cell |
|---|---|---|
| `1,234.5` in the forms of the reader | the number | General |
| `(5)` | the number, negative | General |
| `12.5%` | `0.125` | Percent, with the places typed |
| `$9.90`, `9.90 EUR` in a workbook in euros | the number | Currency, with the code of the sign. No place for a whole amount, two at least for another |
| `2026-01-10`, `1/10/2026`, `Jan 10, 2026` | the day serial | Date |
| `14:30`, `2:30 PM` | the fraction of the day | Time |
| `007`, a whole number of 16 digits | the text, behind the quote prefix | General |

A sign with letters, such as `CHF`, reads only in a workbook of that currency. `TOP 10` stays a
text, though `TOP` is the code of a currency.

**The pattern language** of `Custom`, the common subset of the spreadsheet formats:

| Piece | Renders |
|---|---|
| `;` | up to three sections: positive, negative, zero. A sign-chosen section prints the magnitude |
| `0` / `#` | a digit; `0` prints a zero where the number has none, `#` prints nothing |
| `.` / `,` / `%` | the decimal point, the thousands grouping, and the value times a hundred |
| `"text"` / `\c` | a literal |
| `y m d h s`, `AM/PM` | the date and time parts; `m` after `h` or before `s` is the minutes |
| anything else | itself |

A pattern a file brings is drawn as it stands and never refused. A pattern a user types is checked
first (`TRAME-425`). It is stored with `.` and `,` in every locale, and each reader sees the marks of
their own forms.

**The marks a person types** are those of the document (`TRAME-436`). `# ##0,00` in a French workbook
is stored as `#,##0.00`.

* A mark counts beside a digit place alone, so `dd.mm.yyyy` keeps its points in a German workbook.
* A plain space stands for the narrow one of French when it opens a group of three places. The
  spaces of a phone number, `00 00 00 00 00`, print as they stand.
* A `.` that is no mark of the locale keeps its stored sense, so `0.00` typed on a French keypad
  shows two places.

**Code.** The reading of a text is `ambre-client-core/src/locale/entry.rs`. `logic/styles.rs` --
`format_display`, `displayed_text`; `logic/packing.rs` -- `format_number`, `promote_general`;
`number_pattern` of `ambre-client-core` -- the calendar, the patterns;
`logic/commands.rs` -- the viewport packing loop that calls it.

---

## 3. SURFACE

| Control | Effect |
|---|---|
| the format list | the families, a check on the active one (`TRAME-157`), then `Your own pattern`, which shows the field (`TRAME-UI-385`) |
| the pattern field | the pattern of the active cell. Each key shows its result on that cell under the field (`TRAME-UI-330`) |
| five ready patterns | fill the field: two places, percent, a unit, brackets below zero, the number of a file. Each shows its result as a key does (`TRAME-UI-330`) |
| Apply, or Enter in the field | gives the pattern to the selected cells in one undo step (`TRAME-UI-331`); disabled while the pattern is blank or refused |
| General, under the field | clears the format of the selected cells and the field (`TRAME-UI-331`) |
| decrease decimals | removes one place from each selected cell's count, down to zero (`TRAME-105`) |
| increase decimals | adds one place to each selected cell's count, from its family default (`TRAME-105`) |
| both decimal buttons | disabled unless the active cell's family renders decimals, or it holds a number in General (`TRAME-104`) |
| `1 000`, beside the decimal buttons | sets the opposite of the grouping the active cell shows on each selected cell whose family groups (`TRAME-331`, `TRAME-440`); pressed while the active cell groups (`TRAME-336`), and disabled unless its family groups or it holds a number in General (`TRAME-333`) |
| a step or `1 000` on a number in General | turns the cell to Number with the places it shows first (`TRAME-332`) |

The grouping is the command `trame.format.grouping`, homed in the context panel. The palette lists
it from the registry. The range bar of the mockup carries no grouping, so it has none.

The controls read the active cell, like the rest of the toolbar, and write the whole selection. A
format edit is a restyle -- one undo item, one delta, whole-cell last-writer-wins -- and answers with
`DataReset`, so the viewport re-packs. Nothing recomputes: the engine's values did not change.

---

## 4. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The format is applied at pack time | storing the formatted text beside the raw text | the document must hold one value for two readers on different locales; a formatted string in the CRDT would be a second source of truth, and would break every formula reading the cell. |
| A non-numeric value ignores its format | rendering a type mismatch as an error value | a column formatted as Currency also holds its header and, after a broken reference, `#REF!`. Blanking those, or erroring on them, loses more than it explains. |
| The cell stores whether it groups, never the mark | storing the group mark, or the grouped text | two readers in two locales read one cell. A stored comma is a wrong mark for the French reader, and the same defect the locale register exists to close (`ambre-spec-locale.md section 5`). |
| A step on a number in General turns it to Number with the places it shows | refusing the step, or turning it to Number with the default of two | a disabled step on a number is the defect this rule closes. The default of two rounds `3.14159` to `3.14` on a request for one more place. |
| A currency groups when it names no grouping | one default for every family | Trame drew every currency grouped before the grouping existed. One default would ungroup each currency of an older workbook (`SCHEMA-017`). |
| A typed pattern is checked, an imported one is not | one rule for both | a refused import would drop the look of a cell the user never touched. A refused key costs nothing, and the line under the field says why. |
| The result comes from the Logic thread | a second renderer in the panel | the value and the forms of the reader live there. Two renderers of one pattern language disagree one day. |
| The family and the decimal count are two fields | folding the count into each numeric variant | the count is meaningful for four families and meaningless for six, and folding it in loses the precision a user chose the moment they change family. |
| `General` is the default and does nothing | defaulting to a fixed decimal count | a spreadsheet must show what was typed until asked otherwise; a default that rounds would make an untouched document lie about its own contents. |
| The currency follows the region of the workbook's locale | the euro in every workbook | the owner ruled on 2026-12-10 that the currency follows the workbook's locale, as Excel and Google Sheets do, and the euro only when the locale names none (`1-Foundations/ambre-spec-shell.md section 4`). A language alone names no region, so `en` and `fr` keep the euro. The symbol is CLDR's narrow one, `scripts/locale_table.py` reads it (`TRAME-337`) |
| A cell keeps the ISO 4217 code of its currency | the symbol written into the format, as Excel stores it | one symbol names several currencies: `$` is the dollar of the United States, of Canada and of Australia. A code names one, and its symbol comes from the CLDR table (`TRAME-338`) |
| A country-specific family is expressed as a pattern | a `Special` family, as Excel carries | a zip code, a phone number and a national identifier are one country's shapes, and one family per country is a list with no end. `Custom` carries an arbitrary pattern, so the shape is expressible without a family the rest of the world never selects. |

---

## 5. NOT BUILT, AND NOT YET RULED

* **A date with an hour stays a text.** `2026-01-10 14:30` is no form of the ruling, and neither are
  `14h30` and a duration past 24 hours.
* **A total counts a code.** `SUM` over a range reads a text of digits as its number, so `007` adds
  seven. Excel skips it. No rule says which one Trame wants.
* **An imported currency reads as a pattern.** The xlsx and OpenDocument readers know no currency
  code, so a currency of a file lands as `Custom`. Its grouping then rides in its pattern. The
  writers spell an ungrouped currency `0.00 [$\u{a4}]`, which no reader turns back into the family.

* **No control picks a currency.** A cell keeps the currency of the workbook's locale at the
  moment it takes the format (`TRAME-338`). Another currency takes a change of the locale first.
* **Nothing keeps a decimal count off a family that ignores it** (`TRAME-104`). The predicate is
  exhaustive, and its one use is greying the two buttons. The command merges whatever `decimals` it
  is given into whatever family the cell carries. A document written by anything but the toolbar --
  an import, a later API -- can hold a count on a `Text` cell. The row above is a rule about the
  control, not about the document.
* **Few tests pack a formatted cell** (`TRAME-157`). `format_display` is reached through the pack on
  Percent, and on a word under five families (`TRAME-103`). The three pass-through families and the
  fraction path through the pack loop are unread. The fraction test calls the renderer directly,
  so nothing proves the loop hands it the value the cell holds.
