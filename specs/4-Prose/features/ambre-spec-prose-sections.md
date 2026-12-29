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

* **Budget.** the partial and the full layout rows of `ambre-spec-budgets.md section 1`. A change
  of a part lays the whole document out, as a change of the page does (`PROSE-082`).
* **Boundary.** none: a break is a block of the document, sealed with it (`ZK-001`).
* **Verification.** 10 `verified`. Host tests hold the pages, the numbers, the screen and the file.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| turns the second part on its side | gives the same part a wide margin | the new sheet and the new margin | the same pages on both screens | `ambre_prose::logic::sections::tests::two_settings_of_one_part_both_land` |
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

**A note** is shaped at the width of the part that calls it first.

**A band that two parts draw** is shaped once per width. The pages of the second width carry a
shape of their own.

**The PDF.** The recorded file holds the size of its first page, and one more size at each page
from which it changes.

**Code:** `crates/ambre-prose/src/logic/layout/part.rs` for the parts,
`crates/ambre-prose/src/ui/sheet.rs` and `crates/ambre-prose/src/ui/column.rs` for the pages on
the screen, `crates/ambre-draw/src/list.rs` for the sizes of a file.

---

## 4. SURFACE

| Trigger | What happens |
|---|---|
| a scroll | the pages go by, each in its format, on one middle line (`PROSE-UI-755`) |
| Fit to window | the widest page fills the canvas (`PROSE-UI-298`) |
| the edge of a margin dragged on the ruler | changes that margin of the part (`PROSE-UI-750`, `PROSE-UI-751`) |

A canvas narrower than the narrowest page shows the text as one flow, with no page
(`PROSE-UI-354`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The pages stand on one middle line | on one left edge, as a stack of paper | the text of a page that stands would jump to the left at each page on its side |
| The canvas reads the flow under the narrowest page | under the widest | one page on its side would take the pages away from a screen that shows every other one whole |
| One layout with several parts | one layout per part | a table of contents, a reference and a note cross the parts, and an edit moves the pages of all the parts after it |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A break that starts on the same page.** Word has one. It serves columns, which are the
  `The later writing set` Story (`ambre-roadmap.md` POST-V1).
* **A break that starts on the next odd page.** A book asks for it. No rule says it.
