# AMBRE -- FEATURE: TYPOGRAPHIC PUNCTUATION

**Type:** Vertical (feature)

> A keyboard types straight quotes and plain spaces. Prose puts the quotes, the apostrophe and the
> spaces of the language of the document in their place, as the person types.

The history belongs to `features/ambre-spec-prose-undo.md`, and the search to
`features/ambre-spec-prose-find-replace.md`.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-470` | `CONC` | A form and a concurrent insertion beside it MUST converge on one text that holds the inserted characters as typed. | this spec section 3, the two threads | `ambre_prose::logic::convergence_tests::a_form_and_a_concurrent_edit_converge` -- text before, at and after the mark | none | verified |
| `PROSE-FEAT-471` | `OBS` | A text MUST count the same words with its typographic forms as with the characters typed. | this spec section 3, the other readers; `PROSE-FEAT-119` | `ambre_prose::logic::document::count::tests::a_typographic_form_counts_the_words_of_what_was_typed` | none | verified |
| `PROSE-FEAT-472` | `IO` | An import and an export MUST keep each quote, apostrophe and space as the text holds it. | this spec section 3, the other readers | `ambre_prose::logic::interop::apply::tests::a_file_keeps_the_characters_on_both_sides` -- both kinds of characters, in a French document | none | verified |

### 1.2 Type a mark

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-474` | `POST` | In a French document, a double quote typed MUST become an opening or a closing guillemet with one no-break space inside. | this spec section 3, the French forms | `ambre_prose::logic::typography::tests::french_marks_take_their_no_break_space` -- the lines that hold a quote, with and without a plain space typed inside; `ambre_prose::ui::input_tests::typeset::a_list_marker_and_a_form_keep_to_themselves` -- beside a typed list marker | none | verified |
| `PROSE-FEAT-475` | `POST` | In a French document, a narrow no-break space MUST stand before a typed `;`, `!` or `?`, and a no-break space before a typed `:`, in place of any plain space typed there. | this spec section 3, the French forms | `ambre_prose::logic::typography::tests::french_marks_take_their_no_break_space` -- the lines that hold a mark; `ambre_prose::ui::input_tests::typeset::enter_gives_a_colon_its_space`; `::a_colon_given_back_stays_bare_at_enter` | none | verified |
| `PROSE-FEAT-476` | `POST` | In an English document, a typed double or single quote MUST become the opening or the closing curly quote. | this spec section 3, the side of a quote | `ambre_prose::logic::typography::tests::english_quotes_open_and_close`; `ambre_belt::prose::tests::typed_quotes_turn_curly_and_one_undo_gives_the_key_back` -- browser tier | none | verified |
| `PROSE-FEAT-477` | `POST` | In both languages, an apostrophe typed after a letter MUST become the curly one. | this spec section 3, the side of a quote | `ambre_prose::logic::typography::tests::an_apostrophe_is_curly_in_both_languages` | none | verified |
| `PROSE-FEAT-479` | `POST` | One undo right after a form MUST give the typed characters back, with the caret after them. | this spec section 3, the two threads; `PROSE-UI-045` | `ambre_prose::ui::input_tests::typeset::one_undo_gives_the_typed_character_back` -- the next keys leave them as they are; `ambre_prose::logic::typeset::tests::a_form_is_one_step_and_keeps_the_marks`; `ambre_prose::logic::typography::tests::a_character_given_back_is_never_changed_again` | none | verified |
| `PROSE-FEAT-481` | `POST` | A form typed in suggestion mode MUST be suggested text, which a rejection takes back whole. | this spec section 3, the two threads; `PROSE-FEAT-265` | `ambre_prose::logic::typeset::tests::a_form_typed_while_suggesting_is_suggested` | none | verified |
| `PROSE-UI-546` | `POST` | The view MUST draw the form in the frame that draws the key, at any typing speed. | this spec section 3, the two threads; `PROSE-UI-182` | `ambre_prose::ui::input_tests::typeset::a_form_is_drawn_with_its_key_at_any_pace` -- the text drawn before the answer is the text after it; `::a_form_and_an_edit_the_view_had_not_seen_agree`; `::a_table_cell_takes_the_forms` | none | verified |
| `PROSE-FEAT-473` | `POST` | While its user turned the forms off, a view MUST keep each character that user types. | this spec section 3, the choice of the user; `SETTINGS-081` | `ambre_prose::logic::typeset::tests::a_reader_who_turned_the_forms_off_gets_none` -- the layout names no typography, and turning them on brings it back; `ambre_prose::ui::input_tests::typeset::a_language_with_no_rule_keeps_what_was_typed` -- the view under such a layout | none | verified |
| `PROSE-UI-547` | `POST` | Text an input method composes MUST take its forms once the composition commits it, and never before. | `PROSE-UI-142`; `PROSE-UI-029` | `ambre_prose::ui::input_tests::typeset::a_composition_takes_its_forms_once_committed` | none | verified |
| `PROSE-FEAT-478` | `FRAME` | Typing in a document of another language, or of none, MUST NOT change what was typed. | this spec section 3, the language; `LOCALE-013` | `ambre_prose::ui::input_tests::typeset::a_language_with_no_rule_keeps_what_was_typed`; `ambre_prose::logic::typeset::tests::the_layout_carries_the_forms_of_the_language`; `ambre_prose::logic::typography::tests::a_language_with_no_rule_has_no_form` | none | verified |
| `PROSE-FEAT-480` | `FRAME` | A form MUST NOT replace a character of code, of an address, of a time, of a measure in feet or inches, of a paste or of a drop. | this spec section 3, what stays as typed | `ambre_prose::logic::typography::tests::an_address_a_time_and_a_measure_keep_their_characters`; `ambre_prose::ui::input_tests::typeset::code_and_a_paste_keep_their_characters`; `::a_paste_never_takes_a_form` -- one line, several, a page of the web, over a selection, then a space or Enter; `ambre_prose::logic::typeset::tests::code_and_a_changed_text_keep_their_characters` | none | verified |

* **Budget.** none of its own: a form costs one more command on the keystroke that types it. The
  view reads the paragraph only on a key that may take a form.
* **Boundary.** none: a form is text of the body, and the body reaches the relay sealed (`ZK-001`).
* **Verification.** 14 `verified`: host tests in `crates/ambre-prose`, and one test of the browser
  tier.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| types `!` after `oui` in a French document | types at the start of the paragraph | the narrow space, the mark and Bob's text | the same line on both screens | `ambre_prose::ui::input_tests::typeset::a_form_and_an_edit_the_view_had_not_seen_agree` |
| types an apostrophe in `l'or` | types `Bob'` beside it before he hears of it | her apostrophe curly, his as he typed it | the same line on both screens | `ambre_prose::logic::convergence_tests::a_form_and_a_concurrent_edit_converge` |

---

## 3. MODEL

**The language.** The primary subtag of the document's own language chooses the forms. The language
of the reader is never read, or two authors would type two typographies into one text. The launcher
names a language in each new document (`LOCALE-019`).

**The choice of the user.** The forms are on until a user turns them off, in the settings dialog
(`SETTINGS-082`). The choice belongs to the account and changes no text already typed. It is no part
of the document, so two authors can differ.

**The French forms.** A colon waits for what follows, because `http:` and `12:` may go on.
Only a colon the user just typed waits. One from a paste, a file or a peer stays as it is.

| Typed | Form | With no space typed |
| :--- | :--- | :--- |
| `"`, or a guillemet | the guillemet, U+00A0 inside; a plain space typed inside is dropped | the space is added |
| `;` `!` `?` | U+202F, then the mark | the space is added, except after a mark, an opening bracket or a space, and at the start of a paragraph |
| `:` | U+00A0, then the mark | the space is added once a space or Enter follows |
| `'` | U+2019 | -- |

The sources agree on the colon and the guillemets, and differ on the three other marks. Each was
read on 2026-12-24 through the extracts of a search, never as a whole page. The printed code of the
Imprimerie nationale was not read.

| Source | `;` `!` `?` | `:` | Inside guillemets |
| :--- | :--- | :--- | :--- |
| the charter of the Journal officiel, quoted by <https://ecrirepourleweb.com/signes-de-ponctuation-et-espaces-qui-les-entourent-sur-web/> | thin no-break | no-break | no-break |
| the French Wikipedia, <https://fr.wikipedia.org/wiki/Espace_(typographie)> | thin no-break, U+202F | the space of the guillemet | no-break |
| the Quebec language office, <https://vitrinelinguistique.oqlf.gouv.qc.ca/22039/la-typographie/espacement/espacement-avant-et-apres-les-signes-de-ponctuation-et-les-symboles> | none, or thin where the software has one | no-break | no-break |

**The side of a quote.** The paragraph before the caret chooses, and the first line that fits wins:

| Mark | Stands | Side |
| :--- | :--- | :--- |
| `"` | at the start, after an opening bracket, a slash or an opening single quote | opens |
| `"` | after a space or a dash, or after a French apostrophe, with no quote open | opens |
| `"` | after a space in English | opens, so a quote may nest |
| `"` | anywhere, with a straight quote open | straight, as the quote it closes |
| `"` | after a digit, with no quote open | straight: inches |
| `"` | anywhere else | closes |
| `'` | in an address, or after a digit with no single quote open | straight: feet and minutes |
| `'` | in English, at the start, after a space, a bracket, a slash, a dash or an opening double quote | opens |
| `'` | anywhere else | the apostrophe, which closes an English quote |

**What stays as typed:**

| Text | Told by |
| :--- | :--- |
| code | a code block, a paragraph in the code style, or the code mark on the character before |
| an address | the word holds `://` or `@`, or starts with `www.` |
| a time, such as `12:30` | no space around its colon |
| a paste, a drop, an import, the text of a peer | it is not typing |
| a caption, an alternative text, a comment | a field of a panel, outside the page |

**The two threads.** The view reads the text it shows, so it draws the form with the key
(`PROSE-UI-546`). It sends the typed characters as ordinary text, then one command that replaces
them: the history holds two steps (`PROSE-FEAT-479`). The Logic thread replaces the characters it
still holds there, outside code. Otherwise it writes nothing, and the view takes its drawing back.

**The other cases:**

| Case | What happens |
| :--- | :--- |
| a run held behind a split, or a fast typist | the run is cut after each mark, and reads as the same keys typed slowly |
| a quote typed over a selection | it replaces the selection, as any character (`PROSE-UI-030`) |
| a heading, a list, a header, a footer, a footnote, a table cell | the same path as the page |
| suggestion mode | the form is a suggested insertion, and a space that stood there a suggested deletion |
| a search | it finds the forms (`PROSE-FEAT-469`) |
| the spell check | it reads the curly apostrophe as the straight one (`PROSE-FEAT-333`) |
| a copy, a Markdown export, an Office export | the characters the document holds |

**Code:** `crates/ambre-prose/src/logic/typography.rs` holds the forms.
`crates/ambre-prose/src/ui/input/typeset.rs` cuts the typing, and
`crates/ambre-prose/src/logic/typeset.rs` replaces the characters.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| `"` or `'` typed | the quote or the apostrophe of the language of the document (`PROSE-FEAT-474`, `PROSE-FEAT-476`) |
| `;`, `!`, `?` or `:` typed in a French document | the mark after its no-break space (`PROSE-FEAT-475`) |
| Ctrl+Z right after | the characters as typed (`PROSE-FEAT-479`) |
| `As typed` picked in the settings dialog | each mark typed next stays as typed, on every device of the account (`PROSE-FEAT-473`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The form is a second step after the typed characters | inserting the form in their place at once | the undo would take the mark away whole, and a person who wants a straight quote could never type one |
| The view chooses the form | the Logic thread chooses it | the straight character would show until the answer, then change under the eyes of the writer |
| The language of the document alone | the language of the browser when the document names none | two authors would type two typographies into one text |
| A colon waits for a space or Enter | a space before each colon at once | an address and a time would change while they are typed, then change back |
| A narrow space before `;`, `!` and `?` in every French document | none in `fr-CA` | the Quebec office accepts the thin space where the software has one, and one French rule holds between two authors |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A leading apostrophe opens.** `'90s` and `'tis` take an opening quote in English.
* **A nested French quote after a space closes** the outer one.
* **Backspace right after an added space** deletes the mark alone, and the space stays.
* **A mark typed as a new document opens** can stay as typed. The view learns the language from the
  layout that follows the first one, a few tenths of a second later.
