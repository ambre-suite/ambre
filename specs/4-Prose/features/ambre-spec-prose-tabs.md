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

### 1.2 Press Tab

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-367` | `POST` | Tab in a block outside a list MUST type one tab character at the caret. | this spec section 4 | `ambre_prose::ui::input_tests::tab_in_a_paragraph_types_a_tab`; `::the_page_reads_tab_and_leaves_ctrl_tab` | none | verified |
| `PROSE-UI-368` | `POST` | Tab in a list item MUST indent the item, wherever the caret sits in it. | this spec section 4; `features/ambre-spec-prose-lists.md` section 4 | `ambre_prose::ui::input_tests::tab_in_a_list_item_indents_it` | none | verified |
| `PROSE-UI-369` | `POST` | Shift with Tab in a list item MUST outdent the item. | this spec section 4; `features/ambre-spec-prose-lists.md` section 4 | `ambre_prose::ui::input_tests::shift_tab_in_a_list_item_outdents_it` | none | verified |
| `PROSE-UI-371` | `FRAME` | Shift with Tab outside a list item MUST NOT write into the document. | this spec section 4 | `ambre_prose::ui::input_tests::shift_tab_in_a_paragraph_writes_nothing` | none | verified |

### 1.3 Leave the page by the keyboard

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-370` | `POST` | Tab or Shift with Tab pressed right after Escape MUST be left to the browser, which moves the focus out of the page. | this spec section 4 | `ambre_prose::ui::input_tests::escape_then_tab_leaves_the_page` -- the page hands both keys back unconsumed | none | verified |
| `PROSE-UI-372` | `FRAME` | A Tab that leaves the page MUST NOT write into the document. | this spec section 4 | `ambre_prose::ui::input_tests::escape_then_tab_leaves_the_page` -- no command is sent | none | verified |

* **Budget.** none of its own. A paragraph holding a tab is shaped at most four times, and the
  pass that shapes it is the row of `ambre-spec-budgets.md section 2`.
* **Boundary.** none: a tab is a character of the body, and the body reaches the relay sealed
  (`ZK-001`).
* **Verification.** 9 `verified`. Host tests hold the layout on shaped text, the keys on the view,
  and each file format by a write and a read.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| types a tab between a name and a date | watches | one tab character | the date on the next stop on both screens | none -- `PROSE-FEAT-340` |
| presses Tab in the third item of a list | types in the same item | the item one level deeper, and Bob's text | the item nested, with Bob's text, on both screens | none -- `PROSE-UI-368` |

---

## 3. MODEL

**Containers.** This feature owns none. A tab is the character U+0009 of a body, in the
`t:{tree_id}` text of `ambre-spec-prose-schema.md section 3`. Typing, pasting and importing keep it,
and drop every other control character.

**The default stops.** A stop sits every 35.4 points from the left indent: 708 twentieths of a
point, the interval the Word writer declares. A tab ends on the first stop past its start. A tab
that starts on a stop runs to the next one (`PROSE-FEAT-340`).

**Steps, for one paragraph that holds a tab:**

1. the shaper reads each tab as a space, which has the same length in bytes, so every offset of the
   text holds;
2. the paragraph is shaped and broken into lines;
3. each line is walked from its start. The first line starts after the first-line indent. Each tab
   takes the advance that carries it to its stop;
4. the paragraph is shaped again with those advances, and the steps repeat until no tab moves, four
   shapings at most.

A paragraph with no tab is shaped once.

**The files.** The Word reader reads `w:tab` and `w:ptab` as a tab, and the writer writes each tab
of a run as a `w:tab` of its own. The OpenDocument reader and writer map `text:tab`
(`PROSE-FEAT-341`, `PROSE-FEAT-342`).

**Code:** `crates/ambre-prose/src/logic/layout/tabs.rs` for the advance, and
`crates/ambre-prose/src/ui/input/tab.rs` for the key.

---

## 4. SURFACE

| Trigger | What happens |
|---|---|
| Tab in a paragraph, a heading, a cell or a code block | a tab at the caret, the selection replaced (`PROSE-UI-367`) |
| Tab in a list item | the item is indented, refused on the first item of a run (`PROSE-UI-368`) |
| Shift with Tab in a list item | the item is outdented (`PROSE-UI-369`) |
| Shift with Tab elsewhere | nothing (`PROSE-UI-371`) |
| Escape, then Tab or Shift with Tab | the focus leaves the page, forward or back (`PROSE-UI-370`) |
| `Ctrl+Tab` | the browser's own key |

**No keyboard trap.** Escape releases Tab for the next key alone, so a keyboard user always has a
way out (WCAG 2.1, success criterion 2.1.2).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A tab is shaped as a space with a spacing | an inline box in place of the tab | a box sits beside a character, never in its place. The tab would keep its own glyph, and each offset after it would count one more slot than the text holds |
| Tab types a tab | Tab moves the focus, as in a form | a writer types a tab, and a document imported with tabs could not be edited the way it was written. Escape then Tab keeps the way out |
| The default interval is 35.4 points | 36 points, half an inch | the Word writer declares 708 twentieths of a point, so a file read back in Word breaks its lines where Ambre broke them |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A justified line stretches a tab.** The shaper widens the spaces of a justified line, and it
  reads a tab as one. A word processor justifies only the text after the last tab.
* **A tab in right-to-left text draws as a glyph.** No stop is counted from the right edge.
* **The draft under the caret** counts its stops from its own start until the layout answers.
