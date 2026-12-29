# AMBRE -- FEATURE: SECTIONS OF A DOCUMENT

**Type:** Vertical (feature)

> A report holds one wide table on a page turned on its side, between pages that stand. A section
> break starts a part of the document with its own page, header, footer and page numbers.

What the break stores, and how two members merge it, belongs to `ambre-spec-prose-schema.md section 5`.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The pages of a part

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-545` | `INV` | A section break MUST start a new page, and every page up to the next break takes the format, the orientation and the margins of the part. | this spec section 3; `PROSE-180` | `ambre_prose::logic::layout::part::tests::each_part_has_a_sheet_of_its_own` | none | verified |
| `PROSE-FEAT-546` | `INV` | The text of a part MUST break at the width and at the height of its own pages. | this spec section 3; `PROSE-FEAT-545` | `ambre_prose::logic::layout::part::tests::the_text_of_a_part_fills_its_own_sheet`; `::a_part_breaks_its_pages_at_its_own_height` | none | verified |
| `PROSE-FEAT-547` | `INV` | A page MUST draw the header and the footer of its part, and the first page that differs is the first page of the part. | this spec section 3; `PROSE-180`; `PROSE-UI-133` | `ambre_prose::logic::layout::part::tests::each_part_draws_its_own_bands` | none | verified |
| `PROSE-FEAT-548` | `INV` | A part MUST number its pages after the part before, or from the number it names, and a page number field, a table of contents and a cross reference show that number. | this spec section 3, the numbers; `PROSE-188` | `ambre_prose::logic::layout::part::tests::a_part_numbers_its_pages` | none | verified |
| `PROSE-FEAT-549` | `INV` | A part with no text MUST keep one page. | this spec section 3 | `ambre_prose::logic::layout::part::tests::a_part_with_no_text_keeps_a_page` | none | verified |
| `PROSE-FEAT-550` | `INV` | After any edit, a break set, removed or undone included, the pages MUST be those of the same document opened afresh. | this spec section 3; `PROSE-082` | `ambre_prose::logic::layout::part::tests::a_layout_after_an_edit_is_the_layout_of_a_fresh_document` | none | verified |

### 1.2 The pages on the screen and in the PDF

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-755` | `OBS` | The pages of two formats MUST stand one under the other, each on the middle of the widest, and a press on any of them lands in its text. | this spec section 4 | `ambre_prose::ui::sheet::tests::each_sheet_stands_on_the_middle_of_the_widest`; `::a_press_on_any_sheet_lands_in_its_text`; `ambre_app::shell::prose_section::a_wheel_and_a_press_reach_the_page_of_the_second_part` -- wasm tier | none | verified |
| `PROSE-IO-207` | `IO` | Each page of a PDF MUST have the size of the page the screen shows. | this spec section 3; `PROSE-IO-029` | `ambre_prose::logic::print::tests::a_pdf_gives_each_page_the_sheet_of_its_part` | none | verified |

### 1.3 Drag a margin of one part

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-750` | `POST` | A margin dragged on the ruler MUST change the margin of the part it is dragged on. | this spec section 4; `PROSE-UI-460` | `ambre_prose::ui::sheet::tests::a_margin_drag_moves_the_margin_of_its_part`; `ambre_app::shell::prose_section::a_margin_dragged_on_the_second_part_is_written_there` -- wasm tier | none | verified |
| `PROSE-UI-751` | `FRAME` | That drag MUST NOT change a margin of a part before. | this spec section 4; `PROSE-UI-750` | `ambre_app::shell::prose_section::a_margin_dragged_on_the_second_part_is_written_there` -- wasm tier | none | verified |

### 1.4 Set a break, and take it away

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-770` | `POST` | The break menu of the creation bar, the slash menu, the palette and `Ctrl+Enter` for a page break MUST set the break at the caret, in the place of the selection. | this spec section 4; `PROSE-FEAT-554`; `PROSE-UI-610` | `ambre_prose::ui::section::tests::each_break_command_lands_at_the_caret`; `ambre_app::shell::prose_section::each_way_in_sets_a_break_at_the_caret` -- wasm tier | none | verified |
| `PROSE-FEAT-554` | `POST` | A break set inside a text MUST part it there, and the caret goes to the text after the break. | this spec section 3, a break at the caret; `PROSE-181` | `ambre_prose::logic::breaks::tests::a_break_parts_the_text_at_the_caret` -- at the start, inside, at the end and on an empty line; `::the_text_after_a_break_keeps_its_look`; `::a_break_in_a_cell_goes_after_the_table` | none | verified |
| `PROSE-UI-769` | `POST` | Backspace at the start of a section, and Delete before its break, MUST remove the break, and the text takes the page of the section before. | this spec section 4; `PROSE-FEAT-545` | `ambre_prose::ui::section::tests::a_key_beside_a_break_removes_it`; `ambre_app::shell::prose_section::backspace_at_the_start_of_a_section_removes_its_break` -- wasm tier | none | verified |
| `PROSE-FEAT-556` | `FRAME` | A break set MUST NOT change a letter of the text it parts, its type or its marks. | this spec section 3, a break at the caret; `PROSE-FEAT-554` | `ambre_prose::logic::breaks::tests::the_text_after_a_break_keeps_its_look` | none | verified |

### 1.5 Read the section the user is in

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-763` | `OBS` | In a document of several sections, the panel MUST show the page of the section of the caret, and its head names that section. | this spec section 4; `PROSE-UI-253` | `ambre_prose::ui::section::tests::the_panel_shows_the_section_of_the_caret`; `ambre_app::shell::prose_section::the_page_section_of_the_panel_changes_the_section_of_the_caret` -- wasm tier | none | verified |
| `PROSE-UI-767` | `OBS` | In a document of several sections, the frame of a header or a footer MUST name the section that holds it. | this spec section 4; `PROSE-UI-605` | `ambre_prose::ui::section::tests::the_frame_names_the_section_that_holds_the_band`; `ambre_app::shell::prose_section::the_name_of_a_section_shows_for_who_writes` -- wasm tier | none | verified |
| `PROSE-UI-768` | `OBS` | An editor MUST read the name of a later section over its first page, and at its line in a flow. A viewer reads none. | this spec section 4 | `ambre_prose::ui::section::tests::an_editor_reads_the_name_of_a_later_section`; `ambre_app::shell::prose_section::the_name_of_a_section_shows_for_who_writes` -- wasm tier | none | verified |

### 1.6 Change one section, or the whole document

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-764` | `POST` | A control of the page MUST change the section of the caret, or every section once the user picks the whole document. | this spec section 4; `PROSE-UI-252` | `ambre_prose::ui::section::tests::a_control_of_the_page_changes_the_section_or_the_document`; `ambre_prose::logic::sections::tests::a_change_of_every_page_is_one_command_and_one_undo`; `ambre_app::shell::prose_section::the_page_section_of_the_panel_changes_the_section_of_the_caret` -- wasm tier | none | verified |
| `PROSE-UI-765` | `POST` | A later section MUST repeat the header and the footer of the one before until its user turns that off, and then changes its own alone. | this spec section 4; `PROSE-189` | `ambre_prose::ui::section::tests::a_section_with_its_own_bands_changes_them_alone`; `ambre_app::shell::prose_section::a_section_takes_its_own_header_and_its_own_numbers` -- wasm tier | none | verified |
| `PROSE-FEAT-555` | `POST` | A section that takes bands of its own for the first time MUST start with a copy of those it drew. | this spec section 3, the bands of a section; `PROSE-182` | `ambre_prose::logic::sections::tests::a_part_starts_its_own_bands_with_a_copy` | none | verified |
| `PROSE-UI-766` | `POST` | A later section MUST continue the page numbers, or start them at the number its user types. | this spec section 4; `PROSE-FEAT-548` | `ambre_prose::ui::section::tests::the_page_numbers_of_a_section_start_again_or_continue`; `ambre_app::shell::prose_section::a_section_takes_its_own_header_and_its_own_numbers` -- wasm tier | none | verified |
| `PROSE-UI-772` | `FRAME` | A change of one section MUST NOT change the page, the header or the footer of another. | this spec section 4; `PROSE-UI-764`; `PROSE-UI-765` | `ambre_prose::ui::section::tests::a_control_of_the_page_changes_the_section_or_the_document`; `::a_section_with_its_own_bands_changes_them_alone` | none | verified |

* **Budget.** the partial and the full layout rows of `ambre-spec-budgets.md section 1`. A change
  of a part lays the whole document out, as a change of the page does (`PROSE-082`).
* **Boundary.** none: a break is a block of the document, sealed with it (`ZK-001`).
* **Verification.** 22 `verified`. Host tests hold the pages, the numbers, the screen and the file.
  A browser test starts from each key, each menu and each control of the panel.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| turns the second part on its side | gives the same part a wide margin | the new sheet and the new margin | the same pages on both screens | `ambre_prose::logic::sections::tests::two_settings_of_one_part_both_land` |
| turns off the header of section 1 in section 2 | does the same at once | one own header, with the text of the two copies | the text twice in that header, until one of them deletes it | none -- `PROSE-FEAT-555`, `PROSE-182` |
| gives every page a wide margin | sets a break | the wide margin in every section Alice knew | the new section with the margin it copied | none -- `PROSE-200` |
| removes the break | types after it | the text of Bob, with no break | the text on the pages of the part before | none -- `PROSE-180`, `PROSE-FEAT-550` |

---

## 3. MODEL

A document always has one part. Each section break of the body opens one more. The document
stores the page and the bands of the first part. A break stores what its own part changes.

```rust
/// The pages of one part, as the layout placed them.
pub struct PartLayout {
    pub opened_by: Option<TreeID>,
    pub first: Pos<Page>,
    pub number: Rank<Page>,
    pub sheet: PageBox,
    // the height of each band
    pub bands: Bands,
}

impl PageLayout {
    pub fn parts(&self) -> impl Iterator<Item = &PartLayout>;
    pub fn part_on(&self, page: Pos<Page>) -> &PartLayout;
    pub fn number_of(&self, page: Pos<Page>) -> Rank<Page>;
}
```

**The layout.**

1. Read the parts in the order of the text, each with its sheet, its bands and its numbers.
2. Measure each band at the width of the part that draws it. Its height is taken from the body.
3. Measure each block at the width of its part. A block that did not change keeps its measure,
   unless its width did.
4. Place the blocks. A break ends its page, and the pages after it have the height of its part.
5. Give each part its first page, then its first number.

**The numbers.** A page has two numbers, and they are two types.

| What | Counts from | Read by |
| :--- | :--- | :--- |
| the place of the page in the document | the first sheet, always 1 | the label of the page, the status bar |
| the number of the page | what its part says, zero included | a page number field, a table of contents, a cross reference |

**A break at the caret.** Where the caret stands says where the break goes.

| The caret | The break | The text after it |
| :--- | :--- | :--- |
| at the start of a text, or on an empty line | before that text | that text |
| inside a text | in its place | the rest of the text, with its type and its marks |
| at the end of a text | after it | the next text, or a new line where none follows |
| in a cell or in a nested item | after the table or the list item of the body | the same as at the end |

A new section takes a copy of the page it splits (`PROSE-200`). A later change of the section before
does not reach it.

**The bands of a section.** A new break holds four empty bands. The first time a user turns off
`Same as the section before`, the header and the footer drawn so far are copied there. The page then
looks the same until the user changes one. Turned on and off again, the section finds the bands it had.

**A note** is shaped at the width of the part that calls it first.

**A band that two parts draw** is shaped once per width. The pages of the second width carry a
shape of their own.

**The PDF.** The recorded file holds the size of its first page, and one more size at each page
from which it changes.

**Word and OpenDocument.** A section goes through either file with its page, its header, its footer and
its numbers (`PROSE-IO-215`, `PROSE-IO-216`). `ambre-spec-prose-import-export.md section 3` holds the
form of each. Markdown and HTML have no page, and their export says so (`PROSE-IO-214`).

**Code:** `crates/ambre-prose/src/logic/layout/part.rs` for the parts,
`crates/ambre-prose/src/ui/sheet.rs` and `crates/ambre-prose/src/ui/column.rs` for the pages on
the screen, `crates/ambre-draw/src/list.rs` for the sizes of a file.
`crates/ambre-prose/src/logic/interop/apply/sections.rs` holds the sections of an imported file.

---

## 4. SURFACE

| Trigger | What happens |
|---|---|
| a scroll | the pages go by, each in its format, on one middle line (`PROSE-UI-755`) |
| Fit to window | the widest page fills the canvas (`PROSE-UI-298`) |
| the edge of a margin dragged on the ruler | changes that margin of the part (`PROSE-UI-750`, `PROSE-UI-751`) |
| the break menu of the creation bar, or `/` then its name | sets a page break or a section break at the caret (`PROSE-UI-770`) |
| `Ctrl+Enter` | sets a page break (`PROSE-UI-770`) |
| the caret in a section | the panel names it and shows its page (`PROSE-UI-763`) |
| `Applies to` in the Page section | the controls of the page change this section, or the whole document (`PROSE-UI-764`). The choice returns to this section when the caret leaves it |
| `Same as the section before` | draws the header and the footer of the section before, or gives the section its own (`PROSE-UI-765`, `PROSE-FEAT-555`) |
| `Page numbers` | continue, or start at a number (`PROSE-UI-766`) |
| a header or a footer entered | its frame names the section that holds it, since a change reaches each section that draws it (`PROSE-UI-767`) |
| Backspace at the start of a section, or Delete before it | removes the break (`PROSE-UI-769`) |

**The name of a section.** Editors read `Section 2: A4, landscape` over the first page of each later
section (`PROSE-UI-768`). No file and no print holds it.

A canvas narrower than the narrowest page shows the text as one flow, with no page
(`PROSE-UI-354`). There a line stands where a section starts, for a viewer too.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The pages stand on one middle line | on one left edge, as a stack of paper | the text of a page that stands would jump to the left at each page on its side |
| The canvas reads the flow under the narrowest page | under the widest | one page on its side would take the pages away from a screen that shows every other one whole |
| A new section copies the page | it reads the page of the section before until it changes | the margins of a section would move when a user changes another one, which the panel says it does not |
| Backspace removes the break at once | the first press selects it, as a page break | the break draws nothing on the page, so a user would see no answer to the key |
| One layout with several parts | one layout per part | a table of contents, a reference and a note cross the parts, and an edit moves the pages of all the parts after it |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A break that starts on the same page.** Word has one. It serves columns, which are the
  `The later writing set` Story (`ambre-roadmap.md` POST-V1). An import names it (`PROSE-IO-219`).
* **A break that starts on the next odd page.** A book asks for it. No rule says it, and an import names
  it (`PROSE-IO-219`).
