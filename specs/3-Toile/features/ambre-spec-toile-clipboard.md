# AMBRE -- FEATURE: CLIPBOARD AND DUPLICATE

**Type:** Vertical (feature)

> A user copies a selection and pastes it, on this board or another, in this tab or another. What
> comes back is the same drawing with new identities, so pasting onto the source is safe.

A copy carries the selection whole: the arrows inside it, the grouping inside it, and nothing that
would point outside it.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The transport half is
`ambre-spec-clipboard.md`, shared with the other applications and not restated here.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-069` | `INV` | A copied payload MUST carry no identity of the board it came from: every element, every arrow end and every membership MUST be named by its rank in the payload alone. | this spec section 3 | `ambre_toile::logic::convergence_tests::paste_reproduces_selection_on_a_separate_board` -- it pastes into a board that has never seen the source, where an identity the payload carried would resolve to nothing. The round-trip test this row also cited holds the row below | none | verified |
| `TOILE-130` | `IO` | A payload written to the clipboard and read back MUST be the payload that was written. | this spec section 3; `ambre-spec-clipboard.md` | `ambre_toile::logic::convergence_tests::clipboard_payload_postcard_roundtrips` -- it compares the decoded payload with the encoded one, which is what a round trip holds rather than the identity rule above. The payload it drives carries neither a membership nor an arrow, so two of the four parts cross no encoder | none | verified |
| `TOILE-355` | `INV` | The private bytes MUST win over the page and the text, and a text MUST win over a picture beside it. | this spec section 4; `UI-THREAD-081` | `ambre_toile::ui::paste::tests::the_private_bytes_of_a_board_win`; `ambre_toile::ui::paste::tests::the_bytes_of_another_application_leave_the_page` -- the bytes of a sheet do not read as an empty board; `ambre_toile::ui::view::driver::view_tests::paste::a_page_leaves_with_its_text`; `ambre_toile::logic::state::foreign_paste::tests::a_range_of_a_sheet_lands_its_text_and_no_picture`; `ambre_belt::toile::tests::paste::a_page_and_a_range_of_a_sheet_each_land_as_one_note` | none | verified |
| `TOILE-357` | `INV` | A paste MUST NOT fetch an address a page names. | this spec section 4; `ambre-spec-zero-knowledge.md` | `ambre_toile::logic::state::foreign_paste::tests::a_remote_picture_asks_for_nothing`; `ambre_belt::toile::tests::paste::a_page_and_a_range_of_a_sheet_each_land_as_one_note` -- browser tier, the page requests no remote picture | none | verified |
| `TOILE-UI-532` | `OBS` | Right after a paste that can split, the split MUST lead the context bar with its label, and the quick sheet of a phone. | this spec section 4; `CHROME-338`; `CHROME-474` | `ambre_toile::ui::view::driver::view_tests::paste::the_split_leads_the_bar_right_after_the_paste`; `ambre_toile::tests::chrome_paste::the_split_leads_the_bar_with_its_label`; `ambre_toile::tests::chrome_paste::the_split_leads_the_quick_sheet` -- wasm tier; `ambre_belt::toile::tests::paste::the_bar_after_a_paste_splits_the_note` -- browser tier | none | verified |
| `TOILE-UI-530` | `INV` | The split MUST leave the lead of that bar at the next change of the board or of the selection. | this spec section 4 | `ambre_toile::ui::paste::tests::the_moment_after_a_paste_ends_at_the_next_action`; `ambre_toile::ui::view::driver::view_tests::paste::the_moment_after_a_paste_ends_at_the_next_change` | none | verified |

### 1.2 Copy a selection

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-068` | `POST` | A copy MUST read the whole selection, not the part on screen. | this spec section 3 | structural -- the copy runs on the Logic thread over the element maps, and that thread holds no viewport, so nothing exists to cull against. The neighbouring test this row cited walks the aggregates instead (`features/ambre-spec-toile-status-bar.md`) | none | verified |
| `TOILE-131` | `POST` | A copied group MUST carry its members, however deep the grouping goes. | this spec section 3 | `ambre_toile::logic::convergence_tests::duplicate_a_group_is_one_undo_item` -- on the element count: one copied id lands three elements, so the subtree walk is driven. It is the half `TOILE-071` was carrying, and the half a count can hold | none | verified |
| `TOILE-132` | `POST` | A copied frame MUST carry its members. | this spec section 3; `research/ambre-toile-open-choices-study.md` section 2 | not built | unbuilt -- lands with the `Toile takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TOILE-133` | `POST` | A payload MUST carry the box of what was copied, so a paste knows where the selection sat. | this spec section 3 | `ambre_toile::logic::convergence_tests::copy_does_not_mutate_and_paste_remints_offset` -- it reads the source box off the payload and compares it with the copied element. Unwritten until now: section 3 carried the placement step, and no row said the payload holds the box that step needs | none | verified |
| `TOILE-134` | `POST` | An arrow MUST be copied only when both of the elements it joins are copied. | this spec section 3 | `ambre_toile::logic::convergence_tests::paste_keeps_fully_copied_connector_drops_half_copied` -- it reads an empty arrow list off a one-endpoint copy and a single arrow off a two-endpoint one. It is the half `TOILE-013` was carrying, and it is a property of the copy rather than of the paste | none | verified |
| `TOILE-067` | `FRAME` | A copy MUST NOT change the document, and MUST NOT reach the other users. | this spec section 3 | `ambre_toile::logic::convergence_tests::copy_does_not_mutate_and_paste_remints_offset` -- the absent delta and the unchanged element count; type-level -- the command is classified as non-mutating in `ambre-bus`, so the permission gate never treats it as a write | none | verified |

### 1.3 Paste or duplicate

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-013` | `POST` | A paste or a duplicate MUST re-mint every identity, so pasting onto the board that was copied is safe. | this spec section 3 | `ambre_toile::logic::convergence_tests::copy_does_not_mutate_and_paste_remints_offset` -- it pastes onto the source board and reads back an id that differs from the one copied, beside a count that grew. The arrow half is `TOILE-134`, and the round trip it also cited holds `TOILE-130` | none | verified |
| `TOILE-135` | `POST` | A paste MUST put the copied box at the point it is asked for. | this spec section 3 | `ambre_toile::logic::convergence_tests::copy_does_not_mutate_and_paste_remints_offset` -- it reads the pasted box back at the requested point, two hundred units off the source. Unwritten until now: the offset lived in section 3 as a step, and a paste that ignored the point would still land a fresh element | none | verified |
| `TOILE-070` | `POST` | A paste and a duplicate MUST each be one undo item, however many elements they land. | this spec section 3; `TOILE-014` | `ambre_toile::logic::convergence_tests::duplicate_a_group_is_one_undo_item` -- the single undo takes a duplicated group of three back out | none | verified |
| `TOILE-071` | `POST` | A pasted group MUST be bound to its own copies, and to nothing outside the set that was copied. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_pasted_group_binds_its_own_copies` -- it reads the pasted group's members back, and the source group's | none | verified |
| `TOILE-136` | `POST` | A pasted arrow MUST join the copies, never the elements that were copied. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_pasted_arrow_joins_the_copies` -- it reads both ends of the pasted arrow | none | verified |
| `TOILE-137` | `POST` | A pasted frame MUST carry its speaker notes. | this spec section 3; `TOILE-051` | `ambre_toile::logic::convergence_tests::a_pasted_frame_carries_its_notes_and_takes_an_element` -- the notes read back off the copy, and two peers' first edits of them converging, which a scalar field would not | none | verified |
| `TOILE-138` | `POST` | A pasted frame MUST be able to take an element, as any frame can. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_pasted_frame_carries_its_notes_and_takes_an_element` -- the same frame, copied alone, taking an element afterwards | none | verified |
| `TOILE-139` | `FRAME` | A paste MUST NOT touch what is already on the board. | this spec section 3 | structural -- every write of a paste goes under an identity minted from the peer and a counter that only grows, so no path reaches an element the board already holds | none | verified |
| `TOILE-260` | `POST` | A plain paste MUST land the plain text as one text element at the pointer, whatever payload the clipboard or this tab's own copy holds. | this spec section 4; `PROSE-UI-227` | not built | unbuilt -- lands with the `Paste as plain text in Toile` Story (`ambre-roadmap.md` E6). A paste with no payload returns before it writes anything, so text from outside lands nowhere | unimplemented |
| `TOILE-140` | `FRAME` | A paste of an empty payload MUST write nothing and reach nobody. | this spec section 3 | `ambre_toile::logic::convergence_tests::an_empty_paste_writes_nothing` -- no delta, no create, and the same history | none | verified |
| `TOILE-281` | `FRAME` | A paste MUST NOT write a key the board's schema does not name. | this spec section 3 | `ambre_toile::logic::state::clipboard::tests::a_paste_writes_only_the_keys_the_schema_names` -- a stray key in the clipboard bytes is absent from the pasted element's map | none | verified |

### 1.4 Paste from another application

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-353` | `POST` | A text copied in another application MUST land as one note, centred on the point of the paste, in one undo step. | this spec section 4 | `ambre_toile::logic::state::foreign_paste::tests::a_text_lands_as_one_note_and_one_undo_takes_it_back`; `ambre_toile::logic::state::foreign_paste::tests::a_page_lands_the_body_the_editor_reads` -- a page gives the runs and the lists its paste in a text gives; `ambre_toile::logic::state::foreign_paste::tests::two_peers_read_one_paste_and_one_split`; `ambre_toile::ui::view::driver::view_tests::paste::a_pasted_text_leaves_with_its_point_and_its_note_is_selected` -- the point; `ambre_belt::toile::tests::paste::a_page_and_a_range_of_a_sheet_each_land_as_one_note` -- browser tier, a second user reads both notes | none | verified |
| `TOILE-356` | `POST` | A picture with no text beside it MUST land as the same file dropped at that point does. | this spec section 4; `TOILE-IO-020` | `ambre_toile::logic::state::foreign_paste::tests::a_picture_alone_lands_as_a_dropped_one` -- the kind, the box and the upload of both; `ambre_belt::toile::tests::paste::a_screenshot_lands_as_a_picture` -- browser tier, and its undo | none | verified |
| `TOILE-363` | `POST` | A pasted note MUST grow with its text, up to its widest and its tallest. | this spec section 4 | `ambre_toile::logic::state::foreign_paste::tests::a_note_grows_with_its_text` | none | verified |
| `TOILE-UI-528` | `POST` | The note a paste lands MUST be selected. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::paste::a_pasted_text_leaves_with_its_point_and_its_note_is_selected` | none | verified |
| `TOILE-365` | `FRAME` | A paste from another application MUST NOT change what is already on the board. | this spec section 4 | `ambre_toile::logic::state::foreign_paste::tests::a_paste_changes_no_other_element` | none | verified |
| `TOILE-354` | `FAIL` | A page the markup module does not read MUST land its plain text. | this spec section 4; `ARCH-130` | `ambre_toile::logic::state::foreign_paste::tests::a_page_no_module_reads_lands_its_plain_text`; `ambre_logic::dispatch::tests::a_page_pasted_on_a_board_lands_its_text_when_its_module_does_not_come` | none | verified |
| `TOILE-358` | `FAIL` | A text past the length of one pasted note MUST be refused whole, and the user told. | this spec section 4; `ambre-spec-budgets.md section 6` | `ambre_toile::logic::state::foreign_paste::tests::a_text_past_the_bound_or_blank_is_refused` -- the bound lands, one letter more does not; `ambre_toile::ui::paste::tests::each_refusal_is_told_with_the_limit_it_holds` | none | verified |
| `TOILE-359` | `FAIL` | A paste that lands nothing MUST tell the user why. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::paste::a_paste_that_lands_nothing_is_told`; `ambre_toile::ui::paste::tests::a_text_alone_lands_and_a_blank_one_does_not`; `ambre_toile::ui::paste::tests::each_refusal_is_told_with_the_limit_it_holds`; `ambre_toile::logic::state::foreign_paste::tests::a_text_past_the_bound_or_blank_is_refused`; `ambre_toile::logic::state::foreign_paste::tests::a_page_alone_gives_its_letters` -- a page with no plain text is no such case; `ambre_logic::dispatch::tests::a_page_with_no_text_beside_it_is_read_for_a_picture_then_for_its_letters` | none | verified |

### 1.5 Split a note into one note per line

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-360` | `POST` | A split MUST leave one note for each line that holds a letter, in the style of the note, in one undo step. | this spec section 4 | `ambre_toile::logic::state::foreign_paste::tests::a_split_makes_one_note_per_line_in_one_undo_step`; `ambre_toile::logic::state::foreign_paste::tests::a_split_leaves_what_it_cannot_split`; `ambre_toile::logic::state::foreign_paste::tests::two_peers_read_one_paste_and_one_split`; `ambre_toile::logic::state::foreign_paste::tests::a_letter_typed_in_a_line_that_moved_out_is_kept`; `ambre_belt::toile::tests::paste::the_bar_after_a_paste_splits_the_note` -- browser tier, and its undo | none | verified |
| `TOILE-UI-529` | `POST` | The notes of a split MUST be selected, unless the user selected something else before they came. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::paste::the_notes_of_a_split_are_selected` | none | verified |
| `TOILE-UI-531` | `POST` | The menu and the arrange section MUST offer the split over one unlocked note of two lines or more, and over nothing else. | this spec section 4; `CHROME-341` | `ambre_toile::ui::panel::menu_tests::a_note_of_several_lines_offers_its_split`; `ambre_belt::toile::tests::paste::the_menu_and_the_panel_split_a_note` -- browser tier: a right-click then the entry, and the button of the panel, each split the note; `ambre_toile::ui::view::driver::view_tests::paste::the_split_command_takes_one_note_of_two_lines` -- a call over another selection sends nothing and is told | none | verified |
| `TOILE-364` | `FRAME` | A split MUST keep the identity of the note, and each arrow, group, frame and comment that points at it. | this spec section 4 | `ambre_toile::logic::state::foreign_paste::tests::a_split_keeps_what_points_at_the_note` | none | verified |
| `TOILE-361` | `FAIL` | A split into more notes than its bound MUST be refused whole, and the user told. | this spec section 4; `ambre-spec-budgets.md section 6` | `ambre_toile::logic::state::foreign_paste::tests::a_split_past_the_bound_is_refused_whole`; `ambre_toile::ui::paste::tests::each_refusal_is_told_with_the_limit_it_holds` | none | verified |

* **Budget.** the paste under 1 ms, the transform-command row of
  `ambre-spec-budgets.md section 1`. A paste reseeds every derived cache from the document rather
  than inserting incrementally, so the figure is per board and not per pasted element.
* **Boundary.** the payload leaves the client. It is written to the operating system clipboard under
  a private type, outside the sealed path (`ZK-001`), by the user's own copy gesture. The plain-text
  half is left empty, so nothing readable by another application leaves.
* **Verification.** 34 `verified`, 2 `unimplemented`. What holds is the round trip, the pasted box,
  what a pasted set is bound to, and what another application gives. Tests read back a pasted
  group's members, a pasted arrow's ends, and a frame copied with and without its member.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| copies two shapes and an arrow between them | watches | nothing: a copy writes nothing | no change on either screen (`TOILE-067`) | `logic::convergence_tests::copy_does_not_mutate_and_paste_remints_offset` |
| pastes onto the same board | watches | two more shapes and one more arrow, with fresh identities | the copy under the cursor on both screens (`TOILE-013`, `TOILE-135`) | `logic::convergence_tests::paste_keeps_fully_copied_connector_drops_half_copied` |
| copies one end of an arrow | pastes it | the shape alone | no arrow to nowhere (`TOILE-134`) | `logic::convergence_tests::paste_keeps_fully_copied_connector_drops_half_copied` |
| copies a selection on one board | pastes it on another | the same drawing, in that board's own identities | the same shapes, arrows and grouping (`TOILE-069`) | `logic::convergence_tests::paste_reproduces_selection_on_a_separate_board` |
| pastes three lines of a mail | watches | one note, and the same text | one note under the cursor of Alice, on both screens (`TOILE-353`) | `logic::state::foreign_paste::tests::two_peers_read_one_paste_and_one_split` |
| splits a note of two lines | types in its first line meanwhile | two notes, the letter of Bob in the first | the letter where Bob typed it (`TOILE-360`) | `logic::state::foreign_paste::tests::two_peers_read_one_paste_and_one_split` |
| splits a note of two lines | types in its second line meanwhile | two notes, the letter of Bob at the end of the first | the letter kept, one line up (`TOILE-360`) | `logic::state::foreign_paste::tests::a_letter_typed_in_a_line_that_moved_out_is_kept` |
| duplicates a group | deletes one of its members | the copy whole, and the original short one member | one intact copy, and one gap in the original (`TOILE-131`) | `logic::convergence_tests::duplicate_a_group_is_one_undo_item` |

---

## 3. MODEL

**Containers.** None of its own. A copy reads the `elements`, `connectors` and `layers` containers; a
paste writes them (`ambre-spec-toile-schema.md section 3`).

**The payload** (`ambre-bus`) is self-contained and identity-free. Elements are referenced by slot,
arrows have two ends that are slots, and a membership is parent and child slots. The source
box is carried too, so a paste can be placed:

```rust
pub struct ClipboardPayload {
    pub elements:   Vec<ClipElement>,   // slot-indexed; no source identity leaks
    pub connectors: Vec<ClipConnector>, // both ends remapped to slots
    pub membership: Vec<ClipMembership>, // parent slot -> child slots
    pub origin:     kurbo::Rect,        // source box, for placement
}
```

**Commands** (`ambre-bus`): `CopyElements { ids }`, answered by an event carrying the payload;
`PasteElements { payload, at }`; `DuplicateElements { ids, delta }`, which is a copy and a paste fused
into one undo item. Cut is not a command: the surface sends a copy and then a delete.
`PasteForeign { content, at }` lands what another application copied, and `SplitNote { id }` splits a
note.

**Steps, when a selection is copied:**

1. expand every id to its whole subtree, so a copied group carries its members and a copied frame
   does not (`TOILE-131`, `TOILE-132`);
2. order the captured set by the paint order, and give each element a slot;
3. capture each element's scalar fields, container fields excluded, and union the boxes into the
   source box (`TOILE-133`). A frame's speaker notes travel beside those fields, as their text, because
   they are a shared container and not a scalar (`TOILE-137`);
4. remap each group's and frame's membership to child slots, keeping only children in the set;
5. keep an arrow only when both of its ends are in the set (`TOILE-134`);
6. answer with the payload, having written nothing (`TOILE-067`).

**Steps, when a payload is pasted:**

1. stop on an empty payload, having written nothing (`TOILE-140`);
2. mint every fresh identity up front, so membership and arrow ends can be remapped before anything is
   written (`TOILE-013`, `TOILE-139`);
3. write each element with its captured fields, adding the placement offset to its coordinates
   (`TOILE-135`);
4. push each onto the top of the paint order. A frame is given the two containers it is born with.
   Its membership list, so the copy takes an element (`TOILE-138`), and its notes text, seeded with
   what was captured (`TOILE-137`, `TOILE-051`);
5. rebuild each group's and frame's membership list with the new identities (`TOILE-071`);
6. write each arrow with its ends remapped (`TOILE-136`);
7. commit once, reseed the derived caches, and answer with the new elements
   (`TOILE-070`).

The placement offset is the vector that puts the source box at the requested point, so a paste lands
under the cursor (`TOILE-133`, `TOILE-135`). A duplicate uses a small fixed nudge instead.

**Code:**

* `crates/ambre-toile/src/logic/state/clipboard.rs` -- the capture and the materialization;
* `logic/state/foreign_paste.rs` -- the paste from another application, and the split;
* `ui/paste.rs` -- what a clipboard gives the bare board, and the moment after a paste;
* `logic/state/codec.rs` -- the scalar capture and the offset write;
* `ui/view.rs` -- the two host-driven halves: the synchronous copy answer and the paste.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the browser copy event, with a selection | sends `CopyElements`, defers, and mirrors the answer to the clipboard next frame |
| the browser cut event | the same, then `DeleteElements` on the same selection |
| the browser paste event | sends `PasteElements` at the pointer's world position, or `PasteForeign` when the clipboard holds no board |
| One note per line, in the context menu, the arrange section and the bar after a paste | sends `SplitNote` for the selected note (`TOILE-UI-531`) |
| `Ctrl+Shift+V`, or its menu entry | `TOILE-260`, on the `Paste as plain text in Toile` Story (`ambre-roadmap.md` E6) |
| `Ctrl+D` | sends `DuplicateElements` with a small diagonal nudge |
| Copy, Cut, Paste and Duplicate, in the edit and context menus | the same four paths (`features/ambre-spec-toile-menus.md`) |

**Inside a text edit, the clipboard is text.** With the inline editor open, copy and cut take the
selected letters and their looks, and a paste lands letters at the caret. An element payload means
nothing in a text field. The copy event carries three halves at once (`TOILE-UI-509`):

| Half | Read by | Keeps | Loses |
|---|---|---|---|
| the plain text | any program | the letters | every look |
| the HTML | Prose, a word processor, a mail | the runs, the markers | the level and the alignment, in Prose |
| the own bytes | a text of a board | everything | nothing |

HTML from another program goes through the markup module, which a paste into Prose uses too (`TOILE-
UI-510`). A link, a highlight, a raised letter, an alignment and a table land as their text. A row
of a table lands as one line, a tab between its cells (`TOILE-362`). A heading lands bold. The
letters show at once. A text closed before the module answers keeps them without their looks.

**On the bare board, another application gives one note.** The first content below that the clipboard
holds decides, and the rest is left (`TOILE-355`):

| Order | The clipboard holds | The board gets |
|---|---|---|
| 1 | the private bytes of a board | the copied elements |
| 2 | HTML with letters | one note, with the runs and the lists |
| 3 | a plain text | one note |
| 4 | a picture, with no text beside it | a picture, as a dropped file (`TOILE-356`) |

A sheet and a word processor put a picture of the copied content beside its text. The text wins,
because the user can edit it and split it. A user who wants the picture copies it as a picture.
The pictures inside a page that has a text are left out, and no remote one is fetched
(`TOILE-357`). The note is a guess of its size from its letters, since the Logic thread holds no
font (`TOILE-363`).

**The split keeps the note.** The note keeps its first line, its identity and its place, so each arrow,
group, frame and comment stays on it (`TOILE-364`). Each other line with a letter becomes a new note
beside it, in no group. Two peers who type meanwhile lose no letter. A letter typed in a line that
moved out has lost the letters around it, so it lands at the end of the first note. The split deletes
no element, so no note can come back half empty.

**The split is offered twice.** Its row stays in the arrange section for any note that can split, and
in the context menu. Right after a paste it also leads the context bar, with its label
(`TOILE-UI-532`). That entry leaves at the next change of the board or of the selection
(`TOILE-UI-530`).

**Why a copy is answered rather than read.** The UI thread holds only what is on screen, so it cannot
build the payload for a selection that reaches past the edge. It asks, and the Logic thread answers
from the document (`TOILE-068`), which is also why the answer names nothing of this board
(`TOILE-069`).

**Same-tab fidelity.** The answered payload is kept in memory as well as written to the clipboard.
A paste that still owns the clipboard prefers the memory copy. A failed asynchronous write to the
operating system therefore costs nothing inside the tab (`ambre-spec-clipboard.md`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The payload carries slots, never identities | carrying the source identities and re-minting on collision | it needs a collision test the second board cannot run. A pasted element must not collide with its source, and a payload that travels to another board cannot carry that board's identities; slots make both cases the same code |
| A half-copied arrow is dropped | keeping it dangling | it would arrive pointing at an element that is not there, which is the dangling state, deliberately entered. A copy is a user asking for a self-contained piece |
| A half-copied arrow is dropped | re-binding it to the source element on the same board | it ties the copy to an element the user did not copy, and the rule would then differ by destination: the same paste onto another board has no source element to bind to |
| The identities are minted before anything is written | writing then patching | membership and arrow ends have to be remapped, and remapping after the write means a second pass over what was just written |
| A copy is answered by the Logic thread | building the payload from what is displayed | the selection can reach past the screen, and the UI thread holds the screen; guessing is a silent truncation, asking is one round trip |
| Cut is a copy and a delete, not a command | a cut command | the two halves already exist and the order is guaranteed by the queue, so a third command would only duplicate them |
| A pasted text is one note, split on request | one note per line at once | a paragraph of a mail would land in pieces, and the user cannot join notes again |
| The split is a command on a note | a choice in the paste itself | a dialog stops each paste for the rare one. The command serves a typed note too, and one undo step takes it back |
| The first line keeps the note | delete the note, mint one note per line | the arrows and the comments of the note would point at nothing, and a letter a peer types meanwhile would be lost with it |
| A text past the bound is refused | cut it at the bound | the user would not see what is missing |
| A duplicate is fused into one undo item | a copy item and a paste item | the user made one gesture, and two items would make the first `Ctrl+Z` leave the copy behind |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A frame is the one kind whose containers the copy knows about.** The capture reads scalars and
  names the notes explicitly. A container added to another kind would travel as whatever its deep
  value flattens to, or not at all, and nothing would say so.
* **A copied frame leaves its members behind** (`TOILE-132`). The subtree walk descends into a group
  and not into a frame, so copying a frame alone lands an empty region. It follows the frame rule
  that a deletion keeps its members (`features/ambre-spec-toile-frames.md`). A user who copies a
  frame to copy its content must select the content too.
* **A copy loses what is filed under an identity.** Reactions and comments are stored beside the
  board under the element's own id, and a paste mints a new one. The copy arrives with neither
  (`features/ambre-spec-toile-reactions.md`, `features/ambre-spec-toile-comments.md`). Whether a
  duplicate should carry its reactions is unruled, and a copy across boards plainly cannot.
* **A paste reseeds every derived cache.** The materialization rebuilds the bounds map, the index and
  the paint order from the whole document rather than inserting the pasted nodes. Pasting five
  elements onto a large board costs a full rebuild (`ambre-roadmap.md`, "Engine and render
  optimization").
* **A picture inside a pasted page is left out.** A page with a text lands its text alone. Whether its
  pictures should land beside the note is unruled.
* **A very large table lands one cell per line.** The markup module lays out no grid past the bound of a
  pasted table (`ambre-spec-budgets.md section 6`), so no row can be read as one line.
* **The size of a pasted note is a guess.** A wide font can need more room than the note has.
* **The plain-text mirror is empty.** A copy out of Ambre into another application therefore yields
  nothing, by decision. No rule says what the text form of a drawing should be.
* **An image is copied by reference.** A copied picture carries its content hash, so the two copies
  share one stored blob. What a paste onto a board that cannot reach that blob shows is
  `features/ambre-spec-toile-media.md`.
