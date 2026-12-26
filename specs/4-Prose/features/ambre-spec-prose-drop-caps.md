# AMBRE -- FEATURE: DROP CAPS

**Type:** Vertical (feature)

> A drop cap draws the first letter of a paragraph across its first lines, as a book opens a
> chapter. The lines beside the letter wrap around it. Word and OpenDocument keep it, and the PDF
> prints it.

The paragraph properties around it belong to `features/ambre-spec-prose-inline-styles.md`. The
shaping of a paragraph belongs to `features/ambre-spec-prose-page-rendering.md`.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The setting

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-380` | `INV` | A drop cap MUST span 2 to 5 lines, stand in the text or in the margin, and keep its distance from the text between 0 and 72 points. | this spec section 3 | `ambre_prose::logic::document::drop_cap::tests::a_drop_cap_reads_back_as_it_was_written`; `::a_value_outside_its_range_is_refused` | none | verified |

### 1.2 Set a drop cap

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-381` | `FAIL` | Given lines outside 2 to 5, or a distance outside 0 to 72 points, the write MUST be refused, named, and leave the paragraph as it was. | this spec section 3; `PROSE-FEAT-380` | `ambre_prose::logic::document::drop_cap::tests::a_value_outside_its_range_is_refused`; `ambre_prose::logic::drop_caps::tests::a_refused_drop_cap_leaves_the_selection_as_it_was` | none | verified |
| `PROSE-FEAT-382` | `POST` | Setting a drop cap MUST write only the fields whose value differs, over every paragraph of the selection, as one undo step. | this spec section 3 | `ambre_prose::logic::drop_caps::tests::setting_a_drop_cap_writes_only_what_differs`; `::a_selection_takes_one_drop_cap_in_one_undo_step` | none | verified |
| `PROSE-FEAT-383` | `FRAME` | Setting a drop cap MUST NOT change the text, the marks or another property of the paragraph. | this spec section 3 | `ambre_prose::logic::drop_caps::tests::setting_a_drop_cap_writes_only_what_differs` | none | verified |
| `PROSE-FEAT-384` | `POST` | A split MUST leave the drop cap on the paragraph that keeps the start, and the new paragraph MUST carry none. | this spec section 3; `PROSE-038` | `ambre_prose::logic::drop_caps::tests::a_split_leaves_the_drop_cap_on_the_first_half` | none | verified |

### 1.3 Lay out and draw the letter

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-385` | `OBS` | The letter MUST be the first grapheme cluster of the paragraph, with a quotation mark before it taken along, and a paragraph that holds no text or starts with a space MUST draw none. | this spec section 3 | `ambre_prose::logic::layout::drop_cap::tests::the_letter_is_the_first_grapheme_and_its_quote` | none | verified |
| `PROSE-FEAT-386` | `OBS` | A dropped letter MUST stand with its top on the cap height of the first line and its baseline on the baseline of the last line it spans. | this spec section 3 | `ambre_prose::logic::layout::drop_cap::tests::a_dropped_letter_spans_its_lines` | none | verified |
| `PROSE-FEAT-387` | `OBS` | The lines beside a dropped letter MUST start past the letter and its distance and end at the right indent, and the lines under it MUST take the whole width. | this spec section 3 | `ambre_prose::logic::layout::drop_cap::tests::the_lines_beside_the_letter_wrap_around_it` | none | verified |
| `PROSE-FEAT-388` | `OBS` | A letter in the margin MUST end its distance before the left indent, and every line of its paragraph MUST keep the whole width. | this spec section 3 | `ambre_prose::logic::layout::drop_cap::tests::a_letter_in_the_margin_leaves_the_lines_whole` | none | verified |
| `PROSE-FEAT-389` | `OBS` | A paragraph of fewer lines than its letter spans MUST stand as tall as those lines, so the next block starts under the letter. | this spec section 3 | `ambre_prose::logic::layout::drop_cap::tests::a_short_paragraph_is_as_tall_as_its_letter` | none | verified |
| `PROSE-FEAT-390` | `OBS` | The letter MUST be set in the font of the drop cap, or in the font of the paragraph when the drop cap names none. | this spec section 3 | `ambre_prose::logic::layout::drop_cap::tests::the_letter_takes_the_font_of_the_drop_cap`; `ambre_app::shell::prose_entries::the_drop_cap_controls_write_the_place_the_lines_and_the_font` | none | verified |
| `PROSE-FEAT-391` | `OBS` | The page MUST draw the letter at its size, beside the lines it spans, in the ink of the text. | this spec section 3 | `ambre_prose::ui::paint::tests::a_drop_cap_paints_its_letter_beside_its_lines` | none | verified |

### 1.4 The caret over the letter

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-445` | `OBS` | A press on the left half of the letter MUST set the caret before it, and a press on its right half MUST set it after it. | this spec section 4 | `ambre_prose::logic::layout::drop_cap::tests::a_press_on_the_letter_sets_the_caret_beside_it`; `ambre_prose::ui::input_tests::entries::the_drop_cap_command_then_a_press_and_home_set_the_caret_by_the_letter` | none | verified |
| `PROSE-UI-446` | `OBS` | The caret before the letter MUST stand on its left edge, as tall as the letter, and a selection over the letter MUST cover its box. | this spec section 4 | `ambre_prose::logic::layout::drop_cap::tests::the_caret_and_the_selection_cover_the_letter` | none | verified |
| `PROSE-UI-447` | `OBS` | Home on the first line MUST move the caret before the letter, and End there MUST move it to the end of that line. | this spec section 4 | `ambre_prose::logic::layout::drop_cap::tests::home_on_the_first_line_goes_before_the_letter`; `ambre_prose::ui::input_tests::entries::the_drop_cap_command_then_a_press_and_home_set_the_caret_by_the_letter` | none | verified |
| `PROSE-UI-448` | `OBS` | A deletion of the letter MUST make the next grapheme cluster of the paragraph the letter, on the next layout. | this spec section 4 | `ambre_prose::logic::drop_caps::tests::deleting_the_letter_drops_the_next_one` | none | verified |
| `PROSE-UI-450` | `OBS` | The context panel MUST read the drop cap of the selection, and read mixed over two paragraphs whose drop caps differ. | this spec section 4 | `ambre_prose::logic::drop_caps::tests::the_panel_reads_the_drop_cap_of_the_selection` | none | verified |

### 1.5 Set a drop cap from the shell

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-449` | `POST` | The paragraph section of the context panel MUST offer None, Dropped and In margin, the lines from 2 to 5, and the font of the letter, and write each choice over the selection. | this spec section 4; `ambre-spec-shell.md` section 2 | `ambre_prose::ui::input_tests::a_drop_cap_choice_writes_over_the_selection`; `ambre_app::shell::prose_entries::the_drop_cap_controls_write_the_place_the_lines_and_the_font` | none | verified |
| `PROSE-UI-451` | `POST` | The palette command Drop cap MUST give every paragraph of the selection a dropped letter of three lines, and take it off when the first of them has one. | this spec section 4 | `ambre_prose::ui::input_tests::the_drop_cap_command_turns_the_letter_on_and_off`; `ambre_prose::ui::input_tests::entries::the_drop_cap_command_then_a_press_and_home_set_the_caret_by_the_letter` | none | verified |
| `PROSE-UI-452` | `FRAME` | A choice of the drop cap control or the palette command MUST NOT write a paragraph outside the selection. | this spec section 4 | `ambre_prose::ui::input_tests::a_drop_cap_choice_writes_over_the_selection`; `::the_drop_cap_command_turns_the_letter_on_and_off` | none | verified |

### 1.6 Import and export

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-IO-173` | `IO` | A Word paragraph framed as a drop cap MUST land as the drop cap of the paragraph after it, its letter put back at the start of that text, with its lines, its place, its font and its distance. | this spec section 3; `PROSE-IO-168` | `ambre_prose_form::word_read::tests::a_framed_drop_cap_lands_on_the_paragraph_after_it`; `ambre_prose::logic::office_fixture_tests::a_drop_cap_survives_a_word_and_an_opendocument_file` | none | verified |
| `PROSE-IO-174` | `IO` | A drop cap MUST leave a Word file as a framed paragraph holding the letter, with `w:dropCap`, `w:lines` and `w:hSpace`, then the paragraph holding the rest. | this spec section 3 | `ambre_prose_form::word_write::tests::a_drop_cap_leaves_as_a_framed_letter`; `ambre_prose::logic::office_fixture_tests::a_drop_cap_survives_a_word_and_an_opendocument_file` | none | verified |
| `PROSE-IO-175` | `IO` | An OpenDocument paragraph whose style carries `style:drop-cap` MUST land with a dropped letter of its lines and its distance. | this spec section 3 | `ambre_odt::fixtures::a_drop_cap_survives_a_round_trip`; `ambre_prose::logic::office_fixture_tests::a_drop_cap_survives_a_word_and_an_opendocument_file` | none | verified |
| `PROSE-IO-176` | `IO` | A drop cap MUST leave an OpenDocument file as `style:drop-cap` in the automatic style of its paragraph, and a letter in the margin MUST leave as a dropped one, reported approximated. | this spec section 3 | `ambre_odt::fixtures::a_drop_cap_survives_a_round_trip`; `::a_letter_in_the_margin_leaves_as_a_dropped_one`; `ambre_prose::logic::office_fixture_tests::a_drop_cap_survives_a_word_and_an_opendocument_file` | none | verified |
| `PROSE-IO-177` | `IO` | A drop cap MUST leave an HTML file as its letter in a span floated left, sized to the lines it spans. | this spec section 3 | `ambre_prose::logic::interop::html::tests::a_drop_cap_leaves_as_a_floated_letter` | none | verified |
| `PROSE-IO-178` | `IO` | The PDF MUST print the letter at the size and the place the page draws it. | this spec section 3; `PROSE-FEAT-391` | `ambre_prose::ui::paint::tests::a_drop_cap_prints_its_letter_into_the_pdf` | none | verified |

* **Budget.** none of its own. A paragraph with a drop cap shapes its letter twice and its text
  twice, and the pass that shapes it is the row of `ambre-spec-budgets.md section 2`.
* **Boundary.** none: the drop cap is four keys of a block node, sealed with the document
  (`ZK-001`).
* **Verification.** 26 `verified`. Host tests hold the layout on shaped text and the store on the
  document. They hold the controls on the view, and each file format by a write and a read.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| sets the drop cap of a paragraph to four lines | sets its font to Serif at the same moment | a drop cap of four lines in Serif | the same letter on both screens | `ambre_prose::logic::convergence_tests::two_peers_setting_two_fields_of_one_drop_cap_keep_both` |
| drops the letter into the text | puts it in the margin at the same moment | one of the two places | the same place on both screens | `ambre_prose::logic::convergence_tests::two_peers_placing_one_drop_cap_two_ways_converge` |
| deletes the first letter of a paragraph with a drop cap | watches | the text without it | the next letter drawn large on both screens | none -- `PROSE-UI-448` |

---

## 3. MODEL

**Containers.** The drop cap is four keys of the node map of its block, one per field
(`PROSE-172`, `ambre-spec-prose-schema.md section 3`):

| Key | Type | Holds |
| :--- | :--- | :--- |
| `dc` | `u8` | the place: 1 dropped, 2 in the margin; absent means no drop cap |
| `dcl` | `u8` | the lines it spans, 2 to 5; absent means 3 |
| `dcf` | String | the family of the letter; absent means the family of the paragraph |
| `dcd` | `f32` | the distance from the text, in points; absent means 0 |

One key per field lets two peers set two fields at once and keep both. Taking the drop cap off
removes `dc` alone; the other keys stay and come back with the next drop cap.

```rust
/// Where the letter stands.
pub enum DropCapPosition { Dropped, InMargin }

/// A drop cap, as a paragraph reads it.
pub struct DropCap {
    pub position: DropCapPosition,
    pub lines:    Bounded<DropCapLines>,     // 2 to 5
    pub font:     Option<FontFamily>,        // None: the paragraph's family
    pub distance: PrintLength<Pt>,           // 0 to 72 points
}

/// What a write changes. `None` leaves the field alone.
pub struct DropCapEdit {
    pub position: Option<DropCapPlace>,      // Off | Dropped | InMargin
    pub lines:    Option<Bounded<DropCapLines>>,
    pub font:     Option<Option<FontFamily>>,
    pub distance: Option<PrintLength<Pt>>,
}
```

`SetSelectionDropCap { anchor, focus, edit }` writes the edit over every paragraph the selection
covers and commits once (`PROSE-FEAT-382`). A field already holding the value is not written. A
split copies the paragraph style to the new paragraph, never the drop cap (`PROSE-FEAT-384`).

**The letter** is the first grapheme cluster of the text. A quotation mark before it is taken along,
as Word takes it. A paragraph that holds no text, or starts with a space or a tab, draws no letter
(`PROSE-FEAT-385`). The letter stays a character of the text: the drop cap changes how it is drawn,
never what the paragraph holds.

**Steps, for one paragraph with a dropped letter of N lines:**

1. the text after the letter is shaped and broken to the width of the paragraph;
2. the span of the letter runs from the cap height of the first line down to the baseline of line
   N. A paragraph of fewer lines counts the missing
   lines at the height of its last one;
3. the letter is shaped in its family at the size whose cap height is that span;
4. the text is broken again: lines 1 to N start at the advance of the letter plus the distance, and
   end at the right indent. The lines under them take the whole width;
5. the letter is placed with its baseline on the baseline of line N (`PROSE-FEAT-386`,
   `PROSE-FEAT-387`).

A letter in the margin takes steps 1 to 3 and 5, and sits left of the left indent by its advance
plus the distance. Its lines keep the whole width (`PROSE-FEAT-388`). A paragraph with a drop cap
takes no first-line indent. Its height is at least the bottom of line N, so the block after it
starts under the letter (`PROSE-FEAT-389`).

**The caret.** The letter keeps its offsets in the text, so the caret steps over it as over any
grapheme. A press on the letter, the caret before it and a selection over it read the box of the
letter (`PROSE-UI-445`, `PROSE-UI-446`). A paragraph with a drop cap is shaped whole after an edit:
the window of `PROSE-128` keeps no line beside the letter.

**The files.**

| Format | Read from | Written to |
| :--- | :--- | :--- |
| Word | a paragraph whose `w:framePr` carries `w:dropCap` `drop` or `margin`: `w:lines`, `w:hSpace` in twentieths of a point, and the font of its first run. Its text is put at the start of the next paragraph, which takes the drop cap. Lines outside 2 to 5 are held to that range and reported approximated | a paragraph of the letter alone, its `w:framePr` with `w:dropCap`, `w:lines`, `w:hSpace`, `w:wrap="around"`, `w:vAnchor="text"` and `w:hAnchor="text"`, then the paragraph of the rest of the text |
| OpenDocument | `style:drop-cap` of the nearest style of the chain that declares one, of `style:length` 1: `style:lines` and `style:distance` | `style:drop-cap` in the automatic style of the paragraph; a letter in the margin leaves as a dropped one, reported approximated |
| HTML | read as text | the letter in a `span` floated left, at the height of its lines |
| PDF | -- | the letter, as the page draws it (`PROSE-IO-178`) |

**Code:** `crates/ambre-prose/src/logic/document/drop_cap.rs` for the store,
`crates/ambre-prose/src/logic/drop_caps.rs` for the command,
`crates/ambre-prose/src/logic/layout/drop_cap.rs` for the shaping,
`crates/ambre-prose-form/src/word_read.rs` and `word_write.rs` for the Word mapping.

---

## 4. SURFACE

| Trigger | What happens |
|---|---|
| Drop cap in the paragraph section of the context panel | None takes the letter off; Dropped and In margin set the place (`PROSE-UI-449`) |
| Lines, beside it | the lines the letter spans, 2 to 5 (`PROSE-UI-449`) |
| Font, beside it | the family of the letter, or Default for the paragraph's own (`PROSE-UI-449`, `PROSE-FEAT-390`) |
| the palette command Drop cap | a dropped letter of three lines, or none (`PROSE-UI-451`) |
| a press on the letter | the caret before or after it (`PROSE-UI-445`) |
| Home on the first line | the caret before the letter (`PROSE-UI-447`) |

The home of the command is the context panel, and the palette reaches it (`ambre-spec-shell.md`
section 2). The context menu shows no drop cap. Its rows are the clipboard and the commands of the
selection, and a drop cap is a setting of the paragraph.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The letter stays a character of the paragraph | a frame paragraph of its own, as Word stores it | the word the letter starts would be two paragraphs. A search, a spell check and a copy would each meet half a word, and an edit of the first letter would edit another block |
| One key per field | one value for the whole drop cap | two peers setting the lines and the font of one drop cap would write two versions of one value, and the merge would keep one. Keyed per field, each keeps its own |
| The lines beside the letter are broken to a narrower width | an inline box as wide as the letter on each line | a box sits on the first line alone. The lines under it would start at the left indent, over the letter |
| A paragraph with a drop cap is shaped whole after an edit | the window of lines of `PROSE-128` | the window starts on a line before the edit, and the lines beside the letter break to another width. A window would break them to the whole width |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A page break inside the lines of the letter.** The paragraph may break between two lines its
  letter spans, and the letter then runs into the bottom margin.
* **A drop cap of a word, or of several letters.** OpenDocument writes `style:length` above 1 or
  `word`. The import takes the first letter alone.
* **The next paragraph beside a short one.** Word wraps the paragraph after a short one around the
  letter; Prose starts it under the letter.
* **A style carries no drop cap.** A Word style with a frame lands nothing.
