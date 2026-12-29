# AMBRE -- FEATURE: LETTER CASE

**Type:** Vertical (feature)

> A text typed in the wrong case is not typed again. One command writes the letters selected in
> another case, by the rules of the language.

A style that draws capitals over a text as typed belongs to
`features/ambre-spec-prose-inline-styles.md`. This command changes the characters themselves.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The letters written

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-527` | `POST` | A case MUST write every letter of the selection in capitals, in lower case, or in lower case with a capital per word or per sentence, as one undo step. | this spec section 3 | `ambre_prose::logic::document::letter_case::tests::a_text_takes_each_of_the_four_cases`; `ambre_prose::logic::letter_cases::tests::the_letters_selected_change_and_stay_selected` | none | verified |
| `PROSE-FEAT-528` | `POST` | The letters MUST follow the language of the document, or the language of the reader when the document names none. | this spec section 3, the languages | `ambre_prose::logic::document::letter_case::tests::a_language_with_its_own_letters_keeps_its_rule`; `ambre_prose::logic::letter_cases::tests::the_language_of_the_text_decides` | none | verified |
| `PROSE-FEAT-529` | `POST` | The next case MUST be capitals, lower case, then one capital per word, or per sentence over the end of a sentence, and never a case that changes nothing. | this spec section 3, the next case | `ambre_prose::logic::document::letter_case::tests::the_next_case_goes_round` | none | verified |
| `PROSE-FEAT-530` | `FRAME` | A case MUST NOT move the selection, a mark, a link, a comment or a suggestion off the letters it was on. | this spec section 3, the writes | `ambre_prose::logic::letter_cases::tests::the_letters_selected_change_and_stay_selected`; `::every_mark_stays_on_its_letters`; `::a_mark_on_one_letter_stays_on_it`; `::a_suggestion_stays_one_when_its_letters_change` | none | verified |
| `PROSE-FEAT-531` | `POST` | With nothing selected, a case MUST change the word around the caret and leave the caret where it was. | this spec section 3 | `ambre_prose::logic::letter_cases::tests::a_caret_changes_its_word` | none | verified |
| `PROSE-FEAT-532` | `POST` | While suggesting, a case MUST propose the words that change as one replacement for each run of one format. | this spec section 3, while suggesting; `PROSE-FEAT-492` | `ambre_prose::logic::letter_cases::tests::a_case_is_proposed_while_suggesting` | none | verified |

### 1.2 The ways in

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-727` | `POST` | The case button after the marks of the panel, the menu of the selection and the palette MUST each offer the four cases, and a choice writes that case. | this spec section 4; `ambre-spec-shell.md` section 2 | `ambre_app::shell::prose_case::the_case_button_writes_each_of_the_four_cases` -- wasm tier; `ambre_app::shell::prose_case::the_menu_of_the_selection_and_the_palette_write_a_case` -- wasm tier; `ambre_prose::ui::panel::tests::the_page_menu_opens_on_the_clipboard_then_reaches_the_panel` | none | verified |
| `PROSE-UI-728` | `POST` | `Shift+F3` MUST write the next case, once per press. | this spec section 4; `PROSE-FEAT-529`; `CHROME-730` | `ambre_app::shell::prose_case::shift_f3_goes_from_one_case_to_the_next` -- wasm tier | none | verified |
| `PROSE-UI-729` | `FRAME` | The page of a reader MUST NOT show the case button, and `Shift+F3` there changes no letter. | this spec section 4; `CHROME-696` | `ambre_app::shell::prose_case::a_reader_changes_no_case` -- wasm tier | none | verified |

* **Budget.** the "Prose change of case" row of `ambre-spec-budgets.md section 1`. The command runs
  once per press on the Logic thread. A long selection of many words takes longer than that row.
* **Boundary.** none: the letters are text of the document, sealed with it (`ZK-001`).
* **Verification.** 9 `verified`. Host tests hold the letters, the marks and the places. Wasm tests
  start from the button, the menu, the palette and the keys.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| puts a word in capitals | types a letter inside it at the same moment | the capitals, and the letter of Bob beside them | the same text on both screens | none -- the writes are insertions and deletions of text (`PROSE-FEAT-486`) |

---

## 3. MODEL

The document stores nothing new. The command writes text.

```rust
/// The four cases, in the order of the menu.
pub enum LetterCase { Sentence, Lower, Upper, Words }

/// What a command asks for: one case, or the one after the case of the text.
pub enum CaseStep { To(LetterCase), Next }

ProseCommand::SetSelectionCase { anchor, focus, step: CaseStep }
```

**The cases.** Each paragraph is read whole, then the letters selected are written.

| Read | Rule |
| :--- | :--- |
| a word | a word of the Unicode segmentation: `don't` and `3.5` are one word each |
| the start of a sentence | the start of the paragraph, or after a `.`, a `!`, a `?` or an ellipsis that a space follows |
| a selection that starts inside a word | the rest of that word takes no second capital |

**The languages.** Unicode gives the case of a letter, and these add a rule:

| Language | Rule |
| :--- | :--- |
| Turkish, Azerbaijani | `i` gives a dotted capital, and `I` gives a dotless small letter |
| Dutch | `ij` opens a word as one letter: `IJsland` |
| Greek | capitals carry no tonos, but for the first letter of a word |
| every language | a sharp s gives `SS`, and a sigma that ends a word gives its final form |

**The next case.** A case that would change nothing is passed over.

| The letters selected are | The next case is |
| :--- | :--- |
| all in capitals | lower case |
| all in lower case, with the end of a sentence among them | a capital per sentence |
| all in lower case, with none | a capital per word |
| anything else | capitals |

**The writes.** A letter that keeps its case is not written.

| What | How it is written |
| :--- | :--- |
| the letters that change | by runs, and no run crosses from one format to another |
| a footnote call, a cross reference, a field, a text proposed for deletion | never |
| what the view hears | a change of length alone: as many letters for as many move no caret and no selection |
| while suggesting | one replacement per run of one format, from the first word that changes to the last |
| a second press while suggesting | it replaces the text proposed, and proposes nothing more |
| a header, a footer or a note, while suggesting | refused, as a deletion is |

**Code:** `crates/ambre-prose/src/logic/document/letter_case.rs` for the letters,
`crates/ambre-prose/src/logic/letter_cases.rs` for the command,
`crates/ambre-prose/src/chrome/case_menu.rs` for the button.

---

## 4. SURFACE

| Trigger | What happens |
|---|---|
| the case button after the marks, in the text section of the panel | opens the four cases (`PROSE-UI-727`) |
| an entry of that menu, of the menu of the selection or of the palette | writes that case (`PROSE-UI-727`) |
| `Shift+F3` | writes the next case (`PROSE-UI-728`) |

`Shift+F3` is the chord of Word. The page keeps it from the browser, whose search reads no canvas.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The command writes the characters | a mark that draws another case | a copy, a search and an export would each meet the text as it was typed |
| The rules of four languages are in the crate | `icu_casemap` | it adds a table of data to the first download for rules that fit in thirty lines |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A title by the rules of a language.** English leaves `of` and `the` in lower case in a title.
  Every word takes a capital here.
* **An accent mark written apart from its letter in Greek.** The tonos goes; a dialytika stays.
* **Lithuanian.** It keeps the dot of an `i` under an accent. Unicode alone decides here.
