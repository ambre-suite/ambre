# AMBRE -- FEATURE: THE FORMATTING MARKS

**Type:** Vertical (feature)

> A mark drawn over each character the text holds and shows nothing of. Six get one: a paragraph
> end, a tab, a space, a no-break space, a line break and a page break. A file from Word can hold
> empty paragraphs where its author meant a page break, and the marks tell the two apart.

The layout the marks are drawn over belongs to `features/ambre-spec-prose-pagination.md`. The status
bar that homes the toggle belongs to `ambre-spec-shell.md`, and the setting that keeps it to
`ambre-spec-user-settings.md`.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-430` | `OBS` | While its user shows the formatting marks, the page MUST draw a pilcrow after the last character of each paragraph, and at the start of an empty one. | this spec section 3, the marks | `ambre_prose::ui::paint_marks::tests::each_hidden_character_takes_its_mark_where_the_layout_put_it`; `ambre_prose::ui::paint_marks::tests::an_empty_paragraph_and_a_page_break_read_apart` -- the empty paragraph | none | verified |
| `PROSE-UI-431` | `OBS` | While its user shows the formatting marks, the page MUST draw a centred dot in each space and a small ring in each no-break space. | this spec section 3, the marks | `ambre_prose::ui::paint_marks::tests::each_hidden_character_takes_its_mark_where_the_layout_put_it` -- each fills the box of its character | none | verified |
| `PROSE-UI-432` | `OBS` | While its user shows the formatting marks, the page MUST draw an arrow across each tab, as long as the advance of the tab. | this spec section 3, the marks | `ambre_prose::ui::paint_marks::tests::each_hidden_character_takes_its_mark_where_the_layout_put_it` -- the arrow spans the advance of the tab | none | verified |
| `PROSE-UI-433` | `OBS` | While its user shows the formatting marks, the page MUST draw a return arrow at each line break, after the last character of its line. | this spec section 3, the marks | `ambre_prose::ui::paint_marks::tests::each_hidden_character_takes_its_mark_where_the_layout_put_it` -- the sign ends the first line | none | verified |
| `PROSE-UI-434` | `OBS` | While its user shows the formatting marks, the page MUST draw each page break as a dotted line across the column, labelled in the interface language. | this spec section 3, the marks; `SETTINGS-047` | `ambre_prose::ui::paint_marks::tests::an_empty_paragraph_and_a_page_break_read_apart`; `ambre_prose::ui::paint_marks::tests::the_label_of_a_page_break_reads_the_interface_language` | none | verified |
| `PROSE-UI-435` | `OBS` | A mark MUST move no line, no glyph and no page: the page lays out the same text whether the marks show or not. | this spec section 3, the paint | `ambre_prose::ui::paint_marks::tests::the_marks_move_no_glyph_and_take_the_muted_ink` -- every glyph run lands where it lands with the marks hidden, and no layout is asked | none | verified |
| `PROSE-UI-436` | `OBS` | A mark MUST take the muted ink of the light theme, in either theme. | this spec section 3, the paint; `PROSE-UI-255` | `ambre_prose::ui::paint_marks::tests::the_marks_move_no_glyph_and_take_the_muted_ink` -- the muted ink of the palette; structural -- the host fills that ink from the light theme whatever the theme | none | verified |
| `PROSE-UI-437` | `INV` | A print and every export MUST carry no mark: no PDF, no Word, OpenDocument, HTML or Markdown file. | this spec section 3, the paint; `PROSE-IO-039` | `ambre_prose::ui::paint_marks::tests::a_print_draws_no_mark` -- the printed page is the same with the marks shown; structural -- an export walks the document, and no command carries the choice | none | verified |
| `PROSE-UI-438` | `INV` | A screen reader MUST hear no mark. | this spec section 3, the paint; `CHROME-023` | `ambre_prose::ui::paint_marks::tests::a_screen_reader_hears_no_mark` | none | verified |
| `PROSE-UI-439` | `INV` | A mark of a character MUST draw in four primitives at most, and a frame MUST draw the marks of the blocks it builds alone. | this spec section 3, the budget; `ambre-spec-budgets.md section 2` | `ambre_prose::ui::paint_marks::tests::a_mark_draws_in_four_primitives_at_most`; `ambre_prose::ui::paint_marks::tests::a_frame_draws_the_marks_of_the_pages_it_builds_alone` -- 400 paragraphs, the marks of the pages built alone, no run built again | none | verified |
| `PROSE-UI-440` | `OBS` | The status bar of a Prose page MUST offer a Formatting marks toggle after the Page breaks toggle, and the palette MUST list it under `Ctrl+Shift+8` with the status bar as its home. | this spec section 4; `CHROME-149`; `CHROME-275`; `CHROME-008` | `ambre_prose::ui::commands::tests::the_formatting_marks_home_in_the_status_bar_under_ctrl_shift_8`; `ambre_app::host::prose::view::tests::the_zoom_chip_closes_the_band_and_zooms_the_page` -- wasm tier, the toggle after Page breaks; `ambre_app::shell::prose_off::the_chord_of_the_formatting_marks_shows_and_hides_them` -- wasm tier | none | verified |
| `PROSE-UI-441` | `OBS` | On a phone, the page MUST draw the marks its user shows, and the palette MUST be the only way to the toggle. | this spec section 4; `CHROME-497`; `CHROME-169` | `ambre_prose::ui::paint_marks::tests::a_phone_flow_draws_the_marks_its_user_shows`; structural -- a phone shows no status bar (`CHROME-497`), and the palette lists every command of the table | none | verified |

### 1.2 Toggle the formatting marks

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-442` | `FRAME` | The toggle MUST write nothing into the document, from the status bar, the palette or its chord. | this spec section 3, the toggle; `CHROME-149` | `ambre_prose::ui::paint_marks::tests::the_marks_command_flips_the_view_and_writes_nothing`; `ambre_app::host::prose::view::tests::the_zoom_chip_closes_the_band_and_zooms_the_page` -- wasm tier, the toggle of the band flips the view state alone | none | verified |
| `PROSE-UI-443` | `POST` | The marks MUST stay hidden until their user shows them, and the choice MUST follow the account on every device. | this spec section 3, the toggle; `SETTINGS-070`; `SETTINGS-012` | `ambre_app::shell::prose_status::tests::the_formatting_marks_follow_the_account` -- wasm tier, the account moves the marks, a press reaches the account, and no value of the account is written back | none | verified |
| `PROSE-UI-444` | `FRAME` | Until the settings of the account answer, a page MUST show the marks its device showed last. | this spec section 3, the toggle; `SETTINGS-010` | `ambre_app::shell::prose_status::tests::a_page_boots_with_the_marks_the_device_kept` -- wasm tier | none | verified |

* **Budget.** the Prose display list row of `ambre-spec-budgets.md section 2`. A mark is a few
  primitives beside a glyph run, and its geometry is built once per shaped run (`PROSE-UI-439`).
* **Boundary.** none: the marks are drawn on the UI thread from the layout it holds. The choice
  travels as a setting of the account, sealed as any (`SETTINGS-070`, `ZK-054`).
* **Verification.** 15 `verified`. The host tests paint the screen and a print onto a recording
  surface. The wasm tier holds the toggle, its account and the word of the device.

---

## 2. WHAT EACH USER SEES

The marks are local; the text they show is the document's.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| shows the formatting marks | types in the same paragraph | Bob's text alone | the marks over Bob's text for Alice, no mark for Bob | none -- `PROSE-UI-442` |
| shows the marks on her laptop | works with no mark | nothing: the choice is Alice's setting | the marks for Alice on her laptop and her phone, none for Bob | none -- `PROSE-UI-443` |
| exports the document as PDF, marks shown | watches | nothing | a file with no mark | none -- `PROSE-UI-437` |

---

## 3. MODEL

**Containers.** This feature owns none and writes none. The choice is the entry `marks` of the
section `prose` of the settings document (`ambre-spec-user-settings.md section 3`).

**The marks.** Each mark answers one character of a shaped run, or one block. The mark sits where
the layout put the character, and takes the height of its line.

| Character | Mark | Where |
|---|---|---|
| the end of a paragraph | a pilcrow, as U+00B6 | after the last character, at the start of an empty paragraph (`PROSE-UI-430`) |
| a space, U+0020 | a centred dot, as U+00B7 | in the middle of the space (`PROSE-UI-431`) |
| a no-break space, U+00A0 | a small ring, as U+00B0 | high in the space (`PROSE-UI-431`) |
| a tab, U+0009 | an arrow, as U+2192 | across the advance the tab took (`PROSE-UI-432`) |
| a line break, U+000A | a return arrow, as U+21B5 | after the last character of its line (`PROSE-UI-433`) |
| a page break or a section break | a dotted line and the words Page break or Section break | across the column, where the break stands (`PROSE-UI-434`) |

A paragraph in a table cell, a header, a footer and a footnote takes its marks too. A list marker
takes none: it is drawn beside the text and holds no character of it.

**The paint.** The screen draws the marks after the glyphs and before the carets:

1. The frame resolves its pages, as every frame does.
2. The walk draws the glyphs of each block.
3. For each block the frame built, the screen reads the marks of its run from the run cache. They
   are built on the first paint of the run, and drawn clipped to the fragment.
4. For each page break the frame built, the screen draws the dotted line and its label.
5. The carets follow, so a caret is never hidden under a mark.

The paint reads the layout and writes nothing, so a mark moves no line (`PROSE-UI-435`). The paper
is the same in either theme (`PROSE-UI-255`). A mark takes the muted ink of the light theme,
which reads on the paper in both (`PROSE-UI-436`).

A print and an export never reach the screen's paint. A print draws from a view of its own, built
on the Logic thread, and an export walks the document (`PROSE-UI-437`, `PROSE-IO-039`). A screen
reader hears the block at the caret, read from its text, and a mark is no text (`PROSE-UI-438`).

**The toggle.** The choice is view state, kept as a setting of the account (`SETTINGS-070`). The
status bar, the palette and the chord each flip one value of the view. None sends a command to
the Logic thread (`PROSE-UI-442`).

The device keeps its own word too, read at boot before the account answers, as the ruler does
(`PROSE-UI-444`). Once the account answers, its choice wins, and a value of the account is never
written back (`PROSE-UI-443`).

**The budget.** A mark of a character costs four primitives at most (`PROSE-UI-439`). The marks
of a run are built once and kept with its drawing state. A frame that repaints reads them again
and never walks the clusters twice. A frame draws the marks of the blocks it builds and no
more: the pages the canvas shows, and one on each side (`PROSE-UI-007`).

```rust
/// Whether one user sees the formatting marks of Prose (`SETTINGS-070`).
pub enum FormattingMarks { Hidden, Shown }
/// What one mark answers: a character of the run, or its end.
pub(crate) enum MarkKind { ParagraphEnd, Space, NoBreakSpace, Tab, LineBreak }
/// One mark, in the coordinates of its run.
pub(crate) struct FormattingMark { pub kind: MarkKind, pub rect: BoundingBox }
```

**Code.**

* `crates/ambre-prose/src/ui/paint_marks.rs` -- the marks of a run, and their paint;
* `crates/ambre-prose/src/ui/paint.rs` -- where the screen draws them;
* `crates/ambre-prose/src/ui/cache.rs` -- the marks kept with the drawing state of a run;
* `crates/ambre-app/src/shell/prose_status.rs` -- the toggle of the status bar, and its account.

---

## 4. SURFACE

| Trigger | What happens |
|---|---|
| the Formatting marks toggle of the status bar | the marks show or hide for this user, on each of their devices, and nothing is written into the document (`PROSE-UI-440`, `PROSE-UI-442`) |
| `Ctrl+Shift+8`, or the row of the palette | the same toggle, from anywhere on the page (`PROSE-UI-440`) |
| a phone | no status bar shows, so the palette in the Ambre menu reaches the toggle (`PROSE-UI-441`, `CHROME-169`) |

| Event | What happens |
|---|---|
| an edit, here or by a peer | the marks follow the text at the next frame (`PROSE-UI-430`) |

**The look.** The toggle takes the pilcrow glyph and the label Formatting marks, after Page breaks,
as `research/mockups/shared-chrome.html` draws it. The toggle is homed in the status bar alone: no
context panel, context menu or context bar offers it (`CHROME-149`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A mark is drawn as strokes | a glyph of a font, the pilcrow shaped as text | a face that lacks the glyph draws a box in its place, and the return arrow is missing from most text faces. A glyph also needs a shaped run per mark, which costs a font fallback on the UI thread |
| A mark sits over the laid-out text | a mark laid out as a character, as Word does for a space | it moves the lines: a paragraph that wraps one way with the marks hidden wraps another way with them shown. A reader who checks a break would see a page that is not the document |
| The toggle is a setting of the account | a property of the document | the marks are how one reader sees the text, and a peer who shows them would show them to everyone (`CHROME-149`) |
| The toggle sits in the status bar | the context panel, or the context menu | both write to the document, and a command has one home (`ambre-spec-shell.md section 2`) |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A section break waits for sections.** Prose holds no section, so no mark draws one.
* **A soft hyphen, a zero-width space and an object anchor draw no mark.** No reader asked.
* **A right-to-left line is not ruled.** The pilcrow sits after the last character in the order of
  the text, which is the left end of a right-to-left line. No test holds it.
