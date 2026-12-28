# AMBRE -- FEATURE: PROSE FIND AND REPLACE

**Type:** Vertical (feature)

> Searching the document, walking the matches, and replacing one or all of them. Searching changes
> nothing and is one reader's own; replacing is an edit like any other.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The shared rules are `ambre-spec-find.md`,
`FIND-001` through `FIND-024`: the search writes nothing, wraps, reveals its match, and a replace-all
is one undo item. Prose's own turn is what a document match is, and how a replace-all stays correct.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-148` | `OBS` | The matches of a search MUST be highlighted for the peer that started it and for no other peer. | this spec section 5 | `ambre_prose::logic::find::tests::opening_walking_and_closing_write_nothing`; `ambre_prose::ui::state::tests::a_closed_search_leaves_nothing_highlighted` | none | verified |
| `PROSE-FEAT-448` | `OBS` | Once the author pauses, the matches highlighted MUST be those of the document as it stands, whether an edit, an undo or a peer changed it, and the view MUST NOT scroll. | this spec section 3 | `ambre_prose::logic::find::tests::a_pause_searches_again_and_keeps_the_walk_on_its_match` -- the list after an edit, the walk on its match, no list when nothing moved; `ambre_prose::ui::tests::a_list_read_again_scrolls_nothing` | none | verified |
| `PROSE-FEAT-033` | `INV` | A search MUST match text in the body blocks and nothing else: comment and reply bodies, suggestion metadata, footnote bodies and the text of headers and footers MUST NOT be matched. | this spec section 3 | `ambre_prose::logic::find::tests::a_table_cell_is_body_text_and_is_searched`; `::every_match_is_reported_in_document_order` | none | verified |
| `PROSE-FEAT-034` | `INV` | A match MUST lie inside one block; a query spanning a block boundary MUST NOT match. | this spec section 3 | `ambre_prose::logic::find::tests::a_query_across_a_block_boundary_never_matches` | none | verified |
| `PROSE-FEAT-035` | `INV` | Matches MUST NOT overlap: after one match, the search MUST resume past its end. | this spec section 3 | `ambre_prose::logic::find::tests::matches_never_overlap_and_resume_past_the_end` | none | verified |
| `PROSE-FEAT-469` | `INV` | A query typed on a keyboard MUST find the typographic form of its text, whether or not it types the space of a French mark. | this spec section 3; `PROSE-FEAT-474`; `PROSE-FEAT-475` | `ambre_prose::logic::find::tests::a_typed_search_finds_the_typographic_form` -- a typographic query matches itself alone | none | verified |
| `PROSE-FEAT-491` | `INV` | While suggesting, a match whose whole text is already suggested for deletion MUST NOT be reported. | this spec section 3 | `ambre_prose::logic::find::tests::a_replace_all_while_suggesting_proposes_each_match_once` -- a second replace-all proposes nothing; `::a_replacement_while_suggesting_is_one_suggestion` | none | verified |

### 1.2 The panel over the page

The panel, its keys and its buttons are `ambre-spec-find.md section 1.2`.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-592` | `OBS` | After the panel closes, the current match MUST be selected and the page MUST take the keys. | this spec section 4 | `ambre_app::shell::prose_find::the_find_keys_search_step_and_leave_the_match_selected` -- wasm tier, the next letters replace the match | none | verified |
| `PROSE-UI-593` | `OBS` | The current match MUST wear an outline that no other match wears. | this spec section 4 | `ambre_prose::ui::paint::tests::the_current_match_alone_is_outlined` | none | verified |
| `PROSE-UI-594` | `OBS` | The panel MUST open on the selected text when the selection lies in one block, and on an empty field when it crosses blocks. | this spec section 4; `PROSE-FEAT-034` | `ambre_app::shell::prose_find::the_panel_opens_on_the_text_selected_in_one_paragraph` -- wasm tier | none | verified |
| `PROSE-UI-595` | `OBS` | After a replace-all, a toast MUST say how many matches it replaced and offer Undo. | this spec section 4; `FIND-013` | `ambre_app::shell::prose_find::the_replacement_rewrites_and_its_toast_undoes` -- wasm tier, Undo takes every one back | none | verified |

### 1.3 Open a search

The walk itself is `ambre-spec-find.md section 1.1`. Document order is Prose's own.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-150` | `POST` | A search MUST report every match in the document, in document order. | this spec section 3 | `ambre_prose::logic::find::tests::every_match_is_reported_in_document_order` | none | verified |
| `PROSE-FEAT-151` | `FRAME` | Opening a search MUST NOT write to the document, MUST NOT move the caret and MUST NOT change the selection: the selection is read to seed the query, and is not written. | derived | `ambre_prose::logic::find::tests::opening_walking_and_closing_write_nothing` | none | verified |

### 1.4 Walk to another match

Where the walk lands, and that the match is brought on screen, are `ambre-spec-find.md`. What the
walk may not disturb is Prose's.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-152` | `FRAME` | Walking to another match MUST NOT write to the document, MUST NOT change the selection and MUST NOT change the match list: only the current index moves. | derived | `ambre_prose::logic::find::tests::opening_walking_and_closing_write_nothing` | none | verified |

### 1.5 Replace the current match

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-153` | `POST` | Replacing the current match MUST replace exactly the range the search reported for it, with the text the gesture carries. | this spec section 4 | `ambre_prose::logic::find::tests::replace_one_replaces_exactly_the_current_range` | none | verified |
| `PROSE-FEAT-155` | `FRAME` | Replacing one match MUST NOT change the text of any other match, and MUST NOT change the query or its case and whole-word switches. | derived | `ambre_prose::logic::find::tests::replace_one_replaces_exactly_the_current_range` | none | verified |
| `PROSE-FEAT-486` | `POST` | A replacement, of one match or of all, MUST take the formatting, the link and the thread of the first character it replaces. | this spec section 3 | `ambre_prose::logic::find::tests::a_replacement_keeps_the_marks_of_the_words_it_replaces` -- a bold, linked and commented word, replaced alone and with all; `::a_replacement_of_one_character_keeps_its_link_and_its_thread` -- a link and a thread on one character, and the text beside it takes neither; `::a_suggested_replacement_takes_the_marks_of_its_first_character` -- the same while suggesting | none | verified |
| `PROSE-FEAT-492` | `POST` | While suggesting, a replacement MUST be one suggestion that holds the text taken out and the text put in. | this spec section 3; `PROSE-FEAT-263` | `ambre_prose::logic::find::tests::a_replacement_while_suggesting_is_one_suggestion` -- one verdict settles both halves, each way; `::a_replace_all_while_suggesting_proposes_each_match_once` -- one suggestion per match, one undo; `::a_replacement_of_ones_own_suggestion_leaves_the_new_text_alone` -- a pending insertion of the same author is rewritten in place | none | verified |

### 1.6 Replace every match

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-156` | `POST` | A replace-all MUST replace every match the search reported, each with the text the gesture carries. | this spec section 3 | `ambre_prose::logic::find::tests::replace_all_replaces_every_match_and_nothing_else`; `ambre_prose::ui::input_tests::far::replace_all_reaches_every_page` | none | verified |
| `PROSE-FEAT-036` | `POST` | A replace-all MUST apply its replacements from the end of the document backwards, so that no replacement invalidates a later position. | this spec section 3 | `ambre_prose::logic::find::tests::replacing_backwards_keeps_every_later_position_valid`; `::a_replace_all_is_one_undo_item` | none | verified |
| `PROSE-FEAT-157` | `FRAME` | A replace-all MUST NOT change any character outside the ranges the search reported, and MUST NOT change the query or its switches. | derived | `ambre_prose::logic::find::tests::replace_all_replaces_every_match_and_nothing_else` | none | verified |

### 1.7 Close the search

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-158` | `POST` | Closing the search MUST end the session: the query, the match list and the index MUST be dropped. | this spec section 4 | `ambre_prose::logic::find::tests::closing_drops_the_session_and_clears_the_highlight` | none | verified |
| `PROSE-FEAT-289` | `POST` | After the search closes, no match MUST remain highlighted. | this spec section 4 | `ambre_prose::logic::find::tests::closing_drops_the_session_and_clears_the_highlight`; `ambre_prose::ui::state::tests::a_closed_search_leaves_nothing_highlighted` | none | verified |
| `PROSE-FEAT-159` | `FRAME` | Closing the search MUST NOT write to the document. | derived | `ambre_prose::logic::find::tests::opening_walking_and_closing_write_nothing` | none | verified |

* **Budget.** the search over the document and the replace-all, two rows of
  `ambre-spec-budgets.md section 1`.
* **Boundary.** none of its own. A search reads the document in the Logic thread and writes
  nothing. A replacement is an ordinary document write sealed by `ZK-001`.
* **Verification.** 24 `verified`: host tests in `crates/ambre-prose`, and the panel in the
  wasm tier. The shared rules and their
  coverage are `ambre-spec-find.md`. Counted here is what a Prose match is and what each gesture may
  not disturb. Matching is a pure function of one string and one query, which gives `PROSE-FEAT-035`
  and `PROSE-FEAT-156` an oracle. A replace-all is checked against every reported range, and nothing
  outside them moves; no row claims it is idempotent.

---

## 2. WHAT EACH USER SEES

The shared scenario -- a search writes nothing, and a replace-all is one undo item -- is
`ambre-spec-find.md section 2`. Prose's own turn on the scope and the concurrent replace:

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| searches for a word | -- | nothing: no write | her own matches highlighted; Bob sees nothing of her search | none -- `PROSE-FEAT-148` |
| replaces all forty matches | types in the middle of the document | forty replacements and Bob's text | the replacements made, Bob's sentence untouched | none -- `PROSE-FEAT-157` |
| searches for a word that only exists in a comment | -- | nothing | no match, and the comment untouched | none -- `PROSE-FEAT-033` |
| searches for a phrase split across two paragraphs | -- | nothing | no match | none -- `PROSE-FEAT-034` |

---

## 3. MODEL

**Containers.** None. The query, the matches and the current index are session state on the Logic
thread, and nothing about a search is persisted (`ambre-spec-find.md`, `FIND-001`).

**The query and a match:**

```rust
// ambre_prose::message -- the shared shape is `ambre-spec-find.md section 3`;
// a command carries `find::FindQuery<FindOptions>`, written in full
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FindOptions {
    pub case:    CaseMatch,
    pub word:    WordMatch,
    /// `PatternKind::Regex` asks for the regular-expression search, which is a Story of its
    /// own and unbuilt: the engine refuses a query that sets it.
    pub pattern: PatternKind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PatternKind { #[default] Literal, Regex }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FindMatch { pub block_id: BlockId, pub range: Span<DocChar> }

// ambre-prose/src/logic/find.rs
impl ProseState {
    /// Every match in the document, in block order (`PROSE-FEAT-033`, `PROSE-FEAT-034`).
    fn find_all(&self, query: &FindQuery<FindOptions>) -> Vec<FindMatch>;

    /// Open a search. No query, the emptied field, closes the open one, so a
    /// step after it is refused as `FindRefusal::NoSearch` (`FIND-005`).
    fn find_start(&mut self, query: Option<FindQuery<FindOptions>>) -> ProseOutcome;

    /// The replacements, from the end of the document backwards, in one commit
    /// (`PROSE-FEAT-036`).
    fn replace_all(&mut self, replacement: &str) -> ProseOutcome;
}

/// The match spans inside one block's text, honouring case and whole-word, and never
/// overlapping (`PROSE-FEAT-035`).
fn match_offsets(hay: &str, query: &FindQuery<FindOptions>) -> Vec<Span<DocChar>>;
```

* **What is searched** -- the body blocks of the movable tree, in document order, and nothing else.
  Comment and reply bodies, suggestion metadata, footnote bodies and header and footer text live in
  their own stores, each reached its own way. All are out of scope by decision (`PROSE-FEAT-033`).
* **Why a match stays inside a block** -- blocks are not concatenated for the search. A match is
  one range inside one block and needs no second identifier to be addressed (`PROSE-FEAT-034`). A
  query that spans a paragraph break therefore finds nothing.
* **What a typed query finds** -- a straight quote stands for each curly quote and each guillemet, and
  a plain space for a no-break one. The space a French mark brings may be left out of the query. A
  curly quote or a no-break space in the query finds itself alone, so a person can tell the two apart
  (`PROSE-FEAT-469`). A replacement writes its text as typed.
* **Where the walk goes after a replacement** -- to the first match past the text just written
  (`FIND-011`). When none is left, it wraps to the first of the document. The new text may hold the
  query: it is replaced again only once the walk comes round to it.
* **What a replacement looks like** -- the words it replaces. It is written inside them before they
  are deleted, so it takes the marks around it (`PROSE-FEAT-486`). A link or a thread that ends on
  the first character does not grow, so it is written again over the new text. The new text takes no
  suggestion, as typed text takes none (`PROSE-FEAT-266`). A spelling correction is written the
  same way.
* **What a replacement is while suggesting** -- one suggestion with two spans of two kinds
  (`PROSE-FEAT-492`). The text taken out carries the deletion mark, and the text put in, right after
  it, the insertion mark, both under one identity. The old text stays in the document until the
  verdict. The search then leaves it out (`PROSE-FEAT-491`), or a second replace-all would propose
  the same change again.
* **When the search runs again** -- at the pause that recounts the words, never on a keystroke
  (`PROSE-FEAT-448`). The engine answers a list only when a match moved. The walk stays on the match
  of the same rank in the same block. When that block holds none, the index is kept as far as the
  list goes.
* **Why replacements run backwards** -- each replacement shifts every position after it in its block.
  Applying them from the end of the document towards the start leaves every position not yet applied
  still valid. The whole set is computed once and sent as one run (`PROSE-FEAT-036`), which is also
  what makes it one undo item (`ambre-spec-find.md`, `FIND-006`).

**The commands and the events** (`ambre_prose::message`, the shared shape is `ambre-spec-find.md section 3`,
declared in `features/ambre-spec-prose-engine.md section 3`):

| Shape | Direction | Carries |
|---|---|---|
| `FindStart { query }` | view to engine | the query, or none for an emptied field; the engine answers with every match |
| `FindNext`, `FindPrev` | view to engine | nothing: the engine moves its own index |
| `FindClose` | view to engine | nothing: the session ends |
| `ReplaceOne { replacement }` | view to engine | the text replacing the current match |
| `ReplaceAll { replacement }` | view to engine | the text replacing every match |
| `ReplaceDone { replaced, mode }` | engine to view | how many matches a replace-all rewrote, or proposed while suggesting |
| `FindResults { reveal, matches, current }` | engine to view | the matches to highlight, and whether the view scrolls to the current one |
| `FindUpdated { current }` | engine to view | the new index alone |

**Code:** `crates/ambre-prose/src/logic/find.rs` holds the session, `match_offsets` and both
replacements. Two choices the model above leaves open are made there. `find_all` and `replace_all`
are methods of the engine, which owns the document. A query whose `pattern` is `PatternKind::Regex` is
refused rather than read literally.

---

## 4. SURFACE

The shared chords, the empty-query clear and the reveal are `ambre-spec-find.md section 4`; the
reveal is the caret's own (`features/ambre-spec-prose-selection.md section 2`). The search panel is
chrome (`ambre-spec-chrome.md`). One match session with a live cursor, in every application, is the
`One find and replace` Story (`ambre-roadmap.md` E8).

`Ctrl+F` and `Ctrl+H` open the panel, and the command palette lists both. The Ambre menu holds the
first (`CHROME-704`). The panel offers Match case and Whole word. It offers no pattern, for
the engine refuses one. The tint of a match lies over its letters, and a stronger one would hide
them. The current match takes an outline instead (`PROSE-UI-593`).

---

## 5. REJECTED ALTERNATIVES

The shared refusals -- the scan in the Logic thread, the search that writes nothing, the one-undo
replace-all -- are `ambre-spec-find.md section 5`. Prose's own:

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The search covers body text only | searching every store | it returns matches with no place to show them: comments, footnotes and headers are separate stores with their own navigation, so a folded result list holds matches the user cannot see without leaving the page they are on. The editors this one is measured against draw the same line |
| A match does not cross a block boundary | concatenating the blocks | it buys a rare match and costs a position mapping: a second position space, a mapping back to blocks for every match, and that mapping is what breaks under a concurrent edit. Inside a block, a match is one identifier and one range |
| Matches do not overlap | reporting every occurrence including overlaps | it makes replace-all's outcome depend on the order, since replacing the first destroys the second, and no user expects two hits on the same characters |
| Replacements are applied backwards | replacing forwards and re-searching | it is quadratic and re-enters text already replaced: recomputing the positions after each replacement is a re-scan per match. Backwards keeps one scan and makes the whole set sendable at once |

---

## 6. NOT BUILT, AND NOT YET RULED

The shared gaps -- the live shared session, the stale highlight, the undebounced walk, the undefined
whole-word and case fold -- are in `ambre-spec-find.md section 6`. Prose's own:

* **Regular-expression search is a switch with no design.** The query carries the flag. No rule
  covers what a pattern may express, what it costs or what a malformed one reports. The Story
  that would build it is "The later writing set" (`ambre-roadmap.md` POST-V1).
