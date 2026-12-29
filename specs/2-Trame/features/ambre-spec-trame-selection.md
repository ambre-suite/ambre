# AMBRE -- FEATURE: SELECTION AND NAVIGATION
**Type:** Vertical (feature)

> A user points at a cell, sweeps a rectangle, adds a second one with a modifier, or takes a whole
> column from its header. Every command that acts on a range -- merge, sort, fill, style, delete --
> acts on what that selection covers. The keyboard reaches all of it without the mouse.

Selection is local view state: it writes nothing to the document and reaches no collaborator. What
a collaborator changes is the data underneath it, which is what section 2 is about.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-031` | `INV` | A cell covered by two selected rectangles MUST be acted on once. | this spec section 3 | `ambre_trame::ui::grid::tests::group1::selected_cells_enumerates_and_dedups` -- it covers the enumeration two paths read, the clear and the `Ctrl`+`Enter` fill, which carry their cells | none | verified |
| `TRAME-UI-032` | `INV` | A range operation MUST act on the rectangle the user selected, never on the active cell alone. | this spec section 3 | `ambre_trame::logic::tests::group4::sort_selection_resolves_against_tracked_selection` -- a `SetActiveCell` reporting A1:B3, then a parameterless `SortSelectionAsc`, sorts the three rows; `ambre_trame::ui::view::view_tests::entries::a_clear_reaches_each_selected_cell_in_one_command` | none | verified |
| `TRAME-UI-129` | `INV` | A range operation MUST act on every rectangle the user selected, not on the live one alone. | this spec section 4 | `ambre_trame::logic::tests::group4::disjoint_selection_styles_every_rectangle` -- a `SetActiveCell` reporting A1 and C3, then a `SetCellStyle`, bolds both blocks | none | verified |
| `TRAME-UI-336` | `INV` | A whole column, row or sheet that is selected MUST be read as every line it takes, and never as its first cell or its first line. | this spec section 3, what a rectangle takes | `ambre_trame::ui::view::view_tests::moved_lines::bands::a_header_names_its_whole_line`; `ambre_trame::ui::view::view_tests::moved_lines::bands::a_header_asks_for_the_totals_of_its_line`; `ambre_trame::ui::view::view_tests::moved_lines::bands::a_cell_joins_a_column_and_stays_a_cell`; `ambre_trame::ui::view::view_tests::moved_lines::bands::a_merged_head_leaves_the_column_selected`; `ambre_trame::ui::view::view_tests::moved_lines::bands::a_name_of_a_column_holds_the_column`; `ambre_trame::ui::view::view_tests::moved_lines::bands::a_chart_and_an_insert_read_the_columns` -- each from a real press on a header | none | verified |
| `TRAME-UI-035` | `INV` | A selection MUST NOT be written to the document. | `ambre-spec-ui.md section 2` | structural -- `Selection` lives in `ui/grid/`, which `TRAME-UI-001` forbids any document access. The Logic thread keeps its own copy, and there the argument is an enumeration: the field is private and its ten readers each resolve a geometry | none | verified |
| `TRAME-UI-130` | `INV` | A selection MUST NOT reach a peer. | `ambre-spec-ui.md section 2` | `ambre_trame::logic::tests::group4::a_selection_reaches_no_peer` | none | verified |
| `TRAME-UI-034` | `OBS` | A lone selected cell MUST show the active border. | this spec section 4 | `ambre_trame::ui::renderer::tests::draw_overlay_draws_headers_and_active_border` -- one 2px stroke in the selection colour; `::multi_cell_selection_fills_and_outlines_each_range` -- the other side, that a multi-cell selection draws no border beyond the outline of each rectangle | none | verified |
| `TRAME-UI-212` | `OBS` | A multi-cell selection MUST outline each of its rectangles in a 2 px stroke of the selection colour. | this spec section 4, the marks of the selection; `TRAME-UI-034` | `ambre_trame::ui::renderer::tests::multi_cell_selection_fills_and_outlines_each_range` -- two rectangles, two strokes of 2 px | none | verified |
| `TRAME-UI-213` | `OBS` | The head of the column of the active cell MUST read in the selection colour, and every other head in the colour of the headers. | this spec section 4, the marks of the selection; `TRAME-UI-045` | `ambre_trame::render::tests::col_headers_draw_bg_separator_and_active_tint` -- one run of glyphs in the selection colour | none | verified |
| `TRAME-UI-131` | `OBS` | A lone selected cell MUST show no range fill behind it. | this spec section 4 | `ambre_trame::ui::renderer::tests::a_lone_selected_cell_shows_no_range_fill` | none | verified |
| `TRAME-UI-340` | `OBS` | Whole lines MUST show no fill handle. | this spec section 3, what a rectangle takes | `ambre_trame::ui::grid::tests::group1::whole_lines_show_no_fill_handle` | none | verified |
| `TRAME-UI-019` | `INV` | A remote cursor MUST NOT force a viewport re-derive. | this spec section 3; `PRESENCE-018` | not built | unbuilt -- lands with the `Grid surface` Story (`ambre-roadmap.md` E6). The half about leaving no trace in the document is `PRESENCE-001` | unimplemented |

### 1.2 Move or extend the selection

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-030` | `POST` | Extending a selection MUST move its far corner alone and keep the active cell on the anchor, the corner the user set first. | this spec section 4; `audits/mockup-comparison-2026-12-02.md section 9` | `ambre_trame::ui::grid::tests::group1::move_with_extend_keeps_anchor` -- the active cell stays on the anchor through two extensions, the far corner steps on, and a plain move leaves the active cell; `::selection_extend_disjoint_and_membership`; `ambre_trame::ui::view::view_tests::the_name_box_names_the_range_and_the_bar_shows_the_anchor` -- through the key map; `ambre_trame::ui::view::view_tests::entries::shift_extends_from_the_keys_and_from_a_header` | none | verified |
| `TRAME-UI-210` | `POST` | A press on the active cell of a range MUST collapse the selection onto that cell. | this spec section 4 | `ambre_trame::ui::view::view_tests::a_press_on_the_anchor_collapses_the_range` | none | verified |
| `TRAME-UI-132` | `FRAME` | A move that does not extend MUST NOT keep a rectangle the modifier committed. | this spec section 4 | `ambre_trame::ui::grid::tests::group1::selection_extend_disjoint_and_membership` -- after two rectangles, a plain `move_to` leaves a single cell; `::single_cell_selection_tracks_active` -- the arrow path | none | verified |
| `TRAME-UI-182` | `POST` | With no session open, an arrow or `Tab` MUST move the active cell one cell its way. | this spec section 4 | `ambre_belt::trame_grid::tests::the_arrows_and_tab_move_the_active_cell` -- in the browser, the live region names each cell in turn | none | verified |
| `TRAME-UI-298` | `POST` | With no session open, each jump key MUST land on the cell that section 4 names for it. | this spec section 4 | `ambre_trame::ui::view::view_tests::entries::each_jump_key_lands_where_the_table_says` -- `Enter` and `Tab` with `Shift`, the page keys, `Home` and `End`, each with the jump modifier | none | verified |
| `TRAME-UI-388` | `POST` | `End` and its jump MUST reach the last cell with content of the whole row and of the whole sheet, the rows the page never loaded included. | this spec section 4 | `ambre_trame::logic::tests::group4::the_end_of_the_content_is_read_on_the_whole_sheet`; `ambre_trame::ui::view::view_tests::entries::each_jump_key_lands_where_the_table_says` -- the last cell is a thousand rows below the page | none | verified |
| `TRAME-UI-389` | `FRAME` | A jump whose answer comes after the cursor moved, or after an editor opened, MUST move nothing. | this spec section 4 | `ambre_trame::ui::view::view_tests::entries::a_late_jump_leaves_the_cursor_where_the_user_put_it` | none | verified |
| `TRAME-UI-397` | `POST` | `Ctrl` with an arrow MUST land on the last filled cell of the block, else on the next filled cell, else on the last line of the sheet. | this spec section 4, ruled by the owner on 2026-12-29 | `ambre_trame::logic::content_end::tests::a_jump_stops_at_each_edge_of_a_block` -- each way, from inside a block, from its edge and from an empty cell; `ambre_trame::logic::content_end::tests::a_jump_reads_what_the_sheet_holds_now`; `ambre_trame::ui::view::view_tests::entries::ctrl_and_an_arrow_go_to_the_edge_of_the_block` -- from the key and from the palette, four hundred rows below the page; `ambre_app::shell::trame_entries::the_jumps_reach_the_edge_of_the_block` -- wasm tier, from the page | none | verified |
| `TRAME-UI-398` | `POST` | `Ctrl+Shift` with an arrow MUST extend the selection to where the line of the active cell sends the jump. | this spec section 4, ruled by the owner on 2026-12-29 | `ambre_trame::logic::content_end::tests::an_extension_reads_the_line_of_the_active_cell` -- a blank in the column of the far corner stops nothing; `ambre_trame::ui::view::view_tests::entries::ctrl_and_an_arrow_go_to_the_edge_of_the_block`; `ambre_app::shell::trame_entries::the_jumps_reach_the_edge_of_the_block` -- wasm tier, from the page | none | verified |
| `TRAME-UI-399` | `FRAME` | `Ctrl` with an arrow in an open editor MUST NOT move the active cell. | this spec section 4, ruled by the owner on 2026-12-29; `TRAME-UI-298` | `ambre_trame::ui::view::view_tests::entries::ctrl_and_an_arrow_stay_in_an_open_editor` | none | verified |
| `TRAME-UI-400` | `POST` | A jump MUST read the rows that show alone, as if no hidden row stood between them. | this spec section 4, ruled by the owner on 2026-12-29 | `ambre_trame::logic::content_end::tests::a_jump_passes_over_the_rows_a_filter_hides` -- a block goes on across the hidden rows, and a hidden cell is no stop | none | verified |
| `TRAME-UI-401` | `POST` | A jump MUST count a merged block as one cell, filled on each line it covers. | this spec section 4, ruled by the owner on 2026-12-29; `TRAME-UI-009` | `ambre_trame::logic::content_end::tests::a_jump_takes_a_merged_block_as_one_cell` | none | verified |

### 1.3 Take a whole column or row from its header

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-033` | `FRAME` | A whole-column or whole-row selection MUST NOT require the document height from the UI thread. | this spec section 4 | `ambre_trame::ui::grid::tests::group1::axis_report_carries_the_band_not_the_cache` -- the `SetActiveCell` built from a band carries its kind and no perpendicular extent; `ambre_trame::logic::tests::group4::selection_stats_covers_the_whole_band` -- the Logic thread resolves that extent to the used range; `ambre_trame::ui::view::view_tests::entries::a_press_on_a_header_takes_whole_lines` | none | verified |
| `TRAME-UI-337` | `POST` | A rule, a protection or a name put on a whole line MUST cover the lines added later. | this spec section 3, what a rectangle takes; `TRAME-430` | `ambre_trame::ui::view::view_tests::moved_lines::bands::a_rule_on_a_column_covers_the_rows_to_come`; `ambre_trame::ui::view::view_tests::moved_lines::bands::a_protected_column_is_closed_on_every_row` -- another member writes on no row of it, one past the used range included | none | verified |
| `TRAME-UI-338` | `POST` | A clear, a fill, a copy, a print, a sort or a border of whole lines MUST take their used cells. | this spec section 3, what a rectangle takes | `ambre_trame::ui::view::view_tests::moved_lines::bands::delete_empties_the_whole_column` -- in one undo item; `ambre_trame::ui::view::view_tests::moved_lines::bands::a_fill_writes_the_used_rows_of_the_column`; `ambre_trame::ui::view::view_tests::moved_lines::bands::a_column_with_an_empty_head_is_copied`; `ambre_trame::ui::view::view_tests::moved_lines::bands::a_column_sorts_filters_and_takes_borders_over_its_used_rows`; `ambre_trame::logic::print::tests::the_selection_prints_alone_and_an_empty_sheet_stops` | none | verified |
| `TRAME-UI-339` | `FAIL` | Given whole lines that hold fewer than two cells in use, a merge MUST be refused with its reason. | this spec section 3, what a rectangle takes | `ambre_trame::ui::view::view_tests::moved_lines::bands::a_merge_of_a_column_joins_its_used_rows` -- a column with content merges | none | verified |

### 1.4 A link cell

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-218` | `OBS` | A pointer resting over a link cell MUST show the link cursor, over a covered cell of a merged link too. | this spec section 4, following a link | `ambre_trame::ui::view::view_tests::the_pointer_shows_the_link_cursor_over_a_link_alone` -- the link cursor over the link and over a cell its merge covers, the default one over plain text | none | verified |

### 1.5 Follow a link

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-217` | `POST` | A press with the primary modifier on a link cell MUST hand its address to the host's one opener. | this spec section 4, following a link; `UI-THREAD-017`; `UI-THREAD-052` | `ambre_trame::ui::view::view_tests::a_press_with_the_modifier_on_a_link_hands_its_address_over_and_moves_nothing` -- the address reaches the shell; type-level -- the view writes the address into the `followed` signal alone, and the one reader of it opens it through `ambre_app::host::open_address`; `ambre_trame::ui::view::view_tests::a_stored_link_follows_from_the_press_and_from_the_menu` -- a stored link is followed, whatever the text shows | none | verified |
| `TRAME-UI-220` | `FRAME` | Following a link MUST leave the selection and the document as they were. | this spec section 4, following a link | `ambre_trame::ui::view::view_tests::a_press_with_the_modifier_on_a_link_hands_its_address_over_and_moves_nothing` -- the selection is unchanged, and no command leaves for the Logic thread | none | verified |
| `TRAME-UI-219` | `FAIL` | Given a cell whose shown text is no web address, a press with the primary modifier MUST add the cell to the selection, as on any cell. | this spec section 4, following a link | `ambre_trame::ui::view::view_tests::a_press_with_the_modifier_on_a_cell_that_is_no_link_adds_it` -- another scheme, a bare host and an address with a blank each join the selection, and nothing reaches the shell | none | verified |

### 1.6 Keep a selection while a collaborator moves the lines

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-286` | `POST` | A selection MUST stay on the lines the user selected, wherever a peer moves them. So MUST the active cell, an open editor and a dialog opened over the selection. | this spec section 4, a peer moves the lines | `ambre_trame::ui::view::view_tests::moved_lines::the_selection_and_the_editor_follow_their_lines` -- in the view and in the Logic thread; `::a_band_follows_its_line`; `::a_selection_covers_no_line_its_user_did_not_select` -- a property, the active cell keeps its row; `ambre_trame::tests::chrome_ui::the_sort_dialog_and_the_filter_popover_follow_their_lines` -- wasm tier; `ambre_belt::trame_grid::tests::a_text_follows_its_row_when_a_peer_moves_or_deletes_it` -- in two browsers | none | verified |
| `TRAME-UI-289` | `FRAME` | A selection MUST NOT take in a line that was outside it. | this spec section 4, a peer moves the lines | `ambre_trame::ui::view::view_tests::moved_lines::a_selection_covers_no_line_its_user_did_not_select` -- a property over the inserts, deletes and moves of a peer | none | verified |
| `TRAME-UI-287` | `FAIL` | Given a selection whose lines a peer all deleted, it MUST fall on another selected block, or else on the nearest cell. | this spec section 4, a peer moves the lines | `ambre_trame::ui::view::view_tests::moved_lines::a_selection_whose_lines_are_gone_falls_beside_them` | none | verified |

* **Budget.** none: the selection is view state, and `ambre-spec-budgets.md` budgets
  no selection operation. Painting it sits in the frame phases of
  `ambre-spec-budgets.md section 2`.
* **Boundary.** `TRAME-UI-019` is the one exception. Another user's selection travels as an
  ephemeral, which `ZK-005` seals with the `DocumentKey`. The relay is left `document_id`,
  `pub_key` and `counter` alone. The local selection stops at the Logic thread, which holds it in
  memory to resolve the parameterless intents (`TRAME-UI-032`).
* **Verification.** 34 `verified`, 1 `unimplemented`. What holds is the intent path, plus three
  rules declared elsewhere and cited here. A merged block selects whole, a hidden row is stepped
  over, and hit-testing inverts the drawn geometry. A disjoint selection and a whole-axis band both
  reach the Logic thread whole, and no selection leaves the peer. What is loose is the `CellAnchor`
  of section 3 and the re-derive half of `TRAME-UI-019`.

---

## 2. WHAT EACH USER SEES

The selection itself is never shared. Each row below is a peer changing the data under a live
selection, and what the local user then holds.

| Alice does | Bob does | The document holds | Alice sees | Test |
|---|---|---|---|---|
| selects A1:B2 | merges A1:A2 | the merge | her active cell rehomed onto the block's top-left cell, and her rectangle grown to whole blocks | `ambre_trame::ui::grid::tests::group2::snap_active_to_master_rehomes_after_merge`, `group1::drag_selection_expands_to_whole_merge` |
| selects the block A1:A2 | unmerges it | no merge | both freed cells still selected, though the span that defined them is gone | `ambre_trame::ui::grid::tests::group1::select_rect_keeps_unmerged_cells_selected` |
| fills five rows from a 2x1 merged block | -- | one merge per tile | her selection at full extent, its active cell on the source master | `ambre_trame::ui::grid::tests::group2::snap_keeps_multi_block_fill_selection` |
| selects A1:A9 | filters that column | the filter | the same rectangle, and arrows that step over the hidden rows | `ambre_trame::ui::grid::tests::group2::filtered_rows_collapse_geometry_and_nav` |
| selects row 5 | inserts a row above row 1 | the new row | the same row still selected, now row 6 (`TRAME-UI-286`) | `ambre_trame::ui::view::view_tests::moved_lines::a_band_follows_its_line` |
| selects A3 | deletes row 3 | one row less | the cell now at A3 selected (`TRAME-UI-287`) | `ambre_trame::ui::view::view_tests::moved_lines::a_selection_whose_lines_are_gone_falls_beside_them` |

---

## 3. MODEL

**Containers.** None. Nothing about a selection is persisted.

**View state.** One field of `TrameUiState`:

```rust
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Selection {
    pub anchor: CellPos,       // the active cell: the fixed corner the user set (`TRAME-UI-030`)
    pub corner: CellPos,       // the far corner, which an extension moves
    pub extra: Vec<CellRect>,  // rectangles already committed with the modifier
    pub kind: SelKind,         // Cells, or a whole-axis band (`TRAME-UI-033`)
}
```

**What a rectangle takes.** `Selected` says it: cells, whole columns, whole rows, or the sheet
(`TRAME-UI-336`). Whole lines have no far end, so they are no rectangle. A reader that needs one asks
for it by name:

* `every_cell` reaches the last line of the grid. The name box, a rule, a protection and a name
  read it, so they cover the lines added later (`TRAME-UI-337`).
* `within` stops at the used range, which the Logic thread knows. A merge, a clear, a fill, a copy
  and a print read it (`TRAME-UI-338`). A band with nothing in use holds its first line alone, so a
  merge of it is refused (`TRAME-UI-339`).

Whole lines have no far corner to drag, so they show no fill handle (`TRAME-UI-340`).

The live rectangle is `anchor` to `corner`, normalized on read. The active cell is the anchor: the
cursor, the editor, the formula bar and the format commands target it. The whole selection is
`extra` plus that rectangle, and a cell in two of them is enumerated once (`TRAME-UI-031`). Each
rectangle is a *cell rect* (`CellRect`): a block of cells, both corners included.

**Commands and events** (`ambre-bus`):

| Shape | Direction | Carries |
|---|---|---|
| `TrameCommand::SetActiveCell { row, col, corner_row, corner_col, extra, kind }` | UI to Logic | the whole selection, on every move: the active cell and the far corner of the live rectangle, the committed disjoint rectangles and the band kind, so a range intent has a target (`TRAME-UI-032`, `TRAME-UI-129`, `TRAME-UI-033`) |
| `TrameEvent::SelectRange { r1, c1, r2, c2 }` | Logic to UI | a selection the canvas cannot derive: the cells an unmerge just freed |
| `TrameCommand::UpdateCursor`, `TrameEvent::RemoteCursors { cursors }` | both ways | the presence pair, still absent from Trame's message vocabulary. The event carries the whole live set, rebuilt on every change, so the UI replaces its own and a departed peer needs no removal path |

**Steps, on every move of the selection:**

1. step from the active cell, or from the far corner when the user is extending. On a merge
   master, step by the whole span, so the move cannot land on a covered cell and snap straight
   back (`TRAME-UI-009`);
2. clamp to the grid, then skip the run of rows the filter hides in the travel direction;
3. collapse to a single cell, dropping the rectangles the modifier committed
   (`TRAME-UI-132`), or move the far corner alone when the user is extending. The active cell
   then stays on the anchor (`TRAME-UI-030`);
4. snap a collapsing move onto the block master. Leave an extending one on its raw corner, so the
   rectangle can still grow cell by cell;
5. report the whole selection to the Logic thread, and scroll the target into view if it left the
   screen (`features/ambre-spec-trame-grid-viewport.md section 2`).

**A peer moves the lines.** The Logic thread tells the view where each line went, before any other
event of the change (`TRAME-UI-282`). The view then moves each rectangle of the selection:

1. The two ends follow their lines. A line inserted between them joins the rectangle, and a
   deleted one leaves it. A deleted end shrinks the rectangle to its next line.
2. When a move or a sort brings an outside line between them, the rectangle collapses to the
   active cell. A command would otherwise act on a line nobody selected (`TRAME-UI-289`).
3. The active cell keeps its line. When that line is no longer at a corner of the rectangle, the
   rectangle collapses to it too.
4. A rectangle with no line left gives way to the last other one, or to the nearest cell.
5. A band over a whole axis stays whole.

The find matches, the comment marks and the block on the clipboard follow in the same frame. So do
a fill, a move or a resize being dragged, and one whose lines are gone ends.

**Code:**

* `crates/ambre-trame/src/ui/grid/follow.rs` -- what the grid holds, on the lines a peer moved;
* `crates/ambre-trame/src/ui/grid/selection.rs` -- `Selection`, `SelKind`, the rectangles and the
  deduplicated cell set;
* `ui/grid/cursor.rs` -- `select`, `select_extend`, `select_disjoint`, `move_cursor`, `move_to`, the
  merge snap, the content scans;
* `ui/view/input.rs` -- the key map, the pointer paths, the axis drag;
* `ui/view/link.rs` -- the link under the pointer, and its hand-over to the shell;
* `ui/renderer/overlay.rs` -- the range fill, the active border, the band tint.

**The other users' selections**, not built. The behaviour is one the three applications share and
is `1-Foundations/ambre-spec-presence.md`, `PRESENCE-001` to `PRESENCE-010`. That covers the
ephemeral transport, the identity resolution, the keying by `Id<User>` and the shared colour. It
covers the whole-set event and the drop of an anchor that resolves to nothing. What is Trame's own
is the anchor, and the two shapes it sits in.

```rust
/// The wire payload, postcard-encoded into the `Ephemeral` bytes. It carries no
/// `Id<User>` (`PRESENCE-002`): identity is the `from_user_id` the Sync thread
/// resolves out of band, so a peer cannot assert another user's.
pub struct PresencePayload {
    pub anchor:       CellAnchor,
    pub selection:    Option<(CellAnchor, CellAnchor)>,  // top-left, bottom-right
    pub display_name: Option<Validated<DisplayName>>,               // cosmetic (`PRESENCE-004`)
}

/// A cell anchor that survives a structural change: the row and column **uids**
/// of `ambre-spec-trame-schema.md section 2`, never grid positions.
pub struct CellAnchor {
    pub sheet_id: Id<Sheet>,
    pub row_uid:  Uid,
    pub col_uid:  Uid,
}

/// Logic to UI, one per live peer. `user_id` is the resolved author and is never
/// read from the payload (`PRESENCE-003`); `color` is `ambre_draw::peer::peer_color`
/// (`PRESENCE-006`); the positions are the anchors resolved against the `SheetIndex`.
pub struct RemoteCursorPayload {
    pub user_id:      Id<User>,
    pub display_name: Option<Validated<DisplayName>>,
    pub color:        Color,
    pub sheet_id:     Id<Sheet>,
    pub at:           CellPos,
    pub selection:    Option<CellRect>,
}
```

An anchor holds uids because a remote cursor must follow its cell through the inserts, deletes and
sorts a collaborator makes. A position would make it jump while the frame is in flight
(`PRESENCE-007`). An anchor that resolves to no live sheet, row or column is dropped in silence
(`PRESENCE-008`). The cursor reappears on its own once the delta arrives. The four steps an
inbound sample takes are `1-Foundations/ambre-spec-presence.md section 3` and are not restated. The
fourth is this application's, and paints each peer's cell border and name badge in the peer
colour.

Nothing of this exists in Trame today: `TrameState::apply_ephemeral` takes the payload and returns
an empty list, and it does not even receive the resolved author. Toile ships the receiving half
(`features/ambre-spec-toile-presence.md`, `TOILE-016`).

---

## 4. SURFACE

**Pointer.**

| Gesture | Effect |
|---|---|
| press on a cell | collapses the selection onto it and arms a sweep, the active cell of a range included (`TRAME-UI-210`) |
| drag | moves the far corner, never the anchor, which stays the active cell (`TRAME-UI-030`) |
| `Shift` and press | extends the live rectangle to that cell (`TRAME-UI-030`) |
| `Ctrl` or `Cmd` and press | commits the live rectangle and starts a new one, so the selection becomes several rectangles. A range operation acts on each (`TRAME-UI-129`). On a link cell, it follows the link instead (`TRAME-UI-217`) |
| press on a column or row header | takes the whole axis as a band (`TRAME-UI-033`); a drag along the strip sweeps the band, and `Shift` extends it |
| press on a header already inside the band | grabs it for a reorder instead of reselecting (`features/ambre-spec-trame-headers.md section 4`) (`TRAME-UI-299`) |
| press on the top-left corner | takes the whole sheet, as a band over every column (`TRAME-UI-033`) |

**Keyboard**, when no editor is open. `Ctrl` or `Cmd` is the jump modifier, `Shift` the extend
modifier.

| Key | Effect |
|---|---|
| arrows | move one cell, extending with `Shift` (`TRAME-UI-182`, `TRAME-UI-030`) |
| `Ctrl` with an arrow | the edge of the block of filled cells; from an edge or an empty cell, the next filled cell; with none ahead, the last line of the sheet. `Shift` extends (`TRAME-UI-397`, `TRAME-UI-398`) |
| `Tab`, `Enter` | move one column right, one row down; `Shift` reverses the direction and never extends (`TRAME-UI-298`, `TRAME-UI-182`) |
| `PageUp`, `PageDown` | move by the number of rows on screen (`TRAME-UI-298`) |
| `Home` | first column of the row; with the jump modifier, the top-left cell of the sheet (`TRAME-UI-298`) |
| `End` | last cell of the row that carries content; with the jump modifier, the last such cell of the sheet (`TRAME-UI-298`) |
| `Delete`, `Backspace` | clear every selected cell. `Shift` with `Delete` is left to the host, which serves the cut (`TRAME-UI-032`) |

The page holds the loaded cells alone, so `End` and `Ctrl` with an arrow ask the Logic thread. The
cursor moves at the answer (`TRAME-UI-388`, `TRAME-UI-397`). A row a filter hides counts for
nothing. A cursor that moved since, or an editor opened since, keeps its place (`TRAME-UI-389`).

A block goes on across the hidden rows (`TRAME-UI-400`), and a merged block is one filled cell
(`TRAME-UI-401`). An extension reads the line of the active cell, as Excel does. A table then
selects whole with `Ctrl+Shift+Right`, `Ctrl+Shift+Down`, even when its last column has blanks. In an
open editor the arrows move the caret by a word (`TRAME-UI-399`). The palette lists the eight jumps, and
so does the list of the keyboard shortcuts (`CHROME-371`).

**Rendering** (`ui/renderer/overlay.rs`):

| What | Drawn as |
|---|---|
| each selected rectangle | a translucent fill and a 2 px outline (`TRAME-UI-212`) |
| a lone selected cell | the active border (`TRAME-UI-034`), and no fill (`TRAME-UI-131`) |
| a rectangle touching a merge | grown to whole blocks first (`features/ambre-spec-trame-cell-merges.md section 4`) (`TRAME-UI-009`) |
| the covered rows and columns | a tinted header; a whole-axis band tints its whole strip (`TRAME-UI-045`, `TRAME-UI-047`) |
| the active cell | announced to the accessibility tree on every move (`CHROME-023`) |

**Following a link.** A link cell is a cell that shows a web address, or stores one as its link
(`features/ambre-spec-trame-cell-rendering.md section 3`, `TRAME-UI-216`;
`features/ambre-spec-trame-cell-links.md`). A stored link wins over the text.

A press with `Ctrl` or
`Cmd` on it hands the address to the shell (`TRAME-UI-217`). The shell opens it in a fresh tab
through the host's one opener (`UI-THREAD-017`). The selection stays as it was, and nothing is
written (`TRAME-UI-220`). The pointer shows the link cursor over a link cell (`TRAME-UI-218`).

Any other cell takes the modifier as a second rectangle, as before (`TRAME-UI-219`). Prose follows
a link with the same modifier (`PROSE-UI-071`).

**The marks of the selection.** A rectangle takes a 2 px outline, as Excel draws it, the width of
the active border of a lone cell (`TRAME-UI-212`, `TRAME-UI-034`). The head of the active column
reads in the selection colour on the header tint, as the head of the active row does. The two
heads then read as one state (`TRAME-UI-213`). The owner ruled both on 2026-12-10.

**What reads the selection.** Merge, unmerge, sort, filter, structural insert and delete, cell
style, and the status bar aggregates send an intent with no geometry. The Logic thread reads the
tracked pair for them (`TRAME-UI-032`). The fill handle and the paste are the exception. They carry
the two rectangles they resolved, because the source and the destination are not the selection. The
clear and the `Ctrl`+`Enter` fill carry their cell list, which is the one place the deduplicated
enumeration is read (`TRAME-UI-031`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The UI sends both corners on every move; range intents carry no geometry | each intent carrying the rectangle it applies to | a command carrying its own rectangle can disagree with what the user sees, and every menu becomes a second place to get the range right. One source of truth for what a command acts on. |
| A whole-axis selection is its own kind | a rectangle spanning to the last row of the virtual grid | it would make every axis operation cost 100 000 rows. The UI thread holds no document, so it cannot know where the data ends; the Logic thread does, and already resolves the used range for a whole-column formula range. |
| An extending move keeps its raw corner, a collapsing move snaps to the master | snapping in both cases | it traps the cursor beside a merge: a rectangle that snapped while growing could not be grown cell by cell past one. A collapsed active cell must never sit on a cell the merge hides either. |
| A step off a merge master advances by the whole span | leaving the covered cells selectable | the cell next to a master is covered, so a one-cell step would snap back onto the master and the cursor would not move. |
| A lone single cell shows no range fill | drawing both marks in every case | in a multi-cell selection the fill already marks the block, so a second active-cell border reads as a spurious selection following the cursor. This is what Excel does. |
| A link cell is followed with the modifier, its own text deciding it is a link | a plain press that follows, as a desktop spreadsheet does | a plain press selects the cell, so a link cell could no longer be selected, edited or copied without a detour. The modifier is the gesture Prose already follows a link with (`PROSE-UI-071`), so one gesture follows a link in every editor. |
| A second rectangle is added with a modifier click | a modifier drag adding a swept rectangle | the committed rectangles are a list of finished shapes, and one live rectangle is what a drag can grow: a second swept rectangle would need a second live one. |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A long sort can outrun a new selection.** The event of a sort past its bound tells the lines of
  the selection the Logic thread knows. A selection made in that same instant stays at its position.
* **`End` stops at the edge of what has been fetched.** The scan reads the local cell cache, which
  holds the requested window alone. On a large sheet the key therefore lands short of the real last
  cell. The Logic thread knows the used range and is not asked.
* **A link cell cannot join a disjoint selection by a press.** The modifier follows the link
  instead (`TRAME-UI-217`). No rule says whether a press on the text alone should follow, and a
  press on the rest of the cell add it.
* **A modifier drag adds nothing.** Only a modifier click commits a rectangle, so a user cannot
  sweep a second range.
* **The sort dialog reads one rectangle and the sort another.** The dialog opens over a snapshot of
  the selection and offers that snapshot's columns, each sort key range-relative to it. Applying
  sends the parameterless `SortSelectionMulti`, which the Logic thread resolves against the pair it
  tracks. Nothing pins the two together, and no rule says what a selection change between the two
  means. The keys land on whichever columns the current rectangle happens to start at.
* **A collaborator's cursor is invisible** (`TRAME-UI-019`, `PRESENCE-001`). Everything under the
  feature ships and nothing above it does. The ephemeral transport, the author resolution and the
  shared colour function are built and tested. Trame's own slice is a stub that drops the payload.
  It is not even shaped to receive one: `apply_ephemeral` takes the bytes without the resolved
  author. The identity rule the design rests on cannot be applied at that signature.
* **A peer's selection rectangle is carried and never drawn.** `PresencePayload` holds the two
  corners and `RemoteCursorPayload` resolves them. No rule says what the renderer does with them,
  whether a collaborator's range is tinted like the local one, outlined, or left invisible.
