# AMBRE -- FEATURE: BLOCK MOVES

**Type:** Vertical (feature)

> A key moves the paragraph, the item, the picture or the table of the caret past the block before
> it or after it. One undo puts it back.

The levels of a list belong to `features/ambre-spec-prose-lists.md`. The rows and the columns of a
table belong to `features/ambre-spec-prose-table-configuration.md`.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-702` | `OBS` | The two moves MUST be off, with their reason, in a header, in a footer, in a note and while the user suggests changes. | this spec section 4; `CHROME-727` | `ambre_prose::ui::why_off::tests::a_block_moves_in_the_page_alone`; `ambre_app::shell::prose_move::a_move_is_off_while_the_user_suggests` -- wasm tier | none | verified |

### 1.2 Move with a key

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-700` | `POST` | The chord, the action of the panel and the palette entry of a move MUST each move the block of the caret, or every block the selection touches. | this spec section 4; `CHROME-730` | `ambre_app::shell::prose_move::a_chord_moves_the_block_of_the_caret` -- wasm tier; `ambre_app::shell::prose_move::a_chord_moves_every_block_of_the_selection` -- wasm tier; `ambre_app::shell::prose_move::the_panel_and_the_palette_move_the_block` -- wasm tier; `ambre_app::shell::prose_move::a_table_and_an_item_move` -- wasm tier; `ambre_app::shell::prose_move::a_reader_moves_nothing` -- wasm tier | none | verified |
| `PROSE-UI-701` | `POST` | A move that takes the caret out of the window MUST scroll the page to it. | this spec section 3 | `ambre_app::shell::prose_move::a_moved_block_stays_in_view` -- wasm tier | none | verified |
| `PROSE-UI-706` | `POST` | With a picture, a rule or a page break selected, a move MUST take that object, and leave the paragraph of the caret where it is. | this spec section 4; `PROSE-UI-704` | `ambre_prose::ui::input_tests::object::a_move_takes_the_selected_object` | none | verified |
| `PROSE-192` | `POST` | A move MUST take the blocks past one block of the same parent, in their order, as one undo step. | this spec section 3 | `ambre_prose::logic::block_moves::tests::a_block_goes_past_one_neighbour`; `ambre_prose::logic::block_moves::tests::the_blocks_of_a_selection_move_as_one`; `ambre_prose::logic::block_moves::tests::two_people_move_and_write_in_one_block` | none | verified |
| `PROSE-194` | `POST` | A move from a cell MUST take the whole table. | this spec section 3 | `ambre_prose::logic::block_moves::tests::a_table_moves_whole` | none | verified |
| `PROSE-195` | `POST` | A move of a list item MUST take the items nested under it. | this spec section 3 | `ambre_prose::logic::block_moves::tests::an_item_takes_its_items_along` | none | verified |
| `PROSE-193` | `FRAME` | With no block on that side, or in a header, a footer or a note, a move MUST NOT write anything. | this spec section 3 | `ambre_prose::logic::block_moves::tests::a_block_at_the_end_stays`; `ambre_prose::logic::block_moves::tests::a_header_and_a_suggestion_move_nothing` | none | verified |

* **Budget.** none of its own. A move is one edit of the document, inside the budgets of
  `ambre-spec-budgets.md section 1`.
* **Boundary.** none: the place of a block is sealed with the document (`ZK-001`).
* **Verification.** 8 `verified`. The chords, the panel and the palette run on the wasm tier, from
  the key or the press to the document. The rules of a move run on the host.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| presses Alt+Shift+Up in the third paragraph | types in that paragraph | the paragraph in the second place, with the letters of Bob | one paragraph, moved, with both changes | `two_people_move_and_write_in_one_block` |
| moves a paragraph up | moves the same one down, at the same time | one of the two places | the paragraph once, at the same place on both screens | `two_people_move_and_write_in_one_block` |

---

## 3. MODEL

**Containers.** This feature owns none. A move changes the place of a node in the tree of blocks,
and the node keeps its id. So its text, its comments, the references to it and the caret go with it.

```rust
// ambre-prose/src/message/toolbar.rs

/// The way a chord moves the blocks.
pub enum MoveStep {
    Up,
    Down,
}
```

**Steps, for one move:**

1. the blocks from one end of the selection to the other are read. An end in a cell stands for its
   table (`PROSE-194`);
2. the nearest parent both ends share is found, and the children of it that hold them move. An item
   goes with the items under it (`PROSE-195`);
3. each goes past the child before the first, or after the last, in one commit (`PROSE-192`);
4. the next layout shows the caret in its new place, and the page follows it (`PROSE-UI-701`).

**Code:** `crates/ambre-prose/src/logic/block_moves.rs` holds the move.
`crates/ambre-prose/src/ui/block_moves.rs` holds what the keys ask for.

---

## 4. SURFACE

| Trigger | What happens |
|---|---|
| Alt+Shift+Up, Alt+Shift+Down | the block goes up or down one place, and the caret goes with it (`PROSE-UI-700`) |
| Move up, Move down, in the Actions section of the panel | the same (`PROSE-UI-700`) |
| Move up, Move down, in the palette | the same (`PROSE-UI-700`) |

On a phone, the panel is a sheet at the bottom of the screen, and its Actions hold the two moves.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| An item moves among the items of its parent | the first nested item goes out to the level above | a move would change the level of an item, which Tab does (`features/ambre-spec-prose-lists.md`) |
| A move is off while the user suggests changes | a suggested move | a suggestion marks text, and a move changes none |

---

## 6. NOT BUILT, AND NOT YET RULED

* **No handle in the margin drags the block.** It is on the roadmap, as the
  `A block moves by a handle` Story (`ambre-roadmap.md`).
