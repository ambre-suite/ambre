# AMBRE -- FEATURE: FIND, AND REPLACE

**Type:** Horizontal (framework)
**Applications:** Prose, Trame, Toile

> A user types a word and the application takes them to it, wherever it is -- including far past the
> edge of the screen. Searching changes nothing and is that reader's own; replacing is an edit like
> any other.

A search runs where the document lives, not where it is painted. That is the only way a match
beyond the viewport can be found at all. This document owns the model; each application owns what its text
is, the order the hits come back in, and whether it replaces.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The cross-app pattern this feature realizes
is normative in `ambre-spec-message-bus.md`. The prefix is `FIND`.

### 1.1 Search, and step through the matches

One gesture with two directions. The walk is the same whichever way the cursor moves, so forward
and backward share a table rather than repeating one.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `FIND-002` | `POST` | A search MUST cover the whole scope, never only what the viewport holds. | this spec section 3 | Trame `ambre_trame::logic::tests::group6::find_next_matches_and_wraps`; Toile `ambre_toile::logic::convergence_tests::find_matches_in_z_order_and_is_case_insensitive_by_default`; Prose `ambre_prose::logic::find::tests::every_match_is_reported_in_document_order` -- Prose's Logic thread holds no viewport, so the walk has no window to stop at; Trame `ambre_trame::logic::tests::group6::a_search_reads_past_the_requested_window` -- a match far outside the scrolled window is found; Toile `ambre_toile::logic::convergence_tests::a_search_finds_a_hit_far_outside_the_camera` -- a hit the camera's frame does not hold is found and focused | none | verified |
| `FIND-003` | `POST` | Stepping MUST elect the hit adjacent to the resume point in the direction asked, wrapping at either end. | this spec section 3 | Toile `ambre_toile::logic::convergence_tests::find_focus_wraps_after_from` -- it steps off the first hit and reads the second back, then steps off the last and reads the first, so an engine that re-elected the current one fails it; `::find_backward_steps_to_previous_hit_wrapping` -- the other direction; Trame `ambre_trame::logic::tests::group6::find_next_matches_and_wraps` -- the forward case; `::find_steps_back_and_wraps_past_the_first_match` -- the other direction; `ambre_app::shell::find_panel::the_find_keys_open_step_both_ways_and_close` -- both, from the keys; Prose `ambre_prose::logic::find::tests::opening_walking_and_closing_write_nothing` -- a step forward, a step back and a wrap past the first | none | verified |
| `FIND-015` | `POST` | In Prose and Toile, a step with no usable resume point -- none given, or one that is no longer a match -- MUST elect the first hit. | this spec section 3 | Toile `ambre_toile::logic::convergence_tests::find_matches_in_z_order_and_is_case_insensitive_by_default` -- a search with no resume point focuses the first hit; `::a_resume_point_edited_away_restarts_at_the_first_hit` -- a resume point whose text no longer matches restarts at the first hit, in both directions; Prose `ambre_prose::logic::find::tests::a_resume_point_edited_away_restarts_at_the_first_hit` -- a fresh search starts at the first hit, and a current match an edit removed restarts there | none | verified |
| `FIND-010` | `POST` | In Trame, a step with no usable resume point -- none given, or one that is no longer a match -- MUST elect the first hit. | this spec section 3 | not built | unbuilt -- lands with the `One find and replace` Story (`ambre-roadmap.md` E8). Trame resumes from the active cell, a position and not a hit: it is always given and no edit makes it unusable, so a fresh search starts after the cursor | unimplemented |
| `FIND-004` | `POST` | The current match MUST be brought into view. | this spec section 4; `3-Toile/features/ambre-spec-toile-viewport.md`, the camera reach a recentre uses | Trame `ambre_trame::ui::view::view_tests::the_current_match_is_brought_into_view` -- an answer naming a cell off screen scrolls the grid to it; Toile `ambre_toile::ui::view::driver::view_tests::the_current_match_is_brought_into_view` -- the focus's bounds recentre the camera on a hit far outside it; Prose `ambre_prose::ui::tests::each_step_of_a_search_brings_its_match_into_view` -- each step, the wrap included, scrolls the page to its match | none | verified |
| `FIND-005` | `FAIL` | An emptied field MUST close the search: the highlight clears, and a later step finds no open search. | this spec section 3 | Toile `ambre_toile::logic::convergence_tests::find_ignores_non_text_elements_and_empty_query` -- the empty query answers with nothing; Trame `ambre_trame::ui::view::view_tests::an_empty_answer_clears_the_highlight` -- an answer with no match clears the highlight and leaves the cursor; Prose `ambre_prose::logic::find::tests::an_empty_query_clears_the_highlight` -- the empty query answers with no match and no current one; `::an_emptied_field_closes_the_search` -- a step or a replace after it is refused, as no search is open | none | verified |
| `FIND-001` | `FRAME` | A search MUST NOT change the document. | this spec section 2 | Toile `ambre_toile::logic::convergence_tests::find_matches_in_z_order_and_is_case_insensitive_by_default`; `::find_focus_wraps_after_from`; `::find_backward_steps_to_previous_hit_wrapping`; `::find_honors_match_case_and_whole_word`; `::find_ignores_non_text_elements_and_empty_query` -- each asserting no delta; Prose `ambre_prose::logic::find::tests::opening_walking_and_closing_write_nothing` -- the version vector reads back unchanged; Trame `ambre_trame::logic::tests::group6::find_next_matches_and_wraps` -- asserting no delta, and type-level: `find_step` takes `&self`, so it reaches no handle that writes the document's state | none | verified |

### 1.2 The panel

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `FIND-016` | `OBS` | In Trame and Toile, `Ctrl+F` MUST open the find panel on its query field, with no replacement field. | this spec section 4 | Trame `ambre_app::shell::find_panel::the_find_keys_open_step_both_ways_and_close` -- wasm tier, on a whole page, the field holding the focus; Toile `ambre_app::shell::find_panel::the_find_keys_of_the_board_open_step_both_ways_and_close` -- the chord read by the keymap of the page | none | verified |
| `FIND-017` | `OBS` | In Trame, `Ctrl+H` MUST open the find panel with its replacement field. | this spec section 4 | `ambre_app::shell::find_panel::the_replace_chord_opens_the_row_whose_buttons_rewrite` | none | verified |
| `FIND-018` | `OBS` | Enter in the query field MUST step forward, and `Shift+Enter` MUST step backward. | this spec section 4 | Trame `ambre_app::shell::find_panel::the_find_keys_open_step_both_ways_and_close` -- the cells reached, a wrap at each end included; Toile `ambre_app::shell::find_panel::the_find_keys_of_the_board_open_step_both_ways_and_close` -- the direction and the hit each step resumes from; Prose `ambre_app::shell::prose_find::the_find_keys_search_step_and_leave_the_match_selected` -- the rank of the match at each step; `ambre_chrome::find::state::tests::a_sheet_searches_at_the_step` | none | verified |
| `FIND-019` | `OBS` | Escape in the query field and the close button MUST close the panel and the search. | this spec section 4; `FIND-005` | Trame `ambre_app::shell::find_panel::the_find_keys_open_step_both_ways_and_close` -- by each way; Toile `ambre_app::shell::find_panel::the_find_keys_of_the_board_open_step_both_ways_and_close` -- the last search sent holds no query; Prose `ambre_app::shell::prose_find::the_find_keys_search_step_and_leave_the_match_selected` -- by Escape; `ambre_chrome::find::state::tests::a_closed_panel_forgets_its_query` | none | verified |
| `FIND-021` | `OBS` | In Prose and Trame, Replace MUST rewrite the current match, and Replace all MUST rewrite each match in scope. | this spec section 4; `FIND-011` | Trame `ambre_app::shell::find_panel::the_replace_chord_opens_the_row_whose_buttons_rewrite` -- each button pressed, the cells read back; Prose `ambre_app::shell::prose_find::the_replacement_rewrites_and_its_toast_undoes` -- each button, the text read back; `ambre_chrome::find::state::tests::a_replace_asks_only_over_a_match` -- no match, no ask | none | verified |
| `FIND-020` | `OBS` | In Prose, `Ctrl+F` MUST open the find panel, and `Ctrl+H` MUST open it with its replacement field. | this spec section 4 | `ambre_app::shell::prose_find::the_find_keys_search_step_and_leave_the_match_selected` -- wasm tier, on a whole page; `ambre_app::shell::prose_find::the_replacement_rewrites_and_its_toast_undoes`; `ambre_prose::tests::chrome_keys::both_find_chords_open_the_panel_from_the_page_and_from_a_field` -- wasm tier, the two chords over the two targets | none | verified |
| `FIND-022` | `OBS` | The find panel MUST offer no replacement to a reader. | this spec section 4; `CHROME-696` | `ambre_chrome::find::state::tests::a_reader_and_a_board_replace_nothing`; `ambre_app::shell::prose_find::a_reader_finds_and_replaces_nothing` -- wasm tier, the role taken away with the panel open | none | verified |
| `FIND-023` | `OBS` | In Prose and Toile, each change of the query MUST search from the first match. | this spec section 4; `FIND-015` | `ambre_chrome::find::state::tests::a_changed_query_is_searched_from_the_first_match` -- a refinement and an emptied field included; Prose `ambre_app::shell::prose_find::the_find_keys_search_step_and_leave_the_match_selected`; Toile `ambre_app::shell::find_panel::the_find_keys_of_the_board_open_step_both_ways_and_close` | none | verified |
| `FIND-024` | `OBS` | The find panel MUST say the rank of the current match among all, or that no match exists. | this spec section 4 | `ambre_chrome::find::state::tests::the_counter_ranks_the_match_or_says_there_is_none`; Trame `ambre_app::shell::find_panel::the_find_keys_open_step_both_ways_and_close`; Prose `ambre_app::shell::prose_find::the_find_keys_search_step_and_leave_the_match_selected`; Toile `ambre_app::shell::find_panel::the_find_keys_of_the_board_open_step_both_ways_and_close` | none | verified |
| `FIND-025` | `OBS` | At every width of the window, the find panel and each of its controls MUST stay inside the page area. | this spec section 4 | `ambre_app::shell::find_panel::the_panel_and_its_controls_stay_inside_the_page` -- wasm tier, under the shell stylesheet, at 320, 390 and 800 pixels | none | verified |
| `FIND-026` | `OBS` | On a phone, the canvas MUST start under the find panel. | this spec section 4 | `ambre_app::shell::find_panel::the_panel_and_its_controls_stay_inside_the_page` -- wasm tier, the canvas and the layer over it start where the panel ends, and at the top of the content on a wider window | none | verified |

### 1.3 Replace the active match

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `FIND-011` | `POST` | In Prose and Trame, a replace MUST rewrite the active match and then advance to the next. | this spec section 4 | Trame `ambre_trame::logic::tests::group6::replace_one_replaces_active_and_advances` -- over a matching active cell and a non-matching one; Prose `ambre_prose::logic::find::tests::replace_one_replaces_exactly_the_current_range` -- the second match rewritten and the next one current; `::replace_one_walks_past_the_text_it_wrote` -- a replacement that holds the query is walked past, and the walk wraps; Trame `ambre_app::shell::find_panel::the_replace_chord_opens_the_row_whose_buttons_rewrite` -- from the button | none | verified |
| `FIND-007` | `POST` | In Toile, a replace MUST rewrite the active match and then advance to the next. | this spec section 4 | not built | unbuilt -- lands with the `One find and replace` Story (`ambre-roadmap.md` E8). Toile has no replace at all | unimplemented |
| `FIND-012` | `FRAME` | In Prose and Trame, a replace MUST NOT change any text outside the active match. | this spec section 4 | Trame `ambre_trame::logic::tests::group6::replace_one_replaces_active_and_advances` -- on the assertion that reads the next match back as its old text after the rewrite; Prose `ambre_prose::logic::find::tests::replace_one_replaces_exactly_the_current_range` -- the two other matches read back unchanged | none | verified |
| `FIND-008` | `FRAME` | In Toile, a replace MUST NOT change any text outside the active match. | this spec section 4 | not built | unbuilt -- lands with the `One find and replace` Story (`ambre-roadmap.md` E8). Toile has no replace at all | unimplemented |

### 1.4 Replace every match in scope

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `FIND-013` | `POST` | In Prose and Trame, a replace-all MUST be a single undo item, whatever the match count. | this spec section 3; `ambre-spec-undo.md` | Trame `ambre_trame::logic::tests::group6::replace_all_rewrites_and_undoes_as_one_group`; `::replace_all_spans_sheets` -- the cross-sheet path, which writes through a different door; Prose `ambre_prose::logic::find::tests::a_replace_all_is_one_undo_item`; `::a_replace_all_while_suggesting_proposes_each_match_once` -- the same while suggesting | none | verified |
| `FIND-006` | `POST` | In Toile, a replace-all MUST be a single undo item, whatever the match count. | this spec section 3; `ambre-spec-undo.md` | not built | unbuilt -- lands with the `One find and replace` Story (`ambre-roadmap.md` E8). Toile has no replace at all | unimplemented |
| `FIND-014` | `FRAME` | In Prose and Trame, a replace-all MUST NOT change any text that no reported match covers. | this spec section 3; `2-Trame/features/ambre-spec-trame-find-replace.md` (`TRAME-UI-138`), the sheet-scope half | Trame `ambre_trame::logic::tests::group6::a_replace_all_leaves_every_unmatched_text_alone` -- the unmatched cells, an empty cell and the same word on a sheet outside the scope read back unchanged; Prose `ambre_prose::logic::find::tests::replace_all_replaces_every_match_and_nothing_else` | none | verified |
| `FIND-009` | `FRAME` | In Toile, a replace-all MUST NOT change any text that no reported match covers. | this spec section 3 | not built | unbuilt -- lands with the `One find and replace` Story (`ambre-roadmap.md` E8). Toile has no replace at all | unimplemented |

* **Budget.** none of its own: a search is one linear walk over the scope, and a replace lands
  under the batch row of `ambre-spec-budgets.md section 1`. The walk runs on every keystroke and no
  benchmark measures it.
* **Boundary.** none of its own: a search reads the document in the Logic thread and the query
  never leaves the client. A replace is a document write, and `ZK-001` seals every payload before
  it leaves.
* **Verification.** 21 `verified`, 5 `unimplemented`. The reach, the step, the reveal, the empty
  query and the read-only search hold in all three applications, and so does the one panel. The
  replace rows hold in Trame and Prose, and Toile has no replace to hold them. What is unbuilt
  besides is Trame's resume point, a cell position that no fresh search sets aside.

---

## 2. WHAT EACH USER SEES

A search touches no shared state, so a searcher's highlights reach no collaborator (`FIND-001`). Only
a replace writes, so this table is the replace's turn; each application adds its own scenarios in its
own document.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| searches for a word | edits any cell or element | unchanged by the search | Bob sees nothing of her search; her highlight may point at what no longer matches (`FIND-001`) | Toile `logic::convergence_tests::find_ignores_non_text_elements_and_empty_query` |
| replaces every match | types the old word into a place Alice already passed | the replacements, and Bob's new word | Alice's count says the scope is clean, and one old word is on screen | none -- the convergence property carries no replace, section 6 |
| presses undo after that replace-all | watches | the replacements taken back | the original words, in one step (`FIND-006`) | Trame `logic::tests::group6::replace_all_rewrites_and_undoes_as_one_group` |

---

## 3. MODEL

**Containers.** None of its own. A search writes nothing. A replace writes the text containers the
other features own, which is why one replace-all is one undo item rather than one per cell.

**Commands and events.** Each application names its own set (`ambre-bus`); the shape is one.

| Shape | Direction | Carries |
|---|---|---|
| `<App>Command::Find { query, from, backward }` | UI to Logic | the query with its options, or none for an emptied field; the match to resume from and the direction |
| `<App>Event::FindResult { hits, current }` | Logic to UI | every hit in the application's stable order, and the one to reveal |
| `<App>Command::Replace{One,All} { query, replacement }` | UI to Logic | the query with its options, and its replacement; text applications only |
| `<App>Event::ReplaceDone { replaced }` | Logic to UI | how many matches were rewritten |

**The query**, held by the panel and sent on the bus, never written to the document.
The *find text* is the query as typed, never empty (`FindText`). The *find options* are the
refinements a find applies to it. `FindText` is in `ambre-core` (`search.rs`), for the panel reads
it too. `FindQuery` is in `ambre-bus` (`app/find.rs`). The options are each application's:

```rust
// ambre_core::search
/// The query as typed, never empty. An emptied field sends no query.
pub struct FindText(String);

// ambre_bus::app::find
/// The query and its refinements. What "whole" means -- a whole cell, a whole
/// word -- is each application's, and the option set is theirs to widen.
pub struct FindQuery<O> { pub text: FindText, pub options: O }

// ambre_bus::app::<app>
/// Each application declares its own, and every one opens on the case.
pub struct FindOptions { pub case: CaseMatch, /* the application's own refinements */ }
// A command writes the query in full, with no alias: `find::FindQuery<FindOptions>`.
```

**Steps, when a query arrives.** The same walk everywhere; step 2 is the application's own order.

1. answer with nothing when the field is empty and no query came, which is how the panel clears
   its highlight and closes the search (`FIND-005`). Prose drops its open session, so a later step
   or replace answers `NoSearch`. Trame and Toile hold the rule because they keep no
   session. Each step carries the field, and an emptied field leaves nothing to step;
2. walk the whole scope in the application's stable order, and keep each text-bearing item that
   matches. Both sides fold to lower case unless the case option is set (`FIND-002`);
3. resolve the reveal target: the hit after the resume point, or the one before it when stepping
   backward, wrapping either way (`FIND-003`). With no usable resume point, the target is the first
   hit (`FIND-010`);
4. answer with the hits and the target, having written nothing (`FIND-001`).

**Steps, on a replace** (text applications only). `ReplaceOne` rewrites the active match's raw text
and advances to the next (`FIND-007`). `ReplaceAll` rewrites every hit in scope inside one undo
group and answers with the count (`FIND-006`). What one undo item is, is `ambre-spec-undo.md`.

**Code.** The panel is `ambre-chrome/src/find/`. Its state, its messages and its one `update` are in
`state.rs`, with no Leptos type, and `panel.rs` shows them. Each application declares in its own
`chrome/find.rs` what its panel offers, and the command each ask of the panel becomes. Its engine
holds the walk, the match and the rewrite, cited from its own find document.

---

## 4. SURFACE

| Trigger | Sends |
|---|---|
| `Ctrl+F` | opens the panel in find mode: the query field alone (`FIND-016`, `FIND-020`) |
| `Ctrl+H` | opens it in replace mode, where the application replaces: query, replacement, options (`FIND-017`, `FIND-020`) |
| the arrow before the query | shows or hides the replacement, where the application replaces and the user writes (`FIND-022`) |
| a change of the query or of an option | searches from the first match, in Prose and Toile (`FIND-023`) |
| `Enter` | resumes the search from the current match, forward, and reveals the elected one (`FIND-018`, `FIND-004`) |
| `Shift+Enter` | the same, backward (`FIND-018`, `FIND-003`) |
| Replace, Replace all | rewrites the active match then advances, or every match in scope (`FIND-021`, `FIND-011`, `FIND-013`); not in Toile (`FIND-006`, `FIND-007`) |
| `Escape`, or the close button | dismisses the panel and clears the highlight (`FIND-019`) |

**The panel is chrome** (`ambre-spec-chrome.md`), at the top right of the page, never painted on the
canvas. On a phone it takes the width of the window, at the top, clear of the keyboard. It is one
panel for the three applications, by a decision of the owner of 2026-12-26. It holds only the query,
the replacement and the options. The rank and the count come from the answer (`FIND-024`), so
nothing on the UI thread can disagree with the document. Which chord opens find is
`ambre-spec-commands.md`.

**A sheet searches at the step, and a page at each letter** (`FIND-023`). A search moves the active
cell of a sheet, and a cell that moves under each letter loses the place of the user. A page and a
board only scroll.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The scan runs in the Logic thread | scanning the UI cache | the cache holds one viewport, so a search there would find only what is already on screen, and a document is mostly past the edge of the screen. It bounds the search by the scroll position and says nothing |
| The panel holds no cursor and no hit list | the panel walking its own hit list against its own index | the Logic thread already tracks the origin and computes the hits, and a second copy of the index is the one that drifts under a merge or a wrap |
| An empty query is the clear signal | a separate clear command | the panel needs a way to say "no highlight" and the engine needs no second command for it |
| A search writes nothing | recording the session in the document | a search is one reader's attention. Sharing it gives every peer one reader's highlights, and puts a search in the undo history of everyone else |
| A replace-all is one undo item | one undo item per rewritten match | a replace over a thousand matches is one decision, and undoing it one match at a time is not an undo |
| One panel for the three applications | a panel in each | two existed and a third was due. They already disagreed on `Shift+Enter`, on the counter and on the options |
| Replace is the text applications' | one replace model for every application | replacing across a board's free-form elements rewrites bodies the user cannot all see, on a surface where a note is a drawing as much as a text. The cost is high and the gesture is rare, which is why Toile declines it (`3-Toile/features/ambre-spec-toile-find.md`) |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The one live shared session is unbuilt.** Each application runs its own Logic-thread walk. The
  `One find and replace` Story (`ambre-roadmap.md` E8) replaces the three with one match session and
  one live cursor. This document states the model they already share; which of each application's
  own rules survive that move is open until it lands.
* **A stale highlight.** The hit list is a snapshot. A local edit, or a remote one, can empty the
  target the highlight still points at, and no application invalidates it on a concurrent edit. It is
  the two-peer table's first row, and no rule covers it in any application.
* **The cost of a search is unruled.** The walk is linear in the item count and runs on every
  keystroke in Prose and Toile, undebounced in the engine. A five-letter word on a large document is
  therefore five full walks. No application caps the match count either.
* **The case fold and the whole-token match are undefined.** An ASCII fold, a Unicode one and a
  locale-aware one disagree on ordinary text. Which locale a fold would read is
  `ambre-spec-locale.md`'s, and which collation a tag selects is open there too. What "whole"
  bounds -- a cell, a word -- is each application's, and no rule pins either across the
  applications.

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| What text is searchable, per application | `2-Trame/features/ambre-spec-trame-find-replace.md`, `TRAME-UI-078`, `TRAME-UI-079`; `3-Toile/features/ambre-spec-toile-find.md`, `TOILE-082`; `4-Prose/features/ambre-spec-prose-find-replace.md`, `PROSE-FEAT-033` |
| The order the hits come back in | each application's find document -- row-major, paint order, document order |
| Whether the application replaces, and the scope | `2-Trame/features/ambre-spec-trame-find-replace.md`, `TRAME-UI-083`; `4-Prose/features/ambre-spec-prose-find-replace.md`, `PROSE-FEAT-036`; Toile declines it |
| The whole-match unit and the extra options | `2-Trame/features/ambre-spec-trame-find-replace.md`, `TRAME-UI-077` |
| How a match is revealed | each application's viewport or selection document |
| Which chord opens find and replace | `ambre-spec-commands.md` |
