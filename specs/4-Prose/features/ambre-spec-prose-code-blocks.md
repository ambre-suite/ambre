# AMBRE -- FEATURE: CODE BLOCKS

**Type:** Vertical (feature)

> A code block names its language at its top left. A press on the name opens the list of
> languages, and Enter writes the next line of the same block.

The insertion of a code block belongs to `features/ambre-spec-prose-slash-command.md`. The files it
leaves in belong to `features/ambre-spec-prose-import-export.md`.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-678` | `OBS` | Each code block MUST show the name of its language at its top left, and Plain text when it has none. | this spec section 4 | `ambre_app::shell::prose_code::a_press_on_the_name_of_a_code_block_picks_its_language` -- wasm tier | none | verified |
| `PROSE-UI-652` | `OBS` | A reader MUST see the name of a language that is set, no name on a plain block, and no way to change one. | this spec section 4; `CHROME-696` | `ambre_app::shell::prose_code::a_reader_reads_the_language_and_changes_none` -- wasm tier | none | verified |
| `PROSE-UI-653` | `INV` | A language the list lacks MUST be shown, offered and stored as it was written. | this spec section 3 | `ambre_prose::message::code::tests::a_tag_the_list_lacks_is_kept_as_written`; `ambre_app::shell::prose_code::a_reader_reads_the_language_and_changes_none` -- wasm tier | none | verified |
| `PROSE-UI-679` | `OBS` | The text of a code block MUST be laid out in the monospace face, unless its style or a mark names another, and the Font field MUST name the face. | this spec section 3; `PROSE-FEAT-311` | `ambre_prose::logic::layout::pass::tests::a_code_block_is_laid_out_in_the_monospace_face`; `ambre_app::shell::prose_code::the_panel_of_a_code_block_opens_the_same_list` -- wasm tier | none | verified |
| `PROSE-UI-656` | `INV` | The layout MUST keep the same room over a code block with a language and with none. | this spec section 3 | `ambre_prose::logic::layout::pass::tests::a_code_block_keeps_the_room_of_its_name` | none | verified |
| `PROSE-UI-681` | `OBS` | A code block of the page MUST stand on a ground of its own, on screen and in a PDF, on each page that shows a part of it. | this spec section 3 | `ambre_prose::ui::paint_code::tests::a_code_block_stands_on_a_ground_of_its_own`; `ambre_prose::ui::paint_code::tests::a_code_cut_by_a_page_keeps_its_ground_on_both` | none | verified |
| `PROSE-UI-683` | `OBS` | The style lists MUST name a code block Code, and the panel at a caret in one MUST offer no paragraph style and no list. | this spec section 4 | `ambre_prose::ui::panel::tests::the_style_lists_name_a_code_block_code`; `ambre_app::shell::prose_code::the_panel_of_a_code_block_opens_the_same_list` -- wasm tier | none | verified |
| `PROSE-FEAT-515` | `INV` | The spelling check MUST NOT read the words of a code block. | this spec section 3; `PROSE-FEAT-333` | `ambre_prose::logic::spelling::check::tests::the_words_of_a_code_block_are_not_checked` | none | verified |
| `PROSE-UI-677` | `OBS` | The list MUST offer Plain text first, then the languages in the order of the alphabet, and keep those a search finds. | this spec section 4 | `ambre_prose::message::code::tests::the_list_is_in_the_order_of_the_alphabet_and_reads_back`; `ambre_app::shell::prose_code::a_press_on_the_name_of_a_code_block_picks_its_language` -- wasm tier | none | verified |
| `PROSE-UI-757` | `OBS` | The list MUST stay whole in the window, at any width and in any locale. | this spec section 4 | `ambre_app::shell::prose_fit::the_list_of_languages_stays_in_the_window` -- wasm tier, a phone and a desk, each locale | none | verified |
| `PROSE-IO-194` | `IO` | A Markdown file and an HTML file MUST carry the language of a code block. | this spec section 3 | `ambre_convert::engine::prose::md_write::tests::blocks_and_marks_write_as_markdown`; `ambre_convert::engine::prose::html_write::tests::a_written_form_reads_back_as_itself` | none | verified |
| `PROSE-IO-195` | `IO` | The lines of a code block MUST come back as one block with the same lines from a Word, an OpenDocument, a Markdown and an HTML file. | this spec section 3 | `ambre_convert::engine::office_tests::the_lines_of_a_code_block_survive_every_text_format` | none | verified |

### 1.2 Set the language

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-676` | `POST` | A language picked from the name or from the Code section of the panel MUST be stored on that block, as one undo step. | this spec section 4; `CHROME-208` | `ambre_app::shell::prose_code::a_press_on_the_name_of_a_code_block_picks_its_language` -- wasm tier; `ambre_app::shell::prose_code::the_panel_of_a_code_block_opens_the_same_list` -- wasm tier | none | verified |
| `PROSE-FEAT-503` | `FRAME` | Setting the language of a code block MUST NOT change its text or another block. | this spec section 3 | `ambre_prose::logic::text::tests::the_language_of_a_code_block_changes_nothing_else` | none | verified |

### 1.3 Write the code

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-654` | `POST` | Enter in a code block MUST start a new line of the same block. | this spec section 3 | `ambre_app::shell::prose_code::enter_keeps_the_code_in_one_block_until_an_empty_line` -- wasm tier | none | verified |
| `PROSE-UI-655` | `POST` | Enter on the empty last line of a code block MUST move the caret to a paragraph after it. | this spec section 3 | `ambre_app::shell::prose_code::enter_keeps_the_code_in_one_block_until_an_empty_line` -- wasm tier | none | verified |
| `PROSE-FEAT-505` | `POST` | A split on the empty last line of a code block MUST take that line off and give a paragraph, as one undo step. | this spec section 3 | `ambre_prose::logic::text::tests::a_split_on_the_empty_last_line_of_code_gives_a_paragraph` | none | verified |
| `PROSE-FEAT-504` | `FRAME` | Leaving a code block MUST NOT change its language or another block. | this spec section 3 | `ambre_prose::logic::text::tests::a_split_on_the_empty_last_line_of_code_gives_a_paragraph` | none | verified |

* **Budget.** none of its own. A frame reads the names of the pages in view alone, inside the frame
  budget of `ambre-spec-budgets.md section 1`.
* **Boundary.** none: the language is an attribute of the block, sealed with the document
  (`ZK-001`).
* **Verification.** 18 `verified`. The controls and the keys run on the wasm tier, from the press or
  the key to the document. The list, the room and the split run on the host.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| presses Plain text over the code, then picks Rust | watches | the tag `rust` on that block | Rust over the code, on both screens | none -- `PROSE-UI-676` |
| opens a file whose code is marked `zig` | reads it | `zig`, as the file wrote it | zig over the code | none -- `PROSE-UI-653` |
| presses Enter twice at the end of the code | watches | the code, then an empty paragraph | the caret of Alice under the code | none -- `PROSE-UI-655` |

---

## 3. MODEL

**Containers.** This feature owns none. The language is one attribute of the block, the tag
(`ambre-spec-prose-schema.md section 3`):

| The tag holds | The name shows |
| :--- | :--- |
| the empty text | Plain text, for those who write alone (`PROSE-UI-652`) |
| the usual tag of a language, or a short spelling of it: `rust`, `rs`, `cpp`, `js` | the language: Rust, C++, JavaScript |
| any other text | that text (`PROSE-UI-653`) |

```rust
// ambre-prose/src/message/code.rs

/// What a code block is marked as, as its name shows it.
pub enum CodeName {
    Plain,
    Listed(Language),
    Other(Validated<CodeLang>),
}

/// A language the list offers.
pub enum Language {
    Bash, C, Cpp, Css, Go, Html, Java, JavaScript, Json, Python, Rust, Sql, TypeScript,
}

// ambre-prose/src/ui/code_block.rs

/// One name on the page.
pub struct ShownName {
    pub block: BlockId,
    pub name: CodeName,
    /// The top left corner of the room the layout keeps over the code.
    pub at: Point<Px<View>>,
    /// The height of that room.
    pub tall: Px<View>,
}
```

**The face.** The text stands in the monospace face, so the columns of the code line up
(`PROSE-UI-679`).

**The room.** The layout keeps 22 pixels over the first line, and the name stands there. The two
pages of an author and of a reader then break at the same lines (`PROSE-UI-656`). At the top of a
page the name stands in the margin.

**The ground.** A fill a shade under the paper takes in the room of the name and the text
(`PROSE-UI-681`). It goes 12 pixels past the text on each side, and 10 under the last line.
It keeps 6 pixels from what stands beside it. A code cut by the end of a page has its ground on both
pages.

**The check.** The spelling check skips a code block (`PROSE-FEAT-515`).

**Steps, for Enter in a code block:**

1. with the caret on an empty last line, the block is split at its end. The empty line goes, and a
   paragraph follows (`PROSE-FEAT-505`);
2. anywhere else, a line end is written at the caret, and the listing stays one block
   (`PROSE-UI-654`).

| File | The language |
| :--- | :--- |
| Markdown | the tag after the fence (`PROSE-IO-194`) |
| HTML | the class of the code (`PROSE-IO-194`) |
| Word | none, and the report says so (`features/ambre-spec-prose-import-export.md section 3`) |
| PDF | none: the room stays empty |

Every text format carries the lines of the code, its empty lines and its tabs included
(`PROSE-IO-195`).

**Code:** `crates/ambre-prose/src/message/code.rs` holds the languages.
`crates/ambre-prose/src/ui/code_block.rs` holds the names in view and Enter.
`crates/ambre-prose/src/chrome/code_names.rs` holds the name, the section and the list.

---

## 4. SURFACE

| Trigger | What happens |
|---|---|
| a press on the name of a code block | the list opens under it (`PROSE-UI-676`, `PROSE-UI-678`) |
| Language, in the Code section of the panel, with the caret in the code | the same list (`PROSE-UI-676`) |
| a few letters in the list | the languages that hold them, or that they spell (`PROSE-UI-677`) |
| the arrows, Enter, Escape in the list | move, pick, close and change nothing (`PROSE-UI-676`, `PROSE-UI-677`) |
| Enter in the code | a new line, or a paragraph after an empty last line (`PROSE-UI-654`, `PROSE-UI-655`) |

On a phone the list is a sheet at the bottom of the screen.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| Enter writes a line of the same block | a new code block for each line | each line would show its own name and leave in its own fence, and a pick would mark one line |
| The room stands over every code block | a room for a block with a language alone | a pick would push the text down. A reader sees no Plain text, so the pages would break at other lines than those of the author |
| A tag the list lacks is kept | plain text in its place | opening a file and saving it would lose what the file said |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The code takes no colour from its language.** The owner put it in V1 on 2026-12-26, as the
  `The code of a block is coloured by its language` Story (`ambre-roadmap.md`).
* **A code block in a cell shows no name and no ground.** The panel does not name its language
  either.
* **A code in a Word or an OpenDocument file has no ground.** The file carries the text and its
  style.
* **A selection inside a code still offers the list of styles.** It reads Code, and a pick changes
  nothing.
