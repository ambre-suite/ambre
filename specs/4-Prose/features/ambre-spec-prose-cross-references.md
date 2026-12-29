# AMBRE -- FEATURE: CROSS REFERENCES

**Type:** Vertical (feature)

> A pointer from one place in the document to another: "see page 4", "see section 2.1", or a label
> the author chose. The pointer names the block it refers to, so moving that block anywhere keeps
> the reference working.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-073` | `INV` | A reference MUST name its target by the target's own identity, never by the text the target reads. | this spec section 3; `ambre-spec-prose-schema.md section 2` | `ambre_prose::logic::xrefs::tests::a_reference_names_its_target_by_identity_and_writes_nothing_there` | none | verified |
| `PROSE-FEAT-072` | `INV` | A reference's stored value MUST be a record whose parts are delimited by their length; it MUST NOT be a string split on a separator. | this spec section 3; `ambre-spec-prose-schema.md section 3` | `ambre_prose::logic::document::xref::tests::a_value_is_a_length_prefixed_record_and_never_a_joined_string` | none | verified |
| `PROSE-FEAT-128` | `IO` | A reference read back MUST carry the label the author typed, whatever characters it holds. | this spec section 3; this spec section 5 | `ambre_prose::logic::document::xref::tests::a_label_holding_any_character_reads_back_whole` | none | verified |
| `PROSE-FEAT-129` | `INV` | The value a reference is drawn as MUST NOT be stored in the document. | this spec section 3; this spec section 5 | `ambre_prose::logic::xrefs::tests::a_page_reference_follows_its_target_to_a_later_page` | none | verified |
| `PROSE-FEAT-130` | `OBS` | A reference to a page MUST show the page its target starts on in the layout being drawn. | this spec section 3 | `ambre_prose::logic::xrefs::tests::a_page_reference_follows_its_target_to_a_later_page`; `::a_reference_shows_the_heading_number_and_the_page_of_its_target` | none | verified |
| `PROSE-FEAT-131` | `OBS` | A reference to a heading MUST show the heading number the headings feature derives for its target. | this spec section 3; `PROSE-FEAT-030` | `ambre_prose::logic::xrefs::tests::a_reference_shows_the_heading_number_and_the_page_of_its_target` | none | verified |
| `PROSE-FEAT-512` | `OBS` | A reference to the words of its target MUST show the text of the heading or the caption of the picture, and its page when it has none. | this spec section 3 | `ambre_prose::logic::xrefs::tests::a_reference_shows_the_words_of_its_heading_and_follows_them`; `::the_words_of_a_reference_are_bounded`; `::a_reference_to_a_picture_shows_its_caption_or_its_page` | none | verified |
| `PROSE-FEAT-513` | `OBS` | A reference to a note MUST name the note by its identity and show the number its call is drawn with. | this spec section 3; `PROSE-FEAT-013` | `ambre_prose::logic::document::xref::tests::a_note_is_named_apart_from_every_block`; `ambre_prose::logic::xrefs::tests::a_reference_to_a_note_shows_its_number` | none | verified |
| `PROSE-FEAT-014` | `OBS` | A reference whose target is gone MUST be drawn as a broken mark. | this spec section 3 | `ambre_prose::ui::paint::cross_ref_tests::a_broken_reference_paints_its_sign`; `ambre_prose::logic::xrefs::tests::a_gone_target_breaks_the_reference_and_the_reference_stays` | none | verified |
| `PROSE-FEAT-132` | `INV` | A reference MUST NOT resolve to any block but the one it names. | this spec section 5 | `ambre_prose::logic::xrefs::tests::a_gone_target_breaks_the_reference_and_the_reference_stays` | none | verified |
| `PROSE-FEAT-074` | `INV` | A reference whose target is gone MUST stay in the document. | this spec section 3; this spec section 5 | `ambre_prose::logic::xrefs::tests::a_gone_target_breaks_the_reference_and_the_reference_stays` | none | verified |
| `PROSE-FEAT-133` | `CONC` | A target restored by an undo MUST make the reference resolve again on every peer. | this spec section 2; this spec section 3 | `ambre_prose::logic::xrefs::tests::a_target_an_undo_restores_resolves_again_on_the_other_peer` | none | verified |
| `PROSE-UI-048` | `OBS` | A reference carrying its own label MUST keep showing that label when its target is gone. | this spec section 4 | `ambre_prose::logic::xrefs::tests::a_gone_target_breaks_the_reference_and_the_reference_stays` | none | verified |
| `PROSE-UI-686` | `OBS` | A page MUST paint a reference as the glyphs of the text it shows, wrapped as text is, in the body, a table, a note and a band. | this spec section 4 | `ambre_prose::ui::paint::cross_ref_tests::a_reference_is_painted_as_the_words_it_shows`; `::a_painted_page_number_follows_its_target`; `::a_page_reference_of_an_opened_document_takes_its_page_at_the_first_pause`; `ambre_prose::logic::layout::drawn_refs::tests::a_long_reference_wraps_as_text_does`; `::a_reference_is_shaped_as_the_text_it_shows`; `::text_typed_after_a_reference_is_text`; `::an_edit_around_a_reference_shapes_as_the_whole_would`; `ambre_prose::logic::bands::tests::a_band_shows_the_words_of_a_reference` | none | verified |
| `PROSE-UI-695` | `OBS` | On the screen, a line MUST run under a reference, whole while its target resolves and dashed once it is gone. | this spec section 4 | `ambre_prose::ui::paint::cross_ref_tests::a_line_runs_under_a_reference` | none | verified |
| `PROSE-UI-739` | `OBS` | With a picture selected or the caret in a table of contents, Cross reference MUST be off, under a tooltip that asks for the caret in the text. | this spec section 4; `CHROME-727` | `ambre_prose::ui::why_off::tests::a_reference_asks_for_a_caret_in_the_text`; `ambre_app::shell::prose_picture::a_selected_picture_takes_no_cross_reference_and_says_so` -- wasm tier, the creation bar and the palette | none | verified |
| `PROSE-UI-084` | `INV` | A caret position MUST NOT fall inside the value a reference is drawn as. | this spec section 4; this spec section 5 | `ambre_prose::logic::xrefs::tests::a_reference_is_one_character_to_the_caret`; `ambre_prose::logic::layout::drawn_refs::tests::no_caret_falls_inside_a_reference`; `::a_caret_leaves_a_line_a_reference_wraps_on`; `ambre_prose::ui::input_tests::a_press_with_the_modifier_follows_a_reference_and_a_plain_one_places_the_caret` | none | verified |

### 1.2 Insert a cross reference

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-134` | `POST` | After the command, a reference naming the chosen target MUST sit at the position it was given. | this spec section 3; this spec section 4 | `ambre_prose::logic::xrefs::tests::a_reference_names_its_target_by_identity_and_writes_nothing_there`; `::the_resolved_list_names_where_each_reference_sits` | none | verified |
| `PROSE-UI-583` | `POST` | A picker MUST list the headings, the pictures and the notes of the document, ask what the reference shows, and insert the reference at the caret. | this spec section 4 | `ambre_app::shell::prose_ref::the_picker_refers_to_a_heading_from_the_keyboard` -- wasm tier, as the three after it; `::the_slash_menu_opens_the_picker_of_each_target`; `::the_picker_asks_what_the_reference_shows`; `::a_reader_inserts_no_reference`; `ambre_prose::logic::xrefs::tests::the_picker_lists_what_a_reference_can_name` | none | verified |
| `PROSE-UI-699` | `FRAME` | Escape, Cancel and a press outside MUST close the picker, write nothing and give the keys back to the page. | this spec section 4 | `ambre_app::shell::prose_ref::the_picker_closes_and_writes_nothing` -- wasm tier | none | verified |
| `PROSE-UI-694` | `POST` | After an insert, the caret MUST stand right after the reference. | this spec section 4 | `ambre_prose::logic::xrefs::tests::the_caret_follows_a_new_reference`; `ambre_app::shell::prose_ref::the_picker_refers_to_a_heading_from_the_keyboard` -- wasm tier; `ambre_app::shell::prose_ref::a_letter_typed_right_after_the_pick_is_kept` -- wasm tier | none | verified |
| `PROSE-UI-713` | `POST` | A press on Cross reference MUST open the picker, however short the press and however often it was closed. | this spec section 4 | `ambre_app::shell::prose_ref::the_picker_opens_again_after_a_close` -- wasm tier | none | verified |
| `PROSE-FEAT-135` | `FRAME` | Inserting a reference MUST NOT touch the target block: no anchor, no mark and no text is written there. | derived | `ambre_prose::logic::xrefs::tests::a_reference_names_its_target_by_identity_and_writes_nothing_there` | none | verified |

### 1.3 Click a reference

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-085` | `POST` | A press on a reference with the platform's modifier MUST bring its target into view. | this spec section 4, the press that follows | `ambre_prose::ui::input_tests::a_press_with_the_modifier_follows_a_reference_and_a_plain_one_places_the_caret` -- the modifier asks for the target, a plain press asks for nothing; `ambre_prose::logic::xrefs::tests::following_a_reference_reveals_its_target_and_writes_nothing` -- the request reveals the target | none | verified |
| `PROSE-UI-364` | `POST` | On a touch screen, a tap on a reference MUST place the caret and show a chip whose Go action brings its target into view. | this spec section 4, the press that follows | `ambre_prose::input_tests::a_tap_on_a_reference_places_the_caret_and_its_go_chip_follows` -- the tap places the caret and shows the chip, Go asks for the target; `ambre_prose::logic::xrefs::tests::following_a_reference_reveals_its_target_and_writes_nothing` -- the request reveals the target; `ambre_prose::chrome_ui::the_go_chip_sits_under_its_target_and_hands_back_go` -- the chip under the reference hands Go back | none | verified |
| `PROSE-UI-086` | `FRAME` | A click on a reference MUST NOT write to the document. | derived | `ambre_prose::logic::xrefs::tests::following_a_reference_reveals_its_target_and_writes_nothing` | none | verified |

* **Budget.** none of its own: a reference is resolved with the page it is drawn on, from the
  layout and the heading numbers the headings derive. Both figures are rows of
  `ambre-spec-budgets.md section 1`, owned by pagination and by the headings.
* **Boundary.** none of its own: a reference is a mark on the text, and `ZK-001` seals every
  payload before it leaves the client.
* **Verification.** 26 `verified`. The record's round trip is a unit test with no document
  (`PROSE-FEAT-072`, `PROSE-FEAT-128`); the rest drive the engine. `PROSE-FEAT-133` runs two peers:
  one deletes the target and undoes it, and the other sees the reference resolve again.

---

## 2. WHAT EACH USER SEES

Two peers over one reference. The last column names the test that plays the row, or the row it
rests on where none does.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| refers to a heading further down | -- | the reference and the heading's identity | the heading's page number, on both screens | `a_reference_shows_the_heading_number_and_the_page_of_its_target` |
| types a page of text above the target | -- | the text | the reference's page number one higher, on both screens | `a_page_reference_follows_its_target_to_a_later_page` |
| moves the target heading to another chapter | -- | the same identity, in a new place | the reference showing the new page, on both screens | `a_reference_shows_the_heading_number_and_the_page_of_its_target` |
| deletes the target | -- | the reference, with nothing to resolve | a broken reference on both screens, not a neighbour's number | `a_gone_target_breaks_the_reference_and_the_reference_stays` |
| undoes that deletion | -- | the target again | the reference resolving again, on both screens | `a_target_an_undo_restores_resolves_again_on_the_other_peer` |
| refers to a heading with a label of her own containing a colon | -- | the label, whole | the label as she typed it, on both screens | `a_label_holding_any_character_reads_back_whole` |

---

## 3. MODEL

**Containers.** None of its own. A reference is an inline mark on the text, declared in
`ambre-spec-prose-schema.md section 3`. Its value is the whole of what it stores.

**The value is a record, not a joined string:**

```rust
// ambre-prose/src/logic/document/xref.rs
/// What the reference mark stores: postcard prefixes a label with its length, and the bytes
/// are written in hex in the mark's string value (`PROSE-FEAT-072`).
#[derive(Serialize, Deserialize)]
struct Record {
    /// The target's own identity, never its text (`PROSE-FEAT-073`): the peer and the
    /// counter of its `TreeID`.
    peer:    PeerId,
    counter: OpCounter,
    kind:    CrossRefKind,
}

/// The hex text of a `Record`, as the mark stores it. It spells a label of the document, so it
/// has no `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct CrossRefMark(String);

pub fn encode(target: CrossRefTarget, kind: &CrossRefKind) -> CrossRefMark;
pub fn decode(value: &str) -> Option<(CrossRefTarget, CrossRefKind)>;

// ambre_prose::message. The variant's position is its stored code: a new kind is appended,
// never inserted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrossRefKind {
    /// The page the target starts on.
    PageNumber,
    /// The number the target is drawn with: a heading's derived one, or a note's.
    Number,
    /// A label the author wrote. It may hold any character, because the record
    /// carries its length rather than a separator.
    CustomText(String),
    /// The words of the target: the text of a heading, or the caption of a picture.
    Words,
}

/// What a reference names.
pub enum CrossRefTarget {
    Block(BlockId),
    Note(Id<Footnote>),
}
```

**A note is named by its own identity**, the one its call names. Its value is `n`, then the hex of a
record that holds the note and the kind. `n` is no hex digit, so no value of a block starts with it
(`PROSE-FEAT-513`). The number is read from the calls in document order, as the call itself reads it
(`features/ambre-spec-prose-footnotes.md`).

**A target with no words shows its page.** A picture may have no caption, and a heading may be
emptied. A long text is cut at 160 characters, because every read copies it (`PROSE-FEAT-512`).

The earlier form joined the target and the kind with a colon, which a label containing a colon
splits in the wrong place. Length-prefixing removes the class of defect rather than escaping it
(`PROSE-FEAT-072`).

**What is resolved, and when.** A page number is read from the current page layout; a section
number is the one the headings feature derives (`features/ambre-spec-prose-headings.md`,
`PROSE-FEAT-030`, `PROSE-FEAT-130`, `PROSE-FEAT-131`). Both are resolved when the page is drawn, so
both follow every edit above the target with no write (`PROSE-FEAT-129`).

**The broken reference.** When the target no longer resolves to a live block, the reference is
neither an error nor a deletion (`PROSE-FEAT-014`). The view draws a neutral broken mark, and the
mark stays in the document (`PROSE-FEAT-074`). An undo of the deletion therefore brings the
reference back on its own (`PROSE-FEAT-133`). A peer who retypes the heading does not, because a
new block is a new identity (`PROSE-FEAT-073`). A reference carrying its own label keeps
showing that label, because the label is in the reference and needs no target to be read
(`PROSE-UI-048`).

**The command** (`ambre_prose::message`, declared in `features/ambre-spec-prose-engine.md section 3`):

| Shape | Behaviour |
|---|---|
| `InsertCrossRef { block_id, pos, target, kind }` | a reference at a position, naming a block or a note (`PROSE-FEAT-134`, `PROSE-FEAT-135`) |

There is no command that edits a reference. A reference is changed by removing it and inserting
another, and it is deleted as one character with the text it sits in.

**The reference is a carrier character.** The insert writes one U+FFFC and marks it with the
record, so the reference is one character to the caret and is deleted whole (`PROSE-UI-084`). A
note's call is written the same way.

**Code:** `crates/ambre-prose/src/logic/document/xref.rs` encodes the record and resolves what it shows.
`crates/ambre-prose/src/logic/xrefs.rs` holds the insert, the list of the picker and the follow.
`crates/ambre-prose/src/ui/references.rs` holds the state of the picker and the line, and
`crates/ambre-prose/src/chrome/ref_picker.rs` is the element.
`crates/ambre-prose/src/logic/layout/ref_texts.rs` keeps what each reference shows between two layouts, and
`crates/ambre-prose/src/logic/layout/drawn_refs.rs` makes the text the shaper reads. The resolved list reaches
the view as `CrossRefsUpdated`, after an insert and at each pause in typing.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| Cross reference, in the creation bar, the palette or the slash menu | a picker under the caret: the headings, the figures and the notes, each with its page (`PROSE-UI-583`) |
| the same entry, with a picture selected or in a table of contents | is off, and says why (`PROSE-UI-739`) |
| letters in the field of the picker, then the arrows | narrow the list, then move in it (`PROSE-UI-583`) |
| "The reference shows", in the picker | a heading: its text, its page, its number or own words. A picture: its caption, its page or own words. A note: its number, its page or own words (`PROSE-UI-583`) |
| Enter, Insert, or a double press on a row | the reference is inserted, and the caret goes after it (`PROSE-UI-694`) |
| Escape, Cancel, or a press outside | the picker closes and nothing is written (`PROSE-UI-699`) |
| a press with the platform's modifier on a reference | moves the view to its target (`PROSE-UI-085`), and writes nothing (`PROSE-UI-086`) |
| a plain press on a reference | places the caret, as on any character (`PROSE-UI-084`) |
| a tap on a reference, on a touch screen | places the caret and shows a chip whose Go action follows (`PROSE-UI-364`) |
| deleting the character | removes the reference (`PROSE-UI-491`) |

A broken reference is drawn as `[?]`, or as its own label (`PROSE-FEAT-014`). The line under a
reference shows on the screen alone (`PROSE-UI-695`).

**The page menu has no entry for it.** With nothing selected, that menu holds the clipboard alone
(`CHROME-358`). While the user suggests changes, the entry of the bar is off and says why, as the one
of a note.

A reference is drawn as its resolved value and behaves as one character to the caret. It is
selected whole and deleted whole, and no caret position falls inside it (`PROSE-UI-084`).

**The press that follows.** A reference sits in text the author edits, as a link does. So a plain
press places the caret, and a press with the platform's modifier follows, as for a link
(`PROSE-UI-070`, `PROSE-UI-085`). Word and Writer ask Ctrl+click for both
(`research/ambre-prose-choices-study.md` section 3). A touch screen has no modifier: a tap places
the caret and shows a chip whose Go action follows (`PROSE-UI-364`). The owner ruled both on
2026-12-10.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The target is named by its identity | naming the target by its text | it breaks the moment the heading is reworded, and matches the wrong heading when two read alike. A block's identity survives a move, an indent and a regroup, and nothing else in the document has that property (`PROSE-FEAT-073`) |
| The value is a length-prefixed record | joining the target and the kind with a separator | a label is free text and may contain that separator, so the parse splits in the wrong place. Length-prefixing makes the parse independent of the content, so no label can be misread (`PROSE-FEAT-072`) |
| The displayed value is resolved when the page is drawn | storing the resolved number in the mark | it is wrong one keystroke later and races between two peers. A page number and a heading number are facts about a layout and an outline, both of which change on edits far from the reference, so resolving late keeps it out of the merge path |
| The shaper reads the text shown in the place of the character, and the run maps each character of the document to where it starts there | a box as wide as the text, as the number of a note takes | a box never wraps, and the words of a heading may be longer than a line (`PROSE-UI-686`) |
| The broken sign holds no word | "missing reference", in the language of the reader | the sign takes room in the line. Two readers of two languages would break their pages at two places |
| A layout keeps what each reference shows, and a pause or an edit of the structure resolves them again | resolving every reference at every key | a key pays for the paragraph it changes. A reference to a page shows an ellipsis until a layout has placed its target |
| A broken reference is kept, not removed | deleting the mark when the target dies | it loses the author's pointer permanently on a remote peer's edit. The deletion may be a mistake, a concurrent edit or an undo away from being reversed, and keeping the reference makes the repair automatic (`PROSE-FEAT-074`) |
| A broken reference never resolves to a neighbour | resolving to the nearest surviving block | it produces a reference that is confidently wrong. A neighbour is a different block, and a reference silently pointing somewhere else is worse than one visibly broken, because the reader has no way to know it moved (`PROSE-FEAT-014`) |
| A label survives its target | showing the broken mark for every kind | it throws away a label the reference is carrying. The label is the reference's own text, so nothing about it depends on the target existing (`PROSE-UI-048`) |
| A reference is one atom to the caret | letting the caret enter the resolved text | it offers an edit that cannot be written anywhere: the displayed text is derived, so a caret inside it is a position in a string that is not in the document |

---

## 6. NOT BUILT, AND NOT YET RULED

* **Nothing rules on a reference to a table or to a paragraph.** The stored value names any block,
  so each is representable. Its words are the text of the block, and a table holds none.
* **A reference to a numbered item shows no label of its own.** A page number and a heading number
  resolve to a bare figure. Nothing says whether "see" or "page" is drawn with it or typed by
  the author.
* **The import path drops what this document keeps.** `features/ambre-spec-prose-engine.md section 3`
  states that a reference whose target does not resolve is dropped at import validation, while
  `PROSE-FEAT-074` keeps a broken reference in the document. Which rule applies to a file being
  opened is undecided.
* **Two peers may lay out the same document differently**, and every page number here rests on
  their agreeing. The gap is `features/ambre-spec-prose-pagination.md section 5`, and the table of
  contents and the comments rest on it too. It lands with the `Two peers read the same page number`
  Story (`ambre-roadmap.md` E5).
* **Nothing lists the references to a block.** An author deleting a heading is told nothing about
  the references that will break, and no command answers the question.
* **A bookmark is a second kind of target, designed and unbuilt.** The deferred design marks a
  range with an identity and keeps the author's name for it in `annots`. Two bookmarks may share
  a display name and still resolve to one place. The annotation entry already carries the three
  fields (`ambre-spec-prose-schema.md section 3`), and no mark key does. Nothing says what a
  reference to a bookmark renders, which is the question this feature would inherit.
* **A citation is a third, and it needs a store this feature does not own.** The deferred design
  puts the sources in a `bibliography` map and marks each citation with the source's key. It
  formats both the citation and the generated list on demand from the chosen style. The container
  is declared and unwritten (`ambre-spec-prose-schema.md section 3`), and the mark key is not
  declared at all. The generated list is a derived block like the table of contents rather than a
  reference.
  Both designs are the `The later writing set` Story (`ambre-roadmap.md` POST-V1).
