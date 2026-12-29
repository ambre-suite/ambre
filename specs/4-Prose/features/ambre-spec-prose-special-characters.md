# AMBRE -- FEATURE: SPECIAL CHARACTERS

**Type:** Vertical (feature)

> A sign the keyboard lacks is found by its name, and one press puts it in the text. Nobody copies
> it from elsewhere.

The signs Ambre writes by itself, such as a curved quote, belong to
`features/ambre-spec-prose-typographic-punctuation.md`.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The signs

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-533` | `POST` | A search MUST find each sign whose name holds every word typed, in the language of the interface and whatever the accents, and any sign by its code. | this spec section 3 | `ambre_prose::ui::signs::list::tests::each_sign_sits_once_under_its_own_name`; `::a_name_finds_its_signs_in_the_language_of_the_page`; `::a_code_finds_a_sign_the_list_does_not_hold`; `::every_group_holds_signs` | none | verified |
| `PROSE-FEAT-534` | `POST` | A sign MUST go in as it is, in the place of the selection and in the format of the text around it. | this spec section 3, the write; `PROSE-FEAT-473` | `ambre_prose::ui::input::tests::signs::a_sign_goes_in_as_it_is`; `::a_sign_takes_the_place_of_the_selection_in_its_format`; `::a_sign_is_proposed_while_suggesting` | none | verified |
| `PROSE-FEAT-535` | `FRAME` | A code MUST NOT insert a character that hides in the text or changes how it reads. | this spec section 3, the signs refused | `ambre_prose::ui::signs::list::tests::a_code_finds_a_sign_the_list_does_not_hold`; `ambre_client_core::signs::tests::a_character_no_text_should_hold_is_no_sign` | none | verified |
| `PROSE-FEAT-536` | `POST` | A sign of the list MUST draw the same on every machine, whichever faces arrived. | this spec section 3; `CANVAS-116`; `PROSE-108` | `ambre_prose::ui::signs::list::tests::every_sign_of_the_list_draws_alike_on_every_machine` | none | verified |

### 1.2 The picker

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-708` | `POST` | The entry of the creation bar, the item of the slash menu and the palette MUST each open the picker under the caret. | this spec section 4; `ambre-spec-shell.md` section 2 | `ambre_app::shell::prose_sign::a_press_inserts_and_the_list_stays_open` -- wasm tier; `ambre_app::shell::prose_sign::the_slash_menu_opens_the_picker_and_enter_inserts` -- wasm tier; `ambre_app::shell::prose_sign::a_code_finds_any_sign` -- wasm tier; `ambre_app::shell::prose_sign::a_band_and_a_note_take_a_sign` -- wasm tier; `ambre_prose::ui::input_tests::signs::the_picker_hangs_under_the_caret_of_a_band_and_of_a_note` | none | verified |
| `PROSE-UI-731` | `POST` | A press on a sign and Enter MUST each insert it and leave the picker open, until Escape or a press outside gives the keys back to the page. | this spec section 4 | `ambre_app::shell::prose_sign::a_press_inserts_and_the_list_stays_open` -- wasm tier; `ambre_app::shell::prose_sign::the_picker_opens_again_on_the_signs_just_used` -- wasm tier; `ambre_prose::ui::sign_form_state::tests::each_press_asks_for_its_sign_and_the_list_keeps_its_order` | none | verified |
| `PROSE-UI-732` | `POST` | The arrows MUST move over the signs as the page draws them, and one line MUST name the sign they reach. | this spec section 4 | `ambre_app::shell::prose_sign::the_arrows_move_and_undo_reaches_the_document` -- wasm tier; `ambre_prose::ui::sign_form_state::tests::the_picker_opens_on_the_last_signs_used`; `::the_line_names_the_sign`; `::the_arrows_follow_the_grid_as_drawn` | none | verified |
| `PROSE-UI-735` | `POST` | Letters in the field MUST put what the search finds in the place of the groups, and a name that no sign has MUST say so. | this spec section 4; `PROSE-FEAT-533` | `ambre_app::shell::prose_sign::a_code_finds_any_sign` -- wasm tier; `ambre_prose::ui::sign_form_state::tests::a_query_starts_at_its_first_sign` | none | verified |
| `PROSE-UI-736` | `POST` | Undo in an empty field MUST undo the document, and the picker stays open. | this spec section 4 | `ambre_app::shell::prose_sign::the_arrows_move_and_undo_reaches_the_document` -- wasm tier; `ambre_prose::ui::sign_form_state::tests::undo_reaches_the_document_from_an_empty_field_alone` | none | verified |
| `PROSE-UI-707` | `POST` | A press on a group, on a sign or on Insert MUST leave the focus in the field, so the letters typed next search. | this spec section 4 | `ambre_app::shell::prose_sign::a_press_in_the_picker_leaves_the_keys_to_the_field` -- wasm tier | none | verified |
| `PROSE-UI-733` | `FRAME` | The page of a reader MUST NOT show the entry nor the picker. | this spec section 4; `CHROME-696` | `ambre_app::shell::prose_sign::a_reader_inserts_no_sign` -- wasm tier; `ambre_prose::ui::input::tests::signs::the_picker_opens_at_a_caret_of_a_writer_alone` | none | verified |
| `PROSE-UI-734` | `POST` | On a phone the picker MUST be a sheet, and its field takes the keyboard on a press alone. | this spec section 4 | `ambre_app::shell::prose_sign::the_list_is_a_sheet_on_a_phone` -- wasm tier | none | verified |

* **Budget.** none of its own. A search reads 418 names per key.
* **Boundary.** a sign is text of the document, sealed with it (`ZK-001`). The last signs used are a
  setting of the account, sealed as every setting is (`SETTINGS-085`).
* **Verification.** 12 `verified`. Host tests hold the list, the search, the state of the picker and
  the write. Wasm tests start from the button, the slash menu, the palette and the keys.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| inserts a sign after a word | types a letter at the same place | both, in one order | the same text on both screens | none -- a sign is an insertion of text (`PROSE-FEAT-486`) |

---

## 3. MODEL

The document stores nothing new. The picker writes text.

```rust
/// One character a document takes as a sign.
pub struct Sign(char);

/// The last sixteen signs a user inserted, the latest first.
pub struct LastSigns([Option<Sign>; 16]);

pub enum SignPick { Insert(Sign), Close }
```

**The list.** 418 signs in six groups, one line each with its name in the two languages.

| Group | What it holds |
| :--- | :--- |
| Punctuation | quotes, dashes, dots, then the spaces |
| Money | the currencies |
| Maths | operators, relations, sets, fractions, powers |
| Arrows | simple, double, with a bar, with a hook |
| Letters | the accents of Latin languages, then Greek |
| Marks | units, references, checks, shapes, music |

A sign enters the list when a base face draws it and the emoji face does not (`CANVAS-116`,
`CANVAS-117`). The trade mark is the one exception, since the text faces hold it.

**The search.** A code takes four to six digits, with or without `U+`. Two digits do after `U+`. The
sign a code names comes first. A sign the list does not hold shows its code as its name.

**The signs refused.** Each would hide in the text or change how it reads:

| Refused | Example |
| :--- | :--- |
| a control, a tab, a line separator | `U+0007`, `U+2028` |
| a direction mark, an invisible character | `U+202E`, `U+200B` |
| the mark an object of the text stands on | `U+FFFC` |
| a private character, one Unicode never assigns | `U+E000`, `U+FDD0` |

**The write.** A sign takes the path of typing, without what typing adds:

| What | With a sign |
| :--- | :--- |
| the marks pressed at the caret, the format around it | taken |
| a selection | replaced |
| while suggesting | proposed |
| a cell, a header, a footer, a note | written there |
| a quote, a colon, three dots | not changed into another form |
| a dash and a space at the start of a line, a slash | start no list, open no menu |

**The last signs used.** They are a setting of the account, so each device shows them
(`SETTINGS-085`). The picker reads them as it opens, and its list keeps that order until it closes.

**What the list shows.** The places differ:

| Place | What the list shows |
| :--- | :--- |
| a desk | eight columns, under the caret; the picker keeps its column while the text grows |
| a phone | six columns in a sheet; the field raises the keyboard on a press alone (`PROSE-UI-734`) |
| a space | its name, over half a row |
| no sign used yet | the group Punctuation |

**Code:** `crates/ambre-prose/src/ui/signs/` for the list,
`crates/ambre-prose/src/ui/sign_form_state.rs` for the state,
`crates/ambre-prose/src/chrome/sign_picker.rs` for the view,
`crates/ambre-client-core/src/signs.rs` for a sign and the last ones used.

---

## 4. SURFACE

| Trigger | What happens |
|---|---|
| Special characters in the creation bar or the palette; `/` then `sign` at the start of a block (`PROSE-UI-058`) | opens the picker under the caret (`PROSE-UI-708`) |
| a press on a sign, Enter, the Insert button | inserts it, and the picker stays (`PROSE-UI-731`) |
| letters after a press on a group, a sign or Insert | go to the field (`PROSE-UI-707`) |
| the arrows, the pointer over a sign | move to a sign, and the line under the list names it (`PROSE-UI-732`) |
| letters in the field | the groups leave, and the list holds what the search finds (`PROSE-UI-735`) |
| `Ctrl+Z` with nothing in the field | undoes the document (`PROSE-UI-736`) |
| Escape, a press outside | closes the picker (`PROSE-UI-731`) |

The entry is off with its reason on a selected picture and in a table of contents.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| 418 signs with a name in each language | every character of Unicode | the names weigh more than 1 MB, are in English alone, and most of the signs have no face here |
| The last signs live in the account alone | a copy on the device in the clear, as the ruler keeps | they tell what a user writes |
| The list keeps its order while it is open | the last sign jumps to the front | the sign under the pointer would change between two presses |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A chord.** None opens the picker.
* **The signs of Trame, Toile and Murmure.** The list and its state name nothing of Prose, so they
  can move to a shared crate the day another application asks for them.
