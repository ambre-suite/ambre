# AMBRE -- FEATURE: TABS AND TAB STOPS

**Type:** Vertical (feature)

> A tab moves the text after it to the next stop of its line. A form, a letter or a table of
> contents lines its columns up with it. The Tab key types one, and nests a list item instead.

The indents the stops count from belong to `features/ambre-spec-prose-inline-styles.md`. The
nesting a Tab gives a list item belongs to `features/ambre-spec-prose-lists.md`.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-340` | `OBS` | A tab MUST end on the first default stop past the point where it starts, the stops set every 35.4 points from the left indent. | this spec section 3 | `ambre_prose::logic::layout::tabs::tests::a_tab_ends_on_the_next_default_stop`; `::a_tab_past_or_on_a_stop_runs_to_the_next_one`; `::the_stops_count_from_the_left_indent`; `::a_tab_on_a_broken_line_counts_from_that_line` | none | verified |
| `PROSE-FEAT-341` | `IO` | A tab that a Word or an OpenDocument file carries MUST land in the text as a tab character. | this spec section 3 | `ambre_prose::logic::office_fixture_tests::a_tab_of_the_text_survives_a_word_and_an_opendocument_file` | none | verified |
| `PROSE-FEAT-342` | `IO` | A tab of the text MUST leave a Word or an OpenDocument file as the tab element of that format. | this spec section 3 | `ambre_docx::roundtrip::a_tab_in_a_run_is_written_as_a_tab_element`; `ambre_prose::logic::office_fixture_tests::a_tab_of_the_text_survives_a_word_and_an_opendocument_file` -- the OpenDocument reader collapses a bare tab character as white space | none | verified |
| `PROSE-FEAT-343` | `OBS` | A tab MUST end on the first stop of its paragraph past its start, and on a default stop only past the last of them. | this spec section 3 | `ambre_prose::logic::layout::tabs::tests::a_tab_ends_on_the_paragraph_stop_then_the_defaults` | none | verified |
| `PROSE-FEAT-344` | `OBS` | At a centred stop, the text after a tab up to the next tab or the line end MUST be centred on the stop. | this spec section 3 | `ambre_prose::logic::layout::tabs::tests::a_centred_stop_centres_the_text_after_the_tab` | none | verified |
| `PROSE-FEAT-345` | `OBS` | At a right stop, the text after a tab up to the next tab or the line end MUST end on the stop. | this spec section 3 | `ambre_prose::logic::layout::tabs::tests::a_right_stop_ends_the_text_after_the_tab` | none | verified |
| `PROSE-FEAT-346` | `OBS` | At a decimal stop, the first decimal separator of the text after a tab MUST sit on the stop, and a text with none MUST end on it. | this spec section 3 | `ambre_prose::logic::layout::tabs::tests::a_decimal_stop_puts_the_separator_on_it` | none | verified |
| `PROSE-FEAT-347` | `OBS` | A tab whose stop carries a leader MUST fill its whole advance with that leader: dots, dashes or a line on the baseline. | this spec section 3 | `ambre_prose::logic::layout::tabs::tests::a_leader_runs_over_the_tab_that_reaches_its_stop`; `ambre_prose::ui::paint::tests::a_dotted_leader_paints_a_row_of_dots_across_its_tab` -- the dots in the ink of the text, on one line, across the gap | none | verified |
| `PROSE-FEAT-348` | `OBS` | A stop MUST sit at its distance from the left edge of the text column, whatever the indents of its paragraph. | this spec section 3; `ambre-spec-prose-schema.md` section 3 (`PROSE-150`) | `ambre_prose::logic::layout::tabs::tests::a_stop_counts_from_the_column_whatever_the_indent` | none | verified |
| `PROSE-FEAT-349` | `IO` | A Word paragraph MUST land with the stops its style chain and its own properties set, a stop its own properties clear left out. | this spec section 3 | `ambre_docx::read::tabs::tests::a_paragraph_merges_its_style_stops_and_clears_one`; `ambre_prose::logic::office_fixture_tests::the_tab_stops_of_a_paragraph_survive_a_word_and_an_opendocument_file` | none | verified |
| `PROSE-FEAT-350` | `IO` | The stops of a paragraph MUST leave a Word file as the tab stops of its paragraph properties, each with its alignment and its leader. | this spec section 3 | `ambre_docx::roundtrip::a_written_document_reads_back_whole` -- the generated paragraphs carry stops; `ambre_prose::logic::office_fixture_tests::the_tab_stops_of_a_paragraph_survive_a_word_and_an_opendocument_file` | none | verified |
| `PROSE-FEAT-351` | `IO` | An OpenDocument paragraph MUST land with the stops of the nearest style of its chain that declares any. | this spec section 3 | `ambre_odt::fixtures::the_tab_stops_of_a_paragraph_survive_a_round_trip`; `ambre_prose::logic::office_fixture_tests::the_tab_stops_of_a_paragraph_survive_a_word_and_an_opendocument_file` | none | verified |
| `PROSE-FEAT-352` | `IO` | The stops of a paragraph MUST leave an OpenDocument file in the automatic style of that paragraph, each with its alignment and its leader. | this spec section 3 | `ambre_odt::fixtures::the_tab_stops_of_a_paragraph_survive_a_round_trip`; `ambre_prose::logic::office_fixture_tests::the_tab_stops_of_a_paragraph_survive_a_word_and_an_opendocument_file` | none | verified |
| `PROSE-FEAT-353` | `IO` | An import MUST land each stop a paragraph of the file carries on the paragraph it lands as. | this spec section 3 | `ambre_prose::logic::office_fixture_tests::the_tab_stops_of_a_paragraph_survive_a_word_and_an_opendocument_file` | none | verified |
| `PROSE-FEAT-354` | `INV` | A paragraph MUST hold at most 64 stops: a reader keeps the first 64 by position. | this spec section 3, the values of the format | `ambre_docx::read::tabs::tests::a_paragraph_holds_at_most_sixty_four_stops`; `ambre_prose::logic::document::tabs::tests::a_stop_outside_the_column_or_past_sixty_four_is_refused` | none | verified |
| `PROSE-FEAT-357` | `OBS` | A justified line MUST stretch its spaces and never its tabs, and a tab whose stop lies past the column MUST break the line before the text after it. | this spec section 3 | `ambre_prose::logic::layout::tabs::tests::a_justified_line_leaves_its_tab_on_the_stop`; `::a_tab_past_the_right_indent_wraps` | none | verified |

### 1.2 Press Tab

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-367` | `POST` | Tab in a block outside a list and a table MUST type one tab character at the caret. | this spec section 4 | `ambre_prose::ui::input_tests::tab_in_a_paragraph_types_a_tab`; `::the_page_reads_tab_and_leaves_ctrl_tab` | none | verified |
| `PROSE-UI-368` | `POST` | Tab in a list item MUST indent the item, wherever the caret sits in it. | this spec section 4; `features/ambre-spec-prose-lists.md` section 4 | `ambre_prose::ui::input_tests::tab_in_a_list_item_indents_it`; `ambre_prose::ui::caret_table_tests::tab_in_a_list_item_of_a_cell_indents_it` | none | verified |
| `PROSE-UI-369` | `POST` | Shift with Tab in a list item MUST outdent the item. | this spec section 4; `features/ambre-spec-prose-lists.md` section 4 | `ambre_prose::ui::input_tests::shift_tab_in_a_list_item_outdents_it` | none | verified |
| `PROSE-UI-371` | `FRAME` | Shift with Tab outside a list item and a table MUST NOT write into the document. | this spec section 4 | `ambre_prose::ui::input_tests::shift_tab_in_a_paragraph_writes_nothing` | none | verified |
| `PROSE-UI-503` | `FRAME` | Tab and Shift with Tab MUST act on the kind the block has once every command sent before them landed, never on the kind an older layout shows. | this spec section 4; `PROSE-UI-502` | `ambre_prose::ui::input_tests::tab_right_after_enter_nests_the_new_item`; `ambre_prose::ui::input_tests::tab_right_after_a_paragraph_becomes_an_item_nests_it`; `ambre_prose::ui::input_tests::tab_right_after_an_item_leaves_its_list_types_a_tab`; `ambre_prose::ui::input_tests::tab_asks_nothing_once_the_layout_holds_the_block`; `ambre_prose::ui::input_tests::refresh::every_command_that_changes_a_kind_makes_the_layout_late` -- each command of the shared fixture | none | verified |

### 1.3 Leave the page by the keyboard

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-370` | `POST` | Tab or Shift with Tab pressed right after Escape MUST be left to the browser, which moves the focus out of the page. | this spec section 4 | `ambre_prose::ui::input_tests::escape_then_tab_leaves_the_page` -- the page hands both keys back unconsumed | none | verified |
| `PROSE-UI-372` | `FRAME` | A Tab that leaves the page MUST NOT write into the document. | this spec section 4 | `ambre_prose::ui::input_tests::escape_then_tab_leaves_the_page` -- no command is sent | none | verified |

### 1.4 Place, move or remove a tab stop

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-373` | `POST` | A placement, a removal or a move of a stop MUST write the paragraph once, as one undo step. | this spec section 3 | `ambre_prose::logic::document::tabs::tests::a_placed_stop_reads_back_by_position`; `::a_move_is_one_write_and_one_undo_step` | none | verified |
| `PROSE-UI-374` | `FRAME` | A stop write MUST NOT touch another stop or another property of the paragraph. | this spec section 3 | `ambre_prose::logic::document::tabs::tests::a_stop_write_touches_no_other_stop_and_no_other_property` | none | verified |
| `PROSE-FEAT-356` | `FAIL` | Given a stop outside the column, or a 65th stop, the write MUST be refused, named, and leave the paragraph as it was. | this spec section 3; `PROSE-FEAT-354` | `ambre_prose::logic::document::tabs::tests::a_stop_outside_the_column_or_past_sixty_four_is_refused` | none | verified |

### 1.5 Split a paragraph that holds stops

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-355` | `POST` | The new paragraph of a split MUST carry the stops of the paragraph it came from. | this spec section 3; `PROSE-038` | `ambre_prose::logic::document::tabs::tests::a_split_keeps_the_stops` | none | verified |

**Frame:** `PROSE-042`

* **Budget.** none of its own. A paragraph holding a tab is shaped at most four times, and the
  pass that shapes it is the row of `ambre-spec-budgets.md section 2`.
* **Boundary.** none: a tab is a character of the body, and the body reaches the relay sealed
  (`ZK-001`).
* **Verification.** 27 `verified`. Host tests hold the layout on shaped text, the keys on the view,
  and each file format by a write and a read.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| types a tab between a name and a date | watches | one tab character | the date on the next stop on both screens | none -- `PROSE-FEAT-340` |
| presses Tab in the third item of a list | types in the same item | the item one level deeper, and Bob's text | the item nested, with Bob's text, on both screens | none -- `PROSE-UI-368` |
| places a right stop at 15 cm | places a left stop at 5 cm in the same paragraph | both stops | both stops, the same columns on both screens | `ambre_prose::logic::convergence_tests::two_peers_placing_two_stops_keep_both` |
| places a centred stop at 5 cm | places a decimal stop at 5 cm | one stop at 5 cm | the same stop on both screens | `ambre_prose::logic::convergence_tests::two_peers_placing_at_one_position_converge_on_one_stop` |

---

## 3. MODEL

**Containers.** A tab is the character U+0009 of a body, in the `t:{tree_id}` text of
`ambre-spec-prose-schema.md section 3`. Typing, pasting and importing keep it, and drop every other
control character. The stops of a block are the `tb` map of its node (`PROSE-150`).

**A stop.** A position from the left edge of the text column, an alignment and a leader:

| Field | Values |
| :--- | :--- |
| position | 0 to 1 584 points, 22 inches, the widest page Word lays out |
| alignment | left, centred, right, decimal |
| leader | none, dotted, dashed, line |

A paragraph holds 64 stops at most, as Word does (`PROSE-FEAT-354`). The stops of a paragraph count
from the column, so an indent moves the text and never a stop (`PROSE-FEAT-348`).

**The default stops.** A stop sits every 35.4 points from the left indent: 708 twentieths of a
point, the interval the Word writer declares. A tab ends on the first stop of its paragraph past its
start, and on the next default stop once none lies further. A tab that starts on a stop runs to the
next one (`PROSE-FEAT-340`, `PROSE-FEAT-343`).

**The segment of a tab** is the text after it, up to the next tab or the line end. A centred stop
centres it, a right stop ends it on the stop, and a decimal stop puts its first `.` or `,` there. A
tab that would run backwards takes no width (`PROSE-FEAT-344` to `PROSE-FEAT-346`).

**Steps, for one paragraph that holds a tab:**

1. the shaper reads each tab as a space, which has the same length in bytes, so every offset of the
   text holds;
2. the paragraph is shaped and broken into lines;
3. each line is walked from its start. The first line starts after the first-line indent. Each tab
   takes the advance that carries its segment to its stop;
4. the paragraph is shaped again with those advances, and the steps repeat until no tab moves, four
   shapings at most.

A paragraph with no tab is shaped once. The paint walks each line again to find the stop each tab
reached, and draws its leader across the advance of the tab (`PROSE-FEAT-347`).

**One write per gesture.** `SetTabStop` removes the stop at one position and sets another, so a
move is one write and one undo step (`PROSE-UI-373`). A split carries the stops to the new
paragraph, as it carries the paragraph style (`PROSE-FEAT-355`).

**The files.** The Word reader reads `w:tab` and `w:ptab` as a tab, and the writer writes each tab
of a run as a `w:tab` of its own. The OpenDocument reader and writer map `text:tab`
(`PROSE-FEAT-341`, `PROSE-FEAT-342`).

| Format | Stops read from | Stops written to |
| :--- | :--- | :--- |
| Word | `w:tabs` of the style chain, the root first, then of the paragraph; `clear` removes a stop | `w:tabs` of the paragraph |
| OpenDocument | `style:tab-stops` of the nearest style of the chain that declares any | `style:tab-stops` of the automatic style of the paragraph |

A bar tab of Word draws a rule and sets no stop, so the reader leaves it out. A Word leader `dot` and
`middleDot` read as dotted, `hyphen` as dashed, `underscore` and `heavy` as a line.

**Code:** `crates/ambre-prose/src/logic/layout/tabs.rs` for the advance and the leaders,
`crates/ambre-prose/src/logic/document/tabs.rs` for the register,
`crates/ambre-prose/src/ui/input/tab.rs` for the key, `crates/ambre-docx/src/read/tabs.rs` for the
Word reader.

---

## 4. SURFACE

| Trigger | What happens |
|---|---|
| Tab in a paragraph, a heading or a code block, outside a table | a tab at the caret, the selection replaced (`PROSE-UI-367`) |
| Tab in a list item | the item is indented, refused on the first item of a run (`PROSE-UI-368`) |
| Shift with Tab in a list item | the item is outdented (`PROSE-UI-369`) |
| Tab or Shift with Tab in a cell, outside a list item | the next or the previous cell (`features/ambre-spec-prose-tables.md section 4`, `PROSE-UI-567`, `PROSE-UI-568`) |
| Shift with Tab elsewhere | nothing (`PROSE-UI-371`) |
| Escape, then Tab or Shift with Tab | the focus leaves the page, forward or back (`PROSE-UI-370`) |
| `Ctrl+Tab` | the browser's own key, but a tab in a cell (`ambre-spec-prose-table-configuration.md`, `PROSE-FEAT-430`) |

**The kind Tab reads.** The layout names the kind of each block. It arrives after the answer to the
command that changed it, so a Tab typed at once could read the old one. From a command that may
change a kind until a layout made after it, Tab asks the Logic thread with `ReadBlockKind`. The
input waits for `BlockKind`, then Tab acts on it (`PROSE-UI-503`). At any other time Tab reads the
layout and asks nothing.

The layout names no kind for a block in a cell, so Tab asks there each time. The answer names the
cell too, which the step needs.

**No keyboard trap.** Escape releases Tab for the next key alone, so a keyboard user always has a
way out (WCAG 2.1, success criterion 2.1.2).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A tab is shaped as a space with a spacing | an inline box in place of the tab | a box sits beside a character, never in its place. The tab would keep its own glyph, and each offset after it would count one more slot than the text holds |
| A stop counts from the column | a stop counted from the left indent, as OpenDocument counts it by default | an indent drawn on the ruler would carry every stop with it, and a Word file, which counts from the column, would read back moved |
| One stop per position, last writer wins | a list of stops | two peers placing two stops at once write two versions of one list, and the merge keeps one of them: a stop is lost. Keyed by position, each placement is its own key |
| Tab types a tab | Tab moves the focus, as in a form | a writer types a tab, and a document imported with tabs could not be edited the way it was written. Escape then Tab keeps the way out |
| The default interval is 35.4 points | 36 points, half an inch | the Word writer declares 708 twentieths of a point, so a file read back in Word breaks its lines where Ambre broke them |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A justified line stretches a tab.** The shaper widens the spaces of a justified line, and it
  reads a tab as one. A word processor justifies only the text after the last tab.
* **A tab in right-to-left text draws as a glyph.** No stop is counted from the right edge.
* **The draft under the caret** counts its stops from its own start until the layout answers.
* **A style carries no stop.** Prose stores no paragraph property on a style. An import so merges
  the stops of a Word style into each of its paragraphs, and an export writes them there.
* **An OpenDocument stop counts from the column.** A file that counts its stops from the indent,
  the LibreOffice default, lands them moved by the indent the import drops.
* **The decimal separator is `.` or `,`,** whichever comes first, whatever the locale.
