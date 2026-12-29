# AMBRE -- FEATURE: TRACK CHANGES

**Type:** Vertical (feature)

> A reviewer edits without changing the document. What they type is marked as a suggested
> insertion, what they delete as a suggested deletion. The author accepts or rejects each change
> as one unit. A rejected suggestion leaves nothing behind.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The two Stories below are the two halves
of this feature: the suggestion converges under one, and it is painted under the other.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-082` | `INV` | A suggestion's identity MUST be stable for the document's lifetime: a partial accept, a reject or a remote delta MUST NOT change it. | this spec section 3 | `ambre_prose::logic::suggestions::tests::a_suggestion_keeps_its_identity_on_every_peer` | none | verified |
| `PROSE-FEAT-257` | `INV` | A suggestion MUST be a mark over the document's own text, never a second copy of the block it covers. | this spec section 3 | `ambre_prose::logic::suggestions::tests::a_suggestion_is_a_mark_over_the_text_itself` | none | verified |
| `PROSE-FEAT-258` | `INV` | A span MUST be able to carry a suggested insertion mark and a suggested deletion mark at once. | this spec section 3 | `ambre_prose::logic::suggestions::tests::deleting_another_peers_insertion_marks_it_rather_than_removing_it` | none | verified |
| `PROSE-FEAT-259` | `INV` | A suggestion that crossed a block boundary MUST be held as several marked spans sharing one identity. | this spec section 3 | `ambre_prose::logic::suggestions::tests::a_deletion_across_a_break_is_one_suggestion_and_one_accept` | none | verified |
| `PROSE-FEAT-260` | `INV` | The peer owning a marked span MUST be read from the annotation entry the mark points at, never inferred from where the span sits. | this spec section 3 | `ambre_prose::logic::suggestions::tests::deleting_another_peers_insertion_marks_it_rather_than_removing_it` | none | verified |
| `PROSE-FEAT-359` | `INV` | A suggestion entry MUST have an owner only when every write to its author fields resolves to the user they name. | this spec section 3; `AUTHOR-039` | `ambre_prose::logic::suggestions::tests::a_suggestion_rewritten_to_name_another_member_is_no_ones` -- an entry Mallory rewrote to name Alice lists no suggestion, and a delete of Alice over its text marks the text rather than take it out | none | verified |
| `PROSE-FEAT-261` | `INV` | The set of pending suggestions MUST be derived from the marks and the annotation entries, never stored beside them. | this spec section 3 | structural -- `ambre_prose::logic::document::suggest::pending` reads the marks and the entries, and no container holds a list; `ambre_prose::logic::suggestions::tests::an_undo_takes_back_the_whole_suggestion` | none | verified |
| `PROSE-FEAT-262` | `INV` | Every edit intercepted while suggesting MUST carry the intercepting peer's current identity. | this spec section 3 | `ambre_prose::logic::suggestions::tests::typed_text_becomes_a_suggested_insertion_by_its_author`; `ambre_prose::logic::suggestions::tests::a_session_with_no_user_cannot_suggest` | none | verified |
| `PROSE-FEAT-011` | `CONC` | Track changes MUST converge under concurrent accept and reject of the same suggestion: one outcome, never a half-applied edit. | this spec section 3 | `ambre_prose::logic::suggestions::tests::a_concurrent_accept_and_reject_converge_on_one_outcome` | none | verified |
| `PROSE-UI-051` | `OBS` | A suggested insertion and a suggested deletion MUST be distinguishable in the text itself, not by an affordance the reader has to open. | this spec section 4 | `ambre_prose::ui::paint::tests::an_insertion_is_underlined_and_a_deletion_struck_through` | none | verified |
| `PROSE-UI-148` | `OBS` | A hover over a suggestion MUST show the accept and reject affordance on that suggestion, and on no other. | this spec section 4 | `ambre_prose::ui::annotate::tests::a_hover_names_the_suggestion_under_the_pointer_and_no_other` -- the one suggestion the view publishes; `::a_suggestion_that_leaves_the_list_takes_its_popover_along`; structural -- `crates/ambre-prose/src/chrome/annotations.rs` draws the popover from that one signal alone; `ambre_prose::tests::chrome_ui::the_popover_sits_over_the_hovered_suggestion_alone` -- wasm tier: one popover, over the hovered rectangle, moved by a new hover and gone with none; `ambre_app::shell::prose_suggest::the_pointer_over_a_suggestion_offers_to_accept_or_reject_it` | none | verified |
| `PROSE-UI-272` | `OBS` | With no pointer over a suggestion, a caret before a character of a suggestion MUST show the accept and reject affordance on that suggestion. | this spec section 4; `CHROME-183` | `ambre_prose::ui::annotate::tests::the_caret_in_a_suggestion_raises_its_popover_with_no_hover` -- every offset inside, none before or at the end, the pointer still first; structural -- `crates/ambre-app/src/host/prose/view.rs` publishes the popover after each input the view takes, so a key or a tap that moves the caret raises it; `ambre_app::shell::prose_suggest::the_caret_in_a_suggestion_offers_to_accept_or_reject_it` | none | verified |
| `PROSE-UI-273` | `OBS` | With the caret in a suggestion, the context panel and the command palette MUST each accept and reject that suggestion. | this spec section 4; `CHROME-164`; `CHROME-183` | `ambre_prose::tests::chrome_panel::the_caret_in_a_suggestion_shows_its_accept_and_reject_in_the_panel` -- wasm tier: the section shows and leaves with the caret, each button in the tab order hands its intent; `ambre_prose::ui::annotate::tests::the_review_commands_rule_on_the_suggestion_at_the_caret` -- the two commands the palette lists hand the same intents, and nothing with no suggestion; `ambre_app::shell::prose_suggest::the_caret_in_a_suggestion_offers_to_accept_or_reject_it` | none | verified |
| `PROSE-UI-275` | `OBS` | While suggestion mode is on, the view MUST show it outside the context panel, which the user can fold. | this spec section 4 | `ambre_prose::tests::chrome_panel::the_mode_chip_reads_editing_or_suggesting` -- wasm tier, the chip of the status bar in a live region in both modes, pressed while suggesting; `ambre_prose::tests::chrome_panel::the_suggestion_mode_leaves_the_panel_for_the_chip_the_chord_and_the_palette` -- no control of the panel holds the mode | none | verified |
| `PROSE-UI-276` | `INV` | Whatever is selected, the suggestion-mode command MUST be reachable from a chord and the command palette. | this spec section 4; `CHROME-165`; `CHROME-183` | `ambre_prose::ui::commands::tests::the_suggestion_mode_command_is_declared_once_and_its_chord_resolves_to_it` -- the chord; `ambre_app::shell::app_root::root::tests::the_palette_is_fed_the_whole_declared_table` -- the palette lists the command | none | verified |
| `PROSE-UI-332` | `INV` | Whatever is selected, the suggestion-mode command MUST be reachable from the mode chip of the status bar, a chord and the command palette. | this spec section 4; `CHROME-165`; `CHROME-183` | `ambre_prose::tests::chrome_panel::the_suggestion_mode_leaves_the_panel_for_the_chip_the_chord_and_the_palette` -- wasm tier, over the page, a caret and a selection, the chip, the chord and the palette each hand the toggle; `ambre_prose::ui::commands::tests::the_suggestion_mode_command_is_declared_once_and_its_chord_resolves_to_it` -- `Ctrl+Alt+Shift+Z` resolves to the command alone; `ambre_app::shell::prose_suggest::each_way_in_turns_the_mode_on_then_off` | none | verified |
| `PROSE-UI-329` | `OBS` | The status bar MUST show the mode chip in both modes, reading `Editing` or `Suggesting`. | this spec section 4; `PROSE-UI-275` | `ambre_prose::tests::chrome_panel::the_mode_chip_reads_editing_or_suggesting` -- wasm tier, `Editing`, then `Suggesting` pressed, then `Editing` again; `ambre_app::shell::prose_suggest::each_way_in_turns_the_mode_on_then_off` | none | verified |
| `PROSE-UI-052` | `INV` | The accept and reject affordance MUST be DOM chrome, not a canvas overlay. | this spec section 4; `ambre-spec-ui.md section 2` | structural -- `crates/ambre-prose/src/chrome/annotations.rs` renders the two buttons as Leptos elements, and the Prose painter holds no button to draw; `ambre_prose::ui::annotate::tests::each_intent_becomes_its_command_and_a_focus_scrolls` -- what each button sends; `ambre_prose::tests::chrome_ui::each_popover_button_hands_its_intent_to_the_view` -- wasm tier: a click on each button writes its intent, naming the hovered suggestion | none | verified |

### 1.2 Turn suggestion mode on or off

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-263` | `POST` | With suggestion mode on, every subsequent edit MUST be intercepted and recorded as a suggestion. | this spec section 3 | `ambre_prose::logic::suggestions::tests::typed_text_becomes_a_suggested_insertion_by_its_author`; `ambre_app::shell::prose_suggest::each_way_in_turns_the_mode_on_then_off` | none | verified |
| `PROSE-FEAT-264` | `POST` | With suggestion mode off, every subsequent edit MUST reach the text directly, carrying no mark. | this spec section 3 | `ambre_prose::logic::suggestions::tests::turning_the_mode_off_leaves_the_pending_ones_and_marks_nothing_new`; `ambre_app::shell::prose_suggest::each_way_in_turns_the_mode_on_then_off` | none | verified |
| `PROSE-FEAT-304` | `POST` | With suggestion mode off, text typed inside a suggestion MUST join no suggestion. | this spec section 3 | `ambre_prose::logic::suggestions::tests::plain_typing_inside_a_suggestion_joins_none` | none | verified |
| `PROSE-FEAT-089` | `FRAME` | Turning suggestion mode on or off MUST leave every pending suggestion untouched: the command MUST NOT apply or cancel any of them. | this spec section 3 | `ambre_prose::logic::suggestions::tests::turning_the_mode_off_leaves_the_pending_ones_and_marks_nothing_new` | none | verified |
| `PROSE-FEAT-300` | `POST` | With suggestion mode on, a command other than typing, deleting, a replacement of the search, a comment, a suggestion command or the history MUST be refused, never applied unrecorded. | this spec section 3 | `ambre_prose::logic::suggestions::tests::a_structure_command_is_refused_while_suggesting`; `ambre_prose::ui::caret_table_tests::tab_past_the_last_cell_adds_no_row_while_suggesting` | none | verified |
| `PROSE-FEAT-301` | `POST` | A split, a join, a block command or a format change made while suggesting MUST be recorded as a suggestion the author accepts or rejects. | this spec section 6 | not built | unbuilt -- lands with the `Suggestions beyond typing` Story (`ambre-roadmap.md` E5) | unimplemented |
| `PROSE-UI-274` | `POST` | The suggestion-mode command MUST turn suggestion mode on when it is off, and off when it is on. | this spec section 4; `PROSE-FEAT-089` | `ambre_prose::ui::input_tests::the_suggestion_mode_command_turns_the_mode_on_then_off` -- the intent the command hands, through the view, to the Logic thread and back, twice | none | verified |
| `PROSE-UI-730` | `POST` | While suggesting, Backspace MUST leave the caret before the text it marked, and Delete after it. | this spec section 4; `PROSE-FEAT-088` | `ambre_prose::ui::input_tests::suggest::backspace_goes_on_through_the_text_it_marks`; `::delete_goes_on_through_the_text_it_marks`; `::backspace_over_a_selection_stops_before_it`; `::backspace_goes_from_its_own_letters_to_the_old_ones`; `::backspace_goes_over_the_letters_another_member_marked`; `::text_a_peer_types_at_the_caret_goes_before_it`; `::backspace_goes_on_from_one_page_to_the_page_before`; `ambre_app::shell::prose_suggest::backspace_marks_the_text_and_takes_out_a_suggested_letter` | none | verified |
| `PROSE-UI-742` | `POST` | While suggesting, the deletion of a word MUST leave the caret past the whole word, marked letters included. | this spec section 4; `PROSE-UI-740`; `PROSE-UI-730` | `ambre_prose::ui::input_tests::suggest::ctrl_marks_one_word_after_the_other`; `::ctrl_takes_out_its_own_letters_and_marks_the_old_ones`; `::ctrl_goes_over_the_letters_another_member_marked`; `::text_a_peer_types_while_a_word_is_marked_goes_before_the_caret` | none | verified |

### 1.3 Type while suggesting

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-265` | `POST` | Text typed while suggesting MUST be marked as a suggested insertion. | this spec section 3 | `ambre_prose::logic::suggestions::tests::typed_text_becomes_a_suggested_insertion_by_its_author`; `ambre_app::shell::prose_suggest::each_way_in_turns_the_mode_on_then_off` | none | verified |
| `PROSE-FEAT-085` | `POST` | Consecutive edits by one peer MUST share an identity while they stay adjacent and inside the merge window. | this spec section 3 | not built | unbuilt -- lands with the `Suggestions beyond typing` Story (`ambre-roadmap.md` E5) | unimplemented |
| `PROSE-FEAT-086` | `POST` | A caret move to a non-adjacent position MUST start a new identity. | this spec section 3 | `ambre_prose::logic::suggestions::tests::a_keystroke_away_from_the_burst_starts_a_new_suggestion` | none | verified |
| `PROSE-FEAT-266` | `FRAME` | Typing while suggesting MUST NOT alter the marks of any other identity, nor the text outside the range it inserted. | this spec section 3 | `ambre_prose::logic::suggestions::tests::typing_inside_another_suggestion_leaves_its_span_alone` | none | verified |
| `PROSE-FEAT-302` | `POST` | An undo after an intercepted edit MUST take back its text, its mark and its entry together. | this spec section 3 | `ambre_prose::logic::suggestions::tests::an_undo_takes_back_the_whole_suggestion` | none | verified |

### 1.4 Delete while suggesting

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-267` | `POST` | A delete range MUST be cut into maximal segments by what covers each one before any text is touched. | this spec section 3 | `ambre_prose::logic::suggestions::tests::a_delete_removes_its_own_suggestion_and_marks_the_rest` | none | verified |
| `PROSE-FEAT-087` | `POST` | Deleting text covered by the caller's own pending insertion MUST remove that text outright. | this spec section 3 | `ambre_prose::logic::suggestions::tests::a_delete_removes_its_own_suggestion_and_marks_the_rest`; `ambre_app::shell::prose_suggest::backspace_marks_the_text_and_takes_out_a_suggested_letter`; `ambre_prose::ui::input_tests::suggest::backspace_goes_from_its_own_letters_to_the_old_ones` | none | verified |
| `PROSE-FEAT-088` | `POST` | Deleting any other text while suggesting MUST mark it rather than remove it. | this spec section 3 | `ambre_prose::logic::suggestions::tests::a_delete_removes_its_own_suggestion_and_marks_the_rest`; `ambre_prose::logic::suggestions::tests::backspaces_in_a_row_are_one_deletion`; `ambre_app::shell::prose_suggest::backspace_marks_the_text_and_takes_out_a_suggested_letter` | none | verified |
| `PROSE-FEAT-268` | `FRAME` | Deleting while suggesting MUST NOT remove or alter a mark another peer owns. | this spec section 3 | `ambre_prose::logic::suggestions::tests::a_delete_never_takes_over_another_peers_deletion`; `ambre_prose::ui::input_tests::suggest::backspace_goes_over_the_letters_another_member_marked` | none | verified |

### 1.5 Accept a suggestion

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-269` | `POST` | Accepting a suggested insertion MUST strip the mark and leave the text it covered in place. | this spec section 3 | `ambre_prose::logic::suggestions::tests::each_outcome_is_the_recorded_change_and_idempotent`; `ambre_app::shell::prose_suggest::the_pointer_over_a_suggestion_offers_to_accept_or_reject_it` | none | verified |
| `PROSE-FEAT-270` | `POST` | Accepting a suggested deletion MUST remove the text the mark covers. | this spec section 3 | `ambre_prose::logic::suggestions::tests::each_outcome_is_the_recorded_change_and_idempotent` | none | verified |
| `PROSE-FEAT-010` | `POST` | Accepting a suggestion MUST apply exactly the recorded change; it MUST NOT re-derive it from the current text. | this spec section 3 | `ambre_prose::logic::suggestions::tests::each_outcome_is_the_recorded_change_and_idempotent`; `ambre_prose::logic::suggestions::tests::accepting_everything_is_the_edits_made_plainly` | none | verified |
| `PROSE-FEAT-083` | `POST` | Accepting a suggestion MUST act on every span carrying the identity, whatever the number of blocks it crosses. | this spec section 3 | `ambre_prose::logic::suggestions::tests::a_deletion_across_a_break_is_one_suggestion_and_one_accept` | none | verified |
| `PROSE-FEAT-084` | `POST` | Accepting a suggestion MUST be idempotent. | this spec section 3 | `ambre_prose::logic::suggestions::tests::each_outcome_is_the_recorded_change_and_idempotent` | none | verified |
| `PROSE-FEAT-271` | `FRAME` | Accepting a suggestion MUST NOT touch a span any other identity carries. | this spec section 3 | `ambre_prose::logic::suggestions::tests::resolving_one_suggestion_leaves_the_other_one_its_span` | none | verified |
| `PROSE-FEAT-303` | `POST` | A span carrying a suggested insertion and a suggested deletion MUST lose its text when the insertion is rejected or the deletion accepted. | this spec section 3 | `ambre_prose::logic::suggestions::tests::a_span_under_both_marks_goes_when_either_side_removes_it` | none | verified |

### 1.6 Reject a suggestion

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-004` | `POST` | A rejected suggestion MUST be removed from the CRDT, leaving no trace in the final document. | this spec section 3 | `ambre_prose::logic::suggestions::tests::each_outcome_is_the_recorded_change_and_idempotent`; `ambre_app::shell::prose_suggest::the_pointer_over_a_suggestion_offers_to_accept_or_reject_it` | none | verified |
| `PROSE-FEAT-272` | `POST` | Rejecting a suggested deletion MUST strip the mark and leave the text it covered in place. | this spec section 3 | `ambre_prose::logic::suggestions::tests::rejecting_a_deletion_across_a_break_keeps_every_span` | none | verified |
| `PROSE-FEAT-273` | `POST` | Rejecting a suggestion MUST act on every span carrying the identity, whatever the number of blocks it crosses. | this spec section 3 | `ambre_prose::logic::suggestions::tests::rejecting_a_deletion_across_a_break_keeps_every_span` | none | verified |
| `PROSE-FEAT-274` | `POST` | Rejecting a suggestion MUST be idempotent. | this spec section 3 | `ambre_prose::logic::suggestions::tests::each_outcome_is_the_recorded_change_and_idempotent` | none | verified |
| `PROSE-FEAT-275` | `FRAME` | Rejecting a suggestion MUST NOT touch a span any other identity carries. | this spec section 3 | `ambre_prose::logic::suggestions::tests::resolving_one_suggestion_leaves_the_other_one_its_span` | none | verified |

### 1.7 Accept or reject every pending suggestion

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-276` | `POST` | Accept-all and reject-all MUST resolve every pending identity exactly as the per-suggestion command would resolve it. | this spec section 3 | `ambre_prose::logic::suggestions::tests::resolving_all_is_each_resolved_alone`; `ambre_app::shell::prose_review::one_press_decides_every_change` | none | verified |
| `PROSE-FEAT-277` | `FRAME` | Accept-all and reject-all MUST NOT touch text no pending suggestion covers. | this spec section 3 | `ambre_prose::logic::suggestions::tests::resolving_all_is_each_resolved_alone` | none | verified |

* **Budget.** two rows of `ambre-spec-budgets.md section 1`. The command interception is under
  100 us, because it sits on the path of every mutation while suggesting is on. Accept-all over
  a hundred suggestions is under 5 ms.
* **Boundary.** none of its own: a suggestion is a mark and an annotation entry in the document.
  `ZK-001` seals every payload before it leaves the client.
* **Verification.** 48 `verified`, 2 `unimplemented`. `PROSE-FEAT-085` names a merge window resting
  on an undo interval no document defines. `PROSE-FEAT-301` is the structure a reviewer cannot
  suggest yet. Both land with the `Suggestions beyond typing` Story (`ambre-roadmap.md` E5).

  `PROSE-FEAT-010` is also held by a property: any run of typing and deleting, then an accept-all,
  leaves the text the same edits made plainly would.

---

## 2. WHAT EACH USER SEES

Two peers over one set of suggestions. The last column names the test, or the row a painted state
waits on.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| suggests a sentence | -- | the sentence, marked as an insertion | the sentence in the insertion style on both screens | `ambre_prose::logic::suggestions::tests::typed_text_becomes_a_suggested_insertion_by_its_author`; `ambre_prose::ui::paint::tests::an_insertion_is_underlined_and_a_deletion_struck_through` |
| suggests deleting a paragraph | -- | the paragraph, marked as a deletion | the paragraph struck through, and still there | `ambre_prose::logic::suggestions::tests::a_delete_removes_its_own_suggestion_and_marks_the_rest`; `ambre_prose::ui::paint::tests::an_insertion_is_underlined_and_a_deletion_struck_through` |
| accepts a suggestion | rejects the same one | the removal: a rejected insertion or an accepted deletion | the same document on both screens, never half of the change | `ambre_prose::logic::suggestions::tests::a_concurrent_accept_and_reject_converge_on_one_outcome` |
| rejects her own suggested insertion | -- | nothing of it | the text gone on both screens, and no mark left | `ambre_prose::logic::suggestions::tests::each_outcome_is_the_recorded_change_and_idempotent` |
| suggests across a paragraph break | accepts it | both halves applied | one change, not two, on both screens | `ambre_prose::logic::suggestions::tests::a_deletion_across_a_break_is_one_suggestion_and_one_accept` |
| accepts a suggestion | accepts the same one | one applied change | the same document on both screens | `ambre_prose::logic::suggestions::tests::each_outcome_is_the_recorded_change_and_idempotent` |
| deletes text she suggested a moment ago | -- | nothing of that text | the text simply gone, with no strike-through | `ambre_prose::logic::suggestions::tests::a_delete_removes_its_own_suggestion_and_marks_the_rest` |
| turns suggestion mode off with changes pending | -- | every pending suggestion | the suggestions still marked, still acceptable | `ambre_prose::logic::suggestions::tests::turning_the_mode_off_leaves_the_pending_ones_and_marks_nothing_new` |

---

## 3. MODEL

**Containers.** A mark of the suggestion's own key carries its identity on the text: `si:{id}` for
a suggested insertion, `sd:{id}` for a suggested deletion. One key per suggestion, as a comment
has, so two suggestions over one character never share a value. One annotation entry carries the
kind, the author's name and `Id<User>`. Both are declared in `ambre-spec-prose-schema.md section 3`.
An entry another member rewrote has no owner (`PROSE-FEAT-359`, `AUTHOR-039`).

**The text is never two documents.** A suggestion is the real text plus a mark. A suggested
insertion is already in the block, and a suggested deletion is still in it. That is what makes the
four outcomes cheap, and each one is idempotent (`PROSE-FEAT-084`) and reads the record rather than
the current text (`PROSE-FEAT-010`).

| | Accept | Reject |
|---|---|---|
| a suggested insertion | strip the mark, the text stays | remove the text, and the mark with it |
| a suggested deletion | remove the covered text | strip the mark, the text stays |

**Grouping, and what a unit is.** An identity groups the marks that accept and reject together. The
grouping is **per authoring burst**. The session reuses one identity while consecutive edits of
one kind touch the burst's span in the same block. An edit elsewhere starts a new one
(`PROSE-FEAT-086`), and so does a toggle of the mode. The unit the reviewer accepts is then "the
sentence I just typed", rather than one character or a whole session.

The merge window is not built, so an idle gap does not yet close a burst (`PROSE-FEAT-085`).

**A delete is classified before it is applied.** While suggesting, a delete range is cut into
maximal segments by what covers each one, and the two kinds are treated in opposite ways:

| Segment | Treatment |
|---|---|
| covered by a pending insertion this peer owns | the text is removed outright (`PROSE-FEAT-087`) |
| original text, or a suggestion any other peer owns | the text is marked as a suggested deletion (`PROSE-FEAT-088`) |

Ownership is read from the entry the mark points at, by `Id<User>`. A segment already proposed for
deletion is left as it is (`PROSE-FEAT-268`). Text typed inside another suggestion takes none of
its marks, so no other identity grows (`PROSE-FEAT-266`). Plain typing strips them too
(`PROSE-FEAT-304`). No block is joined or removed while
suggesting: the text stays until someone accepts.

**One suggestion, several spans.** A change that crossed a block boundary is stored as several
marked spans sharing one identity. Accept and reject collect all of them and act atomically
(`PROSE-FEAT-083`).

**A replacement of the search is one suggestion of two kinds** (`PROSE-FEAT-492`). The kind belongs
to the span, and one verdict settles both halves.

**Turning the mode off decides nothing about what is pending.** The flag stops *new* edits from
being intercepted, and nothing else (`PROSE-FEAT-089`). It is session state, never shared. A
session with no user cannot turn it on, since an edit it made would name no author.

**What suggestion mode refuses.** Typing, deleting and a replacement of the search alone are
intercepted. Reading, moving, the
comments, the suggestion commands and the history pass as they are. Every structure and format
command is refused (`PROSE-FEAT-300`), and so is an edit in a header or a footer.

**One edit, one commit.** The text, its mark and a new entry commit together, so an undo takes all
three back (`PROSE-FEAT-302`).

**A span under both marks.** A peer deleting another's pending insertion leaves both marks on it.
Its text goes when the insertion is rejected or the deletion accepted (`PROSE-FEAT-303`). An
accept racing a reject of one suggestion therefore converges on the removal (`PROSE-FEAT-011`).

**The commands** (`ambre_prose::message`, declared in `features/ambre-spec-prose-engine.md section 3`):

| Shape | Behaviour |
|---|---|
| `EnableTrackChanges { enabled }` | intercepts new edits, or stops intercepting them |
| `Suggestion(Accept { suggestion_id })` | applies every span of that identity |
| `Suggestion(Reject { suggestion_id })` | cancels every span of that identity |
| `Suggestion(AcceptAll)` | applies every pending suggestion |
| `Suggestion(RejectAll)` | cancels every pending suggestion |

**What the view is given.** `SuggestionsUpdated` carries the mode flag and every pending
suggestion, derived each time (`PROSE-FEAT-261`). The suggestion commands and the word-count pause
answer it, never a keystroke.

**Code:** `crates/ambre-prose/src/logic/document/suggest.rs` reads the suggestions off the document.
`crates/ambre-prose/src/logic/suggestions.rs` holds the interception and the five commands.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the mode chip of the status bar, `Ctrl+Alt+Shift+Z`, or the palette | new edits become suggestions, or stop being them (`PROSE-UI-332`) |
| typing while suggesting | a suggested insertion at the caret (`PROSE-FEAT-265`) |
| deleting while suggesting | a suggested deletion, or a plain delete over this peer's own pending insertion (`PROSE-FEAT-088`, `PROSE-FEAT-087`, `PROSE-UI-730`) |
| a hover over a suggestion | the accept and reject affordance, on that suggestion (`PROSE-UI-148`) |
| the caret before a character of a suggestion, with no hover | the same affordance, on that suggestion, and a suggestion section in the context panel (`PROSE-UI-272`, `PROSE-UI-273`) |
| the accept or reject command of the palette | that suggestion at the caret applied or cancelled (`PROSE-UI-273`) |
| the accept control | that suggestion applied, whatever its span count (`PROSE-FEAT-269`) |
| the reject control | that suggestion cancelled, leaving nothing (`PROSE-FEAT-004`) |
| the accept-all and reject-all controls | every pending suggestion at once (`PROSE-FEAT-276`) |

The two states are read in the text itself and not from an affordance (`PROSE-UI-051`). A suggested
insertion is underlined on a light ground, and a suggested deletion is struck through on one. Both
use theme colours the palette owns
(`features/ambre-spec-prose-page-rendering.md section 3`). Those are canvas content, painted in the
page pass. The accept and reject affordance is a DOM Leptos popover, transform-synced to the hovered
suggestion through a signal the view raises (`PROSE-UI-052`).

**The mode is reached and shown.** One command turns the mode on or off (`PROSE-UI-274`). The mode
chip of the status bar reads `Editing` or `Suggesting` and turns it, and a chord and the palette
reach it (`PROSE-UI-332`, `PROSE-UI-329`). No control of the context panel holds the mode
(`PROSE-UI-321`). The status bar shows the state of the whole document, and the panel shows the
selection.

The chord is `Ctrl+Alt+Shift+Z`, as in Google Docs, where `Ctrl+Shift+E` centres a paragraph.

**No hover is needed.** A hover is a pointer's alone, so a key or a tap reaches a suggestion through
the caret. The popover sits on the suggestion at the caret when no pointer is over one
(`PROSE-UI-272`). A caret at the end of a suggestion names none, so a reviewer who types sees no
popover. The context panel shows a suggestion section with the two commands, and the command
palette lists them (`PROSE-UI-273`). Both act on the suggestion at the caret, through the intent the
popover sends.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A suggestion is a mark on the real text | a fork of the document per reviewer | its memory is the document size times the number of suggestions, and merging it back is a second convergence problem. The text a reviewer types has to merge with everything else being typed, so it belongs in the same sequence; a mark on it costs one attribute per span, and accept and reject become a strip or a delete rather than a replay |
| Two marks, not one with a kind | one mark carrying the kind in its value | it cannot hold a suggested deletion of a suggested insertion. An insertion and a deletion are opposite operations on the same range, a reader has to tell them apart before doing anything, and only two keys make the overlap representable |
| The unit is an authoring burst | one identity per keystroke | it makes a sentence forty decisions. One character is too small to judge, and the reviewer thinks in sentences, which adjacency plus a time window reproduces with no gesture to learn (`PROSE-FEAT-085`) |
| The unit is an authoring burst | one identity per session | it makes a typo and a rewrite one decision, which is too large to reject |
| A delete is classified by ownership | marking every delete | it leaves the reviewer's own typos on the screen until the author rules on them, and it creates a suggested deletion of a suggested insertion, a pair with no meaning. Deleting text nobody has accepted yet is a reviewer correcting themselves (`PROSE-FEAT-087`) |
| Accept and reject act on the whole identity | acting per span | it makes the block count visible to the reviewer and lets an accept stop halfway, leaving a document where half a sentence moved. A change that crossed a paragraph break is one change to the person who made it and to the person judging it (`PROSE-FEAT-083`) |
| Both are idempotent | a guard that refuses the second accept | it needs the two peers to agree on which one was first. Two peers may accept the same suggestion at the same moment and a delta may arrive twice, and idempotence converges both with no ordering rule at all (`PROSE-FEAT-084`, `PROSE-FEAT-011`) |
| A rejected suggestion leaves nothing | tombstoning the rejection | it keeps the reviewer's text in the document for good, so the version nobody approved stays readable in the file, which is the opposite of what rejecting is for (`PROSE-FEAT-004`) |
| Turning the mode off resolves nothing | flushing the pending set on the flag | it makes one toggle either an approval of changes nobody ruled on or a deletion of everyone's review. The flag is about what happens next, and the pending suggestions are work someone did (`PROSE-FEAT-089`) |
| The styles are in the text, the buttons are in the DOM | a gutter bar per changed line | it says a line changed and never which words, while a reader scanning a page must see the proposed words without hovering anything, which is why the two states are typographic |
| The styles are in the text, the buttons are in the DOM | canvas buttons | they reimplement focus and labelling. In the DOM they are two controls on one hovered span, which the browser positions, focuses and labels for free (`PROSE-UI-051`, `PROSE-UI-052`) |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The merge window is set from an interval no document defines.** The grouping window is stated as
  two seconds, "aligned with the undo merge interval", and
  `features/ambre-spec-prose-undo.md section 5` records that the undo interval is undefined.
  `PROSE-FEAT-085` waits on it.
* **Structure is refused, not suggested.** A reviewer cannot propose a paragraph break, a heading
  or a bold word. `PROSE-FEAT-301` records it as a suggestion; it needs a mark over structure that
  the text does not carry today.
* **Nothing rules on who may accept.** Any collaborator may accept or reject any suggestion,
  including their own, and no rule says whether that is intended.
* **A Backspace then a Delete, both pressed before any answer, mark two letters.** The same keys
  pressed slowly mark one. The second key leaves the view before the answer to the first one says
  where the caret stands. `PROSE-UI-730` holds for a run of either key.
