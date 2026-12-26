# AMBRE -- FEATURE: HEADINGS

**Type:** Vertical (feature)

> Six levels of section title. Each one carries its level and nothing else. The number in front of
> it, and its place in the outline, are computed from the document order when the page is drawn.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-030` | `OBS` | The number drawn in front of a heading MUST be the one its position implies, read from the headings before it in document order. | this spec section 3 | `ambre_prose::logic::document::numbering::tests::a_heading_is_numbered_by_the_headings_before_it` -- it reads the numbers off a six-heading document; `ambre_prose::logic::document::numbering::tests::an_insertion_renumbers_what_follows_it`; `::one_heading_reads_the_same_number_as_the_walk`; `::a_block_that_is_no_heading_has_no_number` | none | verified |
| `PROSE-FEAT-090` | `INV` | The document MUST NOT hold a heading's number, nor its place in the outline. | this spec section 3; this spec section 5 | `ambre_prose::logic::document::numbering::tests::numbering_leaves_the_document_untouched` -- it compares the whole document value across a numbering pass; `::an_insertion_renumbers_what_follows_it` -- the heading after it is not written to; structural -- no container of section 3 carries a number or an outline place | none | verified |
| `PROSE-FEAT-029` | `OBS` | A heading whose stored level is outside one to six MUST be numbered as the nearest level inside it. | this spec section 3 | `ambre_prose::logic::document::numbering::tests::a_level_outside_the_range_is_numbered_at_the_nearest_one` -- it stores a zero and a nine the way an import does, and reads the numbers back | none | verified |
| `PROSE-FEAT-091` | `INV` | The stored level MUST stay the level the document carries: no numbering pass and no export MUST rewrite it to the level it was read as. | this spec section 3 | `ambre_prose::logic::document::numbering::tests::a_level_outside_the_range_is_numbered_at_the_nearest_one` -- it reads the stored levels back after the pass; `::numbering_leaves_the_document_untouched`; `ambre_prose::logic::interop::apply::tests::the_walk_keeps_a_stored_level_outside_the_range` -- the export reads the stored level; `ambre_convert::engine::prose::md_write::tests::a_level_beyond_six_is_spelled_six_and_reported` | none | verified |
| `PROSE-FEAT-031` | `INV` | A level MUST reach a block only through a typed command; it MUST NOT be written as an untyped attribute. | this spec section 3 | type-level -- a level reaches a block through `BlockInit::Heading` and `ProseCommand::SetHeadingLevel` alone, and neither carries an untyped attribute name | none | verified |
| `PROSE-UI-587` | `OBS` | `Ctrl+Alt+1` to `Ctrl+Alt+6` MUST run the command of their level, read from the key and not from its character. | this spec section 4; `CHROME-387` | `ambre_prose::ui::commands::tests::each_heading_chord_resolves_to_its_level` -- no other command holds one of the six; `ambre_app::platform::browser::tests::ctrl_alt_and_a_digit_set_a_heading_and_altgr_types_its_sign` -- wasm tier, a real key event per level, on an English and a French keyboard, and held down | none | verified |
| `PROSE-UI-589` | `OBS` | The style lists, the palette and the list of shortcuts MUST show the chord of each heading level they offer. | this spec section 4; `CHROME-371` | `ambre_app::shell::prose_entries::the_heading_chords_set_a_level_and_give_the_body_back` -- wasm tier, the rows of the style list of the bar, and the command run from the palette; `ambre_prose::ui::commands::tests::each_heading_chord_resolves_to_its_level` -- the table the palette and the list of shortcuts read, and the chord of each kind | none | verified |

### 1.2 Turn a paragraph into a heading, or change its level

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-094` | `PRE` | The level a command carries MUST be one to six; a level outside that range reaches the document through an import alone. | this spec section 3 | type-level -- `BlockInit::Heading` and `ProseCommand::SetHeadingLevel` carry a `HeadingLevel`, an enum of the six levels, so no command can name another | none | verified |
| `PROSE-FEAT-092` | `POST` | After the command, the block MUST be a heading of the level asked for, or a paragraph when the level is taken away. | this spec section 4 | `ambre_prose::logic::blocks::tests::a_level_makes_a_heading_and_taking_it_away_makes_a_paragraph` -- it drives the gesture both ways and reads the type back | none | verified |
| `PROSE-FEAT-093` | `FRAME` | Setting a level MUST NOT touch the block's text, its place in document order, or the level of any other block. | derived | `ambre_prose::logic::blocks::tests::setting_a_level_leaves_every_other_block_as_it_was` -- it reads the neighbour text, type and document order back | none | verified |
| `PROSE-UI-588` | `POST` | A heading command MUST give its level to every paragraph the selection touches, or the body when each one has that level already. One undo MUST take it back. | this spec section 4; `PROSE-UI-189` | `ambre_prose::ui::input_tests::a_heading_command_sets_its_level_then_gives_the_body_back`; `ambre_prose::logic::selection::tests::suggestion_mode_refuses_a_heading_command_as_it_does_the_style_list`; `ambre_app::shell::prose_entries::the_heading_chords_set_a_level_and_give_the_body_back` -- wasm tier, from the keys, for each level | none | verified |
| `PROSE-UI-591` | `FRAME` | A character typed with AltGr on the key of a digit MUST NOT set a level. | this spec section 4; `PROSE-UI-539` | `ambre_app::platform::browser::tests::ctrl_alt_and_a_digit_set_a_heading_and_altgr_types_its_sign` -- wasm tier, the browser keeps the key, so the character is typed | none | verified |

### 1.3 List the headings

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-FEAT-482` | `OBS` | The headings list MUST hold each heading of the body that holds text, in document order, with its level and its text on one line. A heading in a band or a note, and an empty one, MUST be left out. | this spec section 3, the headings list | `ambre_prose::logic::document::headings::tests::the_list_holds_each_heading_with_its_level_and_its_block` -- an empty heading left out, and a document with none; `ambre_prose::logic::document::headings::tests::a_heading_in_a_cell_names_its_table`; `ambre_prose::logic::document::headings::tests::a_heading_in_a_note_is_left_out` | none | verified |
| `PROSE-FEAT-483` | `OBS` | After a pause of the edits, the headings list MUST be the one of the document as it stands. That holds after an edit of this user, an undo, a redo, an edit of a peer and an open. | this spec section 3, the headings list | `ambre_prose::logic::document::headings::tests::the_list_follows_local_edits_undo_redo_and_a_peer` -- two converged peers read the same list after each step | none | verified |
| `PROSE-FEAT-484` | `INV` | A keystroke and a delta of a peer MUST NOT read the headings of the document again. | this spec section 3, the headings list; `PROSE-FEAT-124` | `ambre_prose::logic::document::headings::tests::a_key_and_a_remote_change_list_nothing` -- neither answers a list, and the pause after them does | none | verified |

* **Budget.** the heading numbering, shared with the list ordinals in one row of
  `ambre-spec-budgets.md section 1`: both walk the block tree once per layout. The headings list
  has its own row there.
* **Boundary.** none of its own: a heading is a block like any other, and `ZK-001` seals every
  payload before it leaves the client.
* **Verification.** 15 `verified`. The numbering is a pure read over the block tree, so a test
  builds a document and reads the numbers back. `PROSE-FEAT-031` and `PROSE-FEAT-094` are
  compiler-held: an untyped attribute write is a variant that is not there, and a command names
  one of six levels. The Markdown export reads the stored level.

---

## 2. WHAT EACH USER SEES

Two peers over one outline. No test resolves yet: the last column names the row each row rests on.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| inserts a level-two heading in the middle | -- | one more block, no number anywhere | every following heading renumbered, on both screens | none -- `PROSE-FEAT-030` |
| promotes a heading from level three to two | promotes the same one to level one | one level, the later of the two | the same number in front of it on both screens | none -- `PROSE-FEAT-030` |
| opens a document imported with a level of zero | -- | the level as it was imported | the heading numbered as a level one | none -- `PROSE-FEAT-029` |
| exports that document again | -- | the level still as it was imported | the original level in the exported file | none -- `PROSE-FEAT-091` |
| deletes a level-one heading | types under the level-two heading below it | the deletion and the text | the remaining headings renumbered around the hole | none -- `PROSE-FEAT-030` |

---

## 3. MODEL

**Containers.** None of its own. A heading is a block of the movable tree carrying a level
attribute, declared in `ambre-spec-prose-schema.md section 3`.

**The number in front of a heading** is a vector, one component per level: the third
second-level heading under the first first-level one is `1.2.1`. It is derived from the headings
that precede the block in document order (`PROSE-FEAT-030`) and stored nowhere
(`PROSE-FEAT-090`).

```rust
/// The number of a heading, as one counter per level; `None` for a
/// block that is no live heading.
pub fn compute_heading_number(tree: &LoroTree, heading_id: &TreeID) -> Option<HeadingNumber>;

/// The stored level of a block, when it is a heading. Raw: the numbering reads
/// `StoredLevel::clamped`, not this (`PROSE-FEAT-029`).
fn heading_level_of(tree: &LoroTree, id: &TreeID) -> Option<StoredLevel>;
```

**A level out of range.** The format documents one to six, and an import is the only way in for a
level outside it (`PROSE-FEAT-094`). A document can arrive carrying zero, seven or more. It is
numbered as the nearest level in range (`PROSE-FEAT-029`), and the stored level stays as it came
(`PROSE-FEAT-091`).

| The stored level | Numbering reads | The export writes |
|---|---|---|
| one to six | the level itself | the level itself |
| zero | one | zero |
| above six | six | the stored level |

Without the clamp, a level of zero indexes the counter vector below its first component.

**Creating and changing one** (`ambre_prose::message`, declared in
`features/ambre-spec-prose-engine.md section 3`):

| Shape | Carries |
|---|---|
| `InsertBlock { init: BlockInit::Heading { level }, .. }` | the level, mandatory at creation |
| `SetHeadingLevel { block_id, level }` | the new level, or `None` to take it away |

Both are typed, so no path can create a heading without a level or write a level onto a block that
is not one (`PROSE-FEAT-031`). Taking the level away leaves a paragraph: the style picker offers the
six levels and the paragraph beside them, so one command carries both directions. What each leaves behind is
`PROSE-FEAT-092`, and what neither may touch is `PROSE-FEAT-093`. A block that is neither a
paragraph nor a heading is refused.

**The headings list** is every heading of the body, for a reader who moves by section
(`PROSE-FEAT-482`). It is derived, and the document never holds it (`PROSE-FEAT-090`).

```rust
/// One heading of the navigation list. Nothing here is persisted.
pub struct HeadingEntry {
    pub block_id: BlockId,
    /// The block a layout places for it: the table that holds the heading,
    /// else the heading itself.
    pub placed: BlockId,
    pub level: HeadingLevel,
    /// The heading's own text on one line, never empty.
    pub text: String,
}
```

The Logic thread reads the list at the pause that recounts the words, and sends it as
`HeadingsUpdated` (`PROSE-FEAT-483`). The path of a keystroke reads nothing, so a long document
types as fast as a short one (`PROSE-FEAT-484`). The view says which heading the reader is in, and
jumps to one (`features/ambre-spec-prose-viewport.md section 2`).

The list carries no heading number (`PROSE-UI-552`), and leaves out a heading with no text. A
heading in a cell names its outermost table, since a layout places the table and not the cell.

**What reads this feature.** The table of contents reads the outline
(`features/ambre-spec-prose-table-of-contents.md`). Pagination reads the heading's own settings for
its keep-with-next rule (`features/ambre-spec-prose-pagination.md`), and the cross references read
the number (`features/ambre-spec-prose-cross-references.md`). None of the three stores what it read.

**Code:** `crates/ambre-prose/src/logic/document/numbering.rs` for the walk,
`crates/ambre-prose/src/logic/document/headings.rs` for the headings list, and
`crates/ambre-prose/src/logic/blocks.rs` for the two writing paths.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the style control of the format bar | turns the paragraph into a heading of the chosen level, or back into a paragraph (`PROSE-UI-189`) |
| `Ctrl+Alt+1` to `Ctrl+Alt+6` | sets the level on each paragraph selected, or gives the body back (`PROSE-UI-588`) |
| the slash command | inserts a heading of the chosen level (`PROSE-UI-093`, `PROSE-FEAT-092`) |

**The chord of a level is the one of Google Docs**, `Cmd+Option` with the digit on a Mac. Google Docs
gives the body back on `Ctrl+Alt+0`. Here that chord fits the window (`CHROME-387`), so the chord of
the level itself gives the body back (`PROSE-UI-588`). The Logic thread reads the levels, not the
view: a second press can leave before the view hears of the first. Suggestion mode refuses the
command, as it refuses the style list (`PROSE-FEAT-300`).

The appearance of each level -- its size, its spacing, its weight -- is the built-in settings of
the block type. The cascade resolves them
(`features/ambre-spec-prose-inline-styles.md section 3`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The number is computed from document order | storing the number on the heading | it turns inserting a section into rewriting the outline: a stored number is wrong for every heading after an insertion, so it is rewritten down the document on each one -- a write per heading, per edit, per peer, and a merge of numbers on top. Computed, two peers cannot disagree, because both read the same order |
| An out-of-range level is clamped for numbering and kept as stored | rewriting the level on import | it loses what the file said and makes the round trip lossy. The two duties conflict: numbering needs a level in range or it indexes outside its counters, and a lossless export needs the level the file arrived with, so splitting them by read and write satisfies both |
| The level is part of creating the block | a generic block insert followed by a level write | a heading created without a level needs a default and a follow-up command to correct it -- two writes for one gesture, and a window in which the document holds a heading nobody asked for |
| A heading holds its level and nothing else | storing the outline path on the heading | it is the stored-number defect one level up. The number, the place in the outline and the appearance are all derived from levels and order, so storing any of them is a second copy that a concurrent edit puts out of step |
| The headings list is read at a pause | reading it again on each keystroke | it walks every block of the document for a list that a key in a paragraph does not change. A pause of half a second is the delay the word count already has, and the reader of a list does not type in it |

---

## 6. NOT BUILT, AND NOT YET RULED

* **Nothing rules on a skipped level.** A level-one heading followed by a level-three one has no
  defined number. Whether the missing level counts as zero, is skipped, or is treated as the level
  above is undecided. The table of contents reads whatever the numbering produces.
* **Numbering has no format.** The number is a vector of counters, and no rule says how it is
  rendered. Nothing names the separator, whether a trailing separator is written, or whether a
  level may be lettered rather than numbered.
* **Numbering cannot be turned off per heading.** The table of contents carries a switch for the
  whole document (`features/ambre-spec-prose-table-of-contents.md`); a single unnumbered heading
  has no representation.
* **Nothing rules on a heading inside a table cell or a footnote.** Both hold ordinary blocks, so a
  heading can be created there, and the numbering walk does not say whether it counts.
