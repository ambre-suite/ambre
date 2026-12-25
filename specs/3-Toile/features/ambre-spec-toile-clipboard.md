# AMBRE -- FEATURE: CLIPBOARD AND DUPLICATE

**Type:** Vertical (feature)

> A user copies a selection and pastes it, on this board or another, in this tab or another. What
> comes back is the same drawing with new identities, so pasting onto the source is safe.

A copy carries the selection whole: the content of a frame or of a group, its arrows and its
pictures. Nothing in it points outside.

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

### 1.2 Copy a selection

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-068` | `POST` | A copy MUST read the whole selection, not the part on screen. | this spec section 3 | structural -- the copy runs on the Logic thread over the element maps, and that thread holds no viewport, so nothing exists to cull against. The neighbouring test this row cited walks the aggregates instead (`features/ambre-spec-toile-status-bar.md`) | none | verified |
| `TOILE-131` | `POST` | A copied group MUST carry its members, however deep the grouping goes. | this spec section 3 | `ambre_toile::logic::convergence_tests::duplicate_a_group_is_one_undo_item` -- on the element count: one copied id lands three elements, so the subtree walk is driven. It is the half `TOILE-071` was carrying, and the half a count can hold | none | verified |
| `TOILE-132` | `POST` | A copied frame MUST carry its members, however deep the frames and the groups inside it go. | this spec section 3; `research/ambre-toile-open-choices-study.md` section 2 | `ambre_toile::logic::state::clipboard::tests::a_copied_frame_brings_its_content` -- a nested frame, a group and an arrow, on the same board and on another; `::one_undo_takes_back_a_copied_frame_and_its_content`; `::a_copied_frame_keeps_the_looks_of_its_texts`; `ambre_toile::logic::convergence_tests::a_copied_frame_carries_its_members_once` -- a member selected beside its frame | none | verified |
| `TOILE-333` | `FAIL` | A copy MUST leave out a member the board no longer holds. | this spec section 3 | `ambre_toile::logic::state::clipboard::tests::a_copy_carries_no_member_the_board_lost` | none | verified |
| `TOILE-330` | `POST` | A cut MUST remove what its copy took, the members of a frame included, and leave what is locked. | this spec section 3; `TOILE-033` | `ambre_toile::logic::state::clipboard::tests::a_cut_frame_leaves_whole_and_comes_back_whole` -- one undo brings the slide back, and the paste equals the source; `::a_cut_leaves_what_is_locked`; `ambre_toile::ui::view::driver::view_tests::a_cut_copies_then_removes_what_it_copied`; `ambre_belt::toile::tests::two_elements_dropped_in_a_frame_leave_with_it` -- in Chrome and Firefox | none | verified |
| `TOILE-133` | `POST` | A payload MUST carry the box of what was copied, so a paste knows where the selection sat. | this spec section 3 | `ambre_toile::logic::convergence_tests::copy_does_not_mutate_and_paste_remints_offset` -- it reads the source box off the payload and compares it with the copied element. Unwritten until now: section 3 carried the placement step, and no row said the payload holds the box that step needs | none | verified |
| `TOILE-134` | `POST` | An arrow MUST be copied only when both of the elements it joins are copied. | this spec section 3 | `ambre_toile::logic::convergence_tests::paste_keeps_fully_copied_connector_drops_half_copied` -- it reads an empty arrow list off a one-endpoint copy and a single arrow off a two-endpoint one. It is the half `TOILE-013` was carrying, and it is a property of the copy rather than of the paste | none | verified |
| `TOILE-067` | `FRAME` | A copy MUST NOT change the document, and MUST NOT reach the other users. | this spec section 3 | `ambre_toile::logic::convergence_tests::copy_does_not_mutate_and_paste_remints_offset` -- the absent delta and the unchanged element count; type-level -- the command is classified as non-mutating in `ambre-bus`, so the permission gate never treats it as a write | none | verified |
| `TOILE-332` | `POST` | A copied picture MUST carry its size, its type and its thumbnail, once for the elements that share it. | this spec section 3 | `ambre_toile::logic::state::clip_pictures::tests::another_board_stores_the_picture_then_lands_the_paste` | none | verified |
| `TOILE-334` | `POST` | The copy of a picture MUST be answered at once, and again with its file once fetched, even after its board closed. | this spec section 3; `PROSE-UI-522` | `ambre_logic::dispatch::tests::a_picture_copied_on_a_board_takes_its_file_after_the_board_closed` -- a fetch that fails leaves the first answer | none | verified |
| `TOILE-335` | `FAIL` | A copy MUST leave out the files past the copied files bound. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_toile::logic::state::clip_pictures::tests::the_files_of_one_copy_share_the_bound` | none | verified |

### 1.3 Paste or duplicate

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-013` | `POST` | A paste or a duplicate MUST re-mint every identity, so pasting onto the board that was copied is safe. | this spec section 3 | `ambre_toile::logic::convergence_tests::copy_does_not_mutate_and_paste_remints_offset` -- it pastes onto the source board and reads back an id that differs from the one copied, beside a count that grew. The arrow half is `TOILE-134`, and the round trip it also cited holds `TOILE-130` | none | verified |
| `TOILE-135` | `POST` | A paste MUST put the copied box at the point it is asked for. | this spec section 3 | `ambre_toile::logic::convergence_tests::copy_does_not_mutate_and_paste_remints_offset` -- it reads the pasted box back at the requested point, two hundred units off the source. Unwritten until now: the offset lived in section 3 as a step, and a paste that ignored the point would still land a fresh element | none | verified |
| `TOILE-070` | `POST` | A paste and a duplicate MUST each be one undo item, however many elements they land. | this spec section 3; `TOILE-014` | `ambre_toile::logic::convergence_tests::duplicate_a_group_is_one_undo_item` -- the single undo takes a duplicated group of three back out | none | verified |
| `TOILE-071` | `POST` | A pasted group MUST be bound to its own copies, and to nothing outside the set that was copied. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_pasted_group_binds_its_own_copies` -- it reads the pasted group's members back, and the source group's | none | verified |
| `TOILE-136` | `POST` | A pasted arrow MUST join the copies, never the elements that were copied. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_pasted_arrow_joins_the_copies` -- it reads both ends of the pasted arrow | none | verified |
| `TOILE-331` | `POST` | A paste MUST keep the paint order of what was copied, arrows included. | this spec section 3 | `ambre_toile::logic::state::clipboard::tests::a_copied_frame_brings_its_content` -- an arrow below a shape stays below its copy; `::a_crafted_paste_keeps_the_order_whole` -- each node is listed once | none | verified |
| `TOILE-336` | `POST` | A picture pasted on a board that does not hold it MUST be stored there first, then the paste MUST land whole, as one undo item. | this spec section 3; `PROSE-UI-521` | `ambre_toile::logic::state::clip_pictures::tests::another_board_stores_the_picture_then_lands_the_paste`; `::the_board_of_the_copy_stores_nothing`; `ambre_belt::toile::tests::a_copied_picture_pastes_on_another_board` -- in Chrome and Firefox | none | verified |
| `TOILE-337` | `FAIL` | A pasted picture MUST be held to the checks of an imported one, before any byte leaves or is written. | this spec section 3; `TOILE-IO-206`; `TOILE-IO-205` | `ambre_toile::logic::state::clip_pictures::tests::a_crafted_picture_is_held_to_the_checks_of_an_import` | none | verified |
| `TOILE-338` | `FAIL` | A pasted picture whose file is missing or is not stored MUST land with its thumbnail. | this spec section 3 | `ambre_toile::logic::state::clip_pictures::tests::a_picture_not_stored_shows_its_thumbnail` | none | verified |
| `TOILE-353` | `FAIL` | A paste that leaves a picture its thumbnail alone MUST tell the user once, with the step that mends it. | this spec section 3; `TOILE-338` | `ambre_toile::logic::state::clip_pictures::tests::a_picture_not_stored_shows_its_thumbnail` -- told once for two pictures; `ambre_toile::logic::state::clip_pictures::tests::another_board_stores_the_picture_then_lands_the_paste` -- a whole paste tells nothing; `ambre_toile::ui::view::driver::view_tests::a_picture_that_kept_its_thumbnail_is_told`; `ambre_belt::toile::tests::a_copied_picture_pastes_on_another_board` | none | verified |
| `TOILE-137` | `POST` | A pasted frame MUST carry its speaker notes. | this spec section 3; `TOILE-051` | `ambre_toile::logic::convergence_tests::a_pasted_frame_carries_its_notes_and_takes_an_element` -- the notes read back off the copy, and two peers' first edits of them converging, which a scalar field would not | none | verified |
| `TOILE-138` | `POST` | A pasted frame MUST be able to take an element, as any frame can. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_pasted_frame_carries_its_notes_and_takes_an_element` -- the same frame, copied alone, taking an element afterwards | none | verified |
| `TOILE-139` | `FRAME` | A paste MUST NOT touch what is already on the board. | this spec section 3 | structural -- every write of a paste goes under an identity minted from the peer and a counter that only grows, so no path reaches an element the board already holds | none | verified |
| `TOILE-260` | `POST` | A plain paste MUST land the plain text as one text element at the pointer, whatever payload the clipboard or this tab's own copy holds. | this spec section 4; `PROSE-UI-227` | not built | unbuilt -- lands with the `Paste as plain text in Toile` Story (`ambre-roadmap.md` E6). A paste with no payload returns before it writes anything, so text from outside lands nowhere | unimplemented |
| `TOILE-140` | `FRAME` | A paste of an empty payload MUST write nothing and reach nobody. | this spec section 3 | `ambre_toile::logic::convergence_tests::an_empty_paste_writes_nothing` -- no delta, no create, and the same history | none | verified |
| `TOILE-281` | `FRAME` | A paste MUST NOT write a key the board's schema does not name. | this spec section 3 | `ambre_toile::logic::state::clipboard::tests::a_paste_writes_only_the_keys_the_schema_names` -- a stray key in the clipboard bytes is absent from the pasted element's map | none | verified |

* **Budget.** the paste under 1 ms, the transform-command row of
  `ambre-spec-budgets.md section 1`. A paste reseeds every derived cache from the document rather
  than inserting incrementally, so the figure is per board and not per pasted element.
* **Boundary.** the payload leaves the client. It is written to the operating system clipboard under
  a private type, outside the sealed path (`ZK-001`), by the user's own copy gesture. The plain-text
  half is left empty, so nothing readable by another application leaves. The files of the copied
  pictures travel in that private type, in clear, as a copied text does.
* **Verification.** 28 `verified`, 1 `unimplemented`. What holds is the round trip, the pasted box,
  the content of a copied frame, its pictures, and what a pasted set is bound to. A browser test
  pastes a board picture on another board, in Chrome and Firefox.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| copies two shapes and an arrow between them | watches | nothing: a copy writes nothing | no change on either screen (`TOILE-067`) | `logic::convergence_tests::copy_does_not_mutate_and_paste_remints_offset` |
| pastes onto the same board | watches | two more shapes and one more arrow, with fresh identities | the copy under the cursor on both screens (`TOILE-013`, `TOILE-135`) | `logic::convergence_tests::paste_keeps_fully_copied_connector_drops_half_copied` |
| copies one end of an arrow | pastes it | the shape alone | no arrow to nowhere (`TOILE-134`) | `logic::convergence_tests::paste_keeps_fully_copied_connector_drops_half_copied` |
| copies a selection on one board | pastes it on another | the same drawing, in that board's own identities | the same shapes, arrows and grouping (`TOILE-069`) | `logic::convergence_tests::paste_reproduces_selection_on_a_separate_board` |
| copies a slide with a picture | pastes it on another board | the slide with its content, and the picture stored again under that board's key | the same slide on both boards (`TOILE-132`, `TOILE-336`) | `logic::state::clip_pictures::tests::another_board_stores_the_picture_then_lands_the_paste` |
| cuts a slide, then pastes it | watches | the slide gone, then back with fresh identities | nothing lost and nothing doubled (`TOILE-330`) | `logic::state::clipboard::tests::a_cut_frame_leaves_whole_and_comes_back_whole` |
| duplicates a group | deletes one of its members | the copy whole, and the original short one member | one intact copy, and one gap in the original (`TOILE-131`) | `logic::convergence_tests::duplicate_a_group_is_one_undo_item` |

---

## 3. MODEL

**Containers.** None of its own. A copy reads the `elements`, `connectors`, `layers` and `media` containers;
a paste writes them (`ambre-spec-toile-schema.md section 3`).

**The payload** (`ambre-bus`) is self-contained and identity-free. Elements are referenced by slot,
arrows have two ends that are slots, and a membership is parent and child slots. The source
box is carried too, so a paste can be placed:

```rust
pub struct ClipboardPayload {
    pub elements:   Vec<ClipElement>,   // slot-indexed; no source identity leaks
    pub connectors: Vec<ClipConnector>, // both ends remapped to slots, and the slot above
    pub membership: Vec<ClipMembership>, // parent slot -> child slots
    pub origin:     kurbo::Rect,        // source box, for placement
    pub pictures:   Vec<ClipPicture>,   // each once: size, type, thumbnail, file
}
```

**Commands** (`ambre-bus`): `CopyElements { ids }`, answered by an event carrying the payload;
`PasteElements { payload, at }`; `DuplicateElements { ids, delta }`, which is a copy and a paste fused
into one undo item. `CutElements { ids }` is the delete half of a cut. The surface sends a copy, then
`CutElements`, and the queue keeps that order. A plain delete of a frame keeps its members
(`features/ambre-spec-toile-frames.md`), so a cut cannot be one (`TOILE-330`).

**Steps, when a selection is copied:**

1. expand every id to its whole content: the members of a group and of a frame, at any depth
   (`TOILE-131`, `TOILE-132`). A member the board lost is left out (`TOILE-333`);
2. order the captured set by the paint order, and give each element a slot. Each arrow notes the slot
   of the first captured element above it (`TOILE-331`);
3. capture each element's scalar fields, container fields excluded, and union the boxes into the
   source box (`TOILE-133`). A frame's speaker notes travel beside those fields, as their text, because
   they are a shared container and not a scalar (`TOILE-137`);
4. remap each group's and frame's membership to child slots, keeping only children in the set;
5. keep an arrow only when both of its ends are in the set (`TOILE-134`). An arrow from a frame's
   member to the outside stays behind, as it does for a group;
6. add the entry of each picture (`TOILE-332`), and answer with the payload, having written nothing
   (`TOILE-067`).

**Steps, when a payload is pasted:**

1. stop on an empty payload, having written nothing (`TOILE-140`). Wait for the files of the pictures
   this board lacks to be stored (`TOILE-336`);
2. mint every fresh identity up front, so membership and arrow ends can be remapped before anything is
   written (`TOILE-013`, `TOILE-139`);
3. write each element with its captured fields, adding the placement offset to its coordinates
   (`TOILE-135`);
4. push each onto the top of the paint order. A frame is given the two containers it is born with.
   Its membership list, so the copy takes an element (`TOILE-138`), and its notes text, seeded with
   what was captured (`TOILE-137`, `TOILE-051`);
5. rebuild each group's and frame's membership list with the new identities (`TOILE-071`);
6. write each arrow with its ends remapped (`TOILE-136`), at its place in the paint order
   (`TOILE-331`), and the entry of each picture this board lacks;
7. commit once, reseed the derived caches, and answer with the new elements
   (`TOILE-070`).

The placement offset is the vector that puts the source box at the requested point, so a paste lands
under the cursor (`TOILE-133`, `TOILE-135`). A duplicate uses a small fixed nudge instead.

**The pictures.** The address of a stored file is keyed by its board, so another board cannot read
it. The Logic thread answers a copy at once, then fetches one file at a time and answers again with
the files (`TOILE-334`). It holds the copy itself, so the board may close meanwhile. The files of one
copy share a bound (`TOILE-335`).

A board that already holds the address stores nothing. Another one
stores each file under its own key, renames the address, then lands the paste (`TOILE-336`). A
picture whose file did not come keeps the address it had. The board then shows its thumbnail, and a
notice says to copy or to paste again (`TOILE-338`, `TOILE-353`, `TOILE-IO-211`).

Any page writes the private type. A file must read as a PNG or a JPEG within the import bound, and a
JPEG loses its metadata. The thumbnail is encoded again from its own pixels. A picture no element
names is dropped (`TOILE-337`).

**Code:**

* `crates/ambre-toile/src/logic/state/clipboard.rs` -- the capture and the materialization;
* `logic/state/clip_pictures.rs` -- the pictures of a copy, and of a paste on another board;
* `logic/state/codec.rs` -- the scalar capture and the offset write;
* `ui/view.rs` -- the two host-driven halves: the synchronous copy answer and the paste.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the browser copy event, with a selection | sends `CopyElements`, defers, and mirrors the answer to the clipboard next frame |
| the browser cut event | the same, then `CutElements` on the same selection |
| the browser paste event | sends `PasteElements` at the pointer's world position |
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

HTML from another program goes through the markup module, which a paste into Prose uses too
(`TOILE-UI-510`). A link, a highlight, a raised letter, an alignment and a table land as their text.
A heading lands bold. The letters show at once. A text closed before the module answers keeps them
without their looks.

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
| The delete half of a cut is its own command | a copy, then a plain delete | a deleted frame keeps its members and a copied one takes them, so the paste would double each member |
| The delete half of a cut is its own command | the surface lists the members in the delete | the UI thread holds what is on screen, and a member may sit past its edge |
| A copied frame takes its members | the frame alone, as a delete takes it alone | a slide copied without its content is an empty region, and the user finds out on the other board |
| A picture is stored again on the other board | its thumbnail alone | the board would show a picture of 256 pixels for ever, since the file is sealed under another key |
| A duplicate is fused into one undo item | a copy item and a paste item | the user made one gesture, and two items would make the first `Ctrl+Z` leave the copy behind |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A frame is the one kind whose containers the copy knows about.** The capture reads scalars and
  names the notes explicitly. A container added to another kind would travel as whatever its deep
  value flattens to, or not at all, and nothing would say so.
* **A pasted slide does not join a written slide order.** It takes its place in the default order
  alone (`features/ambre-spec-toile-frames.md`).
* **A copy past the bound of its files is told as one not loaded yet** (`TOILE-335`, `TOILE-353`). The
  payload does not say why a file is missing, so the user copies again in vain.
* **A copy loses what is filed under an identity.** Reactions and comments are stored beside the
  board under the element's own id, and a paste mints a new one. The copy arrives with neither
  (`features/ambre-spec-toile-reactions.md`, `features/ambre-spec-toile-comments.md`). Whether a
  duplicate should carry its reactions is unruled, and a copy across boards plainly cannot.
* **A paste reseeds every derived cache.** The materialization rebuilds the bounds map, the index and
  the paint order from the whole document rather than inserting the pasted nodes. Pasting five
  elements onto a large board costs a full rebuild (`ambre-roadmap.md`, "Engine and render
  optimization").
* **A paste from another application is ignored.** Only the private payload is decoded. Pasted text
  drops on the board rather than becoming a note, and a pasted image drops rather than being imported
  (`features/ambre-spec-toile-import-export.md`).
* **The plain-text mirror is empty.** A copy out of Ambre into another application therefore yields
  nothing, by decision. No rule says what the text form of a drawing should be.
* **On its own board, an image is copied by reference.** The two copies name one stored file
  (`features/ambre-spec-toile-media.md`).
