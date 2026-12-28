# AMBRE -- FEATURE: WORD COUNT

**Type:** Vertical (feature)

> How many words, characters, paragraphs and pages the document holds, refreshed as it is written.
> The status bar shows the words, the characters and the page the reader is on.

Nothing here is shared state. The four counts and the page count are read from the document and
written back nowhere, so there is no two-peer table below. Two authors editing at once each see
the count of the document they both have.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-018` | `INV` | The document MUST hold none of the five figures. | this spec section 2; this spec section 4 | `ambre_prose::logic::derived::tests::the_document_holds_none_of_the_five_figures`; `ambre_prose::logic::document::count::tests::counting_writes_nothing_to_the_document`; `ambre_prose::logic::derived::tests::counting_a_selection_writes_nothing` | none | verified |
| `PROSE-FEAT-119` | `OBS` | The four text counts shown MUST be those of the document's text, once they have settled. | this spec section 2 | `ambre_prose::logic::derived::tests::the_counts_shown_are_those_of_the_text_once_settled`; `ambre_app::shell::prose_entries::the_status_bar_counts_the_document_opened_then_what_is_typed` | none | verified |
| `PROSE-FEAT-038` | `OBS` | The page count shown MUST be the number of pages of the layout that is applied. | this spec section 2 | `ambre_prose::logic::derived::tests::the_page_count_is_the_one_of_the_layout_taken` | none | verified |
| `PROSE-FEAT-336` | `OBS` | An empty document MUST count one page, before any layout and after one. | this spec section 2; `PROSE-FEAT-038` | `ambre_prose::logic::derived::tests::an_empty_document_counts_one_page` -- before the first layout, the layout of an empty document, and a recount | none | verified |
| `PROSE-FEAT-039` | `INV` | The character count MUST be taken over grapheme clusters, never over bytes or code points. | this spec section 2; `PROSE-FEAT-006` | `ambre_prose::logic::document::count::tests::a_character_is_a_grapheme_cluster_and_not_a_code_point` | none | verified |
| `PROSE-FEAT-120` | `INV` | The character count shown MUST include every whitespace cluster, and one cluster per break between two paragraphs. | this spec section 2, by a ruling of the owner of 2026-12-16 | `ambre_prose::logic::document::count::tests::whitespace_and_the_break_between_paragraphs_count_only_with_the_spaces` -- the count with the spaces; `ambre_prose::ui::state::tests::the_status_bar_reads_the_words_the_characters_and_the_page` -- the status bar reads that count | none | verified |
| `PROSE-FEAT-121` | `OBS` | A second character count, taken over the same clusters and excluding every whitespace cluster, MUST be taken beside it. | this spec section 2; this spec section 4 | `ambre_prose::logic::document::count::tests::whitespace_and_the_break_between_paragraphs_count_only_with_the_spaces` | none | verified |
| `PROSE-FEAT-122` | `OBS` | An empty document MUST answer zero for the four text counts. | this spec section 2 | `ambre_prose::logic::document::count::tests::an_empty_document_counts_zero_for_the_four_counts`; `::an_empty_paragraph_between_two_is_neither_a_paragraph_nor_a_break` | none | verified |
| `PROSE-FEAT-312` | `OBS` | Each figure the status bar shows MUST carry its label, in the order it shows them, and a count past a thousand MUST read in groups of three digits. | this spec section 3; `ambre-spec-chrome.md` | `ambre_prose::ui::state::tests::the_status_bar_reads_the_words_the_characters_and_the_page` | none | verified |
| `PROSE-FEAT-040` | `OBS` | The word count, the character count and the page the reader is on out of the page count MUST reach the reader through the status bar slot every application shares, and no other figure. | this spec section 3; `ambre-spec-chrome.md` | `ambre_app::host::prose::view::tests::the_page_count_reaches_the_shared_status_slot` -- a count the page state holds reaches the mounted shared slot as its three figures after one frame of the page view, and nothing else | none | verified |
| `PROSE-FEAT-339` | `OBS` | The page the reader is on MUST be the page in view, and never past the page count. | this spec section 3; `PROSE-FEAT-038`; `PROSE-UI-427` | `ambre_prose::ui::state::tests::the_status_bar_reads_the_words_the_characters_and_the_page` -- a page past the count reads the last; `ambre_prose::ui::page_label::tests::the_page_in_view_holds_the_caret_or_takes_the_most_of_the_canvas` -- the page the host hands the status bar; `ambre_app::host::prose::view::tests::the_page_count_reaches_the_shared_status_slot` -- the page view at its top reads page 1 of 2; `ambre_app::shell::prose_entries::the_page_label_follows_the_caret_and_leaves_with_the_page_breaks` | none | verified |
| `PROSE-FEAT-123` | `INV` | Prose MUST NOT carry a status bar of its own. | this spec section 3; `ambre-spec-chrome.md` | crate-graph -- `ambre-prose` names neither `leptos` nor a DOM binding, so it cannot build a bar | none | verified |
| `PROSE-FEAT-508` | `OBS` | The count of a selection of text MUST hold the words and the characters between its two ends, whatever the pages in view. | this spec section 2, the count of a selection | `ambre_prose::logic::derived::tests::a_selection_of_text_counts_what_stands_between_its_ends`; `ambre_prose::logic::derived::tests::a_selection_of_the_whole_document_counts_the_document`; `ambre_prose::ui::recount::tests::a_selection_past_the_pages_in_view_counts_every_word`; `ambre_prose::ui::recount::tests::a_selection_inside_a_cell_counts_its_words`; `ambre_app::shell::prose_entries::the_panel_counts_a_selection_past_the_pages_in_view` -- wasm tier, the head of the panel | none | verified |
| `PROSE-FEAT-509` | `OBS` | The count of a selection of cells MUST hold the text of each cell of its rectangle, a merged region once, and of no other cell. | this spec section 2, the count of a selection; `PROSE-FEAT-434` | `ambre_prose::logic::derived::tests::a_selection_of_cells_counts_the_rectangle_and_no_other_cell`; `ambre_prose::ui::recount::tests::a_selection_of_cells_counts_its_rectangle` | none | verified |
| `PROSE-FEAT-510` | `INV` | The count of a selection of the whole document MUST be the count of the document. | this spec section 2, the count of a selection; `PROSE-FEAT-120` | `ambre_prose::logic::derived::tests::a_selection_of_the_whole_document_counts_the_document` | none | verified |
| `PROSE-FEAT-517` | `INV` | The count shown for a selection MUST be the answer for that very selection, never for an older one. | this spec section 2, the count of a selection | `ambre_prose::ui::recount::tests::the_answer_of_an_older_selection_is_dropped` | none | verified |
| `PROSE-FEAT-518` | `OBS` | While something is selected, the status bar MUST show the words and the characters of the selection before those of the document. | this spec section 2, the count of a selection | `ambre_prose::ui::state::tests::the_status_bar_reads_the_words_the_characters_and_the_page`; `ambre_app::shell::prose_entries::a_selection_shows_its_count_in_every_place_to_a_reader_too` -- wasm tier, from Ctrl with A | none | verified |
| `PROSE-FEAT-519` | `OBS` | On a phone, the menu of a selection MUST head its words and its characters. | this spec section 2, the count of a selection; `CHROME-605` | `ambre_app::shell::prose_entries::a_selection_shows_its_count_in_every_place_to_a_reader_too` -- wasm tier, from Ctrl with A, the head of the menu a phone shows as a sheet | none | verified |
| `PROSE-FEAT-520` | `OBS` | A screen reader MUST hear the count of a selection once, when it arrives. | this spec section 2, the count of a selection; `CHROME-023` | `ambre_prose::ui::recount::tests::a_selection_of_cells_counts_its_rectangle`; `ambre_app::shell::prose_entries::a_selection_shows_its_count_in_every_place_to_a_reader_too` -- wasm tier, from Ctrl with A, the live region | none | verified |
| `PROSE-FEAT-521` | `OBS` | A reader MUST get the count of their selection in the same places as a writer. | this spec section 2, the count of a selection; `CHROME-698` | `ambre_app::shell::prose_entries::a_selection_shows_its_count_in_every_place_to_a_reader_too` -- wasm tier, from Ctrl with A, by a reader | none | verified |
| `PROSE-FEAT-522` | `OBS` | A long count MUST be cut before it pushes a control out of the status bar. | this spec section 2, the count of a selection; `PROSE-UI-564` | `ambre_app::shell::prose_status::tests::a_long_count_leaves_every_control_in_the_bar` -- wasm tier, under the shell stylesheet at three widths | none | verified |

### 1.2 The text changes

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-124` | `POST` | A run of changes MUST cost one recount of the four text counts, taken after the changes stop, not one per change. | this spec section 2; this spec section 4 | `ambre_prose::ui::state::tests::a_run_of_changes_costs_one_recount_after_it_stops`; `ambre_app::shell::prose_entries::the_status_bar_counts_the_document_opened_then_what_is_typed` | none | verified |
| `PROSE-FEAT-125` | `FRAME` | Recounting MUST NOT touch the document, and MUST NOT restamp the page count. | this spec section 2; derived | `ambre_prose::logic::derived::tests::a_recount_writes_nothing_and_keeps_the_page_count`; `ambre_prose::logic::derived::tests::counting_a_selection_writes_nothing` | none | verified |
| `PROSE-FEAT-516` | `POST` | The count of a selection MUST be asked once, when the selection rests, and never at a step of a drag or of a held key. | this spec section 2, the count of a selection | `ambre_prose::ui::recount::tests::a_selection_that_moves_asks_nothing_until_it_rests`; `ambre_prose::ui::recount::tests::a_question_the_channel_refused_is_asked_again`; `ambre_prose::ui::recount::tests::an_edit_of_a_peer_inside_the_selection_counts_it_again`; `ambre_app::shell::prose_entries::the_panel_counts_a_selection_past_the_pages_in_view` -- wasm tier, one question for a Select all; `ambre_prose::ui::recount::tests::a_selection_of_cells_counts_its_rectangle` | none | verified |

### 1.3 A layout arrives

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-126` | `POST` | The page count MUST become that layout's once that layout is taken. | this spec section 2 | `ambre_prose::logic::derived::tests::the_page_count_is_the_one_of_the_layout_taken`; `ambre_app::shell::prose_entries::the_status_bar_counts_the_document_opened_then_what_is_typed` | none | verified |
| `PROSE-FEAT-127` | `FRAME` | A new layout MUST NOT change any of the four text counts. | this spec section 2; derived | `ambre_prose::logic::derived::tests::a_new_layout_leaves_the_four_counts_alone` | none | verified |

* **Budget.** the word count, a row of `ambre-spec-budgets.md section 1`. It is what the
  delay below exists to keep off the keystroke path.
* **Boundary.** none: the count is derived in the Logic thread from the document already there,
  and it reaches the chrome as an event.
* **Verification.** 26 `verified`: host tests in `crates/ambre-prose`. `PROSE-FEAT-123` holds by the
  crate graph. `PROSE-FEAT-040` is held in the browser tier, where the page view publishes into the
  mounted slot.

---

## 2. MODEL

**Containers.** None. Nothing here is persisted (`PROSE-FEAT-018`).

**The five figures.** Four are text counts, recounted half a second after the last change. The
page count is read from the layout the engine took last (`PROSE-FEAT-038`). It is shown with the
other four, so the status bar names a new page half a second after it.

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WordCount {
    pub words:                  Count<Words>,
    /// Grapheme clusters that are not whitespace (`PROSE-FEAT-039`, `PROSE-FEAT-121`).
    pub characters:             Count<Graphemes>,
    /// The same clusters and the breaks: the count shown (`PROSE-FEAT-120`).
    pub characters_with_spaces: Count<Graphemes>,
    pub paragraphs:             Count<Paragraphs>,
    /// From the layout taken last, not from the count (`PROSE-FEAT-038`).
    pub pages:                  Len<Page>,
}

/// The four text counts of the whole document. `pages` is left at zero: the engine stamps it
/// from the layout it took last.
pub fn compute_word_count(document: &LoroDoc) -> WordCount;
```

**The half second.** The view holds it, and sends `CountWords` once the changes stop
(`PROSE-FEAT-124`).

**The units.** Every text block of the document flow is counted, a table cell's included.

| Unit | What it is |
|---|---|
| character | a grapheme cluster, never a byte or a code point (`PROSE-FEAT-006`, `PROSE-FEAT-039`) |
| character, with spaces | every cluster, and one per break between two paragraphs (`PROSE-FEAT-120`) |
| character, without spaces | a cluster that is not whitespace; the break between two paragraphs is whitespace (`PROSE-FEAT-121`) |
| word | a UAX #29 word segment holding a letter or a digit: `well-known` is two, `3.14` is one |
| paragraph | a text block holding a visible character; an empty one, an image and a page break are none |

An empty document answers zero for the four counts (`PROSE-FEAT-122`). It lays out one blank page,
so it counts one page (`PROSE-FEAT-336`).

**The count of a selection.** It gives the words and the characters with the spaces, in the units
above. A selection of text counts what stands between its two ends (`PROSE-FEAT-508`), and one of
cells counts its rectangle (`PROSE-FEAT-509`). The document answers it, not the view: the view holds
the text of the pages around the screen alone.

The view sends `CountSelection` once the selection rests, and `SelectionCounted` answers with the
selection it was asked for (`PROSE-FEAT-516`). An answer for another selection shows nowhere
(`PROSE-FEAT-517`). An edit inside the selection counts it again, and the last figure stands
meanwhile.

The count shows in four places, for a writer and for a reader (`PROSE-FEAT-521`):

| Place | What it reads |
|---|---|
| status bar | `8 of 860 words` and `41 of 5,012 characters` (`PROSE-FEAT-518`) |
| head of the panel, and of its sheet on a phone | `8 words`, or `5 words in 4 cells` and the rows and columns (`CHROME-241`, `PROSE-UI-475`) |
| head of the menu of a selection on a phone | `8 words, 41 characters` (`PROSE-FEAT-519`) |
| live region of a screen reader | `Selection: 8 words, 41 characters` (`PROSE-FEAT-520`) |

Until the answer arrives, the head of the panel shows an ellipsis for a text and the cells alone for
cells. The status bar shows the document alone. In a narrow bar an ellipsis cuts a long
count, so each control keeps its place (`PROSE-FEAT-522`).

**Where it goes.** One event, `WordCountUpdated`, declared in
`features/ambre-spec-prose-engine.md section 3`. The view feeds it into the slot the shared status bar
offers each application (`PROSE-FEAT-040`): the words, the characters with the spaces, and
`page 1 of 2`. The count without the spaces and the paragraphs stay counted and shown nowhere. The
owner ruled so on 2026-12-16 for the chrome mockup (`PROSE-FEAT-120`).
Trame fills the same slot with its own summary
(`2-Trame/features/ambre-spec-trame-status-bar.md`), and neither application builds a bar.

**Code:** `crates/ambre-prose/src/logic/document/count.rs` holds the counts; `logic/derived.rs`
holds the command and the page stamp; `ui/recount.rs` holds the two delays.

---

## 3. SURFACE

| Trigger | Behaviour |
|---|---|
| typing, and any other change to the text | recomputes the four counts, half a second after the last one (`PROSE-FEAT-119`, `PROSE-FEAT-124`) |
| a scroll, a caret move | the page the reader is on follows the page in view: the page of the caret on the canvas, else the page that takes the most of it (`PROSE-FEAT-339`, `PROSE-UI-427`) |
| a new layout | restamps the page count alone (`PROSE-FEAT-126`, `PROSE-FEAT-127`) |
| a selection that rests | its count stands before the count of the document (`PROSE-FEAT-518`) |
| opening the document | the counts of the whole document, once the first layout has arrived (`PROSE-FEAT-119`) |

The status bar itself, its slots and its placement are the shared chrome's
(`ambre-spec-chrome.md`).

---

## 4. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The count is derived, never stored | storing the counts in the document | it adds a merge for a number nobody edits: two peers write it concurrently for a document they already agree on, and it is wrong for the moment between an edit and its update. Derived, the count is a function of the text, which is what a reader believes it is |
| The counts wait half a second | counting on every change | it puts a document walk inside the keystroke path, spending the keystroke budget on a figure the reader glances at and that is stale by one word either way regardless. A delay makes the cost proportional to pauses rather than to typing speed |
| The page count is not one of the counts | folding the page count into the delayed count | it shows a count the visible pages contradict. The page count comes from the layout, which is recomputed on its own schedule, so the delay leaves the two disagreeing exactly when the reader looks |
| Characters are grapheme clusters | counting code points | it makes one visible character count as several. Bytes and code points both split an accented letter or an emoji, so the same text counts differently depending on how it was typed, and a user counts what they see |
| Two character counts are answered | one character count | it is wrong for half of the people who read it. A limit on a form counts spaces and an author's target usually does not, and computing one from the other is impossible after the fact |
| The count fills the shared status bar slot | a Prose status bar | it is a second implementation of a shared surface. Every application has a summary to show in the same place, and one bar per application means three placements, three styles and three sets of chrome to keep in step |

---

## 5. NOT BUILT, AND NOT YET RULED

Nothing.
