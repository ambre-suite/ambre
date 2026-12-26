# AMBRE -- FEATURE: SPELL CHECKING

**Type:** Vertical (feature)

> Misspelled words underlined as the document is written, with suggestions, checked on the reader's
> own machine. No word of the document is sent anywhere to be checked.

Almost nothing here is shared state. The errors are derived locally and written back nowhere
(`PROSE-FEAT-106`). A word a reader ignores belongs to that reader, not to the document
(`PROSE-FEAT-108`). One gesture does reach a peer: accepting a suggestion replaces a word
(`PROSE-FEAT-109`). It is an ordinary text edit, whose convergence
`features/ambre-spec-prose-text-editing.md` owns. There is no two-peer table below.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-019` | `INV` | The spell check MUST run on the reader's own machine. | this spec section 2; `PROSE-025` | `ambre_logic::dispatch::tests::a_prose_spell_check_runs_on_the_converter_thread_and_sync_sees_no_word` -- the check runs in the spelling module on the converter thread of the client; type-level -- a check is a `Conversion`, which only the converter thread and the Logic thread carry | none | verified |
| `PROSE-FEAT-102` | `INV` | The checker MUST NOT send document text out of the client, to a spelling service or to anything else. | this spec section 2; `PROSE-025` | `ambre_logic::dispatch::tests::a_prose_spell_check_runs_on_the_converter_thread_and_sync_sees_no_word` -- every command Sync receives during a check is read for the misspelled word, and the one it gets is the fetch of the module by its family | none | verified |
| `PROSE-FEAT-041` | `INV` | The check MUST run on the converter thread, and the Logic thread MUST NOT wait for its answer. | this spec section 2; `ambre-spec-architecture.md section 2`, the converter thread | `ambre_prose::logic::spelling::check::tests::the_check_leaves_for_the_converter_thread_and_nothing_waits` -- the pass returns with the check in flight and nothing underlined; `ambre_logic::dispatch::tests::a_prose_spell_check_runs_on_the_converter_thread_and_sync_sees_no_word` -- the underline lands once the converter thread answered | none | verified |
| `PROSE-FEAT-103` | `INV` | An edit made while a check is in flight MUST land at once, and its block MUST be checked again after that check answers. | this spec section 2; derived | `ambre_prose::logic::spelling::check::tests::the_check_leaves_for_the_converter_thread_and_nothing_waits` -- the edit lands, the stale answer underlines nothing, and the next check underlines the word where it moved | none | verified |
| `PROSE-FEAT-042` | `INV` | A dictionary MUST be fetched as its own module, on the first check of its language. | this spec section 2; `ambre-spec-architecture.md`, `ARCH-080` | `ambre_logic::dispatch::tests::a_prose_spell_check_runs_on_the_converter_thread_and_sync_sees_no_word` -- the first check of a French document asks Sync for the `SpellFr` module, and for no other | none | verified |
| `PROSE-FEAT-104` | `INV` | The main binary MUST NOT carry a dictionary. | this spec section 2; this spec section 4; `ARCH-078` | ci-gate -- `scripts/converter_boundary.py`, run by `just converter-boundary` in the CI `lint` job, refuses `spellbook` in Main and in Sync. The dictionaries are embedded by the features `spell_en` and `spell_fr` of `ambre-convert`, which pull `spellbook`, so neither instance can carry one | none | verified |
| `PROSE-FEAT-105` | `INV` | A reported error MUST carry at most five suggestions. | this spec section 2; this spec section 3; this spec section 2, the values the owner ruled | `ambre_convert::engine::spell::tests::a_suggestion_answers_at_most_five_corrections`; `ambre_prose::logic::spelling::check::tests::a_suggestion_comes_back_at_most_five` | none | verified |
| `PROSE-FEAT-106` | `INV` | The document MUST NOT hold the errors: they are derived from its text, on each reader's machine. | this spec section 2; derived | `ambre_prose::logic::spelling::check::tests::a_check_writes_nothing_to_the_document` -- a check and its answer write no delta and no presence sample, and the snapshot reads as before | none | verified |

### 1.2 A check answers

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-333` | `POST` | After a check answers, each word of a block that the dictionary does not know MUST be reported with its range, and no other word. | this spec section 2 | `ambre_prose::logic::spelling::check::tests::a_misspelled_word_is_reported_with_its_range` -- an English and a French paragraph; `ambre_convert::engine::spell::tests::an_english_check_names_the_unknown_words`; `::a_french_check_names_the_unknown_words` -- an elision and a typographic apostrophe included | none | verified |
| `PROSE-FEAT-335` | `FRAME` | A check and its answer MUST NOT touch the document, so no peer receives anything. | this spec section 2; `PROSE-FEAT-106` | `ambre_prose::logic::spelling::check::tests::a_check_writes_nothing_to_the_document` -- no delta, no presence sample, and the snapshot reads as before | none | verified |

### 1.3 Ignore a word

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-334` | `POST` | After the command, the word MUST NOT be reported as an error in this document for the rest of the session. | this spec section 3 | `ambre_prose::logic::spelling::check::tests::an_ignored_word_is_underlined_nowhere_and_nothing_is_written` -- each block holding the word is cleared, and a later check of a new occurrence reports none | none | verified |
| `PROSE-FEAT-043` | `POST` | After Add to dictionary, the word MUST be in the reader's own encrypted settings. | this spec section 2, the personal dictionary; `SETTINGS-071` | `ambre_logic::dispatch::tests::add_to_dictionary_writes_the_word_into_the_settings_and_clears_every_document` -- the word lands in the settings document, sealed as any setting | none | verified |
| `PROSE-FEAT-107` | `POST` | After Add to dictionary, that word MUST NOT be reported as an error again for this reader, in this document or in another, in English or in French. | this spec section 3 | `ambre_logic::dispatch::tests::add_to_dictionary_writes_the_word_into_the_settings_and_clears_every_document` -- an English and a French document open at once; `ambre_prose::logic::spelling::check::tests::a_word_of_the_personal_dictionary_is_underlined_nowhere` -- a later check of a new occurrence reports none | none | verified |
| `PROSE-FEAT-392` | `POST` | A word of the personal dictionary MUST accept the forms a Hunspell entry accepts: a word in lower case accepts its capitalized and its upper-case forms, and a capitalized word its upper-case form. | this spec section 2, the personal dictionary | `ambre_client_core::dictionary::tests::a_word_accepts_its_capitalized_and_upper_case_forms` | none | verified |
| `PROSE-FEAT-393` | `POST` | After a word leaves the personal dictionary, each open document MUST be checked again, so the word is underlined again where it is misspelled. | this spec section 2, the personal dictionary | `ambre_prose::logic::spelling::check::tests::a_word_of_the_personal_dictionary_is_underlined_nowhere` -- the removal underlines it again after the next check | none | verified |
| `PROSE-FEAT-108` | `FRAME` | Ignoring a word or adding it to the personal dictionary MUST NOT touch the document, so no peer receives anything. | this spec section 2; this spec section 4 | `ambre_prose::logic::spelling::check::tests::an_ignored_word_is_underlined_nowhere_and_nothing_is_written` -- no delta, no presence sample, and the snapshot reads as before; `ambre_prose::logic::spelling::check::tests::a_word_of_the_personal_dictionary_is_underlined_nowhere` -- the same for the personal dictionary | none | verified |

### 1.4 Choose a suggestion

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-109` | `POST` | After the command, the misspelled word MUST read as the suggestion chosen, as an ordinary edit that peers receive. | this spec section 2; this spec section 3 | `ambre_prose::logic::spelling::check::tests::a_correction_is_an_edit_of_the_word_alone` -- the outcome carries a delta, and the next check underlines nothing | none | verified |
| `PROSE-FEAT-110` | `FRAME` | Accepting a suggestion MUST NOT touch text outside the error's range, nor the reader's own dictionary. | derived | `ambre_prose::logic::spelling::check::tests::a_correction_is_an_edit_of_the_word_alone` -- a range that names no error now is refused and the text stays, and the correction replaces the word alone | none | verified |

### 1.5 The language

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-111` | `POST` | The check MUST use the dictionary of the document's locale, else of the reader's own locale, else none. After either locale changes, the document MUST be checked again. | this spec section 2; `ambre-spec-locale.md` | `ambre_prose::logic::spelling::check::tests::the_language_follows_the_document_then_the_reader` -- no language checks nothing, the reader's French checks in French, and a document set to English is checked again in English | none | verified |
| `PROSE-FEAT-112` | `FRAME` | Setting the language MUST NOT touch the text of the document. | derived; `LOCALE-009` | `ambre_prose::logic::bands::tests::a_set_locale_redraws_the_date_and_moves_no_block` -- the language is the document locale, whose set moves no block | none | verified |

### 1.6 The page

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-247` | `OBS` | A misspelled word MUST be drawn with a wavy line in the error colour along its bottom, across its width alone, and with no tint over its text. | this spec section 3 | `ambre_prose::ui::paint::tests::a_misspelled_word_is_drawn_with_a_wave_and_no_tint` -- the recording surface | none | verified |
| `PROSE-UI-248` | `OBS` | A primary press on a misspelled word MUST NOT open anything, its suggestions included: it places the caret as on any word. | this spec section 3, the press that opens the suggestions | `ambre_prose::ui::annotate::tests::a_primary_press_on_a_misspelled_word_opens_nothing`; `ambre_app::shell::prose_entries::the_spelling_menu_shows_its_suggestions_and_sends_the_row_pressed` | none | verified |
| `PROSE-UI-469` | `OBS` | When the caret enters a misspelled word, a screen reader MUST hear the word, then that it is misspelled, in the interface language. | this spec section 3; `CHROME-023` | `ambre_prose::ui::a11y::tests::a_caret_in_a_misspelled_word_announces_it_as_misspelled` | none | verified |

### 1.7 The spelling menu

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-464` | `OBS` | A secondary press on a misspelled word MUST open the page menu with the spelling group of that word first: its suggestions in bold, then Ignore all and Add to dictionary, then a separator before the clipboard. | this spec section 3, the spelling menu; `CHROME-634` | `ambre_prose::ui::annotate::tests::a_secondary_press_on_a_misspelled_word_names_it_and_asks_for_its_suggestions`; `ambre_prose::ui::commands::spelling::tests::the_spelling_group_heads_the_menu_over_a_misspelled_word`; `ambre_prose::tests::chrome_ui::the_spelling_group_heads_the_page_menu_in_bold` -- wasm tier, the rows the menu renders; `ambre_app::shell::prose_entries::the_spelling_menu_shows_its_suggestions_and_sends_the_row_pressed` | none | verified |
| `PROSE-UI-465` | `OBS` | Until the suggestions answer, the group MUST show one disabled row that says they load, in the place of the first suggestion. With no suggestion, it MUST show one disabled row No suggestions. | this spec section 3, the spelling menu | `ambre_prose::ui::commands::spelling::tests::the_spelling_group_shows_its_wait_then_its_answer_in_place`; `ambre_prose::tests::chrome_ui::the_spelling_group_heads_the_page_menu_in_bold` -- wasm tier; `ambre_app::shell::prose_entries::the_spelling_menu_shows_its_suggestions_and_sends_the_row_pressed` | none | verified |
| `PROSE-UI-470` | `OBS` | On a phone, a long press on a misspelled word MUST open the same menu, as a sheet. | this spec section 3, the spelling menu; `CHROME-359` | `ambre_prose::ui::annotate::tests::a_long_press_on_a_misspelled_word_opens_its_spelling_menu` -- the host raises the page menu of `menu_at` as a sheet on a phone, as for a cell (`PROSE-UI-481`) | none | verified |

### 1.8 Reaching the spelling menu and picking in it

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-466` | `POST` | A pick in the spelling group MUST send the command of its row for the word the menu names: the correction, the ignore or the add. | this spec section 3, the spelling menu; `PROSE-FEAT-109` | `ambre_prose::ui::annotate::tests::each_row_of_the_spelling_group_sends_its_command`; `ambre_prose::tests::chrome_keys::a_spelling_row_hands_its_pick_to_the_view` -- wasm tier; `ambre_prose::ui::commands::spelling::tests::each_row_names_its_pick` -- each id names its row; `ambre_app::shell::prose_entries::the_spelling_menu_shows_its_suggestions_and_sends_the_row_pressed` | none | verified |
| `PROSE-UI-467` | `POST` | The menu key and `Shift+F10`, with the caret in a misspelled word, MUST open the same menu at the caret. | this spec section 3, the spelling menu; `PROSE-UI-237` | `ambre_prose::ui::input_tests::the_menu_key_in_a_misspelled_word_opens_its_spelling_menu` | none | verified |
| `PROSE-UI-468` | `POST` | `F7` MUST select the next misspelled word after the caret and open its menu, and `Shift+F7` the previous one. With none in that direction, nothing MUST move. | this spec section 3, the spelling menu | `ambre_prose::ui::input_tests::f7_selects_the_next_misspelled_word_and_opens_its_menu` | none | verified |
| `PROSE-UI-471` | `FRAME` | Opening the spelling menu, from a press or a key, MUST NOT write anything to the document. | derived; `PROSE-FEAT-108` | `ambre_prose::ui::input_tests::the_menu_key_in_a_misspelled_word_opens_its_spelling_menu` -- the one command sent asks the suggestions; `ambre_prose::logic::spelling::check::tests::a_suggestion_comes_back_at_most_five` -- that request writes no update | none | verified |

* **Budget.** the spell check of a paragraph, the first load of a dictionary and the brotli of each
  spelling module, rows of `ambre-spec-budgets.md`. The check runs on the converter thread, so no
  figure of it lands on the Logic thread.
* **Boundary.** nothing new crosses the relay. The module arrives as any converter module does,
  named by its family alone (`ARCH-083`). `PROSE-FEAT-102` bans sending the text, and
  `PROSE-FEAT-108` keeps the ignored words out of the shared document.
* **Verification.** 30 `verified`, counted by `just contracts-write`. Host tests
  in `ambre-client-core`, `ambre-convert`, `ambre-prose` and `ambre-logic`, and one CI gate.

---

## 2. MODEL

**Containers.** None in the document. The spelling session is state of the Logic thread, one per
document. It holds the misspelled words of each block, the ignored words and the check in flight.

**The engine.** `spellbook`, a pure Rust reader of Hunspell dictionaries, in `ambre-convert`. Each
dictionary is a converter module of its own: `spell_en` embeds the American English dictionary of
SCOWL, and `spell_fr` the French dictionary of Grammalecte (`crates/ambre-convert/dictionaries`).
A module parses its dictionary on its first request and keeps it for the next ones.

**The language.** The document's locale, else the reader's own locale, else none
(`PROSE-FEAT-111`). Its primary subtag picks the dictionary: `en` and `fr` today. Any other
language checks nothing.

**A check.** The Logic thread cuts the text of each block into words, as the word count does
(UAX #29), and keeps the range of each one. It hands the converter thread the distinct words of the
stale blocks, at most 4 096 in one check. The module answers the positions of those it does not
know.

One check is in flight per document. A block edited meanwhile waits for the next one. An answer
for a block whose text moved is dropped (`PROSE-FEAT-103`).

**A suggestion.** A suggestion costs tens of milliseconds a word, against a few microseconds for a
lookup. So a check carries none: the menu over an underlined word asks for the suggestions of that
word alone, in a job of its own.

**The personal dictionary.** The words a reader added live in the reader's sealed settings, one
entry per word (`SETTINGS-071`). The Logic thread hands them to every open Prose document. A check
leaves them out of its answer in English and in French alike (`PROSE-FEAT-107`). A removal checks
every document again (`PROSE-FEAT-393`). The words never enter the document, so no peer and no
relay reads them (`PROSE-FEAT-108`, `ZK-054`).

A word matches as a Hunspell entry does (`PROSE-FEAT-392`). `ambre` accepts `Ambre` and `AMBRE`,
and `Ambre` accepts `AMBRE` and not `ambre`.

**The commands** (`ambre_prose::message`):

| Shape | Behaviour |
|---|---|
| `SuggestSpelling { block_id, range }` | asks the module for the corrections of that word, and writes nothing |
| `CorrectSpelling { block_id, range, replacement }` | replaces the word, as an ordinary edit |
| `IgnoreSpelling { block_id, range }` | stops underlining that word for the session, and writes nothing |
| `AddToDictionary { block_id, range }` | the Logic thread writes the word into the reader's settings, and the document receives nothing |

The view is told `Misspelled`, one block at a time, and `SpellingSuggestions` for the word the menu
names. The page painter draws the wave (`features/ambre-spec-prose-page-rendering.md`). The page
menu of the shell draws the spelling group (`ambre-spec-shell.md`, `CHROME-634`).

**The values the owner ruled.** The owner ruled each value of this table on 2026-12-10. Each row
it names cites the reason the table gives.

| Row | Value | Reason |
| :--- | :--- | :--- |
| `PROSE-FEAT-105` | five suggestions at most | five covers a near miss and fits a phone popover, and each suggestion costs a check |

---

## 3. SURFACE

| Trigger | Behaviour |
|---|---|
| a primary press on an underlined word | places the caret, and opens nothing (`PROSE-UI-248`) |
| a secondary press on an underlined word | opens the page menu, its spelling group first (`PROSE-UI-464`) |
| the menu key or `Shift+F10`, the caret in an underlined word | opens the same menu at the caret (`PROSE-UI-467`) |
| `F7`, `Shift+F7` | selects the next or the previous underlined word, and opens its menu (`PROSE-UI-468`) |
| a long press on an underlined word, on a phone | opens the same menu, as a sheet (`PROSE-UI-470`) |
| choosing a suggestion | replaces the word, as an ordinary edit that peers receive, and one undo takes it back (`PROSE-UI-466`, `PROSE-FEAT-109`) |
| Ignore all | stops underlining the word in this document, for this reader and this session (`PROSE-UI-466`, `PROSE-FEAT-334`) |
| Add to dictionary | stops underlining the word in every document, for this reader, on each device (`PROSE-UI-466`, `PROSE-FEAT-043`, `PROSE-FEAT-107`) |

**When the check runs.** A change to the text of a block checks that block again, on the converter
thread (`PROSE-FEAT-041`, `PROSE-FEAT-333`). A change of the locale of the document, or of the
reader, checks the whole document again (`PROSE-FEAT-111`).

**The press that opens the suggestions.** The owner ruled on 2026-12-22 that a popover on a plain
press reads badly: it covers the text the reader clicked to edit. Word and Google Docs place the
caret on a plain click and keep the suggestions for the right click. So a primary press places the
caret alone (`PROSE-UI-248`).

**The spelling menu.** The group of the word under the pointer heads the page menu, above the
clipboard (`CHROME-634`). Each suggestion shows in bold, at most five (`PROSE-FEAT-105`). Ignore
all and Add to dictionary follow, then a separator and the rows the menu holds anyway.

| State | What the group shows |
|---|---|
| the suggestions load | one disabled row, Looking for suggestions, in the place of the first suggestion (`PROSE-UI-465`) |
| the module answers suggestions | the suggestions in bold, in the place of that row (`PROSE-UI-464`) |
| the module answers none | one disabled row, No suggestions (`PROSE-UI-465`) |

The menu opens at once, and the wait row stands where the first suggestion lands. The row under
the pointer at the open is always the first row of the group. So the pointer never sits on a row
that moves. A late answer pushes the rows below the first one down once.

**From the keyboard.** The menu key and `Shift+F10` open the same menu at the caret when it sits in
an underlined word (`PROSE-UI-467`). `F7` selects the next underlined word after the caret and
opens its menu, and `Shift+F7` the previous one (`PROSE-UI-468`). `Ctrl+.` stays the toggle of the
context panel (`CHROME-175`), so no chord of the spelling menu takes it. A screen reader hears the
word, then misspelled, when the caret enters it (`PROSE-UI-469`). The menu rows are menu items, so
a screen reader reads each of them.

---

## 4. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The check runs on the reader's machine | a spelling service | it is handed the document one paragraph at a time, which is precisely the content the relay is built never to see. No version of a remote checker is compatible with the pillar, so the choice is local or nothing |
| It runs on the converter thread | checking on the Logic thread at a low priority | a lookup of a French word costs microseconds, but parsing its dictionary costs tens of milliseconds, and a suggestion as much a word. The converter thread already runs what the Logic thread must never wait on, and the Logic thread holds no priority to rank a check below a keystroke |
| One module per dictionary | one module holding the engine and every dictionary | a reader who writes in French would download the English dictionary too. The engine is small beside a dictionary, so each module carries its own copy |
| Suggestions in the page menu | a popover under the word on a primary press | the popover covers the text the reader pressed to edit, and opens on every press that lands on a misspelled word. The owner ruled it out on 2026-12-22 |
| The menu opens at once, with a wait row | the menu waiting for the suggestions before it opens | a suggestion costs up to 250 ms a word on the host, and the menu would answer the press late each time |
| `Ctrl+.` stays the panel toggle | `Ctrl+.` opening the spelling menu in a misspelled word | one chord would hide the panel or open a menu by where the caret sits. The menu key and `F7` reach the menu from the keyboard |
| One entry per word of the personal dictionary | the whole dictionary as one setting | two devices adding two words offline would keep one of the two (`SETTINGS-004`) |
| Suggestions on a request | suggestions for every error in each check | a suggestion costs up to 250 ms a word on the host. A pasted page of errors would hold the converter thread for seconds, and a picture decode behind it |
| `spellbook` | `zspell` | the registry states no licence for it, and `deny.toml` admits a licence only by name |
| A pure Rust dictionary engine | a Hunspell binding | it fails the Rust-first pillar, and it would have to be built for the browser target besides |
| The ignored words are the reader's, not the document's | storing them in the document | it shares a personal dictionary with every peer, and through the relay. A word one reader knows is not a fact about the document |
| Spelling, and no grammar | a grammar model in the browser | it is fifty times the whole application: more than a hundred megabytes. A grammar checker is therefore either remote, which the pillar refuses, or a download nobody would accept |

---

## 5. NOT BUILT, AND NOT YET RULED

* **Ignore all holds for one document and one session.** Add to dictionary is the gesture that
  follows the reader.
* **`F7` and the browsers.** Chrome and Firefox toggle caret browsing on `F7`. The page takes the
  key first and prevents its default, which no browser test proves yet.
* **Nothing rules on what is checked.** Every body block is checked: a code block, a link's text and
  a band included. Whether a code block or a word inside a suggestion is skipped is undecided.
* **Two dictionaries.** A language other than English and French checks nothing, and the reader is
  not told so.
